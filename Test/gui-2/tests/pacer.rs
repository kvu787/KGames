// The frame pacer, without a window: NVIDIA's cap, each frame due an
// interval and the margin after the last got to the screen, less the
// quickest time that one of the last frames took to get there, frames whose
// times on the screen aren't known, late frames, and starting again. Then
// when the loop hears when frames got to the screen, its wait timer, and,
// when asked, a real swap chain's frames.

use gui_2::clock;
use gui_2::graphics::{AdapterChoice, Gpu, Presenter};
use gui_2::{LATE_TOLERANCE_MS, MARGIN_MS, Pacer, RECENT_FRAMES, SPIN_TAIL_MS, WaitTimer, Window, capped_rate, takes_frames_directly};
use present_timing::PresentMode;

// 10 MHz, Windows 11's performance counter: 10,000 ticks a millisecond.
const FREQUENCY: i64 = 10_000_000;

fn ticks(ms: f64) -> i64 {
    (ms * FREQUENCY as f64 / 1000.0).round() as i64
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} isn't {expected}");
}

#[test]
fn the_rate_is_nvidia_s_cap_for_g_sync() {
    close(capped_rate(120.0), 116.0);
    close(capped_rate(144.0), 138.24);
    close(capped_rate(240.0), 224.0);
    close(capped_rate(60.0), 59.0);
    // A frame's interval is always longer than the display's refresh.
    for refresh in [60.0, 120.0, 144.0, 165.0, 240.0, 360.0] {
        assert!(1.0 / capped_rate(refresh) > 1.0 / refresh, "{refresh} Hz");
    }
    let pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    assert_eq!(pacer.rate(), 116.0);
    assert_eq!(pacer.interval_ticks(), ticks(1000.0 / 116.0));
    assert_eq!(pacer.spin_tail_ticks(), ticks(SPIN_TAIL_MS));
    assert_eq!(MARGIN_MS, 0.1);
    assert_eq!(RECENT_FRAMES, 8);
}

#[test]
fn rates_that_aren_t_above_0_have_no_pacer() {
    for rate in [0.0, -60.0, f64::NAN, f64::INFINITY] {
        assert!(Pacer::with_frequency(rate, FREQUENCY).is_none(), "{rate}");
    }
    assert!(Pacer::with_frequency(116.0, 0).is_none());
}

#[test]
fn the_first_frame_starts_at_once_and_the_next_an_interval_after_it_until_it_s_on_the_screen() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    assert_eq!(pacer.due(), None);
    assert!(!pacer.start(ticks(100.0)));
    assert!(pacer.showing());
    assert_eq!(pacer.due(), Some(ticks(100.0) + interval));
}

// Starts the frame that's due, a few microseconds after its time, as the
// loop's spin sees it, which reaches the screen `took_ms` after its start.
// Returns when it started, when it got to the screen, and whether it was
// late.
fn frame(pacer: &mut Pacer, took_ms: f64) -> (i64, i64, bool) {
    let started = pacer.due().unwrap_or(0) + ticks(0.02);
    let late = pacer.start(started);
    assert!(pacer.showing());
    let screen = started + ticks(took_ms);
    pacer.shown(screen);
    assert!(!pacer.showing());
    (started, screen, late)
}

// Each frame gets to NVIDIA's limiter the margin after the cap's interval
// after the last: frames that take as long to get to the screen are an
// interval and the margin apart.
#[test]
fn each_frame_is_due_an_interval_and_the_margin_after_the_last_got_to_the_screen_less_the_quickest() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    let margin = ticks(MARGIN_MS);
    pacer.start(0);
    pacer.shown(ticks(0.32));
    // The frames get to the screen 0.32 ms after their times, as each starts
    // 0.02 ms late.
    assert_eq!(pacer.due(), Some(ticks(0.32) + interval + margin - ticks(0.32)));
    for _ in 0..1000 {
        let due = pacer.due().unwrap();
        let (_, screen, late) = frame(&mut pacer, 0.3);
        assert!(!late);
        assert_eq!(pacer.due(), Some(screen + interval + margin - ticks(0.32)));
        assert_eq!(pacer.due(), Some(due + interval + margin));
    }
}

// A frame that takes longer than the quickest of the last to get to the
// screen has the next start later, by as much: it would get to the limiter
// sooner than it can let it go otherwise.
#[test]
fn a_frame_slower_than_the_quickest_has_the_next_start_later_by_as_much() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    let margin = ticks(MARGIN_MS);
    pacer.start(0);
    pacer.shown(ticks(0.22));
    for frame_number in 1..=100 {
        let took = if frame_number % 3 == 0 { 0.35 } else { 0.2 };
        let due = pacer.due().unwrap();
        frame(&mut pacer, took);
        assert_eq!(pacer.due(), Some(due + interval + margin + ticks(took - 0.2)));
    }
}

