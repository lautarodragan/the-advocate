//! The generated files' literal data, as bytes for `ca65` to `.incbin`.
//!
//! The converter and the music write every data block as text, sixteen
//! `$xx` to a `.byte` line, and `ca65` spent most of a big game's assembly
//! parsing them: in Vampires Dawn, on 2026-12-04, 33.5 MB of those lines
//! for 7.3 MB of bytes, some 33 s of its 43 s. The same bytes through an
//! `.incbin` take it a tenth of a second. So before packing, [`extract`]
//! turns each run of those lines into one `.incbin` of a file beside the
//! generated one, with where its bytes start there and how many they are.
//! **Nothing in the ROM moves**: the same bytes at the same place.
//!
//! It is done here, on each generated file as the assembling is given it,
//! and not by whoever writes the data: a block travels as text through
//! the converter's domains —shared by its text, carried in lists and
//! joined—, and the music writes its own, so where a block's bytes would
//! start in a binary is only known once the file is whole.
//!
//! Each `.incbin` carries its start and its count, so the bank packing
//! counts a piece and splits it between banks from the line alone, and
//! opens the file only for what goes to the `.msu`: see [`crate::banks`].
//! And `ca65`'s object in the cache is keyed by the files they include:
//! see `object_key` in [`crate::assemble`].

use std::fmt::Write;
use std::path::Path;

use crate::text::{code, first_word};

/// An `.incbin` line: the file, and the range of it the line includes.
///
/// Only with its start and its count, which is how [`binary`] writes
/// them: so a piece is counted and split from the line alone, without
/// opening the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incbin {
    pub file: String,
    pub start: usize,
    pub count: usize,
}

impl Incbin {
    pub fn line(&self) -> String {
        format!(
            "    .incbin \"{}\", {}, {}",
            self.file, self.start, self.count
        )
    }
}

/// The [`Incbin`] of a line that is one.
pub fn parse(line: &str) -> Result<Incbin, String> {
    let bad = || {
        format!(
            "an `.incbin` without its file, its start and its count: {:?}",
            line.trim()
        )
    };
    let (first, rest) = first_word(code(line));
    if first != ".incbin" {
        return Err(bad());
    }
    let rest = rest.ok_or_else(bad)?.strip_prefix('"').ok_or_else(bad)?;
    let (file, rest) = rest.split_once('"').ok_or_else(bad)?;
    let numbers: Vec<&str> = rest.split(',').map(str::trim).collect();
    let [empty, start, count] = numbers[..] else {
        return Err(bad());
    };
    if !empty.is_empty() || file.is_empty() {
        return Err(bad());
    }
    Ok(Incbin {
        file: file.to_string(),
        start: start.parse().map_err(|_| bad())?,
        count: count.parse().map_err(|_| bad())?,
    })
}

/// The files the `.incbin`s written in `text` name, each once, in the
/// order they first appear.
pub fn names(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in text.lines() {
        if !line.trim_start().starts_with(".incbin") {
            continue;
        }
        if let Ok(incbin) = parse(line) {
            if !found.contains(&incbin.file) {
                found.push(incbin.file);
            }
        }
    }
    found
}

/// Turns the literal data of the generated file at `path` into `.incbin`s
/// of `<its name>.bin`, beside it —`mapdata.inc` into `mapdata.bin`—, and
/// rewrites both. Says whether it changed anything.
///
/// **A file it has nothing to take from is left as it is**, date
/// included: `ca65` writes each file's date into the debug info, so a
/// build that rewrote it would give the next one's `.dbg` another, and
/// running it twice changes nothing. The same with the `.bin`. And if the
/// file already includes its `.bin` —someone wrote lines after it was
/// taken from—, what is taken now goes after what was.
pub fn extract(path: &Path) -> Result<bool, String> {
    let fail = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let text = std::fs::read_to_string(path).map_err(|e| fail(path, e))?;
    let binary_path = path.with_extension("bin");
    let name = binary_path
        .file_name()
        .ok_or_else(|| format!("{} has no name", path.display()))?
        .to_string_lossy()
        .into_owned();
    let before = if names(&text).contains(&name) {
        std::fs::read(&binary_path).map_err(|e| fail(&binary_path, e))?
    } else {
        Vec::new()
    };
    let (out, data) = binary(&text, &name, before.clone());
    if data.len() == before.len() {
        return Ok(false);
    }
    std::fs::write(&binary_path, &data).map_err(|e| fail(&binary_path, e))?;
    std::fs::write(path, out).map_err(|e| fail(path, e))?;
    Ok(true)
}

