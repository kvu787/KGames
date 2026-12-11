# Frame pacer

[Library/gui-2](../Library/gui-2/README.md)'s main loop paces its frames for G-SYNC. It starts each
frame a fixed time after DXGI's frame latency waitable object says that the last one got to the
screen, 7.62 ms on a 120 Hz display: the interval of NVIDIA's cap for G-SYNC, 116 frames a second,
less 0.9 ms, which the pacer counts as the longest that a frame takes from its start to the screen,
and 0.1 ms more. Each frame then gets to NVIDIA's frame rate limiter a little before the limiter can
let it go, and the limiter lets it go at its interval, so frames come at the cap, and the input that
each read is only a little older than it could be. When the waitable signals is the only thing that
changes from frame to frame. On SpinningCarTest2, with the NVIDIA settings below, frames come 116.0
a second, with the pacer and without it, and the PerfBar's input latency is 5.2 ms with it, and
12.8 ms without it. As a program starts, it checks that its display has a variable refresh
rate, which the pacer needs, and exits if it doesn't.

## NVIDIA's settings

The pacer was measured with these settings in the NVIDIA Control Panel, for every program:

| Page                  | Setting                 | Value                    |
| --------------------- | ----------------------- | ------------------------ |
| Set up G-SYNC         | Enable G-SYNC           | On, for full screen mode |
| Manage 3D settings    | Vertical sync           | On                       |
| Manage 3D settings    | Max Frame Rate          | 116 FPS                  |
| Manage 3D settings    | Low Latency Mode        | On                       |

## Why frames wait

Two things can hold a frame back from the screen. With G-SYNC, the display waits in its vertical
blank until a frame comes, and starts a refresh for it at once, but it can't refresh more often
than its highest rate, 120 Hz on the displays here, so a frame that comes less than 8.33 ms after
the last refresh started waits for the display to be ready. And NVIDIA's Max Frame Rate holds each
frame until its interval after the last frame that it let go, 8.62 ms at 116.

Without the pacer, gui-2's loop starts a frame as soon as DXGI can take another, which with a
maximum frame latency of 1 is as soon as the last one went to the screen. A frame takes far less
than that to draw, so the limiter holds it, about 8.3 ms on SpinningCarTest2, and its input is that
much older by the time that it shows: 12.8 ms on the PerfBar. Without Max Frame Rate, the display
held the frames instead, at 120 a second, and the latency was 18.4 ms.

With the pacer, a frame starts so that it gets to the limiter a little before the limiter can let
it go, and waits there only for the rest.

gui-2's frames always present with vertical sync. With NVIDIA's vertical sync on, the driver syncs
every flip whatever the program asks anyway: while gui-2's programs could switch their own off,
SpinningCarTest2's frames and latency were the same with it off, and no frame tore, so the switch
is gone.

## Timing from the screen

The loop presents a frame, then waits for DXGI's frame latency waitable object, waking for window
messages. It signals as the driver lets the frame go to the display, so the time that the wait ends
is when the frame got to the screen. `application/pacer.rs` then has the next frame start:

$$
t_{next} = t_{screen} + \frac{1}{R} - d_{worst} - g
$$

where `R` is NVIDIA's cap for G-SYNC with vertical sync, as its Reflex and Ultra Low Latency modes
set it, for a display at `r` Hz, `d_worst` is 0.9 ms, which the pacer counts as the longest that a
frame takes from its start to the screen, and `g` is a grace of 0.1 ms:

$$
R = r - \frac{r^2}{3600}
$$

| Refresh rate | Cap      | Cap's interval | Refresh interval |
| ------------ | -------- | -------------- | ---------------- |
| 60 Hz        | 59       | 16.95 ms       | 16.67 ms         |
| 120 Hz       | 116      | 8.62 ms        | 8.33 ms          |
| 144 Hz       | 138.24   | 7.23 ms        | 6.94 ms          |
| 240 Hz       | 224      | 4.46 ms        | 4.17 ms          |

