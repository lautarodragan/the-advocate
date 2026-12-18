//! What the stages' answers are made by, for the disk cache's keys: the
//! hash of each stage crate's code, `STAGE_CODE_<CRATE>`, which
//! `src/stages.rs` puts in each [`Stage`]. See `key` in `src/stage.rs`.
//!
//! **A crate's code is everything that can change what it answers**, and
//! what is left out would hand back an old answer, and a wrong ROM, without
//! a word. So nothing here is a list by hand but the five crates:
//!
//! * the files of the crate and of **every crate of the workspace it
//!   depends on**, as its `Cargo.toml` says: the compiler lets no code in by
//!   another door. All the files but the integration tests and the prose,
//!   whether a `mod` names them or not.
//! * `Cargo.lock`, the third-party crates; and **every** manifest of the
//!   workspace, because a feature one member asks of a shared crate changes
//!   it for all.
//! * the compiler, its flags and the profile.
//! * and the converter's own files that call the stages, [`CALLERS`]: the
//!   function the cache stands for is written there.
//!
//! **What this could not see stops the build** instead: a file included from
//! outside its crate, a variable of the environment read when compiling, a
//! crate with a build script, a stage called from another file.
//!
//! Until 2026-12-18 the key carried the converter's whole binary, so a
//! change to any stage, to the packing or to a word of `advocate`'s help
//! threw every answer away; and, since a binary names the checkout it was
//! compiled in, no worktree found what another had built.

use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{env, fs};

/// The crates whose answers the cache keeps, by their directory.
const ANSWER: [&str; 5] = [
    "rm2k-snes/battle",
    "rm2k-snes/events",
    "rm2k-snes/images",
    "rm2k-snes/screens",
    "rm2k-snes/wally",
];

