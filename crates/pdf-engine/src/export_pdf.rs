use core_model::{
    BrushKind, ColorRgba, FontFamily, ImageItem, ListStyle, NoteDocument, PaperBackground,
    PaperTemplate, PenMode, Stroke, StrokePattern, StrokePoint,
    StrokeTool, TextAlign, TextBoxItem,
};
use image::{imageops, RgbaImage};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::RangeInclusive;

/// Configuration for pure-Rust vector PDF export.
#[derive(Clone, Debug)]
pub struct PdfExportOptions {
    /// Optional 0-based inclusive page range. `None` exports all pages in the document.
    pub page_range: Option<RangeInclusive<usize>>,
    /// Whether to draw paper fill & ruling templates on non-PDF pages.
    pub include_paper_template: bool,
}

impl Default for PdfExportOptions {
    fn default() -> Self {
        Self {
            page_range: None,
            include_paper_template: true,
        }
    }
}

/// Parses a PDF byte slice with `lopdf` and returns `(width_pt, height_pt)` for every page.
pub fn parse_pdf_page_dimensions(pdf_bytes: &[u8]) -> Result<Vec<(f32, f32)>, String> {
    let doc = Document::load_mem(pdf_bytes).map_err(|e| format!("parse PDF failed: {e}"))?;
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err("PDF contains zero pages".to_string());
    }
    let mut dims = Vec::with_capacity(pages.len());
    for page_id in pages.values() {
        let (llx, lly, urx, ury) = extract_page_box(&doc, *page_id);
        let w = (urx - llx).abs().max(72.0);
        let h = (ury - lly).abs().max(72.0);
        dims.push((w, h));
    }
    Ok(dims)
}

