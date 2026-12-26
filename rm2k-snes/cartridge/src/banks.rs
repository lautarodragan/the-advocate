//! The bank packing, and the memory map `ld65` links against.
//!
//! A DMA that crosses a bank does not read the next bank's ROM: the address
//! wraps inside the same bank. So everything the ROM uploads by DMA —a pose,
//! a tilemap, a block of samples— has to fit **whole** in a bank, and when it
//! does not fit in what is left of the current one, it has to go to another.
//!
//! `ld65` cannot pack variable-size blocks, so it is done here, before the
//! assembler runs: the generated data sends everything to one segment,
//! `RODATA`, with a directive in front of each piece that says what kind it
//! is, and this rewrites the files so that what reaches the assembler is one
//! segment per bank, `BANKnn`, which is what [`cfg`] declares.
//!
//! # The map: 8 MB, ExHiROM
//!
//! The cartridge inverts the address's top bit before it reaches the ROM.
//! The file's first 4 MB are banks `$C0-$FF`, whole, and their upper halves
//! show again at `$80-$BF:8000`; the second 4 MB are banks `$40-$7D`, and
//! their upper halves show again at `$00-$3F:8000`. [`file_offset`] is that,
//! and nothing else here computes it. What it means for the data:
//!
//! * **A bank starts at `$0000` and the next one follows it**: inside a run
//!   of whole banks, the byte after `$C2:FFFF` is `$C3:0000`. What jumps
//!   banks by hand only has to carry into the bank byte.
//! * **Only `$80-$FF` is fast.** `MEMSEL` speeds up the first 4 MB and
//!   nothing else: the second are read at 2.68 MHz always. That is why the
//!   packing fills the first 4 MB before touching the second.
//! * **Banks 0 and 1, the code, go twice**: at `$008000` and `$018000` of
//!   the file —what the console sees at `$80:8000` and `$81:8000`, the fast
//!   mirror the code runs from— and at `$408000` and `$418000` —what it sees
//!   at `$00` and `$01`, where the vectors land—. In LoROM those were one and
//!   the same ROM, and the runtime still assumes so: it is linked at
//!   `$00:8000` and jumps to `+ FAST`. The second copy is also what Mednafen's
//!   `snes_faust` reads at `$80-$BF`, where it does not invert the top bit:
//!   measured with a test ROM, and it is what its `cart.cpp` does.
//!   [`MIRRORS`] says which; the
//!   assembler writes the copy after linking.
//! * **The low halves of `$70-$7D` are not used.** On the cartridge they are
//!   ROM, but mesen-s, Mesen2 —unless its strict board mappings are on— and
//!   Mednafen's `snes` module put LoROM's SRAM there in ExHiROM too, and
//!   Mesen2 is the debugger. Nor are those of `$7E` and `$7F`, which are the
//!   WRAM on every console: what is left of those sixteen banks is their
//!   upper halves, through `$70-$7D:8000` and `$3E-$3F:8000`.
//!
//! **What this module assumes about the runtime** is that banks 0 and 1 are
//! its first two code banks, that the low halves of `$C0` and `$C1` are the
//! third and the fourth —[`FAR2`], [`FAR3`]—, that of `$FF` the fifth
//! —[`FAR4`]—, and that the generated data goes in the rest: [`slots`]. A
//! segment of the runtime that does not say which of the last three it goes
//! in gets it here, once its size is known, and a cartridge whose code does
//! not fit in them has the whole of `$FF` for code: [`crate::loose`].

use std::path::Path;

use crate::incbin::{self, Incbin};
use crate::loose::Placement;
use crate::text::{code, first_word, is_constant, is_label};

/// A whole ExHiROM bank: 64 KB, from `$0000`.
pub const BANK_SIZE: usize = 0x10000;

/// Half a bank: the data that shares a bank with something else gets this.
pub const HALF: usize = 0x8000;

/// The bytes at the end of `$FF`, the last bank of the 24-bit address
/// space, the packing leaves empty. The runtime reads tables at a constant
/// offset past their label —`lda f:share_data + 4, x`— and some are one
/// byte long when the game has nothing for them: on `$FF:FFFF` that operand
/// is past 24 bits, and ld65 refuses to link with a range error. It
/// happened to A Blurred Line's release twice on 2026-11-28, with
/// `message_face_ptr` and `share_data`, when a change to its maps left the
/// packing ending on that byte. 256 covers any offset of a byte.
pub const TOP_GUARD: usize = 0x100;

/// The cartridge: 8 MB.
pub const ROM_SIZE: usize = 0x800000;

/// The two LoROM code banks, by file offset: where `ld65` puts them, where the
/// assembler copies them, and how long they are. See the module's docs.
pub const MIRRORS: [(usize, usize, usize); 2] =
    [(0x008000, 0x408000, HALF), (0x018000, 0x418000, HALF)];

/// The third code bank: `FAR2`, linked at `$C0:0000` and 32 KB long.
///
/// Banks 0 and 1 are full, and they cannot grow: each is the upper half of a
/// LoROM-like bank, and they go twice in the file. This one is a plain
/// ExHiROM half, in the fast 4 MB and with no copy: the code in it is only
/// ever entered with `jsl`, at this address, so it needs no mirror. It was the
/// low half of `$C0`, the last data slot of the fast 4 MB, which no
/// cartridge was using when it became code (2026-10-02).
pub const FAR2: Slot = Slot {
    bank: 0xC0,
    start: 0,
    size: HALF,
};

/// The fourth code bank: `FAR3`, linked at `$C1:0000` and 32 KB long, like
/// [`FAR2`] and for the same reasons —a plain fast ExHiROM half, entered
/// only with `jsl` or `jml`, with no copy—. It was the low half of `$C1`,
/// whose upper half is bank 1's fast mirror, and the last data slot of the
/// fast 4 MB. It came on 2026-10-15, when the shop's party and the actors'
/// renames together overflowed bank 1 in A Blurred Line's MSU test
/// cartridge, and `FAR2` had 133 bytes left in Sunset over Imdahl: the
/// code that is entered from far and calls nothing near goes here.
pub const FAR3: Slot = Slot {
    bank: 0xC1,
    start: 0,
    size: HALF,
};

/// The fifth code bank: `FAR4`, linked at `$FF:0000` and 32 KB long, like
/// [`FAR3`] —a plain fast ExHiROM half, entered only with `jsl` or `jml`—.
/// It came on 2026-11-20 with the font's colour: the font went from three
/// coloured copies to one, 280 KB less in A Blurred Line, and the writers
/// that put the colour in as they compose went unrolled, a routine per
/// writer, for speed; no code bank had room for them in every game —bank 1
/// had 117 bytes left in Vampires Dawn, `FAR2` 70 in Desert Nightmare,
/// `FAR3` 90 in Zounds—. It is the low half of the last fast bank, so the
/// data still starts at `$C2:0000` and only `$FF` became a half. Its area in
/// the `.cfg` is [`FAR4_AREA`], since `$FF`'s upper half is data and takes
/// the bank's name. In a cartridge whose code needs that half too, the area
/// is the whole bank and no data goes in it: see [`crate::loose`].
pub const FAR4: Slot = Slot {
    bank: 0xFF,
    start: 0,
    size: HALF,
};

/// The `.cfg` area of [`FAR4`].
pub const FAR4_AREA: &str = "CODEFF";

/// The file offset of a CPU address, as the cartridge decodes it, or `None`
/// if the cartridge does not answer there.
pub fn file_offset(address: usize) -> Option<usize> {
    let (bank, inside) = (address >> 16, address & 0xFFFF);
    match bank {
        0xC0..=0xFF => Some((bank - 0xC0) << 16 | inside),
        0x80..=0xBF if inside >= 0x8000 => Some((bank - 0x80) << 16 | inside),
        0x40..=0x7D => Some(0x400000 | (bank - 0x40) << 16 | inside),
        0x00..=0x3F if inside >= 0x8000 => Some(0x400000 | bank << 16 | inside),
        _ => None,
    }
}

