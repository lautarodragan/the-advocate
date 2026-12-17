//! Which tempos a song's MSU-1 tracks play at, and which track each tempo
//! gets.
//!
//! The MSU-1 plays a track at 44.1 kHz and at no other rate, so a tempo is a
//! track of its own: a song has one at **every** tempo the game asks for.
//! The ROM picks with the rows of [`rows`]: see `msu_track_pick` in the
//! runtime's `bgm_level.s`.
//!
//! **What the game asks for is the whole game's**, not the cartridge's, for
//! the same reason the numbers are: see `Game::track_numbers`.

use crate::fail::{Bad, Result};
use rm2k_snes_bytecode::level::{tempo_step, TEMPOS};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A song with more tracks than this is warned about: each is the whole song
/// once more on the card. There is no limit (taro's, 2026-12-17).
pub const MANY: usize = 3;

/// {song, in lowercase: the tempos it is asked for at}. The tempos are the
/// ROM's, inside [`TEMPOS`].
pub type Asks = BTreeMap<String, BTreeSet<i64>>;

/// Notes that something asks for `song` at `tempo`.
pub fn ask(asks: &mut Asks, song: &str, tempo: i64) {
    let tempo = tempo.clamp(*TEMPOS.start(), *TEMPOS.end());
    asks.entry(song.to_lowercase()).or_default().insert(tempo);
}

/// One of a song's tracks: the N of its `<rom>-N.pcm`, and the tempo it
/// plays at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub tempo: i64,
    pub number: u16,
}

/// The one of `tempos`, which go in order, nearest to `tempo`: the slower
/// with a tie.
pub fn nearest(tempos: &[i64], tempo: i64) -> i64 {
    *tempos
        .iter()
        .min_by_key(|&&t| (t - tempo).abs())
        .expect("a song has at least one track")
}

/// Each song's tracks, in order of tempo, from the number each one has
/// —`Game::track_numbers`— and what the game asks for.
///
/// **The track nearest to 100 keeps the song's number**, and the others go
/// after every song's, in the order of those: a song asked for at one tempo
/// alone, whichever it is, has one file under the number it always had, and
/// another tempo in the game moves no song's. These go past the byte the
/// first ones have to fit in, because the ROM reads them from [`rows`].
pub fn tracks(numbers: &BTreeMap<String, u8>, asks: &Asks) -> BTreeMap<String, Vec<Track>> {
    let mut order: Vec<(&String, u8)> = numbers.iter().map(|(s, &n)| (s, n)).collect();
    order.sort_by_key(|&(_, n)| n);
    let mut next = order.last().map_or(0, |&(_, n)| n as u16) + 1;
    let mut out = BTreeMap::new();
    for (song, number) in order {
        // A song nothing asks for —only its package names it— is at 100.
        let tempos: Vec<i64> = match asks.get(song) {
            Some(asked) if !asked.is_empty() => asked.iter().copied().collect(),
            _ => vec![100],
        };
        let first = nearest(&tempos, 100);
        let of_the_song = tempos
            .into_iter()
            .map(|tempo| {
                if tempo == first {
                    return Track {
                        tempo,
                        number: number as u16,
                    };
                }
                next += 1;
                Track {
                    tempo,
                    number: next - 1,
                }
            })
            .collect();
        out.insert(song.clone(), of_the_song);
    }
    out
}

/// What the ROM picks a track with, for a song that has several: each one's
/// first step —`Level::step`— that is no longer its own, and its number, in
/// order. The last one takes every step left. The midpoint goes to the
/// slower, as in [`nearest`].
///
/// A tempo the game asks for has its own track. The ones in between go to
/// the nearest for the one thing that can bring another: a saved game, whose
/// level travels in it, made with a build whose game asked for other tempos.
pub fn rows(tracks: &[Track]) -> Vec<(u16, u16)> {
    tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let limit = tracks
                .get(i + 1)
                .map_or(0xFFFF, |next| tempo_step((t.tempo + next.tempo) / 2 + 1));
            (limit, t.number)
        })
        .collect()
}

/// What `advocate build` says of the tracks next to `rom`, once they are
/// there: a warning per song with more than [`MANY`], and the cartridge's
/// total. Empty if every song has one.
pub fn report(rom: &Path) -> Result<Vec<String>> {
    let path = rom.with_file_name("music.json");
    let text = std::fs::read_to_string(&path).map_err(|e| io(&path, e))?;
    let json: Value = serde_json::from_str(&text).map_err(|e| io(&path, e.into()))?;
    let base = rom.with_extension("").to_string_lossy().into_owned();
    let (mut lines, mut songs, mut versions, mut bytes) = (Vec::new(), 0, 0, 0);
    for song in json["songs"].as_array().into_iter().flatten() {
        let tracks = song["tracks"].as_array().map_or(&[][..], |t| t);
        if tracks.len() < 2 {
            continue;
        }
        // The song's own number is the one it would have with a single
        // track; the others are what the tempos add.
        let mut added = 0;
        for t in tracks.iter().filter(|t| t["track"] != song["track"]) {
            let track = std::path::PathBuf::from(format!("{base}-{}.pcm", t["track"]));
            added += std::fs::metadata(&track).map_err(|e| io(&track, e))?.len();
        }
        songs += 1;
        versions += tracks.len() - 1;
        bytes += added;
        if tracks.len() > MANY {
            let tempos: Vec<String> = tracks.iter().map(|t| t["tempo"].to_string()).collect();
            lines.push(format!(
                "  WARNING, many-tempos: {} has {} MSU-1 tracks, one per tempo the game asks for it at \
                 ({}): the other {} add {}",
                song["name"].as_str().unwrap_or_default(),
                tracks.len(),
                tempos.join(", "),
                tracks.len() - 1,
                megabytes(added)
            ));
        }
    }
    if songs > 0 {
        lines.push(format!(
            "  MSU-1 tracks at other tempos: {versions} more, of {songs} song(s), {}",
            megabytes(bytes)
        ));
    }
    Ok(lines)
}

