use crate::color::ColorRgba;
use crate::id::{GroupId, RecordingId, StrokeId};
use serde::{Deserialize, Serialize};

/// Axis-aligned bounding box in page-local or world coordinates.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl Rect {
    /// An empty/invalid bounding box ready to be expanded with points.
    pub const fn empty() -> Self {
        Self {
            min_x: f32::INFINITY,
            min_y: f32::INFINITY,
            max_x: f32::NEG_INFINITY,
            max_y: f32::NEG_INFINITY,
        }
    }

    pub const fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            min_x: x,
            min_y: y,
            max_x: x + w,
            max_y: y + h,
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.min_x > self.max_x || self.min_y > self.max_y
    }

    pub fn expand_point(&mut self, x: f32, y: f32, padding: f32) {
        let p = padding.max(0.0);
        self.min_x = self.min_x.min(x - p);
        self.min_y = self.min_y.min(y - p);
        self.max_x = self.max_x.max(x + p);
        self.max_y = self.max_y.max(y + p);
    }

    pub const fn intersects(&self, other: &Self) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }

    pub const fn contains_point(&self, x: f32, y: f32) -> bool {
        !self.is_empty() && x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }

    pub fn width(&self) -> f32 {
        if self.is_empty() {
            0.0
        } else {
            self.max_x - self.min_x
        }
    }

    pub fn height(&self) -> f32 {
        if self.is_empty() {
            0.0
        } else {
            self.max_y - self.min_y
        }
    }
}

/// Kind of digital ink tool that produced a stroke.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StrokeTool {
    #[default]
    Pen,
    Pencil,
    Highlighter,
}

/// Pressure response mode for pens.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PenMode {
    Fixed,
    #[default]
    PressureSensitive,
}

/// Dash/dot pattern for pen strokes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StrokePattern {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

/// Binding between a stroke sample and an active audio recording timeline.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AudioTimestamp {
    pub recording_id: RecordingId,
    pub timestamp_ms: u64,
}

/// A single sampled point along an ink stroke in page-local logical points.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokePoint {
    pub x: f32,
    pub y: f32,
    /// Normalized stylus pressure (`0.0..=1.0`).
    pub pressure: f32,
    /// Stylus tilt angle in radians (`0.0` = perpendicular to glass).
    pub tilt: f32,
    /// Stylus azimuth orientation in radians (`-pi..=pi`).
    pub orientation: f32,
    /// Monotonic event timestamp in microseconds.
    pub timestamp_us: u64,
    /// Optional audio recording timeline anchor.
    pub audio_time: Option<AudioTimestamp>,
}

/// Clip Studio Paint-inspired sub-tool art & technical brush presets.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BrushKind {
    #[default]
    GelPen,
    TechnicalPen,
    GPen,
    Calligraphy,
    InkBrush,
    GraphitePencil,
    Charcoal,
    Airbrush,
}

impl BrushKind {
    pub const ALL: [Self; 8] = [
        Self::GelPen,
        Self::TechnicalPen,
        Self::GPen,
        Self::Calligraphy,
        Self::InkBrush,
        Self::GraphitePencil,
        Self::Charcoal,
        Self::Airbrush,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::GelPen => "Gel Pen",
            Self::TechnicalPen => "Technical Pen",
            Self::GPen => "G-Pen",
            Self::Calligraphy => "Calligraphy",
            Self::InkBrush => "Brush Pen",
            Self::GraphitePencil => "Real Pencil",
            Self::Charcoal => "Charcoal",
            Self::Airbrush => "Airbrush",
        }
    }

    pub const fn default_width_pt(self) -> f32 {
        match self {
            Self::GelPen => 2.5,
            Self::TechnicalPen => 1.5,
            Self::GPen => 3.6,
            Self::Calligraphy => 6.0,
            Self::InkBrush => 8.0,
            Self::GraphitePencil => 3.2,
            Self::Charcoal => 10.0,
            Self::Airbrush => 22.0,
        }
    }

    pub const fn default_smoothing(self) -> u8 {
        match self {
            Self::GelPen => 30,
            Self::TechnicalPen => 45,
            Self::GPen => 35,
            Self::Calligraphy => 40,
            Self::InkBrush => 25,
            Self::GraphitePencil => 12,
            Self::Charcoal => 10,
            Self::Airbrush => 20,
        }
    }

    pub const fn default_opacity(self) -> f32 {
        match self {
            Self::GraphitePencil => 0.85,
            Self::Charcoal => 0.78,
            Self::Airbrush => 0.35,
            _ => 1.0,
        }
    }

    pub const fn default_pen_mode(self) -> PenMode {
        match self {
            Self::TechnicalPen => PenMode::Fixed,
            _ => PenMode::PressureSensitive,
        }
    }

    pub const fn default_tool(self) -> StrokeTool {
        match self {
            Self::GraphitePencil | Self::Charcoal => StrokeTool::Pencil,
            _ => StrokeTool::Pen,
        }
    }
}

/// Stylus pressure response presets.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PressureCurvePreset {
    #[default]
    Linear,
    Soft,
    Firm,
    SCurve,
    Custom,
}

impl PressureCurvePreset {
    pub const ALL: [Self; 5] = [
        Self::Linear,
        Self::Soft,
        Self::Firm,
        Self::SCurve,
        Self::Custom,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Soft => "Soft",
            Self::Firm => "Firm",
            Self::SCurve => "S-Curve",
            Self::Custom => "Custom",
        }
    }
}

