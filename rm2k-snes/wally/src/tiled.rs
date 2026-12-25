//! The events drawn with a ChipSet tile, as 8x8 objects.
//!
//! An event whose graphic is one of the ChipSet's upper tiles draws a 16x16
//! picture on its cell. As a character it would be a 32x32 object, three
//! quarters of it transparent: four slivers on each of its lines where two
//! would do, the pieces above reaching down into the row below, and a slot
//! of the sprite bank —of the cache, in a crowded map— like a person. The
//! Longing Ribbon's gates are twenty-four such events on map 7, twelve
//! tiles two times each, which slide with routes: a line of the open gate
//! asked the PPU for 56 slivers of the 34 it draws, and the heroine walking
//! through lost her head, while whole pieces of gate waited for a slot.
//!
//! So such an event goes as **up to four 8x8 objects**, one per quarter of
//! its tile that draws something, and takes no slot: each tile it can show
//! —a *look*— has its four 8x8 tiles once in the sprite bank, after the
//! extras (see [`squares`] in `extras`), shared by every event that shows
//! it. Its row carries in its tile byte which look, and in bit 7 of its
//! attributes that it is one: `tiled_npc` in the runtime's
//! `tiled_rows.s` reads the look's tiles and quarters in the map's
//! `tiled_data`.
//!
//! **Only on a map that needs it**: four objects cost the CPU more than one,
//! so where neither the lines nor the slots run short they stay 32x32. See
//! [`crate::map::convert`], and [`busiest_line`].
//!
//! **Which ones** ([`select`]): every graphic of every page is a tile, drawn
//! opaque —a translucent page's is blended against its cell, or mixed by
//! the colour math, and keeps its object— and with a palette; nothing gives
//! it another graphic with a route; it does not turn toward the hero nor
//! animate in another one's slot, which a tile never needs; and it is not a
//! mask nor baked into the map, which have their own ways. It may walk,
//! jump, flash, change tile with its page and go above or below the hero:
//! all of that is its row's, which is a still one's.

use crate::events::{translucent_name, unbaked};
use crate::moves::{Moves, ScannedPage};
use crate::sprites::character::Key;
use crate::sprites::npc::Npc;
use crate::sprites::split::{PaletteOf, TILE_PREFIX};
use std::collections::{BTreeMap, BTreeSet};

/// How many looks the console names in a map: the row's tile byte.
pub const LOOKS_MAX: usize = 256;

/// Which of the 32x32 pose's sixteen 8x8 tiles, in reading order, the
/// tile's four quarters are: a tile stands on its cell, which is columns
/// 8 to 23 and lines 16 to 31 of the object —`SPRITE_OFF_X` and
/// `SPRITE_OFF_Y` in the runtime—. Top left, top right, bottom left,
/// bottom right: the order of a look's mask bits and of its tiles in the
/// bank, `+0`, `+1`, `+16` and `+17`.
pub const QUARTERS: [usize; 4] = [9, 10, 13, 14];

/// The slivers —8-pixel columns of objects— the PPU draws on a line.
pub const LINE_SLIVERS: usize = 34;
/// Those of a 32x32 object, whatever it draws, and so the hero's.
const OBJECT_SLIVERS: usize = 4;

/// The most slivers a line with one of the `tiled` events on it takes with
/// all of `npcs` as 32x32 objects, for some position of the camera, and the
/// hero among them: where they stand as the map loads, on whatever page, as
/// the cache's peak counts —[`crate::sprites::cache::peak`]—. The `baked`
/// ones are the background's.
///
/// An object is as wide as two cells, half a one to each side of its own,
/// and as high as two, its own the lower.
pub fn busiest_line(
    npcs: &[Npc],
    baked: &BTreeMap<usize, (usize, i32)>,
    tiled: &BTreeSet<usize>,
    width: i32,
) -> usize {
    const SCREEN: i32 = 256 / 8;
    let drawn: Vec<&Npc> = npcs
        .iter()
        .filter(|n| !baked.contains_key(&n.event))
        .collect();
    let rows: BTreeSet<i32> = drawn
        .iter()
        .filter(|n| tiled.contains(&n.event))
        .flat_map(|n| [n.y - 1, n.y])
        .collect();
    let mut most = 0;
    for row in rows {
        let lefts: Vec<i32> = drawn
            .iter()
            .filter(|n| n.y == row || n.y - 1 == row)
            .map(|n| 2 * n.x - 1)
            .collect();
        for camera in 0..=(2 * width - SCREEN).max(0) {
            let slivers = lefts
                .iter()
                .flat_map(|&left| left..left + OBJECT_SLIVERS as i32)
                .filter(|sliver| (camera..camera + SCREEN).contains(sliver))
                .count();
            most = most.max(slivers);
        }
    }
    most + OBJECT_SLIVERS
}

