// The test, as a program that Library/gui-2 runs: where the car is, what S
// and F2 do, the scene, which fills the window, and the card over its bottom
// left corner, which the car never crosses. The car keeps time while the
// window is minimized.

use graphics::{Frame, Gpu};
use gui_2::performance::Summary;
use gui_2::{Environment, FrameInput, Key, Program, Rect, Ui};

use crate::scene::{Scene, car_placement};
use crate::settings::SceneSettings;

pub const TITLE: &str = "Spinning Car Test 2";
pub const DESCRIPTION: &str = "A car moving at 8 units and turning at 90 degrees per second";

pub struct SpinningCar {
    pub settings: SceneSettings,
    pub stationary: bool,
    // Where the car is along X, and how far it has turned.
    pub placement: (f32, f32),
    pub text_shown: bool,
    // Where the last frame drew the card, if it did.
    pub card: Option<Rect>,
    // Made once there's a GPU, before the first frame.
    scene: Option<Scene>,
}

impl SpinningCar {
    pub fn new(settings: SceneSettings) -> Self {
        Self {
            settings,
            stationary: false,
            placement: car_placement(0.0, false),
            text_shown: true,
            card: None,
            scene: None,
        }
    }
}

// What the card says, as SpinningCarTest's does: the test's name and what
// the scene shows, the frame rate, the GPU, the display, whether the car
// moves, and the keys, each `<label> = <value>`, like the PerfBar's.
pub fn card_lines(summary: &Summary, environment: &Environment, stationary: bool) -> Vec<String> {
    let rate = if summary.frames_per_second > 0.0 {
        format!("{:.0} frames a second, {:.2} ms each", summary.frames_per_second, summary.frame_time)
    } else {
        "Measuring".to_string()
    };
    let display = format!("{} {}", environment.display, environment.display_name);
    vec![
        TITLE.to_string(),
        DESCRIPTION.to_string(),
        format!("Frame rate = {rate}"),
        format!("GPU = {}", environment.gpu),
        format!("Display = {}", display.trim()),
        format!("Car = {}", if stationary { "Stationary" } else { "Moving" }),
        "F2 = Hide this | F9 = Theme | F10 = VSync".to_string(),
        "S = Stationary car".to_string(),
    ]
}

impl Program for SpinningCar {
    fn title(&self) -> String {
        TITLE.to_string()
    }

    fn prepare(&mut self, gpu: &mut Gpu) -> windows_core::Result<()> {
        self.scene = Some(Scene::new(gpu, &self.settings)?);
        Ok(())
    }

    // F2 shows or hides the card, and S keeps the car in the middle or lets
    // it move, with any modifiers, each press once. Then the frame's time
    // places the car, so the frame that presses S places it as S leaves it.
    fn update(&mut self, input: &FrameInput) {
        for press in &input.presses {
            match press.key {
                Key::F2 => self.text_shown = !self.text_shown,
                Key::S => self.stationary = !self.stationary,
                _ => {}
            }
        }
        self.placement = car_placement(input.time, self.stationary);
    }

    fn render(&mut self, gpu: &mut Gpu, frame: &Frame, ui: &mut Ui) -> windows_core::Result<()> {
        if let Some(scene) = &mut self.scene {
            scene.draw(gpu, frame, self.placement)?;
        }
        self.card = self.text_shown.then(|| ui.bottom_left_card(&card_lines(ui.summary, ui.environment, self.stationary)));
        Ok(())
    }
}
