# GuiPrototype

Follow the non-disruptive workflow in [agents/standard_rules.md](../../agents/standard_rules.md). Run the program with `Program\RunInBackground\RunInBackground.ps1 gui-prototype`.

- It's a much simpler GUI framework than [Library/gui-1](../../Library/gui-1/README.md) and [Library/gui-2](../../Library/gui-2/README.md), which the user builds up a step at a time to understand each part. Keep each step small and easy to read, and add only what the user asks for.
- It isn't built on gui-1 or gui-2, and doesn't use their code. Its code stays in this program until the user asks to move a part of it into a library.
- Keep `--display` and `--no-activate`, which RunInBackground needs, and the window class `MainWindow`, by which RunInBackground finds the window.
