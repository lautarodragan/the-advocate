//! What RM2k's battle says about the database, cut down to what this
//! battle does: which skills it knows how to offer and to whom, what each
//! enemy can do, which items go in the list, what an attack costs, what a
//! troop gives.
//!
//! Every rule comes from easyrpg-player, and each says from where. **What
//! is cut is declared where it is cut**: an enemy action the battle does not
//! do drops out of the list instead of being done wrong.

use crate::db::{
    self, Db, ITEM_MEDICINE, ITEM_SPECIAL, ITEM_SWITCH, SKILL_ESCAPE, SKILL_NORMAL, SKILL_SWITCH,
    SKILL_TELEPORT,
};
use crate::fail::{Bad, Result};
use crate::screen;
use ditto::schema::{Actor, Item, Skill};
use rm2k_rules::actor;

/// The actor's own rules —its level, its curves, what equipment adds, what
/// it knows— are RM2k's and not this battle's: they live in `rm2k-rules`,
/// and the ones the other stages reach through this crate are re-exported.
pub use rm2k_rules::actor::{
    initial_equipment, learned_skills, level_learned, level_of, points, EQUIPMENT_SLOTS,
};

/// How many actions an enemy can carry: the console weighs them in a list
/// that long (`BA_SKILL_LIST`). The answer is no if one carries more.
pub const ACTIONS_MAX: usize = 16;

/// The rating of the action an enemy gets when none of its own is left:
/// with a single one it does not matter which, because nothing is rolled.
pub const ACTION_RATING_ALONE: i64 = 50;

/// `lcf::rpg::EnemyAction`'s kinds, basic actions and conditions: the ones
/// this reads.
const ACTION_KIND_BASIC: i32 = 0;
const ACTION_KIND_SKILL: i32 = 1;
const ACTION_BASIC_ATTACK: i32 = 0;
const ACTION_CONDITION_ALWAYS: i32 = 0;

/// A curve of the actor at `level` —without it, the starting one—, by its
/// name: [`actor::curve_at`], and no if there is no such curve or no such
/// level in it.
pub fn param_of(actor: &Actor, which: &str, level: Option<i64>) -> Result<i64> {
    let values = actor::curve(actor, which)
        .ok_or_else(|| Bad::new(format!("there is no curve {which:?}")))?;
    let level = level.unwrap_or_else(|| level_of(actor));
    actor::curve_at(values, level)
        .ok_or_else(|| Bad::new(format!("there is no level {level} in a curve")))
}

/// Whether this battle knows how to offer this skill: of any of RM2k 2000's
/// four types —`subskill` is RM2k3's, listed under a command of its own—,
/// and with a cost the console holds —[`SKILL_COST_MAX`]—. All five
/// scopes are in. RM2k 2000's `Window_Skill::CheckInclude` takes every skill
/// the actor knows in battle, so a `teleport` or `escape` one is there too,
/// grey: offering it is not letting it be chosen, see [`usable_in_battle`].
pub fn skill_usable(skill: &Skill) -> bool {
    matches!(
        skill.r#type.to_i32(),
        SKILL_NORMAL | SKILL_TELEPORT | SKILL_ESCAPE | SKILL_SWITCH
    ) && skill.sp_cost <= SKILL_COST_MAX
}

/// The highest cost a skill can have on the console, which keeps it in a
/// byte: `skill_sp`. RPG Maker 2000's editor lets one cost 200.
pub const SKILL_COST_MAX: i32 = u8::MAX as i32;

/// The places a cost has at least: two, as a count of items.
pub const COST_DIGITS_MIN: usize = 2;

/// How many places the lists give a skill's cost: as many as the most
/// expensive of `skills` takes, the ones the game's actors can have. **It is
/// one number for the whole cartridge**, which the converter works out once,
/// and every place that writes a cost takes its columns from it: the
/// battle's list —[`crate::screen::list_columns`]—, the skills screen's and
/// the actor choice's. Until 2026-12-22 they were always two, and a skill of
/// 100 SP or more was left out of the cartridge.
pub fn cost_digits<'a>(skills: impl IntoIterator<Item = &'a Skill>) -> usize {
    skills
        .into_iter()
        .filter(|s| skill_usable(s))
        .map(|s| s.sp_cost.to_string().len())
        .fold(COST_DIGITS_MIN, usize::max)
}

