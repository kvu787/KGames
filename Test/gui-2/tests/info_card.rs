// The card that test programs float over their scenes: what it says, a line
// each, how big it is, where it goes, 10 pixels from the window's bottom
// left corner, and F2, which shows and hides it. What holds here holds
// however the font's glyphs are drawn.

use gui_2::tokens::{CARD_PADDING, CORNER_MARGIN, LINE};
use gui_2::{Card, Context, Headless, InfoCard, Key, Program, Size, Startup, Tree, Ui};

struct Test {
    shown: bool,
}

impl Program for Test {
    type Message = ();

    fn title(&self) -> String {
        "Test".to_string()
    }

    fn input(&self, ui: &Ui) -> Vec<()> {
        if InfoCard::toggled(ui.input()) { vec![()] } else { Vec::new() }
    }

    fn update(&mut self, _toggle: (), _ui: &mut Context<()>) {
        self.shown = !self.shown;
    }

    fn view(&self, ui: &Ui) -> Tree {
        let mut tree = Tree::new();
        if self.shown {
            tree.info_card(ui, &InfoCard {
                title: "A test",
                description: "What it shows",
                rows: &[("Row", "Value")],
                keys: &[("S", "Something"), ("D", "Else")],
            });
        }
        tree
    }
}

// The card's lines, as its texts' labels, from the top.
fn lines(app: &Headless<Test>) -> Vec<String> {
    let card = app.area(InfoCard::NAME);
    let mut texts: Vec<_> = app.ui.widgets().iter().filter(|widget| widget.kind == "Text" && card.contains(widget.area.center())).collect();
    texts.sort_by(|a, b| a.area.y.total_cmp(&b.area.y));
    texts.iter().map(|widget| widget.label.clone().unwrap()).collect()
}

#[test]
fn the_card_says_what_the_program_is_and_its_keys_a_line_each() {
    // What's wrong with Settings.json, as the program starts.
    let mut startup = Startup::for_tests("{}", &std::env::temp_dir());
    startup.notify("Settings.json", "Sphere is wrong, so it's the default.");
    let app = Headless::start(startup, |_| Ok(Test { shown: true }));
    let fonts = app.ui.fonts();
    let card = app.area(InfoCard::NAME);
    assert_eq!(app.label("Notice/0").as_deref(), Some("Settings.json: Sphere is wrong, so it's the default."));
    assert!(card.contains(app.area("Notice/0").center()));
    // The named lines, and the card as big as the widest line and all of
    // them, inside its border and padding.
    let expected = [
        "A test",
        "What it shows",
        "GPU = ",
        "Display = ",
        "Row = Value",
        "F2 = Hide this | F10 = VSync",
        "S = Something | D = Else",
        "Settings.json: Sphere is wrong, so it's the default.",
    ];
    let shown = lines(&app);
    assert_eq!(shown.len(), expected.len(), "{shown:?}");
    for (line, expected) in shown.iter().zip(expected) {
        assert!(line.starts_with(expected), "{line:?} isn't {expected:?}");
    }
    let content = fonts.measure_lines(shown.iter().map(String::as_str));
    assert_eq!(Size::new(card.width, card.height), Size::new(content.width + 2.0 * (LINE + CARD_PADDING), content.height + 2.0 * (LINE + CARD_PADDING)));
    assert_eq!(Card::size_around(content), Size::new(card.width, card.height));
    // The first line starts inside the 2-pixel border and 4 pixels of
    // padding.
    let first = app.area(&format!("{}/0", InfoCard::NAME));
    assert_eq!((first.x - card.x, first.y - card.y), (6.0, 6.0));
}

#[test]
fn the_card_s_lines_are_2_pixels_apart() {
    let app = Headless::new(Test { shown: true });
    let line = |index: usize| app.area(&format!("{}/{index}", InfoCard::NAME));
    for index in 1..lines(&app).len() {
        assert_eq!(line(index).y - line(index - 1).bottom(), 2.0, "above line {index}");
    }
}

#[test]
fn the_card_floats_10_pixels_from_the_bottom_left_corner_and_f2_hides_it() {
    let mut app = Headless::new(Test { shown: true });
    assert_eq!(app.label(InfoCard::NAME).as_deref(), Some("A test"));
    let card = app.area(InfoCard::NAME);
    assert_eq!((card.x, card.bottom()), (CORNER_MARGIN, app.size().height - CORNER_MARGIN));
    assert_eq!(CORNER_MARGIN, 10.0);
    app.key(Key::F2);
    assert!(!app.shows(InfoCard::NAME));
    app.key(Key::F2);
    assert!(app.shows(InfoCard::NAME));
}
