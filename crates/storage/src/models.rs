use core_model::{
    BrushKind, ColorRgba, EraserMode, NoteDocument, NoteId, PressureCurve, StrokeStyle,
};
use serde::{Deserialize, Serialize};

/// Collapsible top-level library divider containing subjects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Divider {
    pub id: i64,
    pub name: String,
    pub sort_order: i32,
    pub collapsed: bool,
}

/// Color-coded subject folder belonging optionally to a divider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subject {
    pub id: i64,
    pub divider_id: Option<i64>,
    pub name: String,
    pub color_hex: String,
    pub sort_order: i32,
}

/// Indexed metadata row for fast Library browsing and search without loading `.rnote` blobs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteRecord {
    pub note_id: NoteId,
    pub subject_id: Option<i64>,
    pub title: String,
    pub created_at_ms: i64,
    pub modified_at_ms: i64,
    pub favorite: bool,
    pub trashed_at_ms: Option<i64>,
    pub page_count: usize,
    pub bookmarked_pages: usize,
    pub template_label: String,
    pub paper_bg_label: String,
    pub searchable_text: String,
}

/// Sidebar filter in the Library view.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum LibraryFilter {
    #[default]
    AllNotes,
    Recent,
    Favorites,
    Trash,
    Subject(i64),
}

/// Library sort order.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortOrder {
    #[default]
    ModifiedDesc,
    CreatedDesc,
    NameAsc,
}

impl SortOrder {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ModifiedDesc => "Modified",
            Self::CreatedDesc => "Created",
            Self::NameAsc => "Name",
        }
    }
}

/// Library card layout mode.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum LibraryViewMode {
    #[default]
    Grid,
    List,
}

pub type StrokePolyline = ([u8; 4], Vec<(f32, f32)>);

/// Lightweight cached vector thumbnail of a note's first page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThumbCanvasCard {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color_rgba: [u8; 4],
    pub title: String,
    pub body: String,
    pub is_group: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThumbnailSummary {
    pub page_width_pt: f32,
    pub page_height_pt: f32,
    pub background_rgba: [u8; 4],
    pub stroke_polylines: Vec<StrokePolyline>,
    #[serde(default)]
    pub pdf_bg_key: Option<(String, u32)>,
    #[serde(default)]
    pub canvas_cards: Vec<ThumbCanvasCard>,
}