// A slow frame gets to the screen late, and NVIDIA's limiter would hold the
// next until the cap's interval after it: the next starts later instead, and
// the ones after it are an interval and the margin apart again.
#[test]
fn a_frame_that_gets_to_the_screen_late_moves_the_next_one_later() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    let margin = ticks(MARGIN_MS);
    pacer.start(0);
    pacer.shown(ticks(0.32));
    for _ in 0..10 {
        frame(&mut pacer, 0.3);
    }
    let due = pacer.due().unwrap();
    let (_, screen, _) = frame(&mut pacer, 5.3);
    assert_eq!(pacer.due(), Some(screen + interval + margin - ticks(0.32)));
    assert_eq!(pacer.due(), Some(due + interval + margin + ticks(5.0)));
    for _ in 0..10 {
        let due = pacer.due().unwrap();
        let (_, _, late) = frame(&mut pacer, 0.3);
        assert!(!late);
        assert_eq!(pacer.due(), Some(due + interval + margin));
    }
}

// A program whose frames take longer from now on: each has the next start
// later until the quickest of the last 8 is as slow, and then they're an
// interval and the margin apart again.
#[test]
fn frames_that_take_longer_from_now_on_are_paced_by_their_new_times() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    let margin = ticks(MARGIN_MS);
    pacer.start(0);
    pacer.shown(ticks(0.32));
    for _ in 0..10 {
        frame(&mut pacer, 0.3);
    }
    let mut later = 0;
    for _ in 0..RECENT_FRAMES {
        let due = pacer.due().unwrap();
        frame(&mut pacer, 3.3);
        if pacer.due().unwrap() > due + interval + margin {
            later += 1;
        }
    }
    assert_eq!(later, RECENT_FRAMES - 1);
    for _ in 0..20 {
        let due = pacer.due().unwrap();
        frame(&mut pacer, 3.3);
        assert_eq!(pacer.due(), Some(due + interval + margin));
    }
}

// A frame that gets to the screen quicker than any of the last is the
// quickest, and the next is due an interval and the margin after its time:
// never sooner.
#[test]
fn the_next_frame_is_never_due_sooner_than_an_interval_after_the_last_one_s_time() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    let margin = ticks(MARGIN_MS);
    pacer.start(0);
    pacer.shown(ticks(0.52));
    for _ in 0..10 {
        frame(&mut pacer, 0.5);
    }
    let due = pacer.due().unwrap();
    frame(&mut pacer, 0.1);
    assert_eq!(pacer.due(), Some(due + interval + margin));
}

// While Windows composes the window's frames, the loop doesn't hear when
// they got to the screen: each is due an interval after the last one's time,
// a few microseconds before it started, so that they don't drift.
#[test]
fn frames_whose_times_on_the_screen_aren_t_known_start_an_interval_apart_without_drifting() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    pacer.start(0);
    for frame in 1..=1000 {
        let due = pacer.due().unwrap();
        assert_eq!(due, frame * interval);
        assert!(!pacer.start(due + ticks(0.02)));
        pacer.forget_showing();
        assert!(!pacer.showing());
    }
    assert_eq!(pacer.due(), Some(1001 * interval));
}

#[test]
fn a_frame_that_starts_after_its_time_and_the_tolerance_is_late_and_the_next_is_timed_from_it() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    let margin = ticks(MARGIN_MS);
    pacer.start(0);
    pacer.shown(ticks(0.3));
    // Within the tolerance: on time, and its time is when it was due.
    let due = pacer.due().unwrap();
    assert!(!pacer.start(due + ticks(LATE_TOLERANCE_MS)));
    pacer.shown(due + ticks(0.3));
    assert_eq!(pacer.due(), Some(due + interval + margin));
    // A 5 ms hitch, while the GPU or DXGI wasn't ready: late, and its time
    // is when it started.
    let due = pacer.due().unwrap();
    let late = due + ticks(5.0);
    assert!(pacer.start(late));
    pacer.shown(late + ticks(0.3));
    assert_eq!(pacer.due(), Some(late + interval + margin));
    // And then on time again.
    let due = pacer.due().unwrap();
    assert!(!pacer.start(due));
}

