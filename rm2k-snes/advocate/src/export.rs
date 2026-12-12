//! `advocate export`: the way back of `import`, a dump written as RPG
//! Maker's own files —`RPG_RT.ldb`, `RPG_RT.lmt` and one `.lmu` per map—,
//! which is what RPG Maker 2000 and EasyRPG open, with the dump's images
//! beside them. Ditto's `pack`.
//!
//! **It takes either view**: a port's `data/` —the resolved view, with the
//! port's edits—, or an exact dump. Ditto writes the same bytes from both
//! (see `pack` in `ditto::dump`), so a game with no edits exported from its
//! `data/` gives back its own files byte for byte, and no `build/exact/` is
//! needed, which a fresh checkout does not have. It is for two things: a
//! port's game opened in RPG Maker with the port's edits, edited, and
//! imported again —taro's, 2026-12-12—; and a game whose source is the
//! dump, written by hand, like the test game's `src/`, whose RM2k files it
//! makes.
//!
//! **Importing what it wrote gives the dump back**, which is what makes the
//! loop through the editor safe: so it writes over the game's own files and
//! leaves nothing of the game's that `import` would read and the dump does
//! not have. Each file is written under the name the game already has for
//! it, in its case —a game made on Windows can ship `RPG_RT.LDB`, and a
//! second database beside it would be two on a case-sensitive disk—; a map
//! the dump does not have is removed; and when the dump carries images, the
//! game's image folders end up holding exactly those (`images::export` in
//! `rm2k-project`): a `.xyz` the port converted to a `.png` would otherwise
//! come back on the next import. The music, the sounds and the rest of the
//! game are not touched.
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
use std::path::{Path, PathBuf};

use clap::{Arg, ArgMatches, Command};
use ditto::file::Document;
use rm2k_project::images;
use serde_json::{Map, Value};

/// What `--help` says after the arguments: the loop through the editor,
/// which is what a person runs this for.
const LOOP: &str = "\
To edit a port's game in RPG Maker 2000 or EasyRPG and bring the edits back,
standing in the port's directory (the one with advocate.toml):

  1. Unzip the original game somewhere of your own, say ~/edit/game.
  2. advocate export data ~/edit/game
  3. Open ~/edit/game in the editor, edit, save.
  4. advocate import --game-dir ~/edit/game
  5. git diff data/      what changed is your edit, and only it

Step 4 writes data/ from the edited game; data/ exported and imported again
without editing comes back identical.";

pub fn command() -> Command {
    Command::new("export")
        .about("Writes a dump —a port's data/, or an exact one— back as RPG Maker's .ldb, .lmt and .lmu files, and its images, into a game's directory")
        .after_long_help(LOOP)
        .arg(
            Arg::new("dump").value_name("DUMP").required(true).help(
                "the dump: a port's data/, with its edits, or an exact dump such as build/exact/ or one written by hand",
            ),
        )
        .arg(
            Arg::new("game")
                .value_name("GAME")
                .required(true)
                .help("the game's directory, unzipped: its .ldb, .lmt and .lmu are replaced by the dump's, a map the dump lacks is removed, and if the dump has images the image folders end up holding exactly the dump's. Music, sounds and the rest stay. Made if it does not exist"),
        )
}

