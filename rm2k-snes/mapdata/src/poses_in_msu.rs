//! The characters' poses read from the `.msu` into WRAM as each map loads,
//! with the table that points at them: `[rom] poses_in_msu`, for a game
//! whose ROM does not hold them. See `poses_from_msu.s` in the runtime,
//! which reads what this writes, and "The poses, in WRAM" in the book's
//! `internals/the-msu-file.md`.
//!
//! A map's poses go where its grid and what lives behind it leave the upper
//! halves of the two WRAM banks free, which only a battle writes over: the
//! console puts them back with the grid. The vblank uploads a pose from
//! wherever its pointer says, so nothing else knows.
//!
//! **What stays in the ROM.** The leaders' poses, because a leader's table
//! is shared by most maps of a cartridge and names them by address. And
//! what does not fit: a pose is in the ROM or in the `.msu` for the whole
//! cartridge, since one a map needs in the ROM costs its bytes once and is
//! then there for all. [`choose`] picks the ones that let every map fit
//! for the fewest bytes.

use crate::asm::{pointer, Inc};
use crate::materials::{RawBlocks, BEHIND_ROOM, GRID_AT, GRID_HIGH_AT, HALF_GRID, PAINT_ROOM};
use crate::objects::SPRITE_POSES;
use crate::request::Map;
use std::collections::{BTreeMap, BTreeSet};

/// A character's entry in a map's pose table: twelve 24-bit pointers.
pub const ENTRY: usize = 3 * SPRITE_POSES;

/// A free stretch of WRAM: where it starts, and its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub at: usize,
    pub bytes: usize,
}

/// What a map leaves of each upper half: `raw` is what the console
/// decompresses there. A painted map keeps its DMAs' queue at the top of
/// the first, and no map reaches `GRID_TOP`, at the top of the second.
pub fn rooms(map: &Map, raw: &RawBlocks) -> [Room; 2] {
    let of = |kind: &str| raw.get(kind).map_or(0, Vec::len);
    let painted = map.panorama.as_ref().is_some_and(|p| p.mode == 4);
    let cells = of("map_cells");
    let low = cells.min(HALF_GRID);
    let high = cells - low + of("map_ram") + of("map_code") + of("map_pages");
    let top = if painted { PAINT_ROOM } else { HALF_GRID };
    [
        Room {
            at: GRID_AT + low,
            bytes: top.saturating_sub(low),
        },
        Room {
            at: GRID_HIGH_AT + high,
            bytes: BEHIND_ROOM.saturating_sub(high),
        },
    ]
}

/// A map, for [`choose`]: its rooms, and the poses its table names, twelve
/// a character, by their index in the cartridge's.
pub struct Asks {
    pub rooms: [Room; 2],
    pub table: Vec<usize>,
}

impl Asks {
    /// Its poses, each once, the largest first.
    fn poses(&self, sizes: &[usize]) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .table
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        out.sort_by_key(|&p| (std::cmp::Reverse(sizes[p]), p));
        out
    }
}

/// Where a map's table and its poses go, or `None` if they do not fit: the
/// table first, then the poses in this order, each to the half with more
/// left, or to the other if it does not fit there. Which half each took.
fn place(
    rooms: &[Room; 2],
    table: usize,
    sizes: impl Iterator<Item = usize>,
) -> Option<Vec<usize>> {
    let mut left = rooms.map(|r| r.bytes);
    std::iter::once(table)
        .chain(sizes)
        .map(|n| {
            let wide = usize::from(left[1] > left[0]);
            let half = [wide, 1 - wide].into_iter().find(|&h| n <= left[h])?;
            left[half] -= n;
            Some(half)
        })
        .collect()
}

