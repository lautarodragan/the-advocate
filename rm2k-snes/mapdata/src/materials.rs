//! The cartridge's data blocks: which of them go compressed with LZ2, in how
//! many streams, and the WRAM caps each stream has to fit in.

use crate::compress;
use crate::fail::{Bad, Result};
use std::collections::{BTreeMap, HashMap};

/// What the console decompresses when it loads a map, per block class: see
/// `lz2_decompress` in the runtime's `decompress.s`.
///
/// `map_ram`, `map_code` and `map_pages` are what of the map the CPU reads
/// while it is played, and live in WRAM right behind the grid: the block
/// table and its passability, one after the other —see [`map_ram`]—, then
/// the event bytecode, and then the event page table. The first travel as a
/// third stream after the grid's two; the bytecode and the pages, in a
/// block of their own, two streams —two maps with the same grid and
/// different events share the grid that way, and the console sometimes
/// decompresses the bytecode alone: see `code_carry_after` in the
/// runtime's `decompress.s`—. `lz2_grid` decompresses the five.
pub const COMPRESSED_KINDS: [&str; 8] = [
    "map_tiles",
    "above_tiles",
    "sprite_tiles",
    "anim_tiles",
    "map_cells",
    "map_ram",
    "map_code",
    "map_pages",
];

// The largest each decompressed stream can be, by where it lands in WRAM:
// see the LZ2 reservation in the runtime's `far_ram.s`, which is where they
// come from, and the `.assert` in `decompress.s`, which checks them against
// the ones the `.inc` carries. The background's tiles are decompressed
// before the animation drawings and can step on their place; the upper layer
// and the sprites go after and cannot.
//
// The background's is **per stream**, not per block: a background of more
// than 32 KB goes in two, and the console decompresses and uploads the first
// before decompressing the second on top of it: see `lz2_backdrop`.
pub const LZ2_CAP_BACKDROP: usize = 0x8000;
pub const LZ2_CAP_ABOVE_AND_SPRITES: usize = 0x6000;
/// A map over this one is not refused: [`crate::animation`] cuts its runs
/// first, so [`check_streams`] only sees it if that was skipped.
pub const LZ2_CAP_ANIM: usize = 0x2000;
/// Two halves of [`HALF_GRID`].
pub const LZ2_CAP_GRID: usize = 0x10000;
/// A map's bytecode: besides behind its grid, it has to fit where the
/// console carries it when a page goes on running on another map —see
/// `CODE_CARRY` in the runtime's `far_ram.s`—, which is what of
/// `LZ2_BUFFER` the battle animation's frames leave below the ChipSet
/// animation's drawings. A map over it is not refused: it keeps its
/// bytecode in the cartridge —see `code_in_rom` in record.rs—, so
/// [`check_streams`] only sees an empty stream.
pub const LZ2_CAP_CODE: usize = 0x4E00;

/// Where the grid lives in WRAM: the upper half of `$7E`, and past 32 KB
/// that of `$7F`, where what lives behind it follows. The converter writes
/// these as numbers into what it compresses —the drawn-in events' cells,
/// the page tables' code pointers—, before anything is linked, so the `.inc`
/// carries them and the runtime `.assert`s at link time that they are where
/// the linker put `GRID` and `GRID_HIGH`: the `GRIDLO` and `GRIDHI` areas of
/// the `.cfg`, `GRID_START` and `GRID_HIGH_START` in rm2k-snes-cartridge's
/// `banks.rs`.
pub const GRID_AT: usize = 0x7E8000;
pub const GRID_HIGH_AT: usize = 0x7F8000;
/// What of the grid's first half a painted map may take, its grid and what
/// lives behind it: the runtime keeps the queue of its DMAs right after,
/// and the columns it gathers from the cells for them —`PAINT_Q` and
/// `PAINT_COL` in `painted.s`, which the `.inc` places with this—.
pub const PAINT_ROOM: usize = 0x7700;

/// The grid goes to the upper half of the two WRAM banks —see `lz2_grid`—,
/// so it is compressed in two streams of up to 32 KB: each one lands whole
/// in one bank, and the decompressor does not have to know how to cross.
pub const HALF_GRID: usize = 0x8000;

/// The top of that half, which no map's grid and nothing behind it reach,
/// on any map: a region of the runtime with named tenants, `GRID_TOP` in its
/// `far_ram.s`, which `.assert`s each one's size against these. They live
/// less than a map —a battle composes its scene over them— and were in far
/// RAM until 2026-11-16, when A Blurred Line's ran out of it: see the task
/// `event-page-records-compressed-behind-the-grid`.
///
/// The inn's gold window's two middle rows of tiles, with the number:
/// `GOLD_BUF` in `gold_window.s`, eleven tiles of 32 bytes, twice.
pub const GRID_TOP_GOLD: usize = 11 * 32 * 2;
/// The runs of tilemap words of the events drawn into the background and
/// their scratch: `POSED_REG` and `POSED_T` in `posed.s`.
pub const GRID_TOP_POSED: usize = 732;
pub const GRID_TOP_BYTES: usize = GRID_TOP_GOLD + GRID_TOP_POSED;
/// What of $7F's upper half a map's grid and what lives behind it can take.
pub const BEHIND_ROOM: usize = HALF_GRID - GRID_TOP_BYTES;

