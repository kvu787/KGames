// Frames drawn offscreen with the GPU, as the window draws them, against the
// same frames drawn on the CPU from their quads: each pixel of a glyph is a
// pixel of the frame, on the display's pixel grid, with nothing filtered or
// blended across pixels' edges. The font's pixels are opaque or
// transparent, so the frames match exactly: the PerfBar, a test program's
// card, and the error page of a setup that isn't supported.
// The pointer alone is antialiased, blended in linear light, by a shader of
// its own, whose pixels are checked against how much of each the sprite
// covers, to within what the GPU's blending rounds. And the pointer is what
// cursor.aseprite draws, with its top left corner at the pointer, wherever
// between pixels that is.

use gui_2::graphics::{AdapterChoice, Gpu, Image};
use gui_2::tokens::{WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_2::widgets::pointer::cursor_path;
use gui_2::{Context, Headless, InfoCard, PixelRect, Point, Program, Tree, Ui};

// A program with a test program's card, which draws no 3D.
struct Carded;

impl Program for Carded {
    type Message = ();

    fn title(&self) -> String {
        "Carded".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, ui: &Ui) -> Tree {
        let mut tree = Tree::new();
        let printable: String = (0x20u8..0x7F).map(char::from).collect();
        tree.info_card(ui, &InfoCard {
            title: "Every character",
            description: &printable,
            rows: &[("Tab", "\t"), ("Past ASCII", "é")],
            keys: &[("S", "Something")],
        });
        tree
    }
}

// What the last frame drew, on the CPU, over white.
fn on_cpu(app: &Headless<Carded>) -> Vec<[u8; 3]> {
    app.ui.draw_list().draw_on_cpu(app.ui.fonts().font(), WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, [255; 3])
}

// The pixels that the pointer that the last frame drew lies across.
fn pointer_area(app: &Headless<Carded>) -> PixelRect {
    let at = app.ui.draw_list().pointer().expect("the frame draws the pointer");
    let sprite = aseprite::load(&cursor_path()).unwrap();
    let (left, top) = (at.x.floor() as i32, at.y.floor() as i32);
    PixelRect::new(left, top, left + sprite.width as i32 + 1, top + sprite.height as i32 + 1)
}

// Each of the frame's pixels is the expected one, exactly, but where the
// pointer is, which the tests of the pointer check.
fn assert_matches(image: &Image, expected: &[[u8; 3]], pointer: PixelRect, what: &str) {
    let mut wrong = 0;
    let mut first = None;
    for y in 0..image.height {
        for x in 0..image.width {
            let [r, g, b, _] = image.pixel(x, y);
            let want = expected[(y * image.width + x) as usize];
            if [r, g, b] != want && !pointer.contains(x as i32, y as i32) {
                wrong += 1;
                first.get_or_insert((x, y, [r, g, b], want));
            }
        }
    }
    assert_eq!(wrong, 0, "{what}: {wrong} pixels differ, the first at {first:?} (x, y, drawn, expected)");
}

#[test]
fn frames_on_the_gpu_match_their_quads_pixel_for_pixel() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(Carded);
    // With the pointer over the card, which it draws over, between pixels.
    let card = app.area(InfoCard::NAME);
    app.move_point(Point::new(card.x + 20.5, card.y + 10.25)).draw_pointer(true);
    let image = app.render(&mut gpu).unwrap();
    assert_matches(&image, &on_cpu(&app), pointer_area(&app), "the card");

    let problems = ["The display is 1920 x 1080 pixels. It must be 2560 x 1440.".to_string()];
    app.unsupported_frame(&problems);
    let image = app.render(&mut gpu).unwrap();
    assert_matches(&image, &on_cpu(&app), pointer_area(&app), "unsupported");
}

// On a whole pixel, the pointer is cursor.aseprite's pixels, in their own
// colors, with the top left one at the pointer's pixel, over
// everything. Where the sprite is transparent, and around it, the frame is as
// it is without the pointer.
#[test]
fn on_a_whole_pixel_the_pointer_is_cursor_aseprite_s_pixels() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let sprite = aseprite::load(&cursor_path()).unwrap();
    let mut app = Headless::new(Carded);
    let card = app.area(InfoCard::NAME);
    let at = Point::new(card.x + 30.0, card.y + 5.0);
    let without = app.move_point(at).render(&mut gpu).unwrap();
    let with = app.draw_pointer(true).render(&mut gpu).unwrap();
    let (x, y) = (at.x as u32, at.y as u32);
    let around = 4;
    for row in 0..sprite.height + 2 * around {
        for column in 0..sprite.width + 2 * around {
            let (left, top) = (x + column - around, y + row - around);
            // The sprite's pixel there, if it has one that's opaque.
            let own = column
                .checked_sub(around)
                .zip(row.checked_sub(around))
                .filter(|&(column, row)| column < sprite.width && row < sprite.height)
                .map(|(column, row)| sprite.pixel(column, row))
                .filter(|pixel| pixel[3] == 255);
            let expected = own.unwrap_or_else(|| without.pixel(left, top));
            assert_eq!(with.pixel(left, top)[..3], expected[..3], "the frame's pixel {left}, {top}");
        }
    }
}

