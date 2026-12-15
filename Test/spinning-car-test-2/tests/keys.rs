// SpinningCarTest2's keys, through its interface without a window: S keeps the
// car in the middle or lets it move, F2 shows and hides the card,
// Library/gui-2's Ctrl+Shift+Alt+F9 switches the frame pacer off and on, and
// holding a key down doesn't do it again.

use std::f32::consts::FRAC_PI_2;

use gui_2::json::Value;
use gui_2::{Event, Headless, InfoCard, Input, Key, Modifiers};
use spinning_car_test_2::controls::toggles_stationary;
use spinning_car_test_2::scene::car_placement;
use spinning_car_test_2::settings::SceneSettings;
use spinning_car_test_2::spinning_car::SpinningCar;

fn car() -> Headless<SpinningCar> {
    Headless::new(SpinningCar::new(SceneSettings::default()))
}

#[test]
fn s_keeps_the_car_in_the_middle_and_lets_it_move() {
    let mut app = car();
    app.key(Key::S);
    assert!(app.program.stationary);
    assert_eq!(app.program.placement, (0.0, FRAC_PI_2));
    app.wait(1.0);
    assert_eq!(app.program.placement, (0.0, FRAC_PI_2));
    // It moves on from where the time puts it.
    app.key(Key::S);
    assert!(!app.program.stationary);
    assert_eq!(app.program.placement, car_placement(app.time(), false));
}

#[test]
fn f2_hides_and_shows_the_card() {
    let mut app = car();
    assert!(app.program.text_shown);
    assert_eq!(app.label(InfoCard::NAME).as_deref(), Some("Spinning Car Test 2"));
    app.key(Key::F2);
    assert!(!app.program.text_shown);
    assert!(!app.shows(InfoCard::NAME));
    // With Ctrl too.
    app.key_with(Modifiers::CONTROL, Key::F2);
    assert!(app.program.text_shown);
    assert!(app.shows(InfoCard::NAME));
}

// Law of the frame: the frame that presses Ctrl+Shift+Alt+F9 says the new
// state in the PerfBar and the state, and the car and the card go on as they
// were, as the press never reaches the test. Holding F9 doesn't switch it
// again, and pressing it again switches it back on.
#[test]
fn ctrl_shift_alt_f9_switches_the_frame_pacer_on_the_frame_pressed() {
    let mut app = car();
    app.set_pacer_rate(Some(115.0)).frame();
    assert!(app.ui.frame_pacer());
    assert!(app.ui.perf_bar_text().unwrap().contains("| Pacer = 115.0 | Late =   0"));

    let modifiers = [Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT)];
    app.send(&modifiers).send(&[Event::KeyPressed(Key::F9)]);
    assert!(!app.ui.frame_pacer());
    assert!(app.ui.perf_bar_text().unwrap().contains("| Pacer =   off | Late =   -"));
    let interface = app.state().get("Interface").cloned().unwrap();
    assert_eq!(interface.get("FramePacer"), Some(&Value::from(false)));
    assert!(app.program.text_shown);
    assert!(!app.program.stationary);
    assert_eq!(app.program.placement, car_placement(app.time(), false));

    app.wait(0.5);
    assert!(!app.ui.frame_pacer());
    app.send(&[Event::KeyReleased(Key::F9)]);
    assert!(!app.ui.frame_pacer());

    app.send(&[Event::KeyPressed(Key::F9)]);
    assert!(app.ui.frame_pacer());
    assert!(app.ui.perf_bar_text().unwrap().contains("| Pacer = 115.0 | Late =   0"));
}

// A held key doesn't repeat, so holding S down toggles once.
#[test]
fn holding_a_key_down_does_not_do_it_again() {
    let mut input = Input::default();
    input.begin(0.0, &[Event::KeyPressed(Key::S), Event::KeyPressed(Key::F2)]);
    assert!(toggles_stationary(&input));
    assert!(InfoCard::toggled(&input));

    let mut app = car();
    app.hold(Key::S).wait(1.0).release_key(Key::S);
    assert!(app.program.stationary);
}

#[test]
fn other_keys_do_nothing() {
    let mut app = car();
    // Esc doesn't quit, and the others are no shortcuts, F5 included, which
    // switched the frame pacer before it was always on.
    for key in [Key::V, Key::ESCAPE, Key::SPACE, Key::ENTER, Key::F3, Key::F5, Key::D] {
        app.key(key);
        assert!(app.program.text_shown, "{}", key.name());
        assert!(!app.program.stationary, "{}", key.name());
    }
}
