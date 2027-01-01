use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Lucide-inspired (ISC) 24x24 geometric vector icons painted directly via `egui::Painter`.
/// Zero external assets, zero font glyph fallback risk, razor-sharp at any DPI.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Icon {
    // Navigation & History
    ChevronLeft,
    Undo,
    Redo,
    // Core Tools
    Pen,
    Pencil,
    Highlighter,
    Eraser,
    Lasso,
    Text,
    Laser,
    // Top Actions
    Plus,
    Mic,
    Pages,
    More,
    // Canvas Actions
    Card,
    Link,
    Group,
    FitView,
    Trash,
    ExternalLink,
    // Popover / Settings
    Image,
    Sticky,
    Save,
    Paper,
    Pdf,
    Split,
    Search,
    ScrollV,
    ScrollH,
    Stylus,
    Sun,
    Moon,
    Hud,
    // Page Manager
    ArrowUp,
    ArrowDown,
    Copy,
    Bookmark,
    Pipette,
    Lock,
    Unlock,
    ChevronRight,
    ChevronDown,
    Close,
    Record,
    Pause,
    Play,
    Stop,
}

impl Icon {
    pub const ALL: [Icon; 47] = [
        Icon::ChevronLeft,
        Icon::Undo,
        Icon::Redo,
        Icon::Pen,
        Icon::Pencil,
        Icon::Highlighter,
        Icon::Eraser,
        Icon::Lasso,
        Icon::Text,
        Icon::Laser,
        Icon::Plus,
        Icon::Mic,
        Icon::Pages,
        Icon::More,
        Icon::Card,
        Icon::Link,
        Icon::Group,
        Icon::FitView,
        Icon::Trash,
        Icon::ExternalLink,
        Icon::Image,
        Icon::Sticky,
        Icon::Save,
        Icon::Paper,
        Icon::Pdf,
        Icon::Split,
        Icon::Search,
        Icon::ScrollV,
        Icon::ScrollH,
        Icon::Stylus,
        Icon::Sun,
        Icon::Moon,
        Icon::Hud,
        Icon::ArrowUp,
        Icon::ArrowDown,
        Icon::Copy,
        Icon::Bookmark,
        Icon::Pipette,
        Icon::Lock,
        Icon::Unlock,
        Icon::ChevronRight,
        Icon::ChevronDown,
        Icon::Close,
        Icon::Record,
        Icon::Pause,
        Icon::Play,
        Icon::Stop,
    ];
}

#[inline]
fn map_pt(origin: Pos2, scale: f32, x: f32, y: f32) -> Pos2 {
    Pos2::new(origin.x + x * scale, origin.y + y * scale)
}

