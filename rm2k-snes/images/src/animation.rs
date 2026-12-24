//! A battle animation's frames as the console draws them: drawings, cut
//! into objects, and where each frame puts its own.
//!
//! RM2k's part —which cells each frame has, cut from the sheet, zoomed,
//! faded, and where they go in the animation's box— is
//! `rm2k_render::battle_animation`'s. What is the console's is here:
//!
//! * **each cell is toned with the console's arithmetic**, at fifteen bits
//!   —[`tint`](crate::tint)—, and only then stacked over the ones before
//!   it, which is RM2k's order;
//! * **a pixel is drawn or not**: an object on the console has no
//!   translucency, so from half the alpha up it is drawn;
//! * **the colours are chosen over all the frames at once**, because the
//!   palette is uploaded once when the animation starts: the most used,
//!   black first;
//! * **a frame is a drawing and a place**. The box of an animation is big
//!   because its cells travel, not because a frame draws much: each frame
//!   is cut to the pixels it draws, and two frames with the same pixels
//!   are one drawing, which the console moves without uploading anything.
//!   Of an animation with `screen` scope, what a screen centred on its
//!   anchor does not show is dropped first, unless it is shown `global`;
//! * **a drawing is cut into objects**, 32x32 and, where a block draws
//!   [`SPARSE`] of its sixteen 8x8 cells or fewer, 8x8 —as the small
//!   pictures are, and for the same reason: a 32x32 object costs four of a
//!   line's 34 slivers drawn or not—, on the grid, of the sixteen an 8x8
//!   step gives, that takes the fewest rows, tiles and objects;
//! * **the objects go in rows of blocks**, [`ROW_TILES`] tiles each: a
//!   32x32 object reads four tiles from four consecutive rows of the name
//!   grid, so four of them fill a row of blocks, and an 8x8 one takes a
//!   tile of what they leave. The console uploads a row a vblank;
//! * **a map has room for some rows**, and an animation goes whole on the
//!   ones that hold its biggest drawing. For a room that does not, it is
//!   shrunk, whole and keeping its proportions, by **the largest percent
//!   whose drawings fit**: searched, not chosen. So there is a version of
//!   the animation for each room asked, and those that come out the same
//!   are one.

use crate::composite::over_at;
use crate::pixels::{most_used, scaled_rgba, to_15_bits};
use crate::tint;
use adeleine::Color;
use ditto::schema::Animation;
use rm2k_render::battle_animation::{frames, Piece};
use rm2k_render::Picture;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A 32x32 object, an 8x8 cell, and a row of blocks of the name grid:
/// sixteen tiles across and four down, four objects.
pub const OBJ: usize = 32;
pub const CELL: usize = 8;
pub const GRID: usize = 16;
pub const ROW_BLOCKS: usize = 4;
pub const ROW_TILES: usize = 64;
/// A block with this many of its sixteen cells drawn, or fewer, goes as
/// 8x8 objects: what `as_cells` in rm2k-snes-convert's `pictures.rs` asks
/// of a small picture's block.
pub const SPARSE: usize = 4;
/// How far from its drawing's corner an object can be: nine bits, which
/// is what the cartridge's entry carries.
pub const REACH: usize = 512;
/// The entries of a sprite palette.
pub const ENTRIES: usize = 16;

/// The colours, the alpha from which a pixel is drawn, the console's
/// screen and `Animation::Scope_screen`, which the caller also knows.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub colors: usize,
    pub alpha_min: u8,
    pub screen: (usize, usize),
}

/// What `animations` answers for each animation drawn.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Converted {
    /// The animation's box in RM2k: what it measures before anything.
    pub rm_box: (usize, usize),
    /// How many rows of blocks its biggest drawing takes at its size.
    pub need: usize,
    /// One per room asked, in the order asked: an index into `versions`,
    /// or None if shrunk to fit that room nothing of it is left. A room is
    /// its rows of blocks and how many entries of its palette are the
    /// animation's.
    pub rooms: Vec<Option<usize>>,
    pub versions: Vec<Version>,
}

/// The animation as drawn in a room.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Version {
    /// 100, or what it was shrunk by to fit.
    pub percent: usize,
    /// The rows of blocks its biggest drawing takes.
    pub rows: usize,
    pub palette: Vec<Color>,
    /// One per frame of RM2k's.
    pub frames: Vec<Frame>,
    pub drawings: Vec<Drawing>,
}

/// A frame: which drawing, and where its corner goes from the point RM2k
/// puts over the target. No drawing for a frame that draws nothing.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub drawing: Option<usize>,
    pub x: i64,
    pub y: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Drawing {
    pub rows: Vec<Row>,
}

