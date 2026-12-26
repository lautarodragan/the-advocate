//! What Wally's `map` stage says of a map that does not fit: its report,
//! `left-out.json`, for each main way of not fitting —its sprites, its layer
//! above the hero, its ground, its panorama, and layers that do not convert—,
//! and that one that fits has none.
//!
//! A small game is generated inside each test: a map of 40x20 with a ChipSet
//! of tiles that are all different and a few events, each of which some
//! strategy cannot take for a reason of its own. None of this needs a game.

mod common;

use rm2k_render::{picture, Picture};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use wally::report::{Report, Strategy, Tried, UNSAID};
use wally::stage::{DOES_NOT_FIT, LEFT_OUT};

const WIDTH: usize = 40;
const HEIGHT: usize = 20;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wally-left-out-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, width: usize, height: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) {
    let at = |i: usize| pixel(i % width, i / width);
    let rgba = (0..width * height).flat_map(at).collect();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let picture = Picture {
        width,
        height,
        rgba,
    };
    picture::write_png(path, &picture).unwrap();
}

/// A page of character `index` of `Folk`, facing `direction`, on `layer`.
fn page(id: i32, index: i32, direction: i32, layer: i32) -> Value {
    json!({"id": id, "character_name": "Folk", "character_index": index,
           "character_direction": direction, "character_pattern": 1, "layer": layer,
           "move_type": 0, "move_speed": 3, "animation_type": 0,
           "condition": {"flags": {"switch_a": false, "switch_b": false, "variable": false,
                                   "item": false, "actor": false, "timer": false}},
           "move_route": {"move_commands": []}, "event_commands": []})
}

/// The same, seen while switch 3 is on.
fn by_night(mut page: Value) -> Value {
    page["condition"]["flags"]["switch_a"] = json!(true);
    page["condition"]["switch_a_id"] = json!(3);
    page
}

/// The game: its dump and its pictures.
fn game(dir: &Path) -> (PathBuf, PathBuf) {
    let dump = dir.join("dump");
    for folder in ["maps", "db"] {
        std::fs::create_dir_all(dump.join(folder)).unwrap();
    }
    let put = |name: &str, value: Value| {
        std::fs::write(dump.join(name), value.to_string()).unwrap();
    };
    put("ditto.json", json!({"ditto": 2, "view": "resolved"}));
    // Every tile of the upper layer goes above the hero but the empty one.
    let upper: Vec<u8> = (0..144).map(|t| if t == 0 { 15 } else { 0x1F }).collect();
    put(
        "db/chipsets.json",
        json!([{"id": 2, "chipset_name": "tiles", "passable_data_lower": vec![15u8; 162],
                "passable_data_upper": upper}]),
    );
    put(
        "db/actors.json",
        json!([{"id": 1, "character_name": "Folk", "character_index": 7}]),
    );
    put("db/commonevents.json", json!([]));
    put("db/switches.json", json!([{"id": 3, "name": "night"}]));
    put(
        "maps.json",
        json!({"maps": [], "start": {"party_map_id": 9, "party_x": 1, "party_y": 1}}),
    );
    let mut talks = page(1, 2, 2, 1);
    talks["event_commands"] =
        json!([{"code": 10110, "indent": 0, "string": "Hello", "parameters": []}]);
    // 1 is only a drawing; 2 and 3 are trees by day and by night; 4 talks.
    let events = json!([
        {"id": 1, "name": "sign", "x": 5, "y": 5, "pages": [page(1, 0, 2, 0)]},
        {"id": 2, "name": "tree", "x": 7, "y": 5,
         "pages": [page(1, 1, 0, 0), by_night(page(2, 1, 1, 0))]},
        {"id": 3, "name": "tree", "x": 9, "y": 5,
         "pages": [page(1, 1, 0, 0), by_night(page(2, 1, 1, 0))]},
        {"id": 4, "name": "guard", "x": 11, "y": 5, "pages": [talks]},
    ]);
    put(
        "maps/Map0007.json",
        json!({"chipset_id": 2, "width": WIDTH, "height": HEIGHT, "events": events,
               "parallax_flag": false, "parallax_name": ""}),
    );
    let grid = |id: &dyn Fn(usize) -> usize| -> String {
        let row = |y: usize| -> String {
            (0..WIDTH)
                .map(|x| format!("{:>6}", id(y * WIDTH + x)))
                .collect()
        };
        (0..HEIGHT).map(row).collect::<Vec<_>>().join("\n")
    };
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# {WIDTH}x{HEIGHT}\n# lower\n{}\n# upper\n{}\n",
            grid(&|at| 5000 + at % 100),
            // The first rows are open ground.
            grid(&|at| if at < 400 { 10000 } else { 10000 + at % 100 })
        ),
    )
    .unwrap();
    let pictures = dir.join("game");
    // Every 8x8 cell its own pattern, in few colours.
    write(&pictures.join("ChipSet/tiles.png"), 480, 256, |x, y| {
        let cell = (y / 8) * 60 + x / 8;
        let bit = (cell >> ((x % 8 + (y % 8) * 8) % 12)) & 1;
        if x >= 288 && bit == 0 && (x + y) % 3 == 0 {
            return [0, 0, 0, 0];
        }
        [(bit * 160) as u8, 80, ((x + y) % 2 * 200) as u8, 255]
    });
    write(&pictures.join("CharSet/Folk.png"), 288, 256, |x, y| {
        // Inside the 16x16 of the cell, which is at (4, 16) of each pose.
        if !(4..20).contains(&(x % 24)) || y % 32 < 16 {
            return [0, 0, 0, 0];
        }
        let k = (x / 24 * 5 + y / 32 * 3 + x + y) % 4;
        [(k * 60) as u8, 200, (k * 30) as u8, 255]
    });
    write(&pictures.join("Panorama/sky.png"), 320, 240, |x, y| {
        [(x / 8 * 6) as u8, (y / 8 * 8) as u8, 100, 255]
    });
    (dump, pictures)
}

