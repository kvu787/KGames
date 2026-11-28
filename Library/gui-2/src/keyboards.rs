// Every keyboard, read with GameInput, which is all the input there is for
// now. The main loop reads them once a frame, right before the frame, and
// the reader (keys.rs) turns what they read into presses.
//
// GameInput's input is readings, not presses and releases: each reading is a
// snapshot of one keyboard's held keys, with the time that it came. GameInput
// puts every device's readings in one stream, "in the order that the input
// occurred", and keeps a short history of it. Each frame walks the stream, as
// Microsoft's documentation and its GameInputSequential sample do: from the
// last reading handed out, with GetNextReading, until there's nothing newer,
// filtered to keyboards, so that the frame hands out every reading since the
// last frame once, in the stream's order. The reading objects are where the
// walk is: GameInput's readings are singletons, which compare by pointer,
// while two readings can have the same timestamp, so nothing here orders or
// tells readings apart by their times. A frame that takes longer than the
// history lasts loses its place in the stream, and starts over from the
// history's start (see `Walker`).
//
// Readings' times are GameInput's microseconds, which `qpc` turns into the
// performance counter's ticks, on the clock that frames, the window's focus
// changes and the display's flips are timed on.
//
// GameInput's background input stays off, as it is by default, so GameInput
// gives the process input only while it has focus.

use std::ffi::c_void;

use game_input::Runtime;
use game_input_raw::*;
use windows_api_raw::{MAPVK_VSC_TO_VK_EX, MapVirtualKeyW};
use windows_core::{HRESULT, Interface};

use crate::clock;
use crate::keys::{Key, KeyboardReading};

// How often GameInput's clock is checked against the counter's, in seconds.
const CALIBRATION_SECONDS: f64 = 10.0;

pub struct Keyboards {
    game_input: IGameInput,
    runtime: Runtime,
    // Where the walk of the stream is.
    walker: Walker<IGameInput>,
    // Every keyboard seen, kept so that no other device can get its
    // address, which tells keyboards apart.
    known: Vec<IGameInputDevice>,
    // GameInput's microseconds at the counter's tick 0, which GameInput's
    // clock is a fixed distance from. Checked again every few seconds.
    epoch: i64,
    calibrated: i64,
}

