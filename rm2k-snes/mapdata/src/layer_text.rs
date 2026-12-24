//! A message without its background over the layer above: what the build
//! decides for it.
//!
//! On the lines a window without its background draws on, BG2 is the
//! window's own plane, and the console carries the map's layer above into
//! it —see `msg_layer_*` in the runtime's `message_layer.s`—: the cells
//! without letters take the layer's tilemap entries, and the cells with
//! letters are composed from the layer's pixels with the glyph over them.
//! The glyph comes from the composer's tables, which carry the window's
//! entries —the twelve rows' and the shadow's—, so a cell with letters
//! needs those entries to hold the text's colours in the palette it is
//! drawn with.
//!
//! **That palette is the text's, not the layer's**: a copy of the layer's
//! palette with the text's colours at the window's indices, in a BG palette
//! the map leaves free just under the layer's. The runtime builds it from
//! the layer's tinted colours and the window's untinted ones, so the tint
//! reaches the layer and not the letters, as in RM2k. Putting the text's
//! colours in the layer's own palette would have left, under a tint,
//! either the letters on the layer tinted or every pixel of the layer with
//! those colours untinted all over the map —ABL's memory, on maps 5 and 6,
//! goes under a sepia tone—.
//!
//! What this decides, per map:
//!
//! * **Which of the layer's colours sit at the text's indices.** If the
//!   palette has room, none: the layer's colours move off them, and the
//!   cells with letters show the layer exactly. If it does not, the
//!   layer's colours nearest the text's go there, and inside those cells
//!   they show as the text's: taro's rule, "the text keeps its exact
//!   colours and the nearest entries of the layer give way" (2026-10-19).
//!   Never onto the box's ink, which each box sets to a colour of its own.
//!   It is a permutation of each palette, and of the pixels of the tiles
//!   drawn with it: outside the cells with letters nothing changes.
//! * **Which BG palettes the text's copies go in**: as many as the layer
//!   has, right under its own, if the background does not reach them.
//!   Otherwise none, and the map keeps the window's old look: the letters
//!   in the window's palette, over nothing.

use crate::request::{Emit, Map};
use crate::snes::COLORS_PER_PALETTE;

/// The BG palettes of the lower half of colour memory.
const BG_PALETTES: usize = 8;
/// A tile's bytes at four bits.
const TILE_BYTES: usize = 32;
/// Where a block's four cells of the layer above start: see
/// [`crate::materials::BLOCK_BYTES`].
const BLOCK_ABOVE: usize = 8;

/// The text's entries in the window's palette, with their colours: the
/// glyph's rows' and the shadow's, as the composer's tables index them.
pub struct Text {
    pub entries: Vec<(usize, u16)>,
    /// The ones of them that are the box's inks, if its boxes type colours:
    /// their words are each box's, so no colour of the layer is near them.
    pub inks: Vec<usize>,
    /// Whether a map whose layer would lose a colour to them keeps it beside
    /// the letters alone: `[graphics] layer_under_coloured_text = "exact"`.
    pub exact: bool,
}

impl Text {
    /// From the screens' answer: the window's `color`, `shadow` and `cgram`.
    ///
    /// In a cartridge whose boxes type colours, `None` unless its project
    /// asks for the layer there —`coloured`, `[graphics]
    /// layer_under_coloured_text`—: the runtime's side of it takes room not
    /// every game has (taro's, 2026-12-21). And if it asks, also every entry
    /// a colour's glyph rows can take: the box's **ink**, whose word each box
    /// sets —the runtime writes it into the copies too, `layer_ink`—, and
    /// the window's nearest of the colours that do not have it. Until
    /// 2026-12-20 no such cartridge baked anything: taro saw The Longing
    /// Ribbon's walls go on every line of text.
    pub fn of(screens: &rm2k_snes_screens::answer::Answer, coloured: bool) -> Option<Text> {
        let window = &screens.window.system;
        if window.ink > 0 && !coloured {
            return None;
        }
        let inks: Vec<usize> = (0..window.ink_entries)
            .map(|n| usize::from(window.ink) - n)
            .collect();
        let cgram = &window.cgram;
        let mut indices: Vec<usize> = window.color.iter().map(|&c| c.into()).collect();
        indices.push(window.shadow.into());
        if window.ink > 0 {
            indices.extend(&inks);
            for ink in &window.inks {
                indices.extend(ink.inked.iter().chain(&ink.plain).map(|&c| usize::from(c)));
            }
        }
        indices.sort_unstable();
        indices.dedup();
        let entries = indices
            .into_iter()
            .filter(|&i| (1..COLORS_PER_PALETTE).contains(&i))
            .map(|i| (i, cgram.get(i).copied().unwrap_or(0)))
            .collect();
        Some(Text {
            entries,
            inks,
            exact: false,
        })
    }

