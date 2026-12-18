//! Which variables the game's pointers can reach: a bound, for the
//! converter to warn about the ones nothing keeps.
//!
//! A `ControlVars` can write into `V[V[n]]`, the variable whose number
//! variable `n` holds, and the cartridge keeps only the variables some page
//! names or the project lists —`[events] kept_variables`—: what is written
//! into another is lost. Which one a pointer reaches is known only when the
//! page runs, so what is worked out here is an interval that holds every
//! value the pointer can have, and what it cannot tell it takes as any
//! value at all: it may name too many variables, and is made not to name too
//! few.
//!
//! **A fixed number of passes over every command, and nothing recursive**
//! (taro's): each pass joins into every variable's interval what each
//! command that sets it can put there, read from the intervals of the pass
//! before. A variable that still grows after [`PASSES`] of them —a counter,
//! which one more pass would always find one higher— is taken as unbounded
//! on the side it grows, which happens once per side, so it ends. And
//! within a page, from one command that sets a variable to the next that
//! uses it with nothing in between that could change it, the value is the
//! one it was set to and not the whole game's: it is how games write a
//! list, `n = 2900 + i` and then `V[V[n]]`.
//!
//! A variable some command sets outright is taken as set before it is used:
//! the 0 every variable starts the game with counts only for one that
//! nothing but sums ever touch.
//!
//! **What is not followed**: a value that was itself written through a
//! pointer, into a variable read later by its number. The pointer that
//! wrote it can reach almost anything, and following it would say that of
//! every variable.

use crate::codes::*;
use crate::game::{Command, Game, Map};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// How many passes join as they are; from the next one on, what grows is
/// unbounded.
const PASSES: usize = 3;
/// RM2k's variables go from -9,999,999 to 9,999,999 in the 2003 edition and
/// to six digits in the 2000 one: past either, nothing.
const TOP: i64 = 9_999_999;

/// `ControlVars`: its modes, operations and operands, as RM2k numbers them.
const MODE_RANGE: i32 = 1;
const MODE_POINTER: i32 = 2;
const SET: i32 = 0;
const ADD: i32 = 1;
const SUB: i32 = 2;
const MUL: i32 = 3;
const DIV: i32 = 4;
const MOD: i32 = 5;
const CONSTANT: i32 = 0;
const VARIABLE: i32 = 1;
const RANDOM: i32 = 3;
const ITEM: i32 = 4;
const CHARACTER: i32 = 6;
/// Of a character, its map, its cell and where it faces: none past 999,
/// the most maps RM2k has.
const CHARACTER_SMALL: std::ops::RangeInclusive<i32> = 0..=3;

/// Every value something can have, both ends in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Interval(i64, i64);

const ANYTHING: Interval = Interval(-TOP, TOP);
/// What every variable starts a game with, for one nothing sets outright.
const START: Interval = Interval(0, 0);

impl Interval {
    fn new(a: i64, b: i64) -> Interval {
        Interval(a.min(b).max(-TOP), a.max(b).min(TOP))
    }

    fn join(self, other: Interval) -> Interval {
        Interval(self.0.min(other.0), self.1.max(other.1))
    }

    fn corners(self, other: Interval, f: impl Fn(i64, i64) -> i64) -> Interval {
        let c = [
            f(self.0, other.0),
            f(self.0, other.1),
            f(self.1, other.0),
            f(self.1, other.1),
        ];
        Interval::new(*c.iter().min().unwrap(), *c.iter().max().unwrap())
    }

    /// What `operation` by `by` leaves.
    fn after(self, operation: i32, by: Interval) -> Interval {
        match operation {
            SET => by,
            ADD => self.corners(by, |a, b| a + b),
            SUB => self.corners(by, |a, b| a - b),
            MUL => self.corners(by, |a, b| a * b),
            // By zero RM2k leaves it as it was; by anything else it does
            // not grow, and only a negative divisor turns its sign.
            DIV if by.0 > 0 => self.corners(by, |a, b| a / b),
            DIV => {
                let most = self.0.abs().max(self.1.abs());
                Interval(-most, most)
            }
            // The remainder takes the dividend's sign.
            MOD => {
                let most = (by.0.abs().max(by.1.abs()) - 1).max(0);
                Interval(
                    if self.0 < 0 { -most } else { 0 },
                    if self.1 > 0 { most } else { 0 },
                )
            }
            _ => ANYTHING,
        }
    }
}

