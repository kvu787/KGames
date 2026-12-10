// Tests the frame pacer's timing math, state transitions, idempotence across
// spin passes, and late-frame detection without a window.

use gui_2::clock;
use gui_2::{LATE_TOLERANCE_MS, Pacer, SPIN_TAIL_MS, WaitTimer};

// 10 MHz, Windows 11's standard QPC frequency: 10,000 ticks per millisecond.
const FREQUENCY: i64 = 10_000_000;

fn ticks(ms: f64) -> i64 {
    (ms * FREQUENCY as f64 / 1000.0).round() as i64
}

#[test]
fn wait_time_is_refresh_interval_minus_budget() {
    let pacer_100 = Pacer::with_frequency(100.0, 1.0, FREQUENCY).unwrap();
    assert_eq!(pacer_100.wait_ticks(), ticks(9.0));

    let pacer_120 = Pacer::with_frequency(120.0, 1.0, FREQUENCY).unwrap();
    assert_eq!(pacer_120.wait_ticks(), ticks(1000.0 / 120.0 - 1.0));

    let pacer_240 = Pacer::with_frequency(240.0, 0.5, FREQUENCY).unwrap();
    assert_eq!(pacer_240.wait_ticks(), ticks(1000.0 / 240.0 - 0.5));

    assert_eq!(pacer_120.spin_tail_ticks(), ticks(SPIN_TAIL_MS));
}

#[test]
fn a_budget_longer_than_the_refresh_interval_clamps_wait_to_zero() {
    let pacer = Pacer::with_frequency(120.0, 10.0, FREQUENCY).unwrap();
    assert_eq!(pacer.wait_ticks(), 0);
    let pacer_equal = Pacer::with_frequency(100.0, 10.0, FREQUENCY).unwrap();
    assert_eq!(pacer_equal.wait_ticks(), 0);
}

#[test]
fn invalid_refresh_rates_and_budgets_return_none() {
    assert!(Pacer::with_frequency(0.0, 1.0, FREQUENCY).is_none());
    assert!(Pacer::with_frequency(-60.0, 1.0, FREQUENCY).is_none());
    assert!(Pacer::with_frequency(f64::NAN, 1.0, FREQUENCY).is_none());
    assert!(Pacer::with_frequency(f64::INFINITY, 1.0, FREQUENCY).is_none());
    assert!(Pacer::with_frequency(120.0, -0.1, FREQUENCY).is_none());
    assert!(Pacer::with_frequency(120.0, f64::NAN, FREQUENCY).is_none());
    assert!(Pacer::with_frequency(120.0, 1.0, 0).is_none());
}

// Startup starts the priming frame immediately without waiting x or marking
// a late frame; the first real flip aligns frame 2, and frame 3 is the first
// frame whose signal interval is checked for lateness.
#[test]
fn startup_primes_immediately_and_avoids_false_late_frames() {
    let mut pacer = Pacer::with_frequency(120.0, 1.0, FREQUENCY).unwrap();
    let wait = pacer.wait_ticks();

    // Pre-signaled startup handle at t = 0 ms: start immediately, not late.
    let (target, late) = pacer.prepare(ticks(0.0));
    assert_eq!((target, late), (ticks(0.0), false));
    pacer.frame_started();

    // First real flip arrives 15 ms later (e.g. startup + wait for VBlank):
    // must align from 15 ms and must NOT count as late.
    let (target, late) = pacer.prepare(ticks(15.0));
    assert_eq!((target, late), (ticks(15.0) + wait, false));
    pacer.frame_started();

    // Second real flip arrives one refresh later: on time.
    let s2 = ticks(15.0 + 1000.0 / 120.0);
    let (target, late) = pacer.prepare(s2);
    assert_eq!((target, late), (s2 + wait, false));
    pacer.frame_started();
}

