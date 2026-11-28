// The light theme and the dark one, which F9 switches between. Each is pure
// black and white, as gui.aseprite in Program/pixel-font-tester draws the
// interface: black on white in the light theme, and white on black in the
// dark one. Everything is in one of the two: a surface, like the window's
// background, the PerfBar's and a card's, or ink, like text and lines.

use crate::drawing::geometry::Color;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeKind {
    #[default]
    Light,
    Dark,
}

impl ThemeKind {
    pub fn name(self) -> &'static str {
        match self {
            ThemeKind::Light => "Light",
            ThemeKind::Dark => "Dark",
        }
    }

    pub fn other(self) -> ThemeKind {
        match self {
            ThemeKind::Light => ThemeKind::Dark,
            ThemeKind::Dark => ThemeKind::Light,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub kind: ThemeKind,
    // Surfaces: the window's background, the PerfBar's and a card's.
    pub background: Color,
    // Ink: text, and lines, like the PerfBar's divider and a card's border.
    pub text: Color,
}

impl Theme {
    pub fn new(kind: ThemeKind) -> Theme {
        match kind {
            ThemeKind::Light => Theme::light(),
            ThemeKind::Dark => Theme::dark(),
        }
    }

    pub fn light() -> Theme {
        Theme {
            kind: ThemeKind::Light,
            background: Color::WHITE,
            text: Color::BLACK,
        }
    }

    pub fn dark() -> Theme {
        Theme {
            kind: ThemeKind::Dark,
            background: Color::BLACK,
            text: Color::WHITE,
        }
    }
}
