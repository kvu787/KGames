# Frame pacer

A design and implementation plan for a just-in-time frame pacer in
[Library/gui-2](../Library/gui-2/README.md)'s main loop, which every gui-2 program runs on,
[SpinningCarTest2](../Program/spinning-car-test-2/README.md) among them. It's designed for G-SYNC,
for the happy path that the [assumptions](#assumptions) describe, and so the user can toggle the
pacer on and off live with `F5` in SpinningCarTest2 to compare paced and unpaced VSync-on input
latency directly.

## Goals

- With VSync on, the lowest input latency that doesn't tear, at the display's full refresh rate,
  with every frame on the screen for exactly one refresh interval.
- Toggleable on the fly (`F5` in SpinningCarTest2, via `Context::toggle_frame_pacer` in gui-2) so
  the user can directly feel the difference of roughly one refresh interval of input delay.
- Simple pacing with no frame-time prediction and nothing at run time from ETW.
- Back to aligned pacing on the frame after one that takes too long.
- Light on CPU and laptop power/thermals: sleep most of the wait on a high-resolution timer, spin
  only the short tail, and keep `RunInBackground` (`--no-activate`) unpaced and waiting on DXGI.

## Non-goals

- Library/gui-1, whose main loop is the same. It can follow once gui-2's pacer works.
- Smooth frames for a program whose frames often take longer than the budget.
- Pacing with VSync off, which stays as it is: uncapped, for the lowest latency, with tearing.
- NVIDIA Reflex, or anything else that only works on one GPU vendor's hardware.

## Assumptions

The design takes all of these for granted:

- **G-SYNC is active.** The display has a variable refresh rate (VRR), so a late frame is shown as
  soon as it's done. Without it, the pacer still works, but a late frame waits for the next
  refresh.
- **NVIDIA's GPU drives the display itself.** Frames reach the screen as independent flips, without
  being copied from one GPU to another.
- **Nothing makes DWM draw the window.** The window is borderless fullscreen, the one supported
  setup, and nothing covers it, so its frames stay independent flips.
- **VSync is on, with a maximum frame latency of 1.** The pacer only runs with VSync on, and gui-2's
  presenter already sets a maximum frame latency of 1.
- **The waitable object fires when the frame reaches the screen.** Under all of the above, and with
  Windows 11's hardware flip queue too, the moment that DXGI's frame latency waitable object fires
  after a present is when the panel starts showing that frame.
- **The refresh rate is the panel's fastest (DRR off).** `Display::refresh_rate`, the rate of the
  desktop's display mode (with Windows Dynamic Refresh Rate off, so the desktop mode rate is the
  physical maximum), is the fastest that the panel refreshes, so the panel can refresh again
  `1000 / R` after it last showed a frame.
- **Frames nearly always take no longer than the budget.** From reading their input to being ready
  to show, with the GPU at the clocks that it runs at when frames are paced.
- **A late frame is late by less than the panel can hold a frame.** Past the bottom of the panel's
  VRR range, G-SYNC shows the old frame again on its own, and a frame that arrives during that
  repeat waits for it to finish.