/// A place the packing can put data: the bank as the CPU sees it, where in
/// the bank it starts, and how long it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub bank: usize,
    pub start: usize,
    pub size: usize,
}

impl Slot {
    /// Its first byte, in 24 bits.
    pub fn address(&self) -> usize {
        self.bank << 16 | self.start
    }

    /// Whether `next` continues it: the byte after its last is `next`'s
    /// first. That is what a piece walked by hand needs to cross.
    pub fn continues_into(&self, next: &Slot) -> bool {
        self.address() + self.size == next.address()
    }

    /// Whether the CPU reads it at 3.58 MHz, with `MEMSEL` on.
    pub fn fast(&self) -> bool {
        self.bank >= 0x80
    }
}

/// Where the generated data can go, **in the order the packing fills it**:
/// the first 4 MB before the second, because they are fast, and in each the
/// whole banks before the halves.
pub fn slots() -> Vec<Slot> {
    let whole = |bank| Slot {
        bank,
        start: 0,
        size: BANK_SIZE,
    };
    let low = |bank| Slot {
        bank,
        start: 0,
        size: HALF,
    };
    let high = |bank| Slot {
        bank,
        start: 0x8000,
        size: HALF,
    };
    let mut out: Vec<Slot> = (0xC2..=0xFE).map(whole).collect();
    // The low halves of `$C0` and `$C1` are the third and fourth code
    // banks: see [`FAR2`] and [`FAR3`]. Until 2026-10-15 that of `$C1` was
    // data. And that of `$FF` the fifth, [`FAR4`], since 2026-11-20: its
    // upper half is the last fast slot.
    out.push(high(0xFF));
    out.extend((0x42..=0x6F).map(whole));
    // The low halves of the copies of banks 0 and 1, the upper halves of the
    // banks whose low one is not used, and those of `$7E` and `$7F`, which
    // only show through `$3E` and `$3F`.
    out.extend([low(0x40), low(0x41)]);
    out.extend((0x70..=0x7D).map(high));
    out.extend([high(0x3E), high(0x3F)]);
    out
}

/// [`slots`] in a cartridge whose code has the whole of `$FF`: all but its
/// upper half.
pub fn slots_beside_a_whole_ff() -> Vec<Slot> {
    let mut out = slots();
    out.retain(|s| s.bank != FAR4.bank);
    out
}

/// The stack starts at `$1FFF` and grows downwards, towards the BSS: the two
/// share the low 8 KB of the WRAM. This is what the stack is given, and the
/// lowest byte it gets is `$2000 - STACK`.
///
/// It is a cap and not a measurement: a runtime whose deepest call chain
/// needs more eats into the BSS, and nothing at link time can tell. Whoever
/// lowers it has to be measuring how deep the stack really goes.
///
/// 136 since 2026-12-14 (taro's): ABL's `test_stack.py` measured 65 bytes
/// on its item path —the music IRQ with the NMI landing in its prologue, on
/// top of the main loop—, past its threshold of half of the 128 there were,
/// and eight more bytes were the cheapest way out. See the tasks
/// repository's `vampires-dawn-two-faces-are-missing-from-the-menu`.
pub const STACK: usize = 136;

/// The far RAM the linker hands out: the `FARBSS` segment, where the runtime
/// declares a variable of bank `$7E` with a `.res` in the file of the
/// subsystem that owns it, instead of writing its address by hand, and the
/// `SWITCHES` one, the RM2k switches' table, sized by the game —a bit per
/// switch up to the highest the game names, `SWITCH_BYTES`; the event
/// compiler's `SWITCH_TABLE_MAX` caps it at RM2k's 5000—. Two variables
/// that land here cannot overlap, and when they no longer fit the link
/// fails, the same as with the `BSS`.
///
/// **It is the whole of `$7E2000`–`$7E7FFF`**: below is bank 0's low RAM,
/// which the console mirrors there, and above is the map's grid. Until
/// 2026-10-16 most of it was a map of addresses written by hand in the
/// runtime, with holes between its regions and regions sized for any game,
/// and this was a stretch of it that grew by taking over its neighbours';
/// that day every region went into the segment. `just space` says what is
/// left of it.
///
/// The address carries the bank, so a label in the segment is a 24-bit one:
/// read plainly it is a long access, which works whatever the data bank;
/// code that runs with the data bank at `$7E` takes its `.loword`.
pub const FAR_POOL_START: usize = 0x7E2000;
pub const FAR_POOL_SIZE: usize = 0x6000;

/// The map's grid: the upper halves of `$7E` and `$7F`, a [`HALF`] each,
/// which is the shape of two LoROM banks in a row —the runtime's `ptr_more`
/// walks from one to the other by carrying into the bank—. Two areas of the
/// `.cfg`, `GRIDLO` and `GRIDHI`, with the `GRID` and `GRIDHI` segments,
/// where the runtime declares the grid's two halves; behind the grid, in
/// `GRIDHI`, go the block table, the bytecode and the page table, which the
/// converter lays out, and at the end of the area the `GRIDTOP` segment,
/// `GRID_TOP` in the runtime, which no map reaches.
///
/// **They are fixed because the converter writes them as numbers**, into
/// data it compresses before anything is linked —the drawn-in events' cells,
/// the page tables' code pointers—: its own copies are `GRID_AT` and
/// `GRID_HIGH_AT` in rm2k-snes-mapdata's `materials.rs`, which it writes in
/// the cartridge's `.inc`, and the runtime `.assert`s at link time that they
/// are these.
pub const GRID_START: usize = 0x7E8000;
pub const GRID_HIGH_START: usize = 0x7F8000;

/// Between the grid's two halves, the lower half of `$7F`: the `LOADBUF`
/// area and segment, where the runtime decompresses a map's streams before
/// they go up to VRAM —`LZ2_BUFFER`— and keeps the ChipSet animation's
/// drawings —`ANIM_DRAWINGS`—. It is here because that is what the grid
/// leaves: a [`HALF`], which the battle, the screens and a big picture
/// borrow while the map is not drawn.
pub const LOAD_BUFFER_START: usize = 0x7F0000;

/// The battle's own far RAM: the top of the grid's first half, above where a
/// troop's battlers are decompressed —`BATTLERS_CAP` in rm2k-snes-mapdata,
/// which is what is left under it, and the runtime `.assert`s they do not
/// meet—. What its tenants take is said by the link, and what a troop's
/// battlers take by the converter, which refuses one past the cap.
pub const BATTLE_TOP_SIZE: usize = 0x800;
pub const BATTLE_TOP_START: usize = GRID_START + HALF - BATTLE_TOP_SIZE;

/// An area of the WRAM outside bank 0 that the linker places the runtime's
/// RAM in, with its segments in the order `ld65` lays them out in it.
pub struct WramArea {
    pub name: &'static str,
    pub start: usize,
    pub size: usize,
    pub segments: &'static [&'static str],
    /// Whether `ld65` exports its segments' `__<SEGMENT>_RUN__` and
    /// `__<SEGMENT>_SIZE__`, for a runtime that walks one whole.
    pub define: bool,
}

