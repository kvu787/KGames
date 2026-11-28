// A sprite of pixel art that an .aseprite file draws, like the pointer: the
// file's first frame, with its visible layers flattened, each of whose pixels
// is opaque or transparent, as nothing of a sprite's own blends, and at least
// one of which is opaque.

use aseprite::Canvas;

#[derive(Clone, Debug)]
pub struct Sprite {
    width: i32,
    height: i32,
    // Each pixel's red, green and blue, a row at a time from the top, or none
    // where it's transparent.
    pixels: Vec<Option<[u8; 3]>>,
}

impl Sprite {
    // The sprite that the canvas draws, or what's wrong with it.
    pub fn from_canvas(canvas: &Canvas) -> Result<Sprite, String> {
        let mut pixels = Vec::new();
        for y in 0..canvas.height {
            for x in 0..canvas.width {
                let [red, green, blue, alpha] = canvas.pixel(x, y);
                pixels.push(match alpha {
                    0 => None,
                    255 => Some([red, green, blue]),
                    _ => return Err(format!("The pixel at x = {x}, y = {y} is neither opaque nor transparent: its alpha is {alpha}.")),
                });
            }
        }
        if pixels.iter().all(Option::is_none) {
            return Err("Every pixel is transparent.".to_string());
        }
        Ok(Sprite {
            width: canvas.width as i32,
            height: canvas.height as i32,
            pixels,
        })
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    // Every pixel, a row at a time from the top.
    pub fn pixels(&self) -> &[Option<[u8; 3]>] {
        &self.pixels
    }
}
