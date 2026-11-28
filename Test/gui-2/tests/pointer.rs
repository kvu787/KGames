// Tests the pointer, which is the interface's (input/events.rs): the mice's
// motion moves it, in GameInput's counts times MOUSE_SENSITIVITY, inside the
// frame, from the frame's middle, where it starts with the mice's first
// event. And the motion that tests and scripts make to point at a place,
// which lands on it exactly, and the pointer that follows Windows' cursor.
// And what a sprite has to be for the pointer to be drawn as it.

mod common;

use aseprite::Canvas;
use gui_2::input::events::{MOUSE_SENSITIVITY, motion_to, moved_pointer};
use gui_2::widgets::pointer::{PointerSprite, cursor_path};
use gui_2::{Context, Event, Headless, Input, Key, MouseButton, Point, Program, Size, Tree, Ui};

const SIZE: Size = Size::new(2560.0, 1440.0);
const MIDDLE: Point = Point::new(1280.0, 720.0);

fn new_input() -> Input {
    let mut input = Input::default();
    input.resize(SIZE);
    input
}

fn moved(x: f64, y: f64) -> Event {
    Event::MouseMoved { x, y }
}

// There's no pointer until the mice's first event, which starts it in the
// frame's middle, and it carries on from where it is after that.
#[test]
fn the_pointer_starts_in_the_middle_with_the_mice_s_first_event() {
    let mut input = new_input();
    input.begin(0.0, &[Event::KeyPressed(Key::A)]);
    assert_eq!(input.pointer, None);
    input.begin(0.0, &[moved(2.0, -1.0)]);
    assert_eq!(input.pointer, Some(Point::new(1280.0 + 1.6, 720.0 - 0.8)));
    input.begin(0.0, &[moved(40.0, 0.0)]);
    assert_eq!(input.pointer, Some(Point::new(1280.0 + 33.6, 720.0 - 0.8)));
    // A press is the mice's first event too, in the middle.
    for first in [Event::ButtonPressed(MouseButton::Left), Event::Wheel(Point::new(0.0, 1.0))] {
        let mut input = new_input();
        input.begin(0.0, &[first]);
        assert_eq!(input.pointer, Some(MIDDLE));
    }
}

// The pointer moves by the counts times MOUSE_SENSITIVITY, in parts of a
// pixel, worked out in f64.
#[test]
fn the_pointer_moves_by_the_counts_times_the_mouse_sensitivity() {
    assert_eq!(MOUSE_SENSITIVITY, 0.8);
    let mut input = new_input();
    input.begin(0.0, &[moved(0.0, 0.0), moved(1.0, 1.0)]);
    assert_eq!(input.pointer, Some(Point::new(1280.8, 720.8)));
    // The pointer is kept as f32s, so moves add up to within a rounding of
    // each.
    input.begin(0.0, &[moved(1.0, 1.0), moved(1.0, 1.0)]);
    let pointer = input.pointer.unwrap();
    assert!((pointer.x - 1282.4).abs() < 1e-3 && (pointer.y - 722.4).abs() < 1e-3, "{pointer:?}");
    // A step's motion says how far it went.
    input.begin(0.0, &[moved(-10.0, 5.0)]);
    assert_eq!(input.pointer_delta, Point::new(-8.0, 4.0));
}

// The pointer stays in the frame, as Windows' cursor, which the window keeps
// inside it, does: motion past an edge is lost, and motion back moves it off
// the edge at once. A smaller frame takes it in.
#[test]
fn the_pointer_stays_inside_the_frame() {
    let mut input = new_input();
    input.begin(0.0, &[moved(-5000.0, 5000.0)]);
    assert_eq!(input.pointer, Some(Point::new(0.0, 1439.0)));
    input.begin(0.0, &[moved(1.0, -1.0)]);
    assert_eq!(input.pointer, Some(Point::new(0.8, 1438.2)));
    input.begin(0.0, &[moved(5000.0, -5000.0)]);
    assert_eq!(input.pointer, Some(Point::new(2559.0, 0.0)));
    input.resize(Size::new(1000.0, 500.0));
    assert_eq!(input.pointer, Some(Point::new(999.0, 0.0)));
}