fn arc_pts(
    origin: Pos2,
    scale: f32,
    cx: f32,
    cy: f32,
    r: f32,
    start_rad: f32,
    end_rad: f32,
    steps: usize,
) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start_rad + (end_rad - start_rad) * t;
            map_pt(origin, scale, cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

fn ellipse_pts(
    origin: Pos2,
    scale: f32,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    rot_rad: f32,
    steps: usize,
) -> Vec<Pos2> {
    let cr = rot_rad.cos();
    let sr = rot_rad.sin();
    (0..=steps)
        .map(|i| {
            let a = TAU * (i as f32 / steps as f32);
            let lx = rx * a.cos();
            let ly = ry * a.sin();
            map_pt(
                origin,
                scale,
                cx + lx * cr - ly * sr,
                cy + lx * sr + ly * cr,
            )
        })
        .collect()
}

fn poly(painter: &Painter, origin: Pos2, scale: f32, pts: &[(f32, f32)], stroke: Stroke) {
    let mapped: Vec<Pos2> = pts.iter().map(|&(x, y)| map_pt(origin, scale, x, y)).collect();
    painter.add(egui::Shape::line(mapped, stroke));
}

fn line(painter: &Painter, origin: Pos2, scale: f32, x0: f32, y0: f32, x1: f32, y1: f32, stroke: Stroke) {
    painter.line_segment([map_pt(origin, scale, x0, y0), map_pt(origin, scale, x1, y1)], stroke);
}

/// Paints a crisp 24x24 Lucide-style vector icon centered inside `rect`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height()).max(8.0);
    let origin = Pos2::new(
        rect.center().x - side * 0.5,
        rect.center().y - side * 0.5,
    );
    let s = side / 24.0;
    let sw = (side * 0.085).clamp(1.4, 2.2);
    let st = Stroke::new(sw, color);

    match icon {
        Icon::ChevronLeft => {
            poly(painter, origin, s, &[(15.0, 18.0), (9.0, 12.0), (15.0, 6.0)], st);
        }
        Icon::Undo => {
            // Arrowhead at top-left
            poly(painter, origin, s, &[(7.5, 5.5), (3.5, 9.5), (7.5, 13.5)], st);
            // Horizontal top bar
            line(painter, origin, s, 3.5, 9.5, 14.0, 9.5, st);
            // Right curved U-turn
            let arc = arc_pts(origin, s, 14.0, 14.0, 4.5, -FRAC_PI_2, FRAC_PI_2, 14);
            painter.add(egui::Shape::line(arc, st));
            // Short lower return tail
            line(painter, origin, s, 14.0, 18.5, 10.5, 18.5, st);
        }
        Icon::Redo => {
            // Arrowhead at top-right
            poly(painter, origin, s, &[(16.5, 5.5), (20.5, 9.5), (16.5, 13.5)], st);
            // Horizontal top bar
            line(painter, origin, s, 20.5, 9.5, 10.0, 9.5, st);
            // Left curved U-turn
            let arc = arc_pts(origin, s, 10.0, 14.0, 4.5, -FRAC_PI_2, -3.0 * FRAC_PI_2, 14);
            painter.add(egui::Shape::line(arc, st));
            // Short lower return tail
            line(painter, origin, s, 10.0, 18.5, 13.5, 18.5, st);
        }
        Icon::Pen => {
            // Fountain pen nib body
            poly(
                painter,
                origin,
                s,
                &[(12.0, 20.5), (4.5, 13.0), (14.5, 3.0), (21.0, 9.5), (12.0, 20.5)],
                st,
            );
            // Split line & breather hole
            line(painter, origin, s, 12.0, 20.5, 12.0, 14.0, st);
            painter.circle_filled(map_pt(origin, s, 12.0, 12.5), (1.3 * s).max(1.0), color);
            // Nib cuff
            line(painter, origin, s, 3.5, 18.5, 6.5, 21.5, st);
        }
        Icon::Pencil => {
            // Classic diagonal pencil
            poly(
                painter,
                origin,
                s,
                &[(4.0, 20.0), (5.0, 15.0), (16.5, 3.5), (20.5, 7.5), (9.0, 19.0), (4.0, 20.0)],
                st,
            );
            line(painter, origin, s, 14.0, 6.0, 18.0, 10.0, st);
        }
        Icon::Highlighter => {
            // Angled chisel marker + baseline highlight
            poly(
                painter,
                origin,
                s,
                &[(6.5, 15.0), (15.5, 5.0), (19.5, 9.0), (10.5, 18.5), (6.5, 15.0)],
                st,
            );
            poly(
                painter,
                origin,
                s,
                &[(6.5, 15.0), (4.0, 18.5), (8.0, 19.5), (10.5, 18.5)],
                st,
            );
            line(painter, origin, s, 13.5, 20.5, 20.5, 20.5, st);
        }
        Icon::Eraser => {
            // Tilted eraser block + baseline
            poly(
                painter,
                origin,
                s,
                &[(7.0, 20.0), (3.5, 16.5), (14.0, 5.0), (20.0, 11.0), (11.5, 20.0), (7.0, 20.0)],
                st,
            );
            line(painter, origin, s, 9.5, 10.0, 15.0, 15.5, st);
            line(painter, origin, s, 12.0, 20.0, 21.0, 20.0, st);
        }
        Icon::Lasso => {
            // Tilted oval loop + small knot & tail
            let loop_pts = ellipse_pts(origin, s, 12.0, 10.5, 7.5, 5.2, -0.35, 18);
            painter.add(egui::Shape::line(loop_pts, st));
            painter.circle_stroke(map_pt(origin, s, 8.5, 16.5), 1.6 * s, st);
            poly(painter, origin, s, &[(8.5, 18.1), (9.5, 20.8), (11.8, 21.2)], st);
        }
        Icon::Text => {
            // Serif capital T
            line(painter, origin, s, 5.0, 6.5, 19.0, 6.5, st);
            line(painter, origin, s, 5.0, 6.5, 5.0, 8.8, st);
            line(painter, origin, s, 19.0, 6.5, 19.0, 8.8, st);
            line(painter, origin, s, 12.0, 6.5, 12.0, 19.0, st);
            line(painter, origin, s, 9.0, 19.0, 15.0, 19.0, st);
        }
        Icon::Laser => {
            // Crosshair reticle + bright center dot
            painter.circle_stroke(map_pt(origin, s, 12.0, 12.0), 6.5 * s, st);
            line(painter, origin, s, 12.0, 2.5, 12.0, 5.5, st);
            line(painter, origin, s, 12.0, 18.5, 12.0, 21.5, st);
            line(painter, origin, s, 2.5, 12.0, 5.5, 12.0, st);
            line(painter, origin, s, 18.5, 12.0, 21.5, 12.0, st);
            painter.circle_filled(map_pt(origin, s, 12.0, 12.0), (2.2 * s).max(1.5), color);
        }
        Icon::Plus => {
            line(painter, origin, s, 12.0, 5.0, 12.0, 19.0, st);
            line(painter, origin, s, 5.0, 12.0, 19.0, 12.0, st);
        }
        Icon::Mic => {
            // Capsule body
            let cap = Rect::from_min_max(
                map_pt(origin, s, 9.2, 3.5),
                map_pt(origin, s, 14.8, 12.8),
            );
            painter.rect_stroke(cap, CornerRadius::same((3.0 * s).max(2.0) as u8), st, egui::StrokeKind::Middle);
            // U-cradle
            line(painter, origin, s, 5.8, 10.5, 5.8, 11.8, st);
            line(painter, origin, s, 18.2, 10.5, 18.2, 11.8, st);
            let cradle = arc_pts(origin, s, 12.0, 11.8, 6.2, 0.0, PI, 14);
            painter.add(egui::Shape::line(cradle, st));
            // Stem & base
            line(painter, origin, s, 12.0, 18.0, 12.0, 21.0, st);
            line(painter, origin, s, 8.8, 21.0, 15.2, 21.0, st);
        }
        Icon::Pages => {
            // Stacked documents
            let front = Rect::from_min_max(
                map_pt(origin, s, 7.5, 4.0),
                map_pt(origin, s, 19.0, 17.5),
            );
            painter.rect_stroke(front, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            poly(painter, origin, s, &[(4.5, 8.5), (4.5, 20.5), (15.0, 20.5)], st);
            line(painter, origin, s, 10.5, 8.8, 16.0, 8.8, st);
            line(painter, origin, s, 10.5, 12.6, 16.0, 12.6, st);
        }
        Icon::More => {
            let r = (1.7 * s).max(1.3);
            painter.circle_filled(map_pt(origin, s, 5.5, 12.0), r, color);
            painter.circle_filled(map_pt(origin, s, 12.0, 12.0), r, color);
            painter.circle_filled(map_pt(origin, s, 18.5, 12.0), r, color);
        }
        Icon::Card => {
            // Card with header rule
            let box_r = Rect::from_min_max(
                map_pt(origin, s, 3.5, 4.5),
                map_pt(origin, s, 20.5, 19.5),
            );
            painter.rect_stroke(box_r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            line(painter, origin, s, 3.5, 9.5, 20.5, 9.5, st);
            line(painter, origin, s, 7.0, 14.0, 14.5, 14.0, st);
        }
        Icon::Link => {
            // Two tilted interlocking chain loops
            let a = arc_pts(origin, s, 9.0, 15.0, 4.0, FRAC_PI_2 - 0.78, 3.0 * FRAC_PI_2 - 0.78, 12);
            painter.add(egui::Shape::line(a, st));
            let b = arc_pts(origin, s, 15.0, 9.0, 4.0, -FRAC_PI_2 - 0.78, FRAC_PI_2 - 0.78, 12);
            painter.add(egui::Shape::line(b, st));
            line(painter, origin, s, 8.8, 15.2, 15.2, 8.8, st);
        }
        Icon::Group => {
            // Corner brackets representing a dashed group box
            poly(painter, origin, s, &[(4.0, 8.5), (4.0, 4.0), (8.5, 4.0)], st);
            poly(painter, origin, s, &[(15.5, 4.0), (20.0, 4.0), (20.0, 8.5)], st);
            poly(painter, origin, s, &[(20.0, 15.5), (20.0, 20.0), (15.5, 20.0)], st);
            poly(painter, origin, s, &[(8.5, 20.0), (4.0, 20.0), (4.0, 15.5)], st);
            // Small center squares
            let r1 = Rect::from_min_max(map_pt(origin, s, 8.0, 8.5), map_pt(origin, s, 11.5, 15.5));
            let r2 = Rect::from_min_max(map_pt(origin, s, 13.0, 8.5), map_pt(origin, s, 16.5, 12.5));
            painter.rect_stroke(r1, CornerRadius::same(1), Stroke::new(sw * 0.8, color), egui::StrokeKind::Middle);
            painter.rect_stroke(r2, CornerRadius::same(1), Stroke::new(sw * 0.8, color), egui::StrokeKind::Middle);
        }
        Icon::FitView => {
            // Expand/maximize 4 corners
            poly(painter, origin, s, &[(4.0, 9.0), (4.0, 4.0), (9.0, 4.0)], st);
            poly(painter, origin, s, &[(15.0, 4.0), (20.0, 4.0), (20.0, 9.0)], st);
            poly(painter, origin, s, &[(20.0, 15.0), (20.0, 20.0), (15.0, 20.0)], st);
            poly(painter, origin, s, &[(9.0, 20.0), (4.0, 20.0), (4.0, 15.0)], st);
        }
        Icon::Trash => {
            line(painter, origin, s, 4.0, 6.5, 20.0, 6.5, st);
            poly(painter, origin, s, &[(9.0, 6.5), (9.0, 4.0), (15.0, 4.0), (15.0, 6.5)], st);
            poly(painter, origin, s, &[(6.0, 6.5), (7.0, 20.0), (17.0, 20.0), (18.0, 6.5)], st);
            line(painter, origin, s, 10.2, 10.5, 10.5, 16.5, st);
            line(painter, origin, s, 13.8, 10.5, 13.5, 16.5, st);
        }
        Icon::ExternalLink => {
            poly(painter, origin, s, &[(10.0, 5.5), (4.5, 5.5), (4.5, 19.5), (18.5, 19.5), (18.5, 14.0)], st);
            line(painter, origin, s, 14.0, 4.5, 19.5, 4.5, st);
            line(painter, origin, s, 19.5, 4.5, 19.5, 10.0, st);
            line(painter, origin, s, 19.5, 4.5, 10.5, 13.5, st);
        }
        Icon::Image => {
            let box_r = Rect::from_min_max(map_pt(origin, s, 3.5, 4.0), map_pt(origin, s, 20.5, 20.0));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.circle_filled(map_pt(origin, s, 8.8, 9.2), (1.7 * s).max(1.1), color);
            poly(painter, origin, s, &[(4.5, 18.5), (10.5, 12.8), (14.5, 16.5), (17.0, 14.2), (19.5, 17.5)], st);
        }
        Icon::Sticky => {
            // Square note with folded bottom-right corner
            poly(
                painter,
                origin,
                s,
                &[(4.0, 4.0), (20.0, 4.0), (20.0, 14.5), (14.5, 20.0), (4.0, 20.0), (4.0, 4.0)],
                st,
            );
            poly(painter, origin, s, &[(14.5, 20.0), (14.5, 14.5), (20.0, 14.5)], st);
        }
        Icon::Save => {
            poly(
                painter,
                origin,
                s,
                &[(4.5, 4.0), (16.5, 4.0), (20.0, 7.5), (20.0, 20.0), (4.5, 20.0), (4.5, 4.0)],
                st,
            );
            let label = Rect::from_min_max(map_pt(origin, s, 8.0, 4.0), map_pt(origin, s, 15.0, 9.0));
            painter.rect_stroke(label, CornerRadius::ZERO, st, egui::StrokeKind::Middle);
            let slot = Rect::from_min_max(map_pt(origin, s, 7.5, 13.5), map_pt(origin, s, 16.5, 20.0));
            painter.rect_stroke(slot, CornerRadius::ZERO, st, egui::StrokeKind::Middle);
        }
        Icon::Paper => {
            let box_r = Rect::from_min_max(map_pt(origin, s, 4.5, 3.5), map_pt(origin, s, 19.5, 20.5));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            line(painter, origin, s, 8.0, 8.5, 16.0, 8.5, st);
            line(painter, origin, s, 8.0, 12.2, 16.0, 12.2, st);
            line(painter, origin, s, 8.0, 15.9, 13.5, 15.9, st);
        }
        Icon::Pdf => {
            poly(
                painter,
                origin,
                s,
                &[(5.5, 3.5), (14.0, 3.5), (18.5, 8.0), (18.5, 20.5), (5.5, 20.5), (5.5, 3.5)],
                st,
            );
            poly(painter, origin, s, &[(14.0, 3.5), (14.0, 8.0), (18.5, 8.0)], st);
            line(painter, origin, s, 8.8, 12.8, 15.2, 12.8, st);
            line(painter, origin, s, 8.8, 16.2, 15.2, 16.2, st);
        }
        Icon::Split => {
            let box_r = Rect::from_min_max(map_pt(origin, s, 3.5, 4.5), map_pt(origin, s, 20.5, 19.5));
            painter.rect_stroke(box_r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            line(painter, origin, s, 12.0, 4.5, 12.0, 19.5, st);
        }
        Icon::Search => {
            painter.circle_stroke(map_pt(origin, s, 10.8, 10.8), 6.0 * s, st);
            line(painter, origin, s, 15.2, 15.2, 20.2, 20.2, st);
        }
        Icon::ScrollV => {
            line(painter, origin, s, 12.0, 4.0, 12.0, 20.0, st);
            poly(painter, origin, s, &[(8.0, 8.0), (12.0, 4.0), (16.0, 8.0)], st);
            poly(painter, origin, s, &[(8.0, 16.0), (12.0, 20.0), (16.0, 16.0)], st);
        }
        Icon::ScrollH => {
            line(painter, origin, s, 4.0, 12.0, 20.0, 12.0, st);
            poly(painter, origin, s, &[(8.0, 8.0), (4.0, 12.0), (8.0, 16.0)], st);
            poly(painter, origin, s, &[(16.0, 8.0), (20.0, 12.0), (16.0, 16.0)], st);
        }
        Icon::Stylus => {
            // Precision stylus tip
            line(painter, origin, s, 12.0, 20.0, 20.0, 20.0, st);
            poly(
                painter,
                origin,
                s,
                &[(4.5, 19.5), (6.0, 14.5), (15.5, 5.0), (19.0, 8.5), (9.5, 18.0), (4.5, 19.5)],
                st,
            );
        }
        Icon::Sun => {
            painter.circle_stroke(
                egui::pos2(origin.x + 12.0 * s, origin.y + 12.0 * s),
                4.0 * s,
                st,
            );
            for i in 0..8 {
                let a = (i as f32) * PI / 4.0;
                let (sin, cos) = a.sin_cos();
                line(
                    painter,
                    origin,
                    s,
                    12.0 + cos * 6.8,
                    12.0 + sin * 6.8,
                    12.0 + cos * 9.5,
                    12.0 + sin * 9.5,
                    st,
                );
            }
        }
        Icon::Moon => {
            let outer = arc_pts(origin, s, 12.5, 12.5, 7.5, 0.55, 2.0 * PI - 1.3, 18);
            painter.add(egui::Shape::line(outer, st));
            let inner = arc_pts(origin, s, 16.2, 8.8, 6.2, PI - 0.15, PI / 2.0 - 0.25, 14);
            painter.add(egui::Shape::line(inner, st));
        }
        Icon::Hud => {
            // Pulse / telemetry waveform
            poly(
                painter,
                origin,
                s,
                &[(3.0, 12.5), (7.5, 12.5), (10.0, 5.5), (14.0, 18.5), (16.5, 12.5), (21.0, 12.5)],
                st,
            );
        }
        Icon::ArrowUp => {
            line(painter, origin, s, 12.0, 19.0, 12.0, 5.0, st);
            poly(painter, origin, s, &[(6.0, 11.0), (12.0, 5.0), (18.0, 11.0)], st);
        }
        Icon::ArrowDown => {
            line(painter, origin, s, 12.0, 5.0, 12.0, 19.0, st);
            poly(painter, origin, s, &[(6.0, 13.0), (12.0, 19.0), (18.0, 13.0)], st);
        }
        Icon::Copy => {
            let front = Rect::from_min_max(map_pt(origin, s, 9.0, 9.0), map_pt(origin, s, 20.0, 20.0));
            painter.rect_stroke(front, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            poly(painter, origin, s, &[(5.0, 15.0), (4.0, 15.0), (4.0, 4.0), (15.0, 4.0), (15.0, 5.0)], st);
        }
        Icon::Bookmark => {
            poly(
                painter,
                origin,
                s,
                &[(6.0, 4.0), (18.0, 4.0), (18.0, 20.5), (12.0, 16.0), (6.0, 20.5), (6.0, 4.0)],
                st,
            );
        }
        Icon::Pipette => {
            // Eyedropper tip & barrel
            poly(
                painter,
                origin,
                s,
                &[(4.0, 20.0), (5.5, 15.0), (14.5, 6.0), (18.0, 9.5), (9.0, 18.5), (4.0, 20.0)],
                st,
            );
            // Bulb ring
            line(painter, origin, s, 12.8, 4.2, 19.8, 11.2, st);
            let bulb = arc_pts(origin, s, 17.6, 6.4, 2.8, -FRAC_PI_2 - 0.78, FRAC_PI_2 - 0.78, 10);
            painter.add(egui::Shape::line(bulb, st));
        }
        Icon::Lock => {
            let body = Rect::from_min_max(map_pt(origin, s, 5.0, 11.0), map_pt(origin, s, 19.0, 20.0));
            painter.rect_stroke(body, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            let shackle = arc_pts(origin, s, 12.0, 10.5, 4.0, PI, 0.0, 12);
            painter.add(egui::Shape::line(shackle, st));
            line(painter, origin, s, 8.0, 10.5, 8.0, 11.0, st);
            line(painter, origin, s, 16.0, 10.5, 16.0, 11.0, st);
        }
        Icon::Unlock => {
            let body = Rect::from_min_max(map_pt(origin, s, 5.0, 11.0), map_pt(origin, s, 19.0, 20.0));
            painter.rect_stroke(body, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            let shackle = arc_pts(origin, s, 12.0, 8.2, 4.0, PI, 0.0, 12);
            painter.add(egui::Shape::line(shackle, st));
            line(painter, origin, s, 8.0, 8.2, 8.0, 11.0, st);
        }
        Icon::ChevronRight => {
            poly(painter, origin, s, &[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)], st);
        }
        Icon::ChevronDown => {
            poly(painter, origin, s, &[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)], st);
        }
        Icon::Close => {
            line(painter, origin, s, 6.0, 6.0, 18.0, 18.0, st);
            line(painter, origin, s, 18.0, 6.0, 6.0, 18.0, st);
        }
        Icon::Record => {
            let center = map_pt(origin, s, 12.0, 12.0);
            painter.circle_stroke(center, 8.5 * s, st);
            painter.circle_filled(center, 4.5 * s, color);
        }
        Icon::Pause => {
            let r1 = Rect::from_min_max(map_pt(origin, s, 6.5, 5.0), map_pt(origin, s, 10.0, 19.0));
            let r2 = Rect::from_min_max(map_pt(origin, s, 14.0, 5.0), map_pt(origin, s, 17.5, 19.0));
            painter.rect_filled(r1, CornerRadius::same(1), color);
            painter.rect_filled(r2, CornerRadius::same(1), color);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    map_pt(origin, s, 7.0, 5.0),
                    map_pt(origin, s, 19.0, 12.0),
                    map_pt(origin, s, 7.0, 19.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            let r = Rect::from_min_max(map_pt(origin, s, 6.5, 6.5), map_pt(origin, s, 17.5, 17.5));
            painter.rect_filled(r, CornerRadius::same(2), color);
        }
    }
}

fn button_colors(
    selected: bool,
    active_tint: bool,
    danger: bool,
    hovered: bool,
    enabled: bool,
    dark: bool,
) -> (Color32, Color32) {
    let (mut bg, mut fg) = if danger {
        (
            Color32::from_rgba_unmultiplied(232, 66, 56, 224),
            Color32::WHITE,
        )
    } else if selected {
        (Color32::from_rgb(38, 122, 245), Color32::WHITE)
    } else if active_tint {
        if dark {
            (
                Color32::from_rgba_unmultiplied(52, 128, 240, 72),
                Color32::from_rgb(138, 192, 255),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(38, 122, 245, 34),
                Color32::from_rgb(24, 96, 210),
            )
        }
    } else {
        let fg = if dark {
            Color32::from_rgb(218, 224, 236)
        } else {
            Color32::from_rgb(48, 54, 66)
        };
        let bg = if hovered && enabled {
            if dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 22)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 18)
            }
        } else {
            Color32::TRANSPARENT
        };
        (bg, fg)
    };

    if !enabled {
        bg = Color32::TRANSPARENT;
        fg = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 88);
    }
    (bg, fg)
}

/// Compact 32x28 icon-only rounded button (Undo, Redo, +, ...).
pub fn icon_only_btn(
    ui: &mut Ui,
    icon: Icon,
    active: bool,
    enabled: bool,
    danger: bool,
    dark: bool,
    tooltip: &str,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(32.0, 28.0), sense);
    let (bg, fg) = button_colors(false, active, danger, resp.hovered(), enabled, dark);
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    }
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
    paint_icon(ui.painter(), icon_rect, icon, fg);
    resp.on_hover_text(tooltip)
}

