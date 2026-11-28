// The PerfBar along the top of every program's window, exactly as
// gui.aseprite in Program/pixel-font-tester draws it: one line of text, 2
// pixels from the bar's edges, and a line a pixel tall under it, across the
// window. With the font's glyphs 13 pixels tall, the bar is 17 pixels tall,
// and the program has the window from 18 pixels down, `content_top`.
//
// Its right end is the place of the window's icons, for its cursor mode,
// vertical sync and closing, which gui-2 doesn't draw yet: three squares as
// tall as the text, 2 pixels apart, the last 2 pixels from the window's right
// edge. The text stops 2 pixels before them, at the last whole character
// that fits: what doesn't fit isn't drawn, and no character is cut.
//
// Its sections go one after another from its left, a `|` between each two,
// each a label, ` = ` and its value:
//
//     FPS = 9999.99 | Input latency = 9999.999 ms | Lookback = 99.9 s | Mode = ...
//
// Every value is padded on its left to the width of its longest, so that
// every label and value stays in the same columns whatever the stats are: a
// number that isn't known yet, like the input latency's before the first
// present, is a dash where its last digit goes, and one too wide for its
// field fills it with #. Without input latency, the bar says why at its end,
// after VSync, so that the stats before it stay in place when it comes and
// goes. What it says changes 10 times a second (performance.rs), but VSync,
// which F10 switches, from the frame that switches it.

use present_timing::PresentMode;

use crate::font::Font;
use crate::layout::{LINE, PADDING, TEXT};
use crate::performance::{LatencyState, Summary, WINDOW_SECONDS};
use crate::pixels::{Pixels, Rect};
use crate::theme::Theme;

// The bar's height, above its line: its text's, and the padding above and
// below it.
pub fn bar_height(font: &Font) -> i32 {
    PADDING + TEXT.height(font) + PADDING
}

// Where the program's part of the window starts: under the bar's line.
pub fn content_top(font: &Font) -> i32 {
    bar_height(font) + LINE
}

// The window's icons at the bar's right end.
pub const ICONS: i32 = 3;

// Where the icons start, in a window `width` pixels wide.
pub fn icons_left(font: &Font, width: i32) -> i32 {
    width - PADDING - ICONS * TEXT.height(font) - (ICONS - 1) * PADDING
}

// How many whole characters of text fit between the bar's left edge and the
// icons, 2 pixels from each.
pub fn columns(font: &Font, width: i32) -> usize {
    let room = icons_left(font, width) - PADDING - PADDING;
    // The last character needs no spacing after it.
    let spacing = (TEXT.spacing * TEXT.scale) as i32;
    ((room + spacing) / TEXT.advance(font)).max(0) as usize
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
pub fn text(summary: &Summary, vertical_sync: bool) -> String {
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

// Draws the bar along the top of a window `width` pixels wide, over what's
// there: opaque, even over a 3D view. The text is cut after the characters
// that fit before the icons.
pub fn draw(pixels: &mut Pixels, font: &Font, width: i32, theme: Theme, text: &str) {
    let colors = theme.colors();
    let height = bar_height(font);
    pixels.fill(Rect::new(0, 0, width, height), colors.background);
    pixels.fill(Rect::new(0, height, width, height + LINE), colors.text);
    let shown: String = text.chars().take(columns(font, width)).collect();
    let clip = Rect::new(PADDING, PADDING, icons_left(font, width) - PADDING, height - PADDING);
    pixels.text(font, (PADDING, PADDING), &shown, TEXT, colors.text, clip);
}
