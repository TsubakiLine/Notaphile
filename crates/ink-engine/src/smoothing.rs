use core_model::StrokePoint;

#[derive(Clone, Debug, Default)]
struct LowPassFilter {
    initialized: bool,
    y: f32,
}

impl LowPassFilter {
    const fn new() -> Self {
        Self {
            initialized: false,
            y: 0.0,
        }
    }

    fn reset(&mut self) {
        self.initialized = false;
        self.y = 0.0;
    }

    fn filter(&mut self, value: f32, alpha: f32) -> f32 {
        if !self.initialized {
            self.initialized = true;
            self.y = value;
        } else {
            self.y = alpha * value + (1.0 - alpha) * self.y;
        }
        self.y
    }

    fn last(&self) -> f32 {
        self.y
    }
}

fn smoothing_factor(dt_s: f32, cutoff_hz: f32) -> f32 {
    let r = std::f32::consts::TAU * cutoff_hz * dt_s;
    r / (r + 1.0)
}

/// 1D One Euro Filter balancing jitter reduction at low speeds and low lag at high speeds.
#[derive(Clone, Debug)]
pub struct OneEuroFilter1D {
    pub min_cutoff: f32,
    pub beta: f32,
    pub d_cutoff: f32,
    x: LowPassFilter,
    dx: LowPassFilter,
    prev_t_us: Option<u64>,
}

impl OneEuroFilter1D {
    pub const fn new(min_cutoff: f32, beta: f32, d_cutoff: f32) -> Self {
        Self {
            min_cutoff,
            beta,
            d_cutoff,
            x: LowPassFilter::new(),
            dx: LowPassFilter::new(),
            prev_t_us: None,
        }
    }

    pub fn reset(&mut self) {
        self.x.reset();
        self.dx.reset();
        self.prev_t_us = None;
    }

    pub fn filter(&mut self, value: f32, timestamp_us: u64) -> f32 {
        let Some(prev_t) = self.prev_t_us else {
            self.prev_t_us = Some(timestamp_us);
            return self.x.filter(value, 1.0);
        };
        let dt_s = ((timestamp_us.saturating_sub(prev_t)) as f32 * 1e-6).clamp(1e-4, 0.25);
        self.prev_t_us = Some(timestamp_us);

        let d_value = (value - self.x.last()) / dt_s;
        let alpha_d = smoothing_factor(dt_s, self.d_cutoff);
        let edx = self.dx.filter(d_value, alpha_d);

        let cutoff = self.min_cutoff + self.beta * edx.abs();
        let alpha = smoothing_factor(dt_s, cutoff);
        self.x.filter(value, alpha)
    }
}

/// 2D One Euro Filter for stylus XY coordinates.
#[derive(Clone, Debug)]
pub struct OneEuroFilter2D {
    fx: OneEuroFilter1D,
    fy: OneEuroFilter1D,
}

impl Default for OneEuroFilter2D {
    fn default() -> Self {
        Self::new(1.8, 0.06, 1.0)
    }
}

impl OneEuroFilter2D {
    pub const fn new(min_cutoff: f32, beta: f32, d_cutoff: f32) -> Self {
        Self {
            fx: OneEuroFilter1D::new(min_cutoff, beta, d_cutoff),
            fy: OneEuroFilter1D::new(min_cutoff, beta, d_cutoff),
        }
    }

    pub fn reset(&mut self) {
        self.fx.reset();
        self.fy.reset();
    }

    pub fn filter(&mut self, x: f32, y: f32, timestamp_us: u64) -> (f32, f32) {
        (
            self.fx.filter(x, timestamp_us),
            self.fy.filter(y, timestamp_us),
        )
    }
}

/// Per-stroke real-time input smoother combining CSP-style stabilization (`0..=100`),
/// One Euro XY filtering, and gentle pressure smoothing.
#[derive(Clone, Debug)]
pub struct StrokeSmoother {
    xy: OneEuroFilter2D,
    pressure_lp: LowPassFilter,
    smoothing: u8,
    note_brush_mode: bool,
    trail_x: Option<f32>,
    trail_y: Option<f32>,
}

