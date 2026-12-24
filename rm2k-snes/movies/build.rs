//! `MOVIES_CODE`, for the disk cache's key of a converted movie: the hash
//! of every file a movie's stream comes out of, which are this crate's and
//! Adeleine's, who chooses the colours. See `key` in `src/lib.rs`.
//!
//! By the files and not by a number someone bumps: a change to either
//! converts every movie again, a comment's too, and nothing else does. As
//! `build.rs` in `rm2k-snes-convert` does for the stages' answers, which
//! this is the small twin of: a movie is not one of them because its answer
//! is megabytes, kept as they are and not as JSON.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::{env, fs};

/// The crates the stream is compiled from, from this one's directory.
const CRATES: [&str; 2] = [".", "../../snes/adeleine"];

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut items: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|i| i.unwrap().path())
        .collect();
    items.sort();
    for path in items {
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn main() {
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let mut hash = Sha256::new();
    for name in CRATES {
        let dir = here.join(name);
        // Adeleine depends on no crate of the workspace: if it ever does,
        // that one's files are code of the stream too.
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        assert!(
            name == "." || !manifest.contains("path = \"../"),
            "{name} depends on another crate of the workspace, which build.rs in rm2k-snes-movies does not hash"
        );
        let mut found = vec![dir.join("Cargo.toml")];
        files(&dir.join("src"), &mut found);
        for path in found {
            println!("cargo:rerun-if-changed={}", path.display());
            let bytes = fs::read(&path).unwrap();
            let relative = path.strip_prefix(&dir).unwrap().to_string_lossy();
            for part in [name.as_bytes(), relative.as_bytes(), &bytes] {
                hash.update((part.len() as u64).to_le_bytes());
                hash.update(part);
            }
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    println!("cargo:rustc-env=MOVIES_CODE={hex}");
}
