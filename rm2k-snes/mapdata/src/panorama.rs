//! The panoramas: one record per map that shows its panorama, with what
//! the console needs to load it and to move it as RM2k does
//! —`Game_Map::Parallax`—, and its tiles and tilemap.
//!
//! The map record is full, so this is a table of its own, which only the
//! maps with a panorama are in, and only a cartridge that shows some carries
//! it: one without any gets the `.inc` it always got, and the runtime puts
//! an empty table in its place. `pano_find` in the runtime looks the loaded
//! map up in it.
//!
//! ```text
//!   +0  word   the map's index in `map_table`; $FFFF ends the table
//!   +2  byte   the mode: 3, the panorama in BG2; 1, in BG3
//!   +3  byte   bit 0: it loops across; bit 1: down; bit 2: the map raised
//!              what it draws above the hero to BG1 priority 1; bit 3: it
//!              is the map's veil, which goes with the screen —see
//!              `veil.s`—; bit 4: that veil has holes; bit 5: a veil goes
//!              over it in BG3, and the PPU in mode 1 —see below—; bit 6:
//!              it is the veil, in BG3 in mode 1, and the layer above BG2's
//!              —`UnderTheVeil::Mode1` in Wally—
//!   +4  word   how far it moves on its own each frame, signed, in 1/32 px:
//!              RM2k's speed `s` is -(1 << s), or 1 << -s if negative
//!   +6  word   and down
//!   +8  word   the stretch the cartridge carries, in pixels: the whole
//!   +10 word   picture on an axis it loops on, as far as the camera
//!              reaches on the others
//!   +12 word   not looping, it moves `num * camera / den`, RM2k's camera:
//!   +14 word   `num` across and down,
//!   +16 word   and `den`, 0 if it does not move with the camera
//!   +18 word
//!   +20 word   lcm(512, width) and lcm(256, height): where the console's
//!   +22 word   running position wraps, see `pano.s`
//!   +24 word   the stretch in 8x8 cells
//!   +26 word
//!   +28 long   its tilemap, a word per cell, rows of columns
//!   +32 long   its tiles, an LZ2 stream: see `pano_load`
//!   +36 word   bytes of the first stretch of tiles, and its VRAM word;
//!   +38 word
//!   +40 word   and of the second, 0 if there is none
//!   +42 word
//!   +44 word   where its 64x32 tilemap goes in VRAM
//!   +46 word   the backdrop's colour in mode 1, $FFFF if it keeps its own
//!   +48 byte   BG3SC and BG34NBA in mode 1
//!   +49 byte
//!   +50 word   how far RM2k's camera goes: the map less RM2k's screen
//!   +52 word
//!   +54 long   its colours, 0 for the ones there are; only in a map that
//!              swaps pictures, see below
//!   +57 byte   the colour-memory entry they go to
//!   +58 word   and how many
//!   +60 byte   in a map's first record, how many it has
//! ```
//!
//! **A map whose `ChangePBG`s name other pictures** has one record per
//! picture, one after the other: its own first —or, if it has none, an
//! empty one, which is what it starts with— and then the others, in the
//! order the bytecode numbers them —`OP_PANORAMA`'s `image`—. They share
//! the mode, the layout and the loops; each has its stretch, its tiles,
//! its tilemap and its colours, which in mode 3 all go to the same entries
//! —see `Panorama::extras` in Wally—. `pano_find` takes the first;
//! `pano_image` swaps another in. A map that shows only its own has a
//! single record, with nothing past +54, as it always had.
//!
//! **A map whose panorama goes under a veil** —mode 5 in the layouts, see
//! [`vram::LAYOUT_PANORAMA_VEIL`]— has a record of mode 3, since the
//! panorama is BG2's at 4 bits as in mode 3, with bit 5 of its flags, and
//! BG3SC and BG34NBA are its veil's. The veil has a table of its own,
//! `veil3_table`, which only a cartridge with such a map carries:
//!
//! ```text
//!   +0  word   the map's index in `map_table`; $FFFF ends the table
//!   +2  long   its 2-bit tiles, an LZ2 stream
//!   +5  word   their bytes
//!   +7  long   its 64x32 tilemap, raw, which goes to `VEIL3_VRAM_MAP`
//!   +10 word   the VRAM word its tiles go to: right after the map's own,
//!              which share the region with them —see `vram::VeilPieces`—
//! ```

use crate::asm::{hex, pointer, Inc};
use crate::compress;
use crate::fail::{Bad, Result};
use crate::request::Map;
use crate::vram;
use std::collections::HashMap;
use std::fmt::Write;

/// The most a picture's tiles may take decompressed: what `LZ2_BUFFER`
/// has below the ChipSet animation's drawings, which live while the map is
/// up and a `ChangePBG` must not step on —see `pano_image` and the `.assert`
/// in `pano.s`—. The layouts already keep them under it: 576 4-bit tiles,
/// 18,432 bytes, is the most any gives.
pub const LZ2_CAP_PANORAMA: usize = 0x6000;

/// A record's size.
pub const PANO_STRIDE: usize = 64;

/// RM2k's screen, in pixels and in 16x16 cells.
const RM2K_W: i64 = 320;
const RM2K_H: i64 = 240;

/// How far RM2k scrolls a panorama per frame on its own, in 1/32 px:
/// `Game_Map::Parallax::Update`'s `scroll_amt`.
pub fn auto_step(speed: i64) -> i64 {
    match speed {
        0 => 0,
        s if s < 0 => 1 << -s,
        s => -(1 << s),
    }
}

/// `num` and `den` of `Game_Map::Parallax::ResetPositionX` on one axis:
/// a panorama that does not loop moves `min(w, pano - screen) * camera /
/// w`, with `w` how far the camera goes. `(0, 0)` if it does not move.
pub fn proportion(map_cells: i64, screen: i64, pano: i64) -> (i64, i64) {
    let per_screen = (screen + 15) / 16;
    if map_cells > per_screen && pano > screen {
        let w = (map_cells - per_screen) * 16;
        (w.min(pano - screen), w)
    } else {
        (0, 0)
    }
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn lcm(a: i64, b: i64) -> i64 {
    a / gcd(a, b) * b
}

/// One record's picture: the map's own, one a `ChangePBG` swaps in, or the
/// empty one a map without a panorama of its own starts with.
struct Picture<'a> {
    name: &'a str,
    size: [i64; 2],
    stretch: [i64; 2],
    tiles: Vec<u8>,
    tilemap: Vec<Vec<u16>>,
    backdrop: Option<u16>,
    looped: [bool; 2],
    auto: [i64; 2],
    /// Its colour-memory entry and words; None keeps the ones there are.
    palette: Option<(usize, &'a [u16])>,
}

impl Picture<'_> {
    /// No panorama, as RM2k shows a map without one: one blank cell, the
    /// layer's transparent colour everywhere, and in mode 1 a black
    /// backdrop, which is what shows through.
    fn none(mode: u8, bytes_per_tile: usize) -> Picture<'static> {
        Picture {
            name: "no panorama",
            size: [8, 8],
            stretch: [8, 8],
            tiles: vec![0; bytes_per_tile],
            tilemap: vec![vec![0]],
            backdrop: (mode == 1).then_some(0),
            looped: [false; 2],
            auto: [0; 2],
            palette: None,
        }
    }
}

