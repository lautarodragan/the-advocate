//! Wally's `map` stage: a whole map —what it reads, what it bakes, the
//! objects it makes and what it says—.
//!
//! A small game is generated inside each test: one map with an opaque tile
//! event on an empty cell, an event with a CharSet and one that walks; its
//! ChipSet, its CharSets and a System. None of this needs a game.

mod common;
mod inspect;

use rm2k_render::{picture, Picture};
use rm2k_rules::chipset::common_origin;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// What a run left in its directory, by name.
type Written = std::collections::BTreeMap<std::ffi::OsString, Vec<u8>>;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wally-map-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn picture_of(width: usize, height: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) -> Picture {
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            rgba.extend_from_slice(&pixel(x, y));
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

fn write(path: &Path, picture: &Picture) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    picture::write_png(path, picture).unwrap();
}

/// A ChipSet of seven colours whose upper-layer tile 0 draws nothing and
/// every other pixel is opaque: an event drawn with an upper tile can be
/// baked, and baking it does not make the background merge.
fn chipset(path: &Path) {
    let (zx, zy) = common_origin(144);
    let picture = picture_of(480, 256, |x, y| {
        let (x, y) = (x as i32, y as i32);
        if (zx..zx + 16).contains(&x) && (zy..zy + 16).contains(&y) {
            [0, 0, 0, 0]
        } else {
            let k = (x / 4 + y / 4) % 7;
            [(k * 36) as u8, (k * 20) as u8, (200 - k * 24) as u8, 255]
        }
    });
    write(path, &picture);
}

/// A CharSet sheet with `colors` colours in blocks, a pixel in seven
/// transparent.
fn charset(path: &Path, colors: usize) {
    let picture = picture_of(288, 256, |x, y| {
        if (x * 3 + y * 5) % 7 == 0 {
            return [0, 0, 0, 0];
        }
        let k = (x / 6 + y / 4 * 3) % colors;
        [
            (k * 40 % 256) as u8,
            (k * 90 % 256) as u8,
            (k * 150 % 256) as u8,
            255,
        ]
    });
    write(path, &picture);
}

fn page(name: &str, index: i32, layer: i32, move_type: i32) -> Value {
    json!({"id": 1, "character_name": name, "character_index": index,
           "character_direction": 2, "character_pattern": 1, "layer": layer,
           "move_type": move_type, "move_speed": 3, "animation_type": 0,
           "condition": {"flags": {"switch_a": false, "switch_b": false, "variable": false,
                                   "item": false, "actor": false, "timer": false}},
           "move_route": {"move_commands": []}, "event_commands": []})
}

/// The game: its dump in `<dir>/dump` and its pictures in `<dir>/game`.
fn game(dir: &Path) -> (PathBuf, PathBuf) {
    let dump = dir.join("dump");
    std::fs::create_dir_all(dump.join("maps")).unwrap();
    std::fs::create_dir_all(dump.join("db")).unwrap();
    std::fs::write(
        dump.join("ditto.json"),
        json!({"ditto": 2, "view": "resolved"}).to_string(),
    )
    .unwrap();
    let mut upper = vec![15u8; 144];
    upper[5] = 0x0F;
    std::fs::write(
        dump.join("db/chipsets.json"),
        json!([{"id": 2, "chipset_name": "tiles", "passable_data_lower": vec![15u8; 162],
                "passable_data_upper": upper}])
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        dump.join("db/actors.json"),
        json!([{"id": 1, "character_name": "Hero", "character_index": 0},
               {"id": 2, "character_name": "Nobody", "character_index": 3}])
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        dump.join("maps.json"),
        json!({"maps": [], "start": {"party_map_id": 9, "party_x": 1, "party_y": 1}}).to_string(),
    )
    .unwrap();
    let events = json!([
        {"id": 1, "x": 1, "y": 1, "pages": [page("", 5, 0, 0)]},
        {"id": 2, "x": 3, "y": 1, "pages": [page("Hero", 0, 1, 0)]},
        {"id": 4, "x": 4, "y": 2, "pages": [page("Other", 1, 1, 1)]},
    ]);
    std::fs::write(
        dump.join("maps/Map0007.json"),
        json!({"chipset_id": 2, "width": 6, "height": 4, "events": events}).to_string(),
    )
    .unwrap();
    let lower: Vec<String> = (0..4).map(|_| ["  5000"; 6].concat()).collect();
    let upper: Vec<String> = (0..4).map(|_| [" 10000"; 6].concat()).collect();
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# 6x4\n# lower\n{}\n# upper\n{}\n",
            lower.join("\n"),
            upper.join("\n")
        ),
    )
    .unwrap();
    let pictures = dir.join("game");
    chipset(&pictures.join("ChipSet/tiles.png"));
    charset(&pictures.join("CharSet/Hero.png"), 11);
    charset(&pictures.join("CharSet/Other.png"), 40);
    // A System whose timer's glyphs are two colours.
    let system = picture_of(160, 80, |x, y| {
        if (x + y) % 3 == 0 {
            [0, 0, 0, 0]
        } else if x % 2 == 0 {
            [248, 0, 0, 255]
        } else {
            [0, 0, 0, 255]
        }
    });
    write(&pictures.join("System/system.png"), &system);
    // Nobody's CharSet is fully transparent: a leader with no graphic.
    write(
        &pictures.join("CharSet/Nobody.png"),
        &Picture::transparent(288, 256),
    );
    (dump, pictures)
}

fn request(dir: &Path, pictures: &Path, test_event: bool) -> PathBuf {
    // The test's empty event takes index 0.
    let first = usize::from(test_event);
    let body = json!({
        "map": 7, "names": [],
        "test_event": test_event, "leaders": [1, 2],
        // The hero-looking event's page sends the other one walking.
        "pages": [{"event": first + 1, "page": 0, "trigger": 3, "compiles": true,
                   "route_targets": [first + 2], "own_route": false, "turns": false}],
        "route_graphics": [], "also_walk": [],
        "timer": pictures.join("System/system.png"), "rain": true, "picture": null,
        "battle_animation": true, "singles": [["Hero", 0]], "palette_weight": {},
        "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
        "layouts": [], "window_colors": 13,
    });
    let path = dir.join("request.json");
    std::fs::write(&path, body.to_string()).unwrap();
    path
}

#[test]
fn a_whole_map_bakes_draws_and_says_what_it_did() {
    let dir = scratch("whole");
    let (dump, pictures) = game(&dir);
    let out = dir.join("out");
    common::map(&dump, &pictures, &request(&dir, &pictures, false), &out);
    let answer: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("map.json")).unwrap()).unwrap();

    // The tile event is baked into its cell, and its row starts hidden.
    assert_eq!(answer["baked"], json!([[0, 7, 10005]]));
    let notes: Vec<&str> = answer["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap())
        .collect();
    assert!(
        notes.contains(&"  map 7: 1 opaque event(s) baked into the map: 1"),
        "{notes:?}"
    );
    let npcs = answer["npcs"].as_array().unwrap();
    assert_eq!(npcs.len(), 3);
    assert_eq!(npcs[0]["visible"], json!(false));
    assert_eq!(npcs[0]["charset"], json!("@tile:tiles:5"));
    // The layers were converted with it: the upper tile is in the table.
    let layers: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap()).unwrap();
    let combos = layers["blocks"]["combos"].as_array().unwrap();
    assert!(
        combos
            .iter()
            .any(|c| c[0] == json!(5000) && c[1] == json!(10005)),
        "{combos:?}"
    );

    // Who moves comes back with the answer.
    assert_eq!(answer["movable"], json!([2]));
    assert_eq!(answer["animates_still"], json!([]));
    assert_eq!(answer["turning"], json!([]));

    let sprite = &answer["sprite"];
    // The leader first, then the one that walks; the one without a graphic
    // gets no bank.
    assert_eq!(sprite["animated"], json!([["Hero", 0], ["Other", 1]]));
    assert_eq!(sprite["actors"][1], json!([2, 0, null, []]));
    for bank in sprite["banks"].as_array().unwrap() {
        assert_eq!(
            std::fs::read(out.join(bank[2].as_str().unwrap()))
                .unwrap()
                .len(),
            12 * 512
        );
    }
    let tiles = std::fs::read(out.join("sprites.bin")).unwrap();
    assert_eq!(tiles.len() % 32, 0);
    // The hero's block, a slot for the one that walks and one per still
    // pose; the timer, the rain and the animation box at the end.
    assert_eq!(sprite["place"][0][0], json!({"hero": true}));
    assert!(sprite["timer"].is_array());
    // Its two colours, each at one entry of its palette.
    assert_eq!(sprite["timer_mask"].as_u64().unwrap().count_ones(), 2);
    assert_ne!(sprite["rain"][0], json!(0));
    assert!(sprite["animation"]["base"].as_u64().unwrap() > 0);
    // Where the hero starts: the open cell nearest the centre with no event.
    assert_eq!(answer["start"], json!([3, 2]));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A map whose battle animation box is what makes it not fit any VRAM layout