/// The poses that stay in the ROM, by index: the `leaders`', and the ones
/// that make every map fit. **A greedy choice**, not the smallest there
/// can be: while a map does not fit, the pose that solves the most of what
/// they are all over by, for each of its own bytes; and at the end the ones
/// that turned out not to be needed go back, the largest first.
///
/// A map whose table alone does not fit keeps it in the ROM, and with it
/// every pose it names: its place in the second answer is false.
pub fn choose(
    maps: &[Asks],
    sizes: &[usize],
    leaders: &BTreeSet<usize>,
) -> (BTreeSet<usize>, Vec<bool>) {
    let mut kept = leaders.clone();
    let mut reads = Vec::new();
    for m in maps {
        let fits = m.rooms.iter().any(|r| m.table.len() * 3 <= r.bytes);
        reads.push(fits && !m.table.is_empty());
        if !fits {
            kept.extend(&m.table);
        }
    }
    let own: Vec<Vec<usize>> = maps.iter().map(|m| m.poses(sizes)).collect();
    let mut used: Vec<Vec<usize>> = vec![Vec::new(); sizes.len()];
    for (m, poses) in own.iter().enumerate() {
        if reads[m] {
            for &p in poses {
                used[p].push(m);
            }
        }
    }
    let fits = |m: usize, kept: &BTreeSet<usize>| {
        let moved = own[m]
            .iter()
            .filter(|p| !kept.contains(p))
            .map(|&p| sizes[p]);
        place(&maps[m].rooms, 3 * maps[m].table.len(), moved).is_some()
    };
    let needed = kept.clone();
    let mut over: BTreeSet<usize> = (0..maps.len())
        .filter(|&m| reads[m] && !fits(m, &kept))
        .collect();
    while !over.is_empty() {
        // What each pose solves for each of its bytes, over 2^20: integers,
        // so that the choice is the same on any machine.
        let mut gains: BTreeMap<usize, u64> = BTreeMap::new();
        for &m in &over {
            let moved: Vec<usize> = own[m]
                .iter()
                .copied()
                .filter(|p| !kept.contains(p))
                .collect();
            let asked = 3 * maps[m].table.len() + moved.iter().map(|&p| sizes[p]).sum::<usize>();
            let free: usize = maps[m].rooms.iter().map(|r| r.bytes).sum();
            // At least one byte: a map can have the room and not where.
            let excess = asked.saturating_sub(free).max(1);
            for p in moved {
                *gains.entry(p).or_default() +=
                    ((excess.min(sizes[p]) as u64) << 20) / sizes[p] as u64;
            }
        }
        // A map with nothing left to keep fits, since its table does.
        let (&best, _) = gains
            .iter()
            .max_by_key(|&(&p, &gain)| (gain, sizes[p], p))
            .expect("a map that does not fit has a pose to keep");
        kept.insert(best);
        for &m in &used[best] {
            if over.contains(&m) && fits(m, &kept) {
                over.remove(&m);
            }
        }
    }
    let mut back: Vec<usize> = kept.difference(&needed).copied().collect();
    back.sort_by_key(|&p| (std::cmp::Reverse(sizes[p]), p));
    for p in back {
        kept.remove(&p);
        if !used[p].iter().all(|&m| fits(m, &kept)) {
            kept.insert(p);
        }
    }
    (kept, reads)
}

/// What a map reads from the `.msu`, and where its table lands.
pub struct Image {
    /// The table's address, for the record.
    pub table: usize,
    /// The piece, in the order the console reads it: for each half, the
    /// address inside its bank and how many bytes, two words, and the bytes;
    /// then what of the table points at the ROM, two words each —where the
    /// character's entry is in the table, and where its row's pointer is in
    /// `pose_rows`—, and `$FFFF`.
    pub bytes: Vec<u8>,
}

/// What the cartridge carries of its poses.
pub struct Plan {
    /// Which stay in the ROM.
    pub in_rom: BTreeSet<usize>,
    /// Per map, `None` for one that reads nothing.
    pub images: Vec<Option<Image>>,
    /// The entries that point at the ROM, each once: a character's twelve,
    /// `None` where the pose is in WRAM and the image's table has it.
    pub rows: Vec<Vec<Option<usize>>>,
}

impl Plan {
    /// What the build says of it.
    pub fn note(&self, records: &[Vec<u8>]) -> String {
        let kept: usize = self.in_rom.iter().map(|&p| records[p].len()).sum();
        let all: usize = records.iter().map(Vec::len).sum();
        let images = self.images.iter().flatten();
        let largest = images.clone().map(|i| i.bytes.len()).max().unwrap_or(0);
        format!(
            "  poses: {} of {} travel in the .msu, {} B of {all}, read as each of {} map(s) loads, \
             {largest} B at the most; {} stay in the ROM, {kept} B, and {} row(s) of the maps' \
             tables that point at them",
            records.len() - self.in_rom.len(),
            records.len(),
            all - kept,
            images.count(),
            self.in_rom.len(),
            self.rows.len()
        )
    }
}

