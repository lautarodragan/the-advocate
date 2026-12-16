//! An actor's experience and level, its parameters at a level with its
//! equipment on, and the skills it knows, as RM2k computes them.
//!
//! easyrpg-player's `Game_Actor` —`CalculateExp`, `MakeExpList`,
//! `GetNextExp`, `GetMaxLevel`, `SetLevel`, `ChangeExp`, `GetAtk` and its
//! siblings, `LearnLevelSkills`— and its `MaxExpValue` and `MaxLevel`,
//! with the values an RM2k database gives them. easyrpg's `double` is
//! `f64` and C++'s `(int)` truncation is `as i64`, so there is no
//! approximation to declare.

use ditto::schema::{Actor, Class, Item};
use std::collections::BTreeMap;

/// RM2k's `MaxExpValue()`.
pub const EXP_MAX: i64 = 999_999;
/// RM2k's `MaxLevel()`.
pub const LEVEL_MAX: i64 = 50;

/// The six parameter curves of `Parameters`, in the format's order.
pub const CURVES: [&str; 6] = ["maxhp", "maxsp", "attack", "defense", "spirit", "agility"];

/// Each parameter per level, from level 1, in the order of [`CURVES`].
pub fn curves(actor: &Actor) -> [&[i16]; 6] {
    let p = &actor.parameters;
    [
        &p.maxhp, &p.maxsp, &p.attack, &p.defense, &p.spirit, &p.agility,
    ]
}

/// `Game_Actor::GetMaxLevel`: RM2k's, capped by `final_level`.
pub fn max_level(actor: &Actor) -> i64 {
    (actor.final_level as i64).clamp(1, LEVEL_MAX)
}

/// `SetLevel` clamps the initial level between 1 and the maximum; that is
/// also what a 0 in the database reads as.
pub fn initial_level(actor: &Actor) -> i64 {
    (actor.initial_level as i64).clamp(1, max_level(actor))
}

/// Which of `Game_Actor::CalculateExp`'s two formulas a game levels by:
/// RPG Maker 2000's or RPG Maker 2003's, by the database's engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formula {
    Rm2000,
    Rm2003,
}

/// What `Game_Actor::CalculateExp` reads: the formula, and the base, the
/// inflation and the correction —**the class's** when the save's
/// `class_id` names one, which only RPG Maker 2003's `ChangeClass` does,
/// the actor's otherwise—, with the actor's [`max_level`], which the list
/// and `GetNextExp` stop at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Curve {
    pub formula: Formula,
    pub base: i32,
    pub inflation: i32,
    pub correction: i32,
    pub max_level: i64,
}

impl Curve {
    /// The curve `CalculateExp` takes for `actor`: from `class` when the
    /// actor was changed to one that exists, from the actor otherwise, as
    /// easyrpg does; an RPG Maker 2000 database has no classes.
    pub fn of(actor: &Actor, class: Option<&Class>, formula: Formula) -> Curve {
        let (base, inflation, correction) = match class {
            Some(c) => (c.exp_base, c.exp_inflation, c.exp_correction),
            None => (actor.exp_base, actor.exp_inflation, actor.exp_correction),
        };
        Curve {
            formula,
            base,
            inflation,
            correction,
            max_level: max_level(actor),
        }
    }

    /// RPG Maker 2000's curve of `actor`, with its own numbers.
    pub fn rm2000(actor: &Actor) -> Curve {
        Curve::of(actor, None, Formula::Rm2000)
    }
}

/// `Game_Actor::CalculateExp`: the **accumulated** experience it takes to
/// go from `level` to the next.
///
/// RPG Maker 2000's loop runs from the level downward, and the inflation
/// is recomputed with a fixed `level + 1` —the argument's, not the
/// loop's—: that is what easyrpg does, and not a typo here. RPG Maker
/// 2003's is a plain sum, `base + i * inflation + correction` for each
/// level `i` up to it, in integers.
pub fn exp_for(curve: &Curve, level: i64) -> i64 {
    let mut result: i64 = 0;
    match curve.formula {
        Formula::Rm2000 => {
            let mut base = curve.base as f64;
            let mut inflation = 1.5 + curve.inflation as f64 * 0.01;
            let correction = curve.correction as f64;
            for _ in 0..level.max(0) {
                result = result.saturating_add((correction + base) as i64);
                base *= inflation;
                inflation = ((level + 1) as f64 * 0.002 + 0.8) * (inflation - 1.0) + 1.0;
            }
        }
        Formula::Rm2003 => {
            for i in 1..=level.max(0) {
                result = result.saturating_add(
                    curve.base as i64 + i * curve.inflation as i64 + curve.correction as i64,
                );
            }
        }
    }
    result.min(EXP_MAX)
}

