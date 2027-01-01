use crate::eraser::{
    point_in_closed_stroke, split_strokes_by_eraser_sweep, stroke_hit_test,
};
use crate::gesture::{GestureAction, GestureRecognizer};
use crate::input::{MotionSample, PointerAction, ToolType};
use crate::laser::LaserState;
use crate::lasso::{
    clone_clipboard_with_offset, extract_clipboard, hit_test_transform_handle, restyle_selected_strokes,
    rotate_selection, scale_selection, select_in_freeform, select_in_rect, set_selection_group,
    translate_selection, SelectionSet, TransformHandle,
};
use crate::palm_rejection::{PalmRejectionConfig, PalmRejectionState, RoutingDecision};
use crate::shape_detector::detect_shape;
use crate::smoothing::{
    catmull_rom_subdivide_adaptive, chaikin_smooth, smooth_note_brush_points, StrokeSmoother,
};
use crate::telemetry::InputTelemetry;
use crate::zoom_window::ZoomWindowState;
use core_model::{
    ActiveTool, AudioTimestamp, BrushKind, CanvasEdgeId, CanvasNodeId, ClipboardPayload, ColorRgba,
    EditCommand, EraserMode,
    FavoritesTray, IdGenerator, ImageId, ImageItem, LassoMode, NoteDocument, Page, PageSize,
    PaperTemplate, PenMode, PressureCurve, Rect, ScrollMode, ShapeMeta, StickyColor, StickyNoteId,
    StickyNoteItem, Stroke, StrokeId, StrokePattern, StrokePoint, StrokeStyle, StrokeTool,
    TextBoxId, TextBoxItem, UndoStack, ViewportState,
};

const SHAPE_DWELL_US: u64 = 350_000;
const FILL_LONG_PRESS_US: u64 = 400_000;
const DWELL_RADIUS_PT: f32 = 6.0;

#[derive(Clone, Debug)]
pub struct ActiveStroke {
    pub page_index: usize,
    pub stroke: Stroke,
    pub raw_points: Vec<StrokePoint>,
    pub down_pt: (f32, f32),
    pub down_time_us: u64,
    pub max_travel_pt: f32,
    pub dwell_anchor_pt: (f32, f32),
    pub dwell_start_us: u64,
    pub snapped_shape: Option<ShapeMeta>,
    pub from_zoom_window: bool,
    /// If the stroke started on a sticky note outside the page bounds, store that sticky's
    /// local rect so points clip/clamp to the sticky note instead of the page edge.
    pub sticky_bounds: Option<Rect>,
}

#[derive(Clone, Debug)]
struct ActiveEraserSession {
    page_index: usize,
    last_pt: (f32, f32),
    initial_snapshot: Vec<Stroke>,
    whole_removed: Vec<(usize, Stroke)>,
    changed: bool,
}

#[derive(Clone, Debug)]
struct ActiveTransformSession {
    page_index: usize,
    handle: TransformHandle,
    last_pt: (f32, f32),
    center: (f32, f32),
    initial_bounds: Rect,
    before_strokes: Vec<Stroke>,
    before_texts: Vec<TextBoxItem>,
    before_images: Vec<ImageItem>,
    before_stickies: Vec<StickyNoteItem>,
    changed: bool,
}

/// Top-level per-note canvas controller coordinating input, ink, lasso, text/media,
/// zoom loupe, laser pointer, page management, and 100+ step undo/redo.
#[derive(Debug)]
pub struct CanvasController {
    pub document: NoteDocument,
    pub viewport: ViewportState,
    pub palm_rejection: PalmRejectionState,
    pub gestures: GestureRecognizer,

    pub active_tool: ActiveTool,
    pub pen_style: StrokeStyle,
    pub pencil_style: StrokeStyle,
    pub highlighter_style: StrokeStyle,
    pub eraser_mode: EraserMode,
    pub eraser_radius_pt: f32,
    pub lasso_mode: LassoMode,
    pub auto_shape_enabled: bool,
    pub two_finger_undo_enabled: bool,
    pub highlighter_straight_snap: bool,
    pub smoothing: u8,
    pub note_brush_smoothing: u8,
    pub note_brush_width_pt: f32,
    pub last_art_brush: BrushKind,
    pub art_brush_widths: [f32; 8],
    pub art_brush_smoothings: [u8; 8],
    pub pressure_curve: PressureCurve,
    pub favorites: FavoritesTray,
    pub undo_stack: UndoStack,

    pub active_stroke: Option<ActiveStroke>,
    active_eraser: Option<ActiveEraserSession>,
    smoother: StrokeSmoother,
    side_button_eraser_active: bool,
    pub last_committed_color: Option<ColorRgba>,

    // Phase 3 state
    pub active_lasso_path: Vec<(f32, f32)>,
    pub active_lasso_page: Option<usize>,
    pub selection: Option<SelectionSet>,
    active_transform: Option<ActiveTransformSession>,
    pub clipboard: Option<ClipboardPayload>,

    pub laser: LaserState,
    pub zoom_window: ZoomWindowState,
    pub scroll_mode: ScrollMode,
    pub current_page_idx: usize,
    pub selected_text_box: Option<(usize, TextBoxId)>,
    pub selected_image: Option<(usize, ImageId)>,
    pub selected_sticky: Option<(usize, StickyNoteId)>,
    pub selected_canvas_node: Option<CanvasNodeId>,
    pub selected_canvas_edge: Option<CanvasEdgeId>,
    pub zoom_locked: bool,

    pub telemetry: InputTelemetry,
    pub id_gen: IdGenerator,
    pub dirty_strokes: bool,
    pub pending_tap_action: Option<GestureAction>,

    // Phase 5 audio sync state
    pub active_audio_timestamp: Option<AudioTimestamp>,
    pub audio_review_mode: bool,
    pub pending_audio_seek: Option<AudioTimestamp>,

    last_event_us: u64,
    finger_tap_down_px: Option<(f32, f32)>,
}

impl Default for CanvasController {
    fn default() -> Self {
        Self::new(2800.0, 1752.0, 2.0)
    }
}

impl CanvasController {
    pub fn new(width_px: f32, height_px: f32, density: f32) -> Self {
        let id_gen = IdGenerator::default();
        let document = NoteDocument::new_default(&id_gen, "Untitled Note");
        let mut viewport = ViewportState::new(width_px, height_px, density);
        viewport.fit_page_width(document.max_page_width_pt(), 36.0);

        let pen_style = StrokeStyle {
            note_brush: true,
            ..StrokeStyle::default()
        };
        let pencil_style = StrokeStyle {
            tool: StrokeTool::Pencil,
            brush: BrushKind::GraphitePencil,
            note_brush: false,
            pen_mode: PenMode::PressureSensitive,
            pattern: StrokePattern::Solid,
            color: ColorRgba::from_rgba8(48, 52, 60, 255),
            width_pt: 4.0,
            opacity: 0.85,
        };
        let highlighter_style = StrokeStyle {
            tool: StrokeTool::Highlighter,
            brush: BrushKind::TechnicalPen,
            note_brush: false,
            pen_mode: PenMode::Fixed,
            pattern: StrokePattern::Solid,
            color: ColorRgba::YELLOW_HIGHLIGHT,
            width_pt: 16.0,
            opacity: 0.42,
        };

        Self {
            document,
            viewport,
            palm_rejection: PalmRejectionState::new(PalmRejectionConfig::default()),
            gestures: GestureRecognizer::default(),
            active_tool: ActiveTool::Pen,
            pen_style,
            pencil_style,
            highlighter_style,
            eraser_mode: EraserMode::Partial,
            eraser_radius_pt: 12.0,
            lasso_mode: LassoMode::Freeform,
            auto_shape_enabled: true,
            two_finger_undo_enabled: true,
            highlighter_straight_snap: true,
            smoothing: 25,
            note_brush_smoothing: 55,
            note_brush_width_pt: 2.5,
            last_art_brush: BrushKind::GelPen,
            art_brush_widths: BrushKind::ALL.map(|b| b.default_width_pt()),
            art_brush_smoothings: BrushKind::ALL.map(|b| b.default_smoothing()),
            pressure_curve: PressureCurve::default(),
            favorites: FavoritesTray::default(),
            undo_stack: UndoStack::default(),
            active_stroke: None,
            active_eraser: None,
            smoother: StrokeSmoother::default(),
            side_button_eraser_active: false,
            last_committed_color: None,
            active_lasso_path: Vec::new(),
            active_lasso_page: None,
            selection: None,
            active_transform: None,
            clipboard: None,
            laser: LaserState::default(),
            zoom_window: ZoomWindowState::default(),
            scroll_mode: ScrollMode::VerticalContinuous,
            current_page_idx: 0,
            selected_text_box: None,
            selected_image: None,
            selected_sticky: None,
            selected_canvas_node: None,
            selected_canvas_edge: None,
            zoom_locked: false,
            telemetry: InputTelemetry::default(),
            id_gen,
            dirty_strokes: true,
            pending_tap_action: None,
            active_audio_timestamp: None,
            audio_review_mode: false,
            pending_audio_seek: None,
            last_event_us: 0,
            finger_tap_down_px: None,
        }
    }

    pub fn effective_tool(&self) -> ActiveTool {
        if self.side_button_eraser_active {
            ActiveTool::Eraser
        } else {
            self.active_tool
        }
    }

    pub fn current_draw_style(&self) -> StrokeStyle {
        match self.active_tool {
            ActiveTool::Pencil => self.pencil_style,
            ActiveTool::Highlighter => self.highlighter_style,
            _ => self.pen_style,
        }
    }

    pub fn current_draw_style_mut(&mut self) -> &mut StrokeStyle {
        match self.active_tool {
            ActiveTool::Pencil => &mut self.pencil_style,
            ActiveTool::Highlighter => &mut self.highlighter_style,
            _ => &mut self.pen_style,
        }
    }

