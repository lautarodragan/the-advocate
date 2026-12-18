//! On which map a page is, at each of its commands.
//!
//! A page that `Teleport`s keeps running on the other side, and from there
//! on everything it names —an event by its id, "this event", a panorama—
//! is looked up on the map it is on: `Game_Map::GetEvent`. What only reads
//! the page has to know which that is, and the order of the commands in the
//! list does not say: the `else` of a branch that jumped comes after the
//! jump and is reached without it.
//!
//! So the ways through the page are followed —the arms of every block, the
//! loops, the labels, what ends it—, and each command gets every map it can
//! be reached on. With one, the page is there for certain; with more, only
//! the console knows, when it runs.

use crate::picture::Up;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const SHOW_CHOICE: i32 = 10140;
const ENEMY_ENCOUNTER: i32 = 10710;
const OPEN_SHOP: i32 = 10720;
const SHOW_INN: i32 = 10730;
pub(crate) const COND_BRANCH: i32 = 12010;
pub(crate) const BATTLE_COND_BRANCH: i32 = 13310;
const LABEL: i32 = 12110;
const JUMP_TO_LABEL: i32 = 12120;
const LOOP: i32 = 12210;
const BREAK_LOOP: i32 = 12220;
const END_EVENT_PROCESSING: i32 = 12310;
const CALL_EVENT: i32 = 12330;
const GAME_OVER: i32 = 12420;
const RETURN_TO_TITLE: i32 = 12510;
const COND_ELSE: i32 = 22010;
const COND_END: i32 = 22011;
const BATTLE_COND_END: i32 = 23311;
const END_LOOP: i32 = 22210;

/// Each command that opens a block, the ones that start another of its arms
/// at the same indent, and the one that closes it.
pub(crate) const BLOCKS: [(i32, &[i32], i32); 6] = [
    (COND_BRANCH, &[COND_ELSE], COND_END),
    (BATTLE_COND_BRANCH, &[23310], BATTLE_COND_END),
    (SHOW_CHOICE, &[20140], 20141),
    (ENEMY_ENCOUNTER, &[20710, 20711, 20712], 20713),
    (OPEN_SHOP, &[20720, 20721], 20722),
    (SHOW_INN, &[20730, 20731], 20732),
];

/// A map, as a page knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// The one the page started on, not having left it.
    Own,
    /// The one with that id, after a jump: its own too, if it came back,
    /// since RM2k's frame no longer knows whose page it is.
    Other(i32),
    /// Where a variable says.
    Unknown,
}

/// What [`Whereabouts`] reads of a command: its code, its indent and its
/// first parameter, a label's number.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub code: i32,
    pub indent: i32,
    pub number: i32,
}

/// On which map a page is at each of its commands: see the module.
#[derive(Clone, Debug)]
pub struct Whereabouts {
    /// Every place each command is reached on, and past the last one, where
    /// the page ends: none if nothing reaches it.
    reached: Vec<BTreeSet<Place>>,
    /// One of them, and whether it is the only one: see [`Whereabouts::at`].
    chosen: Vec<(Place, bool)>,
    /// Where each command takes the page from its chosen place.
    taken: Vec<Option<Place>>,
}

