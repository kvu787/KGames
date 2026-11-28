// KGames' second user interface library, for Win32 and Direct3D 12, in the
// exact pixel style that gui.aseprite in Program/pixel-font-tester draws:
// everything is whole pixels of the screen, in one pixel font, black and
// white, with nothing antialiased or filtered. It's the start of a rewrite of
// Library/gui-1, and so far it has the PerfBar, the pixel font, and a card of
// text. See README.md.
//
// - font, pixels, renderer: the pixel font, the quads of whole pixels that
//   the interface is made of, and the GPU renderer that draws them.
// - layout, theme: the spacing that every size comes from, and the colors.
// - perf_bar, performance, clock: the PerfBar, and what it measures.
// - card: a card of text.
// - keys, keyboards: keys and their presses, from GameInput's keyboards.
// - window, arguments, interface, run: the window, the command line, what a
//   program is, and the main loop.

pub mod arguments;
pub mod card;
pub mod clock;
pub mod font;
pub mod interface;
pub mod keyboards;
pub mod keys;
pub mod layout;
pub mod perf_bar;
pub mod performance;
pub mod pixels;
pub mod renderer;
pub mod run;
pub mod theme;
pub mod window;

pub use card::Card;
pub use font::Font;
pub use interface::{Environment, FrameInput, Interface, Program, Ui};
pub use keys::{Key, Modifiers, Press};
pub use pixels::{Color, Pixels, Rect};
pub use run::run;
pub use theme::Theme;

// The crate that programs draw with, so that they share it.
pub use graphics;
