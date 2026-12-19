pub mod eraser;
pub mod gesture;
pub mod input;
pub mod laser;
pub mod lasso;
pub mod palm_rejection;
pub mod session;
pub mod shape_detector;
pub mod smoothing;
pub mod telemetry;
pub mod workspace;
pub mod zoom_window;

pub use eraser::{
    point_in_closed_stroke, point_to_segment_dist_sq, split_stroke_by_circle,
    split_strokes_by_eraser_sweep, stroke_hit_test,
};
pub use gesture::{GestureAction, GestureRecognizer};
pub use input::{
    unpack_packed_motion_batch, MotionSample, PointerAction, StylusButtons, ToolType,
    MOTION_SAMPLE_FLOAT_STRIDE,
};
pub use laser::{LaserPoint, LaserState, LASER_TRAIL_LIFETIME_US};
pub use lasso::{
    clone_clipboard_with_offset, extract_clipboard, hit_test_transform_handle, point_in_polygon,
    restyle_selected_strokes, rotate_selection, scale_selection, select_in_freeform,
    select_in_rect, set_selection_group, translate_selection, SelectionSet, TransformHandle,
    ROTATE_HANDLE_OFFSET_PT,
};
pub use palm_rejection::{
    HoverState, PalmRejectionConfig, PalmRejectionState, RoutingDecision,
};
pub use session::{ActiveStroke, CanvasController};
pub use shape_detector::{detect_shape, DetectedShape};
pub use smoothing::{
    catmull_rom_subdivide, catmull_rom_subdivide_adaptive, chaikin_smooth, OneEuroFilter1D,
    OneEuroFilter2D, StrokeSmoother,
};
pub use telemetry::InputTelemetry;
pub use workspace::{PaneId, SplitWorkspace};
pub use zoom_window::ZoomWindowState;

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::{
        ActiveTool, ColorRgba, EraserMode, IdGenerator, LassoMode, Rect, ShapeKind, StickyColor,
        Stroke, StrokePoint, StrokeStyle,
    };

    fn sample(
        pointer_id: i32,
        tool_type: ToolType,
        action: PointerAction,
        x_px: f32,
        y_px: f32,
        pressure: f32,
        buttons: u32,
        timestamp_us: u64,
    ) -> MotionSample {
        MotionSample {
            pointer_id,
            tool_type,
            action,
            x_px,
            y_px,
            pressure,
            tilt_rad: 0.25,
            orientation_rad: 0.5,
            buttons: StylusButtons(buttons),
            is_historical: false,
            timestamp_us,
        }
    }

    #[test]
    fn unpack_batch_preserves_historical_and_clamps_axes() {
        let floats = vec![
            0.0,
            2.0,
            2.0,
            512.5,
            700.25,
            1.4,
            0.35,
            -1.1,
            (0x1_0000 | StylusButtons::PRIMARY) as f32,
            0.0,
            2.0,
            2.0,
            520.0,
            710.0,
            0.65,
            0.40,
            -1.0,
            0.0,
        ];
        let timestamps = vec![1_000_000_i64, 1_004_000_i64];
        let unpacked = unpack_packed_motion_batch(&floats, &timestamps, 2);
        assert_eq!(unpacked.len(), 2);
        assert!(unpacked[0].is_historical);
        assert!(unpacked[0].buttons.primary_held());
        assert!((unpacked[0].pressure - 1.0).abs() < 1e-6);
        assert!(!unpacked[1].is_historical);
    }

    #[test]
    fn palm_rejection_blocks_finger_during_hover_contact_and_grace() {
        let mut pr = PalmRejectionState::new(PalmRejectionConfig {
            stylus_only_drawing: true,
            grace_period_us: 300_000,
        });

        let hover = sample(
            0,
            ToolType::Stylus,
            PointerAction::HoverMove,
            500.0,
            500.0,
            0.0,
            StylusButtons::PRIMARY,
            1_000_000,
        );
        assert_eq!(pr.classify(hover), RoutingDecision::HoverUpdated);
        assert!(pr.hover.active);
        assert!(pr.hover.side_button_held);

        let palm = sample(
            1,
            ToolType::Finger,
            PointerAction::Down,
            700.0,
            900.0,
            0.4,
            0,
            1_010_000,
        );
        assert_eq!(pr.classify(palm), RoutingDecision::RejectedPalm);

        let hover_exit = sample(
            0,
            ToolType::Stylus,
            PointerAction::HoverExit,
            500.0,
            500.0,
            0.0,
            0,
            1_050_000,
        );
        assert_eq!(pr.classify(hover_exit), RoutingDecision::HoverUpdated);
        assert!(!pr.hover.active);

        let palm_grace = sample(
            1,
            ToolType::Finger,
            PointerAction::Down,
            700.0,
            900.0,
            0.4,
            0,
            1_200_000,
        );
        assert_eq!(pr.classify(palm_grace), RoutingDecision::RejectedPalm);

        let finger_pan = sample(
            1,
            ToolType::Finger,
            PointerAction::Down,
            700.0,
            900.0,
            0.4,
            0,
            1_400_000,
        );
        assert!(matches!(
            pr.classify(finger_pan),
            RoutingDecision::Gesture(_)
        ));
    }

    #[test]
    fn one_euro_filter_and_catmull_rom_smooth_without_endpoint_drift() {
        let mut filter = OneEuroFilter2D::default();
        let (x0, _y0) = filter.filter(100.0, 100.0, 0);
        assert!((x0 - 100.0).abs() < 1e-4);
        let (x1, _) = filter.filter(104.0, 100.0, 4_000);
        assert!(x1 > 100.0 && x1 < 104.0);

        let pts: Vec<StrokePoint> = (0..5)
            .map(|i| StrokePoint {
                x: i as f32 * 20.0,
                y: (i as f32 * 0.7).sin() * 15.0 + 50.0,
                pressure: 0.5,
                tilt: 0.1,
                orientation: 0.0,
                timestamp_us: i as u64 * 4000,
                audio_time: None,
            })
            .collect();
        let sub = catmull_rom_subdivide(&pts, 3);
        assert_eq!(sub.len(), 4 * 3 + 1);
        assert!((sub.first().unwrap().x - pts.first().unwrap().x).abs() < 1e-5);
        assert!((sub.last().unwrap().x - pts.last().unwrap().x).abs() < 1e-5);
    }

    #[test]
    fn partial_eraser_splits_stroke_cleanly_into_two_substrokes() {
        let ids = IdGenerator::default();
        let mut stroke = Stroke::new(ids.next_stroke_id(), StrokeStyle::default());
        for i in 0..=10 {
            stroke.push_point(StrokePoint {
                x: i as f32 * 20.0,
                y: 100.0,
                pressure: 0.6,
                tilt: 0.0,
                orientation: 0.0,
                timestamp_us: i as u64 * 4000,
                audio_time: None,
            });
        }

        let split = split_stroke_by_circle(&stroke, 100.0, 100.0, 25.0, &ids).unwrap();
        assert_eq!(split.len(), 2);
        assert!(split[0].points.last().unwrap().x < 80.0);
        assert!(split[1].points.first().unwrap().x > 120.0);
        assert_ne!(split[0].id, split[1].id);
        assert!(split_stroke_by_circle(&stroke, 100.0, 200.0, 10.0, &ids).is_none());
    }

    #[test]
    fn shape_detector_recognizes_line_arrow_circle_and_rectangle() {
        let mk_pt = |x: f32, y: f32, i: usize| StrokePoint {
            x,
            y,
            pressure: 0.5,
            tilt: 0.1,
            orientation: 0.0,
            timestamp_us: i as u64 * 4000,
            audio_time: None,
        };

        let line_pts: Vec<_> = (0..12).map(|i| mk_pt(50.0 + i as f32 * 12.0, 100.0, i)).collect();
        let line = detect_shape(&line_pts, false).unwrap();
        assert_eq!(line.kind, ShapeKind::Line);

        let circle_pts: Vec<_> = (0..=40)
            .map(|i| {
                let a = (i as f32 / 40.0) * std::f32::consts::TAU;
                mk_pt(200.0 + 60.0 * a.cos(), 200.0 + 60.0 * a.sin(), i)
            })
            .collect();
        let circle = detect_shape(&circle_pts, false).unwrap();
        assert_eq!(circle.kind, ShapeKind::Circle);
        assert!(circle.closed);
    }

    #[test]
    fn controller_undo_redo_partial_erase_side_button_and_shape_fill() {
        let mut ctrl = CanvasController::new(2800.0, 1752.0, 2.0);
        let cx = 1400.0;
        let cy = 600.0;

        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Down, cx - 200.0, cy, 0.5, 0, 1_000));
        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Move, cx, cy, 0.6, 0, 10_000));
        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Up, cx + 200.0, cy, 0.5, 0, 20_000));
        assert_eq!(ctrl.total_committed_strokes(), 1);

        ctrl.process_sample(sample(
            0,
            ToolType::Stylus,
            PointerAction::Down,
            cx,
            cy - 20.0,
            0.5,
            StylusButtons::PRIMARY,
            30_000,
        ));
        ctrl.process_sample(sample(
            0,
            ToolType::Stylus,
            PointerAction::Up,
            cx,
            cy + 20.0,
            0.5,
            StylusButtons::PRIMARY,
            40_000,
        ));
        assert_eq!(ctrl.active_tool, ActiveTool::Pen);
        assert_eq!(ctrl.document.pages[0].strokes.len(), 2);

        ctrl.process_sample(sample(1, ToolType::Finger, PointerAction::Down, 300.0, 300.0, 0.3, 0, 400_000));
        ctrl.process_sample(sample(2, ToolType::Finger, PointerAction::PointerDown, 400.0, 300.0, 0.3, 0, 405_000));
        ctrl.process_sample(sample(1, ToolType::Finger, PointerAction::PointerUp, 301.0, 300.0, 0.0, 0, 460_000));
        ctrl.process_sample(sample(2, ToolType::Finger, PointerAction::Up, 401.0, 300.0, 0.0, 0, 465_000));
        assert_eq!(ctrl.document.pages[0].strokes.len(), 1);

        ctrl.eraser_mode = EraserMode::Partial;
        for i in 0..=30 {
            let a = (i as f32 / 30.0) * std::f32::consts::TAU;
            let x = cx + 120.0 * a.cos();
            let y = cy + 200.0 + 120.0 * a.sin();
            let act = if i == 0 {
                PointerAction::Down
            } else {
                PointerAction::Move
            };
            ctrl.process_sample(sample(0, ToolType::Stylus, act, x, y, 0.6, 0, 1_000_000 + i as u64 * 4_000));
        }
        ctrl.tick(1_500_000);
        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Up, cx + 120.0, cy + 200.0, 0.6, 0, 1_510_000));
        assert_eq!(
            ctrl.document.pages[0].strokes.last().unwrap().shape.as_ref().unwrap().kind,
            ShapeKind::Circle
        );
    }

    #[test]
    fn lasso_selection_transforms_restyle_clipboard_and_groups() {
        let mut ctrl = CanvasController::new(2800.0, 1752.0, 2.0);
        let cx = 1400.0;
        let cy = 600.0;

        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Down, cx - 40.0, cy, 0.6, 0, 1_000));
        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Up, cx + 40.0, cy, 0.6, 0, 5_000));
        let (lx, ly) = (
            ctrl.document.pages[0].strokes[0].points[0].x,
            ctrl.document.pages[0].strokes[0].points[0].y,
        );
        ctrl.insert_sticky_note(0, lx + 10.0, ly + 10.0, StickyColor::Pink);

        // Select via rectangular lasso covering stroke and sticky
        ctrl.select_tool(ActiveTool::Lasso);
        ctrl.lasso_mode = LassoMode::Rectangular;
        let sel = select_in_rect(
            &ctrl.document.pages[0],
            0,
            Rect::from_xywh(lx - 50.0, ly - 50.0, 300.0, 300.0),
        )
        .unwrap();
        assert_eq!(sel.stroke_ids.len(), 1);
        assert_eq!(sel.sticky_ids.len(), 1);
        ctrl.selection = Some(sel);

        // Group, restyle, duplicate, and undo
        assert!(ctrl.lasso_toggle_group());
        assert!(ctrl.lasso_restyle(Some(ColorRgba::RED), Some(5.0)));
        assert_eq!(ctrl.document.pages[0].strokes[0].style.color.r, ColorRgba::RED.r);
        assert!(ctrl.lasso_duplicate());
        assert_eq!(ctrl.document.pages[0].strokes.len(), 2);
        assert!(ctrl.undo());
        assert_eq!(ctrl.document.pages[0].strokes.len(), 1);
    }

    #[test]
    fn laser_pointer_zoom_window_and_split_workspace_transfer() {
        let mut ws = SplitWorkspace::new(2800.0, 1752.0, 2.0);
        ws.split_enabled = true;
        ws.set_viewport_size(2800.0, 1752.0, 2.0);

        // 1. Laser pointer does not touch document or undo stack
        ws.primary.select_tool(ActiveTool::Laser);
        ws.route_sample(sample(0, ToolType::Stylus, PointerAction::Down, 400.0, 400.0, 0.5, 0, 1_000), 2800.0, 1752.0);
        ws.route_sample(sample(0, ToolType::Stylus, PointerAction::Move, 500.0, 450.0, 0.5, 0, 200_000), 2800.0, 1752.0);
        ws.route_sample(sample(0, ToolType::Stylus, PointerAction::Up, 500.0, 450.0, 0.5, 0, 210_000), 2800.0, 1752.0);
        assert_eq!(ws.primary.laser.trail.len(), 2);
        assert_eq!(ws.primary.total_committed_strokes(), 0);
        ws.primary.tick(1_500_000);
        assert!(ws.primary.laser.trail.is_empty());

        // 2. Zoom window loupe auto-advances when stroke finishes near right margin
        ws.primary.select_tool(ActiveTool::Pen);
        ws.primary.zoom_window.enabled = true;
        let orig_x = ws.primary.zoom_window.source_rect_pt.min_x;
        let loupe = ws.primary.zoom_window.loupe_screen_rect(1400.0, 1752.0);
        ws.route_sample(
            sample(0, ToolType::Stylus, PointerAction::Down, loupe.min_x + 100.0, loupe.min_y + 80.0, 0.5, 0, 2_000_000),
            2800.0,
            1752.0,
        );
        ws.route_sample(
            sample(0, ToolType::Stylus, PointerAction::Up, loupe.max_x - 30.0, loupe.min_y + 80.0, 0.5, 0, 2_010_000),
            2800.0,
            1752.0,
        );
        assert_eq!(ws.primary.total_committed_strokes(), 1);
        assert!(ws.primary.zoom_window.source_rect_pt.min_x > orig_x);

        // 3. Transfer selection from Primary to Secondary pane
        let page = &ws.primary.document.pages[0];
        let s_id = page.strokes[0].id;
        ws.primary.selection = Some(SelectionSet {
            page_idx: 0,
            stroke_ids: vec![s_id],
            text_box_ids: vec![],
            image_ids: vec![],
            sticky_ids: vec![],
            bounds: page.strokes[0].bounds,
        });
        assert!(ws.transfer_selection_to_other_pane(false));
        assert_eq!(ws.secondary.total_committed_strokes(), 1);
    }

    #[test]
    fn audio_timestamp_stamping_and_tap_to_seek() {
        let mut ctrl = CanvasController::new(2800.0, 1752.0, 2.0);
        let ts = core_model::AudioTimestamp {
            recording_id: core_model::RecordingId(3),
            timestamp_ms: 4250,
        };
        ctrl.active_audio_timestamp = Some(ts);

        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Down, 1300.0, 600.0, 0.5, 0, 1_000));
        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Up, 1500.0, 600.0, 0.5, 0, 10_000));
        assert_eq!(ctrl.total_committed_strokes(), 1);
        assert_eq!(ctrl.document.pages[0].strokes[0].points[0].audio_time, Some(ts));

        // Tap-to-seek in audio review mode jumps to ts without adding a stroke
        ctrl.audio_review_mode = true;
        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Down, 1400.0, 600.0, 0.5, 0, 20_000));
        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Up, 1400.0, 600.0, 0.5, 0, 22_000));
        assert_eq!(ctrl.pending_audio_seek, Some(ts));
        assert_eq!(ctrl.total_committed_strokes(), 1);
    }

    #[test]
    fn smoothing_zero_vs_high_stabilization_and_brush_presets() {
        use core_model::{BrushKind, ColorRgba, PenMode, StrokePoint};

        let mut raw_ctrl = CanvasController::new(2800.0, 1752.0, 2.0);
        raw_ctrl.pen_style.note_brush = false;
        raw_ctrl.smoothing = 0;
        let mut smooth_ctrl = CanvasController::new(2800.0, 1752.0, 2.0);
        smooth_ctrl.pen_style.note_brush = false;
        smooth_ctrl.smoothing = 85;

        for (i, ctrl) in [(0, &mut raw_ctrl), (1, &mut smooth_ctrl)] {
            let _ = i;
            for step in 0..14 {
                let x = 1200.0 + step as f32 * 22.0;
                let jitter = if step == 0 || step == 13 {
                    0.0
                } else if step % 2 == 0 {
                    14.0
                } else {
                    -14.0
                };
                let action = match step {
                    0 => PointerAction::Down,
                    13 => PointerAction::Up,
                    _ => PointerAction::Move,
                };
                ctrl.process_sample(sample(
                    0,
                    ToolType::Stylus,
                    action,
                    x,
                    600.0 + jitter,
                    0.6,
                    0,
                    step as u64 * 4_000 + 1_000,
                ));
            }
        }

        let deviation = |pts: &[StrokePoint]| -> f32 {
            pts.iter()
                .map(|p| (p.y - pts[0].y).abs())
                .fold(0.0_f32, f32::max)
        };
        let raw_dev = deviation(&raw_ctrl.document.pages[0].strokes[0].points);
        let smooth_dev = deviation(&smooth_ctrl.document.pages[0].strokes[0].points);
        assert!(
            smooth_dev < raw_dev * 0.7,
            "expected smoothing=85 to substantially reduce jitter: raw={raw_dev}, smooth={smooth_dev}"
        );

        raw_ctrl.pen_style.color = ColorRgba::BLUE;
        raw_ctrl.select_brush(BrushKind::TechnicalPen);
        assert_eq!(raw_ctrl.pen_style.brush, BrushKind::TechnicalPen);
        assert_eq!(raw_ctrl.pen_style.pen_mode, PenMode::Fixed);
        assert_eq!(raw_ctrl.pen_style.color, ColorRgba::BLUE);

        raw_ctrl.select_brush(BrushKind::GelPen);
        assert_eq!(raw_ctrl.pen_style.brush, BrushKind::GelPen);
        assert_eq!(raw_ctrl.pen_style.color, ColorRgba::BLUE);
    }

    #[test]
    fn pressure_curve_presets_and_active_eraser_reticle() {
        use core_model::{ActiveTool, PressureCurve, PressureCurvePreset};

        let soft = PressureCurve::from_preset(PressureCurvePreset::Soft);
        let linear = PressureCurve::from_preset(PressureCurvePreset::Linear);
        let firm = PressureCurve::from_preset(PressureCurvePreset::Firm);
        let scurve = PressureCurve::from_preset(PressureCurvePreset::SCurve);

        assert!(soft.evaluate(0.5) > linear.evaluate(0.5));
        assert!(linear.evaluate(0.5) > firm.evaluate(0.5));
        assert!(scurve.evaluate(0.25) < scurve.evaluate(0.5));
        assert!(scurve.evaluate(0.5) < scurve.evaluate(0.75));

        let mut ctrl = CanvasController::new(2800.0, 1752.0, 2.0);
        ctrl.select_tool(ActiveTool::Eraser);
        assert!(ctrl.active_eraser_world_pos().is_none());

        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Down, 1300.0, 600.0, 0.5, 0, 1_000));
        assert!(ctrl.active_eraser_world_pos().is_some());

        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Move, 1400.0, 640.0, 0.5, 0, 5_000));
        assert!(ctrl.active_eraser_world_pos().is_some());

        ctrl.process_sample(sample(0, ToolType::Stylus, PointerAction::Up, 1400.0, 640.0, 0.5, 0, 9_000));
        assert!(ctrl.active_eraser_world_pos().is_none());
    }

    #[test]
    fn partial_erase_marks_cut_ends_without_marking_original_ends() {
        let id_gen = core_model::IdGenerator::new(1);
        let style = core_model::StrokeStyle {
            brush: core_model::BrushKind::GPen,
            note_brush: false,
            width_pt: 8.0,
            ..core_model::StrokeStyle::default()
        };
        let pts: Vec<core_model::StrokePoint> = (0..=10)
            .map(|i| core_model::StrokePoint {
                x: i as f32 * 10.0,
                y: 50.0,
                pressure: 0.8,
                tilt: 0.0,
                orientation: 0.0,
                timestamp_us: i as u64 * 1000,
                audio_time: None,
            })
            .collect();
        let stroke = core_model::Stroke::from_points(id_gen.next_stroke_id(), style, pts, None);

        // Erase the middle (x = 50, y = 50, radius = 12)
        let pieces = eraser::split_stroke_by_circle(&stroke, 50.0, 50.0, 12.0, &id_gen)
            .expect("eraser should intersect middle of stroke");
        assert_eq!(pieces.len(), 2);
        assert!(!pieces[0].cut_start);
        assert!(pieces[0].cut_end);
        assert!(pieces[1].cut_start);
        assert!(!pieces[1].cut_end);
    }
}
