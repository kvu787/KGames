# Frame pacer

[Library/gui-2](../Library/gui-2/README.md)'s main loop paces its frames for G-SYNC. It starts them
on a fixed schedule, 0.15 ms a frame slower than NVIDIA's cap for G-SYNC: 114 frames a second on a
120 Hz display. Each frame reaches a display that's ready for it, and passes NVIDIA's frame rate
limiter without being held, so the input that it read is as fresh as the schedule allows. After a
slow frame, the next one starts later, by as much as the limiter would have held it. On
SpinningCarTest2, with the NVIDIA settings below, this cuts the PerfBar's input latency from
12.8 ms to 4.7 ms. As a program starts, it checks that its display has a variable refresh rate,
which the pacer needs, and exits if it doesn't.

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

With the pacer, frames start 1/114 s apart, 8.77 ms: 0.15 ms more than the limiter's interval, and
0.44 ms more than a refresh. Each comes once both are ready for it, and goes to the screen at once.

With NVIDIA's vertical sync on, the driver syncs every flip, whatever the program asks, so the pacer
runs whatever the program's own vertical sync is. On SpinningCarTest2, the frames and the latency
were the same with it off, and no frame tore.

## The schedule

`application/pacer.rs` starts a frame every `1 / P` seconds on the performance counter. `R` is
NVIDIA's cap for G-SYNC with vertical sync, as its Reflex and Ultra Low Latency modes set it, for a
display at `r` Hz, and the pacer's frames are `m = 0.15 ms` further apart than the cap's:

$$
R = r - \frac{r^2}{3600}, \qquad \frac{1}{P} = \frac{1}{R} + m
$$

| Refresh rate | Cap      | Cap's interval | Pacer's rate | Pacer's interval | Refresh interval |
| ------------ | -------- | -------------- | ------------ | ---------------- | ---------------- |
| 60 Hz        | 59       | 16.95 ms       | 58.48        | 17.10 ms         | 16.67 ms         |
| 120 Hz       | 116      | 8.62 ms        | 114.02       | 8.77 ms          | 8.33 ms          |
| 144 Hz       | 138.24   | 7.23 ms        | 135.43       | 7.38 ms          | 6.94 ms          |
| 240 Hz       | 224      | 4.46 ms        | 216.72       | 4.61 ms          | 4.17 ms          |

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
refresh rate makes a new pacer at the new rate.

Programs can switch the pacer off and on with `Context::toggle_frame_pacer()`, which `F5` does in
SpinningCarTest2, to compare the latency with it and without it. The PerfBar's `Pacer` says the
frames a second that it starts, like `114.0`, or `off`.

### The margin

NVIDIA's limiter counts its interval from when it let the last frame go, not on a fixed schedule,
so a frame that it lets go late moves every frame after it later, and a frame that comes sooner
than its interval after the last waits. At 116 frames a second, the pacer's frames were only about
0.9 µs a frame further apart than the limiter's interval. After one present that got to the screen
1.3 ms late, the limiter held every later frame, by 1.3 ms at first, and by 0.1 ms less each second.
And a frame whose way to the screen was quicker than the last one's waited for the difference.

0.15 ms further apart, frames catch up with the limiter by 0.15 ms each: after a frame 1.5 ms late,
the next ten wait less and less. And frames whose way to the screen is up to 0.15 ms quicker than
the last one's don't wait at all. With a test build that spun in some frames between their input
and their present, the PerfBar's input latency and the share of presents that took over 1 ms to get
to the screen were:

| Frames a second | Margin  | No slow frames  | 1.5 ms slower, 1 a second | 0.5 ms slower, every third |
| --------------- | ------- | --------------- | ------------------------- | -------------------------- |
| 116.0           | 0       | 4.77 ms, 0.1%   | 6.25 ms, 99.1%            | 10.74 ms, 100%             |
| 114.7           | 0.10 ms | -               | 4.81 ms, 5.7%             | -                          |
| 114.0           | 0.15 ms | 4.78 ms, 0%     | 4.79 ms, 3.6%             | 5.10 ms, 0.1%              |
| 112.7           | 0.25 ms | -               | 4.84 ms                   | 5.21 ms                    |

A bigger margin only makes each frame's input older, by half the extra margin on average.

### After a slow frame

A frame that's much slower than the margin, like by 5 ms, gets to the screen that much late, and
the limiter holds the frames after it until they've caught up, by 0.15 ms each. With one such frame
a second, 23.5% of the presents took over 1 ms to get to the screen, and the latency was 5.6 ms.