[Risks and open questions](#risks-and-open-questions) says what happens when some of these don't
hold.

## How frames go today

`Library/gui-2/src/application/run.rs` handles window messages, then waits until
`Presenter::poll_ready` says that the GPU has finished the last frame and DXGI can take another, and
only then reads the input, builds the frame, draws it and presents it. The swap chain has a
maximum frame latency of 1 and a frame latency waitable object, as
`Library/graphics/src/presenter.rs` makes it.

With VSync off, frames go as fast as they can: about 3500 a second in SpinningCarTest2, each taking
about 0.29 ms, and they tear.

With VSync on, DXGI has room for a frame again only once the last one has gone to the screen, so a
frame reads its input right after a refresh, is done 0.29 ms later, and then waits for the next
refresh. At 120 Hz:

```text
  0.000 ms  The panel shows the last frame; DXGI has room, so the next frame reads its input
  0.290 ms  The frame is done and presented, but the panel can't refresh until 8.333
  8.333 ms  The panel shows it: 8.333 ms from input read to screen
```

Nearly all of that is waiting. Frames come at the panel's maximum rate, so G-SYNC can't show them
any sooner.

## Design

### The rule

Start each frame `x` milliseconds after the last frame reached the screen:

```text
start = S + x
x     = max(0, 1000 / R - B)
```

| Term | What it is                                                                               |
| ---- | ---------------------------------------------------------------------------------------- |
| `S`  | When the last frame reached the screen: when the waitable object fired after its present |
| `R`  | The display's refresh rate, in Hz, from `Display::refresh_rate`                          |
| `B`  | The frame budget, in ms: the most a frame takes from reading its input to being ready    |
| `x`  | How long the pacer waits after `S` before the frame reads its input                      |

`B` is the `FrameBudget` setting, 1.0 by default. At 120 Hz with a budget of 1 ms,
`x = 8.333 - 1.000 = 7.333 ms`.

A frame that takes no longer than its budget is done by the time the panel can refresh again,
`1000 / R` after `S`. With VSync on, it waits for the panel, which shows it exactly then. So every
frame is on the screen for exactly one refresh interval, and every frame's input is read `B` before
it's shown, whatever the frame actually takes.

The pacer never predicts how long a frame takes and never keeps a schedule of its own. It only
counts from what the screen actually did, so nothing drifts, even if `R` is slightly off. If the
display mode changes or the window moves to another monitor (`setup_changed`), the loop re-reads
`R` and resets the pacer.

### A timeline

At 120 Hz with a budget of 1 ms, with frame 3 taking 2 ms, twice its budget:

| Frame | Last shown, `S` | Starts | Takes | Done   | Panel ready | Shown  | Input to screen | Gap   |
| ----- | --------------- | ------ | ----- | ------ | ----------- | ------ | --------------- | ----- |
| 1     | 0.000           | 7.333  | 0.290 | 7.623  | 8.333       | 8.333  | 1.000           | 8.333 |
| 2     | 8.333           | 15.667 | 0.310 | 15.977 | 16.667      | 16.667 | 1.000           | 8.333 |
| 3     | 16.667          | 24.000 | 2.000 | 26.000 | 25.000      | 26.000 | 2.000           | 9.333 |
| 4     | 26.000          | 33.333 | 0.280 | 33.613 | 34.333      | 34.333 | 1.000           | 8.333 |
| 5     | 34.333          | 41.667 | 0.300 | 41.967 | 42.667      | 42.667 | 1.000           | 8.333 |

All times are in milliseconds. "Panel ready" is `S + 1000 / R`, the earliest that the panel can
refresh again, and a frame is shown at the later of that and when it's done.

Frame 3 misses the time that the panel is ready by 1 ms. With G-SYNC, the panel keeps showing frame
2 until frame 3 arrives, then shows frame 3 at once, from the top, without tearing. The waitable
object fires at 26.000, frame 4 counts from there, and from frame 4 on, frames are paced perfectly
again. Without a variable refresh rate, frame 3 would wait for the next fixed refresh instead, and
the next frame would recover the same way.

### DXGI's frame latency waitable object

A swap chain created with `DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT` gives a handle,
from `IDXGISwapChain2::GetFrameLatencyWaitableObject`, that DXGI signals when the swap chain can
take another frame. It works like a counter: each present takes one of the slots that
`SetMaximumFrameLatency` allows, and a slot is freed once DXGI is done with the present, as it
reaches the screen or is dropped. gui-2's presenter already makes one, with a maximum frame latency
of 1, and its `poll_ready` and `wait_ready` already use it.

The design assumes that the moment it fires after a present is when that frame reached the screen.
Microsoft's documentation only says that it signals when the swap chain has finished presenting a
frame. As far as is known, it fires like this:

| Situation                                       | When it fires                                   | Is it `S`?                |
| ----------------------------------------------- | ----------------------------------------------- | ------------------------- |
| Max frame latency 1, VSync on, independent flip | When the panel starts showing the frame         | Yes                       |
| Max frame latency 2                             | When the frame before the last is done with     | No, a frame behind        |
| VSync off, tearing allowed                      | Right after the GPU finishes, mid-refresh       | Only where the tear is    |
| Composed: DWM draws the window                  | When DWM takes the frame, before DWM shows it   | No, up to a refresh early |
| Windows 11's hardware flip queue                | Assumed: when the flip happens, not when queued | Assumed yes               |

An overlay plane behaves like an independent flip. A window is composed when DWM has to draw it,
like when something covers it. The PerfBar's `Mode` says whether frames are independent flips,
overlay planes or composed.

When the pacer is active, the loop polls the handle right after presenting (typically under 1 ms
before the flip), so `S` is recorded within a few microseconds of when it fired.

### When the pacer runs

| Situation                    | Pacer | Why                                                                                |
| ---------------------------- | ----- | ---------------------------------------------------------------------------------- |
| VSync on, pacer enabled      | On    | What it's for (default in live foreground runs)                                    |
| VSync on, toggled off (`F5`) | Off   | User wants unpaced VSync-on latency for A/B comparison; loop sleeps on DXGI        |
| VSync off                    | Off   | Frames flip as soon as they're done, so they'd come faster than the panel and tear |
| A scripted run               | Off   | Its frames are on a fixed clock of their own                                       |
| `--no-activate` run          | Off   | Background test runs (`RunInBackground`) sleep on DXGI to stay light on CPU/power  |
| Refresh rate unknown         | Off   | There's no `R`, so the loop sleeps on DXGI                                         |
| Minimized                    | Off   | The loop waits for messages, as it does today                                      |

`Ctrl+Shift+Alt+F10` and the PerfBar's VSync button switch VSync on and off. `F5` in
SpinningCarTest2 calls `Context::toggle_frame_pacer()` to enable or disable the pacer while VSync
stays on, updating the PerfBar's `Pacer` and `Late` sections on that very frame (obeying the law of
the frame). SpinningCarTest2's `Settings.json` has `VerticalSync` on, so it starts paced.

