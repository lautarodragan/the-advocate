//! What the scan and the compilation answer for a small game, in
//! `tests/game/`, with the two requests a caller would send for it
//! —`scan.json` and `compile.json`—. It needs no real game.
//!
//! The game is built to touch as many paths as it can: text boxes with
//! escape tails and one the project rebuilt; choices; the five kinds of
//! branch and the actor's three questions, nested; every `ControlVars` it
//! compiles and the fused "is it on the cell?"; forced routes on the hero
//! and on an event, with sounds, graphics, jumps and diagonals; a battle
//! with its handlers and one without, that loses to a Game Over; both inns;
//! a toggle; calls to a common event, to a map event, to one that does not
//! compile; the picture that took the place and one that did not; a
//! translucent page the project renamed; a page with a condition the ROM
//! cannot evaluate; an automatic page that compiles to nothing; a teleport
//! out of the cartridge, to a map with the game's only window; the sound
//! effects decided per map; troop pages
//! with every trigger, one of them shared by two troops; and two test
//! pages, on two maps.
//!
//!
//! **The paths they guard**: what each answer carries beyond the
//! cartridge's bytes —who a page routes, which pictures a map shows, the
//! highest switch, the parallel common events, the pair table, what is
//! degraded—, on edges a game's pages may not have. The bytes themselves
//! are checked by running them: A Blurred Line's suite and the test game
//! compile every page they have and play them on the console.