impl Default for StrokeSmoother {
    fn default() -> Self {
        let mut s = Self {
            xy: OneEuroFilter2D::default(),
            pressure_lp: LowPassFilter::new(),
            smoothing: 25,
            note_brush_mode: false,
            trail_x: None,
            trail_y: None,
        };
        s.set_smoothing(25);
        s
    }
}

impl StrokeSmoother {
    /// Tunes real-time stabilization strength (`0` = raw pass-through, `100` = maximum stabilization).
    pub fn set_smoothing(&mut self, level: u8) {
        self.smoothing = level.min(100);
        let t = self.smoothing as f32 / 100.0;
        let (min_cutoff, beta) = if self.note_brush_mode {
            (
                1.65 * (1.0 - t) + 0.22 * t,
                0.045 * (1.0 - t) + 0.003 * t,
            )
        } else {
            (
                6.0 * (1.0 - t) + 0.35 * t,
                0.14 * (1.0 - t) + 0.004 * t,
            )
        };
        self.xy = OneEuroFilter2D::new(min_cutoff, beta, 1.0);
    }

    pub fn set_note_brush(&mut self, enabled: bool) {
        self.note_brush_mode = enabled;
    }

    pub fn smoothing(&self) -> u8 {
        self.smoothing
    }

    pub fn reset(&mut self) {
        self.xy.reset();
        self.pressure_lp.reset();
        self.trail_x = None;
        self.trail_y = None;
    }

    pub fn filter_point(&mut self, pt: StrokePoint) -> StrokePoint {
        if self.smoothing == 0 {
            return pt;
        }
        let (mut sx, mut sy) = self.xy.filter(pt.x, pt.y, pt.timestamp_us);
        if !self.note_brush_mode && self.smoothing >= 40 {
            let stab_t = ((self.smoothing - 35) as f32 / 65.0).clamp(0.0, 1.0);
            let alpha = 1.0 - stab_t * 0.62;
            if let (Some(tx), Some(ty)) = (self.trail_x, self.trail_y) {
                sx = alpha * sx + (1.0 - alpha) * tx;
                sy = alpha * sy + (1.0 - alpha) * ty;
            }
        }
        self.trail_x = Some(sx);
        self.trail_y = Some(sy);
        let sp = self.pressure_lp.filter(pt.pressure, 0.45);
        StrokePoint {
            x: sx,
            y: sy,
            pressure: sp.clamp(0.02, 1.0),
            ..pt
        }
    }
}

