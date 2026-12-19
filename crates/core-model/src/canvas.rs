use crate::color::ColorRgba;
use crate::id::{CanvasEdgeId, CanvasNodeId, NoteId};
use crate::stroke::Rect;
use serde::{Deserialize, Serialize};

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

/// Kind of node placed on an Obsidian-like infinite canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CanvasNodeKind {
    /// Editable text/markdown card.
    Card { title: String, body: String },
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
            rect: Rect::from_xywh(x, y, 240.0, 150.0),
            kind: CanvasNodeKind::Card {
                title: title.into(),
                body: String::new(),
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
            rect: Rect::from_xywh(x, y, 220.0, 210.0),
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
            rect: Rect::from_xywh(x, y, 420.0, 300.0),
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
