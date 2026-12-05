//! `advocate export`: the way back of `import`, an exact dump written as
//! RPG Maker's own files —`RPG_RT.ldb`, `RPG_RT.lmt` and one `.lmu` per
//! map—, which is what RPG Maker 2000 and EasyRPG open. Ditto's `pack`.
//!
//! A port never needs it: its game is somebody else's and stays as it came.
//! It is for a game whose source is the dump, written by hand, like the
//! test game's `src/`: `export` makes its RM2k files, and `import` of them
//! gives the converter its dump and proves the way back, as for a port.
//!
//! **The database's lists come out contiguous and in order of id**: a
//! hand-written dump can skip ids —the test game's groups each took the
//! numbers handed out to them— and RPG_RT does not open that. Ditto writes a
//! list as it is, its count and then each entry with its id, as liblcf does
//! (`Struct<S>::WriteLcf` in `reader_struct_impl.h`), and RPG_RT 2015 stops
//! on New Game with "Invalid Common Event was specified" when a call names
//! common event 21 in a list of eight. RM2k's editor never writes a list
//! with a hole, so each hole here gets the entry the editor writes for one
//! nobody touched. It is done here and not in Ditto's `pack`, which has to
//! write back whatever a game's files hold, holes too, byte for byte.
//!
//! Until 2026-11-27 it was `ditto pack`; taro's, that day: Ditto's binary
//! goes, and the library stays. The name is from `import`'s, the usual pair.

use std::collections::BTreeMap;
use std::path::Path;

use clap::{Arg, ArgMatches, Command};
use ditto::file::Document;
use serde_json::{Map, Value};

pub fn command() -> Command {
    Command::new("export")
        .about("Writes an exact dump back as RPG Maker's .ldb, .lmt and .lmu files")
        .arg(
            Arg::new("exact").value_name("EXACT").required(true).help(
                "the exact dump: what `import` leaves in build/exact/, or one written by hand",
            ),
        )
        .arg(
            Arg::new("game")
                .value_name("GAME")
                .required(true)
                .help("the directory the files are written into; what else is in it stays"),
        )
}

pub fn run(matches: &ArgMatches) -> Result<(), String> {
    let exact = Path::new(matches.get_one::<String>("exact").expect("required"));
    let game = Path::new(matches.get_one::<String>("game").expect("required"));
    let written = ditto::dump::pack(exact, game).map_err(|e| e.to_string())?;
    let filled = contiguous(&game.join("RPG_RT.ldb"))?;
    eprintln!("{} files in {}", written.len(), game.display());
    for (list, holes) in filled {
        eprintln!("{list}: {holes} ids the dump skips, written as blank entries");
    }
    Ok(())
}

/// The editor's blank entry for the lists where it is more than the id, as
/// the exact dump writes it: what `import` reads out of every untouched
/// entry of six of the corpus's games, the same in all of them —an enemy
/// that attacks, a troop with one page, an animation of twenty empty
/// frames, an actor with the editor's starting curves—. Every other list's
/// blank entry is the id alone: no chunk, every field at liblcf's default,
/// which is what those games' editor wrote for an untouched item, skill,
/// common event, chipset, state, terrain, attribute, switch and variable.
const BLANK_ENTRIES: &str = include_str!("blank_entries.json");

/// Rewrites the database at `ldb` with its lists contiguous and in order of
/// id, if they were not; says which lists had holes, and how many.
fn contiguous(ldb: &Path) -> Result<Vec<(String, usize)>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", ldb.display());
    let bytes = std::fs::read(ldb).map_err(|e| fail(&e))?;
    let Document::Ldb { header, data } = ditto::file::read(&bytes).map_err(|e| fail(&e))? else {
        return Err(fail(&"not a database"));
    };
    let Value::Object(db) = serde_json::to_value(&data).map_err(|e| fail(&e))? else {
        return Err(fail(&"the database did not serialize as an object"));
    };
    let Some((db, filled)) = fill(db).map_err(|e| fail(&e))? else {
        return Ok(Vec::new());
    };
    let data = serde_json::from_value(Value::Object(db)).map_err(|e| fail(&e))?;
    let bytes = ditto::file::write(&Document::Ldb { header, data }).map_err(|e| fail(&e))?;
    std::fs::write(ldb, bytes).map_err(|e| fail(&e))?;
    Ok(filled)
}

