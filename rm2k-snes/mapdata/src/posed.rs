//! The still events drawn into the background's cells —see `posed` in
//! Wally—, as the console reads them: `posed.s` in the runtime.
//!
//! Their rows stay in the map's table, with the page's graphic, pose and
//! visibility as any still row; what tells them apart is the attribute
//! byte, whose priority bits say 3 —no character's object has it: priority
//! 3 is the pictures', the timer's, the arrow's— and whose palette bits say
//! which of the event's characters it shows; and the tile byte, which holds
//! the event's number in this table instead of a tile.

use crate::asm::{block, pointer};
use crate::fail::{Bad, Result};
use crate::request::Map;

/// The attribute byte of a row drawn into the background: priority 3 and
/// the character in the palette's bits. `posed_row` in `posed.s` tells the
/// rows apart by it.
pub fn attributes(graphic: u8) -> u8 {
    0x30 | ((graphic & 0x07) << 1)
}

/// The grid's place in WRAM: its second 32 KB are the upper half of bank
/// $7F. See [`crate::materials::GRID_AT`].
const GRID: u32 = crate::materials::GRID_AT as u32;
const GRID_HIGH: u32 = crate::materials::GRID_HIGH_AT as u32;

/// How many a map can have: the row's tile byte numbers them, and the
/// console's table of what each one shows has this many bytes.
pub const POSED_MAX: usize = 104;

/// One record per event, [`POSED_STRIDE`] bytes:
///
/// ```text
///   +0  long   its cell of the grid in WRAM
///   +3  word   its cell in 8x8 cells, x and y
///   +7  word   the block of its cell without it
///   +9  word   where its blocks start, from the map's record
///   +11 byte   the key it starts with: character * 12 + pose, $FF hidden
/// ```
///
/// and after them each one's blocks, twelve words per character, one per
/// pose.
pub const POSED_STRIDE: usize = 12;

/// The table of every map that has some: `posed_table`, five bytes a map —its
/// index in `map_table` and where its record is— ended by $FFFF; and each
/// map's record, its count first. See `posed_find` in the runtime.
pub fn posed_table(maps: &[Map]) -> Result<String> {
    let mut out = vec![
        "; The still events drawn into the background: see `posed.rs` in rm2k-snes-mapdata and `posed.s`."
            .to_string(),
        "posed_stills = 1".to_string(),
        format!("POSED_STRIDE = {POSED_STRIDE}"),
        format!("POSED_MAX = {POSED_MAX}"),
    ];
    let mut entries = Vec::new();
    for (number, map) in maps.iter().enumerate() {
        if map.posed.is_empty() {
            continue;
        }
        if map.posed.len() > POSED_MAX {
            return Err(Bad::answer(format!(
                "map {}: {} events drawn into the background and the console numbers {POSED_MAX}",
                map.id,
                map.posed.len()
            )));
        }
        // Drawing one in writes its block into the grid, and a grid that
        // stays in the cartridge cannot be written: see `posed_grid`.
        if map.grid_in_rom() {
            return Err(Bad::answer(format!(
                "map {}: {} events drawn into the background, and its grid stays in the \
                 cartridge, where `posed_grid` cannot write their blocks",
                map.id,
                map.posed.len()
            )));
        }
        let bytes = if map.narrow() { 1 } else { 2 };
        let width = map.size[0];
        let head = 1 + POSED_STRIDE * map.posed.len();
        let mut data = vec![map.posed.len() as u8];
        let mut blocks: Vec<u16> = Vec::new();
        for p in &map.posed {
            let offset = ((i64::from(p.y) * width + i64::from(p.x)) * bytes) as u32;
            let at = if offset < 0x8000 {
                GRID + offset
            } else {
                GRID_HIGH + offset - 0x8000
            };
            data.extend_from_slice(&at.to_le_bytes()[..3]);
            data.extend_from_slice(&((p.x * 2) as u16).to_le_bytes());
            data.extend_from_slice(&((p.y * 2) as u16).to_le_bytes());
            data.extend_from_slice(&p.none.to_le_bytes());
            let from = (head + 2 * blocks.len()) as u16;
            data.extend_from_slice(&from.to_le_bytes());
            data.push(p.start);
            blocks.extend(&p.blocks);
        }
        for b in blocks {
            data.extend_from_slice(&b.to_le_bytes());
        }
        let label = format!("posed_{number}");
        out.push(block(&label, &data));
        entries.push(format!("    .word {number}\n    .byte {}", pointer(&label)));
    }
    out.push(format!(".block {}", 5 * entries.len() + 2));
    out.push("posed_table:".into());
    out.extend(entries);
    out.push("    .word $FFFF".into());
    Ok(out.join("\n"))
}

