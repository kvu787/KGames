# misc notes

SetCursor(NULL)
WM_SETCURSOR
ClipCursor
GetForegroundWindow
GetClipCursor
That's the argument for keeping it in one pixel at the middle, as SDL does.
WM_ACTIVATE
GetAsyncKeyState
IsIconic
exactly one window
deal with SetCursorPos and ClipCursor unreliability
it seems like clipcursor is a requirement even despite its unreliability

# GUI notes

- Rendering styles:
  - Exact pixel
  - Triangle mesh
  - Analytic 2d

Exact-pixel sprites should never have anti-aliasing built into the sprite
- This looks good for pixel-aligned fixed-scaling
- But it looks bad for integer-scaling
- I'm not sure how it would look for fp32-aligned

- Stick and mouse movement visualizations
  - The text labels, lines for X and Y axes, and notches on the lines should all be exact pixel and pixel aligned
  - The cursor should be an exact pixel sprite, but it shouldn't be pixel aligned.
    - It should be fp32 aligned
  -

Is it ever necessary to have a fp32-aligned non-exact-pixel circle?
- If there is, then the circle can be a tessellated mesh, but how would anti-aliasing be done?
- Alternatively, you can use an exact-pixel box and analytic anti-aliasing.

# misc notes

what are the most optimal text rendering approaches for these requirements:

- will only be displayed on a modern desktop monitor setup
- assume a gpu that is equivalent or better to nvidia rtx laptop 20 series
- 95 unique glyphs
  - monospace
  - ascii only
  - single font and style
- only needs to be rendered at standard reading text size for people with good vision
- must be able to render at any floating point position
- must not be snapped to any grid like a pixel or sub-pixel grid

how performant can the rendering of a gui like this be:

- runs a modern desktop/laptop system with cpu with discrete gpu
- assume the gpu that is equivalent or better to nvidia rtx laptop 20 series
- 95 unique glyphs
  - monospace
  - ascii only
  - single font and style
- everything, including fonts, is rendered on the physical pixel grid
- the application will use win32/winapi and can use any framework or low level stuff like d3d12 or directwrite.

SetCursor(NULL)
WM_SETCURSOR
ClipCursor
GetForegroundWindow
GetClipCursor
That’s the argument for keeping it in one pixel at the middle, as SDL does.
WM_ACTIVATE
GetAsyncKeyState
IsIconic
exactly one window
deal with SetCursorPos and ClipCursor unreliability
it seems like clipcursor is a requirement even despite its unreliability