pub fn run(matches: &ArgMatches) -> Result<(), String> {
    let dump = Path::new(matches.get_one::<String>("dump").expect("required"));
    let game = Path::new(matches.get_one::<String>("game").expect("required"));
    let done = export(dump, game)?;
    let maps = done
        .written
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lmu")))
        .count();
    eprintln!(
        "the database, the map tree and {maps} maps from {}, into {}",
        dump.display(),
        game.display()
    );
    if !done.images.written.is_empty() {
        eprintln!(
            "and {} images, which are now all the game's",
            done.images.written.len()
        );
    }
    let removed: Vec<&PathBuf> = done.removed.iter().chain(&done.images.removed).collect();
    if !removed.is_empty() {
        eprintln!(
            "removed {} files of the game the dump does not have:",
            removed.len()
        );
        for path in removed {
            eprintln!("  {}", path.strip_prefix(game).unwrap_or(path).display());
        }
    }
    if !done.filled.is_empty() {
        eprintln!(
            "ids the dump's lists skip, written as the editor's blank entries, since RPG_RT \
             does not open a list with holes (importing the game brings them into the dump):"
        );
        for (list, holes) in &done.filled {
            eprintln!("  {list}: {holes}");
        }
    }
    if !done.unread.is_empty() {
        eprintln!(
            "these are not RPG Maker's and cannot go through it: importing the game drops them \
             from the dump, and `git checkout -p` brings them back:"
        );
        for field in &done.unread {
            eprintln!("  {field}");
        }
    }
    if find(game, "RPG_RT.ini")?.is_none() {
        eprintln!(
            "note: {} has no RPG_RT.ini, and RPG Maker opens only a whole game: to open it \
             there, unzip the game into it, or copy the rest of the game beside what was \
             written",
            game.display()
        );
    }
    Ok(())
}

/// What [`export`] did.
#[derive(Debug, Default)]
pub struct Exported {
    /// The `.ldb`, the `.lmt` and every `.lmu`, where they went.
    pub written: Vec<PathBuf>,
    /// The game's `.lmu` the dump does not have, and the game's other
    /// spellings of a file it wrote, removed.
    pub removed: Vec<PathBuf>,
    /// The images, written and removed.
    pub images: images::Exported,
    /// The database's lists that had holes, and how many.
    pub filled: Vec<(String, usize)>,
    /// The fields of the dump the schema does not read, which the binary
    /// cannot carry: see [`unread`].
    pub unread: Vec<String>,
}

/// Where the files are packed before they go into the game: inside it, so
/// moving them is a rename on the same disk, and hidden, so neither a
/// lookup of images nor one of maps sees it.
const STAGING: &str = ".advocate-export";

/// **Writes the dump `dump` into the game `game`**, so that importing
/// `game` again gives `dump` back: see the top of this file.
pub fn export(dump: &Path, game: &Path) -> Result<Exported, String> {
    if !ditto::dump::is_dump(dump) {
        return Err(format!(
            "{}: not a dump, it has no ditto.json. Give it a port's data/ —what `advocate \
             import` writes— or an exact dump",
            dump.display()
        ));
    }
    if game.is_file() {
        return Err(format!(
            "{}: a file, and the game has to be a directory: unzip the game and give the \
             directory where its RPG_RT.ini is",
            game.display()
        ));
    }
    let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(game).map_err(|e| io(game, e))?;
    let staging = game.join(STAGING);
    if staging.exists() {
        std::fs::remove_dir_all(&staging).map_err(|e| io(&staging, e))?;
    }
    let packed = ditto::dump::pack(dump, &staging).map_err(|e| e.to_string())?;
    let filled = contiguous(&staging.join("RPG_RT.ldb"))?;

    // The game's RPG Maker files by their name in lowercase, the way RPG_RT
    // finds them on Windows: one name can have several spellings here.
    let mut theirs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in std::fs::read_dir(game).map_err(|e| io(game, e))? {
        let name = entry
            .map_err(|e| io(game, e))?
            .file_name()
            .to_string_lossy()
            .into_owned();
        if is_rpg_maker_file(&name) && game.join(&name).is_file() {
            theirs.entry(name.to_lowercase()).or_default().push(name);
        }
    }
    let mut done = Exported {
        filled,
        unread: unread(dump)?,
        ..Default::default()
    };
    for from in packed {
        let name = from
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut spellings = theirs.remove(&name.to_lowercase()).unwrap_or_default();
        spellings.sort();
        let to = game.join(spellings.first().cloned().unwrap_or(name));
        for other in spellings.iter().skip(1) {
            let path = game.join(other);
            std::fs::remove_file(&path).map_err(|e| io(&path, e))?;
            done.removed.push(path);
        }
        std::fs::rename(&from, &to).map_err(|e| io(&to, e))?;
        done.written.push(to);
    }
    std::fs::remove_dir_all(&staging).map_err(|e| io(&staging, e))?;
    // Only the maps: `import` reads every `.lmu` and only `RPG_RT`'s `.ldb`
    // and `.lmt`, so another database —a backup the author left— is not the
    // game's, and stays.
    let maps = theirs
        .into_values()
        .flatten()
        .filter(|n| n.to_lowercase().ends_with(".lmu"));
    for name in maps {
        let path = game.join(name);
        std::fs::remove_file(&path).map_err(|e| io(&path, e))?;
        done.removed.push(path);
    }
    done.images = images::export(dump, game).map_err(|e| e.to_string())?;
    Ok(done)
}

