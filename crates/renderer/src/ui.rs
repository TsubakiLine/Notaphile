use crate::icons::{icon_menu_row, icon_only_btn, icon_pill_btn, Icon};
use audio_sync::{PlaybackStatus, RecordingStatus};
use core_model::{
    ActiveTool, BrushKind, CanvasBoard, CanvasColor, CanvasEdge, CanvasNode, CanvasNodeId,
    CanvasNodeKind, CanvasSide, ColorRgba, EditCommand, EraserMode, FontFamily, GridSpacing,
    ImageId, ImageItem, LaserColor, LaserMode, LassoMode, LineSpacing, ListStyle, NoteId,
    PaperBackground, PaperTemplate, PenMode, PressureCurve, PressureCurvePreset, RecordingId, Rect,
    ScrollMode, StickyColor, StickyRuling, StrokePattern, TextAlign,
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
    pub favorite_colors: [ColorRgba; 4],
    pub recent_colors: Vec<ColorRgba>,
    pub fps_ema: f32,
    pub frame_time_ms: f32,
    pub last_vertex_count: usize,
    pub last_index_count: usize,
    pub image_textures: HashMap<ImageId, egui::TextureHandle>,
    pub image_anim_frame: HashMap<ImageId, usize>,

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
    pub pending_toggle_fav: Option<(NoteId, bool)>,
    pub pending_create_divider: Option<String>,
    pub pending_create_subject: Option<(Option<i64>, String)>,
    pub pending_toggle_divider: Option<i64>,
    pub pending_update_subject_color: Option<(i64, String)>,
    pub pending_rename_divider: Option<(i64, String)>,
    pub pending_rename_subject: Option<(i64, String)>,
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
    pub last_auto_focused_sticky_id: Option<u64>,
    pub crop_mode_image_id: Option<u64>,
    pub image_aspect_locked: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            screen: AppScreen::Editor,
            dark_mode: false,
            show_hud: true,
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
                ColorRgba::BLUE,
            ],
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
            image_textures: HashMap::new(),
            image_anim_frame: HashMap::new(),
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
            pending_toggle_fav: None,
            pending_create_divider: None,
            pending_create_subject: None,
            pending_toggle_divider: None,
            pending_update_subject_color: None,
            pending_rename_divider: None,
            pending_rename_subject: None,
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
            last_auto_focused_sticky_id: None,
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

    pub fn record_frame_timing(&mut self, dt_secs: f32) {
        if dt_secs > 0.0001 && dt_secs < 0.5 {
            let inst_fps = 1.0 / dt_secs;
            let inst_ms = dt_secs * 1000.0;
            self.fps_ema = self.fps_ema * 0.90 + inst_fps * 0.10;
            self.frame_time_ms = self.frame_time_ms * 0.90 + inst_ms * 0.10;
        }
    }

    pub fn ensure_image_texture(
        &mut self,
        ctx: &egui::Context,
        img: &ImageItem,
    ) -> egui::TextureId {
        let w = img.width_px.max(1) as usize;
        let h = img.height_px.max(1) as usize;
        let expected = w * h * 4;

        let make_color_image = |pixels: &[u8]| -> egui::ColorImage {
            if pixels.len() >= expected {
                egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels[..expected])
            } else {
                egui::ColorImage::filled([1, 1], egui::Color32::LIGHT_GRAY)
            }
        };

        if img.anim_frames.is_empty() {
            if let Some(handle) = self.image_textures.get(&img.id) {
                return handle.id();
            }
            let color_image = make_color_image(&img.rgba_pixels);
            let handle = ctx.load_texture(
                format!("img_{}", img.id.0),
                color_image,
                egui::TextureOptions::LINEAR,
            );
            let id = handle.id();
            self.image_textures.insert(img.id, handle);
            return id;
        }

        // Animated GIF frame selection based on egui monotonic clock.
        let d0 = img.first_frame_delay_ms.max(20) as u64;
        let total_ms: u64 =
            d0 + img.anim_frames.iter().map(|(d, _)| (*d).max(20) as u64).sum::<u64>();
        let now_ms = (ctx.input(|i| i.time) * 1000.0).max(0.0) as u64;
        let mut cursor = now_ms % total_ms.max(1);
        let (frame_idx, frame_pixels, remaining_ms): (usize, &[u8], u64) = if cursor < d0 {
            (0, &img.rgba_pixels, d0 - cursor)
        } else {
            cursor -= d0;
            let mut found = (0usize, img.rgba_pixels.as_slice(), d0);
            for (i, (delay, pixels)) in img.anim_frames.iter().enumerate() {
                let d = (*delay).max(20) as u64;
                if cursor < d {
                    found = (i + 1, pixels.as_slice(), d - cursor);
                    break;
                }
                cursor -= d;
            }
            found
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(remaining_ms.max(16)));

        if let Some(handle) = self.image_textures.get_mut(&img.id) {
            if self.image_anim_frame.get(&img.id).copied() != Some(frame_idx) {
                handle.set(make_color_image(frame_pixels), egui::TextureOptions::LINEAR);
                self.image_anim_frame.insert(img.id, frame_idx);
            }
            return handle.id();
        }
        let color_image = make_color_image(frame_pixels);
        let handle = ctx.load_texture(
            format!("img_{}", img.id.0),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        let id = handle.id();
        self.image_textures.insert(img.id, handle);
        self.image_anim_frame.insert(img.id, frame_idx);
        id
    }
}

