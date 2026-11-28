// Tests that a frame's input applies in the order it happened, each event on
// the state that the events before it left, as a Win32 window's messages do:
// clicks, shortcuts and the modifiers held as their key went down, a gamepad
// button tapped within a frame, and the frame's time, which passes once,
// after its events, in its last step. Each test puts all of its input in one
// frame, and checks everything it caused on that frame. gui-1's tests of the
// order of typing, menus and dialogs are gui-1's, as gui-2 has none of them
// yet.

mod common;

use common::Button;
use gui_2::{Context, Event, FrameInput, Gamepad, GamepadButtons, Headless, Key, Modifiers, MouseButton, Point, Program, Rect, Tree, Ui};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Add,
    Undo,
    Jump,
    Tick(f32, f64, bool),
    // Sends itself, without end.
    Echo,
}

#[derive(Default)]
struct Order {
    clicks: u32,
    undos: u32,
    jumps: u32,
    // Each step's time since the step before, its time, and whether it was
    // its frame's last, as `input` saw them.
    ticks: Vec<(f32, f64, bool)>,
}

impl Program for Order {
    type Message = Msg;

    fn title(&self) -> String {
        "Order".to_string()
    }

    fn input(&self, ui: &Ui) -> Vec<Msg> {
        let mut messages = Vec::new();
        if ui.shortcut(Modifiers::CONTROL, Key::Z) {
            messages.push(Msg::Undo);
        }
        if ui.input().gamepad_pressed(GamepadButtons::A) {
            messages.push(Msg::Jump);
        }
        messages.push(Msg::Tick(ui.delta(), ui.time(), ui.last_step()));
        messages
    }

    fn update(&mut self, message: Msg, ui: &mut Context<Msg>) {
        match message {
            Msg::Add => self.clicks += 1,
            Msg::Undo => self.undos += 1,
            Msg::Jump => self.jumps += 1,
            Msg::Tick(delta, time, last) => self.ticks.push((delta, time, last)),
            Msg::Echo => ui.send(Msg::Echo),
        }
    }

    fn view(&self, ui: &mut Ui) -> Tree<Msg> {
        let mut tree = Tree::new();
        let top = ui.content_top();
        tree.add("Add", Rect::new(10.0, top + 10.0, 100.0, 32.0), Button::new("Add").on_press(Msg::Add));
        tree
    }
}

// Where nothing is.
const AWAY: Point = Point::new(5.0, 900.0);

fn press(key: Key) -> Event {
    Event::KeyPressed(key)
}

// Queues a click at the point, for the next frame.
fn click_at(app: &mut Headless<Order>, point: Point) {
    app.queue_move(point).queue(&[Event::ButtonPressed(MouseButton::Left), Event::ButtonReleased(MouseButton::Left)]);
}

// Two clicks on a button in one frame press it twice: an intent that comes
// twice applies twice, and never collapses into one.
#[test]
fn two_clicks_in_one_frame_are_two_presses() {
    let mut app = Headless::new(Order::default());
    let add = app.target("Add").center();
    click_at(&mut app, add);
    app.send(&[Event::ButtonPressed(MouseButton::Left), Event::ButtonReleased(MouseButton::Left)]);
    assert_eq!(app.program.clicks, 2);
}

// A press lands where the pointer was as the button went down, not where it
// went after, in the same frame.
#[test]
fn a_press_lands_where_the_pointer_was_as_it_went_down() {
    let mut app = Headless::new(Order::default());
    let add = app.target("Add").center();
    app.queue_move(add).queue(&[Event::ButtonPressed(MouseButton::Left)]).queue_move(AWAY).frame();
    assert_eq!(app.program.clicks, 1);
    assert_eq!(app.pointer(), AWAY);
    app.release();
    assert_eq!(app.program.clicks, 1);
}

