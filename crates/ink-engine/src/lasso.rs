use core_model::{
    ClipboardPayload, ColorRgba, GroupId, IdGenerator, ImageId, ImageItem, Page, Rect,
    StickyNoteId, StickyNoteItem, Stroke, StrokeId, TextBoxId, TextBoxItem,
};

/// Selected mixed elements on a single page.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionSet {
    pub page_idx: usize,
    pub stroke_ids: Vec<StrokeId>,
    pub text_box_ids: Vec<TextBoxId>,
    pub image_ids: Vec<ImageId>,
    pub sticky_ids: Vec<StickyNoteId>,
    pub bounds: Rect,
}

impl SelectionSet {
    pub fn is_empty(&self) -> bool {
        self.stroke_ids.is_empty()
            && self.text_box_ids.is_empty()
            && self.image_ids.is_empty()
            && self.sticky_ids.is_empty()
    }

    pub fn count(&self) -> usize {
        self.stroke_ids.len()
            + self.text_box_ids.len()
            + self.image_ids.len()
            + self.sticky_ids.len()
    }

    pub fn recompute_bounds(&mut self, page: &Page) {
        let mut b = Rect::empty();
        for s in &page.strokes {
            if self.stroke_ids.contains(&s.id) && !s.bounds.is_empty() {
                b.expand_point(s.bounds.min_x, s.bounds.min_y, 0.0);
                b.expand_point(s.bounds.max_x, s.bounds.max_y, 0.0);
            }
        }
        for t in &page.text_boxes {
            if self.text_box_ids.contains(&t.id) {
                b.expand_point(t.rect.min_x, t.rect.min_y, 0.0);
                b.expand_point(t.rect.max_x, t.rect.max_y, 0.0);
            }
        }
        for img in &page.images {
            if self.image_ids.contains(&img.id) {
                b.expand_point(img.rect.min_x, img.rect.min_y, 0.0);
                b.expand_point(img.rect.max_x, img.rect.max_y, 0.0);
            }
        }
        for st in &page.sticky_notes {
            if self.sticky_ids.contains(&st.id) {
                b.expand_point(st.rect.min_x, st.rect.min_y, 0.0);
                b.expand_point(st.rect.max_x, st.rect.max_y, 0.0);
            }
        }
        self.bounds = b;
    }
}

/// Interactive transform handles on a Lasso selection bounding box.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TransformHandle {
    Move,
    ScaleTopLeft,
    ScaleTopRight,
    ScaleBottomLeft,
    ScaleBottomRight,
    RotateTop,
}