impl Whereabouts {
    /// Follows a page. `goes` says where a command —its index— leaves the
    /// page if it is run on a place, and none if it stays; it is asked again
    /// for each place, and must answer the same.
    pub fn of(lines: &[Line], mut goes: impl FnMut(usize, Place) -> Option<Place>) -> Whereabouts {
        let after = ways(lines);
        let mut moved: BTreeMap<(usize, Place), Option<Place>> = BTreeMap::new();
        let mut reached = vec![BTreeSet::new(); lines.len() + 1];
        reached[0].insert(Place::Own);
        let mut pending = VecDeque::from([0]);
        while let Some(i) = pending.pop_front() {
            if i == lines.len() {
                continue;
            }
            let out: BTreeSet<Place> = reached[i]
                .iter()
                .map(|&p| {
                    moved
                        .entry((i, p))
                        .or_insert_with(|| goes(i, p))
                        .unwrap_or(p)
                })
                .collect();
            for &next in &after[i] {
                let before = reached[next].len();
                reached[next].extend(out.iter().copied());
                if reached[next].len() > before {
                    pending.push_back(next);
                }
            }
        }
        // The choice, in the order of the list.
        let mut landings = vec![Place::Own];
        let mut called: Option<(i32, usize)> = None;
        // Where calls in a branch that ended led.
        let mut led: BTreeSet<Place> = BTreeSet::new();
        let (mut chosen, mut taken) = (Vec::new(), Vec::new());
        for (i, line) in lines.iter().enumerate() {
            if let Some((_, was)) = called.take_if(|(at, _)| line.indent < *at) {
                led.extend(landings.drain(was..));
            }
            let places = &reached[i];
            let last = landings.iter().rev().find(|p| places.contains(p));
            let place = match places.first() {
                Some(&only) if places.len() == 1 => only,
                // It may not have left.
                Some(_) if places.contains(&Place::Own) && !led.contains(&Place::Own) => Place::Own,
                // None of the landings above, or nothing reaches it.
                _ => *last.unwrap_or(&landings[landings.len() - 1]),
            };
            let others = places.iter().filter(|&&p| p != place && !led.contains(&p));
            chosen.push((place, others.count() == 0));
            let to = moved.get(&(i, place)).copied().flatten();
            taken.push(to);
            let Some(to) = to else { continue };
            if line.code != CALL_EVENT {
                called = None;
            } else if line.indent > 0 && called.is_none() {
                called = Some((line.indent, landings.len()));
            }
            landings.push(to);
        }
        Whereabouts {
            reached,
            chosen,
            taken,
        }
    }

    /// Where the page is at command `i`, and whether it is there for
    /// certain. Where it may be on more than one map —past the end of a
    /// branch that jumped, or on a loop's way back— it is **its own**, if it
    /// may not have left it: a page that goes through one branch after
    /// another, each for its case, jumps in one of them and has nothing to do
    /// in the rest, so whoever gets to a later one did not jump. The Frozen
    /// World's monsters take their turn so, and A Blurred Line's two scenes
    /// in Pierson's room; no page of the thirteen games that came to the
    /// compiler by 2026-12-18 asks for the other. If it left for certain, it
    /// is the last of them a command above landed on.
    ///
    /// But past a branch where a **call** jumped, it is where it was before,
    /// for as certain as it was: the branch is taken as if it had not been.
    /// And a command nothing reaches is where the jump above it left the
    /// page.
    pub fn at(&self, i: usize) -> (Place, bool) {
        self.chosen[i]
    }

    /// Every place command `i` is reached on; none if nothing reaches it.
    pub fn every(&self, i: usize) -> &BTreeSet<Place> {
        &self.reached[i]
    }

    /// Where the page ends, if every way through it ends on one place.
    pub fn end(&self) -> Option<Place> {
        let ends = &self.reached[self.reached.len() - 1];
        ends.first().copied().filter(|_| ends.len() == 1)
    }

    /// Where command `i` takes the page, if it moves it.
    pub fn taken(&self, i: usize) -> Option<Place> {
        self.taken[i]
    }
}

/// Whether the command starts an arm of a block that is not its first body.
pub(crate) fn is_arm(line: &Line) -> bool {
    BLOCKS.iter().any(|b| b.1.contains(&line.code))
}

/// Whether the block opened by `code` is a branch: its first body follows it
/// at once, and its `else` runs when it does not.
pub(crate) fn is_branch(code: i32) -> bool {
    matches!(code, COND_BRANCH | BATTLE_COND_BRANCH)
}