fn apply_tablet_theme(ctx: &egui::Context, dark_mode: bool) {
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

fn render_hue_color_dock(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    ui_state: &mut UiState,
    frame: &egui::Frame,
) {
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

    egui::Area::new(egui::Id::unique("hue_color_dock"))
        .anchor(egui::Align2::LEFT_CENTER, egui::vec2(12.0, 44.0))
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    // Eraser mode quick toggle directly above the color picker
                    if ui
                        .selectable_label(
                            controller.eraser_mode == EraserMode::Partial,
                            egui::RichText::new("Part").size(10.5),
                        )
                        .on_hover_text("Partial Eraser")
                        .clicked()
                    {
                        controller.eraser_mode = EraserMode::Partial;
                    }
                    if ui
                        .selectable_label(
                            controller.eraser_mode == EraserMode::Whole,
                            egui::RichText::new("Whole").size(10.5),
                        )
                        .on_hover_text("Whole Stroke Eraser")
                        .clicked()
                    {
                        controller.eraser_mode = EraserMode::Whole;
                    }
                    ui.separator();
                    let (preview_rect, preview_resp) =
                        ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::click());
                    let p = ui.painter();
                    let preview_col = to_color32(controller.current_draw_style().color);
                    let border_col = if ui_state.dark_mode {
                        egui::Color32::from_gray(190)
                    } else {
                        egui::Color32::from_gray(90)
                    };
                    p.circle_filled(preview_rect.center(), 14.0, preview_col);
                    p.circle_stroke(
                        preview_rect.center(),
                        14.0,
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

                    ui.add_space(4.0);

                    let mut dragging_now = false;
                    let mut apply_hsv = false;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // Vertical Rainbow Hue Bar
                        let (hue_rect, hue_resp) = ui.allocate_exact_size(
                            egui::vec2(22.0, 210.0),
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

                        // Vertical Tint / Shade Bar (White -> Pure Hue -> Black)
                        let (shade_rect, shade_resp) = ui.allocate_exact_size(
                            egui::vec2(18.0, 210.0),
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

                    // 4 favorite colors (tap to select, long press to save current color)
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let now = ctx.input(|i| i.time);
                        let cur_color = controller.current_draw_style().color.with_alpha(1.0);
                        let cur_rgb = cur_color.to_rgba8();
                        for idx in 0..4 {
                            let fav = ui_state.favorite_colors[idx];
                            let (nr, nresp) = ui.allocate_exact_size(
                                egui::vec2(16.0, 16.0),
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
                                    ctx.data_mut(|d| d.insert_temp::<Option<(f64, bool)>>(hold_id, None));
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

                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Recent").size(10.0));
                    let active_rgb = controller.current_draw_style().color.to_rgba8();
                    let recent = ui_state.recent_colors.clone();
                    for chunk in recent.chunks(4) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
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
                        if ui.small_button("×").clicked() {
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

    egui::Area::new(egui::Id::unique("csp_brush_panel"))
        .fixed_pos(egui::pos2(92.0, 106.0))
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(244.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal(|ui| {
                    ui.strong("Sub Tool [Brush]");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("X").clicked() {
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
                    .max_height(580.0)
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

                if controller.active_tool == ActiveTool::Pen && controller.pen_style.note_brush {
                    ui.add(
                        egui::Slider::new(&mut controller.note_brush_smoothing, 0..=100)
                            .text("Note Smooth"),
                    );
                    ui.horizontal(|ui| {
                        for &(lbl, lvl) in &[("Light", 25_u8), ("Balanced", 55), ("Silky", 80)] {
                            if ui
                                .selectable_label(controller.note_brush_smoothing == lvl, lbl)
                                .clicked()
                            {
                                controller.note_brush_smoothing = lvl;
                            }
                        }
                    });
                } else {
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

fn render_pane_overlays(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    pane_rect_px: Rect,
    pane_tag: &str,
    ui_state: &mut UiState,
) {
    let density = controller.viewport.density.max(0.5);
    let pane_offset_dp = egui::vec2(pane_rect_px.min_x / density, pane_rect_px.min_y / density);
    let pane_clip_dp = egui::Rect::from_min_size(
        egui::pos2(pane_offset_dp.x, pane_offset_dp.y),
        egui::vec2(pane_rect_px.width() / density, pane_rect_px.height() / density),
    );
    let visible_world = controller.viewport.visible_world_rect();
    let visible_pages = controller
        .document
        .visible_pages_for_mode(visible_world, controller.scroll_mode);

    let mut pending_text_updates: Vec<(usize, core_model::TextBoxItem, core_model::TextBoxItem)> =
        Vec::new();
    let mut pending_sticky_updates: Vec<(usize, core_model::StickyNoteItem, core_model::StickyNoteItem)> =
        Vec::new();
    let mut pending_image_updates: Vec<(usize, ImageItem, ImageItem)> = Vec::new();
    let mut pending_delete_text: Option<(usize, usize)> = None;
    let mut pending_delete_sticky: Option<(usize, usize)> = None;
    let mut pending_delete_image: Option<(usize, usize)> = None;

    for (page_idx, page_world) in visible_pages {
        let Some(page) = controller.document.pages.get(page_idx) else {
            continue;
        };

        // 1. Images (pixels rendered in wgpu beneath ink strokes; only show interactive
        // overlay/border/handles when the image is selected so unselected images stay static
        // and ink draws cleanly above them).
        if controller.selected_image.is_none() {
            ui_state.crop_mode_image_id = None;
        }
        for (idx, img) in page.images.iter().enumerate() {
            let is_sel = controller.selected_image == Some((page_idx, img.id));
            if !is_sel {
                continue;
            }
            let (origin_x, origin_y) = if controller.document.infinite_canvas {
                (0.0, 0.0)
            } else {
                (page_world.min_x, page_world.min_y)
            };
            let wx = origin_x + img.rect.min_x;
            let wy = origin_y + img.rect.min_y;
            let (sx, sy) = controller.viewport.world_to_screen(wx, wy);
            let scale = controller.viewport.scale_px_per_pt();
            let pos_dp = egui::pos2(sx / density, sy / density) + pane_offset_dp;
            let size_dp = egui::vec2(
                (img.rect.width() * scale / density).max(1.0),
                (img.rect.height() * scale / density).max(1.0),
            );
            let area_rect = egui::Rect::from_min_size(pos_dp, size_dp);
            if !pane_clip_dp.intersects(area_rect) {
                continue;
            }
            let mut edited = img.clone();
            let in_crop = ui_state.crop_mode_image_id == Some(img.id.0);

            egui::Area::new(egui::Id::unique(("img", pane_tag, img.id.0)))
                .fixed_pos(pos_dp)
                .constrain(false)
                .order(egui::Order::Background)
                .show(ctx, |ui| {
                    ui.set_clip_rect(pane_clip_dp);
                    let border_col = if in_crop {
                        egui::Color32::from_rgb(230, 138, 24)
                    } else {
                        egui::Color32::from_rgb(35, 120, 245)
                    };
                    let (rect, resp) =
                        ui.allocate_exact_size(size_dp, egui::Sense::click_and_drag());
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::ZERO,
                        egui::Stroke::new(2.0, border_col),
                        egui::StrokeKind::Outside,
                    );
                    if resp.dragged() {
                        let d = resp.drag_delta() * density / scale;
                        edited.rect.min_x += d.x;
                        edited.rect.max_x += d.x;
                        edited.rect.min_y += d.y;
                        edited.rect.max_y += d.y;
                    }
                });

            {
                let img_screen_rect = egui::Rect::from_min_size(pos_dp, size_dp);
                let handle_col = if in_crop {
                    egui::Color32::from_rgb(230, 138, 24)
                } else {
                    egui::Color32::from_rgb(35, 120, 245)
                };

                // Top-right corner inside the image: Lock aspect + Crop icon + Delete X button
                egui::Area::new(egui::Id::unique(("img_actions", pane_tag, img.id.0)))
                    .fixed_pos(egui::pos2(
                        (img_screen_rect.max.x - 130.0).max(img_screen_rect.min.x + 4.0),
                        img_screen_rect.min.y + 6.0,
                    ))
                    .constrain(false)
                    .order(egui::Order::Middle)
                    .show(ctx, |ui| {
                        ui.set_clip_rect(pane_clip_dp);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let lock_btn = egui::Button::new(
                                egui::RichText::new(if ui_state.image_aspect_locked {
                                    "Lock"
                                } else {
                                    "Free"
                                })
                                .size(11.0)
                                .color(egui::Color32::WHITE),
                            )
                            .fill(if ui_state.image_aspect_locked {
                                egui::Color32::from_rgb(35, 120, 245)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(24, 28, 36, 200)
                            })
                            .corner_radius(egui::CornerRadius::same(6));
                            if ui.add(lock_btn).clicked() {
                                ui_state.image_aspect_locked = !ui_state.image_aspect_locked;
                            }
                            let crop_btn = egui::Button::new(
                                egui::RichText::new(if in_crop { "Done" } else { "Crop" })
                                    .size(11.0)
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(if in_crop {
                                egui::Color32::from_rgb(230, 138, 24)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(24, 28, 36, 200)
                            })
                            .corner_radius(egui::CornerRadius::same(6));
                            if ui.add(crop_btn).clicked() {
                                if in_crop {
                                    ui_state.crop_mode_image_id = None;
                                } else {
                                    ui_state.crop_mode_image_id = Some(img.id.0);
                                }
                            }
                            let del_btn = egui::Button::new(
                                egui::RichText::new("X")
                                    .size(11.0)
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(egui::Color32::from_rgba_unmultiplied(200, 48, 48, 210))
                            .corner_radius(egui::CornerRadius::same(6));
                            if ui.add(del_btn).clicked() {
                                pending_delete_image = Some((page_idx, idx));
                                ui_state.crop_mode_image_id = None;
                            }
                        });
                    });

                // 8 resize / crop handles on the 4 corners and 4 edge midpoints
                let cx = img_screen_rect.center().x;
                let cy = img_screen_rect.center().y;
                let handles: [(usize, egui::Pos2, f32, f32, f32, f32); 8] = [
                    // (id, pos, min_x_mul, min_y_mul, max_x_mul, max_y_mul)
                    (0, img_screen_rect.left_top(), 1.0, 1.0, 0.0, 0.0),
                    (1, egui::pos2(cx, img_screen_rect.min.y), 0.0, 1.0, 0.0, 0.0),
                    (2, img_screen_rect.right_top(), 0.0, 1.0, 1.0, 0.0),
                    (3, egui::pos2(img_screen_rect.max.x, cy), 0.0, 0.0, 1.0, 0.0),
                    (4, img_screen_rect.right_bottom(), 0.0, 0.0, 1.0, 1.0),
                    (5, egui::pos2(cx, img_screen_rect.max.y), 0.0, 0.0, 0.0, 1.0),
                    (6, img_screen_rect.left_bottom(), 1.0, 0.0, 0.0, 1.0),
                    (7, egui::pos2(img_screen_rect.min.x, cy), 1.0, 0.0, 0.0, 0.0),
                ];

                for (hid, hpos, lx_m, ty_m, rx_m, by_m) in handles {
                    let hit_size = 24.0_f32;
                    egui::Area::new(egui::Id::unique(("img_h", pane_tag, img.id.0, hid)))
                        .fixed_pos(hpos - egui::vec2(hit_size * 0.5, hit_size * 0.5))
                        .constrain(false)
                        .order(egui::Order::Middle)
                        .show(ctx, |ui| {
                            ui.set_clip_rect(pane_clip_dp);
                            let (hr, hresp) = ui.allocate_exact_size(
                                egui::vec2(hit_size, hit_size),
                                egui::Sense::drag(),
                            );
                            let hp = ui.painter();
                            hp.circle_filled(hr.center(), 6.0, handle_col);
                            hp.circle_stroke(
                                hr.center(),
                                6.0,
                                egui::Stroke::new(1.5, egui::Color32::WHITE),
                            );
                            if hresp.dragged() {
                                let d = hresp.drag_delta() * density / scale;
                                if in_crop {
                                    let w = img.rect.width().max(24.0);
                                    let h = img.rect.height().max(24.0);
                                    let uv_w = (edited.crop.max_x - edited.crop.min_x).max(0.08);
                                    let uv_h = (edited.crop.max_y - edited.crop.min_y).max(0.08);
                                    let du = (d.x / w) * uv_w;
                                    let dv = (d.y / h) * uv_h;
                                    let min_u = (edited.crop.min_x + du * lx_m)
                                        .clamp(0.0, edited.crop.max_x - 0.08);
                                    let max_u = (edited.crop.max_x + du * rx_m)
                                        .clamp(min_u + 0.08, 1.0);
                                    let min_v = (edited.crop.min_y + dv * ty_m)
                                        .clamp(0.0, edited.crop.max_y - 0.08);
                                    let max_v = (edited.crop.max_y + dv * by_m)
                                        .clamp(min_v + 0.08, 1.0);
                                    let old_min_u = edited.crop.min_x;
                                    let old_max_u = edited.crop.max_x;
                                    let old_min_v = edited.crop.min_y;
                                    let old_max_v = edited.crop.max_y;
                                    edited.crop.min_x = min_u;
                                    edited.crop.max_x = max_u;
                                    edited.crop.min_y = min_v;
                                    edited.crop.max_y = max_v;
                                    let pt_per_u = w / uv_w;
                                    let pt_per_v = h / uv_h;
                                    edited.rect.min_x += (min_u - old_min_u) * pt_per_u;
                                    edited.rect.max_x += (max_u - old_max_u) * pt_per_u;
                                    edited.rect.min_y += (min_v - old_min_v) * pt_per_v;
                                    edited.rect.max_y += (max_v - old_max_v) * pt_per_v;
                                } else if ui_state.image_aspect_locked {
                                    let aspect = (img.rect.width() / img.rect.height().max(1.0))
                                        .clamp(0.05, 20.0);
                                    let has_x = lx_m > 0.0 || rx_m > 0.0;
                                    let has_y = ty_m > 0.0 || by_m > 0.0;
                                    if has_x && has_y {
                                        let dw = if rx_m > 0.0 { d.x } else { -d.x };
                                        let dh = if by_m > 0.0 { d.y } else { -d.y };
                                        let target_w = if dw.abs() >= dh.abs() * aspect {
                                            (edited.rect.width() + dw).max(36.0)
                                        } else {
                                            ((edited.rect.height() + dh).max(28.0)) * aspect
                                        };
                                        let target_h = (target_w / aspect).max(28.0);
                                        if lx_m > 0.0 {
                                            edited.rect.min_x = edited.rect.max_x - target_w;
                                        } else {
                                            edited.rect.max_x = edited.rect.min_x + target_w;
                                        }
                                        if ty_m > 0.0 {
                                            edited.rect.min_y = edited.rect.max_y - target_h;
                                        } else {
                                            edited.rect.max_y = edited.rect.min_y + target_h;
                                        }
                                    } else if has_x {
                                        let dw = if rx_m > 0.0 { d.x } else { -d.x };
                                        let target_w = (edited.rect.width() + dw).max(36.0);
                                        let target_h = (target_w / aspect).max(28.0);
                                        let mid_y = 0.5 * (edited.rect.min_y + edited.rect.max_y);
                                        if lx_m > 0.0 {
                                            edited.rect.min_x = edited.rect.max_x - target_w;
                                        } else {
                                            edited.rect.max_x = edited.rect.min_x + target_w;
                                        }
                                        edited.rect.min_y = mid_y - target_h * 0.5;
                                        edited.rect.max_y = mid_y + target_h * 0.5;
                                    } else {
                                        let dh = if by_m > 0.0 { d.y } else { -d.y };
                                        let target_h = (edited.rect.height() + dh).max(28.0);
                                        let target_w = (target_h * aspect).max(36.0);
                                        let mid_x = 0.5 * (edited.rect.min_x + edited.rect.max_x);
                                        if ty_m > 0.0 {
                                            edited.rect.min_y = edited.rect.max_y - target_h;
                                        } else {
                                            edited.rect.max_y = edited.rect.min_y + target_h;
                                        }
                                        edited.rect.min_x = mid_x - target_w * 0.5;
                                        edited.rect.max_x = mid_x + target_w * 0.5;
                                    }
                                } else {
                                    let new_min_x = (edited.rect.min_x + d.x * lx_m)
                                        .min(edited.rect.max_x - 36.0);
                                    let new_max_x = (edited.rect.max_x + d.x * rx_m)
                                        .max(new_min_x + 36.0);
                                    let new_min_y = (edited.rect.min_y + d.y * ty_m)
                                        .min(edited.rect.max_y - 28.0);
                                    let new_max_y = (edited.rect.max_y + d.y * by_m)
                                        .max(new_min_y + 28.0);
                                    edited.rect.min_x = new_min_x;
                                    edited.rect.max_x = new_max_x;
                                    edited.rect.min_y = new_min_y;
                                    edited.rect.max_y = new_max_y;
                                }
                            }
                        });
                }
            }

            if &edited != img {
                pending_image_updates.push((page_idx, img.clone(), edited));
            }
        }

        // Compute page clip rect so page elements stay clipped to the page and below toolbars.
        let (psx0, psy0) = controller
            .viewport
            .world_to_screen(page_world.min_x, page_world.min_y);
        let (psx1, psy1) = controller
            .viewport
            .world_to_screen(page_world.max_x, page_world.max_y);
        let page_clip_dp = if controller.document.infinite_canvas {
            pane_clip_dp
        } else {
            pane_clip_dp.intersect(egui::Rect::from_min_max(
                egui::pos2(psx0 / density, psy0 / density) + pane_offset_dp,
                egui::pos2(psx1 / density, psy1 / density) + pane_offset_dp,
            ))
        };
        if controller.selected_sticky.is_none() {
            ui_state.last_auto_focused_sticky_id = None;
        }
        if controller.selected_text_box.is_none() {
            ui_state.last_auto_focused_text_id = None;
        }

        // 2. Sticky Notes (may be placed outside the page and drawn on directly).
        // Unselected sticky notes draw static zoom-locked text on the background layer
        // (background card is rendered in wgpu beneath all ink strokes) so stylus touches
        // pass straight through to ink and text never shifts while zooming.
        for (idx, sticky) in page.sticky_notes.iter().enumerate() {
            let wx = page_world.min_x + sticky.rect.min_x;
            let wy = page_world.min_y + sticky.rect.min_y;
            let (sx, sy) = controller.viewport.world_to_screen(wx, wy);
            let scale = controller.viewport.scale_px_per_pt();
            let z = scale / density;
            let pos_dp = egui::pos2(sx / density, sy / density) + pane_offset_dp;
            let size_dp = egui::vec2(
                (sticky.rect.width() * z).max(1.0),
                (sticky.rect.height() * z).max(1.0),
            );
            let sticky_rect_dp = egui::Rect::from_min_size(pos_dp, size_dp);
            if !pane_clip_dp.intersects(sticky_rect_dp) {
                continue;
            }
            let is_sel = controller.selected_sticky == Some((page_idx, sticky.id));
            let pad_dp = 8.0 * z;
            let top_pad_dp = 22.0 * z;
            let font_size = (12.0 * z).max(1.0);
            let text_col = egui::Color32::from_rgb(35, 38, 44);

            if !is_sel {
                let bg_painter = ctx
                    .layer_painter(egui::LayerId::background())
                    .with_clip_rect(pane_clip_dp.intersect(sticky_rect_dp));
                if !sticky.text.is_empty() {
                    let text_pos = egui::pos2(pos_dp.x + pad_dp, pos_dp.y + top_pad_dp);
                    let wrap_w = (size_dp.x - pad_dp * 2.0).max(1.0);
                    let galley = bg_painter.layout(
                        sticky.text.clone(),
                        egui::FontId::proportional(font_size),
                        text_col,
                        wrap_w,
                    );
                    bg_painter.galley(text_pos, galley, text_col);
                }
                continue;
            }

            let mut edited = sticky.clone();
            egui::Area::new(egui::Id::unique(("sticky", pane_tag, sticky.id.0)))
                .fixed_pos(pos_dp)
                .constrain(false)
                .order(egui::Order::Background)
                .show(ctx, |ui| {
                    ui.set_clip_rect(pane_clip_dp);
                    let (area_rect, _) = ui.allocate_exact_size(size_dp, egui::Sense::hover());
                    let p = ui.painter();
                    // Background card is already rendered in wgpu beneath all ink strokes, so
                    // draw only the selection outline here so drawn lines stay visible while dragging.
                    p.rect_stroke(
                        area_rect,
                        egui::CornerRadius::same((6.0 * z).clamp(0.0, 24.0) as u8),
                        egui::Stroke::new(2.0, egui::Color32::from_rgb(35, 120, 245)),
                        egui::StrokeKind::Inside,
                    );

                    // Top controls inside the selected sticky note — entire top strip is draggable
                    let bar_rect = egui::Rect::from_min_size(
                        area_rect.min,
                        egui::vec2(size_dp.x.max(1.0), top_pad_dp.max(22.0)),
                    );
                    let drag_bar_resp = ui.interact(
                        bar_rect,
                        egui::Id::unique(("sticky_drag_bar", pane_tag, sticky.id.0)),
                        egui::Sense::drag(),
                    );
                    if drag_bar_resp.dragged() {
                        let d = drag_bar_resp.drag_delta() * density / scale;
                        edited.rect.min_x += d.x;
                        edited.rect.max_x += d.x;
                        edited.rect.min_y += d.y;
                        edited.rect.max_y += d.y;
                    }
                    let btn_rect = egui::Rect::from_min_size(
                        area_rect.min + egui::vec2(pad_dp, 2.0 * z),
                        egui::vec2((size_dp.x - pad_dp * 2.0).max(1.0), top_pad_dp.max(20.0)),
                    );
                    let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(btn_rect));
                    bar_ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Move")
                                .strong()
                                .size(11.0)
                                .color(egui::Color32::DARK_GRAY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                pending_delete_sticky = Some((page_idx, idx));
                            }
                            if ui.small_button(edited.ruling.label()).clicked() {
                                edited.ruling = match edited.ruling {
                                    StickyRuling::Blank => StickyRuling::Lined,
                                    StickyRuling::Lined => StickyRuling::Grid,
                                    StickyRuling::Grid => StickyRuling::Blank,
                                };
                            }
                        });
                    });

                    // Editable text placed at the exact same zoom-locked origin as unselected text
                    let text_rect = egui::Rect::from_min_max(
                        egui::pos2(area_rect.min.x + pad_dp, area_rect.min.y + top_pad_dp),
                        egui::pos2(
                            (area_rect.max.x - pad_dp).max(area_rect.min.x + pad_dp + 1.0),
                            (area_rect.max.y - pad_dp).max(area_rect.min.y + top_pad_dp + 1.0),
                        ),
                    );
                    let mut text_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
                    text_ui.add(
                        egui::TextEdit::multiline(&mut edited.text)
                            .font(egui::FontId::proportional(font_size))
                            .frame(egui::Frame::NONE)
                            .text_color(text_col)
                            .desired_width(text_rect.width()),
                    );
                });

            if &edited != sticky {
                pending_sticky_updates.push((page_idx, sticky.clone(), edited));
            }
        }

        // 3. Rich Text Boxes
        for (idx, tb) in page.text_boxes.iter().enumerate() {
            let wx = page_world.min_x + tb.rect.min_x;
            let wy = page_world.min_y + tb.rect.min_y;
            let (sx, sy) = controller.viewport.world_to_screen(wx, wy);
            let scale = controller.viewport.scale_px_per_pt();
            let pos_dp = egui::pos2(sx / density, sy / density) + pane_offset_dp;
            let size_dp = egui::vec2(
                (tb.rect.width() * scale / density).max(1.0),
                (tb.rect.height() * scale / density).max(1.0),
            );
            if !page_clip_dp.intersects(egui::Rect::from_min_size(pos_dp, size_dp)) {
                continue;
            }
            let mut edited = tb.clone();
            let is_sel = controller.selected_text_box == Some((page_idx, tb.id));

            egui::Area::new(egui::Id::unique(("tb", pane_tag, tb.id.0)))
                .fixed_pos(pos_dp)
                .constrain(false)
                .order(egui::Order::Background)
                .show(ctx, |ui| {
                    ui.set_clip_rect(page_clip_dp);
                    egui::Frame::NONE
                        .fill(if is_sel {
                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 195)
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(if is_sel {
                            egui::Stroke::new(1.5, egui::Color32::from_rgb(40, 118, 244))
                        } else {
                            egui::Stroke::NONE
                        })
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::same(4))
                        .show(ui, |ui| {
                            ui.set_max_size(size_dp);
                            if is_sel {
                                let (bar_rect, drag_bar_resp) = ui.allocate_exact_size(
                                    egui::vec2((size_dp.x - 8.0).max(1.0), 22.0),
                                    egui::Sense::drag(),
                                );
                                if drag_bar_resp.dragged() {
                                    let d = drag_bar_resp.drag_delta() * density / scale;
                                    edited.rect.min_x += d.x;
                                    edited.rect.max_x += d.x;
                                    edited.rect.min_y += d.y;
                                    edited.rect.max_y += d.y;
                                }
                                let mut bar_ui =
                                    ui.new_child(egui::UiBuilder::new().max_rect(bar_rect));
                                bar_ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("Move")
                                            .size(11.0)
                                            .color(egui::Color32::from_gray(80)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("×").clicked() {
                                                pending_delete_text = Some((page_idx, idx));
                                            }
                                        },
                                    );
                                });
                            }

                            if edited.list_style == ListStyle::Checklist && !is_sel {
                                let lines: Vec<String> =
                                    edited.text.split('\n').map(|s| s.to_string()).collect();
                                edited.sync_checklist_len();
                                for (li, line) in lines.iter().enumerate() {
                                    let mut checked =
                                        *edited.checklist_states.get(li).unwrap_or(&false);
                                    if ui.checkbox(&mut checked, line).changed() {
                                        edited.toggle_checklist_line(li);
                                    }
                                }
                            } else {
                                let family = match edited.font_family {
                                    FontFamily::Sans | FontFamily::Serif => {
                                        egui::FontFamily::Proportional
                                    }
                                    FontFamily::Mono => egui::FontFamily::Monospace,
                                };
                                let font = egui::FontId::new(
                                    (edited.font_size_pt * scale / density).clamp(4.0, 128.0),
                                    family,
                                );
                                let resp = ui.add(
                                    egui::TextEdit::multiline(&mut edited.text)
                                        .font(font)
                                        .frame(egui::Frame::NONE)
                                        .text_color(to_color32(edited.color))
                                        .desired_width((size_dp.x - 8.0).max(1.0)),
                                );
                                if is_sel && ui_state.last_auto_focused_text_id != Some(tb.id.0) {
                                    resp.request_focus();
                                    ui_state.last_auto_focused_text_id = Some(tb.id.0);
                                }
                                if resp.clicked() || resp.gained_focus() {
                                    controller.selected_text_box = Some((page_idx, tb.id));
                                }
                                if edited.list_style == ListStyle::Checklist {
                                    edited.sync_checklist_len();
                                }
                            }
                        });
                });

            if &edited != tb {
                pending_text_updates.push((page_idx, tb.clone(), edited));
            }
        }
    }

    for (page_idx, before, after) in pending_text_updates {
        controller.undo_stack.execute(
            EditCommand::UpdateTextBox {
                page_idx,
                before,
                after,
            },
            &mut controller.document,
        );
    }
    for (page_idx, before, after) in pending_sticky_updates {
        let dx = after.rect.min_x - before.rect.min_x;
        let dy = after.rect.min_y - before.rect.min_y;
        let sid = after.id;
        controller.undo_stack.execute(
            EditCommand::UpdateStickyNote {
                page_idx,
                before,
                after,
            },
            &mut controller.document,
        );
        if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
            if let Some(page) = controller.document.pages.get_mut(page_idx) {
                for stroke in &mut page.strokes {
                    if stroke.sticky_id == Some(sid) {
                        for pt in &mut stroke.points {
                            pt.x += dx;
                            pt.y += dy;
                        }
                        stroke.recompute_bounds();
                    }
                }
            }
        }
        controller.dirty_strokes = true;
    }
    for (page_idx, before, after) in pending_image_updates {
        controller.undo_stack.execute(
            EditCommand::UpdateImage {
                page_idx,
                before,
                after,
            },
            &mut controller.document,
        );
    }
    if let Some((page_idx, idx)) = pending_delete_text {
        if let Some(page) = controller.document.pages.get(page_idx) {
            if let Some(item) = page.text_boxes.get(idx).cloned() {
                controller.undo_stack.execute(
                    EditCommand::DeleteElements {
                        page_idx,
                        strokes: vec![],
                        text_boxes: vec![(idx, item)],
                        images: vec![],
                        sticky_notes: vec![],
                    },
                    &mut controller.document,
                );
                controller.dirty_strokes = true;
            }
        }
    }
    if let Some((page_idx, idx)) = pending_delete_sticky {
        if let Some(page) = controller.document.pages.get(page_idx) {
            if let Some(item) = page.sticky_notes.get(idx).cloned() {
                let attached_strokes: Vec<(usize, core_model::Stroke)> = page
                    .strokes
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.sticky_id == Some(item.id))
                    .map(|(si, s)| (si, s.clone()))
                    .collect();
                controller.undo_stack.execute(
                    EditCommand::DeleteElements {
                        page_idx,
                        strokes: attached_strokes,
                        text_boxes: vec![],
                        images: vec![],
                        sticky_notes: vec![(idx, item)],
                    },
                    &mut controller.document,
                );
                controller.dirty_strokes = true;
            }
        }
    }
    if let Some((page_idx, idx)) = pending_delete_image {
        if let Some(page) = controller.document.pages.get(page_idx) {
            if let Some(item) = page.images.get(idx).cloned() {
                controller.undo_stack.execute(
                    EditCommand::DeleteElements {
                        page_idx,
                        strokes: vec![],
                        text_boxes: vec![],
                        images: vec![(idx, item)],
                        sticky_notes: vec![],
                    },
                    &mut controller.document,
                );
                controller.dirty_strokes = true;
            }
        }
    }

    if controller.document.obsidian_canvas {
        render_obsidian_canvas_overlay(ctx, controller, pane_rect_px, pane_tag, ui_state);
    }
}

/// Evaluates a cubic Bezier point at `t` in `0.0..=1.0`.
#[inline]
fn cubic_bezier_pt(
    p0: egui::Pos2,
    p1: egui::Pos2,
    p2: egui::Pos2,
    p3: egui::Pos2,
    t: f32,
) -> egui::Pos2 {
    let u = 1.0 - t;
    let tt = t * t;
    let uu = u * u;
    let uuu = uu * u;
    let ttt = tt * t;
    egui::pos2(
        uuu * p0.x + 3.0 * uu * t * p1.x + 3.0 * u * tt * p2.x + ttt * p3.x,
        uuu * p0.y + 3.0 * uu * t * p1.y + 3.0 * u * tt * p2.y + ttt * p3.y,
    )
}

fn draw_canvas_bezier_edge(
    painter: &egui::Painter,
    p0: egui::Pos2,
    n0: (f32, f32),
    p3: egui::Pos2,
    n3: (f32, f32),
    z: f32,
    color: egui::Color32,
    width: f32,
    arrow_end: bool,
) -> egui::Pos2 {
    let dist = p0.distance(p3);
    let ctrl_dist = (dist * 0.42).clamp(32.0 * z, 180.0 * z);
    let p1 = egui::pos2(p0.x + n0.0 * ctrl_dist, p0.y + n0.1 * ctrl_dist);
    let p2 = egui::pos2(p3.x + n3.0 * ctrl_dist, p3.y + n3.1 * ctrl_dist);
    let steps = 20usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        pts.push(cubic_bezier_pt(p0, p1, p2, p3, i as f32 / steps as f32));
    }
    painter.add(egui::Shape::line(pts, egui::Stroke::new(width, color)));
    if arrow_end {
        let dir = egui::vec2(-n3.0, -n3.1);
        let len = dir.length().max(1e-4);
        let ux = dir.x / len;
        let uy = dir.y / len;
        let px = -uy;
        let py = ux;
        let head_len = (10.0 * z).clamp(7.0, 18.0);
        let head_w = (5.5 * z).clamp(4.0, 10.0);
        let tip = p3;
        let left = egui::pos2(
            tip.x - ux * head_len + px * head_w,
            tip.y - uy * head_len + py * head_w,
        );
        let right = egui::pos2(
            tip.x - ux * head_len - px * head_w,
            tip.y - uy * head_len - py * head_w,
        );
        painter.add(egui::Shape::convex_polygon(
            vec![tip, left, right],
            color,
            egui::Stroke::NONE,
        ));
    }
    cubic_bezier_pt(p0, p1, p2, p3, 0.5)
}

