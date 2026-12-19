//! The battle's windows: RM2k's, with the System's frame and its bar, in
//! the band below the scene and in the description's band on top. Where
//! each window and each bar goes is `rm2k-snes-battle`'s —`screen.rs`—, and
//! this draws them and turns them into what the cartridge stores.
//!
//! They go on BG1 at 8bpp, the scene's layer: the cells the scene does not
//! take, in its own tilemap. So, like the item screens' windows —see
//! `borders`—, a pixel is its colour-memory entry and there are no
//! palettes to split; the colours go from [`BATTLE_WINDOW_CGRAM`], which is
//! the scene's last battler palette —the converter keeps a troop's battlers
//! to the seven before it—, and black is 0. The tiles go where the text
//! layer's pool ended until then, numbered from the scene's base: see
//! [`BATTLE_WINDOW_FIRST`].

use crate::borders::{self, Screen};
use crate::cells::{self, COLS};
use crate::fail::{Bad, Result};
use crate::game::Skin;
use rm2k_render::picture::Picture;
use rm2k_snes_battle::screen::{self as bs, Rect};
use std::collections::HashMap;

/// The windows' first colour-memory entry, and how many they may take.
pub const BATTLE_WINDOW_CGRAM: usize = 240;
pub const BATTLE_WINDOW_COLORS: usize = 16;
/// Their tiles' first number, counted from BG1's base —the scene's, at word
/// $4000—: 768 is word $2000, past the 255 pairs of the battle's text.
pub const BATTLE_WINDOW_FIRST: usize = 768;
/// And how many fit before the scene's tilemap, at word $3800.
pub const BATTLE_WINDOW_TILES_MAX: usize = (0x3800 - 0x2000) / 32;
/// What the two faces of a troop page's message take, in the windows' tiles:
/// thirty-six of 4bpp each. They go after the windows', or, if those leave no
/// room, in the last pairs of the text, as many: see `BA_FACE_PAIRS` in the
/// runtime's `battle_face.s`.
pub const BATTLE_FACES_TILES: usize = 2 * 36 / 2;

/// How many pairs of tiles the battle's text loses to a message's faces, in
/// a game that shows faces —`faced`— and whose windows take `window_tiles`.
pub fn text_pairs_for_faces(window_tiles: usize, faced: bool) -> usize {
    if faced && window_tiles + BATTLE_FACES_TILES > BATTLE_WINDOW_TILES_MAX {
        BATTLE_FACES_TILES
    } else {
        0
    }
}

fn picture(skin: &Skin, windows: &[Rect], bar: Option<Rect>) -> Picture {
    let mut out = cells::layer();
    for &(x, y, w, h) in windows {
        cells::paste(&mut out, &skin.window(w, h), x as i64, y as i64);
    }
    if let Some((x, y, w, h)) = bar {
        cells::paste(&mut out, &skin.cursor(w, h), x as i64, y as i64);
    }
    skin.redraw(&mut out);
    out
}

/// A layout's screen, with its bars of set A and then of set B.
fn layout_screen(skin: &Skin, layout: i64) -> Screen {
    let windows = bs::layout_windows(layout);
    let [a, b] = bs::layout_bars(layout);
    Screen {
        background: picture(skin, &windows, None),
        bars: a
            .iter()
            .chain(b.iter())
            .map(|&r| {
                (
                    picture(skin, &windows, Some(r)),
                    r.1 / cells::CELL,
                    r.3.div_ceil(cells::CELL),
                )
            })
            .collect(),
    }
}

/// The layouts, in the order of their screens in [`layers`].
const LAYOUTS: [i64; 3] = [
    bs::BA_LAYOUT_COMMAND,
    bs::BA_LAYOUT_TARGET,
    bs::BA_LAYOUT_WIDE,
];

/// The battle's screens as `borders` cuts them: each layout's, with its
/// bars, and the description's window last.
pub fn layers(skin: &Skin) -> Vec<Screen> {
    let mut screens: Vec<Screen> = LAYOUTS.iter().map(|&l| layout_screen(skin, l)).collect();
    screens.push(Screen {
        background: picture(skin, &[bs::BA_HELP_WINDOW], None),
        bars: vec![],
    });
    screens
}

