//! **Where a new game starts when the cartridge boots on the debug map**:
//! `[debug] start` in the project file, written over the tree's start
//! position in a dump of the cartridge's own.
//!
//! The debug map is the only map a port adds to its game: a map of its
//! `data/` numbered from 1000 on, with its node in the dump's tree like any
//! other (see `new_maps` in `rm2k-snes-cartridge`, which takes it as the
//! debug map and checks that `[debug] start` names it). While it is in the
//! cartridge, "New Game" lands at that cell, as RM2k's editor does when the
//! start position is moved, instead of a page that teleports there. Since
//! 2026-12-02 (the task `a-project-with-a-debug-map-needs-no-cases`); until
//! 2026-12-13 the cell was a `start` in the debug map's JSON, a field RM2k's
//! files have no place for (the task
//! `the-debug-map-s-start-does-not-go-through-rpg-maker`).
//!
//! Until 2026-12-12 this was `fork.rs`, which also read what a port
//! changed in its game from `patches/manual/` —maps and common events over
//! the dump's, ChipSets added to its database— and handed every stage a
//! dump with them in place; a port edits its `data/` itself since then (the
//! task `the-ports-edit-data-instead-of-patching-it`).

use crate::fail::Result;
use rm2k_project::start::Start;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// `start` in the tree's own names, `RPG_RT.lmt`'s party fields: what
/// [`with_start`] writes over the tree's, and what names its dump.
fn tree_fields(start: &Start) -> Value {
    json!({"party_map_id": start.map, "party_x": start.x, "party_y": start.y})
}

/// The dump at `dump` with `start` as the tree's start position, as a
/// directory of its own below `into`, named by the dump's tree and the
/// start. The rest of it is the dump's, through symbolic links, so a map or
/// a database file is never copied and never goes stale. Made once per
/// content, and by a rename, so two cartridges converted at once find the
/// same one or make it twice and keep one. `dump` itself without a start.
///
/// Every stage that asks where a new game starts —Wally, for the hero's
/// cell; the reach of [`crate::reach`]— reads it from the tree, so this is
/// the one place that changes it.
pub fn with_start(dump: &Path, start: Option<&Start>, into: &Path) -> Result<PathBuf> {
    let Some(start) = start else {
        return Ok(dump.to_path_buf());
    };
    let start = tree_fields(start);
    let game = ditto::dump::Dump::open(dump)?;
    let commons: Value = game.section("commonevents")?;
    let mut whole = game.tree_json()?;
    // The common events go into the name as they did when this dump also
    // carried a port's own, so that the name stays the one it had.
    let parts: Vec<Vec<u8>> = vec![
        commons.to_string().into_bytes(),
        b"start".to_vec(),
        whole.to_string().into_bytes(),
        start.to_string().into_bytes(),
    ];
    let Some(theirs) = whole.get_mut("start").and_then(Value::as_object_mut) else {
        crate::stop!("{}: its tree has no `start`", dump.display());
    };
    for (field, value) in start.as_object().into_iter().flatten() {
        theirs.insert(field.clone(), value.clone());
    }
    let key = rm2k_project::cache::key(&parts);
    let target = into.join(format!("dump-{}", &key[..16]));
    if target.is_dir() {
        return Ok(target);
    }
    // Of this call alone: the cartridges convert in threads of one process.
    let aside = rm2k_project::cache::aside(&target);
    let _ = std::fs::remove_dir_all(&aside);
    game.with_changes(&[], Some(&whole), &[], &aside)?;
    if std::fs::rename(&aside, &target).is_err() {
        let _ = std::fs::remove_dir_all(&aside);
        if !target.is_dir() {
            crate::stop!(
                "{}: could not make the dump with the debug map's start",
                target.display()
            );
        }
    }
    Ok(target)
}