/// The map with these layouts, and what else `more` says: its answer.
fn files(dir: &Path, layouts: Value, more: Value) -> BTreeMap<String, Vec<u8>> {
    let (dump, pictures) = (dir.join("dump"), dir.join("game"));
    let mut body = json!({
        "map": 7, "names": [],
        "test_event": false, "leaders": [1], "pages": [],
        "route_graphics": [], "also_walk": [],
        "timer": null, "rain": false, "picture": null,
        "battle_animation": false, "singles": [], "palette_weight": {},
        "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
        "layouts": layouts, "window_colors": 13, "decorative": true,
    });
    for (key, value) in more.as_object().unwrap() {
        body[key] = value.clone();
    }
    let request = dir.join("request.json");
    std::fs::write(&request, body.to_string()).unwrap();
    let out = dir.join("out");
    let _ = std::fs::remove_dir_all(&out);
    common::map(dump, pictures, &request, &out);
    std::fs::read_dir(&out)
        .unwrap()
        .map(|f| f.unwrap().path())
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            (name, std::fs::read(&p).unwrap())
        })
        .collect()
}

/// The report of a map that does not fit; and that every strategy there is
/// answered, once.
fn report(dir: &Path, layouts: Value, more: Value) -> Report {
    let files = files(dir, layouts, more);
    let text = files.get(LEFT_OUT).expect("the map does not fit");
    let report: Report = serde_json::from_slice(text).unwrap();
    for strategy in Strategy::ALL {
        let all = report.strategies_tried.iter();
        let all = all.chain(&report.strategies_not_qualified_for);
        let said: Vec<&Tried> = all.filter(|t| is(t, strategy.slug())).collect();
        assert_eq!(said.len(), 1, "{}: {said:?}", strategy.slug());
        assert_ne!(said[0].why, UNSAID, "{}", strategy.slug());
        assert!(!said[0].why.is_empty(), "{}", strategy.slug());
    }
    assert!(report.ways_out.iter().any(|w| w.how.contains("`excluded`")));
    report
}

/// Whether an entry is `strategy`'s: those a map did not qualify for, for one
/// same reason, are said once, with all their names.
fn is(entry: &Tried, strategy: &str) -> bool {
    entry.strategy.split(", ").any(|s| s == strategy)
}

