# Input model

Input readings
- Digital button up/down
- Gamepad analog stick, fp32, -1.0 to 1.0
- Gamepad analog trigger, fp32, -1.0 to 1.0
- Each iteration gets all of the state reports since the last iteration.
- This model follows how USB input device polling works.
- It is also similar to GameInput, except that GameInput also removes duplicate state reports.

Building atop state readings
- For digital inputs, you can generate button up/down events
- You can translate analog stick and trigger inputs into reliable digital inputs by using asymmetric press and release thresholds
- When mapping analog inputs to physics-like controls like throttle and steering, here are some options:

# GUI slider

One minor issue with the typical implementation for sliders is that a slider can get stuck in the
dragging state depending on how it handles exiting the state. For example, if the slider only
checks for a LMB up event, then that LMB up event can get lost if the user changes focus to another
window without releasing the slider.

# List of required features

- D3D12
- Only use GameInput for input
- Borderless windowed fullscreen
- Analytic (bilinear filtering) antialiasing for arbitrarily positioned pixel sprites
- Cursor confinement
- Minimal latency rendering pipeline
- ETW input latency tracking
- FPS tracking
- Color picker that snaps to 24-bit RGB
- Ensure that a human-run executable is pinned to P-cores for Intel and pinned to one CCD for AMD
- Launch with a "hidden" console that persists throughout the program's lifetime and can be hidden/unhidden at any time
  - This has to do with IMAGE_SUBSYSTEM_WINDOWS_GUI and IMAGE_SUBSYSTEM_WINDOWS_CUI
  - And AllocConsole: https://learn.microsoft.com/en-us/windows/console/allocconsole
- Just-in-time frame pacing
  - How to determine the expected frame time?
  - Ensure that VRR is enabled so that small frame time overshoots are handled smoothly

# Simulation theory

- Guiding question: What makes a "good" simulation or game?
- The properties of a simulation can be objective
- However, the more important question of the quality of a simulation is subjective
- For example, everyone can agree on what the resolution of a display is (objective), but how that
  affects the quality of the simulation depends on each person's preferences (subjective)
- Simulation theory aims to study and improve both the objective and subjective aspects of simulation
- Once an action is signaled, it should happen as quickly as possible
  - Ex: when a button is pressed, the weapon should fire as quickly as possible

## Latency

- How long it takes for an input actuation such as a mouse clickdown or moving a gamepad stick to show up on the screen.
- Stages:
  - Physical actuation
  - Mouse hardware parses a clickdown
    - Happens after debounce for physical switches
  - Windows PC receives report
    - This is affected by mouse polling rate
  - GameInput receives event
  - Game reads report from GameInput
    - This is determined by VSync or a frame rate pacer if either is enabled
  - Frame is presented
  - The last pixel of the frame finishes transitioning on the display
- What is a good measure for end-to-end latency?
  - Exclude the input hardware stage because I haven't found a methodology I fully agree with for this.
    - This means that the start event is when an input event's report is received by the PC that runs the game.
    - Roughly speaking, mice you can buy fit into these latency tiers:
      - Latency is defined as the duration from physical actuation to the PC receiving the report:
      - Tier 1: 0.1 to 1 ms
      - Tier 2: 1 to 10 ms
      - Tier 3: 10 to 50 ms
    - As you can see, 0.1 ms to 50 ms is a massive range, which is another reason why I don't want to include it in the primary end-to-end latency measurement.
    - Refer to the "Click Latency - Expected Connection" metric from rtings.com mice reviews.

assume:
* g-sync is enabled
* all monitors are certified g-sync compatible
* kgames is augmented with just-in-time frame pacing so that the frame begins as late as possible but still meets to desired refresh

## Continuity (smoothness)

- Computer experiences apply discretization at many stages of the pipeline, such as mouse DPI, polling rates, refresh rates, frame rates, display resolution, floating point representations, etc.
- The level of these discretizations affect how continuous (i.e. smooth) the end result feels to the user.

## Motion blur

- This is specific to display hardware.
- How long it takes for pixels transition between different colors.
- This is a good test: https://testufo.com/

# Microsoft GameInput

With Microsoft GameInput, you can see every input change that a keyboard, mouse or gamepad reports.
To do so, walk the input stream with GetNextReading (or use reading callbacks).

GameInput gives you each change as a reading: a snapshot of the device's state after that change.
A gamepad reading holds whether each digital button is pressed and the position of each analog
stick and trigger. A keyboard reading holds the list of keys currently pressed. A mouse reading
holds which buttons are pressed, plus running totals of movement and wheel counts; subtract the
previous reading's totals to get the movement in between. Readings never contain events such as
"left mouse button released". You can compute events by tracking and comparing consecutive readings.

Most devices send a report only when something changed, and at most once per polling interval,
so the polling rate sets the maximum report rate. Typical USB polling rates are 125, 250, 500 or
1000 Hz, and high-speed USB devices such as some gaming mice can go to 2000, 4000 or 8000 Hz.
Bluetooth devices are limited by the Bluetooth link instead.

# Color picker design

- https://bottosson.github.io/misc/colorpicker/#ff0000
- Hue-saturation-value (HSV)
- Cross-check with Blender, Aseprite, and Godot to ensure the HSV fundamentals are correct and matching
- Only allows 24-bit RGB colors to be selected
  -

1200 x 1200
1200 x 200
200 x 200

See `Program\color-picker-prototype`.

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

Color picker
- Pretty much all displays support and decently reproduce 24-bit color pixel's color
  - This means that an 8-bit unsigned integer for the red, blue, and green channels
- Many displays also accept 30-bit and 36-bit color
- However, displays that reproduce 30-bit color well are not fully "mainstream"
  - Displays that reproduce 36-bit are almost nonexistent
- So, what this means for KGames is that the canonical representation for a color is three 8-bit
  uints because this is well supported by any display that may be used and pretty much all color
  related tooling.
- So, the color picker should always produce three 8-bit uints, even if the interface uses other
  things like a three float32 HSV thing.

Antialiasing
- gui-2's gameinput cursor currently uses antialiasing that is bilinear filtering with some
  non-trivial rounding due to GPU blending.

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
