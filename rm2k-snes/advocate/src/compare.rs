//! `advocate compare`: whether two ROMs are the same program, past the
//! build's id they carry.
//!
//! A mechanical change —a rename, a reformat, a move— is shown harmless by
//! building before and after it and comparing the ROMs byte for byte. Since
//! every ROM carries the commits it was built from —`build_id.s` in the
//! runtime, `build_id` in rm2k-snes-mapdata—, two commits' ROMs always
//! differ there, and in the header's checksum and its complement, which add
//! those bytes up. So this compares everything else, byte for byte:
//!
//! * **Where the id lands is the linker's word, not a search**: each side's
//!   `.dbg`, the one `ld65` leaves beside the ROM, gives the span of
//!   [`ROM_LABEL`] —its address and its size— and the segment's offset in
//!   the file. Each side's own, so a ROM whose id moved is compared at its
//!   own place, and said to have moved. A span that does not start with
//!   [`MAGIC`] is a `.dbg` of another build, and refused.
//! * **What is copied is left out in its copies too**: a span in a bank the
//!   assembler copies —[`MIRRORS`]— is masked in both places, and the
//!   checksum and its complement in both copies of the header.
//! * **The `.msu` beside each ROM, if there is one, is compared up to its
//!   region's tail**, where its `.dbg` says it starts —`MSU_SPILL_AT` and
//!   `MSU_SPILL_TAIL`, which the packing emits—: the tail is the one part
//!   of it that is the id's, the debug screen's letters of the id —below—.
//!
//! taro's, 2026-12-11, choosing this over fixing the id for a build: it
//! compares two ROMs already built —a delivery, an old build kept— and
//! changes nothing in how one is built. And it is a subcommand of
//! `advocate`, not a recipe of the-advocate's `justfile`, because the
//! comparisons that need it most run from a port's checkout, which reaches
//! the tools through the PATH and never names the-advocate's path; and
//! because the `.dbg` already has its reader here, `cartridge::dbg`.
//!
//! **What the id changes elsewhere is the debug screen's**: a cartridge
//! with the screen carries the id's letter-phases its state's block lacks,
//! in a block of their own —`row_block` in rm2k-snes-screens—. Two ids of
//! different letters make it of different sizes, so it goes last in the
//! `.msu`, in the region's tail, which the region's signature does not
//! cover, and the screen's cache keeps room for the most letters any id
//! shows: nothing else moves with it. taro's, 2026-12-12, in
//! `a-debug-screen-cartridge-moves-with-the-build-s-id` in the tasks;
//! until then the letters went after the state's block's own, moving what
//! followed it in the `.msu`, the addresses the ROM keeps there, the
//! `.msu`'s signature and the cache's layout, and such a pair compared
//! only built with the same `[rom] fixed_build_id` on both sides. A
//! `.dbg` without `MSU_SPILL_TAIL` is a build from before: its `.msu` is
//! compared whole, and a debug screen's difference says why it may be.

use std::ops::Range;
use std::path::{Path, PathBuf};

use cartridge::assemble::{CHECKSUM, COMPLEMENT};
use cartridge::banks::{MIRRORS, SPILL_SHIFT, SPILL_TAIL};
use cartridge::dbg::{self, number};
use clap::{Arg, ArgMatches, Command};
use rm2k_snes_mapdata::build_id::{BuildId, MAGIC, ROM_LABEL};

/// How many runs of different bytes are told one by one; the rest are
/// counted.
const RUNS_TOLD: usize = 20;
/// How many bytes of each side a run shows.
const BYTES_SHOWN: usize = 8;
/// The runtime's equate that says the cartridge carries the debug screen,
/// whose `.msu` changes with the id's letters: see the module's docs.
const DEBUG_SCREEN: &str = "DEBUG_SCREEN";
/// The packing's equate of where the `.msu`'s region starts, in units: see
/// `pack_with_msu` in rm2k-snes-cartridge.
const SPILL_AT: &str = "MSU_SPILL_AT";