    fn brush_index(brush: BrushKind) -> usize {
        BrushKind::ALL
            .iter()
            .position(|&b| b == brush)
            .unwrap_or(0)
    }

    /// Saves the currently active brush's width and smoothing into its dedicated slot.
    pub fn sync_current_brush_settings(&mut self) {
        match self.active_tool {
            ActiveTool::Pen if self.pen_style.note_brush => {
                self.note_brush_width_pt = self.pen_style.width_pt;
            }
            ActiveTool::Pen => {
                let idx = Self::brush_index(self.pen_style.brush);
                self.art_brush_widths[idx] = self.pen_style.width_pt;
                self.art_brush_smoothings[idx] = self.smoothing;
            }
            ActiveTool::Pencil => {
                let idx = Self::brush_index(self.pencil_style.brush);
                self.art_brush_widths[idx] = self.pencil_style.width_pt;
                self.art_brush_smoothings[idx] = self.smoothing;
            }
            _ => {}
        }
    }

    /// Selects the dedicated Notability-style ultra-smooth Note Brush (separate from CSP art brushes).
    pub fn select_note_brush(&mut self) {
        self.sync_current_brush_settings();
        let cur_color = self.current_draw_style().color;
        self.select_tool(ActiveTool::Pen);
        self.pen_style.tool = StrokeTool::Pen;
        self.pen_style.note_brush = true;
        self.pen_style.pen_mode = PenMode::PressureSensitive;
        self.pen_style.width_pt = self.note_brush_width_pt;
        self.pen_style.opacity = 1.0;
        self.pen_style.color = cur_color.with_alpha(1.0);
    }

    /// Selects a Clip Studio Paint-style art or technical brush, restoring its saved width and smoothing
    /// while preserving the user's current ink color.
    pub fn select_brush(&mut self, brush: BrushKind) {
        self.sync_current_brush_settings();
        let cur_color = self.current_draw_style().color;
        let idx = Self::brush_index(brush);
        self.last_art_brush = brush;
        let tool = match brush.default_tool() {
            StrokeTool::Pencil => ActiveTool::Pencil,
            _ => ActiveTool::Pen,
        };
        self.select_tool(tool);
        self.smoothing = self.art_brush_smoothings[idx];
        let saved_width = self.art_brush_widths[idx];
        let style = self.current_draw_style_mut();
        style.tool = brush.default_tool();
        style.brush = brush;
        style.note_brush = false;
        style.pen_mode = brush.default_pen_mode();
        style.width_pt = saved_width;
        style.opacity = brush.default_opacity();
        style.color = cur_color.with_alpha(1.0);
    }

    pub fn select_tool(&mut self, tool: ActiveTool) {
        if tool != ActiveTool::Lasso {
            self.active_lasso_path.clear();
            self.active_lasso_page = None;
            self.active_transform = None;
        }
        if tool != ActiveTool::Laser {
            self.laser.active = false;
            self.laser.current_pos = None;
        }
        self.active_tool = tool;
    }

    pub fn apply_favorite(&mut self, preset_id: u64) {
        let Some(preset) = self.favorites.presets.iter().find(|p| p.id == preset_id) else {
            return;
        };
        let style = preset.style;
        match style.tool {
            StrokeTool::Pen => {
                self.pen_style = style;
                self.active_tool = ActiveTool::Pen;
            }
            StrokeTool::Pencil => {
                self.pencil_style = style;
                self.active_tool = ActiveTool::Pencil;
            }
            StrokeTool::Highlighter => {
                self.highlighter_style = style;
                self.active_tool = ActiveTool::Highlighter;
            }
        }
    }

    pub fn pin_current_favorite(&mut self) {
        let style = self.current_draw_style();
        self.favorites.pin_preset(style);
    }

