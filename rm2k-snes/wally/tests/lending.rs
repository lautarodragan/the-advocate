//! Which palette a character that fits in none is lent: the one it is drawn
//! nearest with, over the poses the map shows.
//!
//! It is map 38 of A Blurred Line made small. There a chest of greys stood
//! still, and the rest of its block —other objects the map never shows—
//! was painted with browns: counting the pixels of all twelve poses that
//! missed, the browns' palette missed fewest, and the chest was drawn
//! golden. Until 2026-10-17 that was the measure.

use rm2k_render::Picture;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use wally::events::{collect_npcs, Event, Page};
use wally::sprites::character::{Key, Sheets};
use wally::sprites::extras::TimerLook;
use wally::sprites::npc::map_poses;
use wally::sprites::split::{drawable_npcs, Ask};

/// A CharSet whose first character paints pose `p` with `colors(p)`, in
/// 4x4 blocks, every colour in turn.
fn sheet(colors: impl Fn(i32) -> Vec<[u8; 3]>) -> Picture {
    let mut picture = Picture::transparent(288, 256);
    for pose in 0..12 {
        let colors = colors(pose);
        let (ox, oy) = ((pose % 3) as usize * 24, (pose / 3) as usize * 32);
        for y in 0..32usize {
            for x in 0..24usize {
                let c = colors[(x / 4 + 6 * (y / 4)) % colors.len()];
                let at = ((oy + y) * 288 + ox + x) * 4;
                picture.rgba[at..at + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }
    picture
}

/// Fifteen greys.
fn greys() -> Vec<[u8; 3]> {
    (0..15)
        .map(|j| [8 * (j + 1), 8 * (j + 1), 8 * (j + 1)])
        .collect()
}

/// Fifteen browns.
fn browns() -> Vec<[u8; 3]> {
    (0..15).map(|j| [64 + 8 * j, 16 + 8 * j, 0]).collect()
}

/// Fifteen greens, which nobody wants.
fn greens() -> Vec<[u8; 3]> {
    (0..15).map(|j| [0, 64 + 8 * j, 32]).collect()
}

fn page(name: &str) -> Page {
    Page {
        name: name.to_string(),
        index: 0,
        pose: 7,
        layer: 1,
        speed: 3,
        animation: 0,
        move_type: 0,
        own_route: false,
        hidden: None,
        translucent: false,
        conditions: Vec::new(),
        commands: Vec::new(),
    }
}

#[test]
fn a_character_is_lent_the_palette_it_is_drawn_nearest_with() {
    let mut sheets: Sheets = Default::default();
    sheets.insert("greys".into(), Some(sheet(|_| greys())));
    sheets.insert("browns".into(), Some(sheet(|_| browns())));
    sheets.insert("greens".into(), Some(sheet(|_| greens())));
    // The chest: the pose the map shows is the greys a step bluer, none of
    // them exact; the other eleven are the browns exactly.
    let bluish: Vec<[u8; 3]> = greys().iter().map(|c| [c[0], c[1], c[2] + 8]).collect();
    sheets.insert(
        "chest".into(),
        Some(sheet(
            move |p| if p == 7 { bluish.clone() } else { browns() },
        )),
    );

    let names = ["greys", "browns", "greens", "chest"];
    let events: Vec<Event> = names
        .iter()
        .enumerate()
        .map(|(i, name)| Event {
            id: i as i32 + 1,
            x: i as i32,
            y: 0,
            pages: vec![page(name)],
        })
        .collect();
    let npcs = collect_npcs(&events, "chip", &vec![0u8; 65536]);
    let poses = map_poses(
        &[],
        &npcs,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &[],
        &BTreeSet::new(),
    );
    let only_here: HashSet<Key> = Default::default();
    let ask = Ask {
        sheets: &sheets,
        leaders: &[],
        cap: 3,
        route_graphics: &[],
        hero_graphics: &Default::default(),
        timer_looks: &[],
        only_here: &only_here,
        poses: &poses,
        weights: &Default::default(),
        masks: &Default::default(),
        yielding: &Default::default(),
        mixed_apart: false,
        free_entries: false,
        hidden: &[],
    };
    let s = drawable_npcs(&ask, npcs).unwrap().split;
    let chest = ("chest".to_string(), 0);
    assert!(s.lent.contains(&chest), "it fits in none: {:?}", s.palettes);
    assert_eq!(
        s.palette_of.get(&chest),
        s.palette_of.get(&("greys".to_string(), 0)),
        "drawn with the greys, not with the browns of the poses it does not show"
    );
}

/// A map whose characters ask for more palettes than it has, with a door
/// drawn with a ChipSet tile and the timer on: **every event is drawn**,
/// the ones that fit in none with someone else's palette, and none with the
/// leader's.
///
/// It is the invariant taro asked for when the door Core breaks on A
/// Blurred Line's map 2 fell out of the split and they could not get
/// through: an event that is not drawn still takes up room, so the loss is
/// not visual but in the gameplay, and a sprite with odd colours is a
/// visible error where a missing one is a trap. Until 2026-11-25 it was
/// that game's `tests/tooling/test_timer_palette.py`, which asked `wally
/// split` about its map 2 with six palettes.
#[test]
fn every_event_is_drawn_when_the_palettes_fall_short() {
    let reds = || -> Vec<[u8; 3]> { (0..15).map(|j| [64 + 8 * j, 0, 0]).collect() };
    let blues = || -> Vec<[u8; 3]> { (0..15).map(|j| [0, 0, 64 + 8 * j]).collect() };
    let yellows = || -> Vec<[u8; 3]> { (0..15).map(|j| [64 + 8 * j, 64 + 8 * j, 0]).collect() };
    let door = ("@tile:chip:5".to_string(), 0);
    let mut sheets: Sheets = Default::default();
    sheets.insert("hero".into(), Some(sheet(move |_| reds())));
    sheets.insert("greys".into(), Some(sheet(|_| greys())));
    sheets.insert("browns".into(), Some(sheet(|_| browns())));
    sheets.insert("greens".into(), Some(sheet(|_| greens())));
    sheets.insert("blues".into(), Some(sheet(move |_| blues())));
    sheets.insert(door.0.clone(), Some(sheet(move |_| yellows())));

    let mut events: Vec<Event> = ["greys", "browns", "greens", "blues"]
        .iter()
        .enumerate()
        .map(|(i, name)| Event {
            id: i as i32 + 1,
            x: i as i32,
            y: 0,
            pages: vec![page(name)],
        })
        .collect();
    // The door: a page with no CharSet draws upper-layer tile `index`.
    events.push(Event {
        id: 5,
        x: 4,
        y: 0,
        pages: vec![Page {
            index: 5,
            ..page("")
        }],
    });
    let npcs = collect_npcs(&events, "chip", &vec![0u8; 65536]);
    let leaders = [("hero".to_string(), 0)];
    let poses = map_poses(
        &leaders,
        &npcs,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &[],
        &BTreeSet::new(),
    );
    let only_here: HashSet<Key> = Default::default();
    let timer: [TimerLook; 1] = [[[0, 0, 0], [31, 0, 0]].map(|c| (c, c)).into()];
    let ask = Ask {
        sheets: &sheets,
        leaders: &leaders,
        // The leader's and two more: two events and the door go without.
        cap: 3,
        route_graphics: &[],
        hero_graphics: &Default::default(),
        timer_looks: &timer,
        only_here: &only_here,
        poses: &poses,
        weights: &Default::default(),
        masks: &Default::default(),
        yielding: &Default::default(),
        mixed_apart: false,
        free_entries: false,
        hidden: &[],
    };
    let d = drawable_npcs(&ask, npcs).unwrap();
    let s = &d.split;
    assert_eq!(s.palettes.len(), 3, "the map falls short: {:?}", s.palettes);
    assert!(
        d.discarded.is_empty(),
        "graphics discarded instead of lent a palette: {:?}",
        d.discarded
    );
    assert_eq!(d.npcs.len(), events.len(), "every event keeps its row");
    for npc in &d.npcs {
        for key in npc.keys() {
            let number = s.palette_of.get(&key);
            assert!(number.is_some(), "{key:?} was left without a palette");
            assert!(
                !s.leader_owned.contains(&number.unwrap()),
                "{key:?} is drawn with the leader's palette"
            );
        }
    }
    assert!(s.lent.contains(&door), "the door is lent one: {:?}", s.lent);
}

/// Fifteen pinks a step apart, `shift` steps bluer: a beam of light blended
/// over a different carpet in each cell.
fn pinks(shift: u8) -> Vec<[u8; 3]> {
    (0..15)
        .map(|j| [128 + 8 * j, 64 + 4 * j, 96 + 8 * shift])
        .collect()
}

/// A split of `names`, one event each in that order, over `cap` palettes,
/// with the graphics of `yielding` yielding theirs first.
fn split_of(
    sheets: &Sheets,
    names: &[&str],
    cap: usize,
    yielding: &[&str],
) -> wally::sprites::split::Drawable {
    let events: Vec<Event> = names
        .iter()
        .enumerate()
        .map(|(i, name)| Event {
            id: i as i32 + 1,
            x: i as i32,
            y: 0,
            pages: vec![page(name)],
        })
        .collect();
    let npcs = collect_npcs(&events, "chip", &vec![0u8; 65536]);
    let poses = map_poses(
        &[],
        &npcs,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &[],
        &BTreeSet::new(),
    );
    let only_here: HashSet<Key> = Default::default();
    let yielding: BTreeSet<Key> = yielding.iter().map(|n| (n.to_string(), 0)).collect();
    let ask = Ask {
        sheets,
        leaders: &[],
        cap,
        route_graphics: &[],
        hero_graphics: &Default::default(),
        timer_looks: &[],
        only_here: &only_here,
        poses: &poses,
        weights: &Default::default(),
        masks: &Default::default(),
        yielding: &yielding,
        mixed_apart: false,
        free_entries: false,
        hidden: &[],
    };
    drawable_npcs(&ask, npcs).unwrap()
}

/// Two window lights blended against their cells: each its own graphic of
/// fifteen colours.
fn lights() -> ([&'static str; 2], Sheets) {
    let lights = ["Torch~horneado:50:12:14", "Torch~horneado:50:12:10"];
    let mut sheets: Sheets = Default::default();
    sheets.insert(lights[0].into(), Some(sheet(|_| pinks(0))));
    sheets.insert(lights[1].into(), Some(sheet(|_| pinks(1))));
    sheets.insert("greys".into(), Some(sheet(|_| greys())));
    sheets.insert("browns".into(), Some(sheet(|_| browns())));
    (lights, sheets)
}

/// The two lights come first in the map, as Vampires Dawn's Inneres Schloß,
/// map 50, lists its ten. With three palettes, in map order they take two
/// and the greys the third, and the browns —a character— are lent one. The
/// lights yield first: their two palettes become one, and **no character is
/// lent**. taro's, on 2026-12-08, after Asgar was drawn there in a zombie's
/// greens.
#[test]
fn the_blended_lights_share_a_palette_before_a_character_is_lent_one() {
    let (lights, sheets) = lights();
    let d = split_of(
        &sheets,
        &[lights[0], lights[1], "greys", "browns"],
        3,
        &lights,
    );
    let s = &d.split;
    assert!(s.lent.is_empty(), "lent: {:?}", s.lent);
    assert!(s.palettes.len() <= 3);
    let of = |name: &str| s.palette_of.get(&(name.to_string(), 0));
    assert_eq!(of(lights[0]), of(lights[1]), "the lights share one");
    assert_ne!(of("greys"), of("browns"));
    assert_ne!(of("greys"), of(lights[0]));
    assert_ne!(of("browns"), of(lights[0]));
    assert_eq!(d.blended_joins.len(), 1, "one join: {:?}", d.blended_joins);
    assert!(d.blended_joins[0].colors_lost > 0);
}

/// The same two blended graphics, but of events that are not only a
/// drawing —translucent characters, Dooms 2's ghosts—: they keep the map's
/// order, the browns are lent, and nothing is joined.
#[test]
fn blended_characters_that_are_not_only_a_drawing_keep_the_map_s_order() {
    let (lights, sheets) = lights();
    let d = split_of(&sheets, &[lights[0], lights[1], "greys", "browns"], 3, &[]);
    assert_eq!(
        d.split.lent,
        BTreeSet::from([("browns".to_string(), 0)]),
        "the last in map order is lent"
    );
    assert!(d.blended_joins.is_empty());
}