pub fn command() -> Command {
    Command::new("compare")
        .about("Compares two ROMs byte for byte but for the build's id each carries and the header's checksum, which change with every commit: where the id lands each ROM's .dbg says, the one ld65 leaves beside it. For showing a mechanical change harmless")
        .arg(Arg::new("a").value_name("A.sfc").required(true).help("a ROM, with its .dbg beside it as A.sfc.dbg, and its .msu as A.msu if it has one, which is compared up to the tail of its region, the debug screen's letters of the id"))
        .arg(Arg::new("b").value_name("B.sfc").required(true).help("the other, with its own .dbg and .msu"))
}

pub fn run(matches: &ArgMatches) -> Result<(), String> {
    let path = |name: &str| PathBuf::from(matches.get_one::<String>(name).expect("required"));
    let (a, b) = (Side::read(&path("a"))?, Side::read(&path("b"))?);
    let report = compare(&a, &b)?;
    println!("{}", report.text);
    if report.equal {
        Ok(())
    } else {
        Err(format!(
            "{} and {} differ past the build's id",
            a.path.display(),
            b.path.display()
        ))
    }
}

/// A ROM and what its `.dbg` says about it.
struct Side {
    path: PathBuf,
    rom: Vec<u8>,
    /// Where the ROM carries [`MAGIC`] and the id, in the file.
    id: Range<usize>,
    /// The segments the linker wrote into the file: name, CPU address,
    /// file offset and size.
    segments: Vec<Segment>,
    /// The labels, by address.
    labels: Vec<(usize, String)>,
    /// Whether it carries the debug screen.
    debug_screen: bool,
    /// Where the `.msu`'s region's tail starts, in the `.msu`, if the
    /// `.dbg` says: a build from before 2026-12-12 does not.
    tail: Option<usize>,
    /// The `.msu` beside it, if there is one.
    msu: Option<Vec<u8>>,
}

struct Segment {
    name: String,
    start: usize,
    offset: usize,
    size: usize,
}

impl Side {
    fn read(path: &Path) -> Result<Side, String> {
        let rom = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let dbg_path = {
            let mut s = path.as_os_str().to_os_string();
            s.push(".dbg");
            PathBuf::from(s)
        };
        let text = std::fs::read_to_string(&dbg_path).map_err(|e| {
            format!(
                "{}: {e}; the comparison needs the .dbg ld65 left beside the ROM",
                dbg_path.display()
            )
        })?;
        let mut side =
            Side::of(path, rom, &text).map_err(|e| format!("{}: {e}", dbg_path.display()))?;
        let msu = path.with_extension("msu");
        if msu.exists() {
            side.msu = Some(std::fs::read(&msu).map_err(|e| format!("{}: {e}", msu.display()))?);
        }
        Ok(side)
    }

