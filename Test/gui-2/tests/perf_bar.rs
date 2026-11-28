// What the PerfBar says, and where it draws it: every label and value stays
// in the same columns whatever the stats are, each value padded on its left
// to its longest's width, numbers that aren't known yet are dashes, and the
// bar's text is 2 pixels inside it, a pixel between characters, over a line
// a pixel tall. What holds here holds however the font's glyphs are drawn.

mod common;

use common::real_font;
use gui_2::layout::{LINE, PADDING, TEXT, WINDOW_WIDTH};
use gui_2::perf_bar::{self, FLIP_WIDTH, MODE_WIDTH, SEPARATOR, bar_height, content_top, icons_left};
use gui_2::performance::{LatencyState, Summary};
use gui_2::pixels::{Pixels, Rect, SOLID, pack};
use gui_2::theme::{BLACK, WHITE};
use gui_2::Theme;
use present_timing::PresentMode;

fn starting() -> Summary {
    Summary::default()
}

fn measuring(frames_per_second: f64, latency: f64, mode: PresentMode, immediate: bool) -> Summary {
    Summary {
        frames_per_second,
        latency: LatencyState::Measuring,
        samples: 10,
        mean: latency,
        mode,
        immediate,
        ..Summary::default()
    }
}

fn without_latency(reason: &str) -> Summary {
    Summary {
        frames_per_second: 60.0,
        latency: LatencyState::Unavailable(reason.to_string()),
        ..Summary::default()
    }
}

#[test]
fn it_says_each_stat_as_a_label_and_its_padded_value() {
    let text = perf_bar::text(&measuring(144.0, 12.3456, PresentMode::IndependentFlip, true), false);
    assert_eq!(
        text,
        format!(
            "FPS =  144.00 | Input latency =   12.346 ms | Lookback =  1.0 s | Mode = {:>MODE_WIDTH$} | Flip = {:>FLIP_WIDTH$} | VSync = off",
            "Independent flip", "immediate"
        )
    );
}

// gui.aseprite shows the fields at their widest: 9999.99 frames a second,
// 9999.999 ms, and 99.9 seconds.
#[test]
fn the_fields_are_as_wide_as_gui_aseprite_draws_them() {
    let text = perf_bar::text(&measuring(9999.99, 9999.999, PresentMode::ComposedGpuCopy, false), true);
    assert!(text.starts_with("FPS = 9999.99 | Input latency = 9999.999 ms | Lookback =  1.0 s | "), "{text}");
    assert!(text.ends_with("| Mode = Composed GPU copy | Flip = at refresh | VSync =  on"), "{text}");
}

#[test]
fn numbers_that_aren_t_known_are_dashes_and_why_comes_last() {
    let text = perf_bar::text(&starting(), true);
    assert_eq!(
        text,
        format!(
            "FPS =       - | Input latency =        - ms | Lookback =  1.0 s | Mode = {:>MODE_WIDTH$} | Flip = {:>FLIP_WIDTH$} | VSync =  on | Input latency = starting",
            "-", "-"
        )
    );
    let text = perf_bar::text(&without_latency("none without input"), false);
    assert!(text.starts_with("FPS =   60.00 | Input latency =        - ms"), "{text}");
    assert!(text.ends_with("| VSync = off | Input latency = none without input"), "{text}");
}

#[test]
fn a_number_too_wide_for_its_field_fills_it_with_hashes() {
    let text = perf_bar::text(&measuring(123456.0, 12345.0, PresentMode::OverlayPlane, false), true);
    assert!(text.starts_with("FPS = ####### | Input latency = ######## ms | "), "{text}");
}

// Each label's and separator's column, which never change.
fn columns(text: &str) -> Vec<usize> {
    text.match_indices(['=', '|']).map(|(at, _)| at).collect()
}