impl ThumbnailSummary {
    pub fn from_document(doc: &NoteDocument) -> Self {
        let bg = doc.effective_background(0).fill_color().to_rgba8();
        if doc.obsidian_canvas {
            if let Some(mut bounds) = doc.canvas_board.content_bounds() {
                if let Some(page) = doc.pages.first() {
                    for stroke in &page.strokes {
                        for p in &stroke.points {
                            bounds.min_x = bounds.min_x.min(p.x);
                            bounds.min_y = bounds.min_y.min(p.y);
                            bounds.max_x = bounds.max_x.max(p.x);
                            bounds.max_y = bounds.max_y.max(p.y);
                        }
                    }
                }
                let pad = 28.0_f32;
                let raw_w = (bounds.width() + pad * 2.0).max(160.0);
                let raw_h = (bounds.height() + pad * 2.0).max(160.0);
                let cx = (bounds.min_x + bounds.max_x) * 0.5;
                let cy = (bounds.min_y + bounds.max_y) * 0.5;
                // Snap thumbnail framing to A4 aspect ratio (1 : sqrt(2)), matching orientation.
                const A4_RATIO: f32 = 841.89 / 595.28;
                let (width, height) = if raw_w >= raw_h {
                    let w = raw_w.max(raw_h * A4_RATIO);
                    (w, w / A4_RATIO)
                } else {
                    let h = raw_h.max(raw_w * A4_RATIO);
                    (h / A4_RATIO, h)
                };
                let min_x = cx - width * 0.5;
                let min_y = cy - height * 0.5;

                let mut polylines = Vec::new();
                for edge in doc.canvas_board.edges.iter().take(64) {
                    if let (Some(from_n), Some(to_n)) = (
                        doc.canvas_board.node(edge.from_node),
                        doc.canvas_board.node(edge.to_node),
                    ) {
                        let (x0, y0) = edge.from_side.anchor_point(from_n.rect);
                        let (x1, y1) = edge.to_side.anchor_point(to_n.rect);
                        polylines.push((
                            edge.color.accent_rgba8(),
                            vec![(x0 - min_x, y0 - min_y), (x1 - min_x, y1 - min_y)],
                        ));
                    }
                }
                let mut canvas_cards = Vec::with_capacity(doc.canvas_board.nodes.len().min(64));
                for node in doc.canvas_board.nodes.iter().take(64) {
                    let r = node.rect;
                    let (title, body, is_group) = match &node.kind {
                        core_model::CanvasNodeKind::Card { title, body, .. } => {
                            let t: String = title.chars().take(40).collect();
                            let b: String = body.chars().take(120).collect();
                            (t, b, false)
                        }
                        core_model::CanvasNodeKind::NoteLink { title_cache, .. } => {
                            let t: String = title_cache.chars().take(40).collect();
                            (t, "Linked Note".to_string(), false)
                        }
                        core_model::CanvasNodeKind::Group { label } => {
                            let t: String = label.chars().take(40).collect();
                            (t, String::new(), true)
                        }
                    };
                    canvas_cards.push(ThumbCanvasCard {
                        x: r.min_x - min_x,
                        y: r.min_y - min_y,
                        w: r.width().max(1.0),
                        h: r.height().max(1.0),
                        color_rgba: node.color.accent_rgba8(),
                        title,
                        body,
                        is_group,
                    });
                }
                if let Some(page) = doc.pages.first() {
                    for stroke in page.strokes.iter().take(48) {
                        if stroke.points.len() < 2 {
                            continue;
                        }
                        let step = (stroke.points.len() / 16).max(1);
                        let pts: Vec<(f32, f32)> = stroke
                            .points
                            .iter()
                            .step_by(step)
                            .map(|p| (p.x - min_x, p.y - min_y))
                            .collect();
                        polylines.push((stroke.style.color.to_rgba8(), pts));
                    }
                }
                return Self {
                    page_width_pt: width,
                    page_height_pt: height,
                    background_rgba: bg,
                    stroke_polylines: polylines,
                    pdf_bg_key: None,
                    canvas_cards,
                };
            }
        }
        let Some(page) = doc.pages.first() else {
            return Self {
                page_width_pt: 595.28,
                page_height_pt: 841.89,
                background_rgba: bg,
                stroke_polylines: Vec::new(),
                pdf_bg_key: None,
                canvas_cards: Vec::new(),
            };
        };
        let (pw, ph) = page.size.dimensions();
        let mut polylines = Vec::with_capacity(page.strokes.len().min(64));
        for stroke in page.strokes.iter().take(64) {
            if stroke.points.len() < 2 {
                continue;
            }
            let step = (stroke.points.len() / 16).max(1);
            let pts: Vec<(f32, f32)> = stroke
                .points
                .iter()
                .step_by(step)
                .map(|p| (p.x, p.y))
                .collect();
            polylines.push((stroke.style.color.to_rgba8(), pts));
        }
        let pdf_bg_key = page
            .pdf_background
            .as_ref()
            .map(|p| (p.pdf_id.clone(), p.page_index));
        Self {
            page_width_pt: pw,
            page_height_pt: ph,
            background_rgba: bg,
            stroke_polylines: polylines,
            pdf_bg_key,
            canvas_cards: Vec::new(),
        }
    }
}

/// Persistent user tool, brush, color, and UI preferences saved across app restarts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserPreferences {
    #[serde(default)]
    pub recent_colors: Vec<ColorRgba>,
    #[serde(default)]
    pub favorite_colors: Vec<ColorRgba>,
    #[serde(default)]
    pub favorite_sizes: Vec<f32>,
    #[serde(default = "default_note_smooth")]
    pub note_brush_smoothing: u8,
    #[serde(default = "default_note_width")]
    pub note_brush_width_pt: f32,
    #[serde(default = "default_art_smooth")]
    pub smoothing: u8,
    #[serde(default)]
    pub last_art_brush: BrushKind,
    #[serde(default = "default_art_widths")]
    pub art_brush_widths: [f32; 8],
    #[serde(default = "default_art_smoothings")]
    pub art_brush_smoothings: [u8; 8],
    #[serde(default)]
    pub pen_style: StrokeStyle,
    #[serde(default)]
    pub pencil_style: StrokeStyle,
    #[serde(default)]
    pub highlighter_style: StrokeStyle,
    #[serde(default)]
    pub pressure_curve: PressureCurve,
    #[serde(default = "default_true")]
    pub auto_shape_enabled: bool,
    #[serde(default = "default_true")]
    pub stylus_only_drawing: bool,
    #[serde(default = "default_true")]
    pub two_finger_undo_enabled: bool,
    #[serde(default)]
    pub dark_mode: bool,
    #[serde(default = "default_true")]
    pub image_aspect_locked: bool,
    #[serde(default)]
    pub eraser_mode: EraserMode,
    #[serde(default = "default_eraser_radius")]
    pub eraser_radius_pt: f32,
}

fn default_note_smooth() -> u8 {
    55
}
fn default_note_width() -> f32 {
    2.5
}
fn default_art_smooth() -> u8 {
    25
}
fn default_art_widths() -> [f32; 8] {
    BrushKind::ALL.map(|b| b.default_width_pt())
}
fn default_art_smoothings() -> [u8; 8] {
    BrushKind::ALL.map(|b| b.default_smoothing())
}
fn default_true() -> bool {
    true
}
fn default_eraser_radius() -> f32 {
    12.0
}
