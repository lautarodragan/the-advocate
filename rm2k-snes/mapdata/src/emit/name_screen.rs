//! The name screen: its windows, its cursors and its keyboard, as
//! `rm2k-snes-screens` answered them —`name_screen.rs` there—, for the
//! runtime's `name_screen.s`. A cartridge whose game names no actor with an
//! `EnterHeroName` carries nothing of it, only the zero that says so.

use crate::asm::Inc;
use crate::fail::{Bad, Result};
use crate::snes::{cgram_bytes, pack_tile, words_le};
use rm2k_snes_screens::answer::Answer;
use rm2k_snes_screens::layout::{
    ITEM_BORDER_MAP, NM_COLUMNS, NM_DONE_PLACES, NM_KEYS_ROW, NM_KEY_COLS, NM_LETTERS, NM_NAME_DX,
    NM_NAME_ROW, NM_NAME_X, NM_ROWS, NM_VRAM,
};

/// How many bytes a typed name takes in the runtime's `TYPED_NAMES`: its
/// length and its twelve letters, and three more so that its place is four
/// shifts.
pub const TYPED_BYTES: usize = 16;

/// The text numbers of the names the player types, past the cartridge's
/// `texts`: each actor has one per length a name can have, all of them over
/// the same letters in RAM, so whatever writes a text by its number —its
/// address and its length, in four tables— writes a typed name without
/// knowing. As those four tables' entries: the address, and the length.
/// [`TYPED_BYTES`] each, so the runtime adds a name's place in the RAM and its
/// length; no name has the last three's.
pub fn typed_texts(typed: usize) -> Vec<(String, usize)> {
    (0..typed)
        .flat_map(|place| {
            let letters = format!("(TYPED_NAMES + {})", place * TYPED_BYTES + 1);
            (0..TYPED_BYTES).map(move |n| (letters.clone(), n.min(NM_LETTERS)))
        })
        .collect()
}

/// The section: `typed` is how many actors the player names.
pub fn section(out: &mut Inc, screens: &Answer, typed: usize) -> Result<()> {
    out.push_str("\n; --- the name screen: see name_screen.s ---\n");
    out.line("; How many actors the player names: 0, and there is no screen.");
    out.constant("NAME_SCREEN", typed);
    out.constant("TYPED_BYTES", TYPED_BYTES);
    let Some(screen) = &screens.name_screen else {
        if typed > 0 {
            return Err(Bad::new(
                "the screens drew no name screen and the game opens it",
            ));
        }
        return Ok(());
    };
    for (name, value) in [
        ("NM_LETTERS", NM_LETTERS),
        ("NM_COLUMNS", NM_COLUMNS),
        ("NM_ROWS", NM_ROWS),
        ("NM_KEYS_ROW", NM_KEYS_ROW),
        ("NM_NAME_ROW", NM_NAME_ROW),
        ("NM_NAME_X", NM_NAME_X),
        ("NM_NAME_DX", NM_NAME_DX),
        ("NM_VRAM", NM_VRAM),
        ("NM_MAP", ITEM_BORDER_MAP),
        ("NM_TILES", screen.tiles.len()),
        ("NM_COLORS", screen.colors.len()),
        ("NM_DONE_PLACES", NM_DONE_PLACES),
        ("NM_DONE_COL", screen.done_col),
        ("NM_DONE_N", screen.done.len()),
    ] {
        out.constant(name, value);
    }
    let words = |v: &[u16]| words_le(v.iter().map(|&w| w.into()));
    out.push_str(".segment \"RODATA\"\n");
    let packed: Vec<u8> = screen.tiles.iter().flat_map(|t| pack_tile(t, 8)).collect();
    out.block("nm_tiles", &packed);
    out.block("nm_cgram", &cgram_bytes(&screen.colors));
    // The tilemap and the cursors' cells in one block, one bank byte for
    // both: painting a cursor copies its cells from the second, and erasing
    // it, from the first.
    let map = words(&screen.map);
    out.constant("NM_PATCHES_OFS", map.len());
    out.block("nm_map", &[map, words(&screen.patches)].concat());
    // Per cursor: its first cell, a word; the bytes it takes on a row; and
    // where its cells start among the patches, in bytes.
    out.words(
        "nm_bars",
        screen
            .bars
            .iter()
            .flat_map(|b| [b.cell, 2 * b.width, 2 * b.patch]),
    );
    out.bytes("nm_keys", screen.keys.iter().copied());
    out.bytes("nm_done", screen.done.bytes());
    out.bytes("nm_key_cols", NM_KEY_COLS.iter().copied());
    Ok(())
}
