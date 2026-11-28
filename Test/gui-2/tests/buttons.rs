// The window's buttons at the PerfBar's right end, for its cursor mode,
// vertical sync and closing (widgets/buttons.rs): each drawn as its sprite,
// where gui.aseprite draws it.

use aseprite::Canvas;
use gui_2::widgets::buttons::{BarButton, button_sprite};
use gui_2::{Context, Fonts, Headless, Program, Rect, Tree, Ui};

struct Empty;

impl Program for Empty {
    type Message = ();

    fn title(&self) -> String {
        "Empty".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, _ui: &Ui) -> Tree {
        Tree::new()
    }
}

// Where gui.aseprite draws each button: 13 × 13 pixels, 2 pixels apart, 2
// pixels from the window's top, and the last 2 pixels from its right edge.
const AREAS: [(BarButton, Rect); 3] = [
    (BarButton::Cursor, Rect::new(2515.0, 2.0, 13.0, 13.0)),
    (BarButton::VerticalSync, Rect::new(2530.0, 2.0, 13.0, 13.0)),
    (BarButton::Close, Rect::new(2545.0, 2.0, 13.0, 13.0)),
];

#[test]
fn each_button_is_where_gui_aseprite_draws_it() {
    let app = Headless::new(Empty);
    assert_eq!(BarButton::ALL, AREAS.map(|(button, _)| button));
    for (button, area) in AREAS {
        assert_eq!(app.area(button.name()), area, "{button:?}");
    }
}

// Every pixel of a button's square shows its sprite's, or the bar's white
// through a transparent one, and every pixel around the squares is white.
#[test]
fn each_button_is_drawn_as_its_sprite() {
    let app = Headless::new(Empty);
    let size = app.size();
    let frame = app.ui.draw_list().draw_on_cpu(app.ui.fonts().font(), size.width as u32, size.height as u32, [128; 3]);
    let shown = |x: u32, y: u32| frame[(y * size.width as u32 + x) as usize];
    let mut expected = std::collections::HashMap::new();
    for (button, area) in AREAS {
        let sprite = aseprite::load(&button.sprite_path()).unwrap();
        for y in 0..sprite.height {
            for x in 0..sprite.width {
                let [red, green, blue, alpha] = sprite.pixel(x, y);
                let color = if alpha == 0 { [255; 3] } else { [red, green, blue] };
                expected.insert((area.x as u32 + x, area.y as u32 + y), color);
            }
        }
    }
    // From 2 pixels left of the first button to the window's right edge, and
    // down to the bar's line.
    for y in 0..17 {
        for x in 2513..2560 {
            let color = expected.get(&(x, y)).copied().unwrap_or([255; 3]);
            assert_eq!(shown(x, y), color, "the pixel at x = {x}, y = {y}");
        }
    }
}

// A button's sprite has to be a square as tall as the text, and pixel art.
#[test]
fn a_sprite_that_can_t_be_a_button_says_why() {
    let fonts = Fonts::new().unwrap();
    let opaque = |width, height| {
        let mut canvas = Canvas::new(width, height);
        canvas.pixels.fill([0, 0, 0, 255]);
        canvas
    };
    button_sprite(&opaque(13, 13), &fonts).unwrap();
    assert_eq!(button_sprite(&opaque(13, 12), &fonts).unwrap_err(), "It's 13 × 12 pixels. It must be 13 × 13, as tall as the text.");
    assert_eq!(button_sprite(&Canvas::new(13, 13), &fonts).unwrap_err(), "Every pixel is transparent.");
}
