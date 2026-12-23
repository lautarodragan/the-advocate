//! The picture of a `ShowPicture` too big for the sprites, as a background
//! layer: 4bpp tiles, a tilemap and a few palettes.
//!
//! It is drawn where the `ShowPicture` puts it on the console's screen —the
//! same arithmetic as [`crate::show_picture`]— onto a **canvas the width of
//! the screen**, cut into 8x8 cells. What the picture leaves empty, inside
//! the canvas or outside its rectangle, is index 0: the layer draws
//! nothing there and the screen's backdrop shows.
//!
//! **The canvas is the screen, or taller.** A picture that hangs past the
//! top or the bottom of the screen is kept whole if its tiles fit, because
//! a `MovePicture` can scroll it into view —RM2k does not clip what it
//! keeps—; if they do not fit, it is cut to the screen. Sideways it is
//! always cut to the screen: nothing here scrolls a picture across.
//!
//! **Or it is fed row by row**, if the room says the console can —for a
//! picture a `MovePicture` scrolls up or down—: then a canvas that does not
//! fit whole is not cut to the screen. Each row of cells brings its own
//! tiles, at most the 32 of its cells, to a place of the layer's that
//! depends only on the row: see [`Background::fed`]. Credits taller than
//! four screens go up that way.
//!
//! **Enlarged**, over 100 %, only what a canvas can hold of it is drawn
//! —the screen's width, and the rows the room allows above and below—:
//! see [`crate::enlarge`]. At 1000 % a picture is ten times its file, and
//! the rest of it would be thrown away.
//!
//! **Or it is cropped, if the request says from where**: not scaled at all,
//! the console's screen cut out of the picture with its corner at that
//! pixel, wherever the `ShowPicture` puts it. It is for a picture that is a
//! capture of RM2k's screen —a map, at RM2k's 320x240—: the console does
//! not scale the map, so a scaled capture no longer matches it, and the
//! console's window of it does. The canvas is the screen and nothing more.
//!
//! **The colours are Adeleine's**: cells are grouped by colour and each
//! group chooses its palette, so the choice of what is lost happens before
//! the tiles are cut. Voodoo cuts them, numbers the distinct ones and
//! reuses the mirrored ones.

use crate::enlarge;
use crate::pixels::{counts, scaled_rgba, to_15_bits};
use crate::show_picture::{zoomed, Screens, ZOOM_MAX};
use adeleine::{reduce_colors_by, Color, Colors, Distance, USABLE_COLORS};
use rm2k_render::Picture;
use std::collections::{BTreeSet, HashMap};

/// The side of a cell.
const CELL: usize = 8;

/// What the caller grants the picture.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    /// How many palettes, and the first one: the ones below it belong to
    /// something else on screen.
    pub palettes: usize,
    pub first_palette: usize,
    /// How many distinct tiles the layer's VRAM holds, the blank one
    /// included.
    pub tiles: usize,
    /// How many rows of cells the tilemap holds.
    pub rows: usize,
    /// What the colours that do not fit are lost by: the luma distance, but
    /// for a picture given few palettes. See [`adeleine::reduce_colors_by`].
    pub distance: Distance,
    /// Whether the console can feed the layer row by row: then a canvas
    /// that does not fit whole is kept whole all the same, as
    /// [`Background::fed`] says.
    pub fed: bool,
}