/// The game's commands, list by list: each page's and each common event's.
/// Not the troops': a variable a battle sets is taken as any value —see
/// [`battles_set`]—.
fn lists<'a>(game: &'a Game, maps: &'a [Map]) -> impl Iterator<Item = &'a [Command]> {
    maps.iter()
        .flat_map(|m| m.events.iter())
        .flat_map(|e| e.pages.iter())
        .map(|p| &p.commands[..])
        .chain(game.common_events.values().map(|c| &c.commands[..]))
}

/// The variables the troops' pages name, which can hold anything.
fn battles_set(game: &Game) -> BTreeSet<i32> {
    game.troops
        .values()
        .flatten()
        .flat_map(|page| {
            let commands: Vec<Command> = page
                .commands
                .iter()
                .map(crate::troops::as_map_command)
                .collect();
            crate::indices::command_variables(&commands)
        })
        .collect()
}

/// What each variable can hold, the whole game's.
type Held = HashMap<i32, Interval>;

/// The variables a command other than a `ControlVars` sets, what it finds
/// out put there whole.
fn written(c: &Command) -> Vec<i32> {
    let p = &c.parameters;
    match c.code {
        KEY_INPUT_PROC if !p.is_empty() => vec![p[0]],
        INPUT_NUMBER if p.len() >= 2 => vec![p[1]],
        STORE_TERRAIN_ID | STORE_EVENT_ID if p.len() >= 4 => vec![p[3]],
        MEMORIZE_LOCATION if p.len() >= 3 => p[..3].to_vec(),
        _ => vec![],
    }
}

/// Walks one list: `set` gets what each command can leave in a variable
/// —nothing from a sum over one nobody has been seen to set—, and `reached`, each pointer something is written through and where it
/// can point.
fn walk(
    commands: &[Command],
    held: &Held,
    set: &mut impl FnMut(i32, Interval),
    reached: &mut impl FnMut(i32, Interval),
) {
    let mut here: Held = HashMap::new();
    for c in commands {
        let p = &c.parameters;
        let now = |here: &Held, v: i32| here.get(&v).or_else(|| held.get(&v)).copied();
        match c.code {
            CONTROL_VARS if p.len() >= 6 => {
                let b = p.get(6).copied().unwrap_or(0);
                let by = match p[4] {
                    CONSTANT => Interval::new(p[5].into(), p[5].into()),
                    VARIABLE => match now(&here, p[5]) {
                        Some(i) => i,
                        None => {
                            if p[0] != MODE_POINTER {
                                for v in p[1]..=if p[0] == MODE_RANGE { p[2] } else { p[1] } {
                                    here.remove(&v);
                                }
                                continue;
                            }
                            START
                        }
                    },
                    RANDOM => Interval::new(p[5].into(), b.into()),
                    ITEM => Interval(0, 99),
                    CHARACTER if CHARACTER_SMALL.contains(&b) => Interval(0, 999),
                    _ => ANYTHING,
                };
                if p[0] == MODE_POINTER {
                    let at = now(&here, p[1]).unwrap_or(START);
                    reached(p[1], at);
                    here.retain(|&v, _| !(at.0..=at.1).contains(&v.into()));
                    continue;
                }
                let last = if p[0] == MODE_RANGE { p[2] } else { p[1] };
                for v in p[1]..=last {
                    let before = match p[3] {
                        SET => START,
                        _ => match now(&here, v) {
                            Some(i) => i,
                            None => continue,
                        },
                    };
                    let after = before.after(p[3], by);
                    set(v, after);
                    here.insert(v, after);
                }
            }
            // Nothing here changes a variable, and a branch's body is run
            // right after it.
            COMMENT | COMMENT_2 | CONTROL_SWITCHES | COND_BRANCH | END => {}
            _ => {
                // The other commands that write one, and everything that
                // waits, jumps or is jumped to: what was set may have
                // changed.
                here.clear();
                let i = match c.code {
                    KEY_INPUT_PROC => Interval(0, 99),
                    INPUT_NUMBER => {
                        let digits = c.p(0).unwrap_or(0).clamp(0, 7) as u32;
                        Interval(0, 10_i64.pow(digits) - 1)
                    }
                    STORE_TERRAIN_ID | STORE_EVENT_ID => Interval(0, 9999),
                    _ => Interval(0, 999),
                };
                for v in written(c) {
                    set(v, i);
                }
            }
        }
    }
}