    /// The indices as a bit mask, the runtime's `LAYER_TEXT_ENTRIES`.
    pub fn mask(&self) -> u16 {
        self.entries.iter().fold(0, |m, (i, _)| m | 1 << i)
    }
}

/// The byte of `layer_texts` for a map whose layer keeps the text in its
/// own palettes: no copies.
pub const IN_PLACE: u8 = 0x80;

/// And for one whose palettes have no room for the text, where the window
/// carries the layer in the cells without letters alone: a letter goes over
/// nothing, in the window's palette, and the rest of its line keeps the
/// roofs and the walls. The runtime's `LAYER_TILES_ONLY`. Until 2026-12-20
/// such a map lost the layer on the whole line: The Longing Ribbon's walls
/// beside "You wish to enter", taro saw. And a map whose panorama is BG2, in
/// mode 3, since 2026-12-22, where the panorama is what is carried.
pub const TILES_ONLY: u8 = 0x40;

/// What [`bake`] did to a map.
#[derive(Debug, PartialEq, Eq)]
pub enum Baked {
    /// The layer's palettes had room: the text's colours sit at their
    /// entries, which no pixel of the layer uses. Nothing changes.
    InPlace,
    /// The text's copies, under the layer's palettes; `gave` colours of
    /// the layer sit at the text's entries and show as the text's inside
    /// the cells with letters, `far` apart at most as [`distance`] says.
    Copies { gave: usize, far: u32 },
    /// No room for copies: `merged` colours of the layer were merged into
    /// their nearest to leave the text's entries to the text, in the
    /// layer's own palettes.
    Merged { merged: usize, far: u32 },
    /// Its panorama is what the window's lines cover: its cells beside the
    /// letters, and nothing under them.
    Panorama,
}

/// Every map that can show a message without its background: each one's [`Map::layer_text`], and its palettes and tiles
/// arranged. What it says goes to the converter's log.
pub fn bake_all(request: &mut Emit) -> Vec<String> {
    let mut notes = Vec::new();
    if !request.transparent_messages {
        return notes;
    }
    let Some(mut text) = Text::of(&request.screens, request.layer_under_coloured_text) else {
        return notes;
    };
    text.exact = request.layer_under_text_exact;
    let reserved = crate::cgram::cgram_reserved(request.window_colors) as usize;
    // Only the maps that can show one: until 2026-12-24 it was every map of
    // the cartridge, and three of A Blurred Line's lost shades of their layer
    // above for messages they never show.
    for map in request.maps.iter_mut().filter(|m| m.bare_messages) {
        match bake(map, &text, reserved) {
            Ok(Some(Baked::Copies { gave, far })) if gave > 0 => notes.push(format!(
                "  map {}: under a message without its background, {gave} colour(s) of the \
                 layer above give way to the text's inside the cells with letters, {far} apart \
                 at most",
                map.id
            )),
            Ok(Some(Baked::Merged { merged, far })) => notes.push(format!(
                "  map {}: for a message without its background, the layer above merges {merged} \
                 colour(s), {far} apart at most, to leave the text's entries to the text: its \
                 palettes have no room for them and the map none for copies",
                map.id
            )),
            Ok(_) => {}
            Err(why) => {
                map.layer_text = TILES_ONLY;
                notes.push(format!(
                    "  map {}: a message without its background keeps the layer above beside its \
                     letters and not under them: {why}",
                    map.id
                ))
            }
        }
    }
    notes
}

