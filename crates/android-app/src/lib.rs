pub mod input_queue;

#[cfg(target_os = "android")]
mod jni_bridge;

#[cfg(target_os = "android")]
mod android_runtime {
    use crate::input_queue;
    use crate::jni_bridge;
    use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
    use audio_sync::{AudioSyncEngine, PlaybackStatus, RecordingStatus};
    use core_model::{IdGenerator, NoteDocument};
    use ink_engine::{PointerAction, SplitWorkspace};
    use pdf_engine::{
        export_note_to_pdf, export_page_to_png, parse_pdf_page_dimensions, quantize_zoom_bucket,
        target_tile_pixels, PdfExportOptions, PdfRenderedTile, PdfTileCache, PdfTileKey,
    };
    use raw_window_handle::{
        AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
    };
    use renderer::{AppScreen, NotaphileRenderer, UiState};
    use std::collections::{HashMap, HashSet};
    use std::ops::RangeInclusive;
    use std::path::PathBuf;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    use storage::{LibraryStore, UserPreferences};

    fn capture_preferences(workspace: &SplitWorkspace, ui: &UiState) -> UserPreferences {
        let c = &workspace.primary;
        UserPreferences {
            recent_colors: ui.recent_colors.clone(),
            favorite_colors: ui.favorite_colors.to_vec(),
            favorite_sizes: ui.favorite_sizes.to_vec(),
            note_brush_smoothing: c.note_brush_smoothing,
            note_brush_width_pt: c.note_brush_width_pt,
            smoothing: c.smoothing,
            last_art_brush: c.last_art_brush,
            art_brush_widths: c.art_brush_widths,
            art_brush_smoothings: c.art_brush_smoothings,
            pen_style: c.pen_style,
            pencil_style: c.pencil_style,
            highlighter_style: c.highlighter_style,
            pressure_curve: c.pressure_curve,
            auto_shape_enabled: c.auto_shape_enabled,
            stylus_only_drawing: c.palm_rejection.config.stylus_only_drawing,
            two_finger_undo_enabled: c.two_finger_undo_enabled,
            dark_mode: ui.dark_mode,
            image_aspect_locked: ui.image_aspect_locked,
            eraser_mode: c.eraser_mode,
            eraser_radius_pt: c.eraser_radius_pt,
        }
    }

    fn apply_preferences(prefs: &UserPreferences, workspace: &mut SplitWorkspace, ui: &mut UiState) {
        if !prefs.recent_colors.is_empty() {
            ui.recent_colors = prefs.recent_colors.clone();
        }
        if prefs.favorite_colors.len() >= 3 {
            ui.favorite_colors = [
                prefs.favorite_colors[0],
                prefs.favorite_colors[1],
                prefs.favorite_colors[2],
            ];
        }
        if prefs.favorite_sizes.len() == 4 {
            ui.favorite_sizes = [
                prefs.favorite_sizes[0],
                prefs.favorite_sizes[1],
                prefs.favorite_sizes[2],
                prefs.favorite_sizes[3],
            ];
        }
        ui.dark_mode = prefs.dark_mode;
        ui.image_aspect_locked = prefs.image_aspect_locked;
        for c in [&mut workspace.primary, &mut workspace.secondary] {
            c.note_brush_smoothing = prefs.note_brush_smoothing;
            c.note_brush_width_pt = prefs.note_brush_width_pt;
            c.smoothing = prefs.smoothing;
            c.last_art_brush = prefs.last_art_brush;
            c.art_brush_widths = prefs.art_brush_widths;
            c.art_brush_smoothings = prefs.art_brush_smoothings;
            c.pen_style = prefs.pen_style;
            c.pencil_style = prefs.pencil_style;
            c.highlighter_style = prefs.highlighter_style;
            c.pressure_curve = prefs.pressure_curve;
            c.auto_shape_enabled = prefs.auto_shape_enabled;
            c.palm_rejection.config.stylus_only_drawing = prefs.stylus_only_drawing;
            c.two_finger_undo_enabled = prefs.two_finger_undo_enabled;
            c.eraser_mode = prefs.eraser_mode;
            c.eraser_radius_pt = prefs.eraser_radius_pt;
        }
    }

    fn sanitize_filename(raw: &str) -> String {
        let mut s: String = raw
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if s.is_empty() {
            s = "Notaphile_Export".to_string();
        }
        s
    }

    fn load_doc_pdf_blobs(doc: &NoteDocument, store: &LibraryStore) -> HashMap<String, Vec<u8>> {
        let mut blobs = HashMap::new();
        for pdf_id in doc.referenced_pdf_ids() {
            if let Ok(bytes) = store.load_pdf_blob(&pdf_id) {
                blobs.insert(pdf_id, bytes);
            }
        }
        blobs
    }

    fn build_export_payload(
        doc: &NoteDocument,
        current_page_idx: usize,
        store: &LibraryStore,
        pdf_cache: &mut PdfTileCache,
        is_png: bool,
        page_range: Option<RangeInclusive<usize>>,
    ) -> Result<(String, &'static str, Vec<u8>), String> {
        let base = sanitize_filename(&doc.title);
        if is_png {
            let p_idx = page_range
                .map(|r| *r.start())
                .unwrap_or(current_page_idx)
                .min(doc.pages.len().saturating_sub(1));
            let bg_tile = doc.pages.get(p_idx).and_then(|page| {
                page.pdf_background.as_ref().and_then(|bg| {
                    pdf_cache
                        .get_best_match(&bg.pdf_id, bg.page_index, 200)
                        .map(|(_, t)| t.clone())
                })
            });
            let png = export_page_to_png(doc, p_idx, 2.0, bg_tile.as_ref())?;
            Ok((format!("{base}_p{}.png", p_idx + 1), "image/png", png))
        } else {
            let blobs = load_doc_pdf_blobs(doc, store);
            let pdf = export_note_to_pdf(
                doc,
                &blobs,
                &PdfExportOptions {
                    page_range,
                    include_paper_template: true,
                },
            )?;
            Ok((format!("{base}.pdf"), "application/pdf", pdf))
        }
    }

