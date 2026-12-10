# PresentTiming

When each of a process's presents reached the screen: the time that the display took the frame,
which [Library/gui-1](../gui-1/README.md#input-latency) measures input latency to.
It's KGames' own code, which follows the rules that
[PresentMon](https://github.com/GameTechDev/PresentMon) 2.6.1 follows, so its times are
PresentMon's "screen time", which PresentMon's `MsUntilDisplayed`, `DisplayLatency` and
`MsAllInputToPhotonLatency` end at, except where the driver logs when the display took the frame,
which is then the time (see [The flip queue log](#the-flip-queue-log)).

## How it works

Windows says what happens to every present in its own events, which a real-time ETW session
(`src/session.rs`) reads on a thread of its own, as they happen:

| Provider                     | What it says                                                                    |
| ---------------------------- | ------------------------------------------------------------------------------- |
| `Microsoft-Windows-DXGI`     | A DXGI `Present` call started and ended, on which thread                        |
| `Microsoft-Windows-D3D9`     | The same, for Direct3D 9                                                        |
| `Microsoft-Windows-Win32k`   | The present's token for composition, and whether DWM composed it or skipped it  |
| `Microsoft-Windows-DxgKrnl`  | The present's copy or flip, its queue packet, and the display's sync interrupts |
| `Microsoft-Windows-Dwm-Core` | DWM's frames, which composed presents show in, and the copies that DWM takes    |
| `NVIDIA-DD-External`         | When NVIDIA's driver means to flip, if that's later than the kernel's flip      |

The session enables the same events, levels and keywords as PresentMon, and the two events of the
[flip queue log](#the-flip-queue-log). `src/decoder.rs` finds
the events' fields by name, with the layouts that Windows' trace data helper (TDH) gives from the
providers' manifests, or from a trace file's own metadata for versions that this computer's
manifests don't have, which it takes only when every property that it says an event has is in it,
as a trace file can say anything (`Test/present-timing/tests/decoder.rs`). `src/events.rs` turns
them into plain data, and `src/tracker.rs` follows each present through them, by the keys that each
event has: its thread while its `Present` call runs, then Win32k's token, the kernel's present
history token, and its queue packet's submit sequence, which the flips and sync interrupts name.

ETW hands a real-time session's events to its reader a buffer at a time: when a buffer fills, or
when the session's flush timer goes off, at most once a second, which hands each event over 1 to 2
seconds after it happened. So a thread of the session's own flushes its buffers every 8 ms, with
`ControlTraceW`'s `EVENT_TRACE_CONTROL_FLUSH`, as Intel's PresentMon service does for its overlay,
at the shortest period that it allows. Then each event reaches the reader 7 to 52 ms after it
happened, 13 ms in the median, as measured with UiShowcase. PresentMon's console doesn't flush, and
waits for the timer.

The presents are of any API: DXGI's and Direct3D 9's, whose `Present` calls have events of their
own, and others', like OpenGL's or Vulkan's, which only the kernel's and Win32k's events tell of.
Windows 7's events aren't read.

A present that a newer one replaced before the screen took it, that the kernel found it didn't need
to copy, or that DXGI or Direct3D 9 says is occluded, never reaches the screen. Like PresentMon, the
first present to complete, and the ones under way then, are taken as lost, since their earlier
events may not have been seen. PresentMon's console then puts a present that NVIDIA's flip delay
would put before the one before it of the same swap chain on the screen with that one, which
`Corrector` does too, by each present's `swap_chain`, so that one swap chain's presents never move
another's.

## The flip queue log

Windows 11's hardware flip queue, which needs hardware-accelerated GPU scheduling, has the driver
log when the display started showing each flip, which
[Microsoft documents](https://learn.microsoft.com/windows-hardware/drivers/ddi/d3dkmddi/ns-d3dkmddi-dxgk_flipqueue_log_entry)
as the scanout's start. The kernel sends two events for it, which the session enables as well:

| Event                                       | What it says                                       |
| ------------------------------------------- | -------------------------------------------------- |
| `MMIOFlipMultiPlaneOverlay3_Info` (`0x182`) | A flip's present ID on each plane, by the submit   |
|                                             | sequence of its queue packet, from its version 8   |
| `0x1F9`, which has no name                  | A log entry: a present ID on a plane, and its      |
|                                             | `CompletionTimeStamp`, on the performance counter  |

The kernel sends each entry as it reads the log, in the display's interrupt, right before the sync
DPC that reports the flip, so the entry is there before the present completes. A present whose flip
has an entry is on the screen at the entry's time. `Present::flip_log` says so, and `Corrector`
never moves such a time. An entry with a cancelled flip's marker, which isn't documented, but isn't
more than 0, or with a time more than a second from the entry, is no time.

PresentMon takes the sync DPC's time instead. On a laptop's RTX 5090 with NVIDIA's driver
32.0.16.2147 and a 120 Hz G-SYNC monitor, the two compare like this:

| Setup                                       | The DPC's time against the entry's |
| ------------------------------------------- | ---------------------------------- |
| G-SYNC off, VSync on                        | 0.14 ms later                      |
| G-SYNC on, VSync on, frames below 120 a sec | 0.12 ms later                      |
| G-SYNC on, VSync on, 120 frames a second    | 3 to 7 ms earlier                  |
| G-SYNC on, VSync off                        | 0.07 ms later                      |

With G-SYNC and frames at the display's maximum rate, the driver lets one flip go at most every
refresh interval, counted from the last, and reports each as shown as it lets it go, while the
display takes it at its next refresh, so PresentMon's times are as early as the two are apart,
which a launch sets, and its input latencies that much too low. In each setup with VSync on, the
entry's time was 0.45 to 0.47 ms before the frame's first line, as `D3DKMTGetScanLine` saw it: the
rest of the vertical blank. With VSync off, frames tear, and the entry's time was within 0.01 ms of
the kernel's flip.

A flip without an entry keeps PresentMon's time. With G-SYNC off, a torn flip has none, and is on
the screen when it flips, which is right. Without the hardware flip queue, no flip has one.

## Present modes

A present's mode is how it got to the screen. There's one for every mode that PresentMon tells
apart:

| Mode                | PresentMon's name                       |
| ------------------- | --------------------------------------- |
| `Independent flip`  | `Hardware: Independent Flip`            |
| `Overlay plane`     | `Hardware Composed: Independent Flip`   |
| `Composed flip`     | `Composed: Flip`                        |
| `Legacy flip`       | `Hardware: Legacy Flip`                 |
| `Legacy copy`       | `Hardware: Legacy Copy to front buffer` |
| `Composed GPU copy` | `Composed: Copy with GPU GDI`           |
| `Composed CPU copy` | `Composed: Copy with CPU GDI`           |
| `Unknown`           | `Other`                                 |

Each follows its own path through the events, which says when the present was on the screen:

- **Independent flip**: the display took a flip model swap chain's buffer itself, without DWM,
  like in borderless fullscreen. It's on the screen when the flip happens, if it's immediate and
  can tear, or else at the sync interrupt of the refresh that takes it.
- **Overlay plane**: the same, on one of the display's overlay planes, over the desktop's, which
  lets it skip DWM while other things on the screen, like a title bar or the taskbar, don't. The
  same.
- **Composed flip**: DWM drew a flip model swap chain's buffer into its own frame. It's on the
  screen when DWM's frame is, which shows only the newest present of each window.
- **Legacy flip**: the process owned the display, in fullscreen exclusive mode, which showed its
  buffer. As an independent flip. DWM's own frames go to the screen this way too.
- **Legacy copy**: the process owned the display, and copied its buffer into the one that the
  display showed. When the copy is done.
- **Composed GPU copy**: a bitblt model swap chain's buffer was copied on the GPU into the
  window's surface, which DWM drew into its own frame. As a composed flip.
- **Composed CPU copy**: the same, copied on the CPU. As a composed flip.
- **Unknown**: its events didn't say.

Which a process can have depends on how it presents. KGames' programs present with Direct3D 12,
which only has flip model swap chains, in a window or borderless fullscreen, never fullscreen
exclusive, so theirs are independent flips, overlay planes and composed flips. A game that
[FrameTimes](../../Program/frame-times/README.md) measures can have any: Direct3D 9, 10 and 11 have
bitblt model swap chains, which copy, and every API but Direct3D 12 can take fullscreen exclusive
mode.

As in PresentMon, two more ways aren't modes of their own. DWM flipping the process's buffer to
the screen itself, without drawing it into a frame of its own, is a composed flip, as Windows'
events don't tell them apart. And presents to DirectComposition's composition swap chains are left
out, as they can't be followed to DWM's frames.

## Privileges

Starting an ETW session with these providers needs an elevated administrator, or membership in
the **Performance Log Users** group. Without either, `PresentTiming::start` fails with
`StartError::AccessDenied`, and the programs' PerfBars say so. To join the group, once,
from an elevated PowerShell, then sign out and back in:

```powershell
Add-LocalGroupMember -Group 'Performance Log Users' -Member $env:USERNAME
```

The session is named after the program and its process, like `KGames UiShowcase 4172`. Sessions
are the system's, and outlive a process that ends without stopping its own, like one that's
killed, so a program stops the `KGames` sessions whose processes are gone before it starts its
own, and leaves another process's running session alone.

## Checking against PresentMon

`present_timing::read_file` reads a trace file, like one that xperf or WPR saved with these
providers, and gives a process's presents with the performance counter's frequency, to compare
with what `PresentMon --etl_file` says of the same file: a present's `TimeInQPC` is its `start`,
and `MsUntilDisplayed` is its `screen` less its `start`, in milliseconds.

`Test/present-timing/tests/gold.rs` does that for the six gold traces in PresentMon's repository
(`Tests/Gold`), from Windows 10, without running PresentMon: it compares with the gold CSVs beside
them, which PresentMon 2.6.1's own tests require its output for the traces to match, row for row.
All 1,448 presents in them, of every process, DXGI's, Direct3D 9's and others', have the same
mode, tearing, and time on the screen, to a millionth of a millisecond: 858 legacy flips, 329
composed flips, 147 composed GPU copies, 81 independent flips, 31 overlay planes and 2 unknown.
`read_file` gives two presents of each swap chain that PresentMon's console doesn't write: its
first, and its last, which PresentMon writes only once the next one reaches the screen.

The traces aren't in this repository, so the test is ignored unless it's asked for, with
`PRESENTMON_GOLD` naming a folder that has them:

```powershell
$env:PRESENTMON_GOLD = 'C:\PresentMon\Tests\Gold'
Program\RunLightly\RunLightly.ps1 cargo test -p present-timing-tests --test gold '--' --ignored --nocapture
```

The traces don't have legacy copies, composed CPU copies, or Windows 11's hardware flip queue,
whose flips' status after the flip tells immediate flips from ones that wait for the sync
interrupt, and whose flip queue log gives times that differ from PresentMon's.
`Test/present-timing/tests/tracker.rs` tests the tracker with made-up events in the order that
Windows sends them, for every mode, and for the flip queue log.

## Layout

| Path             | Contents                                                                        |
| ---------------- | ------------------------------------------------------------------------------- |
| `src/lib.rs`     | `PresentTiming`, `Present`, `read_file`, and the NVIDIA flip delay's correction |
| `src/session.rs` | The real-time ETW session, and reading trace files                              |
| `src/events.rs`  | The providers, their events, and the events as plain data                       |
| `src/decoder.rs` | Finds events' fields by name, with TDH's layouts                                |
| `src/tracker.rs` | Follows presents through the events to when the display took them, and how      |