    fn of(path: &Path, rom: Vec<u8>, dbg_text: &str) -> Result<Side, String> {
        // Only the segments written to the file carry an `ooffs`; the
        // labels name theirs by `id`.
        let segments: Vec<(String, Segment)> = dbg::records(dbg_text, "seg")
            .into_iter()
            .filter_map(|s| {
                let segment = Segment {
                    name: s.get("name")?.clone(),
                    start: number(s.get("start")?)? as usize,
                    offset: number(s.get("ooffs")?)? as usize,
                    size: number(s.get("size")?)? as usize,
                };
                Some((s.get("id")?.clone(), segment))
            })
            .collect();
        let label = dbg::records(dbg_text, "sym")
            .into_iter()
            .find(|s| {
                s.get("name").map(String::as_str) == Some(ROM_LABEL)
                    && s.get("type").map(String::as_str) == Some("lab")
            })
            .ok_or_else(|| {
                format!(
                    "no label {ROM_LABEL}: a build from before ROMs carried their id (2026-12-11)"
                )
            })?;
        let field = |key: &str| -> Result<usize, String> {
            label
                .get(key)
                .and_then(|v| number(v))
                .map(|v| v as usize)
                .ok_or_else(|| format!("{ROM_LABEL} has no {key}"))
        };
        let (address, size) = (field("val")?, field("size")?);
        let segment = label
            .get("seg")
            .and_then(|id| segments.iter().find(|(k, _)| k == id))
            .map(|(_, segment)| segment)
            .ok_or_else(|| format!("{ROM_LABEL} is in no segment written to the ROM"))?;
        let at = address - segment.start + segment.offset;
        let id = at..at + size;
        if !rom
            .get(id.clone())
            .is_some_and(|bytes| bytes.starts_with(MAGIC.as_bytes()))
        {
            return Err(format!(
                "{ROM_LABEL} is at ${at:06X} and the ROM has no {MAGIC:?} there: the .dbg is \
                 another build's"
            ));
        }
        let mut labels: Vec<(usize, String)> = dbg::labels(dbg_text)
            .into_iter()
            .filter(|(_, v)| *v >= 0)
            .map(|(name, v)| (v as usize, name))
            .collect();
        labels.sort();
        let symbols = dbg::symbols(dbg_text);
        let tail = match (symbols.get(SPILL_AT), symbols.get(SPILL_TAIL)) {
            (Some(&at), Some(&tail)) => {
                // Absent in a build from before 2026-12-25: 256 bytes.
                let shift = symbols.get(SPILL_SHIFT).copied().unwrap_or(0);
                Some((at as usize + ((tail as usize) << shift)) * cartridge::msu::UNIT)
            }
            _ => None,
        };
        Ok(Side {
            path: path.to_path_buf(),
            rom,
            id,
            segments: segments.into_iter().map(|(_, s)| s).collect(),
            labels,
            debug_screen: symbols.get(DEBUG_SCREEN) == Some(&1),
            tail,
            msu: None,
        })
    }

    /// The id the ROM carries, as `advocate build-id` writes it.
    fn build(&self) -> String {
        BuildId::from_bytes(&self.rom[self.id.start + MAGIC.len()..])
            .map_or_else(|| "an id that does not read".into(), |id| id.to_string())
    }

    /// Where `offset` is in the program: the CPU address, its segment and
    /// the label at or before it, for a file offset. A byte in a copied
    /// bank is told at its original.
    fn place(&self, offset: usize) -> String {
        let (offset, copy) = MIRRORS
            .iter()
            .find(|(_, to, size)| (*to..to + size).contains(&offset))
            .map_or((offset, ""), |(from, to, _)| {
                (offset - to + from, " (the assembler's copy)")
            });
        let Some(seg) = self
            .segments
            .iter()
            .find(|s| (s.offset..s.offset + s.size).contains(&offset))
        else {
            return format!("in no segment{copy}");
        };
        let address = seg.start + offset - seg.offset;
        let near = self
            .labels
            .iter()
            .rev()
            .find(|(at, _)| *at <= address && *at >= seg.start)
            .map_or(String::new(), |(at, name)| match address - at {
                0 => format!(", {name}"),
                d => format!(", {name}+{d}"),
            });
        format!(
            "${:02X}:{:04X} in {}{near}{copy}",
            address >> 16,
            address & 0xFFFF,
            seg.name
        )
    }
}

/// What is left out of a ROM of `len` bytes whose id is at `id`: the id,
/// its copy if it is in a copied bank, and the checksum and its complement
/// in both headers.
fn masked(id: &Range<usize>, len: usize) -> Vec<Range<usize>> {
    let mut out = vec![id.clone()];
    for (from, to, size) in MIRRORS {
        if (from..from + size).contains(&id.start) {
            out.push(id.start - from + to..id.end - from + to);
        }
    }
    let (from, to, _) = MIRRORS[0];
    for base in [0, to - from] {
        out.push(base + CHECKSUM..base + CHECKSUM + 2);
        out.push(base + COMPLEMENT..base + COMPLEMENT + 2);
    }
    out.retain(|r| r.end <= len);
    out
}

/// The runs of bytes that differ between `a` and `b`, as long as each
/// other, outside `skip`.
fn differences(a: &[u8], b: &[u8], skip: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (k, (x, y)) in a.iter().zip(b).enumerate() {
        if x == y || skip.iter().any(|r| r.contains(&k)) {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.end == k => run.end = k + 1,
            _ => runs.push(k..k + 1),
        }
    }
    runs
}

