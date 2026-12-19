//! A special item casts its skill in battle: easyrpg's
//! `Game_Party::IsItemUsable` for the list and `Scene_Battle::AssignSkill`
//! with the item, whose `Game_BattleAlgorithm::Skill` spends the item and
//! not the SP: what the list offers, which the console reads. On the small
//! game of `tests/game/dump`, whose item 10 each test turns into a special
//! item.

use ditto::schema::{ItemType, SkillType};
use rm2k_snes_battle::db::Db;
use rm2k_snes_battle::model;
use rm2k_snes_battle::rules::{
    item_in_battle, item_skill_in_battle, ITEM_BY_ANYONE, ITEM_BY_ITS_ACTORS, ITEM_GREY,
};
use serde_json::json;
use std::path::Path;

/// Item 10 is a plain item, item 1 a medicine. Skill 9 targets one enemy
/// with power 12 and costs 7; skill 2 is a switch one; skill 7 a teleport.
const ITEM: i32 = 10;
const MEDICINE: i32 = 1;
const SKILL: i32 = 9;
const SWITCH: i32 = 2;
const TELEPORT: i32 = 7;

fn db_with(skill: i32) -> Db {
    let mut db = Db::from_dump(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/game/dump"),
        false,
    )
    .unwrap();
    let item = db.items.get_mut(&ITEM).unwrap();
    item.r#type = ItemType::Special;
    item.skill_id = skill;
    db
}

#[test]
fn a_special_item_casts_a_normal_skill_and_a_switch_one_with_occasion_battle() {
    let db = db_with(SKILL);
    assert_eq!(db.skill(SKILL).unwrap().r#type, SkillType::Normal);
    assert_eq!(
        item_skill_in_battle(&db, db.item(ITEM).unwrap()),
        Some(SKILL)
    );
    assert_eq!(
        item_in_battle(&db, db.item(ITEM).unwrap()),
        ITEM_BY_ITS_ACTORS
    );

    let mut db = db_with(SWITCH);
    assert_eq!(db.skill(SWITCH).unwrap().r#type, SkillType::Switch);
    db.skills.get_mut(&SWITCH).unwrap().occasion_battle = false;
    assert_eq!(item_skill_in_battle(&db, db.item(ITEM).unwrap()), None);
    db.skills.get_mut(&SWITCH).unwrap().occasion_battle = true;
    assert_eq!(
        item_skill_in_battle(&db, db.item(ITEM).unwrap()),
        Some(SWITCH)
    );

    let db = db_with(TELEPORT);
    assert_eq!(db.skill(TELEPORT).unwrap().r#type, SkillType::Teleport);
    assert_eq!(item_skill_in_battle(&db, db.item(ITEM).unwrap()), None);
    assert_eq!(item_in_battle(&db, db.item(ITEM).unwrap()), ITEM_GREY);
}

#[test]
fn neither_a_medicine_nor_a_plain_item_casts_anything() {
    let mut db = db_with(SKILL);
    assert_eq!(item_skill_in_battle(&db, db.item(MEDICINE).unwrap()), None);
    db.items.get_mut(&ITEM).unwrap().r#type = ItemType::Normal;
    assert_eq!(item_skill_in_battle(&db, db.item(ITEM).unwrap()), None);
    // Without a skill, or with one the database lacks.
    let mut db = db_with(0);
    assert_eq!(item_skill_in_battle(&db, db.item(ITEM).unwrap()), None);
    db.items.get_mut(&ITEM).unwrap().skill_id = 999;
    assert_eq!(item_skill_in_battle(&db, db.item(ITEM).unwrap()), None);
}

#[test]
fn the_model_carries_the_items_skill() {
    let db = db_with(SKILL);
    let request = json!({"actors": [1], "troops": [], "items": [MEDICINE, ITEM],
                         "skill_pairs": [], "item_name_width": 12});
    let answer = model::model(&db, &model::ModelRequest::of(&request).unwrap()).unwrap();
    assert_eq!(answer.item_battle, [ITEM_BY_ANYONE, ITEM_BY_ITS_ACTORS]);
    assert_eq!(answer.item_skill, [0, SKILL]);
    assert!(answer.skills.contains(&SKILL));
    assert_eq!(answer.texts.skills[&SKILL].name, "Skill number 9");
}

#[test]
fn a_medicine_that_does_nothing_and_a_switch_item_for_battle_are_used_there() {
    let mut db = db_with(SKILL);
    let who = |db: &Db, item| item_in_battle(db, db.item(item).unwrap());
    let medicine = db.items.get_mut(&MEDICINE).unwrap();
    (medicine.recover_hp, medicine.recover_hp_rate) = (0, 0);
    (medicine.recover_sp, medicine.recover_sp_rate) = (0, 0);
    medicine.state_set.clear();
    medicine.occasion_field1 = false;
    assert_eq!(who(&db, MEDICINE), ITEM_BY_ANYONE);
    db.items.get_mut(&MEDICINE).unwrap().ko_only = true;
    assert_eq!(who(&db, MEDICINE), ITEM_BY_ANYONE);
    db.items.get_mut(&MEDICINE).unwrap().occasion_field1 = true;
    assert_eq!(who(&db, MEDICINE), ITEM_GREY);

    let item = db.items.get_mut(&ITEM).unwrap();
    item.r#type = ItemType::Switch;
    (item.occasion_battle, item.occasion_field2) = (true, false);
    assert_eq!(who(&db, ITEM), ITEM_BY_ITS_ACTORS);
    assert_eq!(item_skill_in_battle(&db, db.item(ITEM).unwrap()), None);
    let item = db.items.get_mut(&ITEM).unwrap();
    (item.occasion_battle, item.occasion_field2) = (false, true);
    assert_eq!(who(&db, ITEM), ITEM_GREY);
}