// A shortcut is its key's press with the modifiers held as the key went down,
// whatever's let go of later in the frame, and two of its presses in a frame
// are two.
#[test]
fn a_shortcut_sees_the_modifiers_held_as_its_key_went_down() {
    let mut app = Headless::new(Order::default());
    app.send(&[press(Key::CONTROL), press(Key::Z), Event::KeyReleased(Key::CONTROL), Event::KeyReleased(Key::Z)]);
    assert_eq!(app.program.undos, 1, "Ctrl was held as Z went down");
    app.send(&[press(Key::Z), press(Key::CONTROL), Event::KeyReleased(Key::Z), Event::KeyReleased(Key::CONTROL)]);
    assert_eq!(app.program.undos, 1, "Ctrl went down after Z");
    app.send(&[press(Key::CONTROL), press(Key::Z), Event::KeyReleased(Key::Z), press(Key::Z), Event::KeyReleased(Key::Z), Event::KeyReleased(Key::CONTROL)]);
    assert_eq!(app.program.undos, 3, "two presses of Ctrl+Z");
}

// A gamepad button pressed and let go of within one frame is a press.
#[test]
fn a_gamepad_button_tapped_within_a_frame_is_pressed() {
    let mut app = Headless::new(Order::default());
    let holding_a = Gamepad {
        connected: true,
        buttons: GamepadButtons(GamepadButtons::A),
        ..Gamepad::default()
    };
    app.send(&[Event::Gamepad(holding_a), Event::Gamepad(Gamepad::default())]);
    assert_eq!(app.program.jumps, 1);
    assert!(!app.ui.gamepad().buttons.contains(GamepadButtons::A));
}

// Every step of a frame sees the frame's time, so that an event's time
// doesn't hang on what follows it in the frame, and the frame's delta comes
// in its last step, after its events, and 0 in the steps before it, so that
// a simulation that `input` ticks moves once a frame, by the frame's time.
// `last_step` says which step is the last, for what a program does once a
// frame.
#[test]
fn a_frame_s_time_passes_once_after_its_events() {
    let mut app = Headless::new(Order::default());
    let before = app.time();
    app.program.ticks.clear();
    app.send(&[press(Key::Q), Event::KeyReleased(Key::Q), press(Key::W)]);
    let now = app.time();
    assert_eq!(app.program.ticks, [(0.0, now, false), (0.0, now, false), ((now - before) as f32, now, true)]);
    // A frame of one step: its time passes in it.
    app.program.ticks.clear();
    app.frame();
    assert_eq!(app.program.ticks, [((app.time() - now) as f32, app.time(), true)]);
}

// A frame's input is its delta and its events: the frame's last step has its
// delta, whatever it is, like at 100 frames a second or after a long frame,
// and the frame's time is the deltas added up. A frame of no time has a
// delta of 0.
#[test]
fn a_frame_s_time_is_its_delta_added_to_the_frames_before() {
    let mut app = Headless::new(Order::default());
    let before = app.time();
    for delta in [0.01, 0.01, 0.023, 0.0, 0.25] {
        app.program.ticks.clear();
        app.frame_input(FrameInput { delta, events: vec![press(Key::Q)] });
        let ticks = &app.program.ticks;
        assert_eq!(ticks.last(), Some(&(delta as f32, app.time(), true)), "{delta}");
        assert!(ticks[..ticks.len() - 1].iter().all(|(tick, _, last)| *tick == 0.0 && !last), "{delta}");
    }
    assert!((app.time() - before - 0.293).abs() < 1e-12, "{}", app.time() - before);
}

// A frame can have any number of steps, like a burst of wheel readings after
// a long stall, each with its own messages, which all settle: the frame
// applies them all. Only a chain of messages that never ends, in one step,
// stops the program.
#[test]
fn a_frame_of_many_steps_applies_all_their_messages() {
    let mut app = Headless::new(Order::default());
    app.program.ticks.clear();
    app.send(&vec![Event::KeyReleased(Key::Q); 10_001]);
    assert_eq!(app.program.ticks.len(), 10_001);
}

#[test]
#[should_panic(expected = "messages without end")]
fn a_chain_of_messages_that_never_ends_stops_the_program() {
    let mut app = Headless::new(Order::default());
    app.send_message(Msg::Echo);
}
