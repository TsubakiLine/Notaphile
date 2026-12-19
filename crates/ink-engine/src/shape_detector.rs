use core_model::{ShapeKind, StrokePoint};

/// Result of auto-shape classification and clean geometric point synthesis.
#[derive(Clone, Debug)]
pub struct DetectedShape {
    pub kind: ShapeKind,
    pub closed: bool,
    pub points: Vec<StrokePoint>,
    pub control_points: Vec<(f32, f32)>,
}

fn make_point(x: f32, y: f32, template: &StrokePoint) -> StrokePoint {
    StrokePoint {
        x,
        y,
        ..*template
    }
}

fn resample_segment(
    a: (f32, f32),
    b: (f32, f32),
    steps: usize,
    template: &StrokePoint,
    out: &mut Vec<StrokePoint>,
    include_start: bool,
) {
    let start_i = if include_start { 0 } else { 1 };
    for i in start_i..=steps {
        let t = i as f32 / steps as f32;
        out.push(make_point(
            a.0 + (b.0 - a.0) * t,
            a.1 + (b.1 - a.1) * t,
            template,
        ));
    }
}

fn snap_axis_angle(ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let dx = bx - ax;
    let dy = by - ay;
    let len = dx.hypot(dy);
    if len < 1e-3 {
        return (bx, by);
    }
    let angle = dy.atan2(dx);
    let snap_tol = 5.5_f32.to_radians();
    // Snap near 0, 90, 180, -90 degrees
    for target in [
        0.0_f32,
        std::f32::consts::FRAC_PI_2,
        std::f32::consts::PI,
        -std::f32::consts::FRAC_PI_2,
        -std::f32::consts::PI,
    ] {
        if (angle - target).abs() <= snap_tol {
            return (ax + len * target.cos(), ay + len * target.sin());
        }
    }
    (bx, by)
}

fn perp_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let len = dx.hypot(dy);
    if len <= 1e-5 {
        return (px - ax).hypot(py - ay);
    }
    ((dy * px - dx * py + bx * ay - by * ax).abs()) / len
}

fn rdp_simplify(pts: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let first = pts[0];
    let last = pts[pts.len() - 1];
    let mut max_d = 0.0_f32;
    let mut max_idx = 0usize;
    for (i, &p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = perp_dist(p.0, p.1, first.0, first.1, last.0, last.1);
        if d > max_d {
            max_d = d;
            max_idx = i;
        }
    }
    if max_d > eps {
        let mut left = rdp_simplify(&pts[..=max_idx], eps);
        let right = rdp_simplify(&pts[max_idx..], eps);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![first, last]
    }
}

fn try_detect_line(raw_points: &[StrokePoint], avg: &StrokePoint) -> Option<DetectedShape> {
    let first = raw_points.first()?;
    let last = raw_points.last()?;
    let chord = (last.x - first.x).hypot(last.y - first.y);
    if chord < 18.0 {
        return None;
    }

    let path_len: f32 = raw_points
        .windows(2)
        .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
        .sum();
    if path_len / chord > 1.15 {
        return None;
    }

    let tol = (chord * 0.065).max(5.5);
    let max_dev = raw_points
        .iter()
        .map(|p| perp_dist(p.x, p.y, first.x, first.y, last.x, last.y))
        .fold(0.0_f32, f32::max);
    if max_dev > tol {
        return None;
    }

    let (ex, ey) = snap_axis_angle(first.x, first.y, last.x, last.y);
    let mut pts = Vec::new();
    resample_segment((first.x, first.y), (ex, ey), 16, avg, &mut pts, true);
    Some(DetectedShape {
        kind: ShapeKind::Line,
        closed: false,
        points: pts,
        control_points: vec![(first.x, first.y), (ex, ey)],
    })
}

