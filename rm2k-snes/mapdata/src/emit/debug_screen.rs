//! The debug screen: what `rm2k-snes-screens` answered of it, as the
//! runtime's `debug_screen.s` reads it. A cartridge without it gets only
//! `DEBUG_SCREEN = 0`, an equate, so its ROM is the same byte for byte as
//! before the screen existed.
//!
//! **Its bulk travels only in the `.msu`**, since 2026-11-16 —taro's: the
//! screen is for testing, which they do with the `.msu`, and it is not
//! needed to enjoy the game—: the font, the names, the windows, and since
//! 2026-11-28 each range's letters again, together, so that a step reads
//! them with one seek —see `block` in rm2k-snes-screens—. Each goes
//! as a `.msu_only` piece, which the packing sends to the `.msu` in any
//! cartridge, and the ROM keeps the code, the geometry, the letters'
//! advances and reaches and a table of where each page of names is. Without
//! the MSU-1 START does not open the screen: see `debug_screen.s`.

use crate::asm::Inc;
use crate::build_id::{BuildId, SHOWN_MAX};
use crate::fail::{Bad, Result};
use crate::json::by_key;
use crate::snes::{cgram_bytes, pack_tile, words_le};
use rm2k_snes_screens::answer::DebugScreen;
use rm2k_snes_screens::debug_screen::{
    row_block, BUILD_LABEL, HERO_LABEL, MAP_LABEL, SAVE_LABEL, STATE_ACTIONS, STATE_COUNTS,
    STATE_LABELS, STATE_SWITCHES,
};

/// How many bytes the windows' tilemap takes: 32 by 28 words.
const SCREEN_MAP_BYTES: usize = 32 * 28 * 2;
/// And a bar: two cell rows of it.
const BAR_BYTES: usize = 2 * 32 * 2;
/// A precomposed letter's bytes, in each phase: 13 rows of two columns'
/// ink and glyph words. The runtime's `FONT_PRE_CHAR`, of the game's font.
const FONT_PRE_CHAR: usize = 13 * 8;

fn words(v: &[u16]) -> Vec<u8> {
    words_le(v.iter().map(|&w| w.into()))
}

