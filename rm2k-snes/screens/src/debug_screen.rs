//! The debug screen: RPG_RT's F9 —`Scene_Debug` in a test play—, on START
//! from the map, since the console has no F9. A project asks for it with
//! `[debug] debug_screen`; without it the cartridge carries nothing of
//! this.
//!
//! **What RPG_RT 2000 shows**, measured under Wine: two windows 176 tall,
//! the ranges on the left —ten rows of `S[0001-0010]`— and the list on the
//! right —ten rows of `0001: Name` with `[OFF]` or `[ON]` at its right
//! edge, or a variable's value—. Up and down go round the ten ranges of a
//! page, left and right flip pages of ten, and after the switches' pages
//! come the variables'. The same here, **in the console's 512-wide mode**,
//! mode 5, since 2026-10-20 —taro's: the names did not fit at 256—: the
//! letters are the font's same pixels, each half as wide on screen, so a
//! line holds twice as many. The ranges' window is as wide as its text, and
//! a name is cut only if it does not fit in what is left.
//!
//! **It writes with a font of its own**, `hires-wide`, since 2026-11-01
//! —[`Font::debug_screen`]—, in every game: the game's letters at half
//! width had vertical strokes one pixel of the 512 wide, and on taro's CRT
//! they were "practically unreadable". So the cartridge carries that
//! font's tables apart —its advances, its reach and its glyphs precomposed
//! for the inks—, which only the text layer's 512-wide mode reads; and its
//! Latin-1, the letters the database's names use, after them.
//!
//! What goes to the cartridge: the windows, drawn at 256 wide like every
//! other screen's and **each pixel twice** —BG2 at 2bpp, a 16-pixel cell
//! per tilemap word—, a tilemap and a cursor bar per row of each window;
//! and a piece per page with the names, which the runtime writes by
//! reference, and each range's letters precomposed, which it reads with one
//! seek when the range changes —[`block`]—: see `debug_screen.s` in the
//! runtime.

use crate::borders::Screen;
use crate::cells::{self, Color, Counts, BLACK, CELL, COLS, ROWS, WIDTH};
use crate::fail::{Bad, Result};
use crate::game::{Game, Skin};
use crate::layout::{Rect, SCR_TEXT_X};
use crate::message_window::{font_bytes_with, font_prerender, font_reach_with};
use rm2k_snes_text::font::{self, Font};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use voodoo::pack::Indices;

/// The windows' top: centred, as RPG_RT's are at y = 32 of 240.
pub const DBG_WINDOW_Y: usize = 24;
/// Ten rows a window, and two cell rows a row.
pub const DBG_ROWS: usize = 10;
pub const DBG_WINDOW_H: usize = 16 + 16 * DBG_ROWS;
/// The first row's first cell row.
pub const DBG_ROW0: usize = (DBG_WINDOW_Y + 8) / CELL;
/// How many of the font's pixels a pixel of the 256-wide screen holds: the
/// 512-wide mode's two.
pub const WIDE: usize = 2;
/// The windows' colours: BG2's eight palettes of four at 2bpp, which in
/// mode 5 are the first 32 entries of the colour memory; the first of each
/// is transparent. The text's go after them —see `debug_screen.s`—.
pub const DBG_PALETTES: usize = 8;
pub const DBG_CGRAM: usize = 0;
/// The windows' tiles go from word $7000 of the VRAM up to the tilemaps, at
/// $7800: the rest is the text's, its two halves of 1024 tiles each —see
/// `debug_screen.s`—. 256 tiles at 2bpp.
pub const DBG_TILES_MAX: usize = 256;
/// The longest range's label and the widest number, to measure with.
const RANGE_TEXT: &str = "S[0000-0000]";
const NUMBER_TEXT: &str = "0000:";
const OFF_TEXT: &str = "[OFF]";
/// A variable's widest value: the runtime's are sixteen bits, signed.
const VALUE_TEXT: &str = "-00000";
/// The gap between a name and what follows it, in the font's pixels.
const GAP: usize = 4;
/// The state's page, the screen's last —`debug_switches.s` in the
/// runtime—: its switches and its counts, in its rows' order. The runtime
/// writes them from these, which the emission gives it as
/// `DBG_STATE_NAME_0` on, so the range's block —see [`block`]— has the
/// letters the page shows. The switches are `Settings`' rows and the counts
/// `Info`'s —see [`STATE_LABELS`]—: the first three force the game's state
/// off, the next two turn on what only debugging wants —the enemies' HP in
/// the target window, and the party missed by every attack—, taro's on
/// 2026-12-20; and the last says what Select is, RM2k's Shift or, `[OFF]`,
/// phasing, taro's on 2026-12-23.
pub const STATE_SWITCHES: [&str; 6] = [
    "Tint",
    "Timer",
    "Weather",
    "Enemy HP",
    "Invincible",
    "Select is Shift",
];
pub const STATE_COUNTS: [&str; 2] = ["Range over", "Time over"];
/// And its actions, which go in the ranges' window under [`STATE_LABELS`],
/// one a row: A on one does it at once and leaves the screen, in the
/// runtime's order —`dbg_action`—. `Save now`, the slot screen in save
/// mode whatever the game allows —taro's, on 2026-12-13, so that a bug
/// report carries a `.srm` from where the game forbids saving—; and `Open
/// menu`, RM2k's pause menu whatever `ChangeMainMenuAccess` says —taro's,
/// on 2026-12-14, for the games that bring their own menus—. In the list
/// until 2026-12-14, when the page had no row left for the second. The
/// emission gives them as `DBG_ACTION_NAME_0` on.
pub const STATE_ACTIONS: [&str; 2] = ["Save now", "Open menu"];
/// Its rows carry no number, since 2026-12-13: on the other pages the
/// number is the switch's or the variable's id, and here it would name
/// only the row's place —taro's—. So the names go where the others' numbers
/// do, and the ranges' window reads these words instead of ranges:
/// `Settings`, the switches, and `Info`, the counts and the rows under them
/// —one word, `State`, until 2026-12-20, taro's—. The emission gives them
/// as `DBG_STATE_LABEL_0` on.
pub const STATE_LABELS: [&str; 2] = ["Settings", "Info"];
/// And under them, on the list's last row but one and out of the cursor's
/// reach, the map the hero is on: this, its RM2k id in four digits, `: `
/// and its name in the map tree —taro's, on 2026-12-09—. The runtime writes the
/// label from the emission's `DBG_MAP_LABEL`. See [`maps`].
pub const MAP_LABEL: &str = "Map ";
/// And under it, the list's last row, the cell the hero is on, as RPG
/// Maker's editor numbers it from 0 and as taro quotes an event's place:
/// `Hero at (46, 15)` —taro's, on 2026-12-13—. The label goes in the
/// state's block; the numbers are the runtime's, and their letters go
/// through the cache's ring, as a variable's value does.
pub const HERO_LABEL: &str = "Hero at (";
/// And above it, which build the ROM is —its tools' commit and its game's,
/// see `build_id.s` in the runtime—, and under that the build that wrote
/// the loaded save, when it is another: taro's, on 2026-12-11. The labels
/// go in the state's block; the id's letters, which only the emission
/// knows, go in a block of their own, [`row_block`]. A save's id can be
/// any: its letters go through the cache's ring.
pub const BUILD_LABEL: &str = "Build ";
pub const SAVE_LABEL: &str = "Save ";

