use audio_sync::{point_replay_opacity, ReplayState};
use bytemuck::{Pod, Zeroable};
use core_model::{BrushKind, PenMode, Stroke, StrokePattern, StrokePoint, StrokeTool};
use ink_engine::catmull_rom_subdivide_adaptive;

pub const BRUSH_SOLID: f32 = 0.0;
pub const BRUSH_PENCIL: f32 = 1.0;
pub const BRUSH_FILL: f32 = 2.0;
pub const BRUSH_CHARCOAL: f32 = 3.0;
pub const BRUSH_AIRBRUSH: f32 = 4.0;

/// GPU vertex for anti-aliased ink strokes, textured pencil, and vector shape fills.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct StrokeVertex {
    pub pos_world: [f32; 2],
    pub color: [f32; 4],
    /// Signed normalized distance across the ribbon (`-1.0..=+1.0`).
    pub edge_dist: f32,
    /// `0.0` = Solid/Highlighter, `1.0` = Graphite Pencil, `2.0` = Shape Fill,
    /// `3.0` = Charcoal/Bristle, `4.0` = Soft Airbrush.
    pub brush_kind: f32,
}

#[derive(Copy, Clone, Debug)]
struct RibbonSample {
    x: f32,
    y: f32,
    hw: f32,
    alpha_mul: f32,
}

#[inline]
fn endpoint_taper(idx: usize, total: usize, cut_start: bool, cut_end: bool) -> f32 {
    if total <= 4 {
        return 1.0;
    }
    let frac = idx as f32 / (total - 1) as f32;
    let lead = if cut_start {
        1.0
    } else {
        (frac / 0.08).clamp(0.22, 1.0)
    };
    let tail = if cut_end {
        1.0
    } else {
        ((1.0 - frac) / 0.08).clamp(0.22, 1.0)
    };
    lead.min(tail)
}

#[inline]
fn sample_metrics(
    stroke: &Stroke,
    pt: &StrokePoint,
    idx: usize,
    total: usize,
    travel_angle: f32,
) -> (f32, f32) {
    let base = (stroke.style.width_pt * 0.5).max(0.2);
    let p = pt.pressure.clamp(0.0, 1.0);
    if stroke.style.tool == StrokeTool::Highlighter {
        return (base, 1.0);
    }
    if stroke.shape.is_some() {
        return (base, 1.0);
    }

    if stroke.style.note_brush && stroke.style.tool == StrokeTool::Pen {
        let hw = match stroke.style.pen_mode {
            PenMode::Fixed => base,
            PenMode::PressureSensitive => base * (0.76 + 0.44 * p),
        };
        return (hw.max(0.2), 1.0);
    }

    match stroke.style.brush {
        BrushKind::TechnicalPen => (base, 1.0),
        BrushKind::GelPen => {
            let hw = match stroke.style.pen_mode {
                PenMode::Fixed => base,
                PenMode::PressureSensitive => base * (0.82 + 0.36 * p),
            };
            (hw, 1.0)
        }
        BrushKind::GPen => {
            let taper = endpoint_taper(idx, total, stroke.cut_start, stroke.cut_end);
            let hw = match stroke.style.pen_mode {
                PenMode::Fixed => base * taper,
                PenMode::PressureSensitive => base * (0.14 + 1.42 * p.powf(1.15)) * taper,
            };
            (hw.max(0.15), 1.0)
        }
        BrushKind::Calligraphy => {
            let nib_angle = 40.0_f32.to_radians();
            let directional = 0.22 + 0.98 * (travel_angle - nib_angle).sin().abs();
            let p_fac = if stroke.style.pen_mode == PenMode::Fixed {
                1.0
            } else {
                0.55 + 0.65 * p
            };
            ((base * directional * p_fac).max(0.25), 1.0)
        }
        BrushKind::InkBrush => {
            let taper = endpoint_taper(idx, total, stroke.cut_start, stroke.cut_end);
            let p_fac = if stroke.style.pen_mode == PenMode::Fixed {
                1.0
            } else {
                0.14 + 1.60 * p
            };
            ((base * p_fac * taper).max(0.2), (0.72 + 0.28 * p).clamp(0.4, 1.0))
        }
        BrushKind::GraphitePencil => {
            let tilt_norm = (pt.tilt / 1.1).clamp(0.0, 1.0);
            let tilt_factor = 1.0 + tilt_norm * 1.8;
            let pressure_factor = 0.35 + 0.85 * p;
            let hw = base * pressure_factor * tilt_factor;
            let alpha_mul = (0.38 + 0.62 * p) * (1.0 - 0.30 * tilt_norm);
            (hw, alpha_mul.clamp(0.18, 1.0))
        }
        BrushKind::Charcoal => {
            let tilt_norm = (pt.tilt / 1.1).clamp(0.0, 1.0);
            let tilt_factor = 1.0 + tilt_norm * 2.2;
            let pressure_factor = 0.45 + 0.95 * p;
            let hw = base * pressure_factor * tilt_factor;
            let alpha_mul = (0.45 + 0.55 * p) * (1.0 - 0.22 * tilt_norm);
            (hw, alpha_mul.clamp(0.22, 1.0))
        }
        BrushKind::Airbrush => {
            let hw = base * (0.65 + 0.70 * p);
            let alpha_mul = (0.28 + 0.72 * p).clamp(0.15, 1.0);
            (hw, alpha_mul)
        }
    }
}

