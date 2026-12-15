//! A skill with a physical attribute asks for a weapon that carries it:
//! `Game_Actor::IsSkillUsable`, on the small game of `tests/game/dump`. That
//! game brings a physical Sword and a magical Flame, and nothing that
//! carries them: each test gives the weapon and the skill what it needs.

use rm2k_snes_battle::db::Db;
use rm2k_snes_battle::rules::{initial_equipment, weapon_attributes_asked, weapons_allow};
use std::path::Path;

const SWORD: usize = 0;
const FLAME: usize = 1;
/// Item 7 is a weapon, actor 1's from the start; skill 9 targets one enemy.
const WEAPON: i32 = 7;
const SKILL: i32 = 9;

fn db() -> Db {
    Db::from_dump(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/game/dump"),
        false,
    )
    .unwrap()
}

fn set(of: &[usize]) -> Vec<bool> {
    let mut out = vec![false; 2];
    for &k in of {
        out[k] = true;
    }
    out
}

fn equipment(db: &Db) -> Vec<i32> {
    let e = initial_equipment(db.actor(1).unwrap());
    assert_eq!(e[0], WEAPON, "the test game's actor 1 holds item 7");
    e
}

#[test]
fn a_sword_skill_asks_for_a_sword() {
    let mut db = db();
    db.skills.get_mut(&SKILL).unwrap().attribute_effects = set(&[SWORD]);
    let e = equipment(&db);
    assert_eq!(
        weapon_attributes_asked(&db, db.skill(SKILL).unwrap()),
        set(&[SWORD])
    );
    assert!(!weapons_allow(&db, db.skill(SKILL).unwrap(), &e).unwrap());
    assert!(!weapons_allow(&db, db.skill(SKILL).unwrap(), &[0, 0, 0, 0, 0]).unwrap());
    db.items.get_mut(&WEAPON).unwrap().attribute_set = set(&[SWORD]);
    assert!(weapons_allow(&db, db.skill(SKILL).unwrap(), &e).unwrap());
}

#[test]
fn a_flame_skill_and_a_barrier_ask_for_nothing() {
    let mut db = db();
    let e = equipment(&db);
    db.skills.get_mut(&SKILL).unwrap().attribute_effects = set(&[FLAME]);
    assert!(weapons_allow(&db, db.skill(SKILL).unwrap(), &e).unwrap());
    assert_eq!(
        weapon_attributes_asked(&db, db.skill(SKILL).unwrap()),
        set(&[])
    );
    let s = db.skills.get_mut(&SKILL).unwrap();
    s.attribute_effects = set(&[SWORD]);
    s.affect_attr_defence = true;
    assert!(weapons_allow(&db, db.skill(SKILL).unwrap(), &e).unwrap());
}