`d_worst` and `g` are constants, so in a run that isn't interrupted, `t_screen` is the only thing
that changes from frame to frame. NVIDIA's limiter holds a frame inside `Present` until the cap's
interval after it let the last one go, and `Present` returns as it lets the frame go: a frame that
gets there early waits in `Present` for the rest. A frame that's slow, by however much, gets to the
screen late, and the next starts that much later, instead of being held. A frame's time is when it
was due, not the few microseconds later that it started.

The loop sleeps until a frame's time on a Windows 11 high-resolution waitable timer, waking at once
for window messages, and spins its last 1.5 ms, so that the frame starts within a few microseconds
of its time. Then it waits for the GPU to finish the last frame, and for DXGI to take another, as it
does without the pacer, but at a frame's time, both are ready: the wait is only a backstop. Then the
frame reads its input, and is drawn and presented. A frame that starts more than 0.25 ms after its
time, while the GPU or DXGI weren't ready, is late, and the PerfBar's `Late` counts it.

The pacer starts again, with the next frame at once, as the window is restored after being
minimized, or resized, and as the pacer is switched on again. A change of the display's refresh
rate makes a new pacer at the new rate's cap.

Programs can switch the pacer off and on with `Context::toggle_frame_pacer()`, which `F5` does in
SpinningCarTest2, to compare the latency with it and without it. The PerfBar's `Pacer` says the cap
that it keeps frames to, like `116.0`, or `off`.

### While Windows composes the frames

The loop waits for the screen only while the display takes the window's frames directly, in an
independent flip or an overlay plane, as the PerfBar's ETW session says, or without it, while the
window has focus and fills its display. While Windows composes them, like for a few seconds after
Alt+Tab, or while a notification shows over the window, it shows them at the display's fixed
refreshes, and a frame gets to the screen at the next one, whenever the driver let it go. Timed from
those, frames came 94 a second. So the next frame is then due the cap's interval after the last
one's time instead, 116 a second.

### The worst frame time

0.9 ms is longer than most of SpinningCarTest2's frames take: from a frame's start to the waitable's
signal took 0.64 ms (the median), 0.90 ms for the 95th percentile, and 1.14 ms for the 99th. The
limiter starts its interval when it lets a frame go, inside `Present`, before the waitable signals,
so the time that the pacer leaves before the limiter can let the next frame go has to cover the rest
of the last frame's way to the screen, and the next frame's way to `Present`. A frame that gets
there after the limiter could let it go comes later than the cap's interval after the last, by as
much, and frames come under the cap.

