//! Wally as a stage of a converter: what it answers, as the files it makes,
//! by name. The converter calls [`map`] as a function.
//! Until 2026-11-27 a binary was a `main` over it, for a game's tests, and
//! over three questions besides —a map's `layers` alone, which events are
//! `bakeable` and how the objects' palettes `split`—, which went on
//! 2026-11-29, when only the crate's tests asked them: those compose the
//! same libraries themselves.
//!
//! **It reads nothing but the dump, the search directories and the request
//! it is given** —and the files the request names, the project's maps,
//! ChipSets and pictures—: the converter keeps its answers in its cache
//! under the key of those, and a function that read anything else would
//! hand back a stale answer.

use crate::fail::{Bad, Result};
use crate::map;
use crate::request::Asked;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a command answers: every file it makes, by name.
pub type Files = BTreeMap<String, Vec<u8>>;

/// The file of the answer about a map that converts in no way: why, as text.
pub const DOES_NOT_FIT: &str = "does-not-fit.txt";

/// The file that says why, of a map the console has no room for: a
/// [`crate::report::Report`], beside [`DOES_NOT_FIT`] or beside the rest of
/// the answer of a map that converted and fits no VRAM layout.
pub const LEFT_OUT: &str = "left-out.json";

/// What a request's complaints start with when it comes as a value and not
/// from a file.
const WHOSE: &str = "the request";

/// `map`: a whole map —its layers, the events baked into them, its
/// characters as objects, its blocks and where the hero starts—, for the
/// cartridge `request` describes, in the game in `data` with its pictures
/// looked up in `search_dirs`. See [`Asked`] and [`map::files`].
///
/// **A map the console has no room for is an answer too**, two files,
/// [`DOES_NOT_FIT`], with why, and [`LEFT_OUT`]: the converter goes on without it, and keeps
/// the answer in its cache as any other —finding that out is as dear as
/// converting the map—.
pub fn map(data: &Path, search_dirs: &[PathBuf], request: &Asked) -> Result<Files> {
    let game = request.game(data, search_dirs);
    let request = request.request(WHOSE)?;
    let left_out = |why: Option<&Bad>| -> Result<(String, Vec<u8>)> {
        let report = map::left_out(&game, &request, why)?;
        let text = serde_json::to_vec(&report).map_err(|e| Bad::new(e.to_string()))?;
        Ok((LEFT_OUT.to_string(), text))
    };
    match map::convert(&game, &request) {
        Ok(done) => {
            let mut files = map::files(&done)?;
            if !map::has_room(&done, &request) {
                files.extend([left_out(None)?]);
            }
            Ok(files)
        }
        Err(bad) if bad.does_not_fit => Ok(Files::from([
            left_out(Some(&bad))?,
            (DOES_NOT_FIT.to_string(), bad.message().as_bytes().to_vec()),
        ])),
        Err(bad) => Err(bad),
    }
}
