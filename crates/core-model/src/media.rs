use crate::color::ColorRgba;
use crate::id::{GroupId, ImageId, RecordingId, StickyNoteId, TextBoxId};
use crate::stroke::{AudioTimestamp, Rect, Stroke};
use serde::{Deserialize, Serialize};

/// Font family for rich text boxes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FontFamily {
    #[default]
    Sans,
    Serif,
    Mono,
}

impl FontFamily {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sans => "Sans",
            Self::Serif => "Serif",
            Self::Mono => "Mono",
        }
    }
}

/// Horizontal text alignment inside a text box.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl TextAlign {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Center => "C",
            Self::Right => "R",
        }
    }
}

/// List formatting mode for lines in a text box.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ListStyle {
    #[default]
    None,
    Bulleted,
    Numbered,
    Checklist,
}

impl ListStyle {
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "Plain",
            Self::Bulleted => "• List",
            Self::Numbered => "1. List",
            Self::Checklist => "☑ Check",
        }
    }
}

/// Draggable, resizable rich text box positioned in page-local coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextBoxItem {
    pub id: TextBoxId,
    pub rect: Rect,
    pub text: String,
    pub font_family: FontFamily,
    pub font_size_pt: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: ColorRgba,
    #[serde(default)]
    pub highlight: Option<ColorRgba>,
    pub align: TextAlign,
    pub list_style: ListStyle,
    pub checklist_states: Vec<bool>,
    #[serde(default)]
    pub group_id: Option<GroupId>,
    #[serde(default)]
    pub audio_time: Option<AudioTimestamp>,
}

impl TextBoxItem {
    pub fn new(id: TextBoxId, x: f32, y: f32, color: ColorRgba) -> Self {
        Self {
            id,
            rect: Rect::from_xywh(x, y, 220.0, 96.0),
            text: "New note text".to_string(),
            font_family: FontFamily::Sans,
            font_size_pt: 15.0,
            bold: false,
            italic: false,
            underline: false,
            color,
            highlight: None,
            align: TextAlign::Left,
            list_style: ListStyle::None,
            checklist_states: vec![false],
            group_id: None,
            audio_time: None,
        }
    }

    /// Ensures `checklist_states` has at least one entry per line in `text`.
    pub fn sync_checklist_len(&mut self) {
        let lines = self.text.split('\n').count().max(1);
        if self.checklist_states.len() < lines {
            self.checklist_states.resize(lines, false);
        } else if self.checklist_states.len() > lines {
            self.checklist_states.truncate(lines);
        }
    }

    /// Toggles the checked state of `line_idx`.
    pub fn toggle_checklist_line(&mut self, line_idx: usize) {
        self.sync_checklist_len();
        if let Some(flag) = self.checklist_states.get_mut(line_idx) {
            *flag = !*flag;
        }
    }
}

/// Embedded raster image positioned on a page with rotation, crop, and caption.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageItem {
    pub id: ImageId,
    pub rect: Rect,
    pub rotation_rad: f32,
    /// Normalized crop box within `[0.0, 1.0]`.
    pub crop: Rect,
    pub caption: String,
    pub width_px: u32,
    pub height_px: u32,
    pub rgba_pixels: Vec<u8>,
    #[serde(default)]
    pub group_id: Option<GroupId>,
    /// Delay in ms for frame 0 (`rgba_pixels`) when `anim_frames` is non-empty.
    #[serde(default)]
    pub first_frame_delay_ms: u32,
    /// Extra animation frames `(delay_ms, rgba_pixels)` for animated GIFs (empty for static images).
    #[serde(default)]
    pub anim_frames: Vec<(u32, Vec<u8>)>,
}