/// Maps normalized hardware S Pen pressure (`0.0..=1.0`) to brush thickness/opacity curve.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PressureCurve {
    pub preset: PressureCurvePreset,
    pub gamma: f32,
    pub min_output: f32,
    pub max_output: f32,
}

impl Default for PressureCurve {
    fn default() -> Self {
        Self::from_preset(PressureCurvePreset::Linear)
    }
}

impl PressureCurve {
    pub const fn from_preset(preset: PressureCurvePreset) -> Self {
        match preset {
            PressureCurvePreset::Linear => Self {
                preset,
                gamma: 1.0,
                min_output: 0.0,
                max_output: 1.0,
            },
            PressureCurvePreset::Soft => Self {
                preset,
                gamma: 0.55,
                min_output: 0.05,
                max_output: 1.0,
            },
            PressureCurvePreset::Firm => Self {
                preset,
                gamma: 1.85,
                min_output: 0.0,
                max_output: 1.0,
            },
            PressureCurvePreset::SCurve => Self {
                preset,
                gamma: 1.0,
                min_output: 0.0,
                max_output: 1.0,
            },
            PressureCurvePreset::Custom => Self {
                preset,
                gamma: 1.0,
                min_output: 0.0,
                max_output: 1.0,
            },
        }
    }

    /// Evaluates the mapped pressure (`0.02..=1.0`) for hardware pressure `raw` in `0.0..=1.0`.
    pub fn evaluate(&self, raw: f32) -> f32 {
        let t = raw.clamp(0.0, 1.0);
        let curved = if self.preset == PressureCurvePreset::SCurve {
            t * t * (3.0 - 2.0 * t)
        } else {
            t.powf(self.gamma.clamp(0.2, 3.5))
        };
        let min_o = self.min_output.clamp(0.0, 0.8);
        let max_o = self.max_output.clamp(min_o + 0.05, 1.0);
        (min_o + (max_o - min_o) * curved).clamp(0.02, 1.0)
    }
}

/// Visual styling properties of a stroke.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokeStyle {
    pub tool: StrokeTool,
    #[serde(default)]
    pub brush: BrushKind,
    /// When true, uses the ultra-smooth Notability-style Note Brush instead of CSP Art Brushes.
    #[serde(default)]
    pub note_brush: bool,
    pub pen_mode: PenMode,
    pub pattern: StrokePattern,
    pub color: ColorRgba,
    /// Base stroke width in logical points.
    pub width_pt: f32,
    /// Multiplier opacity (`0.0..=1.0`).
    pub opacity: f32,
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            tool: StrokeTool::Pen,
            brush: BrushKind::GelPen,
            note_brush: false,
            pen_mode: PenMode::PressureSensitive,
            pattern: StrokePattern::Solid,
            color: ColorRgba::BLACK,
            width_pt: 2.5,
            opacity: 1.0,
        }
    }
}

/// Geometric shape classification for auto-snapped strokes.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShapeKind {
    Line,
    Arrow,
    Circle,
    Ellipse,
    Triangle,
    Rectangle,
    Polygon,
}

/// Metadata for an auto-snapped geometric vector shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeMeta {
    pub kind: ShapeKind,
    pub closed: bool,
    pub fill_color: Option<ColorRgba>,
    /// Key control points in page-local coordinates (endpoints / corners / center+radii).
    pub control_points: Vec<(f32, f32)>,
}

/// A complete vector ink stroke belonging to a single page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub id: StrokeId,
    pub style: StrokeStyle,
    pub points: Vec<StrokePoint>,
    pub bounds: Rect,
    #[serde(default)]
    pub shape: Option<ShapeMeta>,
    #[serde(default)]
    pub group_id: Option<GroupId>,
    /// True if the start of this stroke was cut by the eraser (disables entry taper).
    #[serde(default)]
    pub cut_start: bool,
    /// True if the end of this stroke was cut by the eraser (disables exit taper).
    #[serde(default)]
    pub cut_end: bool,
    /// Optional sticky note ID if this stroke was drawn onto a sticky note and moves with it.
    #[serde(default)]
    pub sticky_id: Option<crate::id::StickyNoteId>,
}

impl Stroke {
    pub fn new(id: StrokeId, style: StrokeStyle) -> Self {
        Self {
            id,
            style,
            points: Vec::with_capacity(64),
            bounds: Rect::empty(),
            shape: None,
            group_id: None,
            cut_start: false,
            cut_end: false,
            sticky_id: None,
        }
    }

    pub fn from_points(
        id: StrokeId,
        style: StrokeStyle,
        points: Vec<StrokePoint>,
        shape: Option<ShapeMeta>,
    ) -> Self {
        let mut s = Self {
            id,
            style,
            points,
            bounds: Rect::empty(),
            shape,
            group_id: None,
            cut_start: false,
            cut_end: false,
            sticky_id: None,
        };
        s.recompute_bounds();
        s
    }

    /// Recomputes `bounds` from all current points and stroke width.
    pub fn recompute_bounds(&mut self) {
        self.bounds = Rect::empty();
        let pad = self.style.width_pt * 1.1 + 1.5;
        for pt in &self.points {
            self.bounds.expand_point(pt.x, pt.y, pad);
        }
    }

    /// Appends a point and expands the stroke bounding box by its maximum half-width.
    pub fn push_point(&mut self, point: StrokePoint) {
        let pad = self.style.width_pt * 1.1 + 1.5;
        self.bounds.expand_point(point.x, point.y, pad);
        self.points.push(point);
    }
}