/// Finger-friendly 36x36 rounded close icon button with centered 16dp `Icon::Close`.
pub fn close_icon_btn(ui: &mut Ui, dark: bool, tooltip: &str) -> Response {
    close_icon_btn_sized(ui, Vec2::new(36.0, 36.0), dark, tooltip)
}

/// Scaled close icon button with centered proportional `Icon::Close`.
pub fn close_icon_btn_sized(ui: &mut Ui, size: Vec2, dark: bool, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (bg, fg) = button_colors(
        false,
        false,
        false,
        resp.hovered() || resp.is_pointer_button_down_on(),
        true,
        dark,
    );
    if bg != Color32::TRANSPARENT {
        let cr = (size.x.min(size.y) * 0.25).clamp(4.0, 10.0) as u8;
        ui.painter().rect_filled(rect, CornerRadius::same(cr), bg);
    }
    let icon_sz = (size.x.min(size.y) * 0.45).clamp(10.0, 20.0);
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_sz));
    paint_icon(ui.painter(), icon_rect, Icon::Close, fg);
    resp.on_hover_text(tooltip)
}

/// Sleek rounded pill button displaying a 15dp vector icon and an optional concise label.
#[allow(clippy::too_many_arguments)]
pub fn icon_pill_btn(
    ui: &mut Ui,
    icon: Icon,
    label: Option<&str>,
    selected: bool,
    active_tint: bool,
    danger: bool,
    dark: bool,
    tooltip: &str,
) -> Response {
    let icon_sz = 15.0_f32;
    let pad_x = if label.is_some() { 9.0 } else { 8.0 };
    let gap = 5.0_f32;
    let h = 28.0_f32;

    let (bg_guess, fg_guess) = button_colors(selected, active_tint, danger, false, true, dark);
    let _ = bg_guess;
    let galley = label.map(|txt| {
        let rt = if selected || danger {
            RichText::new(txt).strong().size(12.5).color(fg_guess)
        } else {
            RichText::new(txt).size(12.5).color(fg_guess)
        };
        let font_id = egui::FontId::proportional(12.5);
        ui.painter().layout_no_wrap(rt.text().to_string(), font_id, fg_guess)
    });

    let text_w = galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
    let total_w = pad_x + icon_sz + if galley.is_some() { gap + text_w } else { 0.0 } + pad_x;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, h), Sense::click());
    let (bg, fg) = button_colors(selected, active_tint, danger, resp.hovered(), true, dark);

    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    }

    let icon_center = if galley.is_some() {
        Pos2::new(rect.min.x + pad_x + icon_sz * 0.5, rect.center().y)
    } else {
        rect.center()
    };
    paint_icon(
        ui.painter(),
        Rect::from_center_size(icon_center, Vec2::splat(icon_sz)),
        icon,
        fg,
    );
    if let Some(g) = galley {
        let text_pos = Pos2::new(
            rect.min.x + pad_x + icon_sz + gap,
            rect.center().y - g.size().y * 0.5,
        );
        ui.painter().galley(text_pos, g, fg);
    }
    resp.on_hover_text(tooltip)
}

/// Full-width popover menu row with a 15dp vector icon and label.
pub fn icon_menu_row(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    active: bool,
    dark: bool,
) -> Response {
    let w = ui.available_width().max(150.0);
    let h = 28.0_f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let (bg, fg) = button_colors(false, active, false, resp.hovered(), true, dark);
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    }
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.min.x + 14.0, rect.center().y),
        Vec2::splat(15.0),
    );
    paint_icon(ui.painter(), icon_rect, icon, fg);
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(12.5),
        fg,
    );
    let text_pos = Pos2::new(rect.min.x + 29.0, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(text_pos, galley, fg);
    resp
}
