// What the test's own key does. The card handles F2, and Library/gui-2
// Ctrl+Shift+Alt+F10, which never reaches the test.

use gui_2::{Input, Key};

// Whether S went down in this step, which keeps the car in the middle, or
// lets it move.
pub fn toggles_stationary(input: &Input) -> bool {
    input.key_pressed(Key::S)
}
