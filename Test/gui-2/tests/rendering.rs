// Frames drawn offscreen with the GPU, as the window draws them, against the
// same frames drawn on the CPU from their quads: each glyph's pixel is
// exactly `scale` × `scale` of the frame's, on the display's pixel grid, with
// nothing filtered or blended across pixels' edges. The font's pixels are
// opaque or transparent, so the frames match exactly. And what the library
// adds to a program's frame: the PerfBar over it, F9's and F10's effects on
// the frame that presses them, and what's wrong with the setup instead of
// the program.

mod common;

use common::real_font;
use graphics::{AdapterChoice, Frame, Gpu, Image, Offscreen};
use gui_2::interface::unsupported_setup;
use gui_2::layout::{PADDING, WINDOW_HEIGHT, WINDOW_WIDTH, line_height};
use gui_2::perf_bar::{self, content_top};
use gui_2::performance::Performance;
use gui_2::pixels::Pixels;
use gui_2::renderer::Renderer;
use gui_2::{Card, Color, Environment, FrameInput, Interface, Key, Modifiers, Press, Program, Rect, Theme, Ui};

// What a 3D view would leave under the interface.
const GRAY: Color = [76, 76, 76];

fn draw(gpu: &mut Gpu, renderer: &mut Renderer, pixels: &Pixels) -> Image {
    let [r, g, b] = GRAY.map(|channel| f32::from(channel) / 255.0);
    let mut offscreen = Offscreen::new(gpu, WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, [r, g, b, 1.0]).unwrap();
    let frame = offscreen.begin().unwrap();
    // The renderer draws over what's there.
    unsafe { frame.clear([r, g, b, 1.0]) };
    renderer.draw(gpu, &frame, pixels).unwrap();
    offscreen.finish(gpu, frame).unwrap()
}

fn assert_matches(image: &Image, expected: &[Color], what: &str) {
    let mut wrong = 0;
    let mut first = None;
    for y in 0..image.height {
        for x in 0..image.width {
            let [r, g, b, _] = image.pixel(x, y);
            let want = expected[(y * image.width + x) as usize];
            if [r, g, b] != want {
                wrong += 1;
                first.get_or_insert((x, y, [r, g, b], want));
            }
        }
    }
    assert_eq!(wrong, 0, "{what}: {wrong} pixels differ, the first at {first:?} (x, y, drawn, expected)");
}

#[test]
fn the_perf_bar_a_card_and_text_at_every_scale_match_the_cpu_pixel_for_pixel() {
    let font = real_font();
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut renderer = Renderer::new(&mut gpu, &font).unwrap();
    let printable: String = (0x20u8..0x7F).map(char::from).collect();
    for theme in [Theme::Light, Theme::Dark] {
        let mut pixels = Pixels::new();
        perf_bar::draw(&mut pixels, &font, WINDOW_WIDTH, theme, &format!("{printable}\t{printable}"));
        let text = vec!["Spinning Car Test 2".to_string(), printable.clone(), "Car = Moving".to_string()];
        let card = Card { lines: &text };
        card.draw(&mut pixels, &font, theme, card.bottom_left(&font, WINDOW_HEIGHT));
        // Bigger text, some of it cut at a clip's edges.
        let clip = Rect::new(300, 300, 1500, 700);
        for (index, scale) in [2, 3, 7].into_iter().enumerate() {
            let style = gui_2::pixels::TextStyle { scale, spacing: index as u32 };
            pixels.text(&font, (290, 290 + index as i32 * 150), &printable, style, theme.colors().text, clip);
        }
        let image = draw(&mut gpu, &mut renderer, &pixels);
        let expected = pixels.draw_on_cpu(&font, WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, GRAY);
        assert_matches(&image, &expected, &format!("{theme:?}"));
    }
}

// A program that fills the frame with a color, and shows a card of the keys
// that it got, as the frame that it got them draws it.
struct Painter {
    color: [f32; 4],
    keys: Vec<Press>,
}

impl Program for Painter {
    fn title(&self) -> String {
        "Painter".to_string()
    }

    fn prepare(&mut self, _gpu: &mut Gpu) -> windows_core::Result<()> {
        Ok(())
    }

    fn update(&mut self, input: &FrameInput) {
        self.keys.extend(&input.presses);
    }

    fn render(&mut self, _gpu: &mut Gpu, frame: &Frame, ui: &mut Ui) -> windows_core::Result<()> {
        unsafe { frame.clear(self.color) };
        let lines: Vec<String> = self.keys.iter().map(|press| format!("Key = {}", press.key.0)).collect();
        ui.bottom_left_card(&lines);
        Ok(())
    }
}

