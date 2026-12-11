//! `advocate build-id`: which build a `.sfc`, a save or an emulator's
//! savestate comes from, so a report is matched to its commits without
//! asking. What the id is and where the ROM keeps it is `build_id` in
//! rm2k-snes-mapdata; the runtime's side, `build_id.s`.
//!
//! * **A ROM** carries it after [`MAGIC`], once.
//! * **A save** —the `.srm` an emulator leaves, the cartridge's SRAM— in
//!   each slot's header, at [`SAVE_AT`]: the build that wrote that slot.
//! * **A savestate** carries the console's WRAM, where the ROM copies the
//!   id at boot after the same [`MAGIC`], followed by the id of the build
//!   that wrote the save it loaded, if it loaded one. Each emulator lays
//!   out and compresses its own: this looks in the file as it is, then in
//!   every gzip or zlib stream it finds in it —Mednafen and snes9x gzip
//!   their states, Mesen2 and RetroArch use zlib—.

use std::io::Read;

use cartridge::build_id::BuildId;
use clap::{Arg, ArgMatches, Command};
use rm2k_snes_mapdata::build_id::{of_slot, BYTES, MAGIC, SAVE_SLOTS, SAVE_STRIDE};

pub fn command() -> Command {
    Command::new("build-id")
        .about("Says which build a .sfc, a save (.srm) or an emulator's savestate comes from: the tools' commit and the game's, with a + if their tree had uncommitted changes")
        .arg(
            Arg::new("files")
                .value_name("FILE")
                .num_args(1..)
                .required(true)
                .help("a ROM, a save or a savestate; which one is told by what is inside"),
        )
}

pub fn run(matches: &ArgMatches) -> Result<(), String> {
    let mut found_none = Vec::new();
    for file in matches.get_many::<String>("files").into_iter().flatten() {
        let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
        let said = describe(&bytes);
        if said.is_empty() {
            found_none.push(file.clone());
            println!("{file}: no build id in it");
        }
        for line in said {
            println!("{file}: {line}");
        }
    }
    if found_none.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "no build id in {}: a ROM, save or savestate from before builds carried one \
             (2026-12-11), or not one of ours",
            found_none.join(", ")
        ))
    }
}

/// What `bytes` say about their build, a line each: the ids after
/// [`MAGIC`] in the file as it is, or else in the streams compressed
/// inside it, or else a save's slots.
pub fn describe(bytes: &[u8]) -> Vec<String> {
    let mut out = said(&[bytes.to_vec()]);
    if out.is_empty() {
        out = said(&inflated(bytes));
    }
    // A save has no magic of ours before its id: it is told by its size
    // and its slots, and only if nothing else was found.
    if out.is_empty() {
        out = slots(bytes);
    }
    out
}