/// Where each thing goes, measured with the screen's font: the ranges'
/// window is as wide as its widest label, and the list takes the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// The ranges' window, in cells: its text goes at cell 1.
    pub range_cols: usize,
    /// The list's number, its name and the switch's `[OFF]`, by cell.
    pub number_col: usize,
    pub name_col: usize,
    pub onoff_col: usize,
    /// How many pixels a switch's name and a variable's take at most.
    pub switch_name_px: usize,
    pub variable_name_px: usize,
}

impl Geometry {
    pub fn of(font: &Font) -> Geometry {
        // The cells a text takes from a cell's start: the font's pixels,
        // two to a pixel of the screen.
        let cells = |px: usize| (SCR_TEXT_X + px.div_ceil(WIDE)).div_ceil(CELL);
        // As wide as a range's label, or the state's word or an action if
        // one were wider.
        let widest = [RANGE_TEXT]
            .iter()
            .chain(&STATE_LABELS)
            .chain(&STATE_ACTIONS)
            .map(|text| font.width(text))
            .max()
            .unwrap_or(0);
        let range_cols = 1 + cells(widest) + 1;
        let number_col = range_cols + 1;
        let name_col = number_col + cells(font.width(NUMBER_TEXT) + font.width(" "));
        // The list's last cell is the one before the frame's.
        let last = COLS - 2;
        let onoff_col = last + 1 - cells(font.width(OFF_TEXT));
        // Where things start, in the font's pixels.
        let at = |col: usize| WIDE * (col * CELL + SCR_TEXT_X);
        let name_x = at(name_col);
        let switch_name_px = at(onoff_col).saturating_sub(name_x + GAP);
        let value_x = WIDE * (last + 1) * CELL - font.width(VALUE_TEXT);
        let variable_name_px = value_x.saturating_sub(name_x + GAP);
        Geometry {
            range_cols,
            number_col,
            name_col,
            onoff_col,
            switch_name_px,
            variable_name_px,
        }
    }

    /// The two windows: the ranges and the list.
    pub fn windows(&self) -> [Rect; 2] {
        let split = self.range_cols * CELL;
        [
            (0, DBG_WINDOW_Y, split, DBG_WINDOW_H),
            (split, DBG_WINDOW_Y, WIDTH - split, DBG_WINDOW_H),
        ]
    }

    /// The cursor of `window` —0 the ranges, 1 the list— on row `row`, as
    /// RPG_RT draws it: four pixels in from each side, a row tall.
    fn bar(&self, window: usize, row: usize) -> Rect {
        let (x, _, w, _) = self.windows()[window];
        (x + 4, (DBG_ROW0 + 2 * row) * CELL, w - 8, 2 * CELL)
    }
}

/// The screen's font as the cartridge carries it, glyph by glyph: the
/// console's, then a blank where the text layer's `TL_FIGURE` goes —a letter
/// it draws as a digit's blank, and not from these tables—, then the
/// Latin-1 letters the names use, which the names write from
/// [`LATIN_CODE`] on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glyphs {
    pub letters: Vec<char>,
    pub advances: Vec<u8>,
    pub reach: Vec<u8>,
    /// A table per phase: see `font_prerender`. Painted with the screens'
    /// ink, `items::screens_ink`.
    pub prerender: Vec<Vec<u8>>,
}

/// The byte a name writes its first Latin-1 letter with: the text layer
/// takes a letter as its byte less 32, so this is glyph
/// [`font::CONSOLE_GLYPHS`] + 1, past `TL_FIGURE`'s.
pub const LATIN_CODE: usize = font::FIRST as usize + font::CONSOLE_GLYPHS + 1;

impl Glyphs {
    fn of(font: &Font, letters: Vec<char>) -> Result<Glyphs> {
        if LATIN_CODE + letters.len() > 256 {
            return Err(Bad::new(format!(
                "the debug screen's names use {} Latin-1 letters, and a byte names {}",
                letters.len(),
                256 - LATIN_CODE
            )));
        }
        // The figure's place: a blank, which paints nothing.
        let mut all = vec![' '];
        all.extend(&letters);
        let mut advances = font.console_advances();
        advances.extend(all.iter().map(|&c| font.advance(c) as u8));
        Ok(Glyphs {
            advances,
            reach: font_reach_with(font, &all),
            prerender: font_prerender(&font_bytes_with(font, &all)?),
            letters,
        })
    }

    /// `text`, already in the font's letters, as the bytes the text layer
    /// reads.
    fn encode(&self, text: &str) -> Vec<u8> {
        text.chars()
            .map(|c| match self.letters.iter().position(|&l| l == c) {
                Some(k) => (LATIN_CODE + k) as u8,
                None => c as u8,
            })
            .collect()
    }
}

/// Everything the cartridge carries of the screen.
pub struct Built {
    pub geometry: Geometry,
    pub glyphs: Glyphs,
    /// How many switches and variables the database has: the list shows
    /// them all.
    pub switches: usize,
    pub variables: usize,
    /// A piece per page: its names and its ranges' letters, see [`pages`].
    pub pages: Vec<Vec<u8>>,
    /// How many bytes of each page are its names: what the screen loads
    /// into WRAM when the page changes.
    pub names: Vec<usize>,
    /// The most letter-phases a range's block holds.
    pub block_max: usize,
    /// The state's page's block: see [`STATE_SWITCHES`].
    pub state: Vec<u8>,
    /// The maps' names and their letters: see [`maps`].
    pub maps: Maps,
    /// The windows' tiles, colours and tilemaps.
    pub borders: Wide,
    pub says: Vec<String>,
}

/// The windows as BG2 draws them in mode 5: 2bpp, and **each tilemap word a
/// cell 16 pixels wide**, tiles N and N + 1 side by side, the drawing's
/// pixels each twice. So the windows look as they do at 256 wide, with
/// their colours in BG2's eight palettes of three: a System with more, or
/// with more than three in a cell, loses some —Adeleine's `reduce_colors`
/// decides which—, which taro accepted for this screen. No flips: a
/// mirrored cell is a cell of its own.
#[derive(Debug, Clone)]
pub struct Wide {
    /// The tiles, two per distinct cell —its left half, then its right—:
    /// indices 0 to 3, 0 transparent. The first two are the empty cell's.
    pub tiles: Vec<Indices>,
    /// The colour memory's first 32 entries: eight palettes of four, the
    /// first of each black, which is transparent.
    pub colors: Vec<Color>,
    /// The tilemap, row by row, and per cursor position the cell rows it
    /// takes with the cursor on top.
    pub maps: (Vec<u16>, Vec<Vec<u16>>),
}

