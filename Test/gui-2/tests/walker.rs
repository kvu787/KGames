// How each frame walks GameInput's stream of keyboard readings, on a stream
// made up to be like GameInput's, as Library/gui-1's tests walk it.

use game_input_raw::{GAMEINPUT_E_DEVICE_DISCONNECTED, GAMEINPUT_E_READING_NOT_FOUND, GAMEINPUT_E_REFERENCE_READING_TOO_OLD};

// GameInput's stream, made up, for walking: each reading is a device's and a
// value, in the stream's order, which keeps the newest `kept` readings, as
// GameInput's history does, and each device's newest reading however old,
// as GameInput does. Two readings can have the same value, as two of
// GameInput's readings can have the same timestamp, and are still two
// readings: each is known by where it is, as GameInput's are by their
// objects.
struct Stream {
    readings: Vec<(u8, u32)>,
    kept: usize,
}

impl Stream {
    fn kept(&self, index: usize) -> bool {
        index + self.kept >= self.readings.len()
    }
}

impl gui_2::keyboards::Stream for Stream {
    type Reading = usize;
    type Device = u8;

    fn current(&self, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
        (0..self.readings.len())
            .rev()
            .find(|index| device.is_none_or(|device| self.readings[*index].0 == *device))
            .ok_or(GAMEINPUT_E_READING_NOT_FOUND)
    }

    fn next(&self, after: &usize, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
        if !self.kept(*after) {
            return Err(GAMEINPUT_E_REFERENCE_READING_TOO_OLD);
        }
        (*after + 1..self.readings.len())
            .find(|index| device.is_none_or(|device| self.readings[*index].0 == *device))
            .ok_or(GAMEINPUT_E_READING_NOT_FOUND)
    }

    fn previous(&self, before: &usize) -> Result<usize, windows_core::HRESULT> {
        if !self.kept(*before) {
            return Err(GAMEINPUT_E_REFERENCE_READING_TOO_OLD);
        }
        before.checked_sub(1).filter(|index| self.kept(*index)).ok_or(GAMEINPUT_E_READING_NOT_FOUND)
    }

    fn device(&self, reading: &usize) -> Option<u8> {
        Some(self.readings[*reading].0)
    }
}

// A frame's walk, as each reading's device and value, and whether it lost
// its place.
fn walk(walker: &mut gui_2::keyboards::Walker<Stream>, stream: &Stream, devices: &[u8]) -> (Vec<(u8, u32)>, bool) {
    let walked = walker.walk(stream, devices);
    (walked.readings.iter().map(|index| stream.readings[*index]).collect(), walked.restarted)
}

const PAD: u8 = 1;
const KEYS: u8 = 2;
const MICE: u8 = 3;

// Each frame walks GameInput's stream from the last reading it handed out,
// as Microsoft's GameInputSequential sample does, and hands out every reading
// after it once, in the stream's order, whatever their values: nothing is
// sorted, merged or told apart by its time.
#[test]
fn a_frame_hands_out_every_reading_after_the_last_once_in_the_stream_s_order() {
    let mut stream = Stream { readings: vec![(PAD, 5)], kept: 100 };
    let mut walker = gui_2::keyboards::Walker::default();
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(PAD, 5)], false));
    // Readings whose times go back, and two the same, keep their order.
    stream.readings.extend([(KEYS, 30), (PAD, 20), (PAD, 20), (KEYS, 40)]);
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(KEYS, 30), (PAD, 20), (PAD, 20), (KEYS, 40)], false));
    // Nothing new: nothing again.
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![], false));
}

// The first walk hands out what the history has, in the stream's order,
// after the newest reading of each device that has none in it, which left
// the history, whose order the history no longer has, so that every device's
// state is known from the start.
#[test]
fn the_first_walk_hands_out_the_history() {
    let stream = Stream {
        readings: vec![(MICE, 1), (KEYS, 2), (PAD, 3), (KEYS, 4), (PAD, 5)],
        kept: 4,
    };
    let mut walker = gui_2::keyboards::Walker::default();
    assert_eq!(
        walk(&mut walker, &stream, &[PAD, KEYS, MICE]),
        (vec![(MICE, 1), (KEYS, 2), (PAD, 3), (KEYS, 4), (PAD, 5)], false)
    );
}

// A frame that took longer than GameInput's history lasts loses its place in
// the stream. It starts over from the history's start: a key let go of in
// the readings that left the history is let go of, rather than held until the
// keyboard reads again, while a gamepad that reads thousands of times a
// second filled the history. Only the readings that left the history are
// lost, and nothing is handed out twice.
#[test]
fn a_frame_that_loses_its_place_starts_over_from_the_history_s_start() {
    let mut stream = Stream { readings: vec![(KEYS, 1)], kept: 3 };
    let mut walker = gui_2::keyboards::Walker::default();
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(KEYS, 1)], false));
    // The key let go of, then the gamepad's readings, which push it out.
    stream.readings.extend([(KEYS, 0), (PAD, 10), (PAD, 11), (PAD, 12), (PAD, 13), (PAD, 14)]);
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(KEYS, 0), (PAD, 12), (PAD, 13), (PAD, 14)], true));
    stream.readings.push((PAD, 15));
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(PAD, 15)], false));
    // Losing its place again with nothing new from the keyboard: its newest
    // reading went out already, and isn't handed out again.
    stream.readings.extend([(PAD, 16), (PAD, 17), (PAD, 18), (PAD, 19)]);
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(PAD, 17), (PAD, 18), (PAD, 19)], true));
}

