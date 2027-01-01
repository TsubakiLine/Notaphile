use crate::input::{MotionSample, PointerAction, ToolType};
use serde::{Deserialize, Serialize};

/// Configuration for hardware S Pen palm rejection.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PalmRejectionConfig {
    /// When true, fingers only pan/zoom/gesture and never draw ink.
    pub stylus_only_drawing: bool,
    /// Microseconds after stylus lift/hover-exit during which finger touches are still rejected as palm.
    pub grace_period_us: u64,
}

impl Default for PalmRejectionConfig {
    fn default() -> Self {
        Self {
            stylus_only_drawing: true,
            grace_period_us: 60_000,
        }
    }
}

/// Live S Pen hover cursor state.
#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HoverState {
    pub active: bool,
    pub x_px: f32,
    pub y_px: f32,
    pub tilt_rad: f32,
    pub orientation_rad: f32,
    pub side_button_held: bool,
}

/// Classification outcome for an incoming `MotionSample`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum RoutingDecision {
    Ink(MotionSample),
    Gesture(MotionSample),
    HoverUpdated,
    RejectedPalm,
}

/// Tracks active S Pen proximity/contact to reject accidental palm touches.
#[derive(Clone, Debug, Default)]
pub struct PalmRejectionState {
    pub config: PalmRejectionConfig,
    pub stylus_in_contact: bool,
    pub active_stylus_pointer_id: Option<i32>,
    pub hover: HoverState,
    pub last_stylus_us: Option<u64>,
    pub rejected_palm_events: u64,
    active_finger_ids: Vec<i32>,
}

impl PalmRejectionState {
    pub fn new(config: PalmRejectionConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn reset(&mut self) {
        self.stylus_in_contact = false;
        self.active_stylus_pointer_id = None;
        self.hover.active = false;
        self.hover.side_button_held = false;
        self.active_finger_ids.clear();
    }

    pub fn classify(&mut self, sample: MotionSample) -> RoutingDecision {
        if sample.action.is_hover() {
            if sample.tool_type.is_stylus() {
                self.last_stylus_us = Some(sample.timestamp_us);
                match sample.action {
                    PointerAction::HoverEnter | PointerAction::HoverMove => {
                        self.hover = HoverState {
                            active: !self.stylus_in_contact,
                            x_px: sample.x_px,
                            y_px: sample.y_px,
                            tilt_rad: sample.tilt_rad,
                            orientation_rad: sample.orientation_rad,
                            side_button_held: sample.buttons.primary_held(),
                        };
                    }
                    PointerAction::HoverExit => {
                        self.hover.active = false;
                        self.hover.side_button_held = sample.buttons.primary_held();
                    }
                    _ => {}
                }
            }
            return RoutingDecision::HoverUpdated;
        }

        if sample.tool_type.is_stylus() {
            self.last_stylus_us = Some(sample.timestamp_us);
            self.hover.side_button_held = sample.buttons.primary_held();
            self.hover.x_px = sample.x_px;
            self.hover.y_px = sample.y_px;
            self.hover.tilt_rad = sample.tilt_rad;
            self.hover.orientation_rad = sample.orientation_rad;

            match sample.action {
                PointerAction::Down | PointerAction::PointerDown => {
                    self.stylus_in_contact = true;
                    self.active_stylus_pointer_id = Some(sample.pointer_id);
                    self.hover.active = false;
                    self.active_finger_ids.clear();
                }
                PointerAction::Move => {
                    self.stylus_in_contact = true;
                    self.hover.active = false;
                }
                PointerAction::Up | PointerAction::PointerUp | PointerAction::Cancel
                    if self.active_stylus_pointer_id == Some(sample.pointer_id)
                        || self.active_stylus_pointer_id.is_none() =>
                {
                    self.stylus_in_contact = false;
                    self.active_stylus_pointer_id = None;
                }
                _ => {}
            }
            return RoutingDecision::Ink(sample);
        }

        if sample.tool_type == ToolType::Mouse {
            return RoutingDecision::Ink(sample);
        }

        // Finger / Unknown touch classification.
        let within_grace = self
            .last_stylus_us
            .map(|ts| sample.timestamp_us.saturating_sub(ts) <= self.config.grace_period_us)
            .unwrap_or(false);

        if self.stylus_in_contact || self.hover.active || within_grace {
            self.rejected_palm_events += 1;
            self.active_finger_ids.clear();
            return RoutingDecision::RejectedPalm;
        }

        match sample.action {
            PointerAction::Down | PointerAction::PointerDown => {
                if !self.active_finger_ids.contains(&sample.pointer_id) {
                    self.active_finger_ids.push(sample.pointer_id);
                }
            }
            PointerAction::Up | PointerAction::PointerUp | PointerAction::Cancel => {
                self.active_finger_ids
                    .retain(|&id| id != sample.pointer_id);
            }
            _ => {}
        }

        if self.config.stylus_only_drawing || self.active_finger_ids.len() >= 2 {
            RoutingDecision::Gesture(sample)
        } else {
            RoutingDecision::Ink(sample)
        }
    }
}