/// Whether the battle lets it be chosen at all, whoever uses it and with
/// whatever SP: `Algo::IsSkillUsable` in battle, which
/// `Window_Skill::CheckEnable` asks of every row. A `normal` skill always —it
/// has no occasion flags—, a `switch` one only with `occasion_battle`, and a
/// `teleport` or `escape` one never. RM2k 2000 lists the others anyway, grey,
/// and A on one only sounds the buzzer: Emily's Change Tape, a switch skill
/// for the map, is one. What the converter emits as `skill_in_battle`.
pub fn usable_in_battle(skill: &Skill) -> bool {
    match skill.r#type.to_i32() {
        SKILL_NORMAL => true,
        SKILL_SWITCH => skill.occasion_battle,
        _ => false,
    }
}

/// The attributes `skill` asks a weapon for, by index —`id - 1`—: its
/// physical ones, unless it has `affect_attr_defence`. RM2k's rule, in
/// `rm2k-rules` ([`rm2k_rules::skill::weapon_attributes_asked`]), with this
/// database's attributes: the converter's `skill_weapon` comes from here.
pub fn weapon_attributes_asked(db: &Db, skill: &Skill) -> Vec<bool> {
    let attributes: Vec<_> = db.attributes.values().cloned().collect();
    rm2k_rules::skill::weapon_attributes_asked(skill, &attributes)
}

/// Whether an actor wearing `equipment` —weapon, shield, armor, helmet,
/// accessory, by item number, 0 for empty— can use `skill` by its weapons:
/// `Game_Actor::IsSkillUsable`, which greys out, in battle and in the menu,
/// a skill whose physical attributes are not all on its weapon or its
/// second weapon. Not whether the battle offers it —[`skill_usable`]—, nor
/// the SP. An item the database lacks is a no.
pub fn weapons_allow(db: &Db, skill: &Skill, equipment: &[i32]) -> Result<bool> {
    let mut held = Vec::new();
    for &n in equipment.iter().take(2) {
        if n > 0 {
            held.push(db.item(n)?);
        }
    }
    let attributes: Vec<_> = db.attributes.values().cloned().collect();
    Ok(rm2k_rules::skill::weapons_allow(skill, &attributes, &held))
}

/// `EnemyAi::IsSkillEffectiveOn` for a living target without states: one
/// that targets enemies always is; one that targets its own side, only if
/// it touches HP, SP or one of the four parameters, or shifts the rank of
/// some attribute —`affect_attr_defence` with one it carries—, which is all
/// that exists here. It does not depend on the target, because a living one
/// without states is the same as any other: easyrpg does not ask whether
/// the rank can still move.
pub fn skill_works_alone(skill: &Skill) -> bool {
    db::targets_enemies(skill)
        || skill.affect_hp
        || skill.affect_sp
        || skill.affect_attack
        || skill.affect_defense
        || skill.affect_spirit
        || skill.affect_agility
        || (skill.affect_attr_defence && skill.attribute_effects.iter().any(|&a| a))
}

/// What the actor's skill command is called: `Game_Actor::GetSkillName`,
/// its `skill_name` if it has `rename_skill`, and otherwise the terms'
/// `command_skill`.
pub fn skill_command_name(db: &Db, actor: i32) -> Result<String> {
    let a = db.actor(actor)?;
    Ok(if a.rename_skill && !a.skill_name.is_empty() {
        a.skill_name.clone()
    } else {
        db.terms.command_skill.clone()
    })
}

/// The `lcf::rpg::BattleCommand::Type` that does what each of the
/// console's commands does, in [`crate::screen::BA_COMMANDS`]' order:
/// attack, skill, defense, item and escape.
const COMMAND_TYPES: [i32; 5] = [0, 1, 3, 4, 5];

