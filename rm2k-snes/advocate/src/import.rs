//! `advocate import`: an RPG Maker game in its own format —its `.ldb`,
//! `.lmt` and every `.lmu`— into the project's, the dump in `data/`
//! the converter reads. **And the game's images, into the same dump**,
//! each of RM2k's image folders as the game spells it, its `.xyz` images as
//! PNG —see `images` in `rm2k-project`—: the build reads them from there and not from the game,
//! so a port edits a picture in its dump as it edits a map. Music and
//! sounds are not imported: the build reads them from the untouched game.
//!
//! **It writes the resolved view alone** —Ditto's `unpack`—, what the
//! converter and a game's tests read, and `export` writes back.
//!
//! **That the dump is the game, and not an approximate reading of it, is a
//! test's**, not this command's: `the_test_game_comes_back_through_the_editor`
//! in `export.rs`, in CI, proves Ditto reads what Ditto writes; that it reads
//! what RPG Maker wrote, Ditto's corpus tests, by hand (`DITTO_CORPUS`).
//! Until 2026-12-12 every import also wrote the exact dump into
//! `build/exact/`, packed it back and compared it with the game byte for
//! byte, on each port's `just dump`: it went into the command on
//! 2026-11-25 because no test runs a binary of ours, and out once the
//! library could be tested on the test game's `src/` instead. taro's, that
//! day.
//!
//! Until 2026-11-27 this was each game's `just dump` running `ditto unpack`
//! and `ditto pack`, with a Python script of the ports that took the RPG
//! Maker files out of the `.zip` and compared them; taro's, that day:
//! `advocate import` instead of `ditto`, which stays a library.

use std::path::{Path, PathBuf};

use clap::{Arg, ArgMatches, Command};
use rm2k_project::environment::{arguments, Environment};
use rm2k_project::{absolute, Project};
use rm2k_project::{archive, images};

/// The machine values it takes: the game, and the cache a `.zip` game is
/// unpacked into, the same one `build` unpacks it into.
const MACHINE: &[&str] = &["game_dir", "cache"];

pub fn command() -> Command {
    Command::new("import")
        .about("Imports the game's .ldb, .lmt and .lmu into the dump in data/, and its images beside them")
        .arg(
            Arg::new("project")
                .long("project")
                .value_name("DIRECTORY")
                .help("the directory where advocate.toml is. Without this, it is looked up from the current directory upwards. Only its defaults are read, so with --data and, for a .zip game, --cache no project is needed"),
        )
        .args(arguments(MACHINE))
        .arg(
            Arg::new("data")
                .long("data")
                .value_name("DIR")
                .help("where the dump goes, Ditto's resolved view. Without this, the project's data/, beside its advocate.toml"),
        )
}

pub fn run(matches: &ArgMatches) -> Result<(), String> {
    let here =
        std::env::current_dir().map_err(|e| format!("cannot read the current directory: {e}"))?;
    run_from(matches, &here)
}

/// [`run`], looking for the project from `here` upwards: a test's own
/// directory, since a test cannot move the process's.
fn run_from(matches: &ArgMatches, here: &Path) -> Result<(), String> {
    let given = Environment::from_matches(matches, MACHINE);
    let game = matches
        .get_one::<String>("game_dir")
        .map(absolute)
        .ok_or("missing --game-dir: the original RM2k game, a directory or a .zip of one")?;
    let zip = archive::is_zip(&game);
    let data = matches.get_one::<String>("data").map(absolute);
    // **The project only gives defaults** —`data/`, its cache—, so it
    // is looked up only when a flag that stands in for one is missing: an
    // import somewhere else, to look at a game, needs no `advocate.toml`
    // around it. taro's, 2026-12-12.
    let cache = matches.get_one::<String>("cache");
    let needed = data.is_none() || (zip && cache.is_none());
    let project = needed.then(|| locate(matches, here)).transpose()?;
    let project = || project.as_ref().expect("located when a default is needed");
    // Not `Environment::unpack`, which also puts the port's own files in
    // front of the game's: what is imported is the game as its author left
    // it, and the port's files are the build's business.
    let game = if zip {
        let hash = archive::content_hash(&game)?;
        let cache = match cache {
            Some(c) => absolute(c),
            None => given.cache(project())?,
        };
        archive::unpacked(&game, &hash, &cache.join("zip"))?
    } else {
        game
    };
    let data = match data {
        Some(d) => d,
        None => project().data()?,
    };
    let written = import(&game, &data)?;
    let bytes: u64 = written
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
        .sum();
    // How many and what they weigh: what comes out is a directory, not
    // something to look at on the terminal.
    eprintln!(
        "{} files, {bytes} bytes, in {}",
        written.len(),
        data.display()
    );
    Ok(())
}

/// **The game's RPG Maker files and images into the dump `data`**: what the
/// command does once it knows where each is. Returns the files written.
pub fn import(game: &Path, data: &Path) -> Result<Vec<PathBuf>, String> {
    let mut written = ditto::dump::unpack(game, data).map_err(|e| e.to_string())?;
    written.extend(images::import(game, data)?);
    Ok(written)
}

/// The project of `--project`, or the one above `here`; without one, the
/// error says which flags stand in for it.
fn locate(matches: &ArgMatches, here: &Path) -> Result<Project, String> {
    if let Some(explicit) = matches.get_one::<String>("project") {
        return Ok(Project::open(Path::new(explicit))?);
    }
    match Project::find(here) {
        Some(found) => Ok(Project::open(&found)?),
        None => Err(format!(
            "found no advocate.toml in {} nor in any folder above it, and without --data and, \
             for a .zip game, --cache, the project is where they come from: run this from \
             inside the project, pass it --project <directory>, or give those flags",
            here.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of our own under the system's temp, removed on the way out.
    struct Temp(PathBuf);

    impl Temp {
        fn new(what: &str) -> Temp {
            let n = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let d = std::env::temp_dir()
                .join(format!("advocate-import-{what}-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            Temp(d)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// `advocate import` with `--game-dir` and `--data`, as many as `values`
    /// gives, run as if from `here`.
    fn import(values: &[&Path], here: &Path) -> Result<(), String> {
        let mut argv = vec!["import".to_string()];
        for (flag, value) in ["--game-dir", "--data"].iter().zip(values) {
            argv.push(flag.to_string());
            argv.push(value.display().to_string());
        }
        run_from(&command().try_get_matches_from(argv).unwrap(), here)
    }

    /// Given where the game is and where the dump goes, nothing else comes
    /// from a project, and none is asked for.
    #[test]
    fn with_its_flags_it_needs_no_project() {
        let tmp = Temp::new("no-project");
        assert!(
            Project::find(&tmp.0).is_none(),
            "an advocate.toml above the temp"
        );
        let game = tmp.0.join("game");
        crate::export::export(&crate::export::test_game_src(), &game).unwrap();
        let data = tmp.0.join("data");
        import(&[&game, &data], &tmp.0).unwrap();
        assert!(ditto::dump::is_dump(&data));
        // The dump and nothing else: no exact dump beside it.
        let mut beside: Vec<String> = std::fs::read_dir(&tmp.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        beside.sort();
        assert_eq!(beside, ["data", "game"]);
    }

    /// Without one of them it does, and says which flags stand in for it.
    #[test]
    fn without_them_it_says_which_flags_stand_in_for_the_project() {
        let tmp = Temp::new("which-flags");
        let game = tmp.0.join("game");
        crate::export::export(&crate::export::test_game_src(), &game).unwrap();
        let e = import(&[&game], &tmp.0).unwrap_err();
        assert!(e.contains("--data") && e.contains("--project"), "{e}");
    }
}
