// What the tests share: a sheet of glyphs made up to test how the font finds
// them, the font that Library/gui-2's Font/glyphs.aseprite draws and
// Font/glyphs.txt maps, and a button, which gui-2 doesn't have yet, for the
// tests of what presses do.

#![allow(dead_code)]

use aseprite::Canvas;
use gui_2::font::{Font, glyphs_path, mapping_path};
use gui_2::{Dispatch, Draw, Interaction, Sense, Widget};

// A widget that takes left presses, and sends its message as one goes down
// on it, as Library/gui-1's Button does: a target for the tests of what
// presses do, which draws its outline and its label.
pub struct Button<M> {
    label: String,
    on_press: Option<M>,
}

impl<M> Button<M> {
    pub fn new(label: &str) -> Self {
        Button {
            label: label.to_string(),
            on_press: None,
        }
    }

    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }
}

impl<M: Clone + 'static> Widget<M> for Button<M> {
    fn kind(&self) -> &'static str {
        "Button"
    }

    fn label(&self) -> Option<String> {
        Some(self.label.clone())
    }

    fn sense(&self) -> Option<Sense> {
        Some(Sense::CLICK)
    }

    fn interact(&self, interaction: &Interaction, ctx: &mut Dispatch<M>) {
        if interaction.whole().pressed
            && let Some(message) = &self.on_press
        {
            ctx.send(message.clone());
        }
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let mut painter = ctx.painter();
        let theme = painter.theme();
        painter.outline(rect, 1.0, theme.text);
        painter.text(rect.origin(), &self.label, theme.text);
    }
}

// The made-up sheet's mapping: rows of cells of different lengths, like
// glyphs.txt's, with space's blank cell in the last.
pub const MAPPING: &str = "0123\nABCDEFGH\n i.!\n";

// Its cells: 3 × 5 pixels, 2 apart, from x = 1, but those from the
// capitals' E on a pixel further right. Rows 2 apart, from y = 1, but the
// last a pixel further down.
pub const CELL_WIDTH: u32 = 3;
pub const CELL_HEIGHT: u32 = 5;
pub const ROW_TOPS: [u32; 3] = [1, 8, 16];

pub fn cell_left(row: u32, column: u32) -> u32 {
    1 + column * 5 + u32::from(row == 1 && column >= 4)
}

// The rows of the mapping, and their characters.
pub fn mapped() -> Vec<(u32, u32, u8)> {
    let mut mapped = Vec::new();
    for (row, line) in MAPPING.lines().enumerate() {
        for (column, character) in line.bytes().enumerate() {
            mapped.push((row as u32, column as u32, character));
        }
    }
    mapped
}

// Each glyph's pixels have an alpha of their own, so that a test can tell
// which glyph a character got: 1 + row × 10 + column.
pub fn alpha(row: u32, column: u32) -> u8 {
    (1 + row * 10 + column) as u8
}

const RED: [u8; 4] = [172, 50, 50, 255];

fn set(canvas: &mut Canvas, x: u32, y: u32, pixel: [u8; 4]) {
    let index = (y * canvas.width + x) as usize;
    canvas.pixels[index] = pixel;
}

// The made-up sheet's grid layer: each cell's outline, over its glyph's
// outermost pixels, like glyphs.aseprite's, with a line across it, like its
// baseline.
pub fn grid() -> Canvas {
    let mut canvas = Canvas::new(45, 25);
    for (row, column, _) in mapped() {
        let (left, top) = (cell_left(row, column), ROW_TOPS[row as usize]);
        for x in 0..CELL_WIDTH {
            for y in 0..CELL_HEIGHT {
                if x == 0 || x == CELL_WIDTH - 1 || y == 0 || y == 3 || y == CELL_HEIGHT - 1 {
                    set(&mut canvas, left + x, top + y, RED);
                }
            }
        }
    }
    canvas
}

// The made-up sheet's glyphs layer: every glyph fills its cell, but space,
// which is blank, and i, which is one pixel wide, in its cell's middle.
pub fn glyphs() -> Canvas {
    let mut canvas = Canvas::new(45, 25);
    for (row, column, character) in mapped() {
        let (left, top) = (cell_left(row, column), ROW_TOPS[row as usize]);
        for x in 0..CELL_WIDTH {
            for y in 0..CELL_HEIGHT {
                let ink = match character {
                    b' ' => false,
                    b'i' => x == 1,
                    _ => true,
                };
                if ink {
                    set(&mut canvas, left + x, top + y, [0, 0, 0, alpha(row, column)]);
                }
            }
        }
    }
    canvas
}

// The box, which characters without a cell show: the outline of a glyph's
// whole cell, a row at a time from the top.
pub fn the_box(font: &Font) -> Vec<u8> {
    let (width, height) = (font.glyph_width, font.glyph_height);
    (0..height).flat_map(|y| (0..width).map(move |x| if x == 0 || y == 0 || x == width - 1 || y == height - 1 { 255 } else { 0 })).collect()
}

pub fn sheet_font() -> Font {
    Font::from_sheet(&grid(), &glyphs(), MAPPING).unwrap()
}

// The font that every program draws its text in.
pub fn real_font() -> Font {
    Font::load(&glyphs_path(), &mapping_path()).unwrap()
}