/// Whether `name` is a tile drawn opaque: not blended against its cell nor
/// mixed by the colour math.
fn opaque_tile(name: &str) -> bool {
    name.starts_with(TILE_PREFIX) && unbaked(name) == name && !translucent_name(name)
}

/// The events of `npcs` that go as 8x8 objects: see the module. `masks`
/// and `baked` are the ones painted into the map that keep a row.
pub fn select(
    npcs: &[Npc],
    who: &Moves,
    pages: &[ScannedPage],
    masks: &BTreeSet<usize>,
    baked: &BTreeSet<usize>,
    palette_of: &PaletteOf,
) -> BTreeSet<usize> {
    let dressed: BTreeSet<usize> = pages
        .iter()
        .flat_map(|p| p.given_graphics().map(|(e, _)| e))
        .collect();
    let leaders: BTreeSet<usize> = who.follows.values().copied().collect();
    npcs.iter()
        .filter(|n| {
            let keys = n.keys();
            let graphics = n.graphics.iter().flatten().map(|g| (g.0.clone(), g.1));
            keys.iter().cloned().chain(graphics).all(|k: Key| {
                opaque_tile(&k.0) && palette_of.contains(&k) && !n.outside.contains(&k)
            }) && !dressed.contains(&n.event)
                && !who.follows.contains_key(&n.event)
                && !leaders.contains(&n.event)
                && !who.turning.contains_key(&n.event)
                && !who.turners.contains(&n.event)
                && !masks.contains(&n.event)
                && !baked.contains(&n.event)
        })
        .map(|n| n.event)
        .collect()
}

/// The looks of the `tiled` events, in the order they are numbered: every
/// tile some page of theirs shows, once.
pub fn looks(npcs: &[Npc], tiled: &BTreeSet<usize>) -> Vec<Key> {
    let mut out: BTreeSet<Key> = BTreeSet::new();
    for npc in npcs.iter().filter(|n| tiled.contains(&n.event)) {
        out.extend(npc.keys());
        out.extend(npc.graphics.iter().flatten().map(|g| (g.0.clone(), g.1)));
    }
    out.into_iter().collect()
}

