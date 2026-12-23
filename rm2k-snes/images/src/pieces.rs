//! A big picture with **pieces** over it: a screen a game draws out of a
//! backdrop and, over it, other pictures, each at a place of its own —a
//! menu that shows what is held, a picture an item—.
//!
//! The background layer holds one picture, so the rest go up inside it: the
//! backdrop is converted in the palettes the pieces leave, and each piece
//! is **the cells it covers, whole**, what the backdrop has there with the
//! piece over it, in one palette. The console writes a piece's cells over
//! the backdrop's, and another piece of the same number over that one's:
//! every piece of a number covers the same cells —those of all of them
//! together—, so nothing of the one before is left.
//!
//! **A number has its room**: a palette, and as many tiles as its largest
//! piece, past the backdrop's. Two numbers are up together, so their cells
//! cannot meet. Scaled to the console's screen they can, where RM2k had
//! them side by side; then the ones that meet are moved to the 8-pixel
//! grid, less than a cell, and only along the side it takes: see
//! [`places`].
//!
//! **What does not fit in so few palettes is lost by Lab's distance**, not
//! by luma's as the big pictures': with two for a whole backdrop, that one
//! sent skin to a light blue of its light.

use crate::background::{self, Canvas, Room};
use crate::pixels::{scaled_rgba, to_15_bits};
use crate::request::{Arranged, Layer, Number, Piece, PiecesAnswer};
use crate::show_picture::Screens;
use crate::Result;
use rm2k_render::Picture;

const CELL: i64 = 8;
/// A tilemap entry's tile number, and where its palette goes.
const TILE: u16 = 0x3FF;

/// A rectangle of the console's screen: x, y, width and height.
type Rect = (i64, i64, i64, i64);

/// A picture as RM2k draws it, and its centre on RM2k's screen.
#[derive(Clone)]
pub struct Placed {
    pub picture: Picture,
    pub x: i64,
    pub y: i64,
}

/// What the caller grants: the layer's palettes, the first of them, and the
/// tiles a tilemap entry names.
#[derive(Clone, Copy)]
pub struct Grant {
    pub palettes: usize,
    pub first_palette: usize,
    pub tiles: usize,
}

/// The cells a rectangle covers: the first column and row, and how many.
fn cells_of((x, y, w, h): Rect) -> (i64, i64, i64, i64) {
    let (left, top) = (x.div_euclid(CELL), y.div_euclid(CELL));
    (
        left,
        top,
        (x + w + CELL - 1).div_euclid(CELL) - left,
        (y + h + CELL - 1).div_euclid(CELL) - top,
    )
}

