// What keyboards' readings make: presses, with the modifiers held as each
// key went down, in the order of the stream, only with focus, the
// platform's shortcuts, and where the frame's input latency starts. The
// readings and focus changes are made up, on the counter's clock.

use gui_2::keys::{FocusChange, KeyReader, KeyboardReading, KeysRead};
use gui_2::{Key, Modifiers, Press};

const KEYBOARD: Option<usize> = Some(1);
const OTHER_KEYBOARD: Option<usize> = Some(2);

fn reading(time: i64, keys: &[Key]) -> KeyboardReading {
    KeyboardReading {
        time,
        device: KEYBOARD,
        keys: keys.to_vec(),
    }
}

fn gained(time: i64) -> FocusChange {
    FocusChange { time, gained: true }
}

fn lost(time: i64) -> FocusChange {
    FocusChange { time, gained: false }
}

// A reader whose window got focus at time 0.
fn focused() -> KeyReader {
    let mut reader = KeyReader::new();
    reader.read(&[], &[gained(0)]);
    reader
}

fn press(key: Key) -> Press {
    Press::new(key, Modifiers::NONE)
}

const CONTROL: Modifiers = Modifiers {
    control: true,
    shift: false,
    alt: false,
};

#[test]
fn a_key_is_pressed_when_a_reading_holds_it_and_not_again_while_it_s_held() {
    let mut reader = focused();
    let read = reader.read(&[reading(10, &[Key::S]), reading(20, &[Key::S]), reading(30, &[])], &[]);
    assert_eq!(read.presses, [press(Key::S)]);
    // Let go of, and pressed again: a second press.
    let read = reader.read(&[reading(40, &[Key::S])], &[]);
    assert_eq!(read.presses, [press(Key::S)]);
}

#[test]
fn every_press_in_a_frame_counts_in_the_order_it_happened() {
    let mut reader = focused();
    let s = Key::S;
    let a = Key::character(b'a');
    let read = reader.read(&[reading(10, &[s]), reading(11, &[]), reading(12, &[a]), reading(13, &[]), reading(14, &[s])], &[]);
    assert_eq!(read.presses, [press(s), press(a), press(s)]);
}

// A Ctrl+S that one reading has is Ctrl, then S with Ctrl held, and left and
// right Ctrl are the same Ctrl.
#[test]
fn modifiers_go_down_first_and_are_the_same_on_either_side() {
    let mut reader = focused();
    let read = reader.read(&[reading(10, &[Key::S, Key::RIGHT_CONTROL])], &[]);
    assert_eq!(read.presses, [press(Key::CONTROL), Press::new(Key::S, CONTROL)]);
    // Holding the other Ctrl too, then letting the first go, isn't a press.
    let read = reader.read(&[reading(20, &[Key::LEFT_CONTROL, Key::RIGHT_CONTROL]), reading(30, &[Key::LEFT_CONTROL])], &[]);
    assert_eq!(read.presses, []);
}

// A key that two keyboards hold is down until both let it go.
#[test]
fn a_key_is_held_while_any_keyboard_holds_it() {
    let mut reader = focused();
    let other = |time, keys: &[Key]| KeyboardReading {
        time,
        device: OTHER_KEYBOARD,
        keys: keys.to_vec(),
    };
    let read = reader.read(&[reading(10, &[Key::S]), other(11, &[Key::S]), reading(12, &[]), other(13, &[Key::S])], &[]);
    assert_eq!(read.presses, [press(Key::S)]);
    let read = reader.read(&[other(20, &[]), reading(21, &[Key::S])], &[]);
    assert_eq!(read.presses, [press(Key::S)]);
}

#[test]
fn nothing_counts_without_focus() {
    let mut reader = KeyReader::new();
    let read = reader.read(&[reading(10, &[Key::S])], &[]);
    assert_eq!(read, KeysRead::default());
    // A reading from before focus came doesn't count, though it comes in the
    // frame that gets focus.
    let read = reader.read(&[reading(15, &[]), reading(18, &[Key::S])], &[gained(20)]);
    assert_eq!(read, KeysRead::default());
    let read = reader.read(&[reading(25, &[]), reading(30, &[Key::S])], &[]);
    assert_eq!(read.presses, [press(Key::S)]);
    assert_eq!(read.input_time, Some(30));
}

// As focus goes, every key is let go of, so a key held across it is pressed
// again once focus is back and a reading holds it.
#[test]
fn losing_focus_lets_go_of_every_key() {
    let mut reader = focused();
    reader.read(&[reading(10, &[Key::S])], &[]);
    // Pressed before focus went, in the same frame: it counts.
    let read = reader.read(&[reading(20, &[Key::S, Key::F2]), reading(40, &[Key::S, Key::F2, Key::F1])], &[lost(30)]);
    assert_eq!(read.presses, [press(Key::F2)]);
    assert!(!reader.focused());
    let read = reader.read(&[reading(60, &[Key::S])], &[gained(50)]);
    assert_eq!(read.presses, [press(Key::S)]);
}

// Ctrl+Shift+Alt+F12 quits, and nothing after it in the frame happens, and
// Ctrl+Shift+Alt+F11 never reaches the program. Each alone is a key.
#[test]
fn the_platform_s_shortcuts_never_reach_the_program() {
    let all = [Key::LEFT_CONTROL, Key::LEFT_SHIFT, Key::RIGHT_ALT];
    let with = |key: Key| [&all[..], &[key]].concat();
    let mut reader = focused();
    let read = reader.read(&[reading(10, &with(Key::F11)), reading(11, &all), reading(12, &[])], &[]);
    assert!(!read.quit);
    assert!(!read.presses.iter().any(|press| press.key == Key::F11), "{:?}", read.presses);

    let read = reader.read(&[reading(20, &[Key::F12]), reading(21, &[]), reading(22, &[Key::S])], &[]);
    assert!(!read.quit);
    assert_eq!(read.presses, [press(Key::F12), press(Key::S)]);

    let read = reader.read(&[reading(30, &all), reading(31, &with(Key::F12)), reading(32, &[Key::character(b'a')])], &[]);
    assert!(read.quit);
    assert!(!read.presses.iter().any(|press| press.key == Key::F12 || press.key == Key::character(b'A')), "{:?}", read.presses);
}

// The input latency starts at the newest reading that the frame took.
#[test]
fn the_input_time_is_the_newest_reading_s() {
    let mut reader = focused();
    assert_eq!(reader.read(&[], &[]).input_time, None);
    let read = reader.read(&[reading(30, &[Key::S]), reading(20, &[])], &[]);
    assert_eq!(read.input_time, Some(30));
}
