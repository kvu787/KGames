// SpinningCarTest2's keys, through its update without a window: S keeps the
// car in the middle or lets it move, and F2 shows and hides the card, on the
// frame that presses them, and other keys do nothing.

use std::f32::consts::FRAC_PI_2;

use gui_2::{FrameInput, Key, Modifiers, Press, Program};
use spinning_car_test_2::scene::car_placement;
use spinning_car_test_2::settings::SceneSettings;
use spinning_car_test_2::spinning_car::SpinningCar;

fn car() -> SpinningCar {
    SpinningCar::new(SceneSettings::default())
}

fn frame(time: f64, keys: &[Key]) -> FrameInput {
    FrameInput {
        time,
        presses: keys.iter().map(|key| Press::new(*key, Modifiers::NONE)).collect(),
    }
}

#[test]
fn s_keeps_the_car_in_the_middle_on_the_frame_that_presses_it_and_lets_it_move() {
    let mut car = car();
    car.update(&frame(0.25, &[]));
    assert_eq!(car.placement, car_placement(0.25, false));
    car.update(&frame(0.5, &[Key::S]));
    assert!(car.stationary);
    assert_eq!(car.placement, (0.0, FRAC_PI_2));
    car.update(&frame(1.5, &[]));
    assert_eq!(car.placement, (0.0, FRAC_PI_2));
    // It moves on from where the time puts it, on the frame that presses S.
    car.update(&frame(2.0, &[Key::S]));
    assert!(!car.stationary);
    assert_eq!(car.placement, car_placement(2.0, false));
}

#[test]
fn f2_hides_and_shows_the_card_with_any_modifiers() {
    let mut car = car();
    assert!(car.text_shown);
    car.update(&frame(0.0, &[Key::F2]));
    assert!(!car.text_shown);
    car.update(&FrameInput {
        time: 0.0,
        presses: vec![Press::new(
            Key::F2,
            Modifiers {
                control: true,
                ..Modifiers::NONE
            },
        )],
    });
    assert!(car.text_shown);
}

// Each press counts: two in a frame are two toggles.
#[test]
fn every_press_in_a_frame_counts() {
    let mut car = car();
    car.update(&frame(0.0, &[Key::S, Key::F2, Key::S]));
    assert!(!car.stationary);
    assert!(!car.text_shown);
}

#[test]
fn other_keys_do_nothing() {
    let mut car = car();
    for key in [Key::character(b'V'), Key::ESCAPE, Key::SPACE, Key::ENTER, Key::F1, Key::character(b'D')] {
        car.update(&frame(0.0, &[key]));
        assert!(car.text_shown, "{key:?}");
        assert!(!car.stationary, "{key:?}");
    }
}
