//! What a condition's chance of taking hold is, on whom: the odds a skill
//! or a weapon rolls after its hit, `GetStateProbability`.
//!
//! Each condition of the database has a rate per rank —`a_rate` to
//! `e_rate`—, and each actor and enemy has a rank per condition, its
//! `state_ranks`: an actor's `C` where it says none, an enemy's `B`. What
//! is here is what the converter reads of them for the tables the
//! console's battle rolls with —`st_rate`, `st_ranks`, the lists of what a
//! skill or an item gives—; what an actor's armor takes off the odds
//! —`100 - state_chance`, the strongest of what it wears— the console
//! computes, in `battle_states.s` of the runtime. Everything here is
//! easyrpg-player's:
//!
//! ```text
//! src/state.cpp       GetStateRate
//! src/game_actor.cpp  GetStateProbability
//! src/game_enemy.cpp  GetStateProbability
//! ```

use crate::db::Db;
use crate::fail::Result;

/// An actor's rank where its `state_ranks` says none, `C`.
pub const ACTOR_RANK: i64 = 2;
/// An enemy's, `B`: "Enemies have only B as the default state rank".
pub const ENEMY_RANK: i64 = 1;

/// `GetStateRate`: condition `id`'s rate at `rank`, 0 for one the database
/// lacks.
pub fn rate(db: &Db, id: i64, rank: i64) -> i64 {
    db.states.get(&(id as i32)).map_or(0, |s| {
        i64::from(match rank {
            0 => s.a_rate,
            1 => s.b_rate,
            2 => s.c_rate,
            3 => s.d_rate,
            _ => s.e_rate,
        })
    })
}

fn rank_in(ranks: &[u8], id: i64, default: i64) -> i64 {
    usize::try_from(id - 1)
        .ok()
        .and_then(|k| ranks.get(k))
        .map_or(default, |&r| i64::from(r).clamp(0, 4))
}

/// An actor's own rank in condition `id`, before its armor.
pub fn actor_rank(db: &Db, actor: i32, id: i64) -> Result<i64> {
    Ok(rank_in(&db.actor(actor)?.state_ranks, id, ACTOR_RANK))
}

/// An enemy's rank in condition `id`.
pub fn enemy_rank(db: &Db, enemy: i32, id: i64) -> Result<i64> {
    Ok(rank_in(&db.enemy(enemy)?.state_ranks, id, ENEMY_RANK))
}

/// The conditions a skill gives —or, on its own side, takes—: the ones of
/// its `state_effects`, by number.
pub fn of_skill(effects: &[bool]) -> Vec<i64> {
    effects
        .iter()
        .enumerate()
        .filter(|(_, &on)| on)
        .map(|(k, _)| k as i64 + 1)
        .collect()
}