fn interface() -> Interface {
    let environment = Environment {
        gpu: "GPU".to_string(),
        display: "DISPLAY".to_string(),
        display_name: "Display".to_string(),
        vertical_sync: true,
    };
    Interface::new(real_font(), Theme::Light, environment, Performance::without_latency("none in a test"))
}

fn frame(gpu: &mut Gpu, interface: &mut Interface, program: &mut Painter, problems: &[String]) -> Image {
    let mut offscreen = Offscreen::new(gpu, WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, [1.0, 0.0, 1.0, 1.0]).unwrap();
    let frame = offscreen.begin().unwrap();
    interface.draw(gpu, &frame, program, problems).unwrap();
    offscreen.finish(gpu, frame).unwrap()
}

fn rgb(image: &Image, x: i32, y: i32) -> Color {
    let [r, g, b, _] = image.pixel(x as u32, y as u32);
    [r, g, b]
}

// F9 switches the theme, and F10 vertical sync, on the frame that presses
// them, which the PerfBar shows on that frame, and neither reaches the
// program, which gets its own keys on that frame too.
#[test]
fn a_frame_s_keys_show_on_that_frame() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut interface = interface();
    interface.prepare(&mut gpu).unwrap();
    let mut program = Painter {
        color: [GRAY[0] as f32 / 255.0, GRAY[1] as f32 / 255.0, GRAY[2] as f32 / 255.0, 1.0],
        keys: Vec::new(),
    };
    let presses = [Key::F9, Key::S, Key::F10].map(|key| Press::new(key, Modifiers::NONE)).to_vec();
    let input = interface.begin_frame(0.0, presses);
    assert_eq!(input.presses, [Press::new(Key::S, Modifiers::NONE)]);
    assert_eq!((interface.theme, interface.environment.vertical_sync), (Theme::Dark, false));
    assert!(interface.perf_bar_text().contains("VSync = off"), "{}", interface.perf_bar_text());
    program.update(&input);
    let image = frame(&mut gpu, &mut interface, &mut program, &[]);

    // The bar, dark, over the program's color, and the card of its key.
    let font = &interface.font;
    let colors = Theme::Dark.colors();
    assert_eq!(rgb(&image, 0, 0), colors.background);
    assert_eq!(rgb(&image, 100, perf_bar::bar_height(font)), colors.text);
    assert_eq!(rgb(&image, 100, content_top(font)), GRAY);
    let mut expected = Pixels::new();
    let lines = vec![format!("Key = {}", Key::S.0)];
    let card = Card { lines: &lines };
    let area = card.bottom_left(font, WINDOW_HEIGHT);
    card.draw(&mut expected, font, Theme::Dark, area);
    perf_bar::draw(&mut expected, font, WINDOW_WIDTH, Theme::Dark, &interface.perf_bar_text());
    assert_matches(&image, &expected.draw_on_cpu(font, WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, GRAY), "the frame");
}

// In a setup that isn't supported, the frame shows what's wrong under the
// PerfBar, on the theme's background, instead of the program.
#[test]
fn what_s_wrong_with_the_setup_shows_instead_of_the_program() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut interface = interface();
    interface.prepare(&mut gpu).unwrap();
    let mut program = Painter { color: [1.0, 0.0, 0.0, 1.0], keys: Vec::new() };
    let problems = vec!["The display is 1920 x 1080 pixels. It must be 2560 x 1440.".to_string()];
    let image = frame(&mut gpu, &mut interface, &mut program, &problems);

    let font = &interface.font;
    let colors = Theme::Light.colors();
    let mut expected = Pixels::new();
    let summary = interface.performance.summary().clone();
    let mut ui = Ui {
        font,
        theme: Theme::Light,
        environment: &interface.environment,
        summary: &summary,
        width: WINDOW_WIDTH,
        height: WINDOW_HEIGHT,
        content_top: content_top(font),
        pixels: Pixels::new(),
    };
    unsupported_setup(&mut ui, &problems);
    expected.quads.extend(ui.pixels.quads);
    perf_bar::draw(&mut expected, font, WINDOW_WIDTH, Theme::Light, &interface.perf_bar_text());
    assert_matches(&image, &expected.draw_on_cpu(font, WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, colors.background), "the error");
    // Its first line, "This setup isn't supported...", starts 2 pixels under
    // the PerfBar's line, and the problem's, "The display...", a line under
    // that.
    let glyphs: Vec<[i32; 2]> = expected.quads.iter().filter(|quad| quad.glyph == u32::from(b'T')).map(|quad| quad.origin).collect();
    assert_eq!(glyphs, [[PADDING, content_top(font) + PADDING], [PADDING, content_top(font) + PADDING + line_height(font)]]);
}