impl Keyboards {
    // Starts GameInput, with GameInput.lib's loader, which loads the
    // installed runtime (see Library/game-input).
    pub fn new() -> Result<Keyboards, String> {
        let (game_input, runtime) = game_input::create()?;
        let mut keyboards = Keyboards {
            game_input,
            runtime,
            walker: Walker::default(),
            known: Vec::new(),
            epoch: 0,
            calibrated: 0,
        };
        keyboards.calibrate();
        Ok(keyboards)
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    // A time on GameInput's clock as the counter's ticks.
    fn qpc(&self, timestamp: u64) -> i64 {
        clock::ticks_from_microseconds(timestamp as i64 - self.epoch)
    }

    // Finds where GameInput's clock is from the counter's, from the closest
    // of a few readings of both.
    fn calibrate(&mut self) {
        let mut best = (i64::MAX, 0, 0);
        for _ in 0..8 {
            let before = clock::now();
            let game_input = unsafe { self.game_input.GetCurrentTimestamp() } as i64;
            let after = clock::now();
            if after - before < best.0 {
                best = (after - before, (before + after) / 2, game_input);
            }
        }
        let (_, middle, game_input) = best;
        self.epoch = game_input - clock::microseconds_from_ticks(middle);
        self.calibrated = middle;
    }

    // Every keyboard reading since the last frame, in the stream's order.
    pub fn read(&mut self) -> Vec<KeyboardReading> {
        if clock::seconds(clock::now() - self.calibrated) >= CALIBRATION_SECONDS {
            self.calibrate();
        }
        let walked = self.walker.walk(&self.game_input, &self.known);
        walked.readings.iter().map(|reading| unsafe { self.reading(reading) }).collect()
    }

    unsafe fn reading(&mut self, reading: &IGameInputReading) -> KeyboardReading {
        unsafe {
            let device = reading.GetDevice().ok().map(|device| {
                if !self.known.contains(&device) {
                    self.known.push(device.clone());
                }
                device.as_raw() as usize
            });
            let mut keys = vec![GameInputKeyState::default(); reading.GetKeyCount() as usize];
            let count = reading.GetKeyState(keys.len() as u32, keys.as_mut_ptr());
            keys.truncate(count as usize);
            KeyboardReading {
                time: self.qpc(reading.GetTimestamp()),
                device,
                keys: keys.iter().filter_map(key).collect(),
            }
        }
    }
}

// The key that GameInput reads: its virtual key, or the one that its scan
// code is, if GameInput gives none.
fn key(state: &GameInputKeyState) -> Option<Key> {
    let mut code = state.virtualKey as u32;
    if code == 0 {
        code = unsafe { MapVirtualKeyW(state.scanCode, MAPVK_VSC_TO_VK_EX as u32) };
    }
    match code {
        1..=0xFE => Some(Key(code as u8)),
        _ => None,
    }
}

// GameInput's stream as a walk sees it: GetCurrentReading, GetNextReading
// and GetPreviousReading, of keyboards, with a device's
// filter or without, each with the HRESULT it fails with, and a reading's
// device. A test makes one up.
pub trait Stream {
    type Reading: Clone + PartialEq;
    type Device: Clone + PartialEq;
    fn current(&self, device: Option<&Self::Device>) -> Result<Self::Reading, HRESULT>;
    fn next(&self, after: &Self::Reading, device: Option<&Self::Device>) -> Result<Self::Reading, HRESULT>;
    fn previous(&self, before: &Self::Reading) -> Result<Self::Reading, HRESULT>;
    fn device(&self, reading: &Self::Reading) -> Option<Self::Device>;
}

// What a frame's walk of the stream found.
#[derive(Clone, Debug, PartialEq)]
pub struct Walked<R> {
    // The readings to hand out, in the stream's order.
    pub readings: Vec<R>,
    // Whether the walk lost its place and started over, which loses the
    // readings that left the history meanwhile, if any did.
    pub restarted: bool,
}

// Walks GameInput's stream, a frame at a time, as Microsoft's documentation
// and its GameInputSequential sample walk it:
//
// - Each walk hands out every reading after the last one handed out, in the
//   stream's order, until GAMEINPUT_E_READING_NOT_FOUND says there's nothing
//   newer.
// - The first walk, and one that loses its place, on any other failure, like
//   the last reading having left GameInput's history, start over: they hand
//   out every reading in the history after the last reading handed out, or
//   all of it, in the stream's order, after the newest reading of each device
//   that has none in it, which is older than the history, whose order the
//   history no longer has, unless it was handed out already. Microsoft's
//   sample starts over from the newest reading of the one device it walks;
//   this keeps what the history still has, so only the readings that left it
//   are lost, which a frame that took longer than the history lasts can't
//   help, and no device keeps what it held before them, like a key that was
//   let go of in them.
// - Until the process has its first reading, GetCurrentReading gives one
//   that isn't in the history, a device's state at rest, from which
//   GetNextReading and GetPreviousReading fail, as measured with GameInput
//   4.0.306, so each walk starts over until then, and loses nothing: the
//   history holds no reading from before it.
// - If there's no newest reading, the next walk starts as the first did.
//
// Readings are known by their objects, which GameInput's readings compare
// by, never by their times, which can't tell readings apart, so a reading is
// never handed out twice, and nothing is reordered.
pub struct Walker<S: Stream> {
    // The last reading handed out, which the next walk starts after.
    last: Option<S::Reading>,
    // The last reading handed out of each device.
    latest: Vec<(Option<S::Device>, S::Reading)>,
}

impl<S: Stream> Default for Walker<S> {
    fn default() -> Self {
        Walker {
            last: None,
            latest: Vec::new(),
        }
    }
}

impl<S: Stream> Walker<S> {
    // A frame's walk of the stream, with the devices known, which a walk that
    // starts over brings up to date.
    pub fn walk(&mut self, stream: &S, devices: &[S::Device]) -> Walked<S::Reading> {
        let mut walked = Walked {
            readings: Vec::new(),
            restarted: false,
        };
        let Some(mut from) = self.last.clone() else {
            for reading in self.start(stream, devices, None) {
                self.hand_out(stream, reading, &mut walked.readings);
            }
            return walked;
        };
        loop {
            match stream.next(&from, None) {
                Ok(reading) => {
                    self.hand_out(stream, reading.clone(), &mut walked.readings);
                    from = reading;
                }
                Err(code) if code == GAMEINPUT_E_READING_NOT_FOUND => {
                    self.last = Some(from);
                    break;
                }
                Err(_) => {
                    walked.restarted = true;
                    for reading in self.start(stream, devices, Some(&from)) {
                        self.hand_out(stream, reading, &mut walked.readings);
                    }
                    break;
                }
            }
        }
        walked
    }

