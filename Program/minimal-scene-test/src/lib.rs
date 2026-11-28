// MinimalSceneTest's parts, as a library, so that Test/minimal-scene-test can
// test them without a window: the sphere's motion, the keys, the card, the
// settings, and frames drawn offscreen. main.rs runs the program.

pub mod moving_sphere;
pub mod scene;
pub mod settings;

use gui_1::Options;

// How Library/gui-1 runs the test.
pub fn options() -> Options {
    Options::new("MinimalSceneTest", env!("CARGO_MANIFEST_DIR"))
}
