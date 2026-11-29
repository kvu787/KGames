// A card, as the library's gui.aseprite draws one: a white box with a black
// border 2 pixels thick, and what's in it 4 pixels inside the border.
//
//     tree.card(Some("Settings"), rect, |tree, content| {
//         tree.draw(Rect::new(content.x, content.y, content.width, 13.0), Text::new("Settings"));
//     });

use crate::core::tree::{Draw, Element, Tree, Widget};
use crate::design::tokens::{CARD_PADDING, LINE};
use crate::drawing::geometry::{Color, Rect, Size};

#[derive(Clone, Copy, Debug, Default)]
pub struct Card;

impl Card {
    // How far inside a card's edges what's in it starts: its border, then
    // the padding.
    pub const INSET: f32 = LINE + CARD_PADDING;

    // How big a card is around content of the size.
    pub fn size_around(content: Size) -> Size {
        Size::new(content.width + Card::INSET * 2.0, content.height + Card::INSET * 2.0)
    }

    // Where what's in a card in the rectangle goes.
    pub fn content(rect: Rect) -> Rect {
        rect.inset(Card::INSET)
    }
}

impl Widget for Card {
    fn kind(&self) -> &'static str {
        "Card"
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let mut painter = ctx.painter();
        painter.fill(rect, Color::WHITE);
        painter.outline(rect, LINE, Color::BLACK);
    }
}

impl Tree {
    // Adds a card in the rectangle, with what `build` adds to the tree it's
    // given, in the card's content area, which it's given too.
    pub fn card(&mut self, name: Option<&str>, rect: Rect, build: impl FnOnce(&mut Tree, Rect)) -> &mut Element {
        self.container(name, rect, Card, |tree| build(tree, Card::content(rect)))
    }
}