fn meet(a: Rect, b: Rect) -> bool {
    let (a, b) = (cells_of(a), cells_of(b));
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// How far `v` is from the nearest multiple of eight, the next one if it is
/// as far from both.
fn to_grid(v: i64) -> i64 {
    (v + CELL / 2).div_euclid(CELL) * CELL - v
}

/// How far each of `rects` is moved so that no two share a cell: nothing,
/// if none do; and if not, the ones that do, to the grid —down or up, or
/// sideways, or both, the first that is enough—. None if not even that is.
pub fn places(rects: &[Rect]) -> Option<Vec<(i64, i64)>> {
    let clash =
        |rects: &[Rect], k: usize| (0..rects.len()).any(|j| j != k && meet(rects[j], rects[k]));
    let clashing: Vec<bool> = (0..rects.len()).map(|k| clash(rects, k)).collect();
    for (across, down) in [(false, false), (false, true), (true, false), (true, true)] {
        let by: Vec<(i64, i64)> = rects
            .iter()
            .zip(&clashing)
            .map(|(r, &c)| {
                (
                    if c && across { to_grid(r.0) } else { 0 },
                    if c && down { to_grid(r.1) } else { 0 },
                )
            })
            .collect();
        let moved: Vec<Rect> = rects
            .iter()
            .zip(&by)
            .map(|(r, d)| (r.0 + d.0, r.1 + d.1, r.2, r.3))
            .collect();
        if !(0..moved.len()).any(|k| clash(&moved, k)) {
            return Some(by);
        }
    }
    None
}

/// The rectangle of all of `rects`.
fn around(rects: &[Rect]) -> Rect {
    let left = rects.iter().map(|r| r.0).min().unwrap_or(0);
    let top = rects.iter().map(|r| r.1).min().unwrap_or(0);
    let right = rects.iter().map(|r| r.0 + r.2).max().unwrap_or(0);
    let bottom = rects.iter().map(|r| r.1 + r.3).max().unwrap_or(0);
    (left, top, right - left, bottom - top)
}

/// `backdrop` —the one that covers the screen and what is always over it, in
/// the order they are drawn— and, number by number, the pieces over it: the
/// backdrop's layer and every piece's cells, or why they cannot be drawn
/// together.
pub fn arrange(
    backdrop: &[Placed],
    numbers: &[Vec<Placed>],
    screens: Screens,
    r: Grant,
) -> Result<PiecesAnswer> {
    let refused = |why: String| Ok(PiecesAnswer::Refused(why));
    let (rm_w, rm_h) = screens.rm;
    let (width, height) = screens.console;
    if numbers.len() >= r.palettes {
        return refused(format!(
            "they are under {} numbers, and the backdrop and each of them take a palette of the \
             layer's {}",
            numbers.len(),
            r.palettes
        ));
    }
    // The backdrop, with what is always over it: one picture of RM2k's
    // screen, put together before it is scaled.
    let mut screen = Picture::transparent(rm_w as usize, rm_h as usize);
    for over in backdrop {
        let drawn = &over.picture;
        let (w, h) = (drawn.width as i64, drawn.height as i64);
        screen.blit(
            over.x - w.div_euclid(2),
            over.y - h.div_euclid(2),
            drawn,
            0,
            0,
            w,
            h,
        );
    }
    if screen.rgba.chunks_exact(4).any(|p| p[3] < 128) {
        return refused("the backdrop does not cover the screen".into());
    }
    // Each number's pieces on the console's screen, and the cells they
    // cover together.
    let mut drawn: Vec<Vec<(Picture, Rect)>> = Vec::new();
    let mut rects = Vec::new();
    for number in numbers {
        let mut of_number = Vec::new();
        for over in number {
            let full = &over.picture;
            let (x, y, w, h) = screens.place(full.width as i64, full.height as i64, over.x, over.y);
            if w <= 0 || h <= 0 || x < 0 || y < 0 || x + w > width || y + h > height {
                return refused(format!(
                    "a piece of {w}x{h} at ({x}, {y}) goes past the screen's {width}x{height}"
                ));
            }
            of_number.push((scaled_rgba(full, w as usize, h as usize), (x, y, w, h)));
        }
        rects.push(around(
            &of_number.iter().map(|(_, r)| *r).collect::<Vec<_>>(),
        ));
        drawn.push(of_number);
    }
    let Some(by) = places(&rects) else {
        return refused("two of their numbers share cells, even moved to the grid".into());
    };
    let own = r.palettes - numbers.len();
    let Some(layer) = background::convert(
        &screen,
        rm_w / 2,
        rm_h / 2,
        screens,
        100,
        None,
        false,
        Room {
            palettes: own,
            first_palette: r.first_palette,
            tiles: r.tiles,
            rows: (height / CELL) as usize,
            distance: adeleine::lab_distance,
            fed: false,
        },
    )?
    else {
        return refused("the backdrop's tiles do not fit the layer".into());
    };
    let under = scaled_rgba(&screen, width as usize, height as usize);
    let mut first = layer.tile_count;
    let mut arranged = Vec::new();
    for (k, ((of_number, rect), by)) in drawn.iter().zip(&rects).zip(&by).enumerate() {
        let (column, row, columns, rows) = cells_of((rect.0 + by.0, rect.1 + by.1, rect.2, rect.3));
        if column < 0
            || row < 0
            || (column + columns) * CELL > width
            || (row + rows) * CELL > height
        {
            return refused("moved to the grid, a piece goes past the screen".into());
        }
        let palette = r.first_palette + own + k;
        let (x0, y0) = (column * CELL, row * CELL);
        let mut pieces = Vec::new();
        for (piece, (x, y, w, h)) in of_number {
            let mut cut = Picture::transparent((columns * CELL) as usize, (rows * CELL) as usize);
            cut.blit(0, 0, &under, x0, y0, columns * CELL, rows * CELL);
            cut.blit(x + by.0 - x0, y + by.1 - y0, piece, 0, 0, *w, *h);
            let colors: Vec<Option<adeleine::Color>> = cut
                .rgba
                .chunks_exact(4)
                .map(|p| Some(to_15_bits(p[0], p[1], p[2])))
                .collect();
            let canvas = Canvas {
                width: cut.width,
                height: cut.height,
                top: 0,
            };
            let room = Room {
                palettes: 1,
                first_palette: palette,
                tiles: r.tiles,
                rows: rows as usize,
                distance: adeleine::lab_distance,
                fed: false,
            };
            let Some(cells) = background::layer(&canvas, &colors, room, false)? else {
                return refused("a piece's tiles do not fit the layer".into());
            };
            // Without its blank tile, which no cell of an opaque piece is:
            // the backdrop has the layer's.
            pieces.push(Piece {
                tiles: cells.tiles[32..].to_vec(),
                cells: cells
                    .tilemap
                    .iter()
                    .map(|&e| (e & !TILE) | (((e & TILE) as usize + first - 1) as u16 & TILE))
                    .collect(),
                palette: cells.palettes[0].clone(),
            });
        }
        let room = pieces.iter().map(|p| p.tiles.len() / 32).max().unwrap_or(0);
        arranged.push(Number {
            column: column as usize,
            row: row as usize,
            columns: columns as usize,
            rows: rows as usize,
            first_tile: first,
            palette,
            moved: *by,
            pieces,
        });
        first += room;
        if first > r.tiles {
            return refused(format!(
                "the backdrop and the largest piece of each number take more than the layer's {} \
                 tiles",
                r.tiles
            ));
        }
    }
    Ok(PiecesAnswer::Drawn(Box::new(Arranged {
        backdrop: Layer::of(layer, None),
        palettes: own,
        tiles: first,
        numbers: arranged,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two 150x40 at RM2k's rows 69 and 112 share a row of cells on the
    /// console's screen, and only that: they go to the grid up and down and
    /// keep their x; one that meets nobody stays where it was.
    #[test]
    fn the_ones_that_meet_move_to_the_grid_and_the_rest_stay() {
        let rects = [(116, 45, 120, 38), (116, 85, 120, 38), (20, 18, 24, 38)];
        assert_eq!(places(&rects), Some(vec![(0, 3), (0, 3), (0, 0)]));
        // Side by side, sideways.
        let rects = [(10, 8, 28, 8), (38, 8, 28, 8)];
        assert_eq!(places(&rects), Some(vec![(-2, 0), (2, 0)]));
        // And one over the other, never.
        assert_eq!(places(&[(0, 0, 20, 20), (4, 4, 20, 20)]), None);
        assert_eq!(places(&[(3, 3, 20, 20)]), Some(vec![(0, 0)]));
    }

    const SCREENS: Screens = Screens {
        rm: (320, 240),
        console: (256, 224),
    };

    fn drawn(w: usize, h: usize, color: impl Fn(usize, usize) -> [u8; 3]) -> Picture {
        let mut p = Picture::transparent(w, h);
        for (i, px) in p.rgba.chunks_mut(4).enumerate() {
            let [r, g, b] = color(i % w, i / w);
            px.copy_from_slice(&[r, g, b, 255]);
        }
        p
    }

    fn over(picture: &Picture, x: i64, y: i64) -> Placed {
        Placed {
            picture: picture.clone(),
            x,
            y,
        }
    }

    fn answer(backdrop: &[Placed], numbers: &[Vec<Placed>]) -> PiecesAnswer {
        let grant = Grant {
            palettes: 7,
            first_palette: 1,
            tiles: 1024,
        };
        arrange(backdrop, numbers, SCREENS, grant).unwrap()
    }

    fn arranged(backdrop: &[Placed], numbers: &[Vec<Placed>]) -> Arranged {
        match answer(backdrop, numbers) {
            PiecesAnswer::Drawn(a) => *a,
            PiecesAnswer::Refused(why) => panic!("{why}"),
        }
    }

    /// Each number gets the palettes from the top of the layer's, its tiles
    /// past the backdrop's, and pieces that cover the same cells whatever
    /// each one's size.
    #[test]
    fn a_number_has_its_palette_its_tiles_and_its_cells() {
        let back = drawn(320, 240, |x, y| {
            [(x / 40 * 30) as u8, (y / 60 * 60) as u8, 90]
        });
        let wide = drawn(80, 40, |x, _| [(x / 8 * 20) as u8, 200, 0]);
        let small = drawn(40, 40, |_, y| [200, (y / 8 * 20) as u8, 0]);
        let a = arranged(
            &[over(&back, 160, 120)],
            &[
                vec![over(&wide, 80, 60), over(&small, 80, 60)],
                vec![over(&small, 240, 180)],
            ],
        );
        assert_eq!(a.palettes, 5);
        assert!(a.backdrop.palettes.len() <= 5);
        assert_eq!((a.numbers[0].palette, a.numbers[1].palette), (6, 7));
        assert_eq!(a.numbers[0].first_tile, a.backdrop.tile_count);
        let room = a.numbers[0].pieces.iter().map(|p| p.tiles.len() / 32).max();
        assert_eq!(
            Some(a.numbers[1].first_tile - a.numbers[0].first_tile),
            room
        );
        for n in &a.numbers {
            for p in &n.pieces {
                assert_eq!(p.cells.len(), n.columns * n.rows);
                for &e in &p.cells {
                    assert_eq!((e >> 10 & 7) as usize, n.palette);
                    let tile = (e & TILE) as usize;
                    assert!((n.first_tile..n.first_tile + p.tiles.len() / 32).contains(&tile));
                }
            }
        }
    }

    /// What is always over the backdrop is in it, and a backdrop with a
    /// hole, or one number too many, is refused and says why.
    #[test]
    fn what_does_not_fit_is_refused() {
        let back = drawn(320, 240, |_, _| [0, 0, 80]);
        let short = drawn(320, 200, |_, _| [0, 0, 80]);
        let dot = drawn(16, 16, |_, _| [80, 0, 0]);
        let why = |backdrop: &Placed, numbers: &[Vec<Placed>]| match answer(
            std::slice::from_ref(backdrop),
            numbers,
        ) {
            PiecesAnswer::Refused(why) => why,
            PiecesAnswer::Drawn(_) => panic!("drawn"),
        };
        let one = vec![over(&dot, 40, 40)];
        let whole = over(&back, 160, 120);
        assert!(why(&over(&short, 160, 100), std::slice::from_ref(&one)).contains("cover"));
        assert!(why(&whole, &vec![one.clone(); 7]).contains("7 numbers"));
        assert!(why(&whole, &vec![one.clone(); 2]).contains("share"));
        assert!(why(&whole, &[vec![over(&dot, 2, 40)]]).contains("past the screen"));
        let a = arranged(&[whole, over(&dot, 200, 100)], &[one]);
        assert!(a.backdrop.palettes[0].contains(&[10, 0, 0]));
    }
}