fn emit_disc(
    cx: f32,
    cy: f32,
    radius: f32,
    color: [f32; 4],
    brush_kind: f32,
    segments: usize,
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    let base = out_vertices.len() as u32;
    out_vertices.push(StrokeVertex {
        pos_world: [cx, cy],
        color,
        edge_dist: 0.0,
        brush_kind,
    });
    for i in 0..segments {
        let angle = (i as f32 / segments as f32) * std::f32::consts::TAU;
        let (s, c) = angle.sin_cos();
        out_vertices.push(StrokeVertex {
            pos_world: [cx + c * radius, cy + s * radius],
            color,
            edge_dist: 1.0,
            brush_kind,
        });
    }
    for i in 0..segments {
        let next = if i + 1 == segments { 0 } else { i + 1 };
        out_indices.push(base);
        out_indices.push(base + 1 + i as u32);
        out_indices.push(base + 1 + next as u32);
    }
}

fn emit_ribbon_run(
    samples: &[RibbonSample],
    base_color: [f32; 4],
    brush_kind: f32,
    round_caps: bool,
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    if samples.is_empty() {
        return;
    }
    if samples.len() == 1 {
        let s = samples[0];
        let mut c = base_color;
        c[3] *= s.alpha_mul;
        if round_caps {
            emit_disc(s.x, s.y, s.hw, c, brush_kind, 16, out_vertices, out_indices);
        } else {
            let base = out_vertices.len() as u32;
            let hw = s.hw;
            let pts = [
                (s.x - hw, s.y - hw, -1.0_f32),
                (s.x + hw, s.y - hw, 1.0_f32),
                (s.x - hw, s.y + hw, -1.0_f32),
                (s.x + hw, s.y + hw, 1.0_f32),
            ];
            for (px, py, ed) in pts {
                out_vertices.push(StrokeVertex {
                    pos_world: [px, py],
                    color: c,
                    edge_dist: ed,
                    brush_kind,
                });
            }
            out_indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        }
        return;
    }

    if round_caps {
        let first = samples[0];
        let mut start_col = base_color;
        start_col[3] *= first.alpha_mul;
        emit_disc(
            first.x,
            first.y,
            first.hw,
            start_col,
            brush_kind,
            16,
            out_vertices,
            out_indices,
        );
    }

    let n = samples.len();
    let base_idx = out_vertices.len() as u32;
    let mut prev_normal: Option<(f32, f32)> = None;

    for i in 0..n {
        let cur = samples[i];
        let (tx, ty) = if i == 0 {
            (samples[1].x - cur.x, samples[1].y - cur.y)
        } else if i + 1 == n {
            (cur.x - samples[i - 1].x, cur.y - samples[i - 1].y)
        } else {
            let d1x = cur.x - samples[i - 1].x;
            let d1y = cur.y - samples[i - 1].y;
            let len1 = d1x.hypot(d1y).max(1e-5);
            let d2x = samples[i + 1].x - cur.x;
            let d2y = samples[i + 1].y - cur.y;
            let len2 = d2x.hypot(d2y).max(1e-5);
            (d1x / len1 + d2x / len2, d1y / len1 + d2y / len2)
        };

        let t_len = tx.hypot(ty);
        let (mut nx, mut ny) = if t_len > 1e-5 {
            (-ty / t_len, tx / t_len)
        } else {
            let dx = cur.x - samples[i.saturating_sub(1)].x;
            let dy = cur.y - samples[i.saturating_sub(1)].y;
            let len = dx.hypot(dy).max(1e-5);
            (-dy / len, dx / len)
        };

        if !round_caps {
            if let Some((pnx, pny)) = prev_normal {
                if nx * pnx + ny * pny < 0.0 {
                    nx = -nx;
                    ny = -ny;
                }
            }
            prev_normal = Some((nx, ny));
        }

        let mut c = base_color;
        c[3] *= cur.alpha_mul;

        out_vertices.push(StrokeVertex {
            pos_world: [cur.x + nx * cur.hw, cur.y + ny * cur.hw],
            color: c,
            edge_dist: 1.0,
            brush_kind,
        });
        out_vertices.push(StrokeVertex {
            pos_world: [cur.x - nx * cur.hw, cur.y - ny * cur.hw],
            color: c,
            edge_dist: -1.0,
            brush_kind,
        });
    }

    for i in 0..(n - 1) {
        let v0 = base_idx + (i * 2) as u32;
        let v1 = v0 + 1;
        let v2 = v0 + 2;
        let v3 = v0 + 3;
        out_indices.extend_from_slice(&[v0, v1, v2, v2, v1, v3]);
    }

    if round_caps {
        for i in 1..(n - 1) {
            let prev = samples[i - 1];
            let s = samples[i];
            let next = samples[i + 1];
            let d1x = s.x - prev.x;
            let d1y = s.y - prev.y;
            let d2x = next.x - s.x;
            let d2y = next.y - s.y;
            let l1 = d1x.hypot(d1y);
            let l2 = d2x.hypot(d2y);
            // Only fill sharp corner bends with a joint disc so smooth curves don't double-blend AA edges.
            if s.hw > 1.2 && l1 > 1e-3 && l2 > 1e-3 {
                let cos_angle = (d1x * d2x + d1y * d2y) / (l1 * l2);
                if cos_angle < 0.78 {
                    let mut c = base_color;
                    c[3] *= s.alpha_mul;
                    emit_disc(s.x, s.y, s.hw, c, brush_kind, 10, out_vertices, out_indices);
                }
            }
        }

        let last = samples[n - 1];
        let mut end_col = base_color;
        end_col[3] *= last.alpha_mul;
        emit_disc(
            last.x,
            last.y,
            last.hw,
            end_col,
            brush_kind,
            16,
            out_vertices,
            out_indices,
        );
    }
}

