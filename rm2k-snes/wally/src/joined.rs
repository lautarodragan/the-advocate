//! Still events side by side, drawn as one object.
//!
//! A game builds a tree out of events: a CharSet cut in pieces of sixteen
//! pixels, one per cell, each in the middle of its 24x32 pose. The console's
//! object is 32x32, so each piece is an object half empty, and in a map with
//! a cache of slots —[`crate::sprites::cache`]— a slot half empty: Unterwegs
//! in Düsterburg's town, map 310, has thirteen slots and trees of eight
//! pieces, and a house's door across the screen waited for one.
//!
//! So where events wait for a slot, the ones that stand together on a row and
//! whose drawings fit in one object's width **go in one**: the leftmost's row
//! draws them all, moved by the pixels its drawing asks for, and the others
//! keep their event —they block, run and trigger— with no row, as one that
//! draws nothing. What is seen is the same pixel by pixel.
//!
//! **Which ones** ([`groups`]): the caller says who can —still for good, with
//! one look, always there—. Of those, neighbours in the order RM2k stacks
//! them, on the same layer and the same row, with nobody else between: what
//! goes over and under them stays as it was.
//!
//! **An object has one palette**, and a tree's pieces may have got two: the
//! split gives them out by character, looking at its twelve poses. They go
//! together in one of theirs if they are drawn in it no further from the
//! game's colours than each was in its own; if not, apart. Where the map's
//! palettes are full it is often nearer: the pose has fewer colours than its
//! character.

use crate::sprites::character::{nearest, pose_origin, OBJ_H, OBJ_W, SPRITE_H, SPRITE_W};
use crate::sprites::npc::{Graphic, Npc};
use adeleine::{lab_distance, Color};
use rm2k_render::Picture;
use rm2k_rules::chipset::TILE;
use std::collections::{BTreeMap, HashMap};
use voodoo::pack_tile;

/// Where an object's left side is from its cell's, in pixels: the runtime's
/// `SPRITE_OFF_X`.
const OBJECT_LEFT: i32 = -(OBJ_W as i32 - TILE) / 2;
/// And its pose's, which is centred in the object.
const POSE_LEFT: i32 = -(SPRITE_W as i32 - TILE) / 2;

/// Who can go in an object with others: the palette it is drawn with, the
/// first and last column its pose draws on, and how far from its colours each
/// palette of the map draws it, `None` for one it may not take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Can {
    pub palette: usize,
    pub columns: (i32, i32),
    pub cost: Vec<Option<i64>>,
}

/// Events that go in one object, back to front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Joined {
    /// Whose row draws them, the first in the order they are stacked, and
    /// the others.
    pub events: Vec<usize>,
    /// The object's left side on the map, in pixels.
    pub left: i32,
    /// How many pixels its row stands to the right of its cell.
    pub nudge: i32,
    /// The palette they are all drawn with.
    pub palette: usize,
}

/// The columns `pose` of character `index` draws on, or `None` if it is blank.
pub fn columns(image: &Picture, index: i32, pose: i32) -> Option<(i32, i32)> {
    let (ox, oy) = pose_origin(index, pose);
    let draws = |x: &i32| (0..SPRITE_H as i64).any(|y| image.get(ox + *x as i64, oy + y)[3] != 0);
    let first = (0..SPRITE_W as i32).find(draws)?;
    let last = (0..SPRITE_W as i32).rev().find(draws)?;
    Some((first, last))
}

/// The colours of `pose` of character `index`, at 15 bits, with their pixels.
fn colours(image: &Picture, index: i32, pose: i32) -> HashMap<Color, i64> {
    let (ox, oy) = pose_origin(index, pose);
    let mut out = HashMap::new();
    for y in 0..SPRITE_H as i64 {
        for x in 0..SPRITE_W as i64 {
            let p = image.get(ox + x, oy + y);
            if p[3] != 0 {
                *out.entry([p[0] >> 3, p[1] >> 3, p[2] >> 3]).or_insert(0) += 1;
            }
        }
    }
    out
}

/// How far from its colours `palette` draws `pose` of character `index`, each
/// pixel with the nearest it has: the sum of [`lab_distance`]. `None` if the
/// palette is empty.
pub fn cost(image: &Picture, index: i32, pose: i32, palette: &[Color]) -> Option<i64> {
    let nearest = |c: &Color| palette.iter().map(|p| lab_distance(*p, *c)).min();
    colours(image, index, pose)
        .iter()
        .map(|(c, n)| Some(nearest(c)? * n))
        .sum()
}

/// The one of their palettes that draws them all nearest to their colours, if
/// it is no further than each in its own.
fn palette_of_all(them: &[&Can]) -> Option<usize> {
    let all = |palette: usize| -> Option<i64> {
        them.iter()
            .map(|c| c.cost.get(palette).copied().flatten())
            .sum()
    };
    let own: i64 = them
        .iter()
        .map(|c| c.cost.get(c.palette).copied().flatten())
        .sum::<Option<i64>>()?;
    them.iter()
        .filter_map(|c| Some((all(c.palette)?, c.palette)))
        .min()
        .filter(|(far, _)| *far <= own)
        .map(|(_, palette)| palette)
}

