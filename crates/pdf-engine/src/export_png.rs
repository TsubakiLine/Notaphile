use crate::tile_cache::PdfRenderedTile;
use core_model::{ColorRgba, NoteDocument, PaperTemplate, StrokeTool};
use image::{imageops, ImageEncoder, Rgba, RgbaImage};

/// Exports a single page (`page_idx`) to an encoded PNG byte buffer at `scale` (pixels per pt).
pub fn export_page_to_png(
    doc: &NoteDocument,
    page_idx: usize,
    scale: f32,
    background_tile: Option<&PdfRenderedTile>,
) -> Result<Vec<u8>, String> {
    let page = doc
        .pages
        .get(page_idx)
        .ok_or_else(|| format!("page index {page_idx} out of bounds"))?;
    let (page_w, page_h) = page.size.dimensions();
    let max_edge = (page_w.max(page_h) * scale.clamp(0.5, 4.0)).max(1.0);
    let s = if max_edge > 4096.0 {
        4096.0 / page_w.max(page_h).max(1.0)
    } else {
        scale.clamp(0.5, 4.0)
    };
    let img_w = (page_w * s).round().clamp(16.0, 4096.0) as u32;
    let img_h = (page_h * s).round().clamp(16.0, 4096.0) as u32;

    let bg = doc.effective_background(page_idx);
    let bg_px = color_to_rgba(bg.fill_color());
    let mut canvas = RgbaImage::from_pixel(img_w, img_h, bg_px);

    if let Some(tile) = background_tile {
        let expected = (tile.width_px as usize)
            .checked_mul(tile.height_px as usize)
            .and_then(|n| n.checked_mul(4));
        if expected == Some(tile.rgba.len()) {
            if let Some(tile_img) = RgbaImage::from_raw(tile.width_px, tile.height_px, tile.rgba.clone()) {
                let resized = if tile.width_px != img_w || tile.height_px != img_h {
                    imageops::resize(&tile_img, img_w, img_h, imageops::FilterType::Triangle)
                } else {
                    tile_img
                };
                imageops::overlay(&mut canvas, &resized, 0, 0);
            }
        }
    } else {
        draw_paper_rulings_rgba(
            &mut canvas,
            doc.effective_template(page_idx),
            bg.rule_color(),
            bg.margin_color(),
            s,
        );
    }

    // Embedded images
    for item in &page.images {
        let expected = (item.width_px as usize)
            .checked_mul(item.height_px as usize)
            .and_then(|n| n.checked_mul(4));
        if item.width_px == 0
            || item.height_px == 0
            || expected != Some(item.rgba_pixels.len())
        {
            continue;
        }
        if let Some(decoded) =
            RgbaImage::from_raw(item.width_px, item.height_px, item.rgba_pixels.clone())
        {
            let target_w = (item.rect.width() * s).round().max(1.0) as u32;
            let target_h = (item.rect.height() * s).round().max(1.0) as u32;
            let resized = imageops::resize(
                &decoded,
                target_w,
                target_h,
                imageops::FilterType::Triangle,
            );
            let ox = (item.rect.min_x * s).round() as i64;
            let oy = (item.rect.min_y * s).round() as i64;
            imageops::overlay(&mut canvas, &resized, ox, oy);
        }
    }

    // Under-ink highlighters, then pen/pencil strokes
    for pass_hl in [true, false] {
        for stroke in &page.strokes {
            let is_hl = stroke.style.tool == StrokeTool::Highlighter;
            if is_hl != pass_hl || stroke.points.is_empty() {
                continue;
            }
            let mut sc = stroke.style.color;
            sc.a = (sc.a * stroke.style.opacity).clamp(0.0, 1.0);
            let c = color_to_rgba(sc);
            let radius = (stroke.style.width_pt * 0.5 * s).max(1.0);
            if stroke.points.len() == 1 {
                draw_disc(&mut canvas, stroke.points[0].x * s, stroke.points[0].y * s, radius, c);
            } else {
                for seg in stroke.points.windows(2) {
                    draw_capsule(
                        &mut canvas,
                        seg[0].x * s,
                        seg[0].y * s,
                        seg[1].x * s,
                        seg[1].y * s,
                        radius,
                        c,
                    );
                }
            }
        }
    }

    // Sticky notes
    for sticky in &page.sticky_notes {
        let x0 = ((sticky.rect.min_x * s).floor() as i32).clamp(0, img_w as i32 - 1) as u32;
        let y0 = ((sticky.rect.min_y * s).floor() as i32).clamp(0, img_h as i32 - 1) as u32;
        let x1 = ((sticky.rect.max_x * s).ceil() as i32).clamp(0, img_w as i32) as u32;
        let y1 = ((sticky.rect.max_y * s).ceil() as i32).clamp(0, img_h as i32) as u32;
        let fill = color_to_rgba(sticky.color.fill_color());
        for py in y0..y1 {
            for px in x0..x1 {
                blend_px(&mut canvas, px, py, fill);
            }
        }
    }

    let mut out = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut out);
    encoder
        .write_image(canvas.as_raw(), img_w, img_h, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("encode PNG failed: {e}"))?;
    Ok(out)
}

