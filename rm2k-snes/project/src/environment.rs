//! What belongs to the machine and not to the project: where the original
//! game is, the RTP, the SoundFont, the replacements for the MSU-1 tracks,
//! the cache, the test cartridges and where builds are delivered.
//!
//! **It arrives by flags, not by environment variables.** Each executable
//! adds the flags it uses —[`arguments`]—, reads them back into an
//! [`Environment`], and passes on the ones another tool needs as flags
//! —[`Environment::as_flags`]—: the converter, which the builder calls
//! with a command line. Which variable holds which value, and this
//! machine's values, belong to the caller.
//!
//! **A value nobody set is an error, not a default**, except the ones that
//! hang off the project —the cache and the test cartridges, inside its
//! `build`—: a machine default would be one machine's.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use clap::{Arg, ArgMatches};

use crate::archive;
use crate::images;
use crate::own_files::{self, OwnFiles};
use crate::paths::absolute;
use crate::{Error, Project};

/// One machine value: its name, its flag and what it is.
pub struct Flag {
    pub name: &'static str,
    pub flag: &'static str,
    pub help: &'static str,
}

/// Every value that can be set, in the order their flags are passed on.
pub const FLAGS: &[Flag] = &[
    Flag {
        name: "game_dir",
        flag: "--game-dir",
        help: "the original RM2k project, where the PNGs, the MIDIs and the .lmu files come from: a directory, or a .zip of one",
    },
    Flag {
        name: "rtp_dir",
        flag: "--rtp-dir",
        help: "the RTP the game was built with: what the game does not ship is looked up there. A directory, or a .zip of one",
    },
    Flag {
        name: "soundfont",
        flag: "--soundfont",
        help: "the bank the SPC700 samples and the MSU-1 tracks come from",
    },
    Flag {
        name: "replacements",
        flag: "--replacements",
        help: "where to look for a <song>.mp3 —or .ogg, .flac, .wav— that replaces that \
               song's MIDI in the MSU-1 tracks",
    },
    Flag {
        name: "cache",
        flag: "--cache",
        help: "the converter's disk cache. Without this, cache/ inside the project's build",
    },
    Flag {
        name: "test_cartridges",
        flag: "--test-cartridges",
        help: "where the test cartridges are built. Without this, tests/ inside the \
               project's build",
    },
    Flag {
        name: "shared",
        flag: "--shared",
        help: "the folder where what gets built is delivered",
    },
];

fn flag(name: &str) -> &'static Flag {
    FLAGS
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("{name} is not a machine value"))
}

/// The flags of `names`, to add to an executable's command line.
pub fn arguments(names: &[&str]) -> Vec<Arg> {
    names
        .iter()
        .map(|name| {
            let f = flag(name);
            Arg::new(f.name)
                .long(&f.flag[2..])
                .value_name("PATH")
                .help(f.help)
        })
        .collect()
}

/// The values that were set, each made absolute: whoever reads them may run
/// standing in another directory.
#[derive(Debug, Default, Clone)]
pub struct Environment {
    values: BTreeMap<&'static str, PathBuf>,
    /// The values that came as a `.zip`, with its content hash, once
    /// [`Environment::unpack`] put their unpacked copy in `values`.
    archives: BTreeMap<&'static str, (PathBuf, String)>,
    /// The port's own files, once [`Environment::unpack`] put them in front
    /// of the game's.
    own_files: Option<OwnFiles>,
}

/// The values that can be a `.zip`: the ones the resources are read from.
pub const PACKABLE: &[&str] = &["game_dir", "rtp_dir"];

impl Environment {
    /// What came on the command line for `names`.
    pub fn from_matches(matches: &ArgMatches, names: &[&str]) -> Environment {
        let mut environment = Environment::default();
        for name in names {
            if let Some(value) = matches.get_one::<String>(name) {
                environment.set(name, value);
            }
        }
        environment
    }

    /// Sets one value. A name that is not in [`FLAGS`] is a programming
    /// error, not the caller's.
    pub fn set(&mut self, name: &str, value: impl AsRef<Path>) {
        self.values.insert(flag(name).name, absolute(value));
    }

    /// The set values of `names`, as flags, in the order of [`FLAGS`]: to
    /// pass them on to another tool that takes a command line —the
    /// converter, called as a library—.
    pub fn as_flags(&self, names: &[&str]) -> Vec<OsString> {
        let mut out = Vec::new();
        for f in FLAGS {
            if names.contains(&f.name) {
                if let Some(value) = self.values.get(f.name) {
                    out.push(OsString::from(f.flag));
                    out.push(value.clone().into_os_string());
                }
            }
        }
        out
    }

    fn require(&self, name: &str) -> Result<&Path, Error> {
        let f = flag(name);
        let value = self
            .values
            .get(f.name)
            .map(PathBuf::as_path)
            .ok_or_else(|| {
                Error(format!(
                    "missing {}: {}. It belongs to the machine, so it has no default value; \
                 whoever runs this passes it",
                    f.flag, f.help
                ))
            })?;
        // A `.zip` nobody unpacked would be read as a directory with nothing
        // in it, and a lookup that finds nothing in the game falls back to
        // the RTP without a word: that is why it is an error here.
        if PACKABLE.contains(&f.name) && archive::is_zip(value) {
            return Err(Error(format!(
                "{} {} is a .zip, and this tool did not unpack it: \
                 `Environment::unpack` goes right after reading the flags",
                f.flag,
                value.display()
            )));
        }
        Ok(value)
    }

