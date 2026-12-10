# Frame pacer

[Library/gui-2](../Library/gui-2/README.md)'s main loop paces its frames for G-SYNC with vertical
sync on. It starts them on a fixed schedule, at NVIDIA's cap for G-SYNC: 116 frames a second on a
120 Hz display. Each frame reaches a display that's ready for it, so none waits in DXGI's queue for
a refresh. On SpinningCarTest2, this cuts the PerfBar's input latency from 18.4 ms to 4.6 ms,
without tearing. As a program starts, it checks that its display has a variable refresh rate,
which the pacer needs, and exits if it doesn't.

## Why frames wait

With vertical sync, a frame waits for the display's next refresh. With G-SYNC, the display has a
variable refresh rate: it waits in its vertical blank until a frame comes, and starts a refresh for
it at once. But it can't refresh more often than its highest rate, 120 Hz on the displays here, so
a frame that comes less than 8.33 ms after the last refresh started waits for the display to be
ready.

Without the pacer, gui-2's loop starts a frame as soon as DXGI can take another, which with a
maximum frame latency of 1 is as soon as the last one went to the screen. A frame takes far less
than a refresh to draw, so it reaches DXGI long before the display can take it, and waits there. The
display refreshes at its highest rate, as with a fixed one, and each frame's input is most of a
refresh old by the time that it's drawn, and older by the time that it shows.

With the pacer, frames start 1/116 s apart, 8.62 ms, 0.29 ms more than a refresh. Each comes after
the display finished its last refresh, and it takes it at once.

## The schedule

`application/pacer.rs` starts a frame every `1 / R` seconds on the performance counter, where `R`
is NVIDIA's cap for G-SYNC with vertical sync, as its Reflex and Ultra Low Latency modes set it,
for a display at `r` Hz:

$$
R = r - \frac{r^2}{3600}
$$

| Refresh rate | Cap      | Frame interval | Refresh interval |
| ------------ | -------- | -------------- | ---------------- |
| 60 Hz        | 59       | 16.95 ms       | 16.67 ms         |
| 120 Hz       | 116      | 8.62 ms        | 8.33 ms          |
| 144 Hz       | 138.24   | 7.23 ms        | 6.94 ms          |
| 240 Hz       | 224      | 4.46 ms        | 4.17 ms          |

The loop sleeps until a frame's time on a Windows 11 high-resolution waitable timer, waking at once
for window messages, and spins its last 1.5 ms, so that the frame starts within a few microseconds
of its time. Then it waits for the GPU to finish the last frame, and for DXGI to take another, as it
does without the pacer, but at a frame's time, both are ready: the wait is only a backstop. Then the
frame reads its input, and is drawn and presented.

Each frame's time is an interval after the last one's time, not after it started, so that the few
microseconds that each starts late don't add up. A frame that starts more than 0.25 ms after its
time is late, like after a hitch, or when the GPU or DXGI weren't ready, and the PerfBar's `Late`
counts it. The schedule then starts again from it: the next frame is an interval after it, and the
pacer doesn't catch up with frames closer together, which would reach the display before it's
ready.

The schedule starts again, with the next frame at once, as the window is restored after being
minimized, or resized, and as vertical sync or the pacer is switched. A change of the display's
refresh rate makes a new pacer at the new rate's cap. With vertical sync off, frames aren't paced:
they present as soon as they're drawn, and may tear, for the lowest latency.

Programs can switch the pacer off and on with `Context::toggle_frame_pacer()`, which `F5` does in
SpinningCarTest2, to compare the latency with it and without it. The PerfBar's `Pacer` says the
frames a second that it starts, like `116.0`, or `off`.

### The margin

At 120 Hz, frames start 0.29 ms more than a refresh apart, but the time from a frame's start to the
display varies more than that: from 0.19 ms to 0.67 ms on SpinningCarTest2 (the 5th and 95th
percentiles), and up to 1.2 ms. So a frame that reaches the display faster than the last one can
come less than a refresh after it: 10% of them did in a run of 15 seconds. Most still come in the
display's vertical blank, which it takes at once. The rest, 2% in that run, and from none to 6% in
runs of 5 or 10 seconds, come while the display is still scanning out the last frame, 0.1 to 0.5 ms
before its end, and wait for it: a fraction of a millisecond, not a whole refresh. They don't tear,
as vertical sync holds them for the blank.

