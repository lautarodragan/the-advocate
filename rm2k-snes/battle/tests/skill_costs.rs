//! How many digits a cost takes is one number for the cartridge, read from
//! the skills its party can come to have —two, or three with one of 100 SP
//! or more—, and the lists' columns come from it. On the small game of
//! `tests/game/dump`, whose skill 8 costs 100.

use rm2k_snes_battle::db::Db;
use rm2k_snes_battle::rules::{cost_digits, skill_usable, SKILL_COST_MAX};
use rm2k_snes_battle::screen::{list_columns, BA_LIST_NUMBER_END, BA_SKILL_COLUMN_DX};
use std::path::Path;

fn db() -> Db {
    Db::from_dump(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/game/dump"),
        false,
    )
    .unwrap()
}

#[test]
fn a_skill_of_100_is_offered_and_asks_for_three_digits() {
    let db = db();
    let dear = db.skills.values().find(|s| s.sp_cost == 100).unwrap();
    assert!(skill_usable(dear));
    let cheap = || db.skills.values().filter(|s| s.sp_cost < 100);
    assert_eq!(cost_digits(cheap()), 2);
    assert_eq!(cost_digits(cheap().chain([dear])), 3);
    assert_eq!(cost_digits([]), 2, "a party that knows none");
}

/// The console keeps a cost in a byte: one past it is not offered, and does
/// not widen the lists either.
#[test]
fn a_cost_past_a_byte_is_not_offered() {
    let db = db();
    let mut skill = db.skills.values().next().unwrap().clone();
    skill.sp_cost = SKILL_COST_MAX;
    assert!(skill_usable(&skill));
    skill.sp_cost += 1;
    assert!(!skill_usable(&skill));
    assert_eq!(cost_digits([&skill]), 2);
}

/// The number ends in the same cell whatever its digits, and it is the name
/// that gives the cell.
#[test]
fn a_third_digit_comes_out_of_the_name() {
    let (two, three) = (list_columns(2), list_columns(3));
    assert_eq!((two.name_cells, two.mark_col, two.number_col), (11, 12, 13));
    assert_eq!(three.name_cells, two.name_cells - 1);
    for c in [two, three] {
        assert_eq!(c.number_col + c.digits as i64, BA_LIST_NUMBER_END);
        assert!(c.number_col + (c.digits as i64) < BA_SKILL_COLUMN_DX);
    }
}
