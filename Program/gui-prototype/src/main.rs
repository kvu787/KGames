// GuiPrototype: a white, borderless fullscreen window, and nothing else yet.
//
// It's a classic Win32 program:
//
// 1. Register a window class, which says how every window of the class
//    behaves: its window procedure, which handles its messages, its cursor,
//    and its background, which is white.
// 2. Create a window of the class over the whole display, and show it.
// 3. Run the message loop: wait for each message that Windows sends the
//    window, and hand it to the window procedure, until the window is
//    destroyed.

// No console window in any build.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use windows_api_raw::*;
use windows_core::{PCWSTR, w};

// RunInBackground finds programs' windows by this class.
const CLASS: PCWSTR = w!("MainWindow");

const TITLE: PCWSTR = w!("GuiPrototype");

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // There's no console, but RunInBackground saves standard error,
            // and so does a terminal that runs it with cargo run.
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let arguments = Arguments::parse()?;
    unsafe {
        // Per-monitor DPI awareness: Windows gives the program coordinates
        // in physical pixels, like the display's area, and never scales the
        // window.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let area = display_area(arguments.display.as_deref())?;
        let instance = GetModuleHandleW(None);

        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_procedure),
            hInstance: instance,
            // Without one, the cursor keeps whatever shape it had when it
            // came over the window, like a resize arrow.
            hCursor: LoadCursorW(None, IDC_ARROW),
            // Windows fills the window with this brush whenever it has to
            // be painted again, as DefWindowProcW handles WM_ERASEBKGND.
            // Stock objects belong to Windows, so they're never deleted.
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class).0 == 0 {
            return Err(format!(
                "Couldn't register the window class: {}",
                windows_core::Error::from_thread()
            ));
        }

        // WS_POPUP: no border or title bar. WS_EX_APPWINDOW: a button on
        // the taskbar. WS_EX_NOACTIVATE: clicks on it never give it focus.
        let mut extended_style = WS_EX_APPWINDOW as u32;
        if !arguments.activate {
            extended_style |= WS_EX_NOACTIVATE as u32;
        }
        let window = CreateWindowExW(
            extended_style,
            CLASS,
            TITLE,
            WS_POPUP,
            area.left,
            area.top,
            area.right - area.left,
            area.bottom - area.top,
            None,
            None,
            Some(instance),
            None,
        );
        if window.0.is_null() {
            return Err(format!(
                "Couldn't create the window: {}",
                windows_core::Error::from_thread()
            ));
        }

        if arguments.activate {
            let _ = ShowWindow(window, SW_SHOW);
        } else {
            // Shown without taking focus, beneath the other windows, where it
            // never covers them.
            let _ = ShowWindow(window, SW_SHOWNA);
            let flags = (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER) as u32;
            let _ = SetWindowPos(window, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
        }

        // GetMessageW waits for the next message. It returns 0 for WM_QUIT,
        // which the window procedure posts once the window is destroyed,
        // and -1 if it fails.
        let mut message = MSG::default();
        loop {
            match GetMessageW(&mut message, None, 0, 0).0 {
                0 => return Ok(()),
                -1 => {
                    return Err(format!(
                        "Couldn't get a message: {}",
                        windows_core::Error::from_thread()
                    ));
                }
                _ => {
                    DispatchMessageW(&message);
                }
            }
        }
    }
}

// Handles each message that Windows sends the window. DefWindowProcW does
// what windows do by default, like filling the background, and closing the
// window, which destroys it, on WM_CLOSE: from Alt+F4, the taskbar button's
// Close window, or RunInBackground.
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_DESTROY as u32 {
            // Ends the message loop.
            PostQuitMessage(0);
            return LRESULT(0);
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

// The whole area of the display with this identifier, or of the primary
// display, in physical pixels on the desktop.
fn display_area(identifier: Option<&str>) -> Result<RECT, String> {
    let displays =
        displays::enumerate().map_err(|error| format!("Couldn't find the displays: {error}"))?;
    let display = match identifier {
        None => displays::primary(&displays).ok_or("There are no displays.")?,
        Some(identifier) => displays::find(&displays, identifier).ok_or_else(|| {
            let connected: Vec<&str> = displays
                .iter()
                .map(|display| display.identifier.as_str())
                .collect();
            format!(
                "The display {identifier} isn't connected. These are: {}.",
                connected.join(", ")
            )
        })?,
    };
    Ok(display.area)
}

struct Arguments {
    // The identifier of the display to open on, as IdentifyDisplays prints
    // it, or None for the primary display.
    display: Option<String>,
    // Whether the window takes focus as it opens.
    activate: bool,
}

impl Arguments {
    fn parse() -> Result<Arguments, String> {
        let mut arguments = Arguments {
            display: None,
            activate: true,
        };
        let mut words = std::env::args().skip(1);
        while let Some(word) = words.next() {
            match word.as_str() {
                "--display" => {
                    arguments.display = Some(
                        words
                            .next()
                            .ok_or("--display needs a display's identifier after it.")?,
                    );
                }
                "--no-activate" => arguments.activate = false,
                // RunInBackground passes these to every program. This one
                // reads no input and draws no frames yet, so they change
                // nothing.
                "--no-input" | "--vsync" | "--no-vsync" => {}
                _ => return Err(format!("Unknown argument {word}")),
            }
        }
        Ok(arguments)
    }
}
