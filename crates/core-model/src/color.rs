use serde::{Deserialize, Serialize};

/// Normalized sRGB/linear RGBA color representation (`0.0..=1.0`).
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorRgba {
    pub const BLACK: Self = Self {
        r: 0.08,
        g: 0.09,
        b: 0.11,
        a: 1.0,
    };
    pub const WHITE: Self = Self {
        r: 0.96,
        g: 0.96,
        b: 0.97,
        a: 1.0,
    };
    pub const BLUE: Self = Self {
        r: 0.10,
        g: 0.38,
        b: 0.88,
        a: 1.0,
    };
    pub const RED: Self = Self {
        r: 0.84,
        g: 0.18,
        b: 0.22,
        a: 1.0,
    };
    pub const GREEN: Self = Self {
        r: 0.11,
        g: 0.56,
        b: 0.31,
        a: 1.0,
    };
    pub const YELLOW_HIGHLIGHT: Self = Self {
        r: 1.0,
        g: 0.90,
        b: 0.18,
        a: 0.42,
    };

    /// Creates a color from normalized components clamped to `[0.0, 1.0]`.
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Creates a color from 8-bit `0..=255` RGBA channels.
    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }

    /// Parses `#RRGGBB` or `#RRGGBBAA` (with or without leading `#`).
    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.strip_prefix('#').unwrap_or(hex);
        if !s.is_ascii() {
            return None;
        }
        match s.len() {
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                Some(Self::from_rgba8(r, g, b, 255))
            }
            8 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                let a = u8::from_str_radix(&s[6..8], 16).ok()?;
                Some(Self::from_rgba8(r, g, b, a))
            }
            _ => None,
        }
    }

    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub fn to_rgba8(self) -> [u8; 4] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    pub fn to_hex(self) -> String {
        let [r, g, b, _] = self.to_rgba8();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}
