use crate::color::ColorRgba;
use serde::{Deserialize, Serialize};

/// Line ruling density in logical points (1/72 inch).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LineSpacing {
    Narrow,
    Medium,
    Wide,
}

impl LineSpacing {
    pub const fn spacing_pt(self) -> f32 {
        match self {
            Self::Narrow => 18.0,
            Self::Medium => 24.0,
            Self::Wide => 32.0,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Narrow => "Narrow",
            Self::Medium => "Medium",
            Self::Wide => "Wide",
        }
    }
}

/// Grid / dot spacing density in logical points.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GridSpacing {
    Small,
    Medium,
    Large,
}

impl GridSpacing {
    pub const fn spacing_pt(self) -> f32 {
        match self {
            Self::Small => 14.0,
            Self::Medium => 20.0,
            Self::Large => 28.0,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }
}

/// Procedural page ruling template.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PaperTemplate {
    Blank,
    Lined { spacing: LineSpacing },
    Grid { spacing: GridSpacing },
    Dotted { spacing: GridSpacing },
    Cornell { spacing: LineSpacing },
}

impl Default for PaperTemplate {
    fn default() -> Self {
        Self::Lined {
            spacing: LineSpacing::Medium,
        }
    }
}

impl PaperTemplate {
    /// Numeric kind matching the GPU WGSL shader `template_kind`.
    pub const fn shader_kind(self) -> u32 {
        match self {
            Self::Blank => 0,
            Self::Lined { .. } => 1,
            Self::Grid { .. } => 2,
            Self::Dotted { .. } => 3,
            Self::Cornell { .. } => 4,
        }
    }

    /// Ruling spacing in logical points.
    pub const fn spacing_pt(self) -> f32 {
        match self {
            Self::Blank => 24.0,
            Self::Lined { spacing } | Self::Cornell { spacing } => spacing.spacing_pt(),
            Self::Grid { spacing } | Self::Dotted { spacing } => spacing.spacing_pt(),
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Blank => "Blank",
            Self::Lined { .. } => "Lined",
            Self::Grid { .. } => "Grid",
            Self::Dotted { .. } => "Dotted",
            Self::Cornell { .. } => "Cornell",
        }
    }
}

/// Paper surface background palette.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PaperBackground {
    #[default]
    White,
    Cream,
    Sepia,
    Dark,
}

impl PaperBackground {
    pub const ALL: [Self; 4] = [Self::White, Self::Cream, Self::Sepia, Self::Dark];

    pub const fn label(self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Cream => "Cream",
            Self::Sepia => "Sepia",
            Self::Dark => "Dark",
        }
    }

    pub fn fill_color(self) -> ColorRgba {
        match self {
            Self::White => ColorRgba::from_rgba8(252, 252, 253, 255),
            Self::Cream => ColorRgba::from_rgba8(250, 245, 232, 255),
            Self::Sepia => ColorRgba::from_rgba8(240, 228, 204, 255),
            Self::Dark => ColorRgba::from_rgba8(14, 15, 18, 255),
        }
    }

    pub fn rule_color(self) -> ColorRgba {
        match self {
            Self::White => ColorRgba::from_rgba8(212, 222, 236, 255),
            Self::Cream => ColorRgba::from_rgba8(218, 208, 190, 255),
            Self::Sepia => ColorRgba::from_rgba8(198, 182, 156, 255),
            Self::Dark => ColorRgba::from_rgba8(38, 42, 50, 255),
        }
    }

    pub fn margin_color(self) -> ColorRgba {
        match self {
            Self::White => ColorRgba::from_rgba8(236, 158, 166, 255),
            Self::Cream => ColorRgba::from_rgba8(226, 148, 152, 255),
            Self::Sepia => ColorRgba::from_rgba8(205, 128, 128, 255),
            Self::Dark => ColorRgba::from_rgba8(118, 58, 68, 255),
        }
    }

    pub fn border_color(self) -> ColorRgba {
        match self {
            Self::White => ColorRgba::from_rgba8(210, 214, 222, 255),
            Self::Cream => ColorRgba::from_rgba8(214, 205, 188, 255),
            Self::Sepia => ColorRgba::from_rgba8(192, 176, 150, 255),
            Self::Dark => ColorRgba::from_rgba8(44, 48, 58, 255),
        }
    }

    pub fn default_ink_color(self) -> ColorRgba {
        match self {
            Self::Dark => ColorRgba::WHITE,
            _ => ColorRgba::BLACK,
        }
    }
}

/// Physical page dimensions in logical points (1 pt = 1/72 inch).
#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum PageSize {
    #[default]
    A4,
    Letter,
    Custom {
        width_pt: f32,
        height_pt: f32,
    },
}

impl PageSize {
    /// Returns `(width_pt, height_pt)`.
    pub const fn dimensions(self) -> (f32, f32) {
        match self {
            Self::A4 => (595.28, 841.89),
            Self::Letter => (612.0, 792.0),
            Self::Custom {
                width_pt,
                height_pt,
            } => (width_pt, height_pt),
        }
    }
}
