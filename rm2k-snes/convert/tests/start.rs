//! `[debug] start` goes into a dump of its own, the tree's start position
//! in it, and the rest the dump's. See `start.rs`.

use rm2k_project::start::Start;
use rm2k_snes_convert::start;
use std::path::PathBuf;

/// A dump of its own with a tree and a map, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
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
            r#"{"maps": [], "start": {"party_map_id": 4, "party_x": 1, "party_y": 2, "boat_map_id": 7}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("db/commonevents.json"), "[]").unwrap();
        std::fs::write(dir.join("maps/Map1000.json"), "{}").unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        let _ = std::fs::remove_dir_all(format!("{}-made", self.0.display()));
    }
}

const START: Start = Start {
    map: 1000,
    x: 13,
    y: 9,
};

#[test]
fn the_start_goes_into_a_dump_of_its_own_and_none_keeps_the_dump() {
    let d = Scratch::new("with");
    let into = PathBuf::from(format!("{}-made", d.0.display()));
    assert_eq!(start::with_start(&d.0, None, &into).unwrap(), d.0);
    let made = start::with_start(&d.0, Some(&START), &into).unwrap();
    assert!(made.starts_with(&into));
    let tree = ditto::dump::Dump::open(&made).unwrap().tree_json().unwrap();
    assert_eq!(tree["start"]["party_map_id"], 1000);
    assert_eq!(tree["start"]["party_x"], 13);
    assert_eq!(tree["start"]["party_y"], 9);
    // Only the party's: the vehicles stay where the game puts them.
    assert_eq!(tree["start"]["boat_map_id"], 7);
    // The game's own is not touched.
    let theirs = ditto::dump::Dump::open(&d.0).unwrap().tree_json().unwrap();
    assert_eq!(theirs["start"]["party_map_id"], 4);
    // The same one, found the second time.
    assert_eq!(start::with_start(&d.0, Some(&START), &into).unwrap(), made);
}
