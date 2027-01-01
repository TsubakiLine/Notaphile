use crate::canvas::CanvasBoard;
use crate::id::{IdGenerator, NoteId, PageId};
use crate::media::{AudioRecordingMeta, ImageItem, StickyNoteItem, TextBoxItem};
use crate::paper::{PageSize, PaperBackground, PaperTemplate};
use crate::stroke::{Rect, Stroke};
use crate::tool::ScrollMode;
use serde::{Deserialize, Serialize};

/// Source PDF reference backing an imported PDF page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PdfPageSource {
    pub pdf_id: String,
    pub page_index: u32,
    pub width_pt: f32,
    pub height_pt: f32,
}

/// A single page inside a note document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: PageId,
    pub size: PageSize,
    pub template_override: Option<PaperTemplate>,
    pub background_override: Option<PaperBackground>,
    pub strokes: Vec<Stroke>,
    #[serde(default)]
    pub bookmarked: bool,
    #[serde(default)]
    pub text_boxes: Vec<TextBoxItem>,
    #[serde(default)]
    pub images: Vec<ImageItem>,
    #[serde(default)]
    pub sticky_notes: Vec<StickyNoteItem>,
    #[serde(default)]
    pub pdf_background: Option<PdfPageSource>,
}

impl Page {
    pub fn new(id: PageId, size: PageSize) -> Self {
        Self {
            id,
            size,
            template_override: None,
            background_override: None,
            strokes: Vec::new(),
            bookmarked: false,
            text_boxes: Vec::new(),
            images: Vec::new(),
            sticky_notes: Vec::new(),
            pdf_background: None,
        }
    }
}

/// Top-level note document holding pages and document-level defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoteDocument {
    pub id: NoteId,
    pub title: String,
    pub default_template: PaperTemplate,
    pub default_background: PaperBackground,
    /// Vertical/horizontal gap between pages in logical points.
    pub page_gap_pt: f32,
    pub pages: Vec<Page>,
    #[serde(default)]
    pub recordings: Vec<AudioRecordingMeta>,
    /// When true, the document is an unbounded 2D infinite canvas (single virtual page at world origin).
    #[serde(default)]
    pub infinite_canvas: bool,
    /// When true, this document is an Obsidian-like node/edge/note-link spatial canvas.
    #[serde(default)]
    pub obsidian_canvas: bool,
    /// Nodes (cards, linked notes, groups) and Bezier edges for Obsidian-like canvases.
    #[serde(default)]
    pub canvas_board: CanvasBoard,
}

impl NoteDocument {
    /// Creates a starter 2-page A4 lined note document.
    pub fn new_default(id_gen: &IdGenerator, title: impl Into<String>) -> Self {
        Self {
            id: id_gen.next_note_id(),
            title: title.into(),
            default_template: PaperTemplate::default(),
            default_background: PaperBackground::White,
            page_gap_pt: 28.0,
            pages: vec![
                Page::new(id_gen.next_page_id(), PageSize::A4),
                Page::new(id_gen.next_page_id(), PageSize::A4),
            ],
            recordings: Vec::new(),
            infinite_canvas: false,
            obsidian_canvas: false,
            canvas_board: CanvasBoard::default(),
        }
    }

    /// Creates an infinite-canvas note document with a single unbounded workspace page.
    pub fn new_infinite(id_gen: &IdGenerator, title: impl Into<String>) -> Self {
        Self {
            id: id_gen.next_note_id(),
            title: title.into(),
            default_template: PaperTemplate::default(),
            default_background: PaperBackground::White,
            page_gap_pt: 0.0,
            pages: vec![Page::new(id_gen.next_page_id(), PageSize::A4)],
            recordings: Vec::new(),
            infinite_canvas: true,
            obsidian_canvas: false,
            canvas_board: CanvasBoard::default(),
        }
    }

    /// Creates an Obsidian-like spatial canvas with dotted infinite background and a starter card.
    pub fn new_obsidian_canvas(id_gen: &IdGenerator, title: impl Into<String>) -> Self {
        let mut board = CanvasBoard::default();
        let starter = crate::canvas::CanvasNode::new_card(
            id_gen.next_canvas_node_id(),
            80.0,
            80.0,
            "Welcome to Canvas",
        );
        board.nodes.push(starter);
        Self {
            id: id_gen.next_note_id(),
            title: title.into(),
            default_template: PaperTemplate::Dotted {
                spacing: crate::paper::GridSpacing::Medium,
            },
            default_background: PaperBackground::Dark,
            page_gap_pt: 0.0,
            pages: vec![Page::new(id_gen.next_page_id(), PageSize::A4)],
            recordings: Vec::new(),
            infinite_canvas: true,
            obsidian_canvas: true,
            canvas_board: board,
        }
    }