/// The WRAM past bank 0's, whole: what [`cfg`] declares and what
/// `build/advocate.json`'s `memory_map` tells the tests, which check that
/// every symbol in one of these falls inside what its segments hold.
/// **Nothing of the runtime is at an address written by hand**: each of
/// these is a segment, and what goes over another's —the battle's scene
/// over the grid, a big picture over the drawings— is named after it.
pub const WRAM_AREAS: &[WramArea] = &[
    WramArea {
        name: "FARRAM",
        start: FAR_POOL_START,
        size: FAR_POOL_SIZE,
        segments: &["FARBSS", "SWITCHES"],
        define: false,
    },
    WramArea {
        name: "GRIDLO",
        start: GRID_START,
        size: HALF,
        segments: &["GRID"],
        define: false,
    },
    WramArea {
        name: "LOADBUF",
        start: LOAD_BUFFER_START,
        size: HALF,
        segments: &["LOADBUF"],
        define: false,
    },
    // The battle's own far RAM, over the top of the grid's first half: what
    // lives only while a battle lasts, which the map's grid lends it as it
    // lends the rest of the half to the battlers —`SCN_BATTLERS`, under
    // [`BATTLE_TOP_START`]—, and `back_from_battle` decompresses the grid
    // over it again. It is an area of its own over `GRIDLO`'s, so that its
    // tenants are `.res` the linker places and not offsets written by hand;
    // `ld65` does not mind two areas over the same bytes. Since 2026-12-07,
    // when Vampires Dawn's 600 variables did not fit in the far pool with
    // the battle's state in it. See `runtime/far_ram.s`.
    WramArea {
        name: "BATTLETOP",
        start: BATTLE_TOP_START,
        size: BATTLE_TOP_SIZE,
        segments: &["BATTLETOP"],
        define: true,
    },
    // `GRIDTOP` goes after the grid: the runtime sizes `GRIDHI` so that it
    // lands at the end of the half.
    WramArea {
        name: "GRIDHI",
        start: GRID_HIGH_START,
        size: HALF,
        segments: &["GRIDHI", "GRIDTOP"],
        define: false,
    },
];

/// The segment the generated data sends everything to.
pub const SEGMENT: &str = "RODATA";

/// The name of the segment pinned at the start of the CPU bank `bank`. No
/// bank has two slots, so the bank alone names it.
pub fn segment_of(bank: usize) -> String {
    format!("BANK{bank:02X}")
}

/// How many bytes each operand of the byte-emitting directives takes.
fn width(directive: &str) -> Option<usize> {
    match directive {
        ".byte" => Some(1),
        ".word" | ".addr" => Some(2),
        ".dword" => Some(4),
        _ => None,
    }
}

/// How many operands a comma-separated list has. Commas inside a string do
/// not separate: the generated data carries no strings today, but the rule
/// is the assembler's and it is cheaper to respect it than to find out the
/// day it does.
fn operand_count(rest: &str) -> usize {
    let rest = code(rest);
    if rest.is_empty() {
        return 0;
    }
    let mut count = 1;
    let mut quoted = false;
    for c in rest.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if c == ',' && !quoted {
            count += 1;
        }
    }
    count
}

/// How many bytes a line takes.
pub fn size(line: &str) -> Result<usize, String> {
    let (first, rest) = first_word(line.trim());
    if first.is_empty() {
        return Ok(0);
    }
    if first == ".incbin" {
        return Ok(incbin::parse(line)?.count);
    }
    if first == ".res" {
        // The ones this very module leaves, in case someone runs it twice.
        let n = code(rest.unwrap_or(""));
        return n
            .parse()
            .map_err(|_| format!("a `.res` whose size is not a number: {:?}", line.trim()));
    }
    Ok(match width(first) {
        Some(w) => w * operand_count(rest.unwrap_or("")),
        None => 0,
    })
}

/// Splits a data line into the first `fitting` bytes and the rest: (the
/// first part if it has anything, the second, how many bytes the second
/// takes). It can only be done between operands: a word split across two
/// banks is not a word.
fn split(line: &str, fitting: usize) -> Result<(Option<String>, String, usize), String> {
    let (code_part, comment) = match line.find(';') {
        Some(i) => (&line[..i], &line[i + 1..]),
        None => (line, ""),
    };
    let (directive, rest) = first_word(code_part.trim());
    if directive == ".incbin" {
        // Anywhere: its bytes are bytes, and the second half reads on from
        // where the first one stops.
        let whole = incbin::parse(line)?;
        let first = Incbin {
            count: fitting,
            ..whole.clone()
        };
        let second = Incbin {
            start: whole.start + fitting,
            count: whole.count - fitting,
            ..whole
        };
        let count = second.count;
        return Ok(((fitting > 0).then(|| first.line()), second.line(), count));
    }
    let w = width(directive)
        .ok_or_else(|| format!("cannot split a line that is not data: {:?}", line.trim()))?;
    if !fitting.is_multiple_of(w) {
        return Err(format!(
            "the end of the bank falls in the middle of a {w}-byte operand: {:?}",
            line.trim()
        ));
    }
    let operands: Vec<&str> = rest.unwrap_or("").split(',').map(str::trim).collect();
    let count = fitting / w;
    let comment = comment.trim();
    let tail = if comment.is_empty() {
        String::new()
    } else {
        format!("  ; {comment}")
    };
    let first = (count > 0).then(|| {
        format!(
            "    {directive} {}{tail}",
            operands[..count.min(operands.len())].join(", ")
        )
    });
    let second = format!(
        "    {directive} {}",
        operands[count.min(operands.len())..].join(", ")
    );
    Ok((first, second, operands.len().saturating_sub(count) * w))
}

/// What the packing moves as one piece: a `.block`, a `.crossbank` or what
/// starts with neither, with all its lines up to the next one.
struct Piece {
    /// Its place in the text, which breaks ties so that the packing always
    /// comes out the same.
    order: usize,
    crosses: bool,
    /// What the `.block` declares.
    asks: usize,
    lines: Vec<String>,
    size: usize,
    align: usize,
    /// Whether its emitter marked it with `.msu`: see [`pack_with_msu`].
    msu: bool,
    /// Whether it marked it with `.msu_only`: it goes to the `.msu` always.
    only: bool,
    /// Whether it marked it with `.msu_last`: it goes always, and into the
    /// region's tail, after every other piece.
    last: bool,
    /// Which of the files it comes from: what its `.incbin`s are read
    /// from, if it goes to the `.msu`.
    file: usize,
}

impl Piece {
    fn new(order: usize, file: usize) -> Piece {
        Piece {
            order,
            file,
            crosses: false,
            asks: 0,
            lines: Vec::new(),
            size: 0,
            align: 1,
            msu: false,
            only: false,
            last: false,
        }
    }

    /// What it takes for the purpose of fitting: what the `.block` declares
    /// if it is more than what was emitted.
    fn fit_size(&self) -> usize {
        self.asks.max(self.size)
    }
}

/// A label the packing could split: its name, how long it is, how much of
/// that a `.block` covers, and whether it carries `.crossbank`.
struct Label {
    name: String,
    length: usize,
    covered: usize,
    crosses: bool,
}

/// How many pieces were packed, into how many banks, and how many of those
/// are in the slow 4 MB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packing {
    pub pieces: usize,
    pub banks: usize,
    pub slow: usize,
    /// How many pieces went to the `.msu` instead, and how many bytes they
    /// take there: see [`pack_with_msu`].
    pub spilled: usize,
    pub spilled_bytes: usize,
}

