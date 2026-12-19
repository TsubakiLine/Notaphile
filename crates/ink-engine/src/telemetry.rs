use crate::gesture::GestureAction;
use crate::input::{MotionSample, ToolType};
use std::collections::VecDeque;

const WINDOW_US: u64 = 1_000_000;

/// Live S Pen & touch input telemetry for HUD diagnostics and profiling.
#[derive(Clone, Debug)]
pub struct InputTelemetry {
    pub samples_per_sec: usize,
    pub historical_samples_per_sec: usize,
    pub last_pressure: f32,
    pub last_tilt_deg: f32,
    pub last_orientation_deg: f32,
    pub last_tool: ToolType,
    pub hover_active: bool,
    pub side_button_held: bool,
    pub rejected_palm_count: u64,
    pub last_gesture_label: &'static str,
    recent_samples: VecDeque<(u64, bool)>,
}

impl Default for InputTelemetry {
    fn default() -> Self {
        Self {
            samples_per_sec: 0,
            historical_samples_per_sec: 0,
            last_pressure: 0.0,
            last_tilt_deg: 0.0,
            last_orientation_deg: 0.0,
            last_tool: ToolType::Unknown,
            hover_active: false,
            side_button_held: false,
            rejected_palm_count: 0,
            last_gesture_label: "None",
            recent_samples: VecDeque::with_capacity(512),
        }
    }
}

impl InputTelemetry {
    pub fn record_sample(&mut self, sample: &MotionSample) {
        self.last_tool = sample.tool_type;
        if sample.tool_type.is_stylus() {
            self.last_pressure = sample.pressure;
            self.last_tilt_deg = sample.tilt_rad.to_degrees();
            self.last_orientation_deg = sample.orientation_rad.to_degrees();
        }
        self.recent_samples
            .push_back((sample.timestamp_us, sample.is_historical));
        while let Some(&(ts, _)) = self.recent_samples.front() {
            if sample.timestamp_us.saturating_sub(ts) > WINDOW_US {
                self.recent_samples.pop_front();
            } else {
                break;
            }
        }
        self.samples_per_sec = self.recent_samples.len();
        self.historical_samples_per_sec = self.recent_samples.iter().filter(|&&(_, h)| h).count();
    }

    pub fn record_gesture(&mut self, action: GestureAction) {
        self.last_gesture_label = match action {
            GestureAction::Pan { .. } => "Pan",
            GestureAction::PinchZoom { .. } => "Pinch Zoom",
            GestureAction::TwoFingerTap => "2-Finger Tap (Undo)",
            GestureAction::ThreeFingerTap => "3-Finger Tap (Redo)",
        };
    }
}
