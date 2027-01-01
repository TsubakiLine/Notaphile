use serde::{Deserialize, Serialize};

/// Number of `f32` values packed per motion sample across the JNI bridge.
pub const MOTION_SAMPLE_FLOAT_STRIDE: usize = 9;

/// Android `MotionEvent.TOOL_TYPE_*` values.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ToolType {
    Unknown = 0,
    Finger = 1,
    Stylus = 2,
    Mouse = 3,
    StylusEraser = 4,
}

impl ToolType {
    pub fn from_raw(raw: i32) -> Self {
        match raw {
            1 => Self::Finger,
            2 => Self::Stylus,
            3 => Self::Mouse,
            4 => Self::StylusEraser,
            _ => Self::Unknown,
        }
    }

    #[inline]
    pub const fn is_stylus(self) -> bool {
        matches!(self, Self::Stylus | Self::StylusEraser)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Finger => "Finger",
            Self::Stylus => "S Pen",
            Self::Mouse => "Mouse",
            Self::StylusEraser => "S Pen Eraser",
        }
    }
}

/// Android `MotionEvent.ACTION_*` masked action codes.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum PointerAction {
    Down = 0,
    Up = 1,
    Move = 2,
    Cancel = 3,
    PointerDown = 5,
    PointerUp = 6,
    HoverMove = 7,
    HoverEnter = 9,
    HoverExit = 10,
}

impl PointerAction {
    pub fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Down),
            1 => Some(Self::Up),
            2 => Some(Self::Move),
            3 => Some(Self::Cancel),
            5 => Some(Self::PointerDown),
            6 => Some(Self::PointerUp),
            7 => Some(Self::HoverMove),
            9 => Some(Self::HoverEnter),
            10 => Some(Self::HoverExit),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_hover(self) -> bool {
        matches!(self, Self::HoverEnter | Self::HoverMove | Self::HoverExit)
    }

    #[inline]
    pub const fn is_contact_down(self) -> bool {
        matches!(self, Self::Down | Self::PointerDown)
    }

    #[inline]
    pub const fn is_contact_up_or_cancel(self) -> bool {
        matches!(self, Self::Up | Self::PointerUp | Self::Cancel)
    }
}

/// Android `MotionEvent.BUTTON_STYLUS_*` bitmasks.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StylusButtons(pub u32);

impl StylusButtons {
    pub const PRIMARY: u32 = 0x20;
    pub const SECONDARY: u32 = 0x40;

    #[inline]
    pub const fn primary_held(self) -> bool {
        (self.0 & Self::PRIMARY) != 0
    }

    #[inline]
    pub const fn secondary_held(self) -> bool {
        (self.0 & Self::SECONDARY) != 0
    }
}

/// Unpacked motion sample produced by Android `MotionEvent` (including historical points).
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotionSample {
    pub pointer_id: i32,
    pub tool_type: ToolType,
    pub action: PointerAction,
    pub x_px: f32,
    pub y_px: f32,
    pub pressure: f32,
    pub tilt_rad: f32,
    pub orientation_rad: f32,
    pub buttons: StylusButtons,
    pub is_historical: bool,
    pub timestamp_us: u64,
}

/// Unpacks a batch of motion samples packed by `NotaphileActivity.kt`.
///
/// Float layout per sample (`MOTION_SAMPLE_FLOAT_STRIDE = 9`):
/// - `[0]`: `pointer_id`
/// - `[1]`: `tool_type` (`MotionEvent.getToolType`)
/// - `[2]`: `action` (`MotionEvent.actionMasked`)
/// - `[3]`: `x_px`
/// - `[4]`: `y_px`
/// - `[5]`: `pressure` (`0.0..=1.0`)
/// - `[6]`: `tilt_rad` (`AXIS_TILT`)
/// - `[7]`: `orientation_rad` (`AXIS_ORIENTATION`)
/// - `[8]`: `flags_and_buttons` (low 16 bits = `buttonState`, bit 16 `0x1_0000` = `is_historical`)
pub fn unpack_packed_motion_batch(
    floats: &[f32],
    timestamps_us: &[i64],
    count: usize,
) -> Vec<MotionSample> {
    let max_samples = count
        .min(timestamps_us.len())
        .min(floats.len() / MOTION_SAMPLE_FLOAT_STRIDE);

    let mut out = Vec::with_capacity(max_samples);
    for idx in 0..max_samples {
        let base = idx * MOTION_SAMPLE_FLOAT_STRIDE;
        let action_raw = floats[base + 2].round() as i32;
        let Some(action) = PointerAction::from_raw(action_raw) else {
            continue;
        };

        let pointer_id = floats[base].round() as i32;
        let tool_type = ToolType::from_raw(floats[base + 1].round() as i32);
        let x_px = floats[base + 3];
        let y_px = floats[base + 4];
        if !x_px.is_finite() || !y_px.is_finite() {
            continue;
        }

        let pressure = if floats[base + 5].is_finite() {
            floats[base + 5].clamp(0.0, 1.0)
        } else {
            0.5
        };
        let tilt_rad = if floats[base + 6].is_finite() {
            floats[base + 6].clamp(0.0, std::f32::consts::FRAC_PI_2)
        } else {
            0.0
        };
        let orientation_rad = if floats[base + 7].is_finite() {
            floats[base + 7]
        } else {
            0.0
        };

        let flags_bits = floats[base + 8].round().max(0.0) as u32;
        let is_historical = (flags_bits & 0x1_0000) != 0;
        let buttons = StylusButtons(flags_bits & 0xFFFF);
        let timestamp_us = timestamps_us[idx].max(0) as u64;

        out.push(MotionSample {
            pointer_id,
            tool_type,
            action,
            x_px,
            y_px,
            pressure,
            tilt_rad,
            orientation_rad,
            buttons,
            is_historical,
            timestamp_us,
        });
    }
    out
}