/// Exports `doc` (all pages or `opts.page_range`) as a compressed vector PDF byte buffer.
pub fn export_note_to_pdf(
    doc: &NoteDocument,
    pdf_blobs: &HashMap<String, Vec<u8>>,
    opts: &PdfExportOptions,
) -> Result<Vec<u8>, String> {
    if doc.pages.is_empty() {
        return Err("Cannot export a note with zero pages".to_string());
    }

    let total_pages = doc.pages.len();
    let range = match &opts.page_range {
        Some(r) => {
            let start = (*r.start()).min(total_pages - 1);
            let end = (*r.end()).min(total_pages - 1);
            if start > end {
                return Err("Selected page range is empty".to_string());
            }
            start..=end
        }
        None => 0..=(total_pages - 1),
    };

    let mut parsed_sources: HashMap<String, Document> = HashMap::new();
    for page_idx in range.clone() {
        if let Some(bg) = &doc.pages[page_idx].pdf_background {
            if !parsed_sources.contains_key(&bg.pdf_id) {
                if let Some(raw) = pdf_blobs.get(&bg.pdf_id) {
                    match Document::load_mem(raw) {
                        Ok(src_doc) => {
                            parsed_sources.insert(bg.pdf_id.clone(), src_doc);
                        }
                        Err(err) => {
                            log::warn!("Skipping source PDF merge for `{}`: {err}", bg.pdf_id);
                        }
                    }
                }
            }
        }
    }

    let mut out = Document::with_version("1.5");
    let pages_root_id = out.new_object_id();
    let mut page_ids = Vec::with_capacity(range.end() - range.start() + 1);

    // Pre-register standard PDF Type1 fonts shared across pages.
    let font_ids = register_standard_fonts(&mut out);
    // Reuse object-ID remap tables per source PDF so shared fonts/images aren't duplicated per page.
    let mut source_id_maps: HashMap<String, HashMap<ObjectId, ObjectId>> = HashMap::new();

    for page_idx in range {
        let page = &doc.pages[page_idx];
        let (page_w, page_h) = page.size.dimensions();
        let bg = doc.effective_background(page_idx);
        let tpl = doc.effective_template(page_idx);

        // If this page references an imported PDF page and we have its source bytes, clone it.
        let mut cloned_page_dict: Option<(Dictionary, (f32, f32, f32, f32))> = None;
        if let Some(pdf_bg) = &page.pdf_background {
            if let Some(src_doc) = parsed_sources.get(&pdf_bg.pdf_id) {
                let src_pages = src_doc.get_pages();
                let target_page_id = src_pages
                    .get(&(pdf_bg.page_index + 1))
                    .copied()
                    .or_else(|| src_pages.values().nth(pdf_bg.page_index as usize).copied());
                if let Some(src_page_id) = target_page_id {
                    let src_box = extract_page_box(src_doc, src_page_id);
                    if let Ok(src_dict) = src_doc.get_dictionary(src_page_id) {
                        let id_map = source_id_maps.entry(pdf_bg.pdf_id.clone()).or_default();
                        if let Ok(Object::Dictionary(mut dict)) = clone_object_recursive(
                            src_doc,
                            &mut out,
                            id_map,
                            &Object::Dictionary(src_dict.clone()),
                            true,
                        ) {
                            dict.remove(b"Parent");
                            cloned_page_dict = Some((dict, src_box));
                        }
                    }
                }
            }
        }

        let is_imported_pdf = cloned_page_dict.is_some();
        let (box_llx, box_lly, box_w, box_h) = cloned_page_dict
            .as_ref()
            .map(|(_, (llx, lly, urx, ury))| {
                (*llx, *lly, (urx - llx).abs().max(1.0), (ury - lly).abs().max(1.0))
            })
            .unwrap_or((0.0, 0.0, page_w, page_h));

        let mut ext_gstates: HashMap<String, ObjectId> = HashMap::new();
        let mut xobject_images: Vec<(String, ObjectId)> = Vec::new();
        let mut ops = String::with_capacity(4096);
        ops.push_str("q\n");

        if is_imported_pdf && ((box_w - page_w).abs() > 0.5 || (box_h - page_h).abs() > 0.5 || box_llx.abs() > 0.01 || box_lly.abs() > 0.01) {
            let sx = box_w / page_w.max(1.0);
            let sy = box_h / page_h.max(1.0);
            let _ = writeln!(ops, "{sx:.5} 0 0 {sy:.5} {box_llx:.3} {box_lly:.3} cm");
        }

        if !is_imported_pdf && opts.include_paper_template {
            write_paper_background(&mut ops, page_w, page_h, bg, tpl);
        }

        // Layer 1: Under-ink shape fills & Multiply highlighters
        for stroke in &page.strokes {
            write_shape_fill(&mut out, &mut ext_gstates, &mut ops, stroke, page_h);
            if stroke.style.tool == StrokeTool::Highlighter {
                write_stroke_vector(&mut out, &mut ext_gstates, &mut ops, stroke, page_h);
            }
        }

        // Layer 2: Embedded Images
        for (idx, img) in page.images.iter().enumerate() {
            if let Some(xobj_name) =
                embed_image_xobject(&mut out, img, idx, &mut xobject_images)
            {
                write_image_draw(&mut ops, img, &xobj_name, page_h);
            }
        }

        // Layer 3: Pen, Pencil & Shape Outlines
        for stroke in &page.strokes {
            if stroke.style.tool != StrokeTool::Highlighter {
                write_stroke_vector(&mut out, &mut ext_gstates, &mut ops, stroke, page_h);
            }
        }

        // Layer 4: Typed Text Boxes (sticky notes are intentionally excluded from PDF export)
        for tb in &page.text_boxes {
            write_text_box(&mut out, &mut ext_gstates, &mut ops, tb, page_h);
        }

        ops.push_str("Q\n");

        let mut overlay_stream = Stream::new(Dictionary::new(), ops.into_bytes());
        let _ = overlay_stream.compress();
        let overlay_id = out.add_object(Object::Stream(overlay_stream));

        let page_id = if let Some((mut page_dict, _)) = cloned_page_dict {
            page_dict.set("Parent", Object::Reference(pages_root_id));
            merge_page_resources(&mut out, &mut page_dict, &font_ids, &ext_gstates, &xobject_images);
            wrap_and_append_contents(&mut out, &mut page_dict, overlay_id);
            out.add_object(Object::Dictionary(page_dict))
        } else {
            let res_dict = build_resources_dict(&font_ids, &ext_gstates, &xobject_images);
            let mut page_dict = Dictionary::new();
            page_dict.set("Type", Object::Name(b"Page".to_vec()));
            page_dict.set("Parent", Object::Reference(pages_root_id));
            page_dict.set(
                "MediaBox",
                Object::Array(vec![
                    Object::Real(0.0),
                    Object::Real(0.0),
                    Object::Real(f64::from(page_w)),
                    Object::Real(f64::from(page_h)),
                ]),
            );
            page_dict.set("Resources", Object::Dictionary(res_dict));
            page_dict.set("Contents", Object::Reference(overlay_id));
            out.add_object(Object::Dictionary(page_dict))
        };

        page_ids.push(page_id);
    }

    let mut pages_dict = Dictionary::new();
    pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
    pages_dict.set(
        "Kids",
        Object::Array(page_ids.iter().copied().map(Object::Reference).collect()),
    );
    pages_dict.set("Count", Object::Integer(page_ids.len() as i64));
    out.objects.insert(pages_root_id, Object::Dictionary(pages_dict));

    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_root_id));
    let catalog_id = out.add_object(Object::Dictionary(catalog));
    out.trailer.set("Root", Object::Reference(catalog_id));

    let mut out_bytes = Vec::new();
    out.save_to(&mut out_bytes)
        .map_err(|e| format!("save PDF failed: {e}"))?;
    Ok(out_bytes)
}