/// How many streams of background tiles `lz2_backdrop` reads. A background
/// that fits in one buffer goes in one.
pub const BACKDROP_STREAMS_MAX: usize = 2;

// What decompressing costs on the console, in master cycles, **on the high
// side**: measured on 2026-09-26 over the forty maps of a 4 MB cartridge,
// against loading uncompressed; what was measured does not exceed this model
// by more than half a frame. The boot's budget uses it.
pub const LZ2_CYCLES_PER_COMMAND: usize = 700;
pub const LZ2_CYCLES_PER_BYTE: usize = 60;
/// An NTSC frame, in master cycles.
pub const CYCLES_PER_FRAME: usize = 357_954;

/// What of WRAM the grid has: the upper halves of the two banks.
pub const GRID_ROOM: usize = 2 * HALF_GRID;

/// A block's record in the block table: its four background cells, its
/// four upper-layer cells, two bytes each —see `build_column` in the
/// runtime's `map_window.s`—.
pub const BLOCK_BYTES: usize = 16;

/// The most blocks a narrow grid can name: a cell is one byte.
pub const NARROW_BLOCKS: usize = 0x100;

/// How many bytes each cell of a map's grid takes in WRAM, for a map of
/// `cells` cells, `blocks` blocks and `ram` bytes behind its grid —see
/// [`map_ram`]—, or `None` if it fits neither way.
///
/// **One whenever the map has at most 256 blocks**, which is most maps
/// —305 of A Blurred Line's 313 on 2026-10-17—, and two otherwise. Narrow
/// and not only when two do not fit, on purpose: that way every map whose
/// grid is narrow is played by the same tests as the wide ones, and the
/// narrow path is not one only a 200x200 map walks. The runtime learns it
/// from the record —`M_GRID_NARROW`— and reads each cell with `cell_bytes`
/// and `cell_mask`: see `GRID` in its `far_ram.s`.
///
/// The limits, then: a wide grid holds 32,768 cells less half of what lives
/// behind it and of `GRID_TOP`, and a narrow one 65,536 less all of it
/// —with the 34 bytes of Zounds' map 30, 32,033 cells (178x178) and 64,066
/// (253x253)—. The
/// bytecode does not count: one that does not fit stays in the cartridge
/// —see `code_in_rom` in record.rs—, and a grid that fits neither way
/// stays in the cartridge —see `Map::grid_in_rom` in request.rs—.
pub fn cell_bytes(cells: usize, blocks: usize, ram: usize) -> Option<usize> {
    if blocks <= NARROW_BLOCKS && grid_over(cells, ram) == 0 {
        Some(1)
    } else if grid_over(cells * 2, ram) == 0 {
        Some(2)
    } else {
        None
    }
}

/// By how many bytes a grid of `grid` with `ram` behind it passes the WRAM.
fn grid_over(grid: usize, ram: usize) -> usize {
    let behind = (grid_high_used(grid) + ram).saturating_sub(BEHIND_ROOM);
    behind.max(grid.saturating_sub(GRID_ROOM))
}

/// Whether what lives behind a map's grid, `ram` bytes, fits in WRAM with the
/// grid somewhere else: in the cartridge, see `Map::grid_in_rom`.
pub fn fits_without_its_grid(ram: usize) -> bool {
    ram <= BEHIND_ROOM
}

/// Where a map's grid could go, and why it was not enough: what the
/// converter's report says of a map left out for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridWay {
    pub name: &'static str,
    pub what: &'static str,
    /// Whether it was weighed, or is not for this map.
    pub tried: bool,
    pub why: String,
}

/// What each of the ways of [`cell_bytes`] and [`fits_without_its_grid`]
/// lacks for a map neither has room for.
pub fn grid_ways(cells: usize, blocks: usize, ram: usize) -> [GridWay; 3] {
    let lacks = |over: usize| {
        format!(
            "with its {blocks} blocks behind it, {ram} bytes, it passes the console's WRAM by {over} bytes"
        )
    };
    let narrow = blocks <= NARROW_BLOCKS;
    [
        GridWay {
            name: "grid-of-one-byte-a-cell",
            what: "the map's grid in WRAM, a byte for each cell",
            tried: narrow,
            why: if narrow {
                lacks(grid_over(cells, ram))
            } else {
                format!("a byte names {NARROW_BLOCKS} blocks, and the map has {blocks}")
            },
        },
        GridWay {
            name: "grid-of-two-bytes-a-cell",
            what: "the map's grid in WRAM, two bytes for each cell",
            tried: true,
            why: lacks(grid_over(cells * 2, ram)),
        },
        GridWay {
            name: "grid-in-the-cartridge",
            what: "the map's grid read from the cartridge, and only its blocks in WRAM",
            tried: true,
            why: format!(
                "its {blocks} blocks alone take {ram} bytes, and there are {BEHIND_ROOM}: {} too many",
                ram.saturating_sub(BEHIND_ROOM)
            ),
        },
    ]
}

