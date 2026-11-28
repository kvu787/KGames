// KGames' second user interface library, for Win32 and Direct3D 12, in the
// exact pixel style that gui.aseprite in Program/pixel-font-tester draws:
// everything is whole pixels of the screen, in one pixel font, black and
// white, with nothing antialiased or filtered. It's the start of a rewrite of
// Library/gui-1, and so far it has the pixel font. See README.md.

pub mod font;

pub use font::Font;
