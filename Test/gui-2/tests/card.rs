// A card: its lines 2 pixels inside a border a pixel thick, 1 pixel apart, as
// big as its text, and in the bottom left corner, 2 pixels from the window's
// edges. What holds here holds however the font's glyphs are drawn.

mod common;

use common::real_font;
use gui_2::layout::{LINE, PADDING, TEXT, WINDOW_HEIGHT, line_height, text_height, text_width};
use gui_2::pixels::Pixels;
use gui_2::theme::{BLACK, WHITE};
use gui_2::{Card, Rect, Theme};

fn lines(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| line.to_string()).collect()
}

#[test]
fn text_is_a_pixel_apart_across_and_down() {
    let font = real_font();
    assert_eq!(text_width(&font, 0), 0);
    assert_eq!(text_width(&font, 1), font.glyph_width as i32);
    assert_eq!(text_width(&font, 3), 3 * font.glyph_width as i32 + 2);
    assert_eq!(line_height(&font), font.glyph_height as i32 + 1);
    assert_eq!(text_height(&font, 1), font.glyph_height as i32);
    assert_eq!(text_height(&font, 3), 3 * font.glyph_height as i32 + 2);
    assert_eq!(TEXT.advance(&font), font.glyph_width as i32 + 1);
}

#[test]
fn a_card_is_as_big_as_its_text_and_in_the_bottom_left_corner() {
    let font = real_font();
    let text = lines(&["Card", "A longer line", ""]);
    let card = Card { lines: &text };
    let around = 2 * (LINE + PADDING);
    let (width, height) = card.size(&font);
    assert_eq!((width, height), (text_width(&font, 13) + around, text_height(&font, 3) + around));
    let area = card.bottom_left(&font, WINDOW_HEIGHT);
    assert_eq!(area, Rect::new(PADDING, WINDOW_HEIGHT - PADDING - height, PADDING + width, WINDOW_HEIGHT - PADDING));
}

#[test]
fn a_card_draws_its_border_and_its_lines_inside_it() {
    let font = real_font();
    let text = lines(&["Card", "Is"]);
    let card = Card { lines: &text };
    let (width, height) = card.size(&font);
    let area = Rect::new(10, 20, 10 + width, 20 + height);
    for (theme, background, ink) in [(Theme::Light, WHITE, BLACK), (Theme::Dark, BLACK, WHITE)] {
        let mut pixels = Pixels::new();
        card.draw(&mut pixels, &font, theme, area);
        // Over a background that's neither, to see what the card covers.
        let gray = [76, 76, 76];
        let frame = pixels.draw_on_cpu(&font, 100, 100, gray);
        let at = |x: i32, y: i32| frame[(y * 100 + x) as usize];
        for y in 0..100 {
            for x in 0..100 {
                let inside = area.contains(x, y);
                let border = inside && !area.inset(LINE).contains(x, y);
                let text_area = area.inset(LINE + PADDING);
                let expected = if !inside {
                    gray
                } else if border {
                    ink
                } else if !text_area.contains(x, y) {
                    background
                } else {
                    // The glyph's pixel, if one is there.
                    let (column, row) = ((x - text_area.left) / TEXT.advance(&font), (y - text_area.top) / line_height(&font));
                    let (gx, gy) = (x - text_area.left - column * TEXT.advance(&font), y - text_area.top - row * line_height(&font));
                    let character = text.get(row as usize).and_then(|line| line.as_bytes().get(column as usize)).copied();
                    match character {
                        Some(character) if gx < font.glyph_width as i32 && gy < font.glyph_height as i32 && font.coverage(character, gx as u32, gy as u32) > 0 => ink,
                        _ => background,
                    }
                };
                assert_eq!(at(x, y), expected, "{theme:?} at {x}, {y}");
            }
        }
    }
}
