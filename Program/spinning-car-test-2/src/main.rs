// No console window in any build.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use spinning_car_test_2::NAME;
use spinning_car_test_2::settings::SceneSettings;
use spinning_car_test_2::spinning_car::SpinningCar;

fn main() -> ExitCode {
    gui_2::run(NAME, || Ok(SpinningCar::new(SceneSettings::default())))
}