/// The plan for these maps: `records` are the cartridge's poses, as
/// `objects::pose_record` writes them.
pub fn plan(maps: &[Asks], records: &[Vec<u8>], leaders: &BTreeSet<usize>) -> Plan {
    let sizes: Vec<usize> = records.iter().map(Vec::len).collect();
    let (in_rom, reads) = choose(maps, &sizes, leaders);
    let mut rows: Vec<Vec<Option<usize>>> = Vec::new();
    let mut row_of: BTreeMap<Vec<Option<usize>>, usize> = BTreeMap::new();
    let mut images = Vec::new();
    for (map, reads) in maps.iter().zip(reads) {
        if !reads {
            images.push(None);
            continue;
        }
        let moved: Vec<usize> = map
            .poses(&sizes)
            .into_iter()
            .filter(|p| !in_rom.contains(p))
            .collect();
        let bytes = 3 * map.table.len();
        let halves = place(&map.rooms, bytes, moved.iter().map(|&p| sizes[p]))
            .expect("`choose` left every map fitting");
        let mut data = [Vec::new(), Vec::new()];
        let table = map.rooms[halves[0]].at;
        data[halves[0]].resize(bytes, 0);
        let mut at: BTreeMap<usize, usize> = BTreeMap::new();
        for (&p, &half) in moved.iter().zip(&halves[1..]) {
            at.insert(p, map.rooms[half].at + data[half].len());
            data[half].extend(&records[p]);
        }
        let mut patches: Vec<u16> = Vec::new();
        for (k, entry) in map.table.chunks(SPRITE_POSES).enumerate() {
            for (pose, p) in entry.iter().enumerate() {
                if let Some(address) = at.get(p) {
                    let to = k * ENTRY + 3 * pose;
                    data[halves[0]][to..to + 3].copy_from_slice(&address.to_le_bytes()[..3]);
                }
            }
            let row: Vec<Option<usize>> = entry
                .iter()
                .map(|p| in_rom.contains(p).then_some(*p))
                .collect();
            if row.iter().any(Option::is_some) {
                let next = rows.len();
                let r = *row_of.entry(row.clone()).or_insert(next);
                if r == next {
                    rows.push(row);
                }
                patches.extend([(k * ENTRY) as u16, (3 * r) as u16]);
            }
        }
        patches.push(0xFFFF);
        let mut out = Vec::new();
        for (room, data) in map.rooms.iter().zip(&data) {
            out.extend((room.at as u16).to_le_bytes());
            out.extend((data.len() as u16).to_le_bytes());
            out.extend(data);
        }
        out.extend(patches.iter().flat_map(|w| w.to_le_bytes()));
        images.push(Some(Image { table, bytes: out }));
    }
    Plan {
        in_rom,
        images,
        rows,
    }
}