### Waiting

With the pacer active, waiting has two phases:

1. **Waiting for `S` (after `Present`)**: in steady state the waitable fires less than `B` later
   (~0.7 ms at `B = 1`), so the loop polls `poll_ready` without blocking to capture `S` accurately.
2. **Waiting from `S` to `S + x`**: while more than 1.5 ms remains before `S + x`, the loop sleeps
   on a Windows 11 high-resolution waitable timer (`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`) inside
   `MsgWaitForMultipleObjects` with `QS_ALLINPUT`, waking immediately on any window message or
   about 1.5 ms before `S + x`. It then spins for the final 1.5 ms tail until the performance
   counter reaches `S + x`, keeping the CPU awake at full clocks and starting the frame within a
   few microseconds of `S + x` while avoiding burning a core continuously.

When the pacer is off and VSync is on (including after pressing `F5`, in `RunInBackground`, in
scripts, or with unknown `R`), the loop calls `Presenter::wait_ready`, sleeping on DXGI exactly as
it does today.

### Startup, transitions, and recovery

The pacer tracks three phases so startup, minimize/restore, resize, and toggles never wait
needlessly or emit false `Late` counts:

- **`Priming`** (at startup, after minimize/restore, after swap-chain resize, or after a refresh
  rate change): the current ready signal is not a fresh VSync-on flip time. Start the frame
  immediately (`target = signal`) without waiting `x`, do not judge it late, and move to
  `AwaitingFirstFlip`.
- **`AwaitingFirstFlip`** (after the priming frame presents, or right after toggling VSync or the
  pacer back on during a frame that presents with VSync on): the next signal `S` is a genuine
  screen flip, so pace the next frame to `S + x` and move to `Aligned(S)`, without checking
  lateness against an unrelated earlier signal.
