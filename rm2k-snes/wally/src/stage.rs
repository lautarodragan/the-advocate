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

use crate::fail::Result;
use crate::map;
use crate::request::Asked;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a command answers: every file it makes, by name.
pub type Files = BTreeMap<String, Vec<u8>>;

/// The one file of the answer about a map that does not fit the console: why,
/// as text.
pub const DOES_NOT_FIT: &str = "does-not-fit.txt";

/// What a request's complaints start with when it comes as a value and not
/// from a file.
const WHOSE: &str = "the request";

/// `map`: a whole map —its layers, the events baked into them, its
/// characters as objects, its blocks and where the hero starts—, for the
/// cartridge `request` describes, in the game in `data` with its pictures
/// looked up in `search_dirs`. See [`Asked`] and [`map::files`].
///
/// **A map the console has no room for is an answer too**, a single file,
/// [`DOES_NOT_FIT`], with why: the converter goes on without it, and keeps
/// the answer in its cache as any other —finding that out is as dear as
/// converting the map—.
pub fn map(data: &Path, search_dirs: &[PathBuf], request: &Asked) -> Result<Files> {
    let game = request.game(data, search_dirs);
    match map::convert(&game, &request.request(WHOSE)?) {
        Ok(done) => map::files(&done),
        Err(bad) if bad.does_not_fit => Ok(Files::from([(
            DOES_NOT_FIT.to_string(),
            bad.message().as_bytes().to_vec(),
        )])),
        Err(bad) => Err(bad),
    }
}