/// The groups of `npcs` that go in one object each: see the module. From the
/// left, each as long as it goes on fitting.
pub fn groups(npcs: &[Npc], can: &BTreeMap<usize, Can>) -> Vec<Joined> {
    /// One being gathered: its events and what each can, its row, the pixels
    /// it draws on, the cell of the first and the palette of all.
    struct Open<'a> {
        events: Vec<usize>,
        them: Vec<&'a Can>,
        row: (i32, i32),
        span: (i32, i32),
        x: i32,
        palette: usize,
    }
    let mut order: Vec<&Npc> = npcs.iter().collect();
    order.sort_by_key(|n| (n.layer, n.y, n.x, n.event));
    let mut out = Vec::new();
    let mut close = |open: Option<Open>| {
        if let Some(o) = open.filter(|o| o.events.len() > 1) {
            out.push(Joined {
                events: o.events,
                left: o.span.0,
                nudge: o.span.0 - (o.x * TILE + OBJECT_LEFT),
                palette: o.palette,
            });
        }
    };
    let mut open: Option<Open> = None;
    for npc in order {
        let Some(this) = can.get(&npc.event) else {
            close(open.take());
            continue;
        };
        let at = npc.x * TILE + POSE_LEFT;
        let span = (at + this.columns.0, at + this.columns.1);
        let row = (npc.layer, npc.y);
        if let Some(o) = open.as_mut().filter(|o| o.row == row) {
            let both = (o.span.0.min(span.0), o.span.1.max(span.1));
            o.them.push(this);
            if both.1 - both.0 < OBJ_W as i32 {
                if let Some(palette) = palette_of_all(&o.them) {
                    o.events.push(npc.event);
                    o.span = both;
                    o.palette = palette;
                    continue;
                }
            }
        }
        close(open.replace(Open {
            events: vec![npc.event],
            them: vec![this],
            row,
            span,
            x: npc.x,
            palette: this.palette,
        }));
    }
    close(open);
    out
}

