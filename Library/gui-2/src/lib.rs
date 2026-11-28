// KGames' second user interface library, for Win32 and Direct3D 12:
// Library/gui-1's machinery, with far fewer widgets, in the exact pixel
// style that its gui.aseprite draws, in which
// everything is whole pixels of the screen, in one pixel font, black and
// white, with nothing antialiased, filtered or blended across pixels' edges,
// but for the pointer, which is anywhere between them. See README.md.
//
// - application: what a program is, its settings, the main loop, and its
//   PerfBar's stats.
// - platform: the window, Windows' cursor, the clock, and GameInput's
//   devices.
// - input: keys, buttons and the gamepad, and a frame's input from GameInput,
//   in steps.
// - design: the black and white themes, and the spacing that every size
//   comes from.
// - drawing: geometry, the pixel font's text, the painter of whole pixels,
//   and the GPU renderer.
// - core: a frame, in steps: the view's tree, its widgets' targets, each
//   step's input on the tree the step before left, the messages, focus and
//   popups.
// - widgets: the PerfBar, cards, text, a test program's card, and the
//   pointer.
// - testing: scripts, and running a program without a window.

mod application {
    pub mod performance;
    pub mod program;
    pub mod run;
    pub mod settings;
}

mod platform {
    pub mod clock;
    pub mod cursor;
    pub mod input_devices;
    pub mod window;
}

pub mod input {
    pub mod devices;
    pub mod events;
    pub mod reader;
    pub mod typing;
}

pub mod design {
    pub mod theme;
    pub mod tokens;
}

pub mod drawing {
    pub mod geometry;
    pub mod hashing;
    pub mod painter;
    pub mod renderer;
    pub mod text;
}

mod core {
    pub mod interaction;
    pub mod interface;
    pub mod tree;
}

pub mod widgets {
    pub mod card;
    pub mod info_card;
    pub mod pointer;
    pub mod shell;
    pub mod text;
}

// The pixel font, which every program's text is in, and PixelFontTester
// shows at any size.
pub mod font;

pub mod testing {
    mod gestures;
    pub mod headless;
    pub mod script;
}

// The spacing that every size comes from.
pub use design::tokens;
// The clock that input, frames and the screen's flips are timed on, and the
// stats with the input latency that every program's PerfBar shows.
pub use application::performance;
pub use platform::clock;

pub use application::program::{Arguments, Notice, Options, Program, Severity, Startup};
pub use application::run::{run, state};
pub use application::settings::{CommonSettings, Settings};
pub use core::interaction::{ControlState, Cursor, Hit, Id, Interaction, Part, Sense, Target, Wheel, id};
pub use core::interface::{Context, Environment, FramePhases, FrameStats, Interface, Ui};
pub use core::tree::{Dispatch, Draw, Element, Look, Parts, Tree, Widget};
pub use design::theme::{Theme, ThemeKind};
pub use drawing::geometry::{Color, Insets, Point, Rect, Size};
pub use drawing::painter::{DrawList, Layer, Painter, PixelRect, Quad};
pub use drawing::renderer::Renderer;
pub use drawing::text::Fonts;
pub use input::devices::{Gamepad, GamepadButtons, Key, Modifiers, MouseButton, Shortcut};
pub use input::events::{Event, FrameInput, Input};
pub use platform::cursor::{ClipHolder, CursorAction, CursorFacts, CursorKeeper, CursorMode, clip_holder, on_screens};
pub use platform::input_devices::{Device, Devices, Reading, Stream, Walked, Walker};
pub use platform::window::{CursorMove, FocusChange, Window};
pub use testing::headless::Headless;
pub use testing::script::{Script, ScriptRunner};
pub use widgets::card::Card;
pub use widgets::info_card::InfoCard;
pub use widgets::shell::unsupported_setup;
pub use widgets::text::Text;

// The crates that programs use with the interface, so that they share them.
pub use game_input;
pub use game_input_raw;
pub use graphics;
pub use json;
