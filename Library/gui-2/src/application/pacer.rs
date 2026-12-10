// Just-in-time frame pacer for vertical sync on variable-refresh-rate
// displays (see Documentation/FramePacer.md):
//
// - Given `S`, when DXGI's frame latency waitable object signaled that the
//   last frame reached the screen, the next frame reads its input at `S + x`,
//   where `x = max(0, 1000 / R - B)`: one refresh interval less the frame
//   budget `B`.
// - Explicit phases (`Priming` -> `AwaitingFirstFlip` -> `Aligned`) keep
//   startup, minimize/restore, swap-chain resize, display mode changes and
//   VSync/pacer toggles from adding bogus startup waits or false late counts.
// - `WaitTimer` sleeps most of the wait until `S + x` on a Windows 11
//   high-resolution waitable timer inside `MsgWaitForMultipleObjects`, waking
//   immediately on window messages and spinning only the final `SPIN_TAIL_MS`.

use windows_api_raw::*;
use windows_core::{Error, PCWSTR, Result};

use crate::platform::clock;

// How much past `1000 / R` two consecutive signals must be before the frame
// counts as late, in milliseconds: wide enough to absorb normal Windows DPC
// and polling jitter and small display clock tolerances without hiding missed
// refreshes.
pub const LATE_TOLERANCE_MS: f64 = 0.25;

// How many milliseconds before `S + x` the loop wakes from the waitable timer
// and finishes the wait by spinning, so the frame starts within a few
// microseconds of `S + x` without burning a CPU core all frame.
pub const SPIN_TAIL_MS: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    // Before a VSync-on frame has been presented (at startup, after restore
    // from minimize, after resize, or after a refresh rate change): the ready
    // signal isn't a fresh flip time, so start immediately without waiting `x`
    // and without judging lateness.
    Priming,
    // A VSync-on frame is in flight (after the priming frame, or after VSync
    // or the pacer was toggled back on): its signal is a genuine screen flip
    // that aligns the next frame, with no earlier flip to judge lateness
    // against.
    AwaitingFirstFlip,
    // Steady state: `previous` is when the prior frame reached the screen.
    Aligned(i64),
}

// Schedules each paced frame relative to when the last frame reached the
// screen, and detects late frames from consecutive screen signals.
#[derive(Clone, Debug)]
pub struct Pacer {
    refresh_rate: f64,
    wait_ticks: i64,
    late_threshold_ticks: i64,
    spin_tail_ticks: i64,
    phase: Phase,
    // The signal timestamp currently being waited on, so repeated calls to
    // `prepare` across spin passes for the same frame don't advance state or
    // double-count lateness.
    current_signal: Option<i64>,
    target: i64,
}

impl Pacer {
    // A pacer for a display at `refresh_rate` Hz and a frame budget of
    // `budget_ms` ms, on the system performance counter. None if the refresh
    // rate or budget isn't usable.
    pub fn new(refresh_rate: f64, budget_ms: f64) -> Option<Self> {
        Self::with_frequency(refresh_rate, budget_ms, clock::frequency())
    }

    // As `new`, with a given counter frequency in ticks per second, for tests.
    pub fn with_frequency(refresh_rate: f64, budget_ms: f64, frequency: i64) -> Option<Self> {
        if !refresh_rate.is_finite() || refresh_rate <= 0.0 || !budget_ms.is_finite() || budget_ms < 0.0 || frequency <= 0 {
            return None;
        }
        let refresh_seconds = 1.0 / refresh_rate;
        let wait_seconds = (refresh_seconds - budget_ms / 1000.0).max(0.0);
        let late_seconds = refresh_seconds + LATE_TOLERANCE_MS / 1000.0;
        let spin_tail_seconds = SPIN_TAIL_MS / 1000.0;
        Some(Self {
            refresh_rate,
            wait_ticks: (wait_seconds * frequency as f64).round() as i64,
            late_threshold_ticks: (late_seconds * frequency as f64).round() as i64,
            spin_tail_ticks: (spin_tail_seconds * frequency as f64).round() as i64,
            phase: Phase::Priming,
            current_signal: None,
            target: 0,
        })
    }

    pub fn refresh_rate(&self) -> f64 {
        self.refresh_rate
    }

    // How many ticks after `S` a paced frame starts (`x`).
    pub fn wait_ticks(&self) -> i64 {
        self.wait_ticks
    }

    // The maximum ticks between consecutive signals for an on-time frame.
    pub fn late_threshold_ticks(&self) -> i64 {
        self.late_threshold_ticks
    }

    // How many ticks before the target start time to stop sleeping and spin.
    pub fn spin_tail_ticks(&self) -> i64 {
        self.spin_tail_ticks
    }

    // Computes the target start time for the frame ready at `signal`, and
    // whether the frame that just reached the screen was late. Idempotent if
    // called repeatedly with the same `signal` while waiting for the target.
    pub fn prepare(&mut self, signal: i64) -> (i64, bool) {
        if self.current_signal == Some(signal) {
            return (self.target, false);
        }
        self.current_signal = Some(signal);
        match self.phase {
            Phase::Priming => {
                self.target = signal;
                self.phase = Phase::AwaitingFirstFlip;
                (self.target, false)
            }
            Phase::AwaitingFirstFlip => {
                self.target = signal.saturating_add(self.wait_ticks);
                self.phase = Phase::Aligned(signal);
                (self.target, false)
            }
            Phase::Aligned(previous) => {
                let late = signal.saturating_sub(previous) > self.late_threshold_ticks;
                self.target = signal.saturating_add(self.wait_ticks);
                self.phase = Phase::Aligned(signal);
                (self.target, late)
            }
        }
    }

    // Clears the in-progress signal once the frame begins, ready for the next
    // frame's waitable signal.
    pub fn frame_started(&mut self) {
        self.current_signal = None;
    }

    // Resets back to `Priming` when the current ready signal is stale (after
    // minimizing, resizing the swap chain, or changing the display mode).
    pub fn reset(&mut self) {
        self.phase = Phase::Priming;
        self.current_signal = None;
    }

    // Resets lateness tracking to `AwaitingFirstFlip` when VSync or the pacer
    // is toggled during a frame that will present with VSync on, so that
    // frame's flip aligns the next frame immediately without a false late
    // count.
    pub fn resync(&mut self) {
        self.phase = Phase::AwaitingFirstFlip;
        self.current_signal = None;
    }
}

// A Windows 11 high-resolution waitable timer that sleeps until a QPC target
// or until a window message arrives, whichever is first.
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
    // message arrives in the calling thread's queue.
    pub fn wait_until_or_message(&self, wake_at: i64) {
        let remaining = wake_at - clock::now();
        if remaining <= 0 {
            return;
        }
        // Negative due time: relative 100-nanosecond intervals.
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