/// A look's four 8x8 tiles out of its pose's sixteen —see
/// [`QUARTERS`]—, and which of them draw something, one bit each in that
/// order.
pub fn quarters(pose: &[Vec<u8>]) -> ([Vec<u8>; 4], u8) {
    let tiles = QUARTERS.map(|q| pose[q].clone());
    let mask = tiles
        .iter()
        .enumerate()
        .filter(|(_, t)| t.iter().any(|&b| b != 0))
        .fold(0u8, |m, (k, _)| m | 1 << k);
    (tiles, mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::Moves;

    fn npc(event: usize, charset: &str, pages: &[Option<&str>]) -> Npc {
        Npc {
            event,
            x: 0,
            y: 0,
            charset: charset.into(),
            index: 0,
            pose: 0,
            layer: 1,
            blocks: true,
            speed: 3,
            animates: false,
            visible: true,
            translucent: false,
            changes: pages.len() > 1,
            graphics: pages
                .iter()
                .map(|p| p.map(|c| (c.to_string(), 0, 0)))
                .collect(),
            layers: vec![1; pages.len()],
            steps: vec![false; pages.len()],
            tile_pass: None,
            outside: Default::default(),
            appears: false,
        }
    }

    fn palettes(keys: &[&str]) -> PaletteOf {
        let mut p = PaletteOf::default();
        for k in keys {
            p.set((k.to_string(), 0), 0);
        }
        p
    }

    #[test]
    fn a_tile_on_every_page_goes_as_small_objects_and_a_character_does_not() {
        let npcs = [
            npc(0, "@tile:chip:5", &[Some("@tile:chip:5")]),
            npc(
                1,
                "@tile:chip:5",
                &[Some("@tile:chip:5"), Some("@tile:chip:9"), None],
            ),
            npc(2, "@tile:chip:5", &[Some("@tile:chip:5"), Some("People")]),
            npc(3, "People", &[Some("People")]),
        ];
        let p = palettes(&["@tile:chip:5", "@tile:chip:9", "People"]);
        let none = BTreeSet::new();
        let who = Moves::default();
        let tiled = select(&npcs, &who, &[], &none, &none, &p);
        assert_eq!(tiled, [0, 1].into());
        let looks = looks(&npcs, &tiled);
        assert_eq!(
            looks,
            [
                ("@tile:chip:5".to_string(), 0),
                ("@tile:chip:9".to_string(), 0)
            ]
        );
    }

    #[test]
    fn what_a_route_dresses_turns_or_paints_keeps_its_object() {
        let npcs: Vec<Npc> = (0..6)
            .map(|e| npc(e, "@tile:chip:5", &[Some("@tile:chip:5")]))
            .collect();
        let p = palettes(&["@tile:chip:5"]);
        let mut who = Moves::default();
        who.turning.insert(1, BTreeSet::new());
        who.follows.insert(2, 3);
        let page = ScannedPage {
            event: 5,
            page: 0,
            trigger: 0,
            compiles: true,
            route_targets: vec![0],
            route_graphics: vec![(0, 0)],
            route_turns: vec![],
            route_poses: vec![],
            own_route: false,
            own_graphics: Vec::new(),
            own_poses: 0,
            turns: false,
        };
        let masks = BTreeSet::from([4]);
        let baked = BTreeSet::from([5]);
        let tiled = select(&npcs, &who, &[page], &masks, &baked, &p);
        assert!(tiled.is_empty(), "{tiled:?}");
    }

    #[test]
    fn a_tile_without_a_palette_or_translucent_keeps_its_object() {
        let npcs = [
            npc(0, "@tile:chip:5", &[Some("@tile:chip:5")]),
            npc(1, "@tile:chip:7", &[Some("@tile:chip:7")]),
        ];
        let p = palettes(&["@tile:chip:5"]);
        let none = BTreeSet::new();
        let tiled = select(&npcs, &Moves::default(), &[], &none, &none, &p);
        assert_eq!(tiled, [0].into());
    }

    #[test]
    fn a_quarter_that_draws_nothing_is_left_out_of_the_mask() {
        let mut pose = vec![vec![0u8; 32]; 16];
        pose[9][0] = 1;
        pose[14][31] = 7;
        let (tiles, mask) = quarters(&pose);
        assert_eq!(mask, 0b1001);
        assert_eq!(tiles[3][31], 7);
    }

    /// Two rows of a gate six wide: the lines of the row between have the
    /// twelve, at four slivers each. A gate one screen away does not count
    /// with them, nor one painted into the map.
    #[test]
    fn a_line_counts_the_rows_that_reach_it_on_one_screen() {
        let at = |event: usize, x: i32, y: i32| Npc {
            x,
            y,
            ..npc(event, "tile~5", &[None])
        };
        let gate = |first: usize, x: i32| {
            (0..12).map(move |k| at(first + k, x + (k % 6) as i32, 5 + (k / 6) as i32))
        };
        let near: Vec<Npc> = gate(0, 4).collect();
        let tiled: BTreeSet<usize> = (0..24).collect();
        let none = BTreeMap::new();
        assert_eq!(busiest_line(&near, &none, &tiled, 60), 12 * 4 + 4);
        let both: Vec<Npc> = gate(0, 4).chain(gate(12, 40)).collect();
        assert_eq!(busiest_line(&both, &none, &tiled, 60), 12 * 4 + 4);
        let painted = (0..6).map(|e| (e, (e, 5))).collect();
        assert_eq!(busiest_line(&near, &painted, &tiled, 60), 6 * 4 + 4);
        // Somebody who is no tile, on lines without one, is not looked at.
        assert_eq!(busiest_line(&near, &none, &BTreeSet::from([0]), 60), 52);
        let far = [at(0, 1, 1), at(1, 1, 9), at(2, 2, 9), at(3, 3, 9)];
        assert_eq!(busiest_line(&far, &none, &BTreeSet::from([0]), 60), 8);
    }
}
