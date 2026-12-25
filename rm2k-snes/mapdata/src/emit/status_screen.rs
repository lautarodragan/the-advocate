//! The status and the order screens, as `rm2k-snes-screens` answered them
//! —`status.rs` there— and the runtime's `status_screen.s` and
//! `order_screen.s` read them. A cartridge whose pause menu opens neither
//! gets the two flags that say so, and nothing else.

use super::{db_text, plain, ScreenGlyphs, Texts};
use crate::asm::Inc;
use crate::fail::{Bad, Result};
use crate::snes::{cgram_bytes, pack_tile, words_le};
use rm2k_snes_screens::answer::Answer;
use rm2k_snes_screens::cells::{COLS, ROWS};
use rm2k_snes_screens::status::{Says, Windows};
use std::collections::BTreeMap;

/// A command the pause menu does not have: no row's.
pub const NO_COMMAND: i64 = 0xFF;

/// The numbers of the status and the order commands, after RPG Maker
/// 2000's five, and the custom menus' first, after them.
pub struct Numbers {
    pub status: Option<i64>,
    pub order: Option<i64>,
    pub custom: i64,
}

impl Numbers {
    pub fn of(screens: &Answer, five: i64) -> Numbers {
        let mut custom = five;
        let mut next = |on: bool| {
            on.then(|| {
                custom += 1;
                custom - 1
            })
        };
        let status = next(screens.status_screen.is_some());
        let order = next(screens.order_screen.is_some());
        Numbers {
            status,
            order,
            custom,
        }
    }
}

/// The two screens' texts in the cartridge's text block, by index.
#[derive(Default)]
pub struct Indices {
    labels: Vec<i64>,
    titles: BTreeMap<i64, i64>,
    classes: BTreeMap<i64, i64>,
    confirm: i64,
    redo: i64,
}

/// Adds them, after every other text: the ones before keep their numbers.
/// `params` and `slots` are the equipment screen's, which the status screen
/// says again.
pub(super) fn texts(
    texts: &mut Texts,
    shown: &ScreenGlyphs,
    screens: &Answer,
    params: &[i64],
    slots: &[i64],
) -> Indices {
    let mut out = Indices::default();
    if let Some(status) = &screens.status_screen {
        for label in &status.labels {
            out.labels.push(match &label.says {
                Says::Text(text) => texts.add(&db_text(shown, text)),
                Says::Param(k) => params[*k],
                Says::Slot(k) => slots[*k],
            });
        }
        for (own, into) in [
            (&status.titles, &mut out.titles),
            (&status.classes, &mut out.classes),
        ] {
            // The same text once: a class is several actors'.
            let mut seen: BTreeMap<&str, i64> = BTreeMap::new();
            for (&actor, text) in own.iter().filter(|(_, t)| !t.is_empty()) {
                let k = *seen
                    .entry(text)
                    .or_insert_with(|| texts.add(&plain(shown, text)));
                into.insert(actor.into(), k);
            }
        }
    }
    if let Some(order) = &screens.order_screen {
        out.confirm = texts.add(&db_text(shown, &order.confirm));
        out.redo = texts.add(&db_text(shown, &order.redo));
    }
    out
}

/// A screen's windows, and the record `ms_open` in the runtime uploads them
/// by: the address and the bytes of the colours, the tiles and the tilemap.
fn windows(out: &mut Inc, name: &str, made: &Windows) {
    let map = words_le(made.map.iter().map(|&w| w.into()));
    let tiles: Vec<u8> = made.tiles.iter().flat_map(|t| pack_tile(t, 8)).collect();
    let colors = cgram_bytes(&made.colors);
    out.block(format!("{name}_layout"), &map);
    out.block(format!("{name}_tiles"), &tiles);
    out.block(format!("{name}_cgram"), &colors);
    out.declare(format!("{name}_record"), 3 * 5);
    for (part, bytes) in [
        ("cgram", colors.len()),
        ("tiles", tiles.len()),
        ("layout", 2 * ROWS * COLS),
    ] {
        out.far(&format!("{name}_{part}"));
        out.line(&format!("    .word {bytes}"));
    }
}

/// The section: `n_actors` is how many the tables by actor have.
pub fn section(
    out: &mut Inc,
    screens: &Answer,
    numbers: &Numbers,
    texts: &Indices,
    n_actors: i64,
) -> Result<()> {
    out.push_str("\n; --- the status and the order screens: see status_screen.s ---\n");
    out.constant("STATUS_SCREEN", i64::from(screens.status_screen.is_some()));
    out.constant("ORDER_SCREEN", i64::from(screens.order_screen.is_some()));
    out.constant("MENU_STATUS", numbers.status.unwrap_or(NO_COMMAND));
    out.constant("MENU_ORDER", numbers.order.unwrap_or(NO_COMMAND));
    if let Some(status) = &screens.status_screen {
        for (name, value) in &status.places {
            out.constant(name, value);
        }
        out.constant("ST_HAS_CLASS", i64::from(status.class));
        out.constant("ST_LABELS_N", status.labels.len());
        out.push_str(".segment \"RODATA\"\n");
        windows(out, "st", &status.windows);
        // Each label: where, in how many cells, and its text.
        out.declare("st_labels", 5 * status.labels.len());
        for (label, text) in status.labels.iter().zip(&texts.labels) {
            let at = label.row * 2 * COLS + 2 * label.col;
            out.line(&format!(
                "    .word {at}\n    .byte {}\n    .word {text}",
                label.cells
            ));
        }
        out.words("st_inks_cgram", status.low.iter().chain(&status.fallen));
        let by_actor = |of: &BTreeMap<i64, i64>| -> Vec<i64> {
            (0..n_actors)
                .map(|a| of.get(&a).copied().unwrap_or(0xFFFF))
                .collect()
        };
        out.words("st_title_txt", by_actor(&texts.titles));
        if status.class {
            out.words("st_class_txt", by_actor(&texts.classes));
        }
    }
    if let Some(order) = &screens.order_screen {
        for (name, value) in &order.places {
            out.constant(name, value);
        }
        out.constant("OR_TXT_CONFIRM", texts.confirm);
        out.constant("OR_TXT_REDO", texts.redo);
        out.push_str(".segment \"RODATA\"\n");
        windows(out, "or", &order.windows);
        // Each cursor: its first row in the tilemap, in words, how many
        // bytes its rows are, and where they are after the arrangement.
        let mut at = ROWS * COLS;
        let mut words = Vec::new();
        for &(row, rows) in &order.bars {
            words.extend([row * COLS, 2 * rows * COLS, 2 * at]);
            at += rows * COLS;
        }
        if at != order.windows.map.len() {
            return Err(Bad::new(
                "the order screen's cursors are not the rows after its tilemap",
            ));
        }
        out.words("or_bars", words);
    }
    Ok(())
}
