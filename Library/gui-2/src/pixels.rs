// What the interface draws: rectangles of whole pixels, each filled with a
// color, or with a glyph of the pixel font, whose own pixels are each
// `scale` × `scale` of the screen's, on the screen's pixel grid. Nothing is
// antialiased, filtered or blended across pixels' edges, so everything is
// exactly where its pixels say, like Aseprite's GUI.
//
// A frame's pixels are quads, in order, each over the ones before it, which
// the renderer draws in one draw call, over what the program drew.

use crate::font::Font;

// Pixels from left and top, in, to right and bottom, out.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    pub fn intersection(self, other: Rect) -> Rect {
        Rect::new(self.left.max(other.left), self.top.max(other.top), self.right.min(other.right), self.bottom.min(other.bottom))
    }

    pub const fn inset(self, by: i32) -> Rect {
        Rect::new(self.left + by, self.top + by, self.right - by, self.bottom - by)
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }
}

// A color as sRGB bytes: red, green and blue. Everything that the interface
// draws is opaque.
pub type Color = [u8; 3];

// A quad's glyph when it's a rectangle of its color.
pub const SOLID: u32 = u32::MAX;

// Laid out like the shader's Quad.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quad {
    // The pixels that it covers. A glyph's quad covers the part of its glyph
    // that shows.
    pub area: Rect,
    // Where its glyph's top left pixel is on the screen, which may be
    // outside the area, when the glyph is cut.
    pub origin: [i32; 2],
    pub scale: u32,
    // The character whose glyph it draws, or SOLID.
    pub glyph: u32,
    // Red, green, blue and alpha, a byte each, red lowest.
    pub color: u32,
}

impl Quad {
    // Its color's red, green and blue.
    pub fn rgb(&self) -> Color {
        [self.color as u8, (self.color >> 8) as u8, (self.color >> 16) as u8]
    }
}

// A color, opaque, as a quad has it.
pub fn pack(color: Color) -> u32 {
    u32::from(color[0]) | u32::from(color[1]) << 8 | u32::from(color[2]) << 16 | 0xFF << 24
}

// How text is set: how many of the screen's pixels each of the font's pixels
// is, across and down, and how many of the font's pixels are between
// characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextStyle {
    pub scale: u32,
    pub spacing: u32,
}

impl TextStyle {
    // How far a character moves the next one right, in the screen's pixels.
    pub fn advance(self, font: &Font) -> i32 {
        ((font.glyph_width + self.spacing) * self.scale) as i32
    }

    // How tall a glyph is, in the screen's pixels.
    pub fn height(self, font: &Font) -> i32 {
        (font.glyph_height * self.scale) as i32
    }
}

// A frame's quads, in the order they're drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pixels {
    pub quads: Vec<Quad>,
}

impl Pixels {
    pub fn new() -> Pixels {
        Pixels::default()
    }

    // Fills the area with the color.
    pub fn fill(&mut self, area: Rect, color: Color) {
        if !area.is_empty() {
            self.quads.push(Quad {
                area,
                origin: [area.left, area.top],
                scale: 1,
                glyph: SOLID,
                color: pack(color),
            });
        }
    }

    // A line of text with its first glyph's top left pixel at the origin, in
    // the style and color, cut at the edges of `clip`. A character that isn't
    // ASCII shows as ?, and one that the font has no cell for, like tab,
    // shows as the box. Blank glyphs, like space's, draw nothing, and
    // nothing past `clip`'s right edge makes a quad.
    pub fn text(&mut self, font: &Font, origin: (i32, i32), text: &str, style: TextStyle, color: Color, clip: Rect) {
        let (x, y) = origin;
        let advance = style.advance(font);
        for (column, character) in text.chars().enumerate() {
            let left = x + column as i32 * advance;
            if left >= clip.right {
                break;
            }
            let character = if character.is_ascii() { character as u8 } else { b'?' };
            self.glyph(font, character, (left, y), style.scale, color, clip);
        }
    }

    // A rectangle's outline, `thickness` pixels thick, inside it.
    pub fn outline(&mut self, area: Rect, thickness: i32, color: Color) {
        let inside = area.inset(thickness);
        self.fill(Rect::new(area.left, area.top, area.right, inside.top), color);
        self.fill(Rect::new(area.left, inside.bottom, area.right, area.bottom), color);
        self.fill(Rect::new(area.left, inside.top, inside.left, inside.bottom), color);
        self.fill(Rect::new(inside.right, inside.top, area.right, inside.bottom), color);
    }

    // A character's glyph with its top left pixel at the origin, cut to what
    // shows in `clip`.
    pub fn glyph(&mut self, font: &Font, character: u8, origin: (i32, i32), scale: u32, color: Color, clip: Rect) {
        let (x, y) = origin;
        let whole = Rect::new(x, y, x + (font.glyph_width * scale) as i32, y + (font.glyph_height * scale) as i32);
        let area = whole.intersection(clip);
        if area.is_empty() || font.glyph(character).iter().all(|&coverage| coverage == 0) {
            return;
        }
        self.quads.push(Quad {
            area,
            origin: [x, y],
            scale,
            glyph: u32::from(character),
            color: pack(color),
        });
    }

    // The frame that the quads draw over a background, on the CPU, as the
    // renderer draws it on the GPU: each pixel's red, green and blue, a row
    // at a time from the top. Tests check the GPU's frames against it.
    pub fn draw_on_cpu(&self, font: &Font, width: u32, height: u32, background: Color) -> Vec<Color> {
        let mut pixels = vec![background; (width * height) as usize];
        self.draw_over(font, width, height, &mut pixels);
        pixels
    }

    // Draws the quads over pixels that are there already, on the CPU.
    pub fn draw_over(&self, font: &Font, width: u32, height: u32, pixels: &mut [Color]) {
        let frame = Rect::new(0, 0, width as i32, height as i32);
        for quad in &self.quads {
            let color = quad.rgb();
            let area = quad.area.intersection(frame);
            for y in area.top..area.bottom {
                for x in area.left..area.right {
                    let pixel = &mut pixels[(y * width as i32 + x) as usize];
                    let coverage = if quad.glyph == SOLID {
                        255
                    } else {
                        let texel_x = ((x - quad.origin[0]) / quad.scale as i32) as u32;
                        let texel_y = ((y - quad.origin[1]) / quad.scale as i32) as u32;
                        u32::from(font.coverage(quad.glyph as u8, texel_x, texel_y))
                    };
                    for channel in 0..3 {
                        let blended = (u32::from(color[channel]) * coverage + u32::from(pixel[channel]) * (255 - coverage) + 127) / 255;
                        pixel[channel] = blended as u8;
                    }
                }
            }
        }
    }
}
