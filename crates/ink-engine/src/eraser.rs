use core_model::{IdGenerator, Stroke, StrokePoint};

/// Squared Euclidean distance from point `P` to line segment `AB`.
pub fn point_to_segment_dist_sq(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-8 {
        let dx = px - ax;
        let dy = py - ay;
        return dx * dx + dy * dy;
    }
    let t = (((px - ax) * abx + (py - ay) * aby) / len_sq).clamp(0.0, 1.0);
    let proj_x = ax + t * abx;
    let proj_y = ay + t * aby;
    let dx = px - proj_x;
    let dy = py - proj_y;
    dx * dx + dy * dy
}

/// Returns true if an eraser disc at `(cx, cy)` with `radius_pt` hits `stroke`.
pub fn stroke_hit_test(stroke: &Stroke, cx: f32, cy: f32, radius_pt: f32) -> bool {
    if stroke.points.is_empty() {
        return false;
    }
    let broad_r = radius_pt + stroke.style.width_pt * 0.5;
    if cx + broad_r < stroke.bounds.min_x
        || cx - broad_r > stroke.bounds.max_x
        || cy + broad_r < stroke.bounds.min_y
        || cy - broad_r > stroke.bounds.max_y
    {
        return false;
    }
    if stroke.points.len() == 1 {
        let p = stroke.points[0];
        let local_hw = (stroke.style.width_pt * 0.5 * p.pressure.clamp(0.15, 1.0))
            .min(stroke.style.width_pt * 0.5);
        let hit_r = radius_pt + local_hw;
        let dx = cx - p.x;
        let dy = cy - p.y;
        return dx * dx + dy * dy <= hit_r * hit_r;
    }
    stroke.points.windows(2).any(|w| {
        let avg_p = ((w[0].pressure + w[1].pressure) * 0.5).clamp(0.15, 1.0);
        let local_hw = (stroke.style.width_pt * 0.5 * avg_p)
            .min(stroke.style.width_pt * 0.5);
        let hit_r = radius_pt + local_hw;
        point_to_segment_dist_sq(cx, cy, w[0].x, w[0].y, w[1].x, w[1].y) <= hit_r * hit_r
    })
}

fn interpolate_point(a: &StrokePoint, b: &StrokePoint, t: f32) -> StrokePoint {
    let t = t.clamp(0.0, 1.0);
    StrokePoint {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        pressure: a.pressure + (b.pressure - a.pressure) * t,
        tilt: a.tilt + (b.tilt - a.tilt) * t,
        orientation: a.orientation + (b.orientation - a.orientation) * t,
        timestamp_us: (a.timestamp_us as f64
            + (b.timestamp_us as f64 - a.timestamp_us as f64) * t as f64)
            .round() as u64,
        audio_time: if t < 0.5 { a.audio_time } else { b.audio_time },
    }
}

fn polyline_arc_length(points: &[StrokePoint]) -> f32 {
    points
        .windows(2)
        .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
        .sum()
}

/// Solves `(A + t*(B - A) - C)^2 = r^2` for `t in (0, 1)` ordered ascending.
fn segment_circle_intersections(
    a: &StrokePoint,
    b: &StrokePoint,
    cx: f32,
    cy: f32,
    r: f32,
) -> (Option<f32>, Option<f32>) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let fx = a.x - cx;
    let fy = a.y - cy;

    let aa = dx * dx + dy * dy;
    if aa <= 1e-8 {
        return (None, None);
    }
    let bb = 2.0 * (fx * dx + fy * dy);
    let cc = fx * fx + fy * fy - r * r;
    let disc = bb * bb - 4.0 * aa * cc;
    if disc <= 0.0 {
        return (None, None);
    }
    let sqrt_d = disc.sqrt();
    let inv_2a = 0.5 / aa;
    let t1 = (-bb - sqrt_d) * inv_2a;
    let t2 = (-bb + sqrt_d) * inv_2a;

    let valid1 = (t1 > 1e-4 && t1 < 1.0 - 1e-4).then_some(t1);
    let valid2 = (t2 > 1e-4 && t2 < 1.0 - 1e-4).then_some(t2);
    match (valid1, valid2) {
        (Some(x), Some(y)) if x <= y => (Some(x), Some(y)),
        (Some(x), Some(y)) => (Some(y), Some(x)),
        (Some(x), None) | (None, Some(x)) => (Some(x), None),
        (None, None) => (None, None),
    }
}