// A window places the pointer where Windows' cursor was, or in the middle, as
// it starts to keep the cursor, which starts the pointer too, and isn't
// motion: a step's delta is only
// its motion, before the placement and after it, so a drag or a camera that
// the pointer turns doesn't jump. A place outside the frame is its nearest
// point inside.
#[test]
fn a_placed_pointer_goes_there_without_moving() {
    let mut input = new_input();
    input.begin(0.0, &[Event::PointerPlaced(Point::new(300.0, 400.0))]);
    assert_eq!((input.pointer, input.pointer_delta), (Some(Point::new(300.0, 400.0)), Point::ZERO));
    input.begin(0.0, &[moved(10.0, 0.0)]);
    assert_eq!(input.pointer, Some(Point::new(308.0, 400.0)));
    input.begin(0.0, &[moved(5.0, 0.0), Event::PointerPlaced(Point::new(300.0, 400.0)), moved(10.0, -5.0)]);
    assert_eq!((input.pointer, input.pointer_delta), (Some(Point::new(308.0, 396.0)), Point::new(12.0, -4.0)));
    input.begin(0.0, &[Event::PointerPlaced(Point::new(5000.0, -20.0))]);
    assert_eq!((input.pointer, input.pointer_delta), (Some(Point::new(2559.0, 0.0)), Point::ZERO));
}

// A placement only moves the pointer, as motion does: it's in the step of the
// press after it, which lands where it put the pointer, and one after a
// frame's last press is a step of its own.
#[test]
fn a_placement_is_in_the_step_of_what_comes_after_it() {
    let mut input = new_input();
    let place = Event::PointerPlaced(Point::new(10.0, 20.0));
    let press = Event::ButtonPressed(MouseButton::Left);
    let events = [place.clone(), press.clone()];
    assert_eq!(input.steps(&events), vec![&events[..]]);
    let events = [press, place];
    assert_eq!(input.steps(&events), vec![&events[..1], &events[1..]]);
}

// The motion that a test or a script makes to point at a place lands on it
// exactly, wherever the pointer is, in pixels or parts of them, and a place
// outside the frame is as far as the pointer goes toward it.
#[test]
fn motion_to_a_place_lands_on_it_exactly() {
    let places = [Point::new(0.0, 0.0), Point::new(2559.0, 1439.0), Point::new(123.25, 456.75), Point::new(1279.5, 719.5), Point::new(0.1, 1438.9), Point::new(2000.3, 3.7)];
    let froms = [None, Some(MIDDLE), Some(Point::new(0.3, 0.7)), Some(Point::new(2558.9, 1.1))];
    for from in froms {
        for to in places {
            let Event::MouseMoved { x, y } = motion_to(from, to, SIZE) else {
                unreachable!()
            };
            assert_eq!(moved_pointer(from, x, y, SIZE), to, "from {from:?}");
        }
        let Event::MouseMoved { x, y } = motion_to(from, Point::new(-50.0, 2000.0), SIZE) else {
            unreachable!()
        };
        assert_eq!(moved_pointer(from, x, y, SIZE), Point::new(0.0, 1439.0));
    }
}

// A program that counts the presses on its button.
#[derive(Default)]
struct Pointing {
    clicks: u32,
}

impl Program for Pointing {
    type Message = ();

