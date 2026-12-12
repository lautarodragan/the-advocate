//! Ditto as a library: a dump read back **with the schema's types**, from
//! either view.
//!
//! What it has to hold is that the two views are one document: the exact dump
//! and the resolved view of the same game read into the same values. A
//! consumer that reads the resolved view —every field written, enums by
//! name— then gets liblcf's names and types, and not a model of its own.
//!
//! The game is written here, so none of this needs a corpus. It carries what
//! makes the two views differ: fields at their default and away from it, an
//! enum by name, an enum value `enums.csv` does not name, and a chunk the
//! schema does not name.

use ditto::dump::{read_map, unpack, Dump, View};
use ditto::file::Document;
use ditto::schema::*;
use std::path::{Path, PathBuf};

struct Temp(PathBuf);

impl Temp {
    fn new(what: &str) -> Temp {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let d = std::env::temp_dir().join(format!("ditto-{what}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Temp(d)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn database() -> Database {
    Database {
        actors: vec![
            Actor {
                id: 1,
                name: "Ditto".into(),
                initial_level: 5,
                ..Default::default()
            },
            Actor {
                id: 2,
                ..Default::default()
            },
        ],
        animations: vec![Animation {
            id: 1,
            position: AnimationPosition::Down,
            ..Default::default()
        }],
        chipsets: vec![Chipset {
            id: 1,
            chipset_name: "Tiles".into(),
            passable_data_lower: vec![15; 162],
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn tree() -> TreeMap {
    TreeMap {
        maps: vec![
            MapInfo {
                id: 0,
                r#type: TreeMapMapType::Root,
                ..Default::default()
            },
            MapInfo {
                id: 1,
                r#type: TreeMapMapType::Map,
                encounter_steps: 0,
                ..Default::default()
            },
            MapInfo {
                id: 2,
                parent_map: 1,
                r#type: TreeMapMapType::Area,
                encounters: vec![Encounter {
                    id: 1,
                    troop_id: 7,
                    ..Default::default()
                }],
                area_rect: Rect {
                    l: 1,
                    t: 1,
                    r: 2,
                    b: 2,
                    ..Default::default()
                },
                ..Default::default()
            },
        ],
        tree_order: vec![0, 1, 2],
        ..Default::default()
    }
}

fn map() -> Map {
    let page = EventPage {
        id: 1,
        trigger: EventPageTrigger::Parallel,
        // A value `enums.csv` does not name: both views write it as
        // `{"Other": 9}`.
        layer: EventPageLayers::Other(9),
        event_commands: vec![EventCommand {
            code: EventCommandCode::from_i32(10110),
            string: "hello".into(),
            parameters: vec![1, 2],
            ..Default::default()
        }],
        ..Default::default()
    };
    Map {
        chipset_id: 1,
        width: 3,
        height: 2,
        lower_layer: vec![5000, 5001, 5002, 5003, 5004, 5005],
        upper_layer: vec![10000; 6],
        events: vec![Event {
            id: 1,
            x: 2,
            y: 1,
            pages: vec![page],
            ..Default::default()
        }],
        // A chunk liblcf does not name: the resolved view has to carry it
        // too, or the game packed from it would lose it.
        unknown: vec![ditto::lcf::RawChunk {
            id: 0x64,
            bytes: vec![0x00, 0xFF],
        }],
        ..Default::default()
    }
}

/// The game above, as binaries, unpacked into its two views.
fn both_views(tmp: &Temp) -> (PathBuf, PathBuf) {
    let game = tmp.0.join("game");
    std::fs::create_dir_all(&game).unwrap();
    let write = |name: &str, doc: Document| {
        std::fs::write(game.join(name), ditto::file::write(&doc).unwrap()).unwrap();
    };
    write(
        "RPG_RT.ldb",
        Document::Ldb {
            header: "LcfDataBase".into(),
            data: database(),
        },
    );
    write(
        "RPG_RT.lmt",
        Document::Lmt {
            header: "LcfMapTree".into(),
            data: tree(),
        },
    );
    write(
        "Map0001.lmu",
        Document::Lmu {
            header: "LcfMapUnit".into(),
            data: map(),
        },
    );
    let (exact, resolved) = (tmp.0.join("exact"), tmp.0.join("resolved"));
    unpack(&game, &exact, &resolved).unwrap();
    (exact, resolved)
}

#[test]
fn both_views_read_into_the_same_values() {
    let tmp = Temp::new("library-views");
    let (exact, resolved) = both_views(&tmp);
    for (dir, view) in [(&exact, View::Exact), (&resolved, View::Resolved)] {
        let dump = Dump::open(dir).unwrap();
        assert_eq!(dump.view(), view);
        assert_eq!(
            dump.database().unwrap(),
            database(),
            "{view:?}: the database"
        );
        assert_eq!(dump.tree().unwrap(), tree(), "{view:?}: the tree");
        assert_eq!(dump.map(1).unwrap(), map(), "{view:?}: the map");
    }
}

/// Either view packs back to the game byte for byte: the binary is written
/// from the values, not from which keys the JSON has, and the resolved view
/// carries the chunk the schema does not name. It is what lets a project
/// that edits its resolved view open the game in RPG Maker.
#[test]
fn either_view_packs_back_to_the_game() {
    let tmp = Temp::new("library-pack");
    let (exact, resolved) = both_views(&tmp);
    let game = tmp.0.join("game");
    for (dir, view) in [(&exact, View::Exact), (&resolved, View::Resolved)] {
        let out = tmp.0.join(format!("packed-{}", view.name()));
        let written = ditto::dump::pack(dir, &out).unwrap();
        assert_eq!(written.len(), 3, "{view:?}: {written:?}");
        for name in ["RPG_RT.ldb", "RPG_RT.lmt", "Map0001.lmu"] {
            assert!(
                std::fs::read(out.join(name)).unwrap() == std::fs::read(game.join(name)).unwrap(),
                "{view:?}: {name} does not come back byte for byte"
            );
        }
    }
    let json = std::fs::read_to_string(resolved.join("maps").join("Map0001.json")).unwrap();
    assert!(
        json.contains("\"unknown\""),
        "the resolved view lost the chunk"
    );
}

/// A field the schema does not read —a project's own in a map, a misspelt
/// one in the database— is named by `unread`, with where it is: the binary
/// cannot carry it, and a game packed from the dump comes without it.
#[test]
fn unread_names_what_the_schema_does_not_read() {
    let tmp = Temp::new("library-unread");
    let (exact, resolved) = both_views(&tmp);
    for dir in [&exact, &resolved] {
        assert_eq!(
            Dump::open(dir).unwrap().unread().unwrap(),
            Vec::<String>::new()
        );
    }
    let edit = |path: PathBuf, f: &dyn Fn(&mut serde_json::Value)| {
        let mut v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        f(&mut v);
        std::fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
    };
    edit(resolved.join("maps").join("Map0001.json"), &|m| {
        m["start"] = serde_json::json!({"party_x": 3});
        m["events"][0]["nickname"] = serde_json::json!("door");
    });
    edit(resolved.join("db").join("actors.json"), &|a| {
        a[1]["nmae"] = serde_json::json!("typo");
    });
    assert_eq!(
        Dump::open(&resolved).unwrap().unread().unwrap(),
        [
            "db/actors.json: [1].nmae",
            "maps/Map0001.json: events[0].nickname",
            "maps/Map0001.json: start",
        ]
    );
}

/// A game written on a case-insensitive file system can have its files in
/// any case —`RPG_RT.LDB`, `RPG_RT.LMT`—, and RPG_RT finds them all the same.
/// The maps were already looked for by extension in any case.
#[test]
fn the_file_names_are_read_in_any_case() {
    let tmp = Temp::new("library-case");
    let game = tmp.0.join("game");
    std::fs::create_dir_all(&game).unwrap();
    let write = |name: &str, doc: Document| {
        std::fs::write(game.join(name), ditto::file::write(&doc).unwrap()).unwrap();
    };
    write(
        "RPG_RT.LDB",
        Document::Ldb {
            header: "LcfDataBase".into(),
            data: database(),
        },
    );
    write(
        "rpg_rt.Lmt",
        Document::Lmt {
            header: "LcfMapTree".into(),
            data: tree(),
        },
    );
    write(
        "Map0001.lmu",
        Document::Lmu {
            header: "LcfMapUnit".into(),
            data: map(),
        },
    );
    let (exact, resolved) = (tmp.0.join("exact"), tmp.0.join("resolved"));
    unpack(&game, &exact, &resolved).unwrap();
    let dump = Dump::open(&resolved).unwrap();
    assert_eq!(dump.database().unwrap(), database());
    assert_eq!(dump.tree().unwrap(), tree());
    assert_eq!(dump.map(1).unwrap(), map());
}

/// A section on its own is the same as the database's, and reads nothing
/// else: the file of another section can be broken and it does not notice.
#[test]
fn a_section_reads_on_its_own() {
    let tmp = Temp::new("library-section");
    let (_, resolved) = both_views(&tmp);
    std::fs::write(resolved.join("db").join("animations.json"), "not json").unwrap();
    let dump = Dump::open(&resolved).unwrap();
    let actors: Vec<Actor> = dump.section("actors").unwrap();
    assert_eq!(actors, database().actors);
    assert!(
        dump.database().is_err(),
        "the broken section should break the whole"
    );
}

/// A map in the dump's shape that is not in a dump —one a project changed,
/// kept somewhere else— reads the same way, `.tiles` included.
#[test]
fn a_map_reads_from_its_path() {
    let tmp = Temp::new("library-map");
    let (_, resolved) = both_views(&tmp);
    let elsewhere = tmp.0.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    for f in ["Map0001.json", "Map0001.tiles"] {
        std::fs::copy(resolved.join("maps").join(f), elsewhere.join(f)).unwrap();
    }
    assert_eq!(read_map(&elsewhere.join("Map0001.json")).unwrap(), map());
}

/// The resolved view writes an enum the way the exact dump does: by the name
/// `enums.csv` gives it, and `{"Other": n}` for a value it does not name. A
/// number there is a page's `4` or a command's `11110` that nobody reads
/// without liblcf's tables.
#[test]
fn the_resolved_view_writes_the_enums_by_name() {
    let tmp = Temp::new("library-enum-names");
    let (exact, resolved) = both_views(&tmp);
    for dir in [&exact, &resolved] {
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("maps").join("Map0001.json")).unwrap())
                .unwrap();
        let page = &json["events"][0]["pages"][0];
        assert_eq!(page["trigger"], "parallel", "{}", dir.display());
        assert_eq!(
            page["layer"],
            serde_json::json!({"Other": 9}),
            "{}",
            dir.display()
        );
        assert_eq!(
            page["event_commands"][0]["code"],
            "ShowMessage",
            "{}",
            dir.display()
        );
    }
}

/// An enum reads from each of the three shapes the JSON can hold it in, and
/// a name the table does not have is still an error that says so.
#[test]
fn an_enum_reads_by_name_by_number_and_as_other() {
    let read = |s: &str| serde_json::from_str::<EventPageTrigger>(s);
    assert_eq!(read("\"parallel\"").unwrap(), EventPageTrigger::Parallel);
    assert_eq!(read("4").unwrap(), EventPageTrigger::Parallel);
    assert_eq!(read("{\"Other\": 9}").unwrap(), EventPageTrigger::Other(9));
    assert_eq!(read("9").unwrap(), EventPageTrigger::Other(9));
    let e = read("\"sideways\"").unwrap_err().to_string();
    assert!(e.contains("sideways") && e.contains("parallel"), "{e}");
}

/// A dump of another layout version is refused instead of read wrong.
#[test]
fn another_version_is_refused() {
    let tmp = Temp::new("library-version");
    let (_, resolved) = both_views(&tmp);
    let manifest = resolved.join("ditto.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, text.replace("\"ditto\": 2", "\"ditto\": 1")).unwrap();
    let e = Dump::open(Path::new(&resolved))
        .err()
        .expect("version 1 should be refused");
    assert!(e.0.contains("version 1"), "{}", e.0);
}

/// Every object of both views with its keys in alphabetical order. Only
/// worth anything when `serde_json`'s `preserve_order` is on —its map keeps
/// insertion order then, and parsing a file keeps the file's—: Cargo turns
/// it on for every crate of a build when one turns it on, as `advocate` and
/// the converter do, so `just rust-test`, which builds the whole workspace,
/// runs this with the feature, and so does `cargo test -p ditto -F
/// serde_json/preserve_order`. Without it a dump written by `advocate
/// import` came out in each struct's field order.
#[test]
fn the_keys_come_out_in_alphabetical_order() {
    fn sorted(v: &serde_json::Value, at: &str) {
        match v {
            serde_json::Value::Object(o) => {
                let keys: Vec<&String> = o.keys().collect();
                let mut want = keys.clone();
                want.sort();
                assert_eq!(keys, want, "{at}: the keys are not in order");
                for (k, e) in o {
                    sorted(e, &format!("{at}.{k}"));
                }
            }
            serde_json::Value::Array(a) => {
                for (i, e) in a.iter().enumerate() {
                    sorted(e, &format!("{at}[{i}]"));
                }
            }
            _ => {}
        }
    }
    fn every_json(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                every_json(&p, out);
            } else if p.extension().is_some_and(|x| x == "json") {
                out.push(p);
            }
        }
    }
    let tmp = Temp::new("library-order");
    let (exact, resolved) = both_views(&tmp);
    let mut files = Vec::new();
    every_json(&exact, &mut files);
    every_json(&resolved, &mut files);
    assert!(files.len() > 6, "{files:?}");
    for f in files {
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        sorted(&v, &f.display().to_string());
    }
}

/// `round_trip` passes over a game its exact dump writes back, and over one
/// it does not says which file, also when one is missing or extra.
#[test]
fn round_trip_says_which_file_does_not_come_back() {
    let tmp = Temp::new("library-round-trip");
    let (exact, _) = both_views(&tmp);
    let game = tmp.0.join("game");
    let again = tmp.0.join("again");
    ditto::dump::round_trip(&game, &exact, &again).unwrap();
    assert!(
        !again.exists(),
        "it removes what it packed when it is the same"
    );

    let mut map = std::fs::read(game.join("Map0001.lmu")).unwrap();
    map.push(0);
    std::fs::write(game.join("Map0001.lmu"), &map).unwrap();
    std::fs::write(game.join("Map0002.lmu"), b"").unwrap();
    let e = ditto::dump::round_trip(&game, &exact, &again)
        .unwrap_err()
        .to_string();
    assert!(e.contains(r#"different ["map0001.lmu"]"#), "{e}");
    assert!(e.contains(r#"missing ["map0002.lmu"]"#), "{e}");
    assert!(
        again.join("Map0001.lmu").is_file(),
        "it keeps what it packed, to compare"
    );
}