fn tried<'a>(report: &'a Report, strategy: &str) -> &'a Tried {
    let mut all = report.strategies_tried.iter();
    let found = all.find(|t| is(t, strategy));
    found.unwrap_or_else(|| panic!("{strategy} was not tried: {report:#?}"))
}

fn not_tried<'a>(report: &'a Report, strategy: &str) -> &'a Tried {
    let mut all = report.strategies_not_qualified_for.iter();
    let found = all.find(|t| is(t, strategy));
    found.unwrap_or_else(|| panic!("{strategy} was tried: {report:#?}"))
}

const NEITHER: &str = "the map shows neither small pictures nor a panorama";

#[test]
fn a_map_that_fits_has_no_report() {
    let dir = scratch("fits");
    game(&dir);
    let files = files(&dir, json!([[1000, 1000, 1000]]), json!({}));
    assert!(!files.contains_key(LEFT_OUT));
    assert!(!files.contains_key(DOES_NOT_FIT));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn one_whose_sprites_do_not_fit_says_whose_they_are_and_why_they_are_sprites() {
    let dir = scratch("sprites");
    game(&dir);
    // The hero's block alone is past it: not even a slot of a cache fits.
    let report = report(&dir, json!([[1000, 8, 1000]]), json!({}));
    assert!(
        report.problem[0].starts_with("its sprites alone"),
        "{report:#?}"
    );
    // By sheet, with their events, named as the editor names them.
    let asks = &report.sprites_asked_by[0];
    assert_eq!(asks.what, "CharSet Folk");
    assert_eq!((asks.drawings, asks.sprite_tiles), (3, 48));
    assert_eq!(asks.events, [2, 3, 4]);
    assert_eq!(report.events[&4], "event 0004 \"guard\" at (11, 5)");
    // The sign went into the map; the trees come and go, and the guard talks.
    let decorative = tried(&report, "decorative-events");
    assert!(
        decorative.why.starts_with("it took 1 event,"),
        "{decorative:?}"
    );
    let groups: Vec<(&str, usize, &[i32])> = decorative
        .events_not_taken
        .iter()
        .map(|g| (g.why.as_str(), g.sprite_tiles_only_theirs, &g.events[..]))
        .collect();
    assert_eq!(
        groups,
        [
            (
                "it has pages that come and go with switch 0003 \"night\"",
                32,
                &[2, 3][..]
            ),
            ("it has commands", 16, &[4][..]),
        ]
    );
    // The cache was tried, with the one slot it has at the least.
    let cache = tried(&report, "slot-cache");
    assert!(cache.why.contains("a single slot"), "{cache:?}");
    let short = cache.short_by.as_ref().unwrap();
    assert!(short.sprites > 0 && short.ground == 0 && short.above == 0);
    // What the project does not ask for is a way out only if it would take
    // somebody: the trees and the guard stand still.
    let still = not_tried(&report, "baked-events");
    assert!(
        still.why.starts_with(
            "the project does not ask for it here; with `[graphics] baked_events` it could take 3 events"
        ),
        "{still:?}"
    );
    let ways: Vec<&str> = report.ways_out.iter().map(|w| w.how.as_str()).collect();
    assert!(ways[0].starts_with("`baked_events = true`"), "{ways:?}");
    assert!(ways[1].contains("maps/Map0007.json"), "{ways:?}");
    assert_eq!(
        report.ways_out[1].edits,
        [
            "events 2, 3: leave a single page without conditions, the one to be seen: 2 drawings fewer. Lost: \
             what changes with switch 0003 \"night\""
        ]
    );
    // And the switches a map of it uses: nothing else is on.
    for (strategy, why) in [
        ("fewer-animated-events", "no still event animates"),
        ("without-pictures", NEITHER),
        (
            "without-battle-animations",
            "no page of it shows a battle animation",
        ),
        ("panorama-ways", NEITHER),
    ] {
        assert_eq!(not_tried(&report, strategy).why, why);
    }
    // Said once, for the four of them.
    let not = &report.strategies_not_qualified_for;
    assert_eq!(not.iter().filter(|t| t.why == NEITHER).count(), 1);
    // Every event is counted once: the sign in the map, and the others.
    let s = &report.stats;
    assert_eq!(
        (s.events, s.events_in_the_map, s.events_as_sprites),
        (4, 1, 3)
    );
    assert_eq!(s.events_that_draw_nothing, 0);
    assert_eq!(s.project_has_on, ["decorative_events"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn with_decorative_events_off_it_says_how_many_it_would_take() {
    let dir = scratch("off");
    game(&dir);
    let off = json!({"decorative": false});
    let report = report(&dir, json!([[1000, 8, 1000]]), off);
    let why = &not_tried(&report, "decorative-events").why;
    assert!(why.contains("it could take 1 event"), "{why}");
    let key = |w: &wally::report::WayOut| w.how.starts_with("`decorative_events = true`");
    assert!(report.ways_out.iter().any(key), "{:#?}", report.ways_out);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn one_whose_layer_above_does_not_fit_says_the_rest_does_not_matter() {
    let dir = scratch("above");
    game(&dir);
    let report = report(&dir, json!([[1000, 1000, 100]]), json!({}));
    assert_eq!(
        report.problem[0].find("its layer above the hero alone"),
        Some(0)
    );
    let plain = tried(&report, "as-it-is");
    let short = plain.short_by.as_ref().unwrap();
    assert_eq!((short.ground, short.sprites), (0, 0));
    assert_eq!(short.above, plain.takes.as_ref().unwrap().above - 100);
    // Fusing the ground is no use, and says so.
    let fused = &not_tried(&report, "ground-fused").why;
    assert!(fused.contains("no layout has more than 100"), "{fused}");
    // No advice about sprites it has room for.
    assert!(report
        .ways_out
        .iter()
        .all(|w| !w.what.contains("sprite tiles") && !w.what.contains("baked_events")));
    let fewer = format!("at least {}, which the first ", short.above);
    let above = |w: &&wally::report::WayOut| w.gives.contains(&fewer);
    let way = report.ways_out.iter().find(above).expect("the way out");
    // Which cells, as many as it takes: 99 tiles of the ChipSet, four 8x8
    // ones each, in four cells.
    let first =
        "upper tile 10001, in 4 cells: 4 tiles fewer, 4 in all: (1, 10) (21, 12) (1, 15) (21, 17)";
    assert_eq!(way.edits[0], first);
    let last = way.edits.last().unwrap();
    assert!(!way.edits.is_empty() && last.contains(" in all"), "{last}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn one_whose_ground_does_not_fit_says_it_was_fused_and_put_at_4_bits() {
    let dir = scratch("ground");
    game(&dir);
    // One tile: nothing fuses down to it.
    let one = json!([[1, 1000, 1000]]);
    let report = report(&dir, one.clone(), json!({"four_bit_layouts": one}));
    assert!(
        report.problem[0].starts_with("its ground alone"),
        "{report:#?}"
    );
    let bits = tried(&report, "ground-at-4-bits");
    // Counted in its own tiles: two 4-bit ones in the room of an 8-bit one.
    assert_eq!(bits.nearest_layout.as_ref().unwrap().ground, 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn one_whose_panorama_takes_the_room_says_which_ways_were_not_tried() {
    let dir = scratch("panorama");
    let (dump, _) = game(&dir);
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["parallax_flag"] = json!(true);
    map["parallax_name"] = json!("sky");
    std::fs::write(&path, map.to_string()).unwrap();
    // The panorama shows through the ChipSet's holes, in the lower layer too.
    write(&dir.join("game/ChipSet/tiles.png"), 480, 256, |x, y| {
        let cell = (y / 8) * 60 + x / 8;
        match (cell >> ((x % 8 + (y % 8) * 8) % 12)) & 1 {
            0 => [0, 0, 0, 0],
            _ => [160, 80, 0, 255],
        }
    });
    let panorama = json!({"layouts": [[1, 1000, 8, 1000, 1000], [3, 1000, 8, 1000, 1000]],
                          "baked_tiles": 1000});
    let report = report(
        &dir,
        json!([[1000, 8, 1000]]),
        json!({"panorama": panorama.clone()}),
    );
    assert_eq!(report.stats.panorama.as_deref(), Some("sky"));
    let went: Vec<&str> = report
        .strategies_tried
        .iter()
        .filter_map(|t| t.strategy.strip_prefix("panorama-"))
        .collect();
    // Flattened puts too much on the wrong side of the hero; mode 1 went.
    assert_eq!(went, ["flattened", "mode1"]);
    let black = not_tried(&report, "panorama-black");
    assert_eq!(black.why, wally::background::panorama::Way::NOT_NEEDED);
    let ways = |w: &wally::report::WayOut| w.how.contains("[maps.panorama_ways]");
    assert!(report.ways_out.iter().any(ways), "{:#?}", report.ways_out);
    // Asked for black, that is the way it went, and not one it did not try.
    let mut panorama = panorama;
    panorama["way"] = json!("black");
    let report = self::report(
        &dir,
        json!([[1000, 8, 1000]]),
        json!({"panorama": panorama}),
    );
    tried(&report, "panorama-black");
    let not = &report.strategies_not_qualified_for;
    assert!(
        not.iter().all(|t| t.strategy != "panorama-black"),
        "{not:#?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn one_whose_layers_do_not_convert_says_nothing_else_was_reached() {
    let dir = scratch("layers");
    game(&dir);
    // More colours for the window than its palette has: no layer converts.
    let window = json!({"window_colors": 200});
    let answer = files(&dir, json!([[1000, 1000, 1000]]), window.clone());
    assert_eq!(answer.keys().collect::<Vec<_>>(), [DOES_NOT_FIT, LEFT_OUT]);
    let report = report(&dir, json!([[1000, 1000, 1000]]), window);
    let why = String::from_utf8(answer[DOES_NOT_FIT].clone()).unwrap();
    assert_eq!(
        report.problem,
        [format!("the map's layers do not convert: {why}")]
    );
    assert!(tried(&report, "ground-fused").why.starts_with("fused to "));
    assert!(not_tried(&report, "slot-cache")
        .why
        .starts_with("not reached"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A common event that moves "this event" keeps from the ground the ones that
/// can call it, and no other: here the guard, and not the trees.
#[test]
fn a_common_event_that_moves_whoever_calls_it_keeps_only_that_one_a_sprite() {
    let dir = scratch("anyone");
    let (dump, _) = game(&dir);
    let moves = json!([{"code": 10860, "indent": 0, "string": "", "parameters": [10005, 0, 5, 1]}]);
    let commons = json!([{"id": 25, "name": "comes in", "event_commands": moves}]);
    std::fs::write(dump.join("db/commonevents.json"), commons.to_string()).unwrap();
    let taken = || {
        let asked = json!({"posed_stills": true});
        let report = report(&dir, json!([[1000, 8, 1000]]), asked);
        let still = tried(&report, "baked-events");
        let not = still.events_not_taken.iter();
        let not: Vec<(String, Vec<i32>)> = not.map(|g| (g.why.clone(), g.events.clone())).collect();
        (still.why.split(',').next().unwrap().to_string(), not)
    };
    let nobody = taken();
    assert_eq!(nobody, ("it took 3 events".to_string(), Vec::new()));
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["events"][3]["pages"][0]["event_commands"] =
        json!([{"code": 12330, "indent": 0, "string": "", "parameters": [0, 25, 0]}]);
    std::fs::write(&path, map.to_string()).unwrap();
    let (took, not) = taken();
    assert_eq!(took, "it took 2 events");
    assert_eq!(
        not,
        [("a command moves or flashes it".to_string(), vec![4])]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A map its pages draw with another ChipSet keeps them all sprites: with one
/// drawn into its cells it could not change, and a town would never go dark.
#[test]
fn a_map_that_swaps_its_chipset_draws_no_still_event_into_its_ground() {
    let dir = scratch("swaps");
    game(&dir);
    let asked = json!({"posed_stills": true, "swaps_drawing": true});
    let report = report(&dir, json!([[1000, 8, 1000]]), asked);
    let why = &not_tried(&report, "baked-events").why;
    assert!(why.starts_with("its pages swap its ChipSet"), "{why}");
    // The key is on, and is no way out.
    let on = &report.stats.project_has_on;
    assert!(on.iter().any(|k| k == "baked_events"), "{on:?}");
    let key = |w: &wally::report::WayOut| w.how.contains("`baked_events = true`");
    assert!(!report.ways_out.iter().any(key), "{:#?}", report.ways_out);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A map whose still events show more drawings than a cache can name has none,
/// and says so with who asks for them: a character a route turns asks for the
/// four facings of its column and of the middle one, where a route starts.
#[test]
fn one_with_too_many_drawings_for_a_cache_says_how_many_and_whose() {
    let dir = scratch("names");
    let (dump, _) = game(&dir);
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    // 96 drawings, a pose of each of the eight characters of three CharSets
    // in the four directions, and an event that turns the first of each of
    // nine characters, drawn with the left column.
    let sheets = ["Folk", "Folk2", "Folk3"];
    for name in &sheets[1..] {
        let from = dir.join("game/CharSet/Folk.png");
        std::fs::copy(from, dir.join(format!("game/CharSet/{name}.png"))).unwrap();
    }
    let turned: Vec<i32> = (0..9).map(|character| 4 * character).collect();
    let events: Vec<Value> = (0..96)
        .map(|k| {
            let mut page = page(1, k / 4 % 8, k % 4, 0);
            if turned.contains(&k) {
                // A fixed graphic: any other stands in the middle column.
                page["character_pattern"] = json!(0);
                page["animation_type"] = json!(4);
            }
            page["character_name"] = json!(sheets[k as usize / 32]);
            // Never a drawing alone, or it would be painted.
            page["event_commands"] =
                json!([{"code": 10110, "indent": 0, "string": "Hello", "parameters": []}]);
            json!({"id": k + 1, "name": "", "x": k % 40, "y": k / 40, "pages": [page]})
        })
        .collect();
    map["events"] = json!(events);
    std::fs::write(&path, map.to_string()).unwrap();
    // The scan's: event 1 turns those nine, itself among them.
    let pages = json!([{"event": 0, "page": 1, "trigger": 0, "compiles": true, "turns": false,
                        "own_route": false, "route_targets": turned, "route_turns": turned,
                        "route_graphics": []}]);
    let report = report(&dir, json!([[1000, 8, 1000]]), json!({"pages": pages}));
    let why = &not_tried(&report, "slot-cache").why;
    assert_eq!(
        why,
        "its still events ask it for 132 names, 96 for the drawings they show and 36 for the other poses \
         a route can turn some to (events 1, 5, 9, 13, 17, 21, 25, 29, 33), and there are 128"
    );
    assert!(
        report.problem[1].contains("did not qualify for a cache"),
        "{report:#?}"
    );
    let way = |w: &&wally::report::WayOut| w.what.contains("at least 4 still drawings fewer");
    let way = report.ways_out.iter().find(way).expect("the way out");
    // The cheapest, and enough: one event not turned.
    assert_eq!(
        way.edits,
        [
            "stop turning event 1, and what the pages draw stays: 4 names fewer, of CharSet Folk. What turns \
             them: event 1, by event 1, page 2"
        ]
    );
    let asked = &report.cache_names_asked_by[0];
    assert_eq!((asked.names, asked.shown_by_a_page), (8, 4));
    assert_eq!(asked.events, [1, 2, 3, 4]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The same map asked twice says the same: what the conversion remembers of
/// the last one is not in it, and so a cached answer is the one a cold
/// conversion gives.
#[test]
fn asked_again_it_says_the_same() {
    let dir = scratch("again");
    game(&dir);
    let once = files(&dir, json!([[1000, 8, 1000]]), json!({}));
    let again = files(&dir, json!([[1000, 8, 1000]]), json!({}));
    assert_eq!(once[LEFT_OUT], again[LEFT_OUT]);
    std::fs::remove_dir_all(&dir).unwrap();
}