/// Splits into banks what `paths` send to `RODATA`, and rewrites them.
///
/// **It is first-fit decreasing**: each piece goes to the first bank where
/// it fits, from the largest to the smallest. The pieces are declared by
/// whoever wrote the files, and there are three kinds.
///
/// * **A `.block N` of up to one bank** fits whole in one: almost all of
///   them are uploaded by DMA, and a DMA that crosses a bank goes back to
///   the bank's start. One of up to half a bank may go in a half. It carries everything that follows up to the next directive —the tables
///   the `.block` measures together, and the one-byte labels after them—.
/// * **One of more than a bank** starts a whole bank and goes on into the
///   following ones, split between operands: it is walked by code that jumps
///   banks by hand. What is left over in its last bank is used by the
///   others.
/// * **A `.crossbank`** can be split anywhere **between two banks that
///   continue each other** ([`Slot::continues_into`]): the code that walks it
///   carries from `$FFFF` into the next bank's `$0000`, not to any bank.
///   First it is tried whole in a gap; the ones that do not fit go at the
///   end, one after the other, as a chain that starts in whatever is left of
///   the last whole bank and continues in new ones. A piece of the chain
///   that would have to cross into a bank that does not continue its own
///   —from `$FF` to `$42`— starts in a new bank instead.
///
/// The banks are taken in the order of [`slots`]: a new one is the first
/// that is free and where the piece fits.
///
/// **To move the pieces they have to be taken out of their place**, because
/// in `ca65` a segment is filled in the order of the text: what is left of
/// `RODATA` in each file is deleted, and all the banks are written at the
/// end of the last of `paths`, in order. The constants (`X = …`) stay where
/// they were. So nothing that moves may depend on its place —a subtraction
/// between labels of two pieces, a `*`—: two things that must stay together
/// go in a single `.block`.
///
/// `paths` come in the order the assembler reads them. What a file sends to
/// another segment does not count.
///
/// **Every label of more than one byte has to be covered by a `.block`**, or
/// carry `.crossbank` in front if it is walked by code that jumps banks by
/// hand. What is read with `lda f:table, x` or with `[ptr], y` does not jump:
/// split, the second half is read from the next bank's `$0000`, which is
/// not where the packing put it unless the two banks continue each other.
/// The rule is enforced on every build, and not on the day
/// the cut lands on one.
///
/// Running it twice changes nothing: the second time there is no `RODATA`
/// left, and the banks the first one wrote stay as they are.
///
/// `msu` is the cartridge's `.msu`, where what does not fit goes when the
/// files allow it: see [`pack_with_msu`]. `slots` is where the data can go:
/// [`slots`], or [`slots_beside_a_whole_ff`].
pub fn resolve<P: AsRef<Path>>(
    paths: &[P],
    msu: Option<&Path>,
    slots: &[Slot],
) -> Result<Packing, String> {
    let mut texts = Vec::new();
    for path in paths {
        let path = path.as_ref();
        texts.push(std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?);
    }
    let names: Vec<String> = paths
        .iter()
        .map(|p| p.as_ref().display().to_string())
        .collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let start = match msu {
        Some(path) if path.is_file() => {
            let blob = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            Some(crate::msu::region_start(&blob).map_err(|e| format!("{}: {e}", path.display()))?)
        }
        _ => None,
    };
    let binaries = beside(paths);
    let (kept, packing, spill) = pack_with_msu(&names, &refs, slots, start, &binaries)?;
    for ((path, own), was) in paths.iter().zip(kept).zip(&texts) {
        // Only what the packing changed: an unchanged file keeps its date,
        // which `ca65` writes into the debug info, so a build served from
        // the cache and a fresh one give the same `.dbg`.
        if own == *was {
            continue;
        }
        let path = path.as_ref();
        std::fs::write(path, own).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if let (Some(spill), Some(path), Some(start)) = (spill, msu, start) {
        crate::msu::write(path, start, &spill.region)?;
    }
    Ok(packing)
}

/// The packing over texts already read, into `slots` —[`slots`], except in
/// the tests—: what each file becomes, and the count. `names` are only for
/// the messages. Nothing goes to the `.msu`.
pub fn pack_texts(
    names: &[String],
    texts: &[&str],
    slots: &[Slot],
) -> Result<(Vec<String>, Packing), String> {
    let (kept, packing, _) = pack_with_msu(names, texts, slots, None, &no_binaries)?;
    Ok((kept, packing))
}

/// Reads the bytes an [`Incbin`] of the `file`-th file includes. The
/// packing reads them only for a piece that goes to the `.msu`, which
/// leaves the ROM as bytes; the rest it counts and splits from the line.
pub type Binaries<'a> = dyn Fn(usize, &Incbin) -> Result<Vec<u8>, String> + 'a;

/// [`Binaries`] for texts that are not files: none can be read.
pub fn no_binaries(_: usize, incbin: &Incbin) -> Result<Vec<u8>, String> {
    Err(format!("{:?} is not next to any file", incbin.file))
}

/// [`Binaries`] for `paths`: each `.incbin` next to the file that writes
/// it, which is where `ca65` finds it —see `incbins` in `assemble.rs`, which
/// makes sure nothing else is found first—. Each one read once.
pub fn beside<P: AsRef<Path>>(
    paths: &[P],
) -> impl Fn(usize, &Incbin) -> Result<Vec<u8>, String> + '_ {
    let read: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, Vec<u8>>> =
        Default::default();
    move |file, incbin| {
        let here = paths[file].as_ref().parent().unwrap_or(Path::new(""));
        let path = here.join(&incbin.file);
        let mut read = read.borrow_mut();
        if !read.contains_key(&path) {
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            read.insert(path.clone(), bytes);
        }
        read[&path]
            .get(incbin.start..incbin.start + incbin.count)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| {
                format!(
                    "{} has {} bytes, and {:?} asks for {} from {}",
                    path.display(),
                    read[&path].len(),
                    incbin.line().trim(),
                    incbin.count,
                    incbin.start
                )
            })
    }
}

/// What the packing sent to the `.msu`: the region, from its first byte.
/// See [`crate::msu`].
pub struct Spill {
    pub region: Vec<u8>,
}

/// The constants of the files that say what may go to the `.msu`. The
/// converter emits the first two, and the runtime reads them too.
///
/// * `MSU_REQUIRED = 1`: the cartridge needs the MSU-1, so what does not
///   fit in the ROM may go to the `.msu`. Without it nothing goes, and a
///   cartridge that does not fit is an error, as always.
/// * `MSU_SPILL_EVERYTHING = 1`: every piece that may go, goes, even if it
///   fitted. It is for the tests: so that the path the ROM reads them by
///   runs in a game that fits.
/// * `MSU_SPILL_PAST_16_MB = 1`: the region starts with
///   [`crate::msu::REACH`] bytes of zeros, as if as much had gone before
///   the pieces, whether the cartridge needs the MSU-1 or not. It is for the
///   tests too: every unit is then past what sixteen bits of 256 bytes
///   reach, so the region counts in 512s on its own, by [`crate::msu::shift`].
///
/// And `MSU_SPILL_AT`, which this writes: if it is already there, the files
/// were packed before and nothing is decided again.
const REQUIRED: &str = "MSU_REQUIRED";
const EVERYTHING: &str = "MSU_SPILL_EVERYTHING";
const PAST_16_MB: &str = "MSU_SPILL_PAST_16_MB";
const SPILL_AT: &str = "MSU_SPILL_AT";
/// Where the region's tail starts, in units from the region's: what
/// `.msu_last` marked —see [`pack_with_msu`]—. The region's end if nothing
/// did.
pub const SPILL_TAIL: &str = "MSU_SPILL_TAIL";
/// How many times the region's unit doubles from 256 bytes: see
/// [`crate::msu::shift`].
pub const SPILL_SHIFT: &str = "MSU_SPILL_SHIFT";

/// `(name, value)` if `directive` is a constant.
fn constant(directive: &str) -> Option<(&str, &str)> {
    if !is_constant(directive) {
        return None;
    }
    let (name, value) = directive.split_once('=')?;
    Some((name.trim(), value.trim()))
}