/// The tables the console reads them by: `pose_images`, a word per map, the
/// unit of its piece in the `.msu` or 0; and `pose_rows`, the pointers to
/// the entries that point at the ROM. Only in a cartridge that asks for
/// this: the runtime assembles nothing without `POSES_IN_MSU`.
pub fn tables(out: &mut Inc, plan: &Plan, labels: &[Option<String>]) {
    out.line(".segment \"RODATA\"");
    out.line("; The poses read from the `.msu` as each map loads: see `poses_in_msu.rs` in");
    out.line("; rm2k-snes-mapdata and `poses_from_msu.s`.");
    out.line("POSES_IN_MSU = 1");
    out.constant("POSES_A_CHARACTER", SPRITE_POSES);
    out.words(
        "pose_images",
        labels
            .iter()
            .map(|l| l.as_ref().map_or("0".into(), |l| format!(".loword({l})"))),
    );
    out.declare("pose_rows", 3 * plan.rows.len().max(1));
    for r in 0..plan.rows.len() {
        out.far(&format!("pose_row_{r}"));
    }
    if plan.rows.is_empty() {
        out.line("    .byte $00, $00, $00");
    }
    for (r, row) in plan.rows.iter().enumerate() {
        out.declare(format!("pose_row_{r}"), ENTRY);
        for pose in row {
            out.line(&match pose {
                Some(p) => format!("    .byte {}", pointer(&format!("pose_{p}"))),
                None => "    .byte $00, $00, $00".into(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(low: usize, high: usize, table: &[usize]) -> Asks {
        Asks {
            rooms: [
                Room {
                    at: 0x7E9000,
                    bytes: low,
                },
                Room {
                    at: 0x7FA000,
                    bytes: high,
                },
            ],
            table: table.to_vec(),
        }
    }

    /// Twelve poses, `first` and the ones after it.
    fn character(first: usize) -> Vec<usize> {
        (first..first + 12).collect()
    }

    #[test]
    fn what_fits_goes_and_a_leader_s_stays() {
        let maps = [asks(400, 400, &character(0))];
        let (kept, reads) = choose(&maps, &[50; 12], &BTreeSet::from([3]));
        assert_eq!(kept, BTreeSet::from([3]));
        assert_eq!(reads, [true]);
    }

    #[test]
    fn the_pose_two_maps_are_over_by_is_the_one_that_stays() {
        // Each map has room for its table and eleven poses of 50; what they
        // share is the last one.
        let one = character(0);
        let mut other = character(12);
        other[11] = 11;
        let maps = [asks(36 + 550, 0, &one), asks(0, 36 + 550, &other)];
        let (kept, _) = choose(&maps, &[50; 24], &BTreeSet::new());
        assert_eq!(kept, BTreeSet::from([11]));
    }

    #[test]
    fn one_that_turns_out_not_to_be_needed_goes_back() {
        // Over by 60: the small ones solve as much a byte, and the largest
        // wins the tie, alone enough.
        let mut sizes = [20; 12];
        sizes[5] = 60;
        let maps = [asks(36 + 11 * 20, 0, &character(0))];
        let (kept, _) = choose(&maps, &sizes, &BTreeSet::new());
        assert_eq!(kept, BTreeSet::from([5]));
    }

    #[test]
    fn a_map_without_room_for_its_table_keeps_everything_in_the_rom() {
        let maps = [asks(20, 35, &character(0)), asks(900, 0, &character(6))];
        let (kept, reads) = choose(&maps, &[50; 18], &BTreeSet::new());
        assert_eq!(kept, character(0).into_iter().collect());
        assert_eq!(reads, [false, true]);
        let nobody = [asks(900, 900, &[])];
        assert_eq!(choose(&nobody, &[], &BTreeSet::new()).1, [false]);
    }

    /// What the console does with an image, step by step: see
    /// `poses_from_msu` in the runtime.
    #[test]
    fn the_console_finds_every_pose_through_the_image_s_table() {
        let records: Vec<Vec<u8>> = (0..24u8).map(|p| vec![p; 40 + p as usize]).collect();
        let mut table = character(0);
        table.extend(character(12));
        table[7] = 2;
        let maps = [asks(420, 700, &table)];
        let plan = plan(&maps, &records, &BTreeSet::from([14]));
        assert!(plan.in_rom.len() > 1);
        let image = plan.images[0].as_ref().unwrap();
        let mut wram: BTreeMap<usize, u8> = BTreeMap::new();
        let mut at = 0;
        let word = |at: &mut usize| {
            *at += 2;
            u16::from_le_bytes(image.bytes[*at - 2..*at].try_into().unwrap()) as usize
        };
        for bank in [0x7E0000, 0x7F0000] {
            let (to, n) = (word(&mut at), word(&mut at));
            for k in 0..n {
                wram.insert(bank + to + k, image.bytes[at + k]);
            }
            at += n;
        }
        let long = |wram: &BTreeMap<usize, u8>, a: usize| {
            (0..3)
                .map(|k| (wram[&(a + k)] as usize) << (8 * k))
                .sum::<usize>()
        };
        let mut in_rom = BTreeMap::new();
        loop {
            let entry = word(&mut at);
            if entry == 0xFFFF {
                break;
            }
            for (pose, p) in plan.rows[word(&mut at) / 3].iter().enumerate() {
                if let Some(p) = p {
                    in_rom.insert(entry + 3 * pose, *p);
                }
            }
        }
        assert_eq!(at, image.bytes.len());
        for (k, &p) in table.iter().enumerate() {
            let address = long(&wram, image.table + 3 * k);
            if plan.in_rom.contains(&p) {
                assert_eq!((address, in_rom.get(&(3 * k))), (0, Some(&p)));
            } else {
                assert!(!in_rom.contains_key(&(3 * k)));
                let there: Vec<u8> = (0..records[p].len())
                    .map(|i| wram[&(address + i)])
                    .collect();
                assert_eq!(there, records[p]);
            }
        }
    }
}
