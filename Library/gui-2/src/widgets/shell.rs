// What every program's window shows that's the library's: the PerfBar along
// the top, and what the window shows instead of the program in a setup that
// programs don't support.
//
// The PerfBar is exactly as gui.aseprite in Program/pixel-font-tester draws
// it: one line of text, 2 pixels from the bar's edges, and a line a pixel
// tall under it, across the window. With the font's glyphs 13 pixels tall,
// the bar is 17 pixels tall, and the program has the window from 18 pixels
// down, `Interface::content_top`. Its sections go one after another from its
// left, a `|` between each two, each a label, ` = ` and its value:
//
//     FPS = 9999.99 | Input latency = 9999.999 ms | Lookback = 99.9 s | Mode = ...
//
// Every value is padded on its left to the width of its longest, so that
// every label and value stays in the same columns whatever the stats are: a
// number that isn't known yet, like the input latency's before the first
// present, is a dash where its last digit goes, and one too wide for its
// field fills it with #. Without input latency, the bar says why at its end,
// after VSync, so that the stats before it stay in place when it comes and
// goes. What it says changes 10 times a second (application/performance.rs),
// but VSync, which F10 switches, from the frame that switches it.
//
// Its right end is the place of the window's icons, for its cursor mode,
// vertical sync and closing, which gui-2 doesn't draw yet: three squares as
// tall as the text, 2 pixels apart, the last 2 pixels from the window's right
// edge. The text stops 2 pixels before them, at the last whole character
// that fits: what doesn't fit isn't drawn, and no character is cut.

use present_timing::PresentMode;

use crate::application::performance::{LatencyState, Summary, WINDOW_SECONDS};
use crate::core::interface::Interface;
use crate::core::tree::{Draw, Tree, Widget};
use crate::design::tokens::{LINE, PADDING};
use crate::drawing::geometry::{Point, Rect};
use crate::drawing::painter::Layer;
use crate::drawing::text::Fonts;

// The bar's height, above its line: its text's, and the padding above and
// below it.
pub fn bar_height(fonts: &Fonts) -> f32 {
    PADDING + fonts.glyph_height() + PADDING
}

// Where the program's part of the window starts: under the bar's line.
pub fn content_top(fonts: &Fonts) -> f32 {
    bar_height(fonts) + LINE
}

// The window's icons at the bar's right end.
pub const ICONS: f32 = 3.0;

// Where the icons start, in a window `width` pixels wide.
pub fn icons_left(fonts: &Fonts, width: f32) -> f32 {
    width - PADDING - ICONS * fonts.glyph_height() - (ICONS - 1.0) * PADDING
}

// How many whole characters of text fit between the bar's left edge and the
// icons, 2 pixels from each.
pub fn columns(fonts: &Fonts, width: f32) -> usize {
    let room = icons_left(fonts, width) - PADDING - PADDING;
    // The last character needs no spacing after it.
    let spacing = fonts.advance() - fonts.font().glyph_width as f32;
    ((room + spacing) / fonts.advance()).floor().max(0.0) as usize
}

// What separates the bar's sections.
pub const SEPARATOR: &str = " | ";

// The values' widths, in characters, each its longest value's: frames a
// second with 2 decimals, up to 9999.99, the input latency in milliseconds
// with 3, up to 9999.999, the seconds that the stats look back with 1, up to
// 99.9, the present mode's longest name, the flip's longer word, and
// vertical sync's.
pub const FPS_WIDTH: usize = 7;
pub const LATENCY_WIDTH: usize = 8;
pub const LOOKBACK_WIDTH: usize = 4;
pub const MODE_WIDTH: usize = {
    let mut width = 0;
    let mut index = 0;
    while index < PresentMode::ALL.len() {
        let name = PresentMode::ALL[index].name();
        if name.len() > width {
            width = name.len();
        }
        index += 1;
    }
    width
};
// How the display took the newest frame: at once, when Windows' events say
// that its flip was immediate, or at its next refresh. An immediate flip
// tears without a variable refresh rate, but not with G-SYNC, which starts a
// new refresh for the frame, so it's immediate with vertical sync on too.
pub const IMMEDIATE: &str = "immediate";
pub const AT_REFRESH: &str = "at refresh";
pub const FLIP_WIDTH: usize = AT_REFRESH.len();
pub const VSYNC_WIDTH: usize = "off".len();

// A number with so many decimals, padded on its left to a field so many
// characters wide, or a dash where its last digit would go if it isn't
// known. One too wide for its field fills it with #, as a spreadsheet's cell
// does, instead of pushing what comes after it out of place.
pub fn number(value: Option<f64>, decimals: usize, width: usize) -> String {
    let text = match value {
        Some(value) => format!("{value:>width$.decimals$}"),
        None => format!("{:>width$}", "-"),
    };
    if text.len() > width { "#".repeat(width) } else { text }
}

