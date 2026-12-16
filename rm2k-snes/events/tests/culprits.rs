//! The culprits report, as the converter asks it for `culprits.json`: what
//! it says of a game, and that a dump that is not one is a no. `scan` and
//! `compile` are in `small_game.rs` and `compile_stage.rs`. Until
//! 2026-11-25 these looked at a `scan` subcommand, and until 2026-11-27 at
//! the binary's `culprits`, which went with the binary: nothing ran it.
//! Until 2026-11-29 they read their request with `Request::read`, which
//! only they called, and one checked that a request file not there was a
//! wrong call: the converter never reads one.

use rm2k_snes_events::{culprits, Bad, Game, Request};
use std::path::PathBuf;

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// The request in `scan.json`.
fn scan() -> Request {
    let text = std::fs::read_to_string(here().join("scan.json")).unwrap();
    Request::from_json(&serde_json::from_str(&text).unwrap(), "scan.json").unwrap()
}

#[test]
fn culprits_writes_its_report() {
    let request = scan();
    let game = Game::from_dump(&here().join("game"), request.patches.clone()).unwrap();
    let report = culprits::report(&culprits::judge_game(&game, &request, false).unwrap());
    assert!(
        report["totals"]["maps"]["pages"].as_u64().unwrap() > 0,
        "{report}"
    );
}

/// The small game's troop 1 has a page that looks at nothing —the default
/// page every troop carries— and one on the fatigue, which the ROM cannot
/// look at: RM2k never runs the first, so only the second is a refusal.
/// Until 2026-12-15 both were `bad_trigger`, and The Frozen World's 80
/// default pages read as a troop script that does not compile.
#[test]
fn a_troop_page_that_looks_at_nothing_never_runs_and_is_not_refused() {
    let request = scan();
    let game = Game::from_dump(&here().join("game"), request.patches.clone()).unwrap();
    let report = culprits::report(&culprits::judge_game(&game, &request, false).unwrap());
    let troops = &report["totals"]["troops"];
    assert_eq!(troops["never_run"], 1, "{troops}");
    assert_eq!(troops["bad_trigger"], 1, "{troops}");
    let listed = report["pages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["bad_trigger"] == true)
        .count();
    assert_eq!(listed, 1, "{}", report["pages"]);
}

#[test]
fn a_dump_that_is_not_one_is_a_no() {
    let request = scan();
    let dir = std::env::temp_dir().join(format!("rm2k-snes-events-dump-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let done = Game::from_dump(&dir, request.patches.clone());
    assert!(matches!(done, Err(Bad(_))), "{:?}", done.err());
    std::fs::remove_dir_all(&dir).unwrap();
}