fn try_detect_arrow(raw_points: &[StrokePoint], avg: &StrokePoint) -> Option<DetectedShape> {
    let n = raw_points.len();
    if n < 8 {
        return None;
    }
    let start = (raw_points[0].x, raw_points[0].y);
    // Find furthest point from start (usually the arrow tip before drawing the barbs).
    let (tip_idx, tip, shaft_len) = raw_points
        .iter()
        .enumerate()
        .map(|(i, p)| (i, (p.x, p.y), (p.x - start.0).hypot(p.y - start.1)))
        .max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))?;

    if shaft_len < 24.0 || tip_idx < 3 || tip_idx >= n - 2 {
        return None;
    }

    // Shaft must be reasonably straight.
    let shaft_tol = (shaft_len * 0.08).max(6.0);
    let shaft_max_dev = raw_points[..=tip_idx]
        .iter()
        .map(|p| perp_dist(p.x, p.y, start.0, start.1, tip.0, tip.1))
        .fold(0.0_f32, f32::max);
    if shaft_max_dev > shaft_tol {
        return None;
    }

    // Tail after tip must fold back toward the shaft (arrowhead barb).
    let tail_pts = &raw_points[tip_idx..];
    let tail_span = tail_pts
        .iter()
        .map(|p| (p.x - tip.0).hypot(p.y - tip.1))
        .fold(0.0_f32, f32::max);
    if tail_span < 7.0 || tail_span > shaft_len * 0.55 {
        return None;
    }

    let dir_x = (tip.0 - start.0) / shaft_len;
    let dir_y = (tip.1 - start.1) / shaft_len;
    // Verify tail points move backwards relative to shaft direction.
    let backward_dot = tail_pts
        .iter()
        .map(|p| (p.x - tip.0) * dir_x + (p.y - tip.1) * dir_y)
        .fold(0.0_f32, f32::min);
    if backward_dot > -4.0 {
        return None;
    }

    let snapped_tip = snap_axis_angle(start.0, start.1, tip.0, tip.1);
    let len = (snapped_tip.0 - start.0).hypot(snapped_tip.1 - start.1).max(1.0);
    let ux = (snapped_tip.0 - start.0) / len;
    let uy = (snapped_tip.1 - start.1) / len;
    let barb_len = (len * 0.18).clamp(9.0, 22.0);
    let angle = 28.0_f32.to_radians();
    let (sa, ca) = angle.sin_cos();

    let wing1 = (
        snapped_tip.0 - barb_len * (ux * ca - uy * sa),
        snapped_tip.1 - barb_len * (ux * sa + uy * ca),
    );
    let wing2 = (
        snapped_tip.0 - barb_len * (ux * ca + uy * sa),
        snapped_tip.1 - barb_len * (-ux * sa + uy * ca),
    );

    let mut pts = Vec::new();
    resample_segment(start, snapped_tip, 14, avg, &mut pts, true);
    resample_segment(snapped_tip, wing1, 4, avg, &mut pts, false);
    resample_segment(wing1, snapped_tip, 2, avg, &mut pts, false);
    resample_segment(snapped_tip, wing2, 4, avg, &mut pts, false);

    Some(DetectedShape {
        kind: ShapeKind::Arrow,
        closed: false,
        points: pts,
        control_points: vec![start, snapped_tip, wing1, wing2],
    })
}

fn try_detect_ellipse_or_circle(
    pts_xy: &[(f32, f32)],
    avg: &StrokePoint,
) -> Option<DetectedShape> {
    let n = pts_xy.len() as f32;
    let cx = pts_xy.iter().map(|p| p.0).sum::<f32>() / n;
    let cy = pts_xy.iter().map(|p| p.1).sum::<f32>() / n;

    // 2x2 covariance matrix for principal axes orientation
    let mut cxx = 0.0_f32;
    let mut cyy = 0.0_f32;
    let mut cxy = 0.0_f32;
    for &(x, y) in pts_xy {
        let dx = x - cx;
        let dy = y - cy;
        cxx += dx * dx;
        cyy += dy * dy;
        cxy += dx * dy;
    }
    cxx /= n;
    cyy /= n;
    cxy /= n;

    let theta = 0.5 * (2.0 * cxy).atan2(cxx - cyy);
    let (st, ct) = theta.sin_cos();

    // Project onto principal axes to estimate semi-axes rx, ry
    let mut max_u = 0.0_f32;
    let mut max_v = 0.0_f32;
    for &(x, y) in pts_xy {
        let dx = x - cx;
        let dy = y - cy;
        let u = (dx * ct + dy * st).abs();
        let v = (-dx * st + dy * ct).abs();
        max_u = max_u.max(u);
        max_v = max_v.max(v);
    }
    let rx = max_u.max(1.0);
    let ry = max_v.max(1.0);
    if rx < 10.0 || ry < 10.0 {
        return None;
    }

    // Check normalized elliptical radial error: sqrt((u/rx)^2 + (v/ry)^2) should stay near 1.0
    let mut err_sum = 0.0_f32;
    for &(x, y) in pts_xy {
        let dx = x - cx;
        let dy = y - cy;
        let u = dx * ct + dy * st;
        let v = -dx * st + dy * ct;
        let norm_r = ((u / rx).powi(2) + (v / ry).powi(2)).sqrt();
        err_sum += (norm_r - 1.0).abs();
    }
    let mean_err = err_sum / n;
    if mean_err > 0.16 {
        return None;
    }

    let ratio = rx.min(ry) / rx.max(ry);
    let (kind, out_rx, out_ry, out_theta) = if ratio >= 0.84 {
        let r = (rx + ry) * 0.5;
        (ShapeKind::Circle, r, r, 0.0_f32)
    } else {
        (ShapeKind::Ellipse, rx, ry, theta)
    };

    let segments = 64usize;
    let (so, co) = out_theta.sin_cos();
    let mut out = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = (i as f32 / segments as f32) * std::f32::consts::TAU;
        let lx = out_rx * a.cos();
        let ly = out_ry * a.sin();
        let x = cx + lx * co - ly * so;
        let y = cy + lx * so + ly * co;
        out.push(make_point(x, y, avg));
    }

    Some(DetectedShape {
        kind,
        closed: true,
        points: out,
        control_points: vec![(cx, cy), (cx + out_rx, cy + out_ry)],
    })
}