/// Applies corner-cutting Chaikin smoothing passes while keeping exact start & end anchors.
pub fn chaikin_smooth(points: &[StrokePoint], passes: usize) -> Vec<StrokePoint> {
    if points.len() <= 2 || passes == 0 {
        return points.to_vec();
    }
    let mut cur = points.to_vec();
    for _ in 0..passes {
        if cur.len() <= 2 {
            break;
        }
        let mut next = Vec::with_capacity(cur.len() * 2);
        next.push(cur[0]);
        for i in 0..(cur.len() - 1) {
            let a = &cur[i];
            let b = &cur[i + 1];
            next.push(lerp_point(a, b, 0.25));
            next.push(lerp_point(a, b, 0.75));
        }
        next.push(*cur.last().unwrap());
        cur = next;
    }
    cur
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_point(a: &StrokePoint, b: &StrokePoint, t: f32) -> StrokePoint {
    StrokePoint {
        x: lerp(a.x, b.x, t),
        y: lerp(a.y, b.y, t),
        pressure: lerp(a.pressure, b.pressure, t),
        tilt: lerp(a.tilt, b.tilt, t),
        orientation: lerp(a.orientation, b.orientation, t),
        timestamp_us: (a.timestamp_us as f64
            + (b.timestamp_us as f64 - a.timestamp_us as f64) * t as f64)
            .round() as u64,
        audio_time: if t < 0.5 { a.audio_time } else { b.audio_time },
    }
}

fn centripetal_knot_dt(a: &StrokePoint, b: &StrokePoint) -> f32 {
    let dist = (b.x - a.x).hypot(b.y - a.y);
    dist.sqrt().max(1e-3)
}

fn catmull_rom_eval(
    p0: &StrokePoint,
    p1: &StrokePoint,
    p2: &StrokePoint,
    p3: &StrokePoint,
    u: f32,
) -> StrokePoint {
    let dt0 = centripetal_knot_dt(p0, p1);
    let dt1 = centripetal_knot_dt(p1, p2);
    let dt2 = centripetal_knot_dt(p2, p3);

    let t0 = 0.0_f32;
    let t1 = t0 + dt0;
    let t2 = t1 + dt1;
    let t3 = t2 + dt2;
    let t = lerp(t1, t2, u);

    let blend = |va: f32, vb: f32, ta: f32, tb: f32| -> f32 {
        let denom = (tb - ta).max(1e-5);
        ((tb - t) * va + (t - ta) * vb) / denom
    };

    let a1x = blend(p0.x, p1.x, t0, t1);
    let a1y = blend(p0.y, p1.y, t0, t1);
    let a2x = blend(p1.x, p2.x, t1, t2);
    let a2y = blend(p1.y, p2.y, t1, t2);
    let a3x = blend(p2.x, p3.x, t2, t3);
    let a3y = blend(p2.y, p3.y, t2, t3);

    let b1x = blend(a1x, a2x, t0, t2);
    let b1y = blend(a1y, a2y, t0, t2);
    let b2x = blend(a2x, a3x, t1, t3);
    let b2y = blend(a2y, a3y, t1, t3);

    let cx = blend(b1x, b2x, t1, t2);
    let cy = blend(b1y, b2y, t1, t2);

    let mut base = lerp_point(p1, p2, u);
    if cx.is_finite() && cy.is_finite() {
        base.x = cx;
        base.y = cy;
    }
    base
}

/// Subdivides a polyline using centripetal Catmull-Rom splines (alpha = 0.5),
/// eliminating cusps and loops while preserving start/end points exactly.
pub fn catmull_rom_subdivide(points: &[StrokePoint], segments_per_span: usize) -> Vec<StrokePoint> {
    if points.len() <= 2 || segments_per_span <= 1 {
        return points.to_vec();
    }

    let n = points.len();
    let mut out = Vec::with_capacity((n - 1) * segments_per_span + 1);
    out.push(points[0]);

    for i in 0..(n - 1) {
        let p0 = if i == 0 { &points[0] } else { &points[i - 1] };
        let p1 = &points[i];
        let p2 = &points[i + 1];
        let p3 = if i + 2 >= n {
            &points[n - 1]
        } else {
            &points[i + 2]
        };

        for s in 1..=segments_per_span {
            let u = s as f32 / segments_per_span as f32;
            if s == segments_per_span {
                out.push(*p2);
            } else {
                out.push(catmull_rom_eval(p0, p1, p2, p3, u));
            }
        }
    }

    out
}

/// Adaptively subdivides a polyline with centripetal Catmull-Rom splines so every span's
/// chord length stays at or below `max_step_pt` (clamped between 2 and 18 subdivisions per span).
pub fn catmull_rom_subdivide_adaptive(points: &[StrokePoint], max_step_pt: f32) -> Vec<StrokePoint> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let step = max_step_pt.max(0.25);
    let n = points.len();
    let mut out = Vec::with_capacity(n * 4);
    out.push(points[0]);

    for i in 0..(n - 1) {
        let p0 = if i == 0 { &points[0] } else { &points[i - 1] };
        let p1 = &points[i];
        let p2 = &points[i + 1];
        let p3 = if i + 2 >= n {
            &points[n - 1]
        } else {
            &points[i + 2]
        };

        let chord = (p2.x - p1.x).hypot(p2.y - p1.y);
        let segs = (chord / step).ceil().clamp(2.0, 18.0) as usize;
        for s in 1..=segs {
            let u = s as f32 / segs as f32;
            if s == segs {
                out.push(*p2);
            } else {
                out.push(catmull_rom_eval(p0, p1, p2, p3, u));
            }
        }
    }

    out
}