fn lerp_sample(a: RibbonSample, b: RibbonSample, t: f32) -> RibbonSample {
    RibbonSample {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        hw: a.hw + (b.hw - a.hw) * t,
        alpha_mul: a.alpha_mul + (b.alpha_mul - a.alpha_mul) * t,
    }
}

/// Tessellates a vector `Stroke` (Solid, Dashed, Dotted, Pen, Pencil, or Highlighter).
pub fn tessellate_stroke(
    stroke: &Stroke,
    page_origin_world: (f32, f32),
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    tessellate_stroke_with_replay(stroke, page_origin_world, None, out_vertices, out_indices);
}

/// Tessellates a vector `Stroke` with optional Note Replay opacity modulation.
pub fn tessellate_stroke_with_replay(
    stroke: &Stroke,
    page_origin_world: (f32, f32),
    replay: Option<&ReplayState>,
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    if stroke.points.is_empty() {
        return;
    }

    let mut base_color = stroke.style.color.to_array();
    base_color[3] *= stroke.style.opacity.clamp(0.0, 1.0);
    let brush_kind = if stroke.style.tool == StrokeTool::Highlighter {
        BRUSH_SOLID
    } else {
        match stroke.style.brush {
            BrushKind::GraphitePencil => BRUSH_PENCIL,
            BrushKind::Charcoal => BRUSH_CHARCOAL,
            BrushKind::Airbrush => BRUSH_AIRBRUSH,
            _ => {
                if stroke.style.tool == StrokeTool::Pencil {
                    BRUSH_PENCIL
                } else {
                    BRUSH_SOLID
                }
            }
        }
    };

    let aa_pad = if brush_kind == BRUSH_SOLID { 0.30 } else { 0.0 };
    let refined_storage;
    let pts: &[StrokePoint] = if stroke.points.len() >= 3 && stroke.shape.is_none() {
        let span_sum: f32 = stroke
            .points
            .windows(2)
            .take(8)
            .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
            .sum();
        let avg_chord = span_sum / (stroke.points.len() - 1).min(8) as f32;
        if avg_chord > 2.0 {
            refined_storage = catmull_rom_subdivide_adaptive(&stroke.points, 1.25);
            &refined_storage
        } else {
            &stroke.points
        }
    } else {
        &stroke.points
    };

    let total_pts = pts.len();
    let mut samples: Vec<RibbonSample> = Vec::with_capacity(total_pts);
    for (idx, pt) in pts.iter().enumerate() {
        let wx = page_origin_world.0 + pt.x;
        let wy = page_origin_world.1 + pt.y;
        if !wx.is_finite() || !wy.is_finite() {
            continue;
        }
        let travel_angle = if total_pts >= 2 {
            let a = &pts[idx.saturating_sub(1)];
            let b = &pts[(idx + 1).min(total_pts - 1)];
            (b.y - a.y).atan2(b.x - a.x)
        } else {
            0.0
        };
        let (hw, mut alpha_mul) = sample_metrics(stroke, pt, idx, total_pts, travel_angle);
        alpha_mul *= point_replay_opacity(pt.audio_time, replay);
        if let Some(prev) = samples.last() {
            if (wx - prev.x).hypot(wy - prev.y) < 0.05 {
                continue;
            }
        }
        samples.push(RibbonSample {
            x: wx,
            y: wy,
            hw: hw + aa_pad,
            alpha_mul,
        });
    }

    if samples.is_empty() {
        return;
    }

    let pattern = if stroke.style.tool == StrokeTool::Pen {
        stroke.style.pattern
    } else {
        StrokePattern::Solid
    };

    let round_caps = stroke.style.tool != StrokeTool::Highlighter;
    match pattern {
        StrokePattern::Solid => {
            emit_ribbon_run(
                &samples,
                base_color,
                brush_kind,
                round_caps,
                out_vertices,
                out_indices,
            );
        }
        StrokePattern::Dashed => {
            if samples.len() == 1 {
                emit_ribbon_run(
                    &samples,
                    base_color,
                    brush_kind,
                    round_caps,
                    out_vertices,
                    out_indices,
                );
                return;
            }
            let dash_len = (stroke.style.width_pt * 3.2).max(8.0);
            let gap_len = (stroke.style.width_pt * 2.2).max(5.0);
            let mut in_dash = true;
            let mut rem = dash_len;
            let mut run = vec![samples[0]];

            for w in samples.windows(2) {
                let mut a = w[0];
                let b = w[1];
                let mut seg_len = (b.x - a.x).hypot(b.y - a.y);
                while seg_len > 1e-4 {
                    if seg_len <= rem {
                        if in_dash {
                            run.push(b);
                        }
                        rem -= seg_len;
                        seg_len = 0.0;
                    } else {
                        let t = rem / seg_len;
                        let split = lerp_sample(a, b, t);
                        if in_dash {
                            run.push(split);
                            emit_ribbon_run(
                                &run,
                                base_color,
                                brush_kind,
                                round_caps,
                                out_vertices,
                                out_indices,
                            );
                            run.clear();
                            in_dash = false;
                            rem = gap_len;
                        } else {
                            in_dash = true;
                            run.push(split);
                            rem = dash_len;
                        }
                        a = split;
                        seg_len -= seg_len * t;
                    }
                }
            }
            if in_dash && !run.is_empty() {
                emit_ribbon_run(
                    &run,
                    base_color,
                    brush_kind,
                    round_caps,
                    out_vertices,
                    out_indices,
                );
            }
        }
        StrokePattern::Dotted => {
            let step = (stroke.style.width_pt * 2.1).max(4.5);
            let mut next_at = 0.0_f32;
            let mut accum = 0.0_f32;

            let s0 = samples[0];
            let mut c0 = base_color;
            c0[3] *= s0.alpha_mul;
            emit_disc(s0.x, s0.y, s0.hw, c0, brush_kind, 10, out_vertices, out_indices);
            next_at += step;

            for w in samples.windows(2) {
                let a = w[0];
                let b = w[1];
                let seg_len = (b.x - a.x).hypot(b.y - a.y);
                if seg_len < 1e-4 {
                    continue;
                }
                while accum + seg_len >= next_at {
                    let t = ((next_at - accum) / seg_len).clamp(0.0, 1.0);
                    let p = lerp_sample(a, b, t);
                    let mut c = base_color;
                    c[3] *= p.alpha_mul;
                    emit_disc(p.x, p.y, p.hw, c, brush_kind, 10, out_vertices, out_indices);
                    next_at += step;
                }
                accum += seg_len;
            }
        }
    }
}