/// One map: what it did, `Ok(None)` if it has no layer above to bake, or
/// `Err` with why it keeps the old look.
///
/// In this order: the text in the layer's own palettes if they have room
/// for it, which changes nothing; copies of them under them, if the
/// background leaves those palettes, which changes nothing outside the cells
/// with letters; and if neither, the layer's least visible colours merged
/// until its own palettes have the room. Never shared: an entry that is
/// the layer's and the text's at once would be tinted for both or for
/// neither —see the module—.
pub fn bake(map: &mut Map, text: &Text, reserved: usize) -> Result<Option<Baked>, String> {
    map.layer_text = 0;
    // A panorama in mode 3 is BG2 itself, and its cells are carried as the
    // layer's are, where no letter is: its palettes are not arranged for the
    // text. A veil is seen through, which a line of the window is not.
    if let Some(p) = &map.panorama {
        if p.mode == 3 && !p.veil {
            map.layer_text = TILES_ONLY;
            return Ok(Some(Baked::Panorama));
        }
        if p.mode != 1 {
            return Ok(None);
        }
    }
    let tiles = map.above_tiles.len() / TILE_BYTES;
    if tiles <= 1 {
        return Ok(None);
    }
    // `layer_texts` is a byte per map, and this arranges the map's own
    // colours: a ChipSet a page swaps in, which draws with colours of its own
    // from an entry of its own, gets neither. The runtime would lay the text
    // over them: until 2026-12-23 LISA: The First's deathland, map 39 with
    // ChipSet 11, had the white of its tiles in the window's near black.
    if map.variants.iter().any(|v| v.draws) {
        return Err(
            "a page of it swaps in another ChipSet, whose colours have no place for the text's"
                .to_string(),
        );
    }
    let palettes = map.above_cgram.len() / (2 * COLORS_PER_PALETTE);
    let first = map.above_first as usize;
    if palettes == 0 || first + palettes != BG_PALETTES {
        return Err(format!(
            "its layer's {palettes} palette(s) from {first} do not end at the last"
        ));
    }
    // The palette each tile is drawn with, from the blocks' cells of the
    // layer —a tile drawn with two would need both arrangements—, and how
    // many cells of the map draw each block, which is what a colour weighs.
    let mut palette_of: Vec<Option<usize>> = vec![None; tiles];
    let blocks: Vec<Vec<u8>> = map
        .blocks
        .chunks_exact(crate::materials::BLOCK_BYTES)
        .map(<[u8]>::to_vec)
        .collect();
    let mut uses = vec![0u64; blocks.len()];
    for cell in map.cells.chunks_exact(2) {
        let b = u16::from_le_bytes([cell[0], cell[1]]) as usize;
        if b < uses.len() {
            uses[b] += 1;
        }
    }
    let mut weight = vec![[0u64; COLORS_PER_PALETTE]; palettes];
    for (b, block) in blocks.iter().enumerate() {
        for cell in block[BLOCK_ABOVE..].chunks_exact(2) {
            let word = u16::from_le_bytes([cell[0], cell[1]]) as usize;
            let tile = word & 0x3FF;
            if tile == 0 || tile >= tiles {
                continue;
            }
            let pal = (word >> 10) & 7;
            if pal < first {
                return Err(format!("a cell of its layer is drawn with palette {pal}"));
            }
            match palette_of[tile] {
                Some(p) if p != pal - first => {
                    return Err(format!("its tile {tile} is drawn with two palettes"));
                }
                _ => palette_of[tile] = Some(pal - first),
            }
            let data = &map.above_tiles[tile * TILE_BYTES..(tile + 1) * TILE_BYTES];
            for y in 0..8 {
                for x in 0..8 {
                    weight[pal - first][pixel(data, x, y)] += uses[b].max(1);
                }
            }
        }
    }
    // A System whose text takes all fifteen entries leaves the layer none
    // of its own: only copies can hold it, and merging into nothing is not
    // an answer. Desert Nightmare's and The Way's, with their colours.
    let room = (COLORS_PER_PALETTE - 1).saturating_sub(text.entries.len());
    let fits =
        (0..palettes).all(|p| used(map, &palette_of, p).iter().filter(|&&u| u).count() <= room);
    if text.exact && !fits {
        return Err(
            "it would lose colours to the text's, and the project asks for it exact".into(),
        );
    }
    // The copies go right under the layer's palettes, where the background
    // may not reach.
    let background_end = reserved + map.cgram.len() / 2;
    let copies = first >= 2 * palettes && background_end <= (first - palettes) * COLORS_PER_PALETTE;
    let in_place = fits || !copies;
    let mut merged = 0;
    let mut farthest = 0;
    if !fits && !copies && room == 0 {
        return Err(format!(
            "the text takes all of a palette's {} colours and the map has no room for copies",
            text.entries.len()
        ));
    }
    if !fits && !copies {
        let plans: Vec<(Vec<usize>, usize, u32)> = (0..palettes)
            .map(|p| merge_plan(map, &palette_of, p, &weight[p], room))
            .collect();
        let far = plans.iter().map(|plan| plan.2).max().unwrap_or(0);
        if far > MERGE_FAR {
            let how = if far == u32::MAX {
                "would take some colour's tint away".to_string()
            } else {
                format!("would take colours {far} apart, past {MERGE_FAR}")
            };
            return Err(format!(
                "its layer has no room for the text's {} colours, the map none for copies, and \
                 merging {how}",
                text.entries.len()
            ));
        }
        for (p, (to, n, _)) in plans.iter().enumerate() {
            merged += n;
            for (t, tile) in map.above_tiles.chunks_exact_mut(TILE_BYTES).enumerate() {
                if palette_of[t] == Some(p) {
                    remap(tile, to);
                }
            }
        }
        farthest = far;
    }
    // A copy with more colours than entries off the text and on it, the ink
    // aside, would have one on the ink, which is whatever colour each box
    // types: The Longing Ribbon's black ceilings came out lilac under the
    // letters (2026-12-21).
    if !in_place && !text.inks.is_empty() {
        let off_the_ink = COLORS_PER_PALETTE - 1 - text.inks.len();
        for p in 0..palettes {
            let colours = used(map, &palette_of, p).iter().filter(|&&u| u).count();
            if colours > off_the_ink {
                return Err(format!(
                    "its layer's palette {} has {colours} colours, and in a copy one would sit \
                     at the box's ink",
                    first + p
                ));
            }
        }
    }
    let mut gave = 0;
    for p in 0..palettes {
        let used = used(map, &palette_of, p);
        let words = palette_words(map, p);
        let (to, n) = arrange(&used, &words, text);
        gave += n;
        for &(i, word) in &text.entries {
            if let Some(k) = (1..COLORS_PER_PALETTE).find(|&k| used[k] && to[k] == i) {
                farthest = farthest.max(distance(words[k], word));
            }
        }
        for (t, tile) in map.above_tiles.chunks_exact_mut(TILE_BYTES).enumerate() {
            if palette_of[t] == Some(p) {
                remap(tile, &to);
            }
        }
        let mut moved = [0u16; COLORS_PER_PALETTE];
        for k in 0..COLORS_PER_PALETTE {
            moved[to[k]] = words[k];
        }
        // In place, the text's entries hold the text's colours: no pixel of
        // the layer uses them.
        if in_place {
            for &(i, word) in &text.entries {
                moved[i] = word;
            }
        }
        for (k, word) in moved.iter().enumerate() {
            let at = 2 * (p * COLORS_PER_PALETTE + k);
            map.above_cgram[at..at + 2].copy_from_slice(&word.to_le_bytes());
        }
    }
    if in_place {
        map.layer_text = IN_PLACE;
        Ok(Some(if fits {
            Baked::InPlace
        } else {
            Baked::Merged {
                merged,
                far: farthest,
            }
        }))
    } else {
        map.layer_text = palettes as u8;
        Ok(Some(Baked::Copies {
            gave,
            far: farthest,
        }))
    }
}

