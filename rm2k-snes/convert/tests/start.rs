//! The debug map's `start`: which maps bring one, what one may say, and
//! the dump of its own it goes into. See `start.rs`.

use rm2k_snes_convert::fail::Result;
use rm2k_snes_convert::start;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A dump of its own with a tree and the maps given, removed when
/// dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str, maps: &[(&str, &str)]) -> Scratch {
        let dir = std::env::temp_dir().join(format!("convert-start-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        std::fs::create_dir_all(dir.join("db")).unwrap();
        std::fs::write(
            dir.join("ditto.json"),
            r#"{"ditto": 2, "view": "resolved"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("maps.json"),
            r#"{"maps": [], "start": {"party_map_id": 4, "party_x": 1, "party_y": 2}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("db/commonevents.json"), "[]").unwrap();
        for (name, text) in maps {
            std::fs::write(dir.join("maps").join(name), text).unwrap();
        }
        Scratch(dir)
    }

    fn starts(&self) -> Result<BTreeMap<i32, Value>> {
        start::starts(&ditto::dump::Dump::open(&self.0).unwrap())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        let _ = std::fs::remove_dir_all(format!("{}-made", self.0.display()));
    }
}

const START: &str = r#"{"start": {"party_map_id": 1000, "party_x": 13, "party_y": 9}}"#;

#[test]
fn only_a_map_from_1000_on_brings_a_start() {
    let d = Scratch::new(
        "only-new",
        &[("Map1000.json", START), ("Map0004.json", START)],
    );
    let starts = d.starts().unwrap();
    assert_eq!(starts.keys().collect::<Vec<_>>(), [&1000]);
    assert_eq!(starts[&1000]["party_x"], 13);
}

#[test]
fn a_start_on_another_map_or_with_more_fields_is_refused() {
    let d = Scratch::new(
        "elsewhere",
        &[(
            "Map1000.json",
            r#"{"start": {"party_map_id": 4, "party_x": 13, "party_y": 9}}"#,
        )],
    );
    assert!(d.starts().unwrap_err().message.contains("on map 4"));
    let d = Scratch::new(
        "more",
        &[(
            "Map1000.json",
            r#"{"start": {"party_map_id": 1000, "party_x": 1, "party_y": 1, "boat_x": 1}}"#,
        )],
    );
    assert!(d.starts().unwrap_err().message.contains("and nothing else"));
}

#[test]
fn the_start_goes_into_a_dump_of_its_own_and_none_keeps_the_dump() {
    let d = Scratch::new("with", &[("Map1000.json", START)]);
    let into = PathBuf::from(format!("{}-made", d.0.display()));
    assert_eq!(start::with_start(&d.0, None, &into).unwrap(), d.0);
    let start = d.starts().unwrap()[&1000].clone();
    let made = start::with_start(&d.0, Some(&start), &into).unwrap();
    assert!(made.starts_with(&into));
    let tree = ditto::dump::Dump::open(&made).unwrap().tree_json().unwrap();
    assert_eq!(tree["start"]["party_map_id"], 1000);
    assert_eq!(tree["start"]["party_y"], 9);
    // The same one, found the second time.
    assert_eq!(start::with_start(&d.0, Some(&start), &into).unwrap(), made);
}