/// Tessellates the interior translucent fill of a closed auto-shape stroke.
pub fn tessellate_shape_fill(
    stroke: &Stroke,
    page_origin_world: (f32, f32),
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    let Some(shape) = &stroke.shape else {
        return;
    };
    let Some(fill) = shape.fill_color else {
        return;
    };
    if !shape.closed || stroke.points.len() < 3 {
        return;
    }

    let color = fill.to_array();
    let pts: Vec<(f32, f32)> = stroke
        .points
        .iter()
        .map(|p| (page_origin_world.0 + p.x, page_origin_world.1 + p.y))
        .collect();
    let n = pts.len();
    let cx = pts.iter().map(|p| p.0).sum::<f32>() / n as f32;
    let cy = pts.iter().map(|p| p.1).sum::<f32>() / n as f32;

    let base = out_vertices.len() as u32;
    out_vertices.push(StrokeVertex {
        pos_world: [cx, cy],
        color,
        edge_dist: 0.0,
        brush_kind: BRUSH_FILL,
    });
    for &(x, y) in &pts {
        out_vertices.push(StrokeVertex {
            pos_world: [x, y],
            color,
            edge_dist: 0.0,
            brush_kind: BRUSH_FILL,
        });
    }
    for i in 0..n {
        let next = (i + 1) % n;
        out_indices.push(base);
        out_indices.push(base + 1 + i as u32);
        out_indices.push(base + 1 + next as u32);
    }
}