/// [`pack_texts`], and **what does not fit, to the `.msu`**, if the files
/// allow it; `msu_start` is where the region starts in the `.msu`
/// ([`crate::msu::region_start`]).
///
/// A piece may go if its emitter put `.msu` in front of its `.block`: it is
/// saying that the ROM only ever reads it through something that knows how
/// to read from the `.msu` —today `lz2_decompress`, in the runtime's
/// `decompress.s`—. It has to be one label at its start followed by
/// literal `.byte`s or `.incbin`s, which is what the packing can turn into
/// bytes without the assembler —an `.incbin`'s, read from its file: see
/// [`Binaries`]—. Where the files do not say `MSU_REQUIRED`, the mark is
/// ignored and the piece is packed like any other.
///
/// **A piece marked `.msu_only` goes always**, in any cartridge, whether
/// it needs the MSU-1 or not: what its emitter says is that the ROM reads
/// it only when it found the MSU-1 and this build's `.msu`, and does
/// without it otherwise —the debug screen's font and names, see
/// `debug_screen.s` in the runtime—. Then the region exists in a
/// cartridge that does not say `MSU_REQUIRED`, with only those pieces, and
/// the other marks are still ignored there.
///
/// **A piece marked `.msu_last` goes always too, and last**: after every
/// other piece, in the region's tail, which the region's signature does not
/// cover —see [`crate::msu::region_with_tail`]—. It is for what changes with
/// the build's id and nothing else —the debug screen's letters of the id,
/// a prefetch the screen does without—, so that two builds of one program
/// differ only there and `advocate compare` can leave it out: since
/// 2026-12-12, taro's, in `a-debug-screen-cartridge-moves-with-the-build-s-id`
/// in the tasks. Anywhere else in the region it would move what follows it,
/// and with the signature over it the ROM would change with the id too.
///
/// **Which ones go**: the fewest that make the rest fit, taking the largest
/// first. The candidates are sorted from the largest to the smallest, and
/// the count is the smallest for which the packing succeeds, found by
/// halving: so the ROM keeps as much as fits, and what is read from the
/// `.msu` —a seek each, which costs Mednafen one or two frames: see
/// `msu_data_seek`— is as few pieces as it can be. With
/// `MSU_SPILL_EVERYTHING`, all of them.
///
/// Each one that goes leaves its label as a constant: bank
/// [`crate::msu::SPILL_BANK`] and its unit in the region, which is what the
/// ROM seeks. And the last file gets `MSU_SPILL_BANK`, `MSU_SPILL_AT` —the
/// region's start, over 256—, `MSU_SPILL_SHIFT` —how many times 256 doubles
/// to be the region's unit—, `MSU_SPILL_TAIL` —its tail's start, in units
/// from there— and `MSU_SPILLED`, and one more piece for the
/// ROM, `msu_spill_signature`: the region's, which the runtime compares
/// before reading from it. All of them even if nothing went: the cartridge
/// needs the MSU-1 all the same, and the region is there, empty.
///
/// `binaries` reads the bytes of the `.incbin`s of the pieces that go: see
/// [`Binaries`].
pub fn pack_with_msu(
    names: &[String],
    texts: &[&str],
    slots: &[Slot],
    msu_start: Option<usize>,
    binaries: &Binaries,
) -> Result<(Vec<String>, Packing, Option<Spill>), String> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut kept: Vec<Vec<String>> = Vec::new();
    let mut labels: Vec<Label> = Vec::new();
    let mut covers = 0usize;
    let mut crosses = false;
    let (mut required, mut everything, mut packed_before) = (false, false, false);
    let mut past_16_mb = false;
    for (file, (name, text)) in names.iter().zip(texts).enumerate() {
        let mut own: Vec<String> = Vec::new();
        let mut current: Option<String> = None;
        // Indices into `pieces` and `labels`.
        let mut piece: Option<usize> = None;
        let mut current_label: Option<usize> = None;
        // A `.msu`, a `.msu_only` or a `.msu_last` waiting for its
        // `.block`.
        let mut msu_next = false;
        let mut only_next = false;
        let mut last_next = false;
        for line in text.lines() {
            let directive = code(line);
            match constant(directive) {
                Some((REQUIRED, value)) => required = value == "1",
                Some((EVERYTHING, value)) => everything = value == "1",
                Some((PAST_16_MB, value)) => past_16_mb = value == "1",
                Some((SPILL_AT, _)) => packed_before = true,
                _ => {}
            }
            if (msu_next || only_next) && !directive.is_empty() && !directive.starts_with(".block ")
            {
                return Err(format!(
                    "{name}: a `.msu`, `.msu_only` or `.msu_last` that is not right before a \
                     `.block`: {:?}",
                    line.trim()
                ));
            }
            if directive == ".msu" && current.as_deref() == Some(SEGMENT) {
                msu_next = true;
                continue;
            }
            if directive == ".msu_only" && current.as_deref() == Some(SEGMENT) {
                only_next = true;
                continue;
            }
            if directive == ".msu_last" && current.as_deref() == Some(SEGMENT) {
                only_next = true;
                last_next = true;
                continue;
            }
            if directive.starts_with(".segment") {
                let (_, rest) = first_word(directive);
                let segment = rest.unwrap_or("").trim().trim_matches('"').to_string();
                piece = None;
                current_label = None;
                if segment != SEGMENT {
                    own.push(line.to_string());
                }
                current = Some(segment);
                continue;
            }
            if current.as_deref() != Some(SEGMENT) || is_constant(directive) {
                own.push(line.to_string());
                continue;
            }
            // An `.align` right after a `.block` or a `.crossbank` belongs to
            // the same piece: the alignment is of what follows.
            let just_opened =
                piece.is_some_and(|p| pieces[p].align > 1 && pieces[p].lines.len() == 1);
            if directive.starts_with(".block ") {
                covers = number(directive, line)?;
                if !just_opened {
                    pieces.push(Piece::new(pieces.len(), file));
                    piece = Some(pieces.len() - 1);
                }
                pieces[piece.unwrap()].asks = covers;
                pieces[piece.unwrap()].msu = std::mem::take(&mut msu_next);
                pieces[piece.unwrap()].only = std::mem::take(&mut only_next);
                pieces[piece.unwrap()].last = std::mem::take(&mut last_next);
                continue;
            }
            if directive == ".crossbank" {
                crosses = true;
                if !just_opened {
                    pieces.push(Piece::new(pieces.len(), file));
                    piece = Some(pieces.len() - 1);
                }
                pieces[piece.unwrap()].crosses = true;
                continue;
            }
            if directive.starts_with(".align ") {
                // This one stays: aligning is not packing banks, and `ca65`
                // knows how to do it. Here it only has to be counted, and
                // since the segment is the bank, the padding depends on what
                // comes before it in the bank.
                if piece.is_none_or(|p| !pieces[p].lines.is_empty()) {
                    pieces.push(Piece::new(pieces.len(), file));
                    piece = Some(pieces.len() - 1);
                }
                let p = &mut pieces[piece.unwrap()];
                p.align = number(directive, line)?;
                p.lines.push(line.to_string());
                continue;
            }
            if piece.is_none() {
                if directive.is_empty() {
                    own.push(line.to_string());
                    continue;
                }
                pieces.push(Piece::new(pieces.len(), file));
                piece = Some(pieces.len() - 1);
            }
            if is_label(directive) {
                labels.push(Label {
                    name: directive.split(':').next().unwrap_or("").to_string(),
                    length: 0,
                    covered: covers,
                    crosses,
                });
                current_label = Some(labels.len() - 1);
                crosses = false;
            }
            let n = size(line)?;
            covers = covers.saturating_sub(n);
            if let Some(l) = current_label {
                labels[l].length += n;
            }
            let p = &mut pieces[piece.unwrap()];
            p.lines.push(line.to_string());
            p.size += n;
        }
        let leaked: Vec<&String> = own
            .iter()
            .filter(|l| {
                let d = code(l);
                d.starts_with(".block")
                    || d.starts_with(".crossbank")
                    || d == ".msu"
                    || d == ".msu_only"
                    || d == ".msu_last"
            })
            .collect();
        if let Some(first) = leaked.first() {
            // A `.block` that reaches the assembler is a `ca65` error far
            // from here, which does not say which block or why.
            return Err(format!(
                "{name} left {} `.block` unresolved, the first one {:?}: it is outside \
                 {SEGMENT}, and there the packing cannot be computed",
                leaked.len(),
                first.trim()
            ));
        }
        kept.push(own);
    }
    let loose = undeclared(&labels);
    if !loose.is_empty() {
        return Err(format!(
            "{} label(s) in {SEGMENT} without a `.block` covering them, and the packing \
             may split them across two banks: {}. If the ROM walks one jumping banks by \
             hand, put `.crossbank` in front of it",
            loose.len(),
            loose.join(", ")
        ));
    }

    let mut spill = None;
    let mut spilled_bytes = 0;
    let mut gone: Vec<usize> = Vec::new();
    let only: Vec<usize> = (0..pieces.len()).filter(|&k| pieces[k].only).collect();
    if (required || !only.is_empty()) && !packed_before {
        let start = msu_start.ok_or_else(|| {
            if required {
                "the cartridge needs the MSU-1 (MSU_REQUIRED) and there is no .msu with data \
                 next to the ROM to put what does not fit in"
                    .to_string()
            } else {
                format!(
                    "{} piece(s) go only in the .msu (`.msu_only`) and there is no .msu with \
                     data next to the ROM to put them in",
                    only.len()
                )
            }
        })?;
        if start % crate::msu::UNIT != 0 {
            return Err(format!(
                "the .msu region would start at {start}, not on a unit"
            ));
        }
        // The region's signature, as one more piece: zeros while deciding,
        // which take the same.
        let signature = pieces.len();
        let mut piece = Piece::new(signature, texts.len().saturating_sub(1));
        piece.asks = crate::msu::SIGNATURE;
        piece.size = crate::msu::SIGNATURE;
        piece.lines = signature_lines(&[0; crate::msu::SIGNATURE]);
        pieces.push(piece);

        // What `.msu` marks is a candidate only where the cartridge needs
        // the MSU-1; what `.msu_only` marks goes whatever the count.
        let mut candidates: Vec<usize> = (0..pieces.len())
            .filter(|&k| required && pieces[k].msu && !pieces[k].only)
            .collect();
        candidates.sort_by_key(|&k| (std::cmp::Reverse(pieces[k].fit_size()), pieces[k].order));
        let without = |count: usize| -> Vec<&Piece> {
            let out: std::collections::HashSet<usize> =
                candidates[..count].iter().chain(&only).copied().collect();
            pieces.iter().filter(|p| !out.contains(&p.order)).collect()
        };
        let count = if everything {
            candidates.len()
        } else if pack(&without(0), slots).is_ok() {
            0
        } else {
            if let Err(e) = pack(&without(candidates.len()), slots) {
                return Err(format!(
                    "{e}, even with the {} piece(s) that may go to the .msu there",
                    candidates.len()
                ));
            }
            let (mut fails, mut fits) = (0, candidates.len());
            while fits - fails > 1 {
                let middle = (fails + fits) / 2;
                if pack(&without(middle), slots).is_ok() {
                    fits = middle;
                } else {
                    fails = middle;
                }
            }
            fits
        };
        gone = candidates[..count].iter().chain(&only).copied().collect();
        gone.sort();

        let mut constants = vec![
            "; --- what the packing sent to the `.msu`: see `pack_with_msu` in".to_string(),
            "; rm2k-snes-cartridge. Each label is bank MSU_SPILL_BANK and its unit ---".to_string(),
            format!("MSU_SPILL_BANK = ${:02X}", crate::msu::SPILL_BANK),
            format!("{SPILL_AT} = ${:06X}", start / crate::msu::UNIT),
            format!("MSU_SPILLED = {}", gone.len()),
        ];
        // The region's order: the pieces' own, and what `.msu_last` marked
        // after the rest, its tail.
        let mut placed = gone.clone();
        placed.sort_by_key(|&k| (pieces[k].last, k));
        let mut datas = Vec::new();
        let mut labels = Vec::new();
        for &k in &placed {
            let (label, data) = piece_bytes(&pieces[k], binaries)
                .map_err(|e| format!("a piece marked `.msu` that cannot go: {e}"))?;
            labels.push(label);
            datas.push(data);
        }
        let before = if past_16_mb { crate::msu::REACH } else { 0 };
        let lengths: Vec<usize> = (past_16_mb.then_some(before).into_iter())
            .chain(datas.iter().map(Vec::len))
            .collect();
        let shift = crate::msu::shift(&lengths);
        constants.push(format!("{SPILL_SHIFT} = {shift}"));
        let bytes = crate::msu::UNIT << shift;
        let mut unit = 1 + before / bytes;
        let mut tail = None;
        for (at, (&k, label)) in placed.iter().zip(&labels).enumerate() {
            if unit > crate::msu::LAST_UNIT {
                return Err(format!(
                    "the .msu region has more pieces than the {} the ROM can name",
                    crate::msu::LAST_UNIT
                ));
            }
            if pieces[k].last && tail.is_none() {
                tail = Some(at);
                constants.push(format!("{SPILL_TAIL} = ${unit:04X}"));
            }
            constants.push(format!(
                "{label} = ${:06X}",
                crate::msu::SPILL_BANK << 16 | unit
            ));
            unit += crate::msu::units(datas[at].len(), bytes);
            spilled_bytes += datas[at].len();
        }
        if tail.is_none() {
            constants.push(format!("{SPILL_TAIL} = ${unit:04X}"));
        }
        let mut tail = tail.unwrap_or(datas.len());
        if past_16_mb {
            datas.insert(0, vec![0; before]);
            tail += 1;
        }
        let region = crate::msu::region_with_tail(&datas[..tail], &datas[tail..], bytes);
        pieces[signature].lines = signature_lines(&region[..crate::msu::SIGNATURE]);
        spill = Some(Spill { region });
        if let Some(last) = kept.last_mut() {
            last.extend(constants);
        }
    }
    let staying: Vec<&Piece> = pieces
        .iter()
        .filter(|p| gone.binary_search(&p.order).is_err())
        .collect();
    let banks = pack(&staying, slots)?;
    let packing = Packing {
        pieces: staying.len(),
        banks: banks.len(),
        slow: banks.iter().filter(|b| !slots[b.slot].fast()).count(),
        spilled: gone.len(),
        spilled_bytes,
    };
    if let Some(last) = kept.last_mut() {
        for bank in banks {
            last.push(format!(
                ".segment \"{}\"",
                segment_of(slots[bank.slot].bank)
            ));
            last.extend(bank.lines);
        }
    }
    let texts = kept.into_iter().map(|own| own.join("\n") + "\n").collect();
    Ok((texts, packing, spill))
}

