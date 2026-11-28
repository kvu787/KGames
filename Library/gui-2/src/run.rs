// The main loop of every program on gui-2, built for the lowest input
// latency, as Library/gui-1's is:
//
// 1. Handle the window's messages, without waiting.
// 2. Go on handling them until the presenter is ready: the GPU has finished
//    the last frame, and DXGI's queue has room.
// 3. Only then read the input, from GameInput, hand it to the program,
//    draw the frame, and present it.
//
// So the input that a frame shows is as fresh as it can be when the frame
// reaches the screen, and everything that a frame's input causes is in that
// frame. While the window is minimized, the loop waits for messages instead,
// which stops it drawing.
//
// With vertical sync on, frames present at the screen's refreshes, and
// DXGI's queue has room again only once the last frame has gone to the
// screen, so the loop waits for that, and for messages, instead of spinning.
// F10 switches it on and off. Without it, frames present as soon as they're
// drawn, and may tear, and the loop spins, for the lowest latency.
//
// Ctrl+Shift+Alt+F12 quits at once, and so does the taskbar's Close, which
// sends WM_CLOSE, without asking the program.

use std::process::ExitCode;

use displays::Display;
use graphics::{AdapterChoice, Gpu, Presenter};

use crate::arguments::{Arguments, USAGE};
use crate::clock;
use crate::font::{Font, glyphs_path, mapping_path};
use crate::interface::{Environment, Interface, Program};
use crate::keyboards::Keyboards;
use crate::keys::KeyReader;
use crate::performance::{self, Performance};
use crate::window::Window;

// Runs the program that `create` makes until its window closes. `name` names
// it in errors, and its ETW session for the input latency, like
// "SpinningCarTest2". If it can't start, it says why on standard error and
// exits with a failure.
pub fn run<P: Program>(name: &str, create: impl FnOnce() -> Result<P, String>) -> ExitCode {
    match run_program(name, create) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{name}: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run_program<P: Program>(name: &str, create: impl FnOnce() -> Result<P, String>) -> Result<(), String> {
    let arguments = Arguments::parse(std::env::args().skip(1)).map_err(|message| format!("{message}\nUsage: {USAGE}"))?;
    let font = Font::load(&glyphs_path(), &mapping_path())?;
    let displays = displays::enumerate().map_err(|error| format!("Couldn't find the displays: {error}"))?;
    let display = choose_display(&displays, &arguments.display)?;
    // Without input, GameInput doesn't start, nor the ETW session that every
    // process's presents would go through, as there's no input latency to
    // measure.
    let mut keyboards = if arguments.no_input { None } else { Some(Keyboards::new()?) };
    let performance = match keyboards {
        Some(_) => Performance::measure(name),
        None => Performance::without_latency("none without input"),
    };

    let mut program = create()?;
    let mut window =
        Window::create(&program.title(), display.monitor, arguments.theme.colors().background).map_err(|error| format!("Couldn't open the window: {error}"))?;
    let mut gpu = Gpu::new(AdapterChoice::Monitor(window.monitor())).map_err(|error| format!("Couldn't start Direct3D 12: {error}"))?;
    let environment = Environment {
        gpu: gpu.name.clone(),
        display: display.identifier.clone(),
        display_name: display.name.clone(),
        vertical_sync: arguments.vsync,
    };
    // The interface's renderer and the program's resources before the
    // presenter: what's made last goes first, and the presenter waits for
    // the GPU to finish the last frame as it goes, before they go.
    let mut interface = Interface::new(font, arguments.theme, environment, performance);
    interface.prepare(&mut gpu).map_err(|error| format!("Couldn't make the renderer: {error}"))?;
    program.prepare(&mut gpu).map_err(|error| format!("Couldn't prepare to draw: {error}"))?;
    let (width, height) = window.client_size();
    let mut presenter = Presenter::new(&gpu, window.hwnd(), width, height).map_err(|error| format!("Couldn't make the swap chain: {error}"))?;
    presenter.set_vsync(arguments.vsync);
    window.show(!arguments.no_activate);

    let start = clock::now();
    let mut reader = KeyReader::new();
    let mut problems = Vec::new();
    loop {
        // WM_CLOSE, like the taskbar's Close, quits at once.
        if !window.pump() {
            break;
        }
        // Not while minimized, whose client area is off the screen: the
        // setup is checked again once the window is restored.
        if !window.minimized() && window.take_setup_changed() {
            problems = window.setup_problems();
        }
        window.check_focus();
        let (width, height) = window.client_size();
        if window.minimized() || width == 0 || height == 0 {
            window.wait();
            continue;
        }
        if (width, height) != presenter.size() {
            presenter.resize(&mut gpu, width, height).map_err(|error| format!("Couldn't resize the swap chain: {error}"))?;
        }
        if !presenter.poll_ready(&gpu) {
            // With vertical sync, the loop waits for the GPU and DXGI
            // instead of spinning, which ends as soon as a frame can begin,
            // or a message comes. Without it, the loop spins, so that the
            // frame begins the moment that it can.
            if presenter.vsync() {
                presenter.wait_ready(&gpu, 100).map_err(|error| format!("Couldn't wait for the GPU: {error}"))?;
            }
            continue;
        }

        // The input, read as late as it can be.
        let read = clock::now();
        let readings = keyboards.as_mut().map(|keyboards| keyboards.read()).unwrap_or_default();
        let keys = reader.read(&readings, &window.take_focus_changes());
        if keys.quit {
            break;
        }
        let input = interface.begin_frame(clock::seconds(read - start), keys.presses);
        presenter.set_vsync(interface.environment.vertical_sync);
        window.set_background(interface.theme.colors().background);
        if problems.is_empty() {
            program.update(&input);
        }

        let frame = presenter.begin().map_err(|error| format!("Couldn't begin a frame: {error}"))?;
        interface.draw(&mut gpu, &frame, &mut program, &problems).map_err(|error| format!("Couldn't draw the frame: {error}"))?;
        presenter.present(&mut gpu, frame).map_err(|error| format!("Couldn't present: {error}"))?;
        interface.performance.presented(performance::Frame {
            input: keys.input_time,
            read,
            present: presenter.present_time(),
        });
        gpu.report_messages();
    }
    gpu.flush().map_err(|error| format!("Couldn't wait for the GPU: {error}"))
}

// The display to open on, which must be connected, or the primary one.
fn choose_display<'a>(displays: &'a [Display], name: &str) -> Result<&'a Display, String> {
    if name.eq_ignore_ascii_case("Primary") {
        return displays::primary(displays).ok_or_else(|| "There's no primary display.".to_string());
    }
    displays::find(displays, name).ok_or_else(|| {
        let connected: Vec<&str> = displays.iter().map(|display| display.identifier.as_str()).collect();
        format!("The display {name} isn't connected. These are: {}.", connected.join(", "))
    })
}