/// Ray-casting point-in-polygon check.
pub fn point_in_polygon(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn expand_groups(page: &Page, sel: &mut SelectionSet) {
    let mut group_ids: Vec<GroupId> = Vec::new();
    for s in &page.strokes {
        if sel.stroke_ids.contains(&s.id) {
            if let Some(g) = s.group_id {
                if !group_ids.contains(&g) {
                    group_ids.push(g);
                }
            }
        }
    }
    for t in &page.text_boxes {
        if sel.text_box_ids.contains(&t.id) {
            if let Some(g) = t.group_id {
                if !group_ids.contains(&g) {
                    group_ids.push(g);
                }
            }
        }
    }
    for img in &page.images {
        if sel.image_ids.contains(&img.id) {
            if let Some(g) = img.group_id {
                if !group_ids.contains(&g) {
                    group_ids.push(g);
                }
            }
        }
    }
    for st in &page.sticky_notes {
        if sel.sticky_ids.contains(&st.id) {
            if let Some(g) = st.group_id {
                if !group_ids.contains(&g) {
                    group_ids.push(g);
                }
            }
        }
    }

    if group_ids.is_empty() {
        return;
    }

    for s in &page.strokes {
        if let Some(g) = s.group_id {
            if group_ids.contains(&g) && !sel.stroke_ids.contains(&s.id) {
                sel.stroke_ids.push(s.id);
            }
        }
    }
    for t in &page.text_boxes {
        if let Some(g) = t.group_id {
            if group_ids.contains(&g) && !sel.text_box_ids.contains(&t.id) {
                sel.text_box_ids.push(t.id);
            }
        }
    }
    for img in &page.images {
        if let Some(g) = img.group_id {
            if group_ids.contains(&g) && !sel.image_ids.contains(&img.id) {
                sel.image_ids.push(img.id);
            }
        }
    }
    for st in &page.sticky_notes {
        if let Some(g) = st.group_id {
            if group_ids.contains(&g) && !sel.sticky_ids.contains(&st.id) {
                sel.sticky_ids.push(st.id);
            }
        }
    }
}

fn finalize_selection(page: &Page, mut sel: SelectionSet) -> Option<SelectionSet> {
    if sel.is_empty() {
        return None;
    }
    expand_groups(page, &mut sel);
    sel.recompute_bounds(page);
    if sel.bounds.is_empty() {
        None
    } else {
        Some(sel)
    }
}

fn rect_center(r: Rect) -> (f32, f32) {
    ((r.min_x + r.max_x) * 0.5, (r.min_y + r.max_y) * 0.5)
}

/// Selects strokes, text boxes, images, and sticky notes enclosed by a freeform polygon.
pub fn select_in_freeform(
    page: &Page,
    page_idx: usize,
    poly: &[(f32, f32)],
) -> Option<SelectionSet> {
    if poly.len() < 3 {
        return None;
    }
    let mut sel = SelectionSet {
        page_idx,
        stroke_ids: Vec::new(),
        text_box_ids: Vec::new(),
        image_ids: Vec::new(),
        sticky_ids: Vec::new(),
        bounds: Rect::empty(),
    };

    let mut poly_bounds = Rect::empty();
    for &(px, py) in poly {
        poly_bounds.expand_point(px, py, 0.0);
    }

    for s in &page.strokes {
        if s.points.is_empty() || !s.bounds.intersects(&poly_bounds) {
            continue;
        }
        let inside_cnt = s
            .points
            .iter()
            .filter(|p| poly_bounds.contains_point(p.x, p.y) && point_in_polygon(p.x, p.y, poly))
            .count();
        if inside_cnt * 2 >= s.points.len() {
            sel.stroke_ids.push(s.id);
        }
    }
    for t in &page.text_boxes {
        let (cx, cy) = rect_center(t.rect);
        if point_in_polygon(cx, cy, poly) {
            sel.text_box_ids.push(t.id);
        }
    }
    for img in &page.images {
        let (cx, cy) = rect_center(img.rect);
        if point_in_polygon(cx, cy, poly) {
            sel.image_ids.push(img.id);
        }
    }
    for st in &page.sticky_notes {
        let (cx, cy) = rect_center(st.rect);
        if point_in_polygon(cx, cy, poly) {
            sel.sticky_ids.push(st.id);
        }
    }

    finalize_selection(page, sel)
}

/// Selects elements intersecting or centered within a rectangular marquee.
pub fn select_in_rect(page: &Page, page_idx: usize, rect: Rect) -> Option<SelectionSet> {
    if rect.is_empty() {
        return None;
    }
    let mut sel = SelectionSet {
        page_idx,
        stroke_ids: Vec::new(),
        text_box_ids: Vec::new(),
        image_ids: Vec::new(),
        sticky_ids: Vec::new(),
        bounds: Rect::empty(),
    };

    for s in &page.strokes {
        if s.bounds.intersects(&rect)
            && s.points.iter().any(|p| rect.contains_point(p.x, p.y))
        {
            sel.stroke_ids.push(s.id);
        }
    }
    for t in &page.text_boxes {
        if t.rect.intersects(&rect) {
            sel.text_box_ids.push(t.id);
        }
    }
    for img in &page.images {
        if img.rect.intersects(&rect) {
            sel.image_ids.push(img.id);
        }
    }
    for st in &page.sticky_notes {
        if st.rect.intersects(&rect) {
            sel.sticky_ids.push(st.id);
        }
    }

    finalize_selection(page, sel)
}

pub const ROTATE_HANDLE_OFFSET_PT: f32 = 22.0;

pub fn hit_test_transform_handle(
    bounds: Rect,
    x: f32,
    y: f32,
    tol: f32,
) -> Option<TransformHandle> {
    if bounds.is_empty() {
        return None;
    }
    let rot_pos = ((bounds.min_x + bounds.max_x) * 0.5, bounds.min_y - ROTATE_HANDLE_OFFSET_PT);
    if (x - rot_pos.0).hypot(y - rot_pos.1) <= tol {
        return Some(TransformHandle::RotateTop);
    }

    let corners = [
        (bounds.min_x, bounds.min_y, TransformHandle::ScaleTopLeft),
        (bounds.max_x, bounds.min_y, TransformHandle::ScaleTopRight),
        (bounds.min_x, bounds.max_y, TransformHandle::ScaleBottomLeft),
        (bounds.max_x, bounds.max_y, TransformHandle::ScaleBottomRight),
    ];
    for (cx, cy, handle) in corners {
        if (x - cx).hypot(y - cy) <= tol {
            return Some(handle);
        }
    }

    if bounds.contains_point(x, y) {
        Some(TransformHandle::Move)
    } else {
        None
    }
}

fn translate_rect(r: Rect, dx: f32, dy: f32) -> Rect {
    Rect {
        min_x: r.min_x + dx,
        min_y: r.min_y + dy,
        max_x: r.max_x + dx,
        max_y: r.max_y + dy,
    }
}

pub fn translate_selection(page: &mut Page, sel: &mut SelectionSet, dx: f32, dy: f32) {
    for s in &mut page.strokes {
        if sel.stroke_ids.contains(&s.id) {
            for pt in &mut s.points {
                pt.x += dx;
                pt.y += dy;
            }
            if let Some(shape) = &mut s.shape {
                for cp in &mut shape.control_points {
                    cp.0 += dx;
                    cp.1 += dy;
                }
            }
            s.recompute_bounds();
        }
    }
    for t in &mut page.text_boxes {
        if sel.text_box_ids.contains(&t.id) {
            t.rect = translate_rect(t.rect, dx, dy);
        }
    }
    for img in &mut page.images {
        if sel.image_ids.contains(&img.id) {
            img.rect = translate_rect(img.rect, dx, dy);
        }
    }
    for st in &mut page.sticky_notes {
        if sel.sticky_ids.contains(&st.id) {
            st.rect = translate_rect(st.rect, dx, dy);
        }
    }
    sel.recompute_bounds(page);
}

fn scale_rect(r: Rect, pivot: (f32, f32), sx: f32, sy: f32) -> Rect {
    let x0 = pivot.0 + (r.min_x - pivot.0) * sx;
    let y0 = pivot.1 + (r.min_y - pivot.1) * sy;
    let x1 = pivot.0 + (r.max_x - pivot.0) * sx;
    let y1 = pivot.1 + (r.max_y - pivot.1) * sy;
    Rect {
        min_x: x0.min(x1),
        min_y: y0.min(y1),
        max_x: x0.max(x1),
        max_y: y0.max(y1),
    }
}

pub fn scale_selection(
    page: &mut Page,
    sel: &mut SelectionSet,
    pivot: (f32, f32),
    sx: f32,
    sy: f32,
) {
    let sx = sx.clamp(0.15, 6.0);
    let sy = sy.clamp(0.15, 6.0);
    let avg_s = (sx + sy) * 0.5;

    for s in &mut page.strokes {
        if sel.stroke_ids.contains(&s.id) {
            for pt in &mut s.points {
                pt.x = pivot.0 + (pt.x - pivot.0) * sx;
                pt.y = pivot.1 + (pt.y - pivot.1) * sy;
            }
            if let Some(shape) = &mut s.shape {
                for cp in &mut shape.control_points {
                    cp.0 = pivot.0 + (cp.0 - pivot.0) * sx;
                    cp.1 = pivot.1 + (cp.1 - pivot.1) * sy;
                }
            }
            s.style.width_pt = (s.style.width_pt * avg_s).clamp(0.5, 48.0);
            s.recompute_bounds();
        }
    }
    for t in &mut page.text_boxes {
        if sel.text_box_ids.contains(&t.id) {
            t.rect = scale_rect(t.rect, pivot, sx, sy);
        }
    }
    for img in &mut page.images {
        if sel.image_ids.contains(&img.id) {
            img.rect = scale_rect(img.rect, pivot, sx, sy);
        }
    }
    for st in &mut page.sticky_notes {
        if sel.sticky_ids.contains(&st.id) {
            st.rect = scale_rect(st.rect, pivot, sx, sy);
        }
    }
    sel.recompute_bounds(page);
}

fn rotate_pt(x: f32, y: f32, center: (f32, f32), sin_a: f32, cos_a: f32) -> (f32, f32) {
    let dx = x - center.0;
    let dy = y - center.1;
    (
        center.0 + dx * cos_a - dy * sin_a,
        center.1 + dx * sin_a + dy * cos_a,
    )
}

fn rotate_rect_center(r: Rect, center: (f32, f32), sin_a: f32, cos_a: f32) -> Rect {
    let (cx, cy) = rect_center(r);
    let (nx, ny) = rotate_pt(cx, cy, center, sin_a, cos_a);
    let dx = nx - cx;
    let dy = ny - cy;
    translate_rect(r, dx, dy)
}

pub fn rotate_selection(
    page: &mut Page,
    sel: &mut SelectionSet,
    center: (f32, f32),
    angle_rad: f32,
) {
    let (sin_a, cos_a) = angle_rad.sin_cos();
    for s in &mut page.strokes {
        if sel.stroke_ids.contains(&s.id) {
            for pt in &mut s.points {
                let (rx, ry) = rotate_pt(pt.x, pt.y, center, sin_a, cos_a);
                pt.x = rx;
                pt.y = ry;
            }
            if let Some(shape) = &mut s.shape {
                for cp in &mut shape.control_points {
                    *cp = rotate_pt(cp.0, cp.1, center, sin_a, cos_a);
                }
            }
            s.recompute_bounds();
        }
    }
    for t in &mut page.text_boxes {
        if sel.text_box_ids.contains(&t.id) {
            t.rect = rotate_rect_center(t.rect, center, sin_a, cos_a);
        }
    }
    for img in &mut page.images {
        if sel.image_ids.contains(&img.id) {
            img.rect = rotate_rect_center(img.rect, center, sin_a, cos_a);
            img.rotation_rad += angle_rad;
        }
    }
    for st in &mut page.sticky_notes {
        if sel.sticky_ids.contains(&st.id) {
            st.rect = rotate_rect_center(st.rect, center, sin_a, cos_a);
        }
    }
    sel.recompute_bounds(page);
}

pub fn restyle_selected_strokes(
    page: &mut Page,
    sel: &SelectionSet,
    new_color: Option<ColorRgba>,
    new_width: Option<f32>,
) {
    for s in &mut page.strokes {
        if sel.stroke_ids.contains(&s.id) {
            if let Some(c) = new_color {
                let a = s.style.color.a;
                s.style.color = c.with_alpha(a);
            }
            if let Some(w) = new_width {
                s.style.width_pt = w.clamp(0.5, 48.0);
                s.recompute_bounds();
            }
        }
    }
}

pub fn set_selection_group(page: &mut Page, sel: &SelectionSet, group_id: Option<GroupId>) {
    for s in &mut page.strokes {
        if sel.stroke_ids.contains(&s.id) {
            s.group_id = group_id;
        }
    }
    for t in &mut page.text_boxes {
        if sel.text_box_ids.contains(&t.id) {
            t.group_id = group_id;
        }
    }
    for img in &mut page.images {
        if sel.image_ids.contains(&img.id) {
            img.group_id = group_id;
        }
    }
    for st in &mut page.sticky_notes {
        if sel.sticky_ids.contains(&st.id) {
            st.group_id = group_id;
        }
    }
}

pub fn extract_clipboard(page: &Page, sel: &SelectionSet) -> ClipboardPayload {
    let strokes = page
        .strokes
        .iter()
        .filter(|s| sel.stroke_ids.contains(&s.id))
        .cloned()
        .collect();
    let text_boxes = page
        .text_boxes
        .iter()
        .filter(|t| sel.text_box_ids.contains(&t.id))
        .cloned()
        .collect();
    let images = page
        .images
        .iter()
        .filter(|i| sel.image_ids.contains(&i.id))
        .cloned()
        .collect();
    let sticky_notes = page
        .sticky_notes
        .iter()
        .filter(|n| sel.sticky_ids.contains(&n.id))
        .cloned()
        .collect();

    ClipboardPayload {
        strokes,
        text_boxes,
        images,
        sticky_notes,
        origin: (sel.bounds.min_x, sel.bounds.min_y),
    }
}

pub fn clone_clipboard_with_offset(
    payload: &ClipboardPayload,
    dx: f32,
    dy: f32,
    id_gen: &IdGenerator,
) -> (
    Vec<Stroke>,
    Vec<TextBoxItem>,
    Vec<ImageItem>,
    Vec<StickyNoteItem>,
) {
    let strokes = payload
        .strokes
        .iter()
        .map(|s| {
            let mut c = s.clone();
            c.id = id_gen.next_stroke_id();
            c.group_id = None;
            for pt in &mut c.points {
                pt.x += dx;
                pt.y += dy;
            }
            if let Some(shape) = &mut c.shape {
                for cp in &mut shape.control_points {
                    cp.0 += dx;
                    cp.1 += dy;
                }
            }
            c.recompute_bounds();
            c
        })
        .collect();

    let text_boxes = payload
        .text_boxes
        .iter()
        .map(|t| {
            let mut c = t.clone();
            c.id = id_gen.next_text_box_id();
            c.group_id = None;
            c.rect = translate_rect(c.rect, dx, dy);
            c
        })
        .collect();

    let images = payload
        .images
        .iter()
        .map(|i| {
            let mut c = i.clone();
            c.id = id_gen.next_image_id();
            c.group_id = None;
            c.rect = translate_rect(c.rect, dx, dy);
            c
        })
        .collect();

    let sticky_notes = payload
        .sticky_notes
        .iter()
        .map(|n| {
            let mut c = n.clone();
            c.id = id_gen.next_sticky_id();
            c.group_id = None;
            c.rect = translate_rect(c.rect, dx, dy);
            c
        })
        .collect();

    (strokes, text_boxes, images, sticky_notes)
}
