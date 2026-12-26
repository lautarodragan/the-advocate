//! What a map's still events ask a cache of slots to name, when it is more
//! than it can: who asks for each, and the fewest events to change so that it
//! has names enough. Only the report of a map left out asks for it: see
//! [`crate::report`].

use crate::sprites::cache::keys;
use crate::sprites::character::Key;
use crate::sprites::npc::Graphic;
use std::collections::{BTreeMap, BTreeSet};

/// The events that ask a cache for one name, by RM2k id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AskedBy {
    /// The ones a page of theirs shows it.
    pub shown: BTreeSet<i32>,
    /// The ones a route turns, that a turn can leave showing it.
    pub turned: BTreeSet<i32>,
}

impl AskedBy {
    pub fn asked(&self) -> BTreeSet<i32> {
        &self.shown | &self.turned
    }
}

/// The still drawings a conversion would have asked a cache for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PastACache {
    pub names: BTreeMap<Graphic, AskedBy>,
    /// The events a route turns, and the pages that do it.
    pub turners: BTreeMap<i32, Vec<String>>,
    /// The names there are.
    pub most: usize,
}

/// A character of a CharSet: its sheet and its number there.
type Character = (String, i32);

/// Something to change of some events, and the names it saves once the ones
/// before it are changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Whether it is not to turn them any more; if not, to take them out, or
    /// have them draw what others do.
    pub turns: bool,
    pub events: BTreeSet<i32>,
    pub fewer: usize,
    /// The CharSets those are of.
    pub sheets: BTreeSet<String>,
}

impl Change {
    /// Whether it is the same change to other events: as many names for each,
    /// of the same CharSets.
    fn is_like(&self, other: &Change) -> bool {
        self.turns == other.turns
            && self.sheets == other.sheets
            && self.fewer * other.events.len() == other.fewer * self.events.len()
    }
}

/// What a character asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub character: Character,
    pub names: usize,
    /// The names of those that some page shows.
    pub shown: usize,
    pub events: BTreeSet<i32>,
}

impl PastACache {
    /// The names a cache would need: see [`keys`].
    pub fn needed(&self) -> usize {
        let mut shown = BTreeSet::new();
        let mut turned: BTreeMap<Key, BTreeSet<i32>> = BTreeMap::new();
        for (graphic, by) in &self.names {
            if !by.shown.is_empty() {
                shown.insert(graphic.clone());
            }
            if !by.turned.is_empty() {
                let (sheet, index, pose) = graphic;
                let poses = turned.entry((sheet.clone(), *index)).or_default();
                poses.insert(*pose);
            }
        }
        keys(&shown, &turned).len()
    }

    /// How many names too many.
    pub fn over(&self) -> usize {
        self.needed().saturating_sub(self.most)
    }

    /// How many of them a page shows; the rest are the other poses of the
    /// characters a route turns.
    pub fn shown(&self) -> usize {
        self.names.values().filter(|n| !n.shown.is_empty()).count()
    }

    /// The names nobody asks for without `events`.
    pub fn without(&self, events: &BTreeSet<i32>) -> usize {
        let gone = |n: &&AskedBy| n.asked().is_subset(events);
        self.names.values().filter(gone).count()
    }

    /// Each character, the one that asks for the most first.
    pub fn characters(&self) -> Vec<Asked> {
        let mut by: BTreeMap<Character, Asked> = BTreeMap::new();
        for ((sheet, index, _), name) in &self.names {
            let character = (sheet.clone(), *index);
            let of = by.entry(character.clone()).or_insert(Asked {
                character,
                names: 0,
                shown: 0,
                events: BTreeSet::new(),
            });
            of.names += 1;
            of.shown += usize::from(!name.shown.is_empty());
            of.events.extend(&name.asked());
        }
        let mut out: Vec<Asked> = by.into_values().collect();
        out.sort_by_key(|a| std::cmp::Reverse(a.names));
        out
    }

