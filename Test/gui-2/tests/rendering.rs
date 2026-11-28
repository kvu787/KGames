// Frames drawn offscreen with the GPU, as the window draws them, against the
// same frames drawn on the CPU from their quads: each pixel of a glyph is a
// pixel of the frame, on the display's pixel grid, with nothing filtered or
// blended across pixels' edges. The font's pixels are opaque or
// transparent, so the frames match exactly: the PerfBar, a test program's
// card, the pointer, and the error page of a setup that isn't supported, in
// both themes. And the pointer is what cursor.aseprite draws, with its top
// left pixel at the pointer's pixel.

use gui_2::graphics::{AdapterChoice, Gpu, Image};
use gui_2::tokens::{WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_2::widgets::pointer::cursor_path;
use gui_2::{Color, Context, Headless, InfoCard, Point, Program, ThemeKind, Tree, Ui};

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

fn assert_matches(image: &Image, expected: &[[u8; 3]], what: &str) {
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
fn frames_on_the_gpu_match_their_quads_pixel_for_pixel() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut app = Headless::with_theme(Carded, theme);
        // With the pointer over the card, which it draws over.
        let card = app.target(InfoCard::NAME);
        app.move_point(Point::new(card.x + 20.5, card.y + 10.25)).draw_pointer(true);
        let image = app.render(&mut gpu).unwrap();
        assert_matches(&image, &on_cpu(&app), &format!("{theme:?}"));

        let problems = ["The display is 1920 x 1080 pixels. It must be 2560 x 1440.".to_string()];
        app.unsupported_frame(&problems);
        let image = app.render(&mut gpu).unwrap();
        assert_matches(&image, &on_cpu(&app), &format!("{theme:?}, unsupported"));
    }
}

// The pointer is cursor.aseprite's pixels, in their own colors in both
// themes, with the top left one at the pixel that the pointer is in, over
// everything. Where the sprite is transparent, and around it, the frame is as
// it is without the pointer.
#[test]
fn the_pointer_is_cursor_aseprite_with_its_top_left_pixel_at_the_pointer() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let sprite = aseprite::load(&cursor_path()).unwrap();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut app = Headless::with_theme(Carded, theme);
        let card = app.target(InfoCard::NAME);
        let at = Point::new(card.x + 30.75, card.y + 5.5);
        let without = app.move_point(at).render(&mut gpu).unwrap();
        let with = app.draw_pointer(true).render(&mut gpu).unwrap();
        let (x, y) = (at.x.floor() as u32, at.y.floor() as u32);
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
