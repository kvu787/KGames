# SpinningCarTest2

[SpinningCarTest](../spinning-car-test/README.md) on [Library/gui-2](../../Library/gui-2/README.md),
in the exact pixel style that [gui.aseprite](../pixel-font-tester/gui.aseprite) draws: the same car,
moving back and forth at 8 units per second while it turns at 90 degrees per second, past a sphere
and a red cube, on green ground, seen by an orthographic camera, with gui-2's PerfBar along the top
and a card of text at the bottom left, its only widgets. Every frame draws all of it, with Win32 and
Direct3D 12, through gui-2's main loop, paced for the lowest latency. It ignores input without focus,
and supports the one [window setup](../../Library/gui-2/README.md#window-setup).

## Scene

The scene is SpinningCarTest's, as [its README](../spinning-car-test/README.md#scene) says, with its
materials and the sphere's resolution as SpinningCarTest's `Settings.json` has them, as gui-2 has no
`Settings.json` yet. Frames wait for vertical sync, unless `--no-vsync` says otherwise, until `F10`
switches it.

## Use

| Key                        | Action                                                  |
| -------------------------- | ------------------------------------------------------- |
| `F2`                       | Shows or hides the card at the bottom left              |
| `F9`                       | Switches between the light and dark themes              |
| `F10`                      | Switches vertical sync on or off                        |
| `S`                        | Keeps the car in the middle, facing +X, or lets it move |
| `Ctrl + Shift + Alt + F12` | Quits at once                                           |

Each does it on the frame that presses it. The card floats over the scene at the bottom left, 2 pixels
from the window's edges, which the car never crosses, and is as big as what it says, a line each:

```text
Spinning Car Test 2
A car moving at 8 units and turning at 90 degrees per second
Frame rate = 144 frames a second, 6.94 ms each
GPU = NVIDIA GeForce RTX 4090 Laptop GPU
Display = CVVNY2 DELL U2723QE
Car = Moving
F2 = Hide this | F9 = Theme | F10 = VSync
S = Stationary car
```

Run `HumanRun.cmd`, which opens the test on the primary display. It takes gui-2's
[command line](../../Library/gui-2/README.md#the-command-line).

## Testing

```powershell
Program\RunLightly\RunLightly.ps1 cargo test -p spinning-car-test-2-tests
Program\RunInBackground\RunInBackground.ps1 spinning-car-test-2
```

The tests in `Test/spinning-car-test-2` check, without a window, the car's path and turn, the
stationary car, what S and F2 do on the frame that presses them, what the card says, that it stays
out of the car's path, and a frame drawn offscreen with the GPU. gui-2 doesn't run scripts yet.

## Layout

| Path                  | Contents                                                                  |
| --------------------- | ------------------------------------------------------------------------- |
| `src/main.rs`         | Runs the test with Library/gui-2                                          |
| `src/lib.rs`          | The test's parts, as a library that `Test/spinning-car-test-2` tests      |
| `src/spinning_car.rs` | The test as a `Program`: where the car is, the keys, and the card         |
| `src/scene.rs`        | The objects and their colors, the camera and the animation                |
| `src/settings.rs`     | The materials and the sphere's resolution                                 |
| `build.rs`            | Compiles SimplePaint's shaders for six materials, and its unlit one for   |
|                       | the ground's and the cube's colors                                        |
| `HumanRun.ps1`        | Builds the test and runs it on the primary display, for people to use     |
| `HumanRun.cmd`        | Runs `HumanRun.ps1`, for double-clicking in File Explorer                 |