fn render_obsidian_canvas_overlay(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    pane_rect_px: Rect,
    pane_tag: &str,
    ui_state: &mut UiState,
) {
    let density = controller.viewport.density.max(0.5);
    let scale = controller.viewport.scale_px_per_pt();
    let z = scale / density;
    let pane_offset_dp = egui::vec2(pane_rect_px.min_x / density, pane_rect_px.min_y / density);
    let pane_clip_dp = egui::Rect::from_min_size(
        egui::pos2(pane_offset_dp.x, pane_offset_dp.y),
        egui::vec2(pane_rect_px.width() / density, pane_rect_px.height() / density),
    );
    let world_to_dp = |wx: f32, wy: f32| -> egui::Pos2 {
        let (sx, sy) = controller.viewport.world_to_screen(wx, wy);
        egui::pos2(sx / density, sy / density) + pane_offset_dp
    };
    let dp_to_world = |p: egui::Pos2| -> (f32, f32) {
        let sx = (p.x - pane_offset_dp.x) * density;
        let sy = (p.y - pane_offset_dp.y) * density;
        controller.viewport.screen_to_world(sx, sy)
    };
    let dark = controller.document.effective_background(0) == PaperBackground::Dark
        || ui_state.dark_mode;
    let card_surface = if dark {
        egui::Color32::from_rgba_unmultiplied(34, 38, 46, 240)
    } else {
        egui::Color32::from_rgba_unmultiplied(252, 252, 254, 246)
    };
    let text_primary = if dark {
        egui::Color32::from_rgb(236, 240, 246)
    } else {
        egui::Color32::from_rgb(28, 32, 40)
    };
    let text_muted = if dark {
        egui::Color32::from_rgb(156, 166, 184)
    } else {
        egui::Color32::from_rgb(100, 110, 126)
    };

    // Pass A: Render connecting Bezier edges on the background painter
    let bg_painter = ctx
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(pane_clip_dp);
    let edges_snapshot = controller.document.canvas_board.edges.clone();
    let nodes_snapshot = controller.document.canvas_board.nodes.clone();
    let mut edge_midpoints = Vec::with_capacity(edges_snapshot.len());
    for edge in &edges_snapshot {
        let (Some(from_n), Some(to_n)) = (
            nodes_snapshot.iter().find(|n| n.id == edge.from_node),
            nodes_snapshot.iter().find(|n| n.id == edge.to_node),
        ) else {
            continue;
        };
        let (x0, y0) = edge.from_side.anchor_point(from_n.rect);
        let (x1, y1) = edge.to_side.anchor_point(to_n.rect);
        let p0 = world_to_dp(x0, y0);
        let p3 = world_to_dp(x1, y1);
        let is_sel = controller.selected_canvas_edge == Some(edge.id);
        let col = if is_sel {
            egui::Color32::from_rgb(52, 148, 252)
        } else {
            to_color32(edge.color.accent_color())
        };
        let width = if is_sel {
            (3.2 * z).clamp(2.0, 6.0)
        } else {
            (2.0 * z).clamp(1.2, 4.0)
        };
        let mid = draw_canvas_bezier_edge(
            &bg_painter,
            p0,
            edge.from_side.outward_normal(),
            p3,
            edge.to_side.outward_normal(),
            z,
            col,
            width,
            edge.arrow_end,
        );
        edge_midpoints.push((edge.clone(), mid, is_sel));
    }

    // Interactive midpoint badges for selecting/labeling edges
    for (edge, mid, is_sel) in edge_midpoints {
        if !pane_clip_dp.contains(mid) {
            continue;
        }
        let lbl_text = if edge.label.is_empty() {
            if is_sel { "Edge".to_string() } else { "·".to_string() }
        } else {
            edge.label.clone()
        };
        egui::Area::new(egui::Id::unique(("cedge", pane_tag, edge.id.0)))
            .fixed_pos(mid - egui::vec2(14.0, 10.0))
            .constrain(false)
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                ui.set_clip_rect(pane_clip_dp);
                let btn = egui::Button::new(
                    egui::RichText::new(lbl_text)
                        .size(10.5)
                        .color(if is_sel {
                            egui::Color32::WHITE
                        } else {
                            text_primary
                        }),
                )
                .fill(if is_sel {
                    egui::Color32::from_rgb(38, 128, 248)
                } else if dark {
                    egui::Color32::from_rgba_unmultiplied(36, 42, 52, 210)
                } else {
                    egui::Color32::from_rgba_unmultiplied(245, 247, 250, 220)
                })
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(egui::vec2(18.0, 16.0));
                if ui.add(btn).clicked() {
                    controller.selected_canvas_edge = Some(edge.id);
                    controller.selected_canvas_node = None;
                }
            });
    }

    // Live preview curve while dragging from a connection port
    let pointer_pos = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    let any_down = ctx.input(|i| i.pointer.any_down());
    if let Some((src_id, src_side)) = ui_state.canvas_connecting_from {
        if let Some(src_node) = nodes_snapshot.iter().find(|n| n.id == src_id) {
            let (sx0, sy0) = src_side.anchor_point(src_node.rect);
            let p0 = world_to_dp(sx0, sy0);
            if let Some(cur) = pointer_pos {
                let p3_w = dp_to_world(cur);
                let n3 = (
                    (sx0 - p3_w.0).signum() * 0.5,
                    (sy0 - p3_w.1).signum() * 0.5,
                );
                draw_canvas_bezier_edge(
                    &bg_painter,
                    p0,
                    src_side.outward_normal(),
                    cur,
                    n3,
                    z,
                    egui::Color32::from_rgb(56, 162, 255),
                    2.5,
                    true,
                );
            }
        }
        if !any_down {
            if let Some(release_pos) = pointer_pos {
                let (wx, wy) = dp_to_world(release_pos);
                let target_opt = nodes_snapshot.iter().rev().find(|n| {
                    if n.id == src_id || n.is_group() {
                        return false;
                    }
                    let tl = world_to_dp(n.rect.min_x, n.rect.min_y);
                    let br = world_to_dp(n.rect.max_x, n.rect.max_y);
                    egui::Rect::from_min_max(tl, br)
                        .expand(18.0)
                        .contains(release_pos)
                });
                if let Some(target) = target_opt {
                    let to_side = CanvasBoard::nearest_side(target.rect, wx, wy);
                    let before = controller.document.canvas_board.clone();
                    let mut after = before.clone();
                    let eid = controller.id_gen.next_canvas_edge_id();
                    after.edges.push(CanvasEdge {
                        id: eid,
                        from_node: src_id,
                        from_side: src_side,
                        to_node: target.id,
                        to_side,
                        label: String::new(),
                        color: CanvasColor::Cyan,
                        arrow_end: true,
                    });
                    controller
                        .undo_stack
                        .execute(EditCommand::UpdateCanvas { before, after }, &mut controller.document);
                    controller.selected_canvas_edge = Some(eid);
                    controller.selected_canvas_node = None;
                    controller.dirty_strokes = true;
                }
            }
            ui_state.canvas_connecting_from = None;
        }
    }

    // Track mutations to commit once per interaction
    let mut commit_board: Option<(CanvasBoard, CanvasBoard)> = None;
    let mut open_linked_note: Option<(NoteId, NoteId)> = None;
    let mut delete_node_id: Option<CanvasNodeId> = None;

    // Pass B (Groups first) then Pass C (Cards & NoteLinks)
    let ordered_indices: Vec<usize> = nodes_snapshot
        .iter()
        .enumerate()
        .filter(|(_, n)| n.is_group())
        .map(|(i, _)| i)
        .chain(
            nodes_snapshot
                .iter()
                .enumerate()
                .filter(|(_, n)| !n.is_group())
                .map(|(i, _)| i),
        )
        .collect();

    for n_idx in ordered_indices {
        let node = nodes_snapshot[n_idx].clone();
        let tl = world_to_dp(node.rect.min_x, node.rect.min_y);
        let size_dp = egui::vec2(
            (node.rect.width() * z).max(16.0),
            (node.rect.height() * z).max(16.0),
        );
        let node_rect_dp = egui::Rect::from_min_size(tl, size_dp);
        if !pane_clip_dp.intersects(node_rect_dp.expand(24.0)) {
            continue;
        }
        let is_sel = controller.selected_canvas_node == Some(node.id);
        let accent = to_color32(node.color.accent_color());
        let corner = egui::CornerRadius::same((8.0 * z).clamp(2.0, 14.0) as u8);

        if node.is_group() {
            let group_label = match &node.kind {
                CanvasNodeKind::Group { label } => label.clone(),
                _ => String::new(),
            };
            let fill = egui::Color32::from_rgba_unmultiplied(
                accent.r(),
                accent.g(),
                accent.b(),
                if is_sel { 44 } else { 26 },
            );
            egui::Area::new(egui::Id::unique(("cgroup", pane_tag, node.id.0)))
                .fixed_pos(tl)
                .constrain(false)
                .order(egui::Order::Background)
                .show(ctx, |ui| {
                    ui.set_clip_rect(pane_clip_dp);
                    let (area_rect, _) = ui.allocate_exact_size(size_dp, egui::Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(area_rect, corner, fill);
                    p.rect_stroke(
                        area_rect,
                        corner,
                        egui::Stroke::new(if is_sel { 2.4 } else { 1.4 }, accent),
                        egui::StrokeKind::Inside,
                    );
                    let header_h = (26.0 * z).max(4.0);
                    let bar_rect = egui::Rect::from_min_size(
                        area_rect.min,
                        egui::vec2(area_rect.width(), header_h),
                    );
                    let drag_resp = ui.interact(
                        bar_rect,
                        egui::Id::unique(("cgroup_drag", pane_tag, node.id.0)),
                        egui::Sense::drag(),
                    );
                    if drag_resp.is_pointer_button_down_on() {
                        controller.selected_canvas_node = Some(node.id);
                        controller.selected_canvas_edge = None;
                    }
                    if drag_resp.drag_started() {
                        controller.selected_canvas_node = Some(node.id);
                        controller.selected_canvas_edge = None;
                        ui_state.canvas_drag_snapshot =
                            Some(controller.document.canvas_board.clone());
                    }
                    if drag_resp.dragged() {
                        let d = drag_resp.drag_delta() * density / scale;
                        controller
                            .document
                            .canvas_board
                            .translate_node(node.id, d.x, d.y);
                        controller.dirty_strokes = true;
                    }
                    if drag_resp.drag_stopped() {
                        if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                            commit_board =
                                Some((before, controller.document.canvas_board.clone()));
                        }
                    }

                    p.rect_filled(
                        bar_rect.shrink2(egui::vec2(1.0, 1.0)),
                        egui::CornerRadius {
                            nw: corner.nw,
                            ne: corner.ne,
                            sw: 0,
                            se: 0,
                        },
                        egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38),
                    );

                    let mut lbl_ui = ui.new_child(egui::UiBuilder::new().max_rect(
                        bar_rect.shrink2(egui::vec2(8.0 * z, 2.0 * z)),
                    ));
                    lbl_ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if is_sel { "Move" } else { group_label.as_str() })
                                .strong()
                                .size((12.0 * z).max(1.0))
                                .color(accent),
                        );
                        if is_sel {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").clicked() {
                                    delete_node_id = Some(node.id);
                                }
                            });
                        }
                    });

                    if is_sel {
                        let title_h = (22.0 * z).max(4.0);
                        let title_rect = egui::Rect::from_min_size(
                            egui::pos2(area_rect.min.x + 8.0 * z, area_rect.min.y + header_h + 4.0),
                            egui::vec2((area_rect.width() - 16.0 * z).max(40.0), title_h),
                        );
                        let mut edit_lbl = group_label.clone();
                        let mut t_ui = ui.new_child(egui::UiBuilder::new().max_rect(title_rect));
                        let resp = t_ui.add(
                            egui::TextEdit::singleline(&mut edit_lbl)
                                .frame(egui::Frame::NONE)
                                .text_color(accent)
                                .hint_text("Group label")
                                .desired_width(title_rect.width()),
                        );
                        if resp.changed() {
                            if let Some(slot) =
                                controller.document.canvas_board.node_mut(node.id)
                            {
                                if let CanvasNodeKind::Group { label } = &mut slot.kind {
                                    *label = edit_lbl;
                                }
                            }
                        }
                    }

                    if is_sel {
                        let rh = 20.0;
                        let r_rect = egui::Rect::from_min_size(
                            area_rect.max - egui::vec2(rh, rh),
                            egui::vec2(rh, rh),
                        );
                        let r_resp = ui.interact(
                            r_rect,
                            egui::Id::unique(("cgroup_res", pane_tag, node.id.0)),
                            egui::Sense::drag(),
                        );
                        ui.painter().circle_filled(r_rect.center(), 5.5, accent);
                        if r_resp.drag_started() {
                            ui_state.canvas_drag_snapshot =
                                Some(controller.document.canvas_board.clone());
                        }
                        if r_resp.dragged() {
                            let d = r_resp.drag_delta() * density / scale;
                            if let Some(slot) =
                                controller.document.canvas_board.node_mut(node.id)
                            {
                                let nw = (slot.rect.width() + d.x).max(160.0);
                                let nh = (slot.rect.height() + d.y).max(120.0);
                                slot.rect.max_x = slot.rect.min_x + nw;
                                slot.rect.max_y = slot.rect.min_y + nh;
                            }
                        }
                        if r_resp.drag_stopped() {
                            if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                                commit_board =
                                    Some((before, controller.document.canvas_board.clone()));
                            }
                        }
                    }
                });
            continue;
        }

        // Card or NoteLink node
        egui::Area::new(egui::Id::unique(("cnode", pane_tag, node.id.0)))
            .fixed_pos(tl)
            .constrain(false)
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                ui.set_clip_rect(pane_clip_dp);
                let (area_rect, _) = ui.allocate_exact_size(size_dp, egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(area_rect, corner, card_surface);
                p.rect_stroke(
                    area_rect,
                    corner,
                    egui::Stroke::new(
                        if is_sel { 2.4 } else { 1.2 },
                        if is_sel {
                            egui::Color32::from_rgb(56, 148, 255)
                        } else {
                            accent
                        },
                    ),
                    egui::StrokeKind::Inside,
                );

                let pad = (8.0 * z).max(1.0);
                let header_h = (26.0 * z).max(4.0);
                let bar_rect = egui::Rect::from_min_size(
                    area_rect.min,
                    egui::vec2(area_rect.width(), header_h),
                );
                let drag_resp = ui.interact(
                    bar_rect,
                    egui::Id::unique(("cnode_drag", pane_tag, node.id.0)),
                    egui::Sense::drag(),
                );
                if drag_resp.is_pointer_button_down_on() {
                    controller.selected_canvas_node = Some(node.id);
                    controller.selected_canvas_edge = None;
                }
                if drag_resp.drag_started() {
                    controller.selected_canvas_node = Some(node.id);
                    controller.selected_canvas_edge = None;
                    ui_state.canvas_drag_snapshot =
                        Some(controller.document.canvas_board.clone());
                }
                if drag_resp.dragged() {
                    let d = drag_resp.drag_delta() * density / scale;
                    controller
                        .document
                        .canvas_board
                        .translate_node(node.id, d.x, d.y);
                    controller.dirty_strokes = true;
                }
                if drag_resp.drag_stopped() {
                    if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                        commit_board = Some((before, controller.document.canvas_board.clone()));
                    }
                }

                // Subtle header tint bar
                p.rect_filled(
                    bar_rect.shrink2(egui::vec2(1.0, 1.0)),
                    egui::CornerRadius {
                        nw: corner.nw,
                        ne: corner.ne,
                        sw: 0,
                        se: 0,
                    },
                    egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36),
                );

                let content_rect = egui::Rect::from_min_max(
                    egui::pos2(area_rect.min.x + pad, area_rect.min.y + header_h + pad * 0.5),
                    egui::pos2(
                        (area_rect.max.x - pad).max(area_rect.min.x + pad + 1.0),
                        (area_rect.max.y - pad).max(area_rect.min.y + header_h + pad),
                    ),
                );

                match &node.kind {
                    CanvasNodeKind::Card { title, body } => {
                        if is_sel {
                            let mut hdr_ui = ui.new_child(egui::UiBuilder::new().max_rect(
                                bar_rect.shrink2(egui::vec2(pad, (2.0 * z).max(0.5))),
                            ));
                            hdr_ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Move")
                                        .strong()
                                        .size((11.5 * z).max(1.0))
                                        .color(text_primary),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("×").clicked() {
                                        delete_node_id = Some(node.id);
                                    }
                                });
                            });
                        }

                        let body_drag_id = egui::Id::unique(("cnode_body_drag", pane_tag, node.id.0));
                        let dragging_body = ctx.is_being_dragged(body_drag_id);
                        let show_editors = is_sel && !dragging_body;

                        let title_h = (22.0 * z).max(4.0);
                        let title_rect = egui::Rect::from_min_size(
                            content_rect.min,
                            egui::vec2(content_rect.width(), title_h),
                        );
                        let div_y = title_rect.max.y + (3.0 * z).max(0.5);
                        let body_rect = egui::Rect::from_min_max(
                            egui::pos2(content_rect.min.x, (div_y + (3.0 * z).max(0.5)).min(content_rect.max.y)),
                            content_rect.max,
                        );
                        ui.painter().line_segment(
                            [
                                egui::pos2(content_rect.min.x, div_y),
                                egui::pos2(content_rect.max.x, div_y),
                            ],
                            egui::Stroke::new(
                                1.0,
                                egui::Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    55,
                                ),
                            ),
                        );

                        if show_editors {
                            let mut t_edit = title.clone();
                            let mut t_ui = ui.new_child(egui::UiBuilder::new().max_rect(title_rect));
                            let t_resp = t_ui.add(
                                egui::TextEdit::singleline(&mut t_edit)
                                    .font(egui::FontId::proportional((13.0 * z).max(1.0)))
                                    .frame(egui::Frame::NONE)
                                    .text_color(text_primary)
                                    .hint_text("Card title")
                                    .desired_width(title_rect.width()),
                            );
                            if t_resp.changed() {
                                if let Some(slot) =
                                    controller.document.canvas_board.node_mut(node.id)
                                {
                                    if let CanvasNodeKind::Card { title, .. } = &mut slot.kind {
                                        *title = t_edit;
                                    }
                                }
                            }
                            let mut b_edit = body.clone();
                            let mut b_ui = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
                            let b_resp = b_ui.add(
                                egui::TextEdit::multiline(&mut b_edit)
                                    .font(egui::FontId::proportional((12.0 * z).max(1.0)))
                                    .frame(egui::Frame::NONE)
                                    .text_color(text_primary)
                                    .hint_text("Write notes...")
                                    .desired_width(body_rect.width()),
                            );
                            if b_resp.changed() {
                                if let Some(slot) =
                                    controller.document.canvas_board.node_mut(node.id)
                                {
                                    if let CanvasNodeKind::Card { body, .. } = &mut slot.kind {
                                        *body = b_edit;
                                    }
                                }
                            }
                        } else {
                            let b_drag = ui.interact(
                                content_rect,
                                body_drag_id,
                                egui::Sense::click_and_drag(),
                            );
                            if b_drag.clicked() {
                                controller.selected_canvas_node = Some(node.id);
                                controller.selected_canvas_edge = None;
                            }
                            if b_drag.drag_started() {
                                controller.selected_canvas_node = Some(node.id);
                                controller.selected_canvas_edge = None;
                                ui_state.canvas_drag_snapshot =
                                    Some(controller.document.canvas_board.clone());
                            }
                            if b_drag.dragged() {
                                let d = b_drag.drag_delta() * density / scale;
                                controller
                                    .document
                                    .canvas_board
                                    .translate_node(node.id, d.x, d.y);
                                controller.dirty_strokes = true;
                            }
                            if b_drag.drag_stopped() {
                                if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                                    commit_board =
                                        Some((before, controller.document.canvas_board.clone()));
                                }
                            }

                            let title_str = if title.is_empty() { "Card" } else { title.as_str() };
                            let t_galley = ui.painter().layout(
                                title_str.to_string(),
                                egui::FontId::proportional((13.0 * z).max(1.0)),
                                text_primary,
                                title_rect.width(),
                            );
                            ui.painter()
                                .with_clip_rect(pane_clip_dp.intersect(title_rect))
                                .galley(title_rect.min, t_galley, text_primary);
                            if !body.is_empty() {
                                let galley = ui.painter().layout(
                                    body.clone(),
                                    egui::FontId::proportional((12.0 * z).max(1.0)),
                                    text_primary,
                                    body_rect.width(),
                                );
                                ui.painter()
                                    .with_clip_rect(pane_clip_dp.intersect(body_rect))
                                    .galley(body_rect.min, galley, text_primary);
                            }
                        }
                    }
                    CanvasNodeKind::NoteLink {
                        note_id,
                        title_cache,
                    } => {
                        let meta_opt = ui_state
                            .cached_all_notes
                            .iter()
                            .find(|n| n.note_id == *note_id);
                        let display_title = meta_opt
                            .map(|m| m.title.as_str())
                            .unwrap_or(title_cache.as_str());
                        let hdr_clip = pane_clip_dp.intersect(bar_rect);
                        let title_galley = ui.painter().layout_no_wrap(
                            format!("[Note] {display_title}"),
                            egui::FontId::proportional((12.0 * z).max(1.0)),
                            text_primary,
                        );
                        let title_pos = egui::pos2(
                            bar_rect.min.x + pad,
                            bar_rect.center().y - title_galley.size().y * 0.5,
                        );
                        ui.painter()
                            .with_clip_rect(hdr_clip)
                            .galley(title_pos, title_galley, text_primary);
                        if is_sel {
                            let mut hdr_ui = ui.new_child(egui::UiBuilder::new().max_rect(
                                bar_rect.shrink2(egui::vec2(pad, (2.0 * z).max(0.5))),
                            ));
                            hdr_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").clicked() {
                                    delete_node_id = Some(node.id);
                                }
                            });
                        }

                        let mut b_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
                        let footer_h = (22.0 * z).max(1.0);
                        let thumb_h = (content_rect.height() - footer_h).max(1.0);
                        let thumb_corner = (4.0 * z).max(0.0);
                        let (thumb_rect, thumb_resp) = b_ui.allocate_exact_size(
                            egui::vec2(content_rect.width(), thumb_h),
                            egui::Sense::click_and_drag(),
                        );
                        let tp = b_ui.painter_at(thumb_rect);
                        if let Some(thumb) = ui_state.cached_thumbs.get(note_id) {
                            let [r, g, b, _] = thumb.background_rgba;
                            tp.rect_filled(thumb_rect, thumb_corner, egui::Color32::from_rgb(r, g, b));
                            if let Some(pkey) = &thumb.pdf_bg_key {
                                if let Some(tex) = ui_state.pdf_preview_textures.get(pkey) {
                                    tp.image(
                                        tex.id(),
                                        thumb_rect,
                                        egui::Rect::from_min_max(
                                            egui::pos2(0.0, 0.0),
                                            egui::pos2(1.0, 1.0),
                                        ),
                                        egui::Color32::WHITE,
                                    );
                                } else if !ui_state.pending_pdf_preview_requests.contains(pkey) {
                                    ui_state.pending_pdf_preview_requests.push(pkey.clone());
                                }
                            }
                            let sx = thumb_rect.width() / thumb.page_width_pt.max(1.0);
                            let sy = thumb_rect.height() / thumb.page_height_pt.max(1.0);
                            for (col, pts) in &thumb.stroke_polylines {
                                if pts.len() < 2 {
                                    continue;
                                }
                                let mapped: Vec<egui::Pos2> = pts
                                    .iter()
                                    .map(|pt| {
                                        egui::pos2(
                                            thumb_rect.min.x + pt.0 * sx,
                                            thumb_rect.min.y + pt.1 * sy,
                                        )
                                    })
                                    .collect();
                                tp.add(egui::Shape::line(
                                    mapped,
                                    egui::Stroke::new(
                                        (1.1 * z).max(0.5),
                                        egui::Color32::from_rgb(col[0], col[1], col[2]),
                                    ),
                                ));
                            }
                        } else {
                            tp.rect_filled(
                                thumb_rect,
                                thumb_corner,
                                if dark {
                                    egui::Color32::from_rgb(48, 54, 64)
                                } else {
                                    egui::Color32::from_gray(236)
                                },
                            );
                        }
                        tp.rect_stroke(
                            thumb_rect,
                            thumb_corner,
                            egui::Stroke::new((1.0 * z).max(0.5), egui::Color32::from_gray(140)),
                            egui::StrokeKind::Inside,
                        );
                        if thumb_resp.clicked() {
                            controller.selected_canvas_node = Some(node.id);
                            controller.selected_canvas_edge = None;
                        }
                        if thumb_resp.drag_started() {
                            controller.selected_canvas_node = Some(node.id);
                            controller.selected_canvas_edge = None;
                            ui_state.canvas_drag_snapshot =
                                Some(controller.document.canvas_board.clone());
                        }
                        if thumb_resp.dragged() {
                            let d = thumb_resp.drag_delta() * density / scale;
                            controller
                                .document
                                .canvas_board
                                .translate_node(node.id, d.x, d.y);
                            controller.dirty_strokes = true;
                        }
                        if thumb_resp.drag_stopped() {
                            if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                                commit_board =
                                    Some((before, controller.document.canvas_board.clone()));
                            }
                        }

                        let footer_rect = egui::Rect::from_min_max(
                            egui::pos2(content_rect.min.x, (thumb_rect.max.y + (2.0 * z).max(0.5)).min(content_rect.max.y)),
                            content_rect.max,
                        );
                        let footer_clip = pane_clip_dp.intersect(footer_rect);
                        let fp = ui.painter().with_clip_rect(footer_clip);
                        if let Some(m) = meta_opt {
                            let date_galley = fp.layout_no_wrap(
                                format!("{} | {} pg", format_date_from_ms(m.modified_at_ms), m.page_count),
                                egui::FontId::proportional((10.0 * z).max(1.0)),
                                text_muted,
                            );
                            let date_pos = egui::pos2(
                                footer_rect.min.x,
                                footer_rect.center().y - date_galley.size().y * 0.5,
                            );
                            fp.galley(date_pos, date_galley, text_muted);
                        }
                        let open_galley = fp.layout_no_wrap(
                            "Open".to_string(),
                            egui::FontId::proportional((10.5 * z).max(1.0)),
                            accent,
                        );
                        let open_size = open_galley.size();
                        let open_pos = egui::pos2(
                            footer_rect.max.x - open_size.x,
                            footer_rect.center().y - open_size.y * 0.5,
                        );
                        fp.galley(open_pos, open_galley, accent);
                        let open_rect = egui::Rect::from_min_size(open_pos, open_size).expand(4.0 * z);
                        if ui
                            .interact(
                                open_rect,
                                egui::Id::unique(("cnode_open", pane_tag, node.id.0)),
                                egui::Sense::click(),
                            )
                            .clicked()
                        {
                            open_linked_note = Some((*note_id, controller.document.id));
                        }
                    }
                    CanvasNodeKind::Group { .. } => {}
                }

                // Bottom-right resize handle when selected
                if is_sel {
                    let rh = 18.0;
                    let r_rect = egui::Rect::from_min_size(
                        area_rect.max - egui::vec2(rh, rh),
                        egui::vec2(rh, rh),
                    );
                    let r_resp = ui.interact(
                        r_rect,
                        egui::Id::unique(("cnode_res", pane_tag, node.id.0)),
                        egui::Sense::drag(),
                    );
                    ui.painter().circle_filled(
                        r_rect.center(),
                        5.0,
                        egui::Color32::from_rgb(56, 148, 255),
                    );
                    if r_resp.drag_started() {
                        ui_state.canvas_drag_snapshot =
                            Some(controller.document.canvas_board.clone());
                    }
                    if r_resp.dragged() {
                        let d = r_resp.drag_delta() * density / scale;
                        if let Some(slot) = controller.document.canvas_board.node_mut(node.id) {
                            let nw = (slot.rect.width() + d.x).max(140.0);
                            let nh = (slot.rect.height() + d.y).max(90.0);
                            slot.rect.max_x = slot.rect.min_x + nw;
                            slot.rect.max_y = slot.rect.min_y + nh;
                        }
                    }
                    if r_resp.drag_stopped() {
                        if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                            commit_board =
                                Some((before, controller.document.canvas_board.clone()));
                        }
                    }
                }
            });

        // 4 Connection port dots around the card when selected or actively connecting
        if is_sel || ui_state.canvas_connecting_from.is_some() {
            for side in CanvasSide::ALL {
                let (ax, ay) = side.anchor_point(node.rect);
                let port_pos = world_to_dp(ax, ay);
                let ps = 20.0;
                egui::Area::new(egui::Id::unique(("cport", pane_tag, node.id.0, side as u8)))
                    .fixed_pos(port_pos - egui::vec2(ps * 0.5, ps * 0.5))
                    .constrain(false)
                    .order(egui::Order::Middle)
                    .show(ctx, |ui| {
                        ui.set_clip_rect(pane_clip_dp);
                        let (pr, presp) =
                            ui.allocate_exact_size(egui::vec2(ps, ps), egui::Sense::drag());
                        ui.painter().circle_filled(
                            pr.center(),
                            6.0,
                            egui::Color32::from_rgb(56, 148, 255),
                        );
                        ui.painter().circle_stroke(
                            pr.center(),
                            6.0,
                            egui::Stroke::new(1.5, egui::Color32::WHITE),
                        );
                        if presp.drag_started() {
                            ui_state.canvas_connecting_from = Some((node.id, side));
                        }
                    });
            }
        }
    }

    if let Some(del_id) = delete_node_id {
        let before = controller.document.canvas_board.clone();
        let mut after = before.clone();
        after.remove_node(del_id);
        controller
            .undo_stack
            .execute(EditCommand::UpdateCanvas { before, after }, &mut controller.document);
        controller.selected_canvas_node = None;
        controller.dirty_strokes = true;
    }
    if let Some((before, after)) = commit_board {
        if before != after {
            controller
                .undo_stack
                .push_applied(EditCommand::UpdateCanvas { before, after });
            controller.dirty_strokes = true;
        }
    }
    if let Some(req) = open_linked_note {
        ui_state.pending_open_linked_note = Some(req);
    }

    // Selected Node / Edge floating inspector bar (top-anchored clear of Android taskbar)
    let inspector_frame = toolbar_frame(ui_state.dark_mode);
    if let Some(sel_edge_id) = controller.selected_canvas_edge {
        if let Some(edge_clone) = controller
            .document
            .canvas_board
            .edges
            .iter()
            .find(|e| e.id == sel_edge_id)
            .cloned()
        {
            egui::Area::new(egui::Id::unique("canvas_edge_inspector"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 86.0))
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    inspector_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Edge:");
                            let mut lbl = edge_clone.label.clone();
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut lbl)
                                    .hint_text("Label...")
                                    .desired_width(120.0),
                            );
                            if resp.changed() {
                                if let Some(slot) = controller
                                    .document
                                    .canvas_board
                                    .edges
                                    .iter_mut()
                                    .find(|e| e.id == sel_edge_id)
                                {
                                    slot.label = lbl;
                                }
                            }
                            if ui
                                .selectable_label(edge_clone.arrow_end, "Arrow")
                                .clicked()
                            {
                                let before = controller.document.canvas_board.clone();
                                let mut after = before.clone();
                                if let Some(slot) =
                                    after.edges.iter_mut().find(|e| e.id == sel_edge_id)
                                {
                                    slot.arrow_end = !slot.arrow_end;
                                }
                                controller.undo_stack.execute(
                                    EditCommand::UpdateCanvas { before, after },
                                    &mut controller.document,
                                );
                            }
                            for c in CanvasColor::ALL {
                                let col = to_color32(c.accent_color());
                                let (sr, sresp) = ui.allocate_exact_size(
                                    egui::vec2(18.0, 18.0),
                                    egui::Sense::click(),
                                );
                                ui.painter().circle_filled(sr.center(), 7.0, col);
                                if edge_clone.color == c {
                                    ui.painter().circle_stroke(
                                        sr.center(),
                                        8.5,
                                        egui::Stroke::new(1.5, egui::Color32::WHITE),
                                    );
                                }
                                if sresp.clicked() {
                                    let before = controller.document.canvas_board.clone();
                                    let mut after = before.clone();
                                    if let Some(slot) =
                                        after.edges.iter_mut().find(|e| e.id == sel_edge_id)
                                    {
                                        slot.color = c;
                                    }
                                    controller.undo_stack.execute(
                                        EditCommand::UpdateCanvas { before, after },
                                        &mut controller.document,
                                    );
                                }
                            }
                            if icon_pill_btn(
                                ui,
                                Icon::Trash,
                                Some("Delete"),
                                false,
                                false,
                                false,
                                dark,
                                "Delete Edge",
                            )
                            .clicked()
                            {
                                let before = controller.document.canvas_board.clone();
                                let mut after = before.clone();
                                after.remove_edge(sel_edge_id);
                                controller.undo_stack.execute(
                                    EditCommand::UpdateCanvas { before, after },
                                    &mut controller.document,
                                );
                                controller.selected_canvas_edge = None;
                            }
                        });
                    });
                });
        }
    } else if let Some(sel_node_id) = controller.selected_canvas_node {
        if let Some(node_clone) = controller.document.canvas_board.node(sel_node_id).cloned() {
            let tl = world_to_dp(node_clone.rect.min_x, node_clone.rect.min_y);
            let br = world_to_dp(node_clone.rect.max_x, node_clone.rect.max_y);
            let center_x = ((tl.x + br.x) * 0.5)
                .clamp(pane_clip_dp.min.x + 140.0, (pane_clip_dp.max.x - 140.0).max(pane_clip_dp.min.x + 140.0));
            let above_y = (tl.y - 14.0).max(pane_clip_dp.min.y + 128.0);
            egui::Area::new(egui::Id::unique("canvas_node_inspector"))
                .pivot(egui::Align2::CENTER_BOTTOM)
                .fixed_pos(egui::pos2(center_x, above_y))
                .constrain(true)
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    inspector_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for c in CanvasColor::ALL {
                                let col = to_color32(c.accent_color());
                                let (sr, sresp) = ui.allocate_exact_size(
                                    egui::vec2(18.0, 18.0),
                                    egui::Sense::click(),
                                );
                                ui.painter().circle_filled(sr.center(), 7.0, col);
                                if node_clone.color == c {
                                    ui.painter().circle_stroke(
                                        sr.center(),
                                        8.5,
                                        egui::Stroke::new(1.5, egui::Color32::WHITE),
                                    );
                                }
                                if sresp.clicked() {
                                    let before = controller.document.canvas_board.clone();
                                    let mut after = before.clone();
                                    if let Some(slot) = after.node_mut(sel_node_id) {
                                        slot.color = c;
                                    }
                                    controller.undo_stack.execute(
                                        EditCommand::UpdateCanvas { before, after },
                                        &mut controller.document,
                                    );
                                }
                            }
                            if let CanvasNodeKind::NoteLink { note_id, .. } = node_clone.kind {
                                ui.separator();
                                if icon_pill_btn(
                                    ui,
                                    Icon::ExternalLink,
                                    Some("Open Note"),
                                    false,
                                    false,
                                    false,
                                    dark,
                                    "Open Linked Note",
                                )
                                .clicked()
                                {
                                    ui_state.pending_open_linked_note =
                                        Some((note_id, controller.document.id));
                                }
                            }
                            ui.separator();
                            if icon_pill_btn(
                                ui,
                                Icon::Trash,
                                Some("Delete"),
                                false,
                                false,
                                false,
                                dark,
                                "Delete Node",
                            )
                            .clicked()
                            {
                                let before = controller.document.canvas_board.clone();
                                let mut after = before.clone();
                                after.remove_node(sel_node_id);
                                controller.undo_stack.execute(
                                    EditCommand::UpdateCanvas { before, after },
                                    &mut controller.document,
                                );
                                controller.selected_canvas_node = None;
                            }
                        });
                    });
                });
        }
    }

    // Pass E: + Link Note searchable modal picker
    if ui_state.show_link_note_picker {
        egui::Area::new(egui::Id::unique("link_note_picker_modal"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                inspector_frame.show(ui, |ui| {
                    ui.set_width(340.0);
                    ui.horizontal(|ui| {
                        ui.strong("Link Note to Canvas");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                ui_state.show_link_note_picker = false;
                            }
                        });
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.link_note_search)
                            .hint_text("Search notes...")
                            .desired_width(324.0),
                    );
                    ui.separator();
                    let q = ui_state.link_note_search.trim().to_lowercase();
                    let cur_id = controller.document.id;
                    let vw = controller.viewport.visible_world_rect();
                    let cx = (vw.min_x + vw.max_x) * 0.5;
                    let cy = (vw.min_y + vw.max_y) * 0.5;
                    egui::ScrollArea::vertical()
                        .id_salt("link_note_list")
                        .scroll_source(egui::scroll_area::ScrollSource::ALL)
                        .max_height(280.0)
                        .show(ui, |ui| {
                            let mut any = false;
                            for note in &ui_state.cached_all_notes {
                                if note.note_id == cur_id {
                                    continue;
                                }
                                if !q.is_empty() && !note.title.to_lowercase().contains(&q) {
                                    continue;
                                }
                                any = true;
                                let label = format!(
                                    "{}  [{}] · {}",
                                    note.title,
                                    note.template_label,
                                    format_date_from_ms(note.modified_at_ms)
                                );
                                if ui.selectable_label(false, label).clicked() {
                                    let before = controller.document.canvas_board.clone();
                                    let mut after = before.clone();
                                    let nid = controller.id_gen.next_canvas_node_id();
                                    after.nodes.push(CanvasNode::new_note_link(
                                        nid,
                                        cx - 110.0,
                                        cy - 105.0,
                                        note.note_id,
                                        note.title.clone(),
                                    ));
                                    controller.undo_stack.execute(
                                        EditCommand::UpdateCanvas { before, after },
                                        &mut controller.document,
                                    );
                                    controller.selected_canvas_node = Some(nid);
                                    controller.selected_canvas_edge = None;
                                    ui_state.show_link_note_picker = false;
                                    ui_state.link_note_search.clear();
                                }
                            }
                            if !any {
                                ui.weak("No matching notes found.");
                            }
                        });
                });
            });
    }
}

