// SpinningCarTest2's keys, through its interface without a window: S keeps the
// car in the middle or lets it move, F2 shows and hides the card, 1 to 3
// choose the pointer's size, and holding a key down doesn't do it again.

use std::f32::consts::FRAC_PI_2;

use gui_2::{CursorMode, Event, Headless, InfoCard, Input, Key, Modifiers, MouseButton, Point, PointerSize};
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

// The pointer's quads' width and height, together.
fn drawn_size(app: &Headless<SpinningCar>) -> (i32, i32) {
    let areas: Vec<_> = app.ui.draw_list().pointer_quads().iter().map(|quad| quad.area).collect();
    let across = areas.iter().map(|area| area.right).max().unwrap() - areas.iter().map(|area| area.left).min().unwrap();
    let down = areas.iter().map(|area| area.bottom).max().unwrap() - areas.iter().map(|area| area.top).min().unwrap();
    (across, down)
}

#[test]
fn digits_choose_the_pointer_on_the_frame_that_presses_them() {
    let mut app = car();
    // As in a window that keeps Windows' cursor, which draws the pointer.
    app.move_point(Point::new(1000.0, 500.0)).draw_pointer(true);
    assert_eq!(app.program.pointer, PointerSize::Large);
    assert_eq!(drawn_size(&app), (19, 19));
    for (key, size, side) in [(Key::DIGIT_2, PointerSize::Medium, 13), (Key::DIGIT_3, PointerSize::Small, 11), (Key::DIGIT_1, PointerSize::Large, 19)] {
        app.hold(key);
        assert_eq!(app.program.pointer, size);
        assert_eq!(drawn_size(&app), (side, side), "{}", size.name());
        assert_eq!(app.label("InfoCard/5"), Some(format!("Pointer = {}", size.name())));
        app.release_key(key);
        assert_eq!(app.program.pointer, size);
    }
}

// Windows draws its own cursor in its cursor mode, which the PerfBar's button
// switches to, so 1 to 3 choose nothing there.
#[test]
fn digits_do_nothing_in_windows_cursor_mode() {
    let mut app = car();
    app.key(Key::DIGIT_2);
    let button = app.area("CursorButton").center();
    app.move_point(button).send(&[Event::ButtonPressed(MouseButton::Left)]);
    assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
    for key in [Key::DIGIT_1, Key::DIGIT_3] {
        app.key(key);
        assert_eq!(app.program.pointer, PointerSize::Medium);
    }
}

#[test]
fn other_keys_do_nothing() {
    let mut app = car();
    // V doesn't turn on vertical sync, and Esc doesn't quit.
    for key in [Key::V, Key::ESCAPE, Key::SPACE, Key::ENTER, Key::F3, Key::D, Key::DIGIT_4] {
        app.key(key);
        assert_eq!(app.program.pointer, PointerSize::Large, "{}", key.name());
        assert!(app.program.text_shown, "{}", key.name());
        assert!(!app.program.stationary, "{}", key.name());
        assert!(app.vertical_sync(), "{}", key.name());
    }
}