struct Report {
    equal: bool,
    text: String,
}

fn compare(a: &Side, b: &Side) -> Result<Report, String> {
    let (na, nb) = (a.path.display(), b.path.display());
    if a.rom.len() != b.rom.len() {
        return Ok(Report {
            equal: false,
            text: format!(
                "{na} is {} bytes and {nb} {}: not the same layout",
                a.rom.len(),
                b.rom.len()
            ),
        });
    }
    let mut skip = masked(&a.id, a.rom.len());
    skip.extend(masked(&b.id, b.rom.len()));
    let runs = differences(&a.rom, &b.rom, &skip);
    let mut text = format!("{na}: build {}\n{nb}: build {}\n", a.build(), b.build());
    if a.id != b.id {
        text.push_str(&format!(
            "the id moved, from ${:06X} to ${:06X}: something before it in its bank changed\n",
            a.id.start, b.id.start
        ));
    }
    let mut equal = a.id == b.id;
    if runs.is_empty() {
        text.push_str(&format!(
            "equal byte for byte but for the id ({ROM_LABEL}, {} bytes at ${:06X}) and the \
             header's checksum\n",
            a.id.len(),
            a.id.start
        ));
    } else {
        equal = false;
        let bytes: usize = runs.iter().map(|r| r.len()).sum();
        text.push_str(&format!(
            "{bytes} bytes differ past the id and the checksum, in {} runs; where, by {na}'s \
             .dbg:\n",
            runs.len()
        ));
        let hex = |rom: &[u8], r: &Range<usize>| {
            rom[r.start..r.end.min(r.start + BYTES_SHOWN)]
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" ")
                + if r.len() > BYTES_SHOWN { " …" } else { "" }
        };
        for run in runs.iter().take(RUNS_TOLD) {
            text.push_str(&format!(
                "  ${:06X}, {} bytes, {}: {} / {}\n",
                run.start,
                run.len(),
                a.place(run.start),
                hex(&a.rom, run),
                hex(&b.rom, run)
            ));
        }
        if runs.len() > RUNS_TOLD {
            text.push_str(&format!("  and {} runs more\n", runs.len() - RUNS_TOLD));
        }
    }
    let tails = a.tail.zip(b.tail);
    let (msu, msu_equal) = compare_msu(a.msu.as_deref(), b.msu.as_deref(), tails);
    text.push_str(&msu);
    equal &= msu_equal;
    if !equal && tails.is_none() && (a.debug_screen || b.debug_screen) && a.build() != b.build() {
        text.push_str(
            "the cartridge carries the debug screen and its .dbg does not say where the \
             .msu's tail starts: a build from before 2026-12-12, whose screen's block in the \
             .msu held the id's letters after its own. Two ids of different letters grew it \
             differently, which moved the screen's cache in WRAM, what follows the block in \
             the .msu, the addresses the ROM keeps there and the .msu's signature. Build both \
             sides with the same [rom] fixed_build_id to compare it\n",
        );
    }
    Ok(Report {
        equal,
        text: text.trim_end().to_string(),
    })
}