/// `Game_Actor::MakeExpList`: `list[n]` is what it takes to go from `n` to
/// `n + 1`, and `list[0]` is zero. Its length is the curve's max level.
pub fn exp_list(curve: &Curve) -> Vec<i64> {
    std::iter::once(0)
        .chain((1..curve.max_level).map(|n| exp_for(curve, n)))
        .collect()
}

/// `Game_Actor::GetNextExp(level)`: -1 at the cap.
pub fn next_exp(curve: &Curve, level: i64) -> i64 {
    if level >= curve.max_level || level <= -1 {
        -1
    } else if level == 0 {
        0
    } else {
        exp_for(curve, level)
    }
}

/// The experience it starts with: the `Game_Actor` constructor sets the
/// level to 0 and calls `ChangeLevel(initial_level)`, which leaves it at
/// `GetBaseExp()`, that is `GetNextExp(level - 1)`.
pub fn initial_exp(actor: &Actor, curve: &Curve) -> i64 {
    next_exp(curve, initial_level(actor) - 1).max(0)
}

/// `Game_Actor::ChangeExp(exp + amount)` for an amount that does not take
/// away, which is the only kind a battle or an event that adds gives:
/// `(level, exp)` after it.
///
/// easyrpg's loop goes up while `GetNextExp(level)` is not -1 and does not
/// pass the new experience; at the cap it keeps going until its turns run
/// out, and `SetLevel` caps the level anyway.
pub fn add_exp(curve: &Curve, mut level: i64, exp: i64, amount: i64) -> (i64, i64) {
    let new_exp = (exp + amount).clamp(0, EXP_MAX);
    if new_exp > exp {
        for _ in level + 1..=curve.max_level {
            let next = next_exp(curve, level);
            if next != -1 && next > new_exp {
                break;
            }
            level += 1;
        }
    }
    (level.min(curve.max_level), new_exp)
}

/// `Game_Actor::GetBaseExp()` at `level`: what it takes to have reached it,
/// `GetNextExp(level - 1)`.
pub fn base_exp(curve: &Curve, level: i64) -> i64 {
    next_exp(curve, level - 1).max(0)
}

/// Where an actor stands: its level, its experience and the skills it
/// knows, sorted. It is what `ChangeExp` and `ChangeLevel` move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    pub level: i64,
    pub exp: i64,
    pub skills: Vec<i32>,
}

impl Standing {
    /// `Game_Actor::ChangeLevel(level)`: `SetLevel` clamps it between 1 and
    /// [`max_level`]; going up it learns what its table teaches at the
    /// levels it went through, and the experience goes up to the new
    /// level's base if it was below; going down, the experience drops to
    /// the new level's base if it had reached the next one. Going down it
    /// forgets nothing, as in RM2k.
    ///
    /// Returns the skills it learned and did not know, in the order of its
    /// table: that is `LearnLevelSkills`' order, and the level-up message
    /// names them in it, because `LearnSkill` only announces a new one.
    pub fn change_level(&mut self, actor: &Actor, curve: &Curve, level: i64) -> Vec<i32> {
        let old = self.level;
        self.level = level.clamp(1, max_level(actor));
        let mut learned = Vec::new();
        if self.level > old {
            for l in &actor.skills {
                let at = l.level as i64;
                if l.skill_id != 0
                    && old < at
                    && at <= self.level
                    && !self.skills.contains(&l.skill_id)
                {
                    self.skills.push(l.skill_id);
                    learned.push(l.skill_id);
                }
            }
            self.skills.sort_unstable();
            self.exp = self.exp.max(base_exp(curve, self.level));
        } else if self.level < old && self.exp >= next_exp(curve, self.level) {
            self.exp = base_exp(curve, self.level);
        }
        learned
    }