/// A row of blocks: its objects, and the tiles of it that draw something,
/// each with its number in the row —`ty * 16 + tx`— and its 64 pixels as
/// entries of the sprite palette, 0 not drawn: the version's colours are
/// **its last entries**, the first of them at sixteen less how many they
/// are. So the entries under them are someone else's to use —the timer's
/// digits, on a map where they share the animations' palette—, and a
/// version of few colours is the same on that map as on any other.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Row {
    pub objects: Vec<Object>,
    pub tiles: Vec<(usize, Vec<u8>)>,
}

/// An object: where from its drawing's corner, its first tile in its row
/// and whether it is a 32x32 one.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Object {
    pub x: usize,
    pub y: usize,
    pub tile: usize,
    pub big: bool,
}

/// A cell toned: each pixel's colour at fifteen bits through the tone, and
/// back to eight with its low bits at zero; the alpha as it was.
fn toned(piece: &Picture, tone: [i32; 4]) -> Picture {
    let mut out = piece.clone();
    let mut memo: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
    for px in out.rgba.chunks_exact_mut(4) {
        let key = to_15_bits(px[0], px[1], px[2]);
        let c = *memo.entry(key).or_insert_with(|| tint::apply(key, tone));
        px[0] = c[0] << 3;
        px[1] = c[1] << 3;
        px[2] = c[2] << 3;
    }
    out
}

/// A frame in RM2k's pixels, the size of the animation's box: its cells
/// toned and stacked in order.
fn paint(pieces: &[Piece], width: usize, height: usize) -> Picture {
    let mut canvas = Picture::transparent(width, height);
    for piece in pieces {
        if piece.tone == [tint::NEUTRAL; 4] {
            over_at(&mut canvas, &piece.picture, piece.x, piece.y);
        } else {
            over_at(
                &mut canvas,
                &toned(&piece.picture, piece.tone),
                piece.x,
                piece.y,
            );
        }
    }
    canvas
}

/// A frame's pixels as palette slots, 0 not drawn, row by row.
struct Grid {
    width: usize,
    height: usize,
    px: Vec<u8>,
}

impl Grid {
    fn at(&self, x: i64, y: i64) -> u8 {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            0
        } else {
            self.px[y as usize * self.width + x as usize]
        }
    }

    /// The 8x8 cell whose corner is at (x, y), or None if it draws nothing.
    fn cell(&self, x: i64, y: i64) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(CELL * CELL);
        for py in 0..CELL as i64 {
            for px in 0..CELL as i64 {
                out.push(self.at(x + px, y + py));
            }
        }
        out.iter().any(|&v| v != 0).then_some(out)
    }
}

/// A block of a cut: where its corner is from the grid's, and its cells
/// that draw, each with its place in the block, `cy * 4 + cx`.
struct Block {
    x: usize,
    y: usize,
    cells: Vec<(usize, Vec<u8>)>,
}

/// `grid` cut on the 32x32 grid that starts (ox, oy) before its corner.
fn blocks(grid: &Grid, ox: usize, oy: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let across = (grid.width + ox).div_ceil(OBJ);
    let down = (grid.height + oy).div_ceil(OBJ);
    let side = OBJ / CELL;
    for by in 0..down {
        for bx in 0..across {
            let mut cells = Vec::new();
            for c in 0..side * side {
                let x = (bx * OBJ + (c % side) * CELL) as i64 - ox as i64;
                let y = (by * OBJ + (c / side) * CELL) as i64 - oy as i64;
                if let Some(px) = grid.cell(x, y) {
                    cells.push((c, px));
                }
            }
            if !cells.is_empty() {
                out.push(Block {
                    x: bx * OBJ,
                    y: by * OBJ,
                    cells,
                });
            }
        }
    }
    out
}