/// The commands that may run after each one; past the last is the end. A
/// body ends past its whole block: that RM2k skips the arms after it is
/// [`crate::leftovers`]'s to say.
pub(crate) fn ways(lines: &[Line]) -> Vec<Vec<usize>> {
    let end = lines.len();
    let is_arm = |j: usize| is_arm(&lines[j]);
    // What a command falls into: the next, or if that starts another arm,
    // past the block.
    let next = |i: usize| -> usize {
        let j = i + 1;
        if j >= end || !is_arm(j) {
            return j;
        }
        let k = lines[j].indent;
        (j + 1..end)
            .find(|&n| lines[n].indent <= k && !(lines[n].indent == k && is_arm(n)))
            .unwrap_or(end)
    };
    // The arms of the block command `i` opens and, if it can go past them
    // all, what closes it.
    let arms = |i: usize, starts: &[i32], closes: i32| -> Vec<usize> {
        let k = lines[i].indent;
        let mut out = Vec::new();
        for j in (i + 1..end).filter(|&j| lines[j].indent <= k) {
            if lines[j].indent == k && starts.contains(&lines[j].code) {
                out.push(j);
                continue;
            }
            let has_else = is_branch(lines[i].code) && !out.is_empty();
            if lines[j].indent == k && lines[j].code == closes && !has_else {
                out.push(j);
            }
            break;
        }
        out
    };
    let label =
        |number: i32| (0..end).find(|&j| lines[j].code == LABEL && lines[j].number == number);
    (0..end)
        .map(|i| {
            let line = lines[i];
            match line.code {
                GAME_OVER | RETURN_TO_TITLE => vec![],
                END_EVENT_PROCESSING => vec![end],
                JUMP_TO_LABEL => vec![label(line.number).unwrap_or(next(i))],
                BREAK_LOOP => {
                    let closes = (i + 1..end).find(|&j| lines[j].code == END_LOOP);
                    vec![closes.map_or(end, |j| j + 1)]
                }
                END_LOOP => {
                    let opens = (0..i)
                        .rev()
                        .find(|&j| lines[j].code == LOOP && lines[j].indent == line.indent);
                    vec![opens.unwrap_or(next(i))]
                }
                _ => {
                    let Some((code, starts, closes)) = BLOCKS.iter().find(|b| b.0 == line.code)
                    else {
                        return vec![next(i)];
                    };
                    let mut out = arms(i, starts, *closes);
                    if is_branch(*code) || out.is_empty() {
                        out.push(next(i));
                    }
                    out
                }
            }
        })
        .collect()
}

/// What a page did with the pictures of each map it is on, up to the command
/// it is at: see [`Up`]. A map it jumps to starts with none of it, since
/// what was up before was put there over another map.
#[derive(Clone, Debug)]
pub struct UpByMap {
    by: BTreeMap<Place, Up>,
    landed: Option<Place>,
}

impl UpByMap {
    /// The page starts with what its caller did.
    pub fn new(own: Up) -> UpByMap {
        UpByMap {
            by: BTreeMap::from([(Place::Own, own)]),
            landed: None,
        }
    }

    /// The page goes through command `i`.
    pub fn passes(
        &mut self,
        page: &Whereabouts,
        i: usize,
        line: Line,
        string: &str,
        parameters: &[i32],
    ) {
        if let Some(to) = self.landed.take() {
            self.by.insert(to, Up::default());
        }
        for up in self.by.values_mut() {
            up.passes(line.code, line.indent, string, parameters);
        }
        self.landed = page.taken(i);
    }