#[derive(Clone, Copy)]
struct StandardFonts {
    sans: ObjectId,
    sans_bold: ObjectId,
    sans_italic: ObjectId,
    sans_bold_italic: ObjectId,
    serif: ObjectId,
    serif_bold: ObjectId,
    mono: ObjectId,
    mono_bold: ObjectId,
}

fn register_standard_fonts(doc: &mut Document) -> StandardFonts {
    let mut add = |base_font: &[u8]| -> ObjectId {
        let mut d = Dictionary::new();
        d.set("Type", Object::Name(b"Font".to_vec()));
        d.set("Subtype", Object::Name(b"Type1".to_vec()));
        d.set("BaseFont", Object::Name(base_font.to_vec()));
        d.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        doc.add_object(Object::Dictionary(d))
    };
    StandardFonts {
        sans: add(b"Helvetica"),
        sans_bold: add(b"Helvetica-Bold"),
        sans_italic: add(b"Helvetica-Oblique"),
        sans_bold_italic: add(b"Helvetica-BoldOblique"),
        serif: add(b"Times-Roman"),
        serif_bold: add(b"Times-Bold"),
        mono: add(b"Courier"),
        mono_bold: add(b"Courier-Bold"),
    }
}

fn font_resource_name(family: FontFamily, bold: bool, italic: bool) -> &'static str {
    match (family, bold, italic) {
        (FontFamily::Sans, false, false) => "RN_F_SANS",
        (FontFamily::Sans, true, false) => "RN_F_SANS_B",
        (FontFamily::Sans, false, true) => "RN_F_SANS_I",
        (FontFamily::Sans, true, true) => "RN_F_SANS_BI",
        (FontFamily::Serif, false, _) => "RN_F_SERIF",
        (FontFamily::Serif, true, _) => "RN_F_SERIF_B",
        (FontFamily::Mono, false, _) => "RN_F_MONO",
        (FontFamily::Mono, true, _) => "RN_F_MONO_B",
    }
}

fn build_resources_dict(
    fonts: &StandardFonts,
    ext_gstates: &HashMap<String, ObjectId>,
    xobjects: &[(String, ObjectId)],
) -> Dictionary {
    let mut res = Dictionary::new();
    let mut font_dict = Dictionary::new();
    font_dict.set("RN_F_SANS", Object::Reference(fonts.sans));
    font_dict.set("RN_F_SANS_B", Object::Reference(fonts.sans_bold));
    font_dict.set("RN_F_SANS_I", Object::Reference(fonts.sans_italic));
    font_dict.set("RN_F_SANS_BI", Object::Reference(fonts.sans_bold_italic));
    font_dict.set("RN_F_SERIF", Object::Reference(fonts.serif));
    font_dict.set("RN_F_SERIF_B", Object::Reference(fonts.serif_bold));
    font_dict.set("RN_F_MONO", Object::Reference(fonts.mono));
    font_dict.set("RN_F_MONO_B", Object::Reference(fonts.mono_bold));
    res.set("Font", Object::Dictionary(font_dict));

    if !ext_gstates.is_empty() {
        let mut gs_dict = Dictionary::new();
        for (name, &id) in ext_gstates {
            gs_dict.set(name.as_bytes(), Object::Reference(id));
        }
        res.set("ExtGState", Object::Dictionary(gs_dict));
    }

    if !xobjects.is_empty() {
        let mut xobj_dict = Dictionary::new();
        for (name, id) in xobjects {
            xobj_dict.set(name.as_bytes(), Object::Reference(*id));
        }
        res.set("XObject", Object::Dictionary(xobj_dict));
    }

    res
}

