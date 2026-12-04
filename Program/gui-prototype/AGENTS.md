# GuiPrototype

Follow the non-disruptive workflow in [agents/standard_rules.md](../../agents/standard_rules.md). Run the program with `Program\RunInBackground\RunInBackground.ps1 gui-prototype`, and with `--debug-build` after changing how it draws, then check the debug layer's messages in `target\RunInBackground\gui-prototypeErrors.log`.

- It's a much simpler GUI framework than [Library/gui-1](../../Library/gui-1/README.md) and [Library/gui-2](../../Library/gui-2/README.md), which the user builds up a step at a time to understand each part. Keep each step small and easy to read, and add only what the user asks for.
- It's always a game-like program: a main loop that handles the window's messages and then draws a whole frame with Direct3D 12, on every pass, whether anything changed or not. Never make it wait for something to change before it draws, or draw with GDI.
- It isn't built on gui-1 or gui-2, and doesn't use their code. Its code stays in this program until the user asks to move a part of it into a library.
- Keep `--display`, `--no-activate` and `--vsync`, which RunInBackground needs, and the window class `MainWindow`, by which RunInBackground finds the window.