/// A grid of two bytes a cell, little-endian, in one byte a cell: each
/// cell's low byte, which is the whole block when there are at most 256.
pub fn narrow(cells: &[u8]) -> Vec<u8> {
    cells.chunks_exact(2).map(|c| c[0]).collect()
}

/// Where the grid ends in WRAM, as an offset from `GRID_HIGH`: the second
/// half starts there, so a grid of up to 32 KB leaves the upper half of
/// bank $7F whole. It is where [`map_ram`] lands.
pub fn grid_high_used(cells: usize) -> usize {
    cells.saturating_sub(HALF_GRID)
}

/// Whether a map's bytecode of `code` bytes goes to WRAM behind its grid
/// —`cells` is its grid's cells, two bytes each as the converter cuts them,
/// `ram` what [`map_ram`] puts behind it—, and not into the cartridge raw:
/// see `code_in_rom` in record.rs, which asks it of the map as the emission
/// has it. The converter asks it before it keeps a copy of a common event
/// in a map —`common_pages.rs` there—, which can be all of a map's
/// bytecode.
pub fn code_behind_grid(cells: usize, blocks: usize, ram: usize, code: usize) -> bool {
    // A grid that fits neither way stays in the cartridge, and takes
    // nothing of WRAM: see `Map::grid_in_rom` in request.rs.
    let grid = cell_bytes(cells, blocks, ram).map_or(0, |bytes| cells * bytes);
    code <= LZ2_CAP_CODE && grid_high_used(grid) + ram + code <= BEHIND_ROOM
}

/// What of a map lives in WRAM behind its grid, in this order: the block
/// table, the passability of each block, and on a map with shades each
/// block's BG3 cells —empty on any other—. The record points into it —see
/// `map_ram_pointers` in record.rs— and the console decompresses it with
/// the grid, so it is there whenever the grid is. The shades go last so
/// that a map without them is what it was, and the runtime reaches them
/// from the block table's pointer: see `shade_table` in panorama.rs.
pub fn map_ram(blocks: &[u8], pass: &[u8], shade: &[u8]) -> Vec<u8> {
    let mut out = blocks.to_vec();
    out.extend_from_slice(pass);
    out.extend_from_slice(shade);
    out
}

/// The pieces of a block that are each compressed in their own stream.
pub fn compressed_parts<'a>(kind: &str, data: &'a [u8]) -> Vec<&'a [u8]> {
    if kind == "map_cells" {
        let half = data.len().min(HALF_GRID);
        return vec![&data[..half], &data[half..]];
    }
    if kind == "map_tiles" && data.len() > LZ2_CAP_BACKDROP {
        return data.chunks(LZ2_CAP_BACKDROP).collect();
    }
    vec![data]
}

/// How much of each stream fits in WRAM, and how many streams the console
/// reads per block. The grid always goes in two, one per half; the rest in
/// one, except the background.
pub fn caps_per_stream(kind: &str) -> (usize, usize) {
    match kind {
        "map_tiles" => (LZ2_CAP_BACKDROP, BACKDROP_STREAMS_MAX),
        "above_tiles" | "sprite_tiles" => (LZ2_CAP_ABOVE_AND_SPRITES, 1),
        "anim_tiles" => (LZ2_CAP_ANIM, 1),
        "map_cells" => (HALF_GRID, 2),
        // Their real cap is what the grid leaves of the upper half of bank
        // $7F: see [`check_map`].
        "map_ram" | "map_pages" => (HALF_GRID, 1),
        "map_code" => (LZ2_CAP_CODE, 1),
        _ => panic!("{kind} is not compressed"),
    }
}

/// [`check_streams`] for each of a map's classes, and that what lives
/// behind the grid fits in what the grid leaves of bank $7F: the
/// decompressor's output cannot cross a bank.
pub fn check_map(map_id: i64, blocks: &RawBlocks) -> Result<()> {
    let of = |kind: &str| blocks.get(kind).map(Vec::as_slice).unwrap_or(&[]);
    for kind in COMPRESSED_KINDS {
        check_streams(map_id, kind, of(kind))?;
    }
    let used = grid_high_used(of("map_cells").len());
    let ram = of("map_ram").len() + of("map_code").len() + of("map_pages").len();
    if used + ram > BEHIND_ROOM {
        return Err(Bad::new(format!(
            "map {map_id}: what lives behind its grid is {ram} bytes and the grid leaves {} of \
             the upper half of bank $7F, whose top {GRID_TOP_BYTES} are `GRID_TOP`'s: see \
             `lz2_grid` in runtime/decompress.s and `GRID_TOP` in runtime/far_ram.s",
            BEHIND_ROOM.saturating_sub(used)
        )));
    }
    Ok(())
}