/// **The fields of the dump the schema does not read**, as `file: path` —
/// `maps/Map1000.json: start`—: a project's own field in a map, a misspelt
/// one. Ditto reads a dump without them, so the binary does not carry them
/// and importing the edited game drops them from the dump; it is said
/// before, so the diff after has an explanation. Found by reading each file
/// with the schema's types and writing it back as the resolved view, which
/// writes every field the schema has: what the file has and that does not
/// is what nobody read.
fn unread(dump: &Path) -> Result<Vec<String>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", dump.display());
    let source = ditto::dump::Dump::open(dump).map_err(|e| fail(&e))?;
    let read = |path: &Path| -> Result<Value, String> {
        let text = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", path.display()))
    };
    let resolved = |v: Result<Value, serde_json::Error>| v.map_err(|e| fail(&e));
    let mut out = Vec::new();

    let tree = source.tree().map_err(|e| fail(&e))?;
    let back = resolved(ditto::lcf::as_resolved(|| serde_json::to_value(&tree)))?;
    missing(
        &read(&dump.join("maps.json"))?,
        &back,
        "maps.json:",
        &mut out,
    );

    let database = source.database().map_err(|e| fail(&e))?;
    let back = resolved(ditto::lcf::as_resolved(|| serde_json::to_value(&database)))?;
    let mut sections: Vec<PathBuf> = std::fs::read_dir(dump.join("db"))
        .map_err(|e| fail(&e))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    sections.sort();
    for path in sections {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let at = format!("db/{stem}.json:");
        let theirs = if stem == "database" {
            back.clone()
        } else {
            back.get(&stem).cloned().unwrap_or(Value::Null)
        };
        missing(&read(&path)?, &theirs, &at, &mut out);
    }

    for path in source.map_files().map_err(|e| fail(&e))? {
        let map = ditto::dump::read_map(&path).map_err(|e| fail(&e))?;
        let back = resolved(ditto::lcf::as_resolved(|| serde_json::to_value(&map)))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        missing(&read(&path)?, &back, &format!("maps/{name}:"), &mut out);
    }
    Ok(out)
}

/// The keys of `theirs` that `back` does not have, at any depth, each as
/// its path after `at`.
fn missing(theirs: &Value, back: &Value, at: &str, out: &mut Vec<String>) {
    match (theirs, back) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in a {
                let here = if at.ends_with(':') {
                    format!("{at} {k}")
                } else {
                    format!("{at}.{k}")
                };
                match b.get(k) {
                    Some(w) => missing(v, w, &here, out),
                    None => out.push(here),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            for (i, (v, w)) in a.iter().zip(b).enumerate() {
                missing(v, w, &format!("{at}[{i}]"), out);
            }
        }
        _ => {}
    }
}

/// An `.ldb`, an `.lmt` or an `.lmu`, in any case: what `import` reads.
fn is_rpg_maker_file(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| {
        ["ldb", "lmt", "lmu"]
            .iter()
            .any(|x| x.eq_ignore_ascii_case(e))
    })
}

