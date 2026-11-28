// No console window in any build.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use gui_1::Options;
use platformer::program::Platformer;

fn main() -> ExitCode {
    let options = Options::new(platformer::NAME, platformer::FOLDER).gamepad();
    gui_1::run(options, |startup| Ok(Platformer::start(startup)))
}