/// Tessellates a faint S Pen hover cursor ring (or active eraser radius ring).
pub fn tessellate_hover_reticle(
    world_pos: (f32, f32),
    radius_world: f32,
    tilt_rad: f32,
    orientation_rad: f32,
    eraser_active: bool,
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    let color = if eraser_active {
        [0.92, 0.28, 0.24, 0.72]
    } else {
        [0.14, 0.56, 0.96, 0.65]
    };

    let segments = 24usize;
    let ring_thickness = (radius_world * 0.16).clamp(0.55, 1.4);
    let inner_r = (radius_world - ring_thickness * 0.5).max(0.5);
    let outer_r = radius_world + ring_thickness * 0.5;
    let base = out_vertices.len() as u32;

    for i in 0..segments {
        let angle = (i as f32 / segments as f32) * std::f32::consts::TAU;
        let (s, c) = angle.sin_cos();
        out_vertices.push(StrokeVertex {
            pos_world: [world_pos.0 + c * inner_r, world_pos.1 + s * inner_r],
            color,
            edge_dist: -0.9,
            brush_kind: BRUSH_SOLID,
        });
        out_vertices.push(StrokeVertex {
            pos_world: [world_pos.0 + c * outer_r, world_pos.1 + s * outer_r],
            color,
            edge_dist: 0.9,
            brush_kind: BRUSH_SOLID,
        });
    }

    for i in 0..segments {
        let next = if i + 1 == segments { 0 } else { i + 1 };
        let a0 = base + (i * 2) as u32;
        let a1 = a0 + 1;
        let b0 = base + (next * 2) as u32;
        let b1 = b0 + 1;
        out_indices.extend_from_slice(&[a0, b0, a1, a1, b0, b1]);
    }

    if tilt_rad > 0.08 && !eraser_active {
        let offset = (tilt_rad / std::f32::consts::FRAC_PI_2).clamp(0.0, 1.0) * (outer_r + 3.0);
        let (s, c) = orientation_rad.sin_cos();
        emit_disc(
            world_pos.0 + c * offset,
            world_pos.1 + s * offset,
            (ring_thickness * 0.9).max(0.6),
            color,
            BRUSH_SOLID,
            8,
            out_vertices,
            out_indices,
        );
    }
}

