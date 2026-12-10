# Frame pacer

[Library/gui-2](../Library/gui-2/README.md)'s main loop paces its frames for G-SYNC. It times each
frame from when DXGI's frame latency waitable object says that the last one got to the screen: the
next starts as late as it can and still get to NVIDIA's frame rate limiter as the limiter can let
it go, at NVIDIA's cap for G-SYNC, 116 frames a second on a 120 Hz display. Each frame then reaches
a display that's ready for it, and passes the limiter without being held, so the input that it read
is as fresh as it can be. On SpinningCarTest2, with the NVIDIA settings below, this cuts the
PerfBar's input latency from 12.8 ms to 4.7 ms. As a program starts, it checks that its display
has a variable refresh rate, which the pacer needs, and exits if it doesn't.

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

With the pacer, a frame starts so that it gets to the limiter just after the limiter can let it go,
and goes to the screen at once.

gui-2's frames always present with vertical sync. With NVIDIA's vertical sync on, the driver syncs
every flip whatever the program asks anyway: while gui-2's programs could switch their own off,
SpinningCarTest2's frames and latency were the same with it off, and no frame tore, so the switch
is gone.

## Timing from the screen

The loop presents a frame, then waits for DXGI's frame latency waitable object, waking for window
messages. It signals as the driver lets the frame go to the display, so the time that the wait ends
is when the frame got to the screen. `application/pacer.rs` then has the next frame start:

$$
t_{next} = t_{screen} + \frac{1}{R} + m - d_{quickest}
$$

where `R` is NVIDIA's cap for G-SYNC with vertical sync, as its Reflex and Ultra Low Latency modes
set it, for a display at `r` Hz, `m` is a margin of 0.1 ms, and `d_quickest` is the quickest that
one of the last 8 frames took from its time to the screen:

$$
R = r - \frac{r^2}{3600}
$$

| Refresh rate | Cap      | Cap's interval | Refresh interval |
| ------------ | -------- | -------------- | ---------------- |
| 60 Hz        | 59       | 16.95 ms       | 16.67 ms         |
| 120 Hz       | 116      | 8.62 ms        | 8.33 ms          |
| 144 Hz       | 138.24   | 7.23 ms        | 6.94 ms          |
| 240 Hz       | 224      | 4.46 ms        | 4.17 ms          |

The limiter lets a frame go no sooner than the cap's interval after the last one, and a frame takes
at least about as long as the quickest of the last few to get to it, so a frame that starts then
gets there the margin after the limiter can let it go, or a little more, by as much as it's slower
than the quickest. The cap's interval is longer than a refresh, so the display is ready for it too.
A frame that's slow, by however much, gets to the screen late, and the next starts that much later,
instead of being held. A frame's time is when it was due, not the few microseconds later that it
started, as the next starts as late. On SpinningCarTest2, frames came 8.77 to 8.79 ms apart: the
cap's 8.62 ms, the margin's 0.1 ms, and 0.05 ms or so that frames took longer than the quickest.

The loop sleeps until a frame's time on a Windows 11 high-resolution waitable timer, waking at once
for window messages, and spins its last 1.5 ms, so that the frame starts within a few microseconds
of its time. Then it waits for the GPU to finish the last frame, and for DXGI to take another, as it
does without the pacer, but at a frame's time, both are ready: the wait is only a backstop. Then the
frame reads its input, and is drawn and presented. A frame that starts more than 0.25 ms after its
time, while the GPU or DXGI weren't ready, is late, and the PerfBar's `Late` counts it.

The pacer starts again, with the next frame at once, as the window is restored after being
minimized, or resized, and as the pacer is switched on again, and forgets how long the last
frames took to get to the screen. A change of the display's refresh rate makes a new pacer at the
new rate's cap.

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

### The quickest of the last 8

The quickest of the last 8 frames is how long the next frame most likely takes at least: a slow
frame or two, or one that the limiter held, aren't the quickest, and a program whose frames take
longer from now on is paced by its new times after 8 frames. Starting each frame a fixed budget of
0.7 ms before the limiter could let it go, instead, gave 5.3 ms: the budget had to cover the
slowest frame's way there, and the limiter held the quicker ones for the rest, so their presents
took 0.9 ms on average to get to the screen, against 0.3 ms.

### The margin

Without the margin, NVIDIA's driver or the display sometimes held a present that came within about
0.1 ms of a refresh interval after the last frame got to the screen, until about 10.06 ms after it.
PresentMon showed that the GPU had finished such a frame in 0.2 to 0.34 ms, as it did the others,
and that it didn't wait in `Present`. It happened only in runs with slow frames: with a 5 ms slow
frame each second, it held 10% to 17% of the presents that came 8.33 to 8.38 ms after the last
frame's screen time, about 1% of those 8.38 to 8.43 ms after it, and none later. With a test build
that spun in every 116th frame between its input and its present, the presents that took over 1 ms
to get to the screen were:

