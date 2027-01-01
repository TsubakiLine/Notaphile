pub mod bundle;
pub mod library;
pub mod models;

pub use bundle::{
    decode_rnote, delete_rnote_files, encode_rnote, load_rnote_with_recovery, save_rnote_atomic,
};
pub use library::{LibraryStore, TRASH_RETENTION_MS};
pub use models::{
    Divider, LibraryFilter, LibraryViewMode, NoteRecord, SortOrder, Subject, ThumbnailSummary,
    UserPreferences,
};

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::{
        ColorRgba, IdGenerator, NoteDocument, Stroke, StrokePoint, StrokeStyle, TextBoxItem,
    };
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("notaphile_test_{tag}_{nanos}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rnote_bundle_roundtrip_crc_and_backup_crash_recovery() {
        let dir = temp_dir("bundle");
        let ids = IdGenerator::default();
        let mut doc = NoteDocument::new_default(&ids, "Crash Recovery Note");
        let mut s = Stroke::new(ids.next_stroke_id(), StrokeStyle::default());
        s.push_point(StrokePoint {
            x: 100.0,
            y: 120.0,
            pressure: 0.7,
            tilt: 0.2,
            orientation: 0.1,
            timestamp_us: 1000,
            audio_time: None,
        });
        doc.pages[0].strokes.push(s);

        // Save v1 -> Save v2 (creates .bak with v1)
        save_rnote_atomic(&dir, &doc).unwrap();
        doc.title = "Updated Title".to_string();
        save_rnote_atomic(&dir, &doc).unwrap();

        let (main_path, _, _) = bundle::note_paths(&dir, doc.id);
        // Corrupt main .rnote file -> recovery must load backup cleanly!
        let mut corrupt = fs::read(&main_path).unwrap();
        let last = corrupt.len() - 1;
        corrupt[last] ^= 0xFF;
        assert!(decode_rnote(&corrupt).is_err());
        fs::write(&main_path, &corrupt).unwrap();

        let recovered = load_rnote_with_recovery(&dir, doc.id).unwrap();
        assert_eq!(recovered.pages[0].strokes.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn library_hierarchy_search_trash_and_30day_purge() {
        let dir = temp_dir("library");
        let store = LibraryStore::open(&dir).unwrap();
        let ids = IdGenerator::default();

        let div = store.create_divider("University").unwrap();
        store.toggle_divider_collapsed(div).unwrap();
        assert!(store.list_dividers().unwrap()[0].collapsed);

        let subj_math = store.create_subject(Some(div), "Calculus", "#2563EB").unwrap();
        let subj_bio = store.create_subject(Some(div), "Biology", "#16A34A").unwrap();

        let mut doc1 = NoteDocument::new_default(&ids, "Derivatives Lecture");
        let mut tb = TextBoxItem::new(ids.next_text_box_id(), 50.0, 50.0, ColorRgba::BLACK);
        tb.text = "Chain rule and implicit differentiation".to_string();
        doc1.pages[0].text_boxes.push(tb);
        doc1.pages[0].bookmarked = true;
        store.save_note(&doc1, Some(subj_math), 1_000_000).unwrap();

        let doc2 = NoteDocument::new_default(&ids, "Cell Mitosis");
        store.save_note(&doc2, Some(subj_bio), 2_000_000).unwrap();

        // Instant search across subject name, typed text, and bookmarks
        assert_eq!(
            store
                .query_notes(LibraryFilter::AllNotes, SortOrder::ModifiedDesc, "Calculus")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .query_notes(LibraryFilter::AllNotes, SortOrder::ModifiedDesc, "chain rule")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .query_notes(LibraryFilter::AllNotes, SortOrder::ModifiedDesc, "bookmark")
                .unwrap()
                .len(),
            1
        );

        // Favorites & Sort by Name
        store.set_favorite(doc2.id, true).unwrap();
        assert_eq!(
            store
                .query_notes(LibraryFilter::Favorites, SortOrder::NameAsc, "")
                .unwrap()
                .len(),
            1
        );
        let sorted_names = store
            .query_notes(LibraryFilter::AllNotes, SortOrder::NameAsc, "")
            .unwrap();
        assert_eq!(sorted_names[0].title, "Cell Mitosis");

        // Thumbnail cached
        assert!(store.load_thumbnail(doc1.id).is_some());

        // Trash, restore, and 30-day expiry purge
        store.trash_note(doc2.id, 3_000_000).unwrap();
        assert_eq!(
            store
                .query_notes(LibraryFilter::Trash, SortOrder::ModifiedDesc, "")
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .query_notes(LibraryFilter::AllNotes, SortOrder::ModifiedDesc, "")
                .unwrap()
                .len(),
            1
        );

        // Still before 30 days -> not purged
        assert_eq!(
            store
                .purge_expired_trash(3_000_000 + TRASH_RETENTION_MS - 1)
                .unwrap(),
            0
        );
        // At 30 days -> permanently purged
        assert_eq!(
            store
                .purge_expired_trash(3_000_000 + TRASH_RETENTION_MS)
                .unwrap(),
            1
        );
        assert_eq!(
            store
                .query_notes(LibraryFilter::Trash, SortOrder::ModifiedDesc, "")
                .unwrap()
                .len(),
            0
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_preferences_roundtrip_persistence() {
        let dir = temp_dir("prefs");
        {
            let store = LibraryStore::open(&dir).unwrap();
            assert!(store.load_preferences().is_none());
            let mut prefs = UserPreferences {
                recent_colors: vec![ColorRgba::from_rgba8(11, 22, 33, 255)],
                favorite_colors: vec![
                    ColorRgba::from_rgba8(1, 2, 3, 255),
                    ColorRgba::from_rgba8(4, 5, 6, 255),
                    ColorRgba::from_rgba8(7, 8, 9, 255),
                    ColorRgba::from_rgba8(10, 11, 12, 255),
                ],
                favorite_sizes: vec![1.0, 2.5, 5.0, 10.0],
                note_brush_smoothing: 78,
                note_brush_width_pt: 4.5,
                smoothing: 18,
                last_art_brush: core_model::BrushKind::GPen,
                art_brush_widths: core_model::BrushKind::ALL.map(|b| b.default_width_pt()),
                art_brush_smoothings: core_model::BrushKind::ALL.map(|b| b.default_smoothing()),
                pen_style: StrokeStyle::default(),
                pencil_style: StrokeStyle::default(),
                highlighter_style: StrokeStyle::default(),
                pressure_curve: core_model::PressureCurve::default(),
                auto_shape_enabled: false,
                stylus_only_drawing: true,
                dark_mode: true,
                image_aspect_locked: false,
                eraser_mode: core_model::EraserMode::Whole,
                eraser_radius_pt: 22.0,
            };
            prefs.art_brush_widths[2] = 7.5;
            store.save_preferences(&prefs).unwrap();
        }

        let reopened = LibraryStore::open(&dir).unwrap();
        let loaded = reopened.load_preferences().expect("prefs should persist");
        assert_eq!(loaded.note_brush_smoothing, 78);
        assert!((loaded.note_brush_width_pt - 4.5).abs() < 1e-4);
        assert_eq!(loaded.recent_colors.len(), 1);
        assert_eq!(loaded.recent_colors[0].to_rgba8(), [11, 22, 33, 255]);
        assert_eq!(loaded.favorite_colors.len(), 4);
        assert_eq!(loaded.favorite_colors[3].to_rgba8(), [10, 11, 12, 255]);
        assert_eq!(loaded.favorite_sizes, vec![1.0, 2.5, 5.0, 10.0]);
        assert!((loaded.art_brush_widths[2] - 7.5).abs() < 1e-4);
        assert!(loaded.dark_mode);
        assert!(!loaded.image_aspect_locked);
        assert_eq!(loaded.eraser_mode, core_model::EraserMode::Whole);
        assert!((loaded.eraser_radius_pt - 22.0).abs() < 1e-4);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn obsidian_canvas_saves_indexes_searches_and_generates_thumbnail() {
        let dir = temp_dir("obsidian_canvas");
        let store = LibraryStore::open(&dir).unwrap();
        let id_gen = IdGenerator::new(10);
        let mut canvas = NoteDocument::new_obsidian_canvas(&id_gen, "Architecture Board");
        let c1 = canvas.canvas_board.nodes[0].id;
        if let Some(node) = canvas.canvas_board.node_mut(c1) {
            if let core_model::CanvasNodeKind::Card { title, body, .. } = &mut node.kind {
                *title = "Quantum Notes".to_string();
                *body = "Entanglement diagram".to_string();
            }
        }
        let link_id = id_gen.next_canvas_node_id();
        canvas.canvas_board.nodes.push(core_model::CanvasNode::new_note_link(
            link_id,
            400.0,
            80.0,
            core_model::NoteId(77),
            "Linear Algebra",
        ));
        canvas.canvas_board.edges.push(core_model::CanvasEdge {
            id: id_gen.next_canvas_edge_id(),
            from_node: c1,
            from_side: core_model::CanvasSide::Right,
            to_node: link_id,
            to_side: core_model::CanvasSide::Left,
            label: "builds on".to_string(),
            color: core_model::CanvasColor::Green,
            arrow_end: true,
        });

        store.save_note(&canvas, None, 1_000_000).unwrap();

        let reloaded = store.load_note(canvas.id).unwrap();
        assert!(reloaded.obsidian_canvas);
        assert_eq!(reloaded.canvas_board.nodes.len(), 2);
        assert_eq!(reloaded.canvas_board.edges.len(), 1);

        let hits = store
            .query_notes(LibraryFilter::AllNotes, SortOrder::ModifiedDesc, "Entanglement")
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].template_label, "Canvas");

        let thumb = store.load_thumbnail(canvas.id).expect("canvas thumbnail");
        assert!(thumb.canvas_cards.len() >= 2); // 2 node cards
        assert!(thumb.stroke_polylines.len() >= 1); // 1 edge

        let _ = fs::remove_dir_all(&dir);
    }
}
