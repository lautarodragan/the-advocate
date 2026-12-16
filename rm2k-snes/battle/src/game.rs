//! The game, as much of it as the battle tables read: the actors, their
//! classes, which engine it is for, and the map tree.
//!
//! It comes from a Ditto dump, read with Ditto's own reader into the
//! schema's types —`ditto::schema::Actor` and `MapInfo`—, so there is no
//! model of the format here. Of the database only `actors`, `classes` and
//! `system` are read: the other sections are not parsed.

use crate::fail::{Bad, Result};
use ditto::dump::Dump;
use ditto::schema::{Actor, Class, System};
use rm2k_rules::actor::{Curve, Formula};
use rm2k_rules::tree::Tree;
use std::collections::BTreeMap;
use std::path::Path;

/// The actors and their classes, by RM2k number, the engine, and the tree.
#[derive(Debug, Clone, Default)]
pub struct Game {
    pub actors: BTreeMap<i64, Actor>,
    /// RPG Maker 2003's classes; none in a 2000 game.
    pub classes: BTreeMap<i64, Class>,
    /// Whether the database is RPG Maker 2003's, `System.ldb_id` 2003.
    pub is_2003: bool,
    pub tree: Tree,
}

impl Game {
    /// The actors, their classes and the tree of the dump in `data`.
    pub fn from_dump(data: &Path) -> Result<Game> {
        let answer = |e: ditto::lcf::Error| Bad::new(e.0);
        let dump = Dump::open(data).map_err(answer)?;
        let actors: Vec<Actor> = dump.section("actors").map_err(answer)?;
        let is_2003 = dump.section::<System>("system").map_err(answer)?.ldb_id == 2003;
        // A 2000 dump has no `classes` section to read.
        let classes: Vec<Class> = if is_2003 {
            dump.section("classes").map_err(answer)?
        } else {
            Vec::new()
        };
        Ok(Game {
            actors: actors.into_iter().map(|a| (a.id as i64, a)).collect(),
            classes: classes.into_iter().map(|c| (c.id as i64, c)).collect(),
            is_2003,
            tree: Tree::from(&dump.tree().map_err(answer)?),
        })
    }

    /// The formula the game levels by: RPG Maker 2003's in a 2003 game.
    pub fn formula(&self) -> Formula {
        if self.is_2003 {
            Formula::Rm2003
        } else {
            Formula::Rm2000
        }
    }

    /// The experience curve `actor` starts the game with: the game's
    /// formula over **the actor's own numbers**, even when it has a class.
    /// easyrpg's `CalculateExp` reads the class of the save's `class_id`,
    /// which is -1 —no class— until a `ChangeClass` sets it: "the class
    /// settings are not applied when the actor has a class on startup". The
    /// editor copies the class's numbers into the actor when it is given
    /// one, so the two usually agree.
    pub fn curve(&self, actor: &Actor) -> Curve {
        Curve::of(actor, None, self.formula())
    }

    /// The curve of `actor` after `ChangeClass` to `class`: its numbers.
    pub fn class_curve(&self, actor: &Actor, class: i64) -> Curve {
        Curve::of(actor, self.classes.get(&class), self.formula())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_2003_game_levels_by_the_2003_sum_with_the_actor_s_numbers() {
        let girl = Actor {
            id: 1,
            class_id: 1,
            exp_base: 1,
            exp_inflation: 677,
            exp_correction: 40,
            ..Default::default()
        };
        let class = Class {
            id: 1,
            exp_base: 2,
            exp_inflation: 600,
            exp_correction: 0,
            ..Default::default()
        };
        let mut game = Game {
            actors: BTreeMap::from([(1, girl.clone())]),
            classes: BTreeMap::from([(1, class)]),
            is_2003: true,
            tree: Tree::default(),
        };
        // At the start, the actor's numbers: 1 + 677 + 40.
        assert_eq!(rm2k_rules::actor::next_exp(&game.curve(&girl), 1), 718);
        // After `ChangeClass`, the class's: 2 + 600.
        assert_eq!(
            rm2k_rules::actor::next_exp(&game.class_curve(&girl, 1), 1),
            602
        );
        // A 2000 game has no classes: the actor's own numbers, by RM2000's
        // formula.
        game.is_2003 = false;
        game.classes.clear();
        assert_eq!(rm2k_rules::actor::next_exp(&game.curve(&girl), 1), 41);
    }
}
