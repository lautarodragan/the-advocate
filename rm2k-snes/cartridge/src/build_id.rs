//! Which build a cartridge is, as the builder decides it: the tools' half
//! from the checkout the runtime comes from, the game's half from whoever
//! calls the builder, or both from the project file. What the id is and how
//! the ROM carries it is `build_id` in rm2k-snes-mapdata.
//!
//! **The tools' half is the only `git` the tools run, and only on their own
//! checkout**: the one [`rm2k_project::suite::root`] names, whose runtime
//! goes into every ROM —the path is compiled into the binary—. Nobody else
//! can say which checkout that is without naming its path, which the
//! ports must not do. A game's directory is never looked at: its half comes
//! in `--game-commit`, which its `justfile` fills.
//!
//! A release's archive has no `.git`: it carries its commit in [`COMMIT`],
//! which `release.yml` writes.

use std::path::Path;
use std::process::Command;

pub use rm2k_snes_mapdata::build_id::{BuildId, DIRTY, UNKNOWN};

/// The file a release's archive carries its commit in, beside its
/// `runtime/`.
pub const COMMIT: &str = "COMMIT";

/// What of the tools' checkout goes into a ROM: the runtime and the crates
/// that convert and assemble, without the games' test harness. A change
/// anywhere else —the test game, the docs, the tests— leaves no `+`.
const WHAT_GOES_IN: &[&str] = &[
    "runtime",
    "snes",
    "rm2k",
    "rm2k-snes",
    "Cargo.toml",
    "Cargo.lock",
    ":(exclude)rm2k-snes/harness",
];

/// The tools' half: the commit of the checkout at `root`, its first eight
/// characters, with [`DIRTY`] if what goes into a ROM has uncommitted
/// changes. A release's [`COMMIT`] if `root` is not a checkout of its own,
/// and [`UNKNOWN`] if it is neither.
///
/// **It says the checkout, not the binary**: a binary installed before a
/// change to a crate, and not installed again, builds with the old code
/// and says the new commit. The runtime, which is most of what changes,
/// is always the checkout's.
pub fn tools_half(root: &Path) -> String {
    if let Some(half) = of_checkout(root) {
        return half;
    }
    std::fs::read_to_string(root.join(COMMIT))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|half| BuildId::new(half, UNKNOWN).is_ok())
        .unwrap_or_else(|| UNKNOWN.to_string())
}

/// `git` in `root`, if `root` is the top of a work tree: an archive
/// unpacked inside some other repository is not that repository's commit.
fn of_checkout(root: &Path) -> Option<String> {
    let git = |args: &[&str]| -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let top = git(&["rev-parse", "--show-toplevel"])?;
    let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same(Path::new(top.trim()), root) {
        return None;
    }
    let head = git(&["rev-parse", "HEAD"])?;
    let mut half: String = head.trim().chars().take(8).collect();
    let mut status = vec!["status", "--porcelain", "--"];
    status.extend(WHAT_GOES_IN);
    if !git(&status)?.trim().is_empty() {
        half.push(DIRTY);
    }
    Some(half)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This crate's own checkout, which is a git one where these tests run:
    /// eight hex digits, and a `+` or not.
    #[test]
    fn the_tools_half_is_their_checkout_s_commit() {
        let root = rm2k_project::suite::root();
        if !root.join(".git").exists() {
            return;
        }
        let half = tools_half(&root);
        let hex = half.trim_end_matches(DIRTY);
        assert_eq!(hex.len(), 8, "{half}");
        assert!(hex.chars().all(|c| c.is_ascii_hexdigit()), "{half}");
    }

    /// A directory that is not the top of a work tree —here, one inside
    /// it— says what its `COMMIT` says, or `unknown`.
    #[test]
    fn a_release_says_its_commit_file() {
        let dir = std::env::temp_dir().join(format!("build-id-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(tools_half(&dir), UNKNOWN);
        std::fs::write(dir.join(COMMIT), "0123abcd\n").unwrap();
        assert_eq!(tools_half(&dir), "0123abcd");
        std::fs::write(dir.join(COMMIT), "not one\n").unwrap();
        assert_eq!(tools_half(&dir), UNKNOWN);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
