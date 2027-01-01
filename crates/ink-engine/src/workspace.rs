use crate::input::{MotionSample, PointerAction};
use crate::lasso::{clone_clipboard_with_offset, extract_clipboard};
use crate::session::CanvasController;
use core_model::{ClipboardPayload, EditCommand, Rect};

/// Identifies which note pane is targeted in Split View.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum PaneId {
    #[default]
    Primary,
    Secondary,
}

/// Coordinates single-note and landscape side-by-side dual-note Split View.
#[derive(Debug)]
pub struct SplitWorkspace {
    pub primary: CanvasController,
    pub secondary: CanvasController,
    pub split_enabled: bool,
    pub split_ratio: f32,
    pub active_pane: PaneId,
    pub shared_clipboard: Option<ClipboardPayload>,
}

impl Default for SplitWorkspace {
    fn default() -> Self {
        Self::new(2800.0, 1752.0, 2.0)
    }
}

impl SplitWorkspace {
    pub fn new(width_px: f32, height_px: f32, density: f32) -> Self {
        let primary = CanvasController::new(width_px, height_px, density);
        let mut secondary = CanvasController::new(width_px * 0.5, height_px, density);
        secondary.document.title = "Reference Note".to_string();
        Self {
            primary,
            secondary,
            split_enabled: false,
            split_ratio: 0.5,
            active_pane: PaneId::Primary,
            shared_clipboard: None,
        }
    }

    pub fn active(&self) -> &CanvasController {
        match self.active_pane {
            PaneId::Primary => &self.primary,
            PaneId::Secondary => &self.secondary,
        }
    }

    pub fn active_mut(&mut self) -> &mut CanvasController {
        match self.active_pane {
            PaneId::Primary => &mut self.primary,
            PaneId::Secondary => &mut self.secondary,
        }
    }

    pub fn set_viewport_size(&mut self, total_w_px: f32, total_h_px: f32, density: f32) {
        let (left_r, right_r) = self.pane_viewport_rects(total_w_px, total_h_px);
        self.primary.viewport.density = density;
        self.primary
            .viewport
            .set_viewport_size(left_r.width(), left_r.height());
        if let Some(rr) = right_r {
            self.secondary.viewport.density = density;
            self.secondary
                .viewport
                .set_viewport_size(rr.width(), rr.height());
        }
    }

    pub fn pane_viewport_rects(&self, total_w_px: f32, total_h_px: f32) -> (Rect, Option<Rect>) {
        if !self.split_enabled {
            return (Rect::from_xywh(0.0, 0.0, total_w_px, total_h_px), None);
        }
        let ratio = self.split_ratio.clamp(0.25, 0.75);
        let divider_w = 6.0_f32;
        let left_w = (total_w_px * ratio - divider_w * 0.5).max(100.0);
        let right_x = left_w + divider_w;
        let right_w = (total_w_px - right_x).max(100.0);
        (
            Rect::from_xywh(0.0, 0.0, left_w, total_h_px),
            Some(Rect::from_xywh(right_x, 0.0, right_w, total_h_px)),
        )
    }

    pub fn route_sample(&mut self, mut sample: MotionSample, total_w_px: f32, total_h_px: f32) {
        if !self.split_enabled {
            self.active_pane = PaneId::Primary;
            self.primary.process_sample(sample);
            return;
        }

        let (left_r, right_opt) = self.pane_viewport_rects(total_w_px, total_h_px);
        let right_r = right_opt.unwrap_or(left_r);

        if matches!(
            sample.action,
            PointerAction::Down | PointerAction::PointerDown | PointerAction::HoverEnter
        ) && !self.active().has_active_interaction()
        {
            self.active_pane = if sample.x_px >= right_r.min_x {
                PaneId::Secondary
            } else {
                PaneId::Primary
            };
        }

        match self.active_pane {
            PaneId::Primary => {
                self.primary.process_sample(sample);
            }
            PaneId::Secondary => {
                sample.x_px -= right_r.min_x;
                self.secondary.process_sample(sample);
            }
        }
    }

    pub fn tick_since_last_event(&mut self, idle_us: u64) {
        self.primary.tick_since_last_event(idle_us);
        if self.split_enabled {
            self.secondary.tick_since_last_event(idle_us);
        }
    }

    /// Copies or moves the active pane's Lasso selection directly into the opposite pane's page 0.
    pub fn transfer_selection_to_other_pane(&mut self, move_items: bool) -> bool {
        if !self.split_enabled {
            return false;
        }
        let (src, dst) = match self.active_pane {
            PaneId::Primary => (&mut self.primary, &mut self.secondary),
            PaneId::Secondary => (&mut self.secondary, &mut self.primary),
        };
        let Some(sel) = src.selection.clone() else {
            return false;
        };
        let Some(src_page) = src.document.pages.get(sel.page_idx) else {
            return false;
        };
        let payload = extract_clipboard(src_page, &sel);
        if payload.is_empty() {
            return false;
        }

        let dst_page_idx = dst
            .current_page_idx
            .min(dst.document.pages.len().saturating_sub(1));
        let (strokes, text_boxes, images, sticky_notes) =
            clone_clipboard_with_offset(&payload, 18.0, 18.0, &dst.id_gen);

        dst.undo_stack.execute(
            EditCommand::AddElements {
                page_idx: dst_page_idx,
                strokes,
                text_boxes,
                images,
                sticky_notes,
            },
            &mut dst.document,
        );
        dst.dirty_strokes = true;

        if move_items {
            src.lasso_delete();
        }
        true
    }
}
