use crate::icons::{icon_menu_row, icon_only_btn, icon_pill_btn, Icon};
use audio_sync::{PlaybackStatus, RecordingStatus};
use core_model::{
    ActiveTool, BrushKind, CanvasBoard, CanvasColor, CanvasEdge, CanvasNode, CanvasNodeId,
    CanvasNodeKind, CanvasSide, ColorRgba, EditCommand, EraserMode, FontFamily, GridSpacing,
    ImageItem, LaserMode, LassoMode, LineSpacing, ListStyle, NoteId, PaperBackground,
    PaperTemplate, PenMode, PressureCurve, PressureCurvePreset, RecordingId, Rect, ScrollMode,
    StickyColor, StrokePattern, TextAlign,
};
use ink_engine::{CanvasController, PaneId, SplitWorkspace};
use std::collections::HashMap;
use storage::{
    Divider, LibraryFilter, LibraryViewMode, NoteRecord, SortOrder, Subject, ThumbnailSummary,
};

/// Active top-level application view.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum AppScreen {
    Library,
    #[default]
    Editor,
}

/// UI state for the Library browser, floating toolbar, media overlays, Page Manager, and HUD.
#[derive(Clone)]
pub struct UiState {
    pub screen: AppScreen,
    pub dark_mode: bool,
    pub show_hud: bool,
    pub show_paper_menu: bool,
    pub show_insert_menu: bool,
    pub show_more_menu: bool,
    pub show_color_picker: bool,
    pub show_brush_panel: bool,
    pub show_page_manager: bool,
    pub request_pick_image: bool,
    pub hex_input: String,
    pub hue_deg: f32,
    pub sat: f32,
    pub val: f32,
    pub hue_dragging: bool,
    pub eyedropper_active: bool,
    pub eyedropper_pdf_request: Option<(String, usize, f32, f32)>,
    pub eyedropper_pdf_color: Option<ColorRgba>,
    pub favorite_colors: [ColorRgba; 3],
    pub favorite_sizes: [f32; 4],
    pub recent_colors: Vec<ColorRgba>,
    pub fps_ema: f32,
    pub frame_time_ms: f32,
    pub last_vertex_count: usize,
    pub last_index_count: usize,

    // Phase 4 Library & Autosave state
    pub library_filter: LibraryFilter,
    pub library_sort: SortOrder,
    pub library_view: LibraryViewMode,
    pub search_query: String,
    pub new_note_title: String,
    pub new_note_template: PaperTemplate,
    pub new_note_background: PaperBackground,
    pub new_note_infinite: bool,
    pub show_new_note_dialog: bool,
    pub new_divider_name: String,
    pub new_subject_name: String,
    pub library_needs_refresh: bool,
    pub autosave_status: String,

    pub cached_dividers: Vec<Divider>,
    pub cached_subjects: Vec<Subject>,
    pub cached_notes: Vec<NoteRecord>,
    pub cached_all_notes: Vec<NoteRecord>,
    pub cached_thumbs: HashMap<NoteId, ThumbnailSummary>,
    pub pdf_preview_textures: HashMap<(String, u32), egui::TextureHandle>,
    pub pending_pdf_preview_requests: Vec<(String, u32)>,

    pub pending_open_note: Option<NoteId>,
    pub pending_create_note: Option<(String, Option<i64>, PaperTemplate, PaperBackground, bool)>,
    pub show_new_canvas_dialog: bool,
    pub new_canvas_title: String,
    pub pending_create_canvas: Option<(String, Option<i64>, PaperBackground)>,
    pub show_link_note_picker: bool,
    pub link_note_search: String,
    pub canvas_connecting_from: Option<(CanvasNodeId, CanvasSide)>,
    pub canvas_drag_snapshot: Option<CanvasBoard>,
    pub return_to_canvas_id: Option<NoteId>,
    pub pending_open_linked_note: Option<(NoteId, NoteId)>,
    pub pending_save_now: bool,
    pub pending_trash_note: Option<NoteId>,
    pub pending_restore_note: Option<NoteId>,
    pub pending_purge_note: Option<NoteId>,
    pub pending_empty_trash: bool,
    pub pending_toggle_fav: Option<(NoteId, bool)>,
    pub pending_create_divider: Option<String>,
    pub pending_create_subject: Option<(Option<i64>, String)>,
    pub pending_toggle_divider: Option<i64>,
    pub pending_update_subject_color: Option<(i64, String)>,
    pub pending_rename_divider: Option<(i64, String)>,
    pub pending_rename_subject: Option<(i64, String)>,
    pub pending_rename_note: Option<(NoteId, String)>,
    pub pending_move_note: Option<(NoteId, Option<i64>)>,
    pub pending_delete_subjects: Vec<i64>,
    pub pending_delete_dividers: Vec<i64>,
    pub library_select_mode: bool,
    pub library_selected_subjects: Vec<i64>,
    pub library_selected_dividers: Vec<i64>,
    pub pending_reorder_dividers: Option<Vec<i64>>,
    pub pending_reorder_subjects: Option<(Option<i64>, Vec<i64>)>,
    pub library_drag_divider: Option<(i64, f32)>,
    pub library_drag_subject: Option<(i64, Option<i64>, f32)>,

    // Phase 5 Audio & Note Replay UI state
    pub show_audio_bar: bool,
    pub audio_recording_status: RecordingStatus,
    pub audio_playback_status: PlaybackStatus,
    pub audio_recording_ms: u64,
    pub audio_playhead_ms: u64,
    pub audio_duration_ms: u64,
    pub audio_speed: f32,
    pub audio_selected_recording: Option<RecordingId>,
    pub audio_replay_dim_enabled: bool,
    pub audio_waveform_peaks: Vec<f32>,
    pub pending_audio_rec_toggle: bool,
    pub pending_audio_rec_pause: bool,
    pub pending_audio_play_toggle: bool,
    pub pending_audio_skip_ms: Option<i64>,
    pub pending_audio_seek_ms: Option<u64>,
    pub pending_audio_cycle_speed: bool,
    pub pending_audio_select_rec: Option<RecordingId>,
    pub pending_audio_delete_rec: Option<RecordingId>,
    pub confirm_delete_rec_id: Option<RecordingId>,
    pub audio_live_partial_transcript: String,
    pub audio_live_segments: Vec<core_model::TranscriptSegment>,
    pub pending_copy_text: Option<String>,
    pub transcript_hold_state: Option<(usize, f64, bool)>,
    pub transcript_copied_until: f64,

    // Phase 6 PDF Import/Export & Share Sheet UI state
    pub pending_import_pdf_new_note: bool,
    pub pending_import_pdf_append: bool,
    pub show_export_dialog: bool,
    pub export_format_png: bool,
    pub export_page_range_text: String,
    pub pending_export_save: Option<(bool, Option<std::ops::RangeInclusive<usize>>)>,
    pub pending_export_share: Option<(bool, Option<std::ops::RangeInclusive<usize>>)>,
    pub pdf_status_toast: Option<String>,
    pub last_auto_focused_text_id: Option<u64>,
    pub crop_mode_image_id: Option<u64>,
    pub image_aspect_locked: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            screen: AppScreen::Editor,
            dark_mode: false,
            show_hud: false,
            show_paper_menu: false,
            show_insert_menu: false,
            show_more_menu: false,
            show_color_picker: false,
            show_brush_panel: false,
            show_page_manager: false,
            request_pick_image: false,
            hex_input: "#14171C".to_string(),
            hue_deg: 215.0,
            sat: 0.85,
            val: 0.90,
            hue_dragging: false,
            eyedropper_active: false,
            eyedropper_pdf_request: None,
            eyedropper_pdf_color: None,
            favorite_colors: [
                ColorRgba::BLACK,
                ColorRgba::WHITE,
                ColorRgba::from_rgba8(120, 128, 140, 255),
            ],
            favorite_sizes: [1.5, 3.0, 6.0, 12.0],
            recent_colors: vec![
                ColorRgba::BLACK,
                ColorRgba::BLUE,
                ColorRgba::RED,
                ColorRgba::from_rgba8(24, 138, 72, 255),
                ColorRgba::from_rgba8(122, 62, 198, 255),
                ColorRgba::from_rgba8(224, 128, 24, 255),
            ],
            fps_ema: 120.0,
            frame_time_ms: 8.3,
            last_vertex_count: 0,
            last_index_count: 0,
            library_filter: LibraryFilter::AllNotes,
            library_sort: SortOrder::ModifiedDesc,
            library_view: LibraryViewMode::Grid,
            search_query: String::new(),
            new_note_title: "Untitled Note".to_string(),
            new_note_template: PaperTemplate::default(),
            new_note_background: PaperBackground::White,
            new_note_infinite: false,
            show_new_note_dialog: false,
            new_divider_name: String::new(),
            new_subject_name: String::new(),
            library_needs_refresh: true,
            autosave_status: "Saved".to_string(),
            cached_dividers: Vec::new(),
            cached_subjects: Vec::new(),
            cached_notes: Vec::new(),
            cached_all_notes: Vec::new(),
            cached_thumbs: HashMap::new(),
            pdf_preview_textures: HashMap::new(),
            pending_pdf_preview_requests: Vec::new(),
            pending_open_note: None,
            pending_create_note: None,
            show_new_canvas_dialog: false,
            new_canvas_title: "Untitled Canvas".to_string(),
            pending_create_canvas: None,
            show_link_note_picker: false,
            link_note_search: String::new(),
            canvas_connecting_from: None,
            canvas_drag_snapshot: None,
            return_to_canvas_id: None,
            pending_open_linked_note: None,
            pending_save_now: false,
            pending_trash_note: None,
            pending_restore_note: None,
            pending_purge_note: None,
            pending_empty_trash: false,
            pending_toggle_fav: None,
            pending_create_divider: None,
            pending_create_subject: None,
            pending_toggle_divider: None,
            pending_update_subject_color: None,
            pending_rename_divider: None,
            pending_rename_subject: None,
            pending_rename_note: None,
            pending_move_note: None,
            pending_delete_subjects: Vec::new(),
            pending_delete_dividers: Vec::new(),
            library_select_mode: false,
            library_selected_subjects: Vec::new(),
            library_selected_dividers: Vec::new(),
            pending_reorder_dividers: None,
            pending_reorder_subjects: None,
            library_drag_divider: None,
            library_drag_subject: None,
            show_audio_bar: false,
            audio_recording_status: RecordingStatus::Idle,
            audio_playback_status: PlaybackStatus::Stopped,
            audio_recording_ms: 0,
            audio_playhead_ms: 0,
            audio_duration_ms: 0,
            audio_speed: 1.0,
            audio_selected_recording: None,
            audio_replay_dim_enabled: true,
            audio_waveform_peaks: Vec::new(),
            pending_audio_rec_toggle: false,
            pending_audio_rec_pause: false,
            pending_audio_play_toggle: false,
            pending_audio_skip_ms: None,
            pending_audio_seek_ms: None,
            pending_audio_cycle_speed: false,
            pending_audio_select_rec: None,
            pending_audio_delete_rec: None,
            confirm_delete_rec_id: None,
            audio_live_partial_transcript: String::new(),
            audio_live_segments: Vec::new(),
            pending_copy_text: None,
            transcript_hold_state: None,
            transcript_copied_until: 0.0,
            pending_import_pdf_new_note: false,
            pending_import_pdf_append: false,
            show_export_dialog: false,
            export_format_png: false,
            export_page_range_text: String::new(),
            pending_export_save: None,
            pending_export_share: None,
            pdf_status_toast: None,
            last_auto_focused_text_id: None,
            crop_mode_image_id: None,
            image_aspect_locked: true,
        }
    }
}

impl std::fmt::Debug for UiState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UiState")
            .field("dark_mode", &self.dark_mode)
            .field("show_hud", &self.show_hud)
            .field("show_page_manager", &self.show_page_manager)
            .field("fps_ema", &self.fps_ema)
            .finish()
    }
}

impl UiState {
    pub fn push_recent_color(&mut self, color: ColorRgba) {
        let opaque = color.with_alpha(1.0);
        let target_rgb = opaque.to_rgba8();
        self.recent_colors.retain(|c| {
            let rgb = c.to_rgba8();
            rgb[0] != target_rgb[0] || rgb[1] != target_rgb[1] || rgb[2] != target_rgb[2]
        });
        self.recent_colors.insert(0, opaque);
        if self.recent_colors.len() > 8 {
            self.recent_colors.truncate(8);
        }
    }

    pub fn compact_panel_flags(&self) -> [bool; 8] {
        [
            self.show_paper_menu,
            self.show_insert_menu,
            self.show_more_menu,
            self.show_color_picker,
            self.show_brush_panel,
            self.show_page_manager,
            self.show_audio_bar,
            self.show_export_dialog,
        ]
    }

    pub fn any_floating_panel_open(&self) -> bool {
        self.compact_panel_flags().iter().any(|&b| b)
    }

    pub fn enforce_compact_exclusivity(&mut self, prev: [bool; 8]) {
        let cur = self.compact_panel_flags();
        if let Some(opened_idx) = (0..8).find(|&i| !prev[i] && cur[i]) {
            self.show_paper_menu = opened_idx == 0;
            self.show_insert_menu = opened_idx == 1;
            self.show_more_menu = opened_idx == 2;
            self.show_color_picker = opened_idx == 3;
            self.show_brush_panel = opened_idx == 4;
            self.show_page_manager = opened_idx == 5;
            self.show_audio_bar = opened_idx == 6;
            self.show_export_dialog = opened_idx == 7;
        } else if cur.iter().filter(|&&b| b).count() > 1 {
            let keep = cur.iter().position(|&b| b).unwrap_or(0);
            self.show_paper_menu = keep == 0;
            self.show_insert_menu = keep == 1;
            self.show_more_menu = keep == 2;
            self.show_color_picker = keep == 3;
            self.show_brush_panel = keep == 4;
            self.show_page_manager = keep == 5;
            self.show_audio_bar = keep == 6;
            self.show_export_dialog = keep == 7;
        }
    }

    pub fn record_frame_timing(&mut self, dt_secs: f32) {
        if dt_secs > 0.0001 && dt_secs < 0.5 {
            let inst_fps = 1.0 / dt_secs;
            let inst_ms = dt_secs * 1000.0;
            self.fps_ema = self.fps_ema * 0.90 + inst_fps * 0.10;
            self.frame_time_ms = self.frame_time_ms * 0.90 + inst_ms * 0.10;
        }
    }
}

fn paint_pdf_preview_bg(
    painter: &egui::Painter,
    rect: egui::Rect,
    pkey: &(String, u32),
    ui_state: &mut UiState,
) {
    if let Some(tex) = ui_state.pdf_preview_textures.get(pkey) {
        painter.image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    } else if !ui_state.pending_pdf_preview_requests.contains(pkey) {
        ui_state.pending_pdf_preview_requests.push(pkey.clone());
    }
}

fn paint_thumb_summary(
    painter: &egui::Painter,
    rect: egui::Rect,
    corner_r: f32,
    stroke_w: f32,
    thumb: &ThumbnailSummary,
    ui_state: &mut UiState,
) {
    let [r, g, b, _] = thumb.background_rgba;
    painter.rect_filled(rect, corner_r, egui::Color32::from_rgb(r, g, b));
    if let Some(pkey) = &thumb.pdf_bg_key {
        paint_pdf_preview_bg(painter, rect, pkey, ui_state);
    }
    let sx = rect.width() / thumb.page_width_pt.max(1.0);
    let sy = rect.height() / thumb.page_height_pt.max(1.0);
    let scale_uniform = sx.min(sy);
    for card in &thumb.canvas_cards {
        let cr = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + card.x * sx, rect.min.y + card.y * sy),
            egui::vec2((card.w * sx).max(2.0), (card.h * sy).max(2.0)),
        );
        let [ar, ag, ab, _] = card.color_rgba;
        let accent = egui::Color32::from_rgb(ar, ag, ab);
        let fill = if card.is_group {
            egui::Color32::from_rgba_unmultiplied(ar, ag, ab, 28)
        } else {
            let lum = (r as u16 + g as u16 + b as u16) / 3;
            if lum < 128 {
                egui::Color32::from_rgba_unmultiplied(38, 43, 52, 235)
            } else {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 240)
            }
        };
        let cr_rad = (4.0 * scale_uniform).clamp(1.0, 5.0);
        painter.rect_filled(cr, cr_rad, fill);
        painter.rect_stroke(
            cr,
            cr_rad,
            egui::Stroke::new((1.2 * scale_uniform).clamp(0.5, 1.5), accent),
            egui::StrokeKind::Inside,
        );
        if cr.width() >= 14.0 && cr.height() >= 10.0 {
            let text_col = {
                let lum = (r as u16 + g as u16 + b as u16) / 3;
                if lum < 128 {
                    egui::Color32::from_rgb(230, 234, 242)
                } else {
                    egui::Color32::from_rgb(30, 35, 45)
                }
            };
            let title_size = (11.0 * scale_uniform).clamp(4.0, 10.0);
            let cp = painter.with_clip_rect(cr.shrink(1.5));
            let mut cursor_y = cr.min.y + 1.5;
            if !card.title.is_empty() {
                cp.text(
                    egui::pos2(cr.min.x + 2.5, cursor_y),
                    egui::Align2::LEFT_TOP,
                    &card.title,
                    egui::FontId::proportional(title_size),
                    accent,
                );
                cursor_y += title_size + 1.5;
            }
            if !card.body.is_empty() && cursor_y < cr.max.y - 2.0 {
                let body_size = (9.5 * scale_uniform).clamp(3.5, 8.5);
                let galley = cp.layout(
                    card.body.clone(),
                    egui::FontId::proportional(body_size),
                    text_col,
                    (cr.width() - 5.0).max(4.0),
                );
                cp.galley(egui::pos2(cr.min.x + 2.5, cursor_y), galley, text_col);
            }
        }
    }
    for (col, pts) in &thumb.stroke_polylines {
        if pts.len() < 2 {
            continue;
        }
        let mapped: Vec<egui::Pos2> = pts
            .iter()
            .map(|p| egui::pos2(rect.min.x + p.0 * sx, rect.min.y + p.1 * sy))
            .collect();
        painter.add(egui::Shape::line(
            mapped,
            egui::Stroke::new(stroke_w, egui::Color32::from_rgb(col[0], col[1], col[2])),
        ));
    }
}

fn paint_canvas_color_swatches(ui: &mut egui::Ui, current: CanvasColor) -> Option<CanvasColor> {
    let mut picked = None;
    for c in CanvasColor::ALL {
        let col = to_color32(c.accent_color());
        let (sr, sresp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
        ui.painter().circle_filled(sr.center(), 7.0, col);
        if current == c {
            ui.painter().circle_stroke(
                sr.center(),
                8.5,
                egui::Stroke::new(1.5, egui::Color32::WHITE),
            );
        }
        if sresp.clicked() {
            picked = Some(c);
        }
    }
    picked
}

#[cfg_attr(target_os = "android", allow(unused_variables))]
fn trigger_insert_image(controller: &mut CanvasController, ui_state: &mut UiState) {
    ui_state.request_pick_image = true;
    #[cfg(not(target_os = "android"))]
    {
        let sample = ImageItem::new_placeholder_sample(
            controller.id_gen.next_image_id(),
            80.0,
            110.0,
        );
        let p_idx = controller.current_page_idx;
        controller.undo_stack.execute(
            EditCommand::AddElements {
                page_idx: p_idx,
                strokes: vec![],
                text_boxes: vec![],
                images: vec![sample],
                sticky_notes: vec![],
            },
            &mut controller.document,
        );
    }
}

pub(super) fn muted_checked_color(base: egui::Color32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 125)
}

pub(super) fn paint_obsidian_checkbox(
    painter: &egui::Painter,
    rect: egui::Rect,
    checked: bool,
    stroke_col: egui::Color32,
    accent_col: egui::Color32,
) {
    let cr = (rect.width() * 0.22).clamp(1.5, 4.0);
    if checked {
        painter.rect_filled(rect, cr, accent_col);
        let st = egui::Stroke::new((rect.width() * 0.14).clamp(1.2, 2.4), egui::Color32::WHITE);
        let p1 = egui::pos2(rect.min.x + rect.width() * 0.22, rect.min.y + rect.height() * 0.52);
        let p2 = egui::pos2(rect.min.x + rect.width() * 0.43, rect.min.y + rect.height() * 0.74);
        let p3 = egui::pos2(rect.min.x + rect.width() * 0.79, rect.min.y + rect.height() * 0.28);
        painter.line_segment([p1, p2], st);
        painter.line_segment([p2, p3], st);
    } else {
        painter.rect_stroke(
            rect,
            cr,
            egui::Stroke::new(
                (rect.width() * 0.11).clamp(1.0, 2.0),
                egui::Color32::from_rgba_unmultiplied(
                    stroke_col.r(),
                    stroke_col.g(),
                    stroke_col.b(),
                    175,
                ),
            ),
            egui::StrokeKind::Inside,
        );
    }
}

pub(super) fn rich_font_family(family: FontFamily, bold: bool) -> egui::FontFamily {
    match (family, bold) {
        (FontFamily::Sans, false) => egui::FontFamily::Proportional,
        (FontFamily::Sans, true) => egui::FontFamily::Name("sans_bold".into()),
        (FontFamily::Serif, false) => egui::FontFamily::Name("serif".into()),
        (FontFamily::Serif, true) => egui::FontFamily::Name("serif_bold".into()),
        (FontFamily::Mono, false) => egui::FontFamily::Monospace,
        (FontFamily::Mono, true) => egui::FontFamily::Name("mono_bold".into()),
    }
}

