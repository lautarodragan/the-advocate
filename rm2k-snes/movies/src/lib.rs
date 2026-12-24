//! A game's movies, for the console: RPG Maker 2000's `PlayMovie` plays a
//! file of `Movie/`, and the console plays it from the MSU-1 —its pictures
//! from the data port, its sound as a track—.
//!
//! * [`layout`] is the arithmetic: how a picture of a size goes up in the
//!   fields it lasts, and whether it fits.
//! * [`pictures`] is one picture: its colours, by Adeleine, and its tiles.
//! * This module makes a movie's whole stream, [`convert`]: `ffmpeg`
//!   decodes the file, takes its pictures **at the console's rate** —one
//!   every so many fields of its 60.0988 a second, whichever the movie was
//!   showing then, so that nothing drifts from the sound: a movie at 29.97
//!   repeats one picture in some twelve seconds— and scales them; each goes
//!   through [`pictures::reduce`]; and they are laid one after another, each
//!   row of tiles behind its number.
//!
//! **`ffmpeg` is a program of the machine, not a library**: the same one the
//! MSU-1 tracks of a game's recordings are decoded with, and the only one
//! that reads whatever a game ships —Cinepak in an AVI, a Windows Media file
//! named `.avi`—. Only a game that converts a movie needs it, and without it
//! [`convert`] says so.
//!
//! ## The stream
//!
//! What goes in the `.msu` for a movie, one entry:
//!
//! ```text
//!     the two tilemaps        4,096 bytes, as they go to VRAM
//!     and for each picture:
//!       for each row of tiles its number, two bytes, high first,
//!                             and its tiles
//!       the palette           its number, and 512 bytes
//! ```
//!
//! **The numbers count every row and palette of the movie from 0**, and are
//! what tells the ROM that what it read is what it asked for: the FX Pak
//! serves the data port from a 16 KB buffer it refills from its card in
//! halves as they are read (`src/msu1.c` of its firmware), and if the card
//! falls behind the console reads what was there 16 KB before without a
//! word. A wrong number sends the player to seek where the next picture
//! starts: see `movie.s` in the runtime.
//!
//! **What a conversion answers is kept in the disk cache**, under the movie's
//! bytes, the size and the rate, `ffmpeg`, and this crate's code and
//! Adeleine's: a movie
//! is minutes of work, and a megabyte a second of answer.

pub mod layout;
pub mod pictures;

pub use layout::{Layout, Settings};

use rm2k_project::cache;
use sha2::{Digest, Sha256};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The MSU-1 track of the game's first movie; the others' follow, in the
/// order of their names. Far past the songs', which count from 1 —a game's
/// `Music/`, and then each song's other tempos and balances—, so that a new
/// song moves no movie's track and a new movie no song's: whoever numbers the
/// songs refuses one that gets here.
pub const FIRST_TRACK: u16 = 1000;

/// The extensions RPG_RT plays a movie from.
pub const EXTENSIONS: [&str; 3] = ["avi", "mpg", "mpeg"];

/// The disk cache's category.
const CATEGORY: &str = "movies";

/// The scaler `ffmpeg` brings a picture to the console's size with.
const SCALER: &str = "lanczos";

/// A movie made into its stream.
pub struct Converted {
    /// The entry of the `.msu`: see the top of the module.
    pub entry: Vec<u8>,
    pub pictures: usize,
    /// Whether the file has sound: one without gets no track.
    pub sound: bool,
}

/// The samples at 44.1 kHz the sound of `pictures` pictures lasts: the
/// track ends with the last picture.
pub fn sound_frames(pictures: usize, settings: &Settings) -> usize {
    (pictures as f64 / settings.rate() * 44100.0).round() as usize
}