// Reproduces the timeline from Documentation/FramePacer.md: a late frame
// triggers `late = true`, and the very next frame counts from its actual
// screen time and is on time again.
#[test]
fn late_frames_are_detected_and_the_next_frame_recovers_in_one_frame() {
    let mut pacer = Pacer::with_frequency(120.0, 1.0, FREQUENCY).unwrap();
    let refresh = 1000.0 / 120.0;
    let wait = pacer.wait_ticks();

    // Prime and align at S = 0.0 ms.
    assert_eq!(pacer.prepare(ticks(-5.0)), (ticks(-5.0), false));
    pacer.frame_started();
    assert_eq!(pacer.prepare(ticks(0.0)), (ticks(0.0) + wait, false));
    pacer.frame_started();

    // Frame 1 on time at 8.333 ms.
    let s1 = ticks(refresh);
    assert_eq!(pacer.prepare(s1), (s1 + wait, false));
    pacer.frame_started();

    // Frame 2 slightly within tolerance (+0.20 ms < 0.25 ms): still on time.
    let s2 = s1 + ticks(refresh + LATE_TOLERANCE_MS - 0.05);
    assert_eq!(pacer.prepare(s2), (s2 + wait, false));
    pacer.frame_started();

    // Frame 3 late by 1.0 ms (past tolerance): counted late, next frame counts from s3.
    let s3 = s2 + ticks(refresh + 1.0);
    assert_eq!(pacer.prepare(s3), (s3 + wait, true));
    pacer.frame_started();

    // Frame 4 back to exact refresh interval from s3: on time immediately.
    let s4 = s3 + ticks(refresh);
    assert_eq!(pacer.prepare(s4), (s4 + wait, false));
    pacer.frame_started();
}

// Repeated calls to `prepare` with the same signal (as the loop spins toward
// S + x before `begin` clears `signaled_at`) must return the same target and
// only report `late` on the first call.
#[test]
fn prepare_is_idempotent_while_waiting_on_the_same_signal() {
    let mut pacer = Pacer::with_frequency(120.0, 1.0, FREQUENCY).unwrap();
    let wait = pacer.wait_ticks();

    pacer.prepare(ticks(0.0));
    pacer.frame_started();
    pacer.prepare(ticks(10.0));
    pacer.frame_started();

    // A late signal at 25.0 ms (15 ms after 10.0 ms).
    let signal = ticks(25.0);
    assert_eq!(pacer.prepare(signal), (signal + wait, true));
    assert_eq!(pacer.prepare(signal), (signal + wait, false));
    assert_eq!(pacer.prepare(signal), (signal + wait, false));
    pacer.frame_started();

    // Next frame on time at 25.0 + 8.333 ms (anchored to 25.0 ms, not corrupted).
    let next = signal + ticks(1000.0 / 120.0);
    assert_eq!(pacer.prepare(next), (next + wait, false));
}

// `reset` returns to `Priming` (for minimize/restore or resize), while
// `resync` moves to `AwaitingFirstFlip` (for toggling VSync or the pacer back
// on during a frame that already presents with VSync on).
#[test]
fn reset_and_resync_prevent_stale_signals_from_triggering_late_counts() {
    let mut pacer = Pacer::with_frequency(120.0, 1.0, FREQUENCY).unwrap();
    let wait = pacer.wait_ticks();

    pacer.prepare(ticks(0.0));
    pacer.frame_started();
    pacer.prepare(ticks(10.0));
    pacer.frame_started();

    // Window was minimized for 10 seconds: `reset` starts immediately, not late.
    pacer.reset();
    assert_eq!(pacer.prepare(ticks(10_010.0)), (ticks(10_010.0), false));
    pacer.frame_started();
    assert_eq!(pacer.prepare(ticks(10_025.0)), (ticks(10_025.0) + wait, false));
    pacer.frame_started();

    // Pacer was toggled off for 5 seconds, then toggled back on during a frame
    // that presents with VSync on: `resync` aligns immediately to that flip
    // with no false late count.
    pacer.resync();
    let s = ticks(15_025.0);
    assert_eq!(pacer.prepare(s), (s + wait, false));
    pacer.frame_started();
    let s_next = s + ticks(1000.0 / 120.0);
    assert_eq!(pacer.prepare(s_next), (s_next + wait, false));
}

#[test]
fn the_high_resolution_wait_timer_sleeps_until_its_target() {
    let timer = WaitTimer::new().unwrap();
    // A target in the past returns at once.
    let before = clock::now();
    timer.wait_until_or_message(before - 10);
    assert!(clock::milliseconds(clock::now() - before) < 5.0);

    // A short relative target wakes up close to the requested time.
    let start = clock::now();
    let target = start + (0.003 * clock::frequency() as f64) as i64;
    timer.wait_until_or_message(target);
    let elapsed = clock::milliseconds(clock::now() - start);
    assert!(elapsed >= 2.0 && elapsed < 100.0, "waited {elapsed:.3} ms for a 3 ms timer");
}
