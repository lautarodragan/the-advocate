//! Which switches a game can ever turn on.
//!
//! RM2k turns one on from a `ControlSwitches`, from a move route, from a
//! switch item the party uses —if something gives it—, from a switch skill
//! and from an enemy's action. A common event's commands count only if it
//! can run, and one that asks for a switch runs only if something turns that
//! switch on, so the answer grows until nothing new does: a menu that only
//! opens itself again is never opened.
//!
//! **It errs toward turning on**: a switch it says nothing turns on is one no
//! command the game can run reaches, and one it says can be on may never be.
//! Every page counts whatever its conditions, every branch is taken, every
//! troop is met, a switch or an item picked by a variable is any of them,
//! and whoever can learn a skill is not asked. What it does not see is what
//! is not in the game: a debug screen that writes the switches.

use crate::reach::route_switches_on;
use ditto::schema::{Actor, Enemy, Item, ItemType, Skill, SkillType};
use std::collections::{BTreeMap, BTreeSet};

const CONTROL_SWITCHES: i32 = 10210;
const CHANGE_ITEMS: i32 = 10320;
const OPEN_SHOP: i32 = 10720;
const MOVE_EVENT: i32 = 11330;
const CALL_EVENT: i32 = 12330;
/// RPG Maker 2003's, of a troop's page.
const CALL_COMMON_EVENT: i32 = 1005;

/// `ControlSwitches`' operation that turns them off: the others turn them
/// on or flip them.
const SWITCH_OFF: i32 = 1;
/// `ChangeItems`' operation that takes them, and how many if a number says.
const ITEMS_TAKE: i32 = 1;
const COUNT_NUMBER: i32 = 0;
/// Where an `OpenShop`'s goods start.
const SHOP_GOODS: usize = 4;

/// A command, as its code and its integers.
pub type Command<'a> = (i32, &'a [i32]);

/// Numbers of switches or of items: some, or any if a variable picks one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Numbers {
    any: bool,
    /// Inclusive, as a command names them.
    ranges: BTreeSet<(i32, i32)>,
}

impl Numbers {
    pub fn has(&self, n: i32) -> bool {
        self.any || self.ranges.iter().any(|&(a, b)| a <= n && n <= b)
    }

    fn one(&mut self, n: i32) {
        self.ranges.insert((n, n));
    }

    fn add(&mut self, other: Numbers) {
        self.any |= other.any;
        self.ranges.extend(other.ranges);
    }
}

/// The switches command `c` turns on or flips: a `ControlSwitches`'s, or
/// those of a `MoveEvent`'s route.
pub fn turned_on_by((code, p): Command) -> Numbers {
    let mut out = Numbers::default();
    match (code, p) {
        (CONTROL_SWITCHES, &[mode, first, last, op, ..]) if op != SWITCH_OFF => match mode {
            0 => out.one(first),
            1 => {
                out.ranges.insert((first, last));
            }
            _ => out.any = true,
        },
        (MOVE_EVENT, _) => route_switches_on(p).into_iter().for_each(|s| out.one(s)),
        _ => {}
    }
    out
}

/// The items command `c` can give: a `ChangeItems`' —one that takes a
/// negative number of them gives them, and a variable can hold one— or a shop's goods.
fn given_by((code, p): Command) -> Numbers {
    let mut out = Numbers::default();
    match (code, p) {
        (CHANGE_ITEMS, &[ITEMS_TAKE, _, _, COUNT_NUMBER, n, ..]) if n >= 0 => {}
        (CHANGE_ITEMS, &[_, 0, item, ..]) => out.one(item),
        (CHANGE_ITEMS, _) => out.any = true,
        (OPEN_SHOP, _) => p.iter().skip(SHOP_GOODS).for_each(|&i| out.one(i)),
        _ => {}
    }
    out
}

/// The common events command `c` calls. None of the modes RM2k has reads
/// the number from a variable; one it does not have calls any.
fn called_by((code, p): Command) -> Numbers {
    let mut out = Numbers::default();
    match (code, p) {
        (CALL_EVENT, &[0, n, ..]) | (CALL_COMMON_EVENT, &[n, ..]) => out.one(n),
        // A map event's page, by its number or by a variable: every page of
        // every map counts already.
        (CALL_EVENT, &[1 | 2, ..]) => {}
        (CALL_EVENT, _) => out.any = true,
        _ => {}
    }
    out
}

/// What makes a common event run without being called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    /// Nothing: it is only called.
    Called,
    /// It always does: automatic or parallel, with no switch.
    Always,
    /// Automatic or parallel, while its switch is on.
    On(i32),
}