fn color_to_rgba(c: ColorRgba) -> Rgba<u8> {
    Rgba([
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ])
}

fn blend_px(img: &mut RgbaImage, x: u32, y: u32, src: Rgba<u8>) {
    if x >= img.width() || y >= img.height() || src[3] == 0 {
        return;
    }
    let dst = img.get_pixel(x, y);
    let a = src[3] as f32 / 255.0;
    let inv = 1.0 - a;
    img.put_pixel(
        x,
        y,
        Rgba([
            (src[0] as f32 * a + dst[0] as f32 * inv).round() as u8,
            (src[1] as f32 * a + dst[1] as f32 * inv).round() as u8,
            (src[2] as f32 * a + dst[2] as f32 * inv).round() as u8,
            255,
        ]),
    );
}

fn draw_paper_rulings_rgba(
    img: &mut RgbaImage,
    tpl: PaperTemplate,
    rule_c: ColorRgba,
    margin_c: ColorRgba,
    s: f32,
) {
    let w = img.width();
    let h = img.height();
    let spacing = (tpl.spacing_pt() * s).max(8.0);
    let rc = color_to_rgba(rule_c);
    let mc = color_to_rgba(margin_c);

    match tpl {
        PaperTemplate::Blank => {}
        PaperTemplate::Lined { .. } | PaperTemplate::Cornell { .. } => {
            let mut y = 54.0 * s;
            while y < h as f32 - 20.0 * s {
                let py = y.round() as u32;
                for px in 0..w {
                    blend_px(img, px, py, rc);
                }
                y += spacing;
            }
            if matches!(tpl, PaperTemplate::Cornell { .. }) {
                let cue_x = (w as f32 * 0.28).round() as u32;
                for py in 0..h {
                    blend_px(img, cue_x, py, mc);
                }
            }
        }
        PaperTemplate::Grid { .. } => {
            let mut x = spacing;
            while x < w as f32 {
                let px = x.round() as u32;
                for py in 0..h {
                    blend_px(img, px, py, rc);
                }
                x += spacing;
            }
            let mut y = spacing;
            while y < h as f32 {
                let py = y.round() as u32;
                for px in 0..w {
                    blend_px(img, px, py, rc);
                }
                y += spacing;
            }
        }
        PaperTemplate::Dotted { .. } => {
            let mut y = spacing;
            while y < h as f32 {
                let mut x = spacing;
                while x < w as f32 {
                    draw_disc(img, x, y, (1.1 * s).max(1.0), rc);
                    x += spacing;
                }
                y += spacing;
            }
        }
    }
}

fn draw_disc(img: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: Rgba<u8>) {
    let r = radius.ceil() as i32;
    let x0 = ((cx.floor() as i32) - r).max(0) as u32;
    let y0 = ((cy.floor() as i32) - r).max(0) as u32;
    let x1 = ((cx.ceil() as i32) + r).min(img.width() as i32 - 1).max(0) as u32;
    let y1 = ((cy.ceil() as i32) + r).min(img.height() as i32 - 1).max(0) as u32;
    let r2 = radius * radius;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = px as f32 - cx;
            let dy = py as f32 - cy;
            if dx * dx + dy * dy <= r2 {
                blend_px(img, px, py, color);
            }
        }
    }
}

fn draw_capsule(
    img: &mut RgbaImage,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
    color: Rgba<u8>,
) {
    let dist = ((x1 - x0).hypot(y1 - y0)).max(0.5);
    let steps = (dist / (radius * 0.45).max(0.75)).ceil().max(1.0) as usize;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        draw_disc(img, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, radius, color);
    }
}
