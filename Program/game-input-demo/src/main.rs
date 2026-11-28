// No console window in any build.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use game_input_demo::demo::Demo;
use gui_1::Options;

fn main() -> ExitCode {
    // The demo shows every gamepad's readings, from the library's devices,
    // so they're input that its frames take, like its keys and mice.
    let options = Options {
        gamepad: true,
        ..Options::new("GameInputDemo", env!("CARGO_MANIFEST_DIR"))
    };
    gui_1::run(options, |startup| Ok(Demo::new(startup)))
}