/// The blocks laid out in rows: the 32x32 ones first, four to a row, and
/// the 8x8 ones in the tiles those leave and in rows of their own.
fn rows_of(blocks: &[Block]) -> Vec<Row> {
    let side = OBJ / CELL;
    let (big, small): (Vec<&Block>, Vec<&Block>) =
        blocks.iter().partition(|b| b.cells.len() > SPARSE);
    let mut rows: Vec<Row> = Vec::new();
    for (k, b) in big.iter().enumerate() {
        if k % ROW_BLOCKS == 0 {
            rows.push(Row::default());
        }
        let first = (k % ROW_BLOCKS) * side;
        let row = rows.last_mut().unwrap();
        row.objects.push(Object {
            x: b.x,
            y: b.y,
            tile: first,
            big: true,
        });
        for (c, px) in &b.cells {
            row.tiles
                .push((first + (c / side) * GRID + c % side, px.clone()));
        }
    }
    // The tiles free for the 8x8 ones, counted from the last row with a
    // 32x32: its blocks left, and then whole rows.
    let mut free = big.len() * side * side;
    for b in small {
        for (c, px) in &b.cells {
            let (r, k) = (free / ROW_TILES, free % ROW_TILES);
            if r == rows.len() {
                rows.push(Row::default());
            }
            let tile = (k / (side * side)) * side + ((k % (side * side)) / side) * GRID + k % side;
            rows[r].objects.push(Object {
                x: b.x + (c % side) * CELL,
                y: b.y + (c / side) * CELL,
                tile,
                big: false,
            });
            rows[r].tiles.push((tile, px.clone()));
            free += 1;
        }
    }
    for row in &mut rows {
        row.tiles.sort_by_key(|t| t.0);
    }
    rows
}

/// `grid` as a drawing, and how far before its corner the drawing's is:
/// of the sixteen grids, the one of fewest rows, then tiles, then objects.
/// None if an object would be out of [`REACH`].
fn cut(grid: &Grid) -> Option<(Drawing, (usize, usize))> {
    if grid.width > REACH || grid.height > REACH {
        return None;
    }
    let mut best: Option<((usize, usize, usize), Vec<Row>, (usize, usize))> = None;
    for oy in (0..OBJ).step_by(CELL) {
        for ox in (0..OBJ).step_by(CELL) {
            let rows = rows_of(&blocks(grid, ox, oy));
            let cost = (
                rows.len(),
                rows.iter().map(|r| r.tiles.len()).sum::<usize>(),
                rows.iter().map(|r| r.objects.len()).sum::<usize>(),
            );
            if best.as_ref().is_none_or(|(c, _, _)| cost < *c) {
                best = Some((cost, rows, (ox, oy)));
            }
        }
    }
    best.map(|(_, rows, shift)| (Drawing { rows }, shift))
}

/// The animation at `percent` of its size: every frame's canvas, already
/// stacked, shrunk, and cut into drawings. `Ok(None)` if nothing of it is
/// drawn, and `Err` if a drawing is out of reach.
fn version(
    canvases: &[Picture],
    corner: (i64, i64),
    once_at_the_centre: bool,
    percent: usize,
    colors: usize,
    g: &Geometry,
) -> Result<Option<Version>, OutOfReach> {
    let (width, height) = (canvases[0].width, canvases[0].height);
    let (bw, bh) = (
        (width * percent / 100).max(1),
        (height * percent / 100).max(1),
    );
    // Where the canvas's corner is from the anchor, rounded down also when
    // it is to its left, as the anchor always was.
    let (cx, cy) = (
        (corner.0 * bw as i64).div_euclid(width as i64),
        (corner.1 * bh as i64).div_euclid(height as i64),
    );
    let small: Vec<Picture> = canvases
        .iter()
        .map(|c| {
            if percent == 100 {
                c.clone()
            } else {
                scaled_rgba(c, bw, bh)
            }
        })
        .collect();
    let (half_w, half_h) = (g.screen.0 as i64 / 2, g.screen.1 as i64 / 2);
    let seen = |x: usize, y: usize| {
        let (x, y) = (x as i64 + cx, y as i64 + cy);
        !once_at_the_centre || (-half_w..half_w).contains(&x) && (-half_h..half_h).contains(&y)
    };
    let drawn = |b: &Picture, x: usize, y: usize| {
        let p = &b.rgba[(y * bw + x) * 4..(y * bw + x) * 4 + 4];
        (p[3] >= g.alpha_min && seen(x, y)).then(|| to_15_bits(p[0], p[1], p[2]))
    };
    let drawn_colors: Vec<Color> = small
        .iter()
        .flat_map(|b| (0..bw * bh).filter_map(move |k| drawn(b, k % bw, k / bw)))
        .collect();
    if drawn_colors.is_empty() || colors == 0 {
        return Ok(None);
    }
    let (palette, mapping) = most_used(&drawn_colors, colors.min(g.colors));
    // Its last entries: see [`Row`].
    let under = (ENTRIES - palette.len()) as u8;
    let slot: HashMap<Color, u8> = palette
        .iter()
        .enumerate()
        .map(|(i, &c)| (c, i as u8 + under))
        .collect();
    let mut drawings: Vec<Drawing> = Vec::new();
    let mut known: HashMap<(usize, Vec<u8>), (usize, (usize, usize))> = HashMap::new();
    let mut frames = Vec::with_capacity(small.len());
    for b in &small {
        let mut bounds: Option<(usize, usize, usize, usize)> = None;
        for y in 0..bh {
            for x in 0..bw {
                if drawn(b, x, y).is_some() {
                    bounds = Some(match bounds {
                        None => (x, y, x, y),
                        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                    });
                }
            }
        }
        let Some((x0, y0, x1, y1)) = bounds else {
            frames.push(Frame {
                drawing: None,
                x: 0,
                y: 0,
            });
            continue;
        };
        let grid = Grid {
            width: x1 - x0 + 1,
            height: y1 - y0 + 1,
            px: (y0..=y1)
                .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
                .map(|(x, y)| drawn(b, x, y).map_or(0, |c| slot[&mapping[&c]]))
                .collect(),
        };
        let key = (grid.width, grid.px.clone());
        let (drawing, shift) = match known.get(&key) {
            Some(&found) => found,
            None => {
                let (drawing, shift) = cut(&grid).ok_or(OutOfReach)?;
                drawings.push(drawing);
                known.insert(key, (drawings.len() - 1, shift));
                (drawings.len() - 1, shift)
            }
        };
        frames.push(Frame {
            drawing: Some(drawing),
            x: x0 as i64 - shift.0 as i64 + cx,
            y: y0 as i64 - shift.1 as i64 + cy,
        });
    }
    Ok(Some(Version {
        percent,
        rows: drawings.iter().map(|d| d.rows.len()).max().unwrap_or(0),
        palette,
        frames,
        drawings,
    }))
}

