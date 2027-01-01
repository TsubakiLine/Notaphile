use crate::color::ColorRgba;
use crate::id::{CanvasEdgeId, CanvasNodeId, NoteId};
use crate::media::{FontFamily, ListStyle, TextAlign};
use crate::stroke::Rect;
use serde::{Deserialize, Serialize};

/// Default Obsidian Canvas grid step in world points (matches `GridSpacing::Medium`).
pub const CANVAS_GRID_STEP: f32 = 20.0;

/// Rounds `value` to the nearest multiple of `step`.
/// Returns `value` unchanged if `step <= 0.0` or `!step.is_finite()`.
pub fn snap_to_grid(value: f32, step: f32) -> f32 {
    if step <= 0.0 || !step.is_finite() {
        return value;
    }
    (value / step).round() * step
}

/// Obsidian-style accent color for canvas cards, groups, and connecting edges.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CanvasColor {
    #[default]
    Default,
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Purple,
}

impl CanvasColor {
    pub const ALL: [Self; 7] = [
        Self::Default,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Purple,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "Neutral",
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Cyan => "Cyan",
            Self::Purple => "Purple",
        }
    }

    pub const fn accent_rgba8(self) -> [u8; 4] {
        match self {
            Self::Default => [128, 138, 156, 255],
            Self::Red => [232, 78, 78, 255],
            Self::Orange => [238, 140, 52, 255],
            Self::Yellow => [226, 188, 52, 255],
            Self::Green => [62, 188, 118, 255],
            Self::Cyan => [54, 178, 212, 255],
            Self::Purple => [158, 108, 240, 255],
        }
    }

    pub fn accent_color(self) -> ColorRgba {
        let [r, g, b, a] = self.accent_rgba8();
        ColorRgba::from_rgba8(r, g, b, a)
    }
}

/// Which side of a canvas node an edge attaches to.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CanvasSide {
    Top,
    #[default]
    Right,
    Bottom,
    Left,
}

impl CanvasSide {
    pub const ALL: [Self; 4] = [Self::Top, Self::Right, Self::Bottom, Self::Left];

    /// Anchor point on `rect` in world/page coordinates.
    pub fn anchor_point(self, rect: Rect) -> (f32, f32) {
        let cx = (rect.min_x + rect.max_x) * 0.5;
        let cy = (rect.min_y + rect.max_y) * 0.5;
        match self {
            Self::Top => (cx, rect.min_y),
            Self::Right => (rect.max_x, cy),
            Self::Bottom => (cx, rect.max_y),
            Self::Left => (rect.min_x, cy),
        }
    }

    /// Outward unit normal vector for smooth cubic Bezier control points.
    pub const fn outward_normal(self) -> (f32, f32) {
        match self {
            Self::Top => (0.0, -1.0),
            Self::Right => (1.0, 0.0),
            Self::Bottom => (0.0, 1.0),
            Self::Left => (-1.0, 0.0),
        }
    }
}

/// Rich text styling for Obsidian-style canvas cards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardTextStyle {
    /// Text color override (`None` uses the theme's default primary text color).
    pub color: Option<ColorRgba>,
    /// Optional highlight background color behind card text.
    pub highlight: Option<ColorRgba>,
    pub font_size_pt: f32,
    pub font_family: FontFamily,
    pub align: TextAlign,
    pub list_style: ListStyle,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// Per-line checked state when `list_style == ListStyle::Checklist`.
    pub checklist_states: Vec<bool>,
}

impl CardTextStyle {
    pub fn toggle_checklist_line(&mut self, line: usize) {
        if self.checklist_states.len() <= line {
            self.checklist_states.resize(line + 1, false);
        }
        self.checklist_states[line] = !self.checklist_states[line];
    }
}

impl Default for CardTextStyle {
    fn default() -> Self {
        Self {
            color: None,
            highlight: None,
            font_size_pt: 13.0,
            font_family: FontFamily::Sans,
            align: TextAlign::Center,
            list_style: ListStyle::None,
            bold: false,
            italic: false,
            underline: false,
            checklist_states: Vec::new(),
        }
    }
}

/// Kind of node placed on an Obsidian-like infinite canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CanvasNodeKind {
    /// Editable text/markdown card.
    Card {
        title: String,
        body: String,
        #[serde(default)]
        style: CardTextStyle,
    },
    /// Live link card referencing a specific note in the Library.
    NoteLink {
        note_id: NoteId,
        title_cache: String,
    },
    /// Visual container grouping cards placed inside its bounds.
    Group { label: String },
}

/// A single node (Card, Linked Note, or Group) positioned on an Obsidian-like canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasNode {
    pub id: CanvasNodeId,
    pub rect: Rect,
    pub kind: CanvasNodeKind,
    #[serde(default)]
    pub color: CanvasColor,
}

impl CanvasNode {
    pub fn new_card(id: CanvasNodeId, x: f32, y: f32, title: impl Into<String>) -> Self {
        Self {
            id,
            rect: Rect::from_xywh(
                snap_to_grid(x, CANVAS_GRID_STEP),
                snap_to_grid(y, CANVAS_GRID_STEP),
                260.0,
                140.0,
            ),
            kind: CanvasNodeKind::Card {
                title: title.into(),
                body: String::new(),
                style: CardTextStyle::default(),
            },
            color: CanvasColor::Default,
        }
    }

