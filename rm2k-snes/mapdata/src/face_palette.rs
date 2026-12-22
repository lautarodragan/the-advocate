//! Which background palette a message's face takes on each map.
//!
//! The face's fifteen colours are written on the window's lines and the
//! map's put back after them —see the runtime's `message_face.s`—. Under a
//! window as wide as the screen nothing of the map shows on those lines, and
//! palette 1 does for every map. **Beside a frame drawn by the game's
//! pictures the map does show**, and whatever of it is in the borrowed
//! palette is seen in the face's colours: Ib's corridors came out striped in
//! lilac on both sides of the portrait (2026-12-22). So a cartridge with
//! such frames borrows, on each map, the palette fewest of its pixels are
//! drawn with, which on most maps is one that nothing is.
//!
//! Every other cartridge keeps palette 1, and the byte per map with it.

use crate::materials::BLOCK_BYTES;
use crate::request::{Emit, Map};
use crate::snes::COLORS_PER_PALETTE;

/// The palette every map lends where there is nothing to choose, and the one
/// that wins a tie.
pub const USUAL: u8 = 1;
/// The BG palettes of the lower half of colour memory.
const PALETTES: usize = 8;
/// A tile's bytes at eight bits a pixel, and its pixels.
const DEEP_TILE: usize = 64;
/// The most of [`Map::layer_text`]'s byte that counts palettes: its two top
/// bits are flags.
const COPIES: u8 = 0x3F;

/// Every map's [`Map::face_palette`], and a line of the log with the maps
/// where the best palette is still seen, and by how many pixels.
pub fn choose_all(r: &mut Emit) -> Option<String> {
    let framed = r.window_systems.iter().any(|s| s.frame.is_some());
    let faces = !r.faces.is_empty();
    let reserved = crate::cgram::cgram_reserved(r.window_colors) as usize;
    let mut showing = Vec::new();
    for map in &mut r.maps {
        map.face_palette = USUAL;
        if !(framed && faces) {
            continue;
        }
        let (palette, seen) = choose(&seen(map, reserved));
        map.face_palette = palette;
        if seen > 0 {
            showing.push(format!("{} ({seen})", map.id));
        }
    }
    (!showing.is_empty()).then(|| {
        format!(
            "message faces: beside a frame, these maps show some pixels in the face's colours, \
             having no palette free to lend: {}",
            showing.join(", ")
        )
    })
}

/// The palette least seen, `None` for one that cannot be lent, with how much
/// it is: [`USUAL`] in a tie with it, or else the first.
fn choose(seen: &[Option<u64>; PALETTES]) -> (u8, u64) {
    (1..PALETTES)
        .filter_map(|p| seen[p].map(|n| (n, p as u8 != USUAL, p as u8)))
        .min()
        .map_or((USUAL, 0), |(n, _, p)| (p, n))
}