/// What the two `.msu` say, and whether they are equal: byte for byte,
/// up to the tail of their region if both `.dbg` say where it starts
/// —`tails`, A's and B's—, and whole if not. Neither is nothing to say.
fn compare_msu(
    a: Option<&[u8]>,
    b: Option<&[u8]>,
    tails: Option<(usize, usize)>,
) -> (String, bool) {
    let (a, b) = match (a, b) {
        (None, None) => return (String::new(), true),
        (Some(_), None) => return ("only A has a .msu beside it\n".into(), false),
        (None, Some(_)) => return ("only B has a .msu beside it\n".into(), false),
        (Some(a), Some(b)) => (a, b),
    };
    if a == b {
        return ("the .msu equal byte for byte\n".into(), true);
    }
    // Up to the tail, each side's; a tail past the end is a `.msu` of
    // another build.
    let (a_cut, b_cut, said) = match tails {
        Some((ta, tb)) if ta <= a.len() && tb <= b.len() => {
            if ta != tb {
                return (
                    format!(
                        "the .msu's tail moved, from ${ta:06X} to ${tb:06X}: something before \
                         it changed\n"
                    ),
                    false,
                );
            }
            (
                &a[..ta],
                &b[..tb],
                format!(
                    " up to its tail at ${ta:06X}, the debug screen's letters of the id, \
                     which is left out"
                ),
            )
        }
        Some(_) => {
            return (
                "the .msu's tail is past its end: a .msu of another build\n".into(),
                false,
            )
        }
        None => (a, b, String::new()),
    };
    if a_cut == b_cut {
        return (format!("the .msu equal byte for byte{said}\n"), true);
    }
    let first = a_cut.iter().zip(b_cut).position(|(x, y)| x != y);
    let differ = a_cut.iter().zip(b_cut).filter(|(x, y)| x != y).count();
    let mut out = format!("the .msu differ{said}: {differ} bytes");
    if let Some(k) = first {
        out.push_str(&format!(", the first at ${k:06X}"));
    }
    if a_cut.len() != b_cut.len() {
        out.push_str(&format!(
            "; A's is {} bytes and B's {}",
            a_cut.len(),
            b_cut.len()
        ));
    }
    (out + "\n", false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROM_SIZE: usize = 0x800000;
    /// Where the made-up `.dbg` links `FAR4`, as the cartridges do.
    const FAR4_AT: usize = 0x3F0000;

    /// A ROM with the id at `FAR4`'s `at`, its checksum written as the
    /// assembler writes it, and the `.dbg` that says so: the code bank,
    /// `FAR4` and the label, with one more label before it.
    fn build(tools: &str, game: &str, at: usize, poke: Option<(usize, u8)>) -> Side {
        build_with(tools, game, at, poke, "")
    }

    /// [`build`] with `more` at the end of its `.dbg`.
    fn build_with(
        tools: &str,
        game: &str,
        at: usize,
        poke: Option<(usize, u8)>,
        more: &str,
    ) -> Side {
        let mut rom = vec![0u8; ROM_SIZE];
        for (k, b) in rom.iter_mut().enumerate() {
            *b = (k * 7 % 251) as u8;
        }
        let (from, to, _) = MIRRORS[0];
        for base in [0, to - from] {
            rom[base + CHECKSUM..base + CHECKSUM + 2].copy_from_slice(&[0xFF, 0xFF]);
            rom[base + COMPLEMENT..base + COMPLEMENT + 2].copy_from_slice(&[0, 0]);
        }
        let id = BuildId::new(tools, game).unwrap();
        let record: Vec<u8> = MAGIC.bytes().chain(id.bytes()).collect();
        let size = record.len();
        rom[FAR4_AT + at..FAR4_AT + at + size].copy_from_slice(&record);
        if let Some((k, b)) = poke {
            rom[k] = b;
        }
        cartridge::assemble::checksum(&mut rom).unwrap();
        let dbg = format!(
            "seg\tid=0,name=\"CODE\",start=0x008000,size=0x8000,addrsize=absolute,type=ro,oname=\"x.sfc\",ooffs=32768\n\
             seg\tid=1,name=\"FARBSS\",start=0x7E2000,size=0x100,addrsize=far,type=rw\n\
             seg\tid=34,name=\"FAR4\",start=0xFF0000,size=0x8000,addrsize=absolute,type=ro,oname=\"x.sfc\",ooffs={FAR4_AT}\n\
             sym\tid=1,name=\"build_boot\",addrsize=absolute,size=40,scope=0,val=0x{:X},seg=34,type=lab\n\
             sym\tid=2,name=\"{ROM_LABEL}\",addrsize=absolute,size={size},scope=0,val=0x{:X},seg=34,type=lab\n\
             sym\tid=3,name=\"BUILD_ROM_ID\",addrsize=absolute,scope=0,val=0x{:X},seg=34,type=equ\n\
             sym\tid=4,name=\"reset\",addrsize=absolute,scope=0,val=0x8000,seg=0,type=lab\n{more}",
            0xFF0000 + at + size,
            0xFF0000 + at,
            0xFF0000 + at + MAGIC.len(),
        );
        Side::of(Path::new(&format!("{tools}.sfc")), rom, &dbg).unwrap()
    }

    #[test]
    fn two_commits_of_the_same_program_compare_equal() {
        let a = build("0123abcd", "456789ef", 0x32F0, None);
        let b = build("fedcba98+", "76543210", 0x32F0, None);
        assert_ne!(a.rom, b.rom, "the ids and the checksums differ");
        let report = compare(&a, &b).unwrap();
        assert!(report.equal, "{}", report.text);
        assert!(report.text.contains("build 0123 abcd / 4567 89ef"));
        assert!(report.text.contains("build fedc ba98+ / 7654 3210"));
    }

    #[test]
    fn a_byte_elsewhere_is_told_with_its_address() {
        let a = build("0123abcd", "456789ef", 0x32F0, None);
        let b = build("fedcba98", "76543210", 0x32F0, Some((0x8123, 0xEA)));
        let report = compare(&a, &b).unwrap();
        assert!(!report.equal);
        assert!(
            report
                .text
                .contains("$008123, 1 bytes, $00:8123 in CODE, reset+291"),
            "{}",
            report.text
        );
    }

    /// A byte that only the copy of bank 0 has —which the assembler would
    /// never write, so it is a broken copy— is told as the copy.
    #[test]
    fn a_byte_in_a_copy_is_told_at_its_original() {
        let a = build("0123abcd", "456789ef", 0x32F0, None);
        let b = build("0123abcd", "456789ef", 0x32F0, Some((0x408200, 0xEA)));
        let report = compare(&a, &b).unwrap();
        assert!(
            report
                .text
                .contains("$00:8200 in CODE, reset+512 (the assembler's copy)"),
            "{}",
            report.text
        );
    }

    #[test]
    fn an_id_that_moved_is_said() {
        let a = build("0123abcd", "456789ef", 0x32F0, None);
        let b = build("0123abcd", "456789ef", 0x32F2, None);
        let report = compare(&a, &b).unwrap();
        assert!(!report.equal);
        assert!(report
            .text
            .contains("the id moved, from $3F32F0 to $3F32F2"));
    }

    #[test]
    fn a_dbg_of_another_build_is_refused() {
        let a = build("0123abcd", "456789ef", 0x32F0, None);
        let dbg = format!(
            "seg\tid=34,name=\"FAR4\",start=0xFF0000,size=0x8000,addrsize=absolute,type=ro,oname=\"x.sfc\",ooffs={FAR4_AT}\n\
             sym\tid=2,name=\"{ROM_LABEL}\",addrsize=absolute,size=24,scope=0,val=0xFF1000,seg=34,type=lab\n"
        );
        let err = Side::of(Path::new("a.sfc"), a.rom, &dbg).err().unwrap();
        assert!(err.contains("another build's"), "{err}");
    }

    #[test]
    fn the_msu_is_compared_whole() {
        let mut a = build("0123abcd", "456789ef", 0x32F0, None);
        let mut b = build("fedcba98", "76543210", 0x32F0, None);
        a.msu = Some(vec![1, 2, 3, 4]);
        b.msu = Some(vec![1, 2, 3, 4]);
        let report = compare(&a, &b).unwrap();
        assert!(report.equal, "{}", report.text);
        assert!(report.text.ends_with("the .msu equal byte for byte"));
        b.msu = Some(vec![1, 2, 9, 4, 5]);
        let report = compare(&a, &b).unwrap();
        assert!(!report.equal);
        assert!(report
            .text
            .contains("the .msu differ: 1 bytes, the first at $000002; A's is 4 bytes and B's 5"));
        b.msu = None;
        assert!(compare(&a, &b)
            .unwrap()
            .text
            .contains("only A has a .msu beside it"));
    }

    /// Where each side's `.dbg` says the `.msu`'s region starts and its
    /// tail, in units —the packing's equates—, which in these `.msu` is at
    /// 2 units and 1 from there: byte $300.
    const TAIL: &str =
        "sym\tid=5,name=\"MSU_SPILL_AT\",addrsize=absolute,scope=0,val=0x2,type=equ\n\
         sym\tid=6,name=\"MSU_SPILL_TAIL\",addrsize=absolute,scope=0,val=0x1,type=equ\n\
         sym\tid=7,name=\"DEBUG_SCREEN\",addrsize=zeropage,scope=0,val=0x1,type=equ\n";

    /// A `.msu` of `before` bytes of 7 up to the tail, then `tail`.
    fn msu(before: usize, tail: &[u8]) -> Vec<u8> {
        let mut out = vec![7u8; before];
        out.extend(tail);
        out
    }

    /// The debug screen's letters of the id go last in the `.msu`, in its
    /// region's tail, and are its only part that changes with the id: two
    /// builds of one program whose tails differ —in their bytes and in how
    /// long they are— compare equal, and a byte before it still shows.
    #[test]
    fn the_msu_s_tail_is_left_out() {
        let mut a = build_with("0123abcd", "456789ef", 0x32F0, None, TAIL);
        let mut b = build_with("fedcba98", "76543210", 0x32F0, None, TAIL);
        assert_eq!((a.tail, a.debug_screen), (Some(0x300), true));
        a.msu = Some(msu(0x300, &[1, 0, 0x20, 0]));
        b.msu = Some(msu(0x300, &[3, 0, 0x22, 0, 0x24, 0, 0x26, 0]));
        let report = compare(&a, &b).unwrap();
        assert!(report.equal, "{}", report.text);
        assert!(
            report.text.ends_with(
                "the .msu equal byte for byte up to its tail at $000300, the debug screen's \
                 letters of the id, which is left out"
            ),
            "{}",
            report.text
        );
        let mut changed = msu(0x300, &[3, 0, 0x22, 0]);
        changed[0x2FF] = 8;
        b.msu = Some(changed);
        let report = compare(&a, &b).unwrap();
        assert!(!report.equal);
        assert!(
            report.text.contains("the .msu differ up to its tail at $000300, the debug screen's letters of the id, which is left out: 1 bytes, the first at $0002FF"),
            "{}",
            report.text
        );
        assert!(!report.text.contains("fixed_build_id"), "{}", report.text);
        // A tail somewhere else is something before it that grew.
        let mut c = build_with(
            "fedcba98",
            "76543210",
            0x32F0,
            None,
            &TAIL.replace("val=0x1,", "val=0x2,"),
        );
        c.msu = Some(msu(0x400, &[1, 0, 0x20, 0]));
        let report = compare(&a, &c).unwrap();
        assert!(!report.equal);
        assert!(
            report
                .text
                .contains("the .msu's tail moved, from $000300 to $000400"),
            "{}",
            report.text
        );
    }

    /// A build from before the id's letters went to the tail: its `.msu` is
    /// compared whole, and a debug screen's difference is said to be maybe
    /// the id, and only there.
    #[test]
    fn a_debug_screen_s_difference_says_why_it_may_be() {
        let mut a = build("0123abcd", "456789ef", 0x32F0, None);
        let mut b = build("fedcba98", "76543210", 0x32F0, None);
        a.msu = Some(vec![1, 2, 3]);
        b.msu = Some(vec![1, 2, 3, 4]);
        assert!(!compare(&a, &b).unwrap().text.contains("debug screen"));
        a.debug_screen = true;
        b.debug_screen = true;
        assert!(compare(&a, &b).unwrap().text.contains("the debug screen"));
    }

    #[test]
    fn an_id_in_a_copied_bank_is_left_out_in_both() {
        let id = 0x8100..0x8118;
        let skip = masked(&id, ROM_SIZE);
        assert!(skip.contains(&(0x408100..0x408118)));
        assert!(skip.contains(&(0x40FFDE..0x40FFE0)));
        assert!(skip.contains(&(0xFFDC..0xFFDE)));
    }
}