fn render_page_manager_drawer(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    ui_state: &mut UiState,
    frame: &egui::Frame,
    dark: bool,
) {
    egui::Area::new(egui::Id::unique("page_manager_drawer"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 84.0))
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(258.0);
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
                    .scroll_source(egui::scroll_area::ScrollSource::ALL)
                    .max_height(460.0)
                    .show(ui, |ui| {
                        for idx in 0..page_count {
                            let page = &controller.document.pages[idx];
                            let is_cur = idx == controller.current_page_idx;
                            let tpl = controller.document.effective_template(idx);
                            let bg = controller.document.effective_background(idx);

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
                                        if let Some(tex) = ui_state.pdf_preview_textures.get(&pkey) {
                                            painter.image(
                                                tex.id(),
                                                thumb_rect,
                                                egui::Rect::from_min_max(
                                                    egui::pos2(0.0, 0.0),
                                                    egui::pos2(1.0, 1.0),
                                                ),
                                                egui::Color32::WHITE,
                                            );
                                        } else if !ui_state.pending_pdf_preview_requests.contains(&pkey) {
                                            ui_state.pending_pdf_preview_requests.push(pkey);
                                        }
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

fn render_library_screen(ctx: &egui::Context, ui_state: &mut UiState) {
    ctx.root_ui(|ui| {
        egui::Panel::left("library_sidebar")
            .resizable(false)
            .default_size(240.0)
            .show(ui, |ui| {
                ui.add_space(12.0);
                ui.heading("RustNote Library");
                ui.separator();

                let mut pick_filter = |ui: &mut egui::Ui, label: &str, f: LibraryFilter| {
                    if ui.selectable_label(ui_state.library_filter == f, label).clicked() {
                        ui_state.library_filter = f;
                        ui_state.library_needs_refresh = true;
                    }
                };
                pick_filter(ui, "All Notes", LibraryFilter::AllNotes);
                pick_filter(ui, "Recent", LibraryFilter::Recent);
                pick_filter(ui, "Favorites", LibraryFilter::Favorites);
                pick_filter(ui, "Trash (30d)", LibraryFilter::Trash);

                ui.separator();
                let show_add_id = egui::Id::unique("lib_show_add_menu");
                let mut show_add_menu: bool = ctx.data(|d| d.get_temp(show_add_id).unwrap_or(false));
                ui.horizontal(|ui| {
                    ui.strong("Subjects");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_only_btn(
                            ui,
                            Icon::Plus,
                            show_add_menu,
                            true,
                            false,
                            ui_state.dark_mode,
                            "Add Subject or Divider",
                        )
                        .clicked()
                        {
                            show_add_menu = !show_add_menu;
                            ctx.data_mut(|d| d.insert_temp(show_add_id, show_add_menu));
                        }
                    });
                });
                if show_add_menu {
                    egui::Frame::NONE
                        .fill(if ui_state.dark_mode {
                            egui::Color32::from_rgb(36, 40, 50)
                        } else {
                            egui::Color32::from_rgb(238, 242, 248)
                        })
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut ui_state.new_divider_name)
                                        .hint_text("Divider...")
                                        .desired_width(120.0),
                                );
                                if ui.button("Add").clicked()
                                    && !ui_state.new_divider_name.trim().is_empty()
                                {
                                    ui_state.pending_create_divider =
                                        Some(ui_state.new_divider_name.trim().to_string());
                                    ui_state.new_divider_name.clear();
                                    ctx.data_mut(|d| d.insert_temp(show_add_id, false));
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut ui_state.new_subject_name)
                                        .hint_text("Subject...")
                                        .desired_width(120.0),
                                );
                                if ui.button("Add").clicked()
                                    && !ui_state.new_subject_name.trim().is_empty()
                                {
                                    let first_div = ui_state.cached_dividers.first().map(|d| d.id);
                                    ui_state.pending_create_subject = Some((
                                        first_div,
                                        ui_state.new_subject_name.trim().to_string(),
                                    ));
                                    ui_state.new_subject_name.clear();
                                    ctx.data_mut(|d| d.insert_temp(show_add_id, false));
                                }
                            });
                        });
                }

                let mut dividers = ui_state.cached_dividers.clone();
                let mut subjects = ui_state.cached_subjects.clone();
                egui::ScrollArea::vertical()
                    .scroll_source(egui::scroll_area::ScrollSource::ALL)
                    .max_height(ui.available_height().max(120.0))
                    .show(ui, |ui| {
                    let row_step_dp = 28.0_f32;
                    let dragged_div_id = ui_state.library_drag_divider.map(|(id, _)| id);
                    let dragged_subj_id = ui_state.library_drag_subject.map(|(id, _, _)| id);
                    let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
                    let mut div_rects: Vec<(i64, egui::Rect)> = Vec::with_capacity(dividers.len());
                    let mut drop_target_div: Option<i64> = None;
                    let prev_drop_div: Option<i64> = ctx.data(|d| {
                        d.get_temp(egui::Id::unique("lib_drop_target_div"))
                            .unwrap_or(None)
                    });
                    for d_idx in 0..dividers.len() {
                        let div = dividers[d_idx].clone();
                        let is_picked = dragged_div_id == Some(div.id);
                        let is_drop_target =
                            dragged_subj_id.is_some() && prev_drop_div == Some(div.id);
                        let lift = ctx.animate_bool_with_time(
                            egui::Id::unique(("div_lift", div.id)),
                            is_picked,
                            0.16,
                        );
                        let y_shift = if let Some((did, acc)) = ui_state.library_drag_divider {
                            if did == div.id { acc } else { 0.0 }
                        } else {
                            0.0
                        };
                        ui.push_id(("div_row", div.id), |ui| {
                            let base_bg = ui.visuals().widgets.inactive.bg_fill;
                            let card_fill = if lift > 0.01 {
                                base_bg.lerp_to_gamma(
                                    egui::Color32::from_rgba_unmultiplied(44, 128, 246, 220),
                                    lift * 0.25,
                                )
                            } else if is_drop_target {
                                egui::Color32::from_rgba_unmultiplied(44, 128, 246, 55)
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            let frame_stroke = if lift > 0.01 {
                                egui::Stroke::new(
                                    1.2 * lift,
                                    egui::Color32::from_rgba_unmultiplied(
                                        52,
                                        138,
                                        248,
                                        (210.0 * lift) as u8,
                                    ),
                                )
                            } else if is_drop_target {
                                egui::Stroke::new(1.5, egui::Color32::from_rgb(52, 138, 248))
                            } else {
                                egui::Stroke::NONE
                            };
                            let shadow = if lift > 0.01 {
                                egui::epaint::Shadow {
                                    offset: [0, (4.0 * lift) as i8],
                                    blur: (10.0 * lift) as u8,
                                    spread: 0,
                                    color: egui::Color32::from_black_alpha((90.0 * lift) as u8),
                                }
                            } else {
                                egui::epaint::Shadow::NONE
                            };
                            let row_frame = egui::Frame::NONE
                                .fill(card_fill)
                                .stroke(frame_stroke)
                                .shadow(shadow)
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(4, 2));
                            ui.add_space((y_shift * 0.35).clamp(-10.0, 10.0));
                            let frame_resp = row_frame.show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let drag_lbl = ui.add_sized(
                                        [20.0, 20.0],
                                        egui::Label::new(
                                            egui::RichText::new("::")
                                                .monospace()
                                                .color(if lift > 0.01 {
                                                    egui::Color32::from_rgb(80, 160, 255)
                                                } else {
                                                    ui.visuals().weak_text_color()
                                                }),
                                        )
                                        .sense(egui::Sense::drag()),
                                    );
                                    if drag_lbl.drag_started() {
                                        ui_state.library_drag_divider = Some((div.id, 0.0));
                                    }
                                    if drag_lbl.dragged() {
                                        let dy = drag_lbl.drag_delta().y;
                                        if let Some((did, ref mut acc)) =
                                            ui_state.library_drag_divider
                                        {
                                            if did == div.id {
                                                *acc += dy;
                                                if *acc >= row_step_dp && d_idx + 1 < dividers.len()
                                                {
                                                    dividers.swap(d_idx, d_idx + 1);
                                                    *acc -= row_step_dp;
                                                    ui_state.cached_dividers = dividers.clone();
                                                    ui_state.pending_reorder_dividers = Some(
                                                        dividers.iter().map(|d| d.id).collect(),
                                                    );
                                                } else if *acc <= -row_step_dp && d_idx > 0 {
                                                    dividers.swap(d_idx, d_idx - 1);
                                                    *acc += row_step_dp;
                                                    ui_state.cached_dividers = dividers.clone();
                                                    ui_state.pending_reorder_dividers = Some(
                                                        dividers.iter().map(|d| d.id).collect(),
                                                    );
                                                }
                                            }
                                        }
                                        ctx.request_repaint();
                                    }
                                    if drag_lbl.drag_stopped() {
                                        ui_state.library_drag_divider = None;
                                    }
                                    if icon_only_btn(
                                        ui,
                                        if div.collapsed {
                                            Icon::ChevronRight
                                        } else {
                                            Icon::ChevronDown
                                        },
                                        false,
                                        true,
                                        false,
                                        ui_state.dark_mode,
                                        if div.collapsed { "Expand" } else { "Collapse" },
                                    )
                                    .clicked()
                                    {
                                        ui_state.pending_toggle_divider = Some(div.id);
                                    }
                                    let ren_div_id = egui::Id::unique("lib_rename_div");
                                    let mut ren_div: Option<(i64, String)> =
                                        ctx.data(|d| d.get_temp(ren_div_id).unwrap_or(None));
                                    if matches!(&ren_div, Some((id, _)) if *id == div.id) {
                                        let mut buf = ren_div.as_ref().unwrap().1.clone();
                                        let ed = ui.add(
                                            egui::TextEdit::singleline(&mut buf)
                                                .desired_width(120.0),
                                        );
                                        if ed.lost_focus()
                                            || ui.input(|i| i.key_pressed(egui::Key::Enter))
                                        {
                                            let trimmed = buf.trim();
                                            if !trimmed.is_empty() {
                                                ui_state.pending_rename_divider =
                                                    Some((div.id, trimmed.to_string()));
                                                if let Some(m) = ui_state
                                                    .cached_dividers
                                                    .iter_mut()
                                                    .find(|x| x.id == div.id)
                                                {
                                                    m.name = trimmed.to_string();
                                                }
                                            }
                                            ren_div = None;
                                        } else {
                                            ren_div = Some((div.id, buf));
                                        }
                                        ctx.data_mut(|d| d.insert_temp(ren_div_id, ren_div));
                                    } else {
                                        let d_resp = ui.selectable_label(false, &div.name);
                                        if d_resp.double_clicked() {
                                            ctx.data_mut(|d| {
                                                d.insert_temp(
                                                    ren_div_id,
                                                    Some((div.id, div.name.clone())),
                                                )
                                            });
                                        } else if d_resp.clicked() {
                                            ui_state.pending_toggle_divider = Some(div.id);
                                        }
                                    }
                                });
                            });
                            div_rects.push((div.id, frame_resp.response.rect));
                            if lift > 0.01 && lift < 0.99 {
                                ctx.request_repaint();
                            }
                        });
                        if !div.collapsed {
                            let group_ids: Vec<i64> = subjects
                                .iter()
                                .filter(|s| s.divider_id == Some(div.id))
                                .map(|s| s.id)
                                .collect();
                            for (s_pos, sid) in group_ids.iter().enumerate() {
                                let Some(subj) = subjects.iter().find(|s| s.id == *sid).cloned()
                                else {
                                    continue;
                                };
                                let dot = ColorRgba::from_hex(&subj.color_hex)
                                    .map(to_color32)
                                    .unwrap_or(egui::Color32::LIGHT_BLUE);
                                let is_picked_s = dragged_subj_id == Some(subj.id);
                                let lift_s = ctx.animate_bool_with_time(
                                    egui::Id::unique(("subj_lift", subj.id)),
                                    is_picked_s,
                                    0.16,
                                );
                                let y_shift_s =
                                    if let Some((drag_id, _, acc)) = ui_state.library_drag_subject {
                                        if drag_id == subj.id { acc } else { 0.0 }
                                    } else {
                                        0.0
                                    };
                                ui.push_id(("subj_row", subj.id), |ui| {
                                    let is_sel_subj_bg = ui_state.library_filter
                                        == LibraryFilter::Subject(subj.id);
                                    let subj_tint = egui::Color32::from_rgba_unmultiplied(
                                        dot.r(),
                                        dot.g(),
                                        dot.b(),
                                        if is_sel_subj_bg { 78 } else { 38 },
                                    );
                                    let card_fill = if lift_s > 0.01 {
                                        subj_tint.lerp_to_gamma(
                                            egui::Color32::from_rgba_unmultiplied(dot.r(), dot.g(), dot.b(), 140),
                                            lift_s * 0.45,
                                        )
                                    } else {
                                        subj_tint
                                    };
                                    let frame_stroke = if lift_s > 0.01 {
                                        egui::Stroke::new(
                                            1.2 * lift_s,
                                            egui::Color32::from_rgba_unmultiplied(
                                                52,
                                                138,
                                                248,
                                                (210.0 * lift_s) as u8,
                                            ),
                                        )
                                    } else {
                                        egui::Stroke::NONE
                                    };
                                    let shadow = if lift_s > 0.01 {
                                        egui::epaint::Shadow {
                                            offset: [0, (4.0 * lift_s) as i8],
                                            blur: (10.0 * lift_s) as u8,
                                            spread: 0,
                                            color: egui::Color32::from_black_alpha(
                                                (90.0 * lift_s) as u8,
                                            ),
                                        }
                                    } else {
                                        egui::epaint::Shadow::NONE
                                    };
                                    let row_frame = egui::Frame::NONE
                                        .fill(card_fill)
                                        .stroke(frame_stroke)
                                        .shadow(shadow)
                                        .corner_radius(egui::CornerRadius::same(6))
                                        .inner_margin(egui::Margin::symmetric(4, 2));
                                    ui.add_space((y_shift_s * 0.35).clamp(-10.0, 10.0));
                                    row_frame.show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.add_space(12.0);
                                            let drag_s = ui.add_sized(
                                                [20.0, 20.0],
                                                egui::Label::new(
                                                    egui::RichText::new("::")
                                                        .monospace()
                                                        .color(if lift_s > 0.01 {
                                                            egui::Color32::from_rgb(80, 160, 255)
                                                        } else {
                                                            ui.visuals().weak_text_color()
                                                        }),
                                                )
                                                .sense(egui::Sense::drag()),
                                            );
                                            if drag_s.drag_started() {
                                                ui_state.library_drag_subject =
                                                    Some((subj.id, Some(div.id), 0.0));
                                            }
                                            if drag_s.dragged() {
                                                let dy = drag_s.drag_delta().y;
                                                if let Some((drag_id, _, ref mut acc)) =
                                                    ui_state.library_drag_subject
                                                {
                                                    if drag_id == subj.id {
                                                        *acc += dy;
                                                        let mut new_ids = group_ids.clone();
                                                        if *acc >= row_step_dp
                                                            && s_pos + 1 < new_ids.len()
                                                        {
                                                            new_ids.swap(s_pos, s_pos + 1);
                                                            *acc -= row_step_dp;
                                                            for (ord, id_val) in
                                                                new_ids.iter().enumerate()
                                                            {
                                                                if let Some(m) = subjects
                                                                    .iter_mut()
                                                                    .find(|x| x.id == *id_val)
                                                                {
                                                                    m.sort_order = ord as i32;
                                                                }
                                                            }
                                                            subjects.sort_by_key(|x| {
                                                                (x.divider_id, x.sort_order, x.id)
                                                            });
                                                            ui_state.cached_subjects =
                                                                subjects.clone();
                                                            ui_state.pending_reorder_subjects =
                                                                Some((Some(div.id), new_ids));
                                                        } else if *acc <= -row_step_dp && s_pos > 0
                                                        {
                                                            new_ids.swap(s_pos, s_pos - 1);
                                                            *acc += row_step_dp;
                                                            for (ord, id_val) in
                                                                new_ids.iter().enumerate()
                                                            {
                                                                if let Some(m) = subjects
                                                                    .iter_mut()
                                                                    .find(|x| x.id == *id_val)
                                                                {
                                                                    m.sort_order = ord as i32;
                                                                }
                                                            }
                                                            subjects.sort_by_key(|x| {
                                                                (x.divider_id, x.sort_order, x.id)
                                                            });
                                                            ui_state.cached_subjects =
                                                                subjects.clone();
                                                            ui_state.pending_reorder_subjects =
                                                                Some((Some(div.id), new_ids));
                                                        }
                                                    }
                                                }
                                                ctx.request_repaint();
                                            }
                                            if drag_s.drag_stopped() {
                                                if let Some(target_id) = prev_drop_div {
                                                    if target_id != div.id {
                                                        let mut target_ids: Vec<i64> = subjects
                                                            .iter()
                                                            .filter(|s| {
                                                                s.divider_id == Some(target_id)
                                                                    && s.id != subj.id
                                                            })
                                                            .map(|s| s.id)
                                                            .collect();
                                                        target_ids.push(subj.id);
                                                        if let Some(m) = subjects
                                                            .iter_mut()
                                                            .find(|x| x.id == subj.id)
                                                        {
                                                            m.divider_id = Some(target_id);
                                                            m.sort_order =
                                                                (target_ids.len() - 1) as i32;
                                                        }
                                                        subjects.sort_by_key(|x| {
                                                            (x.divider_id, x.sort_order, x.id)
                                                        });
                                                        ui_state.cached_subjects = subjects.clone();
                                                        ui_state.pending_reorder_subjects =
                                                            Some((Some(target_id), target_ids));
                                                        if let Some(td) = dividers
                                                            .iter()
                                                            .find(|d| d.id == target_id)
                                                        {
                                                            if td.collapsed {
                                                                ui_state.pending_toggle_divider =
                                                                    Some(target_id);
                                                            }
                                                        }
                                                    }
                                                }
                                                ui_state.library_drag_subject = None;
                                            }
                                            let is_sel_subj = ui_state.library_filter
                                                == LibraryFilter::Subject(subj.id);
                                            let ren_subj_id = egui::Id::unique("lib_rename_subj");
                                            let mut ren_subj: Option<(i64, String)> =
                                                ctx.data(|d| {
                                                    d.get_temp(ren_subj_id).unwrap_or(None)
                                                });
                                            if matches!(&ren_subj, Some((id, _)) if *id == subj.id) {
                                                let mut buf = ren_subj.as_ref().unwrap().1.clone();
                                                let ed = ui.add(
                                                    egui::TextEdit::singleline(&mut buf)
                                                        .desired_width(110.0),
                                                );
                                                if ed.lost_focus()
                                                    || ui.input(|i| i.key_pressed(egui::Key::Enter))
                                                {
                                                    let trimmed = buf.trim();
                                                    if !trimmed.is_empty() {
                                                        ui_state.pending_rename_subject =
                                                            Some((subj.id, trimmed.to_string()));
                                                        if let Some(m) = ui_state
                                                            .cached_subjects
                                                            .iter_mut()
                                                            .find(|x| x.id == subj.id)
                                                        {
                                                            m.name = trimmed.to_string();
                                                        }
                                                    }
                                                    ren_subj = None;
                                                } else {
                                                    ren_subj = Some((subj.id, buf));
                                                }
                                                ctx.data_mut(|d| {
                                                    d.insert_temp(ren_subj_id, ren_subj)
                                                });
                                            } else {
                                                let s_resp =
                                                    ui.selectable_label(is_sel_subj, &subj.name);
                                                if s_resp.double_clicked() {
                                                    ctx.data_mut(|d| {
                                                        d.insert_temp(
                                                            ren_subj_id,
                                                            Some((subj.id, subj.name.clone())),
                                                        )
                                                    });
                                                } else if s_resp.clicked() {
                                                    ui_state.library_filter =
                                                        LibraryFilter::Subject(subj.id);
                                                    ui_state.library_needs_refresh = true;
                                                }
                                            }
                                            let cp_id = egui::Id::unique("lib_color_picker_subj");
                                            let mut open_subj: Option<i64> =
                                                ctx.data(|d| d.get_temp(cp_id).unwrap_or(None));
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let (dot_r, dot_resp) = ui.allocate_exact_size(
                                                        egui::vec2(18.0, 18.0),
                                                        egui::Sense::click(),
                                                    );
                                                    ui.painter().circle_filled(
                                                        dot_r.center(),
                                                        6.0,
                                                        dot,
                                                    );
                                                    ui.painter().circle_stroke(
                                                        dot_r.center(),
                                                        6.0,
                                                        egui::Stroke::new(
                                                            1.0,
                                                            egui::Color32::from_white_alpha(160),
                                                        ),
                                                    );
                                                    if dot_resp
                                                        .on_hover_text("Change subject color")
                                                        .clicked()
                                                    {
                                                        open_subj = if open_subj == Some(subj.id) {
                                                            None
                                                        } else {
                                                            Some(subj.id)
                                                        };
                                                        ctx.data_mut(|d| {
                                                            d.insert_temp(cp_id, open_subj)
                                                        });
                                                    }
                                                },
                                            );
                                        });
                                    });
                                    let cp_id = egui::Id::unique("lib_color_picker_subj");
                                    let open_subj: Option<i64> =
                                        ctx.data(|d| d.get_temp(cp_id).unwrap_or(None));
                                    if open_subj == Some(subj.id) {
                                        ui.horizontal(|ui| {
                                            ui.add_space(28.0);
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            for hex in [
                                                "#3B82F6", "#10B981", "#F59E0B", "#EF4444",
                                                "#8B5CF6", "#EC4899", "#06B6D4", "#64748B",
                                            ] {
                                                let sw_col = ColorRgba::from_hex(hex)
                                                    .map(to_color32)
                                                    .unwrap_or(egui::Color32::from_rgb(59, 130, 246));
                                                let (sr, sresp) = ui.allocate_exact_size(
                                                    egui::vec2(16.0, 16.0),
                                                    egui::Sense::click(),
                                                );
                                                ui.painter().circle_filled(sr.center(), 6.5, sw_col);
                                                if sresp.clicked() {
                                                    ui_state.pending_update_subject_color =
                                                        Some((subj.id, hex.to_string()));
                                                    if let Some(m) = ui_state
                                                        .cached_subjects
                                                        .iter_mut()
                                                        .find(|x| x.id == subj.id)
                                                    {
                                                        m.color_hex = hex.to_string();
                                                    }
                                                    ctx.data_mut(|d| {
                                                        d.insert_temp::<Option<i64>>(cp_id, None)
                                                    });
                                                }
                                            }
                                        });
                                    }
                                    if lift_s > 0.01 && lift_s < 0.99 {
                                        ctx.request_repaint();
                                    }
                                });
                            }
                        }
                    }
                    let ungrouped_ids: Vec<i64> = subjects
                        .iter()
                        .filter(|s| s.divider_id.is_none())
                        .map(|s| s.id)
                        .collect();
                    for (s_pos, sid) in ungrouped_ids.iter().enumerate() {
                        let Some(subj) = subjects.iter().find(|s| s.id == *sid).cloned() else {
                            continue;
                        };
                        let is_picked_s = dragged_subj_id == Some(subj.id);
                        let lift_s = ctx.animate_bool_with_time(
                            egui::Id::unique(("subj_u_lift", subj.id)),
                            is_picked_s,
                            0.16,
                        );
                        ui.push_id(("subj_ungrouped", subj.id), |ui| {
                            let row_frame = egui::Frame::NONE
                                .fill(if lift_s > 0.01 {
                                    ui.visuals().widgets.inactive.bg_fill.lerp_to_gamma(
                                        egui::Color32::from_rgba_unmultiplied(44, 128, 246, 220),
                                        lift_s * 0.25,
                                    )
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(4, 2));
                            row_frame.show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let drag_s = ui.add_sized(
                                        [20.0, 20.0],
                                        egui::Label::new(
                                            egui::RichText::new("::").monospace().weak(),
                                        )
                                        .sense(egui::Sense::drag()),
                                    );
                                    if drag_s.drag_started() {
                                        ui_state.library_drag_subject = Some((subj.id, None, 0.0));
                                    }
                                    if drag_s.dragged() {
                                        let dy = drag_s.drag_delta().y;
                                        if let Some((drag_id, _, ref mut acc)) =
                                            ui_state.library_drag_subject
                                        {
                                            if drag_id == subj.id {
                                                *acc += dy;
                                                let mut new_ids = ungrouped_ids.clone();
                                                if *acc >= row_step_dp && s_pos + 1 < new_ids.len()
                                                {
                                                    new_ids.swap(s_pos, s_pos + 1);
                                                    *acc -= row_step_dp;
                                                    ui_state.pending_reorder_subjects =
                                                        Some((None, new_ids));
                                                } else if *acc <= -row_step_dp && s_pos > 0 {
                                                    new_ids.swap(s_pos, s_pos - 1);
                                                    *acc += row_step_dp;
                                                    ui_state.pending_reorder_subjects =
                                                        Some((None, new_ids));
                                                }
                                            }
                                        }
                                        ctx.request_repaint();
                                    }
                                    if drag_s.drag_stopped() {
                                        if let Some(target_id) = prev_drop_div {
                                            let mut target_ids: Vec<i64> = subjects
                                                .iter()
                                                .filter(|s| {
                                                    s.divider_id == Some(target_id)
                                                        && s.id != subj.id
                                                })
                                                .map(|s| s.id)
                                                .collect();
                                            target_ids.push(subj.id);
                                            if let Some(m) =
                                                subjects.iter_mut().find(|x| x.id == subj.id)
                                            {
                                                m.divider_id = Some(target_id);
                                                m.sort_order = (target_ids.len() - 1) as i32;
                                            }
                                            subjects.sort_by_key(|x| {
                                                (x.divider_id, x.sort_order, x.id)
                                            });
                                            ui_state.cached_subjects = subjects.clone();
                                            ui_state.pending_reorder_subjects =
                                                Some((Some(target_id), target_ids));
                                            if let Some(td) =
                                                dividers.iter().find(|d| d.id == target_id)
                                            {
                                                if td.collapsed {
                                                    ui_state.pending_toggle_divider =
                                                        Some(target_id);
                                                }
                                            }
                                        }
                                        ui_state.library_drag_subject = None;
                                    }
                                    if ui
                                        .selectable_label(
                                            ui_state.library_filter
                                                == LibraryFilter::Subject(subj.id),
                                            &subj.name,
                                        )
                                        .clicked()
                                    {
                                        ui_state.library_filter = LibraryFilter::Subject(subj.id);
                                        ui_state.library_needs_refresh = true;
                                    }
                                });
                            });
                            if lift_s > 0.01 && lift_s < 0.99 {
                                ctx.request_repaint();
                            }
                        });
                    }
                    if let (Some(_), Some(pos)) = (ui_state.library_drag_subject, pointer_pos) {
                        for (did, rect) in &div_rects {
                            if pos.y >= rect.min.y - 4.0 && pos.y <= rect.max.y + 4.0 {
                                drop_target_div = Some(*did);
                                break;
                            }
                        }
                    }
                    ctx.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::unique("lib_drop_target_div"),
                            drop_target_div,
                        );
                    });
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("< Back to Note").clicked() {
                    ui_state.screen = AppScreen::Editor;
                }
                ui.separator();
                let search_resp = ui.add(
                    egui::TextEdit::singleline(&mut ui_state.search_query)
                        .hint_text("Search titles, subjects, text, bookmarks...")
                        .desired_width(260.0),
                );
                if search_resp.changed() {
                    ui_state.library_needs_refresh = true;
                }

                for sort in [
                    SortOrder::ModifiedDesc,
                    SortOrder::CreatedDesc,
                    SortOrder::NameAsc,
                ] {
                    if ui
                        .selectable_label(ui_state.library_sort == sort, sort.label())
                        .clicked()
                    {
                        ui_state.library_sort = sort;
                        ui_state.library_needs_refresh = true;
                    }
                }

                if ui
                    .selectable_label(ui_state.library_view == LibraryViewMode::Grid, "Grid")
                    .clicked()
                {
                    ui_state.library_view = LibraryViewMode::Grid;
                }
                if ui
                    .selectable_label(ui_state.library_view == LibraryViewMode::List, "List")
                    .clicked()
                {
                    ui_state.library_view = LibraryViewMode::List;
                }

                if ui
                    .selectable_label(ui_state.show_new_note_dialog, "+ New Note")
                    .clicked()
                {
                    ui_state.show_new_note_dialog = !ui_state.show_new_note_dialog;
                    if ui_state.show_new_note_dialog {
                        ui_state.show_new_canvas_dialog = false;
                    }
                }
                if ui
                    .selectable_label(ui_state.show_new_canvas_dialog, "+ New Canvas")
                    .clicked()
                {
                    ui_state.show_new_canvas_dialog = !ui_state.show_new_canvas_dialog;
                    if ui_state.show_new_canvas_dialog {
                        ui_state.show_new_note_dialog = false;
                    }
                }
                if ui.button("Import PDF").clicked() {
                    ui_state.pending_import_pdf_new_note = true;
                }
            });

            if ui_state.show_new_canvas_dialog {
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Canvas Title:");
                        ui.text_edit_singleline(&mut ui_state.new_canvas_title);
                        for bg in PaperBackground::ALL {
                            if ui
                                .selectable_label(ui_state.new_note_background == bg, bg.label())
                                .clicked()
                            {
                                ui_state.new_note_background = bg;
                            }
                        }
                        if ui.button("Create Canvas").clicked() {
                            let subj_id = match ui_state.library_filter {
                                LibraryFilter::Subject(sid) => Some(sid),
                                _ => ui_state.cached_subjects.first().map(|s| s.id),
                            };
                            let title = if ui_state.new_canvas_title.trim().is_empty() {
                                "Untitled Canvas".to_string()
                            } else {
                                ui_state.new_canvas_title.trim().to_string()
                            };
                            ui_state.pending_create_canvas =
                                Some((title, subj_id, ui_state.new_note_background));
                            ui_state.show_new_canvas_dialog = false;
                        }
                    });
                });
            }

            if ui_state.show_new_note_dialog {
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Title:");
                        ui.text_edit_singleline(&mut ui_state.new_note_title);
                        for (lbl, tpl) in [
                            ("Blank", PaperTemplate::Blank),
                            ("Lined", PaperTemplate::Lined { spacing: LineSpacing::Medium }),
                            ("Grid", PaperTemplate::Grid { spacing: GridSpacing::Medium }),
                            ("Dotted", PaperTemplate::Dotted { spacing: GridSpacing::Medium }),
                            ("Cornell", PaperTemplate::Cornell { spacing: LineSpacing::Medium }),
                        ] {
                            if ui
                                .selectable_label(
                                    ui_state.new_note_template.shader_kind() == tpl.shader_kind(),
                                    lbl,
                                )
                                .clicked()
                            {
                                ui_state.new_note_template = tpl;
                            }
                        }
                        for bg in PaperBackground::ALL {
                            if ui
                                .selectable_label(ui_state.new_note_background == bg, bg.label())
                                .clicked()
                            {
                                ui_state.new_note_background = bg;
                            }
                        }
                        if ui.button("Create").clicked() {
                            let subj_id = match ui_state.library_filter {
                                LibraryFilter::Subject(sid) => Some(sid),
                                _ => ui_state.cached_subjects.first().map(|s| s.id),
                            };
                            let title = if ui_state.new_note_title.trim().is_empty() {
                                "Untitled Note".to_string()
                            } else {
                                ui_state.new_note_title.trim().to_string()
                            };
                            ui_state.pending_create_note = Some((
                                title,
                                subj_id,
                                ui_state.new_note_template,
                                ui_state.new_note_background,
                                ui_state.new_note_infinite,
                            ));
                            ui_state.show_new_note_dialog = false;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Canvas:");
                        if ui
                            .selectable_label(!ui_state.new_note_infinite, "Paged (A4)")
                            .clicked()
                        {
                            ui_state.new_note_infinite = false;
                        }
                        if ui
                            .selectable_label(ui_state.new_note_infinite, "Infinite Canvas")
                            .clicked()
                        {
                            ui_state.new_note_infinite = true;
                        }
                    });
                });
            }

            ui.separator();

            let notes = ui_state.cached_notes.clone();
            let is_trash = ui_state.library_filter == LibraryFilter::Trash;

            egui::ScrollArea::vertical()
                .scroll_source(egui::scroll_area::ScrollSource::ALL)
                .show(ui, |ui| {
                if notes.is_empty() {
                    ui.label("No notes match this filter.");
                    return;
                }
                match ui_state.library_view {
                    LibraryViewMode::Grid => {
                        ui.horizontal_wrapped(|ui| {
                            for note in &notes {
                                ui.group(|ui| {
                                    ui.set_width(180.0);
                                    let (thumb_rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(168.0, 210.0),
                                        egui::Sense::click(),
                                    );
                                    let painter = ui.painter_at(thumb_rect);
                                    if let Some(thumb) = ui_state.cached_thumbs.get(&note.note_id) {
                                        let [r, g, b, _] = thumb.background_rgba;
                                        painter.rect_filled(
                                            thumb_rect,
                                            6.0,
                                            egui::Color32::from_rgb(r, g, b),
                                        );
                                        if let Some(pkey) = &thumb.pdf_bg_key {
                                            if let Some(tex) =
                                                ui_state.pdf_preview_textures.get(pkey)
                                            {
                                                painter.image(
                                                    tex.id(),
                                                    thumb_rect,
                                                    egui::Rect::from_min_max(
                                                        egui::pos2(0.0, 0.0),
                                                        egui::pos2(1.0, 1.0),
                                                    ),
                                                    egui::Color32::WHITE,
                                                );
                                            } else if !ui_state
                                                .pending_pdf_preview_requests
                                                .contains(pkey)
                                            {
                                                ui_state
                                                    .pending_pdf_preview_requests
                                                    .push(pkey.clone());
                                            }
                                        }
                                        let sx = thumb_rect.width() / thumb.page_width_pt.max(1.0);
                                        let sy = thumb_rect.height() / thumb.page_height_pt.max(1.0);
                                        for (col, pts) in &thumb.stroke_polylines {
                                            let mapped: Vec<egui::Pos2> = pts
                                                .iter()
                                                .map(|p| {
                                                    egui::pos2(
                                                        thumb_rect.min.x + p.0 * sx,
                                                        thumb_rect.min.y + p.1 * sy,
                                                    )
                                                })
                                                .collect();
                                            painter.add(egui::Shape::line(
                                                mapped,
                                                egui::Stroke::new(
                                                    1.2,
                                                    egui::Color32::from_rgb(col[0], col[1], col[2]),
                                                ),
                                            ));
                                        }
                                    } else {
                                        painter.rect_filled(
                                            thumb_rect,
                                            6.0,
                                            egui::Color32::from_gray(245),
                                        );
                                    }
                                    painter.rect_stroke(
                                        thumb_rect,
                                        6.0,
                                        egui::Stroke::new(1.0, egui::Color32::from_gray(190)),
                                        egui::StrokeKind::Inside,
                                    );
                                    if resp.clicked() && !is_trash {
                                        ui_state.pending_open_note = Some(note.note_id);
                                    }

                                    ui.horizontal(|ui| {
                                        ui.strong(&note.title);
                                        if note.template_label == "Canvas" {
                                            ui.colored_label(
                                                egui::Color32::from_rgb(54, 178, 212),
                                                "[Canvas]",
                                            );
                                        }
                                    });
                                    let date_ms = if ui_state.library_sort == SortOrder::CreatedDesc
                                    {
                                        note.created_at_ms
                                    } else {
                                        note.modified_at_ms
                                    };
                                    ui.small(format!(
                                        "{} | {} pg | {}",
                                        format_date_from_ms(date_ms),
                                        note.page_count,
                                        note.template_label,
                                    ));
                                    ui.horizontal(|ui| {
                                        if is_trash {
                                            if icon_only_btn(
                                                ui,
                                                Icon::Undo,
                                                false,
                                                true,
                                                false,
                                                ui_state.dark_mode,
                                                "Restore",
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_restore_note = Some(note.note_id);
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::Trash,
                                                false,
                                                true,
                                                true,
                                                ui_state.dark_mode,
                                                "Delete Permanently",
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_purge_note = Some(note.note_id);
                                            }
                                        } else {
                                            if icon_only_btn(
                                                ui,
                                                Icon::Bookmark,
                                                note.favorite,
                                                true,
                                                false,
                                                ui_state.dark_mode,
                                                if note.favorite { "Unfavorite" } else { "Favorite" },
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_toggle_fav =
                                                    Some((note.note_id, !note.favorite));
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::ExternalLink,
                                                false,
                                                true,
                                                false,
                                                ui_state.dark_mode,
                                                "Open",
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_open_note = Some(note.note_id);
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::Trash,
                                                false,
                                                true,
                                                false,
                                                ui_state.dark_mode,
                                                "Move to Trash",
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_trash_note = Some(note.note_id);
                                            }
                                        }
                                    });
                                });
                            }
                        });
                    }
                    LibraryViewMode::List => {
                        for note in &notes {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    if !is_trash
                                        && icon_only_btn(
                                            ui,
                                            Icon::ExternalLink,
                                            false,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            "Open",
                                        )
                                        .clicked()
                                    {
                                        ui_state.pending_open_note = Some(note.note_id);
                                    }
                                    ui.strong(&note.title);
                                    if note.template_label == "Canvas" {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(54, 178, 212),
                                            "[Canvas]",
                                        );
                                    }
                                    let date_ms = if ui_state.library_sort == SortOrder::CreatedDesc
                                    {
                                        note.created_at_ms
                                    } else {
                                        note.modified_at_ms
                                    };
                                    ui.label(format!(
                                        "{}  ({} pages, {})",
                                        format_date_from_ms(date_ms),
                                        note.page_count,
                                        note.template_label
                                    ));
                                    if is_trash {
                                        if icon_only_btn(
                                            ui,
                                            Icon::Undo,
                                            false,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            "Restore",
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_restore_note = Some(note.note_id);
                                        }
                                        if icon_only_btn(
                                            ui,
                                            Icon::Trash,
                                            false,
                                            true,
                                            true,
                                            ui_state.dark_mode,
                                            "Delete Permanently",
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_purge_note = Some(note.note_id);
                                        }
                                    } else {
                                        if icon_only_btn(
                                            ui,
                                            Icon::Bookmark,
                                            note.favorite,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            if note.favorite { "Unfavorite" } else { "Favorite" },
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_toggle_fav =
                                                Some((note.note_id, !note.favorite));
                                        }
                                        if icon_only_btn(
                                            ui,
                                            Icon::Trash,
                                            false,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            "Move to Trash",
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_trash_note = Some(note.note_id);
                                        }
                                    }
                                });
                            });
                        }
                    }
                }
            });
        });
    });
}