/// A drawing with an object past [`REACH`].
struct OutOfReach;

/// `animation`, whose cells are cut from `sheet`, for each of `rooms`
/// —how many rows of blocks a map has for it, and how many entries of its
/// palette—; or None if no frame has a cell, or no pixel of any is drawn.
/// With no rooms it only says that.
///
/// `global` is the use and not the animation: the same drawing goes at each
/// point of a grid, whatever the scope, and what is past the screen's edge
/// from one point is on the screen from the next. So nothing is dropped.
pub fn convert(
    animation: &Animation,
    sheet: &Picture,
    global: bool,
    rooms: &[(usize, usize)],
    g: &Geometry,
) -> Option<Converted> {
    let (bounds, cells) = frames(animation, sheet);
    let (x0, y0, width, height) = bounds?;
    let (width, height) = (width as usize, height as usize);
    let canvases: Vec<Picture> = cells
        .iter()
        .map(|pieces| paint(pieces, width, height))
        .collect();
    if canvases.is_empty() {
        return None;
    }
    let once_at_the_centre = animation.scope.to_i32() == SCOPE_SCREEN && !global;
    let at = |percent: usize, colors: usize| {
        version(&canvases, (x0, y0), once_at_the_centre, percent, colors, g)
    };
    let whole = at(100, g.colors);
    // Whether it draws at all is asked at its size; out of reach there, it
    // does.
    if matches!(whole, Ok(None)) {
        return None;
    }
    let whole = whole.ok().flatten();
    let need = whole.as_ref().map_or(usize::MAX, |v| v.rows);
    let mut versions: Vec<Version> = Vec::new();
    let mut answer = Vec::with_capacity(rooms.len());
    let mut by_room: HashMap<(usize, usize), Option<usize>> = HashMap::new();
    for &(room, colors) in rooms {
        if let Some(&k) = by_room.get(&(room, colors)) {
            answer.push(k);
            continue;
        }
        // With fewer entries than its colours, the most used of them and
        // black: the same cut as past fifteen.
        let whole_here = match &whole {
            Some(v) if v.palette.len() <= colors => whole.clone(),
            _ => at(100, colors).ok().flatten(),
        };
        let at = |percent: usize| at(percent, colors);
        let fitted = match &whole_here {
            Some(v) if v.rows <= room => Some(v.clone()),
            _ => {
                // The largest percent that fits. One so small that nothing
                // is drawn fits too, and is no version.
                let (mut low, mut high) = (1usize, 99usize);
                let mut best = None;
                while low <= high {
                    let middle = (low + high) / 2;
                    match at(middle) {
                        Ok(Some(v)) if v.rows <= room => {
                            low = middle + 1;
                            best = Some(v);
                        }
                        Ok(None) => low = middle + 1,
                        _ => high = middle - 1,
                    }
                }
                best
            }
        };
        let k = fitted.map(|fitted| {
            versions
                .iter()
                .position(|v| *v == fitted)
                .unwrap_or_else(|| {
                    versions.push(fitted);
                    versions.len() - 1
                })
        });
        by_room.insert((room, colors), k);
        answer.push(k);
    }
    Some(Converted {
        rm_box: (width, height),
        need,
        rooms: answer,
        versions,
    })
}