/// That each stream of the block fits in its WRAM place, and that there
/// are not more streams than the console reads. A stream that goes over
/// breaks nothing when building: the console decompresses it anyway and
/// steps on whatever is behind, and it shows or not depending on the map.
pub fn check_streams(map_id: i64, kind: &str, data: &[u8]) -> Result<()> {
    let (cap, count) = caps_per_stream(kind);
    let parts = compressed_parts(kind, data);
    for part in &parts {
        if part.len() > cap {
            return Err(Bad::new(format!(
                "map {map_id}: a stream of {kind} is {} bytes and {cap} fit in WRAM: see the LZ2 \
                 reservation in runtime/far_ram.s",
                part.len()
            )));
        }
    }
    if parts.len() > count {
        return Err(Bad::new(format!(
            "map {map_id}: {kind} is {} bytes, which is {} streams, and the ROM reads {count}",
            data.len(),
            parts.len()
        )));
    }
    Ok(())
}

/// A map's blocks that go compressed: `{class: the uncompressed bytes}`,
/// for [`COMPRESSED_KINDS`].
pub type RawBlocks = BTreeMap<String, Vec<u8>>;

/// Everything the cartridge carries compressed, each distinct part once:
/// `{raw part: its stream}`. Along the way it enforces the WRAM caps.
pub fn compress_blocks(maps: &[(i64, &RawBlocks)]) -> Result<HashMap<Vec<u8>, Vec<u8>>> {
    let mut parts: Vec<&[u8]> = Vec::new();
    let mut seen: HashMap<&[u8], ()> = HashMap::new();
    for (map_id, blocks) in maps {
        check_map(*map_id, blocks)?;
        for kind in COMPRESSED_KINDS {
            let data = blocks.get(kind).map(Vec::as_slice).unwrap_or(&[]);
            for part in compressed_parts(kind, data) {
                if seen.insert(part, ()).is_none() {
                    parts.push(part);
                }
            }
        }
    }
    let streams = compress::compress_many(&parts)?;
    Ok(parts.into_iter().map(<[u8]>::to_vec).zip(streams).collect())
}

/// What goes to the cartridge for a block: its LZ2 stream, or its
/// streams stuck together if it goes in pieces.
pub fn stream_of(kind: &str, data: &[u8], compressed: &HashMap<Vec<u8>, Vec<u8>>) -> Vec<u8> {
    compressed_parts(kind, data)
        .into_iter()
        .flat_map(|part| compressed[part].iter().copied())
        .collect()
}

/// How many frames decompressing a map's blocks takes.
pub fn decompress_frames(blocks: &RawBlocks, compressed: &HashMap<Vec<u8>, Vec<u8>>) -> f64 {
    let mut cycles = 0usize;
    for kind in COMPRESSED_KINDS {
        let data = blocks.get(kind).map(Vec::as_slice).unwrap_or(&[]);
        for part in compressed_parts(kind, data) {
            cycles += compress::commands(&compressed[part]) * LZ2_CYCLES_PER_COMMAND
                + part.len() * LZ2_CYCLES_PER_BYTE;
        }
    }
    cycles as f64 / CYCLES_PER_FRAME as f64
}

/// What the console has to have in VRAM and WRAM after loading each map,
/// uncompressed, as files by name: `<index>.<class>.bin`, with the map's
/// index in the cartridge. It is the other end of the compression's tests,
/// which compare what the console decompressed against this: it comes from
/// the converter and not from the console precisely so that the console is
/// not answering itself.
pub fn raw_files(raw: &[RawBlocks]) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    for (number, blocks) in raw.iter().enumerate() {
        for kind in COMPRESSED_KINDS {
            let data = blocks.get(kind).cloned().unwrap_or_default();
            files.insert(format!("{number}.{kind}.bin"), data);
        }
    }
    files
}

/// Leaves the [`raw_files`] in `directory`.
///
/// The directory is emptied first: a map that left the cartridge would
/// leave its files, and a test that walks it would look at them.
pub fn write_raw(directory: &std::path::Path, files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let bad = |e: std::io::Error| Bad::new(format!("{}: {e}", directory.display()));
    if directory.is_dir() {
        std::fs::remove_dir_all(directory).map_err(bad)?;
    }
    std::fs::create_dir_all(directory).map_err(bad)?;
    for (name, data) in files {
        let path = directory.join(name);
        std::fs::write(&path, data).map_err(|e| Bad::new(format!("{}: {e}", path.display())))?;
    }
    Ok(())
}

