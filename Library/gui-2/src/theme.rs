// The light and the dark theme, which F9 switches between. Each is pure black
// and white, as gui.aseprite in Program/pixel-font-tester draws the
// interface: black on white in the light theme, and white on black in the
// dark one.

use crate::pixels::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

// A theme's colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    // The window's, and the PerfBar's.
    pub background: Color,
    // Text's, and lines', like the PerfBar's divider.
    pub text: Color,
}

pub const WHITE: Color = [0xFF, 0xFF, 0xFF];
pub const BLACK: Color = [0x00, 0x00, 0x00];

impl Theme {
    pub fn toggled(self) -> Theme {
        match self {
            Theme::Light => Theme::Dark,
            Theme::Dark => Theme::Light,
        }
    }

    pub fn colors(self) -> Colors {
        match self {
            Theme::Light => Colors { background: WHITE, text: BLACK },
            Theme::Dark => Colors { background: BLACK, text: WHITE },
        }
    }

    // Light or Dark, whatever its case, as --theme takes it.
    pub fn parse(name: &str) -> Option<Theme> {
        match name.to_ascii_lowercase().as_str() {
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        }
    }
}