    pub fn undo(&mut self) -> bool {
        if self.undo_stack.undo(&mut self.document) {
            self.selection = None;
            self.dirty_strokes = true;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if self.undo_stack.redo(&mut self.document) {
            self.selection = None;
            self.dirty_strokes = true;
            true
        } else {
            false
        }
    }

    pub fn add_page(&mut self) -> usize {
        let page_idx = self.document.pages.len();
        let page = Page::new(self.id_gen.next_page_id(), PageSize::A4);
        self.undo_stack
            .execute(EditCommand::AddPage { page_idx, page }, &mut self.document);
        self.dirty_strokes = true;
        page_idx
    }

    pub fn duplicate_page(&mut self, page_idx: usize) -> Option<usize> {
        let src = self.document.pages.get(page_idx)?.clone();
        let mut copy = Page::new(self.id_gen.next_page_id(), src.size);
        copy.template_override = src.template_override;
        copy.background_override = src.background_override;
        copy.bookmarked = src.bookmarked;
        copy.pdf_background = src.pdf_background;
        let mut sticky_id_map = std::collections::HashMap::with_capacity(src.sticky_notes.len());
        copy.sticky_notes = src
            .sticky_notes
            .into_iter()
            .map(|mut st| {
                let old_id = st.id;
                let new_id = self.id_gen.next_sticky_id();
                sticky_id_map.insert(old_id, new_id);
                st.id = new_id;
                st
            })
            .collect();
        copy.strokes = src
            .strokes
            .into_iter()
            .map(|mut s| {
                s.id = self.id_gen.next_stroke_id();
                if let Some(old_sticky) = s.sticky_id {
                    s.sticky_id = sticky_id_map.get(&old_sticky).copied();
                }
                s
            })
            .collect();
        copy.text_boxes = src
            .text_boxes
            .into_iter()
            .map(|mut t| {
                t.id = self.id_gen.next_text_box_id();
                t
            })
            .collect();
        copy.images = src
            .images
            .into_iter()
            .map(|mut img| {
                img.id = self.id_gen.next_image_id();
                img
            })
            .collect();

        let insert_idx = page_idx + 1;
        self.undo_stack.execute(
            EditCommand::AddPage {
                page_idx: insert_idx,
                page: copy,
            },
            &mut self.document,
        );
        self.dirty_strokes = true;
        Some(insert_idx)
    }

    pub fn delete_page(&mut self, page_idx: usize) -> bool {
        if self.document.pages.len() <= 1 || page_idx >= self.document.pages.len() {
            return false;
        }
        let page = self.document.pages[page_idx].clone();
        self.undo_stack
            .execute(EditCommand::DeletePage { page_idx, page }, &mut self.document);
        self.current_page_idx = self
            .current_page_idx
            .min(self.document.pages.len().saturating_sub(1));
        self.selection = None;
        self.dirty_strokes = true;
        true
    }

    pub fn reorder_page(&mut self, from_idx: usize, to_idx: usize) -> bool {
        if from_idx >= self.document.pages.len()
            || to_idx >= self.document.pages.len()
            || from_idx == to_idx
        {
            return false;
        }
        self.undo_stack.execute(
            EditCommand::ReorderPage { from_idx, to_idx },
            &mut self.document,
        );
        if self.current_page_idx == from_idx {
            self.current_page_idx = to_idx;
        } else if from_idx < self.current_page_idx && to_idx >= self.current_page_idx {
            self.current_page_idx -= 1;
        } else if from_idx > self.current_page_idx && to_idx <= self.current_page_idx {
            self.current_page_idx += 1;
        }
        self.dirty_strokes = true;
        true
    }

    pub fn clear_page(&mut self, page_idx: usize) -> bool {
        let Some(page) = self.document.pages.get(page_idx) else {
            return false;
        };
        if page.strokes.is_empty()
            && page.text_boxes.is_empty()
            && page.images.is_empty()
            && page.sticky_notes.is_empty()
        {
            return false;
        }
        self.undo_stack.execute(
            EditCommand::ClearPage {
                page_idx,
                prev_strokes: page.strokes.clone(),
                prev_texts: page.text_boxes.clone(),
                prev_images: page.images.clone(),
                prev_stickies: page.sticky_notes.clone(),
            },
            &mut self.document,
        );
        self.selection = None;
        self.dirty_strokes = true;
        true
    }

    pub fn toggle_page_bookmark(&mut self, page_idx: usize) -> bool {
        let Some(page) = self.document.pages.get(page_idx) else {
            return false;
        };
        let before = page.bookmarked;
        self.undo_stack.execute(
            EditCommand::SetPageBookmark {
                page_idx,
                before,
                after: !before,
            },
            &mut self.document,
        );
        true
    }

    pub fn set_page_template_override(
        &mut self,
        page_idx: usize,
        after: Option<PaperTemplate>,
    ) -> bool {
        let Some(page) = self.document.pages.get(page_idx) else {
            return false;
        };
        let before = page.template_override;
        if before == after {
            return false;
        }
        self.undo_stack.execute(
            EditCommand::SetPageTemplateOverride {
                page_idx,
                before,
                after,
            },
            &mut self.document,
        );
        true
    }

    pub fn jump_to_page(&mut self, page_idx: usize) {
        if let Some(rect) = self.document.page_rect_for_mode(page_idx, self.scroll_mode) {
            self.current_page_idx = page_idx;
            let view_w = self.viewport.viewport_width_px / self.viewport.scale_px_per_pt();
            self.viewport.camera_x = rect.min_x + (rect.width() - view_w) * 0.5;
            self.viewport.camera_y = (rect.min_y - 20.0).max(-36.0);
            self.viewport
                .clamp_camera_to_document_for_mode(&self.document, self.scroll_mode);
        }
    }

    pub fn insert_text_box(&mut self, page_idx: usize, x: f32, y: f32) -> Option<TextBoxId> {
        if page_idx >= self.document.pages.len() {
            return None;
        }
        let color = self
            .document
            .effective_background(page_idx)
            .default_ink_color();
        let mut tb = TextBoxItem::new(self.id_gen.next_text_box_id(), x, y, color);
        tb.audio_time = self.active_audio_timestamp;
        let id = tb.id;
        self.undo_stack.execute(
            EditCommand::AddElements {
                page_idx,
                strokes: vec![],
                text_boxes: vec![tb],
                images: vec![],
                sticky_notes: vec![],
            },
            &mut self.document,
        );
        self.selected_text_box = Some((page_idx, id));
        Some(id)
    }

    pub fn insert_image_rgba(
        &mut self,
        page_idx: usize,
        x: f32,
        y: f32,
        width_pt: f32,
        width_px: u32,
        height_px: u32,
        rgba_pixels: Vec<u8>,
    ) -> Option<ImageId> {
        self.insert_image_rgba_animated(
            page_idx,
            x,
            y,
            width_pt,
            width_px,
            height_px,
            rgba_pixels,
            0,
            Vec::new(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_image_rgba_animated(
        &mut self,
        page_idx: usize,
        x: f32,
        y: f32,
        width_pt: f32,
        width_px: u32,
        height_px: u32,
        rgba_pixels: Vec<u8>,
        first_frame_delay_ms: u32,
        anim_frames: Vec<(u32, Vec<u8>)>,
    ) -> Option<ImageId> {
        if page_idx >= self.document.pages.len() {
            return None;
        }
        let mut img = ImageItem::from_rgba(
            self.id_gen.next_image_id(),
            x,
            y,
            width_pt,
            width_px,
            height_px,
            rgba_pixels,
        );
        img.first_frame_delay_ms = first_frame_delay_ms;
        img.anim_frames = anim_frames;
        let id = img.id;
        self.undo_stack.execute(
            EditCommand::AddElements {
                page_idx,
                strokes: vec![],
                text_boxes: vec![],
                images: vec![img],
                sticky_notes: vec![],
            },
            &mut self.document,
        );
        self.selected_image = Some((page_idx, id));
        Some(id)
    }

    pub fn insert_sticky_note(
        &mut self,
        page_idx: usize,
        x: f32,
        y: f32,
        color: StickyColor,
    ) -> Option<StickyNoteId> {
        if page_idx >= self.document.pages.len() {
            return None;
        }
        let sticky = StickyNoteItem::new(self.id_gen.next_sticky_id(), x, y, color);
        let id = sticky.id;
        self.undo_stack.execute(
            EditCommand::AddElements {
                page_idx,
                strokes: vec![],
                text_boxes: vec![],
                images: vec![],
                sticky_notes: vec![sticky],
            },
            &mut self.document,
        );
        self.selected_sticky = Some((page_idx, id));
        Some(id)
    }

    pub fn lasso_copy(&mut self) -> bool {
        let Some(sel) = &self.selection else {
            return false;
        };
        let Some(page) = self.document.pages.get(sel.page_idx) else {
            return false;
        };
        let payload = extract_clipboard(page, sel);
        if payload.is_empty() {
            return false;
        }
        self.clipboard = Some(payload);
        true
    }

    pub fn lasso_delete(&mut self) -> bool {
        let Some(sel) = self.selection.take() else {
            return false;
        };
        let Some(page) = self.document.pages.get(sel.page_idx) else {
            return false;
        };
        let strokes: Vec<_> = page
            .strokes
            .iter()
            .enumerate()
            .filter(|(_, s)| sel.stroke_ids.contains(&s.id))
            .map(|(i, s)| (i, s.clone()))
            .collect();
        let text_boxes: Vec<_> = page
            .text_boxes
            .iter()
            .enumerate()
            .filter(|(_, t)| sel.text_box_ids.contains(&t.id))
            .map(|(i, t)| (i, t.clone()))
            .collect();
        let images: Vec<_> = page
            .images
            .iter()
            .enumerate()
            .filter(|(_, im)| sel.image_ids.contains(&im.id))
            .map(|(i, im)| (i, im.clone()))
            .collect();
        let sticky_notes: Vec<_> = page
            .sticky_notes
            .iter()
            .enumerate()
            .filter(|(_, n)| sel.sticky_ids.contains(&n.id))
            .map(|(i, n)| (i, n.clone()))
            .collect();

        if strokes.is_empty()
            && text_boxes.is_empty()
            && images.is_empty()
            && sticky_notes.is_empty()
        {
            return false;
        }
        self.undo_stack.execute(
            EditCommand::DeleteElements {
                page_idx: sel.page_idx,
                strokes,
                text_boxes,
                images,
                sticky_notes,
            },
            &mut self.document,
        );
        self.dirty_strokes = true;
        true
    }

    pub fn lasso_cut(&mut self) -> bool {
        self.lasso_copy() && self.lasso_delete()
    }

    pub fn lasso_paste(&mut self, offset: (f32, f32)) -> bool {
        let Some(payload) = self.clipboard.clone() else {
            return false;
        };
        let page_idx = self
            .current_page_idx
            .min(self.document.pages.len().saturating_sub(1));
        let (strokes, text_boxes, images, sticky_notes) =
            clone_clipboard_with_offset(&payload, offset.0, offset.1, &self.id_gen);
        let new_sel = SelectionSet {
            page_idx,
            stroke_ids: strokes.iter().map(|s| s.id).collect(),
            text_box_ids: text_boxes.iter().map(|t| t.id).collect(),
            image_ids: images.iter().map(|i| i.id).collect(),
            sticky_ids: sticky_notes.iter().map(|n| n.id).collect(),
            bounds: Rect::empty(),
        };
        self.undo_stack.execute(
            EditCommand::AddElements {
                page_idx,
                strokes,
                text_boxes,
                images,
                sticky_notes,
            },
            &mut self.document,
        );
        if let Some(page) = self.document.pages.get(page_idx) {
            let mut sel = new_sel;
            sel.recompute_bounds(page);
            self.selection = (!sel.is_empty()).then_some(sel);
        }
        self.dirty_strokes = true;
        true
    }

    pub fn lasso_duplicate(&mut self) -> bool {
        self.lasso_copy() && self.lasso_paste((22.0, 22.0))
    }

    pub fn lasso_restyle(&mut self, new_color: Option<ColorRgba>, new_width: Option<f32>) -> bool {
        let Some(sel) = &mut self.selection else {
            return false;
        };
        if sel.stroke_ids.is_empty() {
            return false;
        }
        let Some(page) = self.document.pages.get_mut(sel.page_idx) else {
            return false;
        };
        let before_strokes: Vec<Stroke> = page
            .strokes
            .iter()
            .filter(|s| sel.stroke_ids.contains(&s.id))
            .cloned()
            .collect();
        restyle_selected_strokes(page, sel, new_color, new_width);
        sel.recompute_bounds(page);
        let after_strokes: Vec<Stroke> = page
            .strokes
            .iter()
            .filter(|s| sel.stroke_ids.contains(&s.id))
            .cloned()
            .collect();
        self.undo_stack.push_applied(EditCommand::TransformSelection {
            page_idx: sel.page_idx,
            before_strokes,
            after_strokes,
            before_texts: vec![],
            after_texts: vec![],
            before_images: vec![],
            after_images: vec![],
            before_stickies: vec![],
            after_stickies: vec![],
        });
        self.dirty_strokes = true;
        true
    }

    pub fn lasso_toggle_group(&mut self) -> bool {
        let Some(sel) = &self.selection else {
            return false;
        };
        let Some(page) = self.document.pages.get_mut(sel.page_idx) else {
            return false;
        };
        let already_grouped = page
            .strokes
            .iter()
            .any(|s| sel.stroke_ids.contains(&s.id) && s.group_id.is_some())
            || page
                .text_boxes
                .iter()
                .any(|t| sel.text_box_ids.contains(&t.id) && t.group_id.is_some())
            || page
                .images
                .iter()
                .any(|i| sel.image_ids.contains(&i.id) && i.group_id.is_some())
            || page
                .sticky_notes
                .iter()
                .any(|n| sel.sticky_ids.contains(&n.id) && n.group_id.is_some());
        let next_group = if already_grouped {
            None
        } else {
            Some(self.id_gen.next_group_id())
        };
        set_selection_group(page, sel, next_group);
        true
    }

    pub fn hit_test_image_at_screen(&self, x_px: f32, y_px: f32) -> Option<(usize, ImageId)> {
        let (wx, wy) = self.viewport.screen_to_world(x_px, y_px);
        let (page_idx, (lx, ly)) = self
            .document
            .page_at_world_point_for_mode(wx, wy, self.scroll_mode)?;
        let page = self.document.pages.get(page_idx)?;
        page.images
            .iter()
            .rev()
            .find(|img| img.rect.contains_point(lx, ly))
            .map(|img| (page_idx, img.id))
    }

    /// Hit-tests sticky notes in world coordinates (including sticky notes placed outside the page).
    pub fn hit_test_sticky_at_world(&self, wx: f32, wy: f32) -> Option<(usize, StickyNoteId, (f32, f32))> {
        for p_idx in 0..self.document.pages.len() {
            let Some(page_rect) = self.document.page_rect_for_mode(p_idx, self.scroll_mode) else {
                continue;
            };
            let lx = wx - page_rect.min_x;
            let ly = wy - page_rect.min_y;
            let page = &self.document.pages[p_idx];
            if let Some(sticky) = page.sticky_notes.iter().rev().find(|s| s.rect.contains_point(lx, ly)) {
                return Some((p_idx, sticky.id, (lx, ly)));
            }
        }
        None
    }

    pub fn hit_test_sticky_at_screen(&self, x_px: f32, y_px: f32) -> Option<(usize, StickyNoteId)> {
        let (wx, wy) = self.viewport.screen_to_world(x_px, y_px);
        self.hit_test_sticky_at_world(wx, wy).map(|(p, id, _)| (p, id))
    }

    /// Centers and scales the viewport to show all nodes on an Obsidian-like canvas.
    pub fn fit_canvas_bounds(&mut self) {
        let bounds = self
            .document
            .canvas_board
            .content_bounds()
            .unwrap_or(Rect::from_xywh(0.0, 0.0, 600.0, 400.0));
        let pad = 64.0_f32;
        let world_w = (bounds.width() + pad * 2.0).max(120.0);
        let world_h = (bounds.height() + pad * 2.0).max(120.0);
        let dens = self.viewport.density.max(0.5);
        let zx = self.viewport.viewport_width_px / (world_w * dens);
        let zy = self.viewport.viewport_height_px / (world_h * dens);
        let zoom = zx.min(zy).clamp(0.25, 2.5);
        self.viewport.zoom = zoom;
        let scale = self.viewport.scale_px_per_pt();
        let vis_w = self.viewport.viewport_width_px / scale;
        let vis_h = self.viewport.viewport_height_px / scale;
        let cx = (bounds.min_x + bounds.max_x) * 0.5;
        let cy = (bounds.min_y + bounds.max_y) * 0.5;
        self.viewport.camera_x = cx - vis_w * 0.5;
        self.viewport.camera_y = cy - vis_h * 0.5;
    }

    pub fn has_active_interaction(&self) -> bool {
        self.active_stroke.is_some()
            || self.active_eraser.is_some()
            || self.active_transform.is_some()
            || self.active_lasso_page.is_some()
            || self.laser.active
            || !self.laser.trail.is_empty()
    }

    pub fn process_sample(&mut self, sample: MotionSample) {
        self.last_event_us = self.last_event_us.max(sample.timestamp_us);
        self.telemetry.record_sample(&sample);

        match self.palm_rejection.classify(sample) {
            RoutingDecision::HoverUpdated => {
                self.telemetry.hover_active = self.palm_rejection.hover.active;
                self.telemetry.side_button_held = self.palm_rejection.hover.side_button_held;
                if self.active_stroke.is_none()
                    && self.active_eraser.is_none()
                    && self.active_transform.is_none()
                {
                    self.side_button_eraser_active = self.palm_rejection.hover.side_button_held;
                }
            }
            RoutingDecision::RejectedPalm => {
                self.telemetry.rejected_palm_count = self.palm_rejection.rejected_palm_events;
            }
            RoutingDecision::Ink(ink_sample) => {
                if matches!(ink_sample.action, PointerAction::Down) {
                    self.selected_image = None;
                    self.selected_text_box = None;
                    self.selected_sticky = None;
                    self.selected_canvas_node = None;
                    self.selected_canvas_edge = None;
                    if self.effective_tool() == ActiveTool::Lasso {
                        if let Some(hit) =
                            self.hit_test_image_at_screen(ink_sample.x_px, ink_sample.y_px)
                        {
                            self.selected_image = Some(hit);
                            return;
                        }
                    }
                }
                self.gestures.reset();
                self.telemetry.hover_active = self.palm_rejection.hover.active;
                self.telemetry.side_button_held = self.palm_rejection.hover.side_button_held;
                self.handle_ink_sample(ink_sample);
            }
            RoutingDecision::Gesture(gesture_sample) => {
                match gesture_sample.action {
                    PointerAction::Down => {
                        self.selected_image = None;
                        self.selected_text_box = None;
                        self.selected_sticky = None;
                        self.selected_canvas_node = None;
                        self.selected_canvas_edge = None;
                        self.finger_tap_down_px = Some((gesture_sample.x_px, gesture_sample.y_px));
                    }
                    PointerAction::PointerDown | PointerAction::Cancel => {
                        self.finger_tap_down_px = None;
                    }
                    PointerAction::Up => {
                        if let Some((dx0, dy0)) = self.finger_tap_down_px.take() {
                            let dist =
                                (gesture_sample.x_px - dx0).hypot(gesture_sample.y_px - dy0);
                            if dist <= 10.0 * self.viewport.density.max(1.0) {
                                if let Some(hit_img) = self
                                    .hit_test_image_at_screen(gesture_sample.x_px, gesture_sample.y_px)
                                {
                                    self.selected_image = Some(hit_img);
                                } else if let Some(hit_sticky) = self
                                    .hit_test_sticky_at_screen(gesture_sample.x_px, gesture_sample.y_px)
                                {
                                    self.selected_sticky = Some(hit_sticky);
                                }
                            }
                        }
                    }
                    _ => {}
                }
                let allow_single_pan = self.palm_rejection.config.stylus_only_drawing;
                if let Some(action) = self.gestures.handle_sample(
                    &gesture_sample,
                    self.viewport.density,
                    allow_single_pan,
                ) {
                    self.telemetry.record_gesture(action);
                    match action {
                        GestureAction::Pan { dx_px, dy_px } => {
                            self.viewport.pan_by_screen_delta(dx_px, dy_px);
                            self.viewport
                                .clamp_camera_to_document_for_mode(&self.document, self.scroll_mode);
                        }
                        GestureAction::PinchZoom {
                            scale_factor,
                            anchor_x_px,
                            anchor_y_px,
                            pan_dx_px,
                            pan_dy_px,
                        } => {
                            self.viewport.pan_by_screen_delta(pan_dx_px, pan_dy_px);
                            if !self.zoom_locked {
                                self.viewport.zoom_around_screen_point(
                                    scale_factor,
                                    anchor_x_px,
                                    anchor_y_px,
                                );
                            }
                            self.viewport
                                .clamp_camera_to_document_for_mode(&self.document, self.scroll_mode);
                        }
                        GestureAction::TwoFingerTap => {
                            if self.two_finger_undo_enabled {
                                self.pending_tap_action = Some(action);
                                self.undo();
                            }
                        }
                        GestureAction::ThreeFingerTap => {
                            self.pending_tap_action = Some(action);
                            self.redo();
                        }
                    }
                }
            }
        }
    }

    pub fn tick(&mut self, now_us: u64) {
        let eval_us = now_us.max(self.last_event_us);
        self.laser.decay(eval_us);
        self.evaluate_hold_gestures(eval_us);
    }

    pub fn tick_since_last_event(&mut self, idle_us: u64) {
        let eval_us = self.last_event_us.saturating_add(idle_us);
        self.laser.decay(eval_us);
        self.evaluate_hold_gestures(eval_us);
    }

    fn evaluate_hold_gestures(&mut self, now_us: u64) {
        let Some(active) = &mut self.active_stroke else {
            return;
        };

        if active.snapped_shape.is_none()
            && active.max_travel_pt <= DWELL_RADIUS_PT
            && now_us.saturating_sub(active.down_time_us) >= FILL_LONG_PRESS_US
        {
            let (px, py) = active.down_pt;
            let page_idx = active.page_index;
            if let Some((stroke_id, cur_fill, base_color)) =
                find_topmost_closed_shape_at(&self.document, page_idx, px, py)
            {
                let next_fill = if cur_fill.is_some() {
                    None
                } else {
                    Some(base_color.with_alpha(0.24))
                };
                self.undo_stack.execute(
                    EditCommand::SetShapeFill {
                        page_idx,
                        stroke_id,
                        before: cur_fill,
                        after: next_fill,
                    },
                    &mut self.document,
                );
                self.active_stroke = None;
                self.dirty_strokes = true;
                return;
            }
        }

        if active.snapped_shape.is_none()
            && active.max_travel_pt > 14.0
            && now_us.saturating_sub(active.dwell_start_us) >= SHAPE_DWELL_US
        {
            let is_highlighter = active.stroke.style.tool == StrokeTool::Highlighter;
            let allowed = if is_highlighter {
                self.highlighter_straight_snap
            } else {
                self.auto_shape_enabled
            };
            if !allowed {
                return;
            }
            if let Some(detected) = detect_shape(&active.raw_points, is_highlighter) {
                let meta = ShapeMeta {
                    kind: detected.kind,
                    closed: detected.closed,
                    fill_color: None,
                    control_points: detected.control_points,
                };
                active.stroke.points = detected.points;
                active.stroke.shape = Some(meta.clone());
                active.stroke.recompute_bounds();
                active.snapped_shape = Some(meta);
            }
        }
    }

    fn handle_ink_sample(&mut self, sample: MotionSample) {
        let (wx, wy) = self.viewport.screen_to_world(sample.x_px, sample.y_px);

        match sample.action {
            PointerAction::Down | PointerAction::PointerDown => {
                if self.audio_review_mode {
                    if let Some((page_idx, (lx, ly))) = self
                        .document
                        .page_at_world_point_for_mode(wx, wy, self.scroll_mode)
                    {
                        if let Some(ts) = self.find_audio_timestamp_at(page_idx, lx, ly) {
                            self.pending_audio_seek = Some(ts);
                            return;
                        }
                    }
                }

                self.side_button_eraser_active = sample.buttons.primary_held()
                    || sample.tool_type == ToolType::StylusEraser;

                match self.effective_tool() {
                    ActiveTool::Eraser => self.begin_eraser(wx, wy),
                    ActiveTool::Lasso => self.begin_lasso_or_transform(wx, wy),
                    ActiveTool::Text => {
                        if let Some((page_idx, (lx, ly))) = self
                            .document
                            .page_at_world_point_for_mode(wx, wy, self.scroll_mode)
                        {
                            self.current_page_idx = page_idx;
                            self.insert_text_box(page_idx, lx, ly);
                        }
                    }
                    ActiveTool::Laser => self.laser.on_down(wx, wy, sample.timestamp_us),
                    ActiveTool::Pen | ActiveTool::Pencil | ActiveTool::Highlighter => {
                        self.begin_stroke(wx, wy, &sample);
                    }
                }
            }
            PointerAction::Move => {
                if self.active_eraser.is_some() {
                    self.continue_eraser(wx, wy);
                } else if self.active_transform.is_some() {
                    self.continue_transform(wx, wy);
                } else if self.active_lasso_page.is_some() {
                    self.continue_lasso(wx, wy);
                } else if self.laser.active {
                    self.laser.on_move(wx, wy, sample.timestamp_us);
                } else if self.active_stroke.is_some() {
                    self.continue_stroke(wx, wy, &sample);
                }
            }
            PointerAction::Up | PointerAction::PointerUp => {
                if self.active_eraser.is_some() {
                    self.continue_eraser(wx, wy);
                    self.finish_eraser();
                } else if self.active_transform.is_some() {
                    self.continue_transform(wx, wy);
                    self.finish_transform();
                } else if self.active_lasso_page.is_some() {
                    self.continue_lasso(wx, wy);
                    self.finish_lasso();
                } else if self.laser.active {
                    self.laser.on_up(sample.timestamp_us);
                } else if self.active_stroke.is_some() {
                    self.continue_stroke(wx, wy, &sample);
                    self.finish_stroke();
                }
                self.side_button_eraser_active = sample.buttons.primary_held();
            }
            PointerAction::Cancel => {
                self.cancel_active_operation();
                self.side_button_eraser_active = false;
            }
            _ => {}
        }
    }

    fn begin_lasso_or_transform(&mut self, wx: f32, wy: f32) {
        if let Some(sel) = &self.selection {
            if let Some((lx, ly)) = self
                .document
                .world_to_page_local_for_mode(sel.page_idx, wx, wy, self.scroll_mode)
            {
                let tol = 18.0 / self.viewport.zoom.max(0.25);
                if let Some(handle) = hit_test_transform_handle(sel.bounds, lx, ly, tol) {
                    if let Some(page) = self.document.pages.get(sel.page_idx) {
                        let before_strokes = page
                            .strokes
                            .iter()
                            .filter(|s| sel.stroke_ids.contains(&s.id))
                            .cloned()
                            .collect();
                        let before_texts = page
                            .text_boxes
                            .iter()
                            .filter(|t| sel.text_box_ids.contains(&t.id))
                            .cloned()
                            .collect();
                        let before_images = page
                            .images
                            .iter()
                            .filter(|i| sel.image_ids.contains(&i.id))
                            .cloned()
                            .collect();
                        let before_stickies = page
                            .sticky_notes
                            .iter()
                            .filter(|n| sel.sticky_ids.contains(&n.id))
                            .cloned()
                            .collect();

                        let center = (
                            (sel.bounds.min_x + sel.bounds.max_x) * 0.5,
                            (sel.bounds.min_y + sel.bounds.max_y) * 0.5,
                        );
                        self.active_transform = Some(ActiveTransformSession {
                            page_index: sel.page_idx,
                            handle,
                            last_pt: (lx, ly),
                            center,
                            initial_bounds: sel.bounds,
                            before_strokes,
                            before_texts,
                            before_images,
                            before_stickies,
                            changed: false,
                        });
                        return;
                    }
                }
            }
        }

        // Start a new Lasso selection path.
        self.selection = None;
        self.active_lasso_path.clear();
        if let Some((page_idx, (lx, ly))) = self
            .document
            .page_at_world_point_for_mode(wx, wy, self.scroll_mode)
        {
            self.current_page_idx = page_idx;
            self.active_lasso_page = Some(page_idx);
            self.active_lasso_path.push((lx, ly));
        }
    }

    fn continue_lasso(&mut self, wx: f32, wy: f32) {
        let Some(page_idx) = self.active_lasso_page else {
            return;
        };
        if let Some((lx, ly)) =
            self.document
                .world_to_page_local_for_mode(page_idx, wx, wy, self.scroll_mode)
        {
            if let Some(&(px, py)) = self.active_lasso_path.last() {
                if (lx - px).hypot(ly - py) < 2.0 {
                    return;
                }
            }
            self.active_lasso_path.push((lx, ly));
        }
    }

    fn finish_lasso(&mut self) {
        let Some(page_idx) = self.active_lasso_page.take() else {
            return;
        };
        let path = std::mem::take(&mut self.active_lasso_path);
        let Some(page) = self.document.pages.get(page_idx) else {
            return;
        };
        self.selection = match self.lasso_mode {
            LassoMode::Freeform => select_in_freeform(page, page_idx, &path),
            LassoMode::Rectangular => {
                if path.len() >= 2 {
                    let a = path[0];
                    let b = *path.last().unwrap();
                    let rect = Rect {
                        min_x: a.0.min(b.0),
                        min_y: a.1.min(b.1),
                        max_x: a.0.max(b.0),
                        max_y: a.1.max(b.1),
                    };
                    select_in_rect(page, page_idx, rect)
                } else {
                    None
                }
            }
        };
    }

    fn continue_transform(&mut self, wx: f32, wy: f32) {
        let (Some(tx), Some(sel)) = (&mut self.active_transform, &mut self.selection) else {
            return;
        };
        let Some((lx, ly)) =
            self.document
                .world_to_page_local_for_mode(tx.page_index, wx, wy, self.scroll_mode)
        else {
            return;
        };
        let Some(page) = self.document.pages.get_mut(tx.page_index) else {
            return;
        };

        let dx = lx - tx.last_pt.0;
        let dy = ly - tx.last_pt.1;
        if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
            return;
        }
        tx.changed = true;

        match tx.handle {
            TransformHandle::Move => {
                translate_selection(page, sel, dx, dy);
            }
            TransformHandle::RotateTop => {
                let prev_a = (tx.last_pt.1 - tx.center.1).atan2(tx.last_pt.0 - tx.center.0);
                let cur_a = (ly - tx.center.1).atan2(lx - tx.center.0);
                rotate_selection(page, sel, tx.center, cur_a - prev_a);
            }
            TransformHandle::ScaleTopLeft
            | TransformHandle::ScaleTopRight
            | TransformHandle::ScaleBottomLeft
            | TransformHandle::ScaleBottomRight => {
                let pivot = match tx.handle {
                    TransformHandle::ScaleTopLeft => (tx.initial_bounds.max_x, tx.initial_bounds.max_y),
                    TransformHandle::ScaleTopRight => (tx.initial_bounds.min_x, tx.initial_bounds.max_y),
                    TransformHandle::ScaleBottomLeft => (tx.initial_bounds.max_x, tx.initial_bounds.min_y),
                    _ => (tx.initial_bounds.min_x, tx.initial_bounds.min_y),
                };
                let old_dx = (tx.last_pt.0 - pivot.0).abs().max(8.0);
                let old_dy = (tx.last_pt.1 - pivot.1).abs().max(8.0);
                let new_dx = (lx - pivot.0).abs().max(8.0);
                let new_dy = (ly - pivot.1).abs().max(8.0);
                let sx = (new_dx / old_dx).clamp(0.5, 2.0);
                let sy = (new_dy / old_dy).clamp(0.5, 2.0);
                scale_selection(page, sel, pivot, sx, sy);
            }
        }
        tx.last_pt = (lx, ly);
        self.dirty_strokes = true;
    }

    fn finish_transform(&mut self) {
        let Some(tx) = self.active_transform.take() else {
            return;
        };
        if !tx.changed {
            return;
        }
        let Some(sel) = &self.selection else {
            return;
        };
        let Some(page) = self.document.pages.get(tx.page_index) else {
            return;
        };
        let after_strokes = page
            .strokes
            .iter()
            .filter(|s| sel.stroke_ids.contains(&s.id))
            .cloned()
            .collect();
        let after_texts = page
            .text_boxes
            .iter()
            .filter(|t| sel.text_box_ids.contains(&t.id))
            .cloned()
            .collect();
        let after_images = page
            .images
            .iter()
            .filter(|i| sel.image_ids.contains(&i.id))
            .cloned()
            .collect();
        let after_stickies = page
            .sticky_notes
            .iter()
            .filter(|n| sel.sticky_ids.contains(&n.id))
            .cloned()
            .collect();

        self.undo_stack.push_applied(EditCommand::TransformSelection {
            page_idx: tx.page_index,
            before_strokes: tx.before_strokes,
            after_strokes,
            before_texts: tx.before_texts,
            after_texts,
            before_images: tx.before_images,
            after_images,
            before_stickies: tx.before_stickies,
            after_stickies,
        });
        self.dirty_strokes = true;
    }

    fn begin_stroke(&mut self, wx: f32, wy: f32, sample: &MotionSample) {
        let vp_w = self.viewport.viewport_width_px;
        let vp_h = self.viewport.viewport_height_px;
        let from_loupe = self.zoom_window.contains_screen_point(sample.x_px, sample.y_px, vp_w, vp_h);

        let mut started_sticky_bounds: Option<Rect> = None;
        let mut started_sticky_id: Option<StickyNoteId> = None;
        let (page_index, (lx, ly)) = if from_loupe {
            let p_idx = self
                .zoom_window
                .page_idx
                .min(self.document.pages.len().saturating_sub(1));
            (
                p_idx,
                self.zoom_window
                    .loupe_screen_to_page_local(sample.x_px, sample.y_px, vp_w, vp_h),
            )
        } else if let Some(hit) =
            self.document
                .page_at_world_point_for_mode(wx, wy, self.scroll_mode)
        {
            // Check if the down point is on a sticky note sitting on top of the page.
            if let Some(s) = self
                .document
                .pages
                .get(hit.0)
                .and_then(|p| p.sticky_notes.iter().rev().find(|s| s.rect.contains_point(hit.1 .0, hit.1 .1)))
            {
                started_sticky_id = Some(s.id);
            }
            hit
        } else if let Some((p_idx, s_id, local)) = self.hit_test_sticky_at_world(wx, wy) {
            started_sticky_id = Some(s_id);
            started_sticky_bounds = self
                .document
                .pages
                .get(p_idx)
                .and_then(|p| p.sticky_notes.iter().find(|s| s.id == s_id))
                .map(|s| s.rect);
            (p_idx, local)
        } else {
            return;
        };

        self.current_page_idx = page_index;
        let style = self.current_draw_style();
        let eff_smoothing = if style.note_brush && style.tool == StrokeTool::Pen {
            self.note_brush_smoothing
        } else {
            self.smoothing
        };
        self.smoother
            .set_note_brush(style.note_brush && style.tool == StrokeTool::Pen);
        self.smoother.set_smoothing(eff_smoothing);
        self.smoother.reset();

        let raw_pt = StrokePoint {
            x: lx,
            y: ly,
            pressure: self.pressure_curve.evaluate(sample.pressure),
            tilt: sample.tilt_rad,
            orientation: sample.orientation_rad,
            timestamp_us: sample.timestamp_us,
            audio_time: self.active_audio_timestamp,
        };
        let smoothed_pt = self.smoother.filter_point(raw_pt);

        let mut stroke = Stroke::new(self.id_gen.next_stroke_id(), style);
        stroke.sticky_id = started_sticky_id;
        stroke.push_point(smoothed_pt);

        self.active_stroke = Some(ActiveStroke {
            page_index,
            stroke,
            raw_points: vec![raw_pt],
            down_pt: (lx, ly),
            down_time_us: sample.timestamp_us,
            max_travel_pt: 0.0,
            dwell_anchor_pt: (lx, ly),
            dwell_start_us: sample.timestamp_us,
            snapped_shape: None,
            from_zoom_window: from_loupe,
            sticky_bounds: started_sticky_bounds,
        });
    }

    fn continue_stroke(&mut self, wx: f32, wy: f32, sample: &MotionSample) {
        let vp_w = self.viewport.viewport_width_px;
        let vp_h = self.viewport.viewport_height_px;

        let (page_index, from_zoom_window, sticky_bounds) = {
            let Some(active) = &self.active_stroke else {
                return;
            };
            (active.page_index, active.from_zoom_window, active.sticky_bounds)
        };

        let (lx, ly) = if from_zoom_window {
            self.zoom_window
                .loupe_screen_to_page_local(sample.x_px, sample.y_px, vp_w, vp_h)
        } else if let Some(pt) =
            self.document
                .world_to_page_local_for_mode(page_index, wx, wy, self.scroll_mode)
        {
            pt
        } else {
            return;
        };

        if !self.document.infinite_canvas {
            if let Some(sb) = sticky_bounds {
                if !sb.contains_point(lx, ly) {
                    let cx = lx.clamp(sb.min_x, sb.max_x);
                    let cy = ly.clamp(sb.min_y, sb.max_y);
                    let edge_pt = StrokePoint {
                        x: cx,
                        y: cy,
                        pressure: self.pressure_curve.evaluate(sample.pressure),
                        tilt: sample.tilt_rad,
                        orientation: sample.orientation_rad,
                        timestamp_us: sample.timestamp_us,
                        audio_time: self.active_audio_timestamp,
                    };
                    let smoothed_pt = self.smoother.filter_point(edge_pt);
                    let clamped_smoothed = StrokePoint {
                        x: smoothed_pt.x.clamp(sb.min_x, sb.max_x),
                        y: smoothed_pt.y.clamp(sb.min_y, sb.max_y),
                        ..smoothed_pt
                    };
                    if let Some(active) = &mut self.active_stroke {
                        active.raw_points.push(edge_pt);
                        active.stroke.push_point(clamped_smoothed);
                    }
                    self.finish_stroke();
                    return;
                }
            } else if let Some(page) = self.document.pages.get(page_index) {
                let (pw, ph) = page.size.dimensions();
                let on_sticky = page
                    .sticky_notes
                    .iter()
                    .any(|s| s.rect.contains_point(lx, ly));
                if !on_sticky && (lx < 0.0 || ly < 0.0 || lx > pw || ly > ph) {
                    let prev_opt = self
                        .active_stroke
                        .as_ref()
                        .and_then(|a| a.raw_points.last().copied());
                    if let Some(prev) = prev_opt {
                        if let Some(t) = clip_segment_exit_t((prev.x, prev.y), (lx, ly), pw, ph) {
                            let bx = (prev.x + (lx - prev.x) * t).clamp(0.0, pw);
                            let by = (prev.y + (ly - prev.y) * t).clamp(0.0, ph);
                            if (bx - prev.x).hypot(by - prev.y) > 1e-3 {
                                let p_end = self.pressure_curve.evaluate(sample.pressure);
                                let edge_pt = StrokePoint {
                                    x: bx,
                                    y: by,
                                    pressure: prev.pressure + (p_end - prev.pressure) * t,
                                    tilt: prev.tilt + (sample.tilt_rad - prev.tilt) * t,
                                    orientation: prev.orientation
                                        + (sample.orientation_rad - prev.orientation) * t,
                                    timestamp_us: sample.timestamp_us,
                                    audio_time: self.active_audio_timestamp,
                                };
                                let smoothed_pt = self.smoother.filter_point(edge_pt);
                                let clamped_smoothed = StrokePoint {
                                    x: smoothed_pt.x.clamp(0.0, pw),
                                    y: smoothed_pt.y.clamp(0.0, ph),
                                    ..smoothed_pt
                                };
                                if let Some(active) = &mut self.active_stroke {
                                    active.raw_points.push(edge_pt);
                                    active.stroke.push_point(clamped_smoothed);
                                }
                            }
                        }
                    }
                    self.finish_stroke();
                    return;
                }
            }
        }

        let Some(active) = &mut self.active_stroke else {
            return;
        };

        let travel = (lx - active.down_pt.0).hypot(ly - active.down_pt.1);
        active.max_travel_pt = active.max_travel_pt.max(travel);

        if active.snapped_shape.is_some() {
            return;
        }

        let dwell_dist = (lx - active.dwell_anchor_pt.0).hypot(ly - active.dwell_anchor_pt.1);
        if dwell_dist > DWELL_RADIUS_PT {
            active.dwell_anchor_pt = (lx, ly);
            active.dwell_start_us = sample.timestamp_us;
        }

        let raw_pt = StrokePoint {
            x: lx,
            y: ly,
            pressure: self.pressure_curve.evaluate(sample.pressure),
            tilt: sample.tilt_rad,
            orientation: sample.orientation_rad,
            timestamp_us: sample.timestamp_us,
            audio_time: self.active_audio_timestamp,
        };
        let smoothed_pt = self.smoother.filter_point(raw_pt);
        let final_pt = if !self.document.infinite_canvas {
            if let Some(sb) = active.sticky_bounds {
                StrokePoint {
                    x: smoothed_pt.x.clamp(sb.min_x, sb.max_x),
                    y: smoothed_pt.y.clamp(sb.min_y, sb.max_y),
                    ..smoothed_pt
                }
            } else if let Some(page) = self.document.pages.get(active.page_index) {
                let (pw, ph) = page.size.dimensions();
                StrokePoint {
                    x: smoothed_pt.x.clamp(0.0, pw),
                    y: smoothed_pt.y.clamp(0.0, ph),
                    ..smoothed_pt
                }
            } else {
                smoothed_pt
            }
        } else {
            smoothed_pt
        };
        active.raw_points.push(raw_pt);
        active.stroke.push_point(final_pt);

        self.evaluate_hold_gestures(sample.timestamp_us);
    }

    fn finish_stroke(&mut self) {
        let Some(mut active) = self.active_stroke.take() else {
            return;
        };
        if active.stroke.points.is_empty() {
            return;
        }
        if active.snapped_shape.is_none() && active.stroke.points.len() >= 3 {
            if active.stroke.style.note_brush && active.stroke.style.tool == StrokeTool::Pen {
                active.stroke.points =
                    smooth_note_brush_points(&active.stroke.points, self.note_brush_smoothing);
            } else if active.stroke.points.len() < crate::smoothing::MAX_SUBDIVIDED_STROKE_POINTS {
                let base_pts = if self.smoothing >= 35
                    && active.stroke.points.len() * 2 < crate::smoothing::MAX_SUBDIVIDED_STROKE_POINTS
                {
                    let passes = if self.smoothing >= 75
                        && active.stroke.points.len() * 4
                            < crate::smoothing::MAX_SUBDIVIDED_STROKE_POINTS
                    {
                        2
                    } else {
                        1
                    };
                    chaikin_smooth(&active.stroke.points, passes)
                } else {
                    active.stroke.points.clone()
                };
                if base_pts.len() < crate::smoothing::MAX_SUBDIVIDED_STROKE_POINTS / 2 {
                    let subdivided = catmull_rom_subdivide_adaptive(&base_pts, 0.65);
                    active.stroke.points = subdivided;
                } else {
                    active.stroke.points = base_pts;
                }
            }
        }
        if !self.document.infinite_canvas {
            if let Some(sb) = active.sticky_bounds {
                for pt in &mut active.stroke.points {
                    pt.x = pt.x.clamp(sb.min_x, sb.max_x);
                    pt.y = pt.y.clamp(sb.min_y, sb.max_y);
                }
            } else if let Some(page) = self.document.pages.get(active.page_index) {
                let (pw, ph) = page.size.dimensions();
                let touches_sticky = active.stroke.points.iter().any(|pt| {
                    page.sticky_notes
                        .iter()
                        .any(|s| s.rect.contains_point(pt.x, pt.y))
                });
                if !touches_sticky {
                    for pt in &mut active.stroke.points {
                        pt.x = pt.x.clamp(0.0, pw);
                        pt.y = pt.y.clamp(0.0, ph);
                    }
                }
            }
        }
        active.stroke.recompute_bounds();
        self.last_committed_color = Some(active.stroke.style.color);
        let end_pt = active
            .stroke
            .points
            .last()
            .map(|p| (p.x, p.y))
            .unwrap_or(active.down_pt);

        self.undo_stack.execute(
            EditCommand::AddStroke {
                page_idx: active.page_index,
                stroke: active.stroke,
            },
            &mut self.document,
        );
        self.dirty_strokes = true;

        if active.from_zoom_window {
            if let Some(page) = self.document.pages.get(active.page_index) {
                self.zoom_window
                    .check_auto_advance(end_pt, page.size.dimensions());
            }
        }
    }

    fn begin_eraser(&mut self, wx: f32, wy: f32) {
        let (page_index, (lx, ly)) = if let Some(hit) = self
            .document
            .page_at_world_point_for_mode(wx, wy, self.scroll_mode)
        {
            hit
        } else if let Some((p_idx, _, local)) = self.hit_test_sticky_at_world(wx, wy) {
            (p_idx, local)
        } else {
            return;
        };
        let initial_snapshot = self
            .document
            .pages
            .get(page_index)
            .map(|p| p.strokes.clone())
            .unwrap_or_default();
        self.active_eraser = Some(ActiveEraserSession {
            page_index,
            last_pt: (lx, ly),
            initial_snapshot,
            whole_removed: Vec::new(),
            changed: false,
        });
        self.apply_eraser_step(lx, ly);
    }

    fn continue_eraser(&mut self, wx: f32, wy: f32) {
        let Some(eraser) = &self.active_eraser else {
            return;
        };
        let Some((lx, ly)) =
            self.document
                .world_to_page_local_for_mode(eraser.page_index, wx, wy, self.scroll_mode)
        else {
            return;
        };
        self.apply_eraser_step(lx, ly);
    }

    fn apply_eraser_step(&mut self, lx: f32, ly: f32) {
        let Some(eraser) = &mut self.active_eraser else {
            return;
        };
        let Some(page) = self.document.pages.get_mut(eraser.page_index) else {
            return;
        };
        let radius = self.eraser_radius_pt / self.viewport.zoom.max(0.1);
        let (ax, ay) = eraser.last_pt;
        eraser.last_pt = (lx, ly);

        match self.eraser_mode {
            EraserMode::Whole => {
                const MAX_SWEEP_STEPS: usize = 32;
                let dist = (lx - ax).hypot(ly - ay);
                let steps = ((dist / (radius * 0.5).max(2.0)).ceil() as usize).clamp(1, MAX_SWEEP_STEPS);
                let mut hit_ids = std::collections::HashSet::new();
                for s in 0..=steps {
                    let t = s as f32 / steps as f32;
                    let cx = ax + (lx - ax) * t;
                    let cy = ay + (ly - ay) * t;
                    for stroke in &page.strokes {
                        if !hit_ids.contains(&stroke.id) && stroke_hit_test(stroke, cx, cy, radius) {
                            hit_ids.insert(stroke.id);
                        }
                    }
                }
                if !hit_ids.is_empty() {
                    eraser.changed = true;
                    page.strokes.retain(|s| !hit_ids.contains(&s.id));
                    let remaining_ids: std::collections::HashSet<StrokeId> =
                        page.strokes.iter().map(|s| s.id).collect();
                    eraser.whole_removed = eraser
                        .initial_snapshot
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| !remaining_ids.contains(&s.id))
                        .map(|(i, s)| (i, s.clone()))
                        .collect();
                    self.dirty_strokes = true;
                }
            }
            EraserMode::Partial => {
                let (next_strokes, step_changed) = split_strokes_by_eraser_sweep(
                    &page.strokes,
                    ax,
                    ay,
                    lx,
                    ly,
                    radius,
                    &self.id_gen,
                );
                if step_changed {
                    page.strokes = next_strokes;
                    eraser.changed = true;
                    self.dirty_strokes = true;
                }
            }
        }
    }

    fn finish_eraser(&mut self) {
        let Some(eraser) = self.active_eraser.take() else {
            return;
        };
        if !eraser.changed {
            return;
        }
        match self.eraser_mode {
            EraserMode::Whole => {
                if !eraser.whole_removed.is_empty() {
                    self.undo_stack.push_applied(EditCommand::DeleteStrokes {
                        page_idx: eraser.page_index,
                        removed: eraser.whole_removed,
                    });
                }
            }
            EraserMode::Partial => {
                let current_strokes = self
                    .document
                    .pages
                    .get(eraser.page_index)
                    .map(|p| p.strokes.as_slice())
                    .unwrap_or(&[]);
                let removed: Vec<(usize, Stroke)> = eraser
                    .initial_snapshot
                    .iter()
                    .enumerate()
                    .filter(|(_, orig)| !current_strokes.iter().any(|cur| cur.id == orig.id))
                    .map(|(idx, orig)| (idx, orig.clone()))
                    .collect();
                let added: Vec<Stroke> = current_strokes
                    .iter()
                    .filter(|cur| !eraser.initial_snapshot.iter().any(|orig| orig.id == cur.id))
                    .cloned()
                    .collect();
                if !removed.is_empty() || !added.is_empty() {
                    self.undo_stack.push_applied(EditCommand::ReplaceStrokes {
                        page_idx: eraser.page_index,
                        removed,
                        added,
                    });
                }
            }
        }
    }

    fn cancel_active_operation(&mut self) {
        self.active_stroke = None;
        self.active_lasso_path.clear();
        self.active_lasso_page = None;
        self.laser.active = false;
        self.laser.current_pos = None;
        if let Some(tx) = self.active_transform.take() {
            if tx.changed {
                if let Some(page) = self.document.pages.get_mut(tx.page_index) {
                    for s in tx.before_strokes {
                        if let Some(slot) = page.strokes.iter_mut().find(|x| x.id == s.id) {
                            *slot = s;
                        }
                    }
                    for t in tx.before_texts {
                        if let Some(slot) = page.text_boxes.iter_mut().find(|x| x.id == t.id) {
                            *slot = t;
                        }
                    }
                    for i in tx.before_images {
                        if let Some(slot) = page.images.iter_mut().find(|x| x.id == i.id) {
                            *slot = i;
                        }
                    }
                    for n in tx.before_stickies {
                        if let Some(slot) = page.sticky_notes.iter_mut().find(|x| x.id == n.id) {
                            *slot = n;
                        }
                    }
                    if let Some(sel) = &mut self.selection {
                        sel.recompute_bounds(page);
                    }
                    self.dirty_strokes = true;
                }
            }
        }
        if let Some(eraser) = self.active_eraser.take() {
            if eraser.changed {
                if let Some(page) = self.document.pages.get_mut(eraser.page_index) {
                    page.strokes = eraser.initial_snapshot;
                    self.dirty_strokes = true;
                }
            }
        }
    }

    pub fn hover_world_pos(&self) -> Option<(f32, f32)> {
        if self.palm_rejection.hover.active {
            Some(
                self.viewport
                    .screen_to_world(self.palm_rejection.hover.x_px, self.palm_rejection.hover.y_px),
            )
        } else {
            None
        }
    }

    /// World position of the eraser while actively pressed and dragging on a page.
    pub fn active_eraser_world_pos(&self) -> Option<(f32, f32)> {
        let eraser = self.active_eraser.as_ref()?;
        let rect = self
            .document
            .page_rect_for_mode(eraser.page_index, self.scroll_mode)?;
        Some((rect.min_x + eraser.last_pt.0, rect.min_y + eraser.last_pt.1))
    }

    pub fn total_committed_strokes(&self) -> usize {
        self.document.pages.iter().map(|p| p.strokes.len()).sum()
    }

    /// Finds the audio timestamp attached to a stroke or text box near `(lx, ly)` on `page_idx`.
    pub fn find_audio_timestamp_at(&self, page_idx: usize, lx: f32, ly: f32) -> Option<AudioTimestamp> {
        let page = self.document.pages.get(page_idx)?;
        for stroke in page.strokes.iter().rev() {
            if stroke_hit_test(stroke, lx, ly, 12.0) {
                if let Some(ts) = stroke.points.iter().find_map(|p| p.audio_time) {
                    return Some(ts);
                }
            }
        }
        for tb in page.text_boxes.iter().rev() {
            if tb.rect.contains_point(lx, ly) {
                if let Some(ts) = tb.audio_time {
                    return Some(ts);
                }
            }
        }
        None
    }
}

fn find_topmost_closed_shape_at(
    doc: &NoteDocument,
    page_idx: usize,
    x: f32,
    y: f32,
) -> Option<(StrokeId, Option<ColorRgba>, ColorRgba)> {
    let page = doc.pages.get(page_idx)?;
    for stroke in page.strokes.iter().rev() {
        if let Some(shape) = &stroke.shape {
            if shape.closed && point_in_closed_stroke(stroke, x, y) {
                return Some((stroke.id, shape.fill_color, stroke.style.color));
            }
        }
    }
    None
}

/// Returns the smallest intersection parameter `t` in `[0.0, 1.0]` where segment `a -> b`
/// exits the axis-aligned rectangle `[0.0, pw] x [0.0, ph]`.
fn clip_segment_exit_t(a: (f32, f32), b: (f32, f32), pw: f32, ph: f32) -> Option<f32> {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let mut t_exit = 1.0_f32;
    let mut hit = false;
    if dx < 0.0 && b.0 < 0.0 {
        let t = (0.0 - a.0) / dx;
        if (0.0..=t_exit).contains(&t) {
            t_exit = t;
            hit = true;
        }
    } else if dx > 0.0 && b.0 > pw {
        let t = (pw - a.0) / dx;
        if (0.0..=t_exit).contains(&t) {
            t_exit = t;
            hit = true;
        }
    }
    if dy < 0.0 && b.1 < 0.0 {
        let t = (0.0 - a.1) / dy;
        if (0.0..=t_exit).contains(&t) {
            t_exit = t;
            hit = true;
        }
    } else if dy > 0.0 && b.1 > ph {
        let t = (ph - a.1) / dy;
        if (0.0..=t_exit).contains(&t) {
            t_exit = t;
            hit = true;
        }
    }
    hit.then_some(t_exit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_brush_toggle_and_smoothing_pipeline() {
        let mut ctrl = CanvasController::default();
        assert!(ctrl.pen_style.note_brush);
        ctrl.pen_style.width_pt = 4.2;
        ctrl.note_brush_smoothing = 72;

        ctrl.select_brush(BrushKind::TechnicalPen);
        assert!(!ctrl.pen_style.note_brush);
        assert!((ctrl.pen_style.width_pt - BrushKind::TechnicalPen.default_width_pt()).abs() < 1e-4);
        ctrl.pen_style.width_pt = 9.0;
        ctrl.smoothing = 12;

        // Switching back to Note Brush restores Note Brush's own width & smoothing.
        ctrl.select_note_brush();
        assert!(ctrl.pen_style.note_brush);
        assert_eq!(ctrl.active_tool, ActiveTool::Pen);
        assert!((ctrl.pen_style.width_pt - 4.2).abs() < 1e-4);
        assert_eq!(ctrl.note_brush_smoothing, 72);

        // Switching back to TechnicalPen restores TechnicalPen's custom width & smoothing.
        ctrl.select_brush(BrushKind::TechnicalPen);
        assert!(!ctrl.pen_style.note_brush);
        assert!((ctrl.pen_style.width_pt - 9.0).abs() < 1e-4);
        assert_eq!(ctrl.smoothing, 12);

        let raw = vec![
            StrokePoint {
                x: 0.0,
                y: 0.0,
                pressure: 0.2,
                tilt: 0.0,
                orientation: 0.0,
                timestamp_us: 0,
                audio_time: None,
            },
            StrokePoint {
                x: 10.0,
                y: 0.0,
                pressure: 0.9,
                tilt: 0.0,
                orientation: 0.0,
                timestamp_us: 4000,
                audio_time: None,
            },
            StrokePoint {
                x: 10.0,
                y: 10.0,
                pressure: 0.4,
                tilt: 0.0,
                orientation: 0.0,
                timestamp_us: 8000,
                audio_time: None,
            },
        ];
        let sub = smooth_note_brush_points(&raw, 55);
        assert!(sub.len() > 15);
        assert!(sub.iter().all(|p| p.pressure >= 0.02 && p.pressure <= 1.0));
    }

    #[test]
    fn infinite_canvas_allows_unbounded_coords_and_panning() {
        let id_gen = IdGenerator::default();
        let doc = NoteDocument::new_infinite(&id_gen, "Infinite");
        assert!(doc.infinite_canvas);
        let origin_rect = doc
            .page_rect_for_mode(0, ScrollMode::VerticalContinuous)
            .unwrap();
        assert_eq!((origin_rect.min_x, origin_rect.min_y), (0.0, 0.0));
        let hit = doc.page_at_world_point_for_mode(-5000.0, 9000.0, ScrollMode::VerticalContinuous);
        assert_eq!(hit, Some((0, (-5000.0, 9000.0))));

        let mut vp = ViewportState::new(1600.0, 1000.0, 2.0);
        vp.camera_x = -8000.0;
        vp.camera_y = 12000.0;
        vp.clamp_camera_to_document_for_mode(&doc, ScrollMode::VerticalContinuous);
        assert_eq!(vp.camera_x, -8000.0);
        assert_eq!(vp.camera_y, 12000.0);
    }

    #[test]
    fn stroke_stops_and_clips_at_page_boundary() {
        let mut ctrl = CanvasController::new(1600.0, 1200.0, 2.0);
        assert!(!ctrl.document.infinite_canvas);
        let page_rect = ctrl
            .document
            .page_rect_for_mode(0, ctrl.scroll_mode)
            .expect("page 0 rect");
        let (pw, ph) = ctrl.document.pages[0].size.dimensions();

        let to_screen = |wx: f32, wy: f32| -> (f32, f32) { ctrl.viewport.world_to_screen(wx, wy) };
        let (sx0, sy0) = to_screen(page_rect.max_x - 20.0, page_rect.min_y + 100.0);
        let (sx1, sy1) = to_screen(page_rect.max_x - 5.0, page_rect.min_y + 100.0);
        let (sx2, sy2) = to_screen(page_rect.max_x + 80.0, page_rect.min_y + 100.0);
        let (sx3, sy3) = to_screen(page_rect.max_x + 160.0, page_rect.min_y + 120.0);

        let mk = |action: PointerAction, x_px: f32, y_px: f32, ts: u64| MotionSample {
            pointer_id: 0,
            tool_type: ToolType::Stylus,
            action,
            x_px,
            y_px,
            pressure: 0.6,
            tilt_rad: 0.0,
            orientation_rad: 0.0,
            buttons: crate::input::StylusButtons::default(),
            timestamp_us: ts,
            is_historical: false,
        };

        ctrl.process_sample(mk(PointerAction::Down, sx0, sy0, 1_000));
        ctrl.process_sample(mk(PointerAction::Move, sx1, sy1, 5_000));
        ctrl.process_sample(mk(PointerAction::Move, sx2, sy2, 9_000));
        // Once dragged outside, active stroke should already have finished cleanly.
        assert!(ctrl.active_stroke.is_none());
        ctrl.process_sample(mk(PointerAction::Move, sx3, sy3, 13_000));
        ctrl.process_sample(mk(PointerAction::Up, sx3, sy3, 17_000));

        let strokes = &ctrl.document.pages[0].strokes;
        assert_eq!(strokes.len(), 1);
        for pt in &strokes[0].points {
            assert!(pt.x >= 0.0 && pt.x <= pw, "x out of page: {} > {}", pt.x, pw);
            assert!(pt.y >= 0.0 && pt.y <= ph, "y out of page: {} > {}", pt.y, ph);
        }
    }

    #[test]
    fn image_deselects_on_stylus_and_finger_down_outside() {
        let mut ctrl = CanvasController::new(1600.0, 1200.0, 2.0);
        let id = ctrl
            .insert_image_rgba(0, 50.0, 50.0, 100.0, 2, 2, vec![255u8; 16])
            .expect("insert image");
        assert_eq!(ctrl.selected_image, Some((0, id)));

        // Finger tap outside deselects the image.
        let mk = |tool_type: ToolType, action: PointerAction, ts: u64| MotionSample {
            pointer_id: 1,
            tool_type,
            action,
            x_px: 400.0,
            y_px: 400.0,
            pressure: 0.5,
            tilt_rad: 0.0,
            orientation_rad: 0.0,
            buttons: crate::input::StylusButtons::default(),
            timestamp_us: ts,
            is_historical: false,
        };
        ctrl.process_sample(mk(ToolType::Finger, PointerAction::Down, 1_000));
        assert_eq!(ctrl.selected_image, None);
        ctrl.process_sample(mk(ToolType::Finger, PointerAction::Up, 5_000));

        // Re-select and verify stylus tap outside also deselects.
        ctrl.selected_image = Some((0, id));
        ctrl.process_sample(mk(ToolType::Stylus, PointerAction::Down, 10_000));
        assert_eq!(ctrl.selected_image, None);
        ctrl.process_sample(mk(ToolType::Stylus, PointerAction::Up, 14_000));
    }

    #[test]
    fn first_finger_drag_after_stylus_lift_pans_immediately() {
        let mut ctrl = CanvasController::new(1600.0, 1200.0, 2.0);
        let mk = |tool_type: ToolType, action: PointerAction, x: f32, y: f32, ts: u64| {
            MotionSample {
                pointer_id: if tool_type.is_stylus() { 0 } else { 1 },
                tool_type,
                action,
                x_px: x,
                y_px: y,
                pressure: 0.6,
                tilt_rad: 0.0,
                orientation_rad: 0.0,
                buttons: crate::input::StylusButtons::default(),
                timestamp_us: ts,
                is_historical: false,
            }
        };

        // Draw a short stroke with the stylus ending at t = 10_000 us
        ctrl.process_sample(mk(ToolType::Stylus, PointerAction::Down, 500.0, 500.0, 1_000));
        ctrl.process_sample(mk(ToolType::Stylus, PointerAction::Move, 540.0, 520.0, 5_000));
        ctrl.process_sample(mk(ToolType::Stylus, PointerAction::Up, 560.0, 530.0, 10_000));

        let cam_x_before = ctrl.viewport.camera_x;
        let cam_y_before = ctrl.viewport.camera_y;

        // First finger press happens inside the 60ms palm-rejection grace period
        ctrl.process_sample(mk(ToolType::Finger, PointerAction::Down, 600.0, 600.0, 50_000));
        // Finger continues dragging after grace period expires (> 70_000 us)
        ctrl.process_sample(mk(ToolType::Finger, PointerAction::Move, 620.0, 610.0, 80_000));
        ctrl.process_sample(mk(ToolType::Finger, PointerAction::Move, 720.0, 660.0, 96_000));
        ctrl.process_sample(mk(ToolType::Finger, PointerAction::Up, 720.0, 660.0, 110_000));

        assert!(
            (ctrl.viewport.camera_x - cam_x_before).abs() > 1.0
                || (ctrl.viewport.camera_y - cam_y_before).abs() > 1.0,
            "first finger drag after drawing should pan the camera"
        );
    }
}