/// The cartridge's data blocks, with an identity of their own and not the
/// map's: a block has a name, `<class>_<n>`, numbered per class in the
/// order they are stored, and the map stores which one it points to. Two
/// maps with the same bytes in a class share the block.
///
/// The key is the class and the bytes: two blocks with the same bytes but
/// a different class are not the same block for whoever reads them.
pub struct Materials {
    dedupe: bool,
    compressed: HashMap<Vec<u8>, Vec<u8>>,
    labels: HashMap<(String, Vec<u8>), String>,
    /// The blocks shared by their text: see [`Materials::store_text`].
    texts: HashMap<(String, String), String>,
    counts: HashMap<String, usize>,
    /// What was shared, and how much each compressed class weighed raw and
    /// weighs in LZ2, of the blocks that were emitted: in the order each
    /// class was first counted, which is the order the report lists them.
    saved: Vec<(String, usize, usize)>,
    raw: Vec<(String, usize)>,
    lz2: Vec<(String, usize)>,
    /// Whether the LZ2 streams go marked as pieces that may travel in the
    /// `.msu`: in a cartridge that needs the MSU-1, the packing sends
    /// there what does not fit in the ROM. They may because the ROM reads
    /// them only through `lz2_decompress`, which knows how to read the
    /// `.msu`: see `lz2_msu` in the runtime's `decompress.s`.
    pub msu: bool,
}

fn add(counter: &mut Vec<(String, usize)>, kind: &str, n: usize) {
    match counter.iter_mut().find(|(k, _)| k == kind) {
        Some((_, total)) => *total += n,
        None => counter.push((kind.to_string(), n)),
    }
}

fn count(counter: &[(String, usize)], kind: &str) -> usize {
    counter
        .iter()
        .find(|(k, _)| k == kind)
        .map_or(0, |(_, n)| *n)
}

impl Materials {
    /// `compressed` is `{raw part: its stream}`, already compressed in one
    /// go: see [`compress_blocks`].
    pub fn new(dedupe: bool, compressed: HashMap<Vec<u8>, Vec<u8>>) -> Self {
        Materials {
            dedupe,
            compressed,
            labels: HashMap::new(),
            texts: HashMap::new(),
            counts: HashMap::new(),
            saved: Vec::new(),
            raw: Vec::new(),
            lz2: Vec::new(),
            msu: false,
        }
    }

    /// `(label, the asm to emit)`. The asm is empty if the block was
    /// already there.
    pub fn store(&mut self, kind: &str, data: &[u8]) -> (String, String) {
        let key = (kind.to_string(), data.to_vec());
        if self.dedupe {
            if let Some(label) = self.labels.get(&key).cloned() {
                self.count_shared(kind, data.len());
                return (label, String::new());
            }
        }
        let n = self.counts.entry(kind.to_string()).or_insert(0);
        let label = format!("{kind}_{n}");
        *n += 1;
        self.labels.entry(key).or_insert_with(|| label.clone());
        let text = crate::asm::block(&label, data);
        (label, text)
    }

    /// Like [`Materials::store`], for a block that carries symbolic
    /// pointers, whose bytes the linker sets: there are no bytes to compare
    /// it by, so it is shared by its `body` —its lines, without the label—,
    /// which names the same blocks when it is the same text. It keeps the
    /// `label` it is asked for the first time, and `size` is its bytes, for
    /// the `.block` and the report.
    pub fn store_text(
        &mut self,
        kind: &str,
        label: &str,
        size: usize,
        body: &str,
    ) -> (String, String) {
        let key = (kind.to_string(), body.to_string());
        if self.dedupe {
            if let Some(label) = self.texts.get(&key).cloned() {
                self.count_shared(kind, size);
                return (label, String::new());
            }
        }
        self.texts.entry(key).or_insert_with(|| label.to_string());
        (
            label.to_string(),
            format!(".block {size}\n{label}:\n{body}"),
        )
    }

    fn count_shared(&mut self, kind: &str, bytes: usize) {
        match self.saved.iter_mut().find(|(k, ..)| k == kind) {
            Some((_, total, times)) => {
                *total += bytes;
                *times += 1;
            }
            None => self.saved.push((kind.to_string(), bytes, 1)),
        }
    }

