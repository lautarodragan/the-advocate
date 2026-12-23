//! Which tempos and balances a song's MSU-1 tracks play at, and which track
//! each one gets.
//!
//! The MSU-1 plays a track at 44.1 kHz and at no other rate, and it has one
//! volume for the two sides. So a tempo is a track of its own, and a balance
//! too: a song has one at **every** pair the game asks for. The ROM picks
//! with the rows of [`rows`]: see `msu_track_pick` in the runtime's
//! `bgm_level.s`. Until 2026-12-19 the balance was not asked, and every track
//! played centred.
//!
//! **What the game asks for is the whole game's**, not the cartridge's, for
//! the same reason the numbers are: see `Game::track_numbers`.

use crate::fail::{Bad, Result};
use crate::tracks::At;
use rm2k_snes_bytecode::level::{tempo_step, TEMPOS};
use serde::Deserialize as _;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A song with more tracks than this is warned about: each is the whole song
/// once more on the card. There is no limit (taro's, 2026-12-17).
pub const MANY: usize = 3;

/// {song, in lowercase: what it is asked for at}. The tempos are the ROM's,
/// inside [`TEMPOS`].
pub type Asks = BTreeMap<String, BTreeSet<At>>;

/// Notes that something asks for `song` at `tempo` and `balance`.
pub fn ask(asks: &mut Asks, song: &str, tempo: i64, balance: i64) {
    let at = At {
        balance: balance.clamp(0, 100),
        tempo: tempo.clamp(*TEMPOS.start(), *TEMPOS.end()),
    };
    asks.entry(song.to_lowercase()).or_default().insert(at);
}

/// One of a song's tracks: the N of its `<rom>-N.pcm`, and what it plays at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub at: At,
    pub number: u16,
}

/// The one of `ats`, which go in order, nearest to `at`: by the balance
/// first, and the lower one with a tie.
pub fn nearest(ats: &[At], at: At) -> At {
    *ats.iter()
        .min_by_key(|a| {
            let balance = (a.balance - at.balance).abs();
            (balance, a.balance, (a.tempo - at.tempo).abs())
        })
        .expect("a song has at least one track")
}

/// Each song's tracks, in order, from the number each one has
/// —`Game::track_numbers`— and what the game asks for.
///
/// **The track nearest to the song as written keeps its number**, and the
/// others go after every song's, in the order of those: a song asked for one
/// way alone, whichever it is, has one file under the number it always had,
/// and another tempo in the game moves no song's. These go past the byte the
/// first ones have to fit in, because the ROM reads them from [`rows`].
pub fn tracks(numbers: &BTreeMap<String, u8>, asks: &Asks) -> BTreeMap<String, Vec<Track>> {
    let mut order: Vec<(&String, u8)> = numbers.iter().map(|(s, &n)| (s, n)).collect();
    order.sort_by_key(|&(_, n)| n);
    let mut next = order.last().map_or(0, |&(_, n)| n as u16) + 1;
    let mut out = BTreeMap::new();
    for (song, number) in order {
        // A song nothing asks for —only its package names it— is as written.
        let ats: Vec<At> = match asks.get(song) {
            Some(asked) if !asked.is_empty() => asked.iter().copied().collect(),
            _ => vec![At::WRITTEN],
        };
        let first = nearest(&ats, At::WRITTEN);
        let of_the_song = ats
            .into_iter()
            .map(|at| {
                if at == first {
                    return Track {
                        at,
                        number: number as u16,
                    };
                }
                next += 1;
                Track {
                    at,
                    number: next - 1,
                }
            })
            .collect();
        out.insert(song.clone(), of_the_song);
    }
    out
}

/// What the ROM picks a track with: the first balance and the first step
/// —`Level::step`— that are no longer this track's, and its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub balance: u8,
    pub step: u16,
    pub number: u16,
}

/// The rows of a song that has several tracks, in order: the first one whose
/// two limits are past the level is the level's. The last balance and, in
/// each, the last tempo take all that is left. The midpoints go to the lower,
/// as in [`nearest`].
///
/// What the game asks for has its own track. What is in between goes to the
/// nearest for the one thing that can bring another: a saved game, whose
/// level travels in it, made with a build whose game asked for others.
pub fn rows(tracks: &[Track]) -> Vec<Row> {
    tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let balance = t.at.balance;
            Row {
                balance: tracks
                    .iter()
                    .map(|next| next.at.balance)
                    .find(|&next| next > balance)
                    .map_or(0xFF, |next| ((balance + next) / 2 + 1) as u8),
                step: tracks
                    .get(i + 1)
                    .filter(|next| next.at.balance == balance)
                    .map_or(0xFFFF, |next| {
                        tempo_step((t.at.tempo + next.at.tempo) / 2 + 1)
                    }),
                number: t.number,
            }
        })
        .collect()
}