/// `Animation::Scope_screen`.
const SCOPE_SCREEN: i32 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(width: usize, height: usize, drawn: &[(usize, usize)]) -> Grid {
        let mut px = vec![0; width * height];
        for &(x, y) in drawn {
            px[y * width + x] = 1;
        }
        Grid { width, height, px }
    }

    /// A block that draws five cells is one 32x32 object, with its tiles
    /// where the name grid reads them: four down, sixteen apart.
    #[test]
    fn a_dense_block_is_one_object() {
        let g = grid(32, 32, &[(0, 0), (8, 0), (16, 0), (24, 0), (0, 31)]);
        let (drawing, shift) = cut(&g).unwrap();
        assert_eq!(shift, (0, 0));
        assert_eq!(drawing.rows.len(), 1);
        let row = &drawing.rows[0];
        assert_eq!(
            row.objects,
            vec![Object {
                x: 0,
                y: 0,
                tile: 0,
                big: true
            }]
        );
        let tiles: Vec<usize> = row.tiles.iter().map(|t| t.0).collect();
        assert_eq!(tiles, vec![0, 1, 2, 3, 48]);
    }

    /// A version's colours are its palette's last entries; and a room with
    /// fewer entries than its colours keeps the most used of them, in a
    /// version of its own, while one with enough has the same version as a
    /// whole palette.
    #[test]
    fn the_colours_are_the_palettes_last_entries() {
        // Three colours: 12 pixels of red, 8 of green, 4 of blue.
        let mut rgba = vec![0u8; 8 * 8 * 4];
        let colors = [[248u8, 0, 0], [0, 248, 0], [0, 0, 248]];
        for (k, px) in rgba.chunks_mut(4).take(24).enumerate() {
            let c = colors[if k < 12 {
                0
            } else if k < 20 {
                1
            } else {
                2
            }];
            px.copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
        let canvas = Picture {
            width: 8,
            height: 8,
            rgba,
        };
        let g = Geometry {
            colors: 15,
            alpha_min: 128,
            screen: (256, 224),
        };
        let at = |colors| {
            version(
                std::slice::from_ref(&canvas),
                (0, 0),
                false,
                100,
                colors,
                &g,
            )
            .ok()
            .flatten()
            .unwrap()
        };
        // With black, which `most_used` always keeps first.
        let whole = at(15);
        assert_eq!(whole.palette.len(), 4);
        let px = &whole.drawings[0].rows[0].tiles[0].1;
        assert_eq!((px[0], px[12], px[20], px[24]), (13, 14, 15, 0));
        assert_eq!(at(4), whole);
        let fewer = at(3);
        assert_eq!(fewer.palette, whole.palette[..3]);
        let px = &fewer.drawings[0].rows[0].tiles[0].1;
        assert_eq!((px[0], px[12]), (14, 15));
        assert!(
            (13..=15).contains(&px[20]),
            "the third as one of those kept"
        );
    }

    /// Two cells far apart are two 8x8 objects, not two 32x32 ones.
    #[test]
    fn a_sparse_block_is_cells() {
        let g = grid(100, 8, &[(0, 0), (99, 7)]);
        let (drawing, _) = cut(&g).unwrap();
        let row = &drawing.rows[0];
        assert_eq!(row.objects.len(), 2);
        assert!(row.objects.iter().all(|o| !o.big));
        assert_eq!(row.tiles.len(), 2);
    }

    /// Five dense blocks are four objects in one row and one in the next,
    /// and a sparse one's cell goes in the tiles that one leaves.
    #[test]
    fn five_objects_take_two_rows_and_the_cells_fill_the_second() {
        let mut drawn = Vec::new();
        for b in 0..5 {
            // Whole, so no other grid cuts them into fewer tiles.
            for c in 0..16 {
                drawn.push((b * 32 + c % 4 * 8, c / 4 * 8));
            }
        }
        drawn.push((5 * 32, 0));
        let (drawing, _) = cut(&grid(6 * 32, 32, &drawn)).unwrap();
        assert_eq!(drawing.rows.len(), 2);
        assert_eq!(drawing.rows[0].objects.len(), 4);
        let second = &drawing.rows[1];
        assert!(second.objects[0].big && second.objects[0].tile == 0);
        // The 8x8 one goes in the block after the 32x32's.
        assert!(!second.objects[1].big && second.objects[1].tile == 4);
    }
}