/// The lines of `msu_spill_signature`, with these bytes.
fn signature_lines(bytes: &[u8]) -> Vec<String> {
    let hex: Vec<String> = bytes.iter().map(|b| format!("${b:02X}")).collect();
    vec![
        "msu_spill_signature:".to_string(),
        format!("    .byte {}", hex.join(",")),
    ]
}

/// The label and the bytes of a piece that goes to the `.msu`: one label
/// at its start and nothing but literal `.byte`s and `.incbin`s after it.
fn piece_bytes(piece: &Piece, binaries: &Binaries) -> Result<(String, Vec<u8>), String> {
    let mut label: Option<String> = None;
    let mut data = Vec::new();
    for line in &piece.lines {
        let directive = code(line);
        if directive.is_empty() {
            continue;
        }
        if is_label(directive) {
            if label.is_some() || !data.is_empty() {
                return Err(format!(
                    "{:?} is not the piece's only label at its start",
                    directive
                ));
            }
            label = Some(directive.split(':').next().unwrap_or("").to_string());
            continue;
        }
        let (first, rest) = first_word(directive);
        if first == ".incbin" && label.is_some() {
            data.extend(binaries(piece.file, &incbin::parse(line)?)?);
            continue;
        }
        if first != ".byte" || label.is_none() {
            return Err(format!("{:?} is not a literal byte", line.trim()));
        }
        for operand in rest.unwrap_or("").split(',').map(str::trim) {
            let value = match operand.strip_prefix('$') {
                Some(hex) => u8::from_str_radix(hex, 16).ok(),
                None => operand.parse().ok(),
            };
            data.push(value.ok_or_else(|| format!("{operand:?} is not a literal byte"))?);
        }
    }
    let label = label.ok_or("a piece without a label")?;
    if data.len() < piece.asks {
        return Err(format!(
            "{label} declares {} bytes and carries {}",
            piece.asks,
            data.len()
        ));
    }
    Ok((label, data))
}

