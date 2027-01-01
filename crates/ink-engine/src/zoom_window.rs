use core_model::Rect;

/// Magnified Wrist-Rest Zoom Window Loupe state pinned to the bottom of the screen.
#[derive(Clone, Debug)]
pub struct ZoomWindowState {
    pub enabled: bool,
    pub page_idx: usize,
    /// Target page-local rectangle shown magnified in the bottom loupe.
    pub source_rect_pt: Rect,
    /// Fraction of viewport height occupied by the bottom loupe (`0.25..=0.45`).
    pub height_fraction: f32,
    /// Horizontal threshold ratio inside `source_rect_pt` that triggers auto-advance.
    pub auto_advance_ratio: f32,
    pub left_margin_pt: f32,
}

impl Default for ZoomWindowState {
    fn default() -> Self {
        Self {
            enabled: false,
            page_idx: 0,
            source_rect_pt: Rect::from_xywh(56.0, 96.0, 220.0, 92.0),
            height_fraction: 0.34,
            auto_advance_ratio: 0.80,
            left_margin_pt: 56.0,
        }
    }
}

impl ZoomWindowState {
    /// Bottom screen rectangle of the Zoom Window loupe in pane-local pixels.
    pub fn loupe_screen_rect(&self, vp_w_px: f32, vp_h_px: f32) -> Rect {
        let max_h = (vp_h_px * 0.48).max(1.0);
        let min_h = 140.0_f32.min(max_h);
        let h = (vp_h_px * self.height_fraction).clamp(min_h, max_h);
        Rect::from_xywh(0.0, vp_h_px - h, vp_w_px, h)
    }

    pub fn contains_screen_point(&self, x_px: f32, y_px: f32, vp_w_px: f32, vp_h_px: f32) -> bool {
        self.enabled && self.loupe_screen_rect(vp_w_px, vp_h_px).contains_point(x_px, y_px)
    }

    /// Maps a screen pixel inside the bottom loupe to page-local points inside `source_rect_pt`.
    pub fn loupe_screen_to_page_local(
        &self,
        x_px: f32,
        y_px: f32,
        vp_w_px: f32,
        vp_h_px: f32,
    ) -> (f32, f32) {
        let lr = self.loupe_screen_rect(vp_w_px, vp_h_px);
        let scale_x = lr.width() / self.source_rect_pt.width().max(1.0);
        let scale_y = lr.height() / self.source_rect_pt.height().max(1.0);
        let s = scale_x.min(scale_y).max(0.1);

        let drawn_w = self.source_rect_pt.width() * s;
        let drawn_h = self.source_rect_pt.height() * s;
        let off_x = lr.min_x + (lr.width() - drawn_w) * 0.5;
        let off_y = lr.min_y + (lr.height() - drawn_h) * 0.5;

        let lx = self.source_rect_pt.min_x + (x_px - off_x) / s;
        let ly = self.source_rect_pt.min_y + (y_px - off_y) / s;
        (lx, ly)
    }

    /// Advances the Zoom Window horizontally (or wraps to the next line) when a stroke ends
    /// inside the auto-advance margin zone.
    pub fn check_auto_advance(&mut self, stroke_end_local: (f32, f32), page_size: (f32, f32)) -> bool {
        if !self.enabled {
            return false;
        }
        let w = self.source_rect_pt.width();
        let h = self.source_rect_pt.height();
        let trigger_x = self.source_rect_pt.min_x + w * self.auto_advance_ratio;
        if stroke_end_local.0 < trigger_x {
            return false;
        }

        let next_x = self.source_rect_pt.min_x + w * 0.65;
        let max_x = (page_size.0 - w - 16.0).max(self.left_margin_pt);
        if next_x <= max_x {
            self.source_rect_pt = Rect::from_xywh(next_x, self.source_rect_pt.min_y, w, h);
        } else {
            // Wrap to left margin on next line
            let next_y = (self.source_rect_pt.min_y + h * 0.72)
                .min((page_size.1 - h - 16.0).max(16.0));
            self.source_rect_pt = Rect::from_xywh(self.left_margin_pt, next_y, w, h);
        }
        true
    }

    pub fn move_source_by(&mut self, dx_pt: f32, dy_pt: f32, page_size: (f32, f32)) {
        let w = self.source_rect_pt.width();
        let h = self.source_rect_pt.height();
        let nx = (self.source_rect_pt.min_x + dx_pt).clamp(0.0, (page_size.0 - w).max(0.0));
        let ny = (self.source_rect_pt.min_y + dy_pt).clamp(0.0, (page_size.1 - h).max(0.0));
        self.source_rect_pt = Rect::from_xywh(nx, ny, w, h);
    }
}