/// What the actor's commands are called, in [`crate::screen::BA_COMMANDS`]'
/// order —attack, skill, defend, use, escape—, untrimmed.
///
/// A 2000 game names them with its terms, the same for everybody except
/// the skill command, which is [`skill_command_name`]. **A 2003 game names
/// them with its battle commands**, of which each actor carries a list
/// —`Game_Actor::GetBattleCommands`, and `GetBattleCommandNames` in
/// `Scene_Battle_Rpg2k3`, which writes each one's `name`—: its battle never
/// shows the 2000 terms, so they hold whatever the editor left in them,
/// Zounds' `command_attack` the Japanese default. Each of the console's
/// commands takes the name of the first command of the actor's list that
/// does the same —by `type`—: Kazar's item one is "Tirar-Usar" and Unamë's
/// "Objeto". One the actor's list lacks takes the database's first of that
/// type —Zounds' actors escape with a special command, 9, and the escape
/// is 5, "Escapar"—, and one the database lacks too, the 2000 rule. The
/// window's rows are [`actor_commands`]: in a 2003 game these names are
/// what the skill list's title and the party line's widths go by.
pub fn command_names(db: &Db, actor: i32) -> Result<[String; 5]> {
    let t = &db.terms;
    let mut names = [
        t.command_attack.clone(),
        skill_command_name(db, actor)?,
        t.command_defend.clone(),
        t.command_item.clone(),
        t.battle_escape.clone(),
    ];
    if !db.is_2003 {
        return Ok(names);
    }
    let own = &db.actor(actor)?.battle_commands;
    let first_of = |ty: i32, ids: &mut dyn Iterator<Item = i32>| {
        ids.filter_map(|id| db.battle_commands.get(&id))
            .find(|c| c.r#type.to_i32() == ty && !c.name.trim().is_empty())
            .map(|c| c.name.clone())
    };
    for (name, &ty) in names.iter_mut().zip(&COMMAND_TYPES) {
        let found = first_of(ty, &mut own.iter().copied())
            .or_else(|| first_of(ty, &mut db.battle_commands.keys().copied()));
        if let Some(found) = found {
            *name = found;
        }
    }
    Ok(names)
}

/// What the console's battle does for each `lcf::rpg::BattleCommand::Type`
/// of a 2003 game, as one of [`crate::screen::BA_COMMANDS`]: attack, skill,
/// subskill, defense, item, escape and special. **Two stand in**: a
/// subskill command, which RM2k3 limits to the skills of its set, opens the
/// whole skill list —no game ported carries one—, and a special one, which
/// does nothing by itself and only runs the troop pages that look for it
/// (`command_actor`), escapes as the console's escape does —Zounds' escape
/// is one, and the console runs no such pages yet: see
/// `troop-pages-on-an-actor-s-command-never-run` in the tasks—.
const KIND_OF_TYPE: [i64; 7] = [
    screen::BA_COMMAND_ATTACK,
    screen::BA_COMMAND_SKILL,
    screen::BA_COMMAND_SKILL,
    screen::BA_COMMAND_DEFEND,
    screen::BA_COMMAND_USE,
    screen::BA_COMMAND_ESCAPE,
    screen::BA_COMMAND_ESCAPE,
];

/// The rows of the actor's command window, top to bottom: what each does
/// —one of [`crate::screen::BA_COMMANDS`]— and what it is called,
/// untrimmed.
///
/// A 2000 game's are always the console's five, named by
/// [`command_names`]. **A 2003 game's are the actor's own list**, in its
/// order and with only what it carries —easyrpg's
/// `Game_Actor::GetBattleCommands`, which leaves out the row command, `0`,
/// and the empty slots, `-1`—, each named by its `name`: Zounds' Unamë uses
/// items before defending, and Bandurion cannot escape. At most
/// [`crate::screen::BA_BAND_LINES`], what the window holds.
pub fn actor_commands(db: &Db, actor: i32) -> Result<Vec<(i64, String)>> {
    if !db.is_2003 {
        let names = command_names(db, actor)?;
        return Ok((0..).zip(names).collect());
    }
    Ok(db
        .actor(actor)?
        .battle_commands
        .iter()
        .filter(|&&id| id > 0)
        .filter_map(|id| db.battle_commands.get(id))
        .filter_map(|c| {
            let ty = usize::try_from(c.r#type.to_i32()).ok()?;
            Some((*KIND_OF_TYPE.get(ty)?, c.name.clone()))
        })
        .take(screen::BA_BAND_LINES as usize)
        .collect())
}

/// The id of the battle command each of the console's commands stands
/// for, in [`crate::screen::BA_COMMANDS`]' order, as [`actor_commands`]
/// gives the actor's rows in a 2003 game: the first of its own commands of
/// that kind, 0 where it has none, and all 0 in a 2000 game. What a troop
/// page's "the actor uses command N" compares —`GetLastBattleAction`, which
/// `Scene_Battle` sets to the chosen command's `ID`—. Two rows of one kind
/// —a skill and a subskill command— answer the first one's id.
pub fn command_ids(db: &Db, actor: i32) -> Result<[i32; 5]> {
    let mut ids = [0; 5];
    if !db.is_2003 {
        return Ok(ids);
    }
    for &id in db
        .actor(actor)?
        .battle_commands
        .iter()
        .filter(|&&id| id > 0)
    {
        let Some(c) = db.battle_commands.get(&id) else {
            continue;
        };
        let Some(&kind) = usize::try_from(c.r#type.to_i32())
            .ok()
            .and_then(|ty| KIND_OF_TYPE.get(ty))
        else {
            continue;
        };
        if ids[kind as usize] == 0 {
            ids[kind as usize] = id;
        }
    }
    Ok(ids)
}

/// The critical hit chance the battle rolls against, as a whole
/// percentage: `GetCriticalHitChance` times a hundred and truncated, which
/// is what `Algo::CalcCriticalHitChance` does. `own` is the battler's
/// `critical_hit_chance` —once every so many hits— or None without
/// `critical_hit`, and zero counts as the database's default, 30; `bonus`
/// is what its weapons add, in percent, and an enemy has none.
///
/// **In single-precision floating point, as easyrpg adds them**, and it is
/// not a detail: `1 / 25` comes out a hair under 0.04, so a chance of 25 is
/// 3 % and not 4 %, and a 12 % weapon on an actor without `critical_hit`
/// is 11 %. That is why the console does not add the two parts: it reads
/// the result from a table the converter writes with this.
pub fn critical_percent(own: Option<i32>, bonus: i32) -> i64 {
    let own: f32 = match own {
        Some(every) => 1.0 / (if every == 0 { 30 } else { every }) as f32,
        None => 0.0,
    };
    let chance: f32 = own + bonus as f32 / 100.0;
    (f64::from(chance) * 100.0) as i64
}

/// An actor's own part of its critical hit: `critical_hit_chance` if it has
/// `critical_hit`.
pub fn actor_critical_own(actor: &Actor) -> Option<i32> {
    actor.critical_hit.then_some(actor.critical_hit_chance)
}

/// Whether the item removes the dead state: the first of its `state_set`.
pub fn revives(item: &Item) -> bool {
    item.state_set.first() == Some(&true)
}

/// Whether the battle lets a medicine be used: `Game_Party::IsItemUsable` in
/// battle, any medicine not marked "only outside battle". **Whatever it does**:
/// one that heals nothing is chosen, spent and said as any other, in RPG_RT too,
/// and so is a `ko_only` one that raises nobody. Until 2026-12-19 those were grey
/// here, and one that raises with no HP of its own, which leaves 1, with them:
/// the rule was the medicines that heal HP, from 2026-09-12, then also SP, and
/// then also conditions, but never death alone.
pub fn item_usable_in_battle(item: &Item) -> bool {
    item.r#type.to_i32() == ITEM_MEDICINE && !item.occasion_field1
}

/// Whether the battle lets a switch item be used: the same rule, which asks for
/// its `occasion_battle`. It turns its switch on when its turn comes.
pub fn switch_item_in_battle(item: &Item) -> bool {
    item.r#type.to_i32() == ITEM_SWITCH && item.occasion_battle
}

/// The skill a special item casts in battle, if this battle offers it:
/// `Game_Party::IsItemUsable` of a `special` item in battle, which asks
/// `Algo::IsSkillUsable` of its skill —a `normal` one always, a `switch`
/// one with `occasion_battle`, `teleport` and `escape` never—; RM2k3's
/// `subskill` is not here, like everywhere else in this battle. It costs no
/// SP —`Skill::vStart` spends the item instead—, so the cost does not
/// matter. Whether the actor giving the command can use it is the item's
/// `actor_set` —`Game_Actor::IsItemUsable`—, which the console looks at, and
/// that RPG_RT also asks for some actor of the party who can act and use it
/// is that same actor, who is giving the command.
pub fn item_skill_in_battle(db: &Db, item: &Item) -> Option<i32> {
    if item.r#type.to_i32() != ITEM_SPECIAL {
        return None;
    }
    let skill = db.skills.get(&item.skill_id)?;
    usable_in_battle(skill).then_some(skill.id)
}

/// The skill a special item casts from the items screen, if the map can
/// cast it: [`rm2k_rules::skill::item_casts_on_the_map`], with this
/// database's states. What the converter emits as `item_map_skill`; the
/// screens stage greys the item by the same rule.
pub fn item_skill_on_the_map(db: &Db, item: &Item) -> Option<i32> {
    let states: Vec<_> = db.states.values().cloned().collect();
    let skill = db.skills.get(&item.skill_id);
    rm2k_rules::skill::item_casts_on_the_map(item, skill, &states).then_some(item.skill_id)
}

/// [`item_in_battle`]: nobody can use it there, and the list greys it.
pub const ITEM_GREY: u8 = 0;
/// Whoever gives the command can: a medicine, whose `actor_set` is only asked of
/// who gets it —`Window_Item::CheckEnable`—.
pub const ITEM_BY_ANYONE: u8 = 1;
/// Who its `actor_set` lets: a special or a switch item. The console looks at
/// that, and tells the two apart by whether it casts a skill.
pub const ITEM_BY_ITS_ACTORS: u8 = 2;

/// Who the battle lets use the item: what the converter emits as `item_battle`,
/// and `ba_items_list` reads. The list carries every item held all the same, and
/// greys the rest: RM2k's `Window_Item::CheckInclude` takes every one in battle
/// too, and `CheckEnable` greys what `IsItemUsable` rejects.
pub fn item_in_battle(db: &Db, item: &Item) -> u8 {
    if item_usable_in_battle(item) {
        ITEM_BY_ANYONE
    } else if switch_item_in_battle(item) || item_skill_in_battle(db, item).is_some() {
        ITEM_BY_ITS_ACTORS
    } else {
        ITEM_GREY
    }
}

/// One action of an enemy's list: its rating, the skill or `None` for
/// the basic attack, and whether it is effective alone
/// (`skill_works_alone`), which the AI looks at after taking the maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action {
    pub rating: i64,
    pub skill: Option<i32>,
    pub effective: bool,
}

/// The enemy's actions this battle knows how to do, in the database's
/// order: the list `SelectEnemyAiActionRpgRtCompat` walks, cut down.
///
/// * the basic attack, and the `normal` skills the battle can offer —not
///   the switch ones: the AI would roll a target for them by their scope
///   and the battle would record them on the one using them—;
/// * only with the "always" condition: the others drop out, as if not met;
/// * and without switches turned on or off when chosen.
///
/// If none is left, the basic attack alone.
pub fn actions_of_enemy(db: &Db, enemy: i32) -> Result<Vec<Action>> {
    let mut out = Vec::new();
    for a in &db.enemy(enemy)?.actions {
        if a.condition_type.to_i32() != ACTION_CONDITION_ALWAYS || a.switch_on || a.switch_off {
            continue;
        }
        let kind = a.kind.to_i32();
        if kind == ACTION_KIND_BASIC && a.basic.to_i32() == ACTION_BASIC_ATTACK {
            out.push(Action {
                rating: a.rating as i64,
                skill: None,
                effective: true,
            });
            continue;
        }
        if kind != ACTION_KIND_SKILL {
            continue;
        }
        match db.skills.get(&a.skill_id) {
            Some(s) if s.r#type.to_i32() == SKILL_NORMAL && skill_usable(s) => {
                out.push(Action {
                    rating: a.rating as i64,
                    skill: Some(s.id),
                    effective: skill_works_alone(s),
                });
            }
            _ => {}
        }
    }
    if out.is_empty() {
        out.push(Action {
            rating: ACTION_RATING_ALONE,
            skill: None,
            effective: true,
        });
    }
    Ok(out)
}

