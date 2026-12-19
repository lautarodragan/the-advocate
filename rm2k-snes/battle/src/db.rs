//! The database, as much of it as the battle's model reads: the actors,
//! the skills, the items, the enemies, the terms, the states, the
//! attributes and, when asked for, the troops.
//!
//! It comes from a Ditto dump, read with Ditto's own reader into the
//! schema's types, so there is no model of the format here. The troops are
//! most of a database —every page of every troop, with its commands— and
//! are only read by whoever needs them.
//!
//! The lists whose order means something —an actor's learning table, an
//! enemy's actions, a troop's members and pages— are sorted by their id
//! here, which is the order RM2k walks them in, whatever order the dump
//! holds them in.

use crate::fail::{Bad, Result};
use ditto::dump::Dump;
use ditto::schema::{
    Actor, Attribute, BattleCommand, BattleCommands, Enemy, Item, Skill, State, System, Terms,
    Terrain, Troop,
};
use std::collections::BTreeMap;
use std::path::Path;

/// `lcf::rpg::Item::Type`: the ones the battle reads, and the material, whose
/// table the converter emits next to the medicines'.
pub const ITEM_WEAPON: i32 = 1;
pub const ITEM_MEDICINE: i32 = 6;
pub const ITEM_MATERIAL: i32 = 8;
pub const ITEM_SPECIAL: i32 = 9;
pub const ITEM_SWITCH: i32 = 10;

/// `lcf::rpg::Skill::Type`.
pub const SKILL_NORMAL: i32 = 0;
pub const SKILL_TELEPORT: i32 = 1;
pub const SKILL_ESCAPE: i32 = 2;
pub const SKILL_SWITCH: i32 = 3;

/// `lcf::rpg::Skill::Scope`. `Algo::SkillTargetsEnemies` is "enemy or
/// enemies"; everything else targets one's own side.
pub const SCOPE_ENEMY: i32 = 0;
pub const SCOPE_ENEMIES: i32 = 1;
pub const SCOPE_SELF: i32 = 2;
pub const SCOPE_ALLY: i32 = 3;
pub const SCOPE_PARTY: i32 = 4;

/// How many enemies a battle holds, which is also how many of a troop's
/// members count: a troop with more is fit to it by [`crate::fit`]. It is
/// the console's, and the converter's `ENEMIES_MAX`.
pub const ENEMIES_MAX: usize = 8;

/// What the battle reads of a game.
#[derive(Debug, Clone, Default)]
pub struct Db {
    pub actors: BTreeMap<i32, Actor>,
    pub skills: BTreeMap<i32, Skill>,
    pub items: BTreeMap<i32, Item>,
    pub enemies: BTreeMap<i32, Enemy>,
    pub troops: BTreeMap<i32, Troop>,
    pub states: BTreeMap<i32, State>,
    /// By id, which is also their order: see [`crate::attributes`].
    pub attributes: BTreeMap<i32, Attribute>,
    pub terms: Terms,
    /// Whether the database is RPG Maker 2003's —`System.ldb_id` 2003—:
    /// its battle never writes some of the terms the 2000 one does, so
    /// they are not the game's words. See `battle_term` in the mapdata
    /// stage's `emit.rs`.
    pub is_2003: bool,
    /// RPG Maker 2003's battle commands, by id —`db/battlecommands.json`—,
    /// which name each actor's commands in its battle: see
    /// [`crate::rules::command_names`]. Empty in a 2000 game, whose
    /// database has none.
    pub battle_commands: BTreeMap<i32, BattleCommand>,
    /// RPG Maker 2003's pause menu: its commands, in order —`System.
    /// menu_commands`, 1 Item, 2 Skill, 3 Equipment, 4 Save, 5 Status, 6
    /// Row, 7 Order, 8 Wait—, with Quit always after them. `None` in a 2000
    /// game, whose menu is fixed.
    pub menu_commands: Option<Vec<i16>>,
    /// The terrains, by id. Not the battle's: the map's step reads their
    /// `damage`, and the emission writes it next to the items' tables —see
    /// `terrain_damage` in the mapdata stage's `emit.rs`—. The battle takes
    /// its backdrop from the converter's scene, not from here.
    pub terrains: BTreeMap<i32, Terrain>,
}

fn answer(e: ditto::lcf::Error) -> Bad {
    Bad::new(e.0)
}

/// How long the inventory is for a database whose items are `ids`: one byte
/// per RM2k number, `FAR_ITEMS` in far RAM indexed by it, from 0 —which no
/// item has— to the last item. So every item of the game has its byte, as
/// in RPG_RT, whose `Game_Party` holds any item of the database. The one
/// place both the event compiler and the cartridge's tables ask: they have
/// to agree. Until 2026-12-15 it was 451 for every game, A Blurred Line's
/// 450 items, and Frozen World's last 50 were left out without a word.
pub fn inventory_len(ids: impl IntoIterator<Item = i32>) -> usize {
    ids.into_iter().max().map_or(0, |last| last.max(0) as usize) + 1
}