- **`Aligned(previous)`** (steady state): each new signal `S` checks whether
  `S - previous > 1000 / R + tolerance`, paces the next frame to `S + x`, and advances to
  `Aligned(S)`. A single frame over budget is shown as soon as it finishes, and the next frame
  counts from its `S`, recovering in one frame.

Each signal `S` is processed once per frame even though `poll_ready` stays true across spin passes
until `Presenter::begin()` clears `signaled_at`.

### Choosing the budget

The budget has to cover everything between reading the input and the frame being ready to show:
the program's update, recording and submitting the draw, the GPU's work, and the step from
`Present` to the flip.

SpinningCarTest2's frames take about 0.29 ms on average, from its 3500 frames a second with VSync
off, but the budget shouldn't be that:

- It's an average, and the budget has to cover nearly every frame.
- A paced frame's GPU work runs at lower clocks. At 3500 frames a second the GPU is always busy,
  and stays at its highest clocks. Paced at 120 frames a second, it's busy about 3% of the time,
  and may slow down between frames, so each frame takes longer.

So the budget starts at 1 ms, and can be lowered in `Settings.json` while frames stay on time.
A frame is counted as late when the time between two consecutive aligned signals exceeds
`1000 / R` plus a tolerance of `0.25 ms` (wide enough to absorb normal Windows DPC/polling jitter
and small crystal/EDID refresh-rate differences without hiding missed frames). The PerfBar shows
`Pacer =  on | Late =   0` (the late count over the last second, on the QPC clock) when the pacer
is active, and `Pacer = off | Late =   -` when it is off.

A wrong budget fails gently either way, with G-SYNC:

- **Too large**: frames wait for the panel longer than they need to. They stay even, with a little
  more latency.
- **Too small for an occasional frame**: that frame is late by a little, and the next one
  recovers.
- **Smaller than what most frames take**: most frames are late, and shown as soon as they're done,
  a little below the panel's maximum rate, with less latency but uneven frames.

### Expected results

At 120 Hz. These are estimates, to compare with what the PerfBar shows. The PerfBar's input latency
is from when GameInput got each reading to when the frame that shows it reached the screen, so it
also has how long a reading waits for the next frame to read it: half the time between frames, on
average, for a mouse that reports all the time.

| Setup                       | Frames a second | Input read to screen | PerfBar input latency | Tears |
| --------------------------- | --------------- | -------------------- | --------------------- | ----- |
| VSync on, pacer off (`F5`)  | 120             | About 8.3 ms         | About 12.5 ms         | No    |
| VSync on, pacer on, `B = 1` | 120             | 1.0 ms               | About 5.2 ms          | No    |
| VSync off                   | About 3500      | About 0.3 ms         | About 0.4 ms          | Yes   |

## Alternatives considered

- **A cap below the maximum refresh rate, waiting before the input read**: it never learns where
  the refreshes are. At startup, or after a frame that's cheaper than the last, frames wait for the
  panel, and that wait shrinks only by the cap's margin each frame: for up to `P / (T - P)` frames,
  where `P` is the refresh interval and `T` the cap's frame time. With a cap of `R - R^2 / 3600`,
  that's 29 frames, 242 ms, at 120 Hz.
- **Starting frames on a fixed schedule from the first one**: a late frame moves the panel's
  refreshes, but not the schedule, so every later frame waits longer for the panel, for good.
- **Predicting each frame's time, and aiming its screen time**: it needs an estimate of how long
  frames take, and gains nothing over a budget for frames that are this short and steady.
- **NVIDIA Reflex**: only NVIDIA's GPUs, through a C SDK of NVIDIA's own.
- **Screen times from present-timing**: they come 7 to 52 ms late, and need the Performance Log
  Users group.
- **`WaitForVBlank`, or the compositor's clock**: they aim at a fixed refresh, which a variable
  refresh rate doesn't have.