fn try_detect_polygon(
    pts_xy: &[(f32, f32)],
    bbox_diag: f32,
    avg: &StrokePoint,
) -> Option<DetectedShape> {
    let simplified = rdp_simplify(pts_xy, (bbox_diag * 0.055).max(6.0));
    if simplified.len() < 4 {
        return None;
    }
    let mut corners = simplified;
    // Remove duplicate closing corner if within tolerance.
    if let (Some(&first), Some(&last)) = (corners.first(), corners.last()) {
        if (first.0 - last.0).hypot(first.1 - last.1) < (bbox_diag * 0.15).max(12.0) {
            corners.pop();
        }
    }
    if corners.len() < 3 || corners.len() > 8 {
        return None;
    }

    let kind = if corners.len() == 3 {
        ShapeKind::Triangle
    } else if corners.len() == 4 {
        // Snap nearly axis-aligned rectangles cleanly
        let min_x = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
        let max_x = corners.iter().map(|c| c.0).fold(f32::NEG_INFINITY, f32::max);
        let min_y = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
        let max_y = corners.iter().map(|c| c.1).fold(f32::NEG_INFINITY, f32::max);
        let aligned_err = corners
            .iter()
            .map(|c| {
                let dx = (c.0 - min_x).abs().min((c.0 - max_x).abs());
                let dy = (c.1 - min_y).abs().min((c.1 - max_y).abs());
                dx.hypot(dy)
            })
            .fold(0.0_f32, f32::max);
        if aligned_err < (bbox_diag * 0.09).max(10.0) {
            corners = vec![
                (min_x, min_y),
                (max_x, min_y),
                (max_x, max_y),
                (min_x, max_y),
            ];
        }
        ShapeKind::Rectangle
    } else {
        ShapeKind::Polygon
    };

    let mut out = Vec::new();
    for i in 0..corners.len() {
        let a = corners[i];
        let b = corners[(i + 1) % corners.len()];
        resample_segment(a, b, 8, avg, &mut out, i == 0);
    }

    Some(DetectedShape {
        kind,
        closed: true,
        points: out,
        control_points: corners,
    })
}

/// Attempts to recognize and snap `raw_points` into a clean geometric vector shape.
pub fn detect_shape(raw_points: &[StrokePoint], line_only: bool) -> Option<DetectedShape> {
    if raw_points.len() < 4 {
        return None;
    }

    let avg_pressure =
        raw_points.iter().map(|p| p.pressure).sum::<f32>() / raw_points.len() as f32;
    let avg = StrokePoint {
        pressure: avg_pressure.clamp(0.15, 1.0),
        ..raw_points[raw_points.len() - 1]
    };

    if line_only {
        return try_detect_line(raw_points, &avg);
    }

    // 1. Line
    if let Some(line) = try_detect_line(raw_points, &avg) {
        return Some(line);
    }

    // 2. Arrow
    if let Some(arrow) = try_detect_arrow(raw_points, &avg) {
        return Some(arrow);
    }

    // 3. Closed shapes (Circle, Ellipse, Triangle, Rectangle, Polygon)
    let pts_xy: Vec<(f32, f32)> = raw_points.iter().map(|p| (p.x, p.y)).collect();
    let min_x = pts_xy.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
    let max_x = pts_xy.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
    let min_y = pts_xy.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
    let max_y = pts_xy.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
    let bbox_diag = (max_x - min_x).hypot(max_y - min_y);
    if bbox_diag < 22.0 {
        return None;
    }

    let first = pts_xy[0];
    let last = pts_xy[pts_xy.len() - 1];
    let closure_dist = (last.0 - first.0).hypot(last.1 - first.1);
    if closure_dist > (bbox_diag * 0.30).max(24.0) {
        return None;
    }

    if let Some(ellipse) = try_detect_ellipse_or_circle(&pts_xy, &avg) {
        return Some(ellipse);
    }

    try_detect_polygon(&pts_xy, bbox_diag, &avg)
}
