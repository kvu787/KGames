# GuiPrototype

The start of a GUI framework that's much simpler than [Library/gui-1](../../Library/gui-1/README.md)
and [Library/gui-2](../../Library/gui-2/README.md), built up a step at a time, so that each step is
small enough to read and understand. Its code is all in this program for now. Parts of it move out
into libraries in `Library` later, once they've taken shape.

So far, it opens a white (`#ffffff`) borderless fullscreen window on one display, and does nothing
else. Alt+F4, or Close window on its taskbar button, closes it.

## How it works

[src/main.rs](src/main.rs) is a classic Win32 program, with no GPU yet:

1. It registers a window class, whose window procedure handles the window's messages, and whose
   background brush is Windows' stock white brush, which Windows fills the window with whenever
   it has to be painted again.
2. It creates a window of the class, with no border or title bar, over the whole display, and
   shows it.
3. It runs the message loop, which waits for each message that Windows sends the window and hands
   it to the window procedure, until the window is destroyed.

## Running it

Run `HumanRun.cmd`, which you can also double-click in File Explorer, or `HumanRun.ps1`. It builds
GuiPrototype and runs it on the primary display, in the foreground. Coding agents run it with
`Program\RunInBackground\RunInBackground.ps1 gui-prototype` instead.

| Argument         | Value                                                                       |
| ---------------- | --------------------------------------------------------------------------- |
| `--display <id>` | The identifier of the display to open on, as                                |
|                  | [IdentifyDisplays](../identify-displays/README.md) prints it. The primary   |
|                  | display by default                                                          |
| `--no-activate`  | Opens the window beneath the other windows, without taking focus            |
| `--no-input`     | Changes nothing yet. RunInBackground passes it to every program             |
| `--vsync`        | Changes nothing yet. RunInBackground passes it to every program             |
| `--no-vsync`     | Changes nothing yet. RunInBackground passes it to every program             |
