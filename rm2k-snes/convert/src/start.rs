//! **Where a new game starts when the cartridge boots on the debug map**:
//! the `start` that map may bring in its JSON.
//!
//! The debug map is the only map a port adds to its game: a map of its
//! `data/` numbered from [`FIRST_NEW_MAP`] on, with its node in the dump's
//! tree like any other (see `new_maps` in `rm2k-snes-cartridge`, which
//! takes it as the debug map). Its JSON may carry a `start`, a field of
//! ours and not RM2k's, which Ditto reads the map without: the party's map
//! and cell, where "New Game" lands while the map is in the cartridge, as
//! RM2k's editor does when the start position is moved, instead of a page
//! that teleports there. Since 2026-12-02 (the task
//! `a-project-with-a-debug-map-needs-no-cases`).
//!
//! Until 2026-12-12 this was `fork.rs`, which also read what a port
//! changed in its game from `patches/manual/` —maps and common events over
//! the dump's, ChipSets added to its database— and handed every stage a
//! dump with them in place; a port edits its `data/` itself since then (the
//! task `the-ports-edit-data-instead-of-patching-it`).

use crate::fail::{io, Result, Stop};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The first number of a map the game does not have. RM2k numbers maps up
/// to 9999, and no game we know of goes near a thousand. The same rule as
/// `FIRST_NEW_MAP` in `rm2k-snes-cartridge`.
pub const FIRST_NEW_MAP: i32 = 1000;

/// The map number of a `MapNNNN` stem, or None.
fn map_number(stem: &str) -> Option<i32> {
    let digits = stem.strip_prefix("Map")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn read_json(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path).map_err(|e| io(path, e))?;
    serde_json::from_str(&text).map_err(|e| Stop::new(format!("{}: {e}", path.display())))
}

/// `{map: start}` of the dump's maps from [`FIRST_NEW_MAP`] on that bring a
/// `start`, each checked: see [`start_of`].
pub fn starts(dump: &ditto::dump::Dump) -> Result<BTreeMap<i32, Value>> {
    let mut found = BTreeMap::new();
    for path in dump.map_files()? {
        let entry = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(map_id) = entry.strip_suffix(".json").and_then(map_number) else {
            continue;
        };
        if map_id < FIRST_NEW_MAP {
            continue;
        }
        if let Some(start) = read_json(&path)?.get("start") {
            found.insert(map_id, start_of(&entry, map_id, start)?);
        }
    }
    Ok(found)
}

/// A map's `start`, checked: **where a new game starts when the cartridge
/// boots on that map**, RM2k's start position —the party's map and cell in
/// the tree, `RPG_RT.lmt`—, which the converter writes over the game's in
/// the dump it hands every stage: see [`with_start`]. Only the party's
/// three fields, in the tree's own names: the vehicles stay where the game
/// puts them. And on this map, as the map's id is this.
fn start_of(entry: &str, map_id: i32, start: &Value) -> Result<Value> {
    const PARTY: [&str; 3] = ["party_map_id", "party_x", "party_y"];
    let party_only = start.as_object().is_some_and(|o| {
        o.len() == PARTY.len() && PARTY.iter().all(|k| o.get(*k).is_some_and(Value::is_i64))
    });
    if !party_only {
        crate::stop!(
            "{entry}: `start` is the party's start in the tree's shape, \
             {{\"party_map_id\": {map_id}, \"party_x\": X, \"party_y\": Y}}, and nothing else"
        );
    }
    if start["party_map_id"].as_i64() != Some(map_id as i64) {
        crate::stop!(
            "{entry}: its `start` is on map {}, and a map can only start the game on itself",
            start["party_map_id"]
        );
    }
    Ok(start.clone())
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
pub fn with_start(dump: &Path, start: Option<&Value>, into: &Path) -> Result<PathBuf> {
    let Some(start) = start else {
        return Ok(dump.to_path_buf());
    };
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
    game.with_changes(&[], Some(&whole), &aside)?;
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