/// A cell of a drawing: each pixel's colour, `None` where it is transparent
/// or black —the backdrop's, as in every other screen's windows—.
type Cell = [[Option<Color>; CELL]; CELL];

fn cell_of(picture: &rm2k_render::picture::Picture, col: usize, row: usize) -> Cell {
    let mut out = [[None; CELL]; CELL];
    for (y, line) in out.iter_mut().enumerate() {
        for (x, pixel) in line.iter_mut().enumerate() {
            let (px, py) = (col * CELL + x, row * CELL + y);
            if px >= picture.width || py >= picture.height {
                continue;
            }
            let at = (py * picture.width + px) * 4;
            let p = &picture.rgba[at..at + 4];
            if p[3] != 0 {
                let color = cells::rgb15([p[0], p[1], p[2], p[3]]);
                if color != BLACK {
                    *pixel = Some(color);
                }
            }
        }
    }
    out
}

/// `screen`'s windows for mode 5's BG2. See [`Wide`].
pub fn wide_borders(screen: &Screen) -> Result<Wide> {
    let rows_of = |image: &rm2k_render::picture::Picture, rows: std::ops::Range<usize>| {
        rows.flat_map(|row| (0..COLS).map(move |col| (col, row)))
            .map(|(col, row)| cell_of(image, col, row))
            .collect::<Vec<Cell>>()
    };
    let mut places: Vec<Vec<Cell>> = vec![rows_of(&screen.background, 0..ROWS)];
    for (image, row, rows) in &screen.bars {
        places.push(rows_of(image, *row..*row + *rows));
    }
    // The distinct cells, and every colour with its pixels.
    let mut distinct: Vec<Cell> = Vec::new();
    let mut seen: HashMap<Cell, usize> = HashMap::new();
    let mut counts = Counts::default();
    for cell in places.iter().flatten() {
        if !seen.contains_key(cell) {
            seen.insert(*cell, distinct.len());
            distinct.push(*cell);
        }
        for color in cell.iter().flatten().flatten() {
            counts.add(*color, 1);
        }
    }
    let sets: Vec<adeleine::Colors> = distinct
        .iter()
        .map(|cell| cell.iter().flatten().flatten().copied().collect())
        .collect();
    let reduced = adeleine::reduce_colors(&counts.in_order(), &sets, DBG_PALETTES, 3)?;
    let palettes: Vec<Vec<Color>> = reduced
        .palettes
        .iter()
        .map(|p| p.iter().copied().collect())
        .collect();
    let mut colors = Vec::with_capacity(4 * DBG_PALETTES);
    for p in 0..DBG_PALETTES {
        colors.push(BLACK);
        for i in 0..3 {
            colors.push(
                palettes
                    .get(p)
                    .and_then(|c| c.get(i))
                    .copied()
                    .unwrap_or(BLACK),
            );
        }
    }
    // Each distinct cell as its two tiles, and its tilemap word.
    const BLANK: Indices = [[0; CELL]; CELL];
    let mut tiles: Vec<Indices> = vec![BLANK, BLANK];
    let mut pairs: HashMap<(Indices, Indices), usize> = HashMap::from([((BLANK, BLANK), 0)]);
    let mut words = Vec::with_capacity(distinct.len());
    for ((cell, set), decided) in distinct.iter().zip(&sets).zip(&reduced.tiles) {
        let Some(p) = decided.palette else {
            words.push(0u16);
            continue;
        };
        let mut into: HashMap<Color, u8> = HashMap::new();
        for (from, to) in set.iter().zip(&decided.mapping) {
            let at = palettes[p].iter().position(|c| c == to).ok_or_else(|| {
                Bad::new("the debug screen's windows: a colour fell out of its palette")
            })?;
            into.insert(*from, (at + 1) as u8);
        }
        let (mut left, mut right) = (BLANK, BLANK);
        for (y, line) in cell.iter().enumerate() {
            for (x, pixel) in line.iter().enumerate() {
                let index = pixel.map_or(0, |c| into[&c]);
                let half = if x < CELL / 2 { &mut left } else { &mut right };
                let wx = (x % (CELL / 2)) * 2;
                half[y][wx] = index;
                half[y][wx + 1] = index;
            }
        }
        let at = *pairs.entry((left, right)).or_insert_with(|| {
            tiles.push(left);
            tiles.push(right);
            tiles.len() - 2
        });
        words.push(at as u16 | (p as u16) << 10);
    }
    if tiles.len() > DBG_TILES_MAX {
        return Err(Bad::new(format!(
            "the debug screen's windows take {} tiles and BG2 names {DBG_TILES_MAX}",
            tiles.len()
        )));
    }
    let mut maps = places.iter().map(|cells| {
        cells
            .iter()
            .map(|cell| words[seen[cell]])
            .collect::<Vec<u16>>()
    });
    let background = maps.next().expect("the background is the first");
    Ok(Wide {
        tiles,
        colors,
        maps: (background, maps.collect()),
    })
}

/// The windows without a cursor, or with it on `bar`.
fn picture(
    skin: &Skin,
    geometry: &Geometry,
    bar: Option<(usize, usize)>,
) -> rm2k_render::picture::Picture {
    let mut out = cells::layer();
    for (x, y, w, h) in geometry.windows() {
        cells::paste(&mut out, &skin.window(w, h), x as i64, y as i64);
    }
    if let Some((window, row)) = bar {
        let (x, y, w, h) = geometry.bar(window, row);
        cells::paste(&mut out, &skin.cursor(w, h), x as i64, y as i64);
    }
    out
}

/// What the screen can write of `text`: the letters the font draws, a
/// plain ASCII one for a letter it does not —see `rm2k_snes_text::plain`—,
/// and a '?' for the rest.
fn drawable(font: &Font, text: &str) -> String {
    rm2k_snes_text::plain::plain_text_but(text, |c| font.draws(c))
        .0
        .chars()
        .map(|c| if font.draws(c) { c } else { '?' })
        .collect()
}

