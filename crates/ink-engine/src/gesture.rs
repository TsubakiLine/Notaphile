use crate::input::{MotionSample, PointerAction};
use std::collections::HashMap;

const TAP_MAX_DURATION_US: u64 = 300_000;
const TAP_MAX_DRIFT_DP: f32 = 18.0;
const MIN_PINCH_SPAN_PX: f32 = 4.0;

/// High-level tablet touch gesture emitted by `GestureRecognizer`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum GestureAction {
    Pan {
        dx_px: f32,
        dy_px: f32,
    },
    PinchZoom {
        scale_factor: f32,
        anchor_x_px: f32,
        anchor_y_px: f32,
        pan_dx_px: f32,
        pan_dy_px: f32,
    },
    TwoFingerTap,
    ThreeFingerTap,
}

#[derive(Copy, Clone, Debug)]
struct FingerContact {
    start_x: f32,
    start_y: f32,
    last_x: f32,
    last_y: f32,
}

/// Recognizes 1-finger pan, 2-finger pinch-zoom + pan, and 2/3-finger tap undo/redo gestures.
#[derive(Clone, Debug, Default)]
pub struct GestureRecognizer {
    contacts: HashMap<i32, FingerContact>,
    cluster_start_us: Option<u64>,
    max_simultaneous_fingers: usize,
    max_drift_px: f32,
}

impl GestureRecognizer {
    pub fn reset(&mut self) {
        self.contacts.clear();
        self.cluster_start_us = None;
        self.max_simultaneous_fingers = 0;
        self.max_drift_px = 0.0;
    }

    /// Processes a finger `MotionSample` and returns an optional `GestureAction`.
    pub fn handle_sample(
        &mut self,
        sample: &MotionSample,
        density: f32,
        allow_single_finger_pan: bool,
    ) -> Option<GestureAction> {
        match sample.action {
            PointerAction::Down | PointerAction::PointerDown => {
                if self.contacts.is_empty() {
                    self.cluster_start_us = Some(sample.timestamp_us);
                    self.max_simultaneous_fingers = 0;
                    self.max_drift_px = 0.0;
                }
                self.contacts.insert(
                    sample.pointer_id,
                    FingerContact {
                        start_x: sample.x_px,
                        start_y: sample.y_px,
                        last_x: sample.x_px,
                        last_y: sample.y_px,
                    },
                );
                self.max_simultaneous_fingers =
                    self.max_simultaneous_fingers.max(self.contacts.len());
                None
            }
            PointerAction::Move => {
                let prev_state = self.snapshot_two_fingers();
                if let Some(c) = self.contacts.get_mut(&sample.pointer_id) {
                    let dx = sample.x_px - c.last_x;
                    let dy = sample.y_px - c.last_y;
                    let drift = (sample.x_px - c.start_x).hypot(sample.y_px - c.start_y);
                    self.max_drift_px = self.max_drift_px.max(drift);
                    c.last_x = sample.x_px;
                    c.last_y = sample.y_px;

                    if self.contacts.len() == 1 && allow_single_finger_pan {
                        if dx != 0.0 || dy != 0.0 {
                            return Some(GestureAction::Pan { dx_px: dx, dy_px: dy });
                        }
                        return None;
                    }
                } else {
                    // If the initial `Down` was swallowed by the palm-rejection grace period,
                    // seed the contact on the first accepted `Move` so the user doesn't have
                    // to lift and press a second time to pan right after drawing.
                    if self.contacts.is_empty() {
                        self.cluster_start_us = Some(sample.timestamp_us);
                        self.max_simultaneous_fingers = 0;
                        self.max_drift_px = 0.0;
                    }
                    self.contacts.insert(
                        sample.pointer_id,
                        FingerContact {
                            start_x: sample.x_px,
                            start_y: sample.y_px,
                            last_x: sample.x_px,
                            last_y: sample.y_px,
                        },
                    );
                    self.max_simultaneous_fingers =
                        self.max_simultaneous_fingers.max(self.contacts.len());
                    return None;
                }

                if self.contacts.len() == 2 {
                    if let (Some((p_mid, p_dist)), Some((c_mid, c_dist))) =
                        (prev_state, self.snapshot_two_fingers())
                    {
                        let pan_dx = c_mid.0 - p_mid.0;
                        let pan_dy = c_mid.1 - p_mid.1;
                        let scale_factor = if p_dist >= MIN_PINCH_SPAN_PX && c_dist >= MIN_PINCH_SPAN_PX
                        {
                            (c_dist / p_dist).clamp(0.5, 2.0)
                        } else {
                            1.0
                        };
                        return Some(GestureAction::PinchZoom {
                            scale_factor,
                            anchor_x_px: c_mid.0,
                            anchor_y_px: c_mid.1,
                            pan_dx_px: pan_dx,
                            pan_dy_px: pan_dy,
                        });
                    }
                }
                None
            }
            PointerAction::Up | PointerAction::PointerUp => {
                if let Some(c) = self.contacts.remove(&sample.pointer_id) {
                    let drift = (sample.x_px - c.start_x).hypot(sample.y_px - c.start_y);
                    self.max_drift_px = self.max_drift_px.max(drift);
                }
                if self.contacts.is_empty() {
                    let tap = self.evaluate_tap(sample.timestamp_us, density);
                    self.reset();
                    return tap;
                }
                None
            }
            PointerAction::Cancel => {
                self.contacts.remove(&sample.pointer_id);
                if self.contacts.is_empty() {
                    self.reset();
                }
                None
            }
            _ => None,
        }
    }

    fn snapshot_two_fingers(&self) -> Option<((f32, f32), f32)> {
        if self.contacts.len() != 2 {
            return None;
        }
        let mut iter = self.contacts.values();
        let a = iter.next()?;
        let b = iter.next()?;
        let mid = ((a.last_x + b.last_x) * 0.5, (a.last_y + b.last_y) * 0.5);
        let dist = (a.last_x - b.last_x).hypot(a.last_y - b.last_y);
        Some((mid, dist))
    }

    fn evaluate_tap(&self, up_time_us: u64, density: f32) -> Option<GestureAction> {
        let start_us = self.cluster_start_us?;
        let duration_us = up_time_us.saturating_sub(start_us);
        let max_drift = TAP_MAX_DRIFT_DP * density.max(1.0);
        if duration_us <= TAP_MAX_DURATION_US && self.max_drift_px <= max_drift {
            match self.max_simultaneous_fingers {
                2 => Some(GestureAction::TwoFingerTap),
                3 => Some(GestureAction::ThreeFingerTap),
                _ => None,
            }
        } else {
            None
        }
    }
}