With a shorter worst frame time, more frames get there late. With a longer one, each frame waits in
the limiter longer, and its input is older by as much, and more of them come too soon for the
display (see [Frames that come too soon for the
display](#frames-that-come-too-soon-for-the-display)). Over two runs of 30 seconds of each, with the
0.1 ms grace, with the latency for input that comes evenly, from it to the frame's screen time, as
the PerfBar's, and the share of frames whose `Present` returned over 9 ms after the last one's, at
least 0.38 ms later than the cap's interval:

| Worst frame time | Next frame after the waitable | Frames a second  | Over 9 ms apart | Input latency   | Mid-refresh |
| ---------------- | ----------------------------- | ---------------- | --------------- | --------------- | ----------- |
| 0.5 ms           | 8.02 ms                       | 115.38 to 115.75 | 0.9% to 3.1%    | 4.79 to 4.84 ms | 0 to 2      |
| 0.8 ms           | 7.72 ms                       | 115.98 to 115.99 | 0.2%            | 5.06 ms         | 2 to 3      |
| 0.9 ms           | 7.62 ms                       | 116.00           | 0% to 0.1%      | 5.15 ms         | 4 to 7      |
| 1.0 ms           | 7.52 ms                       | 115.96 to 116.01 | 0.1% to 0.3%    | 5.25 to 5.26 ms | 3 to 6      |
| 1.1 ms           | 7.42 ms                       | 116.01           | 0.1%            | 5.35 to 5.36 ms | 8 to 14     |

0.9 ms is the shortest that kept frames at 116.00 a second in both runs, for 0.35 ms more input
latency than 0.5 ms. With 0.5 ms and no grace, frames came 113.6 a second, and with the frames due
to get to the limiter 0.1 ms after it could let them go, 112.0. A program whose frames take longer
than SpinningCarTest2's would need a longer worst frame time.

### Why the worst frame time is a constant

A pacer that learns how long frames take from the frames themselves feeds on itself once frames get
to the limiter early: the time that the limiter held a frame looks like a slower frame, so the next
starts sooner, and is held longer. Timed from the waitable, less the quickest that one of the last
8 frames took from its start to the screen, and 0.1 ms early, the limiter held 124 frames in a row
at the start of a run. 0.3 ms early, it held every frame, by about 8 ms, and the input latency was
11.4 ms. A constant can't do that.

### Frames that come too soon for the display

A frame that gets to the display while it's still scanning out the last one, less than a refresh
interval after the last refresh started, waits for the scanout's end, a fraction of a millisecond,
and doesn't tear. FrameTimes counts such a frame as mid-refresh. Now and then, NVIDIA's driver or
the display holds a flip for about 1.4 ms. The limiter lets the next frame go the cap's interval
after it let that one go, whenever the display took it, so a frame that waited in the limiter can
get to the display less than a refresh interval after the late one. The longer frames wait in the
limiter, the more of them do. A frame that doesn't wait there starts the fixed time after the late
one got to the screen, so few do.

### Other ways to time frames

With a test build, over 30 seconds of each:

| Design                                                  | Frames a second | Input latency   | Mid-refresh |
| ------------------------------------------------------- | --------------- | --------------- | ----------- |
| The pacer: 7.62 ms after the waitable                   | 116.0           | 5.15 ms         | 4 to 7      |
| 8.02 ms after the waitable                              | 115.0 to 115.8  | 4.79 to 4.92 ms | 0 to 2      |
| 8.02 ms after `Present` returns                         | 116.0           | 4.96 ms         | 9           |
| The last pacer: from the quickest of 8, 0.1 ms late     | 112.9           | 4.89 ms         | 1           |
| No pacer, only NVIDIA's limiter                         | 116.0           | 12.7 ms         | 20          |

Without the pacer, the input latency is the PerfBar's.

`Present` returns as the limiter lets a frame go, before the waitable signals, so timed from it,
frames get to the limiter sooner, and come at the cap. But they don't follow the display, and after
a late flip, they pile into it. With the same test build spinning in some frames between their input
and their present, over 15 seconds of each, the frames a second, and how many came mid-refresh:

| Design                          | 5 ms slower, 1 a second | 0.5 ms slower, every third |
| ------------------------------- | ----------------------- | -------------------------- |
| The pacer: 0.9 ms               | 115.2, 4                | 115.7, 3                   |
| 0.5 ms worst frame time         | 114.6, 0                | 113.2, 0                   |
| 0.7 ms worst frame time         | 115.1, 0                | 114.8, 2                   |
| 1.0 ms worst frame time         | 115.3, 16               | 115.9, 3                   |
| 8.02 ms after `Present` returns | 115.4, 45               | 114.9, 16                  |
| The last pacer                  | 112.2, 1                | 110.5, 0                   |
| No pacer                        | 116.0, 18               | 116.0, 12                  |

A paced frame after a slow one starts as much later, so a 5 ms slow frame each second costs about
0.8 frames a second, and with every third frame 0.5 ms slower, the frame after each slow one is
late by the part of it that the worst frame time doesn't cover. Without the pacer, frames wait about
8 ms in the limiter, which covers them, at 12.7 ms of input latency. With the slow frames, the
pacer's input latency was 5.25 ms and 5.19 ms.

## Checking for a variable refresh rate

Windows doesn't say whether a display's G-SYNC is on, and without it, the pacer would make things
worse: at a fixed 120 Hz, frames under the display's rate wait for refreshes, and some show for two.
So a run in the foreground checks, as it starts (`application/variable_refresh.rs`). For its first
second of frames while the window has focus and fills its display, the pacer keeps them to 5/6 of
the refresh rate, 100 a second at 120 Hz, and [Library/scan-line](../Library/scan-line/README.md)
reads when the display's refreshes start, with `D3DKMTGetScanLine`. With a variable refresh rate,
the display refreshes as each frame comes, about 10 ms apart. With a fixed one, it refreshes every
8.33 ms, whatever the frames do, so its refreshes are always a whole number of refresh intervals
apart, to within the scan line's 50 µs or so for each refresh's start. Ten intervals, in a row or
not, more than 0.05 of a refresh interval from a whole number mean that the display follows the
frames. The pacer then goes to the cap, and the program takes it that the display keeps its variable
refresh rate. Otherwise, the program says what it measured on standard error, and to turn G-SYNC on,
and exits with a failure.

An earlier rule wanted ten refreshes in a row from 1.1 to 1.9 refresh intervals apart. Frames that
came unevenly failed it with G-SYNC on: with every third frame 0.5 ms slower, refreshes came 8.6 to
11.1 ms apart, and 10 of 16 starts failed. With the rule above, and frames timed from the screen,
34 starts out of 34 passed: 10 as they are, 16 with every third frame 0.5 ms slower, and 8 with
every 20th frame 5 ms slower.

For the first 55 ms or so with focus, Windows composes the window's frames, at the display's fixed
rate, before it gives them to the display directly, and the display follows them from then. Losing
focus, like with Alt+Tab, starts the second again, as G-SYNC for full screen stops meanwhile: with
the window behind another, its frames were at the display's refreshes. Scripted and `--no-activate`
runs don't check, and don't pace.

The scan line's sampler waits 20 microseconds between its reads. Reads back to back hold up the
presents of the process that makes them: with them, a third of the check's frames were late, and
the display refreshed at fixed times, so that the check failed with G-SYNC on.

## Results

SpinningCarTest2 in the foreground on a laptop's RTX 5090, with NVIDIA's driver 621.47, on CVVNY2,
a 2560 × 1440 PA278QGV at 120 Hz over HDMI, with the NVIDIA settings above, with a mouse moving in
circles, switching the pacer with `F5`. The frames and the screen times are FrameTimes
`--scan-line`'s, the latency the PerfBar's:

| Setup          | Seconds | Frames a second | Frame interval, median and maximum | Refreshes apart | Mid-refresh | Late | Input latency |
| -------------- | ------- | --------------- | ---------------------------------- | --------------- | ----------- | ---- | ------------- |
| Pacer on       | 15      | 116.0           | 8.62 ms, 9.42 ms                   | 8.62 ms         | 0           | 0    | 5.2 ms        |
| Pacer off      | 10      | 116.0           | 8.62 ms, 17.54 ms                  | 8.62 ms         | 5           | -    | 12.8 ms       |
| Pacer on again | 15      | 116.0           | 8.62 ms, 9.87 ms                   | 8.62 ms         | 0           | 0    | 5.2 ms        |

With the pacer, a mouse's readings come evenly through each 8.62 ms, so they wait for the next
frame's start 4.3 ms on average, and the frame reaches the screen about 0.9 ms after it starts, most
of it waiting in the limiter: 5.2 ms. Without the pacer, one frame came 17.54 ms after the last. In
every setup, the screen times were 0.45 ms before the first line of the refresh that showed them
(0.43 to 0.46 ms for the 5th to 95th percentiles), the rest of the vertical blank. A frame that came
mid-refresh waited for the scanout's end, a fraction of a millisecond, and didn't tear.

The check passed in each start, in its first second with focus. After Alt+Tab to a window on another
display, the display still took the window's frames in an overlay plane, and the pacer kept them to
116.0 a second, at 5.3 ms, and 116.0 a second, at 5.2 ms, back with focus. With the last pacer,
which timed the frames that Windows composes as this one does, Windows composed the window's frames
with it behind another, which came 116.0 a second, and switched back, its latency was 4.8 ms again.
With G-SYNC off for the display, the check's refreshes were 8.33 ms apart, a whole refresh interval,
and the PerfBar said `Flip = at refresh` and `Late = 6` during it. The program exited after its
second, three times out of three, with an earlier pacer and the earlier rule, which fails such
refreshes as the rule above does, and `HumanRun.cmd`'s window said why, and waited for a key:

```text
SpinningCarTest2: It needs a variable refresh rate, like G-SYNC, on 9XH36C (PA278QGV), which it checks as it starts: as it drew 100 frames a second, the display refreshed every 8.33 ms (the median), not with each frame, every 10.00 ms. Turn on G-SYNC for this display in the NVIDIA app or the NVIDIA Control Panel, for full screen mode, and run it again.

error: process didn't exit successfully: `...\spinning-car-test-2.exe --display Primary` (exit code: 1)
Press any key to continue . . .
```

A gui-2 program has no console of its own, so it attaches to the console of the process that
started it, like cargo's, before it says why it can't start: Windows drops what a process writes to
a console that it isn't attached to.

## Checking it

The PerfBar says `Pacer = 116.0` and `Late = 0` once the check passes, and the input latency, which
drops by about 8 ms as `F5` switches the pacer on. [FrameTimes](../Program/frame-times/README.md)
measures a running program's frames, and with `--scan-line`, checks its screen times against the
display's scan line:

```powershell
cargo run --release -p frame-times -- spinning-car-test-2 --seconds 10 --scan-line Primary
```

With the pacer, the frames and the refreshes should both be 8.62 ms apart, 116.0 a second, and
nearly every screen time at a refresh, 0.45 ms before its first line.

A script that tests a program with keys that it sends with `SendInput` should send one that the
program ignores first, like Shift: GameInput connects a keyboard for sent keys as the first one
comes, about 0.6 s later, and the program never reads that first key.

## What it doesn't do

- **G-SYNC that's switched off while a program runs.** The check runs once, as the program starts.
  Without G-SYNC, frames wait for the display's fixed refreshes, and come unevenly.
- **Max Frame Rate under the cap.** The pacer takes it that NVIDIA's limiter is at the cap, or off.
  At a lower one, like 100 at 120 Hz, the limiter would hold every frame.
- **Library/gui-1,** whose main loop is the same, without a pacer.
- **Vendors' own latency modes,** like NVIDIA Reflex, which need the vendor's SDK.

## The designs that it replaced

The first pacer timed each frame from when the waitable signaled, to start it a `FrameBudget`
before the display's next refresh, at the display's full rate. On G-SYNC at the display's full rate,
the signal, like PresentMon's screen time, came 3 to 7 ms before the display took the frame, as
NVIDIA's driver lets one flip go at most every refresh interval and reports each as it lets it go.
Its frames were timed from the wrong time, and at the full rate, they still waited for refreshes,
as with a fixed one. At the cap, the driver lets each frame go as it gets there, and the signal
says when.

The next started frames on a fixed schedule, at the cap, and then 0.15 ms a frame slower, at 114 a
second, and used the waitable only to start a frame later after a slow one. NVIDIA's limiter held
the frames after any that got to the screen late: at exactly the cap, after one present that got to
the screen 1.3 ms late, it held every later frame, by 1.3 ms at first, and by 0.1 ms less each
second, and at 114 a second, it held the 30 or so after a 5 ms slow frame.

The last had each frame get to the limiter 0.1 ms after the limiter could let it go: the cap's
interval and 0.1 ms after the waitable signaled, less the quickest that one of the last 8 frames
took from its start to the screen, which it learned as the program ran. The limiter didn't hold its
frames, but they came about 113 a second. Without the 0.1 ms, NVIDIA's driver or the display
sometimes held a present that came within about 0.1 ms of a refresh interval after the last frame
got to the screen, by about 1.4 ms: 1.5% of the frames, with a 5 ms slow frame each second.