use rm2k_snes_events::answer::Messages;
use rm2k_snes_events::losses::EVENT_LEFT_OUT;
use rm2k_snes_events::{compile, compile_without_pairs, scan, Game, Request};
use serde_json::Value;
use std::path::PathBuf;

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn read(name: &str) -> Value {
    let path = here().join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

/// The parallel common events: the small game has one, 2, `Equipment`,
/// parallel on switch 40, which only looks at the equipment —it is pure—,
/// and it comes compiled, with its switch and its flag.
#[test]
fn the_parallel_common_events_come_compiled() {
    let request = Request::from_json(&read("compile.json"), "compile.json").unwrap();
    let answer = compile(&game(&request), &request).unwrap();
    let parallel = &answer.parallel_commons;
    assert_eq!(parallel.len(), 1);
    assert_eq!(parallel[0].0, 2);
    assert_eq!(parallel[0].1, 40);
    assert!(parallel[0].2);
    assert!(parallel[0].3.is_some(), "it does not compile: {parallel:?}");
}

/// Who each page sends walking: map 1's first page routes the hero and events 1 and 3 —the hero is not
/// an event and does not count—, and the test page on map 3, which the
/// request puts first, sends event 0.
#[test]
fn route_targets_are_the_routes_of_the_code() {
    let request = Request::from_json(&read("scan.json"), "scan.json").unwrap();
    let answer = scan(&game(&request), &request).unwrap();
    let mut routed = Vec::new();
    for map in &answer.maps {
        for page in &map.pages {
            let targets = &page.route_targets;
            if page.code.is_none() {
                assert!(targets.is_empty(), "a page without code routes nobody");
            }
            if !targets.is_empty() {
                routed.push((map.id, page.event, page.page, targets.clone()));
            }
        }
    }
    assert_eq!(routed, vec![(1, 1, 0, vec![1, 3]), (3, 0, 0, vec![0])]);
}

/// What the scan gathers of each map's pictures: map 1 shows `Pic` and
/// `Other`, in the order its page shows them, and map 2 `Other` again —each
/// map carries its own—. Only `ShowPicture` gathers: the move and the erase
/// say a number and nothing else.
#[test]
fn the_scan_gathers_the_pictures() {
    let request = Request::from_json(&read("scan.json"), "scan.json").unwrap();
    let answer = scan(&game(&request), &request).unwrap();
    let names: Vec<(i32, Vec<&str>)> = answer
        .maps
        .iter()
        .map(|m| {
            let names = m.pictures.iter().map(|p| p.name.as_str());
            (m.id, names.collect::<Vec<_>>())
        })
        .filter(|(_, p)| !p.is_empty())
        .collect();
    assert_eq!(names, vec![(1, vec!["Pic", "Other"]), (2, vec!["Other"])]);
    let pic = &answer.maps[0].pictures[0];
    assert_eq!(pic.at, Some((160, 120)));
    assert_eq!(pic.number, 1);
}

fn game(request: &Request) -> Game {
    Game::from_dump(&here().join("game"), request.patches.clone()).unwrap()
}

/// The highest switch the game names, which the cartridge's table holds:
/// the small game names none past the harness's `TEST_SWITCH`, 1023, which
/// the request carries in `extra_switches`; without it, its own highest.
#[test]
fn the_scan_says_the_highest_switch() {
    let mut request = Request::from_json(&read("scan.json"), "scan.json").unwrap();
    let g = game(&request);
    assert_eq!(scan(&g, &request).unwrap().indices.switch_top, 1023);
    request.extra_switches.clear();
    let own = scan(&g, &request).unwrap().indices.switch_top;
    assert!((1..1023).contains(&own), "{own}");
    // Asked which switch the test pages can turn on, 1023, which this game
    // does not name: that one, and the table holds it.
    request.test_switch = Some(1023);
    let answer = scan(&g, &request).unwrap().indices;
    assert_eq!(answer.test_switch, Some(1023));
    assert_eq!(answer.switch_top, 1023);
}

/// The records of map 1's pages of the `n`th event of its dump, from 0, as
/// the scan answers them: the table numbers it one more, because map 1 is
/// the request's `test_event_map` and the test pages' event goes first.
fn records_of(n: usize) -> Vec<rm2k_snes_events::answer::Page> {
    let request = Request::from_json(&read("scan.json"), "scan.json").unwrap();
    let answer = scan(&game(&request), &request).unwrap();
    let map = answer.map(1).expect("map 1 is in the scan");
    map.pages
        .iter()
        .filter(|p| p.event == n + 1)
        .cloned()
        .collect()
}

/// A page with an item condition carries the item in its record, and the
/// ROM looks at its count in `FAR_ITEMS`; a page without one carries 0.
/// Map 1's `EV0004`, the third event: its second page asks for item 3.
/// Until 2026-11-25 A Blurred Line's `test_pages.py` looked at it on
/// EV0041 of that game's map 8, asking the converter for the scan.
#[test]
fn a_page_with_an_item_condition_carries_the_item() {
    let pages = records_of(2);
    assert_eq!(pages.len(), 2, "{pages:?}");
    assert_eq!(pages[0].item, 0);
    assert_eq!(pages[1].item, 3);
    assert!(pages[1].code.is_some(), "the page with the item compiles");
}

/// A page with a variable condition carries the variable's slot —not its
/// number—, RM2k 2000's comparison, `>=`, and the value; one without
/// carries none. Map 1's `EV0001`: its second page asks for switch 5 and
/// variable 10 at 3 or more. Until 2026-11-25 A Blurred Line's
/// `test_pages.py` looked at it on the KeyChest of that game's map 133.
#[test]
fn a_page_with_a_variable_condition_carries_its_slot() {
    let request = Request::from_json(&read("scan.json"), "scan.json").unwrap();
    let answer = scan(&game(&request), &request).unwrap();
    let slot = answer
        .indices
        .variables
        .iter()
        .find(|(v, _)| *v == 10)
        .map(|(_, s)| *s)
        .expect("variable 10 has a slot");
    let pages = records_of(0);
    assert_eq!(pages.len(), 2, "{pages:?}");
    assert_eq!(pages[0].variable, None);
    assert_eq!(
        pages[1].variable,
        Some((
            slot,
            i64::from(rm2k_snes_events::game::CONDITION_OPERATOR),
            3
        ))
    );
    assert_eq!(pages[1].switch_a, 5);
}

/// The boxes of a text block, in order and as letters: each one at a
/// multiple of `step`, its header, and each line with its length in
/// letters, a byte from `pair_first` up being two of them.
fn boxes(messages: &Messages, step: usize) -> Vec<(u8, Vec<Vec<u8>>)> {
    let (data, pairs) = (&messages.data.0, &messages.pairs.0);
    let first = messages.pair_first;
    let mut out = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let header = data[at];
        at += 1;
        let mut lines = Vec::new();
        for _ in 0..header & 7 {
            let n = data[at] as usize;
            at += 1;
            let mut line = Vec::new();
            while line.len() < n {
                let b = data[at];
                at += 1;
                if b >= first {
                    let k = 2 * (b - first) as usize;
                    line.extend([pairs[k], pairs[k + 1]]);
                } else {
                    line.push(b);
                }
            }
            assert_eq!(line.len(), n, "a pair crossed the end of a line");
            lines.push(line);
        }
        out.push((header, lines));
        while at % step != 0 && at < data.len() {
            assert_eq!(data[at], 0, "the padding between boxes");
            at += 1;
        }
    }
    out
}

