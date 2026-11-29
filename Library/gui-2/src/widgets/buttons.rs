// The window's buttons at the PerfBar's right end, which every program's
// window has, for its cursor mode, vertical sync and closing, as the
// library's gui.aseprite draws them: three squares as tall as the bar, 2
// pixels apart, from the window's top edge, the last against its right edge.
// Each is what its .aseprite file in this crate's sprites folder draws, which
// every program reads as it starts.

use std::path::{Path, PathBuf};

use aseprite::Canvas;

use crate::design::tokens::PADDING;
use crate::drawing::geometry::Rect;
use crate::drawing::painter::Painter;
use crate::drawing::sprite::Sprite;
use crate::drawing::text::Fonts;
use crate::widgets::shell::bar_height;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarButton {
    Cursor,
    VerticalSync,
    Close,
}

impl BarButton {
    // From left to right.
    pub const ALL: [BarButton; 3] = [BarButton::Cursor, BarButton::VerticalSync, BarButton::Close];

    // The name that scripts and tests find it by.
    pub fn name(self) -> &'static str {
        match self {
            BarButton::Cursor => "CursorButton",
            BarButton::VerticalSync => "VSyncButton",
            BarButton::Close => "CloseButton",
        }
    }

    // The .aseprite file that draws it, in this crate's sprites folder.
    pub fn sprite_path(self) -> PathBuf {
        let file = match self {
            BarButton::Cursor => "cursor_button.aseprite",
            BarButton::VerticalSync => "vsync_button.aseprite",
            BarButton::Close => "close_button.aseprite",
        };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("sprites").join(file)
    }

    // Its square, in a window `width` pixels wide.
    pub fn rect(self, fonts: &Fonts, width: f32) -> Rect {
        let size = bar_height(fonts);
        let index = self as usize as f32;
        Rect::new(buttons_left(fonts, width) + index * (size + PADDING), 0.0, size, size)
    }
}

// Where the buttons start, in a window `width` pixels wide.
pub fn buttons_left(fonts: &Fonts, width: f32) -> f32 {
    let count = BarButton::ALL.len() as f32;
    width - count * bar_height(fonts) - (count - 1.0) * PADDING
}

// The button's sprite that the canvas draws, which has to be a square as tall
// as the bar, so that it fits the bar as gui.aseprite draws it.
pub fn button_sprite(canvas: &Canvas, fonts: &Fonts) -> Result<Sprite, String> {
    let sprite = Sprite::from_canvas(canvas)?;
    let size = bar_height(fonts) as i32;
    let (width, height) = (sprite.width(), sprite.height());
    if (width, height) != (size, size) {
        return Err(format!("It's {width} × {height} pixels. It must be {size} × {size}, as tall as the bar."));
    }
    Ok(sprite)
}

// Every button's sprite.
#[derive(Clone, Debug)]
pub struct ButtonSprites([Sprite; BarButton::ALL.len()]);

impl ButtonSprites {
    // The sprites that the files draw, with their visible layers.
    pub fn load(fonts: &Fonts) -> Result<ButtonSprites, String> {
        let load = |button: BarButton| {
            let path = button.sprite_path();
            let canvas = aseprite::load(&path)?;
            button_sprite(&canvas, fonts).map_err(|error| format!("{} has no button that can be drawn: {error}", path.display()))
        };
        let [cursor, vertical_sync, close] = BarButton::ALL.map(load);
        Ok(ButtonSprites([cursor?, vertical_sync?, close?]))
    }

    // Draws every button where it is in a window `width` pixels wide.
    pub(crate) fn draw(&self, painter: &mut Painter, width: f32) {
        for (button, sprite) in BarButton::ALL.into_iter().zip(&self.0) {
            sprite.draw(painter, button.rect(painter.fonts(), width).origin());
        }
    }
}