fn merge_page_resources(
    doc: &mut Document,
    page_dict: &mut Dictionary,
    fonts: &StandardFonts,
    ext_gstates: &HashMap<String, ObjectId>,
    xobjects: &[(String, ObjectId)],
) {
    let mut res_dict = match page_dict.get(b"Resources").ok().cloned() {
        Some(Object::Dictionary(d)) => d,
        Some(Object::Reference(id)) => doc
            .get_dictionary(id)
            .cloned()
            .unwrap_or_else(|_| Dictionary::new()),
        _ => Dictionary::new(),
    };

    let merge_subdict = |doc: &mut Document, res: &mut Dictionary, key: &[u8], pairs: Vec<(&[u8], ObjectId)>| {
        if pairs.is_empty() {
            return;
        }
        let mut sub = match res.get(key).ok().cloned() {
            Some(Object::Dictionary(d)) => d,
            Some(Object::Reference(id)) => doc
                .get_dictionary(id)
                .cloned()
                .unwrap_or_else(|_| Dictionary::new()),
            _ => Dictionary::new(),
        };
        for (k, id) in pairs {
            sub.set(k, Object::Reference(id));
        }
        res.set(key, Object::Dictionary(sub));
    };

    merge_subdict(
        doc,
        &mut res_dict,
        b"Font",
        vec![
            (b"RN_F_SANS", fonts.sans),
            (b"RN_F_SANS_B", fonts.sans_bold),
            (b"RN_F_SANS_I", fonts.sans_italic),
            (b"RN_F_SANS_BI", fonts.sans_bold_italic),
            (b"RN_F_SERIF", fonts.serif),
            (b"RN_F_SERIF_B", fonts.serif_bold),
            (b"RN_F_MONO", fonts.mono),
            (b"RN_F_MONO_B", fonts.mono_bold),
        ],
    );

    let gs_pairs: Vec<(&[u8], ObjectId)> = ext_gstates
        .iter()
        .map(|(k, v)| (k.as_bytes(), *v))
        .collect();
    merge_subdict(doc, &mut res_dict, b"ExtGState", gs_pairs);

    let xobj_pairs: Vec<(&[u8], ObjectId)> =
        xobjects.iter().map(|(k, v)| (k.as_bytes(), *v)).collect();
    merge_subdict(doc, &mut res_dict, b"XObject", xobj_pairs);

    page_dict.set("Resources", Object::Dictionary(res_dict));
}

fn wrap_and_append_contents(
    doc: &mut Document,
    page_dict: &mut Dictionary,
    overlay_id: ObjectId,
) {
    let existing = match page_dict.get(b"Contents").ok().cloned() {
        Some(Object::Reference(id)) => vec![Object::Reference(id)],
        Some(Object::Array(arr)) => arr,
        _ => Vec::new(),
    };

    if existing.is_empty() {
        page_dict.set("Contents", Object::Reference(overlay_id));
        return;
    }

    let q_open = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), b"q\n".to_vec())));
    let q_close = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), b"\nQ\n".to_vec())));

    let mut combined = Vec::with_capacity(existing.len() + 3);
    combined.push(Object::Reference(q_open));
    combined.extend(existing);
    combined.push(Object::Reference(q_close));
    combined.push(Object::Reference(overlay_id));
    page_dict.set("Contents", Object::Array(combined));
}

fn get_or_insert_gstate(
    doc: &mut Document,
    cache: &mut HashMap<String, ObjectId>,
    alpha: f32,
    multiply: bool,
) -> String {
    let a = alpha.clamp(0.05, 1.0);
    let pct = (a * 100.0).round() as u16;
    let key = if multiply {
        format!("RN_GS_MUL_{pct}")
    } else {
        format!("RN_GS_A_{pct}")
    };
    if !cache.contains_key(&key) {
        let mut dict = Dictionary::new();
        dict.set("Type", Object::Name(b"ExtGState".to_vec()));
        dict.set("CA", Object::Real(f64::from(a)));
        dict.set("ca", Object::Real(f64::from(a)));
        if multiply {
            dict.set("BM", Object::Name(b"Multiply".to_vec()));
        }
        let id = doc.add_object(Object::Dictionary(dict));
        cache.insert(key.clone(), id);
    }
    key
}

fn write_paper_background(
    ops: &mut String,
    page_w: f32,
    page_h: f32,
    bg: PaperBackground,
    tpl: PaperTemplate,
) {
    let fill = bg.fill_color();
    let _ = writeln!(
        ops,
        "{:.3} {:.3} {:.3} rg 0 0 {page_w:.2} {page_h:.2} re f",
        fill.r, fill.g, fill.b
    );

    let rule = bg.rule_color();
    let spacing = tpl.spacing_pt().max(8.0);
    match tpl {
        PaperTemplate::Blank => {}
        PaperTemplate::Lined { .. } | PaperTemplate::Cornell { .. } => {
            let _ = writeln!(
                ops,
                "0.6 w {:.3} {:.3} {:.3} RG [] 0 d",
                rule.r, rule.g, rule.b
            );
            let top_margin = 54.0_f32;
            let mut y = top_margin;
            while y < page_h - 24.0 {
                let py = page_h - y;
                let _ = writeln!(ops, "20.0 {py:.2} m {:.2} {py:.2} l S", page_w - 20.0);
                y += spacing;
            }
            if matches!(tpl, PaperTemplate::Cornell { .. }) {
                let margin = bg.margin_color();
                let cue_x = (page_w * 0.28).clamp(110.0, 200.0);
                let _ = writeln!(
                    ops,
                    "1.0 w {:.3} {:.3} {:.3} RG {cue_x:.2} 24.0 m {cue_x:.2} {:.2} l S",
                    margin.r,
                    margin.g,
                    margin.b,
                    page_h - 54.0
                );
            }
        }
        PaperTemplate::Grid { .. } => {
            let _ = writeln!(ops, "0.5 w {:.3} {:.3} {:.3} RG [] 0 d", rule.r, rule.g, rule.b);
            let mut x = spacing;
            while x < page_w - 8.0 {
                let _ = writeln!(ops, "{x:.2} 12.0 m {x:.2} {:.2} l S", page_h - 12.0);
                x += spacing;
            }
            let mut y = spacing;
            while y < page_h - 8.0 {
                let py = page_h - y;
                let _ = writeln!(ops, "12.0 {py:.2} m {:.2} {py:.2} l S", page_w - 12.0);
                y += spacing;
            }
        }
        PaperTemplate::Dotted { .. } => {
            let _ = writeln!(ops, "{:.3} {:.3} {:.3} rg", rule.r, rule.g, rule.b);
            let mut y = spacing;
            while y < page_h - 8.0 {
                let py = page_h - y;
                let mut x = spacing;
                while x < page_w - 8.0 {
                    let _ = writeln!(ops, "{:.2} {:.2} 1.6 1.6 re f", x - 0.8, py - 0.8);
                    x += spacing;
                }
                y += spacing;
            }
        }
    }
}