impl ImageItem {
    pub fn from_rgba(
        id: ImageId,
        x: f32,
        y: f32,
        width_pt: f32,
        width_px: u32,
        height_px: u32,
        rgba_pixels: Vec<u8>,
    ) -> Self {
        let aspect = if width_px > 0 && height_px > 0 {
            height_px as f32 / width_px as f32
        } else {
            0.75
        };
        let mut draw_w = width_pt.max(1.0);
        let mut draw_h = draw_w * aspect;
        if draw_h > 480.0 {
            let scale = 480.0 / draw_h;
            draw_h = 480.0;
            draw_w *= scale;
        } else if draw_h < 32.0 {
            let scale = 32.0 / draw_h.max(1e-3);
            draw_h = 32.0;
            draw_w *= scale;
        }
        Self {
            id,
            rect: Rect::from_xywh(x, y, draw_w, draw_h),
            rotation_rad: 0.0,
            crop: Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
            caption: String::new(),
            width_px: width_px.max(1),
            height_px: height_px.max(1),
            rgba_pixels,
            group_id: None,
            first_frame_delay_ms: 0,
            anim_frames: Vec::new(),
        }
    }

    /// Generates a crisp 64x64 procedural sample image for testing or quick demo insertion.
    pub fn new_placeholder_sample(id: ImageId, x: f32, y: f32) -> Self {
        let w = 64u32;
        let h = 64u32;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for py in 0..h {
            for px in 0..w {
                let border = px < 2 || py < 2 || px >= w - 2 || py >= h - 2;
                if border {
                    rgba.extend_from_slice(&[40, 110, 220, 255]);
                } else {
                    let r = ((px * 255) / w) as u8;
                    let g = ((py * 255) / h) as u8;
                    let b = 210u8.saturating_sub(((px + py) / 2) as u8);
                    rgba.extend_from_slice(&[r, g, b, 255]);
                }
            }
        }
        Self::from_rgba(id, x, y, 160.0, w, h, rgba)
    }
}

/// Sticky note color themes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StickyColor {
    #[default]
    Yellow,
    Pink,
    Blue,
    Green,
}

impl StickyColor {
    pub const ALL: [Self; 4] = [Self::Yellow, Self::Pink, Self::Blue, Self::Green];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Yellow => "Yellow",
            Self::Pink => "Pink",
            Self::Blue => "Blue",
            Self::Green => "Green",
        }
    }

    pub fn fill_color(self) -> ColorRgba {
        match self {
            Self::Yellow => ColorRgba::from_rgba8(255, 244, 168, 255),
            Self::Pink => ColorRgba::from_rgba8(255, 212, 229, 255),
            Self::Blue => ColorRgba::from_rgba8(206, 234, 255, 255),
            Self::Green => ColorRgba::from_rgba8(212, 248, 216, 255),
        }
    }
}

/// Sticky note background ruling style.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StickyRuling {
    Blank,
    #[default]
    Lined,
    Grid,
}

impl StickyRuling {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Blank => "Blank",
            Self::Lined => "Lined",
            Self::Grid => "Grid",
        }
    }
}

/// Floating sticky note on a page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StickyNoteItem {
    pub id: StickyNoteId,
    pub rect: Rect,
    pub color: StickyColor,
    pub ruling: StickyRuling,
    pub text: String,
    #[serde(default)]
    pub group_id: Option<GroupId>,
}

impl StickyNoteItem {
    pub fn new(id: StickyNoteId, x: f32, y: f32, color: StickyColor) -> Self {
        Self {
            id,
            rect: Rect::from_xywh(x, y, 175.0, 155.0),
            color,
            ruling: StickyRuling::Lined,
            text: "Sticky note...".to_string(),
            group_id: None,
        }
    }
}

/// Mixed-element clipboard payload for Cut / Copy / Paste / Duplicate / Cross-note transfer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipboardPayload {
    pub strokes: Vec<Stroke>,
    pub text_boxes: Vec<TextBoxItem>,
    pub images: Vec<ImageItem>,
    pub sticky_notes: Vec<StickyNoteItem>,
    pub origin: (f32, f32),
}

impl ClipboardPayload {
    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
            && self.text_boxes.is_empty()
            && self.images.is_empty()
            && self.sticky_notes.is_empty()
    }
}

/// A single timestamped speech-to-text transcript segment attached to an audio recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// Metadata and cached waveform summary for an audio recording attached to a note.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioRecordingMeta {
    pub id: RecordingId,
    pub name: String,
    pub sample_rate_hz: u32,
    pub duration_ms: u64,
    pub file_name: String,
    pub waveform_peaks: Vec<f32>,
    #[serde(default)]
    pub transcript: Vec<TranscriptSegment>,
}
