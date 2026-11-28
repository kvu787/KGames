// SpinningCarTest2's parts, as a library, so that Test/spinning-car-test-2
// can test them without a window: where the car is, the keys, the card, and
// frames drawn offscreen. main.rs runs the program.

pub mod scene;
pub mod settings;
pub mod spinning_car;

// What the program's errors, and its ETW session for the input latency, are
// named.
pub const NAME: &str = "SpinningCarTest2";