/// Formats a Unix timestamp in milliseconds as `YYYY-MM-DD` without external date crates.
fn format_date_from_ms(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000) + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = (days - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

/// Builds the Phase 4 floating tablet UI (Library screen or Editor workspace).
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

        // 2. Sleek Minimalistic Top Toolbar (Primary Bar + Slim Contextual Strip)
        egui::Area::new(egui::Id::unique("top_toolbar"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(ctx, |ui| {
                top_frame.show(ui, |ui| {
                    ui.set_width((total_w_dp - 28.0).max(300.0));
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    ui.vertical(|ui| {
                        // Row 1: 3-zone Primary Bar (Nav/History | Core Tools Pill | Compact Actions)
                        let show_labels = total_w_dp >= 980.0;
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
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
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
                                },
                            );
                        });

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

                        // Row 2: Slim Contextual Active-Tool Strip ONLY
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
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
                                    if controller.pen_style.note_brush {
                                        ui.add(
                                            egui::Slider::new(
                                                &mut controller.note_brush_smoothing,
                                                0..=100,
                                            )
                                            .text("Smooth"),
                                        );
                                    } else {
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
                                    if controller.pen_style.note_brush {
                                        ui.add(
                                            egui::Slider::new(
                                                &mut controller.note_brush_smoothing,
                                                0..=100,
                                            )
                                            .text("Smooth"),
                                        );
                                    } else {
                                        ui.add(
                                            egui::Slider::new(&mut controller.smoothing, 0..=100)
                                                .text("Smooth"),
                                        );
                                    }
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
                                    if ui
                                        .selectable_label(
                                            controller.eraser_mode == EraserMode::Partial,
                                            "Partial",
                                        )
                                        .clicked()
                                    {
                                        controller.eraser_mode = EraserMode::Partial;
                                    }
                                    if ui
                                        .selectable_label(
                                            controller.eraser_mode == EraserMode::Whole,
                                            "Whole",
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
                                    if ui
                                        .selectable_label(
                                            controller.lasso_mode == LassoMode::Freeform,
                                            "Freeform",
                                        )
                                        .clicked()
                                    {
                                        controller.lasso_mode = LassoMode::Freeform;
                                    }
                                    if ui
                                        .selectable_label(
                                            controller.lasso_mode == LassoMode::Rectangular,
                                            "Box",
                                        )
                                        .clicked()
                                    {
                                        controller.lasso_mode = LassoMode::Rectangular;
                                    }
                                    ui.separator();
                                    let has_sel = controller.selection.is_some();
                                    if ui.add_enabled(has_sel, egui::Button::new("Cut")).clicked()
                                    {
                                        controller.lasso_cut();
                                    }
                                    if ui
                                        .add_enabled(has_sel, egui::Button::new("Copy"))
                                        .clicked()
                                    {
                                        controller.lasso_copy();
                                    }
                                    if ui
                                        .add_enabled(
                                            controller.clipboard.is_some(),
                                            egui::Button::new("Paste"),
                                        )
                                        .clicked()
                                    {
                                        controller.lasso_paste((20.0, 20.0));
                                    }
                                    if ui.add_enabled(has_sel, egui::Button::new("Dup")).clicked()
                                    {
                                        controller.lasso_duplicate();
                                    }
                                    if ui.add_enabled(has_sel, egui::Button::new("Del")).clicked()
                                    {
                                        controller.lasso_delete();
                                    }
                                    if ui
                                        .add_enabled(has_sel, egui::Button::new("Restyle Blue"))
                                        .clicked()
                                    {
                                        controller.lasso_restyle(Some(ColorRgba::BLUE), None);
                                    }
                                    if ui
                                        .add_enabled(has_sel, egui::Button::new("Group"))
                                        .clicked()
                                    {
                                        controller.lasso_toggle_group();
                                    }
                                    if split_enabled && has_sel {
                                        if ui.button("Copy Pane").clicked() {
                                            transfer_copy = true;
                                        }
                                        if ui.button("Move Pane").clicked() {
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
                                    if ui
                                        .selectable_label(
                                            controller.laser.color == LaserColor::Red,
                                            "Red",
                                        )
                                        .clicked()
                                    {
                                        controller.laser.color = LaserColor::Red;
                                    }
                                    if ui
                                        .selectable_label(
                                            controller.laser.color == LaserColor::Blue,
                                            "Blue",
                                        )
                                        .clicked()
                                    {
                                        controller.laser.color = LaserColor::Blue;
                                    }
                                }
                            }

                            if controller.document.obsidian_canvas {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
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
                                    },
                                );
                            }
                        });
                    });
                });
            });

        // Consolidated '+' Insert Popover (notes only; canvas uses Row 2 directly)
        if ui_state.show_insert_menu && !controller.document.obsidian_canvas {
            egui::Area::new(egui::Id::unique("insert_popover"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-110.0, 84.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    popover_frame.show(ui, |ui| {
                        ui.set_min_width(172.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if icon_menu_row(ui, Icon::Image, "Insert Image", false, dark).clicked()
                            {
                                ui_state.show_insert_menu = false;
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
            egui::Area::new(egui::Id::unique("more_popover"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 84.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    popover_frame.show(ui, |ui| {
                        ui.set_min_width(232.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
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
                            if icon_menu_row(
                                ui,
                                Icon::Moon,
                                "Dark Mode",
                                ui_state.dark_mode,
                                dark,
                            )
                            .clicked()
                            {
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

    // Paper & Color Popovers
    if ui_state.show_paper_menu {
        egui::Area::new(egui::Id::unique("paper_popover"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 84.0))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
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
        egui::Area::new(egui::Id::unique("color_picker_popover"))
            .anchor(egui::Align2::LEFT_CENTER, egui::vec2(96.0, 44.0))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.strong("Custom Ink Color");
                    let style = controller.current_draw_style_mut();
                    let [r, g, b, _] = style.color.to_rgba8();
                    let mut rgb = [r, g, b];
                    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                        let a = style.color.a;
                        style.color =
                            ColorRgba::from_rgba8(rgb[0], rgb[1], rgb[2], 255).with_alpha(a);
                        ui_state.hex_input = style.color.to_hex();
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
            .fixed_pos(egui::pos2(16.0, (loupe_top_dp - 36.0).max(130.0)))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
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
        let top_offset = 84.0_f32;
        let panel_w = 320.0_f32;
        let panel_h = (screen_h_dp - top_offset - 12.0).max(260.0);
        let rec_list_h = ((panel_h - 210.0) * 0.38).clamp(90.0, 260.0);
        let transcript_h = (panel_h - 210.0 - rec_list_h).max(100.0);

        egui::Area::new(egui::Id::unique("audio_replay_bar"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-8.0, top_offset))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(panel_w);
                    ui.set_min_height(panel_h);
                    ui.vertical(|ui| {
                        // Header bar
                        ui.horizontal(|ui| {
                            ui.strong("Audio & Transcript");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").clicked() {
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

                        // Transport controls
                        ui.horizontal_wrapped(|ui| {
                            let rec_btn_lbl = match ui_state.audio_recording_status {
                                RecordingStatus::Idle => "New Rec",
                                RecordingStatus::Recording | RecordingStatus::Paused => "Stop",
                            };
                            if ui
                                .selectable_label(
                                    ui_state.audio_recording_status != RecordingStatus::Idle,
                                    rec_btn_lbl,
                                )
                                .clicked()
                            {
                                ui_state.pending_audio_rec_toggle = true;
                            }
                            if ui_state.audio_recording_status != RecordingStatus::Idle {
                                let p_lbl = if ui_state.audio_recording_status == RecordingStatus::Paused {
                                    "Resume"
                                } else {
                                    "Pause Rec"
                                };
                                if ui.button(p_lbl).clicked() {
                                    ui_state.pending_audio_rec_pause = true;
                                }
                            }
                            let play_lbl = if ui_state.audio_playback_status == PlaybackStatus::Playing {
                                "Pause"
                            } else {
                                "Play"
                            };
                            if ui.button(play_lbl).clicked() {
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
                                    for (idx, rec) in
                                        controller.document.recordings.iter().enumerate()
                                    {
                                        let sel =
                                            ui_state.audio_selected_recording == Some(rec.id);
                                        let confirming =
                                            ui_state.confirm_delete_rec_id == Some(rec.id);
                                        ui.push_id(idx, |ui| {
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
                                                        }
                                                    }
                                                    slot => {
                                                        *slot = Some((idx, now_s, false));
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
                                                    }
                                                }
                                                slot => {
                                                    *slot = Some((p_idx, now_s, false));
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
                                                            }
                                                            suppressed = *fired;
                                                        }
                                                        slot => {
                                                            *slot = Some((idx, now_s, false));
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
                    });
                });
            });
    }

    // 6.5 PDF Import / Export & Share Modal
    if ui_state.show_export_dialog {
        egui::Area::new(egui::Id::unique("pdf_export_dialog"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 108.0))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(300.0);
                    ui.horizontal(|ui| {
                        ui.strong("PDF Import & Vector Export");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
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
                                .desired_width(170.0),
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
                        if ui.small_button("×").clicked() {
                            ui_state.pdf_status_toast = None;
                        }
                    });
                });
            });
    }

    // 7. Telemetry HUD
    if ui_state.show_hud {
        egui::Area::new(egui::Id::unique("spen_hud"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -64.0))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_min_width(250.0);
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
