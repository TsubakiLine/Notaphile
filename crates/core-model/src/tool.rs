use crate::color::ColorRgba;
use crate::stroke::{BrushKind, PenMode, StrokePattern, StrokeStyle, StrokeTool};
use serde::{Deserialize, Serialize};

/// Eraser behavior mode.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EraserMode {
    Whole,
    #[default]
    Partial,
}

/// Lasso selection shape mode.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LassoMode {
    #[default]
    Freeform,
    Rectangular,
}

/// Presentation laser pointer visual style.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LaserMode {
    #[default]
    Trail,
    Dot,
}

/// Presentation laser pointer color.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LaserColor {
    #[default]
    Red,
    Blue,
}

/// Multi-page canvas scrolling layout.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScrollMode {
    #[default]
    VerticalContinuous,
    HorizontalSinglePage,
}

/// Active primary drawing/editing tool in the toolbox.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActiveTool {
    #[default]
    Pen,
    Pencil,
    Highlighter,
    Eraser,
    Lasso,
    Text,
    Laser,
}

impl ActiveTool {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pen => "Pen",
            Self::Pencil => "Pencil",
            Self::Highlighter => "Highlighter",
            Self::Eraser => "Eraser",
            Self::Lasso => "Lasso",
            Self::Text => "Text",
            Self::Laser => "Laser",
        }
    }
}

/// Screen edge where the Favorites Tray is docked.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrayDock {
    Top,
    Bottom,
    #[default]
    Left,
    Right,
}

impl TrayDock {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

/// A pinned quick-access brush preset stored in the Favorites Tray.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FavoritePreset {
    pub id: u64,
    pub name: String,
    pub style: StrokeStyle,
}

/// Dockable Favorites Tray containing quick-access pen, pencil, and highlighter presets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FavoritesTray {
    pub presets: Vec<FavoritePreset>,
    pub dock: TrayDock,
    next_id: u64,
}

impl Default for FavoritesTray {
    fn default() -> Self {
        Self::default_presets()
    }
}

impl FavoritesTray {
    pub fn default_presets() -> Self {
        let presets = vec![
            FavoritePreset {
                id: 1,
                name: "Black Pen".to_string(),
                style: StrokeStyle {
                    tool: StrokeTool::Pen,
                    brush: BrushKind::GelPen,
                    note_brush: true,
                    pen_mode: PenMode::PressureSensitive,
                    pattern: StrokePattern::Solid,
                    color: ColorRgba::BLACK,
                    width_pt: 2.5,
                    opacity: 1.0,
                },
            },
            FavoritePreset {
                id: 2,
                name: "Blue Ball".to_string(),
                style: StrokeStyle {
                    tool: StrokeTool::Pen,
                    brush: BrushKind::TechnicalPen,
                    note_brush: true,
                    pen_mode: PenMode::Fixed,
                    pattern: StrokePattern::Solid,
                    color: ColorRgba::BLUE,
                    width_pt: 2.0,
                    opacity: 1.0,
                },
            },
            FavoritePreset {
                id: 3,
                name: "Red Fine".to_string(),
                style: StrokeStyle {
                    tool: StrokeTool::Pen,
                    brush: BrushKind::GPen,
                    note_brush: false,
                    pen_mode: PenMode::PressureSensitive,
                    pattern: StrokePattern::Solid,
                    color: ColorRgba::RED,
                    width_pt: 1.6,
                    opacity: 1.0,
                },
            },
            FavoritePreset {
                id: 4,
                name: "Graphite".to_string(),
                style: StrokeStyle {
                    tool: StrokeTool::Pencil,
                    brush: BrushKind::GraphitePencil,
                    note_brush: false,
                    pen_mode: PenMode::PressureSensitive,
                    pattern: StrokePattern::Solid,
                    color: ColorRgba::from_rgba8(48, 52, 60, 255),
                    width_pt: 4.0,
                    opacity: 0.85,
                },
            },
            FavoritePreset {
                id: 5,
                name: "Yellow HL".to_string(),
                style: StrokeStyle {
                    tool: StrokeTool::Highlighter,
                    brush: BrushKind::TechnicalPen,
                    note_brush: false,
                    pen_mode: PenMode::Fixed,
                    pattern: StrokePattern::Solid,
                    color: ColorRgba::YELLOW_HIGHLIGHT,
                    width_pt: 16.0,
                    opacity: 0.42,
                },
            },
        ];
        Self {
            presets,
            dock: TrayDock::Left,
            next_id: 6,
        }
    }

    /// Pins a custom tool style into the favorites tray and returns its new preset ID.
    pub fn pin_preset(&mut self, style: StrokeStyle) -> u64 {
        const MAX_FAVORITE_PRESETS: usize = 16;
        if self.presets.len() >= MAX_FAVORITE_PRESETS {
            self.presets.remove(0);
        }
        let id = self.next_id;
        self.next_id += 1;
        let kind = match style.tool {
            StrokeTool::Pen => "Pen",
            StrokeTool::Pencil => "Pencil",
            StrokeTool::Highlighter => "HL",
        };
        let name = format!("{kind} {:.1}pt", style.width_pt);
        self.presets.push(FavoritePreset { id, name, style });
        id
    }

    pub fn remove_preset(&mut self, id: u64) -> bool {
        let before = self.presets.len();
        self.presets.retain(|p| p.id != id);
        self.presets.len() != before
    }
}