fn ensure_rich_text_fonts(ctx: &egui::Context) {
    let loaded_id = egui::Id::unique("notaphile_rich_fonts_loaded");
    if ctx.data(|d| d.get_temp::<bool>(loaded_id).unwrap_or(false)) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(loaded_id, true));

    let mut defs = egui::FontDefinitions::default();
    let prop_fallback = defs
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mono_fallback = defs
        .families
        .get(&egui::FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let load_first = |defs: &mut egui::FontDefinitions, key: &str, paths: &[&str]| -> bool {
        for p in paths {
            if let Ok(bytes) = std::fs::read(p) {
                defs.font_data.insert(
                    key.to_owned(),
                    std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                );
                return true;
            }
        }
        false
    };

    let has_sans_bold = load_first(
        &mut defs,
        "sys_sans_bold",
        &[
            "/system/fonts/Roboto-Bold.ttf",
            "/system/fonts/DroidSans-Bold.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        ],
    );
    let has_serif = load_first(
        &mut defs,
        "sys_serif",
        &[
            "/system/fonts/NotoSerif-Regular.ttf",
            "/system/fonts/DroidSerif-Regular.ttf",
            "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
        ],
    );
    let has_serif_bold = load_first(
        &mut defs,
        "sys_serif_bold",
        &[
            "/system/fonts/NotoSerif-Bold.ttf",
            "/system/fonts/DroidSerif-Bold.ttf",
            "/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf",
        ],
    );
    let has_mono_bold = load_first(
        &mut defs,
        "sys_mono_bold",
        &[
            "/system/fonts/RobotoMono-Bold.ttf",
            "/system/fonts/DroidSans-Bold.ttf",
            "/System/Library/Fonts/Supplemental/Courier New Bold.ttf",
        ],
    );

    let mut sans_bold_list = Vec::new();
    if has_sans_bold {
        sans_bold_list.push("sys_sans_bold".to_owned());
    }
    sans_bold_list.extend(prop_fallback.clone());
    defs.families
        .insert(egui::FontFamily::Name("sans_bold".into()), sans_bold_list);

    let mut serif_list = Vec::new();
    if has_serif {
        serif_list.push("sys_serif".to_owned());
    }
    serif_list.extend(prop_fallback.clone());
    defs.families
        .insert(egui::FontFamily::Name("serif".into()), serif_list);

    let mut serif_bold_list = Vec::new();
    if has_serif_bold {
        serif_bold_list.push("sys_serif_bold".to_owned());
    } else if has_sans_bold {
        serif_bold_list.push("sys_sans_bold".to_owned());
    }
    serif_bold_list.extend(prop_fallback);
    defs.families
        .insert(egui::FontFamily::Name("serif_bold".into()), serif_bold_list);

    let mut mono_bold_list = Vec::new();
    if has_mono_bold {
        mono_bold_list.push("sys_mono_bold".to_owned());
    } else if has_sans_bold {
        mono_bold_list.push("sys_sans_bold".to_owned());
    }
    mono_bold_list.extend(mono_fallback);
    defs.families
        .insert(egui::FontFamily::Name("mono_bold".into()), mono_bold_list);

    ctx.set_fonts(defs);
}

fn apply_tablet_theme(ctx: &egui::Context, dark_mode: bool) {
    ensure_rich_text_fonts(ctx);
    ctx.options_mut(|o| o.input_options.max_click_dist = 10.0);
    let theme = if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(theme);
    ctx.style_mut_of(theme, |style| {
        style.visuals.window_corner_radius = egui::CornerRadius::same(14);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(10);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(10);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(10);
        style.spacing.item_spacing = egui::vec2(7.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 8.0);
        style.spacing.interact_size = egui::vec2(42.0, 42.0);
        style.interaction.selectable_labels = false;
    });
}

fn toolbar_frame(dark_mode: bool) -> egui::Frame {
    let fill = if dark_mode {
        egui::Color32::from_rgba_unmultiplied(28, 31, 38, 234)
    } else {
        egui::Color32::from_rgba_unmultiplied(252, 253, 255, 238)
    };
    let stroke = if dark_mode {
        egui::Stroke::new(1.0, egui::Color32::from_rgb(64, 70, 84))
    } else {
        egui::Stroke::new(1.0, egui::Color32::from_rgb(214, 220, 230))
    };
    egui::Frame::window(&egui::Style::default())
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(16))
        .inner_margin(egui::Margin::symmetric(12, 8))
}

fn top_bar_frame(dark_mode: bool) -> egui::Frame {
    let fill = if dark_mode {
        egui::Color32::from_rgba_unmultiplied(22, 25, 32, 245)
    } else {
        egui::Color32::from_rgba_unmultiplied(250, 251, 254, 245)
    };
    let stroke = if dark_mode {
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(64, 72, 88, 180))
    } else {
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(212, 218, 230, 220))
    };
    egui::Frame::NONE
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::ZERO)
        .inner_margin(egui::Margin::symmetric(14, 6))
}

fn to_color32(c: ColorRgba) -> egui::Color32 {
    let [r, g, b, _] = c.to_rgba8();
    egui::Color32::from_rgb(r, g, b)
}

fn hsv_to_rgb(hue_deg: f32, sat: f32, val: f32) -> (f32, f32, f32) {
    let h = hue_deg.rem_euclid(360.0) / 60.0;
    let s = sat.clamp(0.0, 1.0);
    let v = val.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = if h < 1.0 {
        (c, x, 0.0)
    } else if h < 2.0 {
        (x, c, 0.0)
    } else if h < 3.0 {
        (0.0, c, x)
    } else if h < 4.0 {
        (0.0, x, c)
    } else if h < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (r1 + m, g1 + m, b1 + m)
}

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let h = if delta <= 1e-5 {
        0.0
    } else if (max - r).abs() <= 1e-5 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() <= 1e-5 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let s = if max <= 1e-5 { 0.0 } else { delta / max };
    (h, s, max)
}

const COMPACT_BREAKPOINT_DP: f32 = 600.0;
const SHORT_HEIGHT_BREAKPOINT_DP: f32 = 520.0;

fn is_compact_screen(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < COMPACT_BREAKPOINT_DP
}

fn is_short_screen(ctx: &egui::Context) -> bool {
    ctx.content_rect().height() < SHORT_HEIGHT_BREAKPOINT_DP
}

fn is_phone_screen(ctx: &egui::Context) -> bool {
    is_compact_screen(ctx) || is_short_screen(ctx)
}

fn top_toolbar_bottom_y(ctx: &egui::Context) -> f32 {
    ctx.data(|d| {
        d.get_temp::<f32>(egui::Id::unique("top_toolbar_bottom_y"))
            .unwrap_or(104.0)
    })
}

fn toolbar_hscroll_row(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    id_salt: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let offset_id = egui::Id::unique((id_salt, "offset"));
    let drag_id = egui::Id::unique((id_salt, "drag"));
    let vel_id = egui::Id::unique((id_salt, "vel"));
    let slider_flag_id = egui::Id::unique("toolbar_slider_dragged");

    let mut offset: f32 = ctx.data(|d| d.get_temp(offset_id).unwrap_or(0.0));
    let mut drag_state: Option<(egui::Pos2, bool, f32)> =
        ctx.data(|d| d.get_temp(drag_id).unwrap_or(None));
    let mut vel: f32 = ctx.data(|d| d.get_temp(vel_id).unwrap_or(0.0));
    let slider_active: bool = ctx.data(|d| d.get_temp(slider_flag_id).unwrap_or(false));

    let dt = ctx.input(|i| i.predicted_dt).clamp(0.001, 0.05);

    let scroll_out = egui::ScrollArea::horizontal()
        .id_salt(id_salt)
        .scroll_source(egui::scroll_area::ScrollSource::MOUSE_WHEEL)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .horizontal_scroll_offset(offset)
        .show(ui, |ui| {
            ui.horizontal(add_contents);
        });

    let max_scroll = (scroll_out.content_size.x - scroll_out.inner_rect.width()).max(0.0);
    if (scroll_out.state.clamped_offset().x - offset).abs() > 0.5 && drag_state.is_none() {
        offset = scroll_out.state.clamped_offset().x.clamp(0.0, max_scroll);
    }

    let (primary_down, primary_pressed, pointer_pos) = ctx.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.primary_pressed(),
            i.pointer.interact_pos(),
        )
    });

    if slider_active {
        drag_state = None;
        vel = 0.0;
    } else if primary_pressed {
        if let Some(pos) = pointer_pos {
            if scroll_out.inner_rect.contains(pos) {
                drag_state = Some((pos, false, pos.x));
                vel = 0.0;
            }
        }
    } else if primary_down {
        if let (Some((start_pos, ref mut dragging, ref mut last_x)), Some(pos)) =
            (drag_state.as_mut(), pointer_pos)
        {
            let total_dx = pos.x - start_pos.x;
            let total_dy = pos.y - start_pos.y;
            if !*dragging {
                if total_dx.abs() >= 6.5 && total_dx.abs() > total_dy.abs() {
                    *dragging = true;
                    *last_x = pos.x;
                    vel = 0.0;
                }
            } else {
                let dx = pos.x - *last_x;
                *last_x = pos.x;
                offset = (offset - dx).clamp(0.0, max_scroll);
                let inst_vel = (dx / dt).clamp(-900.0, 900.0);
                vel = vel * 0.65 + inst_vel * 0.35;
                ctx.request_repaint();
            }
        }
    } else {
        if drag_state.is_some() {
            drag_state = None;
        }
        if vel.abs() >= 15.0 {
            offset = (offset - vel * dt).clamp(0.0, max_scroll);
            vel *= (-14.0 * dt).exp();
            if vel.abs() < 15.0 || offset <= 0.0 || offset >= max_scroll {
                vel = 0.0;
            } else {
                ctx.request_repaint();
            }
        } else {
            vel = 0.0;
        }
    }

    offset = offset.clamp(0.0, max_scroll);
    ctx.data_mut(|d| {
        d.insert_temp(offset_id, offset);
        d.insert_temp(drag_id, drag_state);
        d.insert_temp(vel_id, vel);
    });
}

fn render_hue_color_dock(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    ui_state: &mut UiState,
    frame: &egui::Frame,
) {
    let is_compact = is_compact_screen(ctx);
    let is_short = is_short_screen(ctx);
    let is_phone = is_phone_screen(ctx);
    let slim_dock = ctx.content_rect().width() < 920.0 || is_short;
    if is_phone && ui_state.any_floating_panel_open() {
        return;
    }
    let cur_style = controller.current_draw_style();
    if !ui_state.hue_dragging {
        let (h, s, v) = rgb_to_hsv(cur_style.color.r, cur_style.color.g, cur_style.color.b);
        if s > 0.06 {
            ui_state.hue_deg = h;
        }
        ui_state.sat = s;
        ui_state.val = v;
    }

    let is_hl = controller.active_tool == ActiveTool::Highlighter;
    let target_alpha = if is_hl { 0.40 } else { 1.0 };
    let compact_top_y = top_toolbar_bottom_y(ctx) + 6.0;
    let dock_area = if is_compact || is_short {
        egui::Area::new(egui::Id::unique("hue_color_dock"))
            .anchor(egui::Align2::LEFT_TOP, egui::vec2(6.0, compact_top_y))
    } else {
        egui::Area::new(egui::Id::unique("hue_color_dock"))
            .anchor(egui::Align2::LEFT_CENTER, egui::vec2(12.0, 44.0))
    };
    let bar_h = if is_short {
        (ctx.content_rect().height() - compact_top_y - 110.0).clamp(52.0, 120.0)
    } else if is_compact {
        (ctx.content_rect().height() - compact_top_y - 190.0).clamp(100.0, 175.0)
    } else {
        210.0
    };
    let hue_bar_w = if slim_dock { 16.0 } else { 22.0 };
    let shade_bar_w = if slim_dock { 13.0 } else { 18.0 };
    let bar_gap = if slim_dock { 4.0 } else { 6.0 };
    let dot_sz = if slim_dock { 15.0 } else { 16.0 };
    let dot_gap = if slim_dock { 3.0 } else { 4.0 };
    let dock_inner_w = 3.0 * dot_sz + 2.0 * dot_gap;
    let dock_frame = if is_short {
        frame.clone().inner_margin(egui::Margin::symmetric(5, 4))
    } else if slim_dock {
        frame.clone().inner_margin(egui::Margin::symmetric(5, 6))
    } else {
        frame.clone()
    };

    dock_area.show(ctx, |ui| {
            dock_frame.show(ui, |ui| {
                ui.set_width(dock_inner_w);
                if is_short {
                    ui.spacing_mut().item_spacing.y = 2.0;
                }
                ui.vertical_centered(|ui| {
                    let preview_sz = if is_short {
                        22.0
                    } else if slim_dock {
                        28.0
                    } else {
                        34.0
                    };
                    let preview_r = if is_short {
                        9.5
                    } else if slim_dock {
                        12.0
                    } else {
                        14.0
                    };
                    let border_col = if ui_state.dark_mode {
                        egui::Color32::from_gray(190)
                    } else {
                        egui::Color32::from_gray(90)
                    };
                    if is_short {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let (preview_rect, preview_resp) = ui.allocate_exact_size(
                                egui::vec2(preview_sz, preview_sz),
                                egui::Sense::click(),
                            );
                            let p = ui.painter();
                            let preview_col = to_color32(controller.current_draw_style().color);
                            p.circle_filled(preview_rect.center(), preview_r, preview_col);
                            p.circle_stroke(
                                preview_rect.center(),
                                preview_r,
                                egui::Stroke::new(2.0, border_col),
                            );
                            if preview_resp.clicked() {
                                ui_state.show_color_picker = !ui_state.show_color_picker;
                                ui_state.hex_input = controller.current_draw_style().color.to_hex();
                            }
                            if ui
                                .add_sized(
                                    egui::vec2(24.0, 22.0),
                                    |ui: &mut egui::Ui| {
                                        icon_only_btn(
                                            ui,
                                            Icon::Pipette,
                                            ui_state.eyedropper_active,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            "Eyedropper (tap canvas to pick color)",
                                        )
                                    },
                                )
                                .clicked()
                            {
                                ui_state.eyedropper_active = !ui_state.eyedropper_active;
                            }
                        });
                    } else {
                        let (preview_rect, preview_resp) = ui.allocate_exact_size(
                            egui::vec2(preview_sz, preview_sz),
                            egui::Sense::click(),
                        );
                        let p = ui.painter();
                        let preview_col = to_color32(controller.current_draw_style().color);
                        p.circle_filled(preview_rect.center(), preview_r, preview_col);
                        p.circle_stroke(
                            preview_rect.center(),
                            preview_r,
                            egui::Stroke::new(2.0, border_col),
                        );
                        if preview_resp.clicked() {
                            ui_state.show_color_picker = !ui_state.show_color_picker;
                            ui_state.hex_input = controller.current_draw_style().color.to_hex();
                        }

                        ui.add_space(2.0);
                        if icon_only_btn(
                            ui,
                            Icon::Pipette,
                            ui_state.eyedropper_active,
                            true,
                            false,
                            ui_state.dark_mode,
                            "Eyedropper (tap canvas to pick color)",
                        )
                        .clicked()
                        {
                            ui_state.eyedropper_active = !ui_state.eyedropper_active;
                        }
                    }

                    ui.add_space(4.0);

                    let mut dragging_now = false;
                    let mut apply_hsv = false;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let sliders_w = hue_bar_w + bar_gap + shade_bar_w;
                        ui.add_space(((dock_inner_w - sliders_w) * 0.5).max(0.0));

                        // Vertical Rainbow Hue Bar
                        let (hue_rect, hue_resp) = ui.allocate_exact_size(
                            egui::vec2(hue_bar_w, bar_h),
                            egui::Sense::click_and_drag(),
                        );
                        let hp = ui.painter();
                        let bands = 36usize;
                        let band_h = hue_rect.height() / bands as f32;
                        for i in 0..bands {
                            let h0 = (i as f32 + 0.5) / bands as f32 * 360.0;
                            let (r, g, b) = hsv_to_rgb(h0, 1.0, 1.0);
                            let col = egui::Color32::from_rgb(
                                (r * 255.0).round() as u8,
                                (g * 255.0).round() as u8,
                                (b * 255.0).round() as u8,
                            );
                            let r_band = egui::Rect::from_min_max(
                                egui::pos2(hue_rect.min.x, hue_rect.min.y + i as f32 * band_h),
                                egui::pos2(
                                    hue_rect.max.x,
                                    hue_rect.min.y + (i as f32 + 1.0) * band_h + 0.5,
                                ),
                            );
                            hp.rect_filled(r_band, 2.0, col);
                        }
                        hp.rect_stroke(
                            hue_rect,
                            4.0,
                            egui::Stroke::new(1.0, egui::Color32::from_gray(140)),
                            egui::StrokeKind::Outside,
                        );
                        let hue_y = hue_rect.min.y
                            + (ui_state.hue_deg.rem_euclid(360.0) / 360.0) * hue_rect.height();
                        hp.circle_stroke(
                            egui::pos2(hue_rect.center().x, hue_y),
                            6.5,
                            egui::Stroke::new(2.2, egui::Color32::WHITE),
                        );
                        hp.circle_stroke(
                            egui::pos2(hue_rect.center().x, hue_y),
                            7.8,
                            egui::Stroke::new(1.0, egui::Color32::BLACK),
                        );

                        if hue_resp.clicked() || hue_resp.dragged() {
                            if let Some(pos) = hue_resp.interact_pointer_pos() {
                                let t = ((pos.y - hue_rect.min.y) / hue_rect.height())
                                    .clamp(0.0, 0.999);
                                ui_state.hue_deg = t * 360.0;
                                if ui_state.sat < 0.25 || ui_state.val < 0.25 {
                                    ui_state.sat = 0.92;
                                    ui_state.val = 0.95;
                                }
                                apply_hsv = true;
                            }
                            dragging_now |= hue_resp.dragged();
                        }

                        ui.add_space(bar_gap);

                        // Vertical Tint / Shade Bar (White -> Pure Hue -> Black)
                        let (shade_rect, shade_resp) = ui.allocate_exact_size(
                            egui::vec2(shade_bar_w, bar_h),
                            egui::Sense::click_and_drag(),
                        );
                        let sp = ui.painter();
                        let s_bands = 28usize;
                        let sb_h = shade_rect.height() / s_bands as f32;
                        for i in 0..s_bands {
                            let t = (i as f32 + 0.5) / s_bands as f32;
                            let (bs, bv) = if t <= 0.5 {
                                (t * 2.0, 1.0)
                            } else {
                                (1.0, (1.0 - t) * 2.0)
                            };
                            let (r, g, b) = hsv_to_rgb(ui_state.hue_deg, bs, bv);
                            let col = egui::Color32::from_rgb(
                                (r * 255.0).round() as u8,
                                (g * 255.0).round() as u8,
                                (b * 255.0).round() as u8,
                            );
                            let r_band = egui::Rect::from_min_max(
                                egui::pos2(shade_rect.min.x, shade_rect.min.y + i as f32 * sb_h),
                                egui::pos2(
                                    shade_rect.max.x,
                                    shade_rect.min.y + (i as f32 + 1.0) * sb_h + 0.5,
                                ),
                            );
                            sp.rect_filled(r_band, 2.0, col);
                        }
                        sp.rect_stroke(
                            shade_rect,
                            4.0,
                            egui::Stroke::new(1.0, egui::Color32::from_gray(140)),
                            egui::StrokeKind::Outside,
                        );
                        let shade_t = if ui_state.val >= 0.99 {
                            ui_state.sat * 0.5
                        } else {
                            1.0 - ui_state.val * 0.5
                        }
                        .clamp(0.0, 1.0);
                        let shade_y = shade_rect.min.y + shade_t * shade_rect.height();
                        sp.line_segment(
                            [
                                egui::pos2(shade_rect.min.x - 1.0, shade_y),
                                egui::pos2(shade_rect.max.x + 1.0, shade_y),
                            ],
                            egui::Stroke::new(2.5, egui::Color32::WHITE),
                        );

                        if shade_resp.clicked() || shade_resp.dragged() {
                            if let Some(pos) = shade_resp.interact_pointer_pos() {
                                let t =
                                    ((pos.y - shade_rect.min.y) / shade_rect.height()).clamp(0.0, 1.0);
                                if t <= 0.5 {
                                    ui_state.sat = (t * 2.0).clamp(0.0, 1.0);
                                    ui_state.val = 1.0;
                                } else {
                                    ui_state.sat = 1.0;
                                    ui_state.val = ((1.0 - t) * 2.0).clamp(0.0, 1.0);
                                }
                                apply_hsv = true;
                            }
                            dragging_now |= shade_resp.dragged();
                        }
                    });

                    ui_state.hue_dragging = dragging_now;
                    if apply_hsv {
                        let (r, g, b) = hsv_to_rgb(ui_state.hue_deg, ui_state.sat, ui_state.val);
                        let col = ColorRgba {
                            r,
                            g,
                            b,
                            a: target_alpha,
                        };
                        controller.current_draw_style_mut().color = col;
                        ui_state.hex_input = col.to_hex();
                        if !dragging_now {
                            ui_state.push_recent_color(col);
                        }
                    }

                    ui.add_space(6.0);

                    // Favorite colors (3 saved in a single 3-dot row)
                    let now = ctx.input(|i| i.time);
                    let cur_color = controller.current_draw_style().color.with_alpha(1.0);
                    let cur_rgb = cur_color.to_rgba8();
                    let fav_indices = [0usize, 1, 2];
                    for chunk in fav_indices.chunks(3) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = dot_gap;
                            for &idx in chunk {
                                let fav = ui_state.favorite_colors[idx];
                                let (nr, nresp) = ui.allocate_exact_size(
                                    egui::vec2(dot_sz, dot_sz),
                                    egui::Sense::click_and_drag(),
                                );
                                let np = ui.painter();
                                let fav_rgb = fav.to_rgba8();
                                let is_cur = fav_rgb[0] == cur_rgb[0]
                                    && fav_rgb[1] == cur_rgb[1]
                                    && fav_rgb[2] == cur_rgb[2];
                                np.circle_filled(nr.center(), 7.0, to_color32(fav));
                                np.circle_stroke(
                                    nr.center(),
                                    7.0,
                                    egui::Stroke::new(
                                        if is_cur { 2.0 } else { 1.1 },
                                        if is_cur {
                                            egui::Color32::from_rgb(52, 138, 248)
                                        } else {
                                            border_col
                                        },
                                    ),
                                );

                                let hold_id = egui::Id::unique(("fav_color_hold", idx));
                                let mut hold: Option<(f64, bool)> =
                                    ctx.data(|d| d.get_temp(hold_id).unwrap_or(None));
                                if nresp.is_pointer_button_down_on() {
                                    let (t0, fired) = hold.get_or_insert((now, false));
                                    if !*fired && now - *t0 >= 0.55 {
                                        ui_state.favorite_colors[idx] = cur_color;
                                        *fired = true;
                                    } else if !*fired {
                                        ctx.request_repaint();
                                    }
                                    ctx.data_mut(|d| d.insert_temp(hold_id, hold));
                                } else {
                                    let was_fired = hold.map(|(_, f)| f).unwrap_or(false);
                                    if hold.is_some() {
                                        ctx.data_mut(|d| {
                                            d.insert_temp::<Option<(f64, bool)>>(hold_id, None)
                                        });
                                    }
                                    if nresp.clicked() && !was_fired {
                                        let col = fav.with_alpha(target_alpha);
                                        controller.current_draw_style_mut().color = col;
                                        ui_state.hex_input = col.to_hex();
                                        let (h, s, v) = rgb_to_hsv(col.r, col.g, col.b);
                                        if s > 0.06 {
                                            ui_state.hue_deg = h;
                                        }
                                        ui_state.sat = s;
                                        ui_state.val = v;
                                        ui_state.push_recent_color(col);
                                    }
                                }
                                let _ = nresp.on_hover_text("Tap to use, hold to save current color");
                            }
                        });
                    }

                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Recent").size(10.0));
                    let active_rgb = controller.current_draw_style().color.to_rgba8();
                    let recent: Vec<ColorRgba> =
                        ui_state.recent_colors.iter().copied().take(3).collect();
                    for chunk in recent.chunks(3) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = dot_gap;
                            let row_w =
                                chunk.len() as f32 * dot_sz + chunk.len().saturating_sub(1) as f32 * dot_gap;
                            ui.add_space(((dock_inner_w - row_w) * 0.5).max(0.0));
                            for &rc in chunk {
                                let (rr, rresp) = ui.allocate_exact_size(
                                    egui::vec2(15.0, 15.0),
                                    egui::Sense::click(),
                                );
                                let rp = ui.painter();
                                let rc_rgb = rc.to_rgba8();
                                let is_cur = rc_rgb[0] == active_rgb[0]
                                    && rc_rgb[1] == active_rgb[1]
                                    && rc_rgb[2] == active_rgb[2];
                                rp.circle_filled(rr.center(), 6.5, to_color32(rc));
                                rp.circle_stroke(
                                    rr.center(),
                                    6.5,
                                    egui::Stroke::new(
                                        if is_cur { 2.0 } else { 1.0 },
                                        if is_cur {
                                            egui::Color32::from_rgb(52, 138, 248)
                                        } else {
                                            border_col
                                        },
                                    ),
                                );
                                if rresp.clicked() {
                                    let col = rc.with_alpha(target_alpha);
                                    controller.current_draw_style_mut().color = col;
                                    ui_state.hex_input = col.to_hex();
                                    let (h, s, v) = rgb_to_hsv(col.r, col.g, col.b);
                                    ui_state.hue_deg = h;
                                    ui_state.sat = s;
                                    ui_state.val = v;
                                }
                            }
                        });
                    }
                });
            });
        });

    if ui_state.eyedropper_active {
        let screen_rect = ctx.content_rect();
        let pos_id = egui::Id::unique("eyedropper_loupe_pos");
        let mut loupe_pos: egui::Pos2 = ctx.data(|d| {
            d.get_temp(pos_id)
                .unwrap_or_else(|| screen_rect.center())
        });
        loupe_pos.x = loupe_pos.x.clamp(screen_rect.min.x + 80.0, (screen_rect.max.x - 80.0).max(screen_rect.min.x + 80.0));
        loupe_pos.y = loupe_pos.y.clamp(screen_rect.min.y + 80.0, (screen_rect.max.y - 80.0).max(screen_rect.min.y + 80.0));

        // Sample the world color directly at the loupe crosshair tip (bottom-center of crosshair).
        let sample_dp = loupe_pos;
        let density = controller.viewport.density.max(0.5);
        let (wx, wy) = controller
            .viewport
            .screen_to_world(sample_dp.x * density, sample_dp.y * density);
        let mut picked: Option<ColorRgba> = None;

        let tol = 12.0 / controller.viewport.zoom.max(0.1);
        let vis = controller.document.visible_pages_for_mode(
            controller.viewport.visible_world_rect(),
            controller.scroll_mode,
        );
        'stroke_hit: for (p_idx, p_rect) in &vis {
            let Some(page) = controller.document.pages.get(*p_idx) else {
                continue;
            };
            let (ox, oy) = if controller.document.infinite_canvas {
                (0.0, 0.0)
            } else {
                (p_rect.min_x, p_rect.min_y)
            };
            let lx = wx - ox;
            let ly = wy - oy;
            for stroke in page.strokes.iter().rev() {
                let hw = stroke.style.width_pt * 0.5 + tol;
                for pt in &stroke.points {
                    if (pt.x - lx).hypot(pt.y - ly) <= hw {
                        picked = Some(stroke.style.color);
                        break 'stroke_hit;
                    }
                }
            }
            if picked.is_none() {
                for sticky in page.sticky_notes.iter().rev() {
                    if sticky.rect.contains_point(lx, ly) {
                        picked = Some(sticky.color.fill_color());
                        break 'stroke_hit;
                    }
                }
            }
            if picked.is_none() {
                for img in page.images.iter().rev() {
                    if img.rect.contains_point(lx, ly) && img.width_px > 0 && img.height_px > 0 {
                        let tx = ((lx - img.rect.min_x) / img.rect.width().max(1.0)).clamp(0.0, 1.0);
                        let ty = ((ly - img.rect.min_y) / img.rect.height().max(1.0)).clamp(0.0, 1.0);
                        let u = img.crop.min_x + (img.crop.max_x - img.crop.min_x) * tx;
                        let v = img.crop.min_y + (img.crop.max_y - img.crop.min_y) * ty;
                        let px = ((u * img.width_px as f32).floor() as usize)
                            .min(img.width_px as usize - 1);
                        let py = ((v * img.height_px as f32).floor() as usize)
                            .min(img.height_px as usize - 1);
                        let off = (py * img.width_px as usize + px) * 4;
                        if off + 3 < img.rgba_pixels.len() && img.rgba_pixels[off + 3] > 16 {
                            picked = Some(ColorRgba::from_rgba8(
                                img.rgba_pixels[off],
                                img.rgba_pixels[off + 1],
                                img.rgba_pixels[off + 2],
                                255,
                            ));
                            break 'stroke_hit;
                        }
                    }
                }
            }
            if picked.is_none() {
                if let Some(pdf_bg) = &page.pdf_background {
                    if lx >= 0.0 && ly >= 0.0 && lx <= pdf_bg.width_pt && ly <= pdf_bg.height_pt {
                        let u = (lx / pdf_bg.width_pt.max(1.0)).clamp(0.0, 1.0);
                        let v = (ly / pdf_bg.height_pt.max(1.0)).clamp(0.0, 1.0);
                        ui_state.eyedropper_pdf_request =
                            Some((pdf_bg.pdf_id.clone(), pdf_bg.page_index as usize, u, v));
                        if let Some(pdf_col) = ui_state.eyedropper_pdf_color {
                            picked = Some(pdf_col);
                            break 'stroke_hit;
                        }
                    }
                }
            }
        }
        if picked.is_none() && controller.document.obsidian_canvas {
            if let Some(node) = controller
                .document
                .canvas_board
                .nodes
                .iter()
                .rev()
                .find(|n| n.rect.contains_point(wx, wy))
            {
                picked = Some(node.color.accent_color());
            }
        }
        let sampled = picked
            .unwrap_or_else(|| controller.document.default_background.fill_color())
            .with_alpha(target_alpha);
        let sampled_c32 = to_color32(sampled);
        let sampled_hex = sampled.to_hex();

        // Draw crosshair reticle directly at sample_dp
        let fg_p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("eyedropper_reticle"),
        ));
        fg_p.circle_stroke(sample_dp, 12.0, egui::Stroke::new(2.5, egui::Color32::WHITE));
        fg_p.circle_stroke(sample_dp, 13.5, egui::Stroke::new(1.5, egui::Color32::BLACK));
        fg_p.circle_stroke(sample_dp, 8.0, egui::Stroke::new(4.0, sampled_c32));
        fg_p.circle_filled(sample_dp, 2.0, egui::Color32::WHITE);

        let mut close_eyedropper = false;
        let mut confirm_eyedropper = false;

        // Floating draggable control card sitting cleanly above the crosshair
        let card_pos = egui::pos2(sample_dp.x, (sample_dp.y - 26.0).max(screen_rect.min.y + 72.0));
        egui::Area::new(egui::Id::unique("eyedropper_loupe_card"))
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(card_pos)
            .constrain(true)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // Draggable swatch + hex pill
                        let drag_resp = ui
                            .horizontal(|ui| {
                                let (sw_r, _) = ui.allocate_exact_size(
                                    egui::vec2(26.0, 26.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(sw_r.center(), 11.0, sampled_c32);
                                let border_col = if ui_state.dark_mode {
                                    egui::Color32::from_gray(190)
                                } else {
                                    egui::Color32::from_gray(90)
                                };
                                ui.painter().circle_stroke(
                                    sw_r.center(),
                                    11.0,
                                    egui::Stroke::new(1.5, border_col),
                                );
                                ui.label(
                                    egui::RichText::new(&sampled_hex)
                                        .monospace()
                                        .strong()
                                        .size(13.0),
                                );
                            })
                            .response;
                        let move_resp = ui.interact(
                            drag_resp.rect,
                            egui::Id::unique("eyedropper_drag_handle"),
                            egui::Sense::drag(),
                        );
                        if move_resp.dragged() {
                            loupe_pos += move_resp.drag_delta();
                            ctx.data_mut(|d| d.insert_temp(pos_id, loupe_pos));
                        }

                        ui.separator();
                        if ui.button("Confirm").clicked() {
                            confirm_eyedropper = true;
                        }
                        if crate::icons::close_icon_btn(ui, ui_state.dark_mode, "Close")
                            .clicked()
                        {
                            close_eyedropper = true;
                        }
                    });
                });
            });

        // Also allow dragging directly by the crosshair circle itself
        let target_area = egui::Rect::from_center_size(sample_dp, egui::vec2(38.0, 38.0));
        egui::Area::new(egui::Id::unique("eyedropper_target_drag"))
            .fixed_pos(target_area.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (_, t_resp) =
                    ui.allocate_exact_size(target_area.size(), egui::Sense::drag());
                if t_resp.dragged() {
                    loupe_pos += t_resp.drag_delta();
                    ctx.data_mut(|d| d.insert_temp(pos_id, loupe_pos));
                }
            });

        if confirm_eyedropper {
            controller.current_draw_style_mut().color = sampled;
            ui_state.hex_input = sampled_hex;
            let (h, s, v) = rgb_to_hsv(sampled.r, sampled.g, sampled.b);
            if s > 0.06 {
                ui_state.hue_deg = h;
            }
            ui_state.sat = s;
            ui_state.val = v;
            ui_state.push_recent_color(sampled);
            ui_state.eyedropper_active = false;
            ctx.data_mut(|d| d.insert_temp::<Option<egui::Pos2>>(pos_id, None));
        } else if close_eyedropper {
            ui_state.eyedropper_active = false;
            ctx.data_mut(|d| d.insert_temp::<Option<egui::Pos2>>(pos_id, None));
        }
    }
}

