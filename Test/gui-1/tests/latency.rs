// Tests the input latency that the PerfBar shows: from when GameInput got
// each reading that a frame took to when the display took the frame, the mean
// of those whose frames reached the screen from 1.1 to 0.1 seconds ago, and
// how frames that never reach the screen pass their readings on to the next
// frame that does. The presents' fates are made up, on the performance
// counter's clock.

use gui_1::clock;
use gui_1::performance::{Frame, LatencyState, Performance};
use present_timing::{Present, PresentMode};

fn ticks(milliseconds: f64) -> i64 {
    (milliseconds * clock::frequency() as f64 / 1000.0) as i64
}

fn close(value: f64, expected: f64) {
    assert!((value - expected).abs() < 0.001, "{value} isn't {expected}");
}

// Half a second ago, so that frames that reach the screen soon after are in
// the input latency's window, from 1.1 to 0.1 seconds ago.
fn recently() -> i64 {
    clock::now() - ticks(500.0)
}

// The present of the frame that called Present at a time, which DXGI's event
// times a little after, and when the display took it, if it did.
fn present(called: i64, screen: Option<i64>) -> Present {
    Present {
        start: called + 5,
        thread: 1,
        swap_chain: 0,
        mode: PresentMode::IndependentFlip,
        tearing: true,
        screen,
        flip_delay: 0,
    }
}

#[test]
fn a_reading_s_latency_runs_from_its_time_to_the_screen() {
    let base = recently();
    let mut performance = Performance::given();
    let frame = Frame {
        inputs: vec![base],
        present: base + ticks(3.0),
    };
    performance.presented(frame.clone());
    performance.known(vec![present(frame.present, Some(base + ticks(10.0)))]);
    performance.update(0.0);
    let summary = performance.summary();
    assert_eq!(summary.latency, LatencyState::Measuring);
    assert_eq!(summary.samples, 1);
    close(summary.mean, 10.0);
    assert_eq!(summary.mode, PresentMode::IndependentFlip);
    assert!(summary.immediate);
}

// Each reading that a frame took is a sample of its own.
#[test]
fn every_reading_that_a_frame_took_is_a_sample() {
    let base = recently();
    let mut performance = Performance::given();
    let frame = Frame {
        inputs: vec![base, base + ticks(2.0)],
        present: base + ticks(4.0),
    };
    performance.presented(frame.clone());
    performance.known(vec![present(frame.present, Some(base + ticks(10.0)))]);
    performance.update(0.0);
    let summary = performance.summary();
    assert_eq!(summary.samples, 2);
    close(summary.mean, 9.0);
}

#[test]
fn a_frame_that_never_reaches_the_screen_passes_its_readings_to_the_next_that_does() {
    let base = recently();
    let mut performance = Performance::given();
    let dropped = Frame {
        inputs: vec![base],
        present: base + ticks(2.0),
    };
    let shown = Frame {
        inputs: Vec::new(),
        present: base + ticks(4.0),
    };
    performance.presented(dropped.clone());
    performance.presented(shown.clone());
    performance.known(vec![present(dropped.present, None), present(shown.present, Some(base + ticks(9.0)))]);
    performance.update(0.0);
    let summary = performance.summary();
    assert_eq!(summary.samples, 1);
    close(summary.mean, 9.0);
}

// Reading A comes at 0 ms, and frame 1 reads it, but never reaches the
// screen. Reading B comes at 0.3 ms, and frame 2 reads it and reaches the
// screen at 10 ms, which is when both first show: A's latency is 10 ms, and
// B's 9.7 ms.
#[test]
fn readings_of_a_frame_that_never_reaches_the_screen_count_with_the_next_frame_s_own() {
    let base = recently();
    let mut performance = Performance::given();
    let dropped = Frame {
        inputs: vec![base],
        present: base + ticks(0.2),
    };
    let shown = Frame {
        inputs: vec![base + ticks(0.3)],
        present: base + ticks(0.4),
    };
    performance.presented(dropped.clone());
    performance.presented(shown.clone());
    performance.known(vec![present(dropped.present, None), present(shown.present, Some(base + ticks(10.0)))]);
    performance.update(0.0);
    let summary = performance.summary();
    assert_eq!(summary.samples, 2);
    close(summary.mean, 9.85);
}

// Every frame in a row that never reaches the screen passes its readings on
// to the first that does.
#[test]
fn readings_of_several_frames_in_a_row_that_never_reach_the_screen_all_count() {
    let base = recently();
    let mut performance = Performance::given();
    let mut presents = Vec::new();
    for index in 0..3 {
        let input = base + ticks(index as f64);
        let frame = Frame {
            inputs: vec![input],
            present: input,
        };
        performance.presented(frame);
        presents.push(present(input, None));
    }
    let shown = Frame {
        inputs: Vec::new(),
        present: base + ticks(3.0),
    };
    performance.presented(shown.clone());
    presents.push(present(shown.present, Some(base + ticks(10.0))));
    performance.known(presents);
    performance.update(0.0);
    let summary = performance.summary();
    assert_eq!(summary.samples, 3);
    close(summary.mean, 9.0);
}

