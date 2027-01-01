pub mod canvas;
pub mod color;
pub mod command;
pub mod document;
pub mod id;
pub mod media;
pub mod paper;
pub mod stroke;
pub mod tool;
pub mod viewport;

pub use canvas::{
    snap_to_grid, CanvasBoard, CanvasColor, CanvasEdge, CanvasNode, CanvasNodeKind, CanvasSide,
    CardTextStyle, CANVAS_GRID_STEP,
};
pub use color::ColorRgba;
pub use command::{EditCommand, UndoStack, MAX_UNDO_STEPS};
pub use document::{NoteDocument, Page, PdfPageSource};
pub use id::{
    CanvasEdgeId, CanvasNodeId, GroupId, IdGenerator, ImageId, NoteId, PageId, RecordingId,
    StickyNoteId, StrokeId, TextBoxId,
};
pub use media::{
    AudioRecordingMeta, ClipboardPayload, FontFamily, ImageItem, ListStyle, StickyColor,
    StickyNoteItem, StickyRuling, TextAlign, TextBoxItem, TranscriptSegment,
};
pub use paper::{GridSpacing, LineSpacing, PageSize, PaperBackground, PaperTemplate};
pub use stroke::{
    AudioTimestamp, BrushKind, PenMode, PressureCurve, PressureCurvePreset, Rect, ShapeKind,
    ShapeMeta, Stroke, StrokePattern, StrokePoint, StrokeStyle, StrokeTool,
};
pub use tool::{
    ActiveTool, EraserMode, FavoritePreset, FavoritesTray, LaserColor, LaserMode, LassoMode,
    ScrollMode, TrayDock,
};
pub use viewport::{ViewportState, MAX_ZOOM, MIN_ZOOM};

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_stroke(id_gen: &IdGenerator, x0: f32) -> Stroke {
        let mut s = Stroke::new(id_gen.next_stroke_id(), StrokeStyle::default());
        s.push_point(StrokePoint {
            x: x0,
            y: 50.0,
            pressure: 0.5,
            tilt: 0.0,
            orientation: 0.0,
            timestamp_us: 1000,
            audio_time: None,
        });
        s.push_point(StrokePoint {
            x: x0 + 20.0,
            y: 70.0,
            pressure: 0.6,
            tilt: 0.0,
            orientation: 0.0,
            timestamp_us: 5000,
            audio_time: None,
        });
        s
    }

    #[test]
    fn viewport_screen_world_round_trip() {
        let vp = ViewportState {
            camera_x: -140.5,
            camera_y: 82.25,
            zoom: 1.75,
            viewport_width_px: 2800.0,
            viewport_height_px: 1752.0,
            density: 2.0,
        };
        let (wx, wy) = vp.screen_to_world(1234.0, 567.5);
        let (sx, sy) = vp.world_to_screen(wx, wy);
        assert!((sx - 1234.0).abs() < 1e-3);
        assert!((sy - 567.5).abs() < 1e-3);
    }

    #[test]
    fn viewport_zoom_anchor_invariance_and_clamp() {
        let mut vp = ViewportState::new(2800.0, 1752.0, 2.0);
        let anchor = (950.0, 640.0);
        let before = vp.screen_to_world(anchor.0, anchor.1);

        vp.zoom_around_screen_point(2.2, anchor.0, anchor.1);
        let after = vp.screen_to_world(anchor.0, anchor.1);
        assert!((before.0 - after.0).abs() < 1e-3);
        assert!((before.1 - after.1).abs() < 1e-3);

        vp.zoom_around_screen_point(100.0, anchor.0, anchor.1);
        assert!((vp.zoom - MAX_ZOOM).abs() < 1e-6);
        let clamped_high = vp.screen_to_world(anchor.0, anchor.1);
        assert!((before.0 - clamped_high.0).abs() < 1e-3);
        assert!((before.1 - clamped_high.1).abs() < 1e-3);

        vp.zoom_around_screen_point(0.001, anchor.0, anchor.1);
        assert!((vp.zoom - MIN_ZOOM).abs() < 1e-6);
        let clamped_low = vp.screen_to_world(anchor.0, anchor.1);
        assert!((before.0 - clamped_low.0).abs() < 1e-2);
        assert!((before.1 - clamped_low.1).abs() < 1e-2);
    }

    #[test]
    fn document_multi_page_layout_and_culling() {
        let ids = IdGenerator::default();
        let doc = NoteDocument::new_default(&ids, "Physics Notes");
        let p0 = doc.page_rect(0).unwrap();
        let p1 = doc.page_rect(1).unwrap();

        assert!((p0.min_y - 0.0).abs() < 1e-4);
        assert!((p1.min_y - (p0.height() + doc.page_gap_pt)).abs() < 1e-4);

        let hit = doc.page_at_world_point(0.0, p1.min_y + 100.0).unwrap();
        assert_eq!(hit.0, 1);
        assert!((hit.1 .0 - p1.width() * 0.5).abs() < 1e-3);
        assert!((hit.1 .1 - 100.0).abs() < 1e-3);

        assert!(doc.page_at_world_point(0.0, p0.max_y + 5.0).is_none());

        let view = Rect::from_xywh(-300.0, p1.min_y + 10.0, 600.0, 300.0);
        let visible = doc.visible_pages(view);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].0, 1);

        // Horizontal single-page layout
        let h0 = doc.page_rect_for_mode(0, ScrollMode::HorizontalSinglePage).unwrap();
        let h1 = doc.page_rect_for_mode(1, ScrollMode::HorizontalSinglePage).unwrap();
        assert!(h1.min_x > h0.max_x);
        assert!((h1.min_y - 0.0).abs() < 1e-4);
    }

    #[test]
    fn undo_stack_commands_media_and_page_ops() {
        let ids = IdGenerator::default();
        let mut doc = NoteDocument::new_default(&ids, "Undo Test");
        let mut stack = UndoStack::default();

        for i in 0..140 {
            let s = dummy_stroke(&ids, i as f32 * 5.0);
            stack.execute(
                EditCommand::AddStroke {
                    page_idx: 0,
                    stroke: s,
                },
                &mut doc,
            );
        }
        assert_eq!(stack.undo_len(), MAX_UNDO_STEPS);

        let mut tb = TextBoxItem::new(ids.next_text_box_id(), 40.0, 80.0, ColorRgba::BLACK);
        tb.text = "Item 1\nItem 2".to_string();
        tb.toggle_checklist_line(1);
        assert_eq!(tb.checklist_states, vec![false, true]);

        let img = ImageItem::new_placeholder_sample(ids.next_image_id(), 100.0, 120.0);
        let sticky = StickyNoteItem::new(ids.next_sticky_id(), 250.0, 150.0, StickyColor::Yellow);

        stack.execute(
            EditCommand::AddElements {
                page_idx: 0,
                strokes: vec![],
                text_boxes: vec![tb],
                images: vec![img],
                sticky_notes: vec![sticky],
            },
            &mut doc,
        );
        assert_eq!(doc.pages[0].text_boxes.len(), 1);
        assert_eq!(doc.pages[0].images.len(), 1);
        assert_eq!(doc.pages[0].sticky_notes.len(), 1);

        let p0_id = doc.pages[0].id;
        stack.execute(
            EditCommand::ReorderPage {
                from_idx: 0,
                to_idx: 1,
            },
            &mut doc,
        );
        assert_eq!(doc.pages[1].id, p0_id);
        assert!(stack.undo(&mut doc));
        assert_eq!(doc.pages[0].id, p0_id);
        assert!(stack.undo(&mut doc));
        assert!(doc.pages[0].text_boxes.is_empty());
    }

    #[test]
    fn obsidian_canvas_nodes_groups_edges_and_undo_redo() {
        let id_gen = IdGenerator::new(1);
        let mut doc = NoteDocument::new_obsidian_canvas(&id_gen, "Research Map");
        assert!(doc.obsidian_canvas);
        assert!(doc.infinite_canvas);
        assert_eq!(doc.canvas_board.nodes.len(), 1); // starter card

        let before = doc.canvas_board.clone();
        let mut after = before.clone();

        let grp_id = id_gen.next_canvas_node_id();
        let card_id = id_gen.next_canvas_node_id();
        let link_id = id_gen.next_canvas_node_id();
        let edge_id = id_gen.next_canvas_edge_id();

        after.nodes.push(CanvasNode::new_group(grp_id, 0.0, 0.0, "Cluster A"));
        after.nodes.push(CanvasNode::new_card(card_id, 40.0, 40.0, "Idea 1"));
        after.nodes.push(CanvasNode::new_note_link(
            link_id,
            500.0,
            60.0,
            NoteId(99),
            "Linked Lecture",
        ));
        after.edges.push(CanvasEdge {
            id: edge_id,
            from_node: card_id,
            from_side: CanvasSide::Right,
            to_node: link_id,
            to_side: CanvasSide::Left,
            label: "references".to_string(),
            color: CanvasColor::Cyan,
            arrow_end: true,
        });

        // Translating the group moves the contained card, not the outside link node.
        after.translate_node(grp_id, 100.0, 50.0);
        assert_eq!(after.node(card_id).unwrap().rect.min_x, 140.0);
        assert_eq!(after.node(card_id).unwrap().rect.min_y, 90.0);
        assert_eq!(after.node(link_id).unwrap().rect.min_x, 500.0);

        let mut stack = UndoStack::default();
        stack.execute(
            EditCommand::UpdateCanvas {
                before,
                after: after.clone(),
            },
            &mut doc,
        );
        assert_eq!(doc.canvas_board.nodes.len(), 4);
        assert_eq!(doc.canvas_board.edges.len(), 1);

        // Removing a node cascades its connected edges.
        let mut removed = doc.canvas_board.clone();
        removed.remove_node(link_id);
        assert!(removed.edges.is_empty());

        // Undo/redo restores board state cleanly.
        assert!(stack.undo(&mut doc));
        assert_eq!(doc.canvas_board.nodes.len(), 1);
        assert!(stack.redo(&mut doc));
        assert_eq!(doc.canvas_board.nodes.len(), 4);
    }

    #[test]
    fn max_element_id_tracks_highest_id_across_document() {
        let id_gen = IdGenerator::new(1);
        let mut doc = NoteDocument::new_obsidian_canvas(&id_gen, "IDs");
        assert!(doc.max_element_id() >= doc.id.0);

        doc.pages[0].sticky_notes.push(StickyNoteItem {
            id: StickyNoteId(500),
            rect: Rect::from_xywh(0.0, 0.0, 100.0, 100.0),
            text: String::new(),
            color: StickyColor::Yellow,
            ruling: StickyRuling::Blank,
            group_id: None,
        });
        assert_eq!(doc.max_element_id(), 500);

        doc.recordings.push(AudioRecordingMeta {
            id: RecordingId(777),
            name: "Rec".to_string(),
            file_name: "rec_777.wav".to_string(),
            duration_ms: 1000,
            sample_rate_hz: 48000,
            waveform_peaks: Vec::new(),
            transcript: Vec::new(),
        });
        assert_eq!(doc.max_element_id(), 777);

        doc.canvas_board.edges.push(CanvasEdge {
            id: CanvasEdgeId(999),
            from_node: CanvasNodeId(1),
            from_side: CanvasSide::Right,
            to_node: CanvasNodeId(2),
            to_side: CanvasSide::Left,
            label: String::new(),
            color: CanvasColor::Cyan,
            arrow_end: true,
        });
        assert_eq!(doc.max_element_id(), 999);
    }

    #[test]
    fn canvas_grid_snapping_helpers() {
        assert_eq!(snap_to_grid(29.0, CANVAS_GRID_STEP), 20.0);
        assert_eq!(snap_to_grid(31.0, CANVAS_GRID_STEP), 40.0);
        assert_eq!(snap_to_grid(-11.0, CANVAS_GRID_STEP), -20.0);
        assert_eq!(snap_to_grid(13.5, 0.0), 13.5);
        assert_eq!(snap_to_grid(13.5, -5.0), 13.5);
        assert_eq!(snap_to_grid(13.5, f32::NAN), 13.5);

        let id_gen = IdGenerator::new(1);
        let card_id = id_gen.next_canvas_node_id();
        let mut board = CanvasBoard::default();
        let card = CanvasNode::new_card(card_id, 13.0, 27.0, "Snapped");
        assert_eq!(card.rect.min_x, 20.0);
        assert_eq!(card.rect.min_y, 20.0);
        assert_eq!(card.rect.width(), 260.0);
        assert_eq!(card.rect.height(), 140.0);
        board.nodes.push(card);

        board.translate_node(card_id, 7.0, -9.0);
        board.snap_node_position(card_id, CANVAS_GRID_STEP);
        let n = board.node(card_id).unwrap();
        assert_eq!(n.rect.min_x, 20.0);
        assert_eq!(n.rect.min_y, 20.0);

        board.node_mut(card_id).unwrap().rect.max_x = 125.0; // w = 105 < 120
        board.node_mut(card_id).unwrap().rect.max_y = 95.0; // h = 75 -> 80
        board.snap_node_size(card_id, CANVAS_GRID_STEP, 120.0, 60.0);
        let n = board.node(card_id).unwrap();
        assert_eq!(n.rect.width(), 120.0);
        assert_eq!(n.rect.height(), 80.0);
    }
}