/// `text` with every run of literal lines —`    .byte $xx,$xx,…`, sixteen
/// or fewer, nothing else on the line, the way the converter and the music
/// write their data— turned into one `.incbin` of `file`, and `data` with
/// the bytes of those runs after what it had.
///
/// The label stays on its own line above its `.incbin`, which is what the
/// file said of the block before: its name. What is not a literal byte
/// —a pointer the linker resolves, a decimal, a line with a comment— stays
/// text, and so does **a run of up to [`SHORT`] bytes**: see there.
pub fn binary(text: &str, file: &str, mut data: Vec<u8>) -> (String, Vec<u8>) {
    let mut out = String::with_capacity(text.len() / 4);
    // The run being read: where it starts in `text` and in `data`, and
    // where its last line ends in `text`.
    let mut run: Option<(usize, usize, usize)> = None;
    let flush = |out: &mut String, data: &mut Vec<u8>, run: &mut Option<(usize, usize, usize)>| {
        let Some((from, start, to)) = run.take() else {
            return;
        };
        let lines = &text[from..to];
        if data.len() - start <= SHORT {
            data.truncate(start);
            out.push_str(lines);
            return;
        }
        let _ = write!(
            out,
            "    .incbin \"{file}\", {start}, {}",
            data.len() - start
        );
        if lines.ends_with('\n') {
            out.push('\n');
        }
    };
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let (from, to) = (at, at + line.len());
        at = to;
        let before = data.len();
        if literal_bytes(line.strip_suffix('\n').unwrap_or(line), &mut data) {
            let (from, start, _) = run.unwrap_or((from, before, to));
            run = Some((from, start, to));
            continue;
        }
        flush(&mut out, &mut data, &mut run);
        out.push_str(line);
    }
    flush(&mut out, &mut data, &mut run);
    (out, data)
}

/// The longest run of literal bytes [`binary`] leaves as text.
///
/// `ca65` gives an `.incbin`'s span in the `.dbg` no type, where a
/// `.byte`'s says it is data, and Mesen2 takes a span of up to four bytes
/// with no type for an instruction —`BuildCdlData` in its
/// `DbgImporter.cs`—: a one-byte table under an `.incbin` would show in its
/// debugger as code. Longer ones it takes for data, as before. And they
/// are a few dozen lines in a game, which cost `ca65` nothing.
pub const SHORT: usize = 4;

