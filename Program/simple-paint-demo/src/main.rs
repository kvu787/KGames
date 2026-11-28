// No console window in any build.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use gui_1::Options;
use simple_paint_demo::demo::Demo;

fn main() -> ExitCode {
    gui_1::run(Options::new("SimplePaintDemo", env!("CARGO_MANIFEST_DIR")), |startup| {
        Ok(Demo::start(startup))
    })
}
