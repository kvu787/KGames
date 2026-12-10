// The frame pacer, for a variable refresh rate, like G-SYNC's, with vertical
// sync, which NVIDIA's driver may do for the program (see
// Documentation/FramePacer.md): frames start on a fixed schedule, each
// MARGIN_MS further apart than NVIDIA's cap for G-SYNC with vertical sync,
// R = refresh - refresh² / 3600, 114 frames a second at 120 Hz. Each frame
// then reaches a display that has finished its last refresh, which starts a
// new one for it at once, and NVIDIA's own limiter at the cap, which a user
// may set, lets it go at once too, so no frame waits for either, and the
// input that it read is as fresh as the schedule allows.
//
// A frame that starts later than its time, like after a hitch, or while the
// GPU or DXGI isn't ready, is late, and the schedule starts again from it,
// instead of catching up with frames closer together.
//
// `WaitTimer` sleeps most of the wait on a Windows 11 high-resolution
// waitable timer, waking at once for window messages, and the main loop
// spins only the last `SPIN_TAIL_MS`.

use windows_api_raw::*;
use windows_core::{Error, PCWSTR, Result};

use crate::platform::clock;

// How long after its time a frame can start, and not be late, in
// milliseconds: the spin's few microseconds, and a message's handling, are
// well within it.
pub const LATE_TOLERANCE_MS: f64 = 0.25;

// How many milliseconds before a frame's time the loop wakes from the
// waitable timer and spins the rest, so that the frame starts within a few
// microseconds of its time without keeping a core busy all frame.
pub const SPIN_TAIL_MS: f64 = 1.5;

// NVIDIA's frame rate cap for G-SYNC with vertical sync, as its Reflex and
// Ultra Low Latency modes set it, for a display at `refresh_rate` Hz:
// 116 frames a second at 120 Hz, 138 at 144 Hz, and 224 at 240 Hz. It keeps
// frames far enough below the display's rate that the time between them
// never drops below its refresh interval, where vertical sync would hold a
// frame for the next refresh.
pub fn capped_rate(refresh_rate: f64) -> f64 {
    refresh_rate - refresh_rate * refresh_rate / 3600.0
}

// How much further apart than NVIDIA's cap the pacer starts frames, in
// milliseconds. The NVIDIA Control Panel's Max Frame Rate, set to the cap,
// holds each frame until the cap's interval after the last one that it let
// go. With the pacer at the cap itself, a frame that presented late held
// every frame after it by as much, for many seconds: a frame 1.5 ms slow
// each second raised SpinningCarTest2's input latency from 4.8 ms to 6.2 ms,
// and every third frame 0.5 ms slow raised it to 10.7 ms. Frames this much
// further apart catch up with the limiter by this much each, so the frames
// after a late one do in a few, and the frames' own jitter, a tenth of a
// millisecond or two, seldom reaches it.
pub const MARGIN_MS: f64 = 0.15;

// The pacer's rate for a display at `refresh_rate` Hz: frames MARGIN_MS
// further apart than NVIDIA's cap's, 114.02 a second at 120 Hz, 135.43 at
// 144 Hz, and 216.72 at 240 Hz.
pub fn paced_rate(refresh_rate: f64) -> f64 {
    1000.0 / (1000.0 / capped_rate(refresh_rate) + MARGIN_MS)
}

// When each frame starts, at a fixed rate.
#[derive(Clone, Debug)]
pub struct Pacer {
    rate: f64,
    interval: i64,
    late_tolerance: i64,
    spin_tail: i64,
    // When the next frame is due, on the performance counter, or None if it
    // starts at once.
    next: Option<i64>,
}

impl Pacer {
    // A pacer that starts `rate` frames a second, on the performance counter.
    // None if the rate isn't above 0.
    pub fn new(rate: f64) -> Option<Pacer> {
        Pacer::with_frequency(rate, clock::frequency())
    }

    // As `new`, on a counter of `frequency` ticks a second, for tests.
    pub fn with_frequency(rate: f64, frequency: i64) -> Option<Pacer> {
        if !rate.is_finite() || rate <= 0.0 || frequency <= 0 {
            return None;
        }
        let ticks = |seconds: f64| (seconds * frequency as f64).round() as i64;
        Some(Pacer {
            rate,
            interval: ticks(1.0 / rate),
            late_tolerance: ticks(LATE_TOLERANCE_MS / 1000.0),
            spin_tail: ticks(SPIN_TAIL_MS / 1000.0),
            next: None,
        })
    }

    // Frames a second.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    // The time from one frame's start to the next, in ticks.
    pub fn interval_ticks(&self) -> i64 {
        self.interval
    }

    pub fn spin_tail_ticks(&self) -> i64 {
        self.spin_tail
    }

    // When the next frame is due, or None if it can start at once.
    pub fn due(&self) -> Option<i64> {
        self.next
    }

    // A frame started at `now`, which is due or past it. Returns whether it
    // was late. The next frame is due an interval after this one's time, so
    // that the few microseconds that each frame starts after its time don't
    // add up, or after `now` if it was late.
    pub fn start(&mut self, now: i64) -> bool {
        let late = self.next.is_some_and(|due| now - due > self.late_tolerance);
        self.next = Some(match self.next {
            Some(due) if !late => due + self.interval,
            _ => now + self.interval,
        });
        late
    }

    // Starts the schedule again, with the next frame at once, which isn't
    // late: after the window was minimized or resized, or vertical sync or
    // the pacer was switched on again.
    pub fn restart(&mut self) {
        self.next = None;
    }
}

// A Windows 11 high-resolution waitable timer that sleeps until a time on
// the performance counter, or until a window message comes, whichever is
// first.
pub struct WaitTimer {
    handle: HANDLE,
}

impl WaitTimer {
    pub fn new() -> Result<Self> {
        let flags = (CREATE_WAITABLE_TIMER_MANUAL_RESET | CREATE_WAITABLE_TIMER_HIGH_RESOLUTION) as u32;
        let handle = unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), flags, TIMER_ALL_ACCESS as u32) };
        if handle.0.is_null() {
            return Err(Error::from_thread());
        }
        Ok(Self { handle })
    }

    // Sleeps until `wake_at` on the performance counter, or until a window
    // message comes to the calling thread's queue.
    pub fn wait_until_or_message(&self, wake_at: i64) {
        let remaining = wake_at - clock::now();
        if remaining <= 0 {
            return;
        }
        // A negative due time is relative, in 100-nanosecond intervals.
        let ticks_100ns = (remaining as i128 * 10_000_000 / clock::frequency() as i128).max(1) as i64;
        let due = -ticks_100ns;
        let armed = unsafe { SetWaitableTimerEx(self.handle, &due, 0, None, None, None, 0) }.as_bool();
        if armed {
            let handles = [self.handle];
            unsafe {
                let _ = MsgWaitForMultipleObjects(Some(&handles), false, INFINITE, QS_ALLINPUT as u32);
            }
        }
    }
}

impl Drop for WaitTimer {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}
