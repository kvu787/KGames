// A card, as gui.aseprite in Program/pixel-font-tester draws one: a box on
// the theme's background, with a border a pixel thick in the text's color,
// and what's in it 2 pixels inside the border. It covers what's under it,
// like a 3D view, so the pointer stops at it.
//
//     tree.card(Some("Settings"), rect, |tree, content| {
//         tree.draw(Rect::new(content.x, content.y, content.width, 13.0), Text::new("Settings"));
//     });

use crate::core::interaction::Sense;
use crate::core::tree::{Draw, Element, Tree, Widget};
use crate::design::tokens::{LINE, PADDING};
use crate::drawing::geometry::{Rect, Size};

#[derive(Clone, Copy, Debug, Default)]
pub struct Card;

impl Card {
    // How far inside a card's edges what's in it starts: its border, then
    // the padding.
    pub const INSET: f32 = LINE + PADDING;

    // How big a card is around content of the size.
    pub fn size_around(content: Size) -> Size {
        Size::new(content.width + Card::INSET * 2.0, content.height + Card::INSET * 2.0)
    }

    // Where what's in a card in the rectangle goes.
    pub fn content(rect: Rect) -> Rect {
        rect.inset(Card::INSET)
    }
}

impl<M: 'static> Widget<M> for Card {
    fn kind(&self) -> &'static str {
        "Card"
    }

    // A named card is a target, which scripts find, that senses nothing.
    fn sense(&self) -> Option<Sense> {
        Some(Sense::NONE)
    }

    fn covers(&self) -> bool {
        true
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let mut painter = ctx.painter();
        let theme = painter.theme();
        painter.fill(rect, theme.background);
        painter.outline(rect, LINE, theme.text);
    }
}

impl<M: 'static> Tree<M> {
    // Adds a card in the rectangle, with what `build` adds to the tree it's
    // given, in the card's content area, which it's given too.
    pub fn card(&mut self, name: Option<&str>, rect: Rect, build: impl FnOnce(&mut Tree<M>, Rect)) -> &mut Element<M> {
        self.container(name, rect, Card, |tree| build(tree, Card::content(rect)))
    }
}