    /// `Game_Actor::ChangeExp(exp)`: the experience clamped to
    /// [`EXP_MAX`], and the level that goes with it —up while the next
    /// level's is reached, down while the current one's is not—, through
    /// [`Standing::change_level`]. Returns what that one learned.
    pub fn change_exp(&mut self, actor: &Actor, curve: &Curve, exp: i64) -> Vec<i32> {
        let new_exp = exp.clamp(0, EXP_MAX);
        let mut level = self.level;
        if new_exp > self.exp {
            for _ in self.level + 1..=max_level(actor) {
                let next = next_exp(curve, level);
                if next != -1 && next > new_exp {
                    break;
                }
                level += 1;
            }
        } else if new_exp < self.exp {
            for i in (2..=self.level).rev() {
                if new_exp >= next_exp(curve, i - 1) {
                    break;
                }
                level -= 1;
            }
        }
        self.exp = new_exp;
        if level != self.level {
            self.change_level(actor, curve, level)
        } else {
            Vec::new()
        }
    }
}

/// The cap of attack, defense, spirit and agility: `Game_Actor::GetAtk`
/// and its siblings clamp them to 1..`PARAM_MAX`.
pub const PARAM_MAX: i64 = 999;

/// The four curves equipment adds to, in the order of [`points`].
pub const EQUIPPED: [&str; 4] = ["attack", "defense", "spirit", "agility"];

/// The level an actor starts at, as the database says it:
/// `Game_Actor::Setup`, which calls `ChangeLevel(initial_level)`, with a 0
/// read as 1.
///
/// It is not [`initial_level`], which also caps it at [`max_level`]: the
/// parameters and the skills have always been read at this one, and the
/// two only differ in a database whose initial level passes its final one.
pub fn level_of(actor: &Actor) -> i64 {
    match actor.initial_level {
        0 => 1,
        level => level as i64,
    }
}

/// One of the six curves by its name in [`CURVES`]; `None` if no curve
/// has that name.
pub fn curve<'a>(actor: &'a Actor, which: &str) -> Option<&'a [i16]> {
    let at = CURVES.iter().position(|&c| c == which)?;
    Some(curves(actor)[at])
}

/// A curve at `level`: the database's table starts at level 1, so the
/// index is the level minus one, and past its end it is 0. A level below 1
/// is not one RM2k has: `None`.
pub fn curve_at(values: &[i16], level: i64) -> Option<i64> {
    let at = usize::try_from(level - 1).ok()?;
    Some(values.get(at).map_or(0, |&v| v as i64))
}

/// What an item adds when equipped: attack, defense, spirit, agility.
pub fn points(item: &Item) -> [i64; 4] {
    [
        item.atk_points1 as i64,
        item.def_points1 as i64,
        item.spi_points1 as i64,
        item.agi_points1 as i64,
    ]
}

/// The four [`EQUIPPED`] parameters of a level, `base`, with this
/// equipment on: what each item adds, and each clamped to 1..[`PARAM_MAX`]
/// like `Game_Actor::GetAtk` and its siblings.
pub fn with_equipment<'a>(
    base: [i64; 4],
    equipment: impl IntoIterator<Item = &'a Item>,
) -> [i64; 4] {
    let mut out = base;
    for item in equipment {
        for (o, p) in out.iter_mut().zip(points(item)) {
            *o += p;
        }
    }
    out.map(|o| o.clamp(1, PARAM_MAX))
}

/// An actor's equipment slots: weapon, shield, armor, helmet and accessory.
pub const EQUIPMENT_SLOTS: usize = 5;

/// An actor's starting equipment: weapon, shield, armor, helmet and
/// accessory, by item number, 0 for none.
pub fn initial_equipment(actor: &Actor) -> Vec<i32> {
    let e = &actor.initial_equipment;
    vec![
        e.weapon_id,
        e.shield_id,
        e.armor_id,
        e.helmet_id,
        e.accessory_id,
    ]
}

/// The weapon's and the shield's slots, in the order of
/// [`initial_equipment`].
pub const SLOT_WEAPON: usize = 0;
pub const SLOT_SHIELD: usize = 1;

