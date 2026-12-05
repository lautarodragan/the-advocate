//! That every way the emission writes a block's bytes is one
//! [`incbin::binary`] takes whole.
//!
//! `binary` takes only the literal lines `    .byte $XX,$XX,…`: four
//! spaces, uppercase hex, nothing else on the line. Another spelling of the
//! same bytes —`$0a`, `$0A, $0B`, a comment after them— assembles to the
//! same ROM and stays text, so `ca65` is slow on it again and nothing says
//! so: no ROM, golden or `.inc` comparison of a refactor of the writer sees
//! it. This is what sees it.

use cartridge::incbin::{binary, SHORT};
use rm2k_snes_mapdata::asm::{aligned, block, msu_block, msu_only_block, unplaced, Inc};

/// Longer than [`SHORT`], which stays text on purpose, and over more than
/// one line.
fn data() -> Vec<u8> {
    (0..40u8).map(|b| b.wrapping_mul(37)).collect()
}

/// That `text` keeps no `.byte` line, and its bytes are `data`'s.
fn taken_whole(writer: &str, text: &str) {
    let data = data();
    assert!(data.len() > SHORT);
    let (out, bytes) = binary(text, "x.bin", Vec::new());
    assert!(
        !out.contains(".byte"),
        "{writer}: a line of its bytes stays text:\n{out}"
    );
    assert_eq!(bytes, data, "{writer}");
}

#[test]
fn every_block_writer_s_bytes_go_to_the_binary() {
    let data = data();
    taken_whole("block", &block("a", &data));
    taken_whole("msu_block", &msu_block("a", &data, true));
    taken_whole("msu_only_block", &msu_only_block("a", &data));
    taken_whole("aligned", &aligned("a", &data, 256));
    taken_whole("unplaced", &unplaced("a", &data));
    let mut inc = Inc::new(String::new());
    inc.block("a", &data);
    taken_whole("Inc::block", &inc.into_text());
    let mut inc = Inc::new(String::new());
    inc.msu_block("a", &data, false);
    taken_whole("Inc::msu_block", &inc.into_text());
    let mut inc = Inc::new(String::new());
    inc.msu_only_block("a", &data);
    taken_whole("Inc::msu_only_block", &inc.into_text());
}