- **Pure busy-spinning for the entire `x` wait**: wastes a full CPU core continuously on laptops
  and conflicts with `RunInBackground`'s low-impact design. A high-resolution waitable timer with
  a 1.5 ms spin tail keeps the same start precision at a fraction of the CPU cost.

## Risks and open questions

- **When the waitable object fires**: the design assumes that it's when the panel starts showing
  the frame, with G-SYNC and with Windows 11's hardware flip queue too.
  - If it fires when the flip is queued/submitted (before NVIDIA's driver-side G-SYNC `flip_delay`
    or physical scanout), each frame can walk earlier by `B - frame_time` until hitting the 1-frame
    queue wall, collapsing input latency back toward ~8.3 ms.
  - If it fires a constant `d` ms after scanout, `d < B - frame_time` silently eats into `B` with
    `Late = 0`, and `d > B - frame_time` causes every frame to slip and show up in `Late`.
  - Because `PresentTiming` already measures hardware `Present.screen` on the same QPC clock,
    comparing `Input latency` with `F5` on vs off (and optionally comparing `signaled_at` against
    `Present.screen`) verifies this directly.
- **Composed frames**: if DWM draws the window, `S` comes early, and latency goes up by about a
  refresh. Frames stay paced.
- **GPU clocks**: how much slower the GPU is on a paced frame than on an unpaced one sets how small
  the budget can be.
