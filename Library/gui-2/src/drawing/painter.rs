// What a frame draws: rectangles of whole pixels, each filled with a color,
// or with a glyph of the pixel font, whose own pixels are each `scale` ×
// `scale` of the screen's, on the screen's pixel grid. Nothing in their layers
// is antialiased, filtered or blended across pixels' edges, so everything is
// exactly where its pixels say, like Aseprite's GUI, which the library's
// gui.aseprite draws the interface in.
//
// Over every layer are the pointer's quads, which alone are antialiased, as
// the pointer is anywhere between pixels (see widgets/pointer.rs): each is as
// transparent as its alpha says, and blends in linear light.
//
// Widgets draw with a Painter, in the theme's colors. What they draw is in
// the window's pixels: a rectangle's edges are rounded to whole pixels, and
// so is where text starts, and everything is cut to the clip that it's
// drawn in, as its quads are made, so that the renderer draws each quad as
// it is.

use crate::design::theme::Theme;
use crate::drawing::geometry::{Color, Point, Rect, Size, decode_srgb, encode_srgb};
use crate::drawing::text::Fonts;
use crate::font::Font;

// A quad's glyph when it's a rectangle of its color.
pub const SOLID: u32 = u32::MAX;

// Pixels from left and top, in, to right and bottom, out.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PixelRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
        PixelRect { left, top, right, bottom }
    }

    // The rectangle's edges, rounded to whole pixels.
    pub fn of(rect: Rect) -> PixelRect {
        let round = |value: f32| value.round() as i32;
        PixelRect::new(round(rect.left()), round(rect.top()), round(rect.right()), round(rect.bottom()))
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

    pub fn intersection(self, other: PixelRect) -> PixelRect {
        PixelRect::new(self.left.max(other.left), self.top.max(other.top), self.right.min(other.right), self.bottom.min(other.bottom))
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    pub fn to_rect(self) -> Rect {
        Rect::new(self.left as f32, self.top as f32, self.width() as f32, self.height() as f32)
    }
}

// One quad for the GPU, laid out as Pixels.hlsl's Quad.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quad {
    // The pixels that it covers. A glyph's quad covers the part of its glyph
    // that shows.
    pub area: PixelRect,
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
    pub fn rgb(&self) -> [u8; 3] {
        [self.color as u8, (self.color >> 8) as u8, (self.color >> 16) as u8]
    }
}

// A color as a layer's quad has it, opaque, as everything in the layers is.
pub fn pack(color: Color) -> u32 {
    let [r, g, b, _] = color.to_bytes();
    u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16 | 0xFF << 24
}

// Layers draw in order: a dialog covers the page, a popup covers both, and
// the tooltip's layer covers them all. Only the pointer draws over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Layer {
    #[default]
    Base,
    Dialog,
    Popup,
    Tooltip,
}

impl Layer {
    pub const ALL: [Layer; 4] = [Layer::Base, Layer::Dialog, Layer::Popup, Layer::Tooltip];
}

// Everything a frame draws, layer by layer.
#[derive(Default)]
pub struct DrawList {
    layers: [Vec<Quad>; 4],
    // The pointer's quads, which draw over every layer.
    pointer: Vec<Quad>,
    // The clips that are pushed, innermost last, under the frame's bounds.
    clips: Vec<PixelRect>,
    bounds: PixelRect,
    layer: Layer,
}

impl DrawList {
    // Starts over for a frame of the size, whose bounds are the clip.
    pub fn clear(&mut self, size: Size) {
        for layer in &mut self.layers {
            layer.clear();
        }
        self.pointer.clear();
        self.clips.clear();
        self.bounds = PixelRect::new(0, 0, size.width.round() as i32, size.height.round() as i32);
        self.layer = Layer::Base;
    }

    pub fn layer_quads(&self, layer: Layer) -> &[Quad] {
        &self.layers[layer as usize]
    }

    pub fn pointer_quads(&self) -> &[Quad] {
        &self.pointer
    }

    // Every quad, in the order they draw: the layers', then the pointer's.
    pub fn quads(&self) -> impl Iterator<Item = &Quad> {
        self.layers.iter().flatten().chain(&self.pointer)
    }

    pub fn instance_count(&self) -> usize {
        self.layers.iter().map(Vec::len).sum::<usize>() + self.pointer.len()
    }

    pub fn layer(&self) -> Layer {
        self.layer
    }

    // How many quads the current layer has, to mark a place in it.
    pub fn layer_len(&self) -> usize {
        self.layers[self.layer as usize].len()
    }

    // Moves the current layer's quads from `middle` on to before those from
    // `first`, so that what was drawn last draws under what was drawn since
    // `first`, like a card that's drawn after what's in it.
    pub fn move_to_back(&mut self, first: usize, middle: usize) {
        let layer = &mut self.layers[self.layer as usize];
        let moved = layer.len() - middle;
        layer[first..].rotate_right(moved);
    }

    pub fn set_layer(&mut self, layer: Layer) {
        self.layer = layer;
    }

    fn pixel_clip(&self) -> PixelRect {
        self.clips.last().copied().unwrap_or(self.bounds)
    }

    pub fn clip(&self) -> Rect {
        self.pixel_clip().to_rect()
    }