/// With pairs, the same boxes in the same order, and in fewer bytes: the
/// offsets in the code change, the text does not.
#[test]
fn the_pairs_write_the_same_boxes() {
    let request = Request::from_json(&read("compile.json"), "compile.json").unwrap();
    let plain = compile_without_pairs(&game(&request), &request).unwrap();
    let paired = compile(&game(&request), &request).unwrap();
    let step = request.messages_step;
    let (plain, paired) = (plain.messages, paired.messages);
    let (a, b) = (boxes(&plain, step), boxes(&paired, step));
    assert!(!a.is_empty());
    assert_eq!(a, b);
    assert!(paired.data.0.len() < plain.data.0.len());
    assert_eq!(paired.count, plain.count);
}

/// What the cartridge does with less than RM2k, each where it is: a map's
/// page with its event's cell, a whole event left out, and a troop's page.
/// The small game has one of each of these.
#[test]
fn the_compilation_says_what_it_degrades() {
    let request = Request::from_json(&read("compile.json"), "compile.json").unwrap();
    let answer = compile(&game(&request), &request).unwrap();
    let losses = &answer.degradations.losses;
    let find = |kind: &str| {
        losses
            .iter()
            .find(|l| l.kind == kind)
            .unwrap_or_else(|| panic!("no {kind}"))
    };
    let teleport = find("teleport-to-missing-map");
    let p = &teleport.place;
    assert_eq!(
        (p.map, p.event, p.page, p.command, teleport.name.as_deref()),
        (
            Some(2),
            Some(1),
            Some(Some(2)),
            Some(Some(1)),
            Some("Teleport")
        )
    );
    let left_out = find(EVENT_LEFT_OUT);
    let p = &left_out.place;
    assert_eq!((p.map, p.event, p.page), (Some(1), Some(8), Some(None)));
    let troop = losses
        .iter()
        .find(|l| l.place.troop.is_some())
        .expect("a troop page's loss");
    assert_eq!(
        (troop.place.page, troop.place.command, troop.name.as_deref()),
        (Some(Some(1)), Some(Some(2)), Some("PlaySound"))
    );
}