    // Hands a reading out, as its device's last.
    fn hand_out(&mut self, stream: &S, reading: S::Reading, readings: &mut Vec<S::Reading>) {
        let device = stream.device(&reading);
        match self.latest.iter_mut().find(|(known, _)| *known == device) {
            Some((_, latest)) => *latest = reading.clone(),
            None => self.latest.push((device, reading.clone())),
        }
        readings.push(reading);
    }

    // Starts the walk over, after `from`, the last reading handed out, if any:
    // the newest reading of each device that has none in the history, which
    // is older than it, then every reading in the history after `from`, in
    // the stream's order, the newest last, leaving out those handed out
    // already.
    fn start(&mut self, stream: &S, devices: &[S::Device], from: Option<&S::Reading>) -> Vec<S::Reading> {
        let Ok(newest) = stream.current(None) else {
            self.last = None;
            return Vec::new();
        };
        // The readings in the history, met walking back from the newest, as
        // far as `from` or the history's start.
        let mut met: Vec<(Option<S::Device>, S::Reading)> = vec![(stream.device(&newest), newest.clone())];
        let mut reading = newest.clone();
        while Some(&reading) != from {
            let Ok(previous) = stream.previous(&reading) else {
                break;
            };
            if Some(&previous) == from {
                break;
            }
            met.push((stream.device(&previous), previous.clone()));
            reading = previous;
        }
        met.reverse();
        // The newest reading of each device that the walk back didn't meet,
        // which is older than the history, or at or before `from`, unless it's
        // after the newest, which the next walk hands out: one is, if the
        // device has a reading after the newest, which is looked for after
        // the device's newest reading was taken, so that a reading that comes
        // in between can't be handed out twice.
        let mut older = Vec::new();
        for device in devices {
            if met.iter().any(|(known, _)| known.as_ref() == Some(device)) {
                continue;
            }
            let Ok(current) = stream.current(Some(device)) else {
                continue;
            };
            if matches!(stream.next(&newest, Some(device)), Err(code) if code == GAMEINPUT_E_READING_NOT_FOUND) {
                older.push((Some(device.clone()), current));
            }
        }
        self.last = Some(newest);
        older
            .into_iter()
            .chain(met)
            .filter(|(device, reading)| !self.latest.iter().any(|(known, latest)| known == device && latest == reading))
            .map(|(_, reading)| reading)
            .collect()
    }
}

// GameInput's stream, read with GetCurrentReading, GetNextReading and
// GetPreviousReading of keyboards, with the HRESULT that
// GameInput returns. GetNextReading fails every frame that has nothing new,
// and the bindings' Result makes each failure a windows_core::Error, which
// asks COM for the thread's error info.
impl Stream for IGameInput {
    type Reading = IGameInputReading;
    type Device = IGameInputDevice;

    fn current(&self, device: Option<&IGameInputDevice>) -> Result<IGameInputReading, HRESULT> {
        let mut reading = std::ptr::null_mut();
        let device = device.map_or(std::ptr::null_mut(), |device| device.as_raw());
        unsafe {
            let code = (Interface::vtable(self).GetCurrentReading)(self.as_raw(), GameInputKindKeyboard, device, &mut reading);
            returned(code, reading)
        }
    }

    fn next(&self, after: &IGameInputReading, device: Option<&IGameInputDevice>) -> Result<IGameInputReading, HRESULT> {
        let mut reading = std::ptr::null_mut();
        let device = device.map_or(std::ptr::null_mut(), |device| device.as_raw());
        unsafe {
            let code = (Interface::vtable(self).GetNextReading)(self.as_raw(), after.as_raw(), GameInputKindKeyboard, device, &mut reading);
            returned(code, reading)
        }
    }

    fn previous(&self, before: &IGameInputReading) -> Result<IGameInputReading, HRESULT> {
        let mut reading = std::ptr::null_mut();
        unsafe {
            let code = (Interface::vtable(self).GetPreviousReading)(self.as_raw(), before.as_raw(), GameInputKindKeyboard, std::ptr::null_mut(), &mut reading);
            returned(code, reading)
        }
    }

    fn device(&self, reading: &IGameInputReading) -> Option<IGameInputDevice> {
        unsafe { reading.GetDevice().ok() }
    }
}

// The reading that a GameInput call returned, which is now ours to release,
// or the HRESULT that it failed with.
unsafe fn returned(code: HRESULT, reading: *mut c_void) -> Result<IGameInputReading, HRESULT> {
    if code.is_ok() {
        Ok(unsafe { IGameInputReading::from_raw(reading) })
    } else {
        Err(code)
    }
}