/// The number after `.block` or `.align`.
fn number(directive: &str, line: &str) -> Result<usize, String> {
    directive
        .split_whitespace()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| format!("expected a number: {:?}", line.trim()))
}

/// The labels that can be split without anyone having asked for it.
///
/// A single-byte one is never split, and that is why it is let through: the
/// converter emits empty tables with one byte of padding, and one that grows
/// is caught the day it grows.
fn undeclared(labels: &[Label]) -> Vec<String> {
    labels
        .iter()
        .filter(|l| l.length > 1 && l.covered < l.length && !l.crosses)
        .map(|l| l.name.clone())
        .collect()
}

struct Bank {
    /// Which of the slots it is.
    slot: usize,
    used: usize,
    lines: Vec<String>,
}

fn padding(used: usize, align: usize) -> usize {
    (align - used % align) % align
}

/// The banks being filled, out of `slots`.
struct Packer<'a> {
    slots: &'a [Slot],
    taken: Vec<bool>,
    banks: Vec<Bank>,
}

/// What the packing may fill of `slot`: all of it, but for [`TOP_GUARD`]
/// at the end of the address space.
pub fn room(slot: &Slot) -> usize {
    if slot.address() + slot.size == 1 << 24 {
        slot.size - TOP_GUARD
    } else {
        slot.size
    }
}

impl Packer<'_> {
    fn capacity(&self, bank: usize) -> usize {
        room(&self.slots[self.banks[bank].slot])
    }

    fn take(&mut self, slot: usize) -> usize {
        self.taken[slot] = true;
        self.banks.push(Bank {
            slot,
            used: 0,
            lines: Vec::new(),
        });
        self.banks.len() - 1
    }

    /// A new bank: the first free slot where `need` bytes fit.
    fn open(&mut self, need: usize) -> Result<usize, String> {
        match (0..self.slots.len()).find(|&k| !self.taken[k] && room(&self.slots[k]) >= need) {
            Some(k) => Ok(self.take(k)),
            // Without this the one complaining is `ld65`, with an internal
            // error that does not say that space ran out.
            None => Err(format!(
                "the data does not fit: a piece of {need} bytes needs a new bank, and the \
                 {} banks the cartridge has for data are taken",
                self.slots.len()
            )),
        }
    }

    /// The slot that continues `bank`'s, if it is free.
    fn after(&self, bank: usize) -> Option<usize> {
        let k = self.banks[bank].slot;
        (k + 1 < self.slots.len()
            && !self.taken[k + 1]
            && self.slots[k].continues_into(&self.slots[k + 1]))
        .then_some(k + 1)
    }

    /// The new bank a piece crossing out of `bank` goes on into.
    fn continue_after(&mut self, bank: usize) -> Result<usize, String> {
        match self.after(bank) {
            Some(k) => Ok(self.take(k)),
            None => {
                let slot = self.slots[self.banks[bank].slot];
                Err(format!(
                    "a piece walked by hand would cross from ${:06X}, and no free bank \
                     continues it: the data does not fit, or one piece is longer than a \
                     run of whole banks",
                    slot.address() + slot.size - 1
                ))
            }
        }
    }

    fn fits(&self, bank: usize, u: &Piece) -> bool {
        // A lone label takes space too: at the end of a bank it would point
        // to the address after `$FFFF`, which is not the next bank.
        let b = &self.banks[bank];
        b.used + padding(b.used, u.align) + u.fit_size().max(1) <= self.capacity(bank)
    }

    fn put(&mut self, bank: usize, u: &Piece) {
        let b = &mut self.banks[bank];
        b.used += padding(b.used, u.align) + u.size;
        b.lines.extend(u.lines.iter().cloned());
    }

    /// First fit over the banks already open.
    fn place(&mut self, u: &Piece) -> bool {
        match (0..self.banks.len()).find(|&b| self.fits(b, u)) {
            Some(b) => {
                self.put(b, u);
                true
            }
            None => false,
        }
    }

    /// Writes `lines` from the end of `bank`, splitting between operands and
    /// continuing in the banks that continue it: the sequential packing, for
    /// what can or has to cross. Returns the bank it ended in.
    fn spill(&mut self, mut bank: usize, lines: &[String]) -> Result<usize, String> {
        for line in lines {
            let directive = code(line);
            // A full bank is left behind before writing anything else,
            // labels included: a label at the end of a bank would point to
            // the address after `$FFFF`.
            if self.banks[bank].used == self.capacity(bank) && !directive.is_empty() {
                bank = self.continue_after(bank)?;
            }
            if directive.starts_with(".align ") {
                let b = &mut self.banks[bank];
                b.used += padding(b.used, number(directive, line)?);
                b.lines.push(line.clone());
                continue;
            }
            let mut line = line.clone();
            let mut n = size(&line)?;
            while self.banks[bank].used + n > self.capacity(bank) {
                let room = self.capacity(bank) - self.banks[bank].used;
                let (first, rest, rest_size) = split(&line, room)?;
                let full = self.capacity(bank);
                let b = &mut self.banks[bank];
                if let Some(first) = first {
                    b.lines.push(first);
                }
                b.used = full;
                bank = self.continue_after(bank)?;
                line = rest;
                n = rest_size;
            }
            let b = &mut self.banks[bank];
            b.used += n;
            b.lines.push(line);
        }
        Ok(bank)
    }
}

/// The banks, with the pieces inside, in the order they were opened. See
/// [`resolve`], which says what each kind is.
///
/// **If it does not fit, it tries once more with the chain first.** The
/// chain of `.crossbank` pieces needs whole banks that continue each other,
/// and it goes last: in a cartridge that is almost full the whole pieces
/// have taken every whole bank by then —opening a new one takes the first
/// free slot, and the whole banks come before the halves—, and the chain
/// finds only halves, where it cannot go. Measured on 2026-10-11 with a
/// game of 7.10 MB for the 7.94: it did not fit. With the chain
/// first, from a new whole bank, the whole pieces fill the halves when the
/// whole banks run out. A cartridge that fits the first way is packed the
/// first way, as it always was.
fn pack(pieces: &[&Piece], slots: &[Slot]) -> Result<Vec<Bank>, String> {
    match pack_in_order(pieces, slots, false) {
        Ok(banks) => Ok(banks),
        Err(first) => pack_in_order(pieces, slots, true).map_err(|_| first),
    }
}

fn pack_in_order(
    pieces: &[&Piece],
    slots: &[Slot],
    chain_first: bool,
) -> Result<Vec<Bank>, String> {
    let mut packer = Packer {
        slots,
        taken: vec![false; slots.len()],
        banks: Vec::new(),
    };
    if chain_first {
        let mut chain: Vec<&Piece> = pieces.iter().copied().filter(|u| u.crosses).collect();
        chain.sort_by_key(|u| u.order);
        if !chain.is_empty() {
            let mut bank = packer.open(BANK_SIZE)?;
            for u in chain {
                let left = packer.capacity(bank) - packer.banks[bank].used;
                if u.fit_size() > left && packer.after(bank).is_none() {
                    bank = packer.open(BANK_SIZE)?;
                }
                bank = packer.spill(bank, &u.lines)?;
            }
        }
    }
    let large: Vec<&Piece> = pieces
        .iter()
        .copied()
        .filter(|u| !u.crosses && u.fit_size() > BANK_SIZE)
        .collect();
    let mut whole: Vec<&Piece> = pieces
        .iter()
        .copied()
        .filter(|u| !u.crosses && u.fit_size() <= BANK_SIZE)
        .collect();
    let mut crossing: Vec<&Piece> = pieces
        .iter()
        .copied()
        .filter(|u| u.crosses && !chain_first)
        .collect();

    // The large ones first, each from a new whole bank: what is left over in
    // their last bank is used by the others.
    for u in large {
        let bank = packer.open(BANK_SIZE)?;
        packer.spill(bank, &u.lines)?;
    }
    let by_size = |u: &&Piece| (std::cmp::Reverse(u.fit_size()), u.order);
    whole.sort_by_key(by_size);
    for u in whole {
        if !packer.place(u) {
            let bank = packer.open(u.fit_size().max(1))?;
            packer.put(bank, u);
        }
    }
    crossing.sort_by_key(by_size);
    let mut chain: Vec<&Piece> = Vec::new();
    for u in crossing {
        if u.fit_size() > BANK_SIZE || !packer.place(u) {
            chain.push(u);
        }
    }
    if chain.is_empty() {
        return Ok(packer.banks);
    }
    // The chain starts in what is left of the last whole bank opened, which
    // is the one a crossing can go on from.
    let last_whole = (0..packer.banks.len())
        .rev()
        .find(|&b| packer.capacity(b) == BANK_SIZE);
    let mut bank = match last_whole {
        Some(b) => b,
        None => packer.open(BANK_SIZE)?,
    };
    chain.sort_by_key(|u| u.order);
    for u in chain {
        // A piece that does not fit in what is left, where no bank continues
        // this one, starts in a new bank: it may cross inside a run of whole
        // banks, never between two runs.
        let left = packer.capacity(bank) - packer.banks[bank].used;
        if u.fit_size() > left && packer.after(bank).is_none() {
            bank = packer.open(BANK_SIZE)?;
        }
        bank = packer.spill(bank, &u.lines)?;
    }
    Ok(packer.banks)
}