fn draw_brush_preview_curve(
    painter: &egui::Painter,
    rect: egui::Rect,
    brush: BrushKind,
    ink_color: egui::Color32,
) {
    let steps = 22usize;
    let x0 = rect.min.x + 8.0;
    let x1 = rect.max.x - 8.0;
    let cy = rect.center().y;
    let amp = (rect.height() * 0.28).max(4.0);

    let pt_at = |i: usize| -> egui::Pos2 {
        let t = i as f32 / steps as f32;
        let x = x0 + (x1 - x0) * t;
        let y = cy - (t * std::f32::consts::TAU).sin() * amp;
        egui::pos2(x, y)
    };

    for i in 0..steps {
        let t = (i as f32 + 0.5) / steps as f32;
        let p0 = pt_at(i);
        let p1 = pt_at(i + 1);
        let taper = ((t / 0.18).min((1.0 - t) / 0.18)).clamp(0.18, 1.0);
        let swell = (t * std::f32::consts::PI).sin().clamp(0.25, 1.0);
        let angle = (p1.y - p0.y).atan2(p1.x - p0.x);

        let (width, alpha) = match brush {
            BrushKind::GelPen => (2.6 + 0.8 * swell, 1.0),
            BrushKind::TechnicalPen => (1.8, 1.0),
            BrushKind::GPen => (0.8 + 5.2 * taper * swell, 1.0),
            BrushKind::Calligraphy => {
                let nib = (angle - 40.0_f32.to_radians()).sin().abs();
                (1.2 + 5.2 * nib, 1.0)
            }
            BrushKind::InkBrush => (1.2 + 5.8 * taper * swell, if i % 4 == 0 { 0.72 } else { 0.95 }),
            BrushKind::GraphitePencil => (2.8, if i % 2 == 0 { 0.78 } else { 0.52 }),
            BrushKind::Charcoal => (5.2 * (0.7 + 0.3 * swell), if i % 2 == 0 { 0.82 } else { 0.45 }),
            BrushKind::Airbrush => (9.0, 0.20),
        };

        let col = egui::Color32::from_rgba_unmultiplied(
            ink_color.r(),
            ink_color.g(),
            ink_color.b(),
            ((ink_color.a() as f32) * alpha).round().clamp(18.0, 255.0) as u8,
        );
        if brush == BrushKind::Airbrush {
            painter.line_segment([p0, p1], egui::Stroke::new(width * 1.5, col));
            painter.line_segment([p0, p1], egui::Stroke::new(width * 0.7, col));
        } else {
            painter.line_segment([p0, p1], egui::Stroke::new(width, col));
        }
    }
}

fn render_csp_brush_panel(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    ui_state: &mut UiState,
    frame: &egui::Frame,
) {
    let preview_ink = if ui_state.dark_mode {
        egui::Color32::from_rgb(236, 240, 246)
    } else {
        egui::Color32::from_rgb(26, 30, 38)
    };
    let active_brush = controller.current_draw_style().brush;
    let is_brush_tool = matches!(
        controller.active_tool,
        ActiveTool::Pen | ActiveTool::Pencil
    );

    let is_compact = is_phone_screen(ctx);
    let screen = ctx.content_rect();
    let panel_w = if is_compact {
        (screen.width() - if is_short_screen(ctx) { 120.0 } else { 24.0 }).clamp(220.0, 320.0)
    } else {
        244.0
    };
    let tool_prop_max_h = if is_compact {
        (screen.height() - 180.0).clamp(120.0, 420.0)
    } else {
        580.0
    };
    let compact_top_y = top_toolbar_bottom_y(ctx) + 6.0;
    let brush_area = if is_compact {
        egui::Area::new(egui::Id::unique("csp_brush_panel"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, compact_top_y))
            .order(egui::Order::Foreground)
    } else {
        egui::Area::new(egui::Id::unique("csp_brush_panel"))
            .fixed_pos(egui::pos2(92.0, 106.0))
    };

    brush_area
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(panel_w);
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal(|ui| {
                    ui.strong("Sub Tool [Brush]");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::icons::close_icon_btn(ui, ui_state.dark_mode, "Close").clicked() {
                        ui_state.show_brush_panel = false;
                    }
                    });
                });
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt("csp_brush_list_scroll")
                    .scroll_source(egui::scroll_area::ScrollSource::ALL)
                    .max_height(180.0)
                    .show(ui, |ui| {
                        let note_selected = controller.active_tool == ActiveTool::Pen
                            && controller.pen_style.note_brush;
                        let (nc_rect, nc_resp) = ui.allocate_exact_size(
                            egui::vec2(222.0, 44.0),
                            egui::Sense::click(),
                        );
                        let nc_painter = ui.painter_at(nc_rect);
                        if note_selected {
                            nc_painter.rect_filled(
                                nc_rect,
                                8.0,
                                egui::Color32::from_rgba_unmultiplied(52, 138, 248, 42),
                            );
                            nc_painter.rect_stroke(
                                nc_rect,
                                8.0,
                                egui::Stroke::new(1.5, egui::Color32::from_rgb(52, 138, 248)),
                                egui::StrokeKind::Inside,
                            );
                        } else if nc_resp.hovered() {
                            nc_painter.rect_filled(
                                nc_rect,
                                8.0,
                                egui::Color32::from_rgba_unmultiplied(128, 140, 160, 24),
                            );
                        }
                        nc_painter.text(
                            egui::pos2(nc_rect.min.x + 8.0, nc_rect.min.y + 4.0),
                            egui::Align2::LEFT_TOP,
                            "Note Brush (Smooth Ink)",
                            egui::FontId::proportional(13.0),
                            preview_ink,
                        );
                        nc_painter.text(
                            egui::pos2(nc_rect.max.x - 8.0, nc_rect.min.y + 5.0),
                            egui::Align2::RIGHT_TOP,
                            "Smooth",
                            egui::FontId::proportional(10.5),
                            egui::Color32::from_rgb(52, 138, 248),
                        );
                        let nc_curve_rect = egui::Rect::from_min_max(
                            egui::pos2(nc_rect.min.x, nc_rect.min.y + 20.0),
                            nc_rect.max,
                        );
                        draw_brush_preview_curve(
                            &nc_painter,
                            nc_curve_rect,
                            BrushKind::GelPen,
                            preview_ink,
                        );
                        if nc_resp.clicked() {
                            controller.select_note_brush();
                        }

                        ui.add_space(2.0);
                        for brush in BrushKind::ALL {
                            let selected = is_brush_tool
                                && !controller.current_draw_style().note_brush
                                && active_brush == brush;
                            let (card_rect, resp) = ui.allocate_exact_size(
                                egui::vec2(222.0, 44.0),
                                egui::Sense::click(),
                            );
                            let painter = ui.painter_at(card_rect);
                            let bg_fill = if selected {
                                egui::Color32::from_rgba_unmultiplied(52, 138, 248, 42)
                            } else if resp.hovered() {
                                egui::Color32::from_rgba_unmultiplied(128, 140, 160, 24)
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            painter.rect_filled(card_rect, 8.0, bg_fill);
                            if selected {
                                painter.rect_stroke(
                                    card_rect,
                                    8.0,
                                    egui::Stroke::new(1.5, egui::Color32::from_rgb(52, 138, 248)),
                                    egui::StrokeKind::Inside,
                                );
                            }

                            painter.text(
                                egui::pos2(card_rect.min.x + 8.0, card_rect.min.y + 4.0),
                                egui::Align2::LEFT_TOP,
                                brush.label(),
                                egui::FontId::proportional(13.0),
                                preview_ink,
                            );
                            painter.text(
                                egui::pos2(card_rect.max.x - 8.0, card_rect.min.y + 5.0),
                                egui::Align2::RIGHT_TOP,
                                format!("{:.1}pt", brush.default_width_pt()),
                                egui::FontId::proportional(11.0),
                                egui::Color32::from_gray(135),
                            );

                            let curve_rect = egui::Rect::from_min_max(
                                egui::pos2(card_rect.min.x, card_rect.min.y + 20.0),
                                card_rect.max,
                            );
                            draw_brush_preview_curve(&painter, curve_rect, brush, preview_ink);

                            if resp.clicked() {
                                controller.select_brush(brush);
                            }
                        }
                    });

                ui.separator();
                ui.strong("Tool Property");

                egui::ScrollArea::vertical()
                    .id_salt("csp_tool_prop_scroll")
                    .scroll_source(egui::scroll_area::ScrollSource::ALL)
                    .max_height(tool_prop_max_h)
                    .show(ui, |ui| {
                {
                    let style = controller.current_draw_style_mut();
                    ui.add(egui::Slider::new(&mut style.width_pt, 0.5..=40.0).text("Brush Size (pt)"));
                    ui.horizontal(|ui| {
                        for &sz in &[1.0_f32, 2.5, 5.0, 10.0, 20.0] {
                            if ui
                                .selectable_label((style.width_pt - sz).abs() < 0.2, format!("{sz}"))
                                .clicked()
                            {
                                style.width_pt = sz;
                            }
                        }
                    });
                }

                if !(controller.active_tool == ActiveTool::Pen && controller.pen_style.note_brush) {
                    ui.add(
                        egui::Slider::new(&mut controller.smoothing, 0..=100).text("Art Smoothing"),
                    );
                    ui.horizontal(|ui| {
                        for &(lbl, lvl) in &[("Off", 0_u8), ("25", 25), ("55", 55), ("85", 85)] {
                            if ui
                                .selectable_label(controller.smoothing == lvl, lbl)
                                .clicked()
                            {
                                controller.smoothing = lvl;
                            }
                        }
                    });
                }

                {
                    let style = controller.current_draw_style_mut();
                    let mut opacity_pct = (style.opacity * 100.0).round();
                    if ui
                        .add(egui::Slider::new(&mut opacity_pct, 10.0..=100.0).text("Opacity %"))
                        .changed()
                    {
                        style.opacity = (opacity_pct / 100.0).clamp(0.1, 1.0);
                    }
                    ui.horizontal(|ui| {
                        for (lbl, pat) in [
                            ("Solid", StrokePattern::Solid),
                            ("Dashed", StrokePattern::Dashed),
                            ("Dotted", StrokePattern::Dotted),
                        ] {
                            if ui.selectable_label(style.pattern == pat, lbl).clicked() {
                                style.pattern = pat;
                            }
                        }
                    });
                }

                if ui
                    .selectable_label(controller.auto_shape_enabled, "Auto-Shape Snap")
                    .clicked()
                {
                    controller.auto_shape_enabled = !controller.auto_shape_enabled;
                }

                ui.separator();
                ui.strong("Pressure Curve");
                ui.horizontal_wrapped(|ui| {
                    for preset in PressureCurvePreset::ALL {
                        let active = controller.pressure_curve.preset == preset;
                        if ui.selectable_label(active, preset.label()).clicked() {
                            controller.pressure_curve = PressureCurve::from_preset(preset);
                        }
                    }
                });

                let (graph_rect, graph_resp) = ui.allocate_exact_size(
                    egui::vec2(222.0, 68.0),
                    egui::Sense::click_and_drag(),
                );
                let gp = ui.painter_at(graph_rect);
                let graph_bg = if ui_state.dark_mode {
                    egui::Color32::from_rgb(20, 23, 30)
                } else {
                    egui::Color32::from_rgb(242, 245, 250)
                };
                gp.rect_filled(graph_rect, 6.0, graph_bg);
                gp.rect_stroke(
                    graph_rect,
                    6.0,
                    egui::Stroke::new(1.0, egui::Color32::from_gray(150)),
                    egui::StrokeKind::Inside,
                );
                // Subtle 4x4 grid + diagonal reference line
                let grid_col = egui::Color32::from_rgba_unmultiplied(140, 150, 170, 60);
                for step in 1..4 {
                    let f = step as f32 / 4.0;
                    let gx = graph_rect.min.x + graph_rect.width() * f;
                    let gy = graph_rect.min.y + graph_rect.height() * f;
                    gp.line_segment(
                        [egui::pos2(gx, graph_rect.min.y), egui::pos2(gx, graph_rect.max.y)],
                        egui::Stroke::new(0.8, grid_col),
                    );
                    gp.line_segment(
                        [egui::pos2(graph_rect.min.x, gy), egui::pos2(graph_rect.max.x, gy)],
                        egui::Stroke::new(0.8, grid_col),
                    );
                }
                gp.line_segment(
                    [graph_rect.left_bottom(), graph_rect.right_top()],
                    egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(140, 150, 170, 120)),
                );

                // Interactive drag adjusts gamma smoothly to map output at x=0.5 to pointer Y
                if graph_resp.clicked() || graph_resp.dragged() {
                    if let Some(pos) = graph_resp.interact_pointer_pos() {
                        let y_out =
                            ((graph_rect.max.y - pos.y) / graph_rect.height()).clamp(0.08, 0.92);
                        // Solve (0.5)^gamma = y_out -> gamma = ln(y_out) / ln(0.5)
                        let new_gamma = (y_out.ln() / (0.5_f32).ln()).clamp(0.25, 3.0);
                        controller.pressure_curve.preset = PressureCurvePreset::Custom;
                        controller.pressure_curve.gamma = new_gamma;
                        controller.pressure_curve.min_output = 0.0;
                        controller.pressure_curve.max_output = 1.0;
                    }
                }

                // Plot evaluated curve (24 segments)
                let curve_steps = 24usize;
                let curve_col = egui::Color32::from_rgb(44, 134, 248);
                let mut prev_pt = None;
                for i in 0..=curve_steps {
                    let x_norm = i as f32 / curve_steps as f32;
                    let y_norm = controller.pressure_curve.evaluate(x_norm);
                    let pt = egui::pos2(
                        graph_rect.min.x + x_norm * graph_rect.width(),
                        graph_rect.max.y - y_norm * graph_rect.height(),
                    );
                    if let Some(p0) = prev_pt {
                        gp.line_segment([p0, pt], egui::Stroke::new(2.4, curve_col));
                    }
                    prev_pt = Some(pt);
                }
                // Midpoint handle dot at x = 0.5
                let mid_y = controller.pressure_curve.evaluate(0.5);
                let mid_pos = egui::pos2(
                    graph_rect.center().x,
                    graph_rect.max.y - mid_y * graph_rect.height(),
                );
                gp.circle_filled(mid_pos, 5.0, curve_col);
                gp.circle_stroke(mid_pos, 5.0, egui::Stroke::new(1.5, egui::Color32::WHITE));

                if ui
                    .add(
                        egui::Slider::new(&mut controller.pressure_curve.gamma, 0.25..=3.0)
                            .text("Gamma"),
                    )
                    .changed()
                {
                    controller.pressure_curve.preset = PressureCurvePreset::Custom;
                }
                    });
            });
        });
}