/// The converter's files that call a stage the cache keeps, and no other.
const CALLERS: [&str; 2] = ["images.rs", "stages.rs"];

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn text(path: &Path) -> String {
    String::from_utf8(read(path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every file below `dir`, in order: none of the integration tests, which
/// are not in the library, nor of the prose.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut items: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|i| i.unwrap().path())
        .collect();
    items.sort();
    for path in items {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if !["tests", "target"].contains(&name.as_str()) {
                files(&path, out);
            }
        } else if !name.ends_with(".md") {
            out.push(path);
        }
    }
}

/// The workspace's crates `dir`'s library is compiled with, by their
/// directory, itself among them: the path dependencies, at any depth, but
/// the ones only tests use.
fn closure(root: &Path, dir: &str, all: &mut BTreeSet<String>) {
    if !all.insert(dir.to_string()) {
        return;
    }
    let manifest = root.join(dir).join("Cargo.toml");
    let parsed: toml::Table = text(&manifest)
        .parse()
        .unwrap_or_else(|e| panic!("{}: {e}", manifest.display()));
    for table in ["build-dependencies", "target"] {
        assert!(
            !parsed.contains_key(table),
            "{}: [{table}] is not something the stages' cache keys know about: see build.rs in rm2k-snes-convert",
            manifest.display()
        );
    }
    let Some(dependencies) = parsed.get("dependencies").and_then(|d| d.as_table()) else {
        return;
    };
    for (name, spec) in dependencies {
        assert!(
            spec.get("workspace").is_none(),
            "{}: `{name}` is inherited from the workspace, which build.rs in rm2k-snes-convert does not read",
            manifest.display()
        );
        if let Some(path) = spec.get("path").and_then(|p| p.as_str()) {
            let there = fs::canonicalize(root.join(dir).join(path))
                .unwrap_or_else(|e| panic!("{}: {name}: {e}", manifest.display()));
            let there = there
                .strip_prefix(root)
                .unwrap_or_else(|_| panic!("{}: {name} is outside", manifest.display()));
            closure(root, &there.to_string_lossy(), all);
        }
    }
}

/// Stops on what makes a crate's library depend on something that is not
/// among its files.
fn only_its_own_files(dir: &Path, path: &Path) {
    let source = text(path);
    let lines: Vec<&str> = source.lines().collect();
    // Inside `#[cfg(test)] mod …`, which is not in the library.
    let mut tests = false;
    for (n, line) in lines.iter().enumerate() {
        if *line == "#[cfg(test)]" && lines.get(n + 1).is_some_and(|l| l.starts_with("mod ")) {
            tests = !lines[n + 1].ends_with(';');
        } else if *line == "}" {
            tests = false;
        }
        if tests {
            continue;
        }
        if line.trim_start().starts_with("//") {
            continue;
        }
        let complain = |why: &str| -> ! {
            panic!(
                "{}:{}: {why}, which the stages' cache keys do not see: see build.rs in rm2k-snes-convert",
                path.display(),
                n + 1
            )
        };
        // `env!`, `option_env!`.
        if line.contains("env!(") {
            complain("reads a variable when it is compiled");
        }
        for mark in ["include!(", "include_str!(", "include_bytes!(", "#[path"] {
            let Some(at) = line.find(mark) else { continue };
            let Some(name) = line[at..].split('"').nth(1) else {
                complain("includes a file whose name is not on the line");
            };
            let there = fs::canonicalize(path.parent().unwrap().join(name))
                .unwrap_or_else(|e| complain(&format!("includes {name}: {e}")));
            let inside = there
                .strip_prefix(dir)
                .is_ok_and(|p| !p.starts_with("tests"));
            if !inside || name.ends_with(".md") {
                complain(&format!("includes {name}"));
            }
        }
    }
}

fn main() {
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let root = fs::canonicalize(here.join("../..")).unwrap();

    // What every stage's code shares.
    let mut shared = Sha256::new();
    let mut add = |name: &str, bytes: &[u8]| {
        for part in [name.as_bytes(), bytes] {
            shared.update((part.len() as u64).to_le_bytes());
            shared.update(part);
        }
    };
    let workspace = root.join("Cargo.toml");
    let members: toml::Table = text(&workspace).parse().unwrap();
    let members: Vec<String> = members["workspace"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .collect();
    let mut watched = vec![workspace, root.join("Cargo.lock")];
    watched.extend(members.iter().map(|m| root.join(m).join("Cargo.toml")));
    let src = here.join("src");
    let mut own = Vec::new();
    files(&src, &mut own);
    for path in &own {
        let name = path
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        if CALLERS.contains(&name.as_str()) {
            watched.push(path.clone());
        } else if name != "stage.rs" {
            assert!(
                !text(path).contains("stage::call("),
                "{name} calls a stage the cache keeps: that goes in {CALLERS:?}, which are in the keys; see build.rs"
            );
        }
    }
    for path in &watched {
        let name = path.strip_prefix(&root).unwrap().to_string_lossy();
        add(&name, &read(path));
    }
    let compiler = std::process::Command::new(env::var_os("RUSTC").unwrap())
        .arg("-vV")
        .output()
        .expect("rustc says its version");
    add("rustc", &compiler.stdout);
    for name in [
        "TARGET",
        "PROFILE",
        "OPT_LEVEL",
        "DEBUG",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_CFG_TARGET_FEATURE",
    ] {
        add(name, env::var(name).unwrap_or_default().as_bytes());
    }
    let shared = shared.finalize();

    // Each crate once: the five share most of what they depend on.
    let mut code: BTreeMap<String, [u8; 32]> = BTreeMap::new();
    for stage in ANSWER {
        let mut all = BTreeSet::new();
        closure(&root, stage, &mut all);
        let mut h = Sha256::new();
        h.update(shared);
        for krate in &all {
            let hash = code.entry(krate.clone()).or_insert_with(|| {
                let dir = root.join(krate);
                println!("cargo::rerun-if-changed={}", dir.display());
                let mut paths = Vec::new();
                files(&dir, &mut paths);
                let mut h = Sha256::new();
                for path in paths {
                    let name = path.strip_prefix(&dir).unwrap().to_string_lossy();
                    assert!(
                        name != "build.rs",
                        "{krate} has a build script, and the stages' cache keys do not know what it reads: see build.rs in rm2k-snes-convert"
                    );
                    if name.ends_with(".rs") {
                        only_its_own_files(&dir, &path);
                    }
                    let bytes = read(&path);
                    h.update((name.len() as u64).to_le_bytes());
                    h.update(name.as_bytes());
                    h.update((bytes.len() as u64).to_le_bytes());
                    h.update(&bytes);
                }
                h.finalize().into()
            });
            h.update((krate.len() as u64).to_le_bytes());
            h.update(krate.as_bytes());
            h.update(hash);
        }
        let name = stage.rsplit('/').next().unwrap().to_uppercase();
        let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        println!("cargo::rustc-env=STAGE_CODE_{name}={hex}");
    }
    for path in own.iter().chain(&watched) {
        println!("cargo::rerun-if-changed={}", path.display());
    }
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={}", src.display());
}
