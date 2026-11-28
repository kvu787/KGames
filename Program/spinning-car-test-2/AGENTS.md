# SpinningCarTest2

Follow the rules for GUI programs in the [AGENTS.md](../../AGENTS.md) at the root, including the supported window setup and the non-disruptive workflow. Run the test with `Program\RunInBackground\RunInBackground.ps1 spinning-car-test-2`. About 3.4 seconds after it starts, the car is near the middle, so `--seconds 3.4` shows it.

- It's SpinningCarTest on [Library/gui-2](../../Library/gui-2/README.md) instead of gui-1. Keep its scene as SpinningCarTest's, as the [README](README.md#scene) says, and its only widgets the PerfBar and the card of text at the bottom left.
- Every frame draws the whole scene. Don't bake parts of it into images.
- The 3D view fills the window. Keep the card out of the car's path, which `Test/spinning-car-test-2/tests/scene.rs` checks.
- Lay the card out as gui-2 does, in whole pixels, with gui-2's spacing: don't add sizes of its own.
- gui-2 doesn't run scripts yet, so test changes with the tests in `Test/spinning-car-test-2`, which drive `update` with the input that they make up, on the frame's time that they choose, and draw frames offscreen.