/// Evaluates a quadratic Bézier point `(1-t)^2 * a + 2(1-t)t * b + t^2 * c` across all stroke attributes.
fn quad_bezier_point(a: &StrokePoint, b: &StrokePoint, c: &StrokePoint, t: f32) -> StrokePoint {
    let omt = 1.0 - t;
    let w0 = omt * omt;
    let w1 = 2.0 * omt * t;
    let w2 = t * t;
    let ts = (a.timestamp_us as f64 * w0 as f64
        + b.timestamp_us as f64 * w1 as f64
        + c.timestamp_us as f64 * w2 as f64)
        .round() as u64;
    StrokePoint {
        x: a.x * w0 + b.x * w1 + c.x * w2,
        y: a.y * w0 + b.y * w1 + c.y * w2,
        pressure: (a.pressure * w0 + b.pressure * w1 + c.pressure * w2).clamp(0.02, 1.0),
        tilt: a.tilt * w0 + b.tilt * w1 + c.tilt * w2,
        orientation: a.orientation * w0 + b.orientation * w1 + c.orientation * w2,
        timestamp_us: ts,
        audio_time: if t < 0.5 { a.audio_time } else { c.audio_time },
    }
}

/// Notability-style C1-continuous midpoint quadratic Bézier curve fitting.
/// Fits quadratic Bézier spans between consecutive edge midpoints `(P_{i-1}+P_i)/2 -> P_i -> (P_i+P_{i+1})/2`,
/// eliminating polygonal corners and overshoot on fast cursive loops.
pub fn midpoint_quadratic_subdivide(points: &[StrokePoint], max_step_pt: f32) -> Vec<StrokePoint> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let step = max_step_pt.max(0.25);
    let n = points.len();
    let mut out = Vec::with_capacity(n * 5);
    out.push(points[0]);

    // First half-span from P_0 to midpoint(P_0, P_1)
    let first_mid = lerp_point(&points[0], &points[1], 0.5);
    let first_len = (first_mid.x - points[0].x).hypot(first_mid.y - points[0].y);
    let first_segs = (first_len / step).ceil().clamp(2.0, 12.0) as usize;
    for s in 1..=first_segs {
        let t = s as f32 / first_segs as f32;
        out.push(lerp_point(&points[0], &first_mid, t));
    }

    // Interior quadratic Bézier spans: M_{i-1} -> P_i (ctrl) -> M_i
    for i in 1..(n - 1) {
        let m_prev = lerp_point(&points[i - 1], &points[i], 0.5);
        let ctrl = &points[i];
        let m_next = lerp_point(&points[i], &points[i + 1], 0.5);
        let approx_len = (ctrl.x - m_prev.x).hypot(ctrl.y - m_prev.y)
            + (m_next.x - ctrl.x).hypot(m_next.y - ctrl.y);
        let segs = (approx_len / step).ceil().clamp(3.0, 24.0) as usize;
        for s in 1..=segs {
            let t = s as f32 / segs as f32;
            if s == segs {
                out.push(m_next);
            } else {
                out.push(quad_bezier_point(&m_prev, ctrl, &m_next, t));
            }
        }
    }

    // Final half-span from midpoint(P_{n-2}, P_{n-1}) to P_{n-1}
    let last_mid = lerp_point(&points[n - 2], &points[n - 1], 0.5);
    let last_len = (points[n - 1].x - last_mid.x).hypot(points[n - 1].y - last_mid.y);
    let last_segs = (last_len / step).ceil().clamp(2.0, 12.0) as usize;
    for s in 1..=last_segs {
        let t = s as f32 / last_segs as f32;
        if s == last_segs {
            out.push(points[n - 1]);
        } else {
            out.push(lerp_point(&last_mid, &points[n - 1], t));
        }
    }

    out
}

