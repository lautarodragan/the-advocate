//! `[maps] debug_start`: **where "New Game" lands in a cartridge that
//! carries the debug map**, the party's map and cell.
//!
//! ```toml
//! [maps]
//! added = [1000]
//! debug_start = { map = 1000, x = 13, y = 9 }
//! ```
//!
//! The build writes it over the game's start position —RM2k's, the tree's,
//! `RPG_RT.lmt`— in the dump every stage of a cartridge that boots on that
//! map is handed, as RM2k's editor does when the party's start is moved; the
//! game's own, in `data/`, is never touched. So a clean delivery, with the
//! debug map out, starts where the game does with nothing to undo, and the
//! port's `data/` carries nothing RM2k's files have no place for: it goes
//! through the editor whole. Only the party: the vehicles stay where the
//! game puts them.
//!
//! In the project file and not in the debug map's JSON since 2026-12-13
//! (taro's, in the task `the-debug-map-s-start-does-not-go-through-rpg-maker`):
//! until then it was a `start` in that map's file, which `advocate export`
//! could not write into a `.lmu`; and `[debug] start` until 2026-12-20, when
//! `[debug]` went. Which map it may name, and that it is not
//! there beside a page that teleports to the map, is checked by whoever
//! knows the debug map: `rm2k-snes-cartridge`.

use toml::Value;

use crate::{Error, Project};

/// The party's start: a map and a cell on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start {
    pub map: i64,
    pub x: i64,
    pub y: i64,
}

impl Project {
    /// `[maps] debug_start`, or None when the project has none.
    pub fn debug_start(&self) -> Result<Option<Start>, Error> {
        const KEYS: [&str; 2] = ["maps", "debug_start"];
        let Ok(value) = self.value(&KEYS) else {
            return Ok(None);
        };
        let field = |name: &str| value.get(name).and_then(Value::as_integer);
        let shaped = value
            .as_table()
            .is_some_and(|t| t.len() == 3 && t.keys().all(|k| ["map", "x", "y"].contains(&&**k)));
        match (shaped, field("map"), field("x"), field("y")) {
            (true, Some(map), Some(x), Some(y)) => Ok(Some(Start { map, x, y })),
            _ => Err(self.wrong_type(&KEYS, "{ map = M, x = X, y = Y }, three ints", value)),
        }
    }
}