/// The file of `dir` called `name` in any case, if there is one.
fn find(dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(entries
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path()))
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

/// **The loop through the editor**: a dump exported into a game and the
/// game imported again gives the dump back; and a game exported from its
/// own dump gives back its own files byte for byte.
///
/// What needs a real game takes it from the environment, as Ditto's tests
/// take theirs from `DITTO_CORPUS`, and skips with a message without it: no
/// game ships with the tools. `EXPORT_DATA` is a dump —a port's `data/`—
/// and `EXPORT_GAME` the game it was imported from, unzipped:
///
///     EXPORT_DATA=<port>/data EXPORT_GAME=<the game unzipped> just crate-test advocate
#[cfg(test)]
mod through_the_editor {
    use super::*;
    use ditto::schema::{Database, Map as LcfMap, MapInfo, TreeMap, TreeMapMapType};

    struct Temp(PathBuf);

    impl Temp {
        fn new(what: &str) -> Temp {
            let n = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let d = std::env::temp_dir()
                .join(format!("advocate-export-{what}-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            Temp(d)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// `advocate import`'s two halves, without the project around them.
    fn import(game: &Path, into: &Path) -> PathBuf {
        let (exact, data) = (into.join("exact"), into.join("data"));
        ditto::dump::unpack(game, &exact, &data).unwrap();
        images::import(game, &data).unwrap();
        data
    }

    /// Every file of a dump `import` writes, by its path inside it, with its
    /// bytes: the manifest, the tree, the maps, the database and the image
    /// folders. Not what a project keeps beside them, like a README.
    fn dump_files(dump: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    let rel = p.strip_prefix(root).unwrap().display().to_string();
                    out.insert(rel, std::fs::read(&p).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        for e in std::fs::read_dir(dump).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if name == "ditto.json" || name == "maps.json" {
                out.insert(name, std::fs::read(&p).unwrap());
            } else if p.is_dir() && (name == "maps" || name == "db" || images::is_folder(&name)) {
                walk(dump, &p, &mut out);
            }
        }
        out
    }

    /// The paths two dumps disagree on: a file only one has, or with other
    /// bytes.
    fn disagree(a: &BTreeMap<String, Vec<u8>>, b: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
        let mut out: Vec<String> = a
            .iter()
            .filter(|(k, v)| b.get(*k) != Some(*v))
            .map(|(k, _)| k.clone())
            .collect();
        out.extend(b.keys().filter(|k| !a.contains_key(*k)).cloned());
        out
    }

    /// What `import` reads of a game, copied: its RPG Maker files and its
    /// image folders, and its RPG_RT.ini. Its music and sounds neither side
    /// reads.
    fn copy_game(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let ini = name.eq_ignore_ascii_case("RPG_RT.ini");
            if p.is_file() && (is_rpg_maker_file(&name) || ini) {
                std::fs::copy(&p, to.join(&name)).unwrap();
            } else if p.is_dir() && images::is_folder(&name) {
                std::fs::create_dir_all(to.join(&name)).unwrap();
                for f in std::fs::read_dir(&p).unwrap() {
                    let f = f.unwrap().path();
                    if f.is_file() {
                        std::fs::copy(&f, to.join(&name).join(f.file_name().unwrap())).unwrap();
                    }
                }
            }
        }
    }

    fn write(path: &Path, doc: Document) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, ditto::file::write(&doc).unwrap()).unwrap();
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    /// A game of two maps made on Windows: its database and tree in
    /// capitals, a backup database its author left, music, a picture.
    fn small_game(dir: &Path) -> PathBuf {
        let game = dir.join("game");
        write(
            &game.join("RPG_RT.LDB"),
            Document::Ldb {
                header: "LcfDataBase".into(),
                data: Database::default(),
            },
        );
        let info = |id, r#type| MapInfo {
            id,
            r#type,
            ..Default::default()
        };
        write(
            &game.join("RPG_RT.LMT"),
            Document::Lmt {
                header: "LcfMapTree".into(),
                data: TreeMap {
                    maps: vec![
                        info(0, TreeMapMapType::Root),
                        info(1, TreeMapMapType::Map),
                        info(2, TreeMapMapType::Map),
                    ],
                    tree_order: vec![0, 1, 2],
                    ..Default::default()
                },
            },
        );
        for (name, chipset_id) in [("Map0001.lmu", 1), ("Map0002.lmu", 2)] {
            write(
                &game.join(name),
                Document::Lmu {
                    header: "LcfMapUnit".into(),
                    data: LcfMap {
                        chipset_id,
                        lower_layer: vec![0; 300],
                        upper_layer: vec![10000; 300],
                        ..Default::default()
                    },
                },
            );
        }
        std::fs::copy(game.join("RPG_RT.LDB"), game.join("Backup.ldb")).unwrap();
        std::fs::write(game.join("RPG_RT.ini"), "[RPG_RT]\n").unwrap();
        std::fs::create_dir_all(game.join("Music")).unwrap();
        std::fs::write(game.join("Music/Song.mid"), "song").unwrap();
        std::fs::create_dir_all(game.join("Picture")).unwrap();
        std::fs::write(game.join("Picture/Menu.png"), "menu").unwrap();
        game
    }

