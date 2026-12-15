//! A skill the battle lists and never lets be chosen: easyrpg's
//! `Algo::IsSkillUsable` in battle, which `Window_Skill::CheckEnable` asks of
//! every row and `Scene_Battle` buzzes by. A `switch` skill without
//! `occasion_battle` —Emily's Change Tape in A Blurred Line— is grey for
//! everyone; a `normal` one has no occasion flags. On the small game of
//! `tests/game/dump`.

use ditto::schema::SkillType;
use rm2k_snes_battle::db::Db;
use rm2k_snes_battle::rules::{skill_usable, usable_in_battle};
use std::path::Path;

/// Skill 9 targets one enemy; skill 2 is a switch one; skill 7 a teleport,
/// and skill 12 an escape.
const NORMAL: i32 = 9;
const SWITCH: i32 = 2;
const TELEPORT: i32 = 7;
const ESCAPE: i32 = 12;

fn db() -> Db {
    Db::from_dump(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/game/dump"),
        false,
    )
    .unwrap()
}

#[test]
fn a_switch_skill_for_the_map_is_listed_and_not_usable() {
    let mut db = db();
    let s = db.skills.get_mut(&SWITCH).unwrap();
    assert_eq!(s.r#type, SkillType::Switch);
    s.occasion_field = true;
    s.occasion_battle = false;
    let s = db.skill(SWITCH).unwrap();
    assert!(skill_usable(s), "the list still carries it, grey");
    assert!(!usable_in_battle(s));
    db.skills.get_mut(&SWITCH).unwrap().occasion_battle = true;
    assert!(usable_in_battle(db.skill(SWITCH).unwrap()));
}

#[test]
fn a_normal_skill_is_usable_whatever_its_occasion_flags_say() {
    let mut db = db();
    let s = db.skills.get_mut(&NORMAL).unwrap();
    assert_eq!(s.r#type, SkillType::Normal);
    s.occasion_field = false;
    s.occasion_battle = false;
    assert!(usable_in_battle(db.skill(NORMAL).unwrap()));
}

#[test]
fn a_teleport_or_escape_skill_is_listed_and_never_usable_in_battle() {
    // RM2k 2000's `Window_Skill::CheckInclude` takes every skill the actor
    // knows in battle, and `Algo::IsSkillUsable` says no to both types
    // there: Zounds' Teleport is in its party's battle list, grey.
    let db = db();
    for (skill, kind) in [(TELEPORT, SkillType::Teleport), (ESCAPE, SkillType::Escape)] {
        let s = db.skill(skill).unwrap();
        assert_eq!(s.r#type, kind);
        assert!(skill_usable(s), "skill {skill} has to be in the list, grey");
        assert!(!usable_in_battle(s));
    }
}