The driver's flip queue log, which the PerfBar's latency comes from (see
[Library/present-timing](../Library/present-timing/README.md#the-flip-queue-log)), stamps such a
frame as the driver queues its flip, not as the display takes it, so those frames' latencies read
0.1 to 0.5 ms low, which changes the mean by about 0.01 ms. FrameTimes `--scan-line` counts them as
`Mid-refresh`.

## Checking for a variable refresh rate

Windows doesn't say whether a display's G-SYNC is on, and without it, the pacer would make things
worse: at a fixed 120 Hz, 116 frames a second would have one frame in 29 shown for two refreshes. So
a run in the foreground checks, as it starts (`application/variable_refresh.rs`). For its first
second of frames while the window has focus and fills its display, the pacer starts them at 5/6 of
the refresh rate, 100 a second at 120 Hz, whatever vertical sync is, and
[Library/scan-line](../Library/scan-line/README.md) reads when the display's refreshes start, with
`D3DKMTGetScanLine`. With a variable refresh rate, the display refreshes as each frame comes, 10 ms
apart. With a fixed one, it refreshes every 8.33 ms, whatever the frames do. Ten refreshes in a row
from 1.1 to 1.9 refresh intervals apart mean that it's variable. The pacer then goes to the cap, and
the program takes it that the display keeps its variable refresh rate. Otherwise, the program says
what it measured on standard error, and to turn G-SYNC on, and exits with a failure.

For the first 55 ms or so with focus, Windows composes the window's frames, at the display's fixed
rate, before it gives them to the display directly, and the display follows them from then. Losing
focus, like with Alt+Tab, starts the second again, as G-SYNC for full screen stops meanwhile: with
the window behind another, its frames were at the display's refreshes. Scripted and `--no-activate`
runs don't check, and don't pace.

The scan line's sampler waits 20 microseconds between its reads. Reads back to back hold up the
presents of the process that makes them: with them, a third of the check's frames were late, and
the display refreshed at fixed times, so that the check failed with G-SYNC on.

## Results

SpinningCarTest2 in the foreground on a laptop's RTX 5090, with NVIDIA's driver 32.0.16.2147, on a
2560 × 1440 PA278QGV at 120 Hz with G-SYNC on, with a mouse moving in circles. The frames and the
screen times are FrameTimes `--scan-line`'s, the latency the PerfBar's:

| Setup                 | Frames a second | Frame interval, median and maximum | Refreshes apart | Late | Input latency |
| --------------------- | --------------- | ---------------------------------- | --------------- | ---- | ------------- |
| Startup check         | 100             | 10.00 ms, 10.55 ms                 | 9.99 ms         | 1    | 6.6 ms        |
| Pacer on, VSync on    | 116.0           | 8.61 ms, 9.59 ms                   | 8.61 ms         | 0    | 4.7 ms        |
| Pacer off, VSync on   | 120.0           | 8.33 ms, 8.38 ms                   | 8.33 ms         | -    | 18.4 ms       |
| Pacer on again        | 116.0           | 8.62 ms, 9.18 ms                   | 8.62 ms         | 0    | 4.6 ms        |
| VSync off             | 3666.6          | 0.26 ms, 1.10 ms                   | 8.33 ms         | -    | 0.40 ms       |

The startup check's frames are from a run that paced them at 100 a second for longer, as the check
does, from 1 s after it started, and its Late and latency from the PerfBar during a real check.

With the pacer, a mouse's readings come evenly through each 8.62 ms, so they wait for the next
frame's start 4.31 ms on average, and the frame reaches the display 0.3 ms later: 4.6 ms. In every
setup with vertical sync on, the screen times were 0.45 ms before the first line of the refresh that
showed them (0.43 to 0.47 ms for the 5th to 95th percentiles), the rest of the vertical blank, for
all but the frames that waited for the scanout's end. With vertical sync off, frames tore, as they
should.

The check, run on all three of the machine's displays, passed on each in its first second with
focus. Switched away from with Alt+Tab during it, the program kept running, and checked again as it
came back. With G-SYNC off for the display, the check's refreshes were 8.33 ms apart, and the
PerfBar said `Flip = at refresh` and `Late = 6` during it. The program exited after its second,
three times out of three, and `HumanRun.cmd`'s window said why, and waited for a key:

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
drops by about 14 ms as `F5` switches the pacer on. [FrameTimes](../Program/frame-times/README.md)
measures a running program's frames, and with `--scan-line`, checks its screen times against the
display's scan line:

```powershell
cargo run --release -p frame-times -- spinning-car-test-2 --seconds 10 --scan-line Primary
```

With the pacer, the frames and the refreshes should both be 8.62 ms apart, and nearly every screen
time at a refresh, 0.45 ms before its first line.

## What it doesn't do

- **G-SYNC that's switched off while a program runs.** The check runs once, as the program starts.
  Without G-SYNC, the pacer keeps starting 116 frames a second, and with vertical sync at a fixed
  120 Hz, frames wait for refreshes, and some are late.
- **Frames that take longer than the interval.** Each is late, and the schedule starts again after
  it: the frames are as far apart as they take.
- **Library/gui-1,** whose main loop is the same, without a pacer.
- **Vendors' own latency modes,** like NVIDIA Reflex, which need the vendor's SDK.

## The design that it replaced

The first pacer timed each frame from when DXGI's frame latency waitable object signaled that the
last frame was on the screen, to start it a `FrameBudget` before the display's next refresh, at the
display's full rate. On G-SYNC at the display's full rate, the signal, like PresentMon's screen
time, came 3 to 7 ms before the display took the frame, as NVIDIA's driver lets one flip go at most
every refresh interval and reports each as it lets it go. Its frames were timed from the wrong time,
and at the full rate, they still waited for refreshes, as with a fixed one. Starting frames below
the full rate, at the cap, keeps G-SYNC's display waiting for frames, instead of frames waiting for
it, and needs no signal at all.