    /// The loop on a game made here: its names kept in their case, a map the
    /// dump took out removed, the rest of the game untouched, and the import
    /// of the result the dump again.
    #[test]
    fn a_dump_comes_back_through_the_game() {
        let tmp = Temp::new("small");
        let game = small_game(&tmp.0);
        let data = import(&game, &tmp.0.join("first"));
        // The edits: a map taken out, and the picture repainted.
        for f in ["Map0002.json", "Map0002.tiles"] {
            std::fs::remove_file(data.join("maps").join(f)).unwrap();
        }
        std::fs::write(data.join("Picture/Menu.png"), "repainted").unwrap();

        let done = export(&data, &game).unwrap();
        assert_eq!(done.written.len(), 3, "{:?}", done.written);
        assert_eq!(done.removed, [game.join("Map0002.lmu")]);
        assert_eq!(
            listing(&game),
            [
                "Backup.ldb",
                "Map0001.lmu",
                "Music",
                "Picture",
                "RPG_RT.LDB",
                "RPG_RT.LMT",
                "RPG_RT.ini"
            ]
        );
        assert_eq!(std::fs::read(game.join("Music/Song.mid")).unwrap(), b"song");

        let again = import(&game, &tmp.0.join("again"));
        assert_eq!(
            disagree(&dump_files(&data), &dump_files(&again)),
            Vec::<String>::new()
        );
    }

    /// A field the schema does not read —a project's own, in a map— cannot
    /// go into the binary, and export says which before the import's diff
    /// shows it gone.
    #[test]
    fn a_field_rpg_maker_does_not_have_is_said() {
        let tmp = Temp::new("unread");
        let game = small_game(&tmp.0);
        let data = import(&game, &tmp.0.join("first"));
        let path = data.join("maps").join("Map0001.json");
        let mut map: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        map["start"] = serde_json::json!({"party_x": 3});
        map["events"] = serde_json::json!([{"id": 1, "nickname": "door"}]);
        std::fs::write(&path, serde_json::to_vec(&map).unwrap()).unwrap();
        let done = export(&data, &game).unwrap();
        assert_eq!(
            done.unread,
            [
                "maps/Map0001.json: events[0].nickname",
                "maps/Map0001.json: start"
            ]
        );
    }