/// The movies below `directories`, each `Movie/` folder of them —whatever
/// its case—: their names in lowercase, sorted, and where each is. A name
/// found twice is the first directory's.
pub fn available(directories: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut found: std::collections::BTreeMap<String, PathBuf> = Default::default();
    let listed = |dir: &Path| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        out.sort();
        out
    };
    let lower = |p: &Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    };
    for directory in directories {
        for folder in listed(directory) {
            if !folder.is_dir() || lower(&folder) != "movie" {
                continue;
            }
            for file in listed(&folder) {
                let name = lower(&file);
                let Some((stem, extension)) = name.rsplit_once('.') else {
                    continue;
                };
                if file.is_file() && EXTENSIONS.contains(&extension) {
                    found.entry(stem.to_string()).or_insert(file);
                }
            }
        }
    }
    found.into_iter().collect()
}

/// Where a program is on the PATH.
fn which(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(program))
        .find(|p| p.is_file())
}

/// What `ffmpeg` is, for the key: its binary and what it says its version
/// is —the decoders live in libraries the binary does not contain—. Only
/// standard output: see `program_fingerprint` in `rm2k-snes-audio`'s
/// `tracks.rs`, which this is the twin of.
fn ffmpeg_fingerprint() -> Result<String, String> {
    let path = which("ffmpeg").ok_or(
        "ffmpeg is missing, and the game's movies are decoded with it: on Arch, pacman -S ffmpeg",
    )?;
    let mut h = Sha256::new();
    h.update(std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
    let out = Command::new("ffmpeg")
        .arg("-version")
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    h.update(&out.stdout);
    Ok(cache::hex(&h.finalize()))
}

fn key(movie: &Path, settings: &Settings) -> Result<String, String> {
    // The code the stream comes out of, this crate's and Adeleine's: see
    // `build.rs`.
    let mut parts = vec![env!("MOVIES_CODE").as_bytes().to_vec()];
    parts.push(ffmpeg_fingerprint()?.into_bytes());
    parts.push(settings.text().into_bytes());
    parts.push(std::fs::read(movie).map_err(|e| format!("{}: {e}", movie.display()))?);
    Ok(cache::key(&parts))
}

/// The pictures of a stream of `length` bytes, or None if it is not one of
/// `layout`'s.
fn pictures_in(length: usize, layout: &Layout) -> Option<usize> {
    let body = length.checked_sub(layout.tilemaps().len())?;
    body.is_multiple_of(layout.picture_bytes())
        .then(|| body / layout.picture_bytes())
}

/// `movie` as the stream the ROM plays, at `settings`: from the disk cache
/// in `cache_dir` if this was converted before, with `ffmpeg` if not.
pub fn convert(
    movie: &Path,
    settings: &Settings,
    cache_dir: Option<&Path>,
) -> Result<Converted, String> {
    let layout = Layout::new(*settings)?;
    let key = key(movie, settings)?;
    // What the cache keeps: whether it has sound, a byte, and the stream.
    if let Some(mut entry) = cache_dir.and_then(|dir| cache::load(dir, CATEGORY, &key)) {
        if let (Some(pictures), Some(&sound)) = (
            entry
                .len()
                .checked_sub(1)
                .and_then(|n| pictures_in(n, &layout)),
            entry.first().filter(|&&s| s <= 1),
        ) {
            entry.remove(0);
            return Ok(Converted {
                entry,
                pictures,
                sound: sound == 1,
            });
        }
    }
    let converted = decode(movie, &layout)?;
    if let Some(dir) = cache_dir {
        let mut kept = vec![u8::from(converted.sound)];
        kept.extend(&converted.entry);
        cache::store(dir, CATEGORY, &key, &kept);
    }
    Ok(converted)
}

/// The conversion itself: see the top of the module.
fn decode(movie: &Path, layout: &Layout) -> Result<Converted, String> {
    let Settings { width, height, .. } = layout.settings;
    let filters = format!(
        "fps={:.6},scale={width}:{height}:flags={SCALER}",
        layout.settings.rate()
    );
    let mut ffmpeg = Command::new("ffmpeg")
        .args(["-nostdin", "-loglevel", "error", "-i"])
        .arg(movie)
        .args([
            "-an", "-vf", &filters, "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let mut pipe = ffmpeg.stdout.take().expect("its output is piped");
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    let picture = width * height * 3;
    let mut entry = layout.tilemaps();
    let mut number = 0u16;
    let mut pictures = 0;
    loop {
        // A block of pictures at a time, a share of it to each thread.
        let mut block = Vec::new();
        for _ in 0..workers * 8 {
            let mut one = vec![0u8; picture];
            if pipe.read_exact(&mut one).is_err() {
                break;
            }
            block.push(one);
        }
        if block.is_empty() {
            break;
        }
        let share = block.len().div_ceil(workers);
        let reduced: Vec<Vec<u8>> = std::thread::scope(|s| {
            let jobs: Vec<_> = block
                .chunks(share)
                .map(|c| {
                    s.spawn(move || {
                        c.iter()
                            .map(|p| pictures::reduce(p, layout))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            jobs.into_iter()
                .flat_map(|j| j.join().expect("a picture's thread"))
                .collect()
        });
        for one in reduced {
            let (tiles, palette) = one.split_at(one.len() - layout::PALETTE);
            for piece in tiles.chunks_exact(layout.row_bytes()).chain([palette]) {
                entry.extend(number.to_be_bytes());
                entry.extend(piece);
                number = number.wrapping_add(1);
            }
            pictures += 1;
        }
    }
    let status = ffmpeg.wait().map_err(|e| format!("ffmpeg: {e}"))?;
    if !status.success() {
        return Err(format!(
            "ffmpeg could not decode {}: {status}",
            movie.display()
        ));
    }
    if pictures == 0 {
        return Err(format!("{} has no pictures", movie.display()));
    }
    if pictures > usize::from(u16::MAX) {
        return Err(format!(
            "{} is {pictures} pictures at {:.1} a second, and the ROM counts them in sixteen bits",
            movie.display(),
            layout.settings.rate()
        ));
    }
    Ok(Converted {
        entry,
        pictures,
        sound: has_sound(movie)?,
    })
}

/// Whether `ffmpeg` finds sound in `movie`: it is asked to decode a moment
/// of its first audio stream, and refuses when there is none.
fn has_sound(movie: &Path) -> Result<bool, String> {
    Command::new("ffmpeg")
        .args(["-nostdin", "-loglevel", "quiet", "-i"])
        .arg(movie)
        .args(["-map", "0:a:0", "-t", "0.1", "-f", "null", "-"])
        .status()
        .map(|s| s.success())
        .map_err(|e| format!("ffmpeg: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rm2k-snes-movies-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A second and a half of `ffmpeg`'s own test pattern, made here: these
    /// tests need `ffmpeg` on the PATH, and fail without it.
    fn a_movie(dir: &Path) -> PathBuf {
        let movie = dir.join("clip.avi");
        let made = Command::new("ffmpeg")
            .args(["-nostdin", "-loglevel", "error", "-f", "lavfi", "-i"])
            .arg("testsrc=size=320x240:rate=30:duration=1.5")
            .args(["-c:v", "mpeg4", "-q:v", "3"])
            .arg(&movie)
            .status()
            .expect("these tests make their movie with ffmpeg, which has to be on the PATH");
        assert!(made.success());
        movie
    }

    const SETTINGS: Settings = Settings {
        width: 64,
        height: 48,
        fields: 2,
    };

    /// A movie comes out as its tilemaps and its pictures at the console's
    /// rate, each row and palette behind its number; and the second time,
    /// from the cache, the same bytes.
    #[test]
    fn a_movie_is_its_tilemaps_and_its_numbered_pictures() {
        let dir = scratch("stream");
        let movie = a_movie(&dir);
        let cache_dir = dir.join("cache");
        let layout = Layout::new(SETTINGS).unwrap();
        let first = convert(&movie, &SETTINGS, Some(&cache_dir)).unwrap();
        // A second and a half at 30.05 a second.
        assert!((44..=46).contains(&first.pictures), "{}", first.pictures);
        assert_eq!(
            pictures_in(first.entry.len(), &layout),
            Some(first.pictures)
        );
        // The test pattern comes without sound.
        assert!(!first.sound);
        assert_eq!(first.entry[..4096], layout.tilemaps()[..]);
        let mut at = 4096;
        let mut number = 0u16;
        for _ in 0..first.pictures {
            for row in 0..layout.numbers() {
                assert_eq!(first.entry[at..at + 2], number.to_be_bytes());
                number += 1;
                at += 2 + if row < layout.rows {
                    layout.row_bytes()
                } else {
                    layout::PALETTE
                };
            }
        }
        assert_eq!(at, first.entry.len());
        // The test pattern is not black.
        assert!(first.entry[4096 + 2..4096 + 2 + layout.row_bytes()]
            .iter()
            .any(|&b| b != 0));
        // From the cache: the movie can go, and the answer is the same.
        let stored = std::fs::read_dir(cache_dir.join(CATEGORY)).unwrap().count();
        assert_eq!(stored, 1);
        let again = convert(&movie, &SETTINGS, Some(&cache_dir)).unwrap();
        assert_eq!(again.entry, first.entry);
        assert_eq!((again.pictures, again.sound), (first.pictures, false));
        assert_eq!(
            std::fs::read_dir(cache_dir.join(CATEGORY)).unwrap().count(),
            1
        );
        // Another size is another answer.
        let other = Settings {
            width: 32,
            ..SETTINGS
        };
        assert_ne!(
            key(&movie, &other).unwrap(),
            key(&movie, &SETTINGS).unwrap()
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_movie_with_sound_says_so() {
        let dir = scratch("sound");
        let movie = dir.join("clip.avi");
        let made = Command::new("ffmpeg")
            .args(["-nostdin", "-loglevel", "error", "-f", "lavfi", "-i"])
            .arg("testsrc=size=64x48:rate=30:duration=0.5")
            .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=0.5"])
            .args(["-c:v", "mpeg4", "-c:a", "pcm_s16le"])
            .arg(&movie)
            .status()
            .expect("these tests make their movie with ffmpeg, which has to be on the PATH");
        assert!(made.success());
        assert!(convert(&movie, &SETTINGS, None).unwrap().sound);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_is_no_movie_is_refused_by_name() {
        let dir = scratch("refused");
        let movie = dir.join("broken.avi");
        std::fs::write(&movie, b"not a movie").unwrap();
        let Err(why) = convert(&movie, &SETTINGS, None) else {
            panic!("it converted")
        };
        assert!(why.contains("broken.avi"), "{why}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_movies_are_the_files_of_a_movie_folder() {
        let dir = scratch("available");
        for (folder, file) in [
            ("game/Movie", "Opening.AVI"),
            ("game/Movie", "notes.txt"),
            ("game/Music", "song.avi"),
            ("rtp/movie", "opening.avi"),
            ("rtp/movie", "credits.mpg"),
        ] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
            std::fs::write(dir.join(folder).join(file), b"x").unwrap();
        }
        let found = available(&[dir.join("game"), dir.join("rtp"), dir.join("nowhere")]);
        assert_eq!(
            found,
            [
                ("credits".to_string(), dir.join("rtp/movie/credits.mpg")),
                ("opening".to_string(), dir.join("game/Movie/Opening.AVI")),
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Two pictures a field apart in the track: 1,468 samples and a bit.
    #[test]
    fn the_sound_lasts_what_the_pictures_do() {
        assert_eq!(sound_frames(0, &SETTINGS), 0);
        assert_eq!(sound_frames(3005, &SETTINGS), 4_410_087);
    }
}