    /// A table whose bytes carry symbolic pointers —the linker sets them,
    /// so there are no bytes to compare it by—, stored once by its text:
    /// its `.byte` lines, which name the same labels when they point to the
    /// same thing. It goes under the label of the first map that brings it,
    /// `{kind}_{number}`, so a cartridge where no two maps share one comes
    /// out as it did before tables were shared. `size` is its `.block`.
    /// `(label, the asm to emit)`, the asm empty if it was already there.
    pub fn store_symbolic(
        &mut self,
        kind: &str,
        number: usize,
        size: usize,
        lines: &[String],
    ) -> (String, String) {
        let text = lines.join("\n");
        // The kind with a `:`, which no block kind has: these keys are text
        // and the others bytes, and they must not meet.
        let key = (format!("{kind}:"), text.clone().into_bytes());
        if self.dedupe {
            if let Some(label) = self.labels.get(&key) {
                return (label.clone(), String::new());
            }
        }
        let label = format!("{kind}_{number}");
        self.labels.insert(key, label.clone());
        (label.clone(), format!(".block {size}\n{label}:\n{text}"))
    }

    /// Like [`Materials::store`], but what goes to the cartridge is the
    /// block's LZ2 stream, or its streams stuck together if it goes in
    /// pieces. It is shared by the stream, which is the same as by the raw
    /// bytes.
    pub fn store_compressed(&mut self, kind: &str, data: &[u8]) -> (String, String) {
        let stream = stream_of(kind, data, &self.compressed);
        let (label, text) = self.store(kind, &stream);
        if !text.is_empty() {
            add(&mut self.raw, kind, data.len());
            add(&mut self.lz2, kind, stream.len());
        }
        (label, self.mark(text))
    }

    /// Like [`Materials::store_compressed`], with the streams of several
    /// classes one after the other under the first one's label: the console
    /// reads them in a row, each from where the one before ended. Each
    /// class counts its own bytes in the report.
    pub fn store_compressed_joined(&mut self, parts: &[(&str, &[u8])]) -> (String, String) {
        let streams: Vec<Vec<u8>> = parts
            .iter()
            .map(|(kind, data)| stream_of(kind, data, &self.compressed))
            .collect();
        let (label, text) = self.store(parts[0].0, &streams.concat());
        if !text.is_empty() {
            for ((kind, data), stream) in parts.iter().zip(&streams) {
                add(&mut self.raw, kind, data.len());
                add(&mut self.lz2, kind, stream.len());
            }
        }
        (label, self.mark(text))
    }

    /// A stream's asm, with the `.msu` mark if [`Materials::msu`].
    fn mark(&self, text: String) -> String {
        if self.msu && !text.is_empty() {
            format!(".msu\n{text}")
        } else {
            text
        }
    }