// Words, padded on their left to a field so many characters wide, or a dash
// if they aren't known.
pub fn words(value: Option<&str>, width: usize) -> String {
    format!("{:>width$.width$}", value.unwrap_or("-"))
}

// What the bar says, for the stats, with vertical sync on or off as the
// frame has it.
pub fn perf_bar_text(summary: &Summary, vertical_sync: bool) -> String {
    let measuring = summary.latency == LatencyState::Measuring;
    let fps = number((summary.frames_per_second > 0.0).then_some(summary.frames_per_second), 2, FPS_WIDTH);
    let latency = number((measuring && summary.samples > 0).then_some(summary.mean), 3, LATENCY_WIDTH);
    let lookback = number(Some(WINDOW_SECONDS), 1, LOOKBACK_WIDTH);
    let mode = words(measuring.then_some(summary.mode.name()), MODE_WIDTH);
    let flip = words(measuring.then_some(if summary.immediate { IMMEDIATE } else { AT_REFRESH }), FLIP_WIDTH);
    let vsync = words(Some(if vertical_sync { "on" } else { "off" }), VSYNC_WIDTH);
    let mut text = [
        format!("FPS = {fps}"),
        format!("Input latency = {latency} ms"),
        format!("Lookback = {lookback} s"),
        format!("Mode = {mode}"),
        format!("Flip = {flip}"),
        format!("VSync = {vsync}"),
    ]
    .join(SEPARATOR);
    let reason = match &summary.latency {
        LatencyState::Unavailable(reason) => Some(reason.as_str()),
        LatencyState::Starting => Some("starting"),
        LatencyState::Measuring => None,
    };
    if let Some(reason) = reason {
        text.push_str(SEPARATOR);
        text.push_str("Input latency = ");
        text.push_str(reason);
    }
    text
}

impl Interface {
    // What the PerfBar says this frame.
    pub fn perf_bar_text(&self) -> Option<String> {
        let performance = self.performance.as_ref()?;
        Some(perf_bar_text(performance.summary(), self.environment.vertical_sync))
    }

    // Draws the PerfBar along the top of the window, over everything under
    // it: opaque, even over a 3D view. The frame draws it every frame;
    // programs don't.
    pub(crate) fn perf_bar(&mut self) {
        let Some(text) = self.perf_bar_text() else {
            return;
        };
        let width = self.size().width;
        let height = bar_height(&self.fonts);
        let shown: String = text.chars().take(columns(&self.fonts, width)).collect();
        self.draw.set_layer(Layer::Base);
        self.draw.push_clip(Rect::new(0.0, 0.0, width, height + LINE), true);
        let mut painter = self.painter();
        let theme = painter.theme();
        painter.fill(Rect::new(0.0, 0.0, width, height), theme.background);
        painter.fill(Rect::new(0.0, height, width, LINE), theme.text);
        painter.push_clip(Rect::new(PADDING, PADDING, icons_left(painter.fonts(), width) - PADDING * 2.0, height - PADDING * 2.0));
        painter.text(Point::new(PADDING, PADDING), &shown, theme.text);
        painter.pop_clip();
        self.draw.pop_clip();
    }
}

// What the window shows instead of the program in a setup that programs
// don't support: what's supported, and what's wrong, a line each, from the
// top left of the program's part of the window.
pub fn unsupported_setup<M: 'static>(problems: &[String]) -> Tree<M> {
    let mut tree = Tree::new();
    tree.draw(Rect::new(0.0, 0.0, 0.0, 0.0), UnsupportedSetup { problems: problems.to_vec() });
    tree
}

// The line above what's wrong.
pub const SUPPORTED: &str = "This setup isn't supported. Programs support only borderless fullscreen on a 2560 x 1440 display at 100 percent scale.";

struct UnsupportedSetup {
    problems: Vec<String>,
}

impl<M: 'static> Widget<M> for UnsupportedSetup {
    fn kind(&self) -> &'static str {
        "UnsupportedSetup"
    }

    fn draw(&self, ctx: &mut Draw) {
        let bounds = ctx.bounds();
        let mut painter = ctx.painter();
        let theme = painter.theme();
        let line_height = painter.fonts().line_height();
        painter.fill(bounds, theme.background);
        let lines = std::iter::once(SUPPORTED).chain(self.problems.iter().map(String::as_str));
        for (index, line) in lines.enumerate() {
            let at = Point::new(bounds.x + PADDING, bounds.y + PADDING + index as f32 * line_height);
            painter.text(at, line, theme.text);
        }
    }
}