/// comes out without the box and says so, instead of being cut.
#[test]
fn a_map_whose_animation_box_does_not_fit_loses_the_box() {
    let dir = scratch("box-does-not-fit");
    let (dump, pictures) = game(&dir);
    // Converting again looks at the common events.
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    let body = |animation: bool, layouts: Value| {
        json!({
            "map": 7, "names": [],
            "test_event": false, "leaders": [1, 2],
            "pages": [{"event": 1, "page": 0, "trigger": 3, "compiles": true,
                       "route_targets": [2], "own_route": false, "turns": false}],
            "route_graphics": [], "also_walk": [],
            "timer": pictures.join("System/system.png"), "rain": true, "picture": null,
            "battle_animation": animation, "singles": [["Hero", 0]], "palette_weight": {},
            "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
            "layouts": layouts, "window_colors": 13,
        })
    };
    let ask_map = |name: &str, body: Value| {
        let path = dir.join(format!("{name}.json"));
        std::fs::write(&path, body.to_string()).unwrap();
        let out = dir.join(name);
        common::map(&dump, &pictures, &path, &out);
        let answer: Value =
            serde_json::from_str(&std::fs::read_to_string(out.join("map.json")).unwrap()).unwrap();
        (
            answer,
            std::fs::read(out.join("sprites.bin")).unwrap().len() / 32,
        )
    };
    let (_, without) = ask_map("plain", body(false, json!([])));
    // Room for everything but the box, which is 64 tiles.
    let layouts = json!([[1000, without, 1000]]);
    let (answer, tiles) = ask_map("asked", body(true, layouts));
    assert!(
        answer["sprite"]["animation"].is_null(),
        "{}",
        answer["sprite"]["animation"]
    );
    assert_eq!(tiles, without);
    let notes: Vec<&str> = answer["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap())
        .collect();
    assert!(
        notes
            .iter()
            .any(|n| n.contains("WARNING, battle animations aren't drawn here")),
        "{notes:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The question `command` —`bakeable` or `split`, see
/// [`inspect`]— on `body`: its JSON answer.
fn ask(command: &str, dump: &Path, pictures: &Path, body: Value) -> Value {
    let (game, request) = inspect::partial(dump, pictures, &body);
    let answer = match command {
        "bakeable" => inspect::bakeable_report(&game, &request),
        "split" => inspect::split_report(
            &game,
            &request,
            body["palettes"]
                .as_u64()
                .expect("`palettes`, how many the split gets") as usize,
        ),
        _ => panic!("no question {command}"),
    };
    answer.unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn bakeable_says_what_is_baked_and_why_it_is_safe() {
    let dir = scratch("bakeable");
    let (dump, pictures) = game(&dir);
    let answer = ask("bakeable", &dump, &pictures, json!({"map": 7, }));
    let baked = answer["baked"].as_array().unwrap();
    assert_eq!(baked.len(), 1);
    let b = &baked[0];
    assert_eq!(
        (b["event"].clone(), b["cell"].clone(), b["tile"].clone()),
        (json!(0), json!(7), json!(10005))
    );
    // What the row imposed is what the table says once the tile is in.
    assert_eq!(b["imposed"], b["after"]);
    assert!(b["alphas"].as_array().unwrap().iter().all(|a| a == 255));
    assert!(answer["tile_zero"]
        .as_array()
        .unwrap()
        .iter()
        .all(|a| a == 0));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An event some page moves or flashes is not baked, whichever way it is
/// named: the second of a `SwapEventLocations`, "this event" from its own
/// page, and the target of a battle animation.
#[test]
fn an_event_a_page_moves_is_not_baked() {
    for (name, mover, command) in [
        (
            "swapped-second",
            1,
            json!({"code": 10870, "indent": 0, "parameters": [4, 1], "string": ""}),
        ),
        (
            "swapped-first",
            1,
            json!({"code": 10870, "indent": 0, "parameters": [1, 4], "string": ""}),
        ),
        (
            "moves-itself",
            0,
            json!({"code": 10860, "indent": 0, "parameters": [10005, 0, 2, 2], "string": ""}),
        ),
        // A battle animation flashes its target's object: baked, the row
        // has none, and the flash fell on whoever has its palette bits.
        (
            "animates-itself",
            0,
            json!({"code": 11210, "indent": 0, "parameters": [1, 10005, 1, 0], "string": ""}),
        ),
        (
            "animated-by-id",
            1,
            json!({"code": 11210, "indent": 0, "parameters": [1, 1, 1, 0], "string": ""}),
        ),
    ] {
        let dir = scratch(&format!("not-baked-{name}"));
        let (dump, pictures) = game(&dir);
        let path = dump.join("maps/Map0007.json");
        let mut map: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        map["events"][mover]["pages"][0]["event_commands"] = json!([command]);
        std::fs::write(&path, map.to_string()).unwrap();
        let answer = ask("bakeable", &dump, &pictures, json!({"map": 7, }));
        assert_eq!(answer["baked"].as_array().unwrap().len(), 0, "{name}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn split_answers_with_the_palettes_it_is_given() {
    let dir = scratch("split");
    let (dump, pictures) = game(&dir);
    let answer = ask(
        "split",
        &dump,
        &pictures,
        json!({"map": 7, "leaders": [1], "palettes": 8}),
    );
    let owners: Vec<Value> = answer["palette_of"].as_array().unwrap().clone();
    assert!(owners.contains(&json!(["Hero", 0, 0])), "{owners:?}");
    assert_eq!(answer["leader_owned"], json!([0]));
    assert_eq!(answer["discarded"], json!([]));
    // With a single palette the leader, who is also an event here, does
    // not take it for itself: it would leave the other events none. It
    // shares it, and the tile goes in with it.
    let tight = ask(
        "split",
        &dump,
        &pictures,
        json!({"map": 7, "leaders": [1], "palettes": 1}),
    );
    assert_eq!(tight["shared_leaders"], json!([["Hero", 0]]));
    assert_eq!(tight["leader_owned"], json!([]));
    assert_eq!(tight["discarded"], json!([]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_test_event_goes_first() {
    let dir = scratch("test-event");
    let (dump, pictures) = game(&dir);
    let out = dir.join("out");
    common::map(&dump, &pictures, &request(&dir, &pictures, true), &out);
    let answer: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("map.json")).unwrap()).unwrap();
    let events: Vec<u64> = answer["npcs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["event"].as_u64().unwrap())
        .collect();
    assert_eq!(events, [1, 2, 3]);
    assert_eq!(answer["baked"], json!([[1, 7, 10005]]));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A leader whose CharSet is empty —the invisible hero some games start
/// with, an actor with no graphic at all— is a leader without a graphic,
/// like one pinned to a blank slot, and not a CharSet that is missing.
#[test]
fn a_leader_with_no_charset_has_no_graphic() {
    let dir = scratch("no-charset");
    let (dump, pictures) = game(&dir);
    std::fs::write(
        dump.join("db/actors.json"),
        json!([{"id": 1, "character_name": "Hero", "character_index": 0},
               {"id": 2, "character_name": "", "character_index": 0}])
        .to_string(),
    )
    .unwrap();
    let request = request(&dir, &pictures, false);
    let text = std::fs::read_to_string(&request).unwrap();
    std::fs::write(
        &request,
        text.replace("\"leaders\":[1,2]", "\"leaders\":[2,1]"),
    )
    .unwrap();
    let out = dir.join("out");
    common::map(&dump, &pictures, &request, &out);
    let answer: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("map.json")).unwrap()).unwrap();
    let notes: Vec<&str> = answer["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap())
        .collect();
    assert!(
        !notes.iter().any(|n| n.contains("can't find CharSet")),
        "{notes:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The game with its events renumbered as if some had been deleted in the
/// editor: the tile event is id 3, the hero-looking one 5 and the walker 8.
/// Requests still name them by index; the notes name them by id.
fn renumbered(dump: &Path) {
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for (event, id) in map["events"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip([3, 5, 8])
    {
        event["id"] = json!(id);
    }
    std::fs::write(&path, map.to_string()).unwrap();
}

fn notes_of(out: &Path) -> Vec<String> {
    let answer: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("map.json")).unwrap()).unwrap();
    answer["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_baked_note_names_the_event_by_its_id() {
    let dir = scratch("baked-id");
    let (dump, pictures) = game(&dir);
    renumbered(&dump);
    let out = dir.join("out");
    common::map(&dump, &pictures, &request(&dir, &pictures, false), &out);
    let notes = notes_of(&out);
    assert!(
        notes.contains(&"  map 7: 1 opaque event(s) baked into the map: 3".to_string()),
        "{notes:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// With the eight sprite palettes taken by CharSets of fifteen colours
/// each, the baked tile event is lent someone else's palette and goes back
/// to being a sprite: the note names it by its id.
#[test]
fn the_lent_baked_note_names_the_event_by_its_id() {
    let dir = scratch("lent-id");
    let (dump, pictures) = game(&dir);
    renumbered(&dump);
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    // Eight CharSets of fifteen colours no other has, on the free cells of
    // the top and bottom rows.
    for k in 0..8usize {
        let name = format!("Fill{k}");
        let sheet = picture_of(288, 256, |x, y| {
            let j = (x / 4 + y / 4) % 15;
            [(8 * (j + 1)) as u8, (128 + 8 * k) as u8, 8, 255]
        });
        write(&pictures.join(format!("CharSet/{name}.png")), &sheet);
        let (x, y) = (k % 6, if k < 6 { 0 } else { 3 });
        map["events"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": 10 + k, "x": x, "y": y, "pages": [page(&name, 0, 1, 0)]}));
    }
    std::fs::write(&path, map.to_string()).unwrap();
    let request = dir.join("request.json");
    std::fs::write(
        &request,
        json!({
            "map": 7, "names": [],
            "test_event": false, "leaders": [1], "pages": [],
            "route_graphics": [], "also_walk": [],
            "timer": null, "rain": false, "picture": null,
            "battle_animation": false, "singles": [], "palette_weight": {},
            "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
            "layouts": [], "window_colors": 13,
        })
        .to_string(),
    )
    .unwrap();
    let out = dir.join("out");
    common::map(&dump, &pictures, &request, &out);
    let notes = notes_of(&out);
    assert!(
        notes.contains(
            &"  map 7: event 3 is drawn with someone else's palette, so it isn't baked".to_string()
        ),
        "{notes:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Zounds' spikes, map 59: two groups of lower tiles, 94 and 95, swapped
/// through a lower tile 1 the map draws nowhere —95→1, 94→95, 1→94—, which
/// is how RM2k swaps two tiles. Tile 1's 8x8 cells are in VRAM only if
/// something draws it, so the map is converted with a row below it that
/// does, and the row is cut off again: the map keeps its cells, and every
/// substitution has its blocks.
///
/// And tile 1 draws exactly like the floor, tile 0, as in Zounds: the two
/// cannot share a block, or the console's swap of tile 1's block —which it
/// does wherever the block is— would turn the floor into spikes.
#[test]
fn a_tile_the_map_does_not_draw_is_drawn_below_it_for_a_substitution() {
    let dir = scratch("undrawn-tile");
    let (dump, pictures) = game(&dir);
    let (fx, fy) = common_origin(0);
    let (ox, oy) = common_origin(1);
    let (zx, zy) = common_origin(144);
    let floor_like = picture_of(480, 256, |x, y| {
        let (mut x, mut y) = (x as i32, y as i32);
        if (zx..zx + 16).contains(&x) && (zy..zy + 16).contains(&y) {
            return [0, 0, 0, 0];
        }
        if (ox..ox + 16).contains(&x) && (oy..oy + 16).contains(&y) {
            (x, y) = (x - ox + fx, y - oy + fy);
        }
        let k = (x / 4 + y / 4) % 7;
        [(k * 36) as u8, (k * 20) as u8, (200 - k * 24) as u8, 255]
    });
    write(&pictures.join("ChipSet/tiles.png"), &floor_like);
    let row = |tiles: [&str; 6]| tiles.concat();
    let lower = [
        row(["  5094", "  5094", "  5095", "  5095", "  5000", "  5000"]),
        row(["  5000"; 6]),
        row(["  5000"; 6]),
        row(["  5000"; 6]),
    ];
    let upper: Vec<String> = (0..4).map(|_| [" 10000"; 6].concat()).collect();
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# 6x4\n# lower\n{}\n# upper\n{}\n",
            lower.join("\n"),
            upper.join("\n")
        ),
    )
    .unwrap();
    let ring = json!([[false, 95, 1], [false, 94, 95], [false, 1, 94]]);
    let body = json!({
        "map": 7, "names": [],
        "test_event": false, "leaders": [1, 2],
        "pages": [], "route_graphics": [], "also_walk": [],
        "timer": pictures.join("System/system.png"), "rain": false, "picture": null,
        "battle_animation": false, "singles": [["Hero", 0]], "palette_weight": {},
        "dither": "five_of_eight", "substitutions": ring, "common_substitutions": [],
        "layouts": [], "window_colors": 13,
    });
    let path = dir.join("request.json");
    std::fs::write(&path, body.to_string()).unwrap();
    let out = dir.join("out");
    common::map(&dump, &pictures, &path, &out);
    let answer: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("map.json")).unwrap()).unwrap();
    let subs = &answer["substitutions"];
    assert_eq!(subs["missing"], json!([]), "{subs}");
    let table = subs["table"].as_array().unwrap();
    let pairs = |k: usize| -> Vec<(u64, u64)> {
        let p = table[k][3]
            .as_array()
            .unwrap_or_else(|| panic!("{}", table[k]));
        p.iter()
            .map(|p| (p[0].as_u64().unwrap(), p[1].as_u64().unwrap()))
            .collect()
    };
    let (b95, b1) = pairs(0)[0];
    let (b94, to95) = pairs(1)[0];
    let (from1, to94) = pairs(2)[0];
    assert_eq!((to95, from1, to94), (b95, b1, b94));
    // Three distinct blocks, or the runtime's table, which matches by
    // value, could not tell the groups apart.
    assert!(b1 != b94 && b1 != b95 && b94 != b95, "{table:?}");

    // And the map is the map: the extra row is not in its cells.
    let layers: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap()).unwrap();
    assert_eq!(layers["blocks"]["cells"].as_array().unwrap().len(), 24);
    assert_eq!(layers["passability"].as_array().unwrap().len(), 24);
    assert_eq!(layers["background"]["tilemap"].as_array().unwrap().len(), 8);
    let floor = layers["blocks"]["cells"][23].as_u64().unwrap();
    assert!(
        floor != b1,
        "the floor is block {floor}, the one tile 1 swaps: {table:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A Blurred Line's Lashe City, map 8: its panorama is never seen —the map
/// covers it everywhere, so it goes hidden and the map is drawn as one
/// without it—, and its still events go into the background as on a map
/// with no panorama: the panorama is no reason to keep them objects.
#[test]
fn a_still_event_goes_into_the_background_of_a_map_that_hides_its_panorama() {
    let dir = scratch("posed-hidden-panorama");
    let (dump, pictures) = game(&dir);
    // A CharSet whose poses stay inside their 16x16 cell.
    let small = picture_of(288, 256, |x, y| {
        let (px, py) = (x % 24, y % 32);
        if (4..20).contains(&px) && (16..32).contains(&py) {
            [200, (x * 3 % 256) as u8, 40, 255]
        } else {
            [0, 0, 0, 0]
        }
    });
    write(&pictures.join("CharSet/Small.png"), &small);
    write(
        &pictures.join("Panorama/pano.png"),
        &picture_of(320, 240, |_, _| [10, 200, 10, 255]),
    );
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["parallax_flag"] = json!(true);
    map["parallax_name"] = json!("pano");
    map["events"] = json!([{"id": 6, "x": 2, "y": 2, "pages": [page("Small", 0, 0, 0)]}]);
    std::fs::write(&path, map.to_string()).unwrap();
    // The common events, which the choice reads for what moves "this event".
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    let body = json!({
        "map": 7, "names": [],
        "test_event": false, "leaders": [1],
        "pages": [], "route_graphics": [], "also_walk": [],
        "timer": null, "rain": false, "picture": null,
        "battle_animation": false, "singles": [], "palette_weight": {},
        "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
        "layouts": [], "window_colors": 13, "posed_stills": true,
        "panorama": {"layouts": [[3, 256, 384, 1, 576]], "baked_tiles": 544},
    });
    let request = dir.join("request.json");
    std::fs::write(&request, body.to_string()).unwrap();
    let out = dir.join("out");
    common::map(&dump, &pictures, &request, &out);
    let notes = notes_of(&out);
    let layers: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap()).unwrap();
    assert_eq!(layers["panorama_way"], json!("hidden"), "{notes:?}");
    assert!(
        notes.contains(
            &"  map 7: 1 still event(s) drawn into the background, a block per pose: 6".to_string()
        ),
        "{notes:?}"
    );
    // And the map is the map: the pose's row is not in its cells.
    assert_eq!(layers["blocks"]["cells"].as_array().unwrap().len(), 24);
    assert_eq!(layers["background"]["tilemap"].as_array().unwrap().len(), 8);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A still event on a map whose panorama shows goes into the background
/// only if the project asks for it too —`posed_over_panoramas`, the
/// converter's `[graphics] baked_events_over_panoramas`—, on every way that
/// converts the map with the rows of its poses —baked, which this small
/// still map goes when the way is not forced, mode 3, flattened and mode
/// 1—, and only on a cell that hides the panorama: one on the cell it shows
/// through stays an object.
#[test]
fn a_still_event_goes_into_the_background_over_a_panorama_that_shows_if_asked() {
    let dir = scratch("posed-seen-panorama");
    let (dump, pictures) = game(&dir);
    // Lower tile 5001 draws nothing: the panorama shows on its cell.
    let (zx, zy) = common_origin(144);
    let (tx, ty) = common_origin(1);
    let tiles = picture_of(480, 256, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let empty = |ox: i32, oy: i32| (ox..ox + 16).contains(&x) && (oy..oy + 16).contains(&y);
        if empty(zx, zy) || empty(tx, ty) {
            [0, 0, 0, 0]
        } else {
            let k = (x / 4 + y / 4) % 7;
            [(k * 36) as u8, (k * 20) as u8, (200 - k * 24) as u8, 255]
        }
    });
    write(&pictures.join("ChipSet/tiles.png"), &tiles);
    let small = picture_of(288, 256, |x, y| {
        let (px, py) = (x % 24, y % 32);
        if (4..20).contains(&px) && (16..32).contains(&py) {
            [200, (x * 3 % 256) as u8, 40, 255]
        } else {
            [0, 0, 0, 0]
        }
    });
    write(&pictures.join("CharSet/Small.png"), &small);
    write(
        &pictures.join("Panorama/pano.png"),
        &picture_of(320, 240, |x, _| [10, 200, (x % 2 * 40) as u8, 255]),
    );
    let mut lower: Vec<String> = (0..4).map(|_| ["  5000"; 6].concat()).collect();
    lower[0] = format!("  5001{}", ["  5000"; 5].concat());
    let upper: Vec<String> = (0..4).map(|_| [" 10000"; 6].concat()).collect();
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# 6x4\n# lower\n{}\n# upper\n{}\n",
            lower.join("\n"),
            upper.join("\n")
        ),
    )
    .unwrap();
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["parallax_flag"] = json!(true);
    map["parallax_name"] = json!("pano");
    map["events"] = json!([
        {"id": 6, "x": 2, "y": 2, "pages": [page("Small", 0, 0, 0)]},
        {"id": 7, "x": 0, "y": 0, "pages": [page("Small", 1, 0, 0)]},
    ]);
    std::fs::write(&path, map.to_string()).unwrap();
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    let texts = std::cell::Cell::new(false);
    let run = |way: Value, over: bool| -> (Value, Vec<String>) {
        let mut body = json!({
            "map": 7, "names": [],
            "test_event": false, "leaders": [1],
            "pages": [], "route_graphics": [], "also_walk": [],
            "timer": null, "rain": false, "picture": null,
            "battle_animation": false, "singles": [], "palette_weight": {},
            "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
            "layouts": [], "window_colors": 13, "posed_stills": true,
            "posed_over_panoramas": over,
            "panorama": {"layouts": [[3, 256, 384, 1, 576], [1, 512, 384, 64, 256]],
                         "baked_tiles": 544, "way": way},
        });
        if texts.get() {
            body["panorama"]["texts"] = json!([{"position": 2, "dodges": false, "lines": 1,
                "longest": 4, "panned": false, "elsewhere": false}]);
        }
        let request = dir.join("request.json");
        std::fs::write(&request, body.to_string()).unwrap();
        let out = dir.join("out");
        let _ = std::fs::remove_dir_all(&out);
        common::map(&dump, &pictures, &request, &out);
        let layers: Value =
            serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap())
                .unwrap();
        (layers, notes_of(&out))
    };
    let went =
        "  map 7: 1 still event(s) drawn into the background, a block per pose: 6".to_string();
    let through =
        "  map 7: 1 event(s) stay objects, the panorama shows through a cell it is drawn on: 7"
            .to_string();
    // Without the project asking, the panorama keeps them objects.
    let (layers, notes) = run(Value::Null, false);
    assert_eq!(layers["panorama_way"], json!("baked"), "{notes:?}");
    assert!(
        !notes
            .iter()
            .any(|n| n.contains("drawn into the background")),
        "{notes:?}"
    );
    for (way, name) in [
        (Value::Null, "baked"),
        (json!("mode3"), "mode3"),
        (json!("flattened"), "flattened"),
        (json!("mode1"), "mode1"),
    ] {
        let (layers, notes) = run(way, true);
        assert_eq!(layers["panorama_way"], json!(name), "{notes:?}");
        assert!(notes.contains(&went), "{name}: {notes:?}");
        assert!(notes.contains(&through), "{name}: {notes:?}");
        // And the map is the map: the poses' rows are not in its cells.
        assert_eq!(
            layers["blocks"]["cells"].as_array().unwrap().len(),
            24,
            "{name}"
        );
        assert_eq!(
            layers["background"]["tilemap"].as_array().unwrap().len(),
            8,
            "{name}"
        );
    }
    // What a message without its background is over is the same with them
    // drawn there: on a map that loops, the panorama anywhere.
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["scroll_type"] = json!(3);
    std::fs::write(&path, map.to_string()).unwrap();
    texts.set(true);
    for over in [false, true] {
        let (layers, notes) = run(json!("mode3"), over);
        assert_eq!(notes.contains(&went), over, "{notes:?}");
        assert_eq!(layers["texts_over"], json!([7]), "drawn there: {over}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A panorama that scrolls on its own gets a layer, and one of a single colour
/// at the console's 15 bits does not: it is the same wherever it moves, so it
/// is baked into the background, though its layer would have fitted.
#[test]
fn a_panorama_of_one_colour_takes_no_layer() {
    let dir = scratch("flat-panorama");
    let (dump, pictures) = game(&dir);
    // Lower tile 5001 and upper tile 10000 draw nothing.
    let empty = [common_origin(144), common_origin(1)];
    let tiles = picture_of(480, 256, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let within = |o: i32, at: i32| (o..o + 16).contains(&at);
        if empty.iter().any(|&(ox, oy)| within(ox, x) && within(oy, y)) {
            [0, 0, 0, 0]
        } else {
            [(x / 4 % 7 * 36) as u8, 40, 200, 255]
        }
    });
    write(&pictures.join("ChipSet/tiles.png"), &tiles);
    let lower: Vec<String> = (0..4)
        .map(|y| [["  5001", "  5000"][y % 2]; 6].concat())
        .collect();
    let upper: Vec<String> = (0..4).map(|_| [" 10000"; 6].concat()).collect();
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# 6x4\n# lower\n{}\n# upper\n{}\n",
            lower.join("\n"),
            upper.join("\n")
        ),
    )
    .unwrap();
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for (key, value) in [
        ("parallax_flag", json!(true)),
        ("parallax_name", json!("pano")),
        ("parallax_loop_x", json!(true)),
        ("parallax_auto_loop_x", json!(true)),
        ("parallax_sx", json!(3)),
        ("events", json!([])),
    ] {
        map[key] = value;
    }
    std::fs::write(&path, map.to_string()).unwrap();
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    let way = |green: fn(usize) -> u8| -> Value {
        write(
            &pictures.join("Panorama/pano.png"),
            &picture_of(320, 240, |x, _| [164, green(x), 0, 255]),
        );
        let body = json!({
            "map": 7, "names": [],
            "test_event": false, "leaders": [1],
            "pages": [], "route_graphics": [], "also_walk": [],
            "timer": null, "rain": false, "picture": null,
            "battle_animation": false, "singles": [], "palette_weight": {},
            "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
            "layouts": [], "window_colors": 13,
            "panorama": {"layouts": [[3, 256, 384, 1, 576]], "baked_tiles": 544},
        });
        let request = dir.join("request.json");
        std::fs::write(&request, body.to_string()).unwrap();
        let out = dir.join("out");
        let _ = std::fs::remove_dir_all(&out);
        common::map(&dump, &pictures, &request, &out);
        let layers: Value =
            serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap())
                .unwrap();
        layers["panorama_way"].clone()
    };
    assert_eq!(way(|_| 0), json!("baked"));
    // Two shades that are one at 15 bits.
    assert_eq!(way(|x| (x % 2) as u8), json!("baked"));
    assert_eq!(way(|x| (x % 2 * 8) as u8), json!("mode3"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `baked_events_nudge`: a still event whose poses are drawn a pixel right
/// and two up of its cell —A Blurred Line's chests, `BLObjs` character 2—
/// goes into the background moved back into its cell when the request
/// allows two pixels, and the log says by how much; with one, or with the
/// request not saying, it stays an object, and says why.
#[test]
fn a_still_event_drawn_a_little_past_its_cell_goes_in_shifted() {
    let convert = |offset: Option<i32>| -> Vec<String> {
        let dir = scratch(&format!("posed-offset-{offset:?}"));
        let (dump, pictures) = game(&dir);
        // Each pose a 16x16 square from (5, 14) of its 24x32 frame.
        let off = picture_of(288, 256, |x, y| {
            let (px, py) = (x % 24, y % 32);
            if (5..21).contains(&px) && (14..30).contains(&py) {
                [200, (x * 3 % 256) as u8, 40, 255]
            } else {
                [0, 0, 0, 0]
            }
        });
        write(&pictures.join("CharSet/Off.png"), &off);
        let path = dump.join("maps/Map0007.json");
        let mut map: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        map["events"] = json!([{"id": 6, "x": 2, "y": 2, "pages": [page("Off", 0, 0, 0)]}]);
        std::fs::write(&path, map.to_string()).unwrap();
        std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
        let mut body = json!({
            "map": 7, "names": [],
            "test_event": false, "leaders": [1],
            "pages": [], "route_graphics": [], "also_walk": [],
            "timer": null, "rain": false, "picture": null,
            "battle_animation": false, "singles": [], "palette_weight": {},
            "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
            "layouts": [], "window_colors": 13, "posed_stills": true,
        });
        if let Some(n) = offset {
            body["baked_events_nudge"] = json!(n);
        }
        let request = dir.join("request.json");
        std::fs::write(&request, body.to_string()).unwrap();
        let out = dir.join("out");
        common::map(&dump, &pictures, &request, &out);
        let notes = notes_of(&out);
        std::fs::remove_dir_all(&dir).unwrap();
        notes
    };
    let shifted = convert(Some(2));
    assert!(
        shifted.contains(
            &"  map 7: 1 still event(s) drawn into the background, a block per pose: 6".to_string()
        ),
        "{shifted:?}"
    );
    assert!(
        shifted.contains(
            &"  map 7: 1 of them shifted into their cell, in pixels: 6 by (-1, +2)".to_string()
        ),
        "{shifted:?}"
    );
    for strict in [convert(Some(1)), convert(None)] {
        assert!(
            strict.contains(
                &"  map 7: 1 event(s) stay objects, a pose is drawn past its cell: 6".to_string()
            ),
            "{strict:?}"
        );
    }
}

/// Converts map 7 with `events` drawn by two CharSets —`Fits`, whose poses
/// fit their cell, and `Off`, drawn a pixel right and two up of it— with
/// still events into the background and a nudge of 2, and the background's
/// tiles capped by `room`. The notes, and how many tiles the background
/// took.
fn baked_with(name: &str, events: Value, room: Option<usize>) -> (Vec<String>, u64) {
    let dir = scratch(name);
    let (dump, pictures) = game(&dir);
    let sheet = |x0: usize, y0: usize, tint: u8| {
        picture_of(288, 256, move |x, y| {
            let (px, py) = (x % 24, y % 32);
            if (x0..x0 + 16).contains(&px) && (y0..y0 + 16).contains(&py) {
                // A drawing of its own in every 8x8 tile of the cell.
                [
                    tint,
                    ((px * 13 + py * 7) % 4 * 60) as u8,
                    ((px + py) % 2 * 90) as u8,
                    255,
                ]
            } else {
                [0, 0, 0, 0]
            }
        })
    };
    write(&pictures.join("CharSet/Fits.png"), &sheet(4, 16, 240));
    write(&pictures.join("CharSet/Off.png"), &sheet(5, 14, 16));
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["events"] = events;
    std::fs::write(&path, map.to_string()).unwrap();
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    let layouts = room.map_or(json!([]), |r| json!([[r, 512, 512]]));
    let body = json!({
        "map": 7, "names": [],
        "test_event": false, "leaders": [1],
        "pages": [], "route_graphics": [], "also_walk": [],
        "timer": null, "rain": false, "picture": null,
        "battle_animation": false, "singles": [], "palette_weight": {},
        "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
        "layouts": layouts, "window_colors": 13, "posed_stills": true,
        "baked_events_nudge": 2,
    });
    let request = dir.join("request.json");
    std::fs::write(&request, body.to_string()).unwrap();
    let out = dir.join("out");
    common::map(&dump, &pictures, &request, &out);
    let notes = notes_of(&out);
    let layers: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    (notes, layers["background"]["tiles"].as_u64().unwrap())
}

/// With room for only some of them, the events that fit their cell as
/// they are go in before the shifted ones, even if the shifted ones are
/// more: the nudge never leaves out an event that went in without it.
#[test]
fn a_shifted_event_never_takes_the_place_of_one_that_fits_as_it_is() {
    let fits = json!({"id": 2, "x": 1, "y": 1, "pages": [page("Fits", 0, 0, 0)]});
    let off = |id: i32, x: i32| json!({"id": id, "x": x, "y": 2, "pages": [page("Off", 0, 0, 0)]});
    // Each alone, to know the room each takes.
    let (_, with_fits) = baked_with("tiers-fits", json!([fits.clone()]), None);
    let (_, with_off) = baked_with("tiers-off", json!([off(3, 3), off(4, 4)]), None);
    let room = with_fits.max(with_off) as usize;
    let (notes, _) = baked_with(
        "tiers-both",
        json!([fits, off(3, 3), off(4, 4)]),
        Some(room),
    );
    assert!(
        notes.contains(
            &"  map 7: 1 still event(s) drawn into the background, a block per pose: 2".to_string()
        ),
        "room {room}: {notes:?}"
    );
    assert!(
        notes.contains(
            &"  map 7: 2 still event(s) stay objects: drawn into the background they move its colours or its tiles past the layouts: 3, 4".to_string()
        ),
        "room {room}: {notes:?}"
    );
}

/// A veil over a panorama of the map's own that is seen —one that scrolls
/// on its own, on a map that draws nothing above the hero, which would go
/// mode 3— goes `veiled`, if the request has a layout of mode 5: the map at
/// 4 bits, the panorama in that layout's mode, and the veil in BG3, at 2
/// bits, in no more tiles than the request leaves it. Without that layout,
/// or with a veil that has holes, the map goes mode 3, and why it did not go
/// veiled is among what it tried.
#[test]
fn a_veil_over_a_panorama_that_is_seen_goes_in_bg3() {
    let dir = scratch("veiled");
    let (dump, pictures) = game(&dir);
    let (zx, zy) = common_origin(144);
    let (tx, ty) = common_origin(1);
    let tiles = picture_of(480, 256, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let empty = |ox: i32, oy: i32| (ox..ox + 16).contains(&x) && (oy..oy + 16).contains(&y);
        if empty(zx, zy) || empty(tx, ty) {
            [0, 0, 0, 0]
        } else {
            let k = (x / 4 + y / 4) % 7;
            [(k * 36) as u8, (k * 20) as u8, (200 - k * 24) as u8, 255]
        }
    });
    write(&pictures.join("ChipSet/tiles.png"), &tiles);
    write(
        &pictures.join("Panorama/pano.png"),
        &picture_of(320, 240, |x, y| {
            [10, (y % 5 * 40) as u8, (x % 3 * 40) as u8, 255]
        }),
    );
    let veil = pictures.join("Picture/mist.png");
    write(
        &veil,
        &picture_of(320, 240, |x, y| {
            let k = ((x / 9 + y / 7) % 20) as u8;
            [60 + k * 7, 70 + k * 7, 110 + k * 6, 255]
        }),
    );
    let mut lower: Vec<String> = (0..4).map(|_| ["  5000"; 6].concat()).collect();
    lower[0] = format!("  5001{}", ["  5000"; 5].concat());
    let upper: Vec<String> = (0..4).map(|_| [" 10000"; 6].concat()).collect();
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# 6x4\n# lower\n{}\n# upper\n{}\n",
            lower.join("\n"),
            upper.join("\n")
        ),
    )
    .unwrap();
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["parallax_flag"] = json!(true);
    map["parallax_name"] = json!("pano");
    map["parallax_loop_x"] = json!(true);
    map["parallax_auto_loop_x"] = json!(true);
    map["parallax_sx"] = json!(2);
    map["events"] = json!([]);
    std::fs::write(&path, map.to_string()).unwrap();
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    let tried = |l: &Value| -> String { l["panorama_tried"].to_string() };
    let run_dithered = |layouts: Value, holed: bool, shared: usize, dither: &str| -> Value {
        let mut body = json!({
            "map": 7, "names": [],
            "test_event": false, "leaders": [1],
            "pages": [], "route_graphics": [], "also_walk": [],
            "timer": null, "rain": false, "picture": null,
            "battle_animation": false, "singles": [], "palette_weight": {},
            "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
            "layouts": [], "window_colors": 13,
            "panorama": {"layouts": layouts, "baked_tiles": 544, "way": null,
                         "veil": {"name": "mist", "path": veil, "size": [256, 224],
                                  "tone": [100, 100, 100, 100], "holed": holed},
                         "veil_tiles": shared},
        });
        if !dither.is_empty() {
            body["panorama"]["veil_dither"] = json!(dither);
        }
        let request = dir.join("request.json");
        std::fs::write(&request, body.to_string()).unwrap();
        let out = dir.join("out");
        let _ = std::fs::remove_dir_all(&out);
        common::map(&dump, &pictures, &request, &out);
        let layers: Value =
            serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap())
                .unwrap();
        if layers["panorama_way"] == json!("veiled") {
            let tiles = std::fs::read(out.join("veil.bin")).unwrap();
            let count = layers["panorama"]["veil_bg3"]["tiles"].as_u64().unwrap();
            assert_eq!(tiles.len(), count as usize * 16);
        }
        layers
    };
    let run_in = |layouts: Value, holed: bool, shared: usize| -> Value {
        run_dithered(layouts, holed, shared, "")
    };
    // The region the map and the veil share, as the layout has it: 1024
    // 2-bit tiles, the veil's after the map's —`VeilPieces` in
    // rm2k-snes-mapdata—.
    let run = |layouts: Value, holed: bool| run_in(layouts, holed, 1024);
    let both = json!([[3, 256, 384, 1, 576], [5, 256, 256, 1, 576]]);
    let layers = run(both.clone(), false);
    assert_eq!(layers["panorama_way"], json!("veiled"));
    assert_eq!(layers["panorama"]["mode"], json!(5));
    assert_eq!(layers["background"]["bpp"], json!(4));
    let units = layers["background"]["tiles"].as_u64().unwrap();
    let veil = &layers["panorama"]["veil_bg3"];
    let count = veil["tiles"].as_u64().unwrap();
    assert!(count > 1 && count + units * 4 <= 1024, "{units} {veil}");
    // Dithered when the request asks, `veil_dither`: the same colours, kept
    // from as many, in other tiles; and the map under it as it was.
    for dither in ["ordered", "diffused"] {
        let dithered = run_dithered(both.clone(), false, 1024, dither);
        assert_eq!(dithered["panorama_way"], json!("veiled"));
        let d = &dithered["panorama"]["veil_bg3"];
        assert_eq!((&d["kept"], &d["colors"]), (&veil["kept"], &veil["colors"]));
        assert_ne!(d["tilemap"], veil["tilemap"], "{dither}");
        assert_eq!(dithered["background"], layers["background"], "{dither}");
    }
    // A smaller region, which moves the split: the veil gets what the map
    // leaves, and groups its cells tighter to fit it.
    let room = 64;
    let small = run_in(both.clone(), false, units as usize * 4 + room);
    assert_eq!(small["panorama_way"], json!("veiled"));
    let fewer = small["panorama"]["veil_bg3"]["tiles"].as_u64().unwrap();
    assert!(
        fewer > 1 && fewer <= room as u64 && fewer < count,
        "{fewer} {count}"
    );
    // And one the map alone fills: the veil does not fit, and the map goes
    // another way, saying why.
    let full = run_in(both.clone(), false, units as usize * 4 + 1);
    assert_eq!(full["panorama_way"], json!("mode3"));
    assert!(
        tried(&full).contains("leaves the veil 1 of"),
        "{}",
        tried(&full)
    );
    // 256x224, every cell in BG3's palettes 4 to 7.
    let tilemap = veil["tilemap"].as_array().unwrap();
    assert_eq!(
        (tilemap.len(), tilemap[0].as_array().unwrap().len()),
        (28, 32)
    );
    assert!(tilemap
        .iter()
        .flat_map(|r| r.as_array().unwrap())
        .all(|e| (4..8).contains(&((e.as_u64().unwrap() >> 10) & 7))));
    // Its colours go in the background's, which reach past entry 31.
    let cgram = layers["background"]["cgram"].as_array().unwrap();
    assert!(cgram.len() >= 32 - 15, "{}", cgram.len());
    let layers = run(json!([[3, 256, 384, 1, 576]]), false);
    assert_eq!(layers["panorama_way"], json!("mode3"));
    assert!(
        tried(&layers).contains("veiled: there is no layout"),
        "{}",
        tried(&layers)
    );
    assert!(layers["panorama"].get("veil_bg3").is_none());
    let layers = run(both, true);
    assert_eq!(layers["panorama_way"], json!("mode3"));
    assert!(tried(&layers).contains("has holes"), "{}", tried(&layers));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A veil's map —one with no panorama of its own, under a picture over the
/// whole screen— goes over mode 1 only when the request asks for it,
/// `under_the_veil`: the ground at 4 bits in BG1, the layer above in BG2,
/// the veil a mode-1 panorama in BG3. Asked, it goes so or the stage says
/// no and why —a veil with holes, a ground the layout does not hold, no
/// veil at all—, never flattened instead: the project asked for it.
#[test]
fn a_veil_goes_over_mode1_when_asked_or_says_why_not() {
    let dir = scratch("veil-over-mode1");
    let (dump, pictures) = game(&dir);
    let veil = pictures.join("Picture/mist.png");
    write(
        &veil,
        &picture_of(320, 240, |x, y| {
            let k = ((x / 9 + y / 7) % 20) as u8;
            [60 + k * 7, 70 + k * 7, 110 + k * 6, 255]
        }),
    );
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["events"] = json!([]);
    std::fs::write(&path, map.to_string()).unwrap();
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    let flat = json!([[3, 256, 384, 1, 576]]);
    // And the veil over mode 1's own, `WINDOW_PANORAMA_M1_VEIL` in
    // rm2k-snes-mapdata.
    let own = json!([[3, 256, 384, 1, 576], [1, 128, 256, 256, 1024]]);
    let ask_dithered =
        |layouts: &Value, veiled: bool, holed: bool, under: &str, dither: &str| -> PathBuf {
            let mut panorama = json!({"layouts": layouts, "baked_tiles": 544, "way": null});
            if !dither.is_empty() {
                panorama["veil_dither"] = json!(dither);
            }
            if veiled {
                panorama["veil"] = json!({"name": "mist", "path": veil, "size": [256, 224],
                                      "tone": [100, 100, 100, 100], "holed": holed});
            }
            if !under.is_empty() {
                panorama["under_the_veil"] = json!(under);
            }
            let body = json!({
                "map": 7, "names": [],
                "test_event": false, "leaders": [1],
                "pages": [], "route_graphics": [], "also_walk": [],
                "timer": null, "rain": false, "picture": null,
                "battle_animation": false, "singles": [], "palette_weight": {},
                "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
                "layouts": [], "window_colors": 13, "panorama": panorama,
            });
            let request = dir.join("request.json");
            std::fs::write(&request, body.to_string()).unwrap();
            request
        };
    let ask = |layouts: &Value, veiled: bool, holed: bool, under: &str| -> PathBuf {
        ask_dithered(layouts, veiled, holed, under, "")
    };
    let layers = |request: &Path| -> Value {
        let out = dir.join("out");
        let _ = std::fs::remove_dir_all(&out);
        common::map(&dump, &pictures, request, &out);
        serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap()).unwrap()
    };
    // Unasked, flattened, as every veil's map was.
    let plain = layers(&ask(&own, true, false, ""));
    assert_eq!(plain["panorama_way"], json!("flattened"));
    // Asked, over mode 1: the veil is the map's panorama, in mode 1.
    let over = layers(&ask(&own, true, false, "mode1"));
    assert_eq!(over["panorama_way"], json!("mode1"));
    assert_eq!(over["panorama"]["mode"], json!(1));
    assert_eq!(over["panorama"]["veil"], json!(true));
    assert_eq!(over["background"]["bpp"], json!(4));
    // Dithered when asked: the same palettes and backdrop, other tiles.
    for dither in ["ordered", "diffused"] {
        let d = layers(&ask_dithered(&own, true, false, "mode1", dither));
        assert_eq!(d["panorama_way"], json!("mode1"));
        for same in ["cgram", "backdrop", "kept"] {
            assert_eq!(
                d["panorama"][same], over["panorama"][same],
                "{dither} {same}"
            );
        }
        assert_ne!(
            d["panorama"]["tilemap"], over["panorama"]["tilemap"],
            "{dither}"
        );
    }
    // And the stage says no, saying why.
    let refused = |request: PathBuf, why: &str| {
        let said = common::try_map(&dump, &pictures, &request).unwrap_err();
        assert!(
            said.contains("asked for its veil over mode 1") && said.contains(why),
            "{said}"
        );
    };
    refused(ask(&own, true, true, "mode1"), "its veil has holes");
    refused(
        ask(&flat, true, false, "mode1"),
        "there is no layout for mode 1",
    );
    refused(
        ask(&json!([[1, 0, 256, 256, 1024]]), true, false, "mode1"),
        "its ground at 4 bits spends",
    );
    refused(ask(&own, false, false, "mode1"), "it has no veil");
    // And a map with a panorama of its own that it covers everywhere,
    // which goes hidden and leaves the veil in its place —Vampires Dawn's
    // Schauerwald—: seen with its panorama first, then without, under the
    // veil, over mode 1 as asked.
    write(
        &pictures.join("Panorama/pano.png"),
        &picture_of(320, 240, |x, y| {
            [10, (y % 5 * 40) as u8, (x % 3 * 40) as u8, 255]
        }),
    );
    map["parallax_flag"] = json!(true);
    map["parallax_name"] = json!("pano");
    std::fs::write(&path, map.to_string()).unwrap();
    let hidden = layers(&ask(&own, true, false, "mode1"));
    assert_eq!(hidden["panorama_way"], json!("mode1"));
    assert_eq!(hidden["panorama"]["veil"], json!(true));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A ChipSet with no graphic and a panorama turned on with no name: RM2k
/// and EasyRPG draw neither, and the screen is black under the events. The
/// map is converted —no tile drawn, no panorama— instead of looking up a
/// file called "".
#[test]
fn a_chipset_and_a_panorama_without_a_name_draw_nothing() {
    let dir = scratch("nameless");
    let (dump, pictures) = game(&dir);
    std::fs::write(
        dump.join("db/chipsets.json"),
        json!([{"id": 2, "chipset_name": "", "passable_data_lower": vec![15u8; 162],
                "passable_data_upper": vec![15u8; 144]}])
        .to_string(),
    )
    .unwrap();
    std::fs::remove_file(pictures.join("ChipSet/tiles.png")).unwrap();
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["parallax_flag"] = json!(true);
    map["parallax_name"] = json!("");
    map["events"] = json!([]);
    std::fs::write(&path, map.to_string()).unwrap();
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    let body = json!({
        "map": 7, "names": [],
        "test_event": false, "leaders": [1],
        "pages": [], "route_graphics": [], "also_walk": [],
        "timer": null, "rain": false, "picture": null,
        "battle_animation": false, "singles": [], "palette_weight": {},
        "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
        "layouts": [], "window_colors": 13,
        "panorama": {"layouts": [[3, 256, 384, 1, 576]], "baked_tiles": 544},
    });
    let request = dir.join("request.json");
    std::fs::write(&request, body.to_string()).unwrap();
    let out = dir.join("out");
    common::map(&dump, &pictures, &request, &out);
    let layers: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap()).unwrap();
    assert_eq!(layers["panorama"], Value::Null, "{layers:?}");
    // Black, the one colour of the whole background: RM2k's screen with
    // nothing on it, marked as such: `NOTHING_MARK`.
    assert_eq!(layers["background"]["cgram"], json!([0x8000]), "{layers:?}");
    assert_eq!(layers["background"]["colors"], json!(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Where the project says nothing of `baked_events`, the answer names the
/// still events that lose colours as objects and the background could take
/// —the converter's `suggested`—: here the ones without a sprite palette of
/// their own, more than the eight there are. Not the one with its own, nor
/// one that walks. Over a panorama that shows they are the other key's. And
/// the map comes out the same, byte for byte, as when it is not asked.
#[test]
fn the_still_events_that_would_have_their_colours_back_are_named() {
    let dir = scratch("suggested");
    let (dump, pictures) = game(&dir);
    // Fifteen colours to each character of two sheets, none of them shared,
    // each pose inside its 16x16 cell.
    for (sheet, name) in ["One", "Two"].iter().enumerate() {
        let small = picture_of(288, 256, |x, y| {
            let (px, py) = (x % 24, y % 32);
            if (4..20).contains(&px) && (16..32).contains(&py) {
                let character = sheet * 8 + x / 72 + y / 128 * 4;
                let k = character * 15 + (px + py * 16) % 15;
                [(k % 32 * 8) as u8, (k / 32 * 8) as u8, 40, 255]
            } else {
                [0, 0, 0, 0]
            }
        });
        write(&pictures.join(format!("CharSet/{name}.png")), &small);
    }
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    // Lower tile 5001 draws nothing: with a panorama, it is seen on its cell,
    // the last, where no event stands.
    let empty = [common_origin(144), common_origin(1)];
    let tiles = picture_of(480, 256, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let within = |o: i32, at: i32| (o..o + 16).contains(&at);
        if empty.iter().any(|&(ox, oy)| within(ox, x) && within(oy, y)) {
            [0, 0, 0, 0]
        } else {
            [(x / 4 % 7 * 36) as u8, 40, 200, 255]
        }
    });
    write(&pictures.join("ChipSet/tiles.png"), &tiles);
    let mut lower: Vec<String> = (0..4).map(|_| ["  5000"; 6].concat()).collect();
    lower[3] = format!("{}  5001", ["  5000"; 5].concat());
    let upper: Vec<String> = (0..4).map(|_| [" 10000"; 6].concat()).collect();
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# 6x4\n# lower\n{}\n# upper\n{}\n",
            lower.join("\n"),
            upper.join("\n")
        ),
    )
    .unwrap();
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let events: Vec<Value> = (0..12)
        .map(|k| {
            // The last one walks.
            let page = page(["One", "Two"][k / 8], k as i32 % 8, 0, i32::from(k == 11));
            json!({"id": 21 + k, "x": k % 6, "y": k / 6, "pages": [page]})
        })
        .collect();
    map["events"] = json!(events);
    let run = |undecided: bool, panorama: bool| -> (Value, Written) {
        let mut map = map.clone();
        if panorama {
            write(
                &pictures.join("Panorama/pano.png"),
                &picture_of(320, 240, |x, _| [10, 200, (x % 2 * 40) as u8, 255]),
            );
            map["parallax_flag"] = json!(true);
            map["parallax_name"] = json!("pano");
        }
        std::fs::write(&path, map.to_string()).unwrap();
        let mut body = json!({
            "map": 7, "names": [],
            "test_event": false, "leaders": [1],
            "pages": [], "route_graphics": [], "also_walk": [],
            "timer": null, "rain": false, "picture": null,
            "battle_animation": false, "singles": [], "palette_weight": {},
            "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
            "layouts": [], "window_colors": 13,
            "panorama": {"layouts": [[3, 256, 384, 1, 576]], "baked_tiles": 544},
        });
        if undecided {
            body["posed_undecided"] = json!(true);
            body["posed_over_panoramas_undecided"] = json!(true);
        }
        let request = dir.join("request.json");
        std::fs::write(&request, body.to_string()).unwrap();
        let out = dir.join("out");
        let _ = std::fs::remove_dir_all(&out);
        common::map(&dump, &pictures, &request, &out);
        let mut files: Written = std::fs::read_dir(&out)
            .unwrap()
            .map(|f| f.unwrap())
            .map(|f| (f.file_name(), std::fs::read(f.path()).unwrap()))
            .collect();
        let answer = files.remove(std::ffi::OsStr::new("map.json")).unwrap();
        (serde_json::from_slice(&answer).unwrap(), files)
    };
    let lent = |answer: &Value| -> Vec<i64> {
        let notes = answer["notes"].as_array().unwrap();
        let note = notes.iter().find(|n| n["loss"] == "palette-lent").unwrap();
        let names = note["text"].as_str().unwrap().rsplit(": ").next().unwrap();
        let id = |n: &str| {
            let (sheet, index) = n.split_once(':').unwrap();
            21 + if sheet == "Two" { 8 } else { 0 } + index.parse::<i64>().unwrap()
        };
        names.split(", ").map(id).collect()
    };
    for (panorama, key, other) in [
        (false, "background", "over_panoramas"),
        (true, "over_panoramas", "background"),
    ] {
        let (plain, files) = run(false, panorama);
        assert_eq!(plain["suggested"], Value::Null);
        let (mut asked, same) = run(true, panorama);
        let said = asked.as_object_mut().unwrap().remove("suggested").unwrap();
        let mut still = lent(&asked);
        still.retain(|&id| id != 32);
        still.sort_unstable();
        assert!(!still.is_empty() && still.len() < 11, "{still:?}");
        assert_eq!(said[key], json!(still));
        assert_eq!(said[other], json!([]));
        assert_eq!(asked, plain);
        assert!(files == same);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