/// The picture as a layer.
pub struct Background {
    /// Where the canvas starts, in the console's pixels from the top of the
    /// screen: 0, or less if the picture hangs over the top. A multiple of
    /// eight.
    pub top: i64,
    /// Its rows of cells; its columns are the screen's.
    pub rows: usize,
    pub columns: usize,
    /// Whether the picture goes past the screen's sides, so that something
    /// of it is cut off there: what a wave would bring into view.
    pub wider: bool,
    /// The tiles, 32 bytes each, tile 0 blank.
    pub tiles: Vec<u8>,
    pub tile_count: usize,
    /// One entry per cell, row by row.
    pub tilemap: Vec<u16>,
    /// **Of a layer the console feeds row by row, how many tiles each row
    /// brings**; empty for any other. Then `tiles` are each row's one after
    /// another, with no blank one kept, and a row's entries of `tilemap`
    /// name them from [`fed_first`] of that row: the layer's 1024 tiles are
    /// 32 rows of 32, the row `r` of the canvas owns those of `r` modulo
    /// 32, and so does every row 32 above or below it, which is never on
    /// the screen with it —the screen is 28 rows, 29 mid-scroll—. So a row
    /// coming into view is one upload to a place that depends only on its
    /// number, whichever way the layer scrolls and whatever was there.
    pub fed: Vec<usize>,
    /// The palettes it draws with, from `first_palette` on, sixteen colours
    /// each; entry 0 of each is never drawn and goes black.
    pub palettes: Vec<Vec<Color>>,
    /// The canvas as colour-memory entries, a byte a pixel row by row —0
    /// where nothing is drawn—, and each entry's colour: what a mode 7
    /// texture is cut from. See [`crate::mode7`].
    pub pixels: Vec<u8>,
    pub colors: Vec<Color>,
    /// The point of the console's screen a zoom shrinks the picture
    /// towards: the picture's centre where it was drawn, as RM2k zooms it;
    /// for a cropped one, the screen's —the picture is wider than what is
    /// seen of it, and its own centre falls off the screen's—.
    pub center: (i64, i64),
}

/// `picture` —as RM2k draws it, at its size— centred at `(cx, cy)` of
/// RM2k's screen, drawn over `panorama` from the screen's corner, as RM2k
/// shows the two on a map of one screen: one picture the size of RM2k's
/// screen, and the centre to draw it at, the screen's. A panorama smaller
/// than the screen leaves the rest transparent, as a picture's holes.
pub fn over_panorama(
    picture: &Picture,
    panorama: &Picture,
    cx: i64,
    cy: i64,
    rm_screen: (i64, i64),
) -> (Picture, i64, i64) {
    let (width, height) = rm_screen;
    let mut canvas = Picture::transparent(width as usize, height as usize);
    canvas.blit(0, 0, panorama, 0, 0, width, height);
    let (w, h) = (picture.width as i64, picture.height as i64);
    canvas.blit(
        cx - w.div_euclid(2),
        cy - h.div_euclid(2),
        picture,
        0,
        0,
        w,
        h,
    );
    (canvas, width / 2, height / 2)
}

/// The rows of cells a fed layer's tilemap and tiles go round in, and the
/// tiles each row owns: the cells in a row.
pub const FED_ROWS: usize = 32;
pub const FED_ROW_TILES: usize = 32;

/// The first tile of row `row` of a fed layer's canvas: see
/// [`Background::fed`].
pub fn fed_first(row: usize) -> usize {
    row % FED_ROWS * FED_ROW_TILES
}