/// A line per different id after [`MAGIC`] in `streams`.
fn said(streams: &[Vec<u8>]) -> Vec<String> {
    let mut out = Vec::new();
    for stream in streams {
        for (rom, save) in after_magic(stream) {
            let line = match save {
                Some(save) if save != rom => {
                    format!("build {rom}, playing a save written by build {save}")
                }
                _ => format!("build {rom}"),
            };
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

/// Each id after [`MAGIC`] in `bytes`, and the one after it if there is
/// one: in WRAM, the save's.
fn after_magic(bytes: &[u8]) -> Vec<(BuildId, Option<BuildId>)> {
    let magic = MAGIC.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(k) = find(&bytes[at..], magic) {
        let start = at + k + magic.len();
        if let Some(rom) = BuildId::from_bytes(&bytes[start..]) {
            let save = bytes.get(start + BYTES..).and_then(BuildId::from_bytes);
            out.push((rom, save));
        }
        at = start;
    }
    out
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// A save's slots: each one's id, or that it has none. Only a file the
/// size of the cartridge's SRAM, and only if some slot holds a save whose
/// CRC adds up —[`of_slot`]—.
fn slots(bytes: &[u8]) -> Vec<String> {
    if bytes.len() != SAVE_SLOTS * SAVE_STRIDE {
        return Vec::new();
    }
    let said: Vec<Option<BuildId>> = (0..SAVE_SLOTS)
        .map(|k| of_slot(&bytes[k * SAVE_STRIDE..(k + 1) * SAVE_STRIDE]))
        .collect();
    if said.iter().all(Option::is_none) {
        return Vec::new();
    }
    said.into_iter()
        .enumerate()
        .map(|(k, id)| match id {
            Some(id) => format!("slot {}: saved by build {id}", k + 1),
            None => format!(
                "slot {}: empty, or saved by a build from before 2026-12-11",
                k + 1
            ),
        })
        .collect()
}

/// Every gzip and zlib stream in `bytes` that inflates, inflated. A zlib
/// stream is told only by its two first bytes, so most candidates are
/// not one and fail at once.
fn inflated(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for k in 0..bytes.len().saturating_sub(2) {
        let (a, b) = (bytes[k], bytes[k + 1]);
        let mut data = Vec::new();
        let read = if a == 0x1F && b == 0x8B {
            flate2::read::MultiGzDecoder::new(&bytes[k..])
                .read_to_end(&mut data)
                .is_ok()
        } else if a & 0x0F == 8 && (u16::from(a) << 8 | u16::from(b)) % 31 == 0 {
            flate2::read::ZlibDecoder::new(&bytes[k..])
                .read_to_end(&mut data)
                .is_ok()
        } else {
            false
        };
        if read && !data.is_empty() {
            out.push(data);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn id(tools: &str, game: &str) -> BuildId {
        BuildId::new(tools, game).unwrap()
    }

    /// What the ROM carries, and the WRAM: the magic, the ROM's id and, in
    /// the WRAM, the save's.
    fn record(rom: &BuildId, save: Option<&BuildId>) -> Vec<u8> {
        let mut out = MAGIC.as_bytes().to_vec();
        out.extend(rom.bytes());
        out.extend(save.map_or([0; BYTES], BuildId::bytes));
        out
    }

    #[test]
    fn a_rom_says_its_id() {
        let mut rom = vec![0xEA; 4096];
        rom.splice(
            1000..1000,
            MAGIC.bytes().chain(id("8efe7300+", "5dabb80b").bytes()),
        );
        assert_eq!(describe(&rom), ["build 8efe 7300+ / 5dab b80b"]);
    }

    #[test]
    fn a_save_says_each_slot_s() {
        use rm2k_snes_mapdata::build_id::{
            save_crc, SAVE_AT, SAVE_CRC_AT, SAVE_DATA_AT, SAVE_LENGTH_AT,
        };
        // snes9x's empty SRAM is all `U`, which would read as an id.
        let mut srm = vec![0x55; SAVE_SLOTS * SAVE_STRIDE];
        let slot = &mut srm[SAVE_STRIDE..2 * SAVE_STRIDE];
        slot[SAVE_AT..SAVE_AT + BYTES].copy_from_slice(&id("01234567", "89abcdef+").bytes());
        let length = 300;
        slot[SAVE_LENGTH_AT..SAVE_LENGTH_AT + 2].copy_from_slice(&(length as u16).to_le_bytes());
        let crc = save_crc(&slot[SAVE_DATA_AT..SAVE_DATA_AT + length]);
        slot[SAVE_CRC_AT..SAVE_CRC_AT + 2].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(
            describe(&srm),
            [
                "slot 1: empty, or saved by a build from before 2026-12-11",
                "slot 2: saved by build 0123 4567 / 89ab cdef+",
                "slot 3: empty, or saved by a build from before 2026-12-11",
                "slot 4: empty, or saved by a build from before 2026-12-11",
            ]
        );
    }

    /// A savestate's WRAM, gzipped whole as Mednafen's, and zlib inside a
    /// header as Mesen2's: the ROM's id and the save's, which is said only
    /// when it is another build's.
    #[test]
    fn a_savestate_says_the_rom_s_and_the_save_s() {
        let rom = id("8efe7300", "5dabb80b");
        let other = id("11111111", "22222222+");
        let mut wram = vec![0x55; 0x20000];
        wram.splice(0x1F000..0x1F000, record(&rom, Some(&other)));
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&wram).unwrap();
        assert_eq!(
            describe(&gz.finish().unwrap()),
            ["build 8efe 7300 / 5dab b80b, playing a save written by build 1111 1111 / 2222 2222+"]
        );
        let mut wram = vec![0x55; 0x20000];
        wram.splice(0x100..0x100, record(&rom, None));
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&wram).unwrap();
        let mut state = b"MSS\x01header".to_vec();
        state.extend(z.finish().unwrap());
        assert_eq!(describe(&state), ["build 8efe 7300 / 5dab b80b"]);
    }

    #[test]
    fn a_file_without_one_says_nothing() {
        assert!(describe(&[0x55; 70000]).is_empty());
        assert!(describe(&vec![0; SAVE_SLOTS * SAVE_STRIDE]).is_empty());
    }
}
