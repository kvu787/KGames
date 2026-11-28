// The interface's text: one line of the pixel font (font.rs), at its own
// size, with a pixel between characters, as the library's
// gui.aseprite draws it. There's one style: every character is
// as wide as every other, and every line as tall, so measuring is counting.

use crate::design::tokens::{CHARACTER_SPACING, LINE_SPACING};
use crate::drawing::geometry::Size;
use crate::font::{Font, glyphs_path, mapping_path};

pub struct Fonts {
    font: Font,
}

impl Fonts {
    // The pixel font, from Font/glyphs.aseprite and Font/glyphs.txt.
    pub fn new() -> Result<Fonts, String> {
        Ok(Fonts::with(Font::load(&glyphs_path(), &mapping_path())?))
    }

    pub fn with(font: Font) -> Fonts {
        Fonts { font }
    }

    pub fn font(&self) -> &Font {
        &self.font
    }

    // How far a character moves the next one right.
    pub fn advance(&self) -> f32 {
        (self.font.glyph_width + CHARACTER_SPACING) as f32
    }

    // How tall a line of text is.
    pub fn glyph_height(&self) -> f32 {
        self.font.glyph_height as f32
    }

    // How far a line of text moves the next one down.
    pub fn line_height(&self) -> f32 {
        self.glyph_height() + LINE_SPACING
    }

    // How big a line of text is, from its first glyph's left edge to its
    // last one's right edge.
    pub fn measure(&self, text: &str) -> Size {
        Size::new(self.width(text.chars().count()), self.glyph_height())
    }

    // How wide so many characters are.
    pub fn width(&self, characters: usize) -> f32 {
        if characters == 0 { 0.0 } else { characters as f32 * self.advance() - CHARACTER_SPACING as f32 }
    }

    // How big lines of text are, one under another.
    pub fn measure_lines<'a>(&self, lines: impl IntoIterator<Item = &'a str>) -> Size {
        self.measure_lines_spaced(lines, LINE_SPACING)
    }

    // How big lines of text are, one under another with so many pixels
    // between them.
    pub fn measure_lines_spaced<'a>(&self, lines: impl IntoIterator<Item = &'a str>, spacing: f32) -> Size {
        let (mut width, mut count) = (0.0f32, 0);
        for line in lines {
            width = width.max(self.measure(line).width);
            count += 1;
        }
        let height = if count == 0 { 0.0 } else { count as f32 * (self.glyph_height() + spacing) - spacing };
        Size::new(width, height)
    }
}