| Margin  | Frames a second | No slow frames | 5 ms slower, 1 a second |
| ------- | --------------- | -------------- | ----------------------- |
| 0       | 114.7           | 0.1%           | 1.5%                    |
| 0.10 ms | 113.4           | 0.1%           | 0%                      |
| 0.15 ms | 112.8           | 0%             | 0.1%                    |

The margin makes each frame's input older by half of it on average, 0.05 ms.

### With slow frames

With the same test build, the PerfBar's input latency, and the share of presents that took over
1 ms to get to the screen, for each design that the pacer had:

| Slow frames                 | Schedule at 116 | Schedule at 114 | From the screen |
| --------------------------- | --------------- | --------------- | --------------- |
| None                        | 4.77 ms, 0.1%   | 4.78 ms, 0%     | 4.82 ms, 0.1%   |
| 1.5 ms slower, 1 a second   | 6.25 ms, 99.1%  | 4.79 ms, 3.6%   | 4.79 ms, 0%     |
| 0.5 ms slower, every third  | 10.74 ms, 100%  | 5.10 ms, 0.1%   | 5.04 ms, 0%     |
| 5 ms slower, 1 a second     | -               | 5.58 ms, 23.5%  | 4.87 ms, 0%     |

On a fixed schedule at exactly the cap, the pacer's frames were only about 0.9 µs a frame further
apart than the limiter's interval: after one present that got to the screen 1.3 ms late, the
limiter held every later frame, by 1.3 ms at first, and by 0.1 ms less each second. 0.15 ms a frame
further apart, at 114 a second, frames caught up with the limiter by 0.15 ms each, but after a 5 ms
slow frame, the next 30 or so were still held. Timed from the screen, the frame after a slow one
starts later instead, and none is held. The latencies are the PerfBar's over each run's last second,
which vary by about 0.1 ms from run to run.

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

SpinningCarTest2 in the foreground on a laptop's RTX 5090, with NVIDIA's driver 621.47, on a
2560 × 1440 PA278QGV at 120 Hz with the NVIDIA settings above, with a mouse moving in circles,
switching the pacer with `F5`. The frames and the screen times are FrameTimes `--scan-line`'s over
10 seconds, the latency the PerfBar's:

| Setup                                      | Frames a second | Frame interval, median and maximum | Refreshes apart | Late | Input latency |
| ------------------------------------------ | --------------- | ---------------------------------- | --------------- | ---- | ------------- |
| Pacer on                                   | 113.5           | 8.80 ms, 9.25 ms                   | 8.80 ms         | 0    | 4.8 ms        |
| Pacer off                                  | 116.0           | 8.62 ms, 9.35 ms                   | 8.62 ms         | -    | 12.8 ms       |
| Pacer on again, after `Ctrl+Shift+Alt+F10` | 113.8           | 8.78 ms, 10.31 ms                  | 8.78 ms         | 0    | 4.8 ms        |

Before gui-2's frames always waited for vertical sync, `Ctrl+Shift+Alt+F10` switched the program's
own off, and now changes nothing. With it off, the pacer gave 113.8 frames a second and 4.6 ms, and
without the pacer, 116.0 frames a second and 12.9 ms, within a run's noise of the same runs with it
on.

With the pacer, a mouse's readings come evenly through each 8.8 ms, so they wait for the next
frame's start 4.4 ms on average, and the frame reaches the display 0.3 ms later: 4.7 ms. In every
setup, the screen times were 0.45 ms before the first line of the refresh that showed them (0.43 to
0.47 ms for the 5th to 95th percentiles), the rest of the vertical blank. With the pacer, none came
while the display was still scanning out the last frame. Without it, 6 in 10 seconds did. Such a
frame waits for the scanout's end, a fraction of a millisecond, and doesn't tear.

The check passed in each start, in its first second with focus. Switched away from with Alt+Tab,
Windows composed the window's frames, which came 116.0 a second, and switched back, its latency was
4.8 ms again. With G-SYNC off for the display, the check's refreshes were 8.33 ms apart, a whole
refresh interval, and the PerfBar said `Flip = at refresh` and `Late = 6` during it. The program
exited after its second, three times out of three, with an earlier pacer and the earlier rule,
which fails such refreshes as the rule above does, and `HumanRun.cmd`'s window said why, and waited
for a key:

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

With the pacer, the frames and the refreshes should both be about 8.8 ms apart, and nearly every
screen time at a refresh, 0.45 ms before its first line.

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
the frames after any that got to the screen late, as [With slow frames](#with-slow-frames) says.
