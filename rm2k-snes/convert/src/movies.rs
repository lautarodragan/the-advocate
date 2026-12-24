//! The game's movies, for a cartridge: which there are, the size and the
//! rate the project asks them at, and each one the cartridge plays made
//! into what the music's stage puts in the `.msu` and in ROM.
//!
//! **A project that says nothing plays no movie**: `[movie]` is what asks
//! for them, because nothing else can choose the size —a bigger picture is
//! a slower one, and which is worth more depends on the movie—. Without
//! it, `PlayMovie` is skipped as the compiler says, and the game needs no
//! `ffmpeg`.
//!
//! ```toml
//! [movie]
//! width = 224     # whole tiles, and centred: a multiple of 16
//! height = 144    # a multiple of 8
//! fields = 2      # the console's fields a picture lasts: 2 is 30 a second
//! ```
//!
//! What fits is `Layout::new`'s in `rm2k-snes-movies`, and a size that does
//! not stops the build with what to change.

use crate::fail::{Result, Stop};
use rm2k_project::Project;
use rm2k_snes_audio::stage::Movie;
use rm2k_snes_movies::{self as movies, Layout, Settings};
use std::path::{Path, PathBuf};

/// The game's movies, if the project plays them: see the top of the module.
pub struct Movies {
    settings: Settings,
    /// Every one there is, by name in lowercase, sorted: the place in here
    /// is what numbers a movie's track.
    available: Vec<(String, PathBuf)>,
}

impl Movies {
    /// None in a project without `[movie]`. `directories` are where the
    /// game's files are, in the order RPG_RT looks: the game and its RTP.
    pub fn of(project: &Project, directories: &[PathBuf]) -> Result<Option<Movies>> {
        if !project.has(&["movie"]) {
            return Ok(None);
        }
        let setting = |key: &str| -> Result<usize> {
            let value = project.int(&["movie", key])?;
            usize::try_from(value)
                .map_err(|_| Stop::new(format!("[movie] {key} is {value}, and has to be positive")))
        };
        let settings = Settings {
            width: setting("width")?,
            height: setting("height")?,
            fields: setting("fields")?,
        };
        Layout::new(settings).map_err(|why| Stop::new(format!("[movie]: {why}")))?;
        Ok(Some(Movies {
            settings,
            available: movies::available(directories),
        }))
    }

    /// The names a `PlayMovie` can play.
    pub fn names(&self) -> Vec<String> {
        self.available.iter().map(|(n, _)| n.clone()).collect()
    }

    /// The ones the cartridge plays —`playing`, the compiler's
    /// `Indices::movies`, in its order—, each converted: from the disk cache
    /// in `cache` if it was before, and if not with `ffmpeg`, which takes a
    /// while and says so through `say`.
    pub fn converted(
        &self,
        playing: &[String],
        cache: Option<&Path>,
        mut say: impl FnMut(String),
    ) -> Result<Vec<Movie>> {
        let layout = Layout::new(self.settings).map_err(Stop::new)?;
        let mut out = Vec::new();
        for name in playing {
            let place = self
                .available
                .iter()
                .position(|(n, _)| n == name)
                .ok_or_else(|| {
                    Stop::new(format!("the compiler plays a movie nobody has, {name}"))
                })?;
            let source = &self.available[place].1;
            let made = movies::convert(source, &self.settings, cache)
                .map_err(|why| Stop::new(format!("the movie {name}: {why}")))?;
            let track = if made.sound {
                u16::try_from(usize::from(movies::FIRST_TRACK) + place)
                    .map_err(|_| Stop::new("the movies' tracks do not fit in sixteen bits"))?
            } else {
                0
            };
            say(format!(
                "  movie {name}: {} pictures of {}, {:.1} a second, {:.1} s, {:.1} MB in the .msu{}",
                made.pictures,
                self.settings.text(),
                self.settings.rate(),
                made.pictures as f64 / self.settings.rate(),
                made.entry.len() as f64 / 1e6,
                if made.sound {
                    format!(", its sound in track {track}")
                } else {
                    ", without sound".to_string()
                }
            ));
            out.push(Movie {
                name: name.clone(),
                source: source.clone(),
                track,
                frames: movies::sound_frames(made.pictures, &self.settings),
                record: layout.record(made.pictures, track),
                stream: made.entry,
            });
        }
        Ok(out)
    }
}
