//! `[[maps.by_switch]]`: a map goes into the dump once for each side of its
//! switch, and what jumps to it asks. See `by_switch.rs`.

use ditto::dump::Dump;
use ditto::schema::{Event, EventCommand, Map};
use rm2k_snes_audio::cartridge::{Key, Songs, Wants};
use rm2k_snes_convert::by_switch::{split, Asked, Side, Sides};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The switch of the night, and another.
const NIGHT: i32 = 5;
const OTHER: i32 = 6;

const TELEPORT: i32 = 10810;
const SWITCHES: i32 = 10210;
const BRANCH: i32 = 12010;

/// A dump of a town, map 3, and a road that leads to it, map 4; removed when
/// dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str, town: Value, road: Value, commons: Value) -> Scratch {
        let dir = std::env::temp_dir().join(format!("by-switch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for folder in ["maps", "db"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        let write = |file: &str, value: Value| {
            std::fs::write(dir.join(file), value.to_string()).unwrap();
        };
        write("ditto.json", json!({"ditto": 2, "view": "resolved"}));
        write(
            "maps.json",
            json!({"maps": [{"id": 3, "name": "Town"}, {"id": 4, "name": "Road"}]}),
        );
        write("db/commonevents.json", commons);
        write("db/items.json", json!([]));
        write("db/skills.json", json!([]));
        let map = |events: Value| {
            json!({"width": 1, "height": 1, "chipset_id": 1, "parallax_flag": false,
                   "events": events})
        };
        write("maps/Map0003.json", map(town));
        write("maps/Map0004.json", map(road));
        Scratch(dir)
    }

    fn split(&self) -> Result<Sides, String> {
        let asked = Asked(BTreeMap::from([(3, NIGHT)]));
        split(&self.0, &asked, &[3, 4], &self.0.join("made")).map_err(|e| e.to_string())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn c(code: i32, indent: i32, parameters: &[i32]) -> Value {
    let code = ditto::schema::EventCommandCode::from_i32(code);
    json!({"code": code, "indent": indent, "string": "", "parameters": parameters})
}

/// A page with `character`, under `switch`.
fn page(id: i32, character: &str, switch: Option<i32>, commands: &[Value]) -> Value {
    json!({"id": id, "character_name": character,
           "condition": {"flags": {"switch_a": switch.is_some()}, "switch_a_id": switch.unwrap_or(1)},
           "event_commands": commands})
}

fn event(id: i32, pages: &[Value]) -> Value {
    json!({"id": id, "name": "", "x": 0, "y": 0, "pages": pages})
}

fn map(sides: &Sides, id: u32) -> Map {
    Dump::open(&sides.dump).unwrap().map(id).unwrap()
}

fn looks(e: &Event) -> Vec<&str> {
    e.pages.iter().map(|p| p.character_name.as_str()).collect()
}

fn lines(commands: &[EventCommand]) -> Vec<(i32, i32, &[i32])> {
    let line = |c: &'_ EventCommand| (c.code.to_i32(), c.indent);
    commands
        .iter()
        .map(|c| (line(c).0, line(c).1, &c.parameters[..]))
        .collect()
}

#[test]
fn each_side_has_the_pages_that_show_on_it() {
    let town = json!([
        event(
            1,
            &[
                page(1, "tree", None, &[]),
                page(2, "dark tree", Some(NIGHT), &[])
            ]
        ),
        event(2, &[page(1, "lamp", Some(NIGHT), &[])]),
        event(
            3,
            &[
                page(1, "door", None, &[]),
                page(2, "open door", Some(OTHER), &[]),
                page(3, "dark door", Some(NIGHT), &[]),
            ]
        ),
    ]);
    let game = Scratch::new("pages", town, json!([]), json!([]));
    let sides = game.split().unwrap();
    assert_eq!(
        sides.on,
        BTreeMap::from([(
            5,
            Side {
                of: 3,
                switch: NIGHT
            }
        )])
    );
    assert_eq!(sides.with_both(&[4, 3]), [4, 3, 5]);
    let day = map(&sides, 3);
    let day: Vec<_> = day.events.iter().map(|e| (e.id, looks(e))).collect();
    assert_eq!(day, [(1, vec!["tree"]), (3, vec!["door", "open door"])]);
    let night = map(&sides, 5);
    let all: Vec<_> = night.events.iter().map(|e| (e.id, looks(e))).collect();
    assert_eq!(
        all,
        [
            (1, vec!["dark tree"]),
            (2, vec!["lamp"]),
            (3, vec!["dark door"])
        ]
    );
    // And no page asks for the switch any more.
    let asks = |e: &Event| e.pages.iter().any(|p| p.condition.flags.switch_a);
    assert!(!night.events.iter().any(asks));
}

/// The page that swaps the ChipSet and the panorama as the map loads: at night
/// they are the map's own, and by day the page does not.
#[test]
fn what_the_map_puts_up_as_it_loads_is_its_own() {
    let mut loads = page(
        1,
        "",
        None,
        &[
            c(BRANCH, 0, &[0, NIGHT, 0, 0, 0, 1]),
            c(11710, 1, &[8]),
            json!({"code": "ChangePBG", "indent": 1, "string": "stars",
                   "parameters": [1, 0, 1, 2, 0, 0]}),
            c(10, 1, &[]),
            c(22010, 0, &[]),
            c(SWITCHES, 1, &[0, OTHER, OTHER, 0]),
            c(10, 1, &[]),
            c(22011, 0, &[]),
        ],
    );
    loads["trigger"] = json!("parallel");
    let game = Scratch::new("loads", json!([event(1, &[loads])]), json!([]), json!([]));
    let sides = game.split().unwrap();
    let (day, night) = (map(&sides, 3), map(&sides, 5));
    assert_eq!((day.chipset_id, night.chipset_id), (1, 8));
    assert_eq!((day.parallax_flag, night.parallax_flag), (false, true));
    let stars = (
        night.parallax_name.as_str(),
        night.parallax_loop_x,
        night.parallax_sx,
    );
    assert_eq!(stars, ("stars", true, 2));
    let commands = |m: &Map| -> Vec<i32> {
        let page = &m.events[0].pages[0];
        page.event_commands
            .iter()
            .map(|c| c.code.to_i32())
            .collect()
    };
    assert_eq!(commands(&day), [BRANCH, 10, 22010, SWITCHES, 10, 22011]);
    assert_eq!(commands(&night), [BRANCH, 10, 22010, 10, 22011]);
}

#[test]
fn a_teleport_to_it_asks_the_switch() {
    let to = c(TELEPORT, 0, &[3, 7, 9]);
    let town = json!([event(1, &[page(1, "", None, std::slice::from_ref(&to))])]);
    let road = json!([event(1, &[page(1, "", None, std::slice::from_ref(&to))])]);
    let commons = json!([{"id": 1, "event_commands": [to]}]);
    let game = Scratch::new("teleport", town, road, commons);
    let sides = game.split().unwrap();
    let asked = [
        (BRANCH, 0, &[0, NIGHT, 0, 0, 0, 1][..]),
        (TELEPORT, 1, &[5, 7, 9][..]),
        (10, 1, &[][..]),
        (22010, 0, &[][..]),
        (TELEPORT, 1, &[3, 7, 9][..]),
        (10, 1, &[][..]),
        (22011, 0, &[][..]),
    ];
    let road = map(&sides, 4);
    assert_eq!(lines(&road.events[0].pages[0].event_commands), asked);
    let commons: Vec<ditto::schema::CommonEvent> = Dump::open(&sides.dump)
        .unwrap()
        .section("commonevents")
        .unwrap();
    assert_eq!(lines(&commons[0].event_commands), asked);
    // On the map itself, which side it is is known.
    for (id, to) in [(3, 3), (5, 5)] {
        let town = map(&sides, id);
        let commands = &town.events[0].pages[0].event_commands;
        assert_eq!(lines(commands), [(TELEPORT, 0, &[to, 7, 9][..])]);
    }
}

/// The two ask the music for the same: what either plays.
#[test]
fn both_sides_have_one_package_of_music() {
    let game = Scratch::new("music", json!([]), json!([]), json!([]));
    let sides = game.split().unwrap();
    let wants = |songs: &[usize], sounds: &[&str]| Wants {
        songs: songs.to_vec(),
        sounds: sounds.iter().map(|s| s.to_string()).collect(),
        destinations: Vec::new(),
    };
    let mut songs = Songs::default();
    // The road, the town by day and the town by night, as the table has them.
    let given = [
        wants(&[7], &["Bell"]),
        wants(&[1], &["Bird", "Bell"]),
        wants(&[1, 2], &["Owl"]),
    ];
    for (at, wants) in given.into_iter().enumerate() {
        songs.per_package.insert(Key::Map(at), wants);
    }
    songs.exits.insert(Key::Map(2), vec![(2, true)]);
    sides.one_package(&[4, 3, 5], &mut songs);
    let of = |at: usize| {
        let wants = &songs.per_package[&Key::Map(at)];
        (
            wants.songs.clone(),
            wants.sounds.clone(),
            songs.exits.get(&Key::Map(at)).cloned(),
        )
    };
    assert_eq!(of(0), (vec![7], vec!["Bell".to_string()], None));
    let sounds = ["Bird", "Bell", "Owl"].map(String::from).to_vec();
    assert_eq!(of(1), (vec![1, 2], sounds, Some(vec![(2, true)])));
    assert_eq!(of(1), of(2));
}

/// What the project says has to be so, and where it is not is said.
#[test]
fn a_map_whose_switch_changes_with_it_up_is_refused() {
    let set = c(SWITCHES, 0, &[1, 1, NIGHT, 0]);
    let changes = json!([event(9, &[page(1, "", None, std::slice::from_ref(&set))])]);
    let why = |name: &str, town: Value, road: Value, commons: Value| {
        Scratch::new(name, town, road, commons).split().unwrap_err()
    };
    let none = json!([]);
    let on_it = why("on-it", changes.clone(), none.clone(), none.clone());
    assert!(
        on_it.contains("event 9 at (0, 0) of map 3, page 1 changes it"),
        "{on_it}"
    );
    let common = json!([{"id": 2, "event_commands": [set.clone()]}]);
    let by_common = why("common", none.clone(), none.clone(), common);
    assert!(
        by_common.contains("common event 2 changes it"),
        "{by_common}"
    );
    let after = json!([event(
        1,
        &[page(1, "", None, &[c(TELEPORT, 0, &[3, 0, 0]), set])]
    )]);
    let after = why("after", none.clone(), after, none.clone());
    assert!(
        after.contains("of map 4, page 1 jumps to it and changes the switch after"),
        "{after}"
    );
    // On another way through the page, before it jumps, or on another map, it can.
    let other_arm = json!([event(
        1,
        &[page(
            1,
            "",
            None,
            &[
                c(BRANCH, 0, &[0, OTHER, 0, 0, 0, 1]),
                c(TELEPORT, 1, &[3, 0, 0]),
                c(10, 1, &[]),
                c(22010, 0, &[]),
                c(SWITCHES, 1, &[0, NIGHT, NIGHT, 0]),
                c(10, 1, &[]),
                c(22011, 0, &[]),
            ]
        )]
    )]);
    assert!(
        Scratch::new("other-arm", none.clone(), other_arm, none.clone())
            .split()
            .is_ok()
    );
    assert!(Scratch::new("elsewhere", none.clone(), changes, none)
        .split()
        .is_ok());
}