fn emit_line_segment(
    a: (f32, f32),
    b: (f32, f32),
    half_width: f32,
    color_a: [f32; 4],
    color_b: [f32; 4],
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = dx.hypot(dy);
    if len < 1e-4 {
        return;
    }
    let nx = -dy / len * half_width;
    let ny = dx / len * half_width;
    let base = out_vertices.len() as u32;
    out_vertices.push(StrokeVertex {
        pos_world: [a.0 + nx, a.1 + ny],
        color: color_a,
        edge_dist: 1.0,
        brush_kind: BRUSH_SOLID,
    });
    out_vertices.push(StrokeVertex {
        pos_world: [a.0 - nx, a.1 - ny],
        color: color_a,
        edge_dist: -1.0,
        brush_kind: BRUSH_SOLID,
    });
    out_vertices.push(StrokeVertex {
        pos_world: [b.0 + nx, b.1 + ny],
        color: color_b,
        edge_dist: 1.0,
        brush_kind: BRUSH_SOLID,
    });
    out_vertices.push(StrokeVertex {
        pos_world: [b.0 - nx, b.1 - ny],
        color: color_b,
        edge_dist: -1.0,
        brush_kind: BRUSH_SOLID,
    });
    out_indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
}

fn emit_rect_outline(
    rect: core_model::Rect,
    half_width: f32,
    color: [f32; 4],
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    let corners = [
        (rect.min_x, rect.min_y),
        (rect.max_x, rect.min_y),
        (rect.max_x, rect.max_y),
        (rect.min_x, rect.max_y),
    ];
    for i in 0..4 {
        emit_line_segment(
            corners[i],
            corners[(i + 1) % 4],
            half_width,
            color,
            color,
            out_vertices,
            out_indices,
        );
    }
}

