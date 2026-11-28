// A card: lines of text in a box with a border, as gui.aseprite in
// Program/pixel-font-tester draws it: its background, a border a pixel thick
// in the text's color, and its lines 2 pixels inside that, 1 pixel apart.
// It's as big as its text, so its text is never cut.

use crate::font::Font;
use crate::layout::{LINE, PADDING, TEXT, line_height, text_height, text_width};
use crate::pixels::{Pixels, Rect};
use crate::theme::Theme;

pub struct Card<'a> {
    pub lines: &'a [String],
}

impl Card<'_> {
    // Its width and height, border and all.
    pub fn size(&self, font: &Font) -> (i32, i32) {
        let widest = self.lines.iter().map(|line| line.chars().count()).max().unwrap_or(0);
        let around = 2 * (LINE + PADDING);
        (text_width(font, widest) + around, text_height(font, self.lines.len()) + around)
    }

    // Where it goes in the bottom left corner of a window of the height, 2
    // pixels from its left and bottom edges.
    pub fn bottom_left(&self, font: &Font, window_height: i32) -> Rect {
        let (width, height) = self.size(font);
        let bottom = window_height - PADDING;
        Rect::new(PADDING, bottom - height, PADDING + width, bottom)
    }

    // Draws it in the area, which its size says.
    pub fn draw(&self, pixels: &mut Pixels, font: &Font, theme: Theme, area: Rect) {
        let colors = theme.colors();
        pixels.fill(area, colors.background);
        pixels.outline(area, LINE, colors.text);
        let inside = area.inset(LINE + PADDING);
        for (index, line) in self.lines.iter().enumerate() {
            let y = inside.top + index as i32 * line_height(font);
            pixels.text(font, (inside.left, y), line, TEXT, colors.text, inside);
        }
    }
}