/// Splits a vector stroke against a circular eraser at `(cx, cy)` with `radius_pt`.
///
/// Returns `None` if the stroke was NOT intersected (untouched), or `Some(pieces)`
/// containing the remaining vector sub-strokes (empty if completely erased).
pub fn split_stroke_by_circle(
    stroke: &Stroke,
    cx: f32,
    cy: f32,
    radius_pt: f32,
    id_gen: &IdGenerator,
) -> Option<Vec<Stroke>> {
    if !stroke_hit_test(stroke, cx, cy, radius_pt) {
        return None;
    }

    let r = (radius_pt + stroke.style.width_pt * 0.5).max(1.0);
    let r_sq = r * r;
    let is_inside = |p: &StrokePoint| -> bool {
        let dx = p.x - cx;
        let dy = p.y - cy;
        dx * dx + dy * dy <= r_sq
    };

    if stroke.points.len() <= 1 {
        return Some(Vec::new());
    }

    let mut pieces: Vec<(Vec<StrokePoint>, bool, bool)> = Vec::new();
    let mut current: Vec<StrokePoint> = Vec::new();
    let mut current_cut_start = stroke.cut_start;

    if !is_inside(&stroke.points[0]) {
        current.push(stroke.points[0]);
    } else {
        current_cut_start = true;
    }

    for seg in stroke.points.windows(2) {
        let a = &seg[0];
        let b = &seg[1];
        let a_in = is_inside(a);
        let b_in = is_inside(b);
        let (t1_opt, t2_opt) = segment_circle_intersections(a, b, cx, cy, r);

        match (a_in, b_in) {
            (false, false) => {
                // Segment passes through circle if both intersections exist.
                if let (Some(t1), Some(t2)) = (t1_opt, t2_opt) {
                    current.push(interpolate_point(a, b, t1));
                    if current.len() >= 2 {
                        pieces.push((std::mem::take(&mut current), current_cut_start, true));
                    } else {
                        current.clear();
                    }
                    current_cut_start = true;
                    current.push(interpolate_point(a, b, t2));
                }
                current.push(*b);
            }
            (false, true) => {
                // Exited outside -> inside
                if let Some(t1) = t1_opt {
                    current.push(interpolate_point(a, b, t1));
                }
                if current.len() >= 2 {
                    pieces.push((std::mem::take(&mut current), current_cut_start, true));
                } else {
                    current.clear();
                }
                current_cut_start = true;
            }
            (true, false) => {
                // Exited inside -> outside
                let entry_t = t1_opt.unwrap_or(1.0);
                current.clear();
                current_cut_start = true;
                if entry_t < 1.0 - 1e-4 {
                    current.push(interpolate_point(a, b, entry_t));
                }
                current.push(*b);
            }
            (true, true) => {
                // Fully inside eraser circle -> drop
                current_cut_start = true;
            }
        }
    }

    if current.len() >= 2 {
        pieces.push((current, current_cut_start, stroke.cut_end));
    }

    let result = pieces
        .into_iter()
        .filter(|(pts, _, _)| pts.len() >= 2 && polyline_arc_length(pts) >= 0.5)
        .map(|(pts, cut_start, cut_end)| {
            let mut s = Stroke::from_points(id_gen.next_stroke_id(), stroke.style, pts, None);
            s.cut_start = cut_start;
            s.cut_end = cut_end;
            s.group_id = stroke.group_id;
            s.sticky_id = stroke.sticky_id;
            s
        })
        .collect();

    Some(result)
}

/// Sweeps a circular eraser from `(ax, ay)` to `(bx, by)` so fast stylus swipes never skip over strokes.
pub fn split_strokes_by_eraser_sweep(
    strokes: &[Stroke],
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    radius_pt: f32,
    id_gen: &IdGenerator,
) -> (Vec<Stroke>, bool) {
    const MAX_SWEEP_STEPS: usize = 32;
    let dist = (bx - ax).hypot(by - ay);
    let step_len = (radius_pt * 0.45).max(2.0);
    let steps = ((dist / step_len).ceil() as usize).clamp(1, MAX_SWEEP_STEPS);

    let mut working: Vec<Stroke> = Vec::new();
    let mut changed = false;

    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let cx = ax + (bx - ax) * t;
        let cy = ay + (by - ay) * t;

        if !changed {
            // Fast path: avoid cloning any strokes until one is actually split.
            for (idx, stroke) in strokes.iter().enumerate() {
                if let Some(split_pieces) = split_stroke_by_circle(stroke, cx, cy, radius_pt, id_gen)
                {
                    changed = true;
                    working.reserve(strokes.len() + split_pieces.len());
                    working.extend(strokes[..idx].iter().cloned());
                    working.extend(split_pieces);
                    for rem in &strokes[idx + 1..] {
                        if let Some(pieces) = split_stroke_by_circle(rem, cx, cy, radius_pt, id_gen)
                        {
                            working.extend(pieces);
                        } else {
                            working.push(rem.clone());
                        }
                    }
                    break;
                }
            }
        } else {
            let mut idx = 0;
            while idx < working.len() {
                if let Some(split_pieces) =
                    split_stroke_by_circle(&working[idx], cx, cy, radius_pt, id_gen)
                {
                    let count = split_pieces.len();
                    working.splice(idx..=idx, split_pieces);
                    idx += count;
                } else {
                    idx += 1;
                }
            }
        }
    }

    if changed {
        (working, true)
    } else {
        (strokes.to_vec(), false)
    }
}

/// Ray-casting point-in-polygon check for closed auto-shapes.
pub fn point_in_closed_stroke(stroke: &Stroke, x: f32, y: f32) -> bool {
    let Some(shape) = &stroke.shape else {
        return false;
    };
    if !shape.closed || stroke.points.len() < 3 || !stroke.bounds.contains_point(x, y) {
        return false;
    }

    let pts = &stroke.points;
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let xi = pts[i].x;
        let yi = pts[i].y;
        let xj = pts[j].x;
        let yj = pts[j].y;

        let crosses_y = (yi > y) != (yj > y);
        if crosses_y {
            let intersect_x = (xj - xi) * (y - yi) / (yj - yi) + xi;
            if x < intersect_x {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}