/// `picture` —as RM2k draws it— centred at `(cx, cy)` of RM2k's screen at
/// `zoom` percent, as a layer that fits `room`; `None` if not even cut to
/// the screen do its tiles fit. With `crop`, the console's screen cut out
/// of it from that pixel instead, unscaled; with `for_console`, the
/// picture unscaled where its centre lands —see [`crate::show_picture`]—.
#[allow(clippy::too_many_arguments)]
pub fn convert(
    picture: &Picture,
    cx: i64,
    cy: i64,
    screens: Screens,
    zoom: i64,
    crop: Option<(i64, i64)>,
    for_console: bool,
    room: Room,
) -> crate::Result<Option<Background>> {
    if !(1..=ZOOM_MAX).contains(&zoom) {
        return Err(crate::Bad::new(format!(
            "a picture at {zoom}% zoom: the console draws from 1 to {ZOOM_MAX}%"
        )));
    }
    let (width, height) = (screens.console.0, screens.console.1);
    // The picture's rectangle on the console's screen, and the part of it
    // drawn: all of it but for one enlarged, see below.
    let ((x, y, w, h), part, drawn) = match crop {
        Some((left, top)) => {
            // The crop is in the file's pixels: at another zoom they would
            // be somewhere else, and nothing asks for it.
            if zoom != 100 {
                return Err(crate::Bad::new(format!(
                    "a picture cropped from ({left}, {top}) at {zoom}% zoom: a crop is of the picture as it is"
                )));
            }
            let (pw, ph) = (picture.width as i64, picture.height as i64);
            if left < 0 || top < 0 || left + width > pw || top + height > ph {
                return Err(crate::Bad::new(format!(
                    "the console's {width}x{height} screen from ({left}, {top}) goes past the {pw}x{ph} picture"
                )));
            }
            let rect = (-left, -top, pw, ph);
            (rect, rect, picture.clone())
        }
        None if for_console => {
            if zoom != 100 {
                return Err(crate::Bad::new(format!(
                    "a picture drawn for the console at {zoom}% zoom: zooming it would scale it"
                )));
            }
            let (pw, ph) = (picture.width as i64, picture.height as i64);
            let rect = screens.place_unscaled(pw, ph, cx, cy);
            (rect, rect, picture.clone())
        }
        None => {
            let (zw, zh) = (
                zoomed(picture.width as i64, zoom),
                zoomed(picture.height as i64, zoom),
            );
            let (x, y, w, h) = screens.place(zw, zh, cx, cy);
            // Under a pixel on the console's screen it draws nothing, as
            // RM2k draws nothing of what it shrinks to nothing: a
            // transparent pixel, as in `show_picture::convert_shown`.
            if w <= 0 || h <= 0 {
                ((x, y, 1, 1), (x, y, 1, 1), Picture::transparent(1, 1))
            } else if zoom > 100 {
                // Enlarged, only what a canvas can hold of it is drawn:
                // the screen's width, and as many rows as the room above
                // and below it. A picture that reaches past those does not
                // fit whole, and is cut to the screen below anyway.
                let reach = (room.rows * CELL) as i64;
                let (x0, x1) = (x.max(0), (x + w).min(width));
                let (y0, y1) = (y.max(-reach), (y + h).min(height + reach));
                let window = (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0));
                let part = enlarge::on_screen(picture, zoom, cx, cy, screens, window);
                ((x, y, w, h), window, part)
            } else {
                let rect = (x, y, w, h);
                (rect, rect, scaled_rgba(picture, w as usize, h as usize))
            }
        }
    };
    let pixels: Vec<Option<Color>> = drawn
        .rgba
        .chunks_exact(4)
        .map(|p| (p[3] >= 128).then(|| to_15_bits(p[0], p[1], p[2])))
        .collect();
    let screen = (0, height);
    // A cropped one is the screen: what hangs past it is what the crop
    // leaves out.
    let (px, py, pw, ph) = part;
    let whole = match crop {
        Some(_) => screen,
        None => (
            py.min(0).div_euclid(CELL as i64) * CELL as i64,
            (py + ph).max(height),
        ),
    };
    // Whole in the layer; whole and fed, if the console can; cut to the
    // screen.
    let mut tried = Vec::new();
    for ((top, bottom), fed) in [(whole, false), (whole, room.fed), (screen, false)] {
        if tried.contains(&(top, bottom, fed)) {
            continue;
        }
        tried.push((top, bottom, fed));
        let rows = ((bottom - top) as usize).div_ceil(CELL);
        if rows > room.rows && !fed {
            continue;
        }
        let canvas = Canvas {
            width: width as usize,
            height: rows * CELL,
            top,
        };
        let drawn = canvas.draw(&pixels, px, py, pw as usize, ph as usize);
        if let Some(mut layer) = layer(&canvas, &drawn, room, fed)? {
            layer.wider = x < 0 || x + w > width;
            layer.center = match crop {
                Some(_) => (width / 2, height / 2),
                None => (x + w / 2, y + h / 2),
            };
            return Ok(Some(layer));
        }
    }
    Ok(None)
}

/// What the cells are cut from: its size in pixels, and where it starts on
/// the screen.
pub(crate) struct Canvas {
    pub width: usize,
    pub height: usize,
    pub top: i64,
}

