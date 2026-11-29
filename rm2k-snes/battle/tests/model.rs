//! The battle's model over a small game built to touch the edges: every
//! request answers or is refused, and the refused ones are the ones that
//! must be.
//!
//! The game, in `tests/game/dump`, has actors whose level is past their
//! curves, below 1 and above their cap, who learn a skill twice or one the
//! database does not have, with a weapon that costs SP and armor that does
//! not charge it; skills of every type and scope, a cost of 100, one that
//! ignores defense and ones that only touch parameters; medicines that
//! revive, that only work on the fallen, that only work outside battle;
//! enemies that miss, with a critical, with actions that are dropped for
//! their condition, their switches or their kind, ties in rating and ones
//! that weigh zero; and troops with hidden members, more members than a
//! battle holds, and pages on switches, turns, HP, a variable, with
//! branches, an `else` and a `ControlSwitches` the battle does not know.
//! `models.json` is twenty-six models asked of it.
//!
//! **The path it guards**: those edges, which A Blurred Line's game does
//! not reach. What is checked here is what does not depend on knowing the
//! right numbers: that the model gets through each one —no panic, no
//! overflow in a debug build—, and that it refuses the ones it must.
//!
//! Until 2026-11-29 `battles.json` was besides four hundred battles played
//! on it, through the JSON `simulate` the binary answered, which went with
//! it: see `stage.rs`.

use rm2k_snes_battle::db::Db;
use rm2k_snes_battle::model;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn game() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("game")
}

fn read(name: &str) -> Value {
    let path = game().join(name);
    let text = std::fs::read_to_string(&path).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn check<T>(name: &str, answer: impl Fn(&Db, &Value) -> rm2k_snes_battle::Result<T>) -> usize {
    let db = Db::from_dump(&game().join("dump"), true).unwrap();
    let cases = read(name);
    let cases = cases.as_array().unwrap();
    let mut wrong = Vec::new();
    for (k, case) in cases.iter().enumerate() {
        let refused = case["refused"].as_bool().unwrap();
        match (refused, answer(&db, &case["request"])) {
            (true, Err(_)) | (false, Ok(_)) => {}
            (true, Ok(_)) => wrong.push(format!("case {k}: answered, and it must be refused")),
            (false, Err(e)) => wrong.push(format!("case {k}: refused: {e}")),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
    cases.len()
}

#[test]
fn every_model_answers_or_is_refused() {
    let n = check("models.json", |db, request| {
        model::model(db, &model::ModelRequest::of(request)?)
    });
    assert!(n >= 26, "the models are {n}");
}
