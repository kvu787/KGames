// Keys, and the presses that keyboards' readings make of them.
//
// GameInput's input is readings, not presses: each keyboard reading is the
// keys that one keyboard holds, with the time that it came (keyboards.rs).
// The reader takes a frame's readings in the stream's order, which is the
// order the input happened in, and a key is pressed when a reading holds it
// and no keyboard held it before. Shift, Ctrl and Alt are the same keys on
// the left and the right. A held key doesn't repeat: GameInput's readings
// don't, and the reader doesn't make repeats of its own.
//
// Input counts only while the window has focus. GameInput gives none without
// it, as the library leaves its background input off, and doesn't report
// keys held from before focus came. As focus goes, the reader lets go of
// every key, without a word to the program, in case GameInput's reading at
// rest, which it gives each device as focus goes, was lost, so that nothing
// stays held. A focus change goes among the frame's readings before the
// first one that's later, and a reading from before the window got focus
// doesn't count, whenever it comes.
//
// Ctrl+Shift+Alt+F12 and Ctrl+Shift+Alt+F11 are the platform's, and never
// reach the program: F12's press while Ctrl, Shift and Alt are held quits,
// and nothing in the frame after it happens, and F11's would switch the
// cursor's mode, which gui-2 doesn't have yet. F12 and F11 alone, or with
// fewer of them, are keys like any other.

// A key, by its Windows virtual-key code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(pub u8);

impl Key {
    pub const BACKSPACE: Key = Key(0x08);
    pub const TAB: Key = Key(0x09);
    pub const ENTER: Key = Key(0x0D);
    pub const SHIFT: Key = Key(0x10);
    pub const CONTROL: Key = Key(0x11);
    pub const ALT: Key = Key(0x12);
    pub const ESCAPE: Key = Key(0x1B);
    pub const SPACE: Key = Key(0x20);
    pub const LEFT: Key = Key(0x25);
    pub const UP: Key = Key(0x26);
    pub const RIGHT: Key = Key(0x27);
    pub const DOWN: Key = Key(0x28);
    pub const S: Key = Key(b'S');
    pub const F1: Key = Key(0x70);
    pub const F2: Key = Key(0x71);
    pub const F9: Key = Key(0x78);
    pub const F10: Key = Key(0x79);
    pub const F11: Key = Key(0x7A);
    pub const F12: Key = Key(0x7B);
    pub const LEFT_SHIFT: Key = Key(0xA0);
    pub const RIGHT_SHIFT: Key = Key(0xA1);
    pub const LEFT_CONTROL: Key = Key(0xA2);
    pub const RIGHT_CONTROL: Key = Key(0xA3);
    pub const LEFT_ALT: Key = Key(0xA4);
    pub const RIGHT_ALT: Key = Key(0xA5);

    // A letter's or a digit's key, like Key::character(b'A'): its code is
    // its capital's or its digit's ASCII.
    pub const fn character(character: u8) -> Key {
        Key(character.to_ascii_uppercase())
    }

    // Shift, Ctrl and Alt on the left or the right as the same key.
    pub fn merged(self) -> Key {
        match self {
            Key::LEFT_SHIFT | Key::RIGHT_SHIFT => Key::SHIFT,
            Key::LEFT_CONTROL | Key::RIGHT_CONTROL => Key::CONTROL,
            Key::LEFT_ALT | Key::RIGHT_ALT => Key::ALT,
            key => key,
        }
    }

    fn is_modifier(self) -> bool {
        matches!(self, Key::SHIFT | Key::CONTROL | Key::ALT)
    }
}

// Shift, Ctrl and Alt, as they're held when a key is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Modifiers {
    pub const NONE: Modifiers = Modifiers {
        control: false,
        shift: false,
        alt: false,
    };
    pub const ALL: Modifiers = Modifiers {
        control: true,
        shift: true,
        alt: true,
    };
}

// A key pressed, with the modifiers held as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub key: Key,
    pub modifiers: Modifiers,
}

impl Press {
    pub fn new(key: Key, modifiers: Modifiers) -> Press {
        Press { key, modifiers }
    }
}

// Ctrl+Shift+Alt+F12, which quits at once, and Ctrl+Shift+Alt+F11.
pub const QUIT: Press = Press { key: Key::F12, modifiers: Modifiers::ALL };
pub const TOGGLE_CURSOR: Press = Press { key: Key::F11, modifiers: Modifiers::ALL };