/// The table, and each panorama's tiles and tilemap.
///
/// The tiles go as an LZ2 stream, which `pano_load` decompresses into
/// `LZ2_BUFFER` and uploads with the screen off —on every load, and on a
/// `ChangePBG` that swaps the picture—. With `msu` they go marked as
/// pieces that may travel in the `.msu`, which `lz2_decompress` reads too.
/// Not the tilemap, which the streaming reads row by row while the map is
/// played, so it stays raw.
pub fn panorama_table(out: &mut Inc, maps: &[Map], msu: bool) -> Result<()> {
    out.line("; The panoramas: see `panorama.rs` in rm2k-snes-mapdata and `pano.s`.");
    out.constant("PANO_STRIDE", PANO_STRIDE);
    out.constant("LZ2_CAP_PANORAMA", hex(4, LZ2_CAP_PANORAMA));
    // A cartridge with a veil assembles `veil.s`; one without, the ROM it was.
    // And one with a veil in BG3, the part of it that is BG3's.
    // And a veil that is itself a mode-1 panorama, in BG3, which needs the
    // same part of `veil.s` and one more of its own: a cartridge without one
    // is the ROM it was.
    let over_mode1 = maps
        .iter()
        .any(|m| m.panorama.as_ref().is_some_and(|p| p.veil && p.mode == 1));
    let bg3 = over_mode1
        || maps
            .iter()
            .any(|m| m.panorama.as_ref().is_some_and(|p| p.veil_bg3.is_some()));
    if over_mode1 {
        out.line("veil_over_mode1_maps = 1");
    }
    // A `ChangePBG` of a page that jumped there waits a tick with the screen
    // on: see `pano_ask` in `pano.s`. Without one, the ROM it was.
    if maps
        .iter()
        .any(|m| m.panorama.as_ref().is_some_and(|p| p.landed))
    {
        out.line("landed_panoramas = 1");
    }
    // A map with shades blends them as a veil with holes: see `shade.s`.
    let shades = maps.iter().any(|m| m.shade.is_some());
    if maps
        .iter()
        .any(|m| m.panorama.as_ref().is_some_and(|p| p.veil))
        || bg3
        || shades
    {
        out.line("veil_maps = 1");
    }
    let mut veils = Vec::new();
    let mut records = Vec::new();
    let streams = tile_streams(maps)?;
    let mut emitted: std::collections::HashMap<(String, Vec<u8>), String> =
        std::collections::HashMap::new();
    for (number, map) in maps.iter().enumerate() {
        let Some(p) = &map.panorama else { continue };
        // A painted map has its own table: see `paint_table`.
        if p.mode == 4 {
            continue;
        }
        let layout = crate::record::layout_of(map)?;
        let pieces = layout.panorama.ok_or_else(|| {
            Bad::new(format!(
                "map {}: it shows a panorama and its layout {} has none",
                map.id, layout.name
            ))
        })?;
        if pieces.mode != p.mode {
            return Err(Bad::new(format!(
                "map {}: its panorama goes in mode {} and the layout {} is for mode {}",
                map.id, p.mode, layout.name, pieces.mode
            )));
        }
        let bytes_per_tile = if p.mode == 3 || p.mode == 5 { 32 } else { 16 };
        // Its records: the empty one if it starts with none, its own, and
        // the others a `ChangePBG` swaps in, in the bytecode's order.
        let mut pictures = Vec::new();
        if p.none_first {
            pictures.push(Picture::none(p.mode, bytes_per_tile));
        }
        pictures.push(Picture {
            name: &p.name,
            size: p.size,
            stretch: p.stretch,
            tiles: p.tiles.clone(),
            tilemap: p.tilemap.clone(),
            backdrop: p.backdrop,
            looped: if p.none_first { [false; 2] } else { p.looped },
            auto: if p.none_first { [0; 2] } else { p.auto },
            palette: Some((p.first, &p.cgram)),
        });
        for i in &p.images {
            pictures.push(Picture {
                name: &i.name,
                size: i.size,
                stretch: i.stretch,
                tiles: i.tiles.clone(),
                tilemap: i.tilemap.clone(),
                backdrop: i.backdrop,
                looped: [false; 2],
                auto: [0; 2],
                palette: Some((i.first, &i.cgram)),
            });
        }
        // Only a map that swaps pictures carries their colours: one that
        // shows only its own has them in its map record, and its panorama
        // record is the one it always was.
        let swaps = pictures.len() > 1;
        for (k, pic) in pictures.iter().enumerate() {
            let count = (pic.tiles.len() / bytes_per_tile) as u32;
            if pic.tiles.len() > LZ2_CAP_PANORAMA {
                return Err(Bad::new(format!(
                    "map {}: its panorama {} has {} bytes of tiles and {LZ2_CAP_PANORAMA} fit in \
                     `LZ2_BUFFER`: see `pano_load`",
                    map.id,
                    pic.name,
                    pic.tiles.len()
                )));
            }
            if count > pieces.count() {
                return Err(Bad::new(format!(
                    "map {}: its panorama {} has {count} tiles and the layout leaves it {}",
                    map.id,
                    pic.name,
                    pieces.count()
                )));
            }
            // The tilemap with its tile numbers where the tiles land.
            let base = if pieces.in_bg2() {
                layout.above.base
            } else {
                pieces.tiles[0].base
            };
            let mut cells = Vec::new();
            for row in &pic.tilemap {
                for &entry in row {
                    let k = u32::from(entry & 0x3FF);
                    let renumbered = (entry & !0x3FF) | pieces.number(k, base) as u16;
                    cells.extend_from_slice(&renumbered.to_le_bytes());
                }
            }
            let cols = pic.tilemap.first().map_or(0, Vec::len) as i64;
            let rows = pic.tilemap.len() as i64;
            let first = (pieces.tiles[0].count.min(count) as usize) * bytes_per_tile;
            let second = pic.tiles.len() - first;
            // Also on an axis that loops: a `ChangePBG` can stop it, and then it
            // moves with the camera.
            let (num_x, den_x) = proportion(map.size[0], RM2K_W, pic.size[0]);
            let (num_y, den_y) = proportion(map.size[1], RM2K_H, pic.size[1]);
            let flags = u8::from(pic.looped[0])
                | (u8::from(pic.looped[1]) << 1)
                | (u8::from(p.above_bg1) << 2)
                | (u8::from(p.veil) << 3)
                | (u8::from(p.holed) << 4)
                | (u8::from(p.veil_bg3.is_some()) << 5)
                // Bit 6: the veil is this panorama, in BG3 in mode 1, and
                // the layer above BG2's.
                | (u8::from(p.veil && p.mode == 1) << 6);
            // Under a veil the record is mode 3's: the panorama is BG2's,
            // and bit 5 puts the PPU in mode 1.
            let mode = if p.mode == 5 { 3 } else { p.mode };
            let words = |v: &[i64]| {
                v.iter()
                    .map(|w| format!("${:04X}", w & 0xFFFF))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut r = String::new();
            let _ = writeln!(
                r,
                "    ; --- map {} {:?}: {} in mode {} ---",
                map.id, map.name, pic.name, p.mode
            );
            let _ = writeln!(r, "    .word {number}");
            let _ = writeln!(r, "    .byte {mode}, {flags}");
            let _ = writeln!(
                r,
                "    .word {}",
                words(&[auto_step(pic.auto[0]), auto_step(pic.auto[1])])
            );
            let _ = writeln!(r, "    .word {}", words(&[pic.stretch[0], pic.stretch[1]]));
            let _ = writeln!(r, "    .word {}", words(&[num_x, num_y, den_x, den_y]));
            let _ = writeln!(
                r,
                "    .word {}",
                words(&[lcm(512, pic.stretch[0]), lcm(256, pic.stretch[1])])
            );
            let _ = writeln!(r, "    .word {}", words(&[cols, rows]));
            // Two maps that converted the same panorama the same way —the two
            // missile maps of A Blurred Line— share its tiles and tilemap.
            let mut shared = |kind: &str, bytes: Vec<u8>| -> String {
                if let Some(label) = emitted.get(&(kind.to_string(), bytes.clone())) {
                    return label.clone();
                }
                let label = if k == 0 {
                    format!("pano_{kind}_{number}")
                } else {
                    format!("pano_{kind}_{number}_{k}")
                };
                // The tiles go compressed; the key stays the raw bytes.
                let data = if kind == "tiles" {
                    &streams[&bytes]
                } else {
                    &bytes
                };
                out.msu_block(&label, data, msu && kind == "tiles");
                emitted.insert((kind.to_string(), bytes), label.clone());
                label
            };
            let map_label = shared("map", cells);
            let tiles_label = shared("tiles", pic.tiles.clone());
            let palette_label = pic.palette.filter(|_| swaps).map(|(_, words)| {
                shared(
                    "colors",
                    words.iter().flat_map(|w| w.to_le_bytes()).collect(),
                )
            });
            let _ = writeln!(r, "    .byte {}, 0", pointer(&map_label));
            let _ = writeln!(r, "    .byte {}, 0", pointer(&tiles_label));
            let _ = writeln!(
                r,
                "    .word {}",
                words(&[
                    first as i64,
                    pieces.tiles[0].base.into(),
                    second as i64,
                    pieces.tiles[1].base.into(),
                    pieces.map.into(),
                    pic.backdrop.map_or(0xFFFF, i64::from),
                ])
            );
            // BG3's, which in mode 1 is the panorama's, and under a veil
            // the veil's.
            let (bg3sc, bg34nba) = match &layout.veil {
                Some(v) => (
                    (v.map >> 8) as u8 | vram::MAP_LAYOUT as u8,
                    (v.base / 0x1000) as u8,
                ),
                None => (
                    (pieces.map >> 8) as u8 | vram::MAP_LAYOUT as u8,
                    (pieces.tiles[0].base / 0x1000) as u8,
                ),
            };
            let _ = writeln!(r, "    .byte ${bg3sc:02X}, ${bg34nba:02X}");
            let _ = writeln!(
                r,
                "    .word {}",
                words(&[
                    (map.size[0] * 16 - RM2K_W).max(0),
                    (map.size[1] * 16 - RM2K_H).max(0)
                ])
            );
            if swaps {
                let (entry, colors) = pic
                    .palette
                    .filter(|_| palette_label.is_some())
                    .map_or((0, 0), |(e, w)| (e, w.len()));
                match &palette_label {
                    Some(label) => {
                        let _ = writeln!(r, "    .byte {}", pointer(label));
                    }
                    None => {
                        let _ = writeln!(r, "    .byte 0, 0, 0");
                    }
                }
                let _ = writeln!(r, "    .byte {entry}");
                let _ = writeln!(r, "    .word {colors}");
                let _ = writeln!(r, "    .byte {}", if k == 0 { pictures.len() } else { 0 });
                let _ = writeln!(r, "    .res {}", PANO_STRIDE - 61);
            } else {
                let _ = writeln!(r, "    .res {}", PANO_STRIDE - 54);
            }
            records.push(r.trim_end().to_string());
        }
        if let Some(v) = &p.veil_bg3 {
            veils.push(veil_record(map, number, v, layout, &streams, msu, out)?);
        }
    }
    out.ended("pano_table", PANO_STRIDE, &records);
    if bg3 {
        let v = vram::LAYOUT_PANORAMA_VEIL
            .veil
            .expect("the veil's layout has a veil");
        out.line("veil_bg3_maps = 1");
        out.constant("VEIL3_VRAM_MAP", hex(4, v.map));
        out.constant("VEIL3_STRIDE", VEIL3_STRIDE);
        out.ended("veil3_table", VEIL3_STRIDE, &veils);
    }
    if shades {
        shade_table(out, maps, msu)?;
    }
    Ok(())
}

/// A `shade_table` record's size.
pub const SHADE_STRIDE: usize = 17;

/// The maps with shades —see [`crate::request::Shade`]— in `shade_table`,
/// which `shade.s` in the runtime reads, and their tiles, an LZ2 stream
/// each, which may travel in the `.msu` with `msu`:
///
/// ```text
///   +0  word   the map's index in `map_table`; $FFFF ends the table
///   +2  long   its 2-bit tiles, an LZ2 stream
///   +5  word   their bytes
///   +7  word   the VRAM word they go to
///   +9  word   where its blocks' BG3 cells start, from the block table's
///              pointer: behind the table and the passability, see
///              `materials::map_ram`
///   +11 byte   BG3SC
///   +12 byte   BG34NBA
///   +13 word   the tilemap word of a cell with no shade
///   +15 word   BG3's tilemap in VRAM, a multiple of 2048 words
/// ```
///
/// A map that loops, that swaps ChipSets, or whose grid stays in the
/// cartridge cannot have them: the runtime streams BG3 from the blocks in
/// WRAM in `build_column` and `build_row`, which those do not go through or
/// change under it. The converter does not ask for them there.
fn shade_table(out: &mut Inc, maps: &[Map], msu: bool) -> Result<()> {
    out.line("shade_maps = 1");
    out.constant("SHADE_STRIDE", SHADE_STRIDE);
    let mut raw: Vec<&[u8]> = Vec::new();
    for map in maps {
        if let Some(s) = &map.shade {
            if !raw.contains(&s.tiles.as_slice()) {
                raw.push(&s.tiles);
            }
        }
    }
    let streams = compress::compress_many(&raw)?;
    let mut labels: Vec<(&[u8], String)> = Vec::new();
    let mut records = Vec::new();
    for (number, map) in maps.iter().enumerate() {
        let Some(s) = &map.shade else { continue };
        let layout = crate::record::layout_of(map)?;
        let pieces = layout.shade.ok_or_else(|| {
            Bad::new(format!(
                "map {}: it has shades and its layout {} has no room for them",
                map.id, layout.name
            ))
        })?;
        let why_not = if map.wrap[0] || map.wrap[1] {
            Some("it loops")
        } else if !map.variants.is_empty() {
            Some("its pages swap ChipSets")
        } else if map.grid_in_rom() {
            Some("its grid stays in the cartridge")
        } else {
            None
        };
        if let Some(why) = why_not {
            return Err(Bad::new(format!(
                "map {}: it has shades and {why}: the runtime cannot stream them",
                map.id
            )));
        }
        let blocks = map.blocks.len() / crate::materials::BLOCK_BYTES;
        if map.block_shade.len() != blocks * 8 {
            return Err(Bad::new(format!(
                "map {}: {} bytes of shade cells for {blocks} blocks, and they go eight a block",
                map.id,
                map.block_shade.len()
            )));
        }
        let count = s.tiles.len() / 16;
        if count > pieces.tiles.count as usize || s.tiles.len() > LZ2_CAP_PANORAMA {
            return Err(Bad::new(format!(
                "map {}: {count} shade tiles, and its layout {} holds {}",
                map.id, layout.name, pieces.tiles.count
            )));
        }
        let k = raw
            .iter()
            .position(|r| *r == s.tiles.as_slice())
            .expect("collected above");
        let label = match labels.iter().find(|(r, _)| *r == raw[k]) {
            Some((_, l)) => l.clone(),
            None => {
                let label = format!("shade_tiles_{number}");
                out.msu_block(&label, &streams[k], msu);
                labels.push((raw[k], label.clone()));
                label
            }
        };
        let behind = map.blocks.len() + map.block_pass.len();
        let bg3sc = ((pieces.map / 0x400) << 2) | vram::MAP_LAYOUT;
        let bg34nba = pieces.base / 0x1000;
        records.push(format!(
            "    ; --- map {} {:?}: {count} shade tiles in {} ---\n    .word {number}\n    .byte {}\n    .word {}\n    .word ${:04X}\n    .word {behind}\n    .byte ${bg3sc:02X}, ${bg34nba:02X}\n    .word ${:04X}\n    .word ${:04X}",
            map.id,
            map.name,
            layout.name,
            pointer(&label),
            s.tiles.len(),
            pieces.tiles.base,
            s.blank,
            pieces.map
        ));
    }
    out.ended("shade_table", SHADE_STRIDE, &records);
    Ok(())
}

/// A `veil3_table` record's size.
pub const VEIL3_STRIDE: usize = 12;

/// Map `map`'s veil in BG3, its `number` in the cartridge's table: its
/// tiles and tilemap into `out`, and its record. Its tiles go right after
/// the map's, numbered from there —see [`vram::VeilPieces`]—. The tilemap is BG3's whole,
/// 64x32: the veil's cells with their numbers where the layout puts its
/// tiles, and past its edges more of it, as a scroll a pixel or two off its
/// edge would show it —the compiler's rounding of RM2k's centre—.
fn veil_record(
    map: &Map,
    number: usize,
    v: &crate::request::VeilBg3,
    layout: &vram::Layout,
    streams: &HashMap<Vec<u8>, Vec<u8>>,
    msu: bool,
    out: &mut Inc,
) -> Result<String> {
    let pieces = layout.veil.ok_or_else(|| {
        Bad::new(format!(
            "map {}: it has a veil in BG3 and its layout {} has none",
            map.id, layout.name
        ))
    })?;
    let count = (v.tiles.len() / 16) as u32;
    // The map's tiles in 64-byte units, as its layout counts them: the
    // conversion pads them to one.
    let units = map.tiles.len().div_ceil(crate::snes::BYTES_PER_TILE) as u32;
    if count > pieces.room(units) || v.tiles.len() > LZ2_CAP_PANORAMA {
        return Err(Bad::new(format!(
            "map {}: its veil has {count} tiles and the layout leaves it {} after the map's {units} \
             units",
            map.id,
            pieces.room(units)
        )));
    }
    let rows = v.tilemap.len();
    let cols = v.tilemap.first().map_or(0, Vec::len);
    let (w, h) = (vram::WINDOW_W as usize, vram::WINDOW_H as usize);
    if rows == 0 || cols == 0 || rows > h || cols > w {
        return Err(Bad::new(format!(
            "map {}: its veil is {cols}x{rows} cells and BG3's tilemap {w}x{h}",
            map.id
        )));
    }
    // Past an edge, the cells before the other: -1 is the last.
    let from = |k: usize, n: usize, of: usize| {
        if k < n {
            k
        } else {
            (k + n).saturating_sub(of).min(n - 1)
        }
    };
    let mut cells = Vec::with_capacity(w * h * 2);
    // Two 32x32 screens side by side, as a 64x32 tilemap is in VRAM.
    for screen in 0..2 {
        for y in 0..h {
            for x in 0..32 {
                let entry = v.tilemap[from(y, rows, h)][from(screen * 32 + x, cols, w)];
                let k = u32::from(entry & 0x3FF);
                let renumbered = (entry & !0x3FF) | pieces.number(units, k) as u16;
                cells.extend_from_slice(&renumbered.to_le_bytes());
            }
        }
    }
    let tiles_label = format!("veil3_tiles_{number}");
    let map_label = format!("veil3_map_{number}");
    out.msu_block(&tiles_label, &streams[&v.tiles], msu);
    out.block(&map_label, &cells);
    Ok(format!(
        "    ; --- map {} {:?}: its veil in BG3, {count} tiles after the map's {units} units ---\n    .word {number}\n    .byte {}\n    .word {}\n    .byte {}\n    .word ${:04X}",
        map.id,
        map.name,
        pointer(&tiles_label),
        v.tiles.len(),
        pointer(&map_label),
        pieces.start(units)
    ))
}

/// The pictures' tiles a map shows, the ones [`panorama_table`] emits, each
/// distinct one compressed once: `{raw: its stream}`.
fn tile_streams(maps: &[Map]) -> Result<HashMap<Vec<u8>, Vec<u8>>> {
    let mut raw: Vec<&[u8]> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut nones = Vec::new();
    for map in maps {
        let Some(p) = &map.panorama else { continue };
        if p.mode == 4 {
            continue;
        }
        if p.none_first {
            nones.push(Picture::none(p.mode, if p.mode == 3 { 32 } else { 16 }).tiles);
        }
        for tiles in std::iter::once(&p.tiles)
            .chain(p.images.iter().map(|i| &i.tiles))
            .chain(p.veil_bg3.iter().map(|v| &v.tiles))
        {
            if seen.insert(tiles.as_slice()) {
                raw.push(tiles);
            }
        }
    }
    for tiles in &nones {
        if seen.insert(tiles.as_slice()) {
            raw.push(tiles);
        }
    }
    let streams = compress::compress_many(&raw)?;
    Ok(raw.into_iter().map(<[u8]>::to_vec).zip(streams).collect())
}

/// A painted map's record.
pub const PAINT_STRIDE: usize = 18;
/// And what it has more in a cartridge with a map that swaps its painting.
const PAINT_SWAP_BYTES: usize = 6;

/// The cells a piece of the painted cells holds: 32 KB, the most a `.block`
/// may be, so that a piece never crosses a bank and a cell's number says
/// where it is with a shift: its piece is the map's first plus
/// `number >> 10`.
pub const PAINT_PIECE_CELLS: usize = 1024;

/// A painted map's 8x8 cell, 32 bytes at 4 bits.
const CELL_BYTES: usize = 32;

/// The painted maps —see `Way::Painted` in Wally and `painted.s`—: one
/// record per map, each one's cells by number, and the cells themselves.
/// Not emitted in a cartridge without any: the runtime assembles none of
/// its code then.
///
/// **Each distinct cell of a map is in the cartridge once**, in pieces of
/// `PAINT_PIECE_CELLS`, and the map carries a word per cell: its number.
/// Most of a painting that a game builds out of tiles repeats —the sand,
/// the walls—: on 2026-11-20 Desert Nightmare's 93 painted maps had 126,756
/// cells and 43,935 distinct within their map. **Not across maps**: that
/// would have saved 2,366 more there, and Sunset Over Imdahl's paintings,
/// drawn pictures, have 90,746 distinct cells across its 60 maps, more than
/// a word numbers; each map's are at most 4,800. Flipped cells are not
/// looked for either: a cell that is another one flipped was 0.6% of them.
///
/// ```text
///   +0  word   the map's index in `map_table`; $FFFF ends the table
///   +2  word   its width and height, in 8x8 cells
///   +4  word
///   +6  long   each cell's tilemap entry without its tile number —the
///              palette and the priority, `(entry >> 8) & $FC`—, a byte
///              per cell, column by column
///   +9  long   where each column's cell numbers start, three bytes per
///              column: the column's cells top to bottom, a word each,
///              never across a bank
///   +12 word   the VRAM word of slot 0
///   +14 word   the tilemap entry of the blank tile
///   +16 word   its first piece's offset in `paint_pieces`
/// ```
///
/// With a map that swaps its painting —a `ChangePBG` to another, see
/// `background::painted` in Wally— the cartridge says `paint_swaps`, every
/// record has six bytes more, and that map has a record per painting, its
/// own first, in the order the bytecode numbers them. They differ in the
/// cells' numbers alone, which count in the same pieces:
///
/// ```text
///   +18 long   where its changes are: the stretches of a column that are
///              not the same in all its paintings, four words each, the
///              column, the first row, how many, and where its classes are
///              from the start of the list: a byte a painting, the same in
///              two that have the same cells in the whole stretch
///   +21 byte   in the first record, how many paintings it has
///   +22 word   how many changes
/// ```
///
/// And `paint_pieces`, four bytes a piece: where it starts, and a spare
/// byte, so that a number's high byte with its low two bits off, plus the
/// map's first, is the offset of its piece.
pub fn paint_table(out: &mut Inc, maps: &[Map]) -> Result<()> {
    out.line("; The painted maps: see `panorama.rs` in rm2k-snes-mapdata and `painted.s`.");
    let painted = |m: &&Map| m.panorama.as_ref().is_some_and(|p| p.mode == 4);
    let swaps = maps
        .iter()
        .filter(painted)
        .any(|m| m.panorama.as_ref().is_some_and(|p| !p.images.is_empty()));
    let stride = if swaps {
        out.line("paint_swaps = 1");
        PAINT_STRIDE + PAINT_SWAP_BYTES
    } else {
        PAINT_STRIDE
    };
    out.constant("PAINT_STRIDE", stride);
    out.constant("PAINT_COLUMNS", vram::PAINTED_COLUMNS);
    out.constant("PAINT_ROWS", vram::PAINTED_ROWS);
    out.constant("PAINT_PIECE_CELLS", PAINT_PIECE_CELLS);
    let mut pieces_table = Vec::new();
    let mut records = Vec::new();
    for (number, map) in maps.iter().enumerate() {
        let Some(p) = map.panorama.as_ref().filter(|p| p.mode == 4) else {
            continue;
        };
        let layout = crate::record::layout_of(map)?;
        let pieces = layout.panorama.filter(|q| q.mode == 4).ok_or_else(|| {
            Bad::new(format!(
                "map {}: it is painted and its layout {} is not for a painted map",
                map.id, layout.name
            ))
        })?;
        let rows = p.tilemap.len();
        let cols = p.tilemap.first().map_or(0, Vec::len);
        let column_bytes = rows * 2;
        if rows == 0
            || p.tiles.len() != cols * rows * CELL_BYTES
            || rows * cols > 0x10000
            || column_bytes > 0x8000
        {
            return Err(Bad::new(format!(
                "map {}: a painting of {cols}x{rows} cells with {} bytes of tiles",
                map.id,
                p.tiles.len()
            )));
        }
        if let Some(i) = p
            .images
            .iter()
            .find(|i| i.tiles.len() != p.tiles.len() || i.tilemap != p.tilemap)
        {
            return Err(Bad::new(format!(
                "map {}: its painting {} is not in the palettes of its own, cell by cell",
                map.id, i.name
            )));
        }
        // The runtime keeps its queue and the cells it gathers at the end
        // of the grid's bank: the grid and what lives behind it have to end
        // before. See `PAINT_Q` in `painted.s`.
        let in_wram = map.grid().len() + map.ram_len() + map.block_terrain.len();
        if in_wram > crate::materials::PAINT_ROOM {
            return Err(Bad::new(format!(
                "map {}: it is painted and its grid takes {in_wram} bytes of WRAM, past the painted maps' queue",
                map.id
            )));
        }
        let mut attrs = Vec::with_capacity(rows * cols);
        for x in 0..cols {
            for row in &p.tilemap {
                attrs.push(((row[x] >> 8) & 0xFC) as u8);
            }
        }
        let attrs_label = format!("paint_attrs_{number}");
        out.block(&attrs_label, &attrs);
        // Each cell's number, column by column, a cell not seen before on
        // the map taking the next one: a stretch of it seen for the first
        // time is a run of its pieces. A map has at most 65,536 cells, so
        // a word numbers them.
        let mut numbers: HashMap<&[u8], u16> = HashMap::new();
        let mut cells: Vec<&[u8]> = Vec::new();
        let mut indices = Vec::new();
        for tiles in paintings(p) {
            let mut index = Vec::with_capacity(rows * cols);
            for cell in tiles.chunks(CELL_BYTES) {
                let next = cells.len();
                let n = *numbers.entry(cell).or_insert_with(|| {
                    cells.push(cell);
                    next as u16
                });
                index.push(n);
            }
            indices.push(index);
        }
        if cells.len() > 0x10000 {
            return Err(Bad::new(format!(
                "map {}: its paintings have {} distinct cells, and a word numbers them",
                map.id,
                cells.len()
            )));
        }
        let first_piece = pieces_table.len() * 4;
        for (k, piece) in cells.chunks(PAINT_PIECE_CELLS).enumerate() {
            let label = format!("paint_tiles_{number}_{k}");
            out.block(&label, &piece.concat());
            pieces_table.push(format!("    .byte {}, 0", pointer(&label)));
        }
        if pieces_table.len() * 4 > 0x10000 {
            return Err(Bad::new(format!(
                "map {}: the painted maps' pieces pass what a word's offset reaches",
                map.id
            )));
        }
        // The numbers in pieces of whole columns that fit in half a bank:
        // the packing places a `.block` whole, and a column never crosses.
        let per_piece = (0x8000 / column_bytes).max(1);
        let mut columns_labels = Vec::new();
        for (painting, index) in indices.iter().enumerate() {
            let of = |label: String| match painting {
                0 => label,
                _ => format!("{label}_of_{painting}"),
            };
            let words: Vec<u8> = index.iter().flat_map(|n| n.to_le_bytes()).collect();
            let mut columns = Vec::with_capacity(cols);
            for (k, piece) in words.chunks(per_piece * column_bytes).enumerate() {
                let label = of(format!("paint_cells_{number}_{k}"));
                out.block(&label, piece);
                for c in 0..piece.len() / column_bytes {
                    columns.push(pointer(&format!("{label} + {}", c * column_bytes)));
                }
            }
            let columns_label = of(format!("paint_columns_{number}"));
            out.declare(&columns_label, cols * 3);
            for c in &columns {
                out.line(&format!("    .byte {c}"));
            }
            columns_labels.push(columns_label);
        }
        let changes = changes(&indices, rows);
        let changes_label = format!("paint_changes_{number}");
        if !changes.is_empty() {
            out.block(&changes_label, &change_list(&changes, &indices, rows)?);
        }
        for (k, columns_label) in columns_labels.iter().enumerate() {
            let mut r = String::new();
            let _ = writeln!(
                r,
                "    ; --- map {} {:?}: {} painted ---",
                map.id,
                map.name,
                if k == 0 {
                    &p.name
                } else {
                    &p.images[k - 1].name
                }
            );
            let _ = writeln!(r, "    .word {number}, {cols}, {rows}");
            let _ = writeln!(r, "    .byte {}", pointer(&attrs_label));
            let _ = writeln!(r, "    .byte {}", pointer(columns_label));
            let _ = writeln!(
                r,
                "    .word ${:04X}, ${:04X}",
                pieces.tiles[0].base,
                vram::PAINTED_BLANK
            );
            let _ = writeln!(r, "    .word {first_piece}");
            if swaps {
                let at = match changes.len() {
                    0 => "0, 0, 0".to_string(),
                    _ => pointer(&changes_label),
                };
                let count = if k == 0 { indices.len() } else { 0 };
                let _ = writeln!(r, "    .byte {at}, {count}");
                let _ = writeln!(r, "    .word {}", changes.len());
            }
            records.push(r.trim_end().to_string());
        }
    }
    out.declare("paint_pieces", 4 * pieces_table.len());
    for piece in &pieces_table {
        out.line(piece);
    }
    out.ended("paint_table", stride, &records);
    Ok(())
}

/// A painted map's paintings' cells, its own first: see [`paint_table`].
fn paintings(p: &crate::request::Panorama) -> impl Iterator<Item = &Vec<u8>> {
    std::iter::once(&p.tiles).chain(p.images.iter().map(|i| &i.tiles))
}

/// [`changes`] as the cartridge carries them: see [`paint_table`].
fn change_list(changes: &[[usize; 3]], paintings: &[Vec<u16>], rows: usize) -> Result<Vec<u8>> {
    let mut classes: Vec<Vec<u8>> = Vec::new();
    let mut words = Vec::with_capacity(changes.len() * 4);
    for &[column, row, count] in changes {
        let cells = |p: &'_ [u16]| p[column * rows + row..][..count].to_vec();
        let of: Vec<u8> = paintings
            .iter()
            .map(|p| {
                let same = paintings.iter().position(|q| cells(q) == cells(p));
                same.expect("itself") as u8
            })
            .collect();
        let k = classes.iter().position(|c| *c == of).unwrap_or_else(|| {
            classes.push(of);
            classes.len() - 1
        });
        let at = changes.len() * 8 + k * paintings.len();
        words.extend([column, row, count, at]);
    }
    let mut out = Vec::with_capacity(words.len() * 2);
    for word in words {
        let word = u16::try_from(word)
            .map_err(|_| Bad::new(format!("a painted map's changes pass a word: {word}")))?;
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend(classes.into_iter().flatten());
    Ok(out)
}

/// The stretches of a column whose cells are not the same in every one of
/// `paintings` —each its cells' numbers, column by column of `rows`—: the
/// column, the first row and how many.
fn changes(paintings: &[Vec<u16>], rows: usize) -> Vec<[usize; 3]> {
    let mut out: Vec<[usize; 3]> = Vec::new();
    let mut open = false;
    for at in 0..paintings[0].len() {
        let same = paintings.iter().all(|p| p[at] == paintings[0][at]);
        if same {
            open = false;
            continue;
        }
        match out.last_mut() {
            Some(last) if open && !at.is_multiple_of(rows) => last[2] += 1,
            _ => out.push([at / rows, at % rows, 1]),
        }
        open = true;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What [`panorama_table`] writes of `maps`.
    fn panorama_text(maps: &[Map], msu: bool) -> Result<String> {
        let mut out = Inc::default();
        panorama_table(&mut out, maps, msu)?;
        Ok(out.into_text())
    }

    /// What [`paint_table`] writes of `maps`.
    fn paint_text(maps: &[Map]) -> Result<String> {
        let mut out = Inc::default();
        paint_table(&mut out, maps)?;
        Ok(out.into_text())
    }

    #[test]
    fn the_speeds_are_rm2ks() {
        assert_eq!(auto_step(1), -2);
        assert_eq!(auto_step(8), -256);
        assert_eq!(auto_step(-4), 16);
        assert_eq!(auto_step(0), 0);
    }

    /// The northern bridge: 70 cells across, a panorama of 640. RM2k's
    /// camera goes 800 pixels and the panorama 320 of them.
    #[test]
    fn a_panorama_that_does_not_loop_moves_with_the_camera() {
        assert_eq!(proportion(70, RM2K_W, 640), (320, 800));
        // Fifteen cells down is one screen: it does not move.
        assert_eq!(proportion(15, RM2K_H, 320), (0, 0));
        // One as wide as the screen does not either.
        assert_eq!(proportion(70, RM2K_W, 320), (0, 0));
    }

    /// A map of `tests/maps.json` with a panorama in mode 3 of two tiles,
    /// and the pictures `images` names besides it.
    fn with_panorama(images: &[&str], none_first: bool) -> Map {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        map.layout = vram::LAYOUT_PANORAMA_MODE3.name.to_string();
        let picture = |name: &str, colour: u16| {
            serde_json::json!({
                "name": name, "size": [16, 8], "stretch": [16, 8],
                "tiles": crate::hex::encode(&[colour as u8; 64]), "tilemap": [[0, 1]],
                "backdrop": null, "first": 112, "cgram": vec![colour; 16],
            })
        };
        let mut pano = picture("own", 1);
        pano["mode"] = serde_json::json!(3);
        pano["loop"] = serde_json::json!([true, false]);
        pano["auto"] = serde_json::json!([2, 0]);
        pano["images"] = images
            .iter()
            .enumerate()
            .map(|(k, n)| picture(n, k as u16 + 2))
            .collect();
        pano["none_first"] = serde_json::json!(none_first);
        map.panorama = Some(serde_json::from_value(pano).unwrap());
        map
    }

    /// A map that shows only its own panorama gets the record it always
    /// got; one whose `ChangePBG`s name others gets one per picture, each
    /// with its colours, and the first says how many; one without its own
    /// starts with an empty one, which neither loops nor scrolls.
    #[test]
    fn a_map_that_swaps_pictures_has_a_record_for_each() {
        let records = |out: &str| out.matches("    ; --- map ").count();
        let alone = panorama_text(&[with_panorama(&[], false)], false).unwrap();
        assert_eq!(records(&alone), 1);
        assert!(
            alone.contains(&format!(".res {}", PANO_STRIDE - 54)),
            "{alone}"
        );
        assert!(!alone.contains("pano_colors"), "{alone}");
        let two = panorama_text(&[with_panorama(&["other"], false)], false).unwrap();
        assert_eq!(records(&two), 2);
        assert!(
            two.contains("pano_colors_0:") && two.contains("pano_colors_0_1:"),
            "{two}"
        );
        assert!(
            two.contains(&format!(
                "    .byte 112\n    .word 16\n    .byte 2\n    .res {}",
                PANO_STRIDE - 61
            )),
            "{two}"
        );
        assert!(two.contains(": other in mode 3 ---"), "{two}");
        let none = panorama_text(&[with_panorama(&["other"], true)], false).unwrap();
        assert_eq!(records(&none), 3);
        let first = &none[none.find("pano_table:").unwrap()..];
        let first = &first[..first.find("    ; --- map 1 ").map_or(first.len(), |i| i)];
        // The empty one: mode 3, no loop; no scroll of its own; 8x8; no colours.
        assert!(first.contains(": no panorama in mode 3 ---\n    .word 0\n    .byte 3, 0\n    .word $0000, $0000\n    .word $0008, $0008"), "{first}");
        assert!(
            first.contains("    .byte 0, 0, 0\n    .byte 0\n    .word 0\n    .byte 3\n"),
            "{first}"
        );
    }

    /// A map whose panorama goes under a veil in BG3: its map at 4 bits in
    /// `units` 64-byte units, and a veil of `veil` 2-bit tiles.
    fn under_veil(units: usize, veil: usize) -> Map {
        let mut map = with_panorama(&[], false);
        map.layout = vram::LAYOUT_PANORAMA_VEIL.name.to_string();
        map.bpp = 4;
        map.tiles = vec![0; units * crate::snes::BYTES_PER_TILE];
        let p = map.panorama.as_mut().unwrap();
        p.mode = 5;
        p.veil_bg3 = Some(crate::request::VeilBg3 {
            tiles: (0..veil * 16).map(|b| (b / 16) as u8).collect(),
            tilemap: vec![vec![0, 1], vec![(veil - 1) as u16 | 0x1000, 0]],
        });
        map
    }

    /// The veil's tiles go right after the map's, in the region they share:
    /// its record says where, and its tilemap numbers them from there. The
    /// peak of Vampires Dawn, 49 units, puts them at $2620, numbers 196 on;
    /// a map that leaves the veil fewer than it has is refused.
    #[test]
    fn a_veil_in_bg3_starts_where_its_map_ends() {
        for (units, start, first) in [(48, 0x2600, 192), (49, 0x2620, 196), (7, 0x20E0, 28)] {
            let out = panorama_text(&[under_veil(units, 743)], false).unwrap();
            assert!(
                out.contains(&format!(
                    "its veil in BG3, 743 tiles after the map's {units} units ---\n    .word 0\n    \
                     .byte <(veil3_tiles_0), >(veil3_tiles_0), ^(veil3_tiles_0)\n    .word 11888\n    \
                     .byte <(veil3_map_0), >(veil3_map_0), ^(veil3_map_0)\n    .word ${start:04X}\n"
                )),
                "{out}"
            );
            assert!(!out.contains("VEIL3_VRAM_TILES"), "{out}");
            assert!(out.contains("VEIL3_STRIDE = 12"), "{out}");
            let cells: Vec<u16> = under(&out, "veil3_map_0")
                .chunks(2)
                .map(|w| u16::from_le_bytes([w[0], w[1]]))
                .collect();
            assert_eq!(cells[..2], [first, first + 1]);
            assert_eq!(cells[32], (first + 742) | 0x1000);
        }
        // 49 units leave 828: the veil's 828 fit, and its last is 1023.
        let out = panorama_text(&[under_veil(49, 828)], false).unwrap();
        let cells: Vec<u16> = under(&out, "veil3_map_0")
            .chunks(2)
            .map(|w| u16::from_le_bytes([w[0], w[1]]))
            .collect();
        assert_eq!(cells[32] & 0x3FF, 1023);
        let refused = |units, veil| {
            panorama_text(&[under_veil(units, veil)], false)
                .unwrap_err()
                .message()
                .to_string()
        };
        assert_eq!(
            refused(49, 829),
            "map 7: its veil has 829 tiles and the layout leaves it 828 after the map's 49 units"
        );
        assert_eq!(
            refused(256, 2),
            "map 7: its veil has 2 tiles and the layout leaves it 0 after the map's 256 units"
        );
    }

    /// The bytes of the block `label` in the `.inc`.
    fn block_bytes(out: &str, label: &str) -> Vec<u8> {
        let at = out
            .find(&format!("\n{label}:\n"))
            .unwrap_or_else(|| panic!("{out}"));
        out[at + label.len() + 3..]
            .lines()
            .take_while(|l| l.starts_with("    .byte $"))
            .flat_map(|l| l.trim_start_matches("    .byte ").split(','))
            .map(|b| u8::from_str_radix(&b[1..], 16).unwrap())
            .collect()
    }

    /// The tiles travel as an LZ2 stream that gives back the picture's
    /// bytes, with the cap the runtime checks; the tilemap stays raw.
    #[test]
    fn the_tiles_go_compressed() {
        let out = panorama_text(&[with_panorama(&["other"], true)], false).unwrap();
        assert!(out.contains("LZ2_CAP_PANORAMA = $6000"), "{out}");
        for (label, colour) in [("pano_tiles_0_1", 1u8), ("pano_tiles_0_2", 2)] {
            let stream = block_bytes(&out, label);
            assert!(stream.len() < 64, "{label} is {} bytes", stream.len());
            assert_eq!(
                lz2::decompress(&stream).unwrap(),
                vec![colour; 64],
                "{label}"
            );
        }
        assert_eq!(
            lz2::decompress(&block_bytes(&out, "pano_tiles_0")).unwrap(),
            vec![0; 32]
        );
        assert_eq!(block_bytes(&out, "pano_map_0_1").len(), 4);
    }

    #[test]
    fn the_running_position_wraps_where_both_do() {
        assert_eq!(lcm(512, 640), 2560);
        assert_eq!(lcm(256, 320), 1280);
        assert_eq!(lcm(256, 240), 3840);
    }

    /// A map painted with `columns`, each a column of cells top to bottom,
    /// a cell being the byte it is filled with.
    fn painted(columns: &[&[u8]]) -> Map {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        map.layout = vram::LAYOUT_PAINTED.name.to_string();
        let rows = columns[0].len();
        let tiles: Vec<u8> = columns
            .iter()
            .flat_map(|c| c.iter().flat_map(|&b| [b; 32]))
            .collect();
        let tilemap: Vec<Vec<u16>> = (0..rows)
            .map(|y| {
                (0..columns.len())
                    .map(|x| (x * rows + y) as u16 | 0x2400)
                    .collect()
            })
            .collect();
        let pano = serde_json::json!({
            "name": "painting", "mode": 4,
            "size": [columns.len() * 8, rows * 8], "stretch": [columns.len() * 8, rows * 8],
            "loop": [false, false], "auto": [0, 0],
            "tiles": crate::hex::encode(&tiles), "tilemap": tilemap, "backdrop": null,
        });
        map.panorama = Some(serde_json::from_value(pano).unwrap());
        map
    }

    /// The `.byte` and `.word` lines under `label`, up to the next block.
    fn under(text: &str, label: &str) -> Vec<u8> {
        let start = text.find(&format!("\n{label}:\n")).expect(label) + label.len() + 3;
        let end = text[start..]
            .find(".block")
            .map_or(text.len(), |e| start + e);
        crate::asm::numeric_bytes(&text[start..end]).unwrap()
    }

    /// Each distinct cell of a map goes once, and the map carries each of
    /// its cells' number column by column, and where its pieces start: what
    /// `paint_stage` and `paint_source_of` in `painted.s` read back.
    #[test]
    fn a_painted_cell_is_in_the_cartridge_once_a_map() {
        let maps = [
            painted(&[&[1, 2], &[1, 3], &[2, 2]]),
            painted(&[&[3, 4], &[1, 1], &[4, 3]]),
        ];
        let text = paint_text(&maps).unwrap();
        let words = |label: &str| -> Vec<u16> {
            under(&text, label)
                .chunks(2)
                .map(|w| u16::from_le_bytes([w[0], w[1]]))
                .collect()
        };
        assert_eq!(words("paint_cells_0_0"), [0, 1, 0, 2, 1, 1]);
        assert_eq!(words("paint_cells_1_0"), [0, 1, 2, 2, 1, 0]);
        for (label, fills) in [
            ("paint_tiles_0_0", [1u8, 2, 3]),
            ("paint_tiles_1_0", [3, 4, 1]),
        ] {
            let cells = under(&text, label);
            assert_eq!(cells.len(), 3 * 32, "{label}");
            for (n, fill) in fills.iter().enumerate() {
                assert_eq!(cells[n * 32..n * 32 + 32], [*fill; 32], "{label}, cell {n}");
            }
        }
        assert!(text.contains(
            "paint_pieces:\n    .byte <(paint_tiles_0_0), >(paint_tiles_0_0), ^(paint_tiles_0_0), 0\n    \
             .byte <(paint_tiles_1_0), >(paint_tiles_1_0), ^(paint_tiles_1_0), 0\n"
        ));
        // Each record ends in its first piece's offset in `paint_pieces`.
        let records = text.split("paint_table:").nth(1).unwrap();
        let firsts: Vec<&str> = records
            .lines()
            .filter(|l| l.starts_with("    .word") && !l.contains(','))
            .collect();
        assert_eq!(firsts, ["    .word 0", "    .word 4", "    .word $FFFF"]);
        // The attributes stay a byte a cell: palette 1, from `$2400`.
        assert_eq!(under(&text, "paint_attrs_0"), [0x24; 6]);
    }

    /// A map that swaps its painting: the others' cells count on from its
    /// own, each has its record, and the stretches that are not the same in
    /// all of them are in the list `paint_refresh` in `painted.s` walks.
    #[test]
    fn a_map_that_swaps_its_painting_has_a_record_for_each() {
        let still = painted(&[&[1, 2], &[1, 3]]);
        let mut swaps = painted(&[&[1, 2, 3], &[4, 4, 4]]);
        let other = |columns: &[&[u8]]| -> crate::request::PanoramaImage {
            let p = painted(columns).panorama.unwrap();
            serde_json::from_value(serde_json::json!({
                "name": "other", "size": p.size, "stretch": p.stretch,
                "tiles": crate::hex::encode(&p.tiles), "tilemap": p.tilemap, "backdrop": null,
                "first": 16, "cgram": [],
            }))
            .unwrap()
        };
        swaps.panorama.as_mut().unwrap().images = vec![
            other(&[&[1, 5, 6], &[4, 4, 4]]),
            other(&[&[1, 2, 3], &[6, 4, 7]]),
        ];
        let text = paint_text(&[still, swaps]).unwrap();
        assert!(text.contains("paint_swaps = 1\n"));
        assert!(text.contains(&format!("PAINT_STRIDE = {}\n", PAINT_STRIDE + 6)));
        let words = |label: &str| -> Vec<u16> {
            under(&text, label)
                .chunks(2)
                .map(|w| u16::from_le_bytes([w[0], w[1]]))
                .collect()
        };
        assert_eq!(words("paint_cells_1_0"), [0, 1, 2, 3, 3, 3]);
        assert_eq!(words("paint_cells_1_0_of_1"), [0, 4, 5, 3, 3, 3]);
        assert_eq!(words("paint_cells_1_0_of_2"), [0, 1, 2, 5, 3, 6]);
        // Column, first row, how many and where its classes are: the first
        // stretch is the second painting's alone, the other two the third's.
        let list = under(&text, "paint_changes_1");
        let numbers: Vec<u16> = list[..24]
            .chunks(2)
            .map(|w| u16::from_le_bytes([w[0], w[1]]))
            .collect();
        assert_eq!(numbers, [0, 1, 2, 24, 1, 0, 1, 27, 1, 2, 1, 27]);
        assert_eq!(list[24..], [0, 1, 0, 0, 0, 2]);
        let records = text.split("paint_table:").nth(1).unwrap();
        let ends: Vec<&str> = records
            .lines()
            .filter(|l| l.starts_with("    .byte") && l.matches(',').count() == 3)
            .collect();
        let at = pointer("paint_changes_1");
        assert_eq!(
            ends,
            [
                "    .byte 0, 0, 0, 1".to_string(),
                format!("    .byte {at}, 3"),
                format!("    .byte {at}, 0"),
                format!("    .byte {at}, 0"),
            ]
        );
        // One whose cells take another palette cannot be swapped in.
        let mut wrong = painted(&[&[1, 2]]);
        let mut image = other(&[&[1, 3]]);
        image.tilemap[0][0] ^= 0x0400;
        wrong.panorama.as_mut().unwrap().images = vec![image];
        assert!(paint_text(&[wrong]).is_err());
    }
}