// After being minimized, or with vertical sync switched, the next frame
// starts at once, and the time that the last frames took to get to the
// screen is forgotten, as it may have changed.
#[test]
fn starting_again_starts_the_next_frame_at_once_and_forgets_the_last_frames() {
    let mut pacer = Pacer::with_frequency(116.0, FREQUENCY).unwrap();
    let interval = pacer.interval_ticks();
    let margin = ticks(MARGIN_MS);
    pacer.start(0);
    pacer.shown(ticks(0.3));
    for _ in 0..10 {
        frame(&mut pacer, 0.3);
    }
    pacer.start(pacer.due().unwrap());
    assert!(pacer.showing());
    pacer.restart();
    assert!(!pacer.showing());
    assert_eq!(pacer.due(), None);
    // Heard of without a frame on its way: nothing changes.
    pacer.shown(ticks(5_000.0));
    assert_eq!(pacer.due(), None);
    // Minimized for 10 seconds, and composed for a while once restored.
    assert!(!pacer.start(ticks(10_000.0)));
    pacer.shown(ticks(10_002.0));
    assert_eq!(pacer.due(), Some(ticks(10_000.0) + interval + margin));
}

#[test]
fn the_loop_hears_when_frames_get_to_the_screen_while_the_display_takes_them_directly() {
    for full_screen in [false, true] {
        for mode in [PresentMode::IndependentFlip, PresentMode::OverlayPlane, PresentMode::LegacyFlip] {
            assert!(takes_frames_directly(Some(mode), full_screen), "{mode:?}");
        }
        for mode in [PresentMode::LegacyCopy, PresentMode::ComposedFlip, PresentMode::ComposedGpuCopy, PresentMode::ComposedCpuCopy] {
            assert!(!takes_frames_directly(Some(mode), full_screen), "{mode:?}");
        }
        // Without the PerfBar's ETW session, or before it knows: as while the
        // window has focus and fills its display.
        assert_eq!(takes_frames_directly(Some(PresentMode::Unknown), full_screen), full_screen);
        assert_eq!(takes_frames_directly(None, full_screen), full_screen);
    }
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
    assert!((2.0..100.0).contains(&elapsed), "waited {elapsed:.3} ms for a 3 ms timer");
}

// Runs the main loop's pacing on a real D3D12 swap chain with vertical sync,
// in a window that's never shown, so never takes focus, at the primary
// display's cap: a hidden window's frames are composed at the display's
// fixed rate, without G-SYNC, so the loop doesn't hear when they got to the
// screen, and frames start an interval apart, to within a few microseconds,
// and never closer together. As 116 frames a second drift against 120
// refreshes, about one frame in 29 waits for a refresh, and the next is late.
// With G-SYNC, none would be.
#[test]
#[ignore = "times real presents: run it on an idle machine"]
fn a_real_swap_chain_s_frames_start_on_the_pacer_s_schedule() {
    let all = displays::enumerate().unwrap();
    let display = displays::primary(&all).unwrap();
    let rate = capped_rate(display.refresh_rate.unwrap());

    let mut window = Window::create("PacerSwapChainTest", display.monitor, false).unwrap();
    let mut gpu = Gpu::new(AdapterChoice::Monitor(window.monitor())).unwrap();
    let (width, height) = window.client_size();
    let mut presenter = Presenter::new(&gpu, window.hwnd(), width, height).unwrap();
    presenter.set_vsync(true);
    let timer = WaitTimer::new().unwrap();
    let mut pacer = Pacer::new(rate).unwrap();

    let mut starts = Vec::new();
    let mut late = 0;
    while starts.len() < 300 {
        window.pump();
        if let Some(due) = pacer.due() {
            let remaining = due - clock::now();
            if remaining > 0 {
                if remaining > pacer.spin_tail_ticks() {
                    timer.wait_until_or_message(due - pacer.spin_tail_ticks());
                } else {
                    std::hint::spin_loop();
                }
                continue;
            }
        }
        if !presenter.poll_ready(&gpu) {
            presenter.wait_ready(&gpu, 100).unwrap();
            continue;
        }
        let now = clock::now();
        if pacer.start(now) {
            late += 1;
        }
        starts.push(now);
        let frame = presenter.begin().unwrap();
        unsafe { frame.clear([1.0; 4]) };
        presenter.present(&mut gpu, frame).unwrap();
    }

    let interval = 1000.0 / rate;
    let mut intervals: Vec<f64> = starts[10..].windows(2).map(|pair| clock::milliseconds(pair[1] - pair[0])).collect();
    intervals.sort_by(f64::total_cmp);
    let median = intervals[intervals.len() / 2];
    assert!((median - interval).abs() < 0.02, "frames started {median:.3} ms apart, not {interval:.3} ms");
    let early = intervals[intervals.len() / 100];
    assert!(early > interval - 0.3, "1% of frames started {early:.3} ms or less apart");
    assert!(late * 10 < starts.len(), "{late} of {} frames were late", starts.len());
}
