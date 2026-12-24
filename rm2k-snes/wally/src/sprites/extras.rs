//! What goes at the end of the sprite bank besides the characters: the
//! timer's digits, the raindrops, a `ShowPicture` picture and the battle
//! animation's box, each with its tiles and the palette it takes.
//!
//! The first two share a palette with whoever has room; the last two take a
//! whole one each, above the characters', because what is in it fades or
//! changes with them.

use crate::sprites::character::{nearest, OBJ_COLORS, OBJ_PALETTES};
use crate::sprites::fail::{Bad, Result};
use adeleine::{lab_distance, merge_least_visible, Color};
use rm2k_render::Picture;
use std::collections::{BTreeMap, BTreeSet};
use voodoo::pack_tile;

/// The timer: eleven 8x16 glyphs of the System —ten digits and the colon—
/// in a row, which is all RM2k's timer draws.
pub const TIMER_GLYPHS: usize = 11;
pub const TIMER_GLYPH_W: usize = 8;
pub const TIMER_GLYPH_H: usize = 16;

/// The fewest colours the timer's digits are drawn with where the palettes
/// are full, if the game's `[graphics] timer_min_colors` does not say: the
/// shadow and three shades of the digit, which is as many as it takes for
/// one that fades from one colour to another to still do it —looked at on
/// The Longing Ribbon's, 2026-12-23—.
pub const TIMER_MIN_COLORS: usize = 4;

/// The rain's three greys, at 15 bits, from above to below the streak.
pub const RAIN_COLORS: [Color; 3] = [[16, 16, 18], [11, 11, 13], [6, 6, 7]];

/// The raindrops' tiles across: one per grey, each two tall.
pub const RAIN_TILES: usize = 3;

/// The sandstorm's four grain colours, at 15 bits: RM2k's yellow, orange,
/// red and white (`CreateSandParticle`), each channel `>> 3`. The runtime
/// writes them again over the tint, in this order, from the first entry
/// —see `sand_grain_ofs` in `sandstorm.s`—, so they go together and new.
pub const SAND_COLORS: [Color; 4] = [[31, 31, 4], [31, 22, 4], [31, 4, 4], [31, 31, 30]];

/// The battle animation's box: one row of blocks, four 32x32 objects.
pub const ANIMATION_TILES: usize = 64;

/// A row of blocks: what the arithmetic of 32x32 objects needs whole.
pub const BLOCK_ROW: usize = 64;

fn rounded_to_row(tiles: usize) -> usize {
    tiles.div_ceil(BLOCK_ROW) * BLOCK_ROW
}

/// Where a strip `width` tiles across and two tall —the timer's glyphs,
/// the raindrops— goes after a bank `tiles` long: in the columns the last
/// row of blocks leaves free, if it is partly taken and they are enough,
/// or at the next row of blocks.
///
/// The free columns are worth slots: a map with a cache gets as many as
/// fit after the extras, so a strip that always took a new row cost it up
/// to four —Vampires Dawn's 51 went from 30 to 26 when its rain came back,
/// 2026-10-16—. The console reads the strip's tiles by number, which is
/// any, and nobody uploads a pose into a block past the slots.
///
/// A row is taken by blocks when it ends where a block's last tile row
/// does, `3 * 16 + 4` past the block's first tile; anything else —a bank
/// cut short, another strip— is not looked into and the strip goes on.
pub fn strip_base(tiles: usize, width: usize) -> usize {
    let row = tiles / BLOCK_ROW * BLOCK_ROW;
    let used = tiles - row;
    if used == 0 {
        return row;
    }
    beside_blocks(tiles, width).unwrap_or(row + BLOCK_ROW)
}

fn grow(tiles: &mut Vec<u8>, count: usize) {
    if count * 32 > tiles.len() {
        tiles.resize(count * 32, 0);
    }
}

fn put(tiles: &mut [u8], number: usize, cell: &[[u8; 8]; 8]) {
    tiles[number * 32..(number + 1) * 32].copy_from_slice(&pack_tile(cell, 4));
}

/// The colours the timer's glyphs use, sorted.
pub fn timer_colors(glyphs: &Picture) -> Vec<Color> {
    let mut colors = BTreeSet::new();
    for y in 0..TIMER_GLYPH_H as i64 {
        for x in 0..(TIMER_GLYPHS * TIMER_GLYPH_W) as i64 {
            let p = glyphs.get(x, y);
            if p[3] != 0 {
                colors.insert([p[0] >> 3, p[1] >> 3, p[2] >> 3]);
            }
        }
    }
    colors.into_iter().collect()
}

/// One way of drawing the timer's glyphs: each of their colours, and the one
/// it is painted with.
pub type TimerLook = BTreeMap<Color, Color>;

/// The colours a look paints with, sorted.
pub fn look_colors(look: &TimerLook) -> Vec<Color> {
    let colors: BTreeSet<Color> = look.values().copied().collect();
    colors.into_iter().collect()
}

/// The ways the timer's glyphs can be drawn, from all their colours —the
/// fifteen a palette holds, if they are more— down to `fewest`, merging
/// each time the colour that shows least into its nearest. Glyphs with
/// `fewest` colours or less have only the first.
///
/// **The timer yields and not the characters** (taro's, 2026-12-23): they
/// are on screen all the time, and the digits, a shaded number, read the
/// same with fewer shades. `fewest` is the game's `[graphics]
/// timer_min_colors`.
pub fn timer_looks(glyphs: &Picture, fewest: usize) -> Result<Vec<TimerLook>> {
    let counts: Vec<(Color, u64)> = timer_counts(glyphs).into_iter().collect();
    let most = counts.len().min(OBJ_COLORS);
    let mut looks: Vec<TimerLook> = Vec::new();
    for keep in (fewest.clamp(1, most.max(1))..=most).rev() {
        let merged = merge_least_visible(&counts, keep)?;
        looks.push(counts.iter().map(|(c, _)| *c).zip(merged.mapping).collect());
    }
    Ok(looks)
}

/// The first of `looks` that fits whole in a palette —but the `avoid`ed
/// ones— without merging anything, and which palette: a look with more
/// colours before one with fewer.
pub fn look_with_room(
    looks: &[TimerLook],
    palettes: &[Vec<Color>],
    avoid: &BTreeSet<usize>,
) -> Option<(usize, usize)> {
    looks.iter().enumerate().find_map(|(which, look)| {
        let colors = look_colors(look);
        let fits = |p: &Vec<Color>| {
            p.len() + colors.iter().filter(|c| !p.contains(c)).count() <= OBJ_COLORS
        };
        (palettes.iter().enumerate())
            .find(|(number, p)| !avoid.contains(number) && fits(p))
            .map(|(number, _)| (which, number))
    })
}

/// Which entries of `palette` the timer's `colors` take, one bit per entry,
/// counting the transparent one as entry 0: each colour at the first entry
/// that has it, which is the one its glyphs were painted with. `colors` are
/// those of the look they were drawn with —see [`Digits`]—. The
/// console uploads **those** again untinted after a tint, and not the whole
/// palette, because the palette belongs to a character that is tinted.
pub fn timer_mask(colors: &[Color], palette: &[Color]) -> u16 {
    colors
        .iter()
        .map(|c| entry_of(palette, *c))
        .fold(0, |mask, at| mask | 1 << (at + 1))
}

/// Where a glyph colour is painted in `palette`: its first entry, or its
/// nearest's when the timer was lent the palette.
fn entry_of(palette: &[Color], color: Color) -> usize {
    let at = nearest(palette, color);
    palette.iter().position(|p| *p == at).unwrap()
}