/// The database, as the exact dump's JSON, with every list of entries —an
/// array of objects, each with its `id`— in order and without holes, and
/// which lists had holes and how many; `None` if every list already was.
/// The rule is the shape, as Ditto's split of the database is: a list
/// liblcf adds has its holes filled with the id alone.
#[allow(clippy::type_complexity)]
fn fill(
    db: Map<String, Value>,
) -> Result<Option<(Map<String, Value>, Vec<(String, usize)>)>, String> {
    let blanks: Map<String, Value> =
        serde_json::from_str(BLANK_ENTRIES).expect("blank_entries.json is JSON");
    let mut changed = false;
    let mut filled = Vec::new();
    let mut out = Map::new();
    for (name, value) in db {
        let Some(entries) = list_of_entries(&value) else {
            out.insert(name, value);
            continue;
        };
        let mut by_id = BTreeMap::new();
        for (id, entry) in &entries {
            if *id == 0 {
                return Err(format!("{name}: an entry with id 0; ids start at 1"));
            }
            if by_id.insert(*id, (*entry).clone()).is_some() {
                return Err(format!("{name}: two entries with id {id}"));
            }
        }
        let last = by_id.keys().next_back().copied().unwrap_or(0);
        let holes = last as usize - by_id.len();
        let in_order = by_id.keys().eq(entries.iter().map(|(id, _)| id));
        if holes == 0 && in_order {
            out.insert(name, value);
            continue;
        }
        let blank = match blanks.get(&name) {
            Some(Value::Object(b)) => b.clone(),
            _ => Map::new(),
        };
        let list = (1..=last)
            .map(|id| {
                by_id.remove(&id).unwrap_or_else(|| {
                    let mut entry = Map::new();
                    entry.insert("id".into(), Value::from(id));
                    entry.extend(blank.clone());
                    Value::Object(entry)
                })
            })
            .collect();
        changed = true;
        if holes > 0 {
            filled.push((name.clone(), holes));
        }
        out.insert(name, Value::Array(list));
    }
    Ok(changed.then_some((out, filled)))
}

/// The entries of a list with their ids, or `None` if `value` is not a list
/// of entries. An empty list is not one: it has nothing to fill.
fn list_of_entries(value: &Value) -> Option<Vec<(u64, &Value)>> {
    let list = value.as_array().filter(|l| !l.is_empty())?;
    list.iter()
        .map(|e| Some((e.as_object()?.get("id")?.as_u64()?, e)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().expect("an object").clone()
    }

    #[test]
    fn a_hole_gets_a_blank_entry_and_the_list_its_order() {
        let db = obj(json!({
            "items": [{"id": 3, "name": "C"}, {"id": 1, "name": "A"}],
            "commonevents": [{"id": 1}, {"id": 2}],
            "version": 1,
        }));
        let (db, filled) = fill(db).unwrap().unwrap();
        assert_eq!(
            db["items"],
            json!([{"id": 1, "name": "A"}, {"id": 2}, {"id": 3, "name": "C"}])
        );
        assert_eq!(db["commonevents"], json!([{"id": 1}, {"id": 2}]));
        assert_eq!(db["version"], json!(1));
        assert_eq!(filled, vec![("items".to_string(), 1)]);
    }

    #[test]
    fn a_list_only_out_of_order_is_sorted_and_has_no_hole() {
        let db = obj(json!({"skills": [{"id": 2}, {"id": 1}]}));
        let (db, filled) = fill(db).unwrap().unwrap();
        assert_eq!(db["skills"], json!([{"id": 1}, {"id": 2}]));
        assert!(filled.is_empty());
    }

    #[test]
    fn a_database_without_holes_is_left_as_it_is() {
        let db = obj(json!({"skills": [{"id": 1}, {"id": 2}], "switches": []}));
        assert_eq!(fill(db).unwrap(), None);
    }

    #[test]
    fn the_blank_entry_is_the_editors() {
        let db = obj(json!({
            "enemies": [{"id": 2, "name": "Slime"}],
            "troops": [{"id": 2, "name": "Slimes"}],
        }));
        let (db, _) = fill(db).unwrap().unwrap();
        assert_eq!(
            db["enemies"][0],
            json!({"id": 1, "actions": [{"basic": "attack", "id": 1}]})
        );
        assert_eq!(db["troops"][0], json!({"id": 1, "pages": [{"id": 1}]}));
    }

    #[test]
    fn a_repeated_id_is_refused() {
        let db = obj(json!({"items": [{"id": 1}, {"id": 1}]}));
        assert!(fill(db).unwrap_err().contains("two entries with id 1"));
    }

    /// Every blank entry has to be one the schema reads and writes back as
    /// it is: a misspelt field would only be refused when a game first had
    /// a hole in that list.
    #[test]
    fn every_blank_entry_reads_as_its_list() {
        let blanks: Map<String, Value> = serde_json::from_str(BLANK_ENTRIES).unwrap();
        let mut db = Map::new();
        for (name, blank) in blanks {
            let mut entry = obj(blank);
            entry.insert("id".into(), json!(1));
            db.insert(name, json!([entry]));
        }
        let parsed: ditto::schema::Database =
            serde_json::from_value(Value::Object(db.clone())).unwrap();
        let back = serde_json::to_value(&parsed).unwrap();
        for (name, list) in db {
            assert_eq!(back[&name], list, "{name} does not come back as written");
        }
    }
}
