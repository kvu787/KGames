// What the test's own keys do. The card handles F2, and Library/gui-2 F10.

use gui_2::{Input, Key, PointerSize};

// The keys that choose the pointer, and the size that each one chooses.
pub const POINTER_KEYS: [(Key, PointerSize); 3] = [(Key::DIGIT_1, PointerSize::Large), (Key::DIGIT_2, PointerSize::Medium), (Key::DIGIT_3, PointerSize::Small)];

// Whether S went down in this step, which keeps the car in the middle, or
// lets it move.
pub fn toggles_stationary(input: &Input) -> bool {
    input.key_pressed(Key::S)
}

// The pointer's size that 1, 2 or 3 chooses, if one of them went down in this
// step.
pub fn chosen_pointer(input: &Input) -> Option<PointerSize> {
    POINTER_KEYS.into_iter().find_map(|(key, size)| input.key_pressed(key).then_some(size))
}
