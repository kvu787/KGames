// A line of text, in the pixel font, in the theme's text color, from its
// rectangle's top left corner, and cut at its rectangle's right edge. Scripts
// and tests find a named one, with its text as its label.

use crate::core::tree::{Draw, Widget};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    text: String,
}

impl Text {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

impl Widget for Text {
    fn kind(&self) -> &'static str {
        "Text"
    }

    fn label(&self) -> Option<String> {
        Some(self.text.clone())
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let mut painter = ctx.painter();
        let theme = painter.theme();
        painter.push_clip(rect);
        painter.text(rect.origin(), &self.text, theme.text);
        painter.pop_clip();
    }
}
