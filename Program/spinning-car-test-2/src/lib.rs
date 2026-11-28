// SpinningCarTest2's parts, as a library, so that Test/spinning-car-test-2 can
// test them without a window: where the car is, the keys, the card, the
// settings, and frames drawn offscreen. main.rs runs the program.

pub mod controls;
pub mod scene;
pub mod settings;
pub mod spinning_car;

use gui_2::Options;

// How Library/gui-2 runs the test.
pub fn options() -> Options {
    Options::new("SpinningCarTest2", env!("CARGO_MANIFEST_DIR"))
}
