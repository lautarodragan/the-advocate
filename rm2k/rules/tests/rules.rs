//! The rules, checked against what easyrpg-player's source says, case by
//! case.
//!
//! Most of them a game's build runs over every map —passability, terrain,
//! pages, animated tiles, the tree— and A Blurred Line's suite sees what
//! they give, the experience against its harness's own `experience.py`;
//! what is here is what a game does not reach.

use ditto::schema::{ChipsetAnimType, Encounter, MapInfo, Rect, TreeMapMapType};
use rm2k_rules::animation::water_drawing;
use rm2k_rules::chipset::chip_index;
use rm2k_rules::tree::{Tree, Zone};

/// `TilemapLayer::Draw`: `frames / speed`, then `% 3` if the type is not 0,
/// and otherwise `% 4` with the fourth step drawing the second.
#[test]
fn the_water_walks_its_three_drawings() {
    let walk = |kind, speed| -> Vec<u32> {
        (0..8)
            .map(|step| water_drawing(step * if speed == 0 { 24 } else { 12 }, kind, speed))
            .collect()
    };
    assert_eq!(
        walk(ChipsetAnimType::Reciprocating, 0),
        [0, 1, 2, 1, 0, 1, 2, 1]
    );
    assert_eq!(walk(ChipsetAnimType::Cyclic, 1), [0, 1, 2, 0, 1, 2, 0, 1]);
    assert_eq!(walk(ChipsetAnimType::Other(7), 0), [0, 1, 2, 0, 1, 2, 0, 1]);
    assert_eq!(water_drawing(23, ChipsetAnimType::Reciprocating, 0), 0);
    assert_eq!(water_drawing(11, ChipsetAnimType::Reciprocating, 5), 0);
    assert_eq!(water_drawing(12, ChipsetAnimType::Reciprocating, 5), 1);
}

