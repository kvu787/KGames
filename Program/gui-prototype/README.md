# GuiPrototype

The start of a GUI framework that's much simpler than [Library/gui-1](../../Library/gui-1/README.md)
and [Library/gui-2](../../Library/gui-2/README.md), built up a step at a time, so that each step is
small enough to read and understand. Its code is all in this program for now. Parts of it move out
into libraries in `Library` later, once they've taken shape.

It's a game-like program: a main loop that draws a frame with Direct3D 12 on every pass, whether
anything changed or not. So far, every frame is white (`#ffffff`), in a borderless fullscreen
window on one display, and it reads no input. Alt+F4, or Close window on its taskbar button,
closes it.

## How it works

| File                                 | What it does                                                    |
| ------------------------------------ | --------------------------------------------------------------- |
| [src/main.rs](src/main.rs)           | The arguments, and the main loop                                |
| [src/window.rs](src/window.rs)       | The Win32 window, and the messages that Windows sends it        |
| [src/renderer.rs](src/renderer.rs)   | Direct3D 12: the device, the swap chain, and drawing each frame |

The main loop, in `main.rs`, does two things on every pass, until the window closes:

1. It hands the window every message that Windows has sent it, without waiting for more.
2. It draws a frame, and presents it.

Drawing a frame, in `renderer.rs`:

1. It waits until DXGI can take another frame. The swap chain lets one frame wait for the screen
   at a time, so with vertical sync, that's once the last frame has gone to the screen, and there's
   one frame a refresh.
2. It records a command list that clears the back buffer to white.
3. It has the GPU run the command list, and presents the back buffer.
4. It waits for the GPU to finish the frame, so the next frame can reuse the command list's memory.

It draws with the GPU that the window's display is plugged into: the adapter that has the display
as one of its outputs. Drawn by another GPU, like a laptop's other one, every frame would be
copied to this one before it could reach the screen.

Until the first frame is presented, the window shows its window class's white brush.

Debug builds turn on the D3D12 debug layer, if Windows' optional "Graphics Tools" feature is
installed, and write what it says to standard error.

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
| `--vsync`        | Frames wait for the display's refresh, and never tear. The default          |
| `--no-vsync`     | Frames present at once, as fast as the GPU draws them, and may tear         |
| `--no-input`     | Changes nothing yet. RunInBackground passes it to every program             |