// The readings of a frame that never reached the screen wait 5 seconds for a
// frame that does, and are dropped after that.
#[test]
fn readings_that_no_frame_shows_within_5_seconds_are_dropped() {
    let base = clock::now() - ticks(6000.0);
    let mut performance = Performance::given();
    let dropped = Frame {
        inputs: vec![base],
        present: base,
    };
    performance.presented(dropped.clone());
    performance.known(vec![present(dropped.present, None)]);
    performance.update(0.0);
    let later = recently();
    let shown = Frame {
        inputs: vec![later],
        present: later,
    };
    performance.presented(shown.clone());
    performance.known(vec![present(shown.present, Some(later + ticks(1.0)))]);
    performance.update(1.0);
    let summary = performance.summary();
    assert_eq!(summary.samples, 1);
    close(summary.mean, 1.0);
}

#[test]
fn frames_without_input_have_no_latency() {
    let base = recently();
    let mut performance = Performance::given();
    let mut presents = Vec::new();
    for index in 0..11 {
        let called = base + ticks(index as f64 * 10.0);
        performance.presented(Frame {
            inputs: Vec::new(),
            present: called,
        });
        presents.push(present(called, Some(called + ticks(5.0))));
    }
    performance.known(presents);
    performance.update(0.0);
    let summary = performance.summary();
    assert_eq!(summary.latency, LatencyState::Measuring);
    assert_eq!(summary.samples, 0);
}

#[test]
fn presents_that_aren_t_the_main_loop_s_are_left_alone() {
    let base = recently();
    let mut performance = Performance::given();
    let frame = Frame {
        inputs: vec![base],
        present: base + ticks(3.0),
    };
    performance.presented(frame.clone());
    // A present that started before the frame's Present call.
    performance.known(vec![present(base, Some(base + ticks(4.0)))]);
    performance.update(0.0);
    assert_eq!(performance.summary().latency, LatencyState::Starting);
    performance.known(vec![present(frame.present, Some(base + ticks(10.0)))]);
    performance.update(1.0);
    assert_eq!(performance.summary().samples, 1);
}

// A present is of the frame that called Present last before it started, even
// at 500 frames a second, after a frame whose present never came, like the
// first of a run, which the tracker loses: that frame mustn't take the next
// frame's present, and leave each frame the one after's.
#[test]
fn a_frame_without_a_present_doesn_t_take_the_next_frame_s_at_a_high_frame_rate() {
    let base = recently();
    let mut performance = Performance::given();
    let mut presents = Vec::new();
    for index in 0..50 {
        let input = base + ticks(index as f64 * 2.0);
        let frame = Frame {
            inputs: vec![input],
            present: input,
        };
        performance.presented(frame);
        if index > 0 {
            presents.push(present(input, Some(input + ticks(1.0))));
        }
    }
    performance.known(presents);
    performance.update(0.0);
    let summary = performance.summary();
    assert_eq!(summary.samples, 49);
    close(summary.mean, 1.0);
}

// The mean is of the samples whose frames reached the screen from 1.1 to 0.1
// seconds ago: not of those from before, which are dropped, nor of those from
// after, which come into the window later.
#[test]
fn the_mean_is_of_the_second_from_1_1_to_0_1_seconds_ago() {
    let now = clock::now();
    let mut performance = Performance::given();
    let mut presents = Vec::new();
    // A frame that reached the screen 1.199 seconds ago.
    let old = now - ticks(1200.0);
    performance.presented(Frame {
        inputs: vec![old],
        present: old,
    });
    presents.push(present(old, Some(old + ticks(1.0))));
    // Frames that reached the screen from 0.999 to 0.406 seconds ago, with
    // input latencies of 1 to 100 ms.
    for index in 0..100 {
        let input = now - ticks(1000.0) + ticks(index as f64 * 5.0);
        performance.presented(Frame {
            inputs: vec![input],
            present: input,
        });
        presents.push(present(input, Some(input + ticks(index as f64 + 1.0))));
    }
    // A frame that reached the screen 0.05 seconds ago.
    let new = now - ticks(150.0);
    performance.presented(Frame {
        inputs: vec![new],
        present: new,
    });
    presents.push(present(new, Some(new + ticks(100.0))));
    performance.known(presents);
    performance.update_at(0.0, now);
    let summary = performance.summary();
    assert_eq!(summary.samples, 100);
    close(summary.mean, 50.5);
}

// A sample comes into the window 0.1 seconds after its frame reached the
// screen, and is dropped 1.1 seconds after.
#[test]
fn a_sample_counts_from_0_1_to_1_1_seconds_after_its_frame_reached_the_screen() {
    let base = clock::now();
    let mut performance = Performance::given();
    let frame = Frame {
        inputs: vec![base],
        present: base,
    };
    performance.presented(frame.clone());
    let screen = base + ticks(10.0);
    performance.known(vec![present(frame.present, Some(screen))]);
    performance.update_at(0.0, screen + ticks(99.0));
    assert_eq!(performance.summary().samples, 0);
    performance.update_at(1.0, screen + ticks(101.0));
    assert_eq!(performance.summary().samples, 1);
    performance.update_at(2.0, screen + ticks(1099.0));
    assert_eq!(performance.summary().samples, 1);
    performance.update_at(3.0, screen + ticks(1101.0));
    assert_eq!(performance.summary().samples, 0);
}

#[test]
fn without_presents_there_is_no_latency_and_it_says_why() {
    let mut performance = Performance::without_latency("none in a test");
    performance.frame_started(0.0);
    performance.frame_started(0.01);
    performance.update(0.01);
    let summary = performance.summary();
    assert_eq!(summary.latency, LatencyState::Unavailable("none in a test".to_string()));
    close(summary.frames_per_second, 100.0);
}
