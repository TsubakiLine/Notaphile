//! PDF import tile caching, pure-Rust vector PDF export (`lopdf`), and PNG page export.

pub mod export_pdf;
pub mod export_png;
pub mod tile_cache;

pub use export_pdf::{export_note_to_pdf, parse_pdf_page_dimensions, PdfExportOptions};
pub use export_png::export_page_to_png;
pub use tile_cache::{
    quantize_zoom_bucket, target_tile_pixels, PdfRenderedTile, PdfTileCache, PdfTileKey,
    MAX_TILE_EDGE_PX, ZOOM_BUCKETS_PERCENT,
};

use core_model::PageSize;

/// Returns `(width_pt, height_pt)` for a `PageSize`.
pub fn pdf_page_dimensions(size: PageSize) -> (f32, f32) {
    size.dimensions()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::{
        ColorRgba, IdGenerator, ImageItem, NoteDocument, PaperTemplate, PenMode, ShapeKind,
        ShapeMeta, StickyColor, StickyNoteItem, Stroke, StrokePattern, StrokePoint, StrokeStyle,
        StrokeTool, TextAlign, TextBoxItem,
    };
    use lopdf::Document;
    use std::collections::HashMap;

    fn make_rich_test_doc() -> NoteDocument {
        let id_gen = IdGenerator::new(1);
        let mut doc = NoteDocument::new_default(&id_gen, "Vector Export Spec");

        // Page 0: Pen + Highlighter + Dashed Shape w/ fill + Image + Sticky Note + TextBox
        let mut pen = Stroke::new(
            id_gen.next_stroke_id(),
            StrokeStyle {
                tool: StrokeTool::Pen,
                pen_mode: PenMode::PressureSensitive,
                pattern: StrokePattern::Solid,
                color: ColorRgba::from_rgba8(20, 30, 80, 255),
                width_pt: 3.5,
                ..StrokeStyle::default()
            },
        );
        for i in 0..8 {
            pen.push_point(StrokePoint {
                x: 60.0 + i as f32 * 25.0,
                y: 120.0 + (i as f32 * 0.6).sin() * 18.0,
                pressure: 0.25 + (i as f32 / 8.0) * 0.7,
                tilt: 0.2,
                orientation: 0.0,
                timestamp_us: i as u64 * 4_000,
                audio_time: None,
            });
        }

        let mut hl = Stroke::new(
            id_gen.next_stroke_id(),
            StrokeStyle {
                tool: StrokeTool::Highlighter,
                pen_mode: PenMode::Fixed,
                pattern: StrokePattern::Solid,
                color: ColorRgba::from_rgba8(255, 230, 50, 255),
                width_pt: 16.0,
                opacity: 0.36,
                ..StrokeStyle::default()
            },
        );
        for x in [70.0, 140.0, 210.0, 280.0] {
            hl.push_point(StrokePoint {
                x,
                y: 122.0,
                pressure: 1.0,
                tilt: 0.0,
                orientation: 0.0,
                timestamp_us: 0,
                audio_time: None,
            });
        }

        let mut rect_shape = Stroke::new(
            id_gen.next_stroke_id(),
            StrokeStyle {
                tool: StrokeTool::Pen,
                pen_mode: PenMode::Fixed,
                pattern: StrokePattern::Dashed,
                color: ColorRgba::from_rgba8(40, 110, 220, 255),
                width_pt: 2.0,
                ..StrokeStyle::default()
            },
        );
        rect_shape.shape = Some(ShapeMeta {
            kind: ShapeKind::Rectangle,
            closed: true,
            fill_color: Some(ColorRgba::from_rgba8(40, 110, 220, 64)),
            control_points: vec![(80.0, 220.0), (280.0, 320.0)],
        });
        for (x, y) in [
            (80.0, 220.0),
            (280.0, 220.0),
            (280.0, 320.0),
            (80.0, 320.0),
            (80.0, 220.0),
        ] {
            rect_shape.push_point(StrokePoint {
                x,
                y,
                pressure: 1.0,
                tilt: 0.0,
                orientation: 0.0,
                timestamp_us: 0,
                audio_time: None,
            });
        }

        doc.pages[0].strokes.extend([hl, rect_shape, pen]);
        let mut img = ImageItem::new_placeholder_sample(id_gen.next_image_id(), 320.0, 140.0);
        img.rotation_rad = 0.1;
        img.caption = "Figure 1".to_string();
        doc.pages[0].images.push(img);

        let mut sticky = StickyNoteItem::new(
            id_gen.next_sticky_id(),
            320.0,
            260.0,
            StickyColor::Yellow,
        );
        sticky.text = "Remember Tab S10".to_string();
        doc.pages[0].sticky_notes.push(sticky);

        let mut tb = TextBoxItem::new(id_gen.next_text_box_id(), 70.0, 380.0, ColorRgba::BLACK);
        tb.text = "Heading\nChecklist item".to_string();
        tb.bold = true;
        tb.underline = true;
        tb.align = TextAlign::Left;
        doc.pages[0].text_boxes.push(tb);
        doc.pages[1].template_override = Some(PaperTemplate::Blank);

        doc
    }

    #[test]
    fn export_vector_pdf_roundtrips_via_lopdf() {
        let doc = make_rich_test_doc();
        let bytes = export_note_to_pdf(&doc, &HashMap::new(), &PdfExportOptions::default())
            .expect("export pdf");
        assert!(bytes.starts_with(b"%PDF-"));

        let parsed = Document::load_mem(&bytes).expect("reload generated PDF");
        let pages = parsed.get_pages();
        assert_eq!(pages.len(), 2);

        let page1_id = pages[&1];
        let content_bytes = parsed.get_page_content(page1_id);
        let content_str = String::from_utf8_lossy(&content_bytes);
        assert!(content_str.contains(" c\n") || content_str.contains(" c\r"), "expected cubic Bezier curves");
        assert!(content_str.contains(" gs\n"), "expected ExtGState transparency/multiply");
        assert!(content_str.contains("/RN_IM_0 Do"), "expected Image XObject draw");
        assert!(content_str.contains("Tj"), "expected text Tj operator");
    }

    #[test]
    fn export_pdf_page_range_and_imported_pdf_overlay() {
        let base_doc = make_rich_test_doc();
        let base_pdf =
            export_note_to_pdf(&base_doc, &HashMap::new(), &PdfExportOptions::default())
                .expect("base pdf");

        let dims = parse_pdf_page_dimensions(&base_pdf).expect("parse page dims");
        assert_eq!(dims.len(), 2);
        assert!((dims[0].0 - 595.28).abs() < 0.2);

        let id_gen = IdGenerator::new(100);
        let mut annotated = NoteDocument::new_default(&id_gen, "Annotated PDF");
        annotated.pages.clear();
        annotated.append_pdf_pages(&id_gen, "sample_pdf", &dims);
        assert_eq!(annotated.pages.len(), 2);

        let mut overlay_stroke = Stroke::new(id_gen.next_stroke_id(), StrokeStyle::default());
        overlay_stroke.push_point(StrokePoint {
            x: 100.0,
            y: 100.0,
            pressure: 0.8,
            tilt: 0.0,
            orientation: 0.0,
            timestamp_us: 10,
            audio_time: None,
        });
        overlay_stroke.push_point(StrokePoint {
            x: 220.0,
            y: 150.0,
            pressure: 0.9,
            tilt: 0.0,
            orientation: 0.0,
            timestamp_us: 20,
            audio_time: None,
        });
        annotated.pages[0].strokes.push(overlay_stroke);

        let mut blobs = HashMap::new();
        blobs.insert("sample_pdf".to_string(), base_pdf);

        let merged_pdf = export_note_to_pdf(
            &annotated,
            &blobs,
            &PdfExportOptions {
                page_range: Some(0..=0),
                include_paper_template: true,
            },
        )
        .expect("export overlaid range");

        let parsed = Document::load_mem(&merged_pdf).expect("reload merged pdf");
        assert_eq!(parsed.get_pages().len(), 1);
        let page1_id = parsed.get_pages()[&1];
        let content_bytes = parsed.get_page_content(page1_id);
        let content_str = String::from_utf8_lossy(&content_bytes);
        // Must contain both original text/image content AND newly drawn overlay curves.
        assert!(content_str.contains("/RN_IM_0 Do"));
        assert!(content_str.contains(" c\n"));
    }

    #[test]
    fn parse_pdf_dimensions_extracts_mediabox() {
        let doc = make_rich_test_doc();
        let bytes = export_note_to_pdf(&doc, &HashMap::new(), &PdfExportOptions::default())
            .expect("export pdf");
        let dims = parse_pdf_page_dimensions(&bytes).expect("parse page dims");
        assert_eq!(dims.len(), 2);
        assert!((dims[0].0 - 595.28).abs() < 0.1);
        assert!((dims[0].1 - 841.89).abs() < 0.1);
    }

    #[test]
    fn export_page_to_png_produces_valid_png() {
        let doc = make_rich_test_doc();
        let png = export_page_to_png(&doc, 0, 1.0, None).expect("png export");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.len() > 256);
    }

    #[test]
    fn tile_cache_lru_eviction() {
        let mut cache = PdfTileCache::new(100);
        let k1 = PdfTileKey::new("a", 0, 1.0);
        let k2 = PdfTileKey::new("a", 1, 1.5);
        let k3 = PdfTileKey::new("a", 2, 2.0);
        assert_eq!(k1.scale_bucket, 100);
        assert_eq!(k2.scale_bucket, 150);

        assert!(cache
            .insert(
                k1.clone(),
                PdfRenderedTile {
                    width_px: 1,
                    height_px: 10,
                    rgba: vec![0; 40]
                }
            )
            .is_empty());
        assert!(cache
            .insert(
                k2.clone(),
                PdfRenderedTile {
                    width_px: 1,
                    height_px: 10,
                    rgba: vec![0; 40]
                }
            )
            .is_empty());
        // Touch k1 so k2 becomes least-recently-used.
        assert!(cache.get(&k1).is_some());

        let evicted = cache.insert(
            k3.clone(),
            PdfRenderedTile {
                width_px: 1,
                height_px: 10,
                rgba: vec![0; 40],
            },
        );
        assert_eq!(evicted, vec![k2]);
        assert!(cache.contains(&k1));
        assert!(cache.contains(&k3));
    }
}