    // Draws only inside the rectangle, and inside the clip it's in, until
    // pop_clip. With `absolute`, the clip it's in doesn't matter, for what
    // floats over everything, like a popup.
    pub fn push_clip(&mut self, rect: Rect, absolute: bool) {
        let rect = PixelRect::of(rect);
        let rect = if absolute { rect } else { rect.intersection(self.pixel_clip()) };
        self.clips.push(rect);
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push(&mut self, quad: Quad) {
        self.layers[self.layer as usize].push(quad);
    }

    // Fills the area, as much of it as is in the clip.
    pub fn fill(&mut self, area: PixelRect, color: Color) {
        let area = area.intersection(self.pixel_clip());
        if !area.is_empty() {
            self.push(Quad {
                area,
                origin: [area.left, area.top],
                scale: 1,
                glyph: SOLID,
                color: pack(color),
            });
        }
    }

    // A character's glyph with its top left pixel at the origin, as much of
    // it as is in the clip, if it isn't blank.
    pub fn glyph(&mut self, font: &Font, character: u8, origin: (i32, i32), color: Color) {
        let (x, y) = origin;
        let whole = PixelRect::new(x, y, x + font.glyph_width as i32, y + font.glyph_height as i32);
        let area = whole.intersection(self.pixel_clip());
        if area.is_empty() || font.glyph(character).iter().all(|&coverage| coverage == 0) {
            return;
        }
        self.push(Quad {
            area,
            origin: [x, y],
            scale: 1,
            glyph: u32::from(character),
            color: pack(color),
        });
    }

    // Draws one of the pointer's quads: as much of the area as is in the
    // clip, over every layer, in the color, red, green, blue and alpha,
    // blended in linear light, if it isn't wholly transparent.
    pub(crate) fn pointer_fill(&mut self, area: PixelRect, color: [u8; 4]) {
        let area = area.intersection(self.pixel_clip());
        if !area.is_empty() && color[3] > 0 {
            self.pointer.push(Quad {
                area,
                origin: [area.left, area.top],
                scale: 1,
                glyph: SOLID,
                color: u32::from_le_bytes(color),
            });
        }
    }

    // The frame that the quads draw over a background, on the CPU, as the
    // renderer draws it on the GPU: each pixel's red, green and blue, a row
    // at a time from the top. Tests check the GPU's frames against it.
    pub fn draw_on_cpu(&self, font: &Font, width: u32, height: u32, background: [u8; 3]) -> Vec<[u8; 3]> {
        let mut pixels = vec![background; (width * height) as usize];
        let frame = PixelRect::new(0, 0, width as i32, height as i32);
        for quad in self.layers.iter().flatten() {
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
        let linear = |byte: u8| decode_srgb(f32::from(byte) / 255.0);
        for quad in &self.pointer {
            let color = quad.rgb().map(linear);
            let alpha = (quad.color >> 24) as f32 / 255.0;
            let area = quad.area.intersection(frame);
            for y in area.top..area.bottom {
                for x in area.left..area.right {
                    let pixel = &mut pixels[(y * width as i32 + x) as usize];
                    for channel in 0..3 {
                        let blended = color[channel] * alpha + linear(pixel[channel]) * (1.0 - alpha);
                        pixel[channel] = (encode_srgb(blended) * 255.0).round() as u8;
                    }
                }
            }
        }
        pixels
    }
}

pub struct Painter<'a> {
    pub(crate) list: &'a mut DrawList,
    pub(crate) fonts: &'a Fonts,
    pub(crate) theme: &'a Theme,
}

impl<'a> Painter<'a> {
    // The theme, for as long as the painter's borrow of the interface, so
    // that it can be read while the painter draws.
    pub fn theme(&self) -> &'a Theme {
        self.theme
    }

    pub fn fonts(&self) -> &'a Fonts {
        self.fonts
    }

    pub fn layer(&self) -> Layer {
        self.list.layer()
    }

    pub fn set_layer(&mut self, layer: Layer) {
        self.list.set_layer(layer);
    }

    pub fn clip(&self) -> Rect {
        self.list.clip()
    }

    pub fn push_clip(&mut self, rect: Rect) {
        self.list.push_clip(rect, false);
    }

    // Draws only inside the rectangle, whatever clip it's in, until
    // pop_clip, for what floats over everything.
    pub fn push_clip_over(&mut self, rect: Rect) {
        self.list.push_clip(rect, true);
    }

    pub fn pop_clip(&mut self) {
        self.list.pop_clip();
    }

    // Fills the rectangle, with its edges rounded to whole pixels.
    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.list.fill(PixelRect::of(rect), color);
    }

    // A rectangle's outline, `width` pixels thick, inside it.
    pub fn outline(&mut self, rect: Rect, width: f32, color: Color) {
        let area = PixelRect::of(rect);
        let width = width.round() as i32;
        let inside = PixelRect::new(area.left + width, area.top + width, area.right - width, area.bottom - width);
        self.list.fill(PixelRect::new(area.left, area.top, area.right, inside.top), color);
        self.list.fill(PixelRect::new(area.left, inside.bottom, area.right, area.bottom), color);
        self.list.fill(PixelRect::new(area.left, inside.top, inside.left, inside.bottom), color);
        self.list.fill(PixelRect::new(inside.right, inside.top, area.right, inside.bottom), color);
    }

    // A line of text with its first glyph's top left pixel at the origin,
    // rounded to a whole pixel, as much of it as is in the clip. A character
    // that isn't ASCII shows as ?, and one that the font has no cell for,
    // like tab, shows as the box. Returns how big the whole line is.
    pub fn text(&mut self, origin: Point, text: &str, color: Color) -> Size {
        let (x, y) = (origin.x.round() as i32, origin.y.round() as i32);
        let advance = self.fonts.advance() as i32;
        let right = self.list.pixel_clip().right;
        for (column, character) in text.chars().enumerate() {
            let left = x + column as i32 * advance;
            if left >= right {
                break;
            }
            let character = if character.is_ascii() { character as u8 } else { b'?' };
            self.list.glyph(self.fonts.font(), character, (left, y), color);
        }
        self.fonts.measure(text)
    }

    pub fn measure(&self, text: &str) -> Size {
        self.fonts.measure(text)
    }
}