/// A map whose pages carry more than 64 KB of text still scans: the scan
/// only measures each page's boxes, one byte at a time, and the cartridge
/// counts its block by `MESSAGES_STEP`, so a box past 64 KB is one the
/// cartridge reaches. Until 2026-11-29 the scan's blocks stopped there
/// —"this ROM's messages are … bytes"— and the test game's library, a long
/// book over one map, did not build. The small game, copied, with map 2's
/// first event reading two thousand boxes.
#[test]
fn a_map_with_more_than_64_kb_of_text_scans() {
    let dump = std::env::temp_dir().join(format!("small-game-long-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dump);
    copy_dir(&here().join("game"), &dump);
    let path = dump.join("maps").join("Map0002.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let commands = map["events"][0]["pages"][0]["event_commands"]
        .as_array_mut()
        .unwrap();
    for k in 0..2000 {
        let lines = [
            (10110, format!("Box {k:>4} of a long book, its line")),
            (20110, format!("and its second line, {k:>4} of them.")),
        ];
        for (n, (code, line)) in lines.into_iter().enumerate() {
            commands.insert(
                n,
                serde_json::json!({"code": code, "indent": 0, "string": line, "parameters": []}),
            );
        }
    }
    std::fs::write(&path, serde_json::to_string(&map).unwrap()).unwrap();
    let request = Request::from_json(&read("scan.json"), "scan.json").unwrap();
    let game = Game::from_dump(&dump, request.patches.clone()).unwrap();
    let answer = scan(&game, &request);
    std::fs::remove_dir_all(&dump).unwrap();
    let answer = answer.expect("the scan stopped on a map with more than 64 KB of text");
    assert!(answer.map(2).is_some());
}

/// A new map's own switches and variables are swept with the game's: the
/// project's debug map lives in its dump, from map 1000 on, so it is one
/// more map of `Game::from_dump`, and a switch past the game's highest or a
/// variable only it names has its room. Until 2026-12-12 the new maps came
/// from the project's patches and were compiled but not swept, and A
/// Blurred Line's debug map lost an event to switch 1022: see
/// tasks/a-new-map-s-own-switches-and-variables-are-not-swept.md in
/// the-advocate-work. The small game, copied, with a map 1000 —map 5's
/// first event, turning switch 1500 on and setting variable 4321—.
#[test]
fn a_new_maps_own_switch_and_variable_are_swept() {
    let dump = std::env::temp_dir().join(format!("small-game-new-map-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dump);
    copy_dir(&here().join("game"), &dump);
    let maps = dump.join("maps");
    let mut map: Value =
        serde_json::from_str(&std::fs::read_to_string(maps.join("Map0005.json")).unwrap()).unwrap();
    map["events"].as_array_mut().unwrap().truncate(1);
    map["events"][0]["pages"][0]["event_commands"] = serde_json::json!([
        {"code": 10210, "indent": 0, "string": "", "parameters": [0, 1500, 1500, 0]},
        {"code": 10220, "indent": 0, "string": "", "parameters": [0, 4321, 4321, 0, 0, 7, 0]},
    ]);
    std::fs::write(
        maps.join("Map1000.json"),
        serde_json::to_string(&map).unwrap(),
    )
    .unwrap();
    let mut request = Request::from_json(&read("scan.json"), "scan.json").unwrap();
    request.extra_switches.clear();
    let game = Game::from_dump(&dump, request.patches.clone()).unwrap();
    let answer = scan(&game, &request);
    std::fs::remove_dir_all(&dump).unwrap();
    let indices = answer.unwrap().indices;
    assert_eq!(indices.switch_top, 1500);
    assert!(
        indices.variables.iter().any(|(v, _)| *v == 4321),
        "variable 4321 has no slot"
    );
}

/// An event left out whole that the log warns about travels in the
/// compilation's answer, `left_out` of its map, for the converter to say
/// beside the map's other warnings: printed while compiling, as it was
/// until 2026-12-04, an answer from the cache said nothing and a compiled
/// one said it three times. The small game, copied, with map 1's `EV0008`
/// asking for a variable past the slots the bytecode holds —8,300 more the
/// request names come before it, past `VAR_SLOT_MAX`; until 2026-12-07 the
/// slots stopped at 256, and three hundred were enough—; as it is, that event asks for the timer
/// and a variable, which is left out without a warning.
#[test]
fn an_event_left_out_with_a_warning_says_so_in_the_answer() {
    let mut request = Request::from_json(&read("compile.json"), "compile.json").unwrap();
    let answer = compile(&game(&request), &request).unwrap();
    assert_eq!(answer.map(1).unwrap().left_out, vec![]);

    let dump = std::env::temp_dir().join(format!("small-game-variable-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dump);
    copy_dir(&here().join("game"), &dump);
    let path = dump.join("maps").join("Map0001.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let event = map["events"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["id"] == 8)
        .unwrap();
    let condition = &mut event["pages"][1]["condition"];
    condition["flags"]["timer"] = Value::Bool(false);
    condition["variable_id"] = 9999.into();
    std::fs::write(&path, serde_json::to_string(&map).unwrap()).unwrap();
    request.extra_variables.extend(1000..9300);
    let game = Game::from_dump(&dump, request.patches.clone()).unwrap();
    let answer = compile(&game, &request);
    std::fs::remove_dir_all(&dump).unwrap();
    assert_eq!(
        answer.unwrap().map(1).unwrap().left_out,
        vec![(
            8,
            "a page's condition names variable 9999, which has no slot".to_string()
        )]
    );
}

/// The windows are the cartridge's: the small game's only `@window` is on
/// map 5, which the request does not carry, so its cartridge has none, and
/// a big picture of its pages is followed by no `OP_WINDOW_COVER`, an
/// opcode its runtime would not assemble —the converter counts the slots
/// over the maps it carries—. The test game's `release` once ended every
/// page at its first big picture that way, for a window on a map it left
/// out. A cartridge that carries map 5 has it.
#[test]
fn a_window_on_a_map_the_cartridge_does_not_carry_is_not_its() {
    let mut request = Request::from_json(&read("compile.json"), "compile.json").unwrap();
    let left_out = game(&request);
    compile(&left_out, &request).unwrap();
    assert!(left_out.windows.get().unwrap().is_empty());
    request.maps.push(5);
    let carried = game(&request);
    compile(&carried, &request).unwrap();
    assert_eq!(carried.windows.get().unwrap().slot(4), Some(0));
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}
