//! Which build a cartridge is: the commit of the tools it was built with and
//! the commit of the game's project, each with a `+` when its tree had
//! uncommitted changes in what goes into the ROM.
//!
//! taro's, 2026-12-11: testing several builds of one game they were never
//! sure which one the emulator had open, and the commits were only in the
//! README beside the build, which says nothing of the `.sfc`, the `.srm` or
//! the savestate a report travels with. So the ROM carries the id, copies
//! it to WRAM at boot —every emulator's savestate has it—, writes it in
//! each save's header, and the debug screen shows it: `build_id.s` in the
//! runtime.
//!
//! **Who fills each half is not this crate's**: it takes them as they come
//! and only checks they can be written —see [`BuildId::new`]—. Nothing in
//! it is a date or a host: two builds of the same commits are the same ROM
//! byte for byte.
//!
//! The layout below is the one contract between the runtime and whoever
//! reads an id back —`advocate build-id`—: the emission publishes it as
//! equates, and `build_id.s` and `save_game.s` assert their own against
//! them.

use serde::{Deserialize, Serialize};

/// A half's characters: eight of the commit and the mark. A shorter half
/// is padded with spaces.
pub const HALF: usize = 9;
/// The id, the tools' half and then the game's.
pub const BYTES: usize = 2 * HALF;
/// What comes before the id in the ROM and in WRAM, so a reader finds it
/// in a savestate, whose layout is each emulator's.
pub const MAGIC: &str = "BUILD:";
/// The runtime's label of the ROM's copy, [`MAGIC`] and the id, whose span
/// the linker's `.dbg` gives: what `advocate compare` leaves out when it
/// compares two builds —`build_id.s`—.
pub const ROM_LABEL: &str = "build_rom";
/// A half nobody gave.
pub const UNKNOWN: &str = "unknown";
/// The mark of a tree with uncommitted changes.
pub const DIRTY: char = '+';
/// What the debug screen writes between the two halves. The request gave
/// a `·` as an example, which the screen's font does not draw: the
/// console's letters are ASCII, and the Latin-1 ones each game's names'.
pub const SEPARATOR: &str = " / ";
/// A commit's characters, which the screen writes in two groups of four.
pub const COMMIT: usize = 8;
/// The most characters [`BuildId::shown`] writes: each half's and the space
/// between its groups, and [`SEPARATOR`]. What the debug screen's cache
/// keeps room for, whatever the id —see `emit/debug_screen.rs`—.
pub const SHOWN_MAX: usize = 2 * (HALF + 1) + SEPARATOR.len();

/// Where a save's header carries the id of the build that wrote it, from
/// its slot's start —the runtime's `SRAM_BUILD`—, and the slots: `SRAM_*`
/// in save_game.s.
pub const SAVE_AT: usize = 0x0A;
pub const SAVE_STRIDE: usize = 0x2000;
pub const SAVE_SLOTS: usize = 4;
/// And what tells a slot with a save from one with garbage —snes9x fills
/// the SRAM with `U`, which reads as an id—: the CRC-16 of its data, a
/// word at [`SAVE_CRC_AT`], over as many bytes as the word at
/// [`SAVE_LENGTH_AT`] says, from [`SAVE_DATA_AT`]. See [`save_crc`].
pub const SAVE_CRC_AT: usize = 4;
pub const SAVE_LENGTH_AT: usize = 6;
pub const SAVE_DATA_AT: usize = SAVE_AT + BYTES;

/// The CRC-16 a save's header carries of its data: the CCITT one, from
/// `$FFFF`, the bits from the top —`save_checksum` in save_game.s—.
pub fn save_crc(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// The id of the build that wrote `slot`, the bytes of one of a save's
/// slots from its start, if it holds a save whose CRC adds up.
pub fn of_slot(slot: &[u8]) -> Option<BuildId> {
    let word = |at: usize| Some(u16::from_le_bytes([*slot.get(at)?, *slot.get(at + 1)?]));
    let length = word(SAVE_LENGTH_AT)? as usize;
    let data = slot.get(SAVE_DATA_AT..SAVE_DATA_AT + length)?;
    if length == 0 || save_crc(data) != word(SAVE_CRC_AT)? {
        return None;
    }
    BuildId::from_bytes(&slot[SAVE_AT..])
}

/// The two halves, each without its padding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildId {
    pub tools: String,
    pub game: String,
}

impl Default for BuildId {
    fn default() -> BuildId {
        BuildId {
            tools: UNKNOWN.into(),
            game: UNKNOWN.into(),
        }
    }
}

impl BuildId {
    /// The id of `tools` and `game`, if both can be written: one to
    /// [`HALF`] characters each, letters, digits, `+`, `-`, `.` and `_`.
    /// No space —the padding is spaces, and the screen writes a half up to
    /// its first— and no quote, which would end the assembler's string.
    pub fn new(tools: &str, game: &str) -> Result<BuildId, String> {
        for (which, half) in [("the tools'", tools), ("the game's", game)] {
            if half.is_empty() || half.len() > HALF {
                return Err(format!(
                    "{which} half of the build id, {half:?}, has to be 1 to {HALF} characters"
                ));
            }
            if let Some(c) = half
                .chars()
                .find(|c| !(c.is_ascii_alphanumeric() || "+-._".contains(*c)))
            {
                return Err(format!(
                    "{which} half of the build id, {half:?}, has a {c:?}: only letters, digits \
                     and + - . _ go"
                ));
            }
        }
        Ok(BuildId {
            tools: tools.into(),
            game: game.into(),
        })
    }

