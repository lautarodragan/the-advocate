//! Where the corpus comes from.
//!
//! Ditto measures itself against a real RPG Maker 2000 game: every `.lmu`, the
//! `RPG_RT.ldb` and the `RPG_RT.lmt` are read, dumped to JSON, written back and
//! compared against the original. No game ships with this repository —they are
//! somebody else's— so the tests that need one take it from the environment:
//!
//!     DITTO_CORPUS=/path/to/a/game cargo test
//!
//! Without it those tests **fail, saying what is missing and how to give
//! it**: a test that passed without its corpus would look, in the summary,
//! the same as one that read a whole game (taro's, 2026-12-05). Where there is
//! no game to give —CI: the games are somebody else's— they are left out by
//! name, which is a line someone wrote and not a silence: see
//! `.github/workflows/ci.yml`. The ones that do not need a game —the defaults
//! of the schema, for one— always run.
//!
//! Each test file compiles its own copy of this module and not all of them use
//! every function, so the ones a file leaves out are not dead code.

#![allow(dead_code)]

use std::path::PathBuf;

/// The environment variable that points at the game directory.
pub const VAR: &str = "DITTO_CORPUS";

/// What a test that needs the corpus says when it has none, and how to give
/// it one.
pub fn missing(why: &str) -> ! {
    panic!(
        "{why}. This test needs an RPG Maker 2000 game: {VAR}=<the game's \
         directory, the one holding RPG_RT.ldb, RPG_RT.lmt and the Map*.lmu \
         files> cargo test. Without a game to give, leave it out by name \
         (`--skip`), as CI does."
    )
}

/// The corpus directory, or a failure saying why there is none.
pub fn dir() -> PathBuf {
    let Some(raw) = std::env::var_os(VAR) else {
        missing(&format!("{VAR} is not set"))
    };
    let dir = PathBuf::from(raw);
    if !dir.is_dir() {
        missing(&format!(
            "{VAR} points at {dir:?}, which is not a directory"
        ));
    }
    dir
}

/// Every `.lmu` of the corpus, sorted.
pub fn maps(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    v.retain(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lmu")));
    v.sort();
    v
}

/// The whole corpus: the database, the map tree and every map. A failure,
/// saying why, when the directory does not look like a game.
pub fn files(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for name in ["RPG_RT.ldb", "RPG_RT.lmt"] {
        let p = dir.join(name);
        if !p.is_file() {
            missing(&format!(
                "{dir:?} has no {name}; it is not a game directory"
            ));
        }
        v.push(p);
    }
    v.extend(game_maps(dir));
    v
}

/// Every `.lmu` of the corpus, and a failure if it has none.
pub fn game_maps(dir: &std::path::Path) -> Vec<PathBuf> {
    let maps = maps(dir);
    if maps.is_empty() {
        missing(&format!("{dir:?} has no .lmu files"));
    }
    maps
}
