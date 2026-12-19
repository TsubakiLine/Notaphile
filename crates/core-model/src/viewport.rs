use crate::document::NoteDocument;
use crate::stroke::Rect;
use serde::{Deserialize, Serialize};

pub const MIN_ZOOM: f32 = 0.25;
pub const MAX_ZOOM: f32 = 5.0;

/// Camera and display-density state mapping screen pixels to logical world points.
///
/// Convention:
/// - `camera_x`, `camera_y` is the top-left world coordinate at screen pixel `(0, 0)`.
/// - At `zoom = 1.0`, `1.0` world point spans `density` physical pixels.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewportState {
    pub camera_x: f32,
    pub camera_y: f32,
    pub zoom: f32,
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
    pub density: f32,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            camera_x: -320.0,
            camera_y: -32.0,
            zoom: 1.0,
            viewport_width_px: 2800.0,
            viewport_height_px: 1752.0,
            density: 2.0,
        }
    }
}

impl ViewportState {
    pub fn new(width_px: f32, height_px: f32, density: f32) -> Self {
        Self {
            viewport_width_px: width_px.max(1.0),
            viewport_height_px: height_px.max(1.0),
            density: density.max(0.5),
            ..Self::default()
        }
    }

    /// Physical pixels per logical world point (`zoom * density`).
    #[inline]
    pub fn scale_px_per_pt(&self) -> f32 {
        (self.zoom * self.density).max(0.01)
    }

    #[inline]
    pub fn screen_to_world(&self, x_px: f32, y_px: f32) -> (f32, f32) {
        let s = self.scale_px_per_pt();
        (self.camera_x + x_px / s, self.camera_y + y_px / s)
    }

    #[inline]
    pub fn world_to_screen(&self, wx: f32, wy: f32) -> (f32, f32) {
        let s = self.scale_px_per_pt();
        ((wx - self.camera_x) * s, (wy - self.camera_y) * s)
    }

    /// Pans the viewport by a finger/drag delta in screen pixels.
    pub fn pan_by_screen_delta(&mut self, dx_px: f32, dy_px: f32) {
        let s = self.scale_px_per_pt();
        self.camera_x -= dx_px / s;
        self.camera_y -= dy_px / s;
    }

    /// Multiplies zoom by `factor` while keeping the world point under `(anchor_x_px, anchor_y_px)` fixed.
    pub fn zoom_around_screen_point(&mut self, factor: f32, anchor_x_px: f32, anchor_y_px: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let (wx, wy) = self.screen_to_world(anchor_x_px, anchor_y_px);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let s = self.scale_px_per_pt();
        self.camera_x = wx - anchor_x_px / s;
        self.camera_y = wy - anchor_y_px / s;
    }

    /// Sets zoom and centers the camera so a page of `page_width_pt` fits comfortably with `margin_pt`.
    pub fn fit_page_width(&mut self, page_width_pt: f32, margin_pt: f32) {
        let target_world_w = (page_width_pt + margin_pt * 2.0).max(100.0);
        let ideal_zoom = self.viewport_width_px / (target_world_w * self.density);
        self.zoom = ideal_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let visible_w = self.viewport_width_px / self.scale_px_per_pt();
        self.camera_x = -visible_w * 0.5;
        self.camera_y = -margin_pt.max(24.0);
    }

    pub fn set_viewport_size(&mut self, width_px: f32, height_px: f32) {
        if width_px > 0.0 && height_px > 0.0 {
            self.viewport_width_px = width_px;
            self.viewport_height_px = height_px;
        }
    }

    pub fn visible_world_rect(&self) -> Rect {
        let (max_x, max_y) = self.screen_to_world(self.viewport_width_px, self.viewport_height_px);
        Rect {
            min_x: self.camera_x,
            min_y: self.camera_y,
            max_x,
            max_y,
        }
    }

    /// Clamps the camera within generous overscroll margins around the document.
    pub fn clamp_camera_to_document(&mut self, doc: &NoteDocument) {
        self.clamp_camera_to_document_for_mode(doc, crate::tool::ScrollMode::VerticalContinuous);
    }

    pub fn clamp_camera_to_document_for_mode(
        &mut self,
        doc: &NoteDocument,
        mode: crate::tool::ScrollMode,
    ) {
        if doc.infinite_canvas {
            return;
        }
        let s = self.scale_px_per_pt();
        let view_w = self.viewport_width_px / s;
        let view_h = self.viewport_height_px / s;
        let margin_x = (view_w * 0.45).max(180.0);
        let margin_y = (view_h * 0.45).max(180.0);

        match mode {
            crate::tool::ScrollMode::VerticalContinuous => {
                let half_doc_w = doc.max_page_width_pt() * 0.5;
                let doc_h = doc.total_height_pt();
                let min_cam_x = -half_doc_w - margin_x;
                let max_cam_x = (half_doc_w + margin_x - view_w).max(min_cam_x);
                let min_cam_y = -margin_y;
                let max_cam_y = (doc_h + margin_y - view_h).max(min_cam_y);
                self.camera_x = self.camera_x.clamp(min_cam_x, max_cam_x);
                self.camera_y = self.camera_y.clamp(min_cam_y, max_cam_y);
            }
            crate::tool::ScrollMode::HorizontalSinglePage => {
                let first_w = doc
                    .pages
                    .first()
                    .map(|p| p.size.dimensions().0)
                    .unwrap_or(595.28);
                let min_x = -first_w * 0.5 - margin_x;
                let max_x = (min_x + doc.total_width_horizontal_pt() + margin_x * 2.0 - view_w)
                    .max(min_x);
                let doc_h = doc.max_page_height_pt();
                let min_y = -margin_y;
                let max_y = (doc_h + margin_y - view_h).max(min_y);
                self.camera_x = self.camera_x.clamp(min_x, max_x);
                self.camera_y = self.camera_y.clamp(min_y, max_y);
            }
        }
    }
}