    /// As the ROM, the WRAM and the save carry it: each half padded to
    /// [`HALF`] with spaces.
    pub fn bytes(&self) -> [u8; BYTES] {
        let mut out = [b' '; BYTES];
        out[..self.tools.len()].copy_from_slice(self.tools.as_bytes());
        out[HALF..HALF + self.game.len()].copy_from_slice(self.game.as_bytes());
        out
    }

    /// The id in `bytes`, if they are one: what [`BuildId::bytes`] writes.
    pub fn from_bytes(bytes: &[u8]) -> Option<BuildId> {
        let bytes = bytes.get(..BYTES)?;
        let half = |b: &[u8]| {
            let text = std::str::from_utf8(b).ok()?;
            let trimmed = text.trim_end_matches(' ');
            Some(trimmed.to_string())
        };
        BuildId::new(&half(&bytes[..HALF])?, &half(&bytes[HALF..])?).ok()
    }

    /// The two halves with a space between them, as one line of a
    /// cartridge's stamp.
    pub fn text(&self) -> String {
        format!("{} {}", self.tools, self.game)
    }

    /// As the debug screen writes it, and as a person reads it: each half
    /// that is a commit —eight hex digits— in two groups of four, so two
    /// builds are told apart at a glance (taro's, 2026-12-11), and
    /// [`SEPARATOR`] between the halves: `8efe 7300+ / 5dab b80b`. A half
    /// that is not a commit, as it is. `dbg_build_rows` in the runtime
    /// writes the same, letter by letter.
    pub fn shown(&self) -> String {
        format!("{}{SEPARATOR}{}", grouped(&self.tools), grouped(&self.game))
    }
}

/// A half as [`BuildId::shown`] writes it.
fn grouped(half: &str) -> String {
    let commit = half.len() >= COMMIT && half.bytes().take(COMMIT).all(is_hex);
    if commit {
        format!("{} {}", &half[..COMMIT / 2], &half[COMMIT / 2..])
    } else {
        half.to_string()
    }
}

/// A commit's digit as git writes it, in lower case: the runtime's test.
fn is_hex(b: u8) -> bool {
    b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
}

impl std::fmt::Display for BuildId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.shown())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commit_shows_in_two_groups_of_four_and_anything_else_as_it_is() {
        let id = |t: &str, g: &str| BuildId::new(t, g).unwrap().shown();
        assert_eq!(id("8efe7300+", "5dabb80b"), "8efe 7300+ / 5dab b80b");
        assert_eq!(id("unknown", "5dabb80b"), "unknown / 5dab b80b");
        // Upper case is not git's, and a ninth digit is not a mark.
        assert_eq!(id("8EFE7300", "v1.2"), "8EFE7300 / v1.2");
        assert_eq!(id("8efe73001", "a"), "8efe 73001 / a");
        // The longest it gets: what the debug screen keeps room for.
        assert_eq!(id("8efe73001", "5dabb80b+").len(), SHOWN_MAX);
        assert!(id("abcdefghi", "jklmnopqr").len() < SHOWN_MAX);
    }

    #[test]
    fn an_id_goes_and_comes_back_as_its_bytes() {
        let id = BuildId::new("8efe7300+", "5dabb80b").unwrap();
        assert_eq!(&id.bytes(), b"8efe7300+5dabb80b ");
        assert_eq!(BuildId::from_bytes(&id.bytes()), Some(id.clone()));
        assert_eq!(id.text(), "8efe7300+ 5dabb80b");
        let unknown = BuildId::default();
        assert_eq!(&unknown.bytes(), b"unknown  unknown  ");
        assert_eq!(BuildId::from_bytes(&unknown.bytes()), Some(unknown));
    }

    /// The CCITT CRC-16 from `$FFFF`, of "123456789": its check value.
    #[test]
    fn the_save_s_crc_is_the_ccitt_one() {
        assert_eq!(save_crc(b"123456789"), 0x29B1);
    }

    #[test]
    fn a_half_that_cannot_be_written_is_refused() {
        for (tools, game) in [
            ("", "a"),
            ("a", "0123456789"),
            ("a b", "c"),
            ("a\"", "c"),
            ("a", "ñ"),
        ] {
            assert!(BuildId::new(tools, game).is_err(), "{tools:?} {game:?}");
        }
    }

    #[test]
    fn what_is_not_an_id_is_not_read_as_one() {
        assert_eq!(BuildId::from_bytes(&[0; BYTES]), None);
        assert_eq!(BuildId::from_bytes(b"8efe7300+"), None);
        assert_eq!(BuildId::from_bytes(b"         5dabb80b "), None);
    }
}