mod canvas;
mod library;
mod overlays;

use library::{format_date_from_ms, render_library_screen};
use overlays::render_pane_overlays;

fn render_page_manager_drawer(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    ui_state: &mut UiState,
    frame: &egui::Frame,
    dark: bool,
) {
    let is_compact = is_phone_screen(ctx);
    let screen = ctx.content_rect();
    let drawer_w = if is_compact {
        (screen.width() - if is_short_screen(ctx) { 120.0 } else { 24.0 }).clamp(220.0, 320.0)
    } else {
        258.0
    };
    let scroll_max_h = if is_compact {
        (screen.height() - 160.0).clamp(120.0, 460.0)
    } else {
        460.0
    };
    let compact_top_y = top_toolbar_bottom_y(ctx) + 6.0;
    let drawer_area = if is_compact {
        egui::Area::new(egui::Id::unique("page_manager_drawer"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, compact_top_y))
            .order(egui::Order::Foreground)
    } else {
        egui::Area::new(egui::Id::unique("page_manager_drawer"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 84.0))
    };
    drawer_area
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(drawer_w);
                ui.horizontal(|ui| {
                    ui.strong(format!("Pages ({})", controller.document.pages.len()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_only_btn(ui, Icon::Plus, false, true, false, dark, "Add Page")
                            .clicked()
                        {
                            controller.add_page();
                        }
                    });
                });
                ui.separator();

                let mut jump_to: Option<usize> = None;
                let mut toggle_bm: Option<usize> = None;
                let mut move_dir: Option<(usize, usize)> = None;
                let mut dup_idx: Option<usize> = None;
                let mut clear_idx: Option<usize> = None;
                let mut del_idx: Option<usize> = None;
                let mut cycle_tpl: Option<usize> = None;

                let page_count = controller.document.pages.len();
                egui::ScrollArea::vertical()
                    .id_salt("page_manager_scroll")
                    .scroll_source(egui::scroll_area::ScrollSource::ALL)
                    .max_height(scroll_max_h)
                    .show(ui, |ui| {
                        for idx in 0..page_count {
                            let page = &controller.document.pages[idx];
                            let is_cur = idx == controller.current_page_idx;
                            let tpl = controller.document.effective_template(idx);
                            let bg = controller.document.effective_background(idx);

                            ui.push_id(page.id.0, |ui| {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    // Mini live vector thumbnail
                                    let (thumb_rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(46.0, 64.0),
                                        egui::Sense::click(),
                                    );
                                    let painter = ui.painter_at(thumb_rect);
                                    painter.rect_filled(thumb_rect, 3.0, to_color32(bg.fill_color()));
                                    if let Some(pdf_bg) = &page.pdf_background {
                                        let pkey = (pdf_bg.pdf_id.clone(), pdf_bg.page_index);
                                        paint_pdf_preview_bg(&painter, thumb_rect, &pkey, ui_state);
                                    }
                                    painter.rect_stroke(
                                        thumb_rect,
                                        3.0,
                                        egui::Stroke::new(
                                            if is_cur { 2.0 } else { 1.0 },
                                            if is_cur {
                                                egui::Color32::from_rgb(35, 118, 244)
                                            } else {
                                                egui::Color32::GRAY
                                            },
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                    let (pw, ph) = page.size.dimensions();
                                    let sx = thumb_rect.width() / pw;
                                    let sy = thumb_rect.height() / ph;
                                    for stroke in page.strokes.iter().take(24) {
                                        if stroke.points.len() >= 2 {
                                            let pts: Vec<egui::Pos2> = stroke
                                                .points
                                                .iter()
                                                .step_by((stroke.points.len() / 10).max(1))
                                                .map(|p| {
                                                    egui::pos2(
                                                        thumb_rect.min.x + p.x * sx,
                                                        thumb_rect.min.y + p.y * sy,
                                                    )
                                                })
                                                .collect();
                                            painter.add(egui::Shape::line(
                                                pts,
                                                egui::Stroke::new(
                                                    1.0,
                                                    to_color32(stroke.style.color),
                                                ),
                                            ));
                                        }
                                    }
                                    if resp.clicked() {
                                        jump_to = Some(idx);
                                    }

                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            if ui
                                                .selectable_label(is_cur, format!("Page {}", idx + 1))
                                                .clicked()
                                            {
                                                jump_to = Some(idx);
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if icon_only_btn(
                                                        ui,
                                                        Icon::Bookmark,
                                                        page.bookmarked,
                                                        true,
                                                        false,
                                                        dark,
                                                        if page.bookmarked { "Unpin" } else { "Pin" },
                                                    )
                                                    .clicked()
                                                    {
                                                        toggle_bm = Some(idx);
                                                    }
                                                },
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 2.0;
                                            if icon_only_btn(
                                                ui,
                                                Icon::ArrowUp,
                                                false,
                                                idx > 0,
                                                false,
                                                dark,
                                                "Move Up",
                                            )
                                            .clicked()
                                            {
                                                move_dir = Some((idx, idx - 1));
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::ArrowDown,
                                                false,
                                                idx + 1 < page_count,
                                                false,
                                                dark,
                                                "Move Down",
                                            )
                                            .clicked()
                                            {
                                                move_dir = Some((idx, idx + 1));
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::Copy,
                                                false,
                                                true,
                                                false,
                                                dark,
                                                "Duplicate",
                                            )
                                            .clicked()
                                            {
                                                dup_idx = Some(idx);
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::Eraser,
                                                false,
                                                true,
                                                false,
                                                dark,
                                                "Clear Page",
                                            )
                                            .clicked()
                                            {
                                                clear_idx = Some(idx);
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::Trash,
                                                false,
                                                page_count > 1,
                                                false,
                                                dark,
                                                "Delete Page",
                                            )
                                            .clicked()
                                            {
                                                del_idx = Some(idx);
                                            }
                                        });
                                        if icon_pill_btn(
                                            ui,
                                            Icon::Paper,
                                            Some(tpl.short_label()),
                                            false,
                                            false,
                                            false,
                                            dark,
                                            "Cycle Template",
                                        )
                                        .clicked()
                                        {
                                            cycle_tpl = Some(idx);
                                        }
                                    });
                                });
                            });
                            });
                        }
                    });

                if let Some(i) = jump_to {
                    controller.jump_to_page(i);
                }
                if let Some(i) = toggle_bm {
                    controller.toggle_page_bookmark(i);
                }
                if let Some((f, t)) = move_dir {
                    controller.reorder_page(f, t);
                }
                if let Some(i) = dup_idx {
                    controller.duplicate_page(i);
                }
                if let Some(i) = clear_idx {
                    controller.clear_page(i);
                }
                if let Some(i) = del_idx {
                    controller.delete_page(i);
                }
                if let Some(i) = cycle_tpl {
                    let cur = controller.document.effective_template(i);
                    let next = match cur {
                        PaperTemplate::Blank => PaperTemplate::Lined {
                            spacing: LineSpacing::Medium,
                        },
                        PaperTemplate::Lined { .. } => PaperTemplate::Grid {
                            spacing: GridSpacing::Medium,
                        },
                        PaperTemplate::Grid { .. } => PaperTemplate::Dotted {
                            spacing: GridSpacing::Medium,
                        },
                        PaperTemplate::Dotted { .. } => PaperTemplate::Cornell {
                            spacing: LineSpacing::Medium,
                        },
                        PaperTemplate::Cornell { .. } => PaperTemplate::Blank,
                    };
                    controller.set_page_template_override(i, Some(next));
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
/// Builds the Phase 4 floating tablet UI (Library screen or Editor workspace).
#[allow(clippy::too_many_arguments)]
fn render_text_editing_suite(
    ui: &mut egui::Ui,
    dark: bool,
    font_family: &mut FontFamily,
    font_size_pt: &mut f32,
    bold: &mut bool,
    italic: &mut bool,
    underline: &mut bool,
    align: &mut TextAlign,
    list_style: &mut ListStyle,
    color: &mut Option<ColorRgba>,
    highlight: &mut Option<ColorRgba>,
) -> bool {
    let mut list_changed = false;
    let accent = egui::Color32::from_rgb(52, 138, 248);
    let inactive_bg = if dark {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    } else {
        egui::Color32::from_rgba_unmultiplied(15, 23, 42, 14)
    };
    let fg_normal = if dark {
        egui::Color32::from_rgb(226, 232, 240)
    } else {
        egui::Color32::from_rgb(30, 41, 59)
    };
    let ring_col = if dark {
        egui::Color32::WHITE
    } else {
        egui::Color32::from_rgb(15, 23, 42)
    };

    let pill = |ui: &mut egui::Ui, label: &str, active: bool, w: f32, tip: &str| -> bool {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click());
        let bg = if active { accent } else { inactive_bg };
        let fg = if active { egui::Color32::WHITE } else { fg_normal };
        ui.painter().rect_filled(rect, 6.0, bg);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(11.5),
            fg,
        );
        resp.on_hover_text(tip).clicked()
    };

    let icon_pill = |ui: &mut egui::Ui,
                     active: bool,
                     w: f32,
                     tip: &str,
                     draw: &dyn Fn(&egui::Painter, egui::Rect, egui::Color32)|
     -> bool {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click());
        let bg = if active { accent } else { inactive_bg };
        let fg = if active { egui::Color32::WHITE } else { fg_normal };
        ui.painter().rect_filled(rect, 6.0, bg);
        draw(ui.painter(), rect, fg);
        resp.on_hover_text(tip).clicked()
    };

    ui.spacing_mut().item_spacing.x = 3.0;

    // 1. Font family pills: Sans / Serif / Mono
    for (fam, lbl) in [
        (FontFamily::Sans, "Sans"),
        (FontFamily::Serif, "Serif"),
        (FontFamily::Mono, "Mono"),
    ] {
        if pill(ui, lbl, *font_family == fam, 38.0, lbl) {
            *font_family = fam;
        }
    }

    ui.separator();

    // 2. Font size: - / current pt / + (clamped 10.0..=48.0)
    if icon_pill(ui, false, 24.0, "Decrease font size", &|p, r, fg| {
        let c = r.center();
        p.line_segment(
            [egui::pos2(c.x - 4.5, c.y), egui::pos2(c.x + 4.5, c.y)],
            egui::Stroke::new(1.6, fg),
        );
    }) {
        *font_size_pt = (*font_size_pt - 2.0).clamp(10.0, 48.0);
    }
    let sz_id = ui.scope_id().with("text_suite_font_sz");
    let mut sz_buf: String = ui
        .ctx()
        .data(|d| d.get_temp(sz_id))
        .unwrap_or_else(|| format!("{:.0}", font_size_pt.clamp(10.0, 48.0)));
    let (sz_rect, _) = ui.allocate_exact_size(egui::vec2(32.0, 24.0), egui::Sense::hover());
    ui.painter().rect_filled(sz_rect, 6.0, inactive_bg);
    let mut sz_ui = ui.new_child(egui::UiBuilder::new().max_rect(sz_rect));
    sz_ui.spacing_mut().interact_size = egui::vec2(28.0, 24.0);
    sz_ui.spacing_mut().button_padding = egui::Vec2::ZERO;
    let sz_resp = sz_ui.add(
        egui::TextEdit::singleline(&mut sz_buf)
            .frame(egui::Frame::NONE)
            .desired_width(32.0)
            .align(egui::Align2::CENTER_CENTER)
            .font(egui::FontId::proportional(11.5))
            .text_color(fg_normal),
    );
    if sz_resp.changed() {
        let filtered: String = sz_buf.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
        sz_buf = filtered;
        if let Ok(v) = sz_buf.parse::<f32>() {
            *font_size_pt = v.clamp(10.0, 48.0);
        }
        ui.ctx().data_mut(|d| d.insert_temp(sz_id, sz_buf.clone()));
    } else if !sz_resp.has_focus() {
        let synced = format!("{:.0}", font_size_pt.clamp(10.0, 48.0));
        ui.ctx().data_mut(|d| d.insert_temp(sz_id, synced));
    }
    if icon_pill(ui, false, 24.0, "Increase font size", &|p, r, fg| {
        let c = r.center();
        let st = egui::Stroke::new(1.6, fg);
        p.line_segment([egui::pos2(c.x - 4.5, c.y), egui::pos2(c.x + 4.5, c.y)], st);
        p.line_segment([egui::pos2(c.x, c.y - 4.5), egui::pos2(c.x, c.y + 4.5)], st);
    }) {
        *font_size_pt = (*font_size_pt + 2.0).clamp(10.0, 48.0);
    }

    ui.separator();

    // 3. Style toggles: Bold / Italic / Underline (vector-styled)
    if icon_pill(ui, *bold, 24.0, "Bold", &|p, r, fg| {
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            "B",
            egui::FontId::proportional(13.0),
            fg,
        );
        p.text(
            r.center() + egui::vec2(0.55, 0.0),
            egui::Align2::CENTER_CENTER,
            "B",
            egui::FontId::proportional(13.0),
            fg,
        );
    }) {
        *bold = !*bold;
    }
    if icon_pill(ui, *italic, 24.0, "Italic", &|p, r, fg| {
        let c = r.center();
        let st = egui::Stroke::new(1.5, fg);
        p.line_segment([egui::pos2(c.x - 1.5, c.y - 5.0), egui::pos2(c.x + 3.5, c.y - 5.0)], st);
        p.line_segment([egui::pos2(c.x + 1.0, c.y - 5.0), egui::pos2(c.x - 1.0, c.y + 5.0)], st);
        p.line_segment([egui::pos2(c.x - 3.5, c.y + 5.0), egui::pos2(c.x + 1.5, c.y + 5.0)], st);
    }) {
        *italic = !*italic;
    }
    if icon_pill(ui, *underline, 24.0, "Underline", &|p, r, fg| {
        let c = r.center();
        let st = egui::Stroke::new(1.4, fg);
        p.line_segment([egui::pos2(c.x - 3.5, c.y - 5.0), egui::pos2(c.x - 3.5, c.y - 0.2)], st);
        p.line_segment([egui::pos2(c.x + 3.5, c.y - 5.0), egui::pos2(c.x + 3.5, c.y - 0.2)], st);
        p.line_segment([egui::pos2(c.x - 3.5, c.y - 0.2), egui::pos2(c.x - 1.5, c.y + 2.2)], st);
        p.line_segment([egui::pos2(c.x - 1.5, c.y + 2.2), egui::pos2(c.x + 1.5, c.y + 2.2)], st);
        p.line_segment([egui::pos2(c.x + 1.5, c.y + 2.2), egui::pos2(c.x + 3.5, c.y - 0.2)], st);
        p.line_segment([egui::pos2(c.x - 5.0, c.y + 5.0), egui::pos2(c.x + 5.0, c.y + 5.0)], st);
    }) {
        *underline = !*underline;
    }

    ui.separator();

    // 4. Alignment: Left / Center / Right (vector line icons)
    for (al, tip) in [
        (TextAlign::Left, "Align Left"),
        (TextAlign::Center, "Align Center"),
        (TextAlign::Right, "Align Right"),
    ] {
        if icon_pill(ui, *align == al, 24.0, tip, &|p, r, fg| {
            let c = r.center();
            let st = egui::Stroke::new(1.4, fg);
            let lens = [11.0_f32, 7.0, 11.0, 8.0];
            for (i, len) in lens.iter().enumerate() {
                let y = c.y - 4.5 + i as f32 * 3.0;
                let (x0, x1) = match al {
                    TextAlign::Left => (c.x - 5.5, c.x - 5.5 + len),
                    TextAlign::Center => (c.x - len * 0.5, c.x + len * 0.5),
                    TextAlign::Right => (c.x + 5.5 - len, c.x + 5.5),
                };
                p.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], st);
            }
        }) {
            *align = al;
        }
    }

    ui.separator();

    // 5. List style: None / Bullet / Numbered / Checklist (vector icons)
    for (ls, tip) in [
        (ListStyle::None, "No List"),
        (ListStyle::Bulleted, "Bulleted List"),
        (ListStyle::Numbered, "Numbered List"),
        (ListStyle::Checklist, "Checklist"),
    ] {
        if icon_pill(ui, *list_style == ls, 24.0, tip, &|p, r, fg| {
            let c = r.center();
            let st = egui::Stroke::new(1.3, fg);
            match ls {
                ListStyle::None => {
                    for i in 0..3 {
                        let y = c.y - 3.5 + i as f32 * 3.5;
                        p.line_segment([egui::pos2(c.x - 5.5, y), egui::pos2(c.x + 5.5, y)], st);
                    }
                }
                ListStyle::Bulleted => {
                    for i in 0..3 {
                        let y = c.y - 3.5 + i as f32 * 3.5;
                        p.circle_filled(egui::pos2(c.x - 4.5, y), 1.25, fg);
                        p.line_segment([egui::pos2(c.x - 1.5, y), egui::pos2(c.x + 5.5, y)], st);
                    }
                }
                ListStyle::Numbered => {
                    for i in 0..3 {
                        let y = c.y - 3.5 + i as f32 * 3.5;
                        let n = ["1", "2", "3"][i];
                        p.text(
                            egui::pos2(c.x - 4.6, y),
                            egui::Align2::CENTER_CENTER,
                            n,
                            egui::FontId::proportional(6.5),
                            fg,
                        );
                        p.line_segment([egui::pos2(c.x - 1.2, y), egui::pos2(c.x + 5.5, y)], st);
                    }
                }
                ListStyle::Checklist => {
                    let b1 = egui::Rect::from_center_size(egui::pos2(c.x - 4.2, c.y - 2.6), egui::vec2(4.2, 4.2));
                    let b2 = egui::Rect::from_center_size(egui::pos2(c.x - 4.2, c.y + 2.8), egui::vec2(4.2, 4.2));
                    p.rect_stroke(b1, 0.8, st, egui::StrokeKind::Inside);
                    p.rect_stroke(b2, 0.8, st, egui::StrokeKind::Inside);
                    p.line_segment([egui::pos2(b1.min.x + 0.9, b1.center().y), egui::pos2(b1.center().x - 0.1, b1.max.y - 1.0)], egui::Stroke::new(1.1, fg));
                    p.line_segment([egui::pos2(b1.center().x - 0.1, b1.max.y - 1.0), egui::pos2(b1.max.x - 0.7, b1.min.y + 0.9)], egui::Stroke::new(1.1, fg));
                    p.line_segment([egui::pos2(c.x - 0.5, c.y - 2.6), egui::pos2(c.x + 5.5, c.y - 2.6)], st);
                    p.line_segment([egui::pos2(c.x - 0.5, c.y + 2.8), egui::pos2(c.x + 5.5, c.y + 2.8)], st);
                }
            }
        }) && *list_style != ls {
            *list_style = ls;
            list_changed = true;
        }
    }

    ui.separator();

    // 6. Text color swatches + clear/default
    let default_swatch = if dark {
        egui::Color32::from_rgb(235, 238, 245)
    } else {
        egui::Color32::from_rgb(20, 23, 28)
    };
    let text_swatches: [(Option<ColorRgba>, egui::Color32, &str); 7] = [
        (None, default_swatch, "Default text color"),
        (Some(ColorRgba::from_rgba8(20, 23, 28, 255)), egui::Color32::from_rgb(20, 23, 28), "Black"),
        (Some(ColorRgba::from_rgba8(220, 38, 38, 255)), egui::Color32::from_rgb(220, 38, 38), "Red"),
        (Some(ColorRgba::from_rgba8(37, 99, 235, 255)), egui::Color32::from_rgb(37, 99, 235), "Blue"),
        (Some(ColorRgba::from_rgba8(22, 163, 74, 255)), egui::Color32::from_rgb(22, 163, 74), "Green"),
        (Some(ColorRgba::from_rgba8(217, 119, 6, 255)), egui::Color32::from_rgb(217, 119, 6), "Amber"),
        (Some(ColorRgba::from_rgba8(147, 51, 234, 255)), egui::Color32::from_rgb(147, 51, 234), "Purple"),
    ];
    for (opt, col32, tip) in text_swatches {
        let is_sel = match (*color, opt) {
            (None, None) => true,
            (Some(a), Some(b)) => a.to_rgba8()[..3] == b.to_rgba8()[..3],
            _ => false,
        };
        let (sr, sresp) = ui.allocate_exact_size(egui::vec2(18.0, 22.0), egui::Sense::click());
        if opt.is_none() {
            ui.painter().circle_stroke(sr.center(), 6.5, egui::Stroke::new(1.2, fg_normal));
            ui.painter().line_segment(
                [
                    egui::pos2(sr.center().x - 4.5, sr.center().y + 4.5),
                    egui::pos2(sr.center().x + 4.5, sr.center().y - 4.5),
                ],
                egui::Stroke::new(1.2, fg_normal),
            );
        } else {
            ui.painter().circle_filled(sr.center(), 6.5, col32);
        }
        if is_sel {
            ui.painter().circle_stroke(sr.center(), 8.2, egui::Stroke::new(1.5, ring_col));
        }
        if sresp.on_hover_text(tip).clicked() {
            *color = opt;
        }
    }

    ui.separator();

    // 7. Highlight swatches: None, Yellow, Green, Blue, Pink
    let hl_swatches: [(Option<ColorRgba>, egui::Color32, &str); 5] = [
        (None, egui::Color32::TRANSPARENT, "No highlight"),
        (Some(ColorRgba::from_rgba8(254, 240, 138, 180)), egui::Color32::from_rgb(254, 240, 138), "Yellow highlight"),
        (Some(ColorRgba::from_rgba8(187, 247, 208, 180)), egui::Color32::from_rgb(187, 247, 208), "Green highlight"),
        (Some(ColorRgba::from_rgba8(191, 219, 254, 180)), egui::Color32::from_rgb(191, 219, 254), "Blue highlight"),
        (Some(ColorRgba::from_rgba8(251, 207, 232, 180)), egui::Color32::from_rgb(251, 207, 232), "Pink highlight"),
    ];
    for (opt, col32, tip) in hl_swatches {
        let is_sel = match (*highlight, opt) {
            (None, None) => true,
            (Some(a), Some(b)) => a.to_rgba8()[..3] == b.to_rgba8()[..3],
            _ => false,
        };
        let (sr, sresp) = ui.allocate_exact_size(egui::vec2(18.0, 22.0), egui::Sense::click());
        let box_r = egui::Rect::from_center_size(sr.center(), egui::vec2(13.0, 13.0));
        if opt.is_none() {
            ui.painter().rect_stroke(box_r, 3.0, egui::Stroke::new(1.1, fg_normal), egui::StrokeKind::Inside);
            ui.painter().line_segment(
                [box_r.left_bottom(), box_r.right_top()],
                egui::Stroke::new(1.1, fg_normal),
            );
        } else {
            ui.painter().rect_filled(box_r, 3.0, col32);
        }
        if is_sel {
            ui.painter().rect_stroke(box_r.expand(1.5), 4.0, egui::Stroke::new(1.5, ring_col), egui::StrokeKind::Outside);
        }
        if sresp.on_hover_text(tip).clicked() {
            *highlight = opt;
        }
    }

    list_changed
}