/// `Game_Actor::ChangeEquipment` on `equipment` and `inventory`, item
/// number to how many: what the slot had goes back to the inventory and
/// the new one comes out of there. A two-handed weapon removes the shield,
/// and a shield removes the two-handed weapon. `item` 0 is unequipping the
/// slot.
///
/// `two_handed` says whether an item is a two-handed weapon; if it says
/// no to an item, so does this, with the change half done.
pub fn change_equipment<E>(
    equipment: &mut [i32],
    inventory: &mut BTreeMap<i32, i64>,
    slot: usize,
    item: i32,
    two_handed: impl Fn(i32) -> Result<bool, E>,
) -> Result<(), E> {
    let remove = |equipment: &mut [i32], inventory: &mut BTreeMap<i32, i64>, r: usize| {
        if equipment[r] != 0 {
            *inventory.entry(equipment[r]).or_insert(0) += 1;
            equipment[r] = 0;
        }
    };
    remove(equipment, inventory, slot);
    if item != 0 {
        *inventory.entry(item).or_insert(0) -= 1;
        equipment[slot] = item;
        if slot == SLOT_WEAPON && two_handed(item)? {
            remove(equipment, inventory, SLOT_SHIELD);
        }
        if slot == SLOT_SHIELD && equipment[SLOT_WEAPON] != 0 && two_handed(equipment[SLOT_WEAPON])?
        {
            remove(equipment, inventory, SLOT_WEAPON);
        }
    }
    Ok(())
}