fn by_id<T, F: Fn(&T) -> i32>(list: Vec<T>, id: F) -> BTreeMap<i32, T> {
    list.into_iter().map(|x| (id(&x), x)).collect()
}

impl Db {
    /// The database of the dump in `data`; its troops only `with_troops`.
    pub fn from_dump(data: &Path, with_troops: bool) -> Result<Db> {
        let dump = Dump::open(data).map_err(answer)?;
        let mut actors: Vec<Actor> = dump.section("actors").map_err(answer)?;
        for a in &mut actors {
            a.skills.sort_by_key(|l| l.id);
        }
        let mut enemies: Vec<Enemy> = dump.section("enemies").map_err(answer)?;
        for e in &mut enemies {
            e.actions.sort_by_key(|a| a.id);
            // Cut to what the console keeps: see `widths`.
            crate::widths::fit_enemy(e);
        }
        let mut items: Vec<Item> = dump.section("items").map_err(answer)?;
        for i in &mut items {
            crate::widths::fit_item(i);
        }
        let troops: Vec<Troop> = if with_troops {
            let mut troops: Vec<Troop> = dump.section("troops").map_err(answer)?;
            for t in &mut troops {
                // Sorted, and cut to what a battle holds: see `fit`.
                crate::fit::fit(t);
            }
            troops
        } else {
            Vec::new()
        };
        let system = dump.section::<System>("system").map_err(answer)?;
        let is_2003 = system.ldb_id == 2003;
        let menu_commands = is_2003.then_some(system.menu_commands);
        let battle_commands = if is_2003 {
            dump.section::<BattleCommands>("battlecommands")
                .map_err(answer)?
                .commands
        } else {
            Vec::new()
        };
        Ok(Db {
            actors: by_id(actors, |a| a.id),
            skills: by_id(dump.section("skills").map_err(answer)?, |s: &Skill| s.id),
            items: by_id(items, |i| i.id),
            enemies: by_id(enemies, |e| e.id),
            troops: by_id(troops, |t| t.id),
            states: by_id(dump.section("states").map_err(answer)?, |s: &State| s.id),
            attributes: by_id(
                dump.section("attributes").map_err(answer)?,
                |a: &Attribute| a.id,
            ),
            terms: dump.section("terms").map_err(answer)?,
            is_2003,
            battle_commands: by_id(battle_commands, |c: &BattleCommand| c.id),
            menu_commands,
            terrains: by_id(dump.section("terrains").map_err(answer)?, |t: &Terrain| {
                t.id
            }),
        })
    }

    pub fn actor(&self, id: i32) -> Result<&Actor> {
        self.actors
            .get(&id)
            .ok_or_else(|| Bad::new(format!("there is no actor {id} in the database")))
    }

    pub fn skill(&self, id: i32) -> Result<&Skill> {
        self.skills
            .get(&id)
            .ok_or_else(|| Bad::new(format!("there is no skill {id} in the database")))
    }

    /// The inventory's length: see [`inventory_len`].
    pub fn items_n(&self) -> usize {
        inventory_len(self.items.keys().copied())
    }

    pub fn item(&self, id: i32) -> Result<&Item> {
        self.items
            .get(&id)
            .ok_or_else(|| Bad::new(format!("there is no item {id} in the database")))
    }

    pub fn enemy(&self, id: i32) -> Result<&Enemy> {
        self.enemies
            .get(&id)
            .ok_or_else(|| Bad::new(format!("there is no enemy {id} in the database")))
    }

    pub fn troop(&self, id: i32) -> Result<&Troop> {
        self.troops
            .get(&id)
            .ok_or_else(|| Bad::new(format!("there is no troop {id} in the database")))
    }

    /// A troop's members that count, in their order: up to
    /// [`ENEMIES_MAX`].
    pub fn members(&self, troop: i32) -> Result<Vec<&ditto::schema::TroopMember>> {
        Ok(self
            .troop(troop)?
            .members
            .iter()
            .take(ENEMIES_MAX)
            .collect())
    }
}

/// `Algo::SkillTargetsEnemies`.
pub fn targets_enemies(skill: &Skill) -> bool {
    matches!(skill.scope.to_i32(), SCOPE_ENEMY | SCOPE_ENEMIES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inventory_holds_every_item_of_the_database() {
        // 0 is not an item and still has its byte: the inventory is indexed
        // by the RM2k number. Frozen World's 500 items take 501 bytes,
        // past the 451 every game had until 2026-12-15.
        assert_eq!(inventory_len([]), 1);
        assert_eq!(inventory_len([1, 2, 3]), 4);
        assert_eq!(inventory_len([7, 500, 3]), 501);
    }
}