fn node(id: i32, kind: TreeMapMapType, parent: i32, troops: &[i32], rect: [u32; 4]) -> MapInfo {
    MapInfo {
        id,
        r#type: kind,
        parent_map: parent,
        // Out of order, as a dump could hold them: they go by encounter id.
        encounters: troops
            .iter()
            .enumerate()
            .rev()
            .map(|(k, &t)| Encounter {
                id: k as i32 + 1,
                troop_id: t,
                ..Default::default()
            })
            .collect(),
        area_rect: Rect {
            l: rect[0],
            t: rect[1],
            r: rect[2],
            b: rect[3],
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn a_map_meets_its_own_troops_and_those_of_its_areas() {
    let mut tree = Tree::default();
    tree.insert(node(1, TreeMapMapType::Map, 0, &[4, 5], [0; 4]));
    tree.insert(node(2, TreeMapMapType::Area, 1, &[6], [1, 2, 3, 4]));
    tree.insert(node(3, TreeMapMapType::Area, 1, &[], [0, 0, 9, 9]));
    tree.insert(node(4, TreeMapMapType::Area, 5, &[7], [0, 0, 1, 1]));
    tree.insert(node(5, TreeMapMapType::Map, 0, &[], [0; 4]));
    assert_eq!(
        tree.encounter_zones(1, 20, 15),
        [
            Zone {
                rect: [0, 0, 20, 15],
                troops: vec![4, 5]
            },
            Zone {
                rect: [1, 2, 3, 4],
                troops: vec![6]
            },
        ]
    );
    assert_eq!(
        tree.encounter_zones(5, 20, 15),
        [Zone {
            rect: [0, 0, 1, 1],
            troops: vec![7]
        }]
    );
    assert!(
        tree.encounter_zones(9, 20, 15).is_empty(),
        "a map the tree does not have"
    );
    assert_eq!(tree.encounter_steps(9), 25, "the format's default");
    tree.insert(MapInfo {
        id: 1,
        ..Default::default()
    });
    assert!(
        tree.encounter_zones(1, 20, 15).len() == 1,
        "a node inserted replaces the old one"
    );
}

/// `Game_Map::Setup`: "the parent's" climbs, each of the three on its own,
/// and reaching the root leaves it allowed, whatever the root says.
#[test]
fn a_map_inherits_what_it_allows_from_its_parents() {
    use ditto::schema::MapInfoTriState::{Allow, Forbid, Parent};
    use rm2k_rules::tree::Access;
    let mut tree = Tree::default();
    let with = |id, parent, save, escape, teleport| MapInfo {
        id,
        parent_map: parent,
        save,
        escape,
        teleport,
        ..Default::default()
    };
    tree.insert(with(0, 0, Forbid, Forbid, Forbid));
    tree.insert(with(1, 0, Forbid, Parent, Allow));
    tree.insert(with(2, 1, Parent, Forbid, Parent));
    tree.insert(with(3, 2, Parent, Allow, Forbid));
    tree.insert(with(4, 0, Parent, Parent, Parent));
    let all = |save, escape, teleport| Access {
        save,
        escape,
        teleport,
    };
    assert_eq!(
        tree.access(1),
        all(false, true, true),
        "the root's own are not read"
    );
    assert_eq!(tree.access(2), all(false, false, true));
    assert_eq!(
        tree.access(3),
        all(false, true, false),
        "each one stops on its own"
    );
    assert_eq!(tree.access(4), all(true, true, true));
    assert_eq!(
        tree.access(9),
        all(true, true, true),
        "a map the tree does not have"
    );
    tree.insert(with(5, 6, Parent, Parent, Parent));
    tree.insert(with(6, 5, Parent, Parent, Parent));
    assert_eq!(
        tree.access(5),
        all(true, true, true),
        "a loop in the tree ends"
    );
}

/// `ChipIdToIndex` at each block's two ends, past them and in the gaps
/// between them, where the entry is 0.
///
/// **The path it guards**: the ids outside every block. A game's maps only
/// hold valid ids, so no build ever asks for those.
#[test]
fn a_tile_id_outside_every_block_is_entry_0() {
    for (id, entry) in [
        (0, 0),
        (1, 0),
        (49, 0),
        (50, 0),
        (999, 0),
        (1000, 1),
        (1999, 1),
        (2000, 2),
        (2999, 2),
        (3000, 3),
        (3049, 3),
        (3050, 4),
        (3149, 5),
        (3150, 0),
        (3999, 0),
        (4000, 6),
        (4020, 6),
        (4023, 6),
        (4033, 6),
        (4049, 6),
        (4050, 7),
        (4599, 17),
        (4600, 0),
        (4999, 0),
        (5000, 18),
        (5001, 19),
        (5143, 161),
        (5144, 0),
        (9999, 0),
        (10000, 162),
        (10001, 163),
        (10143, 305),
        (10144, 0),
        (12000, 0),
    ] {
        assert_eq!(chip_index(id), entry, "{id}");
    }
}

/// A page with pattern 2, mid-step, facing down, of each animation type:
/// RM2k draws it on that pattern only with a fixed graphic (4) or spinning
/// (5); every other character stands on the middle one, feet together.
#[test]
fn a_character_stands_on_its_middle_pattern() {
    use ditto::schema::{EventPage, EventPageAnimType, EventPageDirection, EventPageFrame};
    use rm2k_rules::event::{page_graphic, Graphic};
    for animation in 0..=6 {
        let page = EventPage {
            character_name: "People".into(),
            character_direction: EventPageDirection::from_i32(2),
            character_pattern: EventPageFrame::from_i32(2),
            animation_type: EventPageAnimType::from_i32(animation),
            ..Default::default()
        };
        let column = if matches!(animation, 4 | 5) { 2 } else { 1 };
        assert_eq!(
            page_graphic(&page),
            Some(Graphic::CharSet {
                name: "People".into(),
                index: 0,
                pose: 2 * 3 + column
            }),
            "animation type {animation}"
        );
    }
}

/// `Game_Map::IsCounter`: only an upper-layer tile is one, by the `0x40` of
/// its passages, whatever its sides say.
#[test]
fn only_an_upper_tile_with_its_bit_is_a_counter() {
    use rm2k_rules::chipset::{LOWER, UPPER};
    use rm2k_rules::passability::{cell, counter, COUNTER};
    let mut flags = vec![0x0Fu8; 65536];
    flags[(UPPER + 90) as usize] = COUNTER;
    flags[(LOWER + 90) as usize] = 0x0F | COUNTER;
    assert!(counter(&flags, UPPER + 90));
    assert!(!counter(&flags, UPPER + 91));
    assert!(
        !counter(&flags, LOWER + 90),
        "a lower tile is never a counter"
    );
    assert_eq!(
        cell(&flags, LOWER, UPPER + 90),
        0,
        "and it closes every side"
    );
}