/// An object's sixteen tiles, by rows, out of what each of its events draws,
/// back to front: where its cell is from the object's left side, in pixels,
/// its sheet and its graphic. In `palette`, each pixel with its nearest.
pub fn compose(drawn: &[(i32, &Picture, &Graphic)], palette: &[Color]) -> Vec<Vec<u8>> {
    let mut whole = [[0u8; OBJ_W]; OBJ_H];
    let mut entries: HashMap<Color, u8> = HashMap::new();
    for (cell, image, (_, index, pose)) in drawn {
        let (ox, oy) = pose_origin(*index, *pose);
        for (y, row) in whole.iter_mut().enumerate().take(SPRITE_H) {
            for x in 0..SPRITE_W as i32 {
                let p = image.get(ox + x as i64, oy + y as i64);
                let to = cell + POSE_LEFT + x;
                // What falls outside is a blank side of its pose.
                if p[3] == 0 || !(0..OBJ_W as i32).contains(&to) {
                    continue;
                }
                let c = [p[0] >> 3, p[1] >> 3, p[2] >> 3];
                row[to as usize] = *entries.entry(c).or_insert_with(|| {
                    let near = nearest(palette, c);
                    palette.iter().position(|p| *p == near).unwrap_or(0) as u8 + 1
                });
            }
        }
    }
    (0..16)
        .map(|k| {
            let mut cell = [[0u8; 8]; 8];
            for (y, row) in cell.iter_mut().enumerate() {
                row.copy_from_slice(&whole[k / 4 * 8 + y][k % 4 * 8..k % 4 * 8 + 8]);
            }
            pack_tile(&cell, 4)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc(event: usize, x: i32, y: i32, layer: i32) -> Npc {
        Npc {
            event,
            x,
            y,
            charset: "Tree".into(),
            index: 0,
            pose: 0,
            layer,
            blocks: true,
            speed: 3,
            animates: false,
            visible: true,
            translucent: false,
            changes: false,
            graphics: vec![Some(("Tree".into(), 0, 0))],
            layers: vec![layer],
            steps: vec![false],
            tile_pass: None,
            outside: Default::default(),
            appears: false,
        }
    }

    /// Sixteen pixels in the middle, in palette 2, which draws it as well as
    /// palette 5 does.
    fn piece() -> Can {
        Can {
            palette: 2,
            columns: (4, 19),
            cost: vec![None, None, Some(7), None, None, Some(7)],
        }
    }

    fn events(joined: &[Joined]) -> Vec<Vec<usize>> {
        joined.iter().map(|j| j.events.clone()).collect()
    }

    #[test]
    fn pieces_of_a_cell_go_two_by_two() {
        let npcs: Vec<Npc> = (0..5).map(|k| npc(k, 3 + k as i32, 7, 1)).collect();
        let can = (0..5).map(|k| (k, piece())).collect();
        let joined = groups(&npcs, &can);
        assert_eq!(events(&joined), [vec![0, 1], vec![2, 3]]);
        // The first's sixteen pixels are its cell's, and so is the object.
        assert_eq!((joined[0].left, joined[0].nudge), (48, 8));
    }

    #[test]
    fn a_row_or_a_layer_apart_stay_apart() {
        let npcs = [
            npc(0, 3, 7, 1),
            npc(1, 4, 8, 1),
            npc(2, 4, 7, 2),
            npc(3, 4, 7, 1),
        ];
        let can: BTreeMap<usize, Can> = (0..4).map(|k| (k, piece())).collect();
        assert_eq!(events(&groups(&npcs, &can)), [vec![0, 3]]);
    }

    /// Two in different palettes go in the one of theirs that draws both
    /// nearest, and only if it is no further than each in its own.
    #[test]
    fn two_palettes_become_one_if_nothing_is_drawn_further_from_its_colour() {
        let npcs = [npc(0, 3, 7, 1), npc(1, 4, 7, 1)];
        let other = |cost: [i64; 2]| Can {
            palette: 5,
            cost: vec![None, Some(0), Some(cost[0]), None, None, Some(cost[1])],
            ..piece()
        };
        let joined = |cost| groups(&npcs, &BTreeMap::from([(0, piece()), (1, other(cost))]));
        assert_eq!(joined([3, 9])[0].palette, 2);
        assert_eq!(joined([9, 9])[0].palette, 2);
        assert_eq!(joined([20, 9])[0].palette, 5);
        // Palette 5 draws the first worse than its own.
        let mut first = piece();
        first.cost[5] = Some(8);
        let can = BTreeMap::from([(0, first), (1, other([20, 9]))]);
        assert!(groups(&npcs, &can).is_empty());
    }

    /// One that cannot, stacked between two that can: joined, one of them
    /// would go to its other side.
    #[test]
    fn nobody_is_left_in_the_middle() {
        let npcs = [npc(0, 3, 7, 1), npc(1, 3, 7, 1), npc(2, 4, 7, 1)];
        let can = BTreeMap::from([(0, piece()), (2, piece())]);
        assert!(groups(&npcs, &can).is_empty());
    }

    #[test]
    fn a_whole_pose_is_too_wide_for_its_neighbour_but_not_for_its_cell_s() {
        let npcs = [npc(0, 3, 7, 1), npc(1, 3, 7, 1), npc(2, 4, 7, 1)];
        let whole = Can {
            columns: (0, 23),
            ..piece()
        };
        let can = (0..3).map(|k| (k, whole.clone())).collect();
        assert_eq!(events(&groups(&npcs, &can)), [vec![0, 1]]);
    }

    /// A sheet whose poses 0, 1 and 2 of character 0 draw columns 4 to 19 in
    /// a colour each.
    fn sheet() -> Picture {
        let mut picture = Picture::transparent(288, 256);
        for y in 0..SPRITE_H {
            for x in (0..72).filter(|x| (4..20).contains(&(x % 24))) {
                let at = (y * 288 + x) * 4;
                let light = 80 * (x / 24 + 1) as u8;
                picture.rgba[at..at + 4].copy_from_slice(&[light, light, light, 255]);
            }
        }
        picture
    }

    #[test]
    fn the_object_draws_each_where_it_stood_and_the_last_on_top() {
        let image = sheet();
        assert_eq!(columns(&image, 0, 0), Some((4, 19)));
        assert_eq!(columns(&image, 0, 3), None);
        let pose = |k: i32| ("Tree".to_string(), 0, k);
        let [a, b, c] = [pose(0), pose(1), pose(2)];
        // The three greys at 15 bits, the second a shade off.
        let palette = [[30, 30, 30], [10, 10, 10], [19, 19, 19]];
        let drawn = [(0, &image, &a), (16, &image, &b), (16, &image, &c)];
        let tiles = compose(&drawn[..2], &palette);
        assert_eq!(tiles.len(), 16);
        // Four bits a pixel, a plane a byte: entry 2 on the left, 3 beside it.
        let entry = |t: &[u8]| (0..4).map(|p| (t[p % 2 + p / 2 * 16] & 1) << p).sum::<u8>();
        let row = |tiles: &[Vec<u8>]| -> Vec<u8> { tiles[..4].iter().map(|t| entry(t)).collect() };
        assert_eq!(row(&tiles), [2, 2, 3, 3]);
        assert_eq!(row(&compose(&drawn, &palette)), [2, 2, 1, 1]);
        assert_eq!(cost(&image, 0, 0, &palette), Some(0));
        assert!(cost(&image, 0, 1, &palette) > Some(0));
        assert_eq!(cost(&image, 0, 1, &[]), None);
    }
}
