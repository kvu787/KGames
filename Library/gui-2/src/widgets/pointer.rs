// The pointer, which the interface draws over everything while the window
// keeps Windows' cursor, hidden (see platform/cursor.rs), where the mice's
// motion moved it (see input/events.rs): what cursor.aseprite, in this
// crate's sprites folder, draws, which every program reads as it starts. It's pixel
// art, each of the sprite's pixels as big as one of the screen's, in its own
// color, with the canvas's top left corner, its hot spot, at the pointer, wherever between the screen's pixels that is: nothing snaps it
// to them. So it's antialiased, which the renderer's shader for it does
// (Shaders/Pointer.hlsl).

use std::path::{Path, PathBuf};

use aseprite::Canvas;

use crate::drawing::sprite::Sprite;

// sprites/cursor.aseprite, which draws the pointer.
pub fn cursor_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("sprites/cursor.aseprite")
}

#[derive(Clone, Debug)]
pub struct PointerSprite(Sprite);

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
        Sprite::from_canvas(canvas).map(PointerSprite)
    }

    // Its width and height in its pixels.
    pub(crate) fn size(&self) -> (u32, u32) {
        (self.0.width() as u32, self.0.height() as u32)
    }

    // Its pixels as the shader's texture has them, a row at a time from the
    // top, each red, green, blue and alpha: an opaque one in its own color,
    // and a transparent one all zeros.
    pub(crate) fn texels(&self) -> Vec<u8> {
        self.0.pixels().iter().flat_map(|pixel| pixel.map_or([0; 4], |[red, green, blue]| [red, green, blue, 255])).collect()
    }
}
