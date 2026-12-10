// The check, as a program starts in the foreground, that its display has a
// variable refresh rate, like G-SYNC, which the frame pacer needs (see
// Documentation/FramePacer.md). Once it passes, the program takes it that
// the display keeps it.
//
// For a second of frames while the window has focus, and fills the display,
// as G-SYNC for full screen needs it to, the pacer starts them
// at 5/6 of the display's refresh rate, 100 a second at 120 Hz, and
// Library/scan-line reads when the display's refreshes start. With a variable
// refresh rate, the display waits for each frame and refreshes as it comes,
// 10 ms apart at 120 Hz. With a fixed one, it refreshes every 8.33 ms,
// whatever the frames do. Losing focus, or the display, starts the second
// again, as G-SYNC that's on for full screen only stops meanwhile.

use scan_line::{Event, Sampler, refresh_intervals};
use windows_api_raw::HMONITOR;

// How long the check reads the scan line for, with the window in focus.
pub const CHECK_SECONDS: f64 = 1.0;

// How many refreshes that weren't a whole number of the display's refresh
// intervals after the last one mean that it waited for the frames: about
// 0.1 s of them at 120 Hz. A fixed refresh rate's refreshes always are, to
// within the 50 microseconds that their first lines are known to, and so
// are the first frames', before Windows gives the window's frames to the
// display directly. They needn't be in a row: a frame that's late or early
// by over a millisecond, like on a busy machine, or as a program loads, can
// come about a refresh interval after the last, which says nothing either
// way.
pub const FOLLOWED: usize = 10;

// How far from a whole number of refresh intervals a refresh's time after
// the last one must be to say that the display waited for a frame: 0.05 of
// one, 0.42 ms at 120 Hz, where the scan line's 50 microseconds at each end
// are at most 0.012 of one, and 0.036 at 360 Hz.
pub const WHOLE_MARGIN: f64 = 0.05;

// How many frames a second the check's frames start: 5/6 of the display's
// refresh rate.
pub fn check_rate(refresh_rate: f64) -> f64 {
    refresh_rate * 5.0 / 6.0
}

// What the refreshes said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Variable,
    // With the median time between refreshes, in milliseconds, if the scan
    // line placed any.
    Fixed { median: Option<f64> },
}

// What the refreshes that the scan line's `events` place say about a display
// at `refresh_rate` Hz that was sent frames at `check_rate`, on a counter of
// `frequency` ticks a second.
pub fn judge(events: &[Event], refresh_rate: f64, frequency: i64) -> Verdict {
    let refresh_interval = frequency as f64 / refresh_rate;
    // First lines known to within 50 microseconds.
    let intervals = refresh_intervals(events, frequency / 20_000);
    let followed = intervals
        .iter()
        .filter(|&&interval| {
            let refreshes = interval as f64 / refresh_interval;
            (refreshes - refreshes.round()).abs() > WHOLE_MARGIN
        })
        .count();
    if followed >= FOLLOWED {
        return Verdict::Variable;
    }
    let mut milliseconds: Vec<f64> = intervals.iter().map(|&interval| interval as f64 * 1000.0 / frequency as f64).collect();
    milliseconds.sort_by(f64::total_cmp);
    let median = (!milliseconds.is_empty()).then(|| milliseconds[milliseconds.len() / 2]);
    Verdict::Fixed { median }
}

// What a program says, and exits with, when Windows doesn't say its
// display's refresh rate: `display` is like "CVVNY2 (PA278QV)".
pub fn unknown_rate_message(display: &str) -> String {
    format!("It needs a variable refresh rate, like G-SYNC, on {display}, which it checks as it starts, but Windows doesn't say its refresh rate.")
}

// What a program says, and exits with, when its display's refresh rate is
// fixed: `display` is like "CVVNY2 (PA278QV)".
pub fn fixed_message(display: &str, refresh_rate: f64, median: Option<f64>) -> String {
    let check_rate = check_rate(refresh_rate);
    let measured = match median {
        Some(median) => format!(
            "as it drew {check_rate:.0} frames a second, the display refreshed every {median:.2} ms (the median), not with \
             each frame, every {:.2} ms",
            1000.0 / check_rate
        ),
        None => "the display's scan line showed no refreshes".to_string(),
    };
    format!(
        "It needs a variable refresh rate, like G-SYNC, on {display}, which it checks as it starts: {measured}. Turn on \
         G-SYNC for this display in the NVIDIA app or the NVIDIA Control Panel, for full screen mode, and run it again."
    )
}

// The check as it runs, a second of frames with focus, on the display that
// the window is on, at its refresh rate.
pub struct VariableRefreshCheck {
    monitor: HMONITOR,
    refresh_rate: f64,
    // Reading the scan line, since `started`, while the window has focus.
    sampler: Option<(Sampler, i64)>,
}

impl VariableRefreshCheck {
    pub fn new(monitor: HMONITOR, refresh_rate: f64) -> VariableRefreshCheck {
        VariableRefreshCheck {
            monitor,
            refresh_rate,
            sampler: None,
        }
    }

    pub fn refresh_rate(&self) -> f64 {
        self.refresh_rate
    }

    // On each pass of the main loop: the verdict once the window has had
    // focus, and filled the display, for the check's second, or None until
    // then, or why the scan line can't be read.
    pub fn update(&mut self, counting: bool, now: i64, frequency: i64) -> Result<Option<Verdict>, String> {
        if !counting {
            // Starts again with focus.
            if let Some((sampler, _)) = self.sampler.take() {
                sampler.stop();
            }
            return Ok(None);
        }
        match &self.sampler {
            None => {
                let sampler = Sampler::start(self.monitor)
                    .map_err(|error| format!("Couldn't check that the display has a variable refresh rate: {error}"))?;
                self.sampler = Some((sampler, now));
                Ok(None)
            }
            Some((_, started)) if ((now - started) as f64) < CHECK_SECONDS * frequency as f64 => Ok(None),
            Some(_) => {
                let (sampler, _) = self.sampler.take().unwrap();
                let recording = sampler.stop();
                Ok(Some(judge(&recording.events, self.refresh_rate, frequency)))
            }
        }
    }
}
