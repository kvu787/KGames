// The pointer, which the interface draws over everything while the window
// keeps Windows' cursor, hidden (see platform/cursor.rs), where the mice's
// motion moved it (see input/events.rs). It's pixel art, on the screen's
// pixel grid like everything else, with its tip, its hot spot, at the
// pointer's pixel: an arrow, white with a black outline, so that it shows on
// either theme and over a 3D view. gui-2's widgets ask for no other cursor
// yet, so every cursor's pointer is the arrow.

use crate::core::interaction::Cursor;
use crate::drawing::geometry::{Color, Point};
use crate::drawing::painter::Painter;

// The arrow, a row at a time from its tip: # is its outline, - its fill,
// and . is clear.
pub const ARROW: [&str; 19] = [
    "#...........",
    "##..........",
    "#-#.........",
    "#--#........",
    "#---#.......",
    "#----#......",
    "#-----#.....",
    "#------#....",
    "#-------#...",
    "#--------#..",
    "#---------#.",
    "#------#####",
    "#---#--#....",
    "#--##--#....",
    "#-#..#--#...",
    "##...#--#...",
    "#.....#--#..",
    "......#--#..",
    ".......##...",
];

// Draws the pointer with its tip at the pixel that the point is in.
pub(crate) fn draw_pointer(painter: &mut Painter, at: Point, _cursor: Cursor) {
    let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
    for (row, line) in ARROW.iter().enumerate() {
        let mut column = 0;
        let bytes = line.as_bytes();
        while column < bytes.len() {
            let pixel = bytes[column];
            let run = bytes[column..].iter().take_while(|&&next| next == pixel).count();
            let color = match pixel {
                b'#' => Some(Color::BLACK),
                b'-' => Some(Color::WHITE),
                _ => None,
            };
            if let Some(color) = color {
                painter.run(x + column as i32, y + row as i32, run as i32, color);
            }
            column += run;
        }
    }
}