So the loop waits for DXGI's frame latency waitable object after each paced frame, which signals as
the driver lets the frame go to the display. The next frame starts no sooner than the cap's interval
after that, less the quickest that one of the last 8 frames took from its time to the screen.
Frames that got there within the margin of the quickest keep the schedule as it is. One that's
later moves the next frame later by the rest: it starts about when the limiter would have let it go
anyway, with fresher input, and isn't held. With the same test build:

| Slow frames                 | Schedule alone  | Schedule and screen times |
| --------------------------- | --------------- | ------------------------- |
| None                        | 4.78 ms, 0%     | 4.68 ms, 0.1%             |
| 1.5 ms slower, 1 a second   | 4.79 ms, 3.6%   | 4.80 ms, 0%               |
| 0.5 ms slower, every third  | 5.10 ms, 0.1%   | 5.07 ms, 0%               |
| 5 ms slower, 1 a second     | 5.58 ms, 23.5%  | 4.91 ms, 0.4%             |

The latencies are the PerfBar's over each run's last second, which vary by about 0.1 ms from run to
run. Without slow frames, the frames came 113.7 a second instead of 114.0, as the few that got to
the screen late start the next later instead of having it held.

That's only while the window has focus and fills its display, as for the check below, when G-SYNC
for full screen gives the frames to the display directly. Otherwise, Windows composes them at the
display's fixed refreshes, and a frame gets to the screen at the next refresh, whenever the driver
let it go: timed from those, frames came 90 a second, so the schedule then goes on alone.

## Checking for a variable refresh rate

Windows doesn't say whether a display's G-SYNC is on, and without it, the pacer would make things
worse: at a fixed 120 Hz, 114 frames a second would have one frame in 19 shown for two refreshes.
So a run in the foreground checks, as it starts (`application/variable_refresh.rs`). For its first
second of frames while the window has focus and fills its display, the pacer starts them at 5/6 of
the refresh rate, 100 a second at 120 Hz, whatever vertical sync is, and
[Library/scan-line](../Library/scan-line/README.md) reads when the display's refreshes start, with
`D3DKMTGetScanLine`. With a variable refresh rate, the display refreshes as each frame comes, about
10 ms apart. With a fixed one, it refreshes every 8.33 ms, whatever the frames do, so its refreshes
are always a whole number of refresh intervals apart, to within the scan line's 50 µs or so for each
refresh's start. Ten intervals, in a row or not, more than 0.05 of a refresh interval from a whole
number mean that the display follows the frames. The pacer then goes to its rate, and the program
takes it that the display keeps its variable refresh rate. Otherwise, the program says what it
measured on standard error, and to turn G-SYNC on, and exits with a failure.

An earlier rule wanted ten refreshes in a row from 1.1 to 1.9 refresh intervals apart. Frames that
came unevenly failed it with G-SYNC on: with every third frame 0.5 ms slower, refreshes came 8.6 to
11.1 ms apart, and 10 of 16 starts failed. With the rule above, 34 starts out of 34 passed: 10 as
they are, 16 with every third frame 0.5 ms slower, and 8 with every 20th frame 5 ms slower.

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
switching the pacer with `F5`, and the program's own vertical sync with `Ctrl+Shift+Alt+F10`. The
frames and the screen times are FrameTimes `--scan-line`'s over 10 seconds, the latency the
PerfBar's:

| Setup                 | Frames a second | Frame interval, median and maximum | Refreshes apart | Late | Input latency |
| --------------------- | --------------- | ---------------------------------- | --------------- | ---- | ------------- |
| Pacer on, VSync on    | 113.8           | 8.78 ms, 9.33 ms                   | 8.78 ms         | 1    | 4.7 ms        |
| Pacer off, VSync on   | 116.0           | 8.62 ms, 9.26 ms                   | 8.62 ms         | -    | 12.7 ms       |
| Pacer on again        | 113.9           | 8.77 ms, 9.21 ms                   | 8.77 ms         | 0    | 4.7 ms        |
| Pacer on, VSync off   | 113.9           | 8.77 ms, 9.07 ms                   | 8.77 ms         | 0    | 4.6 ms        |
| Pacer off, VSync off  | 116.0           | 8.62 ms, 9.28 ms                   | 8.62 ms         | -    | 12.8 ms       |
| Pacer on, VSync on    | 113.9           | 8.77 ms, 9.20 ms                   | 8.77 ms         | 0    | 4.7 ms        |