/// Applies a zero-phase forward+backward exponential low-pass filter to stroke pressures
/// so width transitions stay completely smooth without lag.
pub fn smooth_pressure_envelope(points: &mut [StrokePoint]) {
    let n = points.len();
    if n < 3 {
        return;
    }
    let alpha = 0.34_f32;
    let mut fwd = vec![0.0_f32; n];
    fwd[0] = points[0].pressure;
    for i in 1..n {
        fwd[i] = alpha * points[i].pressure + (1.0 - alpha) * fwd[i - 1];
    }
    let mut prev = fwd[n - 1];
    points[n - 1].pressure = prev.clamp(0.02, 1.0);
    for i in (0..(n - 1)).rev() {
        prev = alpha * fwd[i] + (1.0 - alpha) * prev;
        points[i].pressure = prev.clamp(0.02, 1.0);
    }
}

/// Removes high-frequency digitizer micro-jitter by dropping intermediate samples
/// closer than `min_dist_pt` to the previous kept vertex while preserving start & end points.
pub fn resample_min_distance(points: &[StrokePoint], min_dist_pt: f32) -> Vec<StrokePoint> {
    if points.len() <= 2 || min_dist_pt <= 0.05 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(points.len());
    out.push(points[0]);
    let mut last = points[0];
    let last_idx = points.len() - 1;
    for pt in &points[1..last_idx] {
        if (pt.x - last.x).hypot(pt.y - last.y) >= min_dist_pt {
            out.push(*pt);
            last = *pt;
        }
    }
    out.push(points[last_idx]);
    out
}

/// Applies a `[0.25, 0.50, 0.25]` binomial rounding filter while pinning exact start & end points.
pub fn binomial_rounding_filter(points: &[StrokePoint], passes: usize) -> Vec<StrokePoint> {
    if points.len() <= 2 || passes == 0 {
        return points.to_vec();
    }
    let mut cur = points.to_vec();
    for _ in 0..passes {
        let mut next = Vec::with_capacity(cur.len());
        next.push(cur[0]);
        for i in 1..(cur.len() - 1) {
            let a = &cur[i - 1];
            let b = &cur[i];
            let c = &cur[i + 1];
            next.push(StrokePoint {
                x: 0.25 * a.x + 0.5 * b.x + 0.25 * c.x,
                y: 0.25 * a.y + 0.5 * b.y + 0.25 * c.y,
                pressure: (0.25 * a.pressure + 0.5 * b.pressure + 0.25 * c.pressure).clamp(0.02, 1.0),
                tilt: 0.25 * a.tilt + 0.5 * b.tilt + 0.25 * c.tilt,
                orientation: b.orientation,
                timestamp_us: b.timestamp_us,
                audio_time: b.audio_time,
            });
        }
        next.push(*cur.last().unwrap());
        cur = next;
    }
    cur
}

pub const MAX_SUBDIVIDED_STROKE_POINTS: usize = 2048;

/// Multi-stage Notability-grade rounding & curve-fitting pipeline for the Note Brush:
/// distance decimation -> binomial rounding -> Chaikin corner-cutting -> midpoint quadratic Bézier -> pressure envelope.
pub fn smooth_note_brush_points(points: &[StrokePoint], level: u8) -> Vec<StrokePoint> {
    if points.len() < 3 || points.len() >= MAX_SUBDIVIDED_STROKE_POINTS {
        return points.to_vec();
    }
    let t = (level.min(100) as f32) / 100.0;
    let min_dist = 0.4 + 2.4 * t;
    let decimated = resample_min_distance(points, min_dist);
    let round_passes = if level >= 70 {
        3
    } else if level >= 30 {
        2
    } else if level > 0 {
        1
    } else {
        0
    };
    let rounded = binomial_rounding_filter(&decimated, round_passes);
    let chaikin_passes = if rounded.len() * 4 >= MAX_SUBDIVIDED_STROKE_POINTS {
        0
    } else if level >= 50 && rounded.len() * 8 < MAX_SUBDIVIDED_STROKE_POINTS {
        2
    } else if level >= 15 {
        1
    } else {
        0
    };
    let chaikined = chaikin_smooth(&rounded, chaikin_passes);
    let mut subdivided = if chaikined.len() >= MAX_SUBDIVIDED_STROKE_POINTS / 2 {
        chaikined
    } else {
        midpoint_quadratic_subdivide(&chaikined, 0.45)
    };
    smooth_pressure_envelope(&mut subdivided);
    subdivided
}
