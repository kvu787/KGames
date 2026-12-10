// What the test's own keys do. The card handles F2, and Library/gui-2
// Ctrl+Shift+Alt+F11 and F12, which never reach the test.

use gui_2::{Input, Key};

// Whether S went down in this step, which keeps the car in the middle, or
// lets it move.
pub fn toggles_stationary(input: &Input) -> bool {
    input.key_pressed(Key::S)
}

// Whether F5 went down in this step, which enables or disables the frame
// pacer.
pub fn toggles_frame_pacer(input: &Input) -> bool {
    input.key_pressed(Key::F5)
}