/// How many of the map's pixels are drawn with each palette, over the whole
/// map; `None` for one something else writes while a message can be up: the
/// text's copies of the layer's —[`crate::layer_text`]— and a band's.
fn seen(map: &Map, reserved: usize) -> [Option<u64>; PALETTES] {
    let mut seen = [0u64; PALETTES];
    let word = |cell: &[u8]| u16::from_le_bytes([cell[0], cell[1]]) as usize;
    // How many cells of the grid draw each block.
    let mut uses = vec![0u64; map.blocks.len() / BLOCK_BYTES];
    for cell in map.cells.chunks_exact(2) {
        if let Some(n) = uses.get_mut(word(cell)) {
            *n += 1;
        }
    }
    // The ground is 8 bits a pixel, and each says its entry, only in mode 3.
    let deep = map.shade.is_none() && map.panorama.as_ref().is_none_or(|p| p.mode == 3);
    if deep {
        let in_tile: Vec<[u64; PALETTES]> = map
            .tiles
            .chunks_exact(DEEP_TILE)
            .map(|tile| {
                let mut n = [0; PALETTES];
                for y in 0..8 {
                    for x in 0..8 {
                        let entry = deep_pixel(tile, x, y);
                        if entry != 0 && entry / COLORS_PER_PALETTE < PALETTES {
                            n[entry / COLORS_PER_PALETTE] += 1;
                        }
                    }
                }
                n
            })
            .collect();
        for (block, &n) in map.blocks.chunks_exact(BLOCK_BYTES).zip(&uses) {
            for cell in block[..BLOCK_BYTES / 2].chunks_exact(2) {
                if let Some(tile) = in_tile.get(word(cell) & 0x3FF) {
                    for p in 0..PALETTES {
                        seen[p] += n * tile[p];
                    }
                }
            }
        }
        // What moves in place —the water— is in tiles written over the
        // ground's, so its palettes are the ones of the first drawing.
    } else {
        // In the other modes a cell names its palette, and which layer has
        // which depends on the mode: the palettes with colours of the
        // ground are all taken as seen by the whole map.
        let whole = map.cells.len() as u64 / 2 * 256;
        let last = (reserved + map.cgram.len() / 2).saturating_sub(1) / COLORS_PER_PALETTE;
        for n in &mut seen[..=last.min(PALETTES - 1)] {
            *n += whole;
        }
    }
    // The layer above and a panorama are 4 bits a pixel: a cell's palette is
    // in its word, and an empty tile, the first, is not drawn.
    for (block, &n) in map.blocks.chunks_exact(BLOCK_BYTES).zip(&uses) {
        for cell in block[BLOCK_BYTES / 2..].chunks_exact(2) {
            let cell = word(cell);
            if cell & 0x3FF != 0 {
                seen[cell >> 10 & 7] += n * 64;
            }
        }
    }
    if let Some(p) = &map.panorama {
        let pictures = std::iter::once(&p.tilemap).chain(p.images.iter().map(|i| &i.tilemap));
        for &cell in pictures.flatten().flatten() {
            seen[usize::from(cell >> 10 & 7)] += 64;
        }
    }
    let mut lent = seen.map(Some);
    let first = map.above_first as usize;
    if map.layer_text & crate::layer_text::IN_PLACE == 0 {
        let copies = usize::from(map.layer_text & COPIES);
        for p in first.saturating_sub(copies)..first.min(PALETTES) {
            lent[p] = None;
        }
    }
    let bands = map.pictures.iter().flat_map(|p| &p.images);
    for band in bands.filter(|i| i.band.is_some()) {
        if let Some(p) = lent.get_mut(band.palette_index as usize) {
            *p = None;
        }
    }
    lent
}

/// The colour-memory entry of a pixel of an 8-bit tile: its planes go two by
/// two, sixteen bytes a pair.
fn deep_pixel(tile: &[u8], x: usize, y: usize) -> usize {
    (0..8).fold(0, |entry, plane| {
        let byte = tile[plane / 2 * 16 + y * 2 + plane % 2];
        entry | usize::from(byte >> (7 - x) & 1) << plane
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_least_seen_is_lent() {
        let mut seen = [Some(9); PALETTES];
        assert_eq!(choose(&seen), (USUAL, 9));
        seen[5] = Some(0);
        seen[6] = Some(0);
        assert_eq!(choose(&seen), (5, 0));
        seen[5] = None;
        assert_eq!(choose(&seen), (6, 0));
        // The window's own is never lent.
        seen[0] = Some(0);
        seen[6] = Some(3);
        assert_eq!(choose(&seen), (6, 3));
        assert_eq!(choose(&[None; PALETTES]), (USUAL, 0));
    }

    #[test]
    fn an_eight_bit_pixel_is_its_planes_together() {
        let mut tile = [0u8; DEEP_TILE];
        // Entry 37, 0b0010_0101, at (3, 2).
        for plane in [0, 2, 5] {
            tile[plane / 2 * 16 + 4 + plane % 2] |= 0x80 >> 3;
        }
        assert_eq!(deep_pixel(&tile, 3, 2), 37);
        assert_eq!(deep_pixel(&tile, 2, 2), 0);
    }
}