/// The section: `debug` is the screens stage's `debug_screen`, none if the
/// cartridge does not carry it, and `build` the id its state's page shows.
pub fn section(out: &mut Inc, debug: Option<&DebugScreen>, build: &BuildId) -> Result<()> {
    out.push_str("\n; --- the debug screen: see debug_screen.s ---\n");
    let Some(debug) = debug else {
        out.push_str("DEBUG_SCREEN = 0\n");
        return Ok(());
    };
    out.push_str("DEBUG_SCREEN = 1\n");
    // The build's row, which the state's page writes from blocks like the
    // rest of the page: its id's letters that the state's block lacks,
    // which the screens stage does not know, go in a block of their own
    // —see `row_block`—, the last piece of the `.msu`, which the screen
    // reads after the state's. **Nothing else may depend on the id**: not
    // the cache, which keeps room for the most letters any id can show,
    // nor where anything else lands in the `.msu`, nor its signature,
    // which leaves the tail out —`.msu_last`, see `pack_with_msu` in
    // rm2k-snes-cartridge—. So two builds of one program differ only in
    // the id's bytes and that tail, which `advocate compare` leaves out:
    // taro's, 2026-12-12. Appended to the state's block, as until then,
    // the id's letters moved the rest.
    let shown = build.shown();
    let (id_block, n) =
        row_block(debug, &format!("{BUILD_LABEL}{shown}")).map_err(|e| Bad::new(e.to_string()))?;
    if n > SHOWN_MAX {
        return Err(Bad::new(format!(
            "the build id {shown:?} composes {n} letters the debug screen's state block \
             lacks, and its cache keeps room for {SHOWN_MAX}"
        )));
    }
    let mut geometry = debug.geometry.clone();
    let block_max = geometry["DBG_BLOCK_MAX"]
        .as_u64()
        .ok_or_else(|| Bad::new("the debug screen's geometry has no DBG_BLOCK_MAX"))?;
    geometry["DBG_BLOCK_MAX"] = (block_max + SHOWN_MAX as u64).into();
    let geometry = geometry
        .as_object()
        .ok_or_else(|| Bad::new("the debug screen's geometry is not an object"))?;
    for (name, value) in by_key(geometry) {
        let n = value
            .as_i64()
            .ok_or_else(|| Bad::new(format!("the debug screen's {name} is not a number")))?;
        out.push_str(&format!("{name} = {n}\n"));
    }
    let (border_tiles, border_colors) = (&debug.tiles, &debug.colors);
    out.constant("DBG_BORDER_TILES", border_tiles.len());
    out.constant("DBG_BORDER_COLORS", border_colors.len());
    // The state's page's names, which debug_switches.s writes.
    for (k, name) in STATE_SWITCHES.iter().chain(&STATE_COUNTS).enumerate() {
        out.push_str(&format!(".define DBG_STATE_NAME_{k} \"{name}\"\n"));
    }
    // And its actions, in the ranges' window under its word.
    for (k, name) in STATE_ACTIONS.iter().enumerate() {
        out.push_str(&format!(".define DBG_ACTION_NAME_{k} \"{name}\"\n"));
    }
    // And the labels of its last two rows, the map the hero is on and the
    // cell.
    out.push_str(&format!(".define DBG_MAP_LABEL \"{MAP_LABEL}\"\n"));
    out.push_str(&format!(".define DBG_HERO_LABEL \"{HERO_LABEL}\"\n"));
    // And of the two above it, the build's and the save's.
    out.push_str(&format!(".define DBG_BUILD_LABEL \"{BUILD_LABEL}\"\n"));
    out.push_str(&format!(".define DBG_SAVE_LABEL \"{SAVE_LABEL}\"\n"));
    // And the words the ranges' window shows for it: see [`STATE_LABELS`].
    for (k, label) in STATE_LABELS.iter().enumerate() {
        out.push_str(&format!(".define DBG_STATE_LABEL_{k} \"{label}\"\n"));
    }
    out.constant("DBG_STATE_LABELS", STATE_LABELS.len());
    out.constant("DBG_STATE_SWITCHES", STATE_SWITCHES.len());
    out.constant("DBG_STATE_COUNTS", STATE_COUNTS.len());
    out.constant("DBG_STATE_NAMES", STATE_SWITCHES.len() + STATE_COUNTS.len());
    out.constant("DBG_STATE_ACTIONS", STATE_ACTIONS.len());
    out.push_str(".segment \"RODATA\"\n");
    // A piece per page: its names —their table and their strings—, which
    // the screen loads into WRAM when the page changes, and its ranges'
    // blocks, which it reads when the range changes; and in the ROM, where
    // each one is: its unit in the `.msu`'s region.
    let mut units = Vec::new();
    for (k, page) in debug.pages.iter().enumerate() {
        out.msu_only_block(format!("dbg_page{k}"), page);
        units.push(format!(".loword(dbg_page{k})"));
    }
    out.declare("dbg_pages", 2 * units.len());
    for line in units.chunks(8) {
        out.push_str(&format!("    .word {}\n", line.join(", ")));
    }
    // And the state's page's block: the letters its names compose.
    out.msu_only_block("dbg_state_block", &debug.state);
    // And the build's id's, last: see above.
    out.msu_last_block("dbg_id_block", &id_block);
    // And under them the map the hero is on: each map's name and letters,
    // a piece the page reads when it shows. Its label goes above.
    out.msu_only_block("dbg_maps", &debug.maps);
    let layout = words(&debug.layout);
    if layout.len() != SCREEN_MAP_BYTES {
        return Err(Bad::new(format!(
            "the debug screen's tilemap is {} bytes and a tilemap {SCREEN_MAP_BYTES}",
            layout.len()
        )));
    }
    // The windows' tilemap and its bars, one piece the screen loads into WRAM
    // when it opens, the tilemap first: `DBG_FRAME_BYTES`.
    // The bars: the ranges' ten, then the list's, two cell rows each.
    let mut bars = Vec::new();
    for bar in &debug.bars {
        let data = words(bar);
        if data.len() != BAR_BYTES {
            return Err(Bad::new(format!(
                "a debug screen bar is {} bytes and two cell rows {BAR_BYTES}",
                data.len()
            )));
        }
        bars.extend(data);
    }
    let frame: Vec<u8> = layout.iter().chain(&bars).copied().collect();
    out.constant("DBG_FRAME_BYTES", frame.len());
    out.constant("DBG_BARS_AT", layout.len());
    out.msu_only_block("dbg_frame", &frame);
    // The windows' tiles —at 2bpp: BG2's in mode 5, the 512-wide mode the
    // screen runs in— and their colours behind them, one piece the screen
    // reads into WRAM and uploads when it opens.
    let mut border: Vec<u8> = border_tiles.iter().flat_map(|t| pack_tile(t, 2)).collect();
    border.extend(cgram_bytes(border_colors));
    out.msu_only_block("dbg_border", &border);
    // Its font, which only the text layer's 512-wide mode reads: how far
    // each letter moves the line and how far it paints, and its glyphs
    // precomposed, colour-free, a table per phase —what `font_advance`,
    // `font_reach` and `font_pre0` to `font_pre7` are of the game's font—,
    // which the text layer paints with the screens' ink, `SCR_INK_*`.
    let font = &debug.font;
    out.block("dbg_font_advance", &font.advances);
    out.block("dbg_font_reach", &font.reach);
    let phases = &font.prerender;
    if phases.len() != 8 {
        return Err(Bad::new(format!(
            "the debug screen's font has {} phases and a cell eight",
            phases.len()
        )));
    }
    // The precomposed glyphs, a piece per phase, which the screen reads a
    // letter at a time into its cache in WRAM: `DBG_GLYPHS` letters each.
    let mut glyphs = None;
    for (phase, data) in phases.iter().enumerate() {
        if data.len() % FONT_PRE_CHAR != 0
            || glyphs.is_some_and(|g| g != data.len() / FONT_PRE_CHAR)
        {
            return Err(Bad::new(format!(
                "the debug screen's phase {phase} is {} bytes, not a letter's {FONT_PRE_CHAR} \
                 times as many letters as the others",
                data.len()
            )));
        }
        glyphs = Some(data.len() / FONT_PRE_CHAR);
        out.msu_only_block(format!("dbg_pre{phase}"), data);
    }
    out.constant("DBG_GLYPHS", glyphs.unwrap_or(0));
    Ok(())
}