/// How many groups a map can have: the console keeps whether each shows in
/// a byte of its own.
pub const GROUPS_MAX: usize = 8;

/// One record per group, [`GROUP_STRIDE`] bytes, after the map's count:
///
/// ```text
///   +0 word   the leader's index in the map's event table
///   +2 word   how many cells
///   +4 word   where its cells start, from the map's record
/// ```
///
/// and after them each group's cells, [`GROUP_CELL`] bytes each:
///
/// ```text
///   +0 long   the cell of the grid in WRAM
///   +3 word   its block with the group
///   +5 word   and without it, as the map draws it
/// ```
pub const GROUP_STRIDE: usize = 6;
pub const GROUP_CELL: usize = 7;

/// The groups of still events drawn into the background —see `group` in
/// Wally—: `group_table`, five bytes a map —its index in `map_table` and
/// where its record is— ended by $FFFF; and each map's record, its count
/// first. See `group_find` in the runtime's `posed.s`.
pub fn group_table(maps: &[Map]) -> Result<String> {
    let mut out = vec![
        "; The groups of still events drawn into the background: see `posed.rs` in rm2k-snes-mapdata and `posed.s`."
            .to_string(),
        "posed_groups = 1".to_string(),
        format!("GROUP_STRIDE = {GROUP_STRIDE}"),
        format!("GROUP_CELL = {GROUP_CELL}"),
        format!("GROUPS_MAX = {GROUPS_MAX}"),
    ];
    let mut entries = Vec::new();
    for (number, map) in maps.iter().enumerate() {
        if map.groups.is_empty() {
            continue;
        }
        if map.groups.len() > GROUPS_MAX {
            return Err(Bad::answer(format!(
                "map {}: {} groups of still events drawn into the background and the console \
                 keeps {GROUPS_MAX}",
                map.id,
                map.groups.len()
            )));
        }
        // The console writes a group's cells into the grid, and a grid that
        // stays in the cartridge cannot be written: see `group_cells`.
        if map.grid_in_rom() {
            return Err(Bad::answer(format!(
                "map {}: {} groups of still events drawn into the background, and its grid stays \
                 in the cartridge, where `group_cells` cannot write their blocks",
                map.id,
                map.groups.len()
            )));
        }
        let bytes = if map.narrow() { 1 } else { 2 };
        let width = map.size[0];
        let mut data = vec![map.groups.len() as u8];
        let mut cells: Vec<u8> = Vec::new();
        let head = 1 + GROUP_STRIDE * map.groups.len();
        for g in &map.groups {
            data.extend_from_slice(&(g.leader as u16).to_le_bytes());
            data.extend_from_slice(&(g.cells.len() as u16).to_le_bytes());
            data.extend_from_slice(&((head + cells.len()) as u16).to_le_bytes());
            for &(x, y, with, without) in &g.cells {
                let offset = ((i64::from(y) * width + i64::from(x)) * bytes) as u32;
                let at = if offset < 0x8000 {
                    GRID + offset
                } else {
                    GRID_HIGH + offset - 0x8000
                };
                cells.extend_from_slice(&at.to_le_bytes()[..3]);
                cells.extend_from_slice(&with.to_le_bytes());
                cells.extend_from_slice(&without.to_le_bytes());
            }
        }
        data.extend(cells);
        if data.len() > 0x10000 {
            return Err(Bad::answer(format!(
                "map {}: its groups' record takes {} bytes, past a bank",
                map.id,
                data.len()
            )));
        }
        let label = format!("groups_{number}");
        out.push(block(&label, &data));
        entries.push(format!("    .word {number}\n    .byte {}", pointer(&label)));
    }
    out.push(format!(".block {}", 5 * entries.len() + 2));
    out.push("group_table:".into());
    out.extend(entries);
    out.push("    .word $FFFF".into());
    Ok(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first map of `tests/maps.json` with one event drawn into the
    /// background, at (3, 2).
    fn with_one() -> Map {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        let mut blocks = vec![7u16; 12];
        blocks[10] = 8;
        map.posed = vec![wally::posed::Placed {
            event: 5,
            graphics: Vec::new(),
            x: 3,
            y: 2,
            blocks,
            none: 6,
            start: 7,
        }];
        map
    }

    /// The record says where its cell is in the grid and in 8x8 cells,
    /// the cell without it, where its blocks are and the key it starts
    /// with; its blocks follow, a word each.
    #[test]
    fn an_event_s_record_and_its_blocks() {
        let map = with_one();
        let text = posed_table(&[map]).unwrap();
        assert!(text.contains("posed_stills = 1"));
        assert!(text.contains("posed_table:"));
        assert!(text.contains("    .word 0\n    .byte <(posed_0), >(posed_0), ^(posed_0)"));
        let first = text.lines().position(|l| l == "posed_0:").unwrap();
        let bytes: Vec<u8> = text
            .lines()
            .skip(first + 1)
            .take_while(|l| l.starts_with("    .byte $"))
            .flat_map(|l| {
                l.trim_start_matches("    .byte ")
                    .split(',')
                    .map(|b| u8::from_str_radix(b.trim().trim_start_matches('$'), 16).unwrap())
                    .collect::<Vec<_>>()
            })
            .collect();
        let map = with_one();
        let cell = (2 * map.size[0] + 3) as u32 * if map.narrow() { 1 } else { 2 };
        assert_eq!(bytes[0], 1);
        assert_eq!(&bytes[1..4], &(GRID + cell).to_le_bytes()[..3]);
        assert_eq!(&bytes[4..8], &[6, 0, 4, 0]);
        assert_eq!(&bytes[8..10], &[6, 0]);
        assert_eq!(&bytes[10..12], &13u16.to_le_bytes());
        assert_eq!(bytes[12], 7);
        assert_eq!(&bytes[13..15], &[7, 0]);
        assert_eq!(&bytes[13 + 20..13 + 22], &[8, 0]);
    }

    /// The bytes of the block `label` in `text`.
    fn bytes_of(text: &str, label: &str) -> Vec<u8> {
        let first = text.lines().position(|l| l == label).unwrap();
        text.lines()
            .skip(first + 1)
            .take_while(|l| l.starts_with("    .byte $"))
            .flat_map(|l| {
                l.trim_start_matches("    .byte ")
                    .split(',')
                    .map(|b| u8::from_str_radix(b.trim().trim_start_matches('$'), 16).unwrap())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// A group's record says its leader, how many cells and where they
    /// are; each cell, its place in the grid and its blocks with the group
    /// and without it.
    #[test]
    fn a_group_s_record_and_its_cells() {
        let mut map = with_one();
        map.posed.clear();
        map.groups = vec![wally::group::Placed {
            leader: 9,
            cells: vec![(3, 1, 40, 5), (3, 2, 41, 6)],
        }];
        let text = group_table(&[map]).unwrap();
        assert!(text.contains("posed_groups = 1"));
        assert!(text.contains("    .word 0\n    .byte <(groups_0), >(groups_0), ^(groups_0)"));
        let bytes = bytes_of(&text, "groups_0:");
        let map = with_one();
        let bytes_per = if map.narrow() { 1 } else { 2 };
        let cell = |x: i64, y: i64| GRID + ((y * map.size[0] + x) * bytes_per) as u32;
        assert_eq!(bytes[0], 1);
        assert_eq!(&bytes[1..7], &[9, 0, 2, 0, 7, 0]);
        assert_eq!(&bytes[7..10], &cell(3, 1).to_le_bytes()[..3]);
        assert_eq!(&bytes[10..14], &[40, 0, 5, 0]);
        assert_eq!(&bytes[14..17], &cell(3, 2).to_le_bytes()[..3]);
        assert_eq!(&bytes[17..21], &[41, 0, 6, 0]);
        assert_eq!(bytes.len(), 21);
    }

    #[test]
    fn a_posed_row_has_the_priority_no_character_has() {
        assert_eq!(super::attributes(0), 0x30);
        assert_eq!(super::attributes(5), 0x3A);
    }
}