fn write_shape_fill(
    doc: &mut Document,
    gstates: &mut HashMap<String, ObjectId>,
    ops: &mut String,
    stroke: &Stroke,
    page_h: f32,
) {
    let Some(meta) = &stroke.shape else {
        return;
    };
    let Some(fill) = meta.fill_color else {
        return;
    };
    if stroke.points.len() < 3 || fill.a <= 0.005 {
        return;
    }

    let _ = writeln!(ops, "q");
    if fill.a < 0.995 {
        let gs = get_or_insert_gstate(doc, gstates, fill.a, false);
        let _ = writeln!(ops, "/{gs} gs");
    }
    let _ = writeln!(ops, "{:.3} {:.3} {:.3} rg", fill.r, fill.g, fill.b);
    let p0 = stroke.points[0];
    let _ = writeln!(ops, "{:.2} {:.2} m", p0.x, page_h - p0.y);
    for pt in &stroke.points[1..] {
        let _ = writeln!(ops, "{:.2} {:.2} l", pt.x, page_h - pt.y);
    }
    let _ = writeln!(ops, "h f\nQ");
}

fn stroke_point_width(stroke: &Stroke, pt: &StrokePoint) -> f32 {
    let base = stroke.style.width_pt.max(0.5);
    let p = pt.pressure.clamp(0.0, 1.0);
    match stroke.style.tool {
        StrokeTool::Pen => match stroke.style.pen_mode {
            PenMode::Fixed => base,
            PenMode::PressureSensitive => base * (0.28 + 1.12 * p),
        },
        StrokeTool::Pencil => {
            let tilt_norm = (pt.tilt / 1.1).clamp(0.0, 1.0);
            base * (0.35 + 0.85 * p) * (1.0 + tilt_norm * 1.4)
        }
        StrokeTool::Highlighter => base,
    }
}

