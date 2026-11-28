// What a program is to the library, and what the library adds to every
// frame of it: the keys that are the library's, F9 and F10, the PerfBar over
// the top of the window, and, in a setup that programs don't support, what's
// wrong with it instead of the program. The main loop (run.rs) runs it on a
// window, and tests run it offscreen.
//
// Each frame, the program gets the frame's input, in `update`, which does
// everything that the input causes, and then draws the frame, in `render`:
// its 3D, if it has any, straight into the frame, and its interface into
// `ui.pixels`, which the library draws over it, before the PerfBar.

use graphics::{Frame, Gpu};
use windows_core::Result;

use crate::card::Card;
use crate::font::Font;
use crate::keys::{Key, Press};
use crate::layout::{PADDING, TEXT, line_height};
use crate::perf_bar;
use crate::performance::{Performance, Summary};
use crate::pixels::{Pixels, Rect};
use crate::renderer::Renderer;
use crate::theme::Theme;

pub trait Program {
    // Its window's title.
    fn title(&self) -> String;
    // Makes what it draws with, once there's a GPU, before the first frame.
    fn prepare(&mut self, gpu: &mut Gpu) -> Result<()>;
    // Takes a frame's input. Not in a frame that shows what's wrong with the
    // setup instead of the program.
    fn update(&mut self, input: &FrameInput);
    // Draws the frame, over the theme's background, and puts its interface
    // in `ui.pixels`. The PerfBar goes over the top of it.
    fn render(&mut self, gpu: &mut Gpu, frame: &Frame, ui: &mut Ui) -> Result<()>;
}

// A frame's input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameInput {
    // Seconds since the program started, as the frame read its input.
    pub time: f64,
    // The keys pressed since the last frame, in the order they were, but the
    // library's.
    pub presses: Vec<Press>,
}

impl FrameInput {
    // How many times the key was pressed, with any modifiers.
    pub fn pressed(&self, key: Key) -> usize {
        self.presses.iter().filter(|press| press.key == key).count()
    }
}

// What the program runs on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    // The GPU's name.
    pub gpu: String,
    // The display's identifier, as IdentifyDisplays prints it, and its name.
    pub display: String,
    pub display_name: String,
    // Whether frames wait for vertical sync, which F10 switches.
    pub vertical_sync: bool,
}

// What a program draws its interface with, and into.
pub struct Ui<'a> {
    pub font: &'a Font,
    pub theme: Theme,
    pub environment: &'a Environment,
    // What the PerfBar shows.
    pub summary: &'a Summary,
    // The frame's size, in pixels.
    pub width: i32,
    pub height: i32,
    // Where the program's part of the window starts: under the PerfBar.
    pub content_top: i32,
    pub pixels: Pixels,
}

impl Ui<'_> {
    // A card in the bottom left corner of the window, 2 pixels from its
    // edges, as big as its lines. Returns where it is.
    pub fn bottom_left_card(&mut self, lines: &[String]) -> Rect {
        let card = Card { lines };
        let area = card.bottom_left(self.font, self.height);
        card.draw(&mut self.pixels, self.font, self.theme, area);
        area
    }
}

pub struct Interface {
    pub font: Font,
    pub theme: Theme,
    pub environment: Environment,
    pub performance: Performance,
    // Made once there's a GPU.
    renderer: Option<Renderer>,
}

impl Interface {
    pub fn new(font: Font, theme: Theme, environment: Environment, performance: Performance) -> Interface {
        Interface {
            font,
            theme,
            environment,
            performance,
            renderer: None,
        }
    }

    // Makes the renderer, which copies the font to the GPU.
    pub fn prepare(&mut self, gpu: &mut Gpu) -> Result<()> {
        self.renderer = Some(Renderer::new(gpu, &self.font)?);
        Ok(())
    }

    // Starts a frame at a time on the frames' clock, in seconds, with the
    // keys pressed since the last one: F9 switches the theme, and F10
    // vertical sync, from this frame on, and the rest are the program's.
    pub fn begin_frame(&mut self, time: f64, presses: Vec<Press>) -> FrameInput {
        let mut program = Vec::new();
        for press in presses {
            match press.key {
                Key::F9 => self.theme = self.theme.toggled(),
                Key::F10 => self.environment.vertical_sync = !self.environment.vertical_sync,
                _ => program.push(press),
            }
        }
        self.performance.frame_started(time);
        self.performance.update(time);
        FrameInput { time, presses: program }
    }

    // What the PerfBar says this frame.
    pub fn perf_bar_text(&self) -> String {
        perf_bar::text(self.performance.summary(), self.environment.vertical_sync)
    }

    // Draws the frame: the theme's background, the program over it, or
    // what's wrong with the setup if anything is, and the PerfBar over the
    // top.
    pub fn draw<P: Program>(&mut self, gpu: &mut Gpu, frame: &Frame, program: &mut P, problems: &[String]) -> Result<()> {
        let colors = self.theme.colors();
        let [r, g, b] = colors.background.map(|channel| f32::from(channel) / 255.0);
        unsafe { frame.clear([r, g, b, 1.0]) };
        let mut ui = Ui {
            font: &self.font,
            theme: self.theme,
            environment: &self.environment,
            summary: self.performance.summary(),
            width: frame.width as i32,
            height: frame.height as i32,
            content_top: perf_bar::content_top(&self.font),
            pixels: Pixels::new(),
        };
        if problems.is_empty() {
            program.render(gpu, frame, &mut ui)?;
        } else {
            unsupported_setup(&mut ui, problems);
        }
        let mut pixels = ui.pixels;
        perf_bar::draw(&mut pixels, &self.font, frame.width as i32, self.theme, &self.perf_bar_text());
        let renderer = self.renderer.as_mut().expect("the interface is prepared before its first frame");
        renderer.draw(gpu, frame, &pixels)
    }
}

// What the window shows instead of the program in a setup that programs
// don't support: what's wrong, a line each, under what's supported, from the
// top left of the program's part of the window.
pub fn unsupported_setup(ui: &mut Ui, problems: &[String]) {
    let supported = "This setup isn't supported. Programs support only borderless fullscreen on a 2560 x 1440 display at 100 percent scale.";
    let lines = std::iter::once(supported).chain(problems.iter().map(String::as_str));
    let color = ui.theme.colors().text;
    let clip = Rect::new(PADDING, ui.content_top + PADDING, ui.width - PADDING, ui.height - PADDING);
    for (index, line) in lines.enumerate() {
        let y = clip.top + index as i32 * line_height(ui.font);
        ui.pixels.text(ui.font, (clip.left, y), line, TEXT, color, clip);
    }
}