/// The entries palette `p` of the layer uses, 0 aside.
fn used(map: &Map, palette_of: &[Option<usize>], p: usize) -> [bool; COLORS_PER_PALETTE] {
    let mut used = [false; COLORS_PER_PALETTE];
    for (t, tile) in map.above_tiles.chunks_exact(TILE_BYTES).enumerate() {
        if palette_of[t] == Some(p) {
            for y in 0..8 {
                for x in 0..8 {
                    used[pixel(tile, x, y)] = true;
                }
            }
        }
    }
    used[0] = false;
    used
}

/// The sixteen words of palette `p` of the layer.
fn palette_words(map: &Map, p: usize) -> Vec<u16> {
    (0..COLORS_PER_PALETTE)
        .map(|k| {
            let at = 2 * (p * COLORS_PER_PALETTE + k);
            u16::from_le_bytes([map.above_cgram[at], map.above_cgram[at + 1]])
        })
        .collect()
}

/// How far apart two colours the layer merges may be at most, as
/// [`distance`] measures them: some two steps of 31 on two channels, or one
/// on each. A map whose merges would go further keeps the old look instead
/// —see [`bake`]—. Measured on A Blurred Line on 2026-11-14: of the 37 maps
/// with no room for the text nor for copies, 4 merge within it —map 6's
/// fence, greys 14 apart at most, among them— and the farthest of the
/// others would have merged colours 174 apart. And a merge that changes a
/// colour's tint —the spread of its channels— by more than a step is far
/// however near it is: map 32's ship would have lost its dull reds into its
/// browns merging colours 6 apart.
pub const MERGE_FAR: u32 = 14;

