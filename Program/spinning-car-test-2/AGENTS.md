# SpinningCarTest2

Follow the rules for GUI programs in the [AGENTS.md](../../AGENTS.md) at the root, including the supported window setup and the non-disruptive workflow. Run the test with `Program\RunInBackground\RunInBackground.ps1 spinning-car-test-2`. About 3.4 seconds after it starts, the car is near the middle, so `--seconds 3.4` shows it.

- It's SpinningCarTest on [Library/gui-2](../../Library/gui-2/README.md) instead of gui-1. Keep the scene as the [README](README.md#scene) describes it, and the widgets to the PerfBar and the card of text at the bottom left.
- Every frame draws the whole scene. Don't bake parts of it into images.
- The 3D view fills the window. Keep the card out of the car's path, which `Test/spinning-car-test-2/tests/scene.rs` checks. Lay it out as gui-2 does, in whole pixels, with gui-2's spacing, except that the card's lines of text are 2 pixels apart instead of 1: don't add other sizes of its own.
- Test changes with the tests and scripts in `Test/spinning-car-test-2`, as the [README](README.md#testing) says. A script's fixed clock puts the car where you want it, like `Test/spinning-car-test-2/Scripts/Animation.json` does, without guessing `--seconds`. Scripts are described in [Library/gui-2](../../Library/gui-2/README.md#testing).