With the pacer, a mouse's readings come evenly through each 8.77 ms, so they wait for the next
frame's start 4.39 ms on average, and the frame reaches the display 0.3 ms later: 4.7 ms. In every
setup, the screen times were 0.45 ms before the first line of the refresh that showed them (0.43 to
0.46 ms for the 5th to 95th percentiles), the rest of the vertical blank. With the pacer, none or one
in 10 seconds came while the display was still scanning out the last frame, in this run and another
like it. Without it, 3 to 8 did. Such a frame waits for the scanout's end, a fraction of a
millisecond, and doesn't tear.

The check passed in each start, in its first second with focus. Switched away from with Alt+Tab,
the window's frames stayed at 114 a second, and minimized and restored, its latency was 4.8 ms
again. With G-SYNC off for the display, the check's refreshes were 8.33 ms apart, a whole refresh
interval, and the PerfBar said `Flip = at refresh` and `Late = 6` during it. The program exited
after its second, three times out of three, with the earlier rule, which fails such refreshes as the
rule above does, and `HumanRun.cmd`'s window said why, and waited for a key:

```text
SpinningCarTest2: It needs a variable refresh rate, like G-SYNC, on 9XH36C (PA278QGV), which it checks as it starts: as it drew 100 frames a second, the display refreshed every 8.33 ms (the median), not with each frame, every 10.00 ms. Turn on G-SYNC for this display in the NVIDIA app or the NVIDIA Control Panel, for full screen mode, and run it again.

error: process didn't exit successfully: `...\spinning-car-test-2.exe --display Primary` (exit code: 1)
Press any key to continue . . .
```

A gui-2 program has no console of its own, so it attaches to the console of the process that
started it, like cargo's, before it says why it can't start: Windows drops what a process writes to
a console that it isn't attached to.

## Checking it

The PerfBar says `Pacer = 114.0` and `Late = 0` once the check passes, and the input latency, which
drops by about 8 ms as `F5` switches the pacer on. [FrameTimes](../Program/frame-times/README.md)
measures a running program's frames, and with `--scan-line`, checks its screen times against the
display's scan line:

```powershell
cargo run --release -p frame-times -- spinning-car-test-2 --seconds 10 --scan-line Primary
```

With the pacer, the frames and the refreshes should both be 8.77 ms apart, and nearly every screen
time at a refresh, 0.45 ms before its first line.

A script that tests a program with keys that it sends with `SendInput` should send one that the
program ignores first, like Shift: GameInput connects a keyboard for sent keys as the first one
comes, about 0.6 s later, and the program never reads that first key.

## What it doesn't do

- **G-SYNC that's switched off while a program runs.** The check runs once, as the program starts.
  Without G-SYNC, the pacer keeps starting 114 frames a second, and with vertical sync at a fixed
  120 Hz, frames wait for refreshes, and one in 19 shows for two.
- **Max Frame Rate under the cap.** The pacer takes it that NVIDIA's limiter is at the cap, or off.
  At a lower one, like 100 at 120 Hz, the limiter would hold every frame.
- **Frames that take longer than the interval.** Each is late, and the schedule starts again after
  it: the frames are as far apart as they take.
- **Library/gui-1,** whose main loop is the same, without a pacer.
- **Vendors' own latency modes,** like NVIDIA Reflex, which need the vendor's SDK.

## The designs that it replaced

The first pacer timed each frame from when DXGI's frame latency waitable object signaled that the
last frame was on the screen, to start it a `FrameBudget` before the display's next refresh, at the
display's full rate. On G-SYNC at the display's full rate, the signal, like PresentMon's screen
time, came 3 to 7 ms before the display took the frame, as NVIDIA's driver lets one flip go at most
every refresh interval and reports each as it lets it go. Its frames were timed from the wrong time,
and at the full rate, they still waited for refreshes, as with a fixed one.

The next started frames at exactly the cap, 116 a second at 120 Hz, which NVIDIA's limiter held
after any frame that got to the screen late, as [The margin](#the-margin) says.

Starting each frame from the waitable alone, the cap's interval less a budget of 0.7 ms after it
signaled, gave 5.3 ms. The frames came at the cap, 116 a second, and their presents took 0.9 ms on
average to get to the screen: the budget had to cover the slowest frame's way there, and the
limiter held the quicker ones for the rest. On the schedule, presents get to the screen in 0.3 ms,
and the pacer uses the waitable only to start a frame later after a slow one.
