# gui.aseprite

- Background = #ffffff
- Everything else = #ffffff and #000000
- Spacing
  - 1 px between character on the same line
  - 1 px between lines of text
  - Minimum 2 px between the edge of the screen and anything else
- Widgets
  - Cursor
  - Card
  - Perfbar
  - Select box
    - This is still WIP and shouldn't be implemented
  - Menu bar
    - This is still WIP and shouldn't be implemented
- Top-right corner icons
  - Cursor button = Switch between Windows OS cursor and GameInput cursor
  - V button = Toggle vsync on/off
  - X button = Close program

# Gui2

KGames' second user interface library, for Win32 and Direct3D 12:
[Library/gui-1](../gui-1/README.md)'s machinery, with far fewer widgets, in the exact pixel style
that [gui.aseprite](gui.aseprite) draws. Everything is whole pixels
of the screen, in one pixel font, pure black and white, with nothing antialiased, filtered or
blended across pixels' edges, but for [the pointer](#the-pointers-sprite), which is anywhere between
them. Like gui-1, it owns the window, reads the input, runs the main loop, draws the widgets on the
GPU, and runs scripts and headless tests. Its widgets so far are the [PerfBar](#perfbar), cards of
text, and a test program's card, which
[SpinningCarTest2](../../Program/spinning-car-test-2/README.md) shows.

A program is its state, what each frame's input means to it, and a description of its interface
from that state. Each frame, the main loop reads the newest input and takes it in steps, in the
order it happened, one for each event that does something, like a press, a key or the wheel, so
that each event sees the state that the ones before it left, as a Win32 window's messages do. Each
step hit-tests its input against the tree that the step before laid out, which for the frame's
first step is the tree the user saw; the widgets it landed on turn it into the program's messages,
and the program's `input` adds its own, like shortcuts; `update` applies each message to the state,
in order, each seeing what the one before left; and a read-only `view` builds the step's tree of
widgets from the state, which is laid out for the next step. The last step's tree is drawn and
presented. So a second click in a frame lands on what the first one put under it, everything a
frame's input causes shows on that same frame, and nothing is retained between frames but the
program's state and what only a widget needs, which the library keeps by the widget's name.

## A program

```rust
use gui_2::{Context, InfoCard, Key, Options, Program, Startup, Tree, Ui};

#[derive(Clone)]
enum Message {
    Count,
}

struct Counter {
    count: u32,
}

impl Program for Counter {
    type Message = Message;

    fn title(&self) -> String {
        "Counter".to_string()
    }

    // Space counts.
    fn input(&self, ui: &Ui) -> Vec<Message> {
        if ui.key_pressed(Key::SPACE) { vec![Message::Count] } else { Vec::new() }
    }

    fn update(&mut self, message: Message, _ui: &mut Context<Message>) {
        match message {
            Message::Count => self.count += 1,
        }
    }

    // A test program's card, at the window's bottom left.
    fn view(&self, ui: &mut Ui) -> Tree<Message> {
        let mut tree = Tree::new();
        let count = self.count.to_string();
        let card = InfoCard {
            title: "Counter",
            description: "Counts the presses of Space",
            rows: &[("Presses", &count)],
            keys: &[("Space", "Count")],
        };
        tree.info_card(ui, &card);
        tree
    }
}

fn main() -> std::process::ExitCode {
    gui_2::run(Options::new("Counter", env!("CARGO_MANIFEST_DIR")), |_startup: &mut Startup| Ok(Counter { count: 0 }))
}
```

`Test/gui-2/tests/basics.rs` runs this example. A program that draws 3D draws it in `render`,
under the interface, as SpinningCarTest2 does, and `prepare` makes what it draws with, once.

## Layout

Everything is laid out in the screen's pixels, as gui.aseprite draws it (`design/tokens.rs`):

| Between                                                         | Pixels |
| --------------------------------------------------------------- | ------ |
| Characters                                                      | 1      |
| Lines of text                                                   | 1      |
| A card in a corner of the window, like a test program's, and    | 10     |
| the window's edges                                              |        |
| Everything else: text and the edges of what it's in, like the   | 2      |
| PerfBar's and a card's, and widgets                             |        |

Lines, like the PerfBar's divider and a card's border, are a pixel thick. Text is the pixel font at
its own size, in one style. So every size comes from the font's glyphs and these, and follows the
font if its glyphs change size: with 6 × 13 glyphs, characters are 7 pixels apart, and lines 14. A
widget's rectangle is in the window's pixels, as gui-1's are, with its edges at whole pixels.

## Themes

`design/theme.rs` has two themes, each pure black and white, as gui.aseprite draws them: black on
white in the light theme, and white on black in the dark one. Everything is in one of the two:
`background` for surfaces, like the window's, the PerfBar's and a card's, and `text` for ink, like
text and lines. `F9` switches between them, as in gui-1.

## Widgets

A widget is a value that implements `Widget`, which `view` adds to the frame's tree with
`tree.add(name, rect, widget)`, or `tree.draw(rect, widget)` for what's only looked at, as in gui-1.
gui-2 has these so far:

| Widget                          | What it is                                                         |
| ------------------------------- | ------------------------------------------------------------------ |
| `Card` (`widgets/card.rs`)      | A box on the theme's background, with a border a pixel thick in    |
|                                 | the text's color, and what's in it 2 pixels inside the border,     |
|                                 | `tree.card`. It covers what's under it, like a 3D view             |
| `Text` (`widgets/text.rs`)      | A line of text, cut at its rectangle's right edge                  |
| `InfoCard`                      | A test program's card, `tree.info_card`: a line each for the       |
| (`widgets/info_card.rs`)        | program's name and what it shows, the GPU, the display, its own    |
|                                 | fields and keys as `<label> = <value>`, and what's wrong with      |
|                                 | `Settings.json`. It's as big as its lines, 10 pixels from the      |
|                                 | window's bottom left corner, and `F2` shows and hides it           |
| The PerfBar, the error page and | The library's own (`widgets/shell.rs`, `widgets/pointer.rs`)       |
| the pointer                     |                                                                    |

A program can make widgets of its own, as with gui-1, and the interface's machinery for those that
gui-1 has and gui-2 doesn't have yet is there for them: keyboard focus, popups and dialogs' layers,
and widgets' memory between frames.

## The pixel font

The font is what [Font/glyphs.aseprite](Font/glyphs.aseprite) draws and
[Font/glyphs.txt](Font/glyphs.txt) maps, which programs read as they start, with
[Library/aseprite](../aseprite/README.md) (`src/font.rs`), and
[PixelFontTester](../../Program/pixel-font-tester/README.md) shows at any size. It reads two of
`glyphs.aseprite`'s layers, in its first frame, whether they're visible or not, and leaves out the
rest, like its background:

| Layer    | What it has                                                                   |
| -------- | ----------------------------------------------------------------------------- |
| `grid`   | A cell for each glyph, which its outline marks, over the glyph's outer pixels |
| `glyphs` | The glyphs, each in its cell                                                  |

`glyphs.txt`'s lines are the grid's rows of cells, top to bottom, and each line's characters are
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
- `glyphs.txt` has as many lines as the grid has rows, each with as many characters as its row has
  cells, and each character once, of ASCII's printable characters and tab.

If any of that doesn't hold, a program doesn't open, and prints what's wrong. The gaps between the
cells are the font's own spacing, which PixelFontTester starts with. The interface's text is 1 pixel
apart across and down, whatever they are.

## The pointer's sprite

The pointer that the interface draws, in GameInput's cursor mode (see [Input](#input)), is what
[cursor.aseprite](cursor.aseprite) draws: an arrow, white with a black outline, so that it shows on
either theme and over a 3D view. Programs read it as they start, with
[Library/aseprite](../aseprite/README.md) (`src/widgets/pointer.rs`): its first frame, with its
visible layers flattened, whatever its size.

- Each of its pixels is as big as a pixel of the screen, in its own color in both themes.
- Its hot spot, the point that clicks, is the canvas's top left corner.
- Each pixel is opaque or transparent, as it's pixel art, and at least one is opaque.

If the file can't be read, or any of that doesn't hold, a program doesn't open, and prints what's
wrong.

The canvas's top left corner is drawn at the pointer's position, which is anywhere between pixels:
nothing snaps it to them. So the pointer is antialiased. Each pixel of the screen shows the sprite's
pixels that lie on it, each by how much of it they cover, over what's there, all of it added up in
linear light, so that the pointer is as bright wherever it is. On a whole pixel, those are the
sprite's own pixels, and between pixels, its edges are spread over two.

## Drawing

What the interface draws is quads (`drawing/painter.rs`): rectangles of whole pixels, each filled
with a color, or with a glyph whose pixels are each a pixel of the screen. A widget draws with a
`Painter`, in the window's pixels: `fill` and `outline` round a rectangle's edges to whole pixels,
`text` starts at a whole pixel, and everything is cut to the clip that it's drawn in as its quads
are made. The quads are in layers, as gui-1's shapes are: the page, dialogs, popups and tooltips.
Over all of them are the pointer's quads, which alone have an alpha: `widgets/pointer.rs` works out
what each of the screen's pixels shows of [the pointer](#the-pointers-sprite). The renderer
(`drawing/renderer.rs`, `Shaders/Pixels.hlsl`) draws a frame's quads, every layer's in order, in one
instanced draw call, over what the program drew, and its pixel shader finds the glyph's pixel under
each of the screen's with integer math, from an atlas of the glyphs that goes to the GPU once. A
second draw call draws the pointer's, through the frame's sRGB view, which blends them in linear
light. `DrawList::draw_on_cpu` draws the same quads on the CPU, which the tests check the GPU's
frames against: pixel for pixel, but under the pointer to within a step of each channel.

## Input

All input comes from [GameInput](../game-input/README.md): keyboards, mice and gamepads. Every
program needs GameInput 4.0.306 installed, as that README says, and doesn't start without it, not
even in a scripted run or with `--no-input`, which don't read it. `platform/input_devices.rs`
reads every device's readings once a frame, right before the frame, and `input/reader.rs` turns
them into the interface's events, with the window's focus changes among them. The window's
messages bring none of it. GameInput puts every device's readings in one stream, in the order the
input happened in, and each frame walks it as Microsoft's documentation and its GameInputSequential
sample do: from the last reading it handed out, with `GetNextReading`, until there's nothing newer.
So a frame hands out every reading since the last one once, in the stream's order, which nothing
after it changes: the readings aren't sorted, merged or told apart by their times, which GameInput
says can't tell readings apart. GameInput's history is short, about 513 readings, about 70 ms of a
gamepad that reads thousands of times a second, so a frame that takes longer than that loses its
place, and starts over from the history's start, after the newest reading of each device that has
none left in it. Only the readings that left the history are lost, and no device keeps what it
held before them, like a key let go of in them.

The library leaves GameInput's background input off, as it is by default, so GameInput gives a
program input only while it has focus. On, it would give input without focus too, but GameInput
then reads gamepads in Xbox 360 mode on a timer instead of as they report: on the development
machine, with GameInput 4.0.306, two GameSir controllers in Xbox 360 mode that report 8,000 times a
second gave a focused window 64 readings a second with it on, and about 7,500 with it off.
Nothing in KGames calls `EnableBackgroundInput`, so it stays off. As a window
loses focus, GameInput gives it a reading of each device at rest, which lets go of everything held,
and none after that. As focus comes back, it doesn't report keys or mouse buttons that are held from
before, but reports gamepads' whole state, their held buttons too.

- Keys are the keys that keyboards hold down. Shift, Ctrl and Alt are the same keys on the left
  and the right. A held key doesn't repeat: GameInput's readings don't, and KGames doesn't make
  repeats of its own.
- Typed text is ASCII, which the interface makes from the keys with a fixed table of a US keyboard,
  in `input/typing.rs`, whatever Windows' keyboard layout is: the letters, the digits, space and the
  punctuation, each with its form under Shift, and the numpad's digits and operators. It has no
  Caps Lock, no accents and no IME, and a key held with Ctrl or Alt types nothing. A key's press
  and the text it types are one step.
- The mouse's buttons, wheels and motion come from mice, the motion as `Event::MouseMoved`, in
  GameInput's counts. The pointer is the interface's, as SDL's relative mode keeps one: it starts
  in the middle of the window with the mice's first event, and carries on from where it is after
  that, except that as the window starts to keep Windows' cursor, below, it's placed where
  Windows' cursor is, or in the middle if that's outside the window, as `Event::PointerPlaced`,
  which isn't motion and isn't in `Input::pointer_delta`. The motion moves it, its counts times
  `MOUSE_SENSITIVITY` in `input/events.rs`, in parts of a pixel, worked out in f64, inside the
  window, in the events' order, so a press lands where the pointer was as its button went down,
  and a key after a move sees the pointer where it went. Only mice's relative motion moves it,
  not a pen's or a touch screen's absolute positions. Tests and scripts point at places, which
  become the motion that takes the pointer there from where it is, and lands on the place exactly.
  In Windows' cursor mode, below, Windows' cursor moves it instead.
- In GameInput's cursor mode, which programs start in by default, while the window has focus and is
  the foreground window, Windows' cursor is hidden over it and kept inside its client area, as far
  as it's on the screens, so that no click goes to a window beside it, and the interface draws the
  pointer over everything, in exactly the frames in which Windows' cursor is hidden. It's the pixel
  art that [cursor.aseprite](#the-pointers-sprite) draws, antialiased, with its top left corner
  where the pointer is, parts of a pixel and all, whatever `Widget::cursor` asks for, as gui-2's
  widgets ask for no other cursor yet. A click on the window that gives it focus
  keeps the cursor as its button goes down, which Windows says with `WM_MOUSEACTIVATE`. A click
  that was going on elsewhere as the window got focus, like a drag in another program, or onto the
  window's taskbar button, which brings it to the front, puts that off until it's let go of, so
  that the drag isn't kept on the window. While the window doesn't keep the cursor, the mice's
  input doesn't reach the interface, so the pointer stays where it was, undrawn, and the buttons
  that the mice pressed are let go of as that starts. As the window starts to keep the cursor
  again, the pointer is placed where Windows' cursor is, so it shows where the click that gave the
  window focus was, or where the cursor was left, and not where focus last went. If Windows' cursor
  is outside the client area, like on another display as Alt+Tab gives the window focus, the
  pointer is placed in the middle of the client area instead, and not at its edge, where the
  confinement puts Windows' cursor, hidden. The pointer is away then: nothing is under it, and the
  popups that were open close as it goes, though the program never hears
  why. As it loses focus, like with Alt+Tab, the Windows key or minimizing, and as it closes,
  Windows' cursor goes where the pointer was, as SDL puts it, where it shows once the window is
  left, unless the program that got focus has confined the cursor already, whose confinement the
  window leaves alone, or the window is minimized. The next bullet says how Windows' cursor mode
  differs. `platform/cursor.rs` decides all of it, on what Windows says as the main loop checks
  focus on every pass, and `Test/gui-2/tests/cursor.rs` tests it. So the windows beside it
  and the taskbar can't be reached with the mouse while the window has focus: Alt+Tab or the
  Windows key leave it. A window that's always on top over it, like Task Manager's can be, still
  gets the clicks under Windows' hidden cursor, which goes its own way inside the client area,
  apart from the pointer. A run whose input is a script's, or that has none, leaves Windows' cursor
  alone and doesn't draw the pointer, and `Headless::draw_pointer` makes a test's frames draw it.
- `Ctrl+Shift+Alt+F11` switches between that pointer, GameInput's cursor mode, and Windows' cursor
  mode, from whichever the `Cursor` setting started the program in. In Windows' cursor mode,
  Windows' own cursor points: Windows moves it, with its pointer speed and acceleration, and draws
  it over the frames, as its hardware cursor, so it moves at once, whatever the frame rate, in the
  shape that the widget under the pointer asks for, as Windows' cursor of the same look: the arrow,
  the I-beam, the hand, the arrows that move and resize, the crosshair or the circle that's crossed
  out. The interface doesn't draw the pointer then, which follows Windows' cursor: the window finds
  where it went as the main loop checks focus, on every pass, which a move of the cursor over the
  window wakes, timed on the clock that input is, and the reader puts each of those moves among
  GameInput's readings by its time, as `Event::PointerMoved`, which is motion, unlike
  `Event::PointerPlaced`, so a drag, or a camera that the pointer turns, moves with it. So a press
  lands where Windows' cursor was found last before the button went down, which can be a little
  before it went. The mice's motion moves nothing in that mode, but their buttons and wheels come
  from GameInput as ever, in the stream's order with the keys. The window keeps the cursor as in
  GameInput's mode, inside the client area, shown, and as the window starts to keep it, Windows'
  cursor goes to the middle of the client area if it was outside, where the pointer is placed. As
  focus goes, it's let go of where it is. The switch is in the frame that it's pressed in: the
  mice's motion before the press moves the pointer, and Windows' cursor after it, or the other way
  around, and as the frame leaves GameInput's mode, Windows' cursor shows where the frame left the
  pointer, which it went its own way from while it was hidden, before the frame is presented, or as
  it leaves Windows' mode, Windows' cursor hides, and the pointer goes on from where it is. A
  switch while the window doesn't keep the cursor only changes how it keeps it next, and so does
  the `Cursor` setting, which the window takes on before it ever has focus.
- A device that's unplugged lets go of what it held after the frame's readings, as GameInput
  doesn't say when it went.
- The pointer is on the topmost target under it, in the tree that the step's input came on: the
  tree the user saw, or for a later event in the frame, the tree that the events before it left.
  So a widget on a popup's or a dialog's layer takes the pointer from what's under it, from the very
  next event after the one that opened it. A card covers what's under it, like a 3D view.
- Widgets act on a press, on the frame that the button goes down, and never wait for its release,
  which only ends a drag, as gui-1's do. Sliding off before letting go doesn't take a press back.
  `Hit::pressed` is a left press. The pointer stays inside the window, so a drag ends only with its release. Each
  press ends only with its own button's release: another button that goes down on the same widget
  meanwhile, like the middle one that orbits a 3D view in the middle of a left drag, holds it, as
  `held_button` says, until it's let go of, and then the left one holds it again, and the left
  press still ends with the left release, as `released`.
- Only a widget that senses text takes keyboard focus, and only it takes keys, as gui-1's text
  fields do. gui-2 has none yet, so every key is the program's. There's no Tab, Esc or arrows
  between widgets.
- `ui.key_pressed` and `ui.shortcut` are for programs' shortcuts, and `ui.key_down` for keys held.
  They don't see the keys that a widget with keyboard focus takes, or any while a dialog is open.
  `ui.input()` has all of the step's input, for programs that read keys themselves, like for
  driving. A shortcut is its key's press with the modifiers held as the key went down, and two of
  its presses in a frame are two.
- The window's focus isn't input, and a program never hears of it. Without focus, the window
  has no input at all, including the gamepad's. As focus goes, the reader lets go of everything
  still held on that step: a release for each key and mouse button whose press the interface
  got, and the gamepad at rest, so a program sees them let go of, as if the user had, and
  nothing stays held. GameInput's readings at rest as focus goes may come first, and let go of
  what they say on their own steps, as any reading does. The click that gives the window focus
  does only that, though the mice's motion moves the pointer while it's held, as the window keeps
  the cursor from its press. Keys and gamepad buttons held when it gets focus count once they're
  let go of, and their releases are never given: GameInput doesn't report the keys and the click,
  and the reader ignores the gamepad's held buttons until they're let go of. A reading from before
  the window got focus is input without it, even if GameInput is late with it and it comes in a
  later frame. Each gamepad's first reading in the frame that gets focus, or after it, is
  GameInput's reading of it as focus comes, whatever time GameInput gives it, so the buttons that
  it holds count once they're let go of too, but for those that another gamepad held already, with
  focus. A program that reads GameInput's readings itself, like GameInputDemo, gets the
  window's focus from `Devices::focused` and `Devices::focus_changes`.
- `F9` switches between the light and dark themes, whichever the `Theme` setting started it in.
  The frame that `F9` is pressed in is all in the new theme. A program's own command for it calls
  `ui.toggle_theme()` in `update`, and `ui.theme()` reports the new theme for the rest of that
  frame, `view` too, so no frame mixes the two; `ui.theme().kind` says which it is. Every widget
  follows by itself, as long as it colors with `ui.theme()` each frame.
- `F10` switches vertical sync on or off, whatever `VerticalSync`, `--vsync` or `--no-vsync`
  started it as, and the [PerfBar](#perfbar) says which. A program's own command for it calls
  `ui.toggle_vertical_sync()`, and `ui.vertical_sync()` says whether it's on.
- `Ctrl+Shift+Alt+F12` quits at once, without asking the program, and so does the taskbar's Close,
  which sends `WM_CLOSE`, whether the window is minimized, shows the error page, or neither. The
  frame's input before it happens, and nothing after it does. A program closes itself with
  `Context::close`, and the steps of its frame after the one that closes don't happen. In a
  scripted run, that frame is still drawn, and its `Capture` and `Expect` steps happen, and a
  script with steps in later frames, which never run, fails.
- `Ctrl+Shift+Alt+F12` and `Ctrl+Shift+Alt+F11` are the platform's, under the interface: each is
  its key's press while Ctrl, Shift and Alt are held, as the interface has them, in any order
  before it, and the reader takes it from GameInput's keys, so no program gets that press, or the
  key's release. The presses of the modifiers before it reach the program, as any keys do. The
  interface stops the program if a frame's events press either, whoever made the events, and a
  script that presses either, whichever steps hold the modifiers, says so before it runs. `F12`
  and `F11` alone, with fewer of the modifiers, or pressed before them, are keys like any other,
  and so is `F1`.
- `Alt+F4` is only two keys. Windows' own window shortcuts do nothing in the window, which
  swallows the system keys' messages, so Alt and F10 don't open the menu's keyboard mode,
  Alt+Space doesn't open the window's menu, and Windows doesn't close the window on Alt+F4. The
  shortcuts that Windows handles before any window sees them, like Alt+Tab and the Windows key,
  stay Windows'.
- `F9` and `F10` are the library's in every program, even while a widget has keyboard focus or a
  dialog is open, so a program mustn't also use them for something else.
- With `Options::gamepad`, `ui.gamepad()` is every gamepad at once: a button is held while any
  gamepad holds it, a trigger is pulled as far as any pulls it, and each stick is the one pushed
  furthest, so a gamepad at rest never covers the one in use. Each change of its buttons is an
  event at its reading, so that a button pressed and let go of within a frame is a step with the
  press and one with the release, which `ui.input().gamepad_pressed` and `gamepad_released` see.
- Programs that show the devices themselves, or run gamepads' motors, like GameInputDemo, read the
  frame's readings and device events from `startup.devices`, which the interface reads them with,
  and the devices connected now, `connected()`, for the frames that they don't run in, like those
  that show the error page of a wrong window setup.

## Window setup

Programs support exactly one window setup: borderless fullscreen, a window without a frame that
covers a 2560 × 1440 display at 100% scale, where logical and physical pixels are the same. Its
client area is the whole display, 2560 × 1440, `WINDOW_WIDTH` × `WINDOW_HEIGHT` in
`design/tokens.rs`.

In any other setup, the window says what's wrong instead of showing the program, like a client
area that's moved off the display. It checks again whenever the window moves or changes size, or
the displays, the scale or Windows' settings change, once it isn't minimized. The PerfBar stays
along its top meanwhile, and goes on measuring its frames. `Headless::unsupported_frame` runs a
frame of the error page in a test.

The top of every program's client area is the library's: its [PerfBar](#perfbar), and the line
under it, 18 pixels with the font's 13-pixel glyphs. The program has the rest, `ui.bounds()`, which
starts at `ui.content_top()`. Lay out cards in fixed pixels for the client area, which leaves the
program 2560 × 1422. A 3D view may still fill the window, under the PerfBar. The error page says
what's wrong in the pixel font, a line each, from 2 pixels inside the program's part of the
window.

## Settings and the command line

`Settings.json`, in the program's folder, has the settings every program has, which the library
reads first, into `startup.common`, then the program's own, which it reads from `startup.settings`
with their defaults. A missing file is written with every default; a wrong setting keeps its
default, and a notice says what's wrong, which a test program's card shows. A file that's there but can't be read,
like one that isn't UTF-8, is never written over: every setting has its default, and a notice
says why. `Headless::start` starts a program in
the theme that its `Startup`'s settings say, as a run does. Every program's `Settings.json` lists
every one of the settings that every program has, which `Test/gui-2` checks.

| Setting        | Value                                                                    |
| -------------- | ------------------------------------------------------------------------ |
| `Display`      | `"Primary"`, or the identifier of the display to open on                 |
| `VerticalSync` | `true`, by default: frames wait for the screen's refresh, and never      |
|                | tear. `false`: frames present at once, and may tear                      |
| `Theme`        | `"Light"`, by default, or `"Dark"`: the theme that the program starts in |
| `Cursor`       | `"GameInput"`, by default: the pointer that the interface draws, which   |
|                | GameInput's mice move. `"Windows"`: Windows' own cursor, which the       |
|                | pointer follows. The cursor mode that the program starts in              |

| Argument          | What it does                                                              |
| ----------------- | ------------------------------------------------------------------------- |
| `--display <id>`  | Opens on the display, which must be connected. `Primary` for the primary  |
| `--no-activate`   | Opens beneath the other windows, without taking focus, in efficiency mode |
| `--no-input`      | Doesn't start GameInput, so the program reads no input at all             |
| `--vsync`         | Waits for vertical sync, whatever `VerticalSync` says                     |
| `--no-vsync`      | Doesn't wait for vertical sync, whatever `VerticalSync` says              |
| `--theme <theme>` | Starts `Light` or `Dark`, whatever `Theme` says                           |
| `--script <path>` | Runs a script instead of the user's input, with `--output <folder>`       |

What the command line says goes into `startup.common` too, so a program sees the theme and vertical
sync that it starts in. Of an argument given twice, the last one says.

## Input latency

The main loop (`application/run.rs`) handles the window's messages without waiting, and waits until
the GPU has finished the last frame and DXGI can take another. Only then does it read the input,
build the frame's interface, draw it and present it, so a frame's input is as fresh as it can be.
The swap chain has a frame latency waitable object and a maximum frame latency of 1, and draws on
the GPU that the window's monitor is an output of. The whole interface is one draw call of
instanced quads of whole pixels, from an atlas of the pixel font's glyphs that goes to the GPU once,
and a second for the pointer, whose antialiasing is worked out on the CPU from its few pixels. Text
is laid out by counting its characters. Minimizing the window stops the loop drawing.

Programs start with vertical sync on or off as `VerticalSync` says, unless `--vsync` or
`--no-vsync` says otherwise. With it on, frames wait for the screen's refresh, and DXGI can take
another only once the last one has gone to the screen, so the loop waits for that, and for
messages, instead of spinning: a frame couldn't begin any sooner, and the input is still read as
soon as one can. `F10` switches it on and off while the program runs. With it off, frames present
as soon as they're drawn, and may tear, and the loop spins, so that the input that reaches the
screen is as fresh as it can be.

RunInBackground's test runs also start light, with `--theme Light`, whatever the program's
settings say, so that scripts start the same way whatever someone set for themselves. They use
`--no-activate`, `--vsync` and `--no-input`, so that they share the computer lightly with someone
using it, like playing a game: the window opens
beneath the others and the process asks Windows for efficiency mode, where a window that someone
uses asks for full execution speed; frames wait for vertical sync, whatever the program's settings
say, at most one a refresh, and the loop waits on DXGI between them, instead of spinning; GameInput,
with its helper process that reads keyboards and mice, doesn't start; and without input there's no
input latency to measure, so the ETW session that every process's presents would go through isn't
started either. RunLightly, which RunInBackground runs through, also has the process put its GPU
work after other processes' (see [Library/graphics](../graphics/README.md#gpu-priority)).

## PerfBar

Every program's window shows its performance along its top, in the PerfBar
(`application/performance.rs`, drawn by `widgets/shell.rs`), exactly as gui.aseprite draws it: one
line of text, 2 pixels inside a bar, with a line a pixel tall under it, across the window, on the
theme's background, in its text's color. It shows the frames over the last second, and the input
latency over the second before the newest frame known on the screen, since Windows' events about
presents come late: about 15 ms, as PresentTiming flushes ETW's buffers every 8 ms. Its sections go
one after another from its left, a `|` between each two, each `<label> = <value>`, with the value
padded on its left to the width of its longest:

```text
FPS = 9999.99 | Input latency = 9999.999 ms | Lookback = 99.9 s | Mode = Composed GPU copy | Flip = at refresh | VSync = off
```

| Stat            | Its widest value      | What it is                                                       |
| --------------- | --------------------- | ---------------------------------------------------------------- |
| `FPS`           | `9999.99`             | Frames a second that the main loop draws                         |
| `Input latency` | `9999.999`, then `ms` | The input latency's mean                                         |
| `Lookback`      | `99.9`, then `s`      | How many seconds back the stats look, 1                          |
| `Mode`          | `Composed GPU copy`   | How frames reach the screen, one of PresentTiming's present      |
|                 |                       | modes                                                            |
| `Flip`          | `at refresh`          | `immediate` if the display took the newest frame at once, or     |
|                 |                       | `at refresh` at its next refresh                                 |
| `VSync`         | `off`                 | Whether frames wait for vertical sync, `on` or `off`. `F10`      |
|                 |                       | switches it                                                      |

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

`Flip` is what Windows' events say about the flip of the newest frame on the screen, like
PresentMon's `AllowsTearing`, not whether the program lets frames tear. Without a variable refresh
rate, a frame that the display takes at once replaces the one that it's scanning out, mid-refresh,
which tears. With G-SYNC, or another variable refresh rate, the display waits for the frame and
starts a new refresh for it instead, which doesn't tear, so `Flip` can say `immediate` with VSync
on too.

The input latency runs from when GameInput got the input that a frame took to when the display took
that frame, all on the performance counter's clock, in three parts:

```text
input --- read ----------- present ------------- screen
   waiting       building           presenting
```

| Time      | What it is                                                                             |
| --------- | -------------------------------------------------------------------------------------- |
| `input`   | The newest GameInput reading that the frame took: when Windows got the device's report |
| `read`    | When the main loop read the frame's input                                              |
| `present` | Right before the frame's `Present` call                                                |
| `screen`  | When the display took the frame, from Windows' own events about presents               |

The screen time comes from [Library/present-timing](../present-timing/README.md), which reads it as
PresentMon does, so the input latency is comparable with PresentMon's: it's the counterpart of its
`MsAllInputToPhotonLatency` for every device that GameInput reads, gamepads too, and `presenting`
is its `MsUntilDisplayed`. Like PresentMon's, a frame's input is the newest that it took, and a
frame that never reaches the screen, like one that a newer one replaced, passes its input on to the
next frame that does, unless that one has input of its own. Readings of the gamepad count only in
programs whose `Options::gamepad` is on. In Windows' cursor mode, it's still the frames' latency,
which show what the mice did to the interface, like what's under the pointer: Windows' cursor
itself moves without waiting for a frame, which the PerfBar doesn't measure.

What it leaves out is what software can't see: the time before Windows gets the device's report,
in the device and on its way, and after the display takes the frame, as scanout reaches the part of
the screen you look at, and the display's own processing and response. With tearing, the display
takes a frame mid-refresh, where it shows from the tear down, so the screen time is when the frame
starts to show anywhere.

Reading Windows' events about presents needs an elevated administrator, or the
**Performance Log Users** group (see [Library/present-timing](../present-timing/README.md#privileges)).
Without either, the PerfBar says that input latency needs the group. A scripted run, or a test, has
no input latency.

## Testing

**Headless.** `Headless` runs a program's frames without a window or a GPU, with input that the test
makes up, on a fixed clock, through the same interface as a real run, so presses land on the cards'
real layout, at 60 frames a second. `move_to`, `press`, `release`, `scroll`, `hold`, `release_key`,
`send`, `type_text`, `set_gamepad` and `send_message` each run one frame with their input, so a test
that asserts after one asserts on exactly what that input made, on its frame. A gesture runs a
frame for each of its frames: `click`, `right_click`, `double_click`, `key` and `key_with` run two,
the second with the releases, and `drag` one for its press, one for each of its steps, and one for
its release. A test that asserts after a gesture sees its last frame, so it can't tell an effect of
the press from one that came a frame late: a test of the law of the frame presses with `press` or
`hold`, or queues the events with `queue` and runs them with `frame`, and asserts on that frame.
`queue` only queues events, for `frame` to run, and `queue_move` the mice's motion to a place among
them; `frame_input` runs a frame of a delta of the test's own, like at 100 frames a second; and
`send_message` and `queue_message` feed the program messages directly, for testing `update` on the
real pipeline:

```rust
let mut app = Headless::new(Counter { count: 0 });
app.key(Key::SPACE);
assert_eq!(app.program.count, 1);
app.key(Key::F10);
assert!(!app.vertical_sync());
```

`render` draws the last frame offscreen with the GPU, with the program's 3D, for tests that check
pixels, and `record` draws it into a frame of the caller's, for timing frames into one target, as
[Benchmarks](../../Program/benchmarks/README.md) does.

**Scripts.** A program run with `--script` takes its input from the script, on a fixed clock,
instead of from the user, and saves frames and its state. RunInBackground runs them (see its
[README](../../Program/RunInBackground/README.md#scripts)). A script is a JSON object with its
`Steps`, each at a `Frame`. Frame 0 draws what frame 1's steps point at. The run ends after the
last frame that the steps' input reaches, like the release of a drag, a click or a key that's the
last step, so that nothing is left held.

```json
{
  "Steps": [
    { "Frame": 1, "Key": "Space" },
    { "Frame": 1, "Expect": { "Interface": { "Targets": { "InfoCard/4": { "Label": "Presses = 1" } } } } },
    { "Frame": 3, "Key": "F9" },
    { "Frame": 3, "Expect": { "Interface": { "Theme": "Dark" } } },
    { "Frame": 4, "Capture": "Dark" }
  ]
}
```

| Step          | Value                                                                            |
| ------------- | -------------------------------------------------------------------------------- |
| `Move`        | A point: a target's name, which is its middle, `[x, y]` in the window, or        |
|               | `{ "Target": name, "At": [x, y] }`, a place in a target as fractions of its size |
| `Press`       | A point, or `{ "At": point, "Button": "Right" }`                                 |
| `Release`     | `true` for the left button, or a button's name                                   |
| `Click`       | A point: a press, released the next frame                                        |
| `DoubleClick` | A point: two clicks, a frame apart                                               |
| `Drag`        | `{ "From", "To", "Frames", "Button" }`: a press, a move a frame, and a release   |
| `Scroll`      | `{ "At": point, "Notches": n }`, up for more than 0                              |
| `Key`         | A key, like `"F2"` or `"Ctrl+S"`: pressed, and let go of the next frame          |
| `Hold`        | The keys to hold from now on, like `["W", "Shift"]`; `[]` lets go of them        |
| `Type`        | Text, typed with the keys that type it on a US keyboard, Shift and all           |
| `Gamepad`     | The gamepad from now on: `LeftStick`, `RightStick`, `LeftTrigger`,               |
|               | `RightTrigger`, and `Buttons`                                                    |
| `Capture`     | A name: saves the frame as `<name>.png` and the state as `<name>.json`           |
| `Expect`      | What the state must have: every member it names must match, numbers to a         |
|               | millionth                                                                        |
| `Program`     | A step for the program's `script`                                                |

A frame's input steps happen before its update, and its `Capture` and `Expect` steps after it. So
an `Expect` goes on the frame of the input whose effect it checks, which the law of the frame says
has all of it, like a click's press, a key's press or a drag's release: a later one can't tell that
an effect was a frame late. One that checks an effect of time, like where a moving thing is, goes on
the frame that it's due, with one that says that it isn't the frame before.

A step's keys are what a keyboard's readings give the interface, which doesn't tell the left Shift,
Ctrl and Alt from the right ones, so `LeftCtrl`, `RightShift` and the like are `Ctrl`, `Shift` and
`Alt`, and `Hold ["LeftCtrl"]` then `Key "S"` is `Ctrl+S`, as it is with a real keyboard.

The state is the program's, and the interface's as `Interface`: the `Theme`, `Size`,
`VerticalSync`, the `Pointer`, what's `Hovered`, `Pressed` and `Focused`, the open
`Popup` and `Dialog`, and `Targets`: every widget's `Area`, `Kind`, `Enabled` and `Label`, by name.
A test program's card is `InfoCard`, its lines `InfoCard/0`, `InfoCard/1` and so on, with what each
says as its `Label`, and what's wrong with `Settings.json` `Notice/0`, `Notice/1` and so on. A
scripted run reads and writes its files in its output folder, through `startup.data_folder`.

`Test/gui-2` tests the library itself, with GPU tests that draw offscreen and check every pixel
against the same frame drawn on the CPU. Its tests of what presses do use a button of its own, as
gui-2 has none.

## Layout of the code

| Path                             | Contents                                                                   |
| -------------------------------- | -------------------------------------------------------------------------- |
| `src/lib.rs`                     | The library's modules and what it exports                                  |
| `src/application/program.rs`     | `Program`, `Options`, `Startup`, notices, and the command line             |
| `src/application/run.rs`         | The main loop                                                              |
| `src/application/settings.rs`    | `Settings.json`                                                            |
| `src/application/performance.rs` | What the PerfBar shows, and the input latency from GameInput to the screen |
| `src/core/interaction.rs`        | What a widget is to the input: `Sense`, `Target`, `Interaction` and `Hit`  |
| `src/core/tree.rs`               | The view tree: `Tree`, `Element`, `Widget`, and its contexts               |
| `src/core/interface.rs`          | The interface: a frame's steps, each step's input against the tree laid    |
|                                  | out before it, messages, layout, focus, popups, widget memory, and the     |
|                                  | frame's phases                                                             |
| `src/platform/window.rs`         | The Win32 window, its focus, Windows' cursor over it, its setup and its    |
|                                  | check, and the theme's background that it shows until its first frame      |
| `src/platform/cursor.rs`         | What the window does with Windows' cursor, in GameInput's cursor mode and  |
|                                  | Windows', decided from what Windows says                                   |
| `src/platform/input_devices.rs`  | Reads gamepads, keyboards and mice with GameInput, once a frame            |
| `src/platform/clock.rs`          | The performance counter, which input and frames are timed on               |
| `src/input/devices.rs`           | Keys, shortcuts, mouse buttons and the gamepad                             |
| `src/input/events.rs`            | A frame's events in steps, and each step's input, from its events          |
| `src/input/reader.rs`            | Turns a frame's GameInput readings into events                             |
| `src/design/theme.rs`            | The light and dark themes, black and white                                 |
| `src/design/tokens.rs`           | The spacing that every size comes from                                     |
| `src/font.rs`                    | The pixel font, from `Font/glyphs.aseprite` and `Font/glyphs.txt`          |
| `src/drawing/geometry.rs`        | Points, sizes, insets, rectangles and colors                               |
| `src/drawing/text.rs`            | Text in the pixel font, and measuring it                                   |
| `src/drawing/painter.rs`         | The draw list of quads of whole pixels, and the Painter that widgets draw  |
|                                  | with                                                                       |
| `src/drawing/renderer.rs`        | Draws the draw list with Direct3D 12, in one draw call, and the pointer in |
|                                  | a second                                                                   |
| `Shaders/Pixels.hlsl`            | The quads' shader                                                          |
| `src/widgets/shell.rs`           | The PerfBar, and the error page of a setup that isn't supported            |
| `src/widgets/card.rs`            | Cards                                                                      |
| `src/widgets/text.rs`            | Text                                                                       |
| `src/widgets/info_card.rs`       | A test program's card                                                      |
| `src/widgets/pointer.rs`         | The pointer, in GameInput's cursor mode, from `cursor.aseprite`            |
| `src/testing/script.rs`          | Scripts                                                                    |
| `src/testing/gestures.rs`        | The input of a click, a drag or a key, frame by frame, for scripts and     |
|                                  | `Headless`                                                                 |
| `src/testing/headless.rs`        | Runs a program's frames without a window, for tests                        |
| `build.rs`                       | Compiles the shader at build time                                          |
| `Font`                           | The font's glyphs and their mapping, which the user draws                  |
| `cursor.aseprite`                | The pointer's sprite, which the user draws                                 |
| `gui.aseprite`                   | The interface's design, which the library follows                          |