/// `Game_EnemyParty::GetMoney` on winning: the `gold` of every member, up
/// to `ENEMIES_MAX`. The console subtracts the ones that stayed hidden.
pub fn troop_gold(db: &Db, troop: i32) -> Result<i64> {
    let mut sum = 0;
    for m in db.members(troop)? {
        sum += db.enemy(m.enemy_id)?.gold as i64;
    }
    Ok(sum)
}

/// `Game_EnemyParty::GetExp`, the same.
pub fn troop_exp(db: &Db, troop: i32) -> Result<i64> {
    let mut sum = 0;
    for m in db.members(troop)? {
        sum += db.enemy(m.enemy_id)?.exp as i64;
    }
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::critical_percent;

    /// The numbers are easyrpg's, worked out apart in single precision:
    /// the ones that are not the integers they look like are the point.
    #[test]
    fn the_critical_hit_adds_in_floating_point() {
        assert_eq!(critical_percent(Some(30), 0), 3);
        assert_eq!(critical_percent(Some(10), 0), 10);
        assert_eq!(critical_percent(Some(1), 0), 100);
        assert_eq!(critical_percent(None, 0), 0);
        assert_eq!(critical_percent(Some(0), 0), 3, "zero is the default, 30");
        assert_eq!(
            critical_percent(Some(25), 0),
            3,
            "1 / 25 is a hair under 0.04"
        );
        assert_eq!(critical_percent(None, 12), 11, "0.12 is a hair under too");
        assert_eq!(critical_percent(Some(10), 25), 34);
        assert_eq!(critical_percent(Some(30), 10), 13);
    }
}