/// What a game has that can turn a switch on.
pub struct Game<'a> {
    pub items: &'a BTreeMap<i32, Item>,
    pub skills: &'a [Skill],
    pub enemies: &'a BTreeMap<i32, Enemy>,
    pub actors: &'a BTreeMap<i32, Actor>,
    /// The commands that run whatever the switches are: every page of the
    /// maps and of the troops, and the caller's own.
    pub commands: Vec<Command<'a>>,
    /// The switches the pages' own routes turn on: see
    /// [`crate::reach::page_switches_on`].
    pub routes: Vec<i32>,
    pub commons: BTreeMap<i32, (Runs, Vec<Command<'a>>)>,
    /// The common events something other than a command calls.
    pub called: BTreeSet<i32>,
}

/// Which switches a game can turn on, and which common events what can run
/// calls: see the module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnedOn {
    switches: Numbers,
    called: Numbers,
}

impl TurnedOn {
    pub fn of(game: &Game) -> TurnedOn {
        let mut out = TurnedOn::default();
        for s in game.skills {
            if s.r#type == SkillType::Switch {
                out.switches.one(s.switch_id);
            }
        }
        for a in game.enemies.values().flat_map(|e| &e.actions) {
            if a.switch_on {
                out.switches.one(a.switch_on_id);
            }
        }
        for &s in &game.routes {
            out.switches.one(s);
        }
        // What nobody has to give: what an enemy drops, and what an actor
        // starts with on, which can be taken off.
        let mut items = Numbers::default();
        for e in game.enemies.values() {
            items.one(e.drop_id);
        }
        for e in game.actors.values().map(|a| &a.initial_equipment) {
            for i in [
                e.weapon_id,
                e.shield_id,
                e.armor_id,
                e.helmet_id,
                e.accessory_id,
            ] {
                items.one(i);
            }
        }
        for &n in &game.called {
            out.called.one(n);
        }
        let mut read = |commands: &[Command], out: &mut TurnedOn| {
            for &c in commands {
                out.switches.add(turned_on_by(c));
                items.add(given_by(c));
                out.called.add(called_by(c));
            }
            for i in game.items.values() {
                if i.r#type == ItemType::Switch && items.has(i.id) {
                    out.switches.one(i.switch_id);
                }
            }
        };
        read(&game.commands, &mut out);
        let mut waiting: Vec<_> = game.commons.iter().collect();
        loop {
            let (run, rest): (Vec<_>, Vec<_>) = waiting.into_iter().partition(|(n, (runs, _))| {
                out.calls(**n)
                    || match runs {
                        Runs::Called => false,
                        Runs::Always => true,
                        Runs::On(s) => out.can(*s),
                    }
            });
            if run.is_empty() {
                return out;
            }
            for (_, (_, commands)) in run {
                read(commands, &mut out);
            }
            waiting = rest;
        }
    }

    /// Whether something can turn `switch` on.
    pub fn can(&self, switch: i32) -> bool {
        self.switches.has(switch)
    }

    /// Whether something that can run calls `common`: it runs then whatever
    /// its own switch is.
    pub fn calls(&self, common: i32) -> bool {
        self.called.has(common)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: i32 = 150;
    /// The switch the item turns on, and one of a common event.
    const BY_ITEM: i32 = 335;
    const OTHER: i32 = 340;

    /// What `pages` turn on in a game with a switch item, and with `commons`.
    fn turned(
        pages: &[(i32, Vec<i32>)],
        commons: &[(i32, Runs, Vec<(i32, Vec<i32>)>)],
    ) -> TurnedOn {
        turned_with(pages, commons, |_, _| {})
    }

    fn turned_with(
        pages: &[(i32, Vec<i32>)],
        commons: &[(i32, Runs, Vec<(i32, Vec<i32>)>)],
        database: impl Fn(&mut Enemy, &mut Skill),
    ) -> TurnedOn {
        fn refs(list: &[(i32, Vec<i32>)]) -> Vec<Command<'_>> {
            list.iter().map(|(c, p)| (*c, p.as_slice())).collect()
        }
        let item = Item {
            id: ITEM,
            r#type: ItemType::Switch,
            switch_id: BY_ITEM,
            ..Default::default()
        };
        let (mut enemy, mut skill) = (Enemy::default(), Skill::default());
        database(&mut enemy, &mut skill);
        TurnedOn::of(&Game {
            items: &BTreeMap::from([(ITEM, item)]),
            skills: &[skill],
            enemies: &BTreeMap::from([(1, enemy)]),
            actors: &BTreeMap::new(),
            commands: refs(pages),
            routes: Vec::new(),
            commons: commons
                .iter()
                .map(|(n, runs, list)| (*n, (*runs, refs(list))))
                .collect(),
            called: BTreeSet::new(),
        })
    }

    fn on(switch: i32) -> (i32, Vec<i32>) {
        (CONTROL_SWITCHES, vec![0, switch, switch, 0])
    }

    fn give(item: i32) -> (i32, Vec<i32>) {
        (CHANGE_ITEMS, vec![0, 0, item, 0, 1])
    }

    #[test]
    fn a_command_turns_on_a_switch_a_range_or_by_a_variable_any() {
        let one = |p: Vec<i32>| turned(&[(CONTROL_SWITCHES, p)], &[]);
        assert!(one(vec![0, 7, 7, 0]).can(7));
        assert!(!one(vec![0, 7, 7, 0]).can(8));
        // Flipped, it can come on; off, never.
        assert!(one(vec![0, 7, 7, 2]).can(7));
        assert!(!one(vec![0, 7, 7, 1]).can(7));
        assert!(one(vec![1, 5, 9, 0]).can(9));
        assert!(!one(vec![1, 5, 9, 0]).can(10));
        assert!(one(vec![2, 5, 0, 0]).can(4000));
    }

    /// `Switch ON` —32— of switch 200, two bytes of seven bits.
    #[test]
    fn a_route_turns_a_switch_on() {
        let route = vec![10001, 8, 0, 0, 0, 32, 0x81, 0x48];
        assert!(turned(&[(MOVE_EVENT, route)], &[]).can(200));
    }

    #[test]
    fn a_switch_item_counts_only_if_something_can_give_it() {
        assert!(!turned(&[], &[]).can(BY_ITEM));
        assert!(!turned(&[give(ITEM + 1)], &[]).can(BY_ITEM));
        assert!(turned(&[give(ITEM)], &[]).can(BY_ITEM));
        // Taken away, it is not given; unless a variable says how many.
        let take = |how: i32| (CHANGE_ITEMS, vec![1, 0, ITEM, how, 3]);
        assert!(!turned(&[take(0)], &[]).can(BY_ITEM));
        assert!(turned(&[take(1)], &[]).can(BY_ITEM));
        // By a variable, any; and a shop's goods, which start at the fifth.
        assert!(turned(&[(CHANGE_ITEMS, vec![0, 1, 9, 0, 1])], &[]).can(BY_ITEM));
        let shop = |goods: &[i32]| (OPEN_SHOP, [&[0, 0, 0, 0], goods].concat());
        assert!(turned(&[shop(&[3, ITEM])], &[]).can(BY_ITEM));
        assert!(!turned(&[shop(&[3])], &[]).can(BY_ITEM));
        // And what an enemy drops.
        let dropped = turned_with(&[], &[], |enemy, _| enemy.drop_id = ITEM);
        assert!(dropped.can(BY_ITEM));
    }

    #[test]
    fn a_switch_skill_and_an_enemy_s_action_turn_theirs_on() {
        let skill = turned_with(&[], &[], |_, skill| {
            skill.r#type = SkillType::Switch;
            skill.switch_id = OTHER;
        });
        assert!(skill.can(OTHER));
        let action = |switch_on| {
            turned_with(&[], &[], |enemy, _| {
                enemy.actions.push(ditto::schema::EnemyAction {
                    switch_on,
                    switch_on_id: OTHER,
                    ..Default::default()
                })
            })
        };
        assert!(action(true).can(OTHER));
        assert!(!action(false).can(OTHER));
    }

    /// A Blurred Line's common event 11 turns its switch on again as it
    /// closes, and nothing else does.
    #[test]
    fn a_common_event_counts_only_if_it_can_run() {
        let itself = (11, Runs::On(BY_ITEM), vec![on(BY_ITEM), on(OTHER)]);
        assert!(!turned(&[], std::slice::from_ref(&itself)).can(OTHER));
        // Opened by the item, it turns on the other too, which another
        // waits for.
        let after = (12, Runs::On(OTHER), vec![on(7)]);
        let commons = [after, itself];
        assert!(turned(&[give(ITEM)], &commons).can(7));
        assert!(!turned(&[], &commons).can(7));
        // Called, or with no switch to wait for.
        let only_called = [(20, Runs::Called, vec![on(7)])];
        assert!(!turned(&[], &only_called).can(7));
        assert!(turned(&[(CALL_EVENT, vec![0, 20, 0])], &only_called).can(7));
        assert!(turned(&[], &[(21, Runs::Always, vec![on(7)])]).can(7));
        // And what is called is said, by what runs only.
        let calling = [(22, Runs::On(OTHER), vec![(CALL_EVENT, vec![0, 23, 0])])];
        assert!(!turned(&[], &calling).calls(23));
        assert!(turned(&[on(OTHER)], &calling).calls(23));
        // And an item a common event that runs gives.
        assert!(turned(&[], &[(21, Runs::Always, vec![give(ITEM)])]).can(BY_ITEM));
    }
}