#[test]
fn every_label_and_value_stays_in_the_same_columns() {
    let reference = perf_bar::text(&starting(), true);
    // The note that comes and goes at the end doesn't move what's before it.
    let stats = &reference[..reference.rfind(SEPARATOR).unwrap()];
    let mut cases = vec![
        perf_bar::text(&starting(), false),
        perf_bar::text(&without_latency("needs the Performance Log Users group"), true),
        perf_bar::text(&measuring(0.5, 0.001, PresentMode::Unknown, false), true),
        perf_bar::text(&measuring(9999.99, 9999.999, PresentMode::LegacyCopy, true), false),
    ];
    for mode in PresentMode::ALL {
        for immediate in [false, true] {
            cases.push(perf_bar::text(&measuring(60.0, 5.0, mode, immediate), true));
        }
    }
    for text in cases {
        assert_eq!(&columns(&text)[..columns(stats).len()], columns(stats), "{text}");
        // Then the end, or the note.
        assert!(text.len() == stats.len() || text[stats.len()..].starts_with(SEPARATOR), "{text}");
    }
}

#[test]
fn the_bar_is_its_text_and_2_pixels_around_it_over_a_line_a_pixel_tall() {
    let font = real_font();
    assert_eq!(bar_height(&font), 2 + font.glyph_height as i32 + 2);
    assert_eq!(content_top(&font), bar_height(&font) + 1);
    let width = 2560;
    for (theme, background, text_color) in [(Theme::Light, WHITE, BLACK), (Theme::Dark, BLACK, WHITE)] {
        let mut pixels = Pixels::new();
        perf_bar::draw(&mut pixels, &font, width, theme, "FPS = 1");
        let quads = &pixels.quads;
        assert_eq!((quads[0].area, quads[0].glyph, quads[0].color), (Rect::new(0, 0, width, bar_height(&font)), SOLID, pack(background)));
        let divider = Rect::new(0, bar_height(&font), width, bar_height(&font) + LINE);
        assert_eq!((quads[1].area, quads[1].glyph, quads[1].color), (divider, SOLID, pack(text_color)));
        // F, P, S, =, 1: space draws nothing, each a pixel apart, 2 pixels
        // from the bar's left and top.
        let glyphs: Vec<(u8, [i32; 2])> = quads[2..].iter().map(|quad| (quad.glyph as u8, quad.origin)).collect();
        let advance = font.glyph_width as i32 + 1;
        let at = |column: i32| [PADDING + column * advance, PADDING];
        assert_eq!(glyphs, [(b'F', at(0)), (b'P', at(1)), (b'S', at(2)), (b'=', at(4)), (b'1', at(6))]);
        assert!(quads[2..].iter().all(|quad| quad.scale == 1 && quad.color == pack(text_color)));
        assert_eq!(TEXT.advance(&font), advance);
    }
}

// The window's icons go at the bar's right end: three squares as tall as the
// text, 2 pixels apart, the last 2 pixels from the window's right edge. Text
// that runs into them stops 2 pixels before them, at the last whole
// character that fits, and none is cut.
#[test]
fn the_text_stops_in_whole_characters_2_pixels_before_the_icons() {
    let font = real_font();
    let height = font.glyph_height as i32;
    assert_eq!(icons_left(&font, WINDOW_WIDTH), WINDOW_WIDTH - 2 - 3 * height - 2 * 2);
    let advance = TEXT.advance(&font);
    // The room for the text, and a pixel more, a pixel less, and none.
    let room = |columns: i32| PADDING + columns * advance - 1 + PADDING;
    for (width, expected) in [(icons_left(&font, WINDOW_WIDTH), None), (room(10) + 1, Some(10)), (room(10), Some(10)), (room(10) - 1, Some(9))] {
        let width = width + WINDOW_WIDTH - icons_left(&font, WINDOW_WIDTH);
        let columns = perf_bar::columns(&font, width);
        if let Some(expected) = expected {
            assert_eq!(columns, expected, "{width}");
        }
        let mut pixels = Pixels::new();
        perf_bar::draw(&mut pixels, &font, width, Theme::Light, &"W".repeat(1000));
        let glyphs = &pixels.quads[2..];
        assert_eq!(glyphs.len(), columns, "{width}");
        // Whole, and 2 pixels or more before the icons.
        assert!(glyphs.iter().all(|quad| quad.area.width() == font.glyph_width as i32), "{width}");
        let last = glyphs.last().unwrap().area.right;
        assert!(last <= icons_left(&font, width) - PADDING, "{width}");
        // One more character wouldn't fit.
        assert!(last + advance > icons_left(&font, width) - PADDING, "{width}");
    }
}
