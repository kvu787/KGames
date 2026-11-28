// The pointer, which the interface draws over everything while the window
// keeps Windows' cursor, hidden (see platform/cursor.rs), where the mice's
// motion moved it (see input/events.rs): what one of the .aseprite files in
// this crate's sprites folder draws, the one of the size that the frame's tree
// says (see PointerSize), which every program reads as it starts. It's pixel
// art, each of the sprite's pixels as big as one of the screen's, in its own
// color, with the canvas's top left corner, its hot spot, at the pointer, wherever between the screen's pixels that is: nothing snaps it
// to them. So it's antialiased: each pixel of the screen shows the sprite's
// pixels that lie on it, each by how much of it they cover, over what's there,
// all of it in linear light, so that the pointer is as bright wherever it is.
// On a whole pixel, those are the sprite's own pixels. Each of the sprite's
// pixels is opaque or transparent, so the only blending is from where the
// pointer is.

use std::path::{Path, PathBuf};

use aseprite::Canvas;

use crate::drawing::geometry::{Color, Point};
use crate::drawing::painter::{DrawList, PixelRect};
use crate::drawing::sprite::Sprite;

// Which of the pointer's sprites a frame draws, as its tree's `pointer` says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerSize {
    // 19 x 19 pixels.
    #[default]
    Large,
    // 13 x 13 pixels.
    Medium,
    // 11 x 11 pixels, with an outline a pixel thick.
    Small,
}

impl PointerSize {
    pub const ALL: [PointerSize; 3] = [PointerSize::Large, PointerSize::Medium, PointerSize::Small];

    // Like "Large".
    pub fn name(self) -> &'static str {
        match self {
            PointerSize::Large => "Large",
            PointerSize::Medium => "Medium",
            PointerSize::Small => "Small",
        }
    }

    // The .aseprite file that draws it, in this crate's sprites folder.
    pub fn path(self) -> PathBuf {
        let file = match self {
            PointerSize::Large => "cursor.aseprite",
            PointerSize::Medium => "cursor_medium.aseprite",
            PointerSize::Small => "cursor_small.aseprite",
        };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("sprites").join(file)
    }
}

// The pointer's sprite of each size.
#[derive(Clone, Debug)]
pub struct PointerSprites([PointerSprite; 3]);

impl PointerSprites {
    pub fn load() -> Result<PointerSprites, String> {
        let [large, medium, small] = PointerSize::ALL.map(|size| PointerSprite::load(&size.path()));
        Ok(PointerSprites([large?, medium?, small?]))
    }

    pub(crate) fn of(&self, size: PointerSize) -> &PointerSprite {
        // In the order of PointerSize::ALL, which is the variants' own.
        &self.0[size as usize]
    }
}

#[derive(Clone, Debug)]
pub struct PointerSprite {
    width: i32,
    height: i32,
    // Each pixel's color in linear light, a row at a time from the top, or
    // none where it's transparent.
    pixels: Vec<Option<[f32; 3]>>,
}

impl PointerSprite {
    // The pointer that the .aseprite file at the path draws, with its visible
    // layers.
    pub fn load(path: &Path) -> Result<PointerSprite, String> {
        let canvas = aseprite::load(path)?;
        PointerSprite::from_canvas(&canvas).map_err(|error| format!("{} has no pointer that can be drawn: {error}", path.display()))
    }

    // The pointer that the canvas draws, which has to draw something, with
    // every pixel opaque or transparent.
    pub fn from_canvas(canvas: &Canvas) -> Result<PointerSprite, String> {
        let sprite = Sprite::from_canvas(canvas)?;
        let linear = |[red, green, blue]: [u8; 3]| Color::from_bytes([red, green, blue, 255]).to_linear();
        Ok(PointerSprite {
            width: sprite.width(),
            height: sprite.height(),
            pixels: sprite.pixels().iter().map(|pixel| pixel.map(linear)).collect(),
        })
    }

    // The sprite's pixel there, in linear light, if it has an opaque one.
    fn pixel(&self, x: i32, y: i32) -> Option<[f32; 3]> {
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        inside.then(|| self.pixels[(y * self.width + x) as usize]).flatten()
    }

    // What the screen's pixel `column` to the right of and `row` below the one
    // that the pointer is in shows of the sprite, with the pointer `x` and `y`
    // of a pixel inside that one: the color and alpha of a quad that blends in
    // linear light. The sprite's pixels lie across the screen's, so up to four
    // of them cover a part of it each.
    fn shown(&self, column: i32, row: i32, x: f32, y: f32) -> [u8; 4] {
        let mut sum = [0.0; 3];
        let mut alpha = 0.0;
        for (left, across) in [(column - 1, x), (column, 1.0 - x)] {
            for (top, down) in [(row - 1, y), (row, 1.0 - y)] {
                if let Some(color) = self.pixel(left, top) {
                    let area = across * down;
                    for (sum, channel) in sum.iter_mut().zip(color) {
                        *sum += channel * area;
                    }
                    alpha += area;
                }
            }
        }
        if alpha <= 0.0 {
            return [0; 4];
        }
        let [red, green, blue] = sum.map(|sum| sum / alpha);
        Color::from_linear(red, green, blue).with_alpha(alpha).to_bytes()
    }

    // Draws the pointer with its top left corner, its hot spot, at the point.
    pub(crate) fn draw(&self, list: &mut DrawList, at: Point) {
        let (left, top) = (at.x.floor(), at.y.floor());
        let (x, y) = (at.x - left, at.y - top);
        let (left, top) = (left as i32, top as i32);
        // A row and a column more than the sprite has, as it lies across the
        // screen's pixels.
        for row in 0..=self.height {
            // Pixels side by side that show the same are one quad, which ends
            // at the first that shows something else, like the one past them
            // all, which shows nothing.
            let (mut start, mut color) = (0, [0; 4]);
            for column in 0..=self.width + 1 {
                let next = self.shown(column, row, x, y);
                if next != color {
                    list.pointer_fill(PixelRect::new(left + start, top + row, left + column, top + row + 1), color);
                    (start, color) = (column, next);
                }
            }
        }
    }
}
