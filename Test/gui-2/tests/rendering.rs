// Frames drawn offscreen with the GPU, as the window draws them, against the
// same frames drawn on the CPU from their quads: each pixel of a glyph is a
// pixel of the frame, on the display's pixel grid, with nothing filtered or
// blended across pixels' edges. The font's pixels are opaque or
// transparent, so the frames match exactly: the PerfBar, a test program's
// card, and the error page of a setup that isn't supported, in both themes.
// The pointer alone is antialiased, blended in linear light, which a GPU
// does to within a step of each channel. And the pointer is what
// cursor.aseprite draws, with its top left corner at the pointer, wherever
// between pixels that is.

use gui_2::graphics::{AdapterChoice, Gpu, Image};
use gui_2::tokens::{WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_2::widgets::pointer::cursor_path;
use gui_2::{Color, Context, Headless, InfoCard, Point, Program, Quad, ThemeKind, Tree, Ui};

// A program with a test program's card, which draws no 3D.
struct Carded;

impl Program for Carded {
    type Message = ();

    fn title(&self) -> String {
        "Carded".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, ui: &mut Ui) -> Tree<()> {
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

fn rgb(color: Color) -> [u8; 3] {
    let [r, g, b, _] = color.to_bytes();
    [r, g, b]
}

// What the last frame drew, on the CPU, over the theme's background.
fn on_cpu(app: &Headless<Carded>) -> Vec<[u8; 3]> {
    let background = rgb(app.ui.theme().background);
    app.ui.draw_list().draw_on_cpu(app.ui.fonts().font(), WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, background)
}

// Each of the frame's pixels is the expected one, exactly, but under the
// pointer's quads, to within a step of each channel.
fn assert_matches(image: &Image, expected: &[[u8; 3]], pointer: &[Quad], what: &str) {
    let mut wrong = 0;
    let mut first = None;
    for y in 0..image.height {
        for x in 0..image.width {
            let [r, g, b, _] = image.pixel(x, y);
            let want = expected[(y * image.width + x) as usize];
            let step = u8::from(pointer.iter().any(|quad| quad.area.contains(x as i32, y as i32)));
            if [r, g, b].into_iter().zip(want).any(|(drawn, want)| drawn.abs_diff(want) > step) {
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
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut app = Headless::with_theme(Carded, theme);
        // With the pointer over the card, which it draws over, between
        // pixels.
        let card = app.target(InfoCard::NAME);
        app.move_point(Point::new(card.x + 20.5, card.y + 10.25)).draw_pointer(true);
        let image = app.render(&mut gpu).unwrap();
        let pointer = app.ui.draw_list().pointer_quads();
        assert!(!pointer.is_empty());
        assert_matches(&image, &on_cpu(&app), pointer, &format!("{theme:?}"));

        let problems = ["The display is 1920 x 1080 pixels. It must be 2560 x 1440.".to_string()];
        app.unsupported_frame(&problems);
        let image = app.render(&mut gpu).unwrap();
        assert_matches(&image, &on_cpu(&app), app.ui.draw_list().pointer_quads(), &format!("{theme:?}, unsupported"));
    }
}

// On a whole pixel, the pointer is cursor.aseprite's pixels, in their own
// colors in both themes, with the top left one at the pointer's pixel, over
// everything. Where the sprite is transparent, and around it, the frame is as
// it is without the pointer.
#[test]
fn on_a_whole_pixel_the_pointer_is_cursor_aseprite_s_pixels() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let sprite = aseprite::load(&cursor_path()).unwrap();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut app = Headless::with_theme(Carded, theme);
        let card = app.target(InfoCard::NAME);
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
                assert_eq!(with.pixel(left, top)[..3], expected[..3], "{theme:?}, the frame's pixel {left}, {top}");
            }
        }
    }
}

// Between pixels, the pointer's top left corner is at the pointer all the
// same: each pixel of the frame shows each of the sprite's pixels by as much
// of it as that one covers, and the rest of it as it is without the pointer,
// added up in linear light, to within what the frame's 8 bits can say.
#[test]
fn between_pixels_each_pixel_shows_as_much_of_the_sprite_as_lies_on_it() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let sprite = aseprite::load(&cursor_path()).unwrap();
    let linear = |pixel: [u8; 4]| Color::from_bytes(pixel).to_linear();
    // How much of the pixel from `pixel` a pixel of the sprite from `own`
    // covers, across or down.
    let overlap = |own: f32, pixel: f32| ((own + 1.0).min(pixel + 1.0) - own.max(pixel)).max(0.0);
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut app = Headless::with_theme(Carded, theme);
        let card = app.target(InfoCard::NAME);
        for (x, y) in [(0.5, 0.0), (0.0, 0.5), (0.25, 0.75), (0.9, 0.1), (0.004, 0.996)] {
            let at = Point::new(card.x + 30.0 + x, card.y + 5.0 + y);
            let without = app.draw_pointer(false).move_point(at).render(&mut gpu).unwrap();
            let with = app.draw_pointer(true).render(&mut gpu).unwrap();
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
                            let area = overlap(at.x + column as f32, left as f32) * overlap(at.y + row as f32, top as f32);
                            for (sum, channel) in sum.iter_mut().zip(linear(own)) {
                                *sum += channel * area;
                            }
                            covered += area;
                        }
                    }
                    let what = format!("{theme:?} at {at:?}, the frame's pixel {left}, {top}");
                    let (drawn, below) = (with.pixel(left, top), without.pixel(left, top));
                    if covered == 0.0 {
                        assert_eq!(drawn, below, "{what}");
                        continue;
                    }
                    for ((drawn, below), sum) in linear(drawn).into_iter().zip(linear(below)).zip(sum) {
                        let expected = sum + below * (1.0 - covered);
                        assert!((drawn - expected).abs() <= 0.02, "{what}: {drawn} in linear light, not {expected}");
                    }
                }
            }
        }
    }
}
