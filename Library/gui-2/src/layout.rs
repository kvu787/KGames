// How the interface is laid out, in the screen's pixels, as gui.aseprite in
// Program/pixel-font-tester draws it:
//
// - Text is the pixel font at its own size, with 1 pixel between
//   characters, and 1 pixel between lines.
// - Everything else is 2 pixels apart: text from the edges of what it's in,
//   like the PerfBar's and a card's, and widgets from each other and from the
//   window's edges.
// - Lines, like the PerfBar's divider and a card's border, are 1 pixel thick.
//
// So every size comes from the font's glyphs and these, and the layout
// follows the font if its glyphs change size.

use crate::font::Font;
use crate::pixels::TextStyle;

// Between characters, in the font's pixels, and between lines of text.
pub const CHARACTER_SPACING: u32 = 1;
pub const LINE_SPACING: i32 = 1;
// Everywhere else.
pub const PADDING: i32 = 2;
// Dividers' and borders' thickness.
pub const LINE: i32 = 1;

// The client area of the one supported setup: borderless fullscreen on a
// 2560 × 1440 display.
pub const WINDOW_WIDTH: i32 = 2560;
pub const WINDOW_HEIGHT: i32 = 1440;

// The interface's text: the font's own size.
pub const TEXT: TextStyle = TextStyle {
    scale: 1,
    spacing: CHARACTER_SPACING,
};

// How far a line of text moves the next one down.
pub fn line_height(font: &Font) -> i32 {
    TEXT.height(font) + LINE_SPACING
}

// How wide a line of so many characters is, from its first glyph's left
// edge to its last one's right edge.
pub fn text_width(font: &Font, characters: usize) -> i32 {
    if characters == 0 { 0 } else { characters as i32 * TEXT.advance(font) - (TEXT.spacing * TEXT.scale) as i32 }
}

// How tall so many lines of text are, from the first's top to the last's
// bottom.
pub fn text_height(font: &Font, lines: usize) -> i32 {
    if lines == 0 { 0 } else { lines as i32 * line_height(font) - LINE_SPACING }
}
