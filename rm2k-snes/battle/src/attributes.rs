//! The attributes: what a weakness or a resistance does to a hit. Each
//! attribute of the database has a rate per rank —`a_rate` to `e_rate`—,
//! and whoever receives a hit has a rank per attribute. What is here is
//! what the converter reads of them for the tables the console's battle
//! computes with —`attr_rate`, `attr_magic`, `attr_ranks`—: the rates, the
//! kind, and each actor's and enemy's own rank. What armor adds to an
//! actor's rank, the multiplier and the shift of `affect_attr_defence` are
//! the console's, in `battle_attributes.s` of the runtime.
//!
//! Everything here is easyrpg-player's, RPG Maker 2000's path:
//!
//! ```text
//! src/attribute.cpp   GetAttributeRateModifier
//! src/game_actor.cpp  GetBaseAttributeRate
//! src/game_enemy.cpp  GetBaseAttributeRate
//! ```
//!
//! Until 2026-12-15 the crate also played the battle in Rust,
//! `simulate.rs`, and this module had the rest of the rules for it; it went
//! once nothing but its own tests played it (the-advocate-work's task
//! `the-battle-model-is-played-only-by-its-tests`).

use crate::db::Db;
use crate::fail::Result;
use ditto::schema::{Attribute, AttributeType};

/// The neutral rank, `C`: the one who has none in the database has this.
pub const RANK_NEUTRAL: i64 = 2;
/// The highest rank, `E`.
pub const RANK_MAX: i64 = 4;

/// `GetAttributeRateModifier`: the attribute's rate for `rank`, 0 to 4.
pub fn rate_of(attribute: &Attribute, rank: i64) -> i64 {
    match rank {
        0 => attribute.a_rate as i64,
        1 => attribute.b_rate as i64,
        2 => attribute.c_rate as i64,
        3 => attribute.d_rate as i64,
        4 => attribute.e_rate as i64,
        _ => 0,
    }
}

/// Whether an attribute is physical.
pub fn physical(attribute: &Attribute) -> bool {
    attribute.r#type == AttributeType::Physical
}

/// A rank of the database's, `ranks[id - 1]`, or `C` when the list is
/// shorter.
fn rank_in(ranks: &[u8], index: usize) -> i64 {
    ranks.get(index).map_or(RANK_NEUTRAL, |&r| r as i64)
}

/// `Game_Enemy::GetBaseAttributeRate`: the enemy's own rank, unclamped
/// —what `GetAttributeRate` clamps, `rate_of` reads as 0—.
pub fn enemy_rank(db: &Db, enemy: i32, index: usize) -> Result<i64> {
    Ok(rank_in(&db.enemy(enemy)?.attribute_ranks, index).clamp(0, RANK_MAX))
}

/// The actor's rank in the database, before what its armor adds.
pub fn actor_own_rank(db: &Db, actor: i32, index: usize) -> Result<i64> {
    Ok(rank_in(&db.actor(actor)?.attribute_ranks, index).clamp(0, RANK_MAX))
}
