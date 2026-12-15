//! The attributes as the converter reads them for the console's tables,
//! against easyrpg's `GetAttributeRateModifier` and `GetBaseAttributeRate`,
//! on the small game of `tests/game/dump`. That game brings two attributes,
//! a physical Sword and a magical Flame, with the rates RM2k's editor gives
//! a new attribute of each kind —150, 125, 100, 75, 50 and 200, 150, 100,
//! 50, 0—, and nothing that carries them: each test gives the ranks and the
//! armor it needs.
//!
//! Until 2026-12-15 these tests played hits on the battle `simulate.rs`
//! played in Rust, which went with it; what the console does with these
//! numbers —the multiplier, the armor's step, the shifts— is the test
//! game's and ABL's suites'.

use rm2k_snes_battle::attributes as at;
use rm2k_snes_battle::db::Db;
use std::path::Path;

const SWORD: usize = 0;
const FLAME: usize = 1;
/// Item 9 is armor, which actor 1 wears from the start.
const ARMOR: i32 = 9;

fn db() -> Db {
    Db::from_dump(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/game/dump"),
        false,
    )
    .unwrap()
}

#[test]
fn each_rank_reads_its_rate_and_the_kind_is_the_databases() {
    let db = db();
    let sword = &db.attributes[&1];
    let flame = &db.attributes[&2];
    assert!(at::physical(sword));
    assert!(!at::physical(flame));
    assert_eq!(
        (0..5).map(|r| at::rate_of(sword, r)).collect::<Vec<_>>(),
        [150, 125, 100, 75, 50]
    );
    assert_eq!(
        (0..5).map(|r| at::rate_of(flame, r)).collect::<Vec<_>>(),
        [200, 150, 100, 50, 0]
    );
    assert_eq!(at::rate_of(flame, at::RANK_NEUTRAL), 100);
}

#[test]
fn an_enemys_rank_is_its_own_and_c_where_it_says_none() {
    let mut db = db();
    db.enemies.get_mut(&1).unwrap().attribute_ranks = vec![];
    assert_eq!(at::enemy_rank(&db, 1, FLAME).unwrap(), at::RANK_NEUTRAL);
    db.enemies.get_mut(&1).unwrap().attribute_ranks = vec![3, 1];
    assert_eq!(at::enemy_rank(&db, 1, SWORD).unwrap(), 3);
    assert_eq!(at::enemy_rank(&db, 1, FLAME).unwrap(), 1);
    // Past `E`, `E`.
    db.enemies.get_mut(&1).unwrap().attribute_ranks = vec![9, 9];
    assert_eq!(at::enemy_rank(&db, 1, FLAME).unwrap(), 4);
}

#[test]
fn an_actors_own_rank_leaves_its_armor_out() {
    let mut db = db();
    db.items.get_mut(&ARMOR).unwrap().attribute_set = vec![false, true];
    db.actors.get_mut(&1).unwrap().attribute_ranks = vec![2, 3];
    // Its armor carries Flame, and the rank is still the database's `D`:
    // the step the armor adds is the console's.
    assert_eq!(at::actor_own_rank(&db, 1, FLAME).unwrap(), 3);
    assert_eq!(at::actor_own_rank(&db, 1, SWORD).unwrap(), 2);
}