- **Preemption under load**: Windows can preempt the thread either past `S + x` (delaying the frame
  start) or across `S` itself (both causing a false `Late` for the on-time frame and shifting the
  anchor `S` forward into the next frame's budget).
- **Timer wake overshoot**: the 1.5 ms spin tail absorbs Windows 11's high-resolution timer jitter
  (typically ~0.5 ms); if heavy load ever causes a >1.5 ms wake overshoot, that frame starts late
  and recovers on the next frame.
- **Late tolerance (`0.25 ms`)**: if a display's real refresh period differs slightly from
  `Display::refresh_rate` or DPC jitter spikes, this tolerance may need tuning after real-hardware
  observation.

## Implementation plan

Each step is one commit (or a few), each with its tests and documentation, and
`Program\RunLightly\RunLightly.ps1 cargo test --workspace` passing.

### 1. windows-api-raw & graphics: High-res timer bindings and waitable signal timestamp

- Add `CreateWaitableTimerExW`, `SetWaitableTimerEx`, `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`,
  `CREATE_WAITABLE_TIMER_MANUAL_RESET`, and `TIMER_ALL_ACCESS` to
  `Library/windows-api-raw/bindings-generator/Filters.txt` and regenerate `bindings.rs`.
- Replace `Presenter::waitable_signaled: bool` with `signaled_at: Option<i64>`, recording the
  performance counter when `poll_ready` or `wait_ready` first sees the waitable object signaled
  since the last frame began, clearing it in `begin`, and exposing `Presenter::signaled_at`.
- Tests in `Test/graphics/tests/presenter.rs`, and update `Library/graphics/README.md`.
- Library/gui-1 doesn't use it, and behaves as before.

### 2. gui-2: The `FrameBudget` setting

- `Settings::number`, for settings that are finite numbers in a range.
- `CommonSettings::frame_budget`, from `FrameBudget`: milliseconds, 1.0 by default, from 0.05 to
  20.0 (dropping `Eq` from `CommonSettings`).
- SpinningCarTest2's `Settings.json` gets `"FrameBudget": 1.0`, as every gui-2 program's settings
  file lists every common setting, which `Test/gui-2/tests/basics.rs` checks.
- Tests in `Test/gui-2/tests/basics.rs`, and update `Library/gui-2/README.md`'s settings table.

### 3. gui-2: The `Pacer` state machine and wait timer

- `application/pacer.rs`:
  - `Pacer`, constructed from refresh rate, budget, and QPC frequency, with `Priming`,
    `AwaitingFirstFlip`, and `Aligned` phases, idempotent `prepare(signal) -> (target, late)`,
    `frame_started()`, `reset()`, and `resync()`.
  - `WaitTimer`, wrapping a Windows high-resolution waitable timer + `MsgWaitForMultipleObjects`
    for sleeping until the 1.5 ms spin tail while waking immediately on window messages.
- Tests in `Test/gui-2/tests/pacer.rs`: `x` at 100 Hz / 120 Hz / 240 Hz, budget longer than the
  refresh interval, invalid refresh rates, priming/resync transitions, idempotent `prepare`, and
  late/on-time frames with single-frame recovery.

### 4. gui-2: Wire pacer, `Context::toggle_frame_pacer`, and PerfBar `Pacer` / `Late` stats

- `Performance` counts late frames over the last second (QPC timestamps, pruned in `update_at`).
- `Environment` gains `frame_pacer: bool` (default `true`) and `can_pace: bool`; `Context` gains
  `toggle_frame_pacer()`, `Ui`/`Interface` gain `frame_pacer()` and `pacing()`, and
  `Interface::state()` includes `FramePacer`.
- PerfBar shows `Pacer =  on | Late =   0` when active and `Pacer = off | Late =   -` when off,
  computed live from `environment` so toggling VSync or the pacer updates on that very frame.
- `run.rs` runs the pacer when active (hybrid timer + spin tail), sleeps on `wait_ready` when off
  (including `--no-activate` / `RunInBackground`, scripted runs, `F5` off, or unknown `R`), resets
  on minimize/resize/display change, and re-reads `R` when `setup_changed` fires.
- Tests in `Test/gui-2/tests/perf_bar.rs` and `Test/gui-2/tests/latency.rs`, and update
  `Library/gui-2/README.md`.

### 5. SpinningCarTest2: `F5` shortcut to toggle the frame pacer

- `F5` calls `ui.toggle_frame_pacer()` in `SpinningCarTest2` and is listed on its `InfoCard`.
- Unit tests in `Test/spinning-car-test-2/tests/keys.rs`, scripted verification in
  `Test/spinning-car-test-2/Scripts/Keys.json`, and update
  `Program/spinning-car-test-2/README.md`.

### 6. Check on the G-SYNC display

The user runs SpinningCarTest2 (`HumanRun.cmd`), which starts with VSync on and Pacer on, on the
G-SYNC display:

- `FPS` reads 120.00, `Mode` reads `Independent flip`, `Pacer` reads `on`, and `Late` stays at or
  near 0.
- Press `F5` to toggle between `Pacer =  on` and `Pacer = off` while moving the mouse pointer (and
  toggling `S`):
  - `Input latency` drops by roughly 7 ms with `Pacer =  on` compared to `Pacer = off` (about 5.2
    ms vs about 12.5 ms at 120 Hz with `FrameBudget = 1.0`), with the pointer feeling noticeably
    more responsive.
  - Both modes stay tear-free at 120.00 FPS.
- Then optionally lower `FrameBudget` in `Settings.json` while `Late` stays near 0.

## Testing

| What                                                          | How                                                         |
| ------------------------------------------------------------- | ----------------------------------------------------------- |
| Waitable signal tracking                                      | `Test/graphics/tests/presenter.rs`                          |
| The pacer's arithmetic, state machine, setting, and PerfBar   | Tests in `Test/gui-2`, without a window                     |
| Timer precision and a real swap chain's pacing, when idle     | `cargo test -p gui-2-tests --test pacer -- --ignored`       |
| `F5` toggle on the very frame pressed (law of the frame)      | `Test/spinning-car-test-2/tests/keys.rs` & `Keys.json`      |
| Scripted runs and background drawing (with D3D12 debug layer) | `RunInBackground.ps1 spinning-car-test-2 --all-scripts`     |
|                                                               | and `RunInBackground.ps1 spinning-car-test-2 --debug-build` |
| Latency feel (`F5` on vs off), smoothness, and G-SYNC         | Live foreground run on the G-SYNC display, with PerfBar     |