fn write_stroke_vector(
    doc: &mut Document,
    gstates: &mut HashMap<String, ObjectId>,
    ops: &mut String,
    stroke: &Stroke,
    page_h: f32,
) {
    if stroke.points.is_empty() {
        return;
    }

    let c = stroke.style.color;
    let is_hl = stroke.style.tool == StrokeTool::Highlighter;
    let eff_a = (c.a * stroke.style.opacity).clamp(0.0, 1.0);
    let base_alpha = if stroke.style.tool == StrokeTool::Pencil {
        (eff_a * 0.82).clamp(0.08, 1.0)
    } else {
        eff_a.clamp(0.05, 1.0)
    };

    let _ = writeln!(ops, "q\n1 J 1 j\n{:.3} {:.3} {:.3} RG", c.r, c.g, c.b);
    if is_hl || base_alpha < 0.995 {
        let gs = get_or_insert_gstate(doc, gstates, base_alpha, is_hl);
        let _ = writeln!(ops, "/{gs} gs");
    }

    let w = stroke.style.width_pt.max(0.5);
    match stroke.style.pattern {
        StrokePattern::Solid => {
            let _ = writeln!(ops, "[] 0 d");
        }
        StrokePattern::Dashed => {
            let _ = writeln!(ops, "[{:.2} {:.2}] 0 d", w * 2.6, w * 1.9);
        }
        StrokePattern::Dotted => {
            let _ = writeln!(ops, "[0.05 {:.2}] 0 d", w * 2.1);
        }
    }

    let pts = &stroke.points;
    if pts.len() == 1 {
        let pw = stroke_point_width(stroke, &pts[0]);
        let x = pts[0].x;
        let y = page_h - pts[0].y;
        let _ = writeln!(ops, "{pw:.2} w {x:.2} {y:.2} m {:.2} {y:.2} l S\nQ", x + 0.05);
        return;
    }

    let variable_width = matches!(
        (stroke.style.tool, stroke.style.pen_mode),
        (StrokeTool::Pen, PenMode::PressureSensitive) | (StrokeTool::Pencil, _)
    ) && stroke.style.brush != BrushKind::TechnicalPen
        && stroke.shape.is_none();

    if !variable_width {
        let _ = writeln!(ops, "{w:.2} w");
        let _ = writeln!(ops, "{:.2} {:.2} m", pts[0].x, page_h - pts[0].y);
        for i in 0..(pts.len() - 1) {
            let p_prev = pts[i.saturating_sub(1)];
            let p0 = pts[i];
            let p1 = pts[i + 1];
            let p_next = pts[(i + 2).min(pts.len() - 1)];

            let c1x = p0.x + (p1.x - p_prev.x) / 6.0;
            let c1y = page_h - (p0.y + (p1.y - p_prev.y) / 6.0);
            let c2x = p1.x - (p_next.x - p0.x) / 6.0;
            let c2y = page_h - (p1.y - (p_next.y - p0.y) / 6.0);
            let _ = writeln!(
                ops,
                "{c1x:.2} {c1y:.2} {c2x:.2} {c2y:.2} {:.2} {:.2} c",
                p1.x,
                page_h - p1.y
            );
        }
        let _ = writeln!(ops, "S\nQ");
    } else {
        for i in 0..(pts.len() - 1) {
            let p_prev = pts[i.saturating_sub(1)];
            let p0 = pts[i];
            let p1 = pts[i + 1];
            let p_next = pts[(i + 2).min(pts.len() - 1)];
            let seg_w = 0.5
                * (stroke_point_width(stroke, &p0) + stroke_point_width(stroke, &p1));

            let c1x = p0.x + (p1.x - p_prev.x) / 6.0;
            let c1y = page_h - (p0.y + (p1.y - p_prev.y) / 6.0);
            let c2x = p1.x - (p_next.x - p0.x) / 6.0;
            let c2y = page_h - (p1.y - (p_next.y - p0.y) / 6.0);
            let _ = writeln!(
                ops,
                "{seg_w:.2} w {:.2} {:.2} m {c1x:.2} {c1y:.2} {c2x:.2} {c2y:.2} {:.2} {:.2} c S",
                p0.x,
                page_h - p0.y,
                p1.x,
                page_h - p1.y
            );
        }
        let _ = writeln!(ops, "Q");
    }
}