/// A name as the screen writes it: in the font's letters and cut to `px`.
fn fitted(font: &Font, name: &str, px: usize) -> String {
    let mut width = 0;
    drawable(font, name)
        .chars()
        .take_while(|&c| {
            width += font.advance(c);
            width <= px
        })
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// How many switches or variables a page has: ten ranges of ten.
pub const PAGE: usize = DBG_ROWS * DBG_ROWS;
/// The `.msu`'s unit: a range's block starts on one, so the screen seeks it
/// by its unit —see `dbg_seek` in the runtime—.
const UNIT: usize = 256;

/// A run of letters as the text layer typesets it: where it starts, in the
/// 512-wide screen's pixels —a cell's `SCR_TEXT_X` on, doubled: see
/// `tl_open` and `tl_letters` in the runtime—, and its letters as the
/// font's glyphs, a byte less 32.
type Run = (usize, Vec<usize>);

fn run_at(col: usize, bytes: &[u8]) -> Run {
    (
        WIDE * (col * CELL + SCR_TEXT_X),
        bytes
            .iter()
            .map(|&b| b as usize - font::FIRST as usize)
            .collect(),
    )
}

/// The letter-phases a run composes, in order: each letter that paints
/// something, at the phase its x puts it —the eight tables of
/// `font_prerender`—.
fn run_keys(glyphs: &Glyphs, run: &Run) -> Vec<(usize, usize)> {
    keys_of(&glyphs.advances, &glyphs.reach, run)
}

/// [`run_keys`] with the font's tables as the answer carries them.
fn keys_of(advances: &[u8], reach: &[u8], (x, letters): &Run) -> Vec<(usize, usize)> {
    let mut x = *x;
    let mut out = Vec::new();
    for &l in letters {
        if reach[l] != 0 {
            out.push((l, x % 8));
        }
        x += advances[l] as usize;
    }
    out
}

/// A range's block: the letter-phases the screen composes when it shows
/// that range —its list's, then those of its page's ranges the list does
/// not use—, each part by how often it is composed, the most first, so a
/// screen that holds fewer keeps the ones that matter. As the `.msu` has
/// it:
///
///   +0      n, a word
///   +2      n words: each letter-phase, (glyph * 8 + phase) * 2, its
///           place in the runtime's `DBG_CINDEX`
///   +2+2n   the n letters precomposed, `FONT_PRE_CHAR` bytes each
///
/// What changes while playing —a variable's value— is not in it: it goes
/// through the screen's cache a letter at a time, as before.
fn block(glyphs: &Glyphs, list: &[Run], ranges: &[Run]) -> (usize, Vec<u8>) {
    let keys = block_keys(glyphs, list, ranges);
    (keys.len(), block_of(glyphs, &keys))
}

/// The letter-phases of [`block`], in its order.
fn block_keys(glyphs: &Glyphs, list: &[Run], ranges: &[Run]) -> Vec<(usize, usize)> {
    let counted = |runs: &[Run]| {
        let mut counts: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for run in runs {
            for key in run_keys(glyphs, run) {
                *counts.entry(key).or_default() += 1;
            }
        }
        let mut keys: Vec<((usize, usize), usize)> = counts.into_iter().collect();
        keys.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        keys.into_iter().map(|(k, _)| k).collect::<Vec<_>>()
    };
    let mut keys = counted(list);
    for key in counted(ranges) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// A block of `keys` as the `.msu` has it: see [`block`].
fn block_of(glyphs: &Glyphs, keys: &[(usize, usize)]) -> Vec<u8> {
    block_with(&glyphs.prerender, keys)
}

/// [`block_of`] with the font's precomposed tables as the answer carries
/// them.
fn block_with(prerender: &[Vec<u8>], keys: &[(usize, usize)]) -> Vec<u8> {
    let size = crate::layout::FONT_PRE_CHAR;
    let mut out = (keys.len() as u16).to_le_bytes().to_vec();
    for &(l, phase) in keys {
        out.extend((((l * 8 + phase) * 2) as u16).to_le_bytes());
    }
    for &(l, phase) in keys {
        out.extend(&prerender[phase][l * size..(l + 1) * size]);
    }
    out
}

/// The letter-phases a block holds, in its order: what [`block_with`]
/// wrote.
fn block_keys_of(block: &[u8]) -> Result<Vec<(usize, usize)>> {
    let word = |at: usize| -> Result<usize> {
        block
            .get(at..at + 2)
            .map(|w| u16::from_le_bytes([w[0], w[1]]) as usize)
            .ok_or_else(|| Bad::new("the debug screen's state block is cut short"))
    };
    (0..word(0)?)
        .map(|k| word(2 + 2 * k).map(|key| (key / 2 / 8, key / 2 % 8)))
        .collect()
}

/// A block of the letter-phases of `row` —ASCII, written from the list's
/// number as `compose` writes its rows— that the state's block of `debug`
/// lacks; and how many it holds. For the build's row, whose id only the
/// emission knows: see [`BUILD_LABEL`]. **A block of its own**, which the
/// emission sends last to the `.msu` and the screen reads after the
/// state's, since 2026-12-12 —taro's, in
/// `a-debug-screen-cartridge-moves-with-the-build-s-id` in the tasks—:
/// appended to the state's, as it went before, two ids of different
/// letters grew that block differently, and with it moved everything after
/// it in the `.msu` and the screen's cache, so no two builds of one program
/// compared equal.
pub fn row_block(debug: &crate::answer::DebugScreen, row: &str) -> Result<(Vec<u8>, usize)> {
    let col = debug.geometry["DBG_NUMBER_COL"]
        .as_u64()
        .ok_or_else(|| Bad::new("the debug screen's geometry has no DBG_NUMBER_COL"))?
        as usize;
    let font = &debug.font;
    block_of_row(
        &debug.state,
        (&font.advances, &font.reach, &font.prerender),
        col,
        row,
    )
}

/// [`row_block`] of a block and a font's tables: its advances, its reach
/// and its precomposed glyphs.
fn block_of_row(
    state: &[u8],
    (advances, reach, prerender): (&[u8], &[u8], &[Vec<u8>]),
    col: usize,
    row: &str,
) -> Result<(Vec<u8>, usize)> {
    if !row.bytes().all(|b| (font::FIRST as u8..0x7F).contains(&b)) {
        return Err(Bad::new(format!(
            "the debug screen's row {row:?} is not the console's letters"
        )));
    }
    let had = block_keys_of(state)?;
    let mut keys = Vec::new();
    for key in keys_of(advances, reach, &run_at(col, row.as_bytes())) {
        if !had.contains(&key) && !keys.contains(&key) {
            keys.push(key);
        }
    }
    Ok((block_with(prerender, &keys), keys.len()))
}

/// A piece per page of [`PAGE`]. First **its names**, which
/// `debug_screen.s` loads into WRAM from the `.msu` when the page changes
/// and reads there:
///
///   switches   +0  PAGE words: the page's k-th switch's name, by offset
///                  in the block, 0 none
///   variables  +0  PAGE pairs of words: the page's k-th variable's name,
///                  and its slot times two plus two, 0 if the cartridge
///                  does not keep it
///   then       DBG_ROWS words: each range's block, in units from the
///              piece's start
///   strings: a length byte and the letters
///
/// And then, each from a unit on, **each range's block** —see [`block`]—,
/// which the screen reads with one seek when it shows the range, so the
/// letters a step composes do not cost a seek each: in Mednafen a seek is
/// some three frames, and the FX Pak reads its card. Since 2026-11-28: see
/// `the-debug-screen-takes-half-a-second-per-step` in the tasks.
///
/// The switches' pages first, then the variables'. A block all zeros —what
/// the screen keeps when the `.msu` does not answer in time— says no names
/// and no variable kept: that is why the slot goes plus two. The switch's
/// bit needs no table: it is its number. A variable is kept only if a page
/// of the cartridge names it —see `VARIABLES_N` in the runtime—, and one
/// that is not shows no value.
fn pages(
    font: &Font,
    glyphs: &Glyphs,
    geometry: &Geometry,
    switches: &[String],
    variables: &[String],
    slots: &BTreeMap<i32, usize>,
) -> Result<Pages> {
    let mut built = Pages::default();
    // `first` is the page's first number, and `count` how many its kind has.
    let mut page =
        |names: &[(String, Option<u16>)], pair: bool, first: usize, count: usize| -> Result<()> {
            let stride = if pair { 4 } else { 2 };
            let blocks_at = stride * PAGE;
            let mut out = vec![0u8; blocks_at + 2 * DBG_ROWS];
            let mut strings: BTreeMap<&str, u16> = BTreeMap::new();
            for (k, (name, slot)) in names.iter().enumerate() {
                let at = if name.is_empty() {
                    0
                } else if let Some(&at) = strings.get(name.as_str()) {
                    at
                } else {
                    let at = u16::try_from(out.len()).map_err(|_| {
                        Bad::new("a debug screen page's names do not fit in a bank")
                    })?;
                    let bytes = glyphs.encode(name);
                    out.push(bytes.len() as u8);
                    out.extend(bytes);
                    strings.insert(name, at);
                    at
                };
                out[stride * k..stride * k + 2].copy_from_slice(&at.to_le_bytes());
                if pair {
                    let slot = slot.map_or(0, |s| s + 2);
                    out[stride * k + 2..stride * k + 4].copy_from_slice(&slot.to_le_bytes());
                }
            }
            built.names.push(out.len());
            // The ranges' blocks: what `compose` writes for each range, letter
            // by letter where the text layer puts it.
            let kind = if pair { "V" } else { "S" };
            let ranges_n = (count + 1 - first).div_ceil(DBG_ROWS).min(DBG_ROWS);
            let bounds = |r: usize| {
                let from = first + r * DBG_ROWS;
                (from, (from + DBG_ROWS - 1).min(count))
            };
            let ranges: Vec<Run> = (0..ranges_n)
                .map(|r| {
                    let (from, to) = bounds(r);
                    run_at(1, format!("{kind}[{from:04}-{to:04}]").as_bytes())
                })
                .collect();
            let mut blocks = Vec::new();
            for r in 0..ranges_n {
                let (from, to) = bounds(r);
                let mut list = Vec::new();
                for n in from..=to {
                    list.push(run_at(geometry.number_col, format!("{n:04}:").as_bytes()));
                    let (name, _) = &names[n - first];
                    if !name.is_empty() {
                        list.push(run_at(geometry.name_col, &glyphs.encode(name)));
                    }
                    if !pair {
                        list.push(run_at(geometry.onoff_col, b"[ON]"));
                        list.push(run_at(geometry.onoff_col, b"[OFF]"));
                    }
                }
                let (n, data) = block(glyphs, &list, &ranges);
                built.block_max = built.block_max.max(n);
                blocks.push(data);
            }
            out.resize(out.len().div_ceil(UNIT) * UNIT, 0);
            for (r, data) in blocks.iter().enumerate() {
                let unit = u16::try_from(out.len() / UNIT)
                    .map_err(|_| Bad::new("a debug screen page's blocks go past 16 MB"))?;
                out[blocks_at + 2 * r..blocks_at + 2 * r + 2].copy_from_slice(&unit.to_le_bytes());
                out.extend(data);
                out.resize(out.len().div_ceil(UNIT) * UNIT, 0);
            }
            built.pieces.push(out);
            Ok(())
        };
    for (p, chunk) in switches.chunks(PAGE).enumerate() {
        let names: Vec<(String, Option<u16>)> = chunk
            .iter()
            .map(|n| (fitted(font, n, geometry.switch_name_px), None))
            .collect();
        page(&names, false, p * PAGE + 1, switches.len())?;
    }
    for (p, chunk) in variables.chunks(PAGE).enumerate() {
        let names: Vec<(String, Option<u16>)> = chunk
            .iter()
            .enumerate()
            .map(|(k, n)| {
                let number = (p * PAGE + k + 1) as i32;
                (
                    fitted(font, n, geometry.variable_name_px),
                    slots.get(&number).map(|s| (2 * s) as u16),
                )
            })
            .collect();
        page(&names, true, p * PAGE + 1, variables.len())?;
    }
    // The state's page: a range of its rows, its counts' values not in it.
    let mut list = Vec::new();
    for (k, name) in STATE_SWITCHES.iter().chain(&STATE_COUNTS).enumerate() {
        list.push(run_at(geometry.number_col, name.as_bytes()));
        if k < STATE_SWITCHES.len() {
            list.push(run_at(geometry.onoff_col, b"[ON]"));
            list.push(run_at(geometry.onoff_col, b"[OFF]"));
        }
    }
    // And the map's label, the same for every map: its number's digits and
    // its name are each map's own, in [`maps`].
    list.push(run_at(geometry.number_col, MAP_LABEL.as_bytes()));
    // And the hero's cell's: see [`HERO_LABEL`].
    list.push(run_at(geometry.number_col, HERO_LABEL.as_bytes()));
    // And the build's and the save's labels: see [`BUILD_LABEL`].
    list.push(run_at(geometry.number_col, BUILD_LABEL.as_bytes()));
    list.push(run_at(geometry.number_col, SAVE_LABEL.as_bytes()));
    // And the ranges' window: its words and its actions.
    let labels: Vec<Run> = STATE_LABELS
        .iter()
        .chain(&STATE_ACTIONS)
        .map(|label| run_at(1, label.as_bytes()))
        .collect();
    let keys = block_keys(glyphs, &list, &labels);
    built.block_max = built.block_max.max(keys.len());
    built.state = block_of(glyphs, &keys);
    built.state_keys = keys;
    Ok(built)
}

/// The maps' piece, `dbg_maps`, which the state's page reads when it shows:
/// the map the hero is on, its name and the letters its row composes that
/// the state's block does not have, so they cost no seek each —see
/// [`block`]—. As the `.msu` has it:
///
///   +0      a pair of words per map of the cartridge, in its table's
///           order —the runtime's `map_current`—: where its record is, a
///           unit from the piece's start and a byte in it
///   record  `name_bytes`: the name's length and its letters, already in
///           the screen's, and zeros after them; then its block, the
///           letter-phases of the row `Map 0054: Name` the state's block
///           lacks
///
/// A record goes right after the one before, not from a unit: a few
/// hundred bytes each, and Vampires Dawn has 440 maps. `names` are the
/// maps' names as the screen writes them, already cut to the row —see
/// [`map_names`]—.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Maps {
    pub piece: Vec<u8>,
    /// How many bytes a record's name takes: the longest name's and its
    /// length byte.
    pub name_bytes: usize,
    /// The most letter-phases a map's block has.
    pub block_max: usize,
}

fn maps(
    glyphs: &Glyphs,
    geometry: &Geometry,
    state_keys: &[(usize, usize)],
    names: &[(i32, String)],
) -> Result<Maps> {
    let encoded: Vec<Vec<u8>> = names.iter().map(|(_, n)| glyphs.encode(n)).collect();
    let name_bytes = 1 + encoded.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = vec![0u8; 4 * names.len()];
    let mut block_max = 0;
    for (k, ((id, _), name)) in names.iter().zip(&encoded).enumerate() {
        let unit = u16::try_from(out.len() / UNIT)
            .map_err(|_| Bad::new("the debug screen's maps go past 16 MB"))?;
        let byte = (out.len() % UNIT) as u16;
        out[4 * k..4 * k + 2].copy_from_slice(&unit.to_le_bytes());
        out[4 * k + 2..4 * k + 4].copy_from_slice(&byte.to_le_bytes());
        let mut row = format!("{MAP_LABEL}{id:04}: ").into_bytes();
        row.extend(name);
        let mut keys: Vec<(usize, usize)> = Vec::new();
        for key in run_keys(glyphs, &run_at(geometry.number_col, &row)) {
            if !state_keys.contains(&key) && !keys.contains(&key) {
                keys.push(key);
            }
        }
        block_max = block_max.max(keys.len());
        let mut record = vec![0u8; name_bytes];
        record[0] = name.len() as u8;
        record[1..=name.len()].copy_from_slice(name);
        out.extend(record);
        out.extend(block_of(glyphs, &keys));
    }
    Ok(Maps {
        piece: out,
        name_bytes,
        block_max,
    })
}

/// The maps' names as the state's page writes them: in the font's letters
/// and cut where the row ends, after `Map 0054: `. The row runs from the
/// list's number to its last cell, as wide as a variable's name and its
/// value together.
fn map_names(font: &Font, geometry: &Geometry, maps: &[(i32, String)]) -> Vec<(i32, String)> {
    let end = WIDE * (COLS - 1) * CELL;
    let from = WIDE * (geometry.number_col * CELL + SCR_TEXT_X);
    maps.iter()
        .map(|(id, name)| {
            let label = font.width(&format!("{MAP_LABEL}{id:04}: "));
            (*id, fitted(font, name, end.saturating_sub(from + label)))
        })
        .collect()
}

/// What [`pages`] makes: a piece per page, how many bytes of each are its
/// names, and the most letters a range's block holds.
#[derive(Default)]
struct Pages {
    pieces: Vec<Vec<u8>>,
    names: Vec<usize>,
    block_max: usize,
    state: Vec<u8>,
    /// The state's block's letter-phases: a map's block has the rest.
    state_keys: Vec<(usize, usize)>,
}

/// The screen for `game`, whose variables the cartridge keeps in `slots`
/// —number to slot— and whose maps are `maps`, id and name in its table's
/// order.
pub fn build(
    game: &Game,
    skin: &Skin,
    slots: &BTreeMap<i32, usize>,
    maps: &[(i32, String)],
) -> Result<Built> {
    let font = Font::debug_screen();
    let geometry = Geometry::of(&font);
    let screen = Screen {
        background: picture(skin, &geometry, None),
        bars: (0..2)
            .flat_map(|window| (0..DBG_ROWS).map(move |row| (window, row)))
            .map(|(window, row)| {
                (
                    picture(skin, &geometry, Some((window, row))),
                    DBG_ROW0 + 2 * row,
                    2,
                )
            })
            .collect(),
    };
    let borders = wide_borders(&screen)?;
    let map_names = map_names(&font, &geometry, maps);
    // The Latin-1 letters the names write, in the alphabet's order: the
    // cartridge carries those and no more.
    let mut letters: Vec<char> = game
        .switch_names
        .iter()
        .map(|n| fitted(&font, n, geometry.switch_name_px))
        .chain(
            game.variable_names
                .iter()
                .map(|n| fitted(&font, n, geometry.variable_name_px)),
        )
        .chain(map_names.iter().map(|(_, n)| n.clone()))
        .flat_map(|n| n.chars().collect::<Vec<_>>())
        .filter(|c| !c.is_ascii())
        .collect();
    letters.sort_unstable();
    letters.dedup();
    let glyphs = Glyphs::of(&font, letters)?;
    let Pages {
        pieces: pages,
        names,
        block_max,
        state,
        state_keys,
    } = pages(
        &font,
        &glyphs,
        &geometry,
        &game.switch_names,
        &game.variable_names,
        slots,
    )?;
    let maps = self::maps(&glyphs, &geometry, &state_keys, &map_names)?;
    // A map's letters go into the cache after the state's: the most both
    // take is what the cache keeps for a block.
    let block_max = block_max.max(state_keys.len() + maps.block_max);
    let mut says =
        vec![format!(
        "  debug screen: {} switches and {} variables ({} kept), {} B of names and {} B of the \
         ranges' letters, {} at most a range{}, windows in {} tiles and {} palettes",
        game.switch_names.len(),
        game.variable_names.len(),
        slots.keys().filter(|&&v| v >= 1 && v as usize <= game.variable_names.len()).count(),
        names.iter().sum::<usize>(),
        pages.iter().map(Vec::len).sum::<usize>() - names.iter().sum::<usize>(),
        block_max,
        if glyphs.letters.is_empty() {
            String::new()
        } else {
            format!(" with {}", glyphs.letters.iter().collect::<String>())
        },
        borders.tiles.len(),
        borders.colors.chunks(4).filter(|p| p[1..].iter().any(|c| *c != BLACK)).count()
    )];
    says.push(format!(
        "  debug screen: {} maps' names in {} B, {} letters at most a map's",
        map_names.len(),
        maps.piece.len(),
        maps.block_max
    ));
    Ok(Built {
        geometry,
        glyphs,
        switches: game.switch_names.len(),
        variables: game.variable_names.len(),
        pages,
        names,
        block_max,
        state,
        maps,
        borders,
        says,
    })
}

/// The geometry the runtime writes with, and the counts it walks, by name.
pub fn publish(b: &Built) -> Value {
    let g = &b.geometry;
    // Pages of ten ranges of ten: the switches' first, then the variables'.
    let pages = |n: usize| n.div_ceil(DBG_ROWS * DBG_ROWS);
    let mut m = Map::new();
    for (name, value) in [
        ("DBG_SWITCHES", b.switches),
        ("DBG_VARIABLES", b.variables),
        ("DBG_SWITCH_PAGES", pages(b.switches)),
        ("DBG_PAGES", pages(b.switches) + pages(b.variables)),
        // The longest page's names: what the screen loads into WRAM, see
        // [`pages`].
        ("DBG_PAGE_MAX", b.names.iter().copied().max().unwrap_or(0)),
        // And the most letters a range's block holds: see [`block`].
        ("DBG_BLOCK_MAX", b.block_max),
        ("DBG_ROWS", DBG_ROWS),
        ("DBG_ROW0", DBG_ROW0),
        ("DBG_CGRAM", DBG_CGRAM),
        ("DBG_RANGE_COLS", g.range_cols),
        ("DBG_NUMBER_COL", g.number_col),
        ("DBG_NAME_COL", g.name_col),
        ("DBG_ONOFF_COL", g.onoff_col),
        // The value's last cell: a right-aligned number ends with it.
        ("DBG_VALUE_COL", COLS - 2),
        // A map's record's name: see [`maps`].
        ("DBG_MAP_NAME_BYTES", b.maps.name_bytes),
    ] {
        m.insert(name.to_string(), json!(value));
    }
    Value::Object(m)
}

/// The answer's part for the screen.
pub fn answer(b: &Built) -> crate::answer::DebugScreen {
    let (layout, bars) = &b.borders.maps;
    crate::answer::DebugScreen {
        pages: b.pages.clone(),
        state: b.state.clone(),
        maps: b.maps.piece.clone(),
        layout: layout.clone(),
        bars: bars.clone(),
        tiles: b.borders.tiles.clone(),
        colors: b.borders.colors.clone(),
        geometry: publish(b),
        font: crate::answer::DebugFont {
            advances: b.glyphs.advances.clone(),
            reach: b.glyphs.reach.clone(),
            prerender: b.glyphs.prerender.clone(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cells::HEIGHT;

    /// Each range's block, after its page's names and at the unit the
    /// table after them says: its count, its letter-phases and those
    /// letters precomposed, as the font's tables have them; every letter
    /// the screen composes for the range in it; and the names where they
    /// were.
    #[test]
    fn a_range_s_block_holds_the_letters_its_step_composes() {
        let font = Font::debug_screen();
        let glyphs = Glyphs::of(&font, Vec::new()).unwrap();
        let geometry = Geometry::of(&font);
        let switches: Vec<String> = (1..=25).map(|n| format!("Door{n}")).collect();
        let variables = vec!["Gold".to_string()];
        let built = pages(
            &font,
            &glyphs,
            &geometry,
            &switches,
            &variables,
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(built.pieces.len(), 2);
        let piece = &built.pieces[0];
        let size = crate::layout::FONT_PRE_CHAR;
        let word = |at: usize| u16::from_le_bytes([piece[at], piece[at + 1]]) as usize;
        let mut last = 0;
        for r in 0..DBG_ROWS {
            let unit = word(2 * PAGE + 2 * r);
            if r >= 3 {
                assert_eq!(unit, 0, "range {r}: the page has three");
                continue;
            }
            assert!(
                unit * UNIT >= built.names[0] && unit > last,
                "range {r} at unit {unit}"
            );
            last = unit;
            let at = unit * UNIT;
            let n = word(at);
            let keys: Vec<(usize, usize)> = (0..n)
                .map(|k| {
                    let key = word(at + 2 + 2 * k) / 2;
                    (key / 8, key % 8)
                })
                .collect();
            for (k, &(l, phase)) in keys.iter().enumerate() {
                let data = &piece[at + 2 + 2 * n + k * size..][..size];
                assert_eq!(data, &glyphs.prerender[phase][l * size..(l + 1) * size]);
            }
            let from = 1 + 10 * r;
            let runs = [
                run_at(geometry.number_col, format!("{from:04}:").as_bytes()),
                run_at(geometry.name_col, format!("Door{from}").as_bytes()),
                run_at(geometry.onoff_col, b"[OFF]"),
                run_at(geometry.onoff_col, b"[ON]"),
                run_at(1, b"S[0021-0025]"),
            ];
            for key in runs.iter().flat_map(|run| run_keys(&glyphs, run)) {
                assert!(
                    keys.contains(&key),
                    "range {r}: {key:?} is not in its block"
                );
            }
            assert!(n <= built.block_max);
        }
        // The names are where they were: the first switch's, by offset.
        let first = word(0);
        assert_eq!(
            &piece[first + 1..first + 1 + piece[first] as usize],
            b"Door1"
        );
    }

    /// A map's record, where the table after the piece's start says: its
    /// name in the screen's letters, and a block with the letter-phases of
    /// its row the state's block does not have, so that between both every
    /// letter its row composes is there. And a name the row cannot hold is
    /// cut where it ends, and one the font does not draw goes plain.
    #[test]
    fn the_build_s_row_s_block_holds_only_the_letters_the_state_s_lacks() {
        let font = Font::debug_screen();
        let geometry = Geometry::of(&font);
        let glyphs = Glyphs::of(&font, vec![]).unwrap();
        let state = pages(&font, &glyphs, &geometry, &[], &[], &BTreeMap::new()).unwrap();
        assert_eq!(block_keys_of(&state.state).unwrap(), state.state_keys);
        let tables = (
            &glyphs.advances[..],
            &glyphs.reach[..],
            &glyphs.prerender[..],
        );
        let col = geometry.number_col;
        // The labels are the screen's own, already in the state's block.
        for label in [BUILD_LABEL, SAVE_LABEL, HERO_LABEL] {
            let (block, n) = block_of_row(&state.state, tables, col, label).unwrap();
            assert_eq!((block, n), (block_of(&glyphs, &[]), 0), "{label}");
        }
        let row = format!("{BUILD_LABEL}0123 abcd+ / 4567 89ef");
        let (block, n) = block_of_row(&state.state, tables, col, &row).unwrap();
        let keys = block_keys_of(&block).unwrap();
        let wanted = run_keys(&glyphs, &run_at(col, row.as_bytes()));
        assert_eq!(keys.len(), n);
        assert!(n > 0 && keys.iter().all(|k| !state.state_keys.contains(k)));
        assert!(wanted
            .iter()
            .all(|k| keys.contains(k) || state.state_keys.contains(k)));
        assert_eq!(block, block_of(&glyphs, &keys));
        assert!(block_of_row(&state.state, tables, col, "Build ñ").is_err());
    }

    #[test]
    fn a_map_s_record_has_its_name_and_the_letters_the_state_s_block_lacks() {
        let font = Font::debug_screen();
        let geometry = Geometry::of(&font);
        let named = [
            (54, "Outfitter".to_string()),
            (7, "Straße über Øre".to_string()),
            (1203, "A".repeat(200)),
        ];
        let names = map_names(&font, &geometry, &named);
        assert_eq!(names[0].1, "Outfitter");
        assert_eq!(names[1].1, "Straße über Ore", "ß and ü drawn, Ø plain");
        let cut = names[2].1.len();
        assert!(cut > 20 && cut < 200, "a long name cut at {cut} letters");
        let end = WIDE * (COLS - 1) * CELL;
        let row_end = WIDE * (geometry.number_col * CELL + SCR_TEXT_X)
            + font.width(&format!("{MAP_LABEL}1203: {}", names[2].1));
        assert!(row_end <= end && row_end + font.advance('A') > end);
        let glyphs = Glyphs::of(&font, vec!['ß', 'ü']).unwrap();
        let state = pages(&font, &glyphs, &geometry, &[], &[], &BTreeMap::new())
            .unwrap()
            .state_keys;
        let built = maps(&glyphs, &geometry, &state, &names).unwrap();
        let piece = &built.piece;
        let word = |at: usize| u16::from_le_bytes([piece[at], piece[at + 1]]) as usize;
        assert_eq!(built.name_bytes, 1 + cut);
        let size = crate::layout::FONT_PRE_CHAR;
        for (k, (id, name)) in names.iter().enumerate() {
            let at = word(4 * k) * UNIT + word(4 * k + 2);
            let bytes = glyphs.encode(name);
            assert_eq!(piece[at] as usize, bytes.len());
            assert_eq!(&piece[at + 1..at + 1 + bytes.len()], &bytes[..]);
            let at = at + built.name_bytes;
            let n = word(at);
            assert!(n <= built.block_max);
            let keys: Vec<(usize, usize)> = (0..n)
                .map(|j| {
                    let key = word(at + 2 + 2 * j) / 2;
                    (key / 8, key % 8)
                })
                .collect();
            for (j, &(l, phase)) in keys.iter().enumerate() {
                assert!(!state.contains(&(l, phase)));
                let data = &piece[at + 2 + 2 * n + j * size..][..size];
                assert_eq!(data, &glyphs.prerender[phase][l * size..(l + 1) * size]);
            }
            let mut row = format!("{MAP_LABEL}{id:04}: ").into_bytes();
            row.extend(&bytes);
            for key in run_keys(&glyphs, &run_at(geometry.number_col, &row)) {
                assert!(
                    state.contains(&key) || keys.contains(&key),
                    "map {id}: {key:?} is in neither block"
                );
            }
        }
    }

    /// A name keeps the Latin-1 the screen's font draws —Desert
    /// Nightmare's `Händler`, Zounds' `Señal`—, written from
    /// [`LATIN_CODE`] on, in the order of the letters the tables carry
    /// after the figure's blank; and what it does not draw goes plain.
    #[test]
    fn a_name_keeps_its_latin_1_after_the_console_s_glyphs() {
        let font = Font::debug_screen();
        assert_eq!(drawable(&font, "Händler"), "Händler");
        assert_eq!(drawable(&font, "Øre"), "Ore");
        let glyphs = Glyphs::of(&font, vec!['ä', 'ñ']).unwrap();
        assert_eq!(
            glyphs.encode("Señal ä"),
            vec![
                b'S',
                b'e',
                LATIN_CODE as u8 + 1,
                b'a',
                b'l',
                b' ',
                LATIN_CODE as u8
            ]
        );
        let figure = font::CONSOLE_GLYPHS;
        assert_eq!(glyphs.advances.len(), figure + 3);
        assert_eq!(glyphs.reach[figure], 0, "the figure's place paints nothing");
        assert_eq!(glyphs.advances[figure + 2], font.advance('ñ') as u8);
        assert_eq!(glyphs.reach[figure + 1], font.reach('ä') as u8);
        assert_eq!(LATIN_CODE - font::FIRST as usize, figure + 1);
        for table in &glyphs.prerender {
            assert_eq!(table.len(), (figure + 3) * crate::layout::FONT_PRE_CHAR);
        }
    }

    #[test]
    fn the_windows_fill_the_width_and_fit_the_height() {
        let g = Geometry {
            range_cols: 11,
            number_col: 12,
            name_col: 16,
            onoff_col: 27,
            switch_name_px: 80,
            variable_name_px: 70,
        };
        let [ranges, list] = g.windows();
        assert_eq!(ranges.0 + ranges.2, list.0);
        assert_eq!(list.0 + list.2, WIDTH);
        const { assert!(DBG_WINDOW_Y + DBG_WINDOW_H <= HEIGHT) };
        // The last row's two cell rows end before the frame's.
        const { assert!((DBG_ROW0 + 2 * DBG_ROWS) * CELL <= DBG_WINDOW_Y + DBG_WINDOW_H - 8) };
        assert_eq!(g.bar(1, 0), (92, 32, 160, 16));
    }

    /// A cell is two tiles, its left half and its right one, each pixel
    /// twice; the empty cell is the first two; and a cell's word names its
    /// left tile and its palette.
    #[test]
    fn a_cell_goes_to_mode_5_as_two_tiles_with_its_pixels_doubled() {
        let mut background = cells::layer();
        // In cell (1, 0): a white column at x = 0 and a grey pixel at x = 5.
        let mut put = |x: usize, y: usize, rgba: [u8; 4]| {
            let at = (y * background.width + x) * 4;
            background.rgba[at..at + 4].copy_from_slice(&rgba);
        };
        for y in 0..CELL {
            put(CELL, y, [255, 255, 255, 255]);
        }
        put(CELL + 5, 3, [128, 128, 128, 255]);
        let wide = wide_borders(&Screen {
            background,
            bars: Vec::new(),
        })
        .unwrap();
        assert_eq!(wide.tiles.len(), 4);
        assert_eq!(wide.colors.len(), 4 * DBG_PALETTES);
        let (map, bars) = &wide.maps;
        assert!(bars.is_empty());
        assert_eq!(map.len(), COLS * ROWS);
        assert_eq!(map[0], 0, "an empty cell is the empty pair");
        assert_eq!(map[1], 2, "the cell's left tile, palette 0");
        let white = 1 + wide.colors[1..4]
            .iter()
            .position(|c| *c == [31, 31, 31])
            .unwrap() as u8;
        let grey = 1 + wide.colors[1..4]
            .iter()
            .position(|c| *c == [16, 16, 16])
            .unwrap() as u8;
        let (left, right) = (wide.tiles[2], wide.tiles[3]);
        for y in 0..CELL {
            assert_eq!(&left[y][..2], &[white, white]);
            assert!(left[y][2..].iter().all(|&i| i == 0));
        }
        assert_eq!(
            &right[3][2..4],
            &[grey, grey],
            "x = 5 is the right half's third and fourth"
        );
        assert_eq!(right.iter().flatten().filter(|&&i| i != 0).count(), 2);
    }
}