/// Tessellates the active Lasso path and selection bounding box + scale/rotate handles.
pub fn tessellate_lasso_overlay(
    active_path: &[(f32, f32)],
    is_rect_mode: bool,
    page_origin: (f32, f32),
    selection_bounds: Option<core_model::Rect>,
    zoom: f32,
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    let inv_z = 1.0 / zoom.max(0.25);
    let line_hw = 1.1 * inv_z;
    let lasso_col = [0.14, 0.48, 0.96, 0.85];

    if active_path.len() >= 2 {
        if is_rect_mode {
            let a = active_path[0];
            let b = *active_path.last().unwrap();
            let rect = core_model::Rect {
                min_x: page_origin.0 + a.0.min(b.0),
                min_y: page_origin.1 + a.1.min(b.1),
                max_x: page_origin.0 + a.0.max(b.0),
                max_y: page_origin.1 + a.1.max(b.1),
            };
            emit_rect_outline(rect, line_hw, lasso_col, out_vertices, out_indices);
        } else {
            for w in active_path.windows(2) {
                emit_line_segment(
                    (page_origin.0 + w[0].0, page_origin.1 + w[0].1),
                    (page_origin.0 + w[1].0, page_origin.1 + w[1].1),
                    line_hw,
                    lasso_col,
                    lasso_col,
                    out_vertices,
                    out_indices,
                );
            }
        }
    }

    if let Some(b) = selection_bounds {
        let world_b = core_model::Rect {
            min_x: page_origin.0 + b.min_x,
            min_y: page_origin.1 + b.min_y,
            max_x: page_origin.0 + b.max_x,
            max_y: page_origin.1 + b.max_y,
        };
        emit_rect_outline(world_b, line_hw, lasso_col, out_vertices, out_indices);

        let handle_r = 4.5 * inv_z;
        for (cx, cy) in [
            (world_b.min_x, world_b.min_y),
            (world_b.max_x, world_b.min_y),
            (world_b.min_x, world_b.max_y),
            (world_b.max_x, world_b.max_y),
        ] {
            emit_disc(cx, cy, handle_r, [1.0, 1.0, 1.0, 1.0], BRUSH_SOLID, 10, out_vertices, out_indices);
            emit_disc(cx, cy, handle_r * 0.72, lasso_col, BRUSH_SOLID, 10, out_vertices, out_indices);
        }

        // Top rotate handle
        let top_mid = ((world_b.min_x + world_b.max_x) * 0.5, world_b.min_y);
        let rot_pos = (top_mid.0, top_mid.1 - ink_engine::ROTATE_HANDLE_OFFSET_PT);
        emit_line_segment(top_mid, rot_pos, line_hw * 0.85, lasso_col, lasso_col, out_vertices, out_indices);
        emit_disc(
            rot_pos.0,
            rot_pos.1,
            handle_r * 1.15,
            [0.98, 0.48, 0.14, 0.95],
            BRUSH_SOLID,
            12,
            out_vertices,
            out_indices,
        );
    }
}

/// Tessellates the non-destructive Laser Pointer dot and fading trail.
pub fn tessellate_laser(
    laser: &ink_engine::LaserState,
    zoom: f32,
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    let rgb = laser.rgb();
    let inv_z = 1.0 / zoom.max(0.25);

    if laser.trail.len() >= 2 {
        for w in laser.trail.windows(2) {
            let a0 = laser.point_alpha(&w[0]);
            let a1 = laser.point_alpha(&w[1]);
            if a0 <= 0.01 && a1 <= 0.01 {
                continue;
            }
            let hw = (2.8 * ((a0 + a1) * 0.5) + 0.5) * inv_z;
            emit_line_segment(
                (w[0].world_x, w[0].world_y),
                (w[1].world_x, w[1].world_y),
                hw,
                [rgb[0], rgb[1], rgb[2], a0 * 0.78],
                [rgb[0], rgb[1], rgb[2], a1 * 0.78],
                out_vertices,
                out_indices,
            );
        }
    }

    if let Some((wx, wy)) = laser.current_pos {
        let outer_r = 9.0 * inv_z;
        let core_r = 3.8 * inv_z;
        emit_disc(wx, wy, outer_r, [rgb[0], rgb[1], rgb[2], 0.30], BRUSH_SOLID, 16, out_vertices, out_indices);
        emit_disc(wx, wy, core_r, [1.0, 0.95, 0.95, 0.98], BRUSH_SOLID, 12, out_vertices, out_indices);
    }
}