impl Canvas {
    /// The picture's pixels, `w` x `h` with their corner at `(x, y)` of the
    /// screen, on the canvas: `None` where it draws nothing.
    fn draw(
        &self,
        pixels: &[Option<Color>],
        x: i64,
        y: i64,
        w: usize,
        h: usize,
    ) -> Vec<Option<Color>> {
        let mut out = vec![None; self.width * self.height];
        for row in 0..self.height {
            let py = row as i64 + self.top - y;
            if !(0..h as i64).contains(&py) {
                continue;
            }
            for column in 0..self.width {
                let px = column as i64 - x;
                if (0..w as i64).contains(&px) {
                    out[row * self.width + column] = pixels[py as usize * w + px as usize];
                }
            }
        }
        out
    }

    /// The colours of each cell, row by row.
    fn cells(&self, pixels: &[Option<Color>]) -> Vec<Colors> {
        let mut out = Vec::new();
        for cy in 0..self.height / CELL {
            for cx in 0..self.width / CELL {
                let mut set = BTreeSet::new();
                for y in 0..CELL {
                    for x in 0..CELL {
                        if let Some(c) = pixels[(cy * CELL + y) * self.width + cx * CELL + x] {
                            set.insert(c);
                        }
                    }
                }
                out.push(set);
            }
        }
        out
    }
}

/// The canvas as tiles, or `None` if they are more than `room` holds. With
/// `fed`, as a layer fed row by row, which any canvas fits: see
/// [`Background::fed`].
pub(crate) fn layer(
    canvas: &Canvas,
    drawn: &[Option<Color>],
    room: Room,
    fed: bool,
) -> crate::Result<Option<Background>> {
    let opaque: Vec<Color> = drawn.iter().flatten().copied().collect();
    let totals = counts(&opaque);
    let cells = canvas.cells(drawn);
    let reduced = reduce_colors_by(&totals, &cells, room.palettes, USABLE_COLORS, room.distance)?;
    let palettes: Vec<Vec<Color>> = reduced
        .palettes
        .into_iter()
        .map(|p| p.into_iter().collect())
        .collect();

    // Each cell uses the palette Adeleine chose for its group, and each
    // colour uses that cell's local mapping.
    let columns = canvas.width / CELL;
    let mut indices = vec![0u8; drawn.len()];
    for (k, (set, decided)) in cells.iter().zip(&reduced.tiles).enumerate() {
        let Some(p) = decided.palette else {
            continue;
        };
        let mapping: HashMap<Color, Color> = set
            .iter()
            .copied()
            .zip(decided.mapping.iter().copied())
            .collect();
        let entry = (room.first_palette + p) * 16;
        let (cx, cy) = (k % columns, k / columns);
        for y in 0..CELL {
            for x in 0..CELL {
                let at = (cy * CELL + y) * canvas.width + cx * CELL + x;
                if let Some(c) = drawn[at] {
                    let target = mapping[&c];
                    let i = palettes[p]
                        .iter()
                        .position(|q| *q == target)
                        .expect("in its palette");
                    indices[at] = (entry + 1 + i) as u8;
                }
            }
        }
    }
    let mut colors: Vec<Option<voodoo::Rgb15>> = vec![Some((0, 0, 0)); voodoo::ENTRIES];
    for (p, pal) in palettes.iter().enumerate() {
        for (i, c) in pal.iter().enumerate() {
            colors[(room.first_palette + p) * 16 + 1 + i] = Some((c[0], c[1], c[2]));
        }
    }
    let indexed = voodoo::Picture {
        width: canvas.width,
        height: canvas.height,
        pixels: indices,
        colors,
    };
    let (tiles, tile_count, tilemap, rows_tiles) = if fed {
        let rows = fed_rows(&indexed)?;
        let count = rows.iter().map(|r| r.0.len() / 32).sum();
        (
            rows.iter().flat_map(|r| r.0.iter().copied()).collect(),
            count,
            rows.iter().flat_map(|r| r.1.iter().copied()).collect(),
            rows.iter().map(|r| r.0.len() / 32).collect(),
        )
    } else {
        let options = voodoo::Options {
            max_tiles: room.tiles,
            ..voodoo::Options::at(4)
        };
        let Ok(cut) = voodoo::convert(&indexed, &[], &options) else {
            return Ok(None);
        };
        (
            cut.tiles,
            cut.report.tiles,
            cut.tilemap.into_iter().flatten().collect(),
            Vec::new(),
        )
    };
    let mut out_palettes = Vec::new();
    for pal in &palettes {
        let mut sixteen = vec![[0, 0, 0]];
        sixteen.extend(pal.iter().copied());
        sixteen.resize(16, [0, 0, 0]);
        out_palettes.push(sixteen);
    }
    let colors = indexed
        .colors
        .iter()
        .map(|c| c.map_or([0, 0, 0], |(r, g, b)| [r, g, b]))
        .collect();
    Ok(Some(Background {
        top: canvas.top,
        rows: canvas.height / CELL,
        columns,
        wider: false,
        tile_count,
        tiles,
        tilemap,
        fed: rows_tiles,
        palettes: out_palettes,
        pixels: indexed.pixels,
        colors,
        center: (0, 0),
    }))
}

