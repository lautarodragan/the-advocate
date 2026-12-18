//! The name screen, `Scene_Name`: the face's window, the name's and the
//! keyboard's, with the letters page, for a cartridge whose game opens it.
//! RM2k's three windows take 256x224 of its 320x240, the console's screen
//! exactly, so they go at their size, edge to edge.
//!
//! The windows and the cursors go on BG1 at 8bpp, like the shop's, and the
//! letters on BG2, which the runtime writes: `name_screen.s`. **No face and
//! no page of symbols**, taro's, 2026-12-18: no game asked for either. The
//! face's window is there, empty, and each can be added without moving the
//! rest.
//!
//! RM2k's runtimes do not agree on the keyboard. This one's letters are
//! Ib's and easyrpg's, the capitals beside the small ones; the places and
//! the buttons, every one's. See the research "The name screen" in the book.

use crate::answer::{NameBar, NameScreen};
use crate::borders::{borders, Screen};
use crate::cells::{self, CELL, COLS, WIDTH};
use crate::fail::{Bad, Result};
use crate::game::{Game, Skin};
use crate::layout::*;

/// What the button that ends says: RM2k's runtimes have it in their code,
/// and no game can change it.
pub const DONE: &str = "<Done>";

/// Where the button's text starts, in cells: RM2k's, or as far left as a
/// font that spaces its letters needs for it to stay inside the window.
pub fn done_col(game: &Game) -> usize {
    let width = game.font.width(DONE);
    let inside = WIDTH - CELL;
    NM_DONE_COL.min(inside.saturating_sub(width + SCR_TEXT_X) / CELL)
}

/// The character each place of the keyboard types, row by row: a place
/// with nothing on it types a space, as in RM2k, and the last two, under
/// the button, are zero.
pub fn keys() -> Vec<u8> {
    let mut out = vec![b' '; NM_ROWS * NM_COLUMNS];
    for k in 0..26u8 {
        let (row, col) = (k as usize / 5, k as usize % 5);
        out[row * NM_COLUMNS + col] = b'A' + k;
        out[row * NM_COLUMNS + col + 5] = b'a' + k;
    }
    for k in 0..10u8 {
        out[NM_DIGITS_ROW * NM_COLUMNS + k as usize] = b'0' + k;
    }
    let last = out.len() - NM_DONE_PLACES;
    out[last..].fill(0);
    out
}

/// Each cursor, `(x, row, width)`, with `row` the first of the two cell rows
/// it takes: one per place of the keyboard, in their order, and then one
/// per letter of the name.
pub fn cursors(game: &Game) -> Vec<(usize, usize, usize)> {
    let places = NM_ROWS * NM_COLUMNS;
    let keys = (0..places).map(|k| {
        let row = NM_KEYS_ROW + 2 * (k / NM_COLUMNS);
        if k >= places - NM_DONE_PLACES {
            let x = done_col(game) * CELL - NM_CURSOR_MARGIN;
            (x, row, game.font.width(DONE) + 2 * NM_CURSOR_MARGIN)
        } else {
            let x = NM_KEY_COLS[k % NM_COLUMNS] * CELL - NM_CURSOR_MARGIN;
            (x, row, NM_KEY_CURSOR)
        }
    });
    let letters = (0..NM_LETTERS).map(|k| {
        let x = NM_NAME_X + k * NM_NAME_DX;
        (
            x - (NM_NAME_DX - CELL) / 2 - SCR_TEXT_X,
            NM_NAME_ROW,
            NM_NAME_DX,
        )
    });
    keys.chain(letters).collect()
}

/// The windows, and each cursor over them, as `borders` cuts them.
pub fn layers(game: &Game, skin: &Skin) -> Screen {
    let draw = |cursor: Option<(usize, usize, usize)>| {
        let mut out = cells::layer();
        for (x, y, width, height) in NM_WINDOWS {
            cells::paste(&mut out, &skin.window(width, height), x as i64, y as i64);
        }
        if let Some((x, row, width)) = cursor {
            let bar = skin.cursor(width, 2 * CELL);
            cells::paste(&mut out, &bar, x as i64, (row * CELL) as i64);
        }
        skin.redraw(&mut out);
        out
    };
    Screen {
        background: draw(None),
        bars: cursors(game)
            .into_iter()
            .map(|c| (draw(Some(c)), c.1, 2))
            .collect(),
    }
}

/// The screen as the cartridge carries it, drawn with `skin`, whose windows
/// fit the bank.
///
/// Of each cursor, only the cells it touches: over a flat background they
/// are the same wherever it is on the keyboard, and over a gradient the
/// same all along a row, so the ones that are the same go once.
pub fn name_screen(game: &Game, skin: &Skin) -> Result<NameScreen> {
    let cut = borders(&[layers(game, skin)], 0, ITEM_BORDER_CGRAM, 256)?;
    let [(map, bars)] = &cut.maps[..] else {
        return Err(Bad::new("the name screen is not one screen"));
    };
    let mut patches: Vec<u16> = Vec::new();
    let mut places = Vec::new();
    for ((x, row, width), bar) in cursors(game).into_iter().zip(bars) {
        let (first, end) = (x / CELL, (x + width).div_ceil(CELL));
        let cells: Vec<u16> = (0..2)
            .flat_map(|r| bar[r * COLS + first..r * COLS + end].iter().copied())
            .collect();
        let at = patches
            .windows(cells.len())
            .position(|w| *w == cells[..])
            .unwrap_or_else(|| {
                patches.extend(&cells);
                patches.len() - cells.len()
            });
        places.push(NameBar {
            cell: row * COLS + first,
            width: end - first,
            patch: at,
        });
    }
    Ok(NameScreen {
        tiles: cut.tiles,
        colors: cut.colors,
        map: map.clone(),
        bars: places,
        patches,
        keys: keys(),
        done: DONE.to_string(),
        done_col: done_col(game),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every letter and digit once, capitals on the left half and small
    /// ones on the right, spaces where there is nothing, and the button.
    #[test]
    fn the_keyboard_is_ib_s() {
        let keys = keys();
        let rows: Vec<String> = keys
            .chunks(NM_COLUMNS)
            .map(|r| {
                r.iter()
                    .map(|&c| if c == 0 { '*' } else { c as char })
                    .collect()
            })
            .collect();
        assert_eq!(
            rows,
            [
                "ABCDEabcde",
                "FGHIJfghij",
                "KLMNOklmno",
                "PQRSTpqrst",
                "UVWXYuvwxy",
                "Z    z    ",
                "0123456789",
                "          ",
                "        **",
            ]
        );
    }
}
