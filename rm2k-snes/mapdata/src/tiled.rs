//! The events drawn with a ChipSet tile, which go as up to four 8x8
//! objects and take no slot: see `tiled` in Wally, which picks them and
//! puts each tile they show —a *look*— in the sprite bank, and `tiled_rows.s`
//! in the runtime, which draws them.
//!
//! The row of one carries its look in its tile byte and **bit 7 of its
//! attributes**, the vertical flip, which no character's object uses: that
//! is how the console tells it apart. So does each page of it, which brings
//! its own look —see `page_oam`—.

use crate::asm::Inc;
use crate::fail::{Bad, Result};
use crate::request::Map;
use crate::text::quoted;

/// The attribute byte of a row drawn with a tile: its priority and palette,
/// and bit 7. Bit 8 of the tile is its look's, in `tiled_data`.
pub fn attributes(priority: u32, palette: u32) -> u8 {
    (0x80 | priority | ((palette & 0x07) << 1)) as u8
}

/// The looks of every map that has some.
///
/// `tiled_maps` has a word per map, in the order of `map_table`: where its
/// looks start inside `tiled_data`, or 0 if it has none —offset 0 is a byte
/// nobody points at—. A look is three bytes:
///
/// ```text
///   +0  word  its first tile in the sprite bank, nine bits; the others
///             are +1, +16 and +17
///   +2  byte  which of its quarters draw something, one bit each: top
///             left, top right, bottom left, bottom right
/// ```
///
/// Only in a cartridge that has some: `tiled_rows.s` assembles nothing
/// without `tiled_rows`.
pub fn tiled_table(out: &mut Inc, maps: &[Map]) -> Result<()> {
    let mut data = Inc::default();
    data.line("    .byte $00 ; offset 0: no map has looks");
    let mut size = 1usize;
    let mut starts = Vec::with_capacity(maps.len());
    for map in maps {
        let Some(tiled) = map.sprite.as_ref().and_then(|s| s.tiled.as_ref()) else {
            starts.push(0);
            continue;
        };
        if tiled.looks.len() > LOOKS_MAX {
            return Err(Bad::new(format!(
                "map {}: {} looks of events drawn with a tile, and a row names {LOOKS_MAX}",
                map.id,
                tiled.looks.len()
            )));
        }
        starts.push(size);
        data.line(&format!("    ; map {} {}", map.id, quoted(&map.name)));
        for ((charset, index), tile, _, mask) in &tiled.looks {
            if *tile >= 512 {
                return Err(Bad::new(format!(
                    "map {}: the look of {charset}:{index} starts at tile {tile}, past the 512 an object names",
                    map.id
                )));
            }
            data.line(&format!(
                "    .word {tile}\n    .byte %{mask:04b} ; {charset}:{index}"
            ));
        }
        size += 3 * tiled.looks.len();
    }
    out.line(".segment \"RODATA\"");
    out.line("; The looks of the events drawn with a tile: see `tiled.rs` in rm2k-snes-mapdata and `tiled_rows.s`.");
    out.line("tiled_rows = 1");
    out.words("tiled_maps", starts);
    out.declare("tiled_data", size);
    out.push_str(&data.into_text());
    Ok(())
}

/// The looks a map can have: its row's tile byte.
pub const LOOKS_MAX: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_drawn_with_a_tile_is_bit_seven_over_its_priority_and_palette() {
        assert_eq!(attributes(0x10, 3), 0x96);
        assert_eq!(attributes(0x20, 7), 0xAE);
    }
}