/// Each row of cells of `indexed` on its own, for a fed layer: its tiles
/// —the distinct ones of its cells, the mirrored ones reused, and no blank
/// one unless a cell of it is— and its tilemap entries, which name them
/// from the row's first.
fn fed_rows(indexed: &voodoo::Picture) -> crate::Result<Vec<(Vec<u8>, Vec<u16>)>> {
    let options = voodoo::Options {
        max_tiles: FED_ROW_TILES,
        blank_tile: false,
        ..voodoo::Options::at(4)
    };
    let stride = indexed.width * CELL;
    let mut rows = Vec::new();
    for (row, pixels) in indexed.pixels.chunks(stride).enumerate() {
        let one = voodoo::Picture {
            width: indexed.width,
            height: CELL,
            pixels: pixels.to_vec(),
            colors: indexed.colors.clone(),
        };
        let cut = voodoo::convert(&one, &[], &options)
            .map_err(|e| crate::Bad::new(format!("row {row} of a fed layer: {e}")))?;
        let first = fed_first(row) as u16;
        let entries = cut.tilemap.into_iter().flatten().map(|e| e + first);
        rows.push((cut.tiles, entries.collect()));
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: Screens = Screens {
        rm: (320, 240),
        console: (256, 224),
    };

    const ROOM: Room = Room {
        palettes: 7,
        first_palette: 1,
        tiles: 1024,
        rows: 64,
        distance: adeleine::luma_distance,
        fed: false,
    };

    /// A `width` x `height` picture of stripes in `colors` greys, a column
    /// each: every cell draws with eight of them.
    fn stripes(width: usize, height: usize, colors: usize) -> Picture {
        let mut p = Picture::transparent(width, height);
        for (i, px) in p.rgba.chunks_mut(4).enumerate() {
            let v = ((i % width) % colors * 255 / colors) as u8;
            px.copy_from_slice(&[v, v, v, 255]);
        }
        p
    }

    /// Drawn for the console, the layer keeps the picture's pixels: an 88x56
    /// at RM2k's (160, 120) from the console's (84, 84), each column of
    /// stripes where it was.
    #[test]
    fn drawn_for_the_console_the_layer_is_not_scaled() {
        let picture = stripes(88, 56, 4);
        let layer = convert(&picture, 160, 120, SCREENS, 100, None, true, ROOM)
            .unwrap()
            .unwrap();
        assert_eq!(layer.center, (84 + 44, 84 + 28));
        let colour = |x: usize, y: usize| layer.pixels[y * 256 + x];
        assert_eq!(colour(83, 100), 0, "left of the picture, nothing");
        for x in 0..88 {
            assert_eq!(
                colour(84 + x, 84),
                colour(84 + x % 4, 84 + 55),
                "column {x}"
            );
        }
        assert_ne!(colour(84, 84), colour(85, 84));
        assert!(convert(&picture, 160, 120, SCREENS, 50, None, true, ROOM).is_err());
    }

    /// Over a panorama, the picture's holes show it and the rest of the
    /// screen too: one opaque picture of the screen's size, centred on it.
    #[test]
    fn over_a_panorama_the_holes_show_it() {
        let panorama = Picture::filled(320, 240, [10, 20, 30, 255]);
        let mut picture = Picture::transparent(40, 20);
        picture.rgba[..4].copy_from_slice(&[200, 0, 0, 255]);
        let (drawn, x, y) = over_panorama(&picture, &panorama, 100, 50, (320, 240));
        assert_eq!((drawn.width, drawn.height, x, y), (320, 240, 160, 120));
        // The picture's corner, (80, 40), is its one drawn pixel.
        assert_eq!(drawn.get(80, 40), [200, 0, 0, 255]);
        assert_eq!(drawn.get(81, 40), [10, 20, 30, 255], "a hole");
        assert_eq!(drawn.get(0, 0), [10, 20, 30, 255], "outside it");
        // A panorama smaller than the screen leaves the rest as holes.
        let small = Picture::filled(100, 100, [10, 20, 30, 255]);
        let (drawn, _, _) = over_panorama(&picture, &small, 100, 50, (320, 240));
        assert_eq!(drawn.get(200, 200)[3], 0);
    }

    #[test]
    fn a_picture_inside_the_screen_leaves_the_rest_blank() {
        // 80x60 of RM2k's, in the middle: 64x56 of the console's, from
        // (96, 84).
        let layer = convert(
            &stripes(80, 60, 4),
            160,
            120,
            SCREENS,
            100,
            None,
            false,
            ROOM,
        )
        .unwrap()
        .unwrap();
        assert_eq!((layer.top, layer.rows, layer.columns), (0, 28, 32));
        assert!(!layer.wider);
        assert_eq!(layer.tilemap.len(), 28 * 32);
        assert_eq!(layer.tilemap[0], 0, "the corner is blank: tile 0");
        let drawn = layer.tilemap[(84 / 8 + 1) * 32 + 96 / 8 + 1];
        assert_ne!(drawn & 0x3FF, 0);
        assert_eq!(drawn >> 10 & 7, 1, "in the first palette it was given");
        assert_eq!(layer.palettes.len(), 1);
        assert_eq!(layer.palettes[0][0], [0, 0, 0], "entry 0 is never drawn");
    }

    /// Zoomed under a pixel of the console's screen —a 458x60 at 1% is 5x1
    /// of RM2k's, 4x0 of the console's— it draws nothing, as RM2k: a
    /// blank layer, not an error.
    #[test]
    fn zoomed_under_a_pixel_it_draws_nothing() {
        let layer = convert(
            &stripes(458, 60, 4),
            160,
            150,
            SCREENS,
            1,
            None,
            false,
            ROOM,
        )
        .unwrap()
        .unwrap();
        assert!(layer.tilemap.iter().all(|&t| t & 0x3FF == 0));
        assert!(layer.pixels.iter().all(|&p| p == 0));
    }

    #[test]
    fn a_taller_picture_keeps_what_hangs_past_the_screen() {
        // 320x300 centred at (160, 150): its rows go past the bottom, and a
        // `MovePicture` can bring them up.
        let layer = convert(
            &stripes(320, 300, 2),
            160,
            150,
            SCREENS,
            100,
            None,
            false,
            ROOM,
        )
        .unwrap()
        .unwrap();
        assert_eq!(layer.top, 0);
        assert_eq!(layer.rows, 35, "280 of the console's lines");
        assert!(!layer.wider);
    }

    /// A `width` x `height` picture that goes from black at the top to white
    /// at the bottom: every row of cells is a tile of its own.
    fn ramp(width: usize, height: usize) -> Picture {
        let mut p = Picture::transparent(width, height);
        for (i, px) in p.rgba.chunks_mut(4).enumerate() {
            let v = (i / width * 255 / height) as u8;
            px.copy_from_slice(&[v, v, v, 255]);
        }
        p
    }

    #[test]
    fn one_whose_tiles_do_not_fit_whole_is_cut_to_the_screen() {
        // 400 of RM2k's lines are 373 of the console's, 47 rows of cells
        // and 47 tiles: they do not fit in 40, and the screen's 28 do.
        let room = Room { tiles: 40, ..ROOM };
        let layer = convert(&ramp(400, 400), 160, 120, SCREENS, 100, None, false, room)
            .unwrap()
            .unwrap();
        assert_eq!((layer.top, layer.rows), (0, 28));
        assert!(layer.wider, "400 of RM2k's pixels go past both sides");
        // And in ten, not even the screen.
        let room = Room { tiles: 10, ..ROOM };
        assert!(
            convert(&ramp(400, 400), 160, 120, SCREENS, 100, None, false, room)
                .unwrap()
                .is_none()
        );
    }

    /// A picture a move scrolls, too tall for the layer's rows: with the
    /// room's leave it is kept whole and fed row by row, each row with its
    /// own tiles named from the 32 it owns; without, it is cut to the
    /// screen as before.
    #[test]
    fn one_too_tall_is_fed_row_by_row_if_the_console_can() {
        // 900 of RM2k's lines from just below the screen: 840 of the
        // console's from line 224, a canvas of 28 + 105 rows.
        let picture = ramp(320, 900);
        let cut = convert(&picture, 160, 690, SCREENS, 100, None, false, ROOM)
            .unwrap()
            .unwrap();
        assert_eq!((cut.top, cut.rows), (0, 28));
        assert!(cut.fed.is_empty());
        assert!(cut.tilemap.iter().all(|&e| e & 0x3FF == 0), "and empty");
        let room = Room { fed: true, ..ROOM };
        let fed = convert(&picture, 160, 690, SCREENS, 100, None, false, room)
            .unwrap()
            .unwrap();
        assert_eq!((fed.top, fed.rows), (0, 133));
        assert_eq!(fed.fed.len(), 133);
        assert_eq!(fed.tiles.len(), 32 * fed.fed.iter().sum::<usize>());
        assert_eq!(fed.tile_count, fed.fed.iter().sum::<usize>());
        // Every row of the ramp is one grey from side to side: one tile.
        assert!(fed.fed.iter().all(|&n| n == 1));
        for (row, entries) in fed.tilemap.chunks(32).enumerate() {
            let first = fed_first(row) as u16;
            assert!(
                entries.iter().all(|&e| e & 0x3FF == first),
                "row {row} names its own first tile"
            );
        }
        assert_eq!(fed_first(33), 32, "33 rows down, the second row's again");
        // The screen's rows, above the picture, are blank; the ones it is
        // in are not.
        assert!(fed.tiles[..28 * 32].iter().all(|&b| b == 0));
        assert!(fed.tiles[30 * 32..31 * 32].iter().any(|&b| b != 0));
        // One that fits the layer whole is not fed, whatever the room says.
        let short = convert(&ramp(320, 300), 160, 150, SCREENS, 100, None, false, room)
            .unwrap()
            .unwrap();
        assert!(short.fed.is_empty());
        assert_eq!(short.rows, 35);
    }

    /// A row whose 32 cells are all different and none blank brings 32
    /// tiles, and no blank one with them.
    #[test]
    fn a_fed_row_brings_at_most_the_tiles_of_its_cells() {
        // Noise: every cell its own.
        let mut p = Picture::transparent(320, 900);
        let mut seed = 12345u32;
        for px in p.rgba.chunks_mut(4) {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let v = (seed >> 24) as u8 & 0xF8;
            px.copy_from_slice(&[v, v, v, 255]);
        }
        let room = Room { fed: true, ..ROOM };
        let fed = convert(&p, 160, 690, SCREENS, 100, None, false, room)
            .unwrap()
            .unwrap();
        assert_eq!(fed.fed[40], 32);
        assert!(fed.fed.iter().all(|&n| (1..=32).contains(&n)));
    }

    /// Enlarged, the layer is what RM2k's screen shows of the picture: at
    /// 1000 % a 548x277 is 5480x2770 of RM2k's pixels, and only the screen
    /// of it is drawn, cut to it since it hangs far past every edge; its
    /// centre is still the picture's, and it is wider than the screen.
    #[test]
    fn enlarged_only_what_the_screen_shows_is_drawn() {
        let picture = stripes(548, 277, 4);
        let layer = convert(&picture, 160, 180, SCREENS, 1000, None, false, ROOM)
            .unwrap()
            .unwrap();
        assert_eq!((layer.top, layer.rows), (0, 28));
        assert!(layer.wider);
        // The centre: RM2k's (160, 180) on the console's screen, about.
        assert_eq!(layer.center, (128, 167));
        // Each stripe of the file is ten of RM2k's columns, eight of the
        // console's: a column of the screen is one grey from top to bottom.
        let column = |x: usize| {
            (0..224)
                .map(|y| layer.pixels[y * 256 + x])
                .collect::<Vec<_>>()
        };
        for x in [4, 100, 250] {
            let c = column(x);
            assert!(c.iter().all(|&v| v == c[0] && v != 0), "column {x}");
        }
    }

    /// At 200 % a picture that fits the canvas whole is drawn whole, above
    /// and below the screen, as the one at 100 % is.
    #[test]
    fn enlarged_and_hanging_it_is_kept_whole_if_it_fits() {
        let layer = convert(&ramp(100, 140), 160, 120, SCREENS, 200, None, false, ROOM)
            .unwrap()
            .unwrap();
        // 280 of RM2k's rows from -20 are the console's -19 to 242: from
        // the row of cells at -24 to the one that ends at 248.
        assert_eq!((layer.top, layer.rows), (-24, 34));
        assert!(!layer.wider, "200 of RM2k's columns fit its 320");
    }

    #[test]
    fn a_cropped_picture_is_the_screen_cut_out_of_it_unscaled() {
        // RM2k's screen, transparent but for one 8x8 square at (24, 24):
        // cut from (8, 16), it is the cell at (16, 8) of the screen, and
        // nothing else is drawn. Scaled, it would not even be whole cells.
        let mut p = Picture::transparent(320, 240);
        for y in 24..32 {
            for x in 24..32 {
                let at = (y * 320 + x) * 4;
                p.rgba[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let layer = convert(&p, 160, 120, SCREENS, 100, Some((8, 16)), false, ROOM)
            .unwrap()
            .unwrap();
        assert_eq!((layer.top, layer.rows, layer.columns), (0, 28, 32));
        assert!(layer.wider, "what is cut off at the sides is the picture's");
        let drawn: Vec<usize> = (0..layer.tilemap.len())
            .filter(|&k| layer.tilemap[k] & 0x3FF != 0)
            .collect();
        assert_eq!(drawn, [32 + 2], "only the cell at (16, 8)");
        assert_eq!(layer.tile_count, 2, "the blank tile and the square");
        // Wherever the `ShowPicture` puts it, the crop is the same.
        let elsewhere = convert(&p, 40, 200, SCREENS, 100, Some((8, 16)), false, ROOM)
            .unwrap()
            .unwrap();
        assert_eq!(elsewhere.tilemap, layer.tilemap);
    }

    #[test]
    fn a_crop_has_to_fit_the_picture_and_be_at_its_size() {
        let p = stripes(320, 240, 2);
        let past = convert(&p, 160, 120, SCREENS, 100, Some((65, 0)), false, ROOM);
        assert!(past.is_err(), "256 from 65 goes past 320");
        let zoomed = convert(&p, 160, 120, SCREENS, 50, Some((0, 0)), false, ROOM);
        assert!(zoomed.is_err(), "a crop is of the file's pixels");
        assert!(convert(&p, 160, 120, SCREENS, 100, Some((64, 16)), false, ROOM).is_ok());
    }
}