    fn title(&self) -> String {
        "Pointing".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {
        self.clicks += 1;
    }

    fn view(&self, _ui: &mut Ui) -> Tree<()> {
        let mut tree = Tree::new();
        tree.add("Button", gui_2::Rect::new(100.0, 100.0, 200.0, 32.0), common::Button::new("Button").on_press(()));
        tree
    }
}

// Headless points at places as a script does: its moves land exactly, one
// after another in a frame too, and a press goes where the pointer was as
// it went down.
#[test]
fn headless_moves_land_exactly() {
    let mut app = Headless::new(Pointing::default());
    assert_eq!(app.ui.pointer(), None);
    app.move_point(Point::new(123.25, 456.75));
    assert_eq!(app.pointer(), Point::new(123.25, 456.75));
    let button = app.target("Button").center();
    app.queue_move(button).queue(&[Event::ButtonPressed(MouseButton::Left)]).queue_move(Point::new(5.0, 900.0)).frame();
    assert_eq!(app.pointer(), Point::new(5.0, 900.0));
    assert_eq!(app.program.clicks, 1);
    app.release();
    app.click("Button");
    assert_eq!(app.program.clicks, 2);
}

// A placed pointer is on what's under it in the frame that places it, and a
// press after it in that frame lands where it put the pointer.
#[test]
fn a_placed_pointer_is_on_what_s_under_it_at_once() {
    let mut app = Headless::new(Pointing::default());
    app.frame();
    let button = app.target("Button").center();
    app.send(&[Event::PointerPlaced(button)]);
    assert_eq!((app.pointer(), app.ui.hovered_name()), (button, Some("Button")));
    app.send(&[Event::PointerPlaced(Point::new(5.0, 900.0)), Event::ButtonPressed(MouseButton::Left)]);
    assert_eq!((app.ui.hovered_name(), app.program.clicks), (None, 0));
    app.send(&[Event::ButtonReleased(MouseButton::Left), Event::PointerPlaced(button), Event::ButtonPressed(MouseButton::Left)]);
    assert_eq!(app.program.clicks, 1);
}

// In Windows' cursor mode, the pointer follows Windows' cursor, to where it
// went, which starts the pointer too, and which is motion, unlike a
// placement: a step's delta has it, so a drag or a camera that the pointer
// turns moves with Windows' cursor. A place outside the frame is its nearest
// point inside.
#[test]
fn a_pointer_that_follows_windows_cursor_moves_there() {
    let mut input = new_input();
    input.begin(0.0, &[Event::PointerMoved(Point::new(300.0, 400.0))]);
    assert_eq!((input.pointer, input.pointer_delta), (Some(Point::new(300.0, 400.0)), Point::ZERO));
    input.begin(0.0, &[Event::PointerMoved(Point::new(310.0, 395.0))]);
    assert_eq!((input.pointer, input.pointer_delta), (Some(Point::new(310.0, 395.0)), Point::new(10.0, -5.0)));
    input.begin(0.0, &[Event::PointerMoved(Point::new(320.0, 395.0)), Event::PointerPlaced(Point::new(100.0, 100.0)), Event::PointerMoved(Point::new(103.0, 104.0))]);
    assert_eq!((input.pointer, input.pointer_delta), (Some(Point::new(103.0, 104.0)), Point::new(13.0, 4.0)));
    input.begin(0.0, &[Event::PointerMoved(Point::new(5000.0, -20.0))]);
    assert_eq!(input.pointer, Some(Point::new(2559.0, 0.0)));
}

// Following Windows' cursor only moves the pointer, as motion does: it's in
// the step of the press after it, which lands where it took the pointer.
#[test]
fn a_pointer_that_follows_windows_cursor_is_on_what_s_under_it_at_once() {
    let mut app = Headless::new(Pointing::default());
    app.frame();
    let button = app.target("Button").center();
    app.send(&[Event::PointerMoved(button)]);
    assert_eq!((app.pointer(), app.ui.hovered_name()), (button, Some("Button")));
    app.send(&[Event::PointerMoved(Point::new(5.0, 900.0)), Event::ButtonPressed(MouseButton::Left)]);
    assert_eq!((app.ui.hovered_name(), app.program.clicks), (None, 0));
    app.send(&[Event::ButtonReleased(MouseButton::Left), Event::PointerMoved(button), Event::ButtonPressed(MouseButton::Left)]);
    assert_eq!(app.program.clicks, 1);
    let events = [Event::PointerMoved(button), Event::ButtonPressed(MouseButton::Left), Event::PointerMoved(MIDDLE)];
    assert_eq!(Input::default().steps(&events), vec![&events[..2], &events[2..]]);
}

// The pointer that every program draws, from cursor.aseprite.
#[test]
fn cursor_aseprite_draws_a_pointer() {
    PointerSprite::load(&cursor_path()).unwrap();
}

// A sprite has to draw something, and nothing that the interface draws is
// blended, so each of its pixels has to be opaque or transparent.
#[test]
fn a_sprite_that_can_t_be_the_pointer_says_why() {
    let mut canvas = Canvas::new(3, 2);
    assert_eq!(PointerSprite::from_canvas(&canvas).unwrap_err(), "Every pixel is transparent.");
    canvas.pixels[0] = [0, 0, 0, 255];
    PointerSprite::from_canvas(&canvas).unwrap();
    canvas.pixels[5] = [255, 255, 255, 128];
    assert_eq!(
        PointerSprite::from_canvas(&canvas).unwrap_err(),
        "The pixel at x = 2, y = 1 is neither opaque nor transparent: its alpha is 128."
    );
}