    /// The game is refused when it is a file —a `.zip`, say—, and the dump
    /// when it is not one, each saying what to give instead.
    #[test]
    fn what_is_not_a_dump_or_a_game_is_refused_saying_what_to_give() {
        let tmp = Temp::new("refused");
        let zip = tmp.0.join("game.zip");
        std::fs::write(&zip, "PK").unwrap();
        let e = export(&tmp.0, &zip).unwrap_err();
        assert!(e.contains("not a dump") && e.contains("data/"), "{e}");
        let data = import(&small_game(&tmp.0), &tmp.0.join("first"));
        let e = export(&data, &zip).unwrap_err();
        assert!(e.contains("unzip the game"), "{e}");
    }

    /// The corpus: the dump in `EXPORT_DATA` and the game in `EXPORT_GAME`,
    /// or `None` with the reason printed.
    fn corpus() -> Option<(PathBuf, PathBuf)> {
        let (Some(data), Some(game)) = (
            std::env::var_os("EXPORT_DATA"),
            std::env::var_os("EXPORT_GAME"),
        ) else {
            println!(
                "SKIPPED: EXPORT_DATA and EXPORT_GAME are not set. Point EXPORT_DATA at a \
                 port's data/ and EXPORT_GAME at its game, unzipped, to run this test."
            );
            return None;
        };
        let (data, game) = (PathBuf::from(data), PathBuf::from(game));
        if !ditto::dump::is_dump(&data) || !game.is_dir() {
            println!("SKIPPED: {data:?} is not a dump or {game:?} is not a directory.");
            return None;
        }
        Some((data, game))
    }

    /// `data/` → export → import gives `data/` back, identical: what makes
    /// editing a port's game in RPG Maker safe.
    #[test]
    fn a_port_s_data_comes_back_through_the_editor_s_files() {
        let Some((data, original)) = corpus() else {
            return;
        };
        let tmp = Temp::new("corpus-loop");
        let game = tmp.0.join("game");
        copy_game(&original, &game);
        export(&data, &game).unwrap();
        let again = import(&game, &tmp.0.join("again"));
        let differ = disagree(&dump_files(&data), &dump_files(&again));
        assert!(
            differ.is_empty(),
            "{} files differ: {differ:?}",
            differ.len()
        );
    }

    /// The game's own files exported from `data/` are byte for byte the
    /// game's, but where the port edited them: a file may differ only when
    /// what it comes from in `data/` differs from a fresh import of the
    /// game. So a game without edits gives back every file.
    #[test]
    fn a_game_s_files_come_back_byte_for_byte_but_where_it_was_edited() {
        let Some((data, original)) = corpus() else {
            return;
        };
        let tmp = Temp::new("corpus-bytes");
        let fresh = dump_files(&import(&original, &tmp.0.join("fresh")));
        let ours = dump_files(&data);
        let edited = |prefix: &str| {
            ours.iter()
                .chain(fresh.iter())
                .any(|(k, _)| k.starts_with(prefix) && ours.get(k) != fresh.get(k))
        };
        let game = tmp.0.join("game");
        export(&data, &game).unwrap();
        let (mut same, mut differ) = (0, Vec::new());
        for e in std::fs::read_dir(&original).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let lower = name.to_lowercase();
            let source = match lower.rsplit_once('.') {
                Some(("rpg_rt", "ldb")) => "db/".to_string(),
                Some(("rpg_rt", "lmt")) => "maps.json".to_string(),
                Some((_, "lmu")) => format!("maps/{}.", &name[..name.len() - 4]),
                _ => continue,
            };
            let theirs = std::fs::read(&p).unwrap();
            let written = find(&game, &name)
                .unwrap()
                .map(|w| std::fs::read(w).unwrap());
            if written.as_ref() == Some(&theirs) {
                same += 1;
            } else if !edited(&source) {
                differ.push(name);
            }
        }
        println!("{same} of the game's files come back byte for byte");
        assert!(
            differ.is_empty(),
            "{} files differ and data/ did not edit them: {differ:?}",
            differ.len()
        );
    }
}