    /// What to change for a cache to have names enough: first not to turn
    /// some, which still show what their pages draw, and then to take some
    /// out; of each, what saves the most names for each event changed.
    pub fn cheapest(&self) -> Vec<Change> {
        let mut left = self.clone();
        let mut out: Vec<Change> = Vec::new();
        while left.over() > 0 {
            let best = |turns| {
                let changes = left.changes(turns).into_iter();
                changes.min_by(|a, b| (a.events.len() * b.fewer).cmp(&(b.events.len() * a.fewer)))
            };
            let Some(best) = best(true).or_else(|| best(false)) else {
                break;
            };
            left.change(&best);
            // Alike and one after another, they are one: a scoreboard's faces.
            match out.last_mut().filter(|last| best.is_like(last)) {
                Some(last) => {
                    last.events.extend(&best.events);
                    last.fewer += best.fewer;
                }
                None => out.push(best),
            }
        }
        out
    }

    /// Whether changing `events` so saves `name`.
    fn saves(name: &AskedBy, turns: bool, events: &BTreeSet<i32>) -> bool {
        (!turns || name.shown.is_empty()) && name.asked().is_subset(events)
    }

    /// What can be changed: the events that ask for some name together.
    fn changes(&self, turns: bool) -> Vec<Change> {
        let asked = self.names.values().map(|n| (n, n.asked()));
        let together: BTreeSet<BTreeSet<i32>> = asked
            .filter(|(n, asked)| Self::saves(n, turns, asked))
            .map(|(_, asked)| asked)
            .collect();
        together
            .into_iter()
            .map(|events| {
                let saved = self.names.iter();
                let saved: Vec<&Graphic> = saved
                    .filter(|(_, n)| Self::saves(n, turns, &events))
                    .map(|(graphic, _)| graphic)
                    .collect();
                Change {
                    turns,
                    fewer: saved.len(),
                    sheets: saved.iter().map(|(sheet, ..)| sheet.clone()).collect(),
                    events,
                }
            })
            .collect()
    }

    fn change(&mut self, change: &Change) {
        self.names.retain(|_, name| {
            if !change.turns {
                name.shown.retain(|e| !change.events.contains(e));
            }
            name.turned.retain(|e| !change.events.contains(e));
            !name.asked().is_empty()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Events 1 and 2 show a pose each of character 0, and a route turns 1;
    /// event 3 shows four of character 1.
    fn asked(most: usize) -> PastACache {
        let mut names: BTreeMap<Graphic, AskedBy> = BTreeMap::new();
        let mut asks = |index, pose, event, shown: bool| {
            let name = names.entry(("Folk".to_string(), index, pose)).or_default();
            if shown {
                name.shown.insert(event);
            } else {
                name.turned.insert(event);
            }
        };
        (0..12).for_each(|pose| asks(0, pose, 1, pose == 0));
        asks(0, 1, 2, true);
        (0..4).for_each(|pose| asks(1, pose, 3, true));
        PastACache {
            names,
            turners: BTreeMap::from([(1, vec!["event 9's page 1".to_string()])]),
            most,
        }
    }

    #[test]
    fn the_character_that_asks_for_the_most_is_first() {
        let past = asked(12);
        assert_eq!((past.names.len(), past.over(), past.shown()), (16, 4, 6));
        let all: Vec<(usize, usize)> = past
            .characters()
            .iter()
            .map(|a| (a.names, a.shown))
            .collect();
        assert_eq!(all, [(12, 2), (4, 4)]);
        // Event 1 alone asks for the poses nobody else shows.
        assert_eq!(past.without(&BTreeSet::from([1])), 11);
    }

    #[test]
    fn the_cheapest_change_is_the_one_that_saves_the_most_for_each_event() {
        let said = |most| -> Vec<(bool, Vec<i32>, usize)> {
            let all = asked(most).cheapest().into_iter();
            all.map(|c| (c.turns, c.events.into_iter().collect(), c.fewer))
                .collect()
        };
        // Not turning event 1 saves its other ten poses; what it still shows
        // goes with it, past the four of event 3.
        assert_eq!(said(12), [(true, vec![1], 10)]);
        assert_eq!(said(3), [(true, vec![1], 10), (false, vec![3], 4)]);
        assert!(said(16).is_empty());
    }
}