    fn reseed_id_gen(doc: &NoteDocument, store: &LibraryStore) -> IdGenerator {
        IdGenerator::new(doc.max_element_id().max(store.max_note_id()) + 1)
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_audio_before_switch(
        app: &AndroidApp,
        audio_engine: &mut audio_sync::AudioSyncEngine,
        audio_dir: &std::path::Path,
        active_transcript: &mut Vec<core_model::TranscriptSegment>,
        workspace: &mut SplitWorkspace,
        r: &mut NotaphileRenderer,
        store: &LibraryStore,
        primary_note_purged: bool,
        context: &str,
    ) {
        if audio_engine.rec_status != RecordingStatus::Idle {
            jni_bridge::stop_live_stt(app);
            if let Ok(Some(mut meta)) = audio_engine.stop_recording(audio_dir) {
                meta.transcript = std::mem::take(active_transcript);
                r.ui_state.audio_live_segments.clear();
                r.ui_state.audio_live_partial_transcript.clear();
                workspace.primary.document.recordings.push(meta);
            }
        }
        audio_engine.stop();
        if !primary_note_purged {
            if let Err(err) = store.save_note(&workspace.primary.document, None, now_ms()) {
                log::error!("save_note before {context} failed: {err}");
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn load_into_primary_workspace(
        doc: NoteDocument,
        workspace: &mut SplitWorkspace,
        store: &LibraryStore,
        needs_autosave: &mut bool,
        primary_note_purged: &mut bool,
        last_saved_rev: &mut u64,
        last_saved_pages_len: &mut usize,
    ) {
        let is_obsidian = doc.obsidian_canvas;
        let is_infinite = doc.infinite_canvas;
        workspace.primary.id_gen = reseed_id_gen(&doc, store);
        workspace.primary.document = doc;
        workspace.primary.undo_stack.clear();
        workspace.primary.dirty_strokes = true;
        workspace.primary.selection = None;
        workspace.primary.selected_canvas_node = None;
        workspace.primary.selected_canvas_edge = None;
        workspace.primary.current_page_idx = 0;
        *needs_autosave = false;
        *primary_note_purged = false;
        *last_saved_rev = workspace.primary.undo_stack.revision();
        *last_saved_pages_len = workspace.primary.document.pages.len();
        if is_obsidian {
            workspace.primary.fit_canvas_bounds();
        } else if is_infinite {
            workspace.primary.viewport.zoom = 1.0;
            workspace.primary.viewport.camera_x = -80.0;
            workspace.primary.viewport.camera_y = -60.0;
        } else {
            let w = workspace.primary.document.max_page_width_pt();
            workspace.primary.viewport.fit_page_width(w, 36.0);
        }
    }

    fn now_ms() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn refresh_library_cache(store: &LibraryStore, r: &mut NotaphileRenderer) {
        if let Ok(divs) = store.list_dividers() {
            r.ui_state.cached_dividers = divs;
        }
        if let Ok(subjs) = store.list_subjects() {
            r.ui_state.cached_subjects = subjs;
        }
        if let Ok(notes) = store.query_notes(
            r.ui_state.library_filter,
            r.ui_state.library_sort,
            &r.ui_state.search_query,
        ) {
            r.ui_state.cached_thumbs.clear();
            for n in &notes {
                if let Some(t) = store.load_thumbnail(n.note_id) {
                    r.ui_state.cached_thumbs.insert(n.note_id, t);
                }
            }
            r.ui_state.cached_notes = notes;
        }
        if let Ok(all_notes) =
            store.query_notes(storage::LibraryFilter::AllNotes, storage::SortOrder::ModifiedDesc, "")
        {
            for n in &all_notes {
                if !r.ui_state.cached_thumbs.contains_key(&n.note_id) {
                    if let Some(t) = store.load_thumbnail(n.note_id) {
                        r.ui_state.cached_thumbs.insert(n.note_id, t);
                    }
                }
            }
            r.ui_state.cached_all_notes = all_notes;
        }
        r.ui_state.library_needs_refresh = false;
    }

    #[no_mangle]
    pub fn android_main(app: AndroidApp) {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("Notaphile"),
        );
        log::info!("Notaphile android_main started");

        let data_dir: PathBuf = app
            .internal_data_path()
            .unwrap_or_else(|| PathBuf::from("/data/local/tmp/notaphile"));
        let audio_dir = data_dir.join("audio");
        let mut audio_engine = AudioSyncEngine::new();
        let mut active_transcript: Vec<core_model::TranscriptSegment> = Vec::new();
        let mut active_stt_segment_start_ms: Option<u64> = None;
        let mut last_stt_push = Instant::now();
        let store = match LibraryStore::open(&data_dir) {
            Ok(s) => {
                let _ = s.purge_expired_trash(now_ms());
                Some(s)
            }
            Err(err) => {
                log::error!("Failed to open LibraryStore at {:?}: {err}", data_dir);
                None
            }
        };

        let queue = input_queue::global();
        let mut workspace = SplitWorkspace::new(2800.0, 1752.0, queue.density());

        let mut loaded_existing_note = false;
        if let Some(ref s) = store {
            if let Ok(existing) = s.query_notes(
                storage::LibraryFilter::AllNotes,
                storage::SortOrder::ModifiedDesc,
                "",
            ) {
                if let Some(first) = existing.first() {
                    if let Ok(doc) = s.load_note(first.note_id) {
                        workspace.primary.id_gen = reseed_id_gen(&doc, s);
                        workspace.primary.document = doc;
                        workspace.primary.dirty_strokes = true;
                        loaded_existing_note = true;
                    }
                }
            }
        }

        let mut renderer: Option<NotaphileRenderer> = None;
        let mut resumed = false;
        let mut first_fit_done = false;
        let mut ui_captured_pointers: HashSet<i32> = HashSet::new();
        let mut active_finger_downs: std::collections::HashMap<i32, ink_engine::MotionSample> =
            std::collections::HashMap::new();
        let mut last_frame = Instant::now();
        let mut last_sample_instant = Instant::now();
        let mut last_edit_instant = Instant::now();
        let mut last_saved_rev = workspace.primary.undo_stack.revision();
        let mut last_saved_pages_len = workspace.primary.document.pages.len();
        let mut needs_autosave = false;
        let mut primary_note_purged = false;
        let mut pdf_tile_cache = PdfTileCache::new(128 * 1024 * 1024);
        let mut pending_pdf_import_append = false;
        let mut viewport_w = 2800.0_f32;
        let mut viewport_h = 1752.0_f32;
        let mut ime_visible = false;
        let mut prev_ime_text = String::new();
        let mut last_screen = AppScreen::Editor;
        let mut loaded_prefs_once = false;
        let mut saved_prefs_snapshot: Option<UserPreferences> = None;
        let mut last_prefs_save = Instant::now();

        loop {
            let is_active = last_sample_instant.elapsed() < Duration::from_millis(500)
                || workspace.primary.has_active_interaction()
                || workspace.secondary.has_active_interaction()
                || audio_engine.rec_status == RecordingStatus::Recording
                || audio_engine.playback_status == PlaybackStatus::Playing
                || !ui_captured_pointers.is_empty();

            let poll_timeout = if renderer.is_some() && resumed {
                if is_active {
                    Some(Duration::ZERO)
                } else {
                    Some(Duration::from_millis(33))
                }
            } else {
                Some(Duration::from_millis(100))
            };

            let mut should_quit = false;
            app.poll_events(poll_timeout, |event| match event {
                PollEvent::Main(main_event) => match main_event {
                    MainEvent::InitWindow { .. } => {
                        if let Some(native_window) = app.native_window() {
                            let width = native_window.width().max(1) as u32;
                            let height = native_window.height().max(1) as u32;
                            let density = queue.density();
                            viewport_w = width as f32;
                            viewport_h = height as f32;

                            workspace.set_viewport_size(viewport_w, viewport_h, density);
                            if !first_fit_done {
                                let w = workspace.primary.document.max_page_width_pt();
                                workspace.primary.viewport.fit_page_width(w, 36.0);
                                let w2 = workspace.secondary.document.max_page_width_pt();
                                workspace.secondary.viewport.fit_page_width(w2, 36.0);
                                first_fit_done = true;
                            }

                            let raw_display =
                                RawDisplayHandle::Android(AndroidDisplayHandle::new());
                            let raw_window = RawWindowHandle::AndroidNdk(
                                AndroidNdkWindowHandle::new(native_window.ptr().cast()),
                            );
                            match unsafe {
                                NotaphileRenderer::new_with_raw_handles(
                                    raw_display,
                                    raw_window,
                                    width,
                                    height,
                                    density,
                                )
                            } {
                                Ok(mut r) => {
                                    if let Some(ref s) = store {
                                        refresh_library_cache(s, &mut r);
                                        if !loaded_prefs_once {
                                            if !loaded_existing_note {
                                                r.ui_state.screen = AppScreen::Library;
                                            }
                                            if let Some(prefs) = s.load_preferences() {
                                                apply_preferences(&prefs, &mut workspace, &mut r.ui_state);
                                                saved_prefs_snapshot = Some(prefs);
                                            }
                                            loaded_prefs_once = true;
                                        } else if let Some(ref prefs) = saved_prefs_snapshot {
                                            apply_preferences(prefs, &mut workspace, &mut r.ui_state);
                                        }
                                    }
                                    workspace.primary.dirty_strokes = true;
                                    workspace.secondary.dirty_strokes = true;
                                    workspace.primary.gestures.reset();
                                    workspace.secondary.gestures.reset();
                                    workspace.primary.palm_rejection.hover.active = false;
                                    workspace.secondary.palm_rejection.hover.active = false;
                                    renderer = Some(r);
                                }
                                Err(err) => {
                                    log::error!("Failed to initialize NotaphileRenderer: {err}");
                                }
                            }
                        }
                    }
                    MainEvent::TerminateWindow { .. } => {
                        renderer = None;
                        ui_captured_pointers.clear();
                    }
                    MainEvent::WindowResized { .. } | MainEvent::ConfigChanged { .. } => {
                        if let Some(native_window) = app.native_window() {
                            let width = native_window.width().max(1) as u32;
                            let height = native_window.height().max(1) as u32;
                            let density = queue.density();
                            viewport_w = width as f32;
                            viewport_h = height as f32;
                            workspace.set_viewport_size(viewport_w, viewport_h, density);
                            if let Some(r) = &mut renderer {
                                r.set_density(density);
                                r.resize(width, height);
                            }
                        }
                    }
                    MainEvent::Resume { .. } => {
                        resumed = true;
                        last_frame = Instant::now();
                    }
                    MainEvent::Pause { .. } => {
                        resumed = false;
                        if audio_engine.rec_status != RecordingStatus::Idle {
                            jni_bridge::stop_live_stt(&app);
                            if let Ok(Some(mut meta)) = audio_engine.stop_recording(&audio_dir) {
                                if let Some(ref mut r) = renderer {
                                    if !r.ui_state.audio_live_partial_transcript.is_empty() {
                                        let end_ms = meta.duration_ms;
                                        let start_ms = active_stt_segment_start_ms
                                            .take()
                                            .unwrap_or_else(|| end_ms.saturating_sub(2000));
                                        active_transcript.push(core_model::TranscriptSegment {
                                            start_ms,
                                            end_ms,
                                            text: std::mem::take(
                                                &mut r.ui_state.audio_live_partial_transcript,
                                            ),
                                        });
                                    }
                                    r.ui_state.audio_live_segments.clear();
                                }
                                meta.transcript = std::mem::take(&mut active_transcript);
                                workspace.primary.document.recordings.push(meta);
                            }
                        }
                        if let Some(ref s) = store {
                            if !primary_note_purged {
                                if let Err(err) =
                                    s.save_note(&workspace.primary.document, None, now_ms())
                                {
                                    log::error!("Pause save_note (primary) failed: {err}");
                                }
                            }
                            if workspace.split_enabled {
                                if let Err(err) =
                                    s.save_note(&workspace.secondary.document, None, now_ms())
                                {
                                    log::error!("Pause save_note (secondary) failed: {err}");
                                }
                            }
                            needs_autosave = false;
                            if let Some(ref r) = renderer {
                                let prefs = capture_preferences(&workspace, &r.ui_state);
                                let _ = s.save_preferences(&prefs);
                                saved_prefs_snapshot = Some(prefs);
                            }
                        }
                    }
                    MainEvent::Destroy => {
                        if audio_engine.rec_status != RecordingStatus::Idle {
                            jni_bridge::stop_live_stt(&app);
                            if let Ok(Some(mut meta)) = audio_engine.stop_recording(&audio_dir) {
                                if let Some(ref mut r) = renderer {
                                    if !r.ui_state.audio_live_partial_transcript.is_empty() {
                                        let end_ms = meta.duration_ms;
                                        let start_ms = active_stt_segment_start_ms
                                            .take()
                                            .unwrap_or_else(|| end_ms.saturating_sub(2000));
                                        active_transcript.push(core_model::TranscriptSegment {
                                            start_ms,
                                            end_ms,
                                            text: std::mem::take(
                                                &mut r.ui_state.audio_live_partial_transcript,
                                            ),
                                        });
                                    }
                                    r.ui_state.audio_live_segments.clear();
                                }
                                meta.transcript = std::mem::take(&mut active_transcript);
                                workspace.primary.document.recordings.push(meta);
                            }
                        }
                        if let Some(ref s) = store {
                            if !primary_note_purged {
                                if let Err(err) =
                                    s.save_note(&workspace.primary.document, None, now_ms())
                                {
                                    log::error!("Destroy save_note (primary) failed: {err}");
                                }
                            }
                            if workspace.split_enabled {
                                if let Err(err) =
                                    s.save_note(&workspace.secondary.document, None, now_ms())
                                {
                                    log::error!("Destroy save_note (secondary) failed: {err}");
                                }
                            }
                            if let Some(ref r) = renderer {
                                let prefs = capture_preferences(&workspace, &r.ui_state);
                                let _ = s.save_preferences(&prefs);
                            } else if let Some(ref prefs) = saved_prefs_snapshot {
                                let _ = s.save_preferences(prefs);
                            }
                        }
                        should_quit = true;
                    }
                    _ => {}
                },
                PollEvent::Wake | PollEvent::Timeout => {}
                _ => {}
            });

            if should_quit {
                break;
            }

            if ime_visible {
                if let Some(r) = &mut renderer {
                    let state = app.text_input_state();
                    if state.text != prev_ime_text {
                        let common_chars = prev_ime_text
                            .chars()
                            .zip(state.text.chars())
                            .take_while(|(a, b)| a == b)
                            .count();
                        let del_count = prev_ime_text.chars().count().saturating_sub(common_chars);
                        for _ in 0..del_count {
                            r.push_egui_event(renderer::egui::Event::Key {
                                key: renderer::egui::Key::Backspace,
                                physical_key: None,
                                pressed: true,
                                repeat: false,
                                modifiers: renderer::egui::Modifiers::NONE,
                            });
                            r.push_egui_event(renderer::egui::Event::Key {
                                key: renderer::egui::Key::Backspace,
                                physical_key: None,
                                pressed: false,
                                repeat: false,
                                modifiers: renderer::egui::Modifiers::NONE,
                            });
                        }
                        let added: String = state.text.chars().skip(common_chars).collect();
                        if !added.is_empty() {
                            let mut chunk = String::new();
                            for ch in added.chars() {
                                if ch == '\r' {
                                    continue;
                                }
                                if ch == '\n' {
                                    if !chunk.is_empty() {
                                        r.push_egui_event(renderer::egui::Event::Text(
                                            std::mem::take(&mut chunk),
                                        ));
                                    }
                                    r.push_egui_event(renderer::egui::Event::Key {
                                        key: renderer::egui::Key::Enter,
                                        physical_key: None,
                                        pressed: true,
                                        repeat: false,
                                        modifiers: renderer::egui::Modifiers::NONE,
                                    });
                                    r.push_egui_event(renderer::egui::Event::Key {
                                        key: renderer::egui::Key::Enter,
                                        physical_key: None,
                                        pressed: false,
                                        repeat: false,
                                        modifiers: renderer::egui::Modifiers::NONE,
                                    });
                                } else {
                                    chunk.push(ch);
                                }
                            }
                            if !chunk.is_empty() {
                                r.push_egui_event(renderer::egui::Event::Text(chunk));
                            }
                        }
                        prev_ime_text = state.text;
                    }
                }
            }

            if let Ok(mut iter) = app.input_events_iter() {
                while iter.next(|ev| {
                    if let android_activity::input::InputEvent::KeyEvent(key_ev) = ev {
                        if let Some(r) = &mut renderer {
                            if r.wants_keyboard_input() {
                                use android_activity::input::{KeyAction, Keycode};
                                use renderer::egui::{Event, Key, Modifiers};
                                let pressed = matches!(
                                    key_ev.action(),
                                    KeyAction::Down | KeyAction::Multiple
                                );
                                let mapped = match key_ev.key_code() {
                                    Keycode::Del => Some(Key::Backspace),
                                    Keycode::ForwardDel => Some(Key::Delete),
                                    Keycode::Enter | Keycode::NumpadEnter => Some(Key::Enter),
                                    Keycode::Tab => Some(Key::Tab),
                                    Keycode::Escape => Some(Key::Escape),
                                    Keycode::DpadLeft => Some(Key::ArrowLeft),
                                    Keycode::DpadRight => Some(Key::ArrowRight),
                                    Keycode::DpadUp => Some(Key::ArrowUp),
                                    Keycode::DpadDown => Some(Key::ArrowDown),
                                    _ => None,
                                };
                                if let Some(k) = mapped {
                                    r.push_egui_event(Event::Key {
                                        key: k,
                                        physical_key: None,
                                        pressed,
                                        repeat: key_ev.repeat_count() > 0,
                                        modifiers: Modifiers::NONE,
                                    });
                                    return InputStatus::Handled;
                                }
                            }
                        }
                    }
                    InputStatus::Unhandled
                }) {}
            }

            for picked in queue.drain_picked_images() {
                let active = workspace.active_mut();
                let p_idx = active
                    .current_page_idx
                    .min(active.document.pages.len().saturating_sub(1));
                active.insert_image_rgba_animated(
                    p_idx,
                    90.0,
                    120.0,
                    220.0,
                    picked.width_px,
                    picked.height_px,
                    picked.rgba_pixels,
                    picked.first_frame_delay_ms,
                    picked.anim_frames,
                );
            }

            let samples = queue.drain_all();
            if !samples.is_empty() {
                last_sample_instant = Instant::now();
                let density = queue.density();
                workspace.set_viewport_size(viewport_w, viewport_h, density);
                for sample in samples {
                    if let Some(r) = &mut renderer {
                        r.set_density(density);
                        let in_library = r.ui_state.screen == AppScreen::Library;
                        match sample.action {
                            PointerAction::HoverEnter
                            | PointerAction::HoverMove
                            | PointerAction::HoverExit => {
                                r.push_egui_pointer_event(&sample);
                                if !in_library {
                                    workspace.route_sample(sample, viewport_w, viewport_h);
                                }
                            }
                            PointerAction::Down | PointerAction::PointerDown => {
                                let is_finger = !sample.tool_type.is_stylus()
                                    && sample.tool_type != ink_engine::ToolType::Mouse;
                                if sample.action == PointerAction::Down {
                                    if is_finger {
                                        // ACTION_DOWN means no other pointers are active; clear any
                                        // stale finger IDs whose Up/Cancel was dropped by the OS.
                                        active_finger_downs.clear();
                                        ui_captured_pointers.clear();
                                    } else if !active_finger_downs.is_empty() {
                                        active_finger_downs.clear();
                                        ui_captured_pointers.clear();
                                    }
                                }
                                if !in_library && is_finger {
                                    active_finger_downs.insert(sample.pointer_id, sample);
                                    if active_finger_downs.len() >= 2 {
                                        // Release any finger previously captured by a canvas card
                                        // so two-finger pinch-to-zoom works directly on cards.
                                        let captured: Vec<i32> = active_finger_downs
                                            .keys()
                                            .copied()
                                            .filter(|id| ui_captured_pointers.remove(id))
                                            .collect();
                                        for id in captured {
                                            if let Some(prev) = active_finger_downs.get(&id) {
                                                let mut cancel = *prev;
                                                cancel.action = PointerAction::Cancel;
                                                r.push_egui_pointer_event(&cancel);
                                                workspace.route_sample(
                                                    *prev,
                                                    viewport_w,
                                                    viewport_h,
                                                );
                                            }
                                        }
                                        workspace.route_sample(sample, viewport_w, viewport_h);
                                        continue;
                                    }
                                }
                                if in_library || r.hit_test_ui(sample.x_px, sample.y_px) {
                                    ui_captured_pointers.insert(sample.pointer_id);
                                    r.push_egui_pointer_event(&sample);
                                } else {
                                    if r.wants_keyboard_input() {
                                        r.clear_text_focus();
                                    }
                                    workspace.route_sample(sample, viewport_w, viewport_h);
                                }
                            }
                            PointerAction::Move => {
                                if !in_library && active_finger_downs.contains_key(&sample.pointer_id) {
                                    active_finger_downs.insert(sample.pointer_id, sample);
                                }
                                if in_library || ui_captured_pointers.contains(&sample.pointer_id) {
                                    r.push_egui_pointer_event(&sample);
                                } else {
                                    workspace.route_sample(sample, viewport_w, viewport_h);
                                }
                            }
                            PointerAction::Up
                            | PointerAction::PointerUp
                            | PointerAction::Cancel => {
                                if sample.action == PointerAction::Cancel {
                                    active_finger_downs.clear();
                                    let was_ui = !ui_captured_pointers.is_empty() || in_library;
                                    ui_captured_pointers.clear();
                                    if was_ui {
                                        r.push_egui_pointer_event(&sample);
                                    } else {
                                        workspace.route_sample(sample, viewport_w, viewport_h);
                                    }
                                } else {
                                    active_finger_downs.remove(&sample.pointer_id);
                                    if ui_captured_pointers.remove(&sample.pointer_id) || in_library
                                    {
                                        r.push_egui_pointer_event(&sample);
                                    } else {
                                        workspace.route_sample(sample, viewport_w, viewport_h);
                                    }
                                }
                            }
                        }
                    } else {
                        workspace.route_sample(sample, viewport_w, viewport_h);
                    }
                }
            }

            // Detect edits for debounced autosave (using monotonic UndoStack revision)
            let cur_rev = workspace.primary.undo_stack.revision();
            let cur_pages = workspace.primary.document.pages.len();
            if !primary_note_purged && (cur_rev != last_saved_rev || cur_pages != last_saved_pages_len)
            {
                last_saved_rev = cur_rev;
                last_saved_pages_len = cur_pages;
                last_edit_instant = Instant::now();
                needs_autosave = true;
                if let Some(r) = &mut renderer {
                    r.ui_state.autosave_status = "Saving...".to_string();
                }
            }

            if resumed {
                workspace.primary.active_audio_timestamp =
                    audio_engine.current_recording_timestamp();
                workspace.secondary.active_audio_timestamp =
                    audio_engine.current_recording_timestamp();

                if let Some(seek_ts) = workspace.primary.pending_audio_seek.take() {
                    if audio_engine.loaded_rec_id != Some(seek_ts.recording_id) {
                        if let Some(meta) = workspace
                            .primary
                            .document
                            .recordings
                            .iter()
                            .find(|m| m.id == seek_ts.recording_id)
                            .cloned()
                        {
                            if let Err(err) = audio_engine.load_recording(&audio_dir, &meta) {
                                log::error!(
                                    "Failed to load recording {:?} ({}): {err}",
                                    meta.id,
                                    meta.file_name
                                );
                            }
                        }
                    }
                    audio_engine.seek_ms(seek_ts.timestamp_ms);
                    let _ = audio_engine.play();
                }

                workspace.tick_since_last_event(last_sample_instant.elapsed().as_micros() as u64);
                let now = Instant::now();
                let dt = (now - last_frame).as_secs_f32();
                last_frame = now;
                audio_engine.tick(dt);

                if let Some(r) = &mut renderer {
                    // Stream Oboe microphone audio directly into SpeechRecognizer pipe (API 33+)
                    // so both recording and live STT share the single microphone stream without muting.
                    if audio_engine.rec_status == RecordingStatus::Recording
                        && last_stt_push.elapsed() >= Duration::from_millis(100)
                    {
                        last_stt_push = Instant::now();
                        let pcm16 = audio_engine.drain_stt_pcm16_16k();
                        if !pcm16.is_empty() {
                            jni_bridge::push_stt_pcm_chunk(&app, &pcm16);
                        }
                    }

                    // Drain live speech-to-text events while recording
                    for ev in queue.drain_transcript_events() {
                        if audio_engine.rec_status == RecordingStatus::Recording {
                            let cur_ms = audio_engine.current_recording_ms();
                            if ev.is_final {
                                let start_ms = active_stt_segment_start_ms
                                    .take()
                                    .unwrap_or_else(|| cur_ms.saturating_sub(2500));
                                let seg = core_model::TranscriptSegment {
                                    start_ms,
                                    end_ms: cur_ms.max(start_ms + 500),
                                    text: ev.text,
                                };
                                active_transcript.push(seg.clone());
                                r.ui_state.audio_live_segments.push(seg);
                                r.ui_state.audio_live_partial_transcript.clear();
                            } else {
                                // If the recognizer reset to a new utterance without firing onResults,
                                // commit the previous partial so earlier sentences are never lost.
                                let prev = r.ui_state.audio_live_partial_transcript.trim();
                                let prev_lower = prev.to_lowercase();
                                let cur_lower = ev.text.trim().to_lowercase();
                                let is_continuation = prev.is_empty()
                                    || cur_lower.starts_with(&prev_lower)
                                    || prev_lower.starts_with(&cur_lower)
                                    || prev_lower
                                        .split_whitespace()
                                        .next()
                                        .zip(cur_lower.split_whitespace().next())
                                        .map(|(a, b)| a == b)
                                        .unwrap_or(false);
                                if !is_continuation && prev.len() >= 4 {
                                    let start_ms = active_stt_segment_start_ms
                                        .take()
                                        .unwrap_or_else(|| cur_ms.saturating_sub(2500));
                                    let seg = core_model::TranscriptSegment {
                                        start_ms,
                                        end_ms: cur_ms.max(start_ms + 500),
                                        text: prev.to_string(),
                                    };
                                    active_transcript.push(seg.clone());
                                    r.ui_state.audio_live_segments.push(seg);
                                }
                                if active_stt_segment_start_ms.is_none() {
                                    active_stt_segment_start_ms = Some(cur_ms);
                                }
                                r.ui_state.audio_live_partial_transcript = ev.text;
                            }
                        }
                    }

                    // Process Audio UI actions
                    if r.ui_state.pending_audio_rec_toggle {
                        r.ui_state.pending_audio_rec_toggle = false;
                        if audio_engine.rec_status == RecordingStatus::Idle {
                            if jni_bridge::ensure_audio_permission(&app) {
                                let max_existing_rec = workspace
                                    .primary
                                    .document
                                    .recordings
                                    .iter()
                                    .map(|m| m.id.0)
                                    .max()
                                    .unwrap_or(0);
                                let next_raw = workspace
                                    .primary
                                    .id_gen
                                    .next_recording_id()
                                    .0
                                    .max(max_existing_rec + 1);
                                let rec_id = core_model::RecordingId(next_raw);
                                let idx = workspace.primary.document.recordings.len() + 1;
                                active_transcript.clear();
                                active_stt_segment_start_ms = None;
                                r.ui_state.audio_live_partial_transcript.clear();
                                r.ui_state.audio_live_segments.clear();
                                if let Err(err) =
                                    audio_engine.start_recording(rec_id, format!("Rec {idx}"))
                                {
                                    log::error!("Audio recording start failed: {err}");
                                } else {
                                    jni_bridge::start_live_stt(&app);
                                }
                            }
                        } else {
                            jni_bridge::stop_live_stt(&app);
                            if let Ok(Some(mut meta)) = audio_engine.stop_recording(&audio_dir) {
                                if !r.ui_state.audio_live_partial_transcript.is_empty() {
                                    let end_ms = meta.duration_ms;
                                    let start_ms = active_stt_segment_start_ms
                                        .take()
                                        .unwrap_or_else(|| end_ms.saturating_sub(2000));
                                    active_transcript.push(core_model::TranscriptSegment {
                                        start_ms,
                                        end_ms,
                                        text: std::mem::take(
                                            &mut r.ui_state.audio_live_partial_transcript,
                                        ),
                                    });
                                }
                                meta.transcript = std::mem::take(&mut active_transcript);
                                r.ui_state.audio_live_segments.clear();
                                workspace.primary.document.recordings.push(meta);
                                needs_autosave = true;
                            }
                        }
                    }
                    if r.ui_state.pending_audio_rec_pause {
                        r.ui_state.pending_audio_rec_pause = false;
                        match audio_engine.rec_status {
                            RecordingStatus::Recording => {
                                audio_engine.pause_recording();
                                jni_bridge::stop_live_stt(&app);
                            }
                            RecordingStatus::Paused => {
                                audio_engine.resume_recording();
                                jni_bridge::start_live_stt(&app);
                            }
                            RecordingStatus::Idle => {}
                        }
                    }
                    if r.ui_state.pending_audio_play_toggle {
                        r.ui_state.pending_audio_play_toggle = false;
                        if audio_engine.playback_status == PlaybackStatus::Playing {
                            audio_engine.pause();
                        } else {
                            if audio_engine.loaded_rec_id.is_none() {
                                if let Some(first) =
                                    workspace.primary.document.recordings.first().cloned()
                                {
                                    let _ = audio_engine.load_recording(&audio_dir, &first);
                                }
                            }
                            let _ = audio_engine.play();
                        }
                    }
                    if let Some(delta) = r.ui_state.pending_audio_skip_ms.take() {
                        audio_engine.skip_delta_ms(delta);
                    }
                    if let Some(seek_ms) = r.ui_state.pending_audio_seek_ms.take() {
                        audio_engine.seek_ms(seek_ms);
                    }
                    if r.ui_state.pending_audio_cycle_speed {
                        r.ui_state.pending_audio_cycle_speed = false;
                        audio_engine.cycle_speed();
                    }
                    if let Some(txt) = r.ui_state.pending_copy_text.take() {
                        jni_bridge::copy_text_to_clipboard(&app, &txt);
                    }
                    if let Some(rec_id) = r.ui_state.pending_audio_select_rec.take() {
                        if let Some(meta) = workspace
                            .primary
                            .document
                            .recordings
                            .iter()
                            .find(|m| m.id == rec_id)
                            .cloned()
                        {
                            if let Err(err) = audio_engine.load_recording(&audio_dir, &meta) {
                                log::error!(
                                    "Failed to load recording {:?} ({}): {err}",
                                    meta.id,
                                    meta.file_name
                                );
                            }
                        }
                    }
                    if let Some(del_id) = r.ui_state.pending_audio_delete_rec.take() {
                        if let Some(pos) = workspace
                            .primary
                            .document
                            .recordings
                            .iter()
                            .position(|m| m.id == del_id)
                        {
                            let removed = workspace.primary.document.recordings.remove(pos);
                            let _ = std::fs::remove_file(audio_dir.join(&removed.file_name));
                            if audio_engine.loaded_rec_id == Some(del_id) {
                                audio_engine.pause();
                                audio_engine.loaded_rec_id = None;
                                audio_engine.loaded_duration_ms = 0;
                                audio_engine.loaded_peaks.clear();
                                if let Some(next_meta) =
                                    workspace.primary.document.recordings.first().cloned()
                                {
                                    let _ = audio_engine.load_recording(&audio_dir, &next_meta);
                                }
                            }
                            needs_autosave = true;
                        }
                    }

                    r.ui_state.audio_recording_status = audio_engine.rec_status;
                    r.ui_state.audio_playback_status = audio_engine.playback_status;
                    r.ui_state.audio_recording_ms = audio_engine.current_recording_ms();
                    r.ui_state.audio_playhead_ms = audio_engine.current_playhead_ms();
                    r.ui_state.audio_duration_ms = audio_engine.loaded_duration_ms;
                    r.ui_state.audio_speed = audio_engine.speed();
                    r.ui_state.audio_selected_recording = audio_engine.loaded_rec_id;
                    if r.ui_state.audio_waveform_peaks != audio_engine.loaded_peaks {
                        r.ui_state.audio_waveform_peaks = audio_engine.loaded_peaks.clone();
                    }

                    if let Some(ref s) = store {
                        if !primary_note_purged
                            && (r.ui_state.pending_save_now
                                || (needs_autosave
                                    && last_edit_instant.elapsed() >= Duration::from_secs(2)))
                        {
                            r.ui_state.pending_save_now = false;
                            match s.save_note(&workspace.primary.document, None, now_ms()) {
                                Ok(()) => {
                                    needs_autosave = false;
                                    r.ui_state.autosave_status = "Saved".to_string();
                                    r.ui_state.library_needs_refresh = true;
                                }
                                Err(err) => {
                                    log::error!("Autosave save_note failed: {err}");
                                    r.ui_state.autosave_status = "Save failed".to_string();
                                }
                            }
                        } else if r.ui_state.pending_save_now {
                            r.ui_state.pending_save_now = false;
                        }

                        if let Some(div_id) = r.ui_state.pending_toggle_divider.take() {
                            let _ = s.toggle_divider_collapsed(div_id);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((subj_id, hex)) = r.ui_state.pending_update_subject_color.take()
                        {
                            let _ = s.update_subject_color(subj_id, &hex);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((div_id, name)) = r.ui_state.pending_rename_divider.take() {
                            let _ = s.rename_divider(div_id, &name);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((subj_id, name)) = r.ui_state.pending_rename_subject.take() {
                            let _ = s.rename_subject(subj_id, &name);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((note_id, new_title)) = r.ui_state.pending_rename_note.take() {
                            let subj_id = r
                                .ui_state
                                .cached_notes
                                .iter()
                                .find(|n| n.note_id == note_id)
                                .and_then(|n| n.subject_id);
                            if workspace.primary.document.id == note_id {
                                workspace.primary.document.title = new_title;
                                if let Err(err) =
                                    s.save_note(&workspace.primary.document, subj_id, now_ms())
                                {
                                    log::error!("rename_note save (primary) failed: {err}");
                                } else {
                                    needs_autosave = false;
                                }
                            } else if let Ok(mut doc) = s.load_note(note_id) {
                                doc.title = new_title;
                                if let Err(err) = s.save_note(&doc, subj_id, now_ms()) {
                                    log::error!("rename_note save failed: {err}");
                                }
                            }
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((note_id, subj_id)) = r.ui_state.pending_move_note.take() {
                            let _ = s.move_note_to_subject(note_id, subj_id);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if !r.ui_state.pending_delete_subjects.is_empty() {
                            let ids = std::mem::take(&mut r.ui_state.pending_delete_subjects);
                            for id in ids {
                                let _ = s.delete_subject(id);
                                if r.ui_state.library_filter == storage::LibraryFilter::Subject(id)
                                {
                                    r.ui_state.library_filter = storage::LibraryFilter::AllNotes;
                                }
                            }
                            r.ui_state.library_needs_refresh = true;
                        }
                        if !r.ui_state.pending_delete_dividers.is_empty() {
                            let ids = std::mem::take(&mut r.ui_state.pending_delete_dividers);
                            for id in ids {
                                let _ = s.delete_divider(id);
                            }
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some(ids) = r.ui_state.pending_reorder_dividers.take() {
                            let _ = s.reorder_dividers(&ids);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((div_id, ids)) = r.ui_state.pending_reorder_subjects.take() {
                            let _ = s.reorder_subjects(div_id, &ids);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some(name) = r.ui_state.pending_create_divider.take() {
                            let _ = s.create_divider(&name);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((div_id, name)) = r.ui_state.pending_create_subject.take() {
                            let _ = s.create_subject(div_id, &name, "#10B981");
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((nid, fav)) = r.ui_state.pending_toggle_fav.take() {
                            let _ = s.set_favorite(nid, fav);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some(nid) = r.ui_state.pending_trash_note.take() {
                            let _ = s.trash_note(nid, now_ms());
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some(nid) = r.ui_state.pending_restore_note.take() {
                            let _ = s.restore_note(nid);
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some(nid) = r.ui_state.pending_purge_note.take() {
                            if let Ok(doc) = s.load_note(nid) {
                                for rec in &doc.recordings {
                                    let _ = std::fs::remove_file(audio_dir.join(&rec.file_name));
                                }
                            }
                            let _ = s.purge_note(nid);
                            if workspace.primary.document.id == nid {
                                primary_note_purged = true;
                                needs_autosave = false;
                                r.ui_state.screen = AppScreen::Library;
                            }
                            r.ui_state.library_needs_refresh = true;
                        }
                        if r.ui_state.pending_empty_trash {
                            r.ui_state.pending_empty_trash = false;
                            if let Ok(trashed) = s.query_notes(
                                storage::LibraryFilter::Trash,
                                storage::SortOrder::ModifiedDesc,
                                "",
                            ) {
                                for n in trashed {
                                    if let Ok(doc) = s.load_note(n.note_id) {
                                        for rec in &doc.recordings {
                                            let _ = std::fs::remove_file(
                                                audio_dir.join(&rec.file_name),
                                            );
                                        }
                                    }
                                    let _ = s.purge_note(n.note_id);
                                    if workspace.primary.document.id == n.note_id {
                                        primary_note_purged = true;
                                        needs_autosave = false;
                                        r.ui_state.screen = AppScreen::Library;
                                    }
                                }
                            }
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((title, subj_id, tpl, bg, infinite)) = r.ui_state.pending_create_note.take() {
                            finalize_audio_before_switch(
                                &app,
                                &mut audio_engine,
                                &audio_dir,
                                &mut active_transcript,
                                &mut workspace,
                                r,
                                s,
                                primary_note_purged,
                                "create_note",
                            );
                            let next_gen = reseed_id_gen(&workspace.primary.document, s);
                            let mut doc = if infinite {
                                NoteDocument::new_infinite(&next_gen, title)
                            } else {
                                NoteDocument::new_default(&next_gen, title)
                            };
                            doc.default_template = tpl;
                            doc.default_background = bg;
                            if let Err(err) = s.save_note(&doc, subj_id, now_ms()) {
                                log::error!("save_note for new note failed: {err}");
                            }
                            load_into_primary_workspace(
                                doc,
                                &mut workspace,
                                s,
                                &mut needs_autosave,
                                &mut primary_note_purged,
                                &mut last_saved_rev,
                                &mut last_saved_pages_len,
                            );
                            r.ui_state.screen = AppScreen::Editor;
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((title, subj_id, bg)) =
                            r.ui_state.pending_create_canvas.take()
                        {
                            finalize_audio_before_switch(
                                &app,
                                &mut audio_engine,
                                &audio_dir,
                                &mut active_transcript,
                                &mut workspace,
                                r,
                                s,
                                primary_note_purged,
                                "create_canvas",
                            );
                            let next_gen = reseed_id_gen(&workspace.primary.document, s);
                            let mut doc = NoteDocument::new_obsidian_canvas(&next_gen, title);
                            doc.default_background = bg;
                            if let Err(err) = s.save_note(&doc, subj_id, now_ms()) {
                                log::error!("save_note for new canvas failed: {err}");
                            }
                            load_into_primary_workspace(
                                doc,
                                &mut workspace,
                                s,
                                &mut needs_autosave,
                                &mut primary_note_purged,
                                &mut last_saved_rev,
                                &mut last_saved_pages_len,
                            );
                            r.ui_state.return_to_canvas_id = None;
                            r.ui_state.screen = AppScreen::Editor;
                            r.ui_state.library_needs_refresh = true;
                        }
                        if let Some((target_id, source_canvas_id)) =
                            r.ui_state.pending_open_linked_note.take()
                        {
                            finalize_audio_before_switch(
                                &app,
                                &mut audio_engine,
                                &audio_dir,
                                &mut active_transcript,
                                &mut workspace,
                                r,
                                s,
                                primary_note_purged,
                                "open_linked_note",
                            );
                            if let Ok(doc) = s.load_note(target_id) {
                                load_into_primary_workspace(
                                    doc,
                                    &mut workspace,
                                    s,
                                    &mut needs_autosave,
                                    &mut primary_note_purged,
                                    &mut last_saved_rev,
                                    &mut last_saved_pages_len,
                                );
                                r.ui_state.return_to_canvas_id = Some(source_canvas_id);
                                r.ui_state.screen = AppScreen::Editor;
                            }
                        }
                        if let Some(nid) = r.ui_state.pending_open_note.take() {
                            finalize_audio_before_switch(
                                &app,
                                &mut audio_engine,
                                &audio_dir,
                                &mut active_transcript,
                                &mut workspace,
                                r,
                                s,
                                primary_note_purged,
                                "open_note",
                            );
                            if let Ok(doc) = s.load_note(nid) {
                                load_into_primary_workspace(
                                    doc,
                                    &mut workspace,
                                    s,
                                    &mut needs_autosave,
                                    &mut primary_note_purged,
                                    &mut last_saved_rev,
                                    &mut last_saved_pages_len,
                                );
                                if r.ui_state.screen == AppScreen::Library {
                                    r.ui_state.return_to_canvas_id = None;
                                }
                                r.ui_state.screen = AppScreen::Editor;
                            }
                        }
                        if r.ui_state.pending_import_pdf_new_note {
                            r.ui_state.pending_import_pdf_new_note = false;
                            pending_pdf_import_append = false;
                            jni_bridge::trigger_saf_pdf_picker(&app);
                        }
                        if r.ui_state.pending_import_pdf_append {
                            r.ui_state.pending_import_pdf_append = false;
                            pending_pdf_import_append = true;
                            jni_bridge::trigger_saf_pdf_picker(&app);
                        }

                        for picked_pdf in queue.drain_picked_pdfs() {
                            match parse_pdf_page_dimensions(&picked_pdf.bytes) {
                                Ok(dims) => {
                                    let pdf_id = format!(
                                        "pdf_{}_{}",
                                        now_ms(),
                                        picked_pdf.bytes.len()
                                    );
                                    if let Err(err) = s.save_pdf_blob(&pdf_id, &picked_pdf.bytes) {
                                        r.ui_state.pdf_status_toast =
                                            Some(format!("Save PDF failed: {err}"));
                                        continue;
                                    }
                                    let page_count = dims.len();
                                    if pending_pdf_import_append {
                                        let next_gen =
                                            reseed_id_gen(&workspace.primary.document, s);
                                        let start_idx = workspace.primary.document.append_pdf_pages(
                                            &next_gen,
                                            pdf_id,
                                            &dims,
                                        );
                                        workspace.primary.id_gen =
                                            reseed_id_gen(&workspace.primary.document, s);
                                        workspace.primary.current_page_idx = start_idx;
                                        workspace.primary.dirty_strokes = true;
                                        workspace.primary.jump_to_page(start_idx);
                                        needs_autosave = true;
                                        r.ui_state.pdf_status_toast = Some(format!(
                                            "Appended {page_count} pages from {}",
                                            picked_pdf.file_name
                                        ));
                                    } else {
                                        finalize_audio_before_switch(
                                            &app,
                                            &mut audio_engine,
                                            &audio_dir,
                                            &mut active_transcript,
                                            &mut workspace,
                                            r,
                                            s,
                                            primary_note_purged,
                                            "pdf import",
                                        );
                                        let next_gen =
                                            reseed_id_gen(&workspace.primary.document, s);
                                        let title = picked_pdf
                                            .file_name
                                            .strip_suffix(".pdf")
                                            .or_else(|| picked_pdf.file_name.strip_suffix(".PDF"))
                                            .unwrap_or(&picked_pdf.file_name)
                                            .to_string();
                                        let mut doc = NoteDocument::new_default(&next_gen, title);
                                        doc.pages.clear();
                                        doc.append_pdf_pages(&next_gen, pdf_id, &dims);
                                        if let Err(err) = s.save_note(&doc, None, now_ms()) {
                                            log::error!("save_note for imported pdf failed: {err}");
                                        }
                                        load_into_primary_workspace(
                                            doc,
                                            &mut workspace,
                                            s,
                                            &mut needs_autosave,
                                            &mut primary_note_purged,
                                            &mut last_saved_rev,
                                            &mut last_saved_pages_len,
                                        );
                                        r.ui_state.screen = AppScreen::Editor;
                                        r.ui_state.library_needs_refresh = true;
                                        r.ui_state.pdf_status_toast = Some(format!(
                                            "Imported {} ({page_count} pages)",
                                            picked_pdf.file_name
                                        ));
                                    }
                                    pending_pdf_import_append = false;
                                }
                                Err(err) => {
                                    r.ui_state.pdf_status_toast =
                                        Some(format!("Invalid PDF: {err}"));
                                }
                            }
                        }

                        if let Some((is_png, range)) = r.ui_state.pending_export_save.take() {
                            match build_export_payload(
                                &workspace.primary.document,
                                workspace.primary.current_page_idx,
                                s,
                                &mut pdf_tile_cache,
                                is_png,
                                range,
                            ) {
                                Ok((fname, _, bytes)) => {
                                    jni_bridge::trigger_saf_export_save(
                                        &app,
                                        &fname,
                                        is_png,
                                        &bytes,
                                    );
                                    r.ui_state.pdf_status_toast =
                                        Some(format!("Saving {fname} via Files..."));
                                    r.ui_state.show_export_dialog = false;
                                }
                                Err(err) => {
                                    r.ui_state.pdf_status_toast =
                                        Some(format!("Export failed: {err}"));
                                }
                            }
                        }

                        if let Some((is_png, range)) = r.ui_state.pending_export_share.take() {
                            match build_export_payload(
                                &workspace.primary.document,
                                workspace.primary.current_page_idx,
                                s,
                                &mut pdf_tile_cache,
                                is_png,
                                range,
                            ) {
                                Ok((fname, mime, bytes)) => {
                                    jni_bridge::trigger_share_sheet(&app, &fname, mime, &bytes);
                                    r.ui_state.pdf_status_toast =
                                        Some(format!("Sharing {fname}..."));
                                    r.ui_state.show_export_dialog = false;
                                }
                                Err(err) => {
                                    r.ui_state.pdf_status_toast =
                                        Some(format!("Share failed: {err}"));
                                }
                            }
                        }

                        // Ensure visible PDF pages have crisp cached tiles uploaded to GPU (at most 1 JNI render/frame).
                        if r.ui_state.screen == AppScreen::Editor {
                            let mut rasterized_this_frame = false;
                            let mut panes_to_check = vec![&workspace.primary];
                            if workspace.split_enabled {
                                panes_to_check.push(&workspace.secondary);
                            }
                            'pdf_scan: for pane_ctrl in panes_to_check {
                                let bucket = quantize_zoom_bucket(pane_ctrl.viewport.zoom);
                                let vis = pane_ctrl.document.visible_pages_for_mode(
                                    pane_ctrl.viewport.visible_world_rect(),
                                    pane_ctrl.scroll_mode,
                                );
                                for (p_idx, _) in vis {
                                    if let Some(bg) = &pane_ctrl.document.pages[p_idx].pdf_background
                                    {
                                        let key = PdfTileKey {
                                            pdf_id: bg.pdf_id.clone(),
                                            page_index: bg.page_index,
                                            scale_bucket: bucket,
                                        };
                                        if r.has_pdf_tile(&key) {
                                            continue;
                                        }
                                        if let Some(cached) = pdf_tile_cache.get(&key) {
                                            r.upload_pdf_tile(key, cached);
                                            continue;
                                        }
                                        if rasterized_this_frame {
                                            break 'pdf_scan;
                                        }
                                        let blob_path = s.pdf_blob_path(&bg.pdf_id);
                                        if let Some(path_str) = blob_path.to_str() {
                                            let (tw, th) = target_tile_pixels(
                                                bg.width_pt,
                                                bg.height_pt,
                                                bucket,
                                            );
                                            if let Some(rgba) = jni_bridge::render_pdf_page_via_jni(
                                                &app,
                                                path_str,
                                                bg.page_index,
                                                tw,
                                                th,
                                            ) {
                                                let tile = PdfRenderedTile {
                                                    width_px: tw,
                                                    height_px: th,
                                                    rgba,
                                                };
                                                r.upload_pdf_tile(key.clone(), &tile);
                                                let evicted = pdf_tile_cache.insert(key, tile);
                                                if !evicted.is_empty() {
                                                    r.evict_pdf_tiles(&evicted);
                                                }
                                                rasterized_this_frame = true;
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Fulfill live eyedropper sampling against cached PDF page tiles.
                        if let Some((pdf_id, page_idx, u, v)) =
                            r.ui_state.eyedropper_pdf_request.take()
                        {
                            let bucket = quantize_zoom_bucket(workspace.active().viewport.zoom);
                            r.ui_state.eyedropper_pdf_color = pdf_tile_cache
                                .get_best_match(&pdf_id, page_idx as u32, bucket)
                                .and_then(|(_, tile)| {
                                    if tile.width_px == 0 || tile.height_px == 0 {
                                        return None;
                                    }
                                    let px = ((u * tile.width_px as f32).floor() as usize)
                                        .min(tile.width_px as usize - 1);
                                    let py = ((v * tile.height_px as f32).floor() as usize)
                                        .min(tile.height_px as usize - 1);
                                    let off = (py * tile.width_px as usize + px) * 4;
                                    if off + 3 < tile.rgba.len() {
                                        Some(core_model::ColorRgba::from_rgba8(
                                            tile.rgba[off],
                                            tile.rgba[off + 1],
                                            tile.rgba[off + 2],
                                            255,
                                        ))
                                    } else {
                                        None
                                    }
                                });
                        } else if !r.ui_state.eyedropper_active {
                            r.ui_state.eyedropper_pdf_color = None;
                        }

                        // Build tiny PDF preview thumbnails for the Pages menu drawer (1 JNI render/frame max).
                        if !r.ui_state.pending_pdf_preview_requests.is_empty() {
                            let reqs: Vec<(String, u32)> =
                                r.ui_state.pending_pdf_preview_requests.drain(..).collect();
                            let mut rendered_thumb = false;
                            for (pdf_id, page_idx) in reqs {
                                if r.ui_state
                                    .pdf_preview_textures
                                    .contains_key(&(pdf_id.clone(), page_idx))
                                {
                                    continue;
                                }
                                let (tw, th) = (480u32, 660u32);
                                let rgba_opt = if rendered_thumb {
                                    r.ui_state
                                        .pending_pdf_preview_requests
                                        .push((pdf_id.clone(), page_idx));
                                    None
                                } else if let Some((_, tile)) =
                                    pdf_tile_cache.get_best_match(&pdf_id, page_idx, 100)
                                {
                                    if tile.width_px > 0 && tile.height_px > 0 {
                                        rendered_thumb = true;
                                        let mut out = vec![0u8; (tw * th * 4) as usize];
                                        for y in 0..th {
                                            let sy = (y as u64 * tile.height_px as u64 / th as u64)
                                                .min(tile.height_px as u64 - 1)
                                                as usize;
                                            for x in 0..tw {
                                                let sx = (x as u64 * tile.width_px as u64
                                                    / tw as u64)
                                                    .min(tile.width_px as u64 - 1)
                                                    as usize;
                                                let s_off =
                                                    (sy * tile.width_px as usize + sx) * 4;
                                                let d_off = ((y * tw + x) * 4) as usize;
                                                if s_off + 3 < tile.rgba.len() {
                                                    out[d_off..d_off + 4]
                                                        .copy_from_slice(&tile.rgba[s_off..s_off + 4]);
                                                }
                                            }
                                        }
                                        Some(out)
                                    } else {
                                        None
                                    }
                                } else if !rendered_thumb {
                                    let blob_path = s.pdf_blob_path(&pdf_id);
                                    if let Some(path_str) = blob_path.to_str() {
                                        rendered_thumb = true;
                                        jni_bridge::render_pdf_page_via_jni(
                                            &app, path_str, page_idx, tw, th,
                                        )
                                    } else {
                                        None
                                    }
                                } else {
                                    r.ui_state
                                        .pending_pdf_preview_requests
                                        .push((pdf_id.clone(), page_idx));
                                    None
                                };

                                if let Some(rgba) = rgba_opt {
                                    r.upload_pdf_preview_texture(pdf_id, page_idx, tw, th, &rgba);
                                }
                            }
                        }

                        if r.ui_state.screen != last_screen {
                            last_screen = r.ui_state.screen;
                            ui_captured_pointers.clear();
                            active_finger_downs.clear();
                            workspace.primary.gestures.reset();
                            workspace.secondary.gestures.reset();
                            workspace.primary.palm_rejection.hover.active = false;
                            workspace.secondary.palm_rejection.hover.active = false;
                            r.clear_text_focus();
                        }
                        if r.ui_state.library_needs_refresh {
                            refresh_library_cache(s, r);
                        }
                        if last_prefs_save.elapsed() >= Duration::from_millis(1200) {
                            let cur_prefs = capture_preferences(&workspace, &r.ui_state);
                            if saved_prefs_snapshot.as_ref() != Some(&cur_prefs) {
                                let _ = s.save_preferences(&cur_prefs);
                                saved_prefs_snapshot = Some(cur_prefs);
                            }
                            last_prefs_save = Instant::now();
                        }
                    }

                    let replay = audio_engine.replay_state(r.ui_state.audio_replay_dim_enabled);
                    if let Err(err) =
                        r.render_workspace_with_replay(&mut workspace, replay.as_ref(), dt)
                    {
                        log::error!("Render error: {err}");
                    }
                    let wants_kb = r.wants_keyboard_input();
                    if wants_kb && !ime_visible {
                        prev_ime_text.clear();
                        app.set_text_input_state(android_activity::input::TextInputState {
                            text: String::new(),
                            selection: android_activity::input::TextSpan { start: 0, end: 0 },
                            compose_region: None,
                        });
                        app.show_soft_input(true);
                        ime_visible = true;
                    } else if !wants_kb && ime_visible {
                        app.hide_soft_input(true);
                        ime_visible = false;
                        prev_ime_text.clear();
                    }
                    if r.ui_state.request_pick_image {
                        r.ui_state.request_pick_image = false;
                        jni_bridge::trigger_saf_image_picker(&app);
                    }
                }
            }
        }

        drop(renderer);
        log::info!("Notaphile android_main exiting");
    }
}

#[cfg(test)]
mod tests {
    use super::input_queue::{PickedImage, PickedPdf, SharedInputQueue};
    use ink_engine::{MotionSample, PointerAction, StylusButtons, ToolType};

    #[test]
    fn shared_input_queue_round_trip_and_metrics() {
        let q = SharedInputQueue::default();
        q.set_display_metrics(2.5, 120.0);
        assert!((q.density() - 2.5).abs() < 1e-4);
        assert!((q.refresh_rate_hz() - 120.0).abs() < 1e-4);

        q.push_batch(vec![MotionSample {
            pointer_id: 0,
            tool_type: ToolType::Stylus,
            action: PointerAction::Down,
            x_px: 100.0,
            y_px: 200.0,
            pressure: 0.5,
            tilt_rad: 0.2,
            orientation_rad: 0.1,
            buttons: StylusButtons::default(),
            is_historical: false,
            timestamp_us: 1000,
        }]);
        let drained = q.drain_all();
        assert_eq!(drained.len(), 1);
        assert!(q.drain_all().is_empty());

        q.push_picked_image(PickedImage {
            width_px: 2,
            height_px: 2,
            rgba_pixels: vec![255; 16],
            first_frame_delay_ms: 0,
            anim_frames: Vec::new(),
        });
        assert_eq!(q.drain_picked_images().len(), 1);

        q.push_picked_pdf(PickedPdf {
            file_name: "notes.pdf".to_string(),
            bytes: b"%PDF-1.5".to_vec(),
        });
        let pdfs = q.drain_picked_pdfs();
        assert_eq!(pdfs.len(), 1);
        assert_eq!(pdfs[0].file_name, "notes.pdf");
    }
}