/// Appends to `data` the bytes of a literal line, exactly as the converter
/// and the music write them, and says whether it was one; if not, `data`
/// is left as it was. Anything else —a decimal, a blank, a comment, a
/// symbol, a lowercase digit— is not, and stays text.
fn literal_bytes(line: &str, data: &mut Vec<u8>) -> bool {
    let Some(operands) = line.strip_prefix("    .byte $") else {
        return false;
    };
    let before = data.len();
    let hex = |c: Option<&u8>| match c {
        Some(c @ b'0'..=b'9') => Some(c - b'0'),
        Some(c @ b'A'..=b'F') => Some(c - b'A' + 10),
        _ => None,
    };
    // `XX`, then `,$XX` as many times as there are.
    let bytes = operands.as_bytes();
    let mut k = 0;
    while let (Some(high), Some(low)) = (hex(bytes.get(k)), hex(bytes.get(k + 1))) {
        data.push(high << 4 | low);
        k += 2;
        if k == bytes.len() {
            return true;
        }
        if bytes.get(k..k + 2) != Some(b",$") {
            break;
        }
        k += 2;
    }
    data.truncate(before);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sixteen to a line, as the converter writes a block.
    fn block(label: &str, data: &[u8]) -> String {
        let mut out = format!(".block {}\n{label}:", data.len());
        for line in data.chunks(16) {
            let hex: Vec<String> = line.iter().map(|b| format!("${b:02X}")).collect();
            out += &format!("\n    .byte {}", hex.join(","));
        }
        out
    }

    #[test]
    fn the_literal_runs_go_to_the_binary_and_the_rest_stays() {
        let data: Vec<u8> = (0..18).collect();
        let text = format!(
            "X = 1\n{}\n{}\n    .byte 1, 2\n    .byte $FF ; a comment\n{}\n{}",
            block("a", &data),
            block("b", &[0xAB, 0xCD, 0xEF, 0x01, 0x23]),
            block("c", &[]),
            block("d", &[0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF]),
        );
        let (out, bytes) = binary(&text, "x.bin", Vec::new());
        assert_eq!(
            out,
            "X = 1\n.block 18\na:\n    .incbin \"x.bin\", 0, 18\n.block 5\nb:\n    .incbin \
             \"x.bin\", 18, 5\n    .byte 1, 2\n    .byte $FF ; a comment\n.block 0\nc:\n\
             .block 6\nd:\n    .incbin \"x.bin\", 23, 6"
        );
        let mut expected = data;
        expected.extend([
            0xAB, 0xCD, 0xEF, 0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF,
        ]);
        assert_eq!(bytes, expected);
        for line in out.lines().filter(|l| l.contains(".incbin")) {
            let incbin = parse(line).unwrap();
            assert_eq!(incbin.line(), line);
        }
    }

    /// Up to [`SHORT`] bytes, a run is left as it was written, and takes
    /// nothing in the binary.
    #[test]
    fn a_short_run_stays_text() {
        let text = format!(
            "{}\n{}\n{}\n",
            block("a", &[1, 2, 3, 4]),
            block("b", &[5, 6, 7, 8, 9]),
            block("c", &[0xFF])
        );
        let (out, bytes) = binary(&text, "x.bin", vec![7]);
        assert_eq!(
            out,
            ".block 4\na:\n    .byte $01,$02,$03,$04\n.block 5\nb:\n    .incbin \"x.bin\", 1, \
             5\n.block 1\nc:\n    .byte $FF\n"
        );
        assert_eq!(bytes, [7, 5, 6, 7, 8, 9], "after what the binary had");
    }

    #[test]
    fn a_line_that_is_almost_literal_stays_text() {
        for line in [
            "    .byte $00000",
            "    .byte $0A,$0B,",
            "    .byte $0a,$0b,$0c,$0d,$0e",
            "    .byte $0A, $0B, $0C, $0D, $0E",
            "    .byte $0A,$0B,$0C,$0D,$0E ",
            "    .byte $0A,$0B,$0C,$0D,$0EF",
            "  .byte $0A,$0B,$0C,$0D,$0E",
            "    .byte $0A,$0B,$0C,$0D,<(x)",
        ] {
            let text = format!("{line}\n");
            assert_eq!(
                binary(&text, "x.bin", Vec::new()),
                (text.clone(), Vec::new()),
                "{line:?}"
            );
        }
    }

    #[test]
    fn an_incbin_line_is_read_back_whole_or_refused() {
        assert_eq!(
            parse("    .incbin \"a, b.bin\", 7, 2  ; a comment"),
            Ok(Incbin {
                file: "a, b.bin".into(),
                start: 7,
                count: 2
            })
        );
        for line in [
            "    .incbin \"mapdata.bin\"",
            "    .incbin \"mapdata.bin\", 4",
            "    .incbin \"mapdata.bin\", 4, x",
            "    .incbin mapdata.bin, 4, 2",
            "    .incbin \"\", 4, 2",
        ] {
            let error = parse(line).unwrap_err();
            assert!(
                error.contains("its start and its count"),
                "{line:?}: {error}"
            );
        }
    }

    #[test]
    fn names_are_each_file_once() {
        let text = "    .incbin \"a.bin\", 0, 5\n    .incbin \"b.bin\", 0, 5\n\
                    ; .incbin \"c.bin\", 0, 5\n    .incbin \"a.bin\", 5, 5\n";
        assert_eq!(names(text), ["a.bin", "b.bin"]);
    }
}