/// The skills this actor **knows**, usable or not, sorted and without
/// repeats: `Game_Actor::LearnLevelSkills`, the ones with a level lower
/// than or equal to its own. Without `level`, [`level_of`].
pub fn learned_skills(actor: &Actor, level: Option<i64>) -> Vec<i32> {
    let level = level.unwrap_or_else(|| level_of(actor));
    let mut out: Vec<i32> = actor
        .skills
        .iter()
        .filter(|l| l.skill_id != 0 && l.level as i64 <= level)
        .map(|l| l.skill_id)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// At which level this actor learns this skill: the lowest of the rows of
/// its table that name it, or 0 if none does —that one only a
/// `ChangeSkills` teaches—.
pub fn level_learned(actor: &Actor, skill: i32) -> i64 {
    actor
        .skills
        .iter()
        .filter(|l| l.skill_id == skill)
        .map(|l| l.level as i64)
        .min()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_is_read_from_level_one_and_is_zero_past_its_end() {
        let values = [10, 20, 30];
        assert_eq!(curve_at(&values, 1), Some(10));
        assert_eq!(curve_at(&values, 3), Some(30));
        assert_eq!(curve_at(&values, 4), Some(0));
        assert_eq!(curve_at(&values, 0), None);
        assert_eq!(curve_at(&[], 1), Some(0));
    }

    #[test]
    fn a_two_handed_weapon_and_a_shield_take_each_other_off() {
        let two_handed = |item: i32| Ok::<bool, ()>(item == 7);
        let mut equipment = [0, 3, 0, 0, 0];
        let mut inventory = BTreeMap::from([(7, 1), (5, 1)]);
        change_equipment(&mut equipment, &mut inventory, SLOT_WEAPON, 7, two_handed).unwrap();
        assert_eq!(equipment, [7, 0, 0, 0, 0]);
        assert_eq!(inventory, BTreeMap::from([(3, 1), (5, 1), (7, 0)]));
        change_equipment(&mut equipment, &mut inventory, SLOT_SHIELD, 3, two_handed).unwrap();
        assert_eq!(equipment, [0, 3, 0, 0, 0]);
        assert_eq!(inventory, BTreeMap::from([(3, 0), (5, 1), (7, 1)]));
        change_equipment(&mut equipment, &mut inventory, SLOT_SHIELD, 0, two_handed).unwrap();
        assert_eq!(equipment, [0; 5]);
        assert_eq!(inventory[&3], 1);
    }

    #[test]
    fn rpg_maker_2003_sums_its_curve_and_takes_the_class_s_numbers() {
        // LISA: The First's Girl, whose actor and class 1 both say a base
        // of 1, an inflation of 677 and a correction of 40: RPG_RT's menu
        // asks 718 for level 2.
        let girl = Actor {
            initial_level: 1,
            final_level: 50,
            exp_base: 1,
            exp_inflation: 677,
            exp_correction: 40,
            class_id: 1,
            ..Default::default()
        };
        let class = Class {
            id: 1,
            exp_base: 1,
            exp_inflation: 677,
            exp_correction: 40,
            ..Default::default()
        };
        let curve = Curve::of(&girl, Some(&class), Formula::Rm2003);
        assert_eq!(next_exp(&curve, 1), 718);
        assert_eq!(next_exp(&curve, 2), 718 + 1 + 2 * 677 + 40);
        assert_eq!(initial_exp(&girl, &curve), 0);
        // The class's numbers, not the actor's, when they differ.
        let other = Class {
            exp_base: 10,
            exp_inflation: 0,
            exp_correction: 0,
            ..class
        };
        let curve = Curve::of(&girl, Some(&other), Formula::Rm2003);
        assert_eq!(exp_list(&curve)[..4], [0, 10, 20, 30]);
        // And RM2000's formula is still RM2000's.
        assert_eq!(next_exp(&Curve::rm2000(&girl), 1), 41);
    }

    fn learner() -> Actor {
        let row = |level: i32, skill_id: i32| ditto::schema::Learning {
            level,
            skill_id,
            ..Default::default()
        };
        Actor {
            initial_level: 1,
            final_level: 10,
            exp_base: 30,
            exp_inflation: 30,
            skills: vec![row(1, 1), row(3, 7), row(3, 5), row(5, 9)],
            ..Default::default()
        }
    }

    #[test]
    fn changing_the_level_learns_on_the_way_up_and_forgets_nothing_down() {
        let a = learner();
        let c = Curve::rm2000(&a);
        let mut s = Standing {
            level: 1,
            exp: 0,
            skills: vec![1, 5],
        };
        assert_eq!(s.change_level(&a, &c, 4), vec![7]);
        assert_eq!((s.level, s.exp), (4, base_exp(&c, 4)));
        assert_eq!(s.skills, vec![1, 5, 7]);
        assert_eq!(s.change_level(&a, &c, 99), vec![9]);
        assert_eq!(s.level, 10);
        assert_eq!(s.change_level(&a, &c, 2), Vec::<i32>::new());
        assert_eq!((s.level, s.exp), (2, base_exp(&c, 2)));
        assert_eq!(s.skills, vec![1, 5, 7, 9]);
        s.change_level(&a, &c, -3);
        assert_eq!((s.level, s.exp), (1, 0));
    }

    #[test]
    fn changing_the_experience_moves_the_level_both_ways() {
        let a = learner();
        let c = Curve::rm2000(&a);
        let mut s = Standing {
            level: 1,
            exp: 0,
            skills: vec![1],
        };
        let enough = next_exp(&c, 3);
        assert_eq!(s.change_exp(&a, &c, enough), vec![7, 5]);
        assert_eq!((s.level, s.exp), (4, enough));
        let below = next_exp(&c, 2) - 1;
        assert_eq!(s.change_exp(&a, &c, below), Vec::<i32>::new());
        assert_eq!((s.level, s.exp), (2, below));
        s.change_exp(&a, &c, 5_000_000);
        assert_eq!((s.level, s.exp), (10, EXP_MAX));
        s.change_exp(&a, &c, -1);
        assert_eq!((s.level, s.exp), (1, 0));
    }

    #[test]
    fn adding_experience_agrees_with_add_exp() {
        let a = learner();
        let c = Curve::rm2000(&a);
        for amount in [0, 1, 50, 300, 4000] {
            let start = base_exp(&c, 2);
            let mut s = Standing {
                level: 2,
                exp: start,
                skills: vec![],
            };
            s.change_exp(&a, &c, start + amount);
            assert_eq!((s.level, s.exp), add_exp(&c, 2, start, amount));
        }
    }

    #[test]
    fn equipment_adds_and_clamps() {
        let sword = Item {
            atk_points1: 1500,
            def_points1: -50,
            ..Default::default()
        };
        assert_eq!(
            with_equipment([10, 10, 10, 10], [&sword]),
            [PARAM_MAX, 1, 10, 10]
        );
    }
}