/// A stretch of variables some pointers can reach and the cartridge does
/// not keep whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unkept {
    /// The variables that point there, each with the first and the last it
    /// reaches of the stretch.
    pub pointers: Vec<(i32, (i32, i32))>,
    /// The first and the last they can reach, of the game's variables.
    pub reach: (i32, i32),
    /// The first and the last of those nothing keeps, and how many they
    /// are: between the two there can be variables with a slot.
    pub unkept: (i32, i32),
    pub count: usize,
}

/// The variables the game can write through a pointer and that have no slot
/// in `slots`. `last` is the game's last variable: a pointer that can hold
/// anything is taken as far as that.
pub fn unkept(game: &Game, maps: &[Map], slots: &BTreeMap<i32, usize>, last: i32) -> Vec<Unkept> {
    let points =
        |c: &Command| c.code == CONTROL_VARS && c.parameters.first() == Some(&MODE_POINTER);
    if !lists(game, maps).flatten().any(points) {
        return Vec::new();
    }
    let mut held: Held = battles_set(game)
        .into_iter()
        .map(|v| (v, ANYTHING))
        .collect();
    // What nothing sets outright starts at 0; the rest is not known until
    // some pass gets to it.
    let (mut outright, mut named) = (BTreeSet::new(), BTreeSet::new());
    for c in lists(game, maps).flatten() {
        let p = &c.parameters;
        if c.code != CONTROL_VARS || p.len() < 6 {
            outright.extend(written(c));
            continue;
        }
        if p[4] == VARIABLE {
            named.insert(p[5]);
        }
        let last = if p[0] == MODE_RANGE { p[2] } else { p[1] };
        let outright = if p[3] == SET && p[0] != MODE_POINTER {
            &mut outright
        } else {
            &mut named
        };
        outright.extend(p[1]..=last);
    }
    for &v in named.difference(&outright) {
        held.entry(v).or_insert(START);
    }
    for pass in 0.. {
        let mut next = held.clone();
        for commands in lists(game, maps) {
            walk(
                commands,
                &held,
                &mut |v, i| {
                    let before = next.get(&v).copied().unwrap_or(i);
                    next.insert(v, before.join(i));
                },
                &mut |_, _| {},
            );
        }
        if pass >= PASSES {
            for (v, i) in next.iter_mut() {
                let before = held.get(v).copied().unwrap_or(*i);
                if i.0 < before.0 {
                    i.0 = -TOP;
                }
                if i.1 > before.1 {
                    i.1 = TOP;
                }
            }
        }
        let settled = next == held;
        held = next;
        if settled {
            break;
        }
    }
    let mut reach: BTreeMap<i32, Vec<(i32, i32)>> = BTreeMap::new();
    for commands in lists(game, maps) {
        walk(commands, &held, &mut |_, _| {}, &mut |pointer, at| {
            let (a, b) = (at.0.max(1), at.1.min(last.into()));
            if a <= b {
                reach.entry(pointer).or_default().push((a as i32, b as i32));
            }
        });
    }
    // The stretches, those that touch as one, each with who reaches it.
    let mut every: Vec<(i32, i32, i32)> = reach
        .iter()
        .flat_map(|(&n, all)| all.iter().map(move |&(a, b)| (a, b, n)))
        .collect();
    every.sort_unstable();
    let mut joined: Vec<((i32, i32), BTreeMap<i32, (i32, i32)>)> = Vec::new();
    for (a, b, n) in every {
        match joined.last_mut() {
            Some((of, who)) if a <= of.1.saturating_add(1) => {
                of.1 = of.1.max(b);
                let its = who.entry(n).or_insert((a, b));
                its.1 = its.1.max(b);
            }
            _ => joined.push(((a, b), BTreeMap::from([(n, (a, b))]))),
        }
    }
    joined
        .into_iter()
        .filter_map(|(reach, who)| {
            let missing: Vec<i32> = (reach.0..=reach.1)
                .filter(|v| !slots.contains_key(v))
                .collect();
            Some(Unkept {
                pointers: who.into_iter().collect(),
                reach,
                unkept: (*missing.first()?, *missing.last()?),
                count: missing.len(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::CommonEvent;

    /// A `ControlVars`.
    fn vars(p: [i32; 7]) -> Command {
        Command::new(CONTROL_VARS, 0, "", p.to_vec())
    }

    /// What [`unkept`] says of a game of these common events, whose last
    /// variable is 100 and which keeps `kept`.
    fn of(bodies: &[&[Command]], kept: &[i32]) -> Vec<((i32, i32), usize)> {
        let mut game = Game::default();
        for (n, body) in bodies.iter().enumerate() {
            game.common_events.insert(
                n as i32 + 1,
                CommonEvent {
                    trigger: 5,
                    switch_flag: false,
                    switch_id: 1,
                    commands: body.to_vec(),
                },
            );
        }
        let slots = kept.iter().enumerate().map(|(s, &v)| (v, s)).collect();
        unkept(&game, &[], &slots, 100)
            .into_iter()
            .map(|u| (u.unkept, u.count))
            .collect()
    }

    const WRITE: [i32; 7] = [2, 5, 0, 0, 0, 1, 0];

    /// A pointer set to a constant reaches that variable, and nothing is
    /// said of one that is kept.
    #[test]
    fn a_constant_reaches_one_variable() {
        let body = [vars([0, 5, 5, 0, 0, 40, 0]), vars(WRITE)];
        assert_eq!(of(&[&body], &[5]), [((40, 40), 1)]);
        assert_eq!(of(&[&body], &[5, 40]), []);
    }

    /// `n = V[7]`, `n *= 5`, `n += 17`, with 7 a random number from 0 to 3,
    /// or a constant somewhere else: what lies between the two ends and is
    /// not kept. The pointer's other values, in other pages, do not count
    /// here.
    #[test]
    fn a_sum_in_the_page_is_followed() {
        let body = [
            vars([0, 5, 5, 0, 1, 7, 0]),
            vars([0, 5, 5, 3, 0, 5, 0]),
            vars([0, 5, 5, 1, 0, 17, 0]),
            vars(WRITE),
        ];
        let other = [vars([0, 7, 7, 0, 3, 0, 3]), vars([0, 5, 5, 0, 0, 90, 0])];
        assert_eq!(of(&[&body, &other], &[5, 7, 17, 20]), [((18, 32), 14)]);
    }

    /// A counter has no top: from where it starts to the last variable.
    /// So has what nothing here bounds, an actor's experience.
    #[test]
    fn a_counter_reaches_the_last_variable() {
        let body = [
            vars([0, 5, 5, 0, 0, 60, 0]),
            Command::new(LOOP, 0, "", vec![]),
            vars(WRITE),
            vars([0, 5, 5, 1, 0, 1, 0]),
            Command::new(END_LOOP, 0, "", vec![]),
        ];
        assert_eq!(of(&[&body], &[5]), [((60, 100), 41)]);
        let body = [vars([0, 5, 5, 0, 5, 1, 1]), vars(WRITE)];
        assert_eq!(of(&[&body], &[5]), [((1, 100), 99)]);
    }

    /// One that nothing but sums touch starts the game at 0.
    #[test]
    fn a_variable_only_added_to_starts_at_zero() {
        let body = [vars([0, 5, 5, 1, 0, 1, 0]), vars(WRITE)];
        assert_eq!(of(&[&body], &[5]), [((1, 100), 99)]);
        // Through another, set from one nothing sets: 0 + 30.
        let body = [
            vars([0, 5, 5, 0, 1, 8, 0]),
            vars([0, 5, 5, 1, 0, 30, 0]),
            vars(WRITE),
        ];
        assert_eq!(of(&[&body], &[5]), [((30, 30), 1)]);
    }

    /// A pointer that is only read through loses nothing: what no page
    /// writes is zero in RM2k too.
    #[test]
    fn a_read_is_not_warned_about() {
        let body = [vars([0, 5, 5, 0, 0, 40, 0]), vars([0, 6, 6, 0, 2, 5, 0])];
        assert_eq!(of(&[&body], &[5, 6]), []);
    }

    /// A write through a pointer can change the pointer itself.
    #[test]
    fn a_write_that_can_reach_a_variable_forgets_it() {
        let body = [
            vars([0, 5, 5, 0, 0, 5, 0]),
            vars([2, 5, 0, 0, 0, 80, 0]),
            vars(WRITE),
        ];
        // 80 is not followed, but the page's 5 is no longer said to be all
        // it holds: it is whatever the game sets it to, 7 too.
        let other = [vars([0, 5, 5, 0, 0, 7, 0])];
        assert_eq!(of(&[&body, &other], &[5]), [((6, 7), 2)]);
    }
}