    /// Appends a new blank/default A4 page and returns its zero-based index.
    pub fn add_page(&mut self, page_id: PageId) -> usize {
        self.pages.push(Page::new(page_id, PageSize::A4));
        self.pages.len() - 1
    }

    /// Appends imported PDF pages sized to each page's `(width_pt, height_pt)` and returns the first added index.
    pub fn append_pdf_pages(
        &mut self,
        id_gen: &IdGenerator,
        pdf_id: impl Into<String>,
        page_dims_pt: &[(f32, f32)],
    ) -> usize {
        let pdf_id = pdf_id.into();
        let first_idx = self.pages.len();
        for (page_index, &(w, h)) in page_dims_pt.iter().enumerate() {
            let width_pt = w.max(72.0);
            let height_pt = h.max(72.0);
            let mut page = Page::new(
                id_gen.next_page_id(),
                PageSize::Custom {
                    width_pt,
                    height_pt,
                },
            );
            page.template_override = Some(PaperTemplate::Blank);
            page.background_override = Some(PaperBackground::White);
            page.pdf_background = Some(PdfPageSource {
                pdf_id: pdf_id.clone(),
                page_index: page_index as u32,
                width_pt,
                height_pt,
            });
            self.pages.push(page);
        }
        first_idx
    }

    /// Collects distinct imported PDF blob IDs referenced by any page in this document.
    pub fn referenced_pdf_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        for page in &self.pages {
            if let Some(src) = &page.pdf_background {
                if !ids.iter().any(|id| id == &src.pdf_id) {
                    ids.push(src.pdf_id.clone());
                }
            }
        }
        ids
    }

    pub fn effective_template(&self, page_idx: usize) -> PaperTemplate {
        self.pages
            .get(page_idx)
            .and_then(|p| p.template_override)
            .unwrap_or(self.default_template)
    }

    pub fn effective_background(&self, page_idx: usize) -> PaperBackground {
        self.pages
            .get(page_idx)
            .and_then(|p| p.background_override)
            .unwrap_or(self.default_background)
    }

    /// Computes the world-space bounding rectangle of `page_idx` under vertical layout.
    pub fn page_rect(&self, page_idx: usize) -> Option<Rect> {
        self.page_rect_for_mode(page_idx, ScrollMode::VerticalContinuous)
    }

    /// Computes the world-space bounding rectangle of `page_idx` under `mode`.
    pub fn page_rect_for_mode(&self, page_idx: usize, mode: ScrollMode) -> Option<Rect> {
        if page_idx >= self.pages.len() {
            return None;
        }
        if self.infinite_canvas && page_idx == 0 {
            return Some(Rect::from_xywh(0.0, 0.0, 1_000_000.0, 1_000_000.0));
        }
        match mode {
            ScrollMode::VerticalContinuous => {
                let mut y = 0.0_f32;
                for (idx, page) in self.pages.iter().enumerate() {
                    let (w, h) = page.size.dimensions();
                    if idx == page_idx {
                        return Some(Rect::from_xywh(-w * 0.5, y, w, h));
                    }
                    y += h + self.page_gap_pt;
                }
            }
            ScrollMode::HorizontalSinglePage => {
                let mut x = -self.pages[0].size.dimensions().0 * 0.5;
                for (idx, page) in self.pages.iter().enumerate() {
                    let (w, h) = page.size.dimensions();
                    if idx == page_idx {
                        return Some(Rect::from_xywh(x, 0.0, w, h));
                    }
                    x += w + self.page_gap_pt * 2.0;
                }
            }
        }
        None
    }

    /// Total stacked height of all pages including inter-page gaps (vertical mode).
    pub fn total_height_pt(&self) -> f32 {
        if self.pages.is_empty() {
            return 0.0;
        }
        let pages_sum: f32 = self.pages.iter().map(|p| p.size.dimensions().1).sum();
        let gaps_sum = self.page_gap_pt * (self.pages.len().saturating_sub(1) as f32);
        pages_sum + gaps_sum
    }

    /// Total horizontal extent of all pages in horizontal single-page mode.
    pub fn total_width_horizontal_pt(&self) -> f32 {
        if self.pages.is_empty() {
            return 0.0;
        }
        let pages_sum: f32 = self.pages.iter().map(|p| p.size.dimensions().0).sum();
        let gaps_sum = self.page_gap_pt * 2.0 * (self.pages.len().saturating_sub(1) as f32);
        pages_sum + gaps_sum
    }

    /// Maximum page width across the document.
    pub fn max_page_width_pt(&self) -> f32 {
        self.pages
            .iter()
            .map(|p| p.size.dimensions().0)
            .fold(595.28_f32, f32::max)
    }

    /// Maximum page height across the document.
    pub fn max_page_height_pt(&self) -> f32 {
        self.pages
            .iter()
            .map(|p| p.size.dimensions().1)
            .fold(841.89_f32, f32::max)
    }

    /// Resolves a world coordinate `(wx, wy)` to `(page_index, (local_x, local_y))` (vertical mode).
    pub fn page_at_world_point(&self, wx: f32, wy: f32) -> Option<(usize, (f32, f32))> {
        self.page_at_world_point_for_mode(wx, wy, ScrollMode::VerticalContinuous)
    }

    pub fn page_at_world_point_for_mode(
        &self,
        wx: f32,
        wy: f32,
        mode: ScrollMode,
    ) -> Option<(usize, (f32, f32))> {
        if self.infinite_canvas && !self.pages.is_empty() {
            return Some((0, (wx, wy)));
        }
        for idx in 0..self.pages.len() {
            let rect = self.page_rect_for_mode(idx, mode)?;
            if rect.contains_point(wx, wy) {
                return Some((idx, (wx - rect.min_x, wy - rect.min_y)));
            }
        }
        None
    }

    /// Converts a world coordinate into local coordinates of a specific page.
    pub fn world_to_page_local(&self, page_idx: usize, wx: f32, wy: f32) -> Option<(f32, f32)> {
        self.world_to_page_local_for_mode(page_idx, wx, wy, ScrollMode::VerticalContinuous)
    }

    pub fn world_to_page_local_for_mode(
        &self,
        page_idx: usize,
        wx: f32,
        wy: f32,
        mode: ScrollMode,
    ) -> Option<(f32, f32)> {
        if self.infinite_canvas && page_idx == 0 {
            return Some((wx, wy));
        }
        let rect = self.page_rect_for_mode(page_idx, mode)?;
        Some((wx - rect.min_x, wy - rect.min_y))
    }

    /// Returns all `(page_index, world_rect)` pairs overlapping `world_view`.
    pub fn visible_pages(&self, world_view: Rect) -> Vec<(usize, Rect)> {
        self.visible_pages_for_mode(world_view, ScrollMode::VerticalContinuous)
    }

    pub fn visible_pages_for_mode(
        &self,
        world_view: Rect,
        mode: ScrollMode,
    ) -> Vec<(usize, Rect)> {
        if self.infinite_canvas && !self.pages.is_empty() {
            return vec![(0, world_view)];
        }
        let mut out = Vec::new();
        for idx in 0..self.pages.len() {
            if let Some(rect) = self.page_rect_for_mode(idx, mode) {
                if rect.intersects(&world_view) {
                    out.push((idx, rect));
                }
            }
        }
        out
    }

    /// Returns the highest numeric ID used anywhere inside this document.
    pub fn max_element_id(&self) -> u64 {
        let mut max_id = self.id.0;
        for page in &self.pages {
            max_id = max_id.max(page.id.0);
            for s in &page.strokes {
                max_id = max_id.max(s.id.0);
            }
            for tb in &page.text_boxes {
                max_id = max_id.max(tb.id.0);
            }
            for img in &page.images {
                max_id = max_id.max(img.id.0);
            }
            for sticky in &page.sticky_notes {
                max_id = max_id.max(sticky.id.0);
            }
        }
        for rec in &self.recordings {
            max_id = max_id.max(rec.id.0);
        }
        for node in &self.canvas_board.nodes {
            max_id = max_id.max(node.id.0);
        }
        for edge in &self.canvas_board.edges {
            max_id = max_id.max(edge.id.0);
        }
        max_id
    }
}
