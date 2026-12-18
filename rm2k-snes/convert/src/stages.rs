//! The stages whose answers the disk cache keeps, each with the call that
//! answers it, but the pictures', which are `images.rs`'.
//!
//! **This file is in every key**, whole, because the function a kept answer
//! stands for is written here: see `build.rs`, which hashes it with the
//! stages' crates and does not let another file call one. So a closure here
//! **calls nothing of the converter's but what is in this file** —a helper
//! from another module would change the answer without changing the key—,
//! and whoever wants to decide something decides it before, in the request.

use crate::fail::{Result, Stop};
use crate::stage::{self, Files, Stage};
use rm2k_snes_events::request::Asked;
use rm2k_snes_screens::request as screens;
use rm2k_snes_screens::stage::Place;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const fn battle(command: &'static str) -> Stage {
    Stage {
        binary: "rm2k-snes-battle",
        command,
        code: env!("STAGE_CODE_BATTLE"),
    }
}

const fn events(command: &'static str) -> Stage {
    Stage {
        binary: "rm2k-snes-events",
        command,
        code: env!("STAGE_CODE_EVENTS"),
    }
}

const fn of_the_screens(command: &'static str) -> Stage {
    Stage {
        binary: "rm2k-snes-screens",
        command,
        code: env!("STAGE_CODE_SCREENS"),
    }
}

/// Wally's one stage: a whole map, called once per map.
pub const WALLY_MAP: Stage = Stage {
    binary: "wally",
    command: "map",
    code: env!("STAGE_CODE_WALLY"),
};

/// `request` as the cache's key reads it: the JSON the binary was handed
/// when the stage was one.
fn in_key(request: &impl Serialize) -> Value {
    serde_json::to_value(request).expect("a request is JSON")
}

/// `--data`, as the key reads it.
fn data(dump: &Path) -> Vec<OsString> {
    vec!["--data".into(), dump.into()]
}

/// A map converted by Wally, with the pictures of `search_dirs`.
pub fn wally_map(
    dump: &Path,
    search_dirs: &[PathBuf],
    request: &wally::request::Asked,
) -> Result<Files> {
    let mut flags = data(dump);
    for dir in search_dirs {
        flags.push("--search-dir".into());
        flags.push(dir.clone().into_os_string());
    }
    stage::call(WALLY_MAP, &in_key(request), &flags, || {
        wally::stage::map(dump, search_dirs, request)
    })
}

/// The battle's tables, before the pages compile.
pub fn battle_tables(dump: &Path, request: &rm2k_snes_battle::Request) -> Result<Files> {
    stage::call(battle("tables"), &in_key(request), &data(dump), || {
        rm2k_snes_battle::stage::tables(dump, request)
    })
}

/// The battle's model, after.
pub fn battle_model(dump: &Path, request: &rm2k_snes_battle::model::ModelRequest) -> Result<Files> {
    stage::call(battle("model"), &in_key(request), &data(dump), || {
        rm2k_snes_battle::stage::model(dump, request)
    })
}

/// The text boxes rebuilt for the console's window.
pub fn screens_boxes(dump: &Path, request: &screens::Boxes) -> Result<Files> {
    stage::call(
        of_the_screens("boxes"),
        &in_key(request),
        &data(dump),
        || rm2k_snes_screens::stage::boxes(dump, request),
    )
}

/// The faces, with the game's System: `flags` is what the key reads of
/// `place`, here and in the two below —see `game_place` in `screens.rs`—.
pub fn screens_faces(flags: &[OsString], place: &Place, request: &screens::Faces) -> Result<Files> {
    stage::call(of_the_screens("faces"), &in_key(request), flags, || {
        rm2k_snes_screens::stage::faces(place, request)
    })
}

/// The message window of each System.
pub fn screens_window(
    flags: &[OsString],
    place: &Place,
    request: &screens::Window,
) -> Result<Files> {
    stage::call(of_the_screens("window"), &in_key(request), flags, || {
        rm2k_snes_screens::stage::window(place, request)
    })
}

/// Every screen.
pub fn screens_convert(
    flags: &[OsString],
    place: &Place,
    request: &screens::Convert,
) -> Result<Files> {
    stage::call(of_the_screens("convert"), &in_key(request), flags, || {
        rm2k_snes_screens::stage::convert(place, request)
    })
}

/// An answer of the event compiler, from the file it is kept as.
fn compiler_s<A: DeserializeOwned>(written: &Files) -> Result<A> {
    let file = rm2k_snes_events::ANSWER_FILE;
    serde_json::from_str(&stage::text(written, file)?)
        .map_err(|e| Stop::new(format!("rm2k-snes-events's {file}: {e}")))
}

/// The event compiler's first call.
pub fn events_scan(dump: &Path, request: &Asked) -> Result<rm2k_snes_events::answer::Scan> {
    let written = stage::call(events("scan"), &in_key(request), &data(dump), || {
        rm2k_snes_events::stage::scan(dump, request).map(|a| rm2k_snes_events::stage::files(&a))
    })?;
    compiler_s(&written)
}

/// And its second.
pub fn events_compile(dump: &Path, request: &Asked) -> Result<rm2k_snes_events::answer::Compiled> {
    let written = stage::call(events("compile"), &in_key(request), &data(dump), || {
        rm2k_snes_events::stage::compile(dump, request).map(|a| rm2k_snes_events::stage::files(&a))
    })?;
    compiler_s(&written)
}

/// Which commands each page leaves out, and why: `culprits.json`, beside the
/// kept request. See `Compiler::culprits`.
pub fn events_culprits(dump: &Path, asked: &Asked) -> Result<Files> {
    use rm2k_snes_events::{culprits, Game, Request};
    stage::call(events("culprits"), &in_key(asked), &data(dump), || {
        let mut request = Request::from_asked(asked, "the events request")?;
        let mut game = Game::from_dump(dump, request.patches.clone())?;
        // As the binary's `culprits` did, until 2026-11-27, with a
        // request that names no System.
        if request.patches.systems.is_empty() {
            request.patches.systems = game.system_names()?;
            game.patches.systems = request.patches.systems.clone();
        }
        let report = culprits::report(&culprits::judge_game(&game, &request, true)?);
        let text = serde_json::to_string_pretty(&report).expect("a report is JSON") + "\n";
        Ok::<_, rm2k_snes_events::Bad>(Files::from([(
            culprits::ANSWER_FILE.to_string(),
            text.into_bytes(),
        )]))
    })
}
