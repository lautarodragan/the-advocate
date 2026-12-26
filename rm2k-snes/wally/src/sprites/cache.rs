//! A cache of slots, for a map whose events do not fit in VRAM even with
//! the still ones taking turns.
//!
//! Nobody owns a slot: an event asks for one when it comes into view and
//! leaves it when it goes, and the console uploads its pose into whichever
//! it got. Still events showing the same pose share one, as always; one
//! that walks, or a still one whose pages show more than one graphic, has
//! one of its own while it is in view, and so does a still one that
//! animates, which its twins —the same look at the same speed, see
//! `moves`— share. What a cache needs from the
//! converter is only how many slots there are and which still poses there
//! can be: who is in view, and which graphic each one shows, the console
//! knows better —an event whose page draws nothing does not ask—.
//!
//! What can be counted here is how many can be on screen at once by where
//! they start, which says whether the cache is likely to be enough. It is
//! an estimate and not a guarantee: the walking ones move, and two events
//! of scenes that never happen together count as if they did.

use crate::sprites::character::Key;
use crate::sprites::npc::Graphic;
use crate::sprites::share::reach;
use std::collections::{BTreeMap, BTreeSet};

/// How many slots the console keeps track of: one byte each for what it
/// holds and one for how long ago it was drawn. It is the runtime's
/// `CACHE_MAX`, and the emission checks the two agree.
pub const CACHE_MAX: usize = 32;

/// The blocks of 32x32 the sprite bank has room for at most: the 512 tiles
/// an object's nine-bit name reaches. The fixed ones —the hero's, the
/// turn's— come out of these.
pub const BLOCKS: usize = 32;

/// The still poses one map can name: the console keeps what a slot holds in
/// a byte, a still pose below 128 and an event's own slot as 128 plus the
/// event.
pub const STILLS_MAX: usize = 128;

/// The keys of a cache's still drawings: each one's is its place here.
/// `shown` are the ones a page shows, and `turned`, the poses of each
/// character a route turns.
///
/// **A turn moves a row's key by as much as it moves the pose** —`still_turn`
/// in the runtime's cache_slots.s—, so a turned character's poses stay as far
/// apart here as they are in the character, and what is between them, which
/// it can never show, goes to someone else: the four facings of a column
/// leave two places after each, where two more characters' fit. What no page
/// shows and no turn reaches gets no key.
///
/// A place nobody takes repeats the drawing before it, which is never asked
/// for by that key: **a drawing's key is the first place it is in**.
pub fn keys(shown: &BTreeSet<Graphic>, turned: &BTreeMap<Key, BTreeSet<i32>>) -> Vec<Graphic> {
    let mut places: BTreeMap<usize, Graphic> = BTreeMap::new();
    // The ones with the most poses first, which are the hardest to fit.
    let mut combs: Vec<(&Key, &BTreeSet<i32>)> = turned
        .iter()
        .filter(|(_, poses)| !poses.is_empty())
        .collect();
    combs.sort_by_key(|(_, poses)| std::cmp::Reverse(poses.len()));
    for ((sheet, index), poses) in combs {
        let first = poses.first().copied().unwrap_or(0);
        let at = |from: usize, pose: i32| from + (pose - first) as usize;
        let from = (0..)
            .find(|&from| poses.iter().all(|&p| !places.contains_key(&at(from, p))))
            .unwrap_or(0);
        for &pose in poses {
            places.insert(at(from, pose), (sheet.clone(), *index, pose));
        }
    }
    let turns = |g: &&Graphic| {
        let poses = turned.get(&(g.0.clone(), g.1));
        poses.is_some_and(|poses| poses.contains(&g.2))
    };
    let mut place = 0;
    for g in shown.iter().filter(|g| !turns(g)) {
        while places.contains_key(&place) {
            place += 1;
        }
        places.insert(place, g.clone());
    }
    let mut out: Vec<Graphic> = Vec::new();
    for (place, g) in places {
        while let Some(before) = out.last().filter(|_| out.len() < place) {
            out.push(before.clone());
        }
        out.push(g);
    }
    out
}