    /// **Turns a `.zip` game or RTP into a directory**: each of
    /// [`PACKABLE`] that is a `.zip` is unpacked into `zip/` in the
    /// project's cache —once per `.zip`, see [`crate::archive`]— and from
    /// here on its value is that directory, in [`Self::as_flags`] too, so
    /// the tools this one runs receive the directory. Every tool that reads
    /// the game or the RTP calls this right after reading its flags, and it
    /// is the only place that knows about the `.zip`: the lookups do not.
    ///
    /// **Takes the game's images from the project's dump**: the game becomes
    /// the directory [`images::game`] builds, its music and sounds with the
    /// dump's images, and the same goes for the tools this one runs.
    ///
    /// **And puts the port's own files in front of the game's**: if the
    /// RM2k folders of `patches/manual/` have files, the game becomes the directory
    /// [`own_files::merged`] builds —the game with ours on top—, and the
    /// same goes for the tools this one runs. A game that already is one,
    /// because whoever ran this tool built it, is kept as it comes.
    pub fn unpack(&mut self, project: &Project) -> Result<(), Error> {
        // Held for the whole process, before anything is unpacked: whoever
        // reads the game reads it below the cache, also a tool that was
        // handed the unpacked directory and unpacks nothing. See
        // `cache::hold`.
        crate::cache::hold(&self.cache(project)?);
        for name in PACKABLE {
            let Some(value) = self.values.get(name).cloned() else {
                continue;
            };
            if !archive::is_zip(&value) {
                continue;
            }
            let hash = archive::content_hash(&value)?;
            let directory = archive::unpacked(&value, &hash, &self.cache(project)?.join("zip"))?;
            self.values.insert(name, directory);
            self.archives.insert(name, (value, hash));
        }
        let Some(game) = self.values.get("game_dir").cloned() else {
            return Ok(());
        };
        if let Some(already) = OwnFiles::read(&game)? {
            self.own_files = Some(already);
            return Ok(());
        }
        // The game with the dump's images in place of its own: see
        // `images`. One that already is one, because whoever ran this tool
        // built it, is kept as it comes; and so is the game of a project
        // without a dump, which has nothing to convert.
        let game = match project.data() {
            Ok(data) if !images::is_built(&game) => {
                let identity = self
                    .archives
                    .get("game_dir")
                    .map(|(_, hash)| hash.clone())
                    .unwrap_or_default();
                let built =
                    images::game(&game, &identity, &data, &self.cache(project)?.join("game"))?;
                self.values.insert("game_dir", built.clone());
                built
            }
            _ => game,
        };
        // A project without `[paths] patches` has no files of its own.
        let Ok(own) = project.own_files() else {
            return Ok(());
        };
        if !own_files::any(&own) {
            return Ok(());
        }
        // A directory the cache made, named by what it holds.
        let identity = game
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let rtp = self.values.get("rtp_dir").cloned();
        let merged = own_files::merged(
            &game,
            &identity,
            &own,
            rtp.as_deref(),
            &self.cache(project)?.join("own-files"),
        )?;
        self.values.insert("game_dir", merged.directory.clone());
        self.own_files = Some(merged);
        Ok(())
    }

    /// Every value that is set, by name, in the order of [`FLAGS`]: after
    /// [`Self::unpack`], the directories they are read from.
    pub fn values(&self) -> Vec<(&'static str, &Path)> {
        FLAGS
            .iter()
            .filter_map(|f| self.values.get(f.name).map(|v| (f.name, v.as_path())))
            .collect()
    }

    /// What the port's own files replaced in the game, if it has any: see
    /// [`Self::unpack`].
    pub fn own_files(&self) -> Option<&OwnFiles> {
        self.own_files.as_ref()
    }

    /// The `.zip` a value came as, and its content hash, if it came as one
    /// and was unpacked.
    pub fn archive(&self, name: &str) -> Option<(&Path, &str)> {
        self.archives
            .get(flag(name).name)
            .map(|(zip, hash)| (zip.as_path(), hash.as_str()))
    }

    pub fn game(&self) -> Result<&Path, Error> {
        self.require("game_dir")
    }

    pub fn rtp(&self) -> Result<&Path, Error> {
        self.require("rtp_dir")
    }

    pub fn soundfont(&self) -> Result<&Path, Error> {
        self.require("soundfont")
    }

    pub fn shared(&self) -> Result<&Path, Error> {
        self.require("shared")
    }

    /// Where the MSU-1 track replacements are looked up, or None: without
    /// replacements each track comes from its MIDI.
    pub fn msu_replacements(&self) -> Option<&Path> {
        self.values.get("replacements").map(PathBuf::as_path)
    }

    /// The converter's disk cache: `--cache`, or `cache/` in the project's
    /// build.
    pub fn cache(&self, project: &Project) -> Result<PathBuf, Error> {
        match self.values.get("cache") {
            Some(p) => Ok(p.clone()),
            None => Ok(project.build().join("cache")),
        }
    }

    /// Where the test cartridges are built: `--test-cartridges`, or `tests/`
    /// in the project's build.
    pub fn test_cartridges(&self, project: &Project) -> Result<PathBuf, Error> {
        match self.values.get("test_cartridges") {
            Some(p) => Ok(p.clone()),
            None => Ok(project.build().join("tests")),
        }
    }

    /// Where the cartridge `name` is built: `release` in the project's
    /// build, the others with the test cartridges, without their `test-`.
    ///
    /// Here and not with the cartridges' builder because the patches'
    /// `--check` asks it too, and the builder's crate links the converter,
    /// which links the patches.
    pub fn cartridge(&self, project: &Project, name: &str) -> Result<PathBuf, Error> {
        if name == RELEASE {
            return Ok(project.build().join(RELEASE));
        }
        Ok(self
            .test_cartridges(project)?
            .join(name.replacen("test-", "", 1)))
    }
}

/// The cartridge that is played: the one that carries the ROM with the
/// game's name, its MSU-1 tracks, and all the cases. The project file has
/// to declare it.
pub const RELEASE: &str = "release";
