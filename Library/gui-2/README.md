# Gui2

KGames' second user interface library, for Win32 and Direct3D 12, in the exact pixel style that
[gui.aseprite](../../Program/pixel-font-tester/gui.aseprite) draws: everything is whole pixels of
the screen, in one pixel font, pure black and white, with nothing antialiased, filtered or blended
across pixels' edges. It's the start of a rewrite of [Library/gui-1](../gui-1/README.md), and so far
it has the [PerfBar](#perfbar), the [pixel font](#the-pixel-font), and a [card](#cards) of text,
which [SpinningCarTest2](../../Program/spinning-car-test-2/README.md) shows.

Like gui-1, it owns the window, reads the input, with GameInput, and runs the main loop, for the
lowest input latency: each frame reads the newest input once the GPU and DXGI can take a frame,
hands it to the program, draws the frame and presents it, so everything that a frame's input causes
is in that frame.

## A program

```rust
use gui_2::graphics::{Frame, Gpu};
use gui_2::{FrameInput, Key, Program, Ui};

struct Counter {
    presses: usize,
}

impl Program for Counter {
    fn title(&self) -> String {
        "Counter".to_string()
    }

    fn prepare(&mut self, _gpu: &mut Gpu) -> windows_core::Result<()> {
        Ok(())
    }

    // Everything that the frame's input causes happens here.
    fn update(&mut self, input: &FrameInput) {
        self.presses += input.pressed(Key::SPACE);
    }

    // The frame is the theme's background already. A 3D view draws into
    // `frame`, and the interface goes into `ui.pixels`, which the library
    // draws over it, then the PerfBar over the top.
    fn render(&mut self, _gpu: &mut Gpu, _frame: &Frame, ui: &mut Ui) -> windows_core::Result<()> {
        ui.bottom_left_card(&[format!("Space = {}", self.presses)]);
        Ok(())
    }
}

fn main() -> std::process::ExitCode {
    gui_2::run("Counter", || Ok(Counter { presses: 0 }))
}
```

`update` doesn't run in a frame that shows what's wrong with the [window setup](#window-setup)
instead of the program. `input.time` is the seconds since the program started, as the frame read
its input.

## Layout

Everything is laid out in the screen's pixels, as gui.aseprite draws it (`src/layout.rs`):

| Between                                                        | Pixels |
| -------------------------------------------------------------- | ------ |
| Characters                                                     | 1      |
| Lines of text                                                  | 1      |
| Everything else: text and the edges of what it's in, widgets,  | 2      |
| and widgets and the window's edges                             |        |

Lines, like the PerfBar's divider and a card's border, are a pixel thick. Text is the font at its own
size. So every size comes from the font's glyphs and these, and follows the font if its glyphs
change size: with 6 × 13 glyphs, characters are 7 pixels apart, and lines 14.

## Window setup

Programs support the one setup that every KGames program supports: borderless fullscreen on a
2560 × 1440 display at 100% scale. In any other, the window shows what's wrong, in the pixel font,
under the PerfBar, instead of the program, and checks again whenever the window moves or changes
size, or the displays, their scale or Windows' settings change.

The top of every program's window is the library's: the PerfBar, and the line under it, 18 pixels
with the font's 13-pixel glyphs. The program has the rest, from `ui.content_top`. A 3D view may still
fill the window, under the PerfBar.

## PerfBar

Every program's window shows its performance along its top, exactly as gui.aseprite draws it
(`src/perf_bar.rs`, which `src/performance.rs` measures for, as gui-1's PerfBar does): one line of
text 2 pixels inside a bar, with a line a pixel tall under it, across the window. Its sections go
one after another from its left, a `|` between each two, each `<label> = <value>`, with the value
padded on its left to the width of its longest:

```text
FPS = 9999.99 | Input latency = 9999.999 ms | Lookback = 99.9 s | Mode = Composed GPU copy | Flip = at refresh | VSync = off
```

| Stat            | Its widest value    | What it is                                                         |
| --------------- | ------------------- | ------------------------------------------------------------------ |
| `FPS`           | `9999.99`           | Frames a second that the main loop draws                           |
| `Input latency` | `9999.999`, then ms | The input latency's mean, from GameInput's readings to the screen  |
| `Lookback`      | `99.9`, then s      | How many seconds back the stats look, 1                            |
| `Mode`          | `Composed GPU copy` | How frames reach the screen, one of PresentTiming's present modes  |
| `Flip`          | `at refresh`        | `immediate` if the display took the newest frame at once, or       |
|                 |                     | `at refresh` at its next refresh                                   |
| `VSync`         | `off`               | Whether frames wait for vertical sync, `on` or `off`. `F10`        |
|                 |                     | switches it                                                        |

So every label and value stays in the same columns whatever the stats are. A number that isn't
known yet, like the input latency's before the first present, is a dash where its last digit goes,
and one too wide for its field fills it with `#`. Without input latency, the bar says why at its
end, after `VSync`, as in `| Input latency = none without input`, so that the stats before it stay
in place when it comes and goes. It changes what it says 10 times a second, but `VSync` on the
frame that `F10` switches it.

The bar's right end is the place of the window's icons, for its cursor mode, vertical sync and
closing, as gui.aseprite draws them: three squares as tall as the text, 2 pixels apart, the last 2
pixels from the window's right edge. gui-2 doesn't draw them yet. The text stops 2 pixels before
them, at the last whole character that fits, 358 of them with 6-pixel glyphs: what doesn't fit
isn't drawn, and no character is cut.

The input latency is measured as gui-1's is, from when GameInput got the newest keyboard reading
that a frame took to when the display took that frame, which
[Library/present-timing](../present-timing/README.md) reads from Windows' own events, as PresentMon
does. [gui-1's README](../gui-1/README.md#perfbar) says how, and what it leaves out. With only
keyboards read so far, it's measured over frames that took a key's press or release.

## Cards

A card (`src/card.rs`) is lines of text in a box with a border a pixel thick in the text's color, on
the theme's background, with its lines 2 pixels inside the border, 1 pixel apart. It's as big as its
text, so its text is never cut. `ui.bottom_left_card` puts one in the bottom left corner of the
window, 2 pixels from its edges.

## Themes

`F9` switches between the light theme, black on white, and the dark one, white on black, on the
frame that presses it. Programs start in the light theme, or as `--theme` says.

## Input

Input is GameInput's keyboards (`src/keyboards.rs`), read once a frame, right before the frame, and
turned into presses (`src/keys.rs`): a key is pressed when a reading holds it and no keyboard held
it before. Each press has the modifiers that were held before it, and Shift, Ctrl and Alt are the
same keys on the left and the right. A held key doesn't repeat. Input counts only while the window
has focus, and as focus goes, every key is let go of.

The library's keys never reach the program: `F9` and `F10`, `Ctrl + Shift + Alt + F12`, which quits
at once, and `Ctrl + Shift + Alt + F11`, which gui-1 switches the cursor with, and gui-2, which has
no cursor of its own yet, ignores. The taskbar's Close quits at once too.

## The pixel font

The font is what [Font/Glyphs.aseprite](Font/Glyphs.aseprite) draws and
[Font/Glyphs.txt](Font/Glyphs.txt) maps, which programs read as they start, with
[Library/aseprite](../aseprite/README.md) (`src/font.rs`), and
[PixelFontTester](../../Program/pixel-font-tester/README.md) shows at any size. It reads two of
`Glyphs.aseprite`'s layers, in its first frame, whether they're visible or not, and leaves out the
rest, like its background:

| Layer    | What it has                                                                   |
| -------- | ----------------------------------------------------------------------------- |
| `grid`   | A cell for each glyph, which its outline marks, over the glyph's outer pixels |
| `glyphs` | The glyphs, each in its cell                                                  |

`Glyphs.txt`'s lines are the grid's rows of cells, top to bottom, and each line's characters are
its row's cells, left to right:

| Row | Glyphs                                                   |
| --- | -------------------------------------------------------- |
| 1   | `0` to `9`                                               |
| 2   | `A` to `Z`                                               |
| 3   | `a` to `z`                                               |
| 4   | Space, which is blank, then the symbols, from `'` to `_` |

So every one of ASCII's printable characters has a glyph. Every other character, like tab, shows
the box: the outline of a glyph's whole cell. A character that isn't ASCII shows as `?`. The font
finds the cells in the grid, rather than at fixed places, so rows and cells can be added:

- A row of cells is a run of the grid's rows of pixels with ink, and a cell is a run of columns of
  pixels with ink, in its row, from the first to the last of its rows with ink in them. So a cell's
  outline and the lines across it, like its baseline, are all one cell. A pixel has ink if it isn't
  wholly transparent.
- The cells are all the same size, which is a glyph's, so the font is monospaced. A glyph is every
  pixel of the `glyphs` layer in its cell, with its alpha as its coverage. The `glyphs` layer
  draws nothing outside the cells.
- `Glyphs.txt` has as many lines as the grid has rows, each with as many characters as its row has
  cells, and each character once, of ASCII's printable characters and tab.

If any of that doesn't hold, a program doesn't open, and prints what's wrong. The gaps between the
cells are the font's own spacing, which PixelFontTester starts with. The interface's text is 1 pixel
apart across and down, whatever they are.

## Drawing

What the interface draws is quads (`src/pixels.rs`): rectangles of whole pixels, each filled with a
color, or with a glyph whose pixels are each `scale` × `scale` of the screen's. The renderer
(`src/renderer.rs`, `Shaders/Pixels.hlsl`) draws a frame's quads in one instanced draw call, over
what the program drew, and its pixel shader finds the glyph's pixel under each of the screen's with
integer math, from an atlas of the glyphs that goes to the GPU once. `Pixels::draw_on_cpu` draws
the same quads on the CPU, which the tests check the GPU's frames against, pixel for pixel.

## The command line

Programs on gui-2 have no `Settings.json` yet, so the command line is all there is:

| Argument          | What it does                                                              |
| ----------------- | ------------------------------------------------------------------------- |
| `--display <id>`  | Opens on the display, which must be connected. `Primary`, by default      |
| `--no-activate`   | Opens beneath the other windows, without taking focus, in efficiency mode |
| `--no-input`      | Doesn't start GameInput, so the program reads no input at all             |
| `--vsync`         | Waits for vertical sync, as by default                                    |
| `--no-vsync`      | Doesn't wait for vertical sync                                            |
| `--theme <theme>` | Starts `Light`, as by default, or `Dark`                                  |

They don't run scripts yet, so RunInBackground's `--script` and `--all-scripts` don't work with them:
test their input with their tests.

## Testing

`Test/gui-2` tests the library without a window: the font, how keys' readings become presses, the
stream walk, the input latency, the PerfBar's text and where it draws it, cards, the command line,
and frames drawn offscreen with the GPU against the same frames on the CPU, with what a frame's keys
do on that frame.

```powershell
Program\RunLightly\RunLightly.ps1 cargo test -p gui-2-tests
```

## Layout of the code

| Path                  | Contents                                                                       |
| --------------------- | ------------------------------------------------------------------------------ |
| `src/run.rs`          | The main loop                                                                  |
| `src/interface.rs`    | What a program is, the library's keys, and what it adds to every frame         |
| `src/window.rs`       | The window, its focus, and what's wrong with its setup                         |
| `src/arguments.rs`    | The command line                                                               |
| `src/keyboards.rs`    | GameInput's keyboards, and the walk of its stream                              |
| `src/keys.rs`         | Keys, and the presses that keyboards' readings make                            |
| `src/perf_bar.rs`     | What the PerfBar says, and where                                               |
| `src/performance.rs`  | What the PerfBar measures                                                      |
| `src/clock.rs`        | The performance counter, which input, frames and the screen are timed on       |
| `src/card.rs`         | Cards of text                                                                  |
| `src/layout.rs`       | The spacing that every size comes from                                         |
| `src/theme.rs`        | The light and dark themes                                                      |
| `src/font.rs`         | The pixel font                                                                 |
| `src/pixels.rs`       | Quads of whole pixels, text, and drawing them on the CPU                       |
| `src/renderer.rs`     | Draws the quads on the GPU                                                     |
| `Shaders/Pixels.hlsl` | The quads' shader                                                              |
| `Font`                | The font's glyphs and their mapping, which the user draws                      |