/// The timer's colours with how many pixels of the glyphs each paints.
fn timer_counts(glyphs: &Picture) -> BTreeMap<Color, u64> {
    let mut counts = BTreeMap::new();
    for y in 0..TIMER_GLYPH_H as i64 {
        for x in 0..(TIMER_GLYPHS * TIMER_GLYPH_W) as i64 {
            let p = glyphs.get(x, y);
            if p[3] != 0 {
                *counts.entry([p[0] >> 3, p[1] >> 3, p[2] >> 3]).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// The palette —but the leaders'— whose nearest colours draw the timer
/// with the least change: pixels times distance, the same measure
/// `nearest` uses. `None` if every palette is a leader's.
fn closest_for_timer(
    glyphs: &Picture,
    palettes: &[Vec<Color>],
    leader_owned: &BTreeSet<usize>,
) -> Option<usize> {
    let counts = timer_counts(glyphs);
    let mut best: Option<(u64, usize)> = None;
    for (number, palette) in palettes.iter().enumerate() {
        if leader_owned.contains(&number) || palette.is_empty() {
            continue;
        }
        let cost: u64 = counts
            .iter()
            .map(|(c, n)| n * lab_distance(nearest(palette, *c), *c) as u64)
            .sum();
        if best.is_none_or(|(b, _)| cost < b) {
            best = Some((cost, number));
        }
    }
    best.map(|(_, n)| n)
}

/// The first palette —but the leaders'— where `colors` fit without merging
/// anything, or a new one if one is left under `cap`: it is grown or added,
/// and its number returned. `None` if there is no room.
pub fn first_place(
    palettes: &mut Vec<Vec<Color>>,
    avoid: &BTreeSet<usize>,
    colors: &[Color],
    cap: usize,
) -> Option<usize> {
    for (number, palette) in palettes.iter_mut().enumerate() {
        if avoid.contains(&number) {
            continue;
        }
        let mut union = palette.clone();
        union.extend(colors.iter().filter(|c| !palette.contains(c)));
        if union.len() <= OBJ_COLORS {
            *palette = union;
            return Some(number);
        }
    }
    if palettes.len() < cap {
        palettes.push(colors.to_vec());
        return Some(palettes.len() - 1);
    }
    None
}

/// Where the timer's digits went, and how they were drawn.
#[derive(Debug, Clone)]
pub struct Digits {
    /// Their first tile.
    pub base: usize,
    /// Their palette.
    pub palette: usize,
    /// The look they were drawn with, which `palette` has whole; or, if it
    /// was lent, all their colours, each at its nearest.
    pub look: TimerLook,
    /// Whether the palette was lent: none had room for any look.
    pub lent: bool,
}

/// The timer's glyphs at the end of the bank, each as two stacked tiles: a
/// row of sixteen fits all eleven, glyph `i` at `base + i` and `base + 16 +
/// i`, from a row of blocks on. Their colours go into the first palette
/// with room —but the leaders', which the console overwrites—, or a new
/// one; and with neither, the glyphs are drawn with fewer: the first of
/// `looks`, which is [`timer_looks`]', that some palette takes whole.
///
/// **And with no room for any of them, the timer is lent a palette**, as a
/// character is: the one whose nearest colours change it the least, each
/// glyph colour drawn with its nearest. It is the last way out, after the
/// split brought a character down if it could. It was born for
/// Paradise (ABL's 108) with every leader of the game, where all eight
/// palettes are full and lend themselves: black is in all of them, and the
/// red becomes the nearest red. A timer a little off is better than none
/// in a map where it runs; `extras` says which palette in a WARNING.
pub fn timer_digits(
    glyphs: &Picture,
    looks: &[TimerLook],
    tiles: &mut Vec<u8>,
    palettes: &mut Vec<Vec<Color>>,
    leader_owned: &BTreeSet<usize>,
    cap: usize,
    rain: bool,
) -> Result<Digits> {
    let whole = looks.first().cloned().unwrap_or_default();
    let mut lent = false;
    let (look, which) = match first_place(palettes, leader_owned, &look_colors(&whole), cap) {
        Some(n) => (whole, n),
        None => match look_with_room(looks, palettes, leader_owned) {
            Some((k, n)) => {
                let colors = look_colors(&looks[k]);
                let palette = &mut palettes[n];
                let new: Vec<Color> = (colors.into_iter())
                    .filter(|c| !palette.contains(c))
                    .collect();
                palette.extend(new);
                (looks[k].clone(), n)
            }
            None => {
                lent = true;
                let n = closest_for_timer(glyphs, palettes, leader_owned).ok_or_else(|| {
                    Bad::new(format!(
                        "the timer doesn't fit: the map uses the {cap} sprite palettes it gets \
                         and all of them are the leaders'"
                    ))
                })?;
                let look = (timer_colors(glyphs).into_iter())
                    .map(|c| (c, nearest(&palettes[n], c)))
                    .collect();
                (look, n)
            }
        },
    };
    let palette = &palettes[which];
    let index: BTreeMap<Color, u8> = look
        .iter()
        .map(|(c, drawn)| (*c, entry_of(palette, *drawn) as u8 + 1))
        .collect();
    let base = strip_base(
        tiles.len() / 32,
        TIMER_GLYPHS + if rain { RAIN_TILES } else { 0 },
    );
    grow(tiles, base + 16 + TIMER_GLYPHS);
    for i in 0..TIMER_GLYPHS {
        for half in 0..2 {
            let mut cell = [[0u8; 8]; 8];
            for (y, row) in cell.iter_mut().enumerate() {
                for (x, v) in row.iter_mut().enumerate() {
                    let p = glyphs.get((i * TIMER_GLYPH_W + x) as i64, (half * 8 + y) as i64);
                    if p[3] != 0 {
                        *v = index[&[p[0] >> 3, p[1] >> 3, p[2] >> 3]];
                    }
                }
            }
            put(tiles, base + half * 16 + i, &cell);
        }
    }
    Ok(Digits {
        base,
        palette: which,
        look,
        lent,
    })
}

/// The pixels of a drop with its corner at (x, y): a 4x16 streak going down
/// to the left, one pixel every four rows.
pub fn rain_pixels(x: i32, y: i32) -> Vec<(i32, i32)> {
    (0..16).map(|r| (x + 3 - r / 4, y + r)).collect()
}

/// The six raindrop tiles —above and below the streak, in the three
/// greys— and the palette their colours go in: the first with room but the
/// leaders' and the timer's. With the timer, in its row of sixteen, which
/// has five places to spare; without it, where [`strip_base`] says.
///
/// **With no palette with room, the drops are lent one**, as the timer
/// is: see [`lend_to_rain`]. Nobody loses a colour for it. Until
/// 2026-10-17 such a map drew no rain, and taro's word is that the rain is
/// not given up: a drop is a 4x16 streak in three greys, and one a shade
/// off is still rain. `None` only if every palette is a leader's or the
/// timer's.
pub fn rain_drops(
    tiles: &mut Vec<u8>,
    palettes: &mut Vec<Vec<Color>>,
    leader_owned: &BTreeSet<usize>,
    timer: Option<(usize, usize)>,
    cap: usize,
) -> Option<(usize, usize)> {
    let mut avoid = leader_owned.clone();
    if let Some((_, pal)) = timer {
        avoid.insert(pal);
    }
    let which = match first_place(palettes, &avoid, &RAIN_COLORS, cap) {
        Some(n) => n,
        None => lend_to_rain(palettes, &avoid)?,
    };
    let palette = palettes[which].clone();
    let base = match timer {
        Some((base, _)) if base != 0 => base + TIMER_GLYPHS,
        _ => strip_base(tiles.len() / 32, RAIN_TILES),
    };
    grow(tiles, base + 16 + RAIN_TILES);
    let streak: BTreeSet<(i32, i32)> = rain_pixels(0, 0).into_iter().collect();
    for (hue, color) in RAIN_COLORS.iter().enumerate() {
        let index = entry_of(&palette, *color) as u8 + 1;
        for half in 0..2 {
            let mut cell = [[0u8; 8]; 8];
            for (y, row) in cell.iter_mut().enumerate() {
                for (x, v) in row.iter_mut().enumerate() {
                    if streak.contains(&(x as i32, (half * 8 + y) as i32)) {
                        *v = index;
                    }
                }
            }
            put(tiles, base + half * 16 + hue, &cell);
        }
    }
    Some((base, which))
}

/// The palette —but the `avoid`ed— the drops are lent when none has room
/// for their three greys: each takes in the greys it has room for, the
/// farthest from what it has first, and the one whose nearest colours are
/// then closest to the rest wins, the first on a tie. It is grown with
/// those greys and its number returned; `None` if all are avoided.
fn lend_to_rain(palettes: &mut [Vec<Color>], avoid: &BTreeSet<usize>) -> Option<usize> {
    let mut best: Option<(u64, usize, Vec<Color>)> = None;
    for (number, palette) in palettes.iter().enumerate() {
        if avoid.contains(&number) || palette.is_empty() {
            continue;
        }
        let mut grown = palette.clone();
        let mut missing: Vec<Color> = RAIN_COLORS
            .iter()
            .copied()
            .filter(|c| !palette.contains(c))
            .collect();
        missing.sort_by_key(|c| std::cmp::Reverse(lab_distance(nearest(palette, *c), *c)));
        let room = OBJ_COLORS.saturating_sub(palette.len());
        grown.extend(missing.iter().take(room));
        let cost: u64 = RAIN_COLORS
            .iter()
            .map(|c| lab_distance(nearest(&grown, *c), *c) as u64)
            .sum();
        if best.as_ref().is_none_or(|(b, ..)| cost < *b) {
            best = Some((cost, number, grown));
        }
    }
    let (_, number, grown) = best?;
    palettes[number] = grown;
    Some(number)
}

/// The sandstorm's grains: four tiles in a 2x2 square from the returned
/// base —`base`, `base + 1`, `base + 16`, `base + 17`, one per colour—,
/// each with its two pixels, 1x2, in the top-left corner; and their four
/// colours **new and in a row** in one palette, so that the runtime can
/// write them again with the tint alone, without the sandstorm's overlay
/// and without touching a character's colour: `(base, palette, first
/// CGRAM entry in it)`.
///
/// The square goes in the two rows of the strip before it —the timer's
/// glyphs or the drops, `after` as its first tile and how many columns it
/// takes— if they leave two columns, or in a strip of its own. The
/// palette, the first —but the leaders', which the console overwrites—
/// with four entries free, or a new one if `cap` lets it; the caller
/// lowers `cap` by the palettes the pictures and the battle animation's
/// box want, which come later and must not lose theirs. `None` without
/// room: the overlay is drawn and the grains are not.
pub fn sand_grains(
    tiles: &mut Vec<u8>,
    palettes: &mut Vec<Vec<Color>>,
    leader_owned: &BTreeSet<usize>,
    after: Option<(usize, usize)>,
    cap: usize,
) -> Option<(usize, usize, usize)> {
    let room = palettes
        .iter()
        .enumerate()
        .find(|(n, p)| !leader_owned.contains(n) && p.len() + SAND_COLORS.len() <= OBJ_COLORS)
        .map(|(n, _)| n);
    let which = match room {
        Some(n) => n,
        None if palettes.len() < cap => {
            palettes.push(Vec::new());
            palettes.len() - 1
        }
        None => return None,
    };
    let first = palettes[which].len() + 1;
    palettes[which].extend(SAND_COLORS);
    let base = match after {
        Some((at, width)) if at % 16 + width + 2 <= 16 => at + width,
        _ => strip_base(tiles.len() / 32, 2),
    };
    grow(tiles, base + 16 + 2);
    for (hue, number) in [base, base + 1, base + 16, base + 17]
        .into_iter()
        .enumerate()
    {
        let mut cell = [[0u8; 8]; 8];
        cell[0][0] = (first + hue) as u8;
        cell[1][0] = (first + hue) as u8;
        put(tiles, number, &cell);
    }
    Some((base, which, first))
}

/// The `ShowPicture` pictures of a map, already cut into tiles by whoever
/// decided they are this map's: tile number (from the base) to its 8x8
/// cell of 4-bit indices, and how many tiles they reserve.
#[derive(Clone, Debug, Default)]
pub struct Image {
    pub tiles: usize,
    pub cells: Vec<(usize, [[u8; 8]; 8])>,
    /// Whether the tiles are only reserved, for pictures that are uploaded
    /// there when they are shown: never narrow, since they go up in a row.
    pub in_turns: bool,
}

/// What lets a map's pictures lend a character's palette —a request's
/// `picture.lend`—: each of their palettes' colours, in order from the
/// top; whether it may go in a character's; and which of them each of the
/// pictures' cells is drawn with, `usize::MAX` for more than one.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PictureLend {
    pub colors: Vec<Vec<Color>>,
    pub lendable: Vec<bool>,
    pub cell_palettes: Vec<usize>,
}

/// Some of the pictures' palettes gone into a character's: see
/// [`lend_pictures`].
#[derive(Clone, Debug, Default)]
pub struct Lent {
    /// The character's palette, from the bottom.
    pub palette: usize,
    /// Which of the pictures' palettes went into it, in their order.
    pub which: Vec<bool>,
    /// The entries their colours took in it, one bit per entry —bit 1 is
    /// the entry after the transparent one—: what the console writes
    /// untinted over the screen's tint —`pic_lent_raw` in the runtime—,
    /// since RM2k 2000 does not tone a picture with the screen.
    pub mask: u16,
    /// The pictures' cells, with the indices of those that went in moved
    /// to their entries.
    pub image: Image,
}

/// **`needed` of the pictures' palettes in one of the characters'**, when
/// the characters leave the pictures too few whole ones: those that may
/// —`lendable`, which the caller decided: never a picture toned or drawn
/// half transparent, whose palette the console would tone or whose objects
/// it would not mix there—, each in **the entries the character's palette
/// leaves free**, its colours as they are. Never in an entry a character
/// uses, even of the same colour: the console writes the picture's entries
/// untinted over the screen's tint, and the character's would come out
/// untinted too. Never in `closed` either: the leaders' palettes, whose
/// colours change with who leads, and those a `FlashSprite` or a battle
/// animation can flash, which would flash the picture with them.
///
/// The first character's palette that takes `needed` of them, the
/// pictures' palettes with fewest colours tried first; `None` if none
/// does. Answers the palette, which went in, the entries they took and the
/// cells moved to them, and adds their colours to `palettes`. A cell drawn
/// with more than one of the pictures' palettes —`usize::MAX` in
/// `cell_palettes`— keeps its indices: the caller never marks a palette
/// with such a cell lendable.
///
/// A Blurred Line's "REC" on map 45, one red, found the seven palettes of
/// its characters and the battle animation's box taken (2026-12-13).
pub fn lend_pictures(
    lend: &PictureLend,
    image: &Image,
    palettes: &mut [Vec<Color>],
    closed: &BTreeSet<usize>,
    needed: usize,
) -> Option<Lent> {
    if needed == 0 {
        return None;
    }
    let mut order: Vec<usize> = (0..lend.colors.len())
        .filter(|&k| lend.lendable.get(k).copied().unwrap_or(false))
        .collect();
    order.sort_by_key(|&k| (lend.colors[k].len(), k));
    for (c, palette) in palettes.iter_mut().enumerate() {
        if closed.contains(&c) {
            continue;
        }
        let mut free = OBJ_COLORS.saturating_sub(palette.len());
        let mut picked = Vec::new();
        for &k in &order {
            let n = lend.colors[k].len();
            if picked.len() < needed && n <= free {
                free -= n;
                picked.push(k);
            }
        }
        if picked.len() < needed {
            continue;
        }
        picked.sort_unstable();
        let mut which = vec![false; lend.colors.len()];
        let mut offset = vec![0u8; lend.colors.len()];
        let mut mask = 0u16;
        for &k in &picked {
            which[k] = true;
            offset[k] = palette.len() as u8;
            for &color in &lend.colors[k] {
                palette.push(color);
                mask |= 1 << palette.len();
            }
        }
        let cells = image
            .cells
            .iter()
            .zip(
                lend.cell_palettes
                    .iter()
                    .chain(std::iter::repeat(&usize::MAX)),
            )
            .map(|(&(number, cell), &k)| {
                if !which.get(k).copied().unwrap_or(false) {
                    return (number, cell);
                }
                let mut moved = cell;
                for v in moved.iter_mut().flatten().filter(|v| **v != 0) {
                    *v += offset[k];
                }
                (number, moved)
            })
            .collect();
        return Some(Lent {
            palette: c,
            which,
            mask,
            image: Image {
                tiles: image.tiles,
                cells,
                in_turns: image.in_turns,
            },
        });
    }
    None
}

/// The pictures at the end of the bank, and **the `shared` whole palettes
/// their colours go in**, from the last one down —the first takes palette
/// 7—: not added to the list, because a picture's colours are its own and
/// are uploaded with its fade, and from the top because the palettes 4 to 7
/// are the ones the console can blend. `None` if the map's palettes leave
/// fewer than that. After the timer or the drops, they start
/// two rows of sixteen later, rounded to a row of blocks.
///
/// **Pictures of 8x8 objects alone go narrow beside the last row of
/// blocks** when it leaves the columns for them —see [`narrow`]—, and
/// nothing came after the blocks: the third value says so, and whoever
/// numbered their objects' tiles numbers them again. In a row they would
/// start a row of blocks of their own, and a cache gives up a slot for
/// each block of that row: Desert Nightmare's warehouse, map 28, kept
/// 7 slots of 11 for 10 events in view with its pictures' 9 tiles in a
/// row, and keeps 10 with them beside three blocks (2026-12-04).
///
/// **First, at the second row of blocks**, when `first`: the rows the
/// caller kept for them before the characters past the first row —see
/// `slot_block` in the characters—, already in `tiles`.
pub fn picture_of_image(
    image: &Image,
    tiles: &mut Vec<u8>,
    palettes: &[Vec<Color>],
    previous_base: usize,
    shared: usize,
    first: bool,
) -> Option<(usize, usize, bool)> {
    if palettes.len() + shared > OBJ_PALETTES {
        return None;
    }
    if first {
        grow(tiles, BLOCK_ROW + image.tiles);
        for (number, cell) in &image.cells {
            put(tiles, BLOCK_ROW + number, cell);
        }
        return Some((BLOCK_ROW, shared, false));
    }
    if previous_base == 0 && image.tiles <= NARROW_TILES && !image.in_turns {
        if let Some(base) = beside_blocks(tiles.len() / 32, NARROW_COLUMNS) {
            // `beside_blocks` says the columns are free, not that the bank
            // reaches the last of their rows: it ends with its last block.
            let last = image.cells.iter().map(|(n, _)| narrow(*n)).max();
            grow(tiles, base + last.map_or(0, |n| n + 1));
            for (number, cell) in &image.cells {
                put(tiles, base + narrow(*number), cell);
            }
            return Some((base, shared, true));
        }
    }
    let base = if previous_base != 0 {
        (previous_base + 2 * 16).div_ceil(BLOCK_ROW) * BLOCK_ROW
    } else {
        rounded_to_row(tiles.len() / 32)
    };
    grow(tiles, base + image.tiles);
    for (number, cell) in &image.cells {
        put(tiles, base + number, cell);
    }
    Some((base, shared, false))
}

/// How many columns pictures that go narrow take: a block's.
const NARROW_COLUMNS: usize = 4;

/// The most tiles pictures that go narrow can have: four rows of
/// [`NARROW_COLUMNS`], a block's height. Pictures with a 32x32 object
/// reserve a whole row of blocks, so they never have this few.
pub const NARROW_TILES: usize = 4 * NARROW_COLUMNS;

/// Where tile `number` of pictures numbered in a row —8x8 objects alone,
/// the first at 0— goes when they go narrow: four to a row of the bank,
/// one under the other.
pub fn narrow(number: usize) -> usize {
    (number / NARROW_COLUMNS) * 16 + number % NARROW_COLUMNS
}

/// The first of `width` columns the last row of blocks leaves free to its
/// right, if a bank `tiles` long ends with blocks and they leave that many:
/// see [`strip_base`] for how it tells.
fn beside_blocks(tiles: usize, width: usize) -> Option<usize> {
    let row = tiles / BLOCK_ROW * BLOCK_ROW;
    let used = tiles - row;
    if used >= 3 * 16 + 4 && (used - 3 * 16).is_multiple_of(4) {
        let column = used - 3 * 16;
        if column + width <= 16 {
            return Some(row + column);
        }
    }
    None
}

/// The squares of 2x2 tiles the extras leave free beside the blocks, for
/// the looks of the events drawn with a tile —see `tiled.rs` in the crate—,
/// each by its first tile: its quarters are it, `+1`, `+16` and `+17`.
///
/// `blocks` is the bank's length before the extras, and `strips` the
/// strips two tiles tall they put in it —the timer's, the drops', the
/// sand's—, `(first tile, width)`. In each row of blocks a strip is in, or
/// in the last one if there is none: the columns the blocks leave free
/// —see [`strip_base`]—, in its top pair of rows past the strips, and in
/// its bottom pair whole. A strip does not lengthen the bank when it goes
/// beside the blocks, so its length alone cannot say this: the looks went
/// over Vampires Dawn's rain on its world map, and a row of blocks of their
/// own took four of the cache's slots on its Shannar for two looks.
pub fn spare_squares(blocks: usize, strips: &[(usize, usize)]) -> Vec<usize> {
    let last = blocks / BLOCK_ROW * BLOCK_ROW;
    let used = blocks - last;
    // The first column the blocks leave free in row of blocks `row`.
    let free_from = |row: usize| -> Option<usize> {
        if row > last {
            Some(0)
        } else if row == last && used >= 3 * 16 + 4 && (used - 3 * 16).is_multiple_of(4) {
            Some(used - 3 * 16)
        } else {
            None
        }
    };
    let mut rows: Vec<usize> = strips
        .iter()
        .map(|(at, _)| at / BLOCK_ROW * BLOCK_ROW)
        .collect();
    if rows.is_empty() {
        rows.push(last);
    }
    rows.sort_unstable();
    rows.dedup();
    let mut out = Vec::new();
    for row in rows {
        // An empty last row is free only with a strip in it: without one,
        // the pictures and the animation's box start there.
        let with_strip = strips
            .iter()
            .any(|(at, _)| at / BLOCK_ROW * BLOCK_ROW == row);
        let first = match free_from(row) {
            None if row == last && used == 0 && with_strip => 0,
            None => continue,
            Some(first) => first,
        };
        let past_strips = strips
            .iter()
            .filter(|(at, _)| at / BLOCK_ROW * BLOCK_ROW == row)
            .map(|(at, width)| at % 16 + width)
            .max()
            .unwrap_or(first)
            .max(first);
        for c in (past_strips.next_multiple_of(2)..16).step_by(2) {
            out.push(row + c);
        }
        for c in (first..16).step_by(2) {
            out.push(row + 32 + c);
        }
    }
    out
}

/// The one column a strip an odd number of them wide leaves over before the
/// squares beside it, by its first tile, as [`spare_squares`] takes `strips`:
/// two tiles, one over the other. Room for a look that draws only its left
/// half: see [`tile_looks`].
pub fn spare_columns(strips: &[(usize, usize)]) -> Vec<usize> {
    strips
        .iter()
        .map(|(at, width)| at + width)
        .filter(|&next| next % 2 == 1)
        .filter(|&next| !strips.iter().any(|(at, _)| *at == next))
        .collect()
}

/// The looks' tiles —four each, in the order of their quarters— in the
/// `spare` squares first, and the rest in whole rows of blocks past the
/// bank and past those, sixteen squares to a row: the first tile of each.
///
/// **If the squares are not enough, the looks that draw only their left half
/// go in the spare `columns`**, whose right side is somebody else's: the
/// console draws no quarter with nothing in it. Ib's map 107 has a look more
/// than its squares, a chain two tiles tall, and the row of blocks it opened
/// left five letters of a scene without a slot.
///
/// Last of the extras: a map without such events keeps its bank as it was.
pub fn tile_looks(
    tiles: &mut Vec<u8>,
    looks: &[[Vec<u8>; 4]],
    spare: &[usize],
    columns: &[usize],
) -> Vec<usize> {
    let blank = |tile: &[u8]| tile.iter().all(|&b| b == 0);
    let mut narrow: BTreeMap<usize, usize> = BTreeMap::new();
    if looks.len() > spare.len() {
        let halves = (0..looks.len()).filter(|&k| blank(&looks[k][1]) && blank(&looks[k][3]));
        narrow.extend(halves.zip(columns.iter().copied()));
    }
    let wide: Vec<&[Vec<u8>; 4]> = (looks.iter().enumerate())
        .filter(|(k, _)| !narrow.contains_key(k))
        .map(|(_, look)| look)
        .collect();
    let mut squares = in_squares(tiles, &wide, spare).into_iter();
    (looks.iter().enumerate())
        .map(|(k, look)| match narrow.get(&k) {
            None => squares.next().expect("a square for each"),
            Some(&column) => {
                for (number, tile) in [(column, &look[0]), (column + 16, &look[2])] {
                    grow(tiles, number + 1);
                    tiles[number * 32..(number + 1) * 32].copy_from_slice(tile);
                }
                column
            }
        })
        .collect()
}

/// [`tile_looks`], each in a square.
fn in_squares(tiles: &mut Vec<u8>, looks: &[&[Vec<u8>; 4]], spare: &[usize]) -> Vec<usize> {
    let mut at: Vec<usize> = spare.iter().copied().take(looks.len()).collect();
    let mut next = rounded_to_row(tiles.len() / 32);
    if let Some(&most) = spare.iter().max() {
        next = next.max(most / BLOCK_ROW * BLOCK_ROW + BLOCK_ROW);
    }
    while at.len() < looks.len() {
        for pair in [0, 32] {
            for c in (0..16).step_by(2) {
                at.push(next + pair + c);
            }
        }
        next += BLOCK_ROW;
    }
    at.truncate(looks.len());
    for (base, quarters) in at.iter().zip(looks) {
        for (k, tile) in quarters.iter().enumerate() {
            let number = base + [0, 1, 16, 17][k];
            grow(tiles, number + 1);
            tiles[number * 32..(number + 1) * 32].copy_from_slice(tile);
        }
    }
    at
}

/// The battle animation's box at the end of the bank: its tiles, left
/// blank —the console uploads each frame—, and a palette, with how many of
/// its entries are the animations', its last ones. A whole one, the first
/// free under the `top` the pictures took; or, with none free, **one no
/// character is drawn with** —those from `own_from` on, which the timer's
/// digits, the drops or the grains opened—, the one with most entries
/// left: what is in it stays, and the console writes the animation's
/// colours over the rest. `None` without a palette.
pub fn map_animation(
    tiles: &mut Vec<u8>,
    palettes: &[Vec<Color>],
    top: usize,
    high: bool,
    own_from: usize,
) -> Option<(usize, usize, usize)> {
    // On a map whose characters went to 4 to 7 —`deal_high`—, the first of
    // 0 to 3 nobody took.
    let low = high
        .then(|| {
            (0..crate::sprites::split::MIXED_FIRST)
                .find(|&n| palettes.get(n).is_some_and(Vec::is_empty))
        })
        .flatten();
    let mut which = low.unwrap_or(palettes.len());
    let mut colors = OBJ_COLORS;
    if low.is_none() && which + top >= OBJ_PALETTES {
        let left = |n: &usize| OBJ_COLORS.saturating_sub(palettes[*n].len());
        // The first of the ones with most left.
        which = (own_from..palettes.len().min(OBJ_PALETTES.saturating_sub(top)))
            .rev()
            .max_by_key(left)?;
        colors = left(&which);
        if colors == 0 {
            return None;
        }
    }
    let base = rounded_to_row(tiles.len() / 32);
    grow(tiles, base + ANIMATION_TILES);
    Some((base, which, colors))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box takes the first free palette, whole; with the eight taken,
    /// what is left of the one no character is drawn with that has most
    /// left; and nothing when there is none, or none with an entry.
    #[test]
    fn the_box_shares_a_palette_no_character_is_drawn_with() {
        let full = vec![[1u8, 2, 3]; OBJ_COLORS];
        let seven = vec![full.clone(); 7];
        let mut tiles = Vec::new();
        assert_eq!(
            map_animation(&mut tiles, &seven, 0, false, 7),
            Some((0, 7, OBJ_COLORS))
        );
        // The timer's digits opened the eighth, with two colours.
        let mut eight = seven.clone();
        eight.push(vec![[0, 0, 0], [31, 31, 31]]);
        assert_eq!(
            map_animation(&mut tiles, &eight, 0, false, 7),
            Some((64, 7, OBJ_COLORS - 2))
        );
        // The eight are the characters'.
        assert_eq!(map_animation(&mut tiles, &eight, 0, false, 8), None);
        // The pictures took it from the top.
        assert_eq!(map_animation(&mut tiles, &eight, 1, false, 7), None);
        // It has no entry left.
        let mut none_left = seven.clone();
        none_left.push(full.clone());
        assert_eq!(map_animation(&mut tiles, &none_left, 0, false, 7), None);
        // Of two, the one with most left.
        let mut two = vec![full.clone(); 6];
        two.push(vec![[0, 0, 0]; 5]);
        two.push(vec![[0, 0, 0]; 3]);
        assert_eq!(
            map_animation(&mut tiles, &two, 0, false, 6),
            Some((128, 7, OBJ_COLORS - 3))
        );
    }

    /// Beside a last row of two blocks, eight columns are free: four
    /// squares in its top pair of rows and four in its bottom one.
    #[test]
    fn the_looks_go_beside_the_last_blocks() {
        let two_blocks = 64 + 3 * 16 + 8;
        assert_eq!(
            spare_squares(two_blocks, &[]),
            [72, 74, 76, 78, 104, 106, 108, 110]
        );
        // The drops beside them take three columns of the top pair.
        assert_eq!(
            spare_squares(two_blocks, &[(72, 3)]),
            [76, 78, 104, 106, 108, 110]
        );
        // A strip in a row of its own leaves the rest of it.
        let strip = spare_squares(64 + 16 + 3, &[(128, 14)]);
        assert_eq!(strip[..2], [142, 160]);
        assert_eq!(strip.len(), 9);
        // A bank that ends on a row has none, unless a strip starts it.
        assert!(spare_squares(128, &[]).is_empty());
        assert_eq!(spare_squares(128, &[(128, 3)]).len(), 6 + 8);
        assert!(spare_squares(64 + 20, &[]).is_empty());
    }

    #[test]
    fn the_looks_past_the_spare_squares_go_in_rows_of_blocks() {
        let mut tiles = vec![0u8; 128 * 32];
        let look = [vec![1u8; 32], vec![2u8; 32], vec![3u8; 32], vec![4u8; 32]];
        let at = tile_looks(&mut tiles, &vec![look; 3], &[70, 102], &[]);
        assert_eq!(at, [70, 102, 128]);
        assert_eq!(tiles[71 * 32], 2);
        assert_eq!(tiles[118 * 32], 3);
    }

    /// A look with nothing on its right goes in the column the drops leave
    /// before the squares, if they are not enough, and touches nobody's.
    #[test]
    fn half_a_look_goes_in_the_column_a_strip_leaves() {
        let strips = [(128, 3)];
        assert_eq!(spare_columns(&strips), [131]);
        assert!(
            spare_columns(&[(128, 11), (139, 3)]).is_empty(),
            "side by side"
        );
        let whole = [vec![1u8; 32], vec![2u8; 32], vec![3u8; 32], vec![4u8; 32]];
        let half = [vec![5u8; 32], vec![0u8; 32], vec![6u8; 32], vec![0u8; 32]];
        let mut tiles = vec![9u8; 192 * 32];
        let looks = [whole.clone(), half.clone(), whole.clone()];
        let at = tile_looks(&mut tiles, &looks, &[132, 134], &[131]);
        assert_eq!(at, [132, 131, 134]);
        assert_eq!((tiles[131 * 32], tiles[147 * 32]), (5, 6));
        assert_eq!((tiles[132 * 32], tiles[148 * 32]), (1, 3));
        // With squares for all of them, as ever.
        let at = tile_looks(&mut tiles, &looks, &[132, 134, 136], &[131]);
        assert_eq!(at, [132, 134, 136]);
    }

    #[test]
    fn a_look_writes_its_four_quarters_in_its_square() {
        let mut tiles = vec![0u8; 128 * 32];
        let look = [vec![1u8; 32], vec![2u8; 32], vec![3u8; 32], vec![4u8; 32]];
        let at = tile_looks(&mut tiles, &[look], &[], &[]);
        assert_eq!(at, [128]);
        assert_eq!(tiles.len(), 146 * 32);
        for (k, number) in [128, 129, 144, 145].into_iter().enumerate() {
            assert_eq!(tiles[number * 32], k as u8 + 1);
        }
    }

    /// The timer's eleven glyphs in two colours, black and pure red, like
    /// the System's.
    fn glyphs() -> Picture {
        let mut picture = Picture::transparent(88, 16);
        for (i, px) in picture.rgba.chunks_mut(4).enumerate() {
            if i % 3 != 0 {
                px.copy_from_slice(if i % 2 == 0 {
                    &[248, 0, 0, 255]
                } else {
                    &[0, 0, 0, 255]
                });
            }
        }
        picture
    }

    /// The one way of drawing two colours.
    fn looks() -> Vec<TimerLook> {
        timer_looks(&glyphs(), TIMER_MIN_COLORS).unwrap()
    }

    /// Glyphs shaded from red to white in eight steps, a black shadow
    /// beside them.
    fn shaded() -> Picture {
        let mut picture = Picture::transparent(88, 16);
        for y in 0..16 {
            for x in 0..88 {
                let c = match x % 4 {
                    0 => [0, 0, 0],
                    _ => [248, (y / 2 * 32) as u8, (y / 2 * 32) as u8],
                };
                let at = (y * 88 + x) * 4;
                picture.rgba[at..at + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        picture
    }

    /// Made-up palettes, with colours the timer does not use.
    fn palettes(colors: u8, how_many: u8) -> Vec<Vec<Color>> {
        (0..how_many)
            .map(|i| (0..colors).map(|k| [1, i, k]).collect())
            .collect()
    }

    /// With the eight palettes taken but with room, the digits go into one
    /// that exists and none is added.
    #[test]
    fn the_digits_go_into_a_palette_that_exists() {
        let mut p = palettes(13, 8);
        let mut tiles = vec![0; 32 * 64];
        let which = timer_digits(
            &glyphs(),
            &looks(),
            &mut tiles,
            &mut p,
            &BTreeSet::new(),
            OBJ_PALETTES,
            false,
        )
        .unwrap()
        .palette;
        assert_eq!(p.len(), OBJ_PALETTES);
        assert!(p[which].len() <= OBJ_COLORS);
    }

    /// The looks go from every colour to the fewest, one less each time, and
    /// each paints with colours the glyphs have. Asked for more than they
    /// have, only the whole one.
    #[test]
    fn the_looks_go_down_to_the_fewest_colours() {
        let looks = timer_looks(&shaded(), 4).unwrap();
        let many: Vec<usize> = looks.iter().map(|l| look_colors(l).len()).collect();
        assert_eq!(many, [9, 8, 7, 6, 5, 4]);
        let own = timer_colors(&shaded());
        assert!(looks[0].iter().all(|(c, drawn)| c == drawn));
        for look in &looks {
            assert_eq!(look.keys().copied().collect::<Vec<_>>(), own);
            assert!(look_colors(look).iter().all(|c| own.contains(c)));
        }
        assert_eq!(timer_looks(&shaded(), 15).unwrap().len(), 1);
        assert_eq!(timer_looks(&glyphs(), 4).unwrap().len(), 1);
    }

    /// With the eight palettes taken and no room for all the digits'
    /// colours, they are drawn with as many as the roomiest has room for,
    /// all of them the System's: here ten are taken, and five are left.
    #[test]
    fn with_no_room_for_all_its_colours_the_timer_is_drawn_in_fewer() {
        let mut p = palettes(15, 8);
        p[6].truncate(10);
        let mut tiles = vec![0; 32 * 64];
        let at = timer_digits(
            &shaded(),
            &timer_looks(&shaded(), 4).unwrap(),
            &mut tiles,
            &mut p,
            &BTreeSet::new(),
            OBJ_PALETTES,
            false,
        )
        .unwrap();
        assert_eq!(at.palette, 6);
        assert!(!at.lent);
        assert_eq!(p[6].len(), OBJ_COLORS);
        assert_eq!(look_colors(&at.look).len(), 5);
        assert_eq!(timer_mask(&look_colors(&at.look), &p[6]), 0b11111 << 11);
    }

    /// With the eight full the timer is lent the palette that draws it with
    /// the least change, as a character would be, and none grows: here the
    /// one with black and a red close to the System's. Until 2026-10-14
    /// this stopped the conversion.
    #[test]
    fn with_the_eight_full_the_timer_is_lent_the_closest() {
        let mut p = palettes(15, 8);
        p[5][3] = [0, 0, 0];
        p[5][9] = [29, 2, 1];
        let before = p.clone();
        let mut tiles = vec![0; 32 * 64];
        let at = timer_digits(
            &glyphs(),
            &looks(),
            &mut tiles,
            &mut p,
            &BTreeSet::from([0, 1]),
            OBJ_PALETTES,
            false,
        )
        .unwrap();
        let (base, which) = (at.base, at.palette);
        assert_eq!(which, 5);
        assert!(at.lent);
        assert_eq!(p, before, "no palette grows");
        // Glyph 0's first row, as the System draws it: entry 4 for black and
        // entry 10 for red.
        let mask = timer_mask(&look_colors(&at.look), &p[5]);
        assert_eq!(mask, 1 << 4 | 1 << 10);
        let row: Vec<u8> = (0..8)
            .map(|x| {
                let bit = 7 - x;
                (0..4)
                    .map(|plane| {
                        let byte = tiles[base * 32 + [0, 1, 16, 17][plane]];
                        (byte >> bit & 1) << plane
                    })
                    .sum()
            })
            .collect();
        let want: Vec<u8> = (0..8)
            .map(|x| match (x % 3, x % 2) {
                (0, _) => 0,
                (_, 0) => 10,
                _ => 4,
            })
            .collect();
        assert_eq!(row, want);
    }

    /// With the eight full and all of them the leaders', there is nothing
    /// to lend, and it says so.
    #[test]
    fn if_every_palette_is_a_leaders_it_says_so() {
        let mut p = palettes(15, 8);
        let mut tiles = vec![0; 32 * 64];
        let leaders: BTreeSet<usize> = (0..8).collect();
        assert!(timer_digits(
            &glyphs(),
            &looks(),
            &mut tiles,
            &mut p,
            &leaders,
            OBJ_PALETTES,
            false
        )
        .is_err());
    }

    /// The console overwrites the leaders' slot with the colours of whoever
    /// leads, so a digit there would lose its red: the first palette with
    /// room is skipped if it is a leader's. No map of the game reaches this
    /// path, which is why it is made up.
    #[test]
    fn the_timer_does_not_land_in_a_leaders_slot() {
        let mut p = vec![
            (0..4).map(|k| [1, 1, k]).collect(),
            (0..4).map(|k| [2, 2, k]).collect(),
        ];
        let mut tiles = vec![0; 32 * 64];
        let which = timer_digits(
            &glyphs(),
            &looks(),
            &mut tiles,
            &mut p,
            &BTreeSet::from([0]),
            OBJ_PALETTES,
            false,
        )
        .unwrap()
        .palette;
        assert_eq!(which, 1);
    }

    /// With the eight palettes full the drops are lent the one whose
    /// nearest colours are closest, never a leader's, and drawn with those
    /// entries; one with room for a grey takes it in. Until 2026-10-17
    /// such a map drew no rain.
    #[test]
    fn with_the_eight_full_the_drops_are_lent_the_closest() {
        let mut p = palettes(15, 8);
        p[0] = RAIN_COLORS
            .iter()
            .copied()
            .chain((3..15).map(|k| [9, 9, k]))
            .collect();
        p[4][0] = [15, 15, 17];
        p[4][1] = [7, 7, 7];
        p[6].pop();
        p[6][0] = [16, 16, 18];
        p[6][1] = [6, 6, 7];
        let mut tiles = vec![0; 32 * 64];
        let (base, which) =
            rain_drops(&mut tiles, &mut p, &BTreeSet::from([0]), None, OBJ_PALETTES).unwrap();
        assert_eq!(
            which, 6,
            "two greys and room for the third beat two near ones"
        );
        assert_eq!(p[6].len(), OBJ_COLORS);
        assert!(RAIN_COLORS.iter().all(|c| p[6].contains(c)));
        // Without palette 6's room, 4 is the closest: drawn with its own
        // entries, and it does not grow.
        let mut p = palettes(15, 8);
        p[4][0] = [15, 15, 17];
        p[4][1] = [7, 7, 7];
        let before = p.clone();
        let (_, which) =
            rain_drops(&mut tiles, &mut p, &BTreeSet::new(), None, OBJ_PALETTES).unwrap();
        assert_eq!(which, 4);
        assert_eq!(p, before);
        // The top half of the lightest grey's tile: entry 1, [15, 15, 17].
        let pixel = |tile: usize, x: usize, y: usize| -> u8 {
            let bit = 7 - x;
            (0..4)
                .map(|plane| (tiles[tile * 32 + [0, 1, 16, 17][plane] + 2 * y] >> bit & 1) << plane)
                .sum()
        };
        assert_eq!(pixel(base, 3, 0), 1);
        // And with every palette a leader's, no rain.
        let mut p = palettes(15, 8);
        assert!(rain_drops(&mut tiles, &mut p, &(0..8).collect(), None, OBJ_PALETTES).is_none());
    }

    /// The other palette the console uploads again untinted is the
    /// timer's: the digits go above the screen's tint and the rain below
    /// it, so a drop in there would stay grey on a tinted screen.
    #[test]
    fn the_drops_do_not_land_in_the_timers_palette() {
        let mut p = vec![
            (0..4).map(|k| [1, 1, k]).collect(),
            (0..4).map(|k| [2, 2, k]).collect(),
        ];
        let mut tiles = vec![0; 32 * 64];
        let (base, which) = rain_drops(
            &mut tiles,
            &mut p,
            &BTreeSet::new(),
            Some((64, 0)),
            OBJ_PALETTES,
        )
        .unwrap();
        assert_eq!(base, 64 + TIMER_GLYPHS);
        assert_ne!(which, 0);
    }

    /// The mask names the entries the glyphs were painted with: a palette
    /// that already had one of the timer's colours keeps it where it was,
    /// and the other is appended.
    #[test]
    fn the_mask_is_where_the_digits_colours_ended_up() {
        let mut p = vec![vec![[9, 9, 9], [0, 0, 0], [5, 5, 5]]];
        let mut tiles = vec![0; 32 * 64];
        let which = timer_digits(
            &glyphs(),
            &looks(),
            &mut tiles,
            &mut p,
            &BTreeSet::new(),
            OBJ_PALETTES,
            false,
        )
        .unwrap()
        .palette;
        assert_eq!(p[which], [[9, 9, 9], [0, 0, 0], [5, 5, 5], [31, 0, 0]]);
        // Black is entry 2 and red entry 4, counting the transparent one.
        assert_eq!(timer_mask(&timer_colors(&glyphs()), &p[which]), 0b10100);
    }

    /// A strip goes into the columns the last row of blocks leaves free,
    /// and to the next row when they are not enough or the row is whole.
    #[test]
    fn a_strip_goes_where_the_last_row_of_blocks_has_room() {
        // Blocks 0 to 4: block 4 alone in the second row, columns 4 to 15 free.
        let five = 64 + 3 * 16 + 4;
        assert_eq!(strip_base(five, RAIN_TILES), 64 + 4);
        assert_eq!(strip_base(five, TIMER_GLYPHS), 64 + 4);
        assert_eq!(strip_base(five, TIMER_GLYPHS + RAIN_TILES), 128);
        // Blocks 0 to 6: columns 12 to 15, room for the drops alone.
        let seven = 64 + 8 + 3 * 16 + 4;
        assert_eq!(strip_base(seven, RAIN_TILES), 64 + 12);
        assert_eq!(strip_base(seven, TIMER_GLYPHS), 128);
        // A whole row, or nothing: the next row starts there.
        assert_eq!(strip_base(128, RAIN_TILES), 128);
        assert_eq!(strip_base(0, RAIN_TILES), 0);
        // A bank cut short is not looked into.
        assert_eq!(strip_base(70, RAIN_TILES), 128);
    }

    /// Pictures of 8x8 objects alone go four to a row in the columns the
    /// last row of blocks leaves, and the bank does not grow; in a row of
    /// their own when the last row is whole, after another extra, or when
    /// they have a 32x32 object.
    #[test]
    fn small_pictures_go_narrow_beside_the_blocks() {
        let cell = |v: u8| [[v; 8]; 8];
        let nine = Image {
            tiles: 9,
            cells: (0..9).map(|n| (n, cell(n as u8 + 1))).collect(),
            in_turns: false,
        };
        let p = palettes(4, 2);
        // Blocks 0 to 10: block 11's place, columns 12 to 15 of the third
        // row, is free.
        let eleven = 128 + 8 + 3 * 16 + 4;
        let mut tiles = vec![0; 32 * eleven];
        assert_eq!(
            picture_of_image(&nine, &mut tiles, &p, 0, 1, false),
            Some((128 + 12, 1, true))
        );
        assert_eq!(tiles.len(), 32 * eleven);
        for n in 0..9 {
            let at = 128 + 12 + narrow(n);
            let mut want = vec![0; 32];
            put(&mut want, 0, &cell(n as u8 + 1));
            assert_eq!(tiles[32 * at..32 * (at + 1)], want[..]);
        }
        assert_eq!(narrow(8), 2 * 16);
        // More than twelve reach the block's last row, past the end of a bank
        // that stops at its last block's: the bank grows for them.
        let sixteen = Image {
            tiles: 16,
            cells: (0..16).map(|n| (n, cell(n as u8 % 15 + 1))).collect(),
            in_turns: false,
        };
        let mut tiles = vec![0; 32 * eleven];
        assert_eq!(
            picture_of_image(&sixteen, &mut tiles, &p, 0, 1, false),
            Some((128 + 12, 1, true))
        );
        assert_eq!(tiles.len(), 32 * 192);
        // Twelve blocks: the row is whole.
        let mut tiles = vec![0; 32 * 192];
        assert_eq!(
            picture_of_image(&nine, &mut tiles, &p, 0, 1, false),
            Some((192, 1, false))
        );
        // After the drops, or with a block of their own: a row of their own.
        let mut tiles = vec![0; 32 * eleven];
        assert_eq!(
            picture_of_image(&nine, &mut tiles, &p, 128 + 12, 1, false),
            Some((192, 1, false))
        );
        let with_a_block = Image {
            tiles: 64,
            ..nine.clone()
        };
        let mut tiles = vec![0; 32 * eleven];
        assert_eq!(
            picture_of_image(&with_a_block, &mut tiles, &p, 0, 1, false),
            Some((192, 1, false))
        );
        // Nor the ones that take turns, which go up in a row.
        let in_turns = Image {
            in_turns: true,
            ..nine.clone()
        };
        let mut tiles = vec![0; 32 * eleven];
        assert_eq!(
            picture_of_image(&in_turns, &mut tiles, &p, 0, 1, false),
            Some((192, 1, false))
        );
    }

    /// First, they go at the second row of blocks whatever the bank holds
    /// —the caller kept it for them— and never narrow; the bank grows only
    /// if it ended before them.
    #[test]
    fn first_the_pictures_go_at_the_second_row() {
        let cell = |v: u8| [[v; 8]; 8];
        let nine = Image {
            tiles: 9,
            cells: (0..9).map(|n| (n, cell(n as u8 + 1))).collect(),
            in_turns: false,
        };
        let p = palettes(4, 2);
        let mut tiles = vec![0; 32 * 320];
        assert_eq!(
            picture_of_image(&nine, &mut tiles, &p, 0, 1, true),
            Some((64, 1, false))
        );
        assert_eq!(tiles.len(), 32 * 320);
        let mut want = vec![0; 32];
        put(&mut want, 0, &cell(9));
        assert_eq!(tiles[32 * (64 + 8)..32 * (64 + 9)], want[..]);
        let mut tiles = vec![0; 32 * 16];
        picture_of_image(&nine, &mut tiles, &p, 0, 1, true);
        assert_eq!(tiles.len(), 32 * (64 + 9));
    }

    /// The drops in the free columns of the last row: the bank does not
    /// grow, and they go at the top of the first free block.
    #[test]
    fn the_drops_take_no_row_of_their_own() {
        let mut p = palettes(4, 2);
        let blocks = 64 + 3 * 16 + 4;
        let mut tiles = vec![0; 32 * blocks];
        let (base, _) =
            rain_drops(&mut tiles, &mut p, &BTreeSet::new(), None, OBJ_PALETTES).unwrap();
        assert_eq!(base, 64 + 4);
        assert_eq!(tiles.len(), 32 * blocks);
    }

    /// The glyphs start at a row of blocks, eleven across and two tiles
    /// tall.
    #[test]
    fn the_digits_start_at_a_row_of_blocks() {
        let mut p = palettes(4, 2);
        let mut tiles = vec![0; 32 * 70];
        let base = timer_digits(
            &glyphs(),
            &looks(),
            &mut tiles,
            &mut p,
            &BTreeSet::new(),
            OBJ_PALETTES,
            false,
        )
        .unwrap()
        .base;
        assert_eq!(base, 128);
        assert_eq!(tiles.len(), (base + 16 + TIMER_GLYPHS) * 32);
    }

    /// The grains' four colours go new and in a row into the first palette
    /// with room that is not a leader's, their square after the timer's
    /// glyphs in its two rows, and each tile has its two pixels in the
    /// corner with its colour's entry.
    #[test]
    fn the_grains_go_new_and_in_a_row_after_the_timer() {
        let mut p = palettes(12, 3);
        p[1].truncate(8);
        p[2].truncate(4);
        let leaders = BTreeSet::from([1]);
        let mut tiles = vec![0; 32 * (64 + 16 + TIMER_GLYPHS)];
        let (base, which, first) = sand_grains(
            &mut tiles,
            &mut p,
            &leaders,
            Some((64, TIMER_GLYPHS)),
            OBJ_PALETTES,
        )
        .unwrap();
        assert_eq!((base, which, first), (64 + TIMER_GLYPHS, 2, 5));
        assert_eq!(p[2][4..], SAND_COLORS);
        for (hue, number) in [base, base + 1, base + 16, base + 17]
            .into_iter()
            .enumerate()
        {
            let mut cell = [[0u8; 8]; 8];
            cell[0][0] = (first + hue) as u8;
            cell[1][0] = (first + hue) as u8;
            assert_eq!(tiles[number * 32..(number + 1) * 32], pack_tile(&cell, 4));
        }
    }

    /// Without four free entries but in the leaders' palette, a new palette
    /// if the cap lets it, and none if not: then the grains are not drawn.
    #[test]
    fn the_grains_take_a_new_palette_only_under_the_cap() {
        let mut p = palettes(12, 2);
        let mut tiles = Vec::new();
        let at = sand_grains(&mut tiles, &mut p, &BTreeSet::new(), None, 3).unwrap();
        assert_eq!((at.1, at.2), (2, 1));
        let mut p = palettes(12, 2);
        assert!(sand_grains(&mut tiles, &mut p, &BTreeSet::new(), None, 2).is_none());
        assert_eq!(p.len(), 2);
    }

    /// A picture's palette goes into the free entries of a character's
    /// that is not closed, its colours appended even if the palette has
    /// one of them, and only its cells move to them.
    #[test]
    fn a_pictures_palette_goes_in_the_free_entries_of_an_open_character_palette() {
        let lend = PictureLend {
            colors: vec![vec![[31, 0, 0], [1, 0, 3]], vec![[0, 31, 0]]],
            lendable: vec![true, false],
            cell_palettes: vec![0, 1, usize::MAX],
        };
        let cell = |v: u8| {
            let mut c = [[0u8; 8]; 8];
            c[0][0] = v;
            c[0][1] = v.saturating_sub(1);
            c
        };
        let image = Image {
            tiles: 3,
            cells: vec![(0, cell(2)), (1, cell(1)), (2, cell(1))],
            in_turns: false,
        };
        // Palette 0 is full, 1 is closed —flashed—, 2 has room for two.
        let mut p = vec![
            palettes(15, 1).remove(0),
            palettes(3, 1).remove(0),
            palettes(13, 1).remove(0),
        ];
        p[1][0] = [9, 9, 9];
        let closed = BTreeSet::from([1]);
        let lent = lend_pictures(&lend, &image, &mut p, &closed, 1).unwrap();
        assert_eq!(lent.palette, 2);
        assert_eq!(lent.which, [true, false]);
        assert_eq!(p[2].len(), 15);
        assert_eq!(
            p[2][13..],
            [[31, 0, 0], [1, 0, 3]],
            "appended, though palette 2 has [1, 0, 3]"
        );
        assert_eq!(lent.mask, 0b1100_0000_0000_0000, "entries 14 and 15");
        // Its cell's 2 and 1 are entries 15 and 14; the other palette's
        // cell and the shared one keep theirs.
        assert_eq!(lent.image.cells[0].1[0][..2], [15, 14]);
        assert_eq!(lent.image.cells[1].1[0][..2], [1, 0]);
        assert_eq!(lent.image.cells[2].1[0][..2], [1, 0]);
        // With palette 2 closed too, none takes it, and nothing is added.
        let mut p = vec![palettes(15, 1).remove(0), palettes(13, 1).remove(0)];
        assert!(lend_pictures(&lend, &image, &mut p, &BTreeSet::from([1]), 1).is_none());
        assert_eq!(p[1].len(), 13);
        // Nor two palettes when only one may.
        let mut p = palettes(3, 2);
        assert!(lend_pictures(&lend, &image, &mut p, &BTreeSet::new(), 2).is_none());
    }
}