/// What the cartridge stores, as JSON for the emission:
///
/// * `tiles` and `colors`, uploaded when the battle starts;
/// * per layout, `band`: its tilemap rows from the band's first, which the
///   console writes over the scene's when the layout changes;
/// * `help`: the description's window, the tilemap rows it takes on top;
/// * per layout and set, each bar **only where it changes**: `[row, col,
///   rows, cols, source]`, `source` the first of its words in `patches`,
///   and a piece equal to another is not repeated.
pub fn battle_windows(skin: &Skin) -> Result<crate::answer::BattleWindows> {
    let layouts = LAYOUTS;
    let screens = layers(skin);
    let made = borders::borders(
        &screens,
        BATTLE_WINDOW_FIRST,
        BATTLE_WINDOW_CGRAM,
        BATTLE_WINDOW_CGRAM + BATTLE_WINDOW_COLORS,
    )?;
    if made.tiles.len() > BATTLE_WINDOW_TILES_MAX {
        return Err(Bad::new(format!(
            "the battle's windows take {} tiles and there is room for {BATTLE_WINDOW_TILES_MAX}",
            made.tiles.len()
        )));
    }
    let band0 = bs::BA_BAND_Y / cells::CELL;
    let band_rows = bs::BA_BAND_HEIGHT / cells::CELL;
    let help_rows = bs::BA_HELP_SCENE_ROWS as usize;
    let rows = |map: &[u16], from: usize, n: usize| map[from * COLS..(from + n) * COLS].to_vec();
    let mut patches: Vec<u16> = Vec::new();
    let mut seen: HashMap<Vec<u16>, usize> = HashMap::new();
    let mut bands = Vec::new();
    let mut bars = Vec::new();
    for (k, &layout) in layouts.iter().enumerate() {
        let (map, with_bar) = &made.maps[k];
        bands.push(rows(map, band0, band_rows));
        let [a, b] = bs::layout_bars(layout);
        let mut sets = vec![Vec::new(), Vec::new()];
        for (i, cursor) in with_bar.iter().enumerate() {
            let (set, rect) = if i < a.len() {
                (0, a[i])
            } else {
                (1, b[i - a.len()])
            };
            let row0 = rect.1 / cells::CELL;
            let n = rect.3.div_ceil(cells::CELL);
            let differs: Vec<(usize, usize)> = (0..n)
                .flat_map(|f| (0..COLS).map(move |c| (f, c)))
                .filter(|&(f, c)| cursor[f * COLS + c] != map[(row0 + f) * COLS + c])
                .collect();
            if differs.is_empty() {
                return Err(Bad::new(format!(
                    "a bar of battle layout {layout} draws nothing"
                )));
            }
            let f0 = differs.iter().map(|d| d.0).min().unwrap();
            let nf = differs.iter().map(|d| d.0).max().unwrap() + 1 - f0;
            let c0 = differs.iter().map(|d| d.1).min().unwrap();
            let nc = differs.iter().map(|d| d.1).max().unwrap() + 1 - c0;
            let piece: Vec<u16> = (0..nf)
                .flat_map(|f| (0..nc).map(move |c| (f, c)))
                .map(|(f, c)| cursor[(f0 + f) * COLS + c0 + c])
                .collect();
            let at = *seen.entry(piece.clone()).or_insert_with(|| {
                patches.extend(&piece);
                patches.len() - piece.len()
            });
            sets[set].push([row0 + f0, c0, nf, nc, at]);
        }
        bars.push(sets);
    }
    let help = rows(&made.maps[layouts.len()].0, 0, help_rows);
    Ok(crate::answer::BattleWindows {
        tiles: made.tiles,
        colors: made.colors,
        first: BATTLE_WINDOW_FIRST,
        cgram: BATTLE_WINDOW_CGRAM,
        band_row: band0,
        band: bands,
        help,
        patches,
        bars,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The faces after the windows', while the two fit in their stretch; in
    /// the text's last pairs if not; and nothing in a game with none.
    #[test]
    fn the_faces_take_the_texts_pairs_only_without_room_by_the_windows() {
        let last = BATTLE_WINDOW_TILES_MAX - BATTLE_FACES_TILES;
        assert_eq!(text_pairs_for_faces(last, true), 0);
        assert_eq!(text_pairs_for_faces(last + 1, true), 36);
        assert_eq!(text_pairs_for_faces(BATTLE_WINDOW_TILES_MAX, false), 0);
    }
}