    /// What was shared and how much was compressed, so that the saving is
    /// a number and not an idea.
    pub fn report(&self) -> Vec<String> {
        let kb = |n: usize| n as f64 / 1024.0;
        let mut lines: Vec<String> = COMPRESSED_KINDS
            .iter()
            .filter(|kind| count(&self.raw, kind) != 0)
            .map(|kind| {
                format!(
                    "  {kind:<14} {:6.1} KB in LZ2, was {:6.1}",
                    kb(count(&self.lz2, kind)),
                    kb(count(&self.raw, kind))
                )
            })
            .collect();
        let raw: usize = self.raw.iter().map(|(_, n)| n).sum();
        let lz2: usize = self.lz2.iter().map(|(_, n)| n).sum();
        if !self.raw.is_empty() {
            lines.push(format!(
                "  {:<14} {:6.1} KB in LZ2, was {:6.1}: {:.1} KB less",
                "",
                kb(lz2),
                kb(raw),
                (raw as f64 - lz2 as f64) / 1024.0
            ));
        }
        if !self.dedupe || self.saved.is_empty() {
            return lines;
        }
        // Most shared first; a tie keeps the order they were first counted
        // in, as the converter's `Counter.most_common` did.
        let mut saved = self.saved.clone();
        saved.sort_by_key(|s| std::cmp::Reverse(s.1));
        for (kind, bytes, times) in &saved {
            lines.push(format!(
                "  {kind:<14} {times:2} shared block(s), {:6.1} KB",
                kb(*bytes)
            ));
        }
        let times: usize = self.saved.iter().map(|s| s.2).sum();
        let bytes: usize = self.saved.iter().map(|s| s.1).sum();
        lines.push(format!(
            "  {:<14} {times:2}              {:6.1} KB in total",
            "",
            kb(bytes)
        ));
        lines
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_table_of_pointers_is_stored_once_by_its_text_under_the_first_map() {
        let mut m = super::Materials::new(true, Default::default());
        let lines = |l: &str| vec![format!("    .byte <({l}), >({l}), ^({l})")];
        let (first, text) = m.store_symbolic("npc_poses", 3, 36, &lines("pose_1"));
        assert_eq!(first, "npc_poses_3");
        assert_eq!(
            text,
            ".block 36\nnpc_poses_3:\n    .byte <(pose_1), >(pose_1), ^(pose_1)"
        );
        assert_eq!(
            m.store_symbolic("npc_poses", 7, 36, &lines("pose_1")),
            ("npc_poses_3".to_string(), String::new())
        );
        assert_eq!(
            m.store_symbolic("npc_poses", 8, 36, &lines("pose_2")).0,
            "npc_poses_8"
        );
        // A kind's text never answers for another's.
        assert_eq!(
            m.store_symbolic("actor_table", 9, 36, &lines("pose_1")).0,
            "actor_table_9"
        );
    }

    use super::*;

    #[test]
    fn a_block_with_the_same_text_is_shared_under_its_first_label() {
        let body = "    .byte <pose_3, >pose_3, ^pose_3";
        let mut m = Materials::new(true, HashMap::new());
        assert_eq!(
            m.store_text("actor_table", "actor_table_4", 3, body),
            (
                "actor_table_4".to_string(),
                format!(".block 3\nactor_table_4:\n{body}")
            )
        );
        assert_eq!(
            m.store_text("actor_table", "actor_table_9", 3, body),
            ("actor_table_4".to_string(), String::new())
        );
        assert_eq!(
            m.store_text("actor_table", "actor_table_10", 1, "    .byte $00")
                .0,
            "actor_table_10"
        );
        assert_eq!(
            m.report()[0],
            "  actor_table     1 shared block(s),    0.0 KB"
        );
        // Without sharing, each keeps its own.
        let mut m = Materials::new(false, HashMap::new());
        m.store_text("actor_table", "actor_table_4", 3, body);
        assert_eq!(
            m.store_text("actor_table", "actor_table_9", 3, body).0,
            "actor_table_9"
        );
    }

    #[test]
    fn a_block_with_the_same_bytes_is_shared_and_counted() {
        let mut m = Materials::new(true, HashMap::new());
        let (a, text) = m.store("evcode", &[1, 2]);
        assert_eq!(
            (a.as_str(), text.as_str()),
            ("evcode_0", ".block 2\nevcode_0:\n    .byte $01,$02")
        );
        assert_eq!(
            m.store("evcode", &[1, 2]),
            ("evcode_0".to_string(), String::new())
        );
        assert_eq!(
            m.store("ev_pos", &[1, 2]).0,
            "ev_pos_0",
            "another class is another block"
        );
        assert_eq!(m.store("evcode", &[3]).0, "evcode_1");
        assert_eq!(
            m.report(),
            vec![
                "  evcode          1 shared block(s),    0.0 KB",
                "                  1                 0.0 KB in total"
            ]
        );
    }

    #[test]
    fn a_background_of_more_than_one_buffer_goes_in_two_streams_and_of_three_is_refused() {
        let cap = LZ2_CAP_BACKDROP;
        assert_eq!(compressed_parts("map_tiles", &vec![0; cap]).len(), 1);
        let two: Vec<u8> = (0..cap + 1152).map(|i| i as u8).collect();
        let parts = compressed_parts("map_tiles", &two);
        assert_eq!(
            parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
            vec![cap, 1152]
        );
        check_streams(66, "map_tiles", &two).unwrap();
        let three = vec![0; 2 * cap + 64];
        assert_eq!(
            check_streams(66, "map_tiles", &three)
                .unwrap_err()
                .message(),
            "map 66: map_tiles is 65600 bytes, which is 3 streams, and the ROM reads 2"
        );
    }

    #[test]
    fn the_grid_always_goes_in_two_halves() {
        assert_eq!(
            compressed_parts("map_cells", &[1, 2, 3]),
            vec![&[1u8, 2, 3][..], &[][..]]
        );
        let big = vec![7u8; HALF_GRID + 2];
        assert_eq!(compressed_parts("map_cells", &big)[1], &[7, 7]);
    }

    /// Bytes that give the compressor each of its commands: runs of one
    /// byte, of a word, increasing, repeats of what came before, and noise
    /// for the literals.
    fn block(len: usize, seed: u32) -> Vec<u8> {
        let mut state = seed.wrapping_mul(2_654_435_761) | 1;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        let mut out: Vec<u8> = Vec::with_capacity(len);
        while out.len() < len {
            let run = 1 + (next() % 70) as usize;
            let b = next() as u8;
            match next() % 5 {
                0 => out.extend(std::iter::repeat_n(b, run)),
                1 => out.extend((0..run).map(|i| if i % 2 == 0 { b } else { !b })),
                2 => out.extend((0..run).map(|i| b.wrapping_add(i as u8))),
                3 if out.len() > run => {
                    let from = next() as usize % (out.len() - run);
                    out.extend_from_within(from..from + run);
                }
                _ => out.extend((0..run).map(|_| next() as u8)),
            }
        }
        out.truncate(len);
        out
    }

    /// Each block of a map comes back equal going through the streams the
    /// cartridge carries for it —the grid in two, a background of more
    /// than one buffer in two, each distinct part once across maps— read
    /// one after the other by LZ2's decoder, as the console reads them.
    ///
    /// Until 2026-11-25 this was ABL's `tests/tooling/test_lz2.py`, over
    /// the blocks every cartridge left in `raw/`, through `rm2k-snes-mapdata
    /// compress` and a decoder of the harness's own. What it stops
    /// catching: a block shape only those maps have, and a fault the two
    /// sides of `lz2` share —the ROM's decompressor, against the same
    /// streams, is ABL's `test_decompressed_load.py`—.
    #[test]
    fn each_block_comes_back_equal_through_its_streams() {
        let sizes = [
            ("map_tiles", LZ2_CAP_BACKDROP + 1152),
            ("above_tiles", 3000),
            ("sprite_tiles", 5000),
            ("anim_tiles", 2048),
            ("map_cells", HALF_GRID + 2000),
            ("map_ram", 700),
            ("map_code", 900),
            ("map_pages", 300),
        ];
        assert_eq!(sizes.map(|(k, _)| k), COMPRESSED_KINDS);
        let map = |seed: u32| -> RawBlocks {
            sizes
                .iter()
                .enumerate()
                .map(|(i, &(kind, len))| (kind.to_string(), block(len, seed * 16 + i as u32)))
                .collect()
        };
        let first = map(1);
        let mut second = map(2);
        // Shared with the first: one stream for both, which each map's
        // block has to find.
        second.insert("above_tiles".into(), first["above_tiles"].clone());
        // And a small grid, whose second half is empty.
        second.insert("map_cells".into(), block(500, 99));
        let maps = [(1, &first), (2, &second)];
        let compressed = compress_blocks(&maps).unwrap();
        for (id, blocks) in maps {
            for kind in COMPRESSED_KINDS {
                let joined = stream_of(kind, &blocks[kind], &compressed);
                let (mut back, mut end) = (Vec::new(), 0);
                while end < joined.len() {
                    let (one, used) = lz2::decompress_prefix(&joined[end..]).unwrap();
                    back.extend(one);
                    end += used;
                }
                assert!(back == blocks[kind], "map {id}'s {kind} does not come back");
            }
        }
    }

    #[test]
    fn a_map_with_at_most_256_blocks_goes_one_byte_a_cell() {
        // Zounds' map 30: 200x200, 2 blocks, 34 bytes behind its grid.
        assert_eq!(cell_bytes(40_000, 2, 34), Some(1));
        // The same with one block too many goes wide, and does not fit.
        assert_eq!(cell_bytes(40_000, 257, 257 * 17), None);
        // A small map with many blocks goes wide.
        assert_eq!(cell_bytes(20 * 15, 300, 300 * 17), Some(2));
        // The edges, with 34 bytes behind and `GRID_TOP` kept: 64,066 cells
        // narrow, and wide half of what is left once those 34 are out.
        assert_eq!(cell_bytes(65_536 - GRID_TOP_BYTES - 34, 2, 34), Some(1));
        assert_eq!(cell_bytes(64_066, 2, 34), Some(1));
        assert_eq!(cell_bytes(64_067, 2, 34), None);
        assert_eq!(cell_bytes(32_033, 300, 34), Some(2));
        assert_eq!(cell_bytes(32_034, 300, 34), None);
        assert_eq!(narrow(&[5, 0, 7, 0, 255, 0]), [5, 7, 255]);
    }

    #[test]
    fn what_lives_behind_the_grid_has_to_fit_in_what_it_leaves_of_bank_7f() {
        let blocks = |cells: usize, ram: usize, code: usize| -> RawBlocks {
            [("map_cells", cells), ("map_ram", ram), ("map_code", code)]
                .into_iter()
                .map(|(k, n)| (k.to_string(), vec![0; n]))
                .collect()
        };
        // A grid of 40,000 bytes takes 7,232 of $7F's half, and its top is
        // `GRID_TOP`'s.
        let room = 0x8000 - 7_232 - GRID_TOP_BYTES;
        check_map(52, &blocks(40_000, room - 100, 100)).unwrap();
        assert_eq!(
            check_map(52, &blocks(40_000, room - 100, 101))
                .unwrap_err()
                .message(),
            "map 52: what lives behind its grid is 24101 bytes and the grid leaves 24100 of \
             the upper half of bank $7F, whose top 1436 are `GRID_TOP`'s: see `lz2_grid` in \
             runtime/decompress.s and `GRID_TOP` in runtime/far_ram.s"
        );
    }

    #[test]
    fn a_stream_that_does_not_fit_in_its_wram_place_is_refused() {
        assert_eq!(
            check_streams(1, "sprite_tiles", &vec![0; 0x6000 + 32])
                .unwrap_err()
                .message(),
            "map 1: a stream of sprite_tiles is 24608 bytes and 24576 fit in WRAM: see the LZ2 \
             reservation in runtime/far_ram.s"
        );
    }
}
