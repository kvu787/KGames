// The tree that a program's view describes a frame with: elements, each a
// widget in a rectangle, with its name if scripts and tests see it, and
// children for the containers, like cards. The program builds a tree from its
// state at the end of each frame, and never changes state while it does; the
// interface draws it.
//
//     let mut tree = Tree::new();
//     tree.info_card(ui, &InfoCard { title, description, rows, keys });
//     tree.add("Notice", rect, Text::new("Settings.json is fine"));
//
// A widget is a value that implements Widget: what kind it is, what it says,
// and how it draws. The interface's own widgets are in widgets/; a program may
// add its own.

use std::ops::Deref;

use crate::core::interface::Interface;
use crate::drawing::geometry::Rect;
use crate::drawing::painter::Painter;
use crate::widgets::pointer::PointerSize;

// The widgets of a frame, in the order they're drawn, and the pointer over
// them.
#[derive(Default)]
pub struct Tree {
    pub(crate) elements: Vec<Element>,
    // Which of the pointer's sprites the frame draws, in GameInput's cursor
    // mode. A container's children don't say: only the frame's tree does.
    pub pointer: PointerSize,
}

impl Tree {
    pub fn new() -> Self {
        Self::default()
    }

    // Adds a widget under the name, in the rectangle, and returns it to say
    // more about, like its label.
    pub fn add(&mut self, name: &str, rect: Rect, widget: impl Widget) -> &mut Element {
        self.push(Some(name), rect, widget, Vec::new())
    }

    // Adds a widget that scripts and tests don't see, like a drawing, in the
    // rectangle.
    pub fn draw(&mut self, rect: Rect, widget: impl Widget) -> &mut Element {
        self.push(None, rect, widget, Vec::new())
    }

    // Adds a container, like a card, with the children that `build` adds to
    // the tree it's given, which draw over it.
    pub fn container(&mut self, name: Option<&str>, rect: Rect, widget: impl Widget, build: impl FnOnce(&mut Tree)) -> &mut Element {
        let mut children = Tree::new();
        build(&mut children);
        self.push(name, rect, widget, children.elements)
    }

    fn push(&mut self, name: Option<&str>, rect: Rect, widget: impl Widget, children: Vec<Element>) -> &mut Element {
        self.elements.push(Element {
            name: name.map(str::to_string),
            rect,
            label: None,
            widget: Box::new(widget),
            children,
        });
        self.elements.last_mut().unwrap()
    }
}

// A widget in a rectangle, with its name, and what it says about itself.
pub struct Element {
    pub(crate) name: Option<String>,
    pub(crate) rect: Rect,
    // What it shows, for scripts, if the widget doesn't say.
    pub(crate) label: Option<String>,
    pub(crate) widget: Box<dyn Widget>,
    pub(crate) children: Vec<Element>,
}

impl Element {
    pub fn set_label(&mut self, label: impl Into<String>) -> &mut Self {
        self.label = Some(label.into());
        self
    }
}

// What a widget is: what kind it is, what it says, and how it draws.
pub trait Widget: 'static {
    // Like "Card" or "Text".
    fn kind(&self) -> &'static str;

    // What it shows, like a line of text, for scripts and tests.
    fn label(&self) -> Option<String> {
        None
    }

    // Draws it.
    fn draw(&self, _ctx: &mut Draw) {}
}

// What a widget's `draw` works with: the painter and its rectangle. It reads
// the interface's state through Interface's getters.
pub struct Draw<'a> {
    pub(crate) ui: &'a mut Interface,
    pub(crate) rect: Rect,
}

impl Deref for Draw<'_> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.ui
    }
}

impl Draw<'_> {
    pub fn painter(&mut self) -> Painter<'_> {
        self.ui.painter()
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }
}
