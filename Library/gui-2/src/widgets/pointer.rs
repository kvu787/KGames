// The pointer, which the interface draws over everything while the window
// keeps Windows' cursor, hidden (see platform/cursor.rs), where the mice's
// motion moved it (see input/events.rs): what cursor.aseprite, in this
// crate's folder, draws, which every program reads as it starts. It's pixel
// art, on the screen's pixel grid like everything else, each of the sprite's
// pixels a pixel of the screen, in its own color in either theme, with the
// canvas's top left pixel, its hot spot, at the pointer's pixel. Each pixel
// is opaque or transparent, as nothing that the interface draws is blended.
// gui-2's widgets ask for no other cursor yet, so every cursor's pointer is
// that one.

use std::path::{Path, PathBuf};

use aseprite::Canvas;

use crate::drawing::geometry::{Color, Point};
use crate::drawing::painter::Painter;

// cursor.aseprite, which draws the pointer.
pub fn cursor_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("cursor.aseprite")
}

// Pixels of one color side by side in a row of the sprite, from its hot spot.
#[derive(Clone, Copy, Debug)]
struct Run {
    x: i32,
    y: i32,
    width: i32,
    color: Color,
}

#[derive(Clone, Debug)]
pub struct PointerSprite {
    runs: Vec<Run>,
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
        let mut runs: Vec<Run> = Vec::new();
        for y in 0..canvas.height {
            for x in 0..canvas.width {
                let [red, green, blue, alpha] = canvas.pixel(x, y);
                match alpha {
                    0 => continue,
                    255 => {}
                    _ => return Err(format!("The pixel at x = {x}, y = {y} is neither opaque nor transparent: its alpha is {alpha}.")),
                }
                let color = Color::from_bytes([red, green, blue, alpha]);
                let (x, y) = (x as i32, y as i32);
                match runs.last_mut() {
                    Some(run) if run.y == y && run.x + run.width == x && run.color == color => run.width += 1,
                    _ => runs.push(Run { x, y, width: 1, color }),
                }
            }
        }
        if runs.is_empty() {
            return Err("Every pixel is transparent.".to_string());
        }
        Ok(PointerSprite { runs })
    }

    // Draws the pointer with its hot spot at the pixel that the point is in.
    pub(crate) fn draw(&self, painter: &mut Painter, at: Point) {
        let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
        for run in &self.runs {
            painter.run(x + run.x, y + run.y, run.width, run.color);
        }
    }
}
