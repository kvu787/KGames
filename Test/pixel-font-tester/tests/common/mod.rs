// What the tests share: the font that the tester shows, Library/gui-2's, which
// Test/gui-2 tests, and the box that characters without a cell show.

#![allow(dead_code)]

use pixel_font_tester::font::{Font, glyphs_path, mapping_path};

// The box, which characters without a cell show: the outline of a glyph's
// whole cell, a row at a time from the top.
pub fn the_box(font: &Font) -> Vec<u8> {
    let (width, height) = (font.glyph_width, font.glyph_height);
    (0..height).flat_map(|y| (0..width).map(move |x| if x == 0 || y == 0 || x == width - 1 || y == height - 1 { 255 } else { 0 })).collect()
}

// The font that the tester shows.
pub fn real_font() -> Font {
    Font::load(&glyphs_path(), &mapping_path()).unwrap()
}