/// Palette `p` of the layer down to `room` colours: the least visible one
/// —its weight times how far it is from its nearest— into its nearest, one
/// at a time. Returns where each entry goes, how many merge, and how far
/// apart the farthest two that merge are; nothing is changed yet.
fn merge_plan(
    map: &Map,
    palette_of: &[Option<usize>],
    p: usize,
    weight: &[u64; COLORS_PER_PALETTE],
    room: usize,
) -> (Vec<usize>, usize, u32) {
    let words = palette_words(map, p);
    let used = used(map, palette_of, p);
    let mut weight = *weight;
    let mut live: Vec<usize> = (1..COLORS_PER_PALETTE).filter(|&k| used[k]).collect();
    let mut to: Vec<usize> = (0..COLORS_PER_PALETTE).collect();
    let mut merged = 0;
    let mut far = 0;
    while live.len() > room {
        let nearest = |k: usize, live: &[usize]| {
            live.iter()
                .copied()
                .filter(|&j| j != k)
                .min_by_key(|&j| distance(words[k], words[j]))
                .expect("two colours at least")
        };
        let (_, gone, into) = live
            .iter()
            .map(|&k| {
                let j = nearest(k, &live);
                (
                    weight[k].max(1) * u64::from(distance(words[k], words[j]).max(1)),
                    k,
                    j,
                )
            })
            .min()
            .expect("more colours than room");
        for t in to.iter_mut() {
            if *t == gone {
                *t = into;
            }
        }
        // A merge that takes a colour's tint away —a dull red into a brown,
        // as map 32's ship would have— counts as far, however near: see
        // `MERGE_FAR`.
        let tint = |w: u16| {
            let c = [w & 31, (w >> 5) & 31, (w >> 10) & 31];
            c.iter().max().unwrap() - c.iter().min().unwrap()
        };
        let dulls = tint(words[gone]).abs_diff(tint(words[into])) > 1;
        far = far.max(if dulls {
            u32::MAX
        } else {
            distance(words[gone], words[into])
        });
        weight[into] += weight[gone];
        weight[gone] = 0;
        live.retain(|&k| k != gone);
        merged += 1;
    }
    (to, merged, far)
}

/// Where each entry of a palette goes: off the text's slots if there is
/// room, and otherwise the colours nearest the text's onto them, the ink's
/// aside. Returns
/// the mapping, which leaves every unused entry where it is when it can,
/// and how many colours landed on a text slot.
fn arrange(used: &[bool; COLORS_PER_PALETTE], words: &[u16], text: &Text) -> (Vec<usize>, usize) {
    let is_text = |k: usize| text.entries.iter().any(|&(i, _)| i == k);
    let colours: Vec<usize> = (1..COLORS_PER_PALETTE).filter(|&k| used[k]).collect();
    let free: Vec<usize> = (1..COLORS_PER_PALETTE).filter(|&k| !is_text(k)).collect();
    let over = colours.len().saturating_sub(free.len());
    // The `over` pairs of a text slot and a colour of the layer that are
    // nearest, one at a time: those colours go to those slots.
    let mut on_text: Vec<(usize, usize)> = Vec::new();
    let mut left_colours = colours.clone();
    // Never the ink's, whose colour each box sets: `bake` sees to it that
    // the others are enough.
    let mut left_slots: Vec<(usize, u16)> = text
        .entries
        .iter()
        .copied()
        .filter(|(i, _)| !text.inks.contains(i))
        .collect();
    for _ in 0..over {
        let mut best: Option<(u32, usize, usize)> = None;
        for (ci, &k) in left_colours.iter().enumerate() {
            for (si, &(_, word)) in left_slots.iter().enumerate() {
                let d = distance(words[k], word);
                if best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, ci, si));
                }
            }
        }
        let (_, ci, si) = best.expect("more colours than slots means some of each");
        on_text.push((left_colours.remove(ci), left_slots.remove(si).0));
    }
    let mut to: Vec<usize> = (0..COLORS_PER_PALETTE).collect();
    for &(k, slot) in &on_text {
        to[k] = slot;
    }
    // The rest of the colours: those already off a text slot stay, and
    // those on one move to a free slot nobody keeps.
    let mut taken = [false; COLORS_PER_PALETTE];
    taken[0] = true;
    for &(_, slot) in &on_text {
        taken[slot] = true;
    }
    for &k in &left_colours {
        if !is_text(k) {
            taken[k] = true;
        }
    }
    for &k in &left_colours {
        if is_text(k) {
            let slot = free
                .iter()
                .copied()
                .find(|&s| !taken[s])
                .expect("the colours fit in the free slots");
            taken[slot] = true;
            to[k] = slot;
        }
    }
    // The unused entries fill what is left, so `to` stays a permutation.
    let mut spare = (1..COLORS_PER_PALETTE).filter(|&s| !taken[s]);
    for k in 1..COLORS_PER_PALETTE {
        if !used[k] {
            to[k] = spare.next().expect("a permutation of fifteen");
        }
    }
    (to, on_text.len())
}

