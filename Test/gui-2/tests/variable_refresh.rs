// The startup check that the display has a variable refresh rate, from the
// refreshes that the scan line places, made up here: 10 ms apart as a
// variable refresh rate follows 100 frames a second at 120 Hz, or 8.33 ms
// apart at a fixed 120 Hz.

use gui_2::{FOLLOWED, VariableRefreshCheck, Verdict, WHOLE_MARGIN, check_rate, fixed_message, judge, unknown_rate_message};
use scan_line::{Edge, Event};
use windows_api_raw::HMONITOR;

// 10 MHz, Windows 11's performance counter: 10,000 ticks a millisecond.
const FREQUENCY: i64 = 10_000_000;
// 50 microseconds, as sharp as a first line must be to count.
const SHARP: i64 = 500;

fn ticks(ms: f64) -> i64 {
    (ms * FREQUENCY as f64 / 1000.0).round() as i64
}

// First lines that many milliseconds apart, each with its blank's start
// 0.5 ms before it, all known to within `uncertainty`.
fn refreshes(intervals_ms: &[f64], uncertainty: i64) -> Vec<Event> {
    let mut events = Vec::new();
    let mut time = ticks(100.0);
    let mut push = |time: i64| {
        events.push(Event {
            edge: Edge::BlankStart,
            time: time - ticks(0.5),
            uncertainty: 1_000,
        });
        events.push(Event {
            edge: Edge::FirstLine,
            time,
            uncertainty,
        });
    };
    push(time);
    for interval in intervals_ms {
        time += ticks(*interval);
        push(time);
    }
    events
}

fn median(verdict: Verdict) -> f64 {
    match verdict {
        Verdict::Fixed { median: Some(median) } => median,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_check_s_frames_are_5_6_of_the_refresh_rate() {
    assert_eq!(check_rate(120.0), 100.0);
    assert_eq!(check_rate(144.0), 120.0);
    assert_eq!(check_rate(60.0), 50.0);
}

#[test]
fn refreshes_that_follow_the_frames_are_a_variable_refresh_rate() {
    let events = refreshes(&[10.0; 100], 20);
    assert_eq!(judge(&events, 120.0, FREQUENCY), Verdict::Variable);
}

#[test]
fn refreshes_at_the_display_s_rate_are_a_fixed_one() {
    let events = refreshes(&[1000.0 / 120.0; 120], 20);
    let median = median(judge(&events, 120.0, FREQUENCY));
    assert!((median - 8.333).abs() < 0.001, "{median}");
}

// Until Windows gives the window's frames to the display directly, they're
// composed at the display's rate.
#[test]
fn refreshes_that_follow_the_frames_after_some_at_the_display_s_rate_are_a_variable_one() {
    let mut intervals = vec![1000.0 / 120.0; 30];
    intervals.extend([10.0; FOLLOWED]);
    let events = refreshes(&intervals, 20);
    assert_eq!(judge(&events, 120.0, FREQUENCY), Verdict::Variable);
}

#[test]
fn fewer_than_10_that_follow_the_frames_aren_t_a_variable_refresh_rate() {
    let mut intervals = vec![1000.0 / 120.0; 100];
    intervals.extend([10.0; FOLLOWED - 1]);
    let events = refreshes(&intervals, 20);
    assert!(matches!(judge(&events, 120.0, FREQUENCY), Verdict::Fixed { .. }));
}

// Frames that come over a millisecond early or late, as on a busy machine,
// or as a program loads, have some refreshes about a refresh interval after
// the last, and the rest still follow the frames. As measured with every
// third frame's present 0.5 ms late, at 100 frames a second.
#[test]
fn refreshes_that_follow_uneven_frames_are_a_variable_refresh_rate() {
    let mut intervals = vec![1000.0 / 120.0; 4];
    for _ in 0..30 {
        intervals.extend([10.0, 11.05, 8.61]);
    }
    let events = refreshes(&intervals, 20);
    assert_eq!(judge(&events, 120.0, FREQUENCY), Verdict::Variable);
}

// More than 0.05 of a refresh interval from a whole number of them: not one,
// nor two, as a fixed rate's refreshes are when the scan line misses one, nor
// three.
#[test]
fn only_intervals_off_a_whole_number_of_refreshes_count() {
    assert_eq!(WHOLE_MARGIN, 0.05);
    let refresh = 1000.0 / 120.0;
    let cases = [
        (1.0, false),
        (1.04, false),
        (1.06, true),
        (1.5, true),
        (1.94, true),
        (1.96, false),
        (2.0, false),
        (2.04, false),
        (2.5, true),
        (3.0, false),
    ];
    for (factor, variable) in cases {
        let events = refreshes(&[refresh * factor; 20], 20);
        assert_eq!(judge(&events, 120.0, FREQUENCY) == Verdict::Variable, variable, "{factor}");
    }
}

// First lines that a slow read of the scan line blurs don't say when the
// refresh started.
#[test]
fn only_sharp_first_lines_count() {
    let events = refreshes(&[10.0; 100], SHARP + 1);
    assert_eq!(judge(&events, 120.0, FREQUENCY), Verdict::Fixed { median: None });
    let events = refreshes(&[10.0; 100], SHARP);
    assert_eq!(judge(&events, 120.0, FREQUENCY), Verdict::Variable);
}

#[test]
fn without_refreshes_there_s_no_median() {
    assert_eq!(judge(&[], 120.0, FREQUENCY), Verdict::Fixed { median: None });
    let events = refreshes(&[], 20);
    assert_eq!(judge(&events, 120.0, FREQUENCY), Verdict::Fixed { median: None });
}

#[test]
fn the_messages_say_what_was_measured_and_to_turn_g_sync_on() {
    let message = fixed_message("CVVNY2 (PA278QV)", 120.0, Some(1000.0 / 120.0));
    assert_eq!(
        message,
        "It needs a variable refresh rate, like G-SYNC, on CVVNY2 (PA278QV), which it checks as it starts: as it drew 100 \
         frames a second, the display refreshed every 8.33 ms (the median), not with each frame, every 10.00 ms. Turn on \
         G-SYNC for this display in the NVIDIA app or the NVIDIA Control Panel, for full screen mode, and run it again."
    );
    let message = fixed_message("CVVNY2 (PA278QV)", 120.0, None);
    assert!(message.contains("on CVVNY2 (PA278QV), which it checks as it starts: the display's scan line showed no refreshes. Turn on G-SYNC"), "{message}");
    let message = unknown_rate_message("CVVNY2 (PA278QV)");
    assert!(message.contains("on CVVNY2 (PA278QV)") && message.ends_with("but Windows doesn't say its refresh rate."), "{message}");
}

// Without focus, the check waits, and doesn't read the scan line, which it
// can't for a display that isn't there.
#[test]
fn the_check_waits_for_focus_and_says_why_it_can_t_read_the_scan_line() {
    let mut check = VariableRefreshCheck::new(HMONITOR::default(), 120.0);
    assert_eq!(check.refresh_rate(), 120.0);
    for now in 0..10 {
        assert_eq!(check.update(false, now * FREQUENCY, FREQUENCY), Ok(None));
    }
    let error = check.update(true, 10 * FREQUENCY, FREQUENCY).unwrap_err();
    assert!(error.starts_with("Couldn't check that the display has a variable refresh rate: "), "{error}");
}