/// The `ld65` `.cfg`: the 8 MB in file order, one area per data slot, and
/// each segment in its own.
///
/// An area with `fill = yes` is padded to the end, so each bank takes its
/// place in the file even if its segment does not fill it, and a segment
/// that overflows makes the link fail instead of spilling into the next
/// one. The `BANKnn` are optional because how many are used depends on the
/// cartridge. What is not data —the copies of banks 0 and 1, the low halves
/// [`slots`] leaves out— goes in as zeros, in areas no segment loads.
///
/// **Banks 0 and 1 are linked at `$00:8000` and `$01:8000`**, as in LoROM,
/// and sit at `$008000` and `$018000` of the file: the addresses are the
/// ones the runtime was written against, and the place is the one the code
/// runs from, which is what `ld65`'s debug file tells Mesen2. See the
/// module's docs.
///
/// The `align = $8000` moves nothing —each segment starts at the beginning
/// of its area, which is already aligned to that—, but `ld65` requires a
/// segment to declare at least the alignment of the `.align`s it carries.
///
/// `code` is where the loose segments go, after the pinned one of their
/// bank, and whether the code has the whole of `$FF`: then [`FAR4_AREA`] is
/// that bank but for [`TOP_GUARD`], and there is no `BANKFF`.
pub fn cfg(code: &Placement) -> String {
    let mut memory = vec![
        // The RAM does not go into the file: it is laid out by address, not
        // by offset.
        "ZP:   start = $0000, size = $0100, type = rw, file = \"\";".to_string(),
        format!(
            "RAM:  start = $0100, size = ${:04X}, type = rw, file = \"\";",
            0x1F00 - STACK
        ),
        // The stack, right above: nothing is placed in it, and the reset
        // points S at its top with the `__STACK_*__` that `define` exports.
        format!(
            "STACK: start = ${:04X}, size = ${STACK:04X}, type = rw, file = \"\", define = yes;",
            0x2000 - STACK
        ),
    ];
    memory.extend(WRAM_AREAS.iter().map(|a| {
        format!(
            "{}: start = ${:06X}, size = ${:04X}, type = rw, file = \"\";",
            a.name, a.start, a.size
        )
    }));
    let mut segments = vec![
        "ZEROPAGE: load = ZP,   type = zp;".to_string(),
        "BSS:      load = RAM,  type = bss;".to_string(),
    ];
    for area in WRAM_AREAS {
        for segment in area.segments {
            segments.push(format!(
                "{:<9} load = {}, type = bss{};",
                format!("{segment}:"),
                area.name,
                if area.define { ", define = yes" } else { "" }
            ));
        }
    }
    segments.extend([
        "CODE:    load = ROM,  type = ro;".to_string(),
        "TABLES:   load = ROM,  type = ro;".to_string(),
        "HEADER:   load = HEAD, type = ro;".to_string(),
        "VECTORS:  load = VECT, type = ro;".to_string(),
        // The hand-written code that lives outside bank 0.
        format!(
            "FAR:      load = {}, type = ro, align = $8000;",
            segment_of(1)
        ),
        format!("FAR2:     load = {}, type = ro;", segment_of(FAR2.bank)),
        format!("FAR3:     load = {}, type = ro;", segment_of(FAR3.bank)),
        format!("FAR4:     load = {FAR4_AREA}, type = ro;"),
    ]);
    segments.extend(code.loose.iter().map(|l| {
        let align = match l.segment.align {
            0 | 1 => String::new(),
            n => format!(", align = ${n:X}"),
        };
        format!("{}: load = {}, type = ro{align};", l.segment.name, l.area)
    }));
    let data = if code.whole_ff {
        slots_beside_a_whole_ff()
    } else {
        slots()
    };
    let area = |name: String, start: usize, size: usize| {
        format!("{name}: start = ${start:06X}, size = ${size:X}, fill = yes;")
    };
    let mut gap = 0;
    // Walking the file in steps of half a bank, which is the finest grain
    // anything in it has.
    let mut offset = 0;
    while offset < ROM_SIZE {
        if offset == 0x008000 {
            // Bank 0: the code and the tables, and the header and the
            // vectors at the end, where the console looks for them.
            memory.push("ROM:  start = $008000, size = $7FC0, fill = yes;".to_string());
            memory.push("HEAD: start = $00FFC0, size = $0020, fill = yes;".to_string());
            memory.push("VECT: start = $00FFE0, size = $0020, fill = yes;".to_string());
            offset += HALF;
            continue;
        }
        if let Some(code) = [FAR2, FAR3]
            .iter()
            .find(|c| Some(offset) == file_offset(c.address()))
        {
            memory.push(area(segment_of(code.bank), code.address(), code.size));
            offset += code.size;
            continue;
        }
        if Some(offset) == file_offset(FAR4.address()) && code.whole_ff {
            let size = BANK_SIZE - TOP_GUARD;
            memory.push(area(FAR4_AREA.to_string(), FAR4.address(), size));
            // The guard is still file: zeros no segment loads.
            memory.push(area("GUARD".to_string(), FAR4.address() + size, TOP_GUARD));
            offset += BANK_SIZE;
            continue;
        }
        if Some(offset) == file_offset(FAR4.address()) {
            memory.push(area(FAR4_AREA.to_string(), FAR4.address(), FAR4.size));
            offset += FAR4.size;
            continue;
        }
        if offset == 0x018000 {
            memory.push(area(segment_of(1), 0x018000, HALF));
            offset += HALF;
            continue;
        }
        let slot = data
            .iter()
            .find(|s| file_offset(s.address()) == Some(offset));
        match slot {
            Some(slot) => {
                memory.push(area(segment_of(slot.bank), slot.address(), slot.size));
                segments.push(format!(
                    "{0}: load = {0}, type = ro, align = $8000, optional = yes;",
                    segment_of(slot.bank)
                ));
                offset += slot.size;
            }
            None => {
                // The copies of banks 0 and 1, which the assembler writes
                // after linking, and what the cartridge has but the data
                // cannot use. The start is the file offset: nothing is
                // linked there.
                memory.push(area(format!("NODATA{gap}"), offset, HALF));
                gap += 1;
                offset += HALF;
            }
        }
    }
    let indent = |v: Vec<String>| {
        v.into_iter()
            .map(|l| format!("    {l}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "# Generated by advocate build: the ROM's memory map.\n\
         MEMORY {{\n{}\n}}\nSEGMENTS {{\n{}\n}}\n",
        indent(memory),
        indent(segments)
    )
}