/// The squared distance between two colours of fifteen bits.
fn distance(a: u16, b: u16) -> u32 {
    let channel = |w: u16, s: u16| ((w >> s) & 31) as i32;
    [0, 5, 10]
        .iter()
        .map(|&s| {
            let d = channel(a, s) - channel(b, s);
            (d * d) as u32
        })
        .sum()
}

/// Pixel (x, y) of a 4bpp tile.
fn pixel(tile: &[u8], x: usize, y: usize) -> usize {
    let bit = 7 - x;
    let b = |at: usize| ((tile[at] >> bit) & 1) as usize;
    b(2 * y) | b(2 * y + 1) << 1 | b(16 + 2 * y) << 2 | b(17 + 2 * y) << 3
}

/// Every pixel of a 4bpp tile through `to`.
fn remap(tile: &mut [u8], to: &[usize]) {
    let mut out = [0u8; TILE_BYTES];
    for y in 0..8 {
        for x in 0..8 {
            let v = to[pixel(tile, x, y)];
            let bit = 7 - x;
            out[2 * y] |= ((v & 1) as u8) << bit;
            out[2 * y + 1] |= (((v >> 1) & 1) as u8) << bit;
            out[16 + 2 * y] |= (((v >> 2) & 1) as u8) << bit;
            out[17 + 2 * y] |= (((v >> 3) & 1) as u8) << bit;
        }
    }
    tile.copy_from_slice(&out);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> Text {
        Text {
            entries: vec![
                (2, 0x0C63),
                (9, 0x739C),
                (10, 0x77BD),
                (11, 0x7BDE),
                (12, 0x7FFF),
            ],
            inks: Vec::new(),
            exact: false,
        }
    }

    #[test]
    fn a_palette_with_room_moves_off_the_text() {
        let mut used = [false; 16];
        for k in 1..=9 {
            used[k] = true;
        }
        let words: Vec<u16> = (0..16).map(|k| k as u16 * 0x0421).collect();
        let (to, n) = arrange(&used, &words, &text());
        assert_eq!(n, 0);
        for k in 1..=9 {
            assert!(
                ![2, 9, 10, 11, 12].contains(&to[k]),
                "{k} went to {}",
                to[k]
            );
        }
        let mut seen = to.clone();
        seen.sort_unstable();
        assert_eq!(seen, (0..16).collect::<Vec<_>>());
    }

    #[test]
    fn a_full_palette_gives_its_nearest_to_the_text() {
        let used = {
            let mut u = [true; 16];
            u[0] = false;
            u
        };
        // Greys from dark to light: the lightest four go to the text's
        // whites and the one equal to the shadow to the shadow.
        let words: Vec<u16> = (0..16).map(|k| (2 * k as u16).min(31) * 0x0421).collect();
        let (to, n) = arrange(&used, &words, &text());
        assert_eq!(n, 5);
        let on: Vec<usize> = (1..16)
            .filter(|&k| [2, 9, 10, 11, 12].contains(&to[k]))
            .collect();
        assert_eq!(on.len(), 5);
        assert!(on.contains(&15) && on.contains(&14), "{on:?}");
        let mut seen = to.clone();
        seen.sort_unstable();
        assert_eq!(seen, (0..16).collect::<Vec<_>>());
    }

    #[test]
    fn no_colour_goes_to_the_ink() {
        let mut used = [true; 16];
        used[0] = false;
        used[15] = false;
        // Every colour of the layer the ink's own word, the nearest there is.
        let words = [0x0C63; 16];
        let text = Text {
            inks: vec![2],
            ..text()
        };
        let (to, n) = arrange(&used, &words, &text);
        assert_eq!(n, 4);
        assert_eq!(to[15], 2, "the entry nobody uses is the one left for it");
    }

    #[test]
    fn remapping_keeps_the_picture() {
        let mut tile = [0u8; 32];
        for (i, b) in tile.iter_mut().enumerate() {
            *b = (i * 37 % 256) as u8;
        }
        let before: Vec<usize> = (0..64).map(|i| pixel(&tile, i % 8, i / 8)).collect();
        let to: Vec<usize> = (0..16).map(|k| (k * 7) % 16).collect();
        remap(&mut tile, &to);
        let after: Vec<usize> = (0..64).map(|i| pixel(&tile, i % 8, i / 8)).collect();
        for (b, a) in before.iter().zip(&after) {
            assert_eq!(to[*b], *a);
        }
    }

    /// A map with a layer above of one full palette, the last, and room for
    /// its copy under it.
    fn with_a_layer() -> Map {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        map.panorama = None;
        map.cgram = vec![0; 2 * 35];
        map.above_first = 7;
        map.above_cgram = (0..16u16)
            .flat_map(|k| (k * 0x0421).to_le_bytes())
            .collect();
        // Tile 1, with every entry of the palette.
        let mut tile = [0u8; TILE_BYTES];
        for y in 0..8 {
            tile[2 * y] = 0x55;
            tile[2 * y + 1] = 0x33;
            tile[16 + 2 * y] = 0x0F;
            tile[17 + 2 * y] = if y % 2 == 0 { 0xFF } else { 0 };
        }
        map.above_tiles = [vec![0; TILE_BYTES], tile.to_vec()].concat();
        let mut block = vec![0u8; crate::materials::BLOCK_BYTES];
        block[BLOCK_ABOVE..BLOCK_ABOVE + 2].copy_from_slice(&(7u16 << 10 | 1).to_le_bytes());
        map.blocks = block;
        map
    }

    #[test]
    fn exact_leaves_a_full_layer_beside_the_letters() {
        let mut map = with_a_layer();
        let before = (map.above_cgram.clone(), map.above_tiles.clone());
        let exact = Text {
            exact: true,
            ..text()
        };
        assert!(bake(&mut map, &exact, 16).is_err());
        assert_eq!((map.above_cgram, map.above_tiles), before);
        // And one with room is under them, as without it.
        let mut map = with_a_layer();
        map.above_tiles[TILE_BYTES + 16..].fill(0); // entries 1 to 3 alone
        assert_eq!(bake(&mut map, &exact, 16), Ok(Some(Baked::InPlace)));
    }

    #[test]
    fn a_map_that_swaps_its_chipset_keeps_the_text_off_the_layers_colours() {
        let mut map = with_a_layer();
        let baked = bake(&mut map, &text(), 16).unwrap();
        assert!(
            matches!(baked, Some(Baked::Copies { gave: 5, .. })),
            "{baked:?}"
        );

        let variant = |draws| crate::request::Variant {
            chipset: 11,
            draws,
            tiles: Vec::new(),
            cgram: Vec::new(),
            above_tiles: Vec::new(),
            above_cgram: Vec::new(),
            above_first: 5,
            runs: Vec::new(),
            blocks: Vec::new(),
            block_pass: Vec::new(),
            block_terrain: Vec::new(),
            terrain_outside: 0,
        };
        // One that draws the same has the map's colours, and the copies serve.
        let mut map = with_a_layer();
        map.variants = vec![variant(false)];
        assert!(bake(&mut map, &text(), 16).is_ok());
        // One with its own does not: no colour of either moves.
        let mut map = with_a_layer();
        let before = (map.above_cgram.clone(), map.above_tiles.clone());
        map.variants = vec![variant(false), variant(true)];
        assert!(bake(&mut map, &text(), 16).is_err());
        assert_eq!((map.above_cgram, map.above_tiles), before);
    }
}