fn embed_image_xobject(
    doc: &mut Document,
    img: &ImageItem,
    idx: usize,
    xobjects: &mut Vec<(String, ObjectId)>,
) -> Option<String> {
    let src_w = img.width_px;
    let src_h = img.height_px;
    let expected = (src_w as usize)
        .checked_mul(src_h as usize)
        .and_then(|n| n.checked_mul(4));
    if src_w == 0 || src_h == 0 || expected != Some(img.rgba_pixels.len()) {
        return None;
    }
    let decoded = RgbaImage::from_raw(src_w, src_h, img.rgba_pixels.clone())?;

    let cx0 = ((img.crop.min_x.clamp(0.0, 0.99) * src_w as f32).floor() as u32).min(src_w - 1);
    let cy0 = ((img.crop.min_y.clamp(0.0, 0.99) * src_h as f32).floor() as u32).min(src_h - 1);
    let cx1 = ((img.crop.max_x.clamp(img.crop.min_x + 0.01, 1.0) * src_w as f32).ceil() as u32)
        .clamp(cx0 + 1, src_w);
    let cy1 = ((img.crop.max_y.clamp(img.crop.min_y + 0.01, 1.0) * src_h as f32).ceil() as u32)
        .clamp(cy0 + 1, src_h);

    let cropped = imageops::crop_imm(&decoded, cx0, cy0, cx1 - cx0, cy1 - cy0).to_image();
    let w = cropped.width();
    let h = cropped.height();
    let raw = cropped.as_raw();

    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    let mut alpha = Vec::with_capacity((w * h) as usize);
    let mut has_alpha = false;
    for px in raw.as_chunks::<4>().0 {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
        alpha.push(px[3]);
        if px[3] < 255 {
            has_alpha = true;
        }
    }

    let smask_id = if has_alpha {
        let mut sm_dict = Dictionary::new();
        sm_dict.set("Type", Object::Name(b"XObject".to_vec()));
        sm_dict.set("Subtype", Object::Name(b"Image".to_vec()));
        sm_dict.set("Width", Object::Integer(w as i64));
        sm_dict.set("Height", Object::Integer(h as i64));
        sm_dict.set("ColorSpace", Object::Name(b"DeviceGray".to_vec()));
        sm_dict.set("BitsPerComponent", Object::Integer(8));
        let mut sm_stream = Stream::new(sm_dict, alpha);
        let _ = sm_stream.compress();
        Some(doc.add_object(Object::Stream(sm_stream)))
    } else {
        None
    };

    let mut img_dict = Dictionary::new();
    img_dict.set("Type", Object::Name(b"XObject".to_vec()));
    img_dict.set("Subtype", Object::Name(b"Image".to_vec()));
    img_dict.set("Width", Object::Integer(w as i64));
    img_dict.set("Height", Object::Integer(h as i64));
    img_dict.set("ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    img_dict.set("BitsPerComponent", Object::Integer(8));
    if let Some(sm_id) = smask_id {
        img_dict.set("SMask", Object::Reference(sm_id));
    }

    let mut img_stream = Stream::new(img_dict, rgb);
    let _ = img_stream.compress();
    let img_id = doc.add_object(Object::Stream(img_stream));
    let name = format!("RN_IM_{idx}");
    xobjects.push((name.clone(), img_id));
    Some(name)
}

fn write_image_draw(ops: &mut String, img: &ImageItem, xobj_name: &str, page_h: f32) {
    let w = img.rect.width().max(1.0);
    let h = img.rect.height().max(1.0);
    let cx = img.rect.min_x + w * 0.5;
    let cy = page_h - (img.rect.min_y + h * 0.5);
    let (sin_r, cos_r) = (-img.rotation_rad).sin_cos();

    let _ = writeln!(
        ops,
        "q\n{cos_r:.5} {sin_r:.5} {:.5} {cos_r:.5} {cx:.2} {cy:.2} cm\n{w:.2} 0 0 {h:.2} {:.2} {:.2} cm\n/{xobj_name} Do",
        -sin_r,
        -0.5 * w,
        -0.5 * h
    );

    if !img.caption.trim().is_empty() {
        let escaped = escape_pdf_text(img.caption.trim());
        let _ = writeln!(
            ops,
            "Q\nq\nBT /RN_F_SANS 10 Tf 0.25 0.28 0.34 rg {:.2} {:.2} Td ({escaped}) Tj ET",
            img.rect.min_x,
            page_h - (img.rect.min_y + h + 13.0)
        );
    }
    let _ = writeln!(ops, "Q");
}

fn write_text_box(
    _doc: &mut Document,
    _gstates: &mut HashMap<String, ObjectId>,
    ops: &mut String,
    tb: &TextBoxItem,
    page_h: f32,
) {
    let _ = writeln!(ops, "q");

    let font_name = font_resource_name(tb.font_family, tb.bold, tb.italic);
    let font_size = tb.font_size_pt.clamp(6.0, 96.0);
    let line_h = font_size * 1.32;
    let first_baseline_y = page_h - (tb.rect.min_y + 4.0 + font_size);

    draw_wrapped_text_lines(
        ops,
        &tb.text,
        tb.rect.min_x + 4.0,
        first_baseline_y,
        (tb.rect.width() - 8.0).max(20.0),
        font_size,
        line_h,
        font_name,
        tb.color,
        tb.align,
        tb.underline,
        &tb.list_style,
        &tb.checklist_states,
    );
    let _ = writeln!(ops, "Q");
}

#[allow(clippy::too_many_arguments)]
fn draw_wrapped_text_lines(
    ops: &mut String,
    text: &str,
    left_x: f32,
    first_baseline_y: f32,
    max_width_pt: f32,
    font_size: f32,
    line_h: f32,
    font_name: &str,
    color: ColorRgba,
    align: TextAlign,
    underline: bool,
    list_style: &ListStyle,
    checklist_checked: &[bool],
) {
    let avg_char_w = (font_size * 0.52).max(3.0);
    let max_chars = ((max_width_pt / avg_char_w).floor() as usize).max(8);
    let mut y = first_baseline_y;

    for (para_idx, raw_line) in text.lines().enumerate() {
        let prefixed = match list_style {
            ListStyle::None => raw_line.to_string(),
            ListStyle::Bulleted => format!("* {raw_line}"),
            ListStyle::Numbered => format!("{}. {raw_line}", para_idx + 1),
            ListStyle::Checklist => {
                let mark = if checklist_checked.get(para_idx).copied().unwrap_or(false) {
                    "[x]"
                } else {
                    "[ ]"
                };
                format!("{mark} {raw_line}")
            }
        };

        for chunk in wrap_line_by_chars(&prefixed, max_chars) {
            let est_w = chunk.len() as f32 * avg_char_w;
            let x = match align {
                TextAlign::Left => left_x,
                TextAlign::Center => left_x + ((max_width_pt - est_w) * 0.5).max(0.0),
                TextAlign::Right => left_x + (max_width_pt - est_w).max(0.0),
            };
            let escaped = escape_pdf_text(&chunk);
            let _ = writeln!(
                ops,
                "BT /{font_name} {font_size:.1} Tf {:.3} {:.3} {:.3} rg {x:.2} {y:.2} Td ({escaped}) Tj ET",
                color.r, color.g, color.b
            );
            if underline && est_w > 1.0 {
                let _ = writeln!(
                    ops,
                    "0.7 w {:.3} {:.3} {:.3} RG {x:.2} {:.2} m {:.2} {:.2} l S",
                    color.r,
                    color.g,
                    color.b,
                    y - 2.0,
                    x + est_w.min(max_width_pt),
                    y - 2.0
                );
            }
            y -= line_h;
        }
    }
}

fn wrap_line_by_chars(line: &str, max_chars: usize) -> Vec<String> {
    if line.is_empty() {
        return vec![String::new()];
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in line.split_inclusive(' ') {
        if cur.len() + word.len() > max_chars && !cur.is_empty() {
            out.push(cur.trim_end().to_string());
            cur.clear();
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push(cur.trim_end().to_string());
    }
    out
}

fn escape_pdf_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '•' => out.push('*'),
            '☑' | '✓' => out.push_str("[x]"),
            '☐' => out.push_str("[ ]"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            c if (c as u32) <= 0xFF => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn extract_page_box(doc: &Document, page_id: ObjectId) -> (f32, f32, f32, f32) {
    let mut cur_id = Some(page_id);
    for _ in 0..16 {
        let Some(id) = cur_id else {
            break;
        };
        let Ok(dict) = doc.get_dictionary(id) else {
            break;
        };
        for key in [b"CropBox".as_slice(), b"MediaBox".as_slice()] {
            if let Ok(obj) = dict.get(key) {
                if let Some(arr) = resolve_array(doc, obj) {
                    if arr.len() >= 4 {
                        if let (Some(a), Some(b), Some(c), Some(d)) = (
                            obj_to_f32(&arr[0]),
                            obj_to_f32(&arr[1]),
                            obj_to_f32(&arr[2]),
                            obj_to_f32(&arr[3]),
                        ) {
                            return (a.min(c), b.min(d), a.max(c), b.max(d));
                        }
                    }
                }
            }
        }
        cur_id = match dict.get(b"Parent").ok() {
            Some(Object::Reference(pid)) => Some(*pid),
            _ => None,
        };
    }
    (0.0, 0.0, 595.28, 841.89)
}

fn resolve_array<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a [Object]> {
    match obj {
        Object::Array(a) => Some(a.as_slice()),
        Object::Reference(id) => match doc.get_object(*id).ok()? {
            Object::Array(a) => Some(a.as_slice()),
            _ => None,
        },
        _ => None,
    }
}

fn obj_to_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Real(r) => Some(*r as f32),
        Object::Integer(i) => Some(*i as f32),
        _ => None,
    }
}

fn clone_object_recursive(
    src: &Document,
    dst: &mut Document,
    id_map: &mut HashMap<ObjectId, ObjectId>,
    obj: &Object,
    skip_parent: bool,
) -> Result<Object, String> {
    match obj {
        Object::Reference(src_id) => {
            if let Some(&mapped) = id_map.get(src_id) {
                return Ok(Object::Reference(mapped));
            }
            let new_id = dst.new_object_id();
            id_map.insert(*src_id, new_id);
            let target = src
                .get_object(*src_id)
                .map_err(|e| format!("missing src object {src_id:?}: {e}"))?;
            let cloned = clone_object_recursive(src, dst, id_map, target, skip_parent)?;
            dst.objects.insert(new_id, cloned);
            Ok(Object::Reference(new_id))
        }
        Object::Dictionary(dict) => {
            let mut new_dict = Dictionary::new();
            for (k, v) in dict.iter() {
                if skip_parent && (k == b"Parent" || k == b"P") {
                    continue;
                }
                let cloned_v = clone_object_recursive(src, dst, id_map, v, skip_parent)?;
                new_dict.set(k.clone(), cloned_v);
            }
            Ok(Object::Dictionary(new_dict))
        }
        Object::Array(arr) => {
            let mut out_arr = Vec::with_capacity(arr.len());
            for item in arr {
                out_arr.push(clone_object_recursive(src, dst, id_map, item, skip_parent)?);
            }
            Ok(Object::Array(out_arr))
        }
        Object::Stream(stream) => {
            let mut new_dict = Dictionary::new();
            for (k, v) in stream.dict.iter() {
                if skip_parent && (k == b"Parent" || k == b"P") {
                    continue;
                }
                let cloned_v = clone_object_recursive(src, dst, id_map, v, skip_parent)?;
                new_dict.set(k.clone(), cloned_v);
            }
            let mut cloned_stream = Stream::new(new_dict, stream.content.clone());
            cloned_stream.allows_compression = stream.allows_compression;
            Ok(Object::Stream(cloned_stream))
        }
        other => Ok(other.clone()),
    }
}
