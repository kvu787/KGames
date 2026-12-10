// Tests the frame pacer's timing math, state transitions, idempotence across
// spin passes, and late-frame detection without a window.

use gui_2::clock;
use gui_2::graphics::{AdapterChoice, Gpu, Presenter};
use gui_2::{LATE_TOLERANCE_MS, Pacer, SPIN_TAIL_MS, WaitTimer, Window};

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

// A busy machine can only make the wait longer, so this holds whatever else
// is running.
#[test]
fn the_high_resolution_wait_timer_never_wakes_before_its_target() {
    let timer = WaitTimer::new().unwrap();
    let start = clock::now();
    let target = start + (0.003 * clock::frequency() as f64) as i64;
    timer.wait_until_or_message(target);
    let elapsed = clock::milliseconds(clock::now() - start);
    assert!(elapsed >= 2.0, "waited {elapsed:.3} ms for a 3 ms timer");
}

// This and the next test time real waits on the wall clock to within half a
// millisecond, so they fail when other processes keep every core busy, like a
// game compiling its shaders while RunLightly runs the tests at idle priority:
// with all 24 of a laptop's logical cores busy, a 3 ms wait took 1.2 s, and
// they failed every time, though they passed with 16 busy. Run them on an
// otherwise idle machine with `cargo test -p gui-2-tests --test pacer -- --ignored`.
#[test]
#[ignore = "times real waits: run it on an idle machine"]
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

// Drives a real D3D12 Presenter + Pacer + WaitTimer on a hidden window
// (never shown, never takes focus) and checks that pacing shifts frame start
// and Present closer to the next waitable signal by roughly (1000 / R - B) ms
// while keeping the signal-to-signal cadence locked to 1000 / R.
#[test]
#[ignore = "times real presents: run it on an idle machine"]
fn real_swap_chain_pacing_shifts_present_close_to_the_next_signal() {
    let all = displays::enumerate().unwrap();
    let Some(display) = displays::primary(&all) else {
        return;
    };
    let Some(rate) = display.refresh_rate else {
        return;
    };
    let refresh_ms = 1000.0 / rate;
    let budget_ms = 1.0;

    let mut window = Window::create("PacerSwapChainTest", display.monitor, false).unwrap();
    let mut gpu = Gpu::new(AdapterChoice::Monitor(window.monitor())).unwrap();
    let (width, height) = window.client_size();
    let mut presenter = Presenter::new(&gpu, window.hwnd(), width, height).unwrap();
    presenter.set_vsync(true);
    let timer = WaitTimer::new().unwrap();
    let mut pacer = Pacer::new(rate, budget_ms).unwrap();

    let mut measure = |paced: bool| {
        pacer.resync();
        let mut sig_to_start = Vec::new();
        let mut present_to_next_sig = Vec::new();
        let mut sig_to_sig = Vec::new();
        let mut prev_sig: Option<i64> = None;
        let mut prev_present: Option<i64> = None;

        for index in 0..50 {
            let signal = loop {
                window.pump();
                if presenter.poll_ready(&gpu) {
                    break presenter.signaled_at().unwrap();
                }
                if paced {
                    std::hint::spin_loop();
                } else {
                    presenter.wait_ready(&gpu, 100).unwrap();
                }
            };
            if paced {
                loop {
                    window.pump();
                    let (target, _) = pacer.prepare(signal);
                    let remaining = target - clock::now();
                    if remaining <= 0 {
                        pacer.frame_started();
                        break;
                    }
                    if remaining > pacer.spin_tail_ticks() {
                        timer.wait_until_or_message(target - pacer.spin_tail_ticks());
                    } else {
                        std::hint::spin_loop();
                    }
                }
            }
            let start = clock::now();
            let frame = presenter.begin().unwrap();
            unsafe { frame.clear([1.0; 4]) };
            presenter.present(&mut gpu, frame).unwrap();
            let presented = presenter.present_time();

            if index >= 5 {
                sig_to_start.push(clock::milliseconds(start - signal));
                if let Some(previous) = prev_sig {
                    sig_to_sig.push(clock::milliseconds(signal - previous));
                }
                if let Some(previous) = prev_present {
                    present_to_next_sig.push(clock::milliseconds(signal - previous));
                }
            }
            prev_sig = Some(signal);
            prev_present = Some(presented);
        }
        let median = |values: &mut [f64]| {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        };
        (median(&mut sig_to_start), median(&mut present_to_next_sig), median(&mut sig_to_sig))
    };

    let (unpaced_wait, unpaced_pres_to_sig, unpaced_period) = measure(false);
    let (paced_wait, paced_pres_to_sig, paced_period) = measure(true);
    let (unpaced2_wait, unpaced2_pres_to_sig, _) = measure(false);
    let (paced2_wait, paced2_pres_to_sig, _) = measure(true);

    let expected_wait = (refresh_ms - budget_ms).max(0.0);
    // Unpaced starts immediately after the signal, so Present sits almost a
    // full refresh before the next signal.
    assert!(unpaced_wait < 0.5, "unpaced waited {unpaced_wait:.3} ms after signal");
    assert!(unpaced2_wait < 0.5, "unpaced2 waited {unpaced2_wait:.3} ms after signal");
    // Paced waits roughly (1000 / R - B) ms after the signal, keeping the
    // cadence at 1000 / R while cutting present->next_signal to under B.
    if expected_wait > 2.0 {
        assert!((paced_wait - expected_wait).abs() < 0.5, "paced waited {paced_wait:.3} ms, expected ~{expected_wait:.3} ms");
        assert!((paced2_wait - expected_wait).abs() < 0.5, "paced2 waited {paced2_wait:.3} ms, expected ~{expected_wait:.3} ms");
        assert!(
            paced_pres_to_sig < unpaced_pres_to_sig - (expected_wait - 1.5),
            "paced present->sig {paced_pres_to_sig:.3} ms didn't drop vs unpaced {unpaced_pres_to_sig:.3} ms"
        );
        assert!(
            paced2_pres_to_sig < unpaced2_pres_to_sig - (expected_wait - 1.5),
            "paced2 present->sig {paced2_pres_to_sig:.3} ms didn't drop vs unpaced2 {unpaced2_pres_to_sig:.3} ms"
        );
        assert!((paced_period - refresh_ms).abs() < 0.5, "paced period {paced_period:.3} ms != {refresh_ms:.3} ms");
        assert!((unpaced_period - refresh_ms).abs() < 0.5, "unpaced period {unpaced_period:.3} ms != {refresh_ms:.3} ms");
    }
}
