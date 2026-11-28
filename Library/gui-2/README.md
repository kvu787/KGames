# Gui2

KGames' second user interface library, for Win32 and Direct3D 12, in the exact pixel style that
[gui.aseprite](../../Program/pixel-font-tester/gui.aseprite) draws: everything is whole pixels of
the screen, in one pixel font, pure black and white, with nothing antialiased, filtered or blended
across pixels' edges. It's the start of a rewrite of [Library/gui-1](../gui-1/README.md), and so far
it has the [pixel font](#the-pixel-font).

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
cells are the font's own spacing, which PixelFontTester starts with.