pub fn build_phase3_ui(
    ctx: &egui::Context,
    workspace: &mut SplitWorkspace,
    ui_state: &mut UiState,
    total_w_px: f32,
    total_h_px: f32,
) {
    apply_tablet_theme(ctx, ui_state.dark_mode);
    if ui_state.screen == AppScreen::Library {
        render_library_screen(ctx, ui_state);
        let note_drag_id = egui::Id::unique("lib_note_drag");
        let active_drag: Option<(NoteId, String, f64, bool)> =
            ctx.data(|d| d.get_temp(note_drag_id).unwrap_or(None));
        if let Some((drag_id, drag_title, t0, lifted)) = active_drag {
            let pointer_down = ctx.input(|i| i.pointer.any_down());
            let pos_opt = ctx
                .pointer_latest_pos()
                .or_else(|| ctx.input(|i| i.pointer.interact_pos()));
            let subj_rects: Vec<(i64, egui::Rect)> = ctx
                .data(|d| d.get_temp(egui::Id::unique("lib_subj_rects")).unwrap_or_default());
            let last_hov_id = egui::Id::unique("lib_note_drag_last_subj");
            let mut hovered_subj = pos_opt.and_then(|p| {
                subj_rects
                    .iter()
                    .find(|(_, r)| r.contains(p))
                    .map(|(id, r)| (*id, *r))
            });
            if lifted {
                if let Some((sid, _)) = hovered_subj {
                    ctx.data_mut(|d| d.insert_temp::<Option<i64>>(last_hov_id, Some(sid)));
                } else if pointer_down && pos_opt.is_some() {
                    ctx.data_mut(|d| d.insert_temp::<Option<i64>>(last_hov_id, None));
                } else if !pointer_down {
                    if let Some(sid) = ctx.data(|d| d.get_temp::<Option<i64>>(last_hov_id).unwrap_or(None)) {
                        if let Some((_, r)) = subj_rects.iter().find(|(id, _)| *id == sid) {
                            hovered_subj = Some((sid, *r));
                        }
                    }
                }
            }
            if lifted {
                let now = ctx.input(|i| i.time);
                let lift_t = ((now - (t0 + 0.38)) / 0.16).clamp(0.0, 1.0) as f32;
                let lift_ease = 1.0 - (1.0 - lift_t).powi(3);
                if lift_t < 1.0 {
                    ctx.request_repaint();
                }
                let fg = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("lib_note_drag_fg"),
                ));
                if let Some((_, target_r)) = hovered_subj {
                    fg.rect_stroke(
                        target_r,
                        8.0,
                        egui::Stroke::new(2.2, egui::Color32::from_rgb(56, 148, 255)),
                        egui::StrokeKind::Outside,
                    );
                }
                if let Some(p) = pos_opt {
                    let s = 1.0 + 0.06 * lift_ease;
                    let sz = egui::vec2(148.0 * s, 44.0 * s);
                    let card_r = egui::Rect::from_center_size(
                        p + egui::vec2(0.0, -8.0 * lift_ease),
                        sz,
                    );
                    let shadow_r = card_r.translate(egui::vec2(0.0, 8.0 * lift_ease));
                    fg.rect_filled(
                        shadow_r,
                        10.0,
                        egui::Color32::from_rgba_unmultiplied(0, 0, 0, (90.0 * lift_ease) as u8),
                    );
                    let bg = if ui_state.dark_mode {
                        egui::Color32::from_rgba_unmultiplied(36, 42, 54, 245)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 248)
                    };
                    let fg_col = if ui_state.dark_mode {
                        egui::Color32::from_rgb(236, 240, 248)
                    } else {
                        egui::Color32::from_rgb(24, 30, 42)
                    };
                    fg.rect_filled(card_r, 10.0, bg);
                    fg.rect_stroke(
                        card_r,
                        10.0,
                        egui::Stroke::new(1.8, egui::Color32::from_rgb(56, 148, 255)),
                        egui::StrokeKind::Inside,
                    );
                    fg.with_clip_rect(card_r.shrink(6.0)).text(
                        card_r.center(),
                        egui::Align2::CENTER_CENTER,
                        &drag_title,
                        egui::FontId::proportional(13.0),
                        fg_col,
                    );
                }
            }
            if !pointer_down {
                if lifted {
                    if let Some((target_subj_id, _)) = hovered_subj {
                        ui_state.pending_move_note = Some((drag_id, Some(target_subj_id)));
                    }
                }
                ctx.data_mut(|d| {
                    d.insert_temp::<Option<(NoteId, String, f64, bool)>>(note_drag_id, None);
                    d.insert_temp::<Option<i64>>(last_hov_id, None);
                });
            }
        }
        // Smooth floating lifted card animation when dragging a Subject or Divider
        let drag_label_and_color: Option<(String, egui::Color32)> =
            if let Some((sid, _, _)) = ui_state.library_drag_subject {
                ui_state
                    .cached_subjects
                    .iter()
                    .find(|s| s.id == sid)
                    .map(|s| {
                        let [sr, sg, sb, _] = ColorRgba::from_hex(&s.color_hex)
                            .map(|c| c.to_rgba8())
                            .unwrap_or([56, 148, 255, 255]);
                        (s.name.clone(), egui::Color32::from_rgb(sr, sg, sb))
                    })
            } else if let Some((did, _)) = ui_state.library_drag_divider {
                ui_state
                    .cached_dividers
                    .iter()
                    .find(|d| d.id == did)
                    .map(|d| (d.name.clone(), egui::Color32::from_rgb(56, 148, 255)))
            } else {
                None
            };
        let sd_t0_id = egui::Id::unique("lib_sd_drag_t0");
        if let Some((label, accent)) = drag_label_and_color {
            if !ctx.input(|i| i.pointer.any_down()) {
                ui_state.library_drag_subject = None;
                ui_state.library_drag_divider = None;
                ctx.data_mut(|d| d.insert_temp::<Option<f64>>(sd_t0_id, None));
            } else {
            let now = ctx.input(|i| i.time);
            let t0: f64 = ctx
                .data(|d| d.get_temp::<Option<f64>>(sd_t0_id).unwrap_or(None))
                .unwrap_or(now);
            ctx.data_mut(|d| d.insert_temp::<Option<f64>>(sd_t0_id, Some(t0)));
            let lift_t = ((now - t0) / 0.14).clamp(0.0, 1.0) as f32;
            let lift_ease = 1.0 - (1.0 - lift_t).powi(3);
            if lift_t < 1.0 {
                ctx.request_repaint();
            }
            if let Some(p) = ctx
                .pointer_latest_pos()
                .or_else(|| ctx.input(|i| i.pointer.interact_pos()))
            {
                let fg = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("lib_sd_drag_fg"),
                ));
                let s = 1.0 + 0.05 * lift_ease;
                let sz = egui::vec2(180.0 * s, 34.0 * s);
                let card_r =
                    egui::Rect::from_center_size(p + egui::vec2(0.0, -6.0 * lift_ease), sz);
                let shadow_r = card_r.translate(egui::vec2(0.0, 8.0 * lift_ease));
                fg.rect_filled(
                    shadow_r,
                    8.0,
                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, (90.0 * lift_ease) as u8),
                );
                let bg = if ui_state.dark_mode {
                    egui::Color32::from_rgba_unmultiplied(36, 42, 54, 245)
                } else {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 248)
                };
                let fg_col = if ui_state.dark_mode {
                    egui::Color32::from_rgb(236, 240, 248)
                } else {
                    egui::Color32::from_rgb(24, 30, 42)
                };
                fg.rect_filled(card_r, 8.0, bg);
                fg.rect_stroke(
                    card_r,
                    8.0,
                    egui::Stroke::new(1.8, accent),
                    egui::StrokeKind::Inside,
                );
                fg.with_clip_rect(card_r.shrink(8.0)).text(
                    egui::pos2(card_r.left() + 10.0, card_r.center().y),
                    egui::Align2::LEFT_CENTER,
                    &label,
                    egui::FontId::proportional(13.0),
                    fg_col,
                );
            }
            }
        } else {
            ctx.data_mut(|d| d.insert_temp::<Option<f64>>(sd_t0_id, None));
        }
        return;
    }
    let frame = toolbar_frame(ui_state.dark_mode);

    // 1. Canvas-projected rich text boxes, sticky notes, and images per pane
    let (left_r, right_opt) = workspace.pane_viewport_rects(total_w_px, total_h_px);
    render_pane_overlays(ctx, &mut workspace.primary, left_r, "p0", ui_state);
    if let Some(right_r) = right_opt {
        render_pane_overlays(ctx, &mut workspace.secondary, right_r, "p1", ui_state);
    }

    // Split View center divider
    if workspace.split_enabled {
        let div_x_dp = (left_r.max_x + 3.0) / workspace.primary.viewport.density.max(0.5);
        let total_h_dp = total_h_px / workspace.primary.viewport.density.max(0.5);
        egui::Area::new(egui::Id::unique("split_divider"))
            .fixed_pos(egui::pos2(div_x_dp - 8.0, total_h_dp * 0.4))
            .show(ctx, |ui| {
                let handle = ui.add(
                    egui::Button::new("...")
                        .min_size(egui::vec2(16.0, 72.0))
                        .sense(egui::Sense::drag()),
                );
                if handle.dragged() {
                    let delta_ratio = (handle.drag_delta().x
                        * workspace.primary.viewport.density)
                        / total_w_px.max(1.0);
                    workspace.split_ratio = (workspace.split_ratio + delta_ratio).clamp(0.25, 0.75);
                }
            });
    }

    let total_w_dp = (total_w_px / workspace.primary.viewport.density.max(0.5)).max(320.0);
    let is_compact = is_compact_screen(ctx);
    let is_short = is_short_screen(ctx);
    let is_phone = is_phone_screen(ctx);
    let screen_rect = ctx.content_rect();
    let compact_top_y = top_toolbar_bottom_y(ctx) + 6.0;
    let prev_panel_flags = ui_state.compact_panel_flags();
    let top_frame = top_bar_frame(ui_state.dark_mode);
    let popover_frame = frame.clone();
    let dark = ui_state.dark_mode;
    let transfer_requested_copy: bool;
    let transfer_requested_move: bool;
    {
        let mut transfer_copy = false;
        let mut transfer_move = false;
        let mut toggle_split = false;
        let split_enabled = workspace.split_enabled;
        let active_pane = workspace.active_pane;
        let controller = workspace.active_mut();
        let has_canvas_back = ui_state
            .return_to_canvas_id
            .is_some_and(|cid| controller.document.id != cid);
        let toolbar_min_unscrolled_w = if has_canvas_back { 1000.0 } else { 920.0 };
        let toolbar_scrollable = screen_rect.width() < toolbar_min_unscrolled_w;

        // 2. Sleek Minimalistic Top Toolbar (Primary Bar + Slim Contextual Strip)
        let toolbar_resp = egui::Area::new(egui::Id::unique("top_toolbar"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(ctx, |ui| {
                top_frame.show(ui, |ui| {
                    ui.set_width(if is_short {
                        (screen_rect.width() - 68.0).max(280.0)
                    } else if toolbar_scrollable {
                        (screen_rect.width() - 28.0).max(280.0)
                    } else {
                        (total_w_dp - 28.0).max(300.0)
                    });
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    ui.vertical(|ui| {
                        // Row 1: 3-zone Primary Bar (Nav/History | Core Tools Pill | Compact Actions)
                        let show_labels = total_w_dp >= 1180.0;
                        let mut render_row1 = |ui: &mut egui::Ui| {
                        ui.horizontal(|ui| {
                            // Left zone: Navigation & History
                            if icon_pill_btn(
                                ui,
                                Icon::ChevronLeft,
                                Some("Library"),
                                false,
                                false,
                                false,
                                dark,
                                "Back to Library",
                            )
                            .clicked()
                            {
                                ui_state.pending_save_now = true;
                                ui_state.library_needs_refresh = true;
                                ui_state.show_insert_menu = false;
                                ui_state.show_more_menu = false;
                                ui_state.screen = AppScreen::Library;
                            }
                            if let Some(canvas_id) = ui_state.return_to_canvas_id {
                                if controller.document.id != canvas_id
                                    && icon_pill_btn(
                                        ui,
                                        Icon::ChevronLeft,
                                        Some("Canvas"),
                                        false,
                                        false,
                                        false,
                                        dark,
                                        "Return to Canvas",
                                    )
                                    .clicked()
                                {
                                    ui_state.pending_open_note = Some(canvas_id);
                                    ui_state.return_to_canvas_id = None;
                                }
                            }
                            ui.separator();
                            let can_undo = controller.undo_stack.can_undo();
                            let can_redo = controller.undo_stack.can_redo();
                            if icon_only_btn(
                                ui,
                                Icon::Undo,
                                false,
                                can_undo,
                                false,
                                dark,
                                "Undo",
                            )
                            .clicked()
                            {
                                controller.undo();
                            }
                            if icon_only_btn(
                                ui,
                                Icon::Redo,
                                false,
                                can_redo,
                                false,
                                dark,
                                "Redo",
                            )
                            .clicked()
                            {
                                controller.redo();
                            }

                            ui.separator();
                            let title_resp = ui.add(
                                egui::TextEdit::singleline(&mut controller.document.title)
                                    .frame(egui::Frame::NONE)
                                    .font(egui::FontId::proportional(13.5))
                                    .hint_text("Untitled")
                                    .desired_width(140.0)
                                    .text_color(if dark {
                                        egui::Color32::from_rgb(232, 236, 244)
                                    } else {
                                        egui::Color32::from_rgb(28, 34, 46)
                                    }),
                            );
                            if title_resp.has_focus()
                                && ctx.input(|i| {
                                    i.pointer.any_pressed()
                                        && i.pointer
                                            .interact_pos()
                                            .map(|p| !title_resp.rect.contains(p))
                                            .unwrap_or(true)
                                })
                            {
                                title_resp.surrender_focus();
                            }
                            if title_resp.lost_focus() {
                                ui_state.pending_save_now = true;
                            }

                            ui.add_space(10.0);

                            // Center zone: Recessed pill group of core drawing tools
                            let tool_well_fill = if dark {
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(15, 23, 42, 14)
                            };
                            egui::Frame::NONE
                                .fill(tool_well_fill)
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(4, 2))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for (tool, icon) in [
                                        (ActiveTool::Pen, Icon::Pen),
                                        (ActiveTool::Pencil, Icon::Pencil),
                                        (ActiveTool::Highlighter, Icon::Highlighter),
                                        (ActiveTool::Eraser, Icon::Eraser),
                                        (ActiveTool::Lasso, Icon::Lasso),
                                        (ActiveTool::Text, Icon::Text),
                                        (ActiveTool::Laser, Icon::Laser),
                                    ] {
                                        if tool == ActiveTool::Text
                                            && controller.document.infinite_canvas
                                        {
                                            continue;
                                        }
                                        let selected = controller.effective_tool() == tool;
                                        if icon_pill_btn(
                                            ui,
                                            icon,
                                            show_labels.then_some(tool.label()),
                                            selected,
                                            false,
                                            false,
                                            dark,
                                            tool.label(),
                                        )
                                        .clicked()
                                        {
                                            controller.select_tool(tool);
                                        }
                                    }
                                });

                            // Right zone: Minimal consolidated action buttons
                            let mut render_row1_right = |ui: &mut egui::Ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if toolbar_scrollable {
                                    // Natural left-to-right order on compact screens
                                    if !controller.document.obsidian_canvas
                                        && icon_only_btn(
                                            ui,
                                            Icon::Plus,
                                            ui_state.show_insert_menu,
                                            true,
                                            false,
                                            dark,
                                            "Insert",
                                        )
                                        .clicked()
                                    {
                                        ui_state.show_insert_menu = !ui_state.show_insert_menu;
                                        if ui_state.show_insert_menu {
                                            ui_state.show_more_menu = false;
                                            ui_state.show_paper_menu = false;
                                        }
                                    }
                                    let (rec_lbl, is_danger) = match ui_state.audio_recording_status
                                    {
                                        RecordingStatus::Idle => ("Audio", false),
                                        RecordingStatus::Recording => ("REC", true),
                                        RecordingStatus::Paused => ("PAUSED", true),
                                    };
                                    let audio_active = ui_state.show_audio_bar
                                        || ui_state.audio_recording_status != RecordingStatus::Idle;
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Mic,
                                        Some(rec_lbl),
                                        false,
                                        audio_active,
                                        is_danger,
                                        dark,
                                        "Audio & Transcript",
                                    )
                                    .clicked()
                                    {
                                        ui_state.show_audio_bar = !ui_state.show_audio_bar;
                                        if ui_state.show_audio_bar {
                                            ui_state.show_more_menu = false;
                                            ui_state.show_insert_menu = false;
                                        }
                                    }
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Pages,
                                        show_labels.then_some("Pages"),
                                        false,
                                        ui_state.show_page_manager,
                                        false,
                                        dark,
                                        "Pages",
                                    )
                                    .clicked()
                                    {
                                        ui_state.show_page_manager = !ui_state.show_page_manager;
                                        if ui_state.show_page_manager {
                                            ui_state.show_more_menu = false;
                                            ui_state.show_insert_menu = false;
                                        }
                                    }
                                    let zoom_pct = (controller.viewport.zoom * 100.0).round() as i32;
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new(format!("{zoom_pct}%"))
                                                    .size(12.0)
                                                    .strong(),
                                            )
                                            .frame(false)
                                            .min_size(egui::vec2(0.0, 26.0)),
                                        )
                                        .on_hover_text("Tap to fit page width")
                                        .clicked()
                                        && !controller.zoom_locked
                                    {
                                        let w = controller.document.max_page_width_pt();
                                        controller.viewport.fit_page_width(w, 36.0);
                                        controller.viewport.clamp_camera_to_document_for_mode(
                                            &controller.document,
                                            controller.scroll_mode,
                                        );
                                    }
                                    if icon_only_btn(
                                        ui,
                                        if controller.zoom_locked {
                                            Icon::Lock
                                        } else {
                                            Icon::Unlock
                                        },
                                        controller.zoom_locked,
                                        true,
                                        false,
                                        dark,
                                        if controller.zoom_locked {
                                            "Unlock Zoom"
                                        } else {
                                            "Lock Zoom"
                                        },
                                    )
                                    .clicked()
                                    {
                                        controller.zoom_locked = !controller.zoom_locked;
                                    }
                                    if icon_only_btn(
                                        ui,
                                        Icon::More,
                                        ui_state.show_more_menu,
                                        true,
                                        false,
                                        dark,
                                        "More options",
                                    )
                                    .clicked()
                                    {
                                        ui_state.show_more_menu = !ui_state.show_more_menu;
                                        if ui_state.show_more_menu {
                                            ui_state.show_insert_menu = false;
                                            ui_state.show_paper_menu = false;
                                        }
                                    }
                                } else {
                                    if icon_only_btn(
                                        ui,
                                        Icon::More,
                                        ui_state.show_more_menu,
                                        true,
                                        false,
                                        dark,
                                        "More options",
                                    )
                                    .clicked()
                                    {
                                        ui_state.show_more_menu = !ui_state.show_more_menu;
                                        if ui_state.show_more_menu {
                                            ui_state.show_insert_menu = false;
                                            ui_state.show_paper_menu = false;
                                        }
                                    }
                                    if icon_only_btn(
                                        ui,
                                        if controller.zoom_locked {
                                            Icon::Lock
                                        } else {
                                            Icon::Unlock
                                        },
                                        controller.zoom_locked,
                                        true,
                                        false,
                                        dark,
                                        if controller.zoom_locked {
                                            "Unlock Zoom"
                                        } else {
                                            "Lock Zoom"
                                        },
                                    )
                                    .clicked()
                                    {
                                        controller.zoom_locked = !controller.zoom_locked;
                                    }
                                    let zoom_pct = (controller.viewport.zoom * 100.0).round() as i32;
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new(format!("{zoom_pct}%"))
                                                    .size(12.0)
                                                    .strong(),
                                            )
                                            .frame(false)
                                            .min_size(egui::vec2(0.0, 26.0)),
                                        )
                                        .on_hover_text("Tap to fit page width")
                                        .clicked()
                                        && !controller.zoom_locked
                                    {
                                        let w = controller.document.max_page_width_pt();
                                        controller.viewport.fit_page_width(w, 36.0);
                                        controller.viewport.clamp_camera_to_document_for_mode(
                                            &controller.document,
                                            controller.scroll_mode,
                                        );
                                    }
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Pages,
                                        show_labels.then_some("Pages"),
                                        false,
                                        ui_state.show_page_manager,
                                        false,
                                        dark,
                                        "Pages",
                                    )
                                    .clicked()
                                    {
                                        ui_state.show_page_manager = !ui_state.show_page_manager;
                                        if ui_state.show_page_manager {
                                            ui_state.show_more_menu = false;
                                            ui_state.show_insert_menu = false;
                                        }
                                    }
                                    let (rec_lbl, is_danger) = match ui_state.audio_recording_status
                                    {
                                        RecordingStatus::Idle => ("Audio", false),
                                        RecordingStatus::Recording => ("REC", true),
                                        RecordingStatus::Paused => ("PAUSED", true),
                                    };
                                    let audio_active = ui_state.show_audio_bar
                                        || ui_state.audio_recording_status != RecordingStatus::Idle;
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Mic,
                                        Some(rec_lbl),
                                        false,
                                        audio_active,
                                        is_danger,
                                        dark,
                                        "Audio & Transcript",
                                    )
                                    .clicked()
                                    {
                                        ui_state.show_audio_bar = !ui_state.show_audio_bar;
                                        if ui_state.show_audio_bar {
                                            ui_state.show_more_menu = false;
                                            ui_state.show_insert_menu = false;
                                        }
                                    }
                                    if !controller.document.obsidian_canvas
                                        && icon_only_btn(
                                            ui,
                                            Icon::Plus,
                                            ui_state.show_insert_menu,
                                            true,
                                            false,
                                            dark,
                                            "Insert",
                                        )
                                        .clicked()
                                    {
                                        ui_state.show_insert_menu = !ui_state.show_insert_menu;
                                        if ui_state.show_insert_menu {
                                            ui_state.show_more_menu = false;
                                            ui_state.show_paper_menu = false;
                                        }
                                    }
                                }
                            };
                            if toolbar_scrollable {
                                ui.separator();
                                render_row1_right(ui);
                            } else {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        render_row1_right(ui);
                                    },
                                );
                            }
                        });
                        };
                        if toolbar_scrollable {
                            toolbar_hscroll_row(ctx, ui, "top_toolbar_row1_hscroll", |ui| {
                                render_row1(ui);
                            });
                        } else {
                            render_row1(ui);
                        }

                        // Subtle hairline divider between primary bar and contextual strip
                        let line_col = if dark {
                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                        } else {
                            egui::Color32::from_rgba_unmultiplied(15, 23, 42, 18)
                        };
                        let (sep_rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(sep_rect, 0.0, line_col);

                        // Row 2: Slim Contextual Active-Tool Strip (or Text Editing Suite when typing)
                        let card_selected = controller.document.obsidian_canvas
                            && controller.selected_canvas_node.is_some_and(|nid| {
                                controller.document.canvas_board.nodes.iter().any(|n| {
                                    n.id == nid && matches!(n.kind, CanvasNodeKind::Card { .. })
                                })
                            });
                        let show_text_suite =
                            controller.selected_text_box.is_some() || card_selected;

                        let mut render_row2_content = |ui: &mut egui::Ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if show_text_suite {
                                if let Some((p_idx, tb_id)) = controller.selected_text_box {
                                    if let Some(page) = controller.document.pages.get_mut(p_idx) {
                                        if let Some(tb) =
                                            page.text_boxes.iter_mut().find(|t| t.id == tb_id)
                                        {
                                            let mut color_opt = Some(tb.color);
                                            let list_changed = render_text_editing_suite(
                                                ui,
                                                dark,
                                                &mut tb.font_family,
                                                &mut tb.font_size_pt,
                                                &mut tb.bold,
                                                &mut tb.italic,
                                                &mut tb.underline,
                                                &mut tb.align,
                                                &mut tb.list_style,
                                                &mut color_opt,
                                                &mut tb.highlight,
                                            );
                                            tb.color = color_opt.unwrap_or(if dark {
                                                ColorRgba::from_rgba8(235, 238, 245, 255)
                                            } else {
                                                ColorRgba::BLACK
                                            });
                                            if list_changed {
                                                tb.sync_checklist_len();
                                            }
                                        }
                                    }
                                } else if let Some(nid) = controller.selected_canvas_node {
                                    if let Some(node) = controller
                                        .document
                                        .canvas_board
                                        .nodes
                                        .iter_mut()
                                        .find(|n| n.id == nid)
                                    {
                                        if let CanvasNodeKind::Card { style, .. } = &mut node.kind {
                                            render_text_editing_suite(
                                                ui,
                                                dark,
                                                &mut style.font_family,
                                                &mut style.font_size_pt,
                                                &mut style.bold,
                                                &mut style.italic,
                                                &mut style.underline,
                                                &mut style.align,
                                                &mut style.list_style,
                                                &mut style.color,
                                                &mut style.highlight,
                                            );
                                        }
                                    }
                                }
                            } else {
                            match controller.active_tool {
                                ActiveTool::Pen => {
                                    if ui
                                        .selectable_label(
                                            controller.pen_style.note_brush,
                                            "Note Brush",
                                        )
                                        .clicked()
                                    {
                                        controller.select_note_brush();
                                    }
                                    let brush_lbl = if controller.pen_style.note_brush {
                                        "Art Brushes".to_string()
                                    } else {
                                        format!("Art: {}", controller.pen_style.brush.label())
                                    };
                                    if ui
                                        .selectable_label(
                                            !controller.pen_style.note_brush
                                                || ui_state.show_brush_panel,
                                            brush_lbl,
                                        )
                                        .clicked()
                                    {
                                        if controller.pen_style.note_brush {
                                            controller.select_brush(controller.last_art_brush);
                                            ui_state.show_brush_panel = true;
                                        } else {
                                            ui_state.show_brush_panel = !ui_state.show_brush_panel;
                                        }
                                    }
                                    ui.separator();
                                    let is_pressure =
                                        controller.pen_style.pen_mode == PenMode::PressureSensitive;
                                    if ui
                                        .selectable_label(
                                            is_pressure,
                                            if is_pressure { "Pressure" } else { "Fixed" },
                                        )
                                        .clicked()
                                    {
                                        controller.pen_style.pen_mode = if is_pressure {
                                            PenMode::Fixed
                                        } else {
                                            PenMode::PressureSensitive
                                        };
                                    }
                                    let pat_lbl = match controller.pen_style.pattern {
                                        StrokePattern::Solid => "Solid",
                                        StrokePattern::Dashed => "Dashed",
                                        StrokePattern::Dotted => "Dotted",
                                    };
                                    if ui.button(pat_lbl).clicked() {
                                        controller.pen_style.pattern =
                                            match controller.pen_style.pattern {
                                                StrokePattern::Solid => StrokePattern::Dashed,
                                                StrokePattern::Dashed => StrokePattern::Dotted,
                                                StrokePattern::Dotted => StrokePattern::Solid,
                                            };
                                    }
                                    ui.separator();
                                    ui.add(
                                        egui::Slider::new(
                                            &mut controller.pen_style.width_pt,
                                            0.5..=40.0,
                                        )
                                        .text("pt"),
                                    );
                                    let now = ctx.input(|i| i.time);
                                    let cur_sz = controller.pen_style.width_pt;
                                    for idx in 0..4 {
                                        let fav_sz = ui_state.favorite_sizes[idx];
                                        let is_cur = (fav_sz - cur_sz).abs() < 0.15;
                                        let lbl = if (fav_sz - fav_sz.round()).abs() < 0.05 {
                                            format!("{:.0}", fav_sz)
                                        } else {
                                            format!("{:.1}", fav_sz)
                                        };
                                        let (sr, sresp) = ui.allocate_exact_size(
                                            egui::vec2(30.0, 22.0),
                                            egui::Sense::click_and_drag(),
                                        );
                                        let bg = if is_cur {
                                            egui::Color32::from_rgb(52, 138, 248)
                                        } else if dark {
                                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                                        } else {
                                            egui::Color32::from_rgba_unmultiplied(15, 23, 42, 16)
                                        };
                                        let fg = if is_cur {
                                            egui::Color32::WHITE
                                        } else if dark {
                                            egui::Color32::from_rgb(226, 232, 240)
                                        } else {
                                            egui::Color32::from_rgb(30, 41, 59)
                                        };
                                        ui.painter().rect_filled(sr, 6.0, bg);
                                        ui.painter().text(
                                            sr.center(),
                                            egui::Align2::CENTER_CENTER,
                                            lbl,
                                            egui::FontId::proportional(11.0),
                                            fg,
                                        );
                                        let hold_id = egui::Id::unique(("fav_size_hold", idx));
                                        let mut hold: Option<(f64, bool)> =
                                            ctx.data(|d| d.get_temp(hold_id).unwrap_or(None));
                                        if sresp.is_pointer_button_down_on() {
                                            let (t0, fired) = hold.get_or_insert((now, false));
                                            if !*fired && now - *t0 >= 0.55 {
                                                ui_state.favorite_sizes[idx] = cur_sz;
                                                *fired = true;
                                            } else if !*fired {
                                                ctx.request_repaint();
                                            }
                                            ctx.data_mut(|d| d.insert_temp(hold_id, hold));
                                        } else {
                                            let was_fired = hold.map(|(_, f)| f).unwrap_or(false);
                                            if hold.is_some() {
                                                ctx.data_mut(|d| {
                                                    d.insert_temp::<Option<(f64, bool)>>(
                                                        hold_id, None,
                                                    )
                                                });
                                            }
                                            if sresp.clicked() && !was_fired {
                                                controller.pen_style.width_pt = fav_sz;
                                            }
                                        }
                                        sresp.on_hover_text("Tap to use · Long-press to save size");
                                    }
                                    if !controller.pen_style.note_brush {
                                        ui.add(
                                            egui::Slider::new(&mut controller.smoothing, 0..=100)
                                                .text("Smooth"),
                                        );
                                    }
                                    if ui
                                        .selectable_label(
                                            controller.auto_shape_enabled,
                                            "Auto-Shape",
                                        )
                                        .clicked()
                                    {
                                        controller.auto_shape_enabled =
                                            !controller.auto_shape_enabled;
                                    }
                                }
                                ActiveTool::Pencil => {
                                    let brush_lbl =
                                        format!("Brush: {}", controller.pencil_style.brush.label());
                                    if ui
                                        .selectable_label(ui_state.show_brush_panel, brush_lbl)
                                        .clicked()
                                    {
                                        ui_state.show_brush_panel = !ui_state.show_brush_panel;
                                    }
                                    ui.separator();
                                    ui.add(
                                        egui::Slider::new(
                                            &mut controller.pencil_style.width_pt,
                                            1.0..=30.0,
                                        )
                                        .text("pt"),
                                    );
                                    ui.add(
                                        egui::Slider::new(&mut controller.smoothing, 0..=100)
                                            .text("Smooth"),
                                    );
                                }
                                ActiveTool::Highlighter => {
                                    ui.add(
                                        egui::Slider::new(
                                            &mut controller.highlighter_style.width_pt,
                                            8.0..=32.0,
                                        )
                                        .text("pt"),
                                    );
                                    if ui
                                        .selectable_label(
                                            controller.highlighter_straight_snap,
                                            "Straight",
                                        )
                                        .clicked()
                                    {
                                        controller.highlighter_straight_snap =
                                            !controller.highlighter_straight_snap;
                                    }
                                }
                                ActiveTool::Eraser => {
                                    let is_whole = controller.eraser_mode == EraserMode::Whole;
                                    let anim_t = ctx.animate_bool_responsive(
                                        egui::Id::unique("eraser_mode_toggle_anim"),
                                        is_whole,
                                    );
                                    let text_active = if dark {
                                        egui::Color32::from_rgb(240, 244, 250)
                                    } else {
                                        egui::Color32::from_rgb(20, 26, 36)
                                    };
                                    let text_dim = if dark {
                                        egui::Color32::from_gray(140)
                                    } else {
                                        egui::Color32::from_gray(120)
                                    };
                                    if ui
                                        .add(
                                            egui::Label::new(
                                                egui::RichText::new("Part")
                                                    .size(12.5)
                                                    .strong()
                                                    .color(if !is_whole {
                                                        text_active
                                                    } else {
                                                        text_dim
                                                    }),
                                            )
                                            .sense(egui::Sense::click()),
                                        )
                                        .clicked()
                                    {
                                        controller.eraser_mode = EraserMode::Partial;
                                    }
                                    let (hit_rect, toggle_resp) = ui.allocate_exact_size(
                                        egui::vec2(52.0, 34.0),
                                        egui::Sense::click(),
                                    );
                                    if toggle_resp.clicked() {
                                        controller.eraser_mode = if is_whole {
                                            EraserMode::Partial
                                        } else {
                                            EraserMode::Whole
                                        };
                                    }
                                    let track_rect = egui::Rect::from_center_size(
                                        hit_rect.center(),
                                        egui::vec2(44.0, 22.0),
                                    );
                                    let track_col = if dark {
                                        egui::Color32::from_rgb(52, 60, 74)
                                    } else {
                                        egui::Color32::from_rgb(210, 218, 232)
                                    };
                                    ui.painter().rect_filled(track_rect, 11.0, track_col);
                                    let knob_x = egui::lerp(
                                        (track_rect.min.x + 11.0)..=(track_rect.max.x - 11.0),
                                        anim_t,
                                    );
                                    ui.painter().circle_filled(
                                        egui::pos2(knob_x, track_rect.center().y),
                                        8.5,
                                        egui::Color32::from_rgb(52, 138, 248),
                                    );
                                    if ui
                                        .add(
                                            egui::Label::new(
                                                egui::RichText::new("Whole")
                                                    .size(12.5)
                                                    .strong()
                                                    .color(if is_whole {
                                                        text_active
                                                    } else {
                                                        text_dim
                                                    }),
                                            )
                                            .sense(egui::Sense::click()),
                                        )
                                        .clicked()
                                    {
                                        controller.eraser_mode = EraserMode::Whole;
                                    }
                                    ui.separator();
                                    ui.add(
                                        egui::Slider::new(
                                            &mut controller.eraser_radius_pt,
                                            6.0..=36.0,
                                        )
                                        .text("Radius"),
                                    );
                                }
                                ActiveTool::Lasso => {
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Lasso,
                                        Some("Freeform"),
                                        controller.lasso_mode == LassoMode::Freeform,
                                        false,
                                        false,
                                        dark,
                                        "Freeform Lasso",
                                    )
                                    .clicked()
                                    {
                                        controller.lasso_mode = LassoMode::Freeform;
                                    }
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Card,
                                        Some("Box"),
                                        controller.lasso_mode == LassoMode::Rectangular,
                                        false,
                                        false,
                                        dark,
                                        "Box Lasso",
                                    )
                                    .clicked()
                                    {
                                        controller.lasso_mode = LassoMode::Rectangular;
                                    }
                                    ui.separator();
                                    let has_sel = controller.selection.is_some();
                                    if ui
                                        .add_enabled_ui(has_sel, |ui| {
                                            icon_pill_btn(
                                                ui,
                                                Icon::Trash,
                                                Some("Cut"),
                                                false,
                                                false,
                                                false,
                                                dark,
                                                "Cut",
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        controller.lasso_cut();
                                    }
                                    if ui
                                        .add_enabled_ui(has_sel, |ui| {
                                            icon_pill_btn(
                                                ui,
                                                Icon::Copy,
                                                Some("Copy"),
                                                false,
                                                false,
                                                false,
                                                dark,
                                                "Copy",
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        controller.lasso_copy();
                                    }
                                    if ui
                                        .add_enabled_ui(controller.clipboard.is_some(), |ui| {
                                            icon_pill_btn(
                                                ui,
                                                Icon::Plus,
                                                Some("Paste"),
                                                false,
                                                false,
                                                false,
                                                dark,
                                                "Paste",
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        controller.lasso_paste((20.0, 20.0));
                                    }
                                    if ui
                                        .add_enabled_ui(has_sel, |ui| {
                                            icon_pill_btn(
                                                ui,
                                                Icon::Copy,
                                                Some("Dup"),
                                                false,
                                                false,
                                                false,
                                                dark,
                                                "Duplicate",
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        controller.lasso_duplicate();
                                    }
                                    if ui
                                        .add_enabled_ui(has_sel, |ui| {
                                            icon_pill_btn(
                                                ui,
                                                Icon::Trash,
                                                Some("Del"),
                                                false,
                                                false,
                                                true,
                                                dark,
                                                "Delete",
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        controller.lasso_delete();
                                    }
                                    if ui
                                        .add_enabled_ui(has_sel, |ui| {
                                            icon_pill_btn(
                                                ui,
                                                Icon::Pipette,
                                                Some("Color"),
                                                false,
                                                false,
                                                false,
                                                dark,
                                                "Apply Selected Color",
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        controller
                                            .lasso_restyle(Some(controller.pen_style.color), None);
                                    }
                                    if ui
                                        .add_enabled_ui(has_sel, |ui| {
                                            icon_pill_btn(
                                                ui,
                                                Icon::Group,
                                                Some("Group"),
                                                false,
                                                false,
                                                false,
                                                dark,
                                                "Group / Ungroup",
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        controller.lasso_toggle_group();
                                    }
                                    if split_enabled && has_sel {
                                        if icon_pill_btn(
                                            ui,
                                            Icon::Copy,
                                            Some("Copy Pane"),
                                            false,
                                            false,
                                            false,
                                            dark,
                                            "Copy to Other Pane",
                                        )
                                        .clicked()
                                        {
                                            transfer_copy = true;
                                        }
                                        if icon_pill_btn(
                                            ui,
                                            Icon::ArrowUp,
                                            Some("Move Pane"),
                                            false,
                                            false,
                                            false,
                                            dark,
                                            "Move to Other Pane",
                                        )
                                        .clicked()
                                        {
                                            transfer_move = true;
                                        }
                                    }
                                }
                                ActiveTool::Text => {
                                    ui.label("Tap page to place Text Box");
                                    if let Some((p_idx, tb_id)) = controller.selected_text_box {
                                        if let Some(page) = controller.document.pages.get_mut(p_idx)
                                        {
                                            if let Some(tb) =
                                                page.text_boxes.iter_mut().find(|t| t.id == tb_id)
                                            {
                                                if ui.button(tb.font_family.label()).clicked() {
                                                    tb.font_family = match tb.font_family {
                                                        FontFamily::Sans => FontFamily::Serif,
                                                        FontFamily::Serif => FontFamily::Mono,
                                                        FontFamily::Mono => FontFamily::Sans,
                                                    };
                                                }
                                                ui.add(
                                                    egui::Slider::new(
                                                        &mut tb.font_size_pt,
                                                        10.0..=42.0,
                                                    )
                                                    .text("pt"),
                                                );
                                                if ui.selectable_label(tb.bold, "B").clicked() {
                                                    tb.bold = !tb.bold;
                                                }
                                                if ui.selectable_label(tb.italic, "I").clicked() {
                                                    tb.italic = !tb.italic;
                                                }
                                                if ui.selectable_label(tb.underline, "U").clicked()
                                                {
                                                    tb.underline = !tb.underline;
                                                }
                                                if ui.button(tb.align.label()).clicked() {
                                                    tb.align = match tb.align {
                                                        TextAlign::Left => TextAlign::Center,
                                                        TextAlign::Center => TextAlign::Right,
                                                        TextAlign::Right => TextAlign::Left,
                                                    };
                                                }
                                                if ui.button(tb.list_style.label()).clicked() {
                                                    tb.list_style = match tb.list_style {
                                                        ListStyle::None => ListStyle::Bulleted,
                                                        ListStyle::Bulleted => ListStyle::Numbered,
                                                        ListStyle::Numbered => ListStyle::Checklist,
                                                        ListStyle::Checklist => ListStyle::None,
                                                    };
                                                    tb.sync_checklist_len();
                                                }
                                            }
                                        }
                                    }
                                }
                                ActiveTool::Laser => {
                                    if ui
                                        .selectable_label(
                                            controller.laser.mode == LaserMode::Trail,
                                            "Trail",
                                        )
                                        .clicked()
                                    {
                                        controller.laser.mode = LaserMode::Trail;
                                    }
                                    if ui
                                        .selectable_label(
                                            controller.laser.mode == LaserMode::Dot,
                                            "Dot",
                                        )
                                        .clicked()
                                    {
                                        controller.laser.mode = LaserMode::Dot;
                                    }
                                    ui.separator();
                                    let presets: [([f32; 3], &str); 6] = [
                                        ([0.96, 0.16, 0.16], "Red"),
                                        ([0.16, 0.54, 1.0], "Blue"),
                                        ([0.13, 0.77, 0.37], "Green"),
                                        ([0.96, 0.62, 0.04], "Amber"),
                                        ([0.66, 0.33, 0.97], "Purple"),
                                        ([0.93, 0.28, 0.60], "Pink"),
                                    ];
                                    let cur = controller.laser.rgb();
                                    for (rgb, label) in presets {
                                        let is_sel = (cur[0] - rgb[0]).abs() < 0.02
                                            && (cur[1] - rgb[1]).abs() < 0.02
                                            && (cur[2] - rgb[2]).abs() < 0.02;
                                        let (sr, sresp) = ui.allocate_exact_size(
                                            egui::vec2(20.0, 20.0),
                                            egui::Sense::click(),
                                        );
                                        let col = egui::Color32::from_rgb(
                                            (rgb[0] * 255.0) as u8,
                                            (rgb[1] * 255.0) as u8,
                                            (rgb[2] * 255.0) as u8,
                                        );
                                        ui.painter().circle_filled(sr.center(), 7.5, col);
                                        if is_sel {
                                            ui.painter().circle_stroke(
                                                sr.center(),
                                                9.5,
                                                egui::Stroke::new(
                                                    1.8,
                                                    if dark {
                                                        egui::Color32::WHITE
                                                    } else {
                                                        egui::Color32::from_rgb(15, 23, 42)
                                                    },
                                                ),
                                            );
                                        }
                                        if sresp.on_hover_text(label).clicked() {
                                            controller.laser.custom_rgb = Some(rgb);
                                        }
                                    }
                                    let mut custom = controller.laser.rgb();
                                    if ui.color_edit_button_rgb(&mut custom).changed() {
                                        controller.laser.custom_rgb = Some(custom);
                                    }
                                }
                            }
                            }

                            if controller.document.obsidian_canvas {
                                let mut render_canvas_actions = |ui: &mut egui::Ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let vw = controller.viewport.visible_world_rect();
                                    let cx = (vw.min_x + vw.max_x) * 0.5;
                                    let cy = (vw.min_y + vw.max_y) * 0.5;
                                    if icon_pill_btn(
                                        ui,
                                        Icon::FitView,
                                        Some("Fit"),
                                        false,
                                        false,
                                        false,
                                        dark,
                                        "Fit Canvas View",
                                    )
                                    .clicked()
                                    {
                                        controller.fit_canvas_bounds();
                                    }
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Image,
                                        Some("Image"),
                                        false,
                                        false,
                                        false,
                                        dark,
                                        "Insert Image",
                                    )
                                    .clicked()
                                    {
                                        trigger_insert_image(controller, ui_state);
                                    }
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Group,
                                        Some("Group"),
                                        false,
                                        false,
                                        false,
                                        dark,
                                        "Add Group",
                                    )
                                    .clicked()
                                    {
                                        let before = controller.document.canvas_board.clone();
                                        let mut after = before.clone();
                                        let nid = controller.id_gen.next_canvas_node_id();
                                        after.nodes.push(CanvasNode::new_group(
                                            nid,
                                            cx - 210.0,
                                            cy - 150.0,
                                            "Group",
                                        ));
                                        controller.undo_stack.execute(
                                            EditCommand::UpdateCanvas { before, after },
                                            &mut controller.document,
                                        );
                                        controller.selected_canvas_node = Some(nid);
                                        controller.selected_canvas_edge = None;
                                    }
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Link,
                                        Some("Link Note"),
                                        false,
                                        ui_state.show_link_note_picker,
                                        false,
                                        dark,
                                        "Link Existing Note",
                                    )
                                    .clicked()
                                    {
                                        ui_state.show_link_note_picker =
                                            !ui_state.show_link_note_picker;
                                        if ui_state.show_link_note_picker {
                                            ui_state.library_needs_refresh = true;
                                        }
                                    }
                                    if icon_pill_btn(
                                        ui,
                                        Icon::Card,
                                        Some("Card"),
                                        false,
                                        false,
                                        false,
                                        dark,
                                        "Add Card",
                                    )
                                    .clicked()
                                    {
                                        let before = controller.document.canvas_board.clone();
                                        let mut after = before.clone();
                                        let nid = controller.id_gen.next_canvas_node_id();
                                        after.nodes.push(CanvasNode::new_card(
                                            nid,
                                            cx - 120.0,
                                            cy - 75.0,
                                            "New Card",
                                        ));
                                        controller.undo_stack.execute(
                                            EditCommand::UpdateCanvas { before, after },
                                            &mut controller.document,
                                        );
                                        controller.selected_canvas_node = Some(nid);
                                        controller.selected_canvas_edge = None;
                                    }
                                };
                                if toolbar_scrollable {
                                    ui.separator();
                                    render_canvas_actions(ui);
                                } else {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            render_canvas_actions(ui);
                                        },
                                    );
                                }
                            }
                        };
                        if toolbar_scrollable {
                            toolbar_hscroll_row(ctx, ui, "top_toolbar_row2_hscroll", |ui| {
                                render_row2_content(ui);
                            });
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                render_row2_content(ui);
                            });
                        }
                    });
                });
            });
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::unique("top_toolbar_bottom_y"),
                toolbar_resp.response.rect.max.y,
            );
        });

        // Consolidated '+' Insert Popover (notes only; canvas uses Row 2 directly)
        if ui_state.show_insert_menu && !controller.document.obsidian_canvas {
            let insert_area = if is_phone {
                egui::Area::new(egui::Id::unique("insert_popover"))
                    .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, compact_top_y))
            } else {
                egui::Area::new(egui::Id::unique("insert_popover"))
                    .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-110.0, 84.0))
            };
            insert_area
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    popover_frame.show(ui, |ui| {
                        ui.set_min_width(if is_compact {
                            (screen_rect.width() - 32.0).clamp(172.0, 260.0)
                        } else {
                            172.0
                        });
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if icon_menu_row(ui, Icon::Image, "Insert Image", false, dark).clicked()
                            {
                                ui_state.show_insert_menu = false;
                                trigger_insert_image(controller, ui_state);
                            }
                            if icon_menu_row(ui, Icon::Sticky, "Sticky Note", false, dark).clicked()
                            {
                                ui_state.show_insert_menu = false;
                                let p_idx = controller.current_page_idx;
                                controller.insert_sticky_note(
                                    p_idx,
                                    120.0,
                                    140.0,
                                    StickyColor::Yellow,
                                );
                            }
                        });
                    });
                });
        }

        // Consolidated '...' More / Options Popover
        if ui_state.show_more_menu {
            let more_max_w = (screen_rect.width() - if is_short { 120.0 } else { 48.0 }).clamp(220.0, 300.0);
            let more_max_h = (screen_rect.height() - 28.0).clamp(160.0, 420.0);
            let more_frame = if is_phone {
                popover_frame.clone().inner_margin(egui::Margin::symmetric(10, 8))
            } else {
                popover_frame.clone()
            };
            let more_area = if is_phone {
                egui::Area::new(egui::Id::unique("more_popover"))
                    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            } else {
                egui::Area::new(egui::Id::unique("more_popover"))
                    .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 84.0))
            };
            more_area
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    more_frame.show(ui, |ui| {
                        if is_phone {
                            ui.set_width(more_max_w);
                            ui.set_max_height(more_max_h);
                        } else {
                            ui.set_min_width(232.0);
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = if is_phone { 1.0 } else { 2.0 };
                            if is_phone {
                                ui.horizontal(|ui| {
                                    ui.strong("Note Options");
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if crate::icons::close_icon_btn(ui, dark, "Close")
                                                .clicked()
                                            {
                                                ui_state.show_more_menu = false;
                                            }
                                        },
                                    );
                                });
                                ui.separator();
                            }
                            let mut render_more_body = |ui: &mut egui::Ui| {
                            // Status & Save
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&ui_state.autosave_status)
                                        .size(12.0)
                                        .color(if dark {
                                            egui::Color32::from_gray(175)
                                        } else {
                                            egui::Color32::from_gray(100)
                                        }),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_pill_btn(
                                            ui,
                                            Icon::Save,
                                            Some("Save"),
                                            false,
                                            false,
                                            false,
                                            dark,
                                            "Save Now",
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_save_now = true;
                                            ui_state.show_more_menu = false;
                                        }
                                    },
                                );
                            });
                            ui.separator();

                            // Document
                            ui.label(
                                egui::RichText::new("Document")
                                    .size(11.0)
                                    .strong()
                                    .color(egui::Color32::from_gray(140)),
                            );
                            if icon_menu_row(
                                ui,
                                Icon::Paper,
                                "Paper Style...",
                                ui_state.show_paper_menu,
                                dark,
                            )
                            .clicked()
                            {
                                ui_state.show_paper_menu = !ui_state.show_paper_menu;
                                ui_state.show_more_menu = false;
                            }
                            if icon_menu_row(
                                ui,
                                Icon::Pdf,
                                "PDF Import / Export...",
                                ui_state.show_export_dialog,
                                dark,
                            )
                            .clicked()
                            {
                                ui_state.show_export_dialog = !ui_state.show_export_dialog;
                                ui_state.show_more_menu = false;
                            }
                            let split_lbl = if split_enabled {
                                format!(
                                    "Split View ({})",
                                    if active_pane == PaneId::Primary { "L" } else { "R" }
                                )
                            } else {
                                "Split View".to_string()
                            };
                            if icon_menu_row(ui, Icon::Split, &split_lbl, split_enabled, dark)
                                .clicked()
                            {
                                toggle_split = true;
                                ui_state.show_more_menu = false;
                            }
                            ui.separator();

                            // View
                            ui.label(
                                egui::RichText::new("View")
                                    .size(11.0)
                                    .strong()
                                    .color(egui::Color32::from_gray(140)),
                            );
                            let zoom_pct = (controller.viewport.zoom * 100.0).round() as i32;
                            ui.horizontal(|ui| {
                                ui.label(format!("Zoom: {zoom_pct}%"));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_pill_btn(
                                            ui,
                                            Icon::FitView,
                                            Some("Fit Width"),
                                            false,
                                            false,
                                            false,
                                            dark,
                                            "Fit Page Width",
                                        )
                                        .clicked()
                                        {
                                            let w = controller.document.max_page_width_pt();
                                            controller.viewport.fit_page_width(w, 36.0);
                                            controller
                                                .viewport
                                                .clamp_camera_to_document_for_mode(
                                                    &controller.document,
                                                    controller.scroll_mode,
                                                );
                                        }
                                    },
                                );
                            });
                            let (scroll_icon, scroll_lbl) = match controller.scroll_mode {
                                ScrollMode::VerticalContinuous => {
                                    (Icon::ScrollV, "Scroll: Vertical")
                                }
                                ScrollMode::HorizontalSinglePage => {
                                    (Icon::ScrollH, "Scroll: Horizontal")
                                }
                            };
                            if icon_menu_row(ui, scroll_icon, scroll_lbl, false, dark).clicked() {
                                controller.scroll_mode = match controller.scroll_mode {
                                    ScrollMode::VerticalContinuous => {
                                        ScrollMode::HorizontalSinglePage
                                    }
                                    ScrollMode::HorizontalSinglePage => {
                                        ScrollMode::VerticalContinuous
                                    }
                                };
                                controller.jump_to_page(controller.current_page_idx);
                            }
                            if icon_menu_row(
                                ui,
                                Icon::Search,
                                "Zoom Loupe",
                                controller.zoom_window.enabled,
                                dark,
                            )
                            .clicked()
                            {
                                controller.zoom_window.enabled = !controller.zoom_window.enabled;
                            }
                            ui.separator();

                            // Input & Appearance
                            ui.label(
                                egui::RichText::new("Preferences")
                                    .size(11.0)
                                    .strong()
                                    .color(egui::Color32::from_gray(140)),
                            );
                            let stylus_only =
                                &mut controller.palm_rejection.config.stylus_only_drawing;
                            if icon_menu_row(ui, Icon::Stylus, "S Pen Only", *stylus_only, dark)
                                .clicked()
                            {
                                *stylus_only = !*stylus_only;
                            }
                            let undo_lbl = if controller.two_finger_undo_enabled {
                                "2-Finger Tap Undo: On"
                            } else {
                                "2-Finger Tap Undo: Off"
                            };
                            if icon_menu_row(
                                ui,
                                Icon::Undo,
                                undo_lbl,
                                controller.two_finger_undo_enabled,
                                dark,
                            )
                            .clicked()
                            {
                                controller.two_finger_undo_enabled =
                                    !controller.two_finger_undo_enabled;
                            }
                            let dark_row_resp = ui
                                .allocate_ui_with_layout(
                                    egui::vec2(
                                        ui.available_width(),
                                        if is_compact { 38.0 } else { 0.0 },
                                    ),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        icon_menu_row(
                                            ui,
                                            Icon::Moon,
                                            "Dark Mode",
                                            ui_state.dark_mode,
                                            dark,
                                        )
                                    },
                                )
                                .inner;
                            if dark_row_resp.clicked() {
                                ui_state.dark_mode = !ui_state.dark_mode;
                            }
                            if icon_menu_row(
                                ui,
                                Icon::Hud,
                                "Performance HUD",
                                ui_state.show_hud,
                                dark,
                            )
                            .clicked()
                            {
                                ui_state.show_hud = !ui_state.show_hud;
                            }
                            };
                            if is_phone {
                                egui::ScrollArea::vertical()
                                    .id_salt("more_popover_vscroll")
                                    .scroll_source(egui::scroll_area::ScrollSource::ALL)
                                    .max_height((more_max_h - 48.0).max(96.0))
                                    .show(ui, |ui| {
                                        render_more_body(ui);
                                    });
                            } else {
                                render_more_body(ui);
                            }
                        });
                    });
                });
        }

        transfer_requested_copy = transfer_copy;
        transfer_requested_move = transfer_move;
        if toggle_split {
            workspace.split_enabled = !workspace.split_enabled;
            workspace.set_viewport_size(
                total_w_px,
                total_h_px,
                workspace.primary.viewport.density,
            );
        }
    }

    if transfer_requested_copy {
        workspace.transfer_selection_to_other_pane(false);
    }
    if transfer_requested_move {
        workspace.transfer_selection_to_other_pane(true);
    }

    let controller = workspace.active_mut();
    if is_phone {
        ui_state.enforce_compact_exclusivity(prev_panel_flags);
    }

    // Paper & Color Popovers
    if ui_state.show_paper_menu {
        let paper_area = if is_phone {
            egui::Area::new(egui::Id::unique("paper_popover"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, compact_top_y))
                .order(egui::Order::Foreground)
        } else {
            egui::Area::new(egui::Id::unique("paper_popover"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 84.0))
        };
        paper_area
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    if is_compact {
                        ui.set_max_width((screen_rect.width() - 28.0).max(220.0));
                    }
                    ui.strong("Paper Template");
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let cur_tpl = controller.document.default_template;
                        let paper_bg = controller.document.default_background;
                        let fill_c = to_color32(paper_bg.fill_color());
                        let rule_c = to_color32(paper_bg.rule_color());
                        let margin_c = to_color32(paper_bg.margin_color());
                        for tpl in [
                            PaperTemplate::Blank,
                            PaperTemplate::Lined {
                                spacing: LineSpacing::Medium,
                            },
                            PaperTemplate::Grid {
                                spacing: GridSpacing::Medium,
                            },
                            PaperTemplate::Dotted {
                                spacing: GridSpacing::Medium,
                            },
                            PaperTemplate::Cornell {
                                spacing: LineSpacing::Medium,
                            },
                        ] {
                            let selected = cur_tpl.shader_kind() == tpl.shader_kind();
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(42.0, 50.0),
                                egui::Sense::click(),
                            );
                            let p = ui.painter_at(rect);
                            p.rect_filled(rect, 6.0, fill_c);
                            match tpl.shader_kind() {
                                1 => {
                                    for i in 1..=4 {
                                        let y = rect.min.y + i as f32 * 9.5;
                                        p.line_segment(
                                            [
                                                egui::pos2(rect.min.x + 5.0, y),
                                                egui::pos2(rect.max.x - 5.0, y),
                                            ],
                                            egui::Stroke::new(1.1, rule_c),
                                        );
                                    }
                                }
                                2 => {
                                    for i in 1..=4 {
                                        let y = rect.min.y + i as f32 * 9.5;
                                        p.line_segment(
                                            [
                                                egui::pos2(rect.min.x + 4.0, y),
                                                egui::pos2(rect.max.x - 4.0, y),
                                            ],
                                            egui::Stroke::new(1.0, rule_c),
                                        );
                                    }
                                    for i in 1..=3 {
                                        let x = rect.min.x + i as f32 * 10.5;
                                        p.line_segment(
                                            [
                                                egui::pos2(x, rect.min.y + 4.0),
                                                egui::pos2(x, rect.max.y - 4.0),
                                            ],
                                            egui::Stroke::new(1.0, rule_c),
                                        );
                                    }
                                }
                                3 => {
                                    for row in 1..=4 {
                                        for col in 1..=3 {
                                            p.circle_filled(
                                                egui::pos2(
                                                    rect.min.x + col as f32 * 10.5,
                                                    rect.min.y + row as f32 * 9.5,
                                                ),
                                                1.3,
                                                rule_c,
                                            );
                                        }
                                    }
                                }
                                4 => {
                                    let mx = rect.min.x + 13.0;
                                    p.line_segment(
                                        [
                                            egui::pos2(mx, rect.min.y + 4.0),
                                            egui::pos2(mx, rect.max.y - 11.0),
                                        ],
                                        egui::Stroke::new(1.2, margin_c),
                                    );
                                    p.line_segment(
                                        [
                                            egui::pos2(rect.min.x + 4.0, rect.max.y - 11.0),
                                            egui::pos2(rect.max.x - 4.0, rect.max.y - 11.0),
                                        ],
                                        egui::Stroke::new(1.2, margin_c),
                                    );
                                    for i in 1..=3 {
                                        let y = rect.min.y + i as f32 * 9.5;
                                        p.line_segment(
                                            [
                                                egui::pos2(mx + 3.0, y),
                                                egui::pos2(rect.max.x - 4.0, y),
                                            ],
                                            egui::Stroke::new(1.0, rule_c),
                                        );
                                    }
                                }
                                _ => {}
                            }
                            p.rect_stroke(
                                rect,
                                6.0,
                                egui::Stroke::new(
                                    if selected { 2.2 } else { 1.0 },
                                    if selected {
                                        egui::Color32::from_rgb(52, 138, 248)
                                    } else {
                                        egui::Color32::from_gray(165)
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            if resp.clicked() {
                                controller.document.default_template = tpl;
                            }
                        }
                    });
                    ui.separator();
                    ui.strong("Paper Color");
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for bg in PaperBackground::ALL {
                            let selected = controller.document.default_background == bg;
                            let (cr, cresp) = ui.allocate_exact_size(
                                egui::vec2(34.0, 34.0),
                                egui::Sense::click(),
                            );
                            let cp = ui.painter();
                            cp.circle_filled(cr.center(), 14.0, to_color32(bg.fill_color()));
                            cp.circle_stroke(
                                cr.center(),
                                14.0,
                                egui::Stroke::new(
                                    if selected { 2.5 } else { 1.2 },
                                    if selected {
                                        egui::Color32::from_rgb(52, 138, 248)
                                    } else {
                                        egui::Color32::from_gray(150)
                                    },
                                ),
                            );
                            if cresp.clicked() {
                                let prev_default =
                                    controller.document.default_background.default_ink_color();
                                controller.document.default_background = bg;
                                let c = controller.pen_style.color;
                                let is_very_dark = c.r < 0.15 && c.g < 0.15 && c.b < 0.15;
                                let is_very_light = c.r > 0.85 && c.g > 0.85 && c.b > 0.85;
                                if bg == PaperBackground::Dark && (c == prev_default || is_very_dark)
                                {
                                    controller.pen_style.color = ColorRgba::WHITE;
                                    controller.pencil_style.color = ColorRgba::WHITE;
                                } else if bg != PaperBackground::Dark
                                    && (c == prev_default || is_very_light)
                                {
                                    controller.pen_style.color = ColorRgba::BLACK;
                                    controller.pencil_style.color = ColorRgba::BLACK;
                                }
                            }
                        }
                    });
                });
            });
    }

    if ui_state.show_color_picker && controller.active_tool != ActiveTool::Eraser {
        let color_area = if is_phone {
            egui::Area::new(egui::Id::unique("color_picker_popover"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, compact_top_y))
                .order(egui::Order::Foreground)
        } else {
            egui::Area::new(egui::Id::unique("color_picker_popover"))
                .anchor(egui::Align2::LEFT_CENTER, egui::vec2(96.0, 44.0))
        };
        color_area
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    if is_compact {
                        ui.set_max_width((screen_rect.width() - 28.0).max(220.0));
                    }
                    ui.horizontal(|ui| {
                        ui.strong("Custom Ink Color");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::icons::close_icon_btn(ui, dark, "Close").clicked() {
                                ui_state.show_color_picker = false;
                            }
                        });
                    });
                    let style = controller.current_draw_style_mut();
                    let [r, g, b, _] = style.color.to_rgba8();
                    let mut rgb = [r, g, b];
                    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                        let a = style.color.a;
                        style.color =
                            ColorRgba::from_rgba8(rgb[0], rgb[1], rgb[2], 255).with_alpha(a);
                        ui_state.hex_input = style.color.to_hex();
                        ui_state.push_recent_color(style.color);
                    }
                    ui.horizontal(|ui| {
                        ui.label("Hex:");
                        let resp = ui.text_edit_singleline(&mut ui_state.hex_input);
                        if resp.changed() {
                            if let Some(parsed) = ColorRgba::from_hex(&ui_state.hex_input) {
                                let a = style.color.a;
                                style.color = parsed.with_alpha(a);
                            }
                        }
                    });
                });
            });
    }

    // 3. Page Manager Drawer
    if ui_state.show_page_manager {
        render_page_manager_drawer(ctx, controller, ui_state, &frame, ui_state.dark_mode);
    }

    // 4. Zoom Window Loupe Header Controls
    if controller.zoom_window.enabled {
        let vp_w = controller.viewport.viewport_width_px;
        let vp_h = controller.viewport.viewport_height_px;
        let lr = controller.zoom_window.loupe_screen_rect(vp_w, vp_h);
        let density = controller.viewport.density.max(0.5);
        let loupe_top_dp = lr.min_y / density;
        let p_idx = controller
            .zoom_window
            .page_idx
            .min(controller.document.pages.len().saturating_sub(1));
        let page_dim = controller.document.pages[p_idx].size.dimensions();

        egui::Area::new(egui::Id::unique("zoom_loupe_bar"))
            .fixed_pos(egui::pos2(
                if is_compact { 8.0 } else { 16.0 },
                (loupe_top_dp - 36.0).max(if is_compact { compact_top_y } else { 130.0 }),
            ))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    if is_compact {
                        ui.set_max_width((screen_rect.width() - 24.0).max(200.0));
                    }
                    ui.horizontal(|ui| {
                        ui.strong(format!("Zoom Window (P{})", p_idx + 1));
                        if ui.small_button("<").clicked() {
                            controller.zoom_window.move_source_by(-45.0, 0.0, page_dim);
                        }
                        if ui.small_button(">").clicked() {
                            controller.zoom_window.move_source_by(45.0, 0.0, page_dim);
                        }
                        if ui.small_button("^").clicked() {
                            controller.zoom_window.move_source_by(0.0, -32.0, page_dim);
                        }
                        if ui.small_button("v").clicked() {
                            controller.zoom_window.move_source_by(0.0, 32.0, page_dim);
                        }
                        if ui.small_button("Next Line").clicked() {
                            controller
                                .zoom_window
                                .move_source_by(-999.0, 46.0, page_dim);
                        }
                        if ui.small_button("Close").clicked() {
                            controller.zoom_window.enabled = false;
                        }
                    });
                });
            });
    }

    // 5. Left-Side Interactive Hue Color Selector & Clip Studio Paint Brush Selector
    if let Some(c) = controller.last_committed_color.take() {
        ui_state.push_recent_color(c);
    }
    render_hue_color_dock(ctx, controller, ui_state, &frame);
    if ui_state.show_brush_panel {
        render_csp_brush_panel(ctx, controller, ui_state, &frame);
    }

    // 6. Right-side full-height Audio & Automatic Transcript Window
    if ui_state.show_audio_bar {
        let fmt_time = |ms: u64| -> String {
            let total_s = ms / 1000;
            format!("{:02}:{:02}", total_s / 60, total_s % 60)
        };
        let screen_h_dp = ctx.content_rect().height();
        let top_offset = if is_phone { compact_top_y } else { 84.0_f32 };
        let h_margin = if is_short { 112.0 } else { 24.0 };
        let panel_w = if is_phone {
            (screen_rect.width() - h_margin).clamp(240.0, 420.0)
        } else {
            320.0_f32
        };
        let avail_h = (screen_h_dp - top_offset - 12.0).max(150.0);
        let rec_list_h = ((avail_h - 210.0) * 0.38).clamp(90.0, 260.0);
        let transcript_h = (avail_h - 210.0 - rec_list_h).max(100.0);

        let audio_area = if is_phone {
            egui::Area::new(egui::Id::unique("audio_replay_bar"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, top_offset))
                .order(egui::Order::Foreground)
        } else {
            egui::Area::new(egui::Id::unique("audio_replay_bar"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-8.0, top_offset))
        };
        audio_area
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(panel_w);
                    if is_phone {
                        ui.set_max_height(avail_h);
                    } else {
                        ui.set_min_height(avail_h.max(260.0));
                    }
                    ui.vertical(|ui| {
                        // Pinned header bar
                        ui.horizontal(|ui| {
                            ui.strong("Audio & Transcript");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::icons::close_icon_btn(ui, dark, "Close").clicked() {
                                    ui_state.show_audio_bar = false;
                                }
                            });
                        });
                        if ui_state.audio_recording_status != RecordingStatus::Idle {
                            let secs = ui_state.audio_recording_ms / 1000;
                            let tenths = (ui_state.audio_recording_ms % 1000) / 100;
                            ui.colored_label(
                                egui::Color32::from_rgb(235, 64, 52),
                                format!("REC {:02}:{:02}.{}", secs / 60, secs % 60, tenths),
                            );
                        }
                        ui.separator();

                        egui::ScrollArea::vertical()
                            .id_salt("audio_panel_vscroll")
                            .scroll_source(egui::scroll_area::ScrollSource::ALL)
                            .max_height((avail_h - 44.0).max(96.0))
                            .show(ui, |ui| {
                        // Transport controls
                        ui.horizontal_wrapped(|ui| {
                            let is_rec = ui_state.audio_recording_status != RecordingStatus::Idle;
                            if icon_pill_btn(
                                ui,
                                if is_rec { Icon::Stop } else { Icon::Record },
                                Some(if is_rec { "Stop" } else { "Rec" }),
                                is_rec,
                                false,
                                is_rec,
                                dark,
                                if is_rec { "Stop recording" } else { "Start recording" },
                            )
                            .clicked()
                            {
                                ui_state.pending_audio_rec_toggle = true;
                            }
                            if is_rec {
                                let is_paused =
                                    ui_state.audio_recording_status == RecordingStatus::Paused;
                                if icon_pill_btn(
                                    ui,
                                    if is_paused { Icon::Play } else { Icon::Pause },
                                    Some(if is_paused { "Resume" } else { "Pause" }),
                                    false,
                                    is_paused,
                                    false,
                                    dark,
                                    if is_paused { "Resume recording" } else { "Pause recording" },
                                )
                                .clicked()
                                {
                                    ui_state.pending_audio_rec_pause = true;
                                }
                            }
                            let is_playing =
                                ui_state.audio_playback_status == PlaybackStatus::Playing;
                            if icon_pill_btn(
                                ui,
                                if is_playing { Icon::Pause } else { Icon::Play },
                                Some(if is_playing { "Pause" } else { "Play" }),
                                false,
                                is_playing,
                                false,
                                dark,
                                if is_playing { "Pause playback" } else { "Play recording" },
                            )
                            .clicked()
                            {
                                ui_state.pending_audio_play_toggle = true;
                            }
                            if ui.button("-10s").clicked() {
                                ui_state.pending_audio_skip_ms = Some(-10_000);
                            }
                            if ui.button("+10s").clicked() {
                                ui_state.pending_audio_skip_ms = Some(10_000);
                            }
                            if ui.button(format!("{:.2}x", ui_state.audio_speed)).clicked() {
                                ui_state.pending_audio_cycle_speed = true;
                            }
                            if ui
                                .selectable_label(ui_state.audio_replay_dim_enabled, "Replay Dim")
                                .clicked()
                            {
                                ui_state.audio_replay_dim_enabled =
                                    !ui_state.audio_replay_dim_enabled;
                            }
                        });

                        // Scrubbable Waveform Timeline + Exact Time Seek Slider
                        let dur_u64 = ui_state.audio_duration_ms;
                        let dur = dur_u64.max(1) as f32;
                        let frac = (ui_state.audio_playhead_ms as f32 / dur).clamp(0.0, 1.0);
                        let (wave_rect, wave_resp) = ui.allocate_exact_size(
                            egui::vec2(panel_w - 8.0, 38.0),
                            egui::Sense::click_and_drag(),
                        );
                        let painter = ui.painter_at(wave_rect);
                        painter.rect_filled(
                            wave_rect,
                            6.0,
                            egui::Color32::from_rgba_unmultiplied(30, 36, 48, 60),
                        );

                        let peaks = &ui_state.audio_waveform_peaks;
                        if !peaks.is_empty() {
                            let step = wave_rect.width() / peaks.len() as f32;
                            let mid_y = wave_rect.center().y;
                            for (i, &pk) in peaks.iter().enumerate() {
                                let x = wave_rect.min.x + (i as f32 + 0.5) * step;
                                let h = (pk * (wave_rect.height() * 0.44)).max(2.0);
                                let bar_frac = i as f32 / peaks.len() as f32;
                                let col = if bar_frac <= frac {
                                    egui::Color32::from_rgb(38, 128, 248)
                                } else {
                                    egui::Color32::from_gray(150)
                                };
                                painter.line_segment(
                                    [egui::pos2(x, mid_y - h), egui::pos2(x, mid_y + h)],
                                    egui::Stroke::new((step * 0.65).clamp(1.2, 3.0), col),
                                );
                            }
                        }

                        let play_x = wave_rect.min.x + frac * wave_rect.width();
                        painter.line_segment(
                            [
                                egui::pos2(play_x, wave_rect.min.y),
                                egui::pos2(play_x, wave_rect.max.y),
                            ],
                            egui::Stroke::new(2.0, egui::Color32::from_rgb(240, 72, 62)),
                        );

                        if wave_resp.clicked() || wave_resp.dragged() {
                            if let Some(pos) = wave_resp.interact_pointer_pos() {
                                let t = ((pos.x - wave_rect.min.x) / wave_rect.width())
                                    .clamp(0.0, 1.0);
                                ui_state.pending_audio_seek_ms =
                                    Some((t * dur_u64 as f32).round() as u64);
                            }
                        }

                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(fmt_time(ui_state.audio_playhead_ms))
                                    .monospace()
                                    .size(12.0),
                            );
                            let mut seek_val = ui_state.audio_playhead_ms as f32;
                            let slider_resp = ui.add_enabled(
                                dur_u64 > 0,
                                egui::Slider::new(&mut seek_val, 0.0..=dur)
                                    .show_value(false)
                                    .trailing_fill(true),
                            );
                            if slider_resp.changed() {
                                ui_state.pending_audio_seek_ms = Some(seek_val.round() as u64);
                            }
                            ui.label(
                                egui::RichText::new(fmt_time(dur_u64))
                                    .monospace()
                                    .size(12.0),
                            );
                        });

                        ui.separator();

                        // Recordings list (drag-to-scroll enabled)
                        ui.label(
                            egui::RichText::new(format!(
                                "Recordings ({})",
                                controller.document.recordings.len()
                            ))
                            .strong()
                            .size(12.0),
                        );
                        egui::ScrollArea::vertical()
                            .id_salt("audio_rec_list")
                            .scroll_source(egui::scroll_area::ScrollSource::ALL)
                            .max_height(rec_list_h)
                            .min_scrolled_height(rec_list_h)
                            .show(ui, |ui| {
                                ui.set_min_width(panel_w - 16.0);
                                if controller.document.recordings.is_empty() {
                                    ui.weak("No recordings yet. Tap New Rec.");
                                } else {
                                    for rec in &controller.document.recordings {
                                        let sel =
                                            ui_state.audio_selected_recording == Some(rec.id);
                                        let confirming =
                                            ui_state.confirm_delete_rec_id == Some(rec.id);
                                        ui.push_id(rec.id.0, |ui| {
                                            ui.horizontal(|ui| {
                                                if confirming {
                                                    ui.colored_label(
                                                        egui::Color32::from_rgb(235, 72, 62),
                                                        format!("Delete {}?", rec.name),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            let del_btn = egui::Button::new(
                                                                egui::RichText::new("Delete")
                                                                    .color(egui::Color32::WHITE)
                                                                    .size(11.0),
                                                            )
                                                            .fill(egui::Color32::from_rgb(
                                                                200, 48, 48,
                                                            ));
                                                            if ui.add(del_btn).clicked() {
                                                                ui_state.pending_audio_delete_rec =
                                                                    Some(rec.id);
                                                                ui_state.confirm_delete_rec_id =
                                                                    None;
                                                            }
                                                            if ui.small_button("Cancel").clicked() {
                                                                ui_state.confirm_delete_rec_id =
                                                                    None;
                                                            }
                                                        },
                                                    );
                                                } else {
                                                    let meta_lbl = if rec.transcript.is_empty() {
                                                        format!(
                                                            "{} · {}",
                                                            rec.name,
                                                            fmt_time(rec.duration_ms)
                                                        )
                                                    } else {
                                                        format!(
                                                            "{} · {} ({} lines)",
                                                            rec.name,
                                                            fmt_time(rec.duration_ms),
                                                            rec.transcript.len()
                                                        )
                                                    };
                                                    if ui.selectable_label(sel, meta_lbl).clicked()
                                                    {
                                                        ui_state.pending_audio_select_rec =
                                                            Some(rec.id);
                                                    }
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if ui
                                                                .small_button("Delete")
                                                                .on_hover_text("Delete recording")
                                                                .clicked()
                                                            {
                                                                ui_state.confirm_delete_rec_id =
                                                                    Some(rec.id);
                                                            }
                                                        },
                                                    );
                                                }
                                            });
                                        });
                                    }
                                }
                            });

                        ui.separator();

                        // Automatic Speech-to-Text Transcript (drag-to-scroll enabled)
                        let now_s = ctx.input(|i| i.time);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Transcript (tap: seek · hold: copy)")
                                    .strong()
                                    .size(12.0),
                            );
                            if now_s < ui_state.transcript_copied_until {
                                ui.colored_label(
                                    egui::Color32::from_rgb(38, 160, 88),
                                    "Copied!",
                                );
                            }
                        });
                        let selected_rec = ui_state.audio_selected_recording.and_then(|id| {
                            controller.document.recordings.iter().find(|r| r.id == id)
                        });
                        egui::ScrollArea::vertical()
                            .id_salt("audio_transcript_list")
                            .scroll_source(egui::scroll_area::ScrollSource::ALL)
                            .max_height(transcript_h)
                            .show(ui, |ui| {
                                ui.set_min_width(panel_w - 16.0);
                                let mut any_held = false;
                                if ui_state.audio_recording_status != RecordingStatus::Idle {
                                    for (idx, seg) in
                                        ui_state.audio_live_segments.iter().enumerate()
                                    {
                                        ui.push_id(("live_seg", idx), |ui| {
                                            let line = format!(
                                                "[{}] {}",
                                                fmt_time(seg.start_ms),
                                                seg.text
                                            );
                                            let resp = ui.selectable_label(false, line);
                                            if resp.is_pointer_button_down_on() {
                                                any_held = true;
                                                match &mut ui_state.transcript_hold_state {
                                                    Some((id, t0, fired)) if *id == idx => {
                                                        if !*fired && now_s - *t0 >= 0.55 {
                                                            *fired = true;
                                                            ui_state.pending_copy_text =
                                                                Some(seg.text.clone());
                                                            ui_state.transcript_copied_until =
                                                                now_s + 2.0;
                                                        } else if !*fired {
                                                            ctx.request_repaint();
                                                        }
                                                    }
                                                    slot => {
                                                        *slot = Some((idx, now_s, false));
                                                        ctx.request_repaint();
                                                    }
                                                }
                                            }
                                        });
                                    }
                                    if !ui_state.audio_live_partial_transcript.is_empty() {
                                        let partial = ui_state.audio_live_partial_transcript.clone();
                                        let resp = ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&partial)
                                                    .italics()
                                                    .color(egui::Color32::from_rgb(38, 128, 248)),
                                            )
                                            .sense(egui::Sense::click()),
                                        );
                                        let p_idx = usize::MAX;
                                        if resp.is_pointer_button_down_on() {
                                            any_held = true;
                                            match &mut ui_state.transcript_hold_state {
                                                Some((id, t0, fired)) if *id == p_idx => {
                                                    if !*fired && now_s - *t0 >= 0.55 {
                                                        *fired = true;
                                                        ui_state.pending_copy_text = Some(partial);
                                                        ui_state.transcript_copied_until =
                                                            now_s + 2.0;
                                                    } else if !*fired {
                                                        ctx.request_repaint();
                                                    }
                                                }
                                                slot => {
                                                    *slot = Some((p_idx, now_s, false));
                                                    ctx.request_repaint();
                                                }
                                            }
                                        }
                                    } else if ui_state.audio_live_segments.is_empty() {
                                        ui.weak("Listening...");
                                    }
                                } else if let Some(rec) = selected_rec {
                                    if rec.transcript.is_empty() {
                                        ui.weak("No transcript captured for this recording.");
                                    } else {
                                        let play_ms = ui_state.audio_playhead_ms;
                                        for (idx, seg) in rec.transcript.iter().enumerate() {
                                            let active = play_ms >= seg.start_ms
                                                && play_ms <= seg.end_ms.max(seg.start_ms + 1500);
                                            let line = format!(
                                                "[{}] {}",
                                                fmt_time(seg.start_ms),
                                                seg.text
                                            );
                                            ui.push_id(("seg", idx), |ui| {
                                                let resp = ui.selectable_label(active, line);
                                                let mut suppressed = false;
                                                if resp.is_pointer_button_down_on() {
                                                    any_held = true;
                                                    match &mut ui_state.transcript_hold_state {
                                                        Some((id, t0, fired)) if *id == idx => {
                                                            if !*fired && now_s - *t0 >= 0.55 {
                                                                *fired = true;
                                                                ui_state.pending_copy_text =
                                                                    Some(seg.text.clone());
                                                                ui_state.transcript_copied_until =
                                                                    now_s + 2.0;
                                                            } else if !*fired {
                                                                ctx.request_repaint();
                                                            }
                                                            suppressed = *fired;
                                                        }
                                                        slot => {
                                                            *slot = Some((idx, now_s, false));
                                                            ctx.request_repaint();
                                                        }
                                                    }
                                                } else if let Some((id, _, fired)) =
                                                    ui_state.transcript_hold_state
                                                {
                                                    if id == idx && fired {
                                                        suppressed = true;
                                                    }
                                                }
                                                if resp.clicked() && !suppressed {
                                                    ui_state.pending_audio_seek_ms =
                                                        Some(seg.start_ms);
                                                }
                                            });
                                        }
                                    }
                                } else {
                                    ui.weak("Select a recording or start recording with Auto STT.");
                                }
                                if !any_held {
                                    ui_state.transcript_hold_state = None;
                                }
                            });
                            }); // end audio_panel_vscroll
                    });
                });
            });
    }

    // 6.5 PDF Import / Export & Share Modal
    if ui_state.show_export_dialog {
        let export_area = if is_phone {
            egui::Area::new(egui::Id::unique("pdf_export_dialog"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, compact_top_y))
                .order(egui::Order::Foreground)
        } else {
            egui::Area::new(egui::Id::unique("pdf_export_dialog"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 108.0))
        };
        export_area
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(if is_compact {
                        (screen_rect.width() - 28.0).clamp(240.0, 320.0)
                    } else {
                        300.0
                    });
                    ui.horizontal(|ui| {
                        ui.strong("PDF Import & Vector Export");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::icons::close_icon_btn(ui, dark, "Close").clicked() {
                                ui_state.show_export_dialog = false;
                            }
                        });
                    });
                    ui.separator();

                    ui.label("Import PDF (Android SAF):");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Append to Current Note").clicked() {
                            ui_state.pending_import_pdf_append = true;
                            ui_state.show_export_dialog = false;
                        }
                        if ui.button("Import as New Note").clicked() {
                            ui_state.pending_import_pdf_new_note = true;
                            ui_state.show_export_dialog = false;
                        }
                    });
                    ui.separator();

                    ui.label("Export Format:");
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(!ui_state.export_format_png, "Vector PDF")
                            .clicked()
                        {
                            ui_state.export_format_png = false;
                        }
                        if ui
                            .selectable_label(ui_state.export_format_png, "PNG Image (Page)")
                            .clicked()
                        {
                            ui_state.export_format_png = true;
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label("Pages:");
                        ui.add(
                            egui::TextEdit::singleline(&mut ui_state.export_page_range_text)
                                .hint_text(format!(
                                    "All (1-{}) or e.g. 1-2",
                                    controller.document.pages.len().max(1)
                                ))
                                .desired_width(if is_compact { 120.0 } else { 170.0 }),
                        );
                    });

                    let parsed_range = parse_page_range_input(
                        &ui_state.export_page_range_text,
                        controller.document.pages.len(),
                        controller.current_page_idx,
                        ui_state.export_format_png,
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Save via Files (SAF)").clicked() {
                            ui_state.pending_export_save =
                                Some((ui_state.export_format_png, parsed_range.clone()));
                        }
                        if ui.button("Share Sheet").clicked() {
                            ui_state.pending_export_share =
                                Some((ui_state.export_format_png, parsed_range));
                        }
                    });

                    if let Some(msg) = &ui_state.pdf_status_toast {
                        ui.separator();
                        ui.small(msg);
                    }
                });
            });
    } else if let Some(msg) = ui_state.pdf_status_toast.clone() {
        egui::Area::new(egui::Id::unique("pdf_toast"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 126.0))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.small(msg);
                        if crate::icons::close_icon_btn(ui, dark, "Close").clicked() {
                            ui_state.pdf_status_toast = None;
                        }
                    });
                });
            });
    }

    // 7. Telemetry HUD
    if ui_state.show_hud && !(is_compact && ui_state.any_floating_panel_open()) {
        egui::Area::new(egui::Id::unique("spen_hud"))
            .anchor(
                egui::Align2::RIGHT_BOTTOM,
                if is_compact {
                    egui::vec2(-8.0, -16.0)
                } else {
                    egui::vec2(-16.0, -64.0)
                },
            )
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_min_width(if is_compact {
                        (screen_rect.width() - 24.0).clamp(200.0, 260.0)
                    } else {
                        250.0
                    });
                    ui.strong("Device Telemetry");
                    ui.separator();
                    let t = &controller.telemetry;
                    ui.label(format!(
                        "Render: {:.1} fps ({:.2} ms)",
                        ui_state.fps_ema, ui_state.frame_time_ms
                    ));
                    ui.label(format!(
                        "Pages: {} | Strokes: {} | Verts: {}",
                        controller.document.pages.len(),
                        controller.total_committed_strokes(),
                        ui_state.last_vertex_count
                    ));
                    ui.label(format!(
                        "Tool: {} | Hover: {} | SideBtn: {}",
                        controller.effective_tool().label(),
                        if t.hover_active { "ON" } else { "OFF" },
                        if t.side_button_held { "HELD" } else { "UP" }
                    ));
                    ui.add(
                        egui::ProgressBar::new(t.last_pressure)
                            .text(format!("Pressure {:.2}", t.last_pressure)),
                    );
                    ui.label(format!(
                        "Tilt: {:.1}° | Azimuth: {:.1}°",
                        t.last_tilt_deg, t.last_orientation_deg
                    ));
                    ui.label(format!(
                        "Input Rate: {} Hz (hist {} Hz)",
                        t.samples_per_sec, t.historical_samples_per_sec
                    ));
                    ui.label(format!(
                        "Palm Rejected: {} | Gesture: {}",
                        t.rejected_palm_count, t.last_gesture_label
                    ));
                });
            });
    }

    if is_phone {
        ui_state.enforce_compact_exclusivity(prev_panel_flags);
    }
}