// One keyboard's reading: the keys it holds, when GameInput got it, as the
// performance counter's ticks, and which keyboard it's of, if GameInput says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardReading {
    pub time: i64,
    pub device: Option<usize>,
    pub keys: Vec<Key>,
}

// The window got focus, or lost it, at a time on the performance counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusChange {
    pub time: i64,
    pub gained: bool,
}

// What a frame's readings made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeysRead {
    // The keys pressed, in the order they were, but the platform's own.
    pub presses: Vec<Press>,
    // Whether Ctrl+Shift+Alt+F12 was pressed, which quits: the presses are
    // those that came before it.
    pub quit: bool,
    // The time of the newest reading that the frame took with focus, as the
    // counter's ticks, if it took any: where its input latency starts.
    pub input_time: Option<i64>,
}

pub struct KeyReader {
    focused: bool,
    // When the window last got focus, as the counter's ticks.
    focus_time: i64,
    // Each keyboard's held keys, merged.
    keyboards: Vec<(Option<usize>, Vec<Key>)>,
    // The keys that any keyboard holds.
    down: [bool; 256],
}

impl Default for KeyReader {
    fn default() -> Self {
        KeyReader::new()
    }
}

impl KeyReader {
    // Without focus, until the window says that it has it.
    pub fn new() -> KeyReader {
        KeyReader {
            focused: false,
            focus_time: i64::MIN,
            keyboards: Vec::new(),
            down: [false; 256],
        }
    }

    pub fn focused(&self) -> bool {
        self.focused
    }

    // A frame's readings, in the stream's order, and the window's focus
    // changes since the last frame, oldest first.
    pub fn read(&mut self, readings: &[KeyboardReading], focus_changes: &[FocusChange]) -> KeysRead {
        let mut read = KeysRead::default();
        let mut changes = focus_changes.iter().peekable();
        for reading in readings {
            while let Some(change) = changes.next_if(|change| change.time < reading.time) {
                self.focus_change(*change);
            }
            if read.quit {
                continue;
            }
            self.reading(reading, &mut read);
        }
        for change in changes {
            self.focus_change(*change);
        }
        read
    }

    fn focus_change(&mut self, change: FocusChange) {
        if change.gained {
            if !self.focused {
                self.focused = true;
                self.focus_time = change.time;
            }
        } else {
            self.focused = false;
            self.keyboards.clear();
            self.down = [false; 256];
        }
    }

    fn reading(&mut self, reading: &KeyboardReading, read: &mut KeysRead) {
        if !self.focused || reading.time < self.focus_time {
            return;
        }
        read.input_time = Some(read.input_time.map_or(reading.time, |newest| newest.max(reading.time)));
        let keys: Vec<Key> = reading.keys.iter().map(|key| key.merged()).collect();
        match self.keyboards.iter_mut().find(|(device, _)| *device == reading.device) {
            Some((_, held)) => *held = keys,
            None => self.keyboards.push((reading.device, keys)),
        }
        let mut now = [false; 256];
        for (_, held) in &self.keyboards {
            for key in held {
                now[usize::from(key.0)] = true;
            }
        }
        // Shift, Ctrl and Alt first, so that a Ctrl+S that one reading has
        // is that, and not an S. Each press has the modifiers held before
        // it: a modifier's own press doesn't have itself.
        let modifiers = [Key::SHIFT, Key::CONTROL, Key::ALT];
        let others = (0..=255u8).map(Key).filter(|key| !key.is_modifier());
        for key in modifiers.into_iter().chain(others) {
            let code = usize::from(key.0);
            let pressed = now[code] && !self.down[code];
            let held = self.modifiers();
            self.down[code] = now[code];
            if !pressed || read.quit {
                continue;
            }
            let press = Press::new(key, held);
            if press == QUIT {
                read.quit = true;
            } else if press != TOGGLE_CURSOR {
                read.presses.push(press);
            }
        }
    }

    // Shift, Ctrl and Alt as they're held now.
    fn modifiers(&self) -> Modifiers {
        let held = |key: Key| self.down[usize::from(key.0)];
        Modifiers {
            control: held(Key::CONTROL),
            shift: held(Key::SHIFT),
            alt: held(Key::ALT),
        }
    }
}