// A key tapped while a frame took longer than the history lasts isn't lost
// if the history still has it, though the last reading handed out left it.
#[test]
fn a_tap_still_in_the_history_counts_after_losing_the_place() {
    let mut stream = Stream { readings: vec![(KEYS, 1)], kept: 4 };
    let mut walker = gui_2::keyboards::Walker::default();
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(KEYS, 1)], false));
    stream.readings.extend([(PAD, 10), (KEYS, 2), (KEYS, 3), (PAD, 11)]);
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(PAD, 10), (KEYS, 2), (KEYS, 3), (PAD, 11)], true));
}

// Until the process has its first reading, GameInput's newest reading isn't
// in the history: it's a device's state at rest, from which GetNextReading
// and GetPreviousReading fail, as measured with GameInput 4.0.306. Each walk
// starts over until the first reading, and the walk that finds the first
// readings hands out all of them, a key's tap among them.
#[test]
fn the_walk_starts_from_the_state_at_rest_that_gameinput_gives_before_any_reading() {
    // GameInput as it starts: a device's state at rest, outside the history,
    // until there are readings.
    struct Starting(Stream);
    const AT_REST: usize = 1000;
    impl gui_2::keyboards::Stream for Starting {
        type Reading = usize;
        type Device = u8;
        fn current(&self, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
            self.0.current(device).or(Ok(AT_REST + device.copied().unwrap_or(MICE) as usize))
        }
        fn next(&self, after: &usize, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
            if *after >= AT_REST { Err(GAMEINPUT_E_REFERENCE_READING_TOO_OLD) } else { self.0.next(after, device) }
        }
        fn previous(&self, before: &usize) -> Result<usize, windows_core::HRESULT> {
            if *before >= AT_REST { Err(GAMEINPUT_E_REFERENCE_READING_TOO_OLD) } else { self.0.previous(before) }
        }
        fn device(&self, reading: &usize) -> Option<u8> {
            if *reading >= AT_REST { Some((*reading - AT_REST) as u8) } else { self.0.device(reading) }
        }
    }
    let mut stream = Starting(Stream { readings: Vec::new(), kept: 100 });
    let mut walker = gui_2::keyboards::Walker::default();
    assert_eq!(walker.walk(&stream, &[KEYS, MICE]).readings, [AT_REST + MICE as usize]);
    assert_eq!(walker.walk(&stream, &[KEYS, MICE]).readings, Vec::<usize>::new());
    // A key's tap and the mouse's motion, in one frame.
    stream.0.readings.extend([(KEYS, 1), (KEYS, 0), (MICE, 5)]);
    assert_eq!(walker.walk(&stream, &[KEYS, MICE]).readings, [0, 1, 2]);
    stream.0.readings.push((KEYS, 7));
    let walked = walker.walk(&stream, &[KEYS, MICE]);
    assert_eq!((walked.readings, walked.restarted), (vec![3], false));
}

// A walk that loses its place with readings after the last one handed out
// still in the history hands out all of those, in the stream's order, and not
// the ones before the last reading handed out.
#[test]
fn a_restart_in_the_history_hands_out_only_what_came_after_the_last_reading() {
    // A stream whose next readings fail, as GetNextReading may for other
    // reasons than age, while the readings are still in the history.
    struct Failing(Stream);
    impl gui_2::keyboards::Stream for Failing {
        type Reading = usize;
        type Device = u8;
        fn current(&self, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
            self.0.current(device)
        }
        fn next(&self, after: &usize, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
            if device.is_none() { Err(GAMEINPUT_E_DEVICE_DISCONNECTED) } else { self.0.next(after, device) }
        }
        fn previous(&self, before: &usize) -> Result<usize, windows_core::HRESULT> {
            self.0.previous(before)
        }
        fn device(&self, reading: &usize) -> Option<u8> {
            self.0.device(reading)
        }
    }
    let mut stream = Failing(Stream { readings: vec![(KEYS, 1), (PAD, 2)], kept: 100 });
    let mut walker = gui_2::keyboards::Walker::default();
    let walked = walker.walk(&stream, &[PAD, KEYS]);
    assert_eq!(walked.readings, [0, 1]);
    stream.0.readings.extend([(PAD, 3), (KEYS, 4), (PAD, 5)]);
    let walked = walker.walk(&stream, &[PAD, KEYS]);
    assert_eq!((walked.readings, walked.restarted), (vec![2, 3, 4], true));
    // Without a newest reading at all, there's nothing to start from.
    let empty = Stream { readings: Vec::new(), kept: 100 };
    let mut walker = gui_2::keyboards::Walker::default();
    assert_eq!(walk(&mut walker, &empty, &[PAD]), (vec![], false));
}
