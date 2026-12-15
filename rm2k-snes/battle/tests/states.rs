//! A condition's odds as the converter reads them for the console's tables,
//! against `GetStateRate` and the default ranks of easyrpg's
//! `GetStateProbability`, on the small game of `tests/game/dump`: its two
//! conditions have rates 80, 60, 40 for ranks `A` to `C`.
//!
//! Until 2026-12-15 these tests played skills on the battle `simulate.rs`
//! played in Rust, which went with it; what the console does with these
//! numbers is the test game's and ABL's suites'.

use rm2k_snes_battle::db::Db;
use rm2k_snes_battle::states;
use std::path::Path;

const POISON: i64 = 2;

fn db() -> Db {
    Db::from_dump(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/game/dump"),
        false,
    )
    .unwrap()
}

#[test]
fn the_odds_are_the_ranks_rate() {
    let mut db = db();
    // An enemy's default rank is `B`, an actor's `C`.
    assert_eq!(
        states::enemy_rank(&db, 1, POISON).unwrap(),
        states::ENEMY_RANK
    );
    assert_eq!(
        states::actor_rank(&db, 1, POISON).unwrap(),
        states::ACTOR_RANK
    );
    assert_eq!(states::rate(&db, POISON, states::ENEMY_RANK), 60);
    assert_eq!(states::rate(&db, POISON, states::ACTOR_RANK), 40);
    // The database's rank where it says one, and clamped to `A`..`E`.
    db.enemies.get_mut(&1).unwrap().state_ranks = vec![0, 0];
    assert_eq!(states::enemy_rank(&db, 1, POISON).unwrap(), 0);
    assert_eq!(states::rate(&db, POISON, 0), 80);
    db.actors.get_mut(&1).unwrap().state_ranks = vec![9, 9];
    assert_eq!(states::actor_rank(&db, 1, POISON).unwrap(), 4);
    // A condition the database lacks takes nobody.
    assert_eq!(states::rate(&db, 99, 0), 0);
}

#[test]
fn a_skill_gives_the_conditions_its_effects_list() {
    assert_eq!(states::of_skill(&[false, true, true]), [2, 3]);
    assert!(states::of_skill(&[]).is_empty());
}
