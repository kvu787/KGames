// The card that a test program floats over its scene's bottom left corner,
// which the scene never crosses, 10 pixels from the window's left and
// bottom edges: the program's name and what it shows, the GPU, the display,
// the program's own fields, the keys, and what's wrong with Settings.json,
// if anything. A line each, each field and key as `<label> = <value>`, like
// the PerfBar's, and the card as big as its lines. SpinningCarTest2 shows
// one, and F2 shows and hides it.

use crate::application::program::Notice;
use crate::core::interface::Ui;
use crate::core::tree::Tree;
use crate::design::tokens::CORNER_MARGIN;
use crate::drawing::geometry::Rect;
use crate::input::devices::Key;
use crate::input::events::Input;
use crate::widgets::card::Card;
use crate::widgets::text::Text;

// What the card says about the program.
pub struct InfoCard<'a> {
    pub title: &'a str,
    // What the scene shows, like "A sphere moving at 8 units per second".
    pub description: &'a str,
    // Fields after the display's, each a label and its value.
    pub rows: &'a [(&'a str, &'a str)],
    // The program's own keys, each with what it does, on a line under the
    // library's: F2's and F10's.
    pub keys: &'a [(&'a str, &'a str)],
    // Pixels between the card's lines, a whole number: LINE_SPACING, unless
    // the program wants its card's lines farther apart.
    pub line_spacing: f32,
}

impl InfoCard<'_> {
    // The card's name, which tests and scripts find it by.
    pub const NAME: &'static str = "InfoCard";
    // The library's keys, which every card lists.
    pub const LIBRARY_KEYS: [(&'static str, &'static str); 2] = [("F2", "Hide this"), ("F10", "VSync")];

    // Whether F2 went down in this step, which shows or hides the card.
    pub fn toggled(input: &Input) -> bool {
        input.key_pressed(Key::F2)
    }

    // What the card says, a line each, with each line's name, which scripts
    // find it by: InfoCard/0, InfoCard/1 and so on, but what's wrong with
    // Settings.json, which is Notice/0, Notice/1 and so on.
    pub fn lines(&self, ui: &Ui) -> Vec<(String, String)> {
        let environment = ui.environment();
        let display = format!("{} {}", environment.display, environment.display_name);
        let mut lines = vec![self.title.to_string(), self.description.to_string()];
        lines.push(format!("GPU = {}", environment.gpu));
        lines.push(format!("Display = {}", display.trim()));
        lines.extend(self.rows.iter().map(|(label, value)| format!("{label} = {value}")));
        let keys = |keys: &[(&str, &str)]| keys.iter().map(|(key, action)| format!("{key} = {action}")).collect::<Vec<_>>().join(" | ");
        lines.push(keys(&InfoCard::LIBRARY_KEYS));
        if !self.keys.is_empty() {
            lines.push(keys(self.keys));
        }
        let mut lines: Vec<(String, String)> = lines.into_iter().enumerate().map(|(index, line)| (format!("{}/{index}", InfoCard::NAME), line)).collect();
        lines.extend(ui.notices().iter().enumerate().map(|(index, notice)| (format!("Notice/{index}"), notice_line(notice))));
        lines
    }
}

// A notice, as the card says it.
fn notice_line(notice: &Notice) -> String {
    format!("{}: {}", notice.title, notice.message)
}

impl Tree {
    // Adds the card at the bottom left of the window, as big as what it
    // says.
    pub fn info_card(&mut self, ui: &Ui, contents: &InfoCard) {
        let lines = contents.lines(ui);
        let fonts = ui.fonts();
        let size = Card::size_around(fonts.measure_lines_spaced(lines.iter().map(|(_, line)| line.as_str()), contents.line_spacing));
        let glyph_height = fonts.glyph_height();
        let line_height = glyph_height + contents.line_spacing;
        let window = ui.size();
        let rect = Rect::new(CORNER_MARGIN, window.height - CORNER_MARGIN - size.height, size.width, size.height);
        let element = self.card(Some(InfoCard::NAME), rect, |tree, content| {
            for (index, (name, line)) in lines.into_iter().enumerate() {
                let at = Rect::new(content.x, content.y + index as f32 * line_height, content.width, glyph_height);
                tree.add(&name, at, Text::new(line));
            }
        });
        element.set_label(contents.title);
    }
}
