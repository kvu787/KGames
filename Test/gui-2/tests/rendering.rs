// Frames drawn offscreen with the GPU, as the window draws them, against the
// same frames drawn on the CPU from their quads: each glyph's pixel is
// exactly `scale` × `scale` of the frame's, on the display's pixel grid, with
// nothing filtered or blended across pixels' edges. The font's pixels are
// opaque or transparent, so the frames match exactly.

mod common;

use common::real_font;
use graphics::{AdapterChoice, Gpu, Image, Offscreen};
use gui_2::layout::{WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_2::perf_bar;
use gui_2::pixels::Pixels;
use gui_2::renderer::Renderer;
use gui_2::{Card, Color, Rect, Theme};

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