/// What `[music] balance_starts_over` says, against what the game asks for:
/// the songs, in lowercase, that another balance starts over, and a warning
/// for each that nothing asks for at two, which is as if it were not named.
///
/// It is the whole game's, as [`Asks`]: a song this cartridge does not carry
/// is fine. One the game never plays is a mistake in the list.
pub fn starts_over(named: &[String], asks: &Asks) -> Result<(BTreeSet<String>, Vec<String>)> {
    let (mut songs, mut warnings) = (BTreeSet::new(), Vec::new());
    for name in named {
        let song = name.to_lowercase();
        let Some(ats) = asks.get(&song) else {
            return Err(Bad::new(format!(
                "[music] balance_starts_over: nothing in the game plays a song {name:?}"
            )));
        };
        if sides(ats) < 2 {
            let balance = ats.first().map_or(At::WRITTEN.balance, |at| at.balance);
            warnings.push(format!(
                "  [music] balance_starts_over: WARNING, {name:?} is only asked for at balance \
                 {balance}: it never starts over for another"
            ));
        } else {
            songs.insert(song);
        }
    }
    Ok((songs, warnings))
}

/// How many balances there are among `ats`.
fn sides<'a>(ats: impl IntoIterator<Item = &'a At>) -> usize {
    ats.into_iter()
        .map(|at| at.balance)
        .collect::<BTreeSet<_>>()
        .len()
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
        // track; the others are what the tempos and the balances add.
        let mut added = 0;
        for t in tracks.iter().filter(|t| t["track"] != song["track"]) {
            let track = std::path::PathBuf::from(format!("{base}-{}.pcm", t["track"]));
            added += std::fs::metadata(&track).map_err(|e| io(&track, e))?.len();
        }
        songs += 1;
        versions += tracks.len() - 1;
        bytes += added;
        if tracks.len() > MANY {
            let ats: Vec<String> = tracks
                .iter()
                .filter_map(|t| At::deserialize(t).ok())
                .map(|at| at.to_string())
                .collect();
            lines.push(format!(
                "  WARNING, many-tempos: {} has {} MSU-1 tracks, one per tempo and balance the game \
                 asks for it at ({}): the other {} add {}",
                song["name"].as_str().unwrap_or_default(),
                tracks.len(),
                ats.join(", "),
                tracks.len() - 1,
                megabytes(added)
            ));
        }
    }
    if songs > 0 {
        lines.push(format!(
            "  MSU-1 tracks at other tempos and balances: {versions} more, of {songs} song(s), {}",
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

    fn at(tempo: i64, balance: i64) -> At {
        At { balance, tempo }
    }

    #[test]
    fn every_tempo_asked_for_has_a_track_and_100_only_if_asked() {
        let numbers = [("ramp", 1), ("title", 2), ("unasked", 3)]
            .map(|(s, n)| (s.to_string(), n))
            .into();
        let mut asks = Asks::new();
        ask(&mut asks, "title", 130, 50);
        for tempo in (60..=150).step_by(10) {
            ask(&mut asks, "ramp", tempo, 40);
        }
        let ats = |song: &str| -> Vec<At> {
            tracks(&numbers, &asks)[song].iter().map(|t| t.at).collect()
        };
        let ramp: Vec<At> = (60..=150).step_by(10).map(|t| at(t, 40)).collect();
        assert_eq!(ats("ramp"), ramp);
        assert_eq!(ats("title"), [at(130, 50)]);
        assert_eq!(ats("unasked"), [at(100, 50)]);
    }

    #[test]
    fn what_is_past_the_editors_is_asked_for_as_the_rom_plays_it() {
        let mut asks = Asks::new();
        ask(&mut asks, "Song", 20, 50);
        ask(&mut asks, "SONG", 50, 50);
        ask(&mut asks, "song", 400, 120);
        assert_eq!(asks["song"], [at(50, 50), at(150, 100)].into());
    }

    #[test]
    fn a_song_starts_over_if_the_game_plays_it_at_two_balances() {
        let mut asks = Asks::new();
        for (song, tempo, balance) in [("TV", 90, 10), ("TV", 100, 50), ("One", 90, 50)] {
            ask(&mut asks, song, tempo, balance);
        }
        ask(&mut asks, "one", 100, 50);
        let of = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
            starts_over(&names, &asks)
        };
        assert_eq!(of(&[]).unwrap(), (BTreeSet::new(), vec![]));
        assert_eq!(of(&["tV"]).unwrap(), (["tv".to_string()].into(), vec![]));
        let (songs, warnings) = of(&["One"]).unwrap();
        assert!(songs.is_empty());
        assert!(
            warnings[0].contains("\"One\" is only asked for at balance 50"),
            "{warnings:?}"
        );
        let said = of(&["TV", "Radio"]).unwrap_err().to_string();
        assert!(
            said.contains("balance_starts_over") && said.contains("\"Radio\""),
            "{said}"
        );
    }

    #[test]
    fn a_song_with_many_tracks_is_warned_about_with_what_they_add() {
        let dir = std::env::temp_dir().join(format!("many-tempos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tracks = |of: &[(i64, i64, u32)]| -> Value {
            of.iter()
                .map(|(tempo, balance, track)| {
                    serde_json::json!({"tempo": tempo, "balance": balance, "track": track})
                })
                .collect()
        };
        let json = serde_json::json!({"songs": [
            {"name": "One", "track": 1, "tracks": tracks(&[(130, 50, 1)])},
            {"name": "Three", "track": 2,
             "tracks": tracks(&[(50, 50, 5), (100, 50, 2), (150, 50, 6)])},
            {"name": "Four", "track": 3,
             "tracks": tracks(&[(60, 10, 7), (70, 10, 8), (80, 50, 9), (90, 50, 3)])},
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
                "  WARNING, many-tempos: Four has 4 MSU-1 tracks, one per tempo and balance the \
                 game asks for it at (60 at balance 10, 70 at balance 10, 80, 90): the other 3 \
                 add 3.0 MB",
                "  MSU-1 tracks at other tempos and balances: 5 more, of 2 song(s), 5.0 MB",
            ]
        );
    }

    #[test]
    fn the_nearest_to_as_written_keeps_the_songs_number() {
        let numbers = [("a", 1), ("b", 2), ("c", 3), ("tv", 4)]
            .map(|(s, n)| (s.to_string(), n))
            .into();
        let mut asks = Asks::new();
        for (song, tempo, balance) in [
            ("a", 130, 50),
            ("b", 150, 50),
            ("b", 90, 50),
            ("b", 50, 50),
            ("c", 100, 50),
            ("c", 80, 50),
            ("tv", 90, 10),
            ("tv", 100, 10),
            ("tv", 110, 50),
        ] {
            ask(&mut asks, song, tempo, balance);
        }
        let of = |tempo, balance, number| Track {
            at: at(tempo, balance),
            number,
        };
        let tracks = tracks(&numbers, &asks);
        assert_eq!(tracks["a"], [of(130, 50, 1)]);
        assert_eq!(tracks["b"], [of(50, 50, 5), of(90, 50, 2), of(150, 50, 6)]);
        assert_eq!(tracks["c"], [of(80, 50, 7), of(100, 50, 3)]);
        // Centred, though the one at a side is at 100.
        assert_eq!(
            tracks["tv"],
            [of(90, 10, 8), of(100, 10, 9), of(110, 50, 4)]
        );
    }

    /// What the ROM does with the rows is what [`nearest`] says, at every
    /// tempo and balance there is.
    #[test]
    fn the_rows_give_every_level_its_nearest_track() {
        for set in [
            vec![at(100, 50)],
            vec![at(50, 50), at(150, 50)],
            vec![at(80, 50), at(110, 50), at(140, 50)],
            vec![at(99, 50), at(100, 50)],
            vec![at(90, 10), at(100, 10), at(100, 50)],
            vec![
                at(100, 0),
                at(60, 49),
                at(120, 50),
                at(130, 50),
                at(70, 100),
            ],
        ] {
            let tracks: Vec<Track> = set
                .iter()
                .enumerate()
                .map(|(i, &at)| Track {
                    at,
                    number: i as u16,
                })
                .collect();
            let rows = rows(&tracks);
            for (tempo, balance) in TEMPOS.flat_map(|t| (0..=100).map(move |b| (t, b))) {
                let step = tempo_step(tempo);
                let picked = rows
                    .iter()
                    .find(|r| (balance as u8) < r.balance && step < r.step)
                    .unwrap();
                assert_eq!(
                    set[picked.number as usize],
                    nearest(&set, at(tempo, balance)),
                    "{tempo} and {balance} of {set:?}"
                );
            }
        }
    }
}