fn io(path: &Path, e: std::io::Error) -> Bad {
    Bad::new(format!("{}: {e}", path.display()))
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tempo_asked_for_has_a_track_and_100_only_if_asked() {
        let numbers = [("ramp", 1), ("title", 2), ("unasked", 3)]
            .map(|(s, n)| (s.to_string(), n))
            .into();
        let mut asks = Asks::new();
        ask(&mut asks, "title", 130);
        for tempo in (60..=150).step_by(10) {
            ask(&mut asks, "ramp", tempo);
        }
        let tempos = |song: &str| -> Vec<i64> {
            tracks(&numbers, &asks)[song]
                .iter()
                .map(|t| t.tempo)
                .collect()
        };
        assert_eq!(tempos("ramp"), (60..=150).step_by(10).collect::<Vec<_>>());
        assert_eq!(tempos("title"), [130]);
        assert_eq!(tempos("unasked"), [100]);
    }

    #[test]
    fn a_tempo_past_the_editors_is_asked_for_as_the_rom_plays_it() {
        let mut asks = Asks::new();
        ask(&mut asks, "Song", 20);
        ask(&mut asks, "SONG", 50);
        ask(&mut asks, "song", 400);
        assert_eq!(asks["song"], [50, 150].into());
    }

    #[test]
    fn a_song_with_many_tracks_is_warned_about_with_what_they_add() {
        let dir = std::env::temp_dir().join(format!("many-tempos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tracks = |of: &[(i64, u32)]| -> Value {
            of.iter()
                .map(|(tempo, track)| serde_json::json!({"tempo": tempo, "track": track}))
                .collect()
        };
        let json = serde_json::json!({"songs": [
            {"name": "One", "track": 1, "tracks": tracks(&[(130, 1)])},
            {"name": "Three", "track": 2, "tracks": tracks(&[(50, 5), (100, 2), (150, 6)])},
            {"name": "Four", "track": 3,
             "tracks": tracks(&[(60, 7), (70, 8), (80, 9), (90, 3)])},
            {"name": "None", "track": null, "tracks": []},
        ]});
        std::fs::write(dir.join("music.json"), json.to_string()).unwrap();
        for track in [1, 2, 3, 5, 6, 7, 8, 9] {
            std::fs::write(dir.join(format!("g-{track}.pcm")), vec![0; 1_000_000]).unwrap();
        }
        let lines = report(&dir.join("g.sfc")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            lines,
            [
                "  WARNING, many-tempos: Four has 4 MSU-1 tracks, one per tempo the game asks \
                 for it at (60, 70, 80, 90): the other 3 add 3.0 MB",
                "  MSU-1 tracks at other tempos: 5 more, of 2 song(s), 5.0 MB",
            ]
        );
    }

    #[test]
    fn the_nearest_to_100_keeps_the_songs_number() {
        let numbers = [("a", 1), ("b", 2), ("c", 3)]
            .map(|(s, n)| (s.to_string(), n))
            .into();
        let mut asks = Asks::new();
        for (song, tempo) in [
            ("a", 130),
            ("b", 150),
            ("b", 90),
            ("b", 50),
            ("c", 100),
            ("c", 80),
        ] {
            ask(&mut asks, song, tempo);
        }
        let of = |tempo, number| Track { tempo, number };
        let tracks = tracks(&numbers, &asks);
        assert_eq!(tracks["a"], [of(130, 1)]);
        assert_eq!(tracks["b"], [of(50, 4), of(90, 2), of(150, 5)]);
        assert_eq!(tracks["c"], [of(80, 6), of(100, 3)]);
    }

    /// What the ROM does with the rows is what [`nearest`] says, at every
    /// tempo there is.
    #[test]
    fn the_rows_give_every_tempo_its_nearest_track() {
        for set in [vec![100], vec![50, 150], vec![80, 110, 140], vec![99, 100]] {
            let tracks: Vec<Track> = set
                .iter()
                .map(|&tempo| Track {
                    tempo,
                    number: tempo as u16,
                })
                .collect();
            let rows = rows(&tracks);
            for tempo in TEMPOS {
                let step = tempo_step(tempo);
                let picked = rows.iter().find(|&&(limit, _)| step < limit).unwrap().1;
                assert_eq!(picked as i64, nearest(&set, tempo), "{tempo} of {set:?}");
            }
        }
    }
}
