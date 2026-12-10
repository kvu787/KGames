// The frame pacer, for a variable refresh rate, like G-SYNC's (see
// Documentation/FramePacer.md). Each frame starts from when DXGI's frame
// latency waitable object said that the last one got to the screen, as the
// driver let it go to the display: the interval of NVIDIA's cap for G-SYNC
// with vertical sync after it, R = refresh - refresh² / 3600, 116 frames a
// second at 120 Hz, less the quickest time that one of the last RECENT_FRAMES
// frames took from its start to the screen, and MARGIN_MS later. NVIDIA's own
// limiter at the cap, which a user may set, lets a frame go no sooner than
// its interval after the last one, and the display, which can't refresh more
// often than its highest rate, is ready for it by then too, so the frame gets
// to both as they're ready for it, and the input that it read is as fresh as
// it can be.
//
// A frame that starts later than its time, while the GPU or DXGI isn't
// ready, is late. One whose time on the screen isn't known, like while
// Windows composes the window's frames, has the next start the cap's interval
// after it.
//
// `WaitTimer` sleeps most of the wait on a Windows 11 high-resolution
// waitable timer, waking at once for window messages, and the main loop
// spins only the last `SPIN_TAIL_MS`.
use std::collections::VecDeque;

use present_timing::PresentMode;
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

// How much later than NVIDIA's limiter could let it go the pacer has each
// frame get there, in milliseconds. NVIDIA's driver or the display sometimes
// held a present that came within about 0.1 ms of a refresh interval after
// the last frame got to the screen, by 1.4 ms or so, as the GPU had finished
// it: with a 5 ms slow frame each second, it held 1.5% of SpinningCarTest2's
// frames, and with this margin, none. It costs 0.05 ms of input latency.
pub const MARGIN_MS: f64 = 0.1;

// How many of the last frames' times from their start to the screen the
// pacer takes the quickest of, for how long the next frame most likely takes
// to get to NVIDIA's limiter: enough that a slow frame or two, or one that the
// limiter held, aren't the quickest, and few enough that a program whose
// frames take longer from now on is paced by its new times after a few frames.
pub const RECENT_FRAMES: usize = 8;

// Whether the display takes the window's frames directly, like with G-SYNC
// for full screen, so that DXGI says when each got there as the driver let
// it go: as the newest frame on the screen got there, which the PerfBar's
// ETW session says, or if it can't, as while the window has focus and fills
// its display, `full_screen`. Not while Windows composes them, at the
// display's fixed refreshes, as a frame then gets to the screen at the next
// refresh, whenever the driver let it go.
pub fn takes_frames_directly(mode: Option<PresentMode>, full_screen: bool) -> bool {
    match mode {
        Some(PresentMode::IndependentFlip | PresentMode::OverlayPlane | PresentMode::LegacyFlip) => true,
        Some(PresentMode::Unknown) | None => full_screen,
        Some(PresentMode::LegacyCopy | PresentMode::ComposedFlip | PresentMode::ComposedGpuCopy | PresentMode::ComposedCpuCopy) => false,
    }
}

// When each frame starts, from when the last got to the screen.
#[derive(Clone, Debug)]
pub struct Pacer {
    rate: f64,
    interval: i64,
    late_tolerance: i64,
    spin_tail: i64,
    margin: i64,
    // When the next frame is due, on the performance counter, or None if it
    // starts at once.
    next: Option<i64>,
    // The time of the frame on its way to the screen, until DXGI says that
    // it's there: when it was due, or when it started, if it was late, or
    // was the first.
    showing: Option<i64>,
    // How long each of the last RECENT_FRAMES frames took from its time to
    // the screen, the oldest first.
    recent: VecDeque<i64>,
}

impl Pacer {
    // A pacer that starts frames 1 / `rate` seconds after the last got to the
    // screen, less the time that they take to get there, on the performance
    // counter. None if the rate isn't above 0.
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
            margin: ticks(MARGIN_MS / 1000.0),
            next: None,
            showing: None,
            recent: VecDeque::with_capacity(RECENT_FRAMES),
        })
    }

    // The frames a second that it keeps to, at most.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    // The time from one frame getting to the screen to the next, in ticks.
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
    // was late. Until it's on the screen, the next frame is due an interval
    // after this one's time, which is when it was due, not the few
    // microseconds later that it started, or `now` if it was late or the
    // first.
    pub fn start(&mut self, now: i64) -> bool {
        let late = self.next.is_some_and(|due| now - due > self.late_tolerance);
        let time = match self.next {
            Some(due) if !late => due,
            _ => now,
        };
        self.next = Some(time + self.interval);
        self.showing = Some(time);
        late
    }

    // Whether the last frame that started is on its way to the screen, and
    // the loop should wait for DXGI to say that it's there.
    pub fn showing(&self) -> bool {
        self.showing.is_some()
    }

    // DXGI said at `at` that the last frame that started was on the screen:
    // its frame latency waitable object signaled, as the driver let the
    // frame go to the display. The next frame is due an interval and
    // MARGIN_MS after that, less the quickest time that one of the last
    // RECENT_FRAMES frames took from its time to the screen, which it most
    // likely takes at least. It gets to NVIDIA's limiter MARGIN_MS after the
    // limiter can let it go, or a little more, by as much as it's slower than
    // the quickest, and the display is ready for it. That's never sooner than
    // an interval after this frame's time, as this frame is one of the last.
    pub fn shown(&mut self, at: i64) {
        let Some(time) = self.showing.take() else {
            return;
        };
        if self.recent.len() == RECENT_FRAMES {
            self.recent.pop_front();
        }
        self.recent.push_back(at - time);
        let quickest = self.recent.iter().copied().min().unwrap_or(0);
        self.next = Some(at + self.interval + self.margin - quickest);
    }

    // The last frame that started got to the screen at a time that isn't
    // known, as something else took DXGI's signal: the next frame stays due
    // an interval after its time.
    pub fn forget_showing(&mut self) {
        self.showing = None;
    }

    // Starts again, with the next frame at once, which isn't late: after the
    // window was minimized or resized, or vertical sync or the pacer was
    // switched on again. A frame on its way to the screen, and how long the
    // last took to get there, are forgotten, as the loop may not wait for it,
    // and the way to the screen may have changed.
    pub fn restart(&mut self) {
        self.next = None;
        self.showing = None;
        self.recent.clear();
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