    /// What it did up to the command it last went through, being on `place`.
    pub fn up(&self, place: Place) -> Up {
        self.by.get(&place).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TELEPORT: i32 = 10810;
    const CALL: i32 = CALL_EVENT;
    const OPTION: i32 = 20140;
    const CHOICE_END: i32 = 20141;
    use Place::{Other, Own, Unknown};

    /// A command: its indent, its code and its number, the map a jump goes
    /// to.
    fn line(&(indent, code, number): &(i32, i32, i32)) -> Line {
        Line {
            code,
            indent,
            number,
        }
    }

    fn follow(lines: &[(i32, i32, i32)]) -> Whereabouts {
        let lines: Vec<Line> = lines.iter().map(line).collect();
        Whereabouts::of(&lines, |i, _| match (lines[i].code, lines[i].number) {
            (TELEPORT | CALL, 0) => Some(Unknown),
            (TELEPORT | CALL, to) => Some(Other(to)),
            _ => None,
        })
    }

    /// Where the page is at each of its marks, the commands of code 0: in
    /// their order, and none where it is not certain.
    fn marks(lines: &[(i32, i32, i32)]) -> Vec<Option<Place>> {
        let page = follow(lines);
        (0..lines.len())
            .filter(|&i| lines[i].1 == 0)
            .map(|i| Some(page.at(i)).filter(|w| w.1).map(|w| w.0))
            .collect()
    }

    #[test]
    fn the_else_of_a_branch_that_jumped_is_on_its_own_map() {
        // El Dorado's river bank: the jump is two branches deep.
        let page = [
            (0, 0, 0),
            (0, COND_BRANCH, 0),
            (1, COND_BRANCH, 0),
            (2, TELEPORT, 5),
            (2, 0, 0),
            (1, COND_ELSE, 0),
            (2, 0, 0),
            (1, COND_END, 0),
            (1, 0, 0),
            (0, COND_ELSE, 0),
            (1, 0, 0),
            (0, COND_END, 0),
            (0, 0, 0),
        ];
        assert_eq!(
            marks(&page),
            [Some(Own), Some(Other(5)), Some(Own), None, Some(Own), None]
        );
        // Where it may be on either, it is said to be on its own.
        assert_eq!(follow(&page).at(12), (Own, false));
        assert_eq!(follow(&page).every(12), &BTreeSet::from([Own, Other(5)]));
        assert_eq!(follow(&page).end(), None);
    }

    #[test]
    fn the_other_options_of_a_choice_are_on_its_own_map() {
        assert_eq!(
            marks(&[
                (0, SHOW_CHOICE, 0),
                (0, OPTION, 0),
                (1, TELEPORT, 5),
                (1, 0, 0),
                (0, OPTION, 1),
                (1, 0, 0),
                (0, OPTION, 2),
                (1, TELEPORT, 7),
                (1, 0, 0),
                (0, CHOICE_END, 0),
                (0, 0, 0),
            ]),
            [Some(Other(5)), Some(Own), Some(Other(7)), None]
        );
        // A battle's handlers too.
        assert_eq!(
            marks(&[
                (0, ENEMY_ENCOUNTER, 0),
                (0, 20710, 0),
                (1, TELEPORT, 5),
                (0, 20712, 0),
                (1, 0, 0),
                (0, 20713, 0),
            ]),
            [Some(Own)]
        );
    }

    #[test]
    fn what_follows_an_arm_that_ends_the_page_is_on_its_own_map() {
        for ends in [END_EVENT_PROCESSING, GAME_OVER, RETURN_TO_TITLE] {
            assert_eq!(
                marks(&[
                    (0, COND_BRANCH, 0),
                    (1, TELEPORT, 5),
                    (1, ends, 0),
                    (0, COND_END, 0),
                    (0, 0, 0),
                ]),
                [Some(Own)]
            );
        }
        // And where both arms jump to the same one, there.
        assert_eq!(
            marks(&[
                (0, COND_BRANCH, 0),
                (1, TELEPORT, 5),
                (0, COND_ELSE, 0),
                (1, TELEPORT, 5),
                (0, COND_END, 0),
                (0, 0, 0),
            ]),
            [Some(Other(5))]
        );
    }

    #[test]
    fn a_label_is_on_every_map_its_jumps_come_from() {
        let page = |number: i32| {
            marks(&[
                (0, COND_BRANCH, 0),
                (1, JUMP_TO_LABEL, number),
                (0, COND_END, 0),
                (0, TELEPORT, 5),
                (0, 0, 0),
                (0, LABEL, 1),
                (0, 0, 0),
            ])
        };
        assert_eq!(page(1), [Some(Other(5)), None]);
        // No label with that number: the jump does nothing.
        assert_eq!(page(2), [Some(Other(5)), Some(Other(5))]);
    }

    /// The Way's lessons: a jump into a battle's victory, from which its other
    /// handlers are not reached.
    #[test]
    fn a_body_jumped_into_ends_past_its_block() {
        assert_eq!(
            marks(&[
                (0, COND_BRANCH, 0),
                (1, TELEPORT, 5),
                (1, JUMP_TO_LABEL, 1),
                (0, COND_END, 0),
                (0, ENEMY_ENCOUNTER, 0),
                (0, 20710, 0),
                (1, LABEL, 1),
                (1, 0, 0),
                (0, 20711, 0),
                (1, 0, 0),
                (0, 20713, 0),
                (0, 0, 0),
            ]),
            [None, Some(Own), None]
        );
    }

    #[test]
    fn a_loop_comes_back_from_where_it_jumped() {
        let page = [
            (0, LOOP, 0),
            (1, 0, 0),
            (1, COND_BRANCH, 0),
            (2, BREAK_LOOP, 0),
            (1, COND_END, 0),
            (1, TELEPORT, 5),
            (1, 0, 0),
            (0, END_LOOP, 0),
            (0, 0, 0),
        ];
        assert_eq!(marks(&page), [None, Some(Other(5)), None]);
        // At the top, above every jump, the page is said to be on its own.
        assert_eq!(follow(&page).at(1), (Own, false));
    }

    /// Past the end of a branch that jumped, the page is said to be on its own
    /// map, and not for certain; by a call, as if the branch had not been.
    #[test]
    fn past_a_branch_that_jumped_the_page_is_said_to_be_on_its_own_map() {
        let page = |code: i32| {
            follow(&[
                (0, COND_BRANCH, 0),
                (1, code, 5),
                (0, COND_END, 0),
                (0, 0, 0),
            ])
            .at(3)
        };
        assert_eq!(page(TELEPORT), (Own, false));
        assert_eq!(page(CALL), (Own, true));
        // The Frozen World's monsters: one branch after another.
        let cases = follow(&[
            (0, COND_BRANCH, 0),
            (1, TELEPORT, 5),
            (1, 0, 0),
            (0, COND_END, 0),
            (0, COND_BRANCH, 0),
            (1, 0, 0),
            (0, COND_END, 0),
        ]);
        assert_eq!(cases.at(2), (Other(5), true));
        assert_eq!(cases.at(5), (Own, false));
        // One that left for certain is where it jumped last, and a jump that
        // ended the page is not one of the places after it.
        let ended = follow(&[
            (0, TELEPORT, 3),
            (0, COND_BRANCH, 0),
            (1, TELEPORT, 5),
            (0, COND_END, 0),
            (0, COND_BRANCH, 0),
            (1, TELEPORT, 7),
            (1, END_EVENT_PROCESSING, 0),
            (0, COND_END, 0),
            (0, 0, 0),
        ]);
        assert_eq!(ended.at(8), (Other(5), false));
        // Nothing reaches it: where the jump above left the page.
        let dead = follow(&[(0, TELEPORT, 0), (0, GAME_OVER, 0), (0, 0, 0)]);
        assert_eq!(dead.at(2).0, Unknown);
        assert!(dead.every(2).is_empty());
    }

    /// The pictures put up in the `else` are its map's, whatever the branch
    /// did on the other side.
    #[test]
    fn each_map_has_its_own_pictures() {
        const SHOW: i32 = 11110;
        let page = [
            (0, SHOW, 1),
            (0, COND_BRANCH, 0),
            (1, TELEPORT, 5),
            (1, SHOW, 2),
            (1, 0, 0),
            (0, COND_ELSE, 0),
            (1, 0, 0),
        ];
        let places = follow(&page);
        let mut pictures = UpByMap::new(Up::default());
        let mut up = Vec::new();
        for (i, l) in page.iter().enumerate() {
            pictures.passes(&places, i, line(l), "Lamp", &[l.2]);
            if l.1 == 0 {
                let up_there = pictures.up(places.at(i).0);
                up.push([1, 2].map(|n| up_there.shown(n, "lamp")));
            }
        }
        assert_eq!(up, [[false, true], [true, false]]);
    }
}