fn parse_page_range_input(
    raw: &str,
    total_pages: usize,
    current_page_idx: usize,
    is_png: bool,
) -> Option<std::ops::RangeInclusive<usize>> {
    let trimmed = raw.trim();
    if total_pages == 0 {
        return None;
    }
    let max_idx = total_pages - 1;
    if trimmed.is_empty() {
        return if is_png {
            let p = current_page_idx.min(max_idx);
            Some(p..=p)
        } else {
            None
        };
    }
    if let Some((a, b)) = trimmed.split_once('-') {
        if let (Ok(s1), Ok(e1)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
            let s0 = s1.saturating_sub(1).min(max_idx);
            let e0 = e1.saturating_sub(1).min(max_idx);
            return Some(s0.min(e0)..=s0.max(e0));
        }
    }
    if let Ok(single) = trimmed.parse::<usize>() {
        let idx = single.saturating_sub(1).min(max_idx);
        return Some(idx..=idx);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_colors_dedup_and_cap_at_eight() {
        let mut ui = UiState::default();
        let c1 = ColorRgba::from_rgba8(10, 20, 30, 255);
        ui.push_recent_color(c1);
        assert_eq!(ui.recent_colors[0].to_rgba8(), [10, 20, 30, 255]);
        // Pushing another color then re-pushing c1 moves c1 back to index 0 without duplicates.
        ui.push_recent_color(ColorRgba::from_rgba8(40, 50, 60, 255));
        ui.push_recent_color(c1);
        assert_eq!(ui.recent_colors[0].to_rgba8(), [10, 20, 30, 255]);
        let count_c1 = ui
            .recent_colors
            .iter()
            .filter(|c| c.to_rgba8() == [10, 20, 30, 255])
            .count();
        assert_eq!(count_c1, 1);

        for i in 0..12 {
            ui.push_recent_color(ColorRgba::from_rgba8(100 + i, 120, 140, 255));
        }
        assert_eq!(ui.recent_colors.len(), 8);
    }
}