/// What an event asks the cache for: the slot of a still pose, which others
/// showing it share, or one of its own.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wants {
    Still(usize),
    Own(usize),
}

/// The most different slots that the events at these cells, asking for
/// these, can want at once for some position of the camera: what the
/// console draws is what the 32x32 box puts on screen —[`reach`] cells
/// across and down—. A map smaller than that is one window.
pub fn peak(events: &[(i32, i32, Wants)], width: i32, height: i32) -> usize {
    let (rx, ry) = reach();
    let mut best = 0;
    for cx in 0..=(width - rx).max(0) {
        for cy in 0..=(height - ry).max(0) {
            let seen: BTreeSet<&Wants> = events
                .iter()
                .filter(|(x, y, _)| (cx..cx + rx).contains(x) && (cy..cy + ry).contains(y))
                .map(|(_, _, w)| w)
                .collect();
            best = best.max(seen.len());
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folk(index: i32, pose: i32) -> Graphic {
        ("Folk".to_string(), index, pose)
    }

    fn column(index: i32, column: i32) -> (Key, BTreeSet<i32>) {
        let facings = (0..4).map(|d| d * 3 + column).collect();
        (("Folk".to_string(), index), facings)
    }

    #[test]
    fn who_is_never_turned_goes_in_order() {
        let shown = BTreeSet::from([folk(1, 4), folk(0, 7), folk(0, 1)]);
        let all = [folk(0, 1), folk(0, 7), folk(1, 4)];
        assert_eq!(keys(&shown, &BTreeMap::new()), all);
    }

    /// Three characters turned in one column each take the twelve places one
    /// took, each a turn away by the poses between.
    #[test]
    fn turned_characters_go_between_each_others_poses() {
        let turned = BTreeMap::from([column(0, 1), column(1, 1), column(2, 0)]);
        let out = keys(&BTreeSet::from([folk(0, 1), folk(3, 5)]), &turned);
        assert_eq!(out.len(), 13);
        assert_eq!(out.last(), Some(&folk(3, 5)));
        for ((sheet, index), poses) in &turned {
            let key = |p: i32| out.iter().position(|g| *g == (sheet.clone(), *index, p));
            let first = poses.first().unwrap();
            for p in poses {
                let step = (p - first) as usize;
                assert_eq!(key(*p), key(*first).map(|k| k + step));
            }
        }
    }

    /// What nobody shows still has a drawing, one with a key before it.
    #[test]
    fn a_place_left_over_repeats_the_drawing_before() {
        let out = keys(
            &BTreeSet::from([folk(1, 0)]),
            &BTreeMap::from([column(0, 1)]),
        );
        let poses: Vec<(i32, i32)> = out.iter().map(|g| (g.1, g.2)).collect();
        let between = [(0, 1), (1, 0), (1, 0), (0, 4), (0, 4), (0, 4), (0, 7)];
        assert_eq!(poses[..7], between);
        assert_eq!(out.len(), 10);
    }

    #[test]
    fn the_same_still_pose_counts_once_and_whoever_walks_counts_alone() {
        let events = [
            (0, 0, Wants::Still(0)),
            (1, 0, Wants::Still(0)),
            (2, 0, Wants::Own(2)),
            (3, 0, Wants::Own(3)),
        ];
        assert_eq!(peak(&events, 40, 40), 3);
    }

    #[test]
    fn only_what_one_camera_shows_counts_together() {
        // 18 cells apart across: never on the same screen.
        let events = [
            (0, 0, Wants::Own(0)),
            (18, 0, Wants::Own(1)),
            (17, 0, Wants::Own(2)),
        ];
        assert_eq!(peak(&events, 40, 40), 2);
        // A map smaller than the screen is all one window.
        assert_eq!(
            peak(&[(0, 0, Wants::Own(0)), (9, 9, Wants::Own(1))], 10, 10),
            2
        );
    }
}