// Between pixels, the pointer's top left corner is at the pointer all the
// same: each pixel of the frame shows each of the sprite's pixels by as much
// of it as that one covers, and the rest of it as it is without the pointer,
// added up in linear light, to within a little there, and rounded to the
// frame's 8 bits. Checked at places between pixels, and next to whole ones,
// where the slivers of the sprite's pixels are thinnest.
//
// The shader weighs the sprite's pixels exactly, in 32-bit floats, and only
// the GPU's blending into the frame's sRGB view rounds in between. On the GPU,
// an NVIDIA GeForce RTX 5090, that's up to about 0.65/256 off in linear light,
// so it's checked to within 1/256.
#[test]
fn between_pixels_each_pixel_shows_as_much_of_the_sprite_as_lies_on_it() {
    assert_between_pixels(AdapterChoice::HighPerformance, 1.0 / 256.0);
}

// WARP's blending is precise, so it checks the shader's weights themselves, to
// within 1/1024. Weights of 8 bits, like a GPU's bilinear filter's, are up to
// about 1/256 off.
#[test]
fn between_pixels_each_pixel_shows_as_much_of_the_sprite_as_lies_on_it_on_warp() {
    assert_between_pixels(AdapterChoice::Warp, 1.0 / 1024.0);
}

// Checks the pointer's pixels to within `within` in linear light, before the
// frame rounds them.
fn assert_between_pixels(adapter: AdapterChoice, within: f64) {
    let mut gpu = Gpu::new(adapter).unwrap();
    let sprite = aseprite::load(&cursor_path()).unwrap();
    // An sRGB code from 0 to 255, whole or not, in linear light, and linear
    // light as one, not rounded, in f64, so that they add no error of their
    // own.
    let decode = |code: f64| {
        let encoded = (code / 255.0).clamp(0.0, 1.0);
        if encoded <= 0.040_45 { encoded / 12.92 } else { ((encoded + 0.055) / 1.055).powf(2.4) }
    };
    let encode = |linear: f64| 255.0 * if linear <= 0.003_130_8 { linear * 12.92 } else { 1.055 * linear.powf(1.0 / 2.4) - 0.055 };
    // How much of the pixel from `pixel` a pixel of the sprite from `own`
    // covers, across or down.
    let overlap = |own: f64, pixel: f64| ((own + 1.0).min(pixel + 1.0) - own.max(pixel)).max(0.0);
    let mut app = Headless::new(Carded);
    let card = app.area(InfoCard::NAME);
    let mut places = vec![(0.5, 0.0), (0.0, 0.5), (0.25, 0.75), (0.9, 0.1), (0.004, 0.996)];
    // Parts of a pixel that no power of two divides.
    places.extend((1..=11).map(|step| ((step as f32 * 0.377) % 1.0, (step as f32 * 0.613) % 1.0)));
    // And next to whole pixels.
    places.extend([(0.0013, 0.0007), (0.0073, 0.7386), (0.999, 0.002)]);
    for (x, y) in places {
        let at = Point::new(card.x + 30.0 + x, card.y + 5.0 + y);
        let without = app.draw_pointer(false).move_point(at).render(&mut gpu).unwrap();
        let with = app.draw_pointer(true).render(&mut gpu).unwrap();
        // Where the pointer is, which the sum below has as it is, not rounded.
        let (at_x, at_y) = (f64::from(at.x), f64::from(at.y));
        for top in at.y as u32 - 3..at.y as u32 + sprite.height + 4 {
            for left in at.x as u32 - 3..at.x as u32 + sprite.width + 4 {
                let mut sum = [0.0; 3];
                let mut covered = 0.0;
                for row in 0..sprite.height {
                    for column in 0..sprite.width {
                        let own = sprite.pixel(column, row);
                        if own[3] == 0 {
                            continue;
                        }
                        let area = overlap(at_x + f64::from(column), f64::from(left)) * overlap(at_y + f64::from(row), f64::from(top));
                        for (sum, &code) in sum.iter_mut().zip(&own[..3]) {
                            *sum += decode(f64::from(code)) * area;
                        }
                        covered += area;
                    }
                }
                let what = format!("on {adapter:?}, at {at:?}, the frame's pixel {left}, {top}");
                let (drawn, below) = (with.pixel(left, top), without.pixel(left, top));
                if covered == 0.0 {
                    assert_eq!(drawn, below, "{what}");
                    continue;
                }
                for channel in 0..3 {
                    let exact = sum[channel] + decode(f64::from(below[channel])) * (1.0 - covered);
                    // The codes that what's within `within` of it rounds to.
                    let (lowest, highest) = (encode(exact - within).round(), encode(exact + within).round());
                    let drawn = f64::from(drawn[channel]);
                    assert!((lowest..=highest).contains(&drawn), "{what}: channel {channel} is {drawn}, not {lowest} to {highest}, around {:.3}", encode(exact));
                }
            }
        }
    }
}