    pub fn new_note_link(
        id: CanvasNodeId,
        x: f32,
        y: f32,
        note_id: NoteId,
        title: impl Into<String>,
    ) -> Self {
        Self {
            id,
            rect: Rect::from_xywh(
                snap_to_grid(x, CANVAS_GRID_STEP),
                snap_to_grid(y, CANVAS_GRID_STEP),
                220.0,
                220.0,
            ),
            kind: CanvasNodeKind::NoteLink {
                note_id,
                title_cache: title.into(),
            },
            color: CanvasColor::Cyan,
        }
    }

    pub fn new_group(id: CanvasNodeId, x: f32, y: f32, label: impl Into<String>) -> Self {
        Self {
            id,
            rect: Rect::from_xywh(
                snap_to_grid(x, CANVAS_GRID_STEP),
                snap_to_grid(y, CANVAS_GRID_STEP),
                420.0,
                300.0,
            ),
            kind: CanvasNodeKind::Group {
                label: label.into(),
            },
            color: CanvasColor::Purple,
        }
    }

    pub fn is_group(&self) -> bool {
        matches!(self.kind, CanvasNodeKind::Group { .. })
    }
}

/// A directed/undirected connecting Bezier edge between two canvas nodes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasEdge {
    pub id: CanvasEdgeId,
    pub from_node: CanvasNodeId,
    pub from_side: CanvasSide,
    pub to_node: CanvasNodeId,
    pub to_side: CanvasSide,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub color: CanvasColor,
    #[serde(default = "default_true")]
    pub arrow_end: bool,
}

fn default_true() -> bool {
    true
}

/// Container holding all Obsidian-like canvas nodes and edges for a document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CanvasBoard {
    #[serde(default)]
    pub nodes: Vec<CanvasNode>,
    #[serde(default)]
    pub edges: Vec<CanvasEdge>,
}

impl CanvasBoard {
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.edges.is_empty()
    }

    pub fn node(&self, id: CanvasNodeId) -> Option<&CanvasNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: CanvasNodeId) -> Option<&mut CanvasNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    /// Removes a node and all edges connected to it.
    pub fn remove_node(&mut self, id: CanvasNodeId) {
        self.nodes.retain(|n| n.id != id);
        self.edges.retain(|e| e.from_node != id && e.to_node != id);
    }

    /// Removes a single edge by ID.
    pub fn remove_edge(&mut self, id: CanvasEdgeId) {
        self.edges.retain(|e| e.id != id);
    }

    /// Translates a node; if it is a `Group`, also translates all non-group nodes whose centers
    /// lie inside the group's original bounds.
    pub fn translate_node(&mut self, id: CanvasNodeId, dx: f32, dy: f32) {
        let Some((is_group, orig_rect)) = self.node(id).map(|n| (n.is_group(), n.rect)) else {
            return;
        };
        for node in &mut self.nodes {
            let should_move = if node.id == id {
                true
            } else if is_group && !node.is_group() {
                let cx = (node.rect.min_x + node.rect.max_x) * 0.5;
                let cy = (node.rect.min_y + node.rect.max_y) * 0.5;
                orig_rect.contains_point(cx, cy)
            } else {
                false
            };
            if should_move {
                node.rect.min_x += dx;
                node.rect.max_x += dx;
                node.rect.min_y += dy;
                node.rect.max_y += dy;
            }
        }
    }

    /// Snaps a node's top-left corner to the nearest multiple of `step`.
    pub fn snap_node_position(&mut self, id: CanvasNodeId, step: f32) {
        let Some((dx, dy)) = self.node(id).map(|n| {
            let sx = snap_to_grid(n.rect.min_x, step);
            let sy = snap_to_grid(n.rect.min_y, step);
            (sx - n.rect.min_x, sy - n.rect.min_y)
        }) else {
            return;
        };
        if dx != 0.0 || dy != 0.0 {
            self.translate_node(id, dx, dy);
        }
    }

    /// Snaps a node's width and height to the nearest multiple of `step`,
    /// clamping to at least `min_w`/`min_h` (rounded up to a grid multiple when `step > 0.0`).
    pub fn snap_node_size(&mut self, id: CanvasNodeId, step: f32, min_w: f32, min_h: f32) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let (eff_min_w, eff_min_h) = if step > 0.0 && step.is_finite() {
            (
                (min_w / step).ceil() * step,
                (min_h / step).ceil() * step,
            )
        } else {
            (min_w, min_h)
        };
        let new_w = snap_to_grid(node.rect.width(), step).max(eff_min_w);
        let new_h = snap_to_grid(node.rect.height(), step).max(eff_min_h);
        node.rect.max_x = node.rect.min_x + new_w;
        node.rect.max_y = node.rect.min_y + new_h;
    }

    /// Computes the union bounding box of all nodes (for Fit View / thumbnail generation).
    pub fn content_bounds(&self) -> Option<Rect> {
        let mut bounds = Rect::empty();
        for node in &self.nodes {
            bounds.min_x = bounds.min_x.min(node.rect.min_x);
            bounds.min_y = bounds.min_y.min(node.rect.min_y);
            bounds.max_x = bounds.max_x.max(node.rect.max_x);
            bounds.max_y = bounds.max_y.max(node.rect.max_y);
        }
        if bounds.is_empty() {
            None
        } else {
            Some(bounds)
        }
    }

    /// Picks the nearest side of `target_rect` to point `(px, py)` when dropping a connection.
    pub fn nearest_side(rect: Rect, px: f32, py: f32) -> CanvasSide {
        let mut best = CanvasSide::Left;
        let mut best_d = f32::MAX;
        for side in CanvasSide::ALL {
            let (ax, ay) = side.anchor_point(rect);
            let d = (ax - px).hypot(ay - py);
            if d < best_d {
                best_d = d;
                best = side;
            }
        }
        best
    }
}
