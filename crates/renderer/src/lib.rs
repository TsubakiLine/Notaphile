pub mod gpu;
pub mod icons;
pub mod tessellator;
pub mod ui;

pub use egui;
pub use gpu::{decode_image_bytes, decode_image_or_gif, DecodedImage, NotaphileRenderer};
pub use tessellator::{
    tessellate_hover_reticle, tessellate_laser, tessellate_lasso_overlay, tessellate_shape_fill,
    tessellate_stroke, tessellate_zoom_source_box, StrokeVertex, BRUSH_FILL, BRUSH_PENCIL,
    BRUSH_SOLID,
};
pub use ui::{build_phase3_ui, AppScreen, UiState};

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::{
        ColorRgba, IdGenerator, PenMode, Rect, ShapeKind, ShapeMeta, Stroke, StrokePattern,
        StrokePoint, StrokeStyle, StrokeTool,
    };
    use ink_engine::{LaserState, SplitWorkspace};

    fn mk_pt(x: f32, y: f32, p: f32, tilt: f32) -> StrokePoint {
        StrokePoint {
            x,
            y,
            pressure: p,
            tilt,
            orientation: 0.4,
            timestamp_us: 1000,
            audio_time: None,
        }
    }

    #[test]
    fn tessellator_handles_patterns_pencil_shape_fill_and_overlays() {
        let ids = IdGenerator::default();

        for pattern in [StrokePattern::Solid, StrokePattern::Dashed, StrokePattern::Dotted] {
            let style = StrokeStyle {
                tool: StrokeTool::Pen,
                pen_mode: PenMode::PressureSensitive,
                pattern,
                color: ColorRgba::BLUE,
                width_pt: 3.0,
                ..StrokeStyle::default()
            };
            let mut s = Stroke::new(ids.next_stroke_id(), style);
            for i in 0..10 {
                s.push_point(mk_pt(10.0 + i as f32 * 18.0, 50.0, 0.5, 0.1));
            }
            let mut v = Vec::new();
            let mut idx = Vec::new();
            tessellate_stroke(&s, (0.0, 0.0), &mut v, &mut idx);
            assert!(!v.is_empty());
            assert!(!idx.is_empty());
        }

        let mut rect = Stroke::new(ids.next_stroke_id(), StrokeStyle::default());
        for (x, y) in [(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0)] {
            rect.push_point(mk_pt(x, y, 0.5, 0.0));
        }
        rect.shape = Some(ShapeMeta {
            kind: ShapeKind::Rectangle,
            closed: true,
            fill_color: Some(ColorRgba::BLUE.with_alpha(0.25)),
            control_points: vec![],
        });
        let mut fv = Vec::new();
        let mut fi = Vec::new();
        tessellate_shape_fill(&rect, (0.0, 0.0), &mut fv, &mut fi);
        assert_eq!(fv.len(), 5);

        let mut ov = Vec::new();
        let mut oi = Vec::new();
        tessellate_lasso_overlay(
            &[(0.0, 0.0), (50.0, 50.0)],
            true,
            (0.0, 0.0),
            Some(Rect::from_xywh(10.0, 10.0, 100.0, 80.0)),
            1.0,
            &mut ov,
            &mut oi,
        );
        let mut laser = LaserState::default();
        laser.on_down(100.0, 100.0, 1000);
        laser.on_move(140.0, 120.0, 2000);
        tessellate_laser(&laser, 1.0, &mut ov, &mut oi);
        tessellate_zoom_source_box((0.0, 0.0), Rect::from_xywh(40.0, 40.0, 200.0, 80.0), 0.8, 1.0, &mut ov, &mut oi);
        assert!(!ov.is_empty());
        assert!(!oi.is_empty());
    }

    #[test]
    fn headless_egui_phase3_ui_split_page_manager_and_loupe() {
        let ctx = egui::Context::default();
        let mut ws = SplitWorkspace::new(2800.0, 1752.0, 2.0);
        ws.split_enabled = true;
        ws.primary.zoom_window.enabled = true;
        ws.primary.insert_text_box(0, 60.0, 80.0);
        ws.primary.insert_sticky_note(0, 220.0, 120.0, core_model::StickyColor::Yellow);

        let mut ui_state = UiState {
            show_paper_menu: true,
            show_color_picker: true,
            show_brush_panel: true,
            show_page_manager: true,
            show_audio_bar: true,
            audio_duration_ms: 10_000,
            audio_playhead_ms: 4_000,
            audio_waveform_peaks: vec![0.3, 0.7, 0.5, 0.9, 0.2],
            ..Default::default()
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 876.0),
            )),
            ..Default::default()
        };
        let out = ctx.run_pass(input, |ctx| {
            build_phase3_ui(ctx, &mut ws, &mut ui_state, 2800.0, 1752.0);
        });
        assert!(!out.shapes.is_empty());
        out.drop_without_applying_deltas();

        // Run a second frame so anchored egui::Area positions/sizes settle in AreaState.
        let input_b = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 876.0),
            )),
            ..Default::default()
        };
        let out_b = ctx.run_pass(input_b, |ctx| {
            build_phase3_ui(ctx, &mut ws, &mut ui_state, 2800.0, 1752.0);
        });
        assert!(!out_b.shapes.is_empty());
        out_b.drop_without_applying_deltas();

        // Verify empty canvas hit-testing ignores egui's full-screen background/root layers while toolbars hit
        let bg_id = egui::LayerId::background().id;
        let root_id = egui::ViewportId::ROOT.root_ui_id();
        let canvas_hit = ctx.layer_id_at(egui::pos2(700.0, 720.0));
        assert!(
            matches!(canvas_hit, None)
                || matches!(canvas_hit, Some(id) if id.id == bg_id || id.id == root_id),
            "expected empty canvas not to be blocked by a non-root egui layer, got {canvas_hit:?}"
        );
        let toolbar_hit = ctx.layer_id_at(egui::pos2(700.0, 28.0));
        assert!(
            matches!(toolbar_hit, Some(id) if id.id != bg_id && id.id != root_id),
            "expected top toolbar area to hit an interactive egui layer, got {toolbar_hit:?}"
        );

        // Also test Library screen rendering
        ui_state.screen = AppScreen::Library;
        ui_state.show_new_note_dialog = true;
        let input2 = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 876.0),
            )),
            ..Default::default()
        };
        let out2 = ctx.run_pass(input2, |ctx| {
            build_phase3_ui(ctx, &mut ws, &mut ui_state, 2800.0, 1752.0);
        });
        assert!(!out2.shapes.is_empty());
        out2.drop_without_applying_deltas();
    }

    #[test]
    fn decode_animated_gif_extracts_frames() {
        use image::{Delay, Frame, RgbaImage};
        let mut gif_bytes = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut gif_bytes);
            let f1 = Frame::from_parts(
                RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255])),
                0,
                0,
                Delay::from_numer_denom_ms(80, 1),
            );
            let f2 = Frame::from_parts(
                RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 255, 255])),
                0,
                0,
                Delay::from_numer_denom_ms(120, 1),
            );
            encoder.encode_frames(vec![f1, f2]).expect("encode gif");
        }
        let decoded = decode_image_or_gif(&gif_bytes).expect("decode gif");
        assert_eq!(decoded.width_px, 4);
        assert_eq!(decoded.height_px, 4);
        assert_eq!(decoded.rgba_pixels.len(), 4 * 4 * 4);
        assert_eq!(decoded.anim_frames.len(), 1);
        assert!(decoded.first_frame_delay_ms >= 20);
        assert!(decoded.anim_frames[0].0 >= 20);
    }

    #[test]
    fn obsidian_canvas_ui_renders_cards_links_groups_and_picker() {
        let ctx = egui::Context::default();
        let mut ws = SplitWorkspace::new(2800.0, 1752.0, 2.0);
        let id_gen = IdGenerator::new(1);
        let mut doc = core_model::NoteDocument::new_obsidian_canvas(&id_gen, "Test Canvas");
        let card_id = doc.canvas_board.nodes[0].id;
        let grp_id = id_gen.next_canvas_node_id();
        let link_id = id_gen.next_canvas_node_id();
        doc.canvas_board
            .nodes
            .push(core_model::CanvasNode::new_group(grp_id, 20.0, 20.0, "Group 1"));
        doc.canvas_board.nodes.push(core_model::CanvasNode::new_note_link(
            link_id,
            400.0,
            100.0,
            core_model::NoteId(42),
            "Physics Notes",
        ));
        doc.canvas_board.edges.push(core_model::CanvasEdge {
            id: id_gen.next_canvas_edge_id(),
            from_node: card_id,
            from_side: core_model::CanvasSide::Right,
            to_node: link_id,
            to_side: core_model::CanvasSide::Left,
            label: "relates".to_string(),
            color: core_model::CanvasColor::Cyan,
            arrow_end: true,
        });
        ws.primary.document = doc;
        ws.primary.selected_canvas_node = Some(card_id);
        ws.primary.fit_canvas_bounds();

        let mut ui_state = UiState {
            show_link_note_picker: true,
            ..Default::default()
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 876.0),
            )),
            ..Default::default()
        };
        let out = ctx.run_pass(input, |ctx| {
            build_phase3_ui(ctx, &mut ws, &mut ui_state, 2800.0, 1752.0);
        });
        assert!(!out.shapes.is_empty());
        out.drop_without_applying_deltas();

        // Bottom-center must remain clear so Android's taskbar doesn't cover canvas controls.
        let bg_id = egui::LayerId::background().id;
        let root_id = egui::ViewportId::ROOT.root_ui_id();
        let bottom_hit = ctx.layer_id_at(egui::pos2(700.0, 860.0));
        assert!(
            matches!(bottom_hit, None)
                || matches!(bottom_hit, Some(id) if id.id == bg_id || id.id == root_id),
            "expected bottom canvas area to have no floating dock, got {bottom_hit:?}"
        );
    }

    #[test]
    fn all_vector_icons_paint_cleanly() {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 200.0),
            )),
            ..Default::default()
        };
        let out = ctx.run_pass(input, |ctx| {
            egui::Area::new(egui::Id::unique("icon_gallery")).show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for icon in icons::Icon::ALL {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                        icons::paint_icon(ui.painter(), r, icon, egui::Color32::WHITE);
                    }
                });
            });
        });
        assert!(
            out.shapes.len() >= icons::Icon::ALL.len(),
            "expected shapes for all {} icons, got {}",
            icons::Icon::ALL.len(),
            out.shapes.len()
        );
        out.drop_without_applying_deltas();
    }

    #[test]
    fn obsidian_canvas_card_drag_moves_node() {
        let ctx = egui::Context::default();
        let mut ws = SplitWorkspace::new(2800.0, 1752.0, 2.0);
        let id_gen = IdGenerator::new(1);
        let doc = core_model::NoteDocument::new_obsidian_canvas(&id_gen, "Drag Test");
        let card_id = doc.canvas_board.nodes[0].id;
        ws.primary.document = doc;
        ws.primary.selected_canvas_node = Some(card_id);
        ws.primary.fit_canvas_bounds();
        let mut ui_state = UiState::default();

        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 876.0));
        // Settle two frames so Area positions stabilize.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let out = ctx.run_pass(input, |ctx| {
                build_phase3_ui(ctx, &mut ws, &mut ui_state, 2800.0, 1752.0);
            });
            out.drop_without_applying_deltas();
        }

        let start_rect = ws.primary.document.canvas_board.node(card_id).unwrap().rect;
        let density = ws.primary.viewport.density;
        let scale = ws.primary.viewport.scale_px_per_pt();
        let z = scale / density;
        let (sx, sy) = ws.primary.viewport.world_to_screen(start_rect.min_x, start_rect.min_y);
        let header_h = (26.0 * z).clamp(24.0, 38.0);
        let start_pos = egui::pos2(
            sx / density + (start_rect.width() * z) * 0.5,
            sy / density + header_h * 0.5,
        );
        let end_pos = start_pos + egui::vec2(80.0, 50.0);

        let frames = [
            vec![
                egui::Event::PointerMoved(start_pos),
                egui::Event::PointerButton {
                    pos: start_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            vec![egui::Event::PointerMoved(start_pos + egui::vec2(40.0, 25.0))],
            vec![egui::Event::PointerMoved(end_pos)],
            vec![egui::Event::PointerButton {
                pos: end_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ];
        for events in frames {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let out = ctx.run_pass(input, |ctx| {
                build_phase3_ui(ctx, &mut ws, &mut ui_state, 2800.0, 1752.0);
            });
            out.drop_without_applying_deltas();
        }

        let end_rect = ws.primary.document.canvas_board.node(card_id).unwrap().rect;
        assert!(
            end_rect.min_x > start_rect.min_x + 10.0,
            "expected card X to move right, start={} end={}",
            start_rect.min_x,
            end_rect.min_x
        );
        assert!(
            end_rect.min_y > start_rect.min_y + 10.0,
            "expected card Y to move down, start={} end={}",
            start_rect.min_y,
            end_rect.min_y
        );
        assert!(
            ws.primary.undo_stack.can_undo(),
            "expected drag commit to push undo entry"
        );
    }
}
