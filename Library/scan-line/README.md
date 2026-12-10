# ScanLine

When a display's refreshes start, on the performance counter, from where its scanout is: which line
it's on, and whether it's in the vertical blank, which `D3DKMTGetScanLine` reads from the GPU.

```rust
let sampler = scan_line::Sampler::start(display.monitor)?;
std::thread::sleep(Duration::from_secs(1));
let recording = sampler.stop();
for event in &recording.events {
    // event.edge is Edge::BlankStart or Edge::FirstLine, at event.time.
}
```

`ScanLine::open` opens the scan line of the display that shows an `HMONITOR`, like a
[Display](../displays/README.md)'s, and `read` reads it once. A `Sampler` reads it as fast as it
can, a few microseconds a read, on a thread of its own at `THREAD_PRIORITY_TIME_CRITICAL`, so that
other threads of the process don't hold it up, until `stop`. It keeps a core busy all the while.

## Edges

Each refresh scans out the display's lines from the top, and then waits in the vertical blank before
the next. `Edges` finds where that changes between two readings in a row, at the time halfway
between them, to within half the time between them, its `uncertainty`:

| Edge         | Between readings                                                          |
| ------------ | ------------------------------------------------------------------------- |
| `BlankStart` | The first in a line, the second in the vertical blank                     |
| `FirstLine`  | The first in the vertical blank, the second in a line, which starts a     |
|              | refresh                                                                   |
| Both         | Both in lines, the second above the first, with the whole blank between   |

With a fixed refresh rate, refreshes start a refresh interval apart. With a variable refresh rate,
like G-SYNC's, the display waits in the vertical blank until a frame comes, up to its lowest rate's
interval, so a refresh starts when the frame does, and the blank is as long as the wait.

On a 2560 × 1440 monitor at 120 Hz, the scanout is in the vertical blank for 0.47 ms of each 8.33 ms
refresh, without a wait. The driver's flip queue log, which
[Library/present-timing](../present-timing/README.md#the-flip-queue-log) reads, says that the
display took a frame 0.45 to 0.47 ms before the first line of the refresh that shows it: at the
blank's start, or as a wait ends.

`refresh_intervals` gives the times between first lines in a row, of the refreshes whose first lines
are known well enough.

## Testing

```powershell
cargo test -p scan-line-tests
```

`Test/scan-line/tests/edges.rs` gives `Edges` made-up readings. `display.rs` reads the primary
display's real scan line for a quarter of a second, and checks that it refreshes at a rate between
24 Hz and 500 Hz, and that its edges are known to within 50 microseconds.