/// Tessellates the Zoom Window source box indicator on the main page.
pub fn tessellate_zoom_source_box(
    page_origin: (f32, f32),
    source_rect_pt: core_model::Rect,
    auto_advance_ratio: f32,
    zoom: f32,
    out_vertices: &mut Vec<StrokeVertex>,
    out_indices: &mut Vec<u32>,
) {
    let world_r = core_model::Rect {
        min_x: page_origin.0 + source_rect_pt.min_x,
        min_y: page_origin.1 + source_rect_pt.min_y,
        max_x: page_origin.0 + source_rect_pt.max_x,
        max_y: page_origin.1 + source_rect_pt.max_y,
    };
    let hw = 1.2 / zoom.max(0.25);
    emit_rect_outline(world_r, hw, [0.10, 0.56, 0.96, 0.85], out_vertices, out_indices);

    let adv_x = world_r.min_x + world_r.width() * auto_advance_ratio;
    emit_line_segment(
        (adv_x, world_r.min_y),
        (adv_x, world_r.max_y),
        hw * 0.8,
        [0.98, 0.55, 0.12, 0.72],
        [0.98, 0.55, 0.12, 0.72],
        out_vertices,
        out_indices,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::{ColorRgba, IdGenerator, PenMode, StrokePattern, StrokePoint, StrokeStyle, StrokeTool};

    #[test]
    fn benchmark_50k_stroke_points_tessellation_under_budget() {
        let id_gen = IdGenerator::new(1);
        let mut strokes = Vec::with_capacity(500);
        for s_idx in 0..500usize {
            let mut stroke = Stroke::new(
                id_gen.next_stroke_id(),
                StrokeStyle {
                    tool: if s_idx % 7 == 0 { StrokeTool::Pencil } else { StrokeTool::Pen },
                    pen_mode: PenMode::PressureSensitive,
                    pattern: StrokePattern::Solid,
                    color: ColorRgba::BLACK,
                    width_pt: 2.5,
                    ..StrokeStyle::default()
                },
            );
            let y_base = 40.0 + (s_idx % 40) as f32 * 18.0;
            for p_idx in 0..100usize {
                stroke.push_point(StrokePoint {
                    x: 30.0 + p_idx as f32 * 5.2,
                    y: y_base + (p_idx as f32 * 0.25).sin() * 4.0,
                    pressure: 0.3 + ((p_idx % 10) as f32) * 0.06,
                    tilt: 0.15,
                    orientation: 0.4,
                    timestamp_us: (s_idx * 100 + p_idx) as u64 * 4_000,
                    audio_time: None,
                });
            }
            strokes.push(stroke);
        }

        let total_pts: usize = strokes.iter().map(|s| s.points.len()).sum();
        assert_eq!(total_pts, 50_000);

        let mut verts = Vec::with_capacity(total_pts * 4);
        let mut inds = Vec::with_capacity(total_pts * 6);
        let t0 = std::time::Instant::now();
        for s in &strokes {
            tessellate_stroke(s, (0.0, 0.0), &mut verts, &mut inds);
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!(
            "50,000-point ink tessellation -> {} vertices, {} indices in {:.2} ms",
            verts.len(),
            inds.len(),
            elapsed_ms
        );

        assert!(verts.len() > 100_000);
        assert!(inds.len() > 200_000);
        assert!(elapsed_ms < 500.0, "tessellation too slow: {elapsed_ms:.2} ms");
    }

    #[test]
    fn cut_ends_do_not_taper_art_brush_width() {
        let id_gen = IdGenerator::new(1);
        let style = StrokeStyle {
            tool: StrokeTool::Pen,
            brush: BrushKind::GPen,
            note_brush: false,
            pen_mode: PenMode::Fixed,
            pattern: StrokePattern::Solid,
            color: ColorRgba::BLACK,
            width_pt: 10.0,
            ..StrokeStyle::default()
        };
        let mut pts = Vec::new();
        for i in 0..20 {
            pts.push(StrokePoint {
                x: i as f32 * 5.0,
                y: 20.0,
                pressure: 0.7,
                tilt: 0.0,
                orientation: 0.0,
                timestamp_us: i as u64 * 1000,
                audio_time: None,
            });
        }
        let mut stroke = Stroke::from_points(id_gen.next_stroke_id(), style, pts, None);
        stroke.cut_end = true;

        let total = stroke.points.len();
        let (hw_start, _) = sample_metrics(&stroke, &stroke.points[0], 0, total, 0.0);
        let (hw_mid, _) = sample_metrics(&stroke, &stroke.points[total / 2], total / 2, total, 0.0);
        let (hw_cut_end, _) = sample_metrics(&stroke, &stroke.points[total - 1], total - 1, total, 0.0);

        // Un-cut start tapers down (~0.22 * base), while cut end stays at full width (~1.0 * base).
        assert!(hw_start < hw_mid * 0.5, "start should still taper: {hw_start} vs {hw_mid}");
        assert!((hw_cut_end - hw_mid).abs() < 1e-4, "cut end must not taper: {hw_cut_end} vs {hw_mid}");
    }
}
