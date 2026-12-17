//! Which tempos a song's MSU-1 tracks play at, and which track each tempo
//! gets.
//!
//! The MSU-1 plays a track at 44.1 kHz and at no other rate, so a tempo is a
//! track of its own: a song has one at each tempo the game asks for, and
//! [`MOST`] at most. The ROM picks when the song starts, with the rows of
//! [`rows`]; a song already playing keeps its track whatever tempo it is
//! asked for —see `msu_track_pick` in the runtime's `bgm_level.s`—.
//!
//! **What the game asks for is the whole game's**, not the cartridge's, for
//! the same reason the numbers are: see `Game::track_numbers`.

use rm2k_snes_bytecode::level::{tempo_step, TEMPOS};
use std::collections::BTreeMap;

/// The most tracks a song gets. A song whose tempo steps up while it plays
/// can ask for ten, and each would be one more copy of it on the card; the
/// limit is taro's.
pub const MOST: usize = 3;

/// {song, in lowercase: {tempo: how many ask for it}}. The tempos are the
/// ROM's, inside [`TEMPOS`].
pub type Asks = BTreeMap<String, BTreeMap<i64, usize>>;

/// Notes that something asks for `song` at `tempo`.
pub fn ask(asks: &mut Asks, song: &str, tempo: i64) {
    let tempo = tempo.clamp(*TEMPOS.start(), *TEMPOS.end());
    *asks
        .entry(song.to_lowercase())
        .or_default()
        .entry(tempo)
        .or_default() += 1;
}

/// One of a song's tracks: the N of its `<rom>-N.pcm`, and the tempo it
/// plays at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub tempo: i64,
    pub number: u16,
}

/// The tempos a song gets a track at, in order: the ones asked for if they
/// are [`MOST`] or fewer, and otherwise the ones that leave those who ask
/// closest to theirs, adding up how far each is from its nearest. A tie goes
/// to the slower set. Nothing asked for is 100.
///
/// Only tempos asked for are tried: the sum is never smaller with one in
/// between.
pub fn choose(asked: &BTreeMap<i64, usize>) -> Vec<i64> {
    let all: Vec<i64> = asked.keys().copied().collect();
    if all.is_empty() {
        return vec![100];
    }
    if all.len() <= MOST {
        return all;
    }
    let mut best: Option<(i64, Vec<i64>)> = None;
    for (i, &a) in all.iter().enumerate() {
        for (j, &b) in all.iter().enumerate().skip(i + 1) {
            for &c in &all[j + 1..] {
                let set = [a, b, c];
                let cost = asked
                    .iter()
                    .map(|(&t, &n)| (t - nearest(&set, t)).abs() * n as i64)
                    .sum();
                if best.as_ref().is_none_or(|(least, _)| cost < *least) {
                    best = Some((cost, set.to_vec()));
                }
            }
        }
    }
    best.expect("more than three tempos have a set of three").1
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
    let none = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (song, number) in order {
        let tempos = choose(asks.get(song).unwrap_or(&none));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(tempos: &[(i64, usize)]) -> BTreeMap<i64, usize> {
        tempos.iter().copied().collect()
    }

    #[test]
    fn up_to_three_tempos_have_a_track_each_and_100_only_if_asked() {
        assert_eq!(choose(&asked(&[(130, 1)])), [130]);
        assert_eq!(
            choose(&asked(&[(150, 1), (50, 1), (100, 9)])),
            [50, 100, 150]
        );
        assert_eq!(choose(&asked(&[])), [100]);
    }

    /// A song that steps from 60 to 150 as it plays: three evenly spread,
    /// and no track at the 60 only one command asks for.
    #[test]
    fn of_more_than_three_the_closest_to_what_is_asked_stay() {
        let mut ramp = asked(&[(60, 1)]);
        ramp.extend((7..=15).map(|t| (t * 10, 5)));
        assert_eq!(choose(&ramp), [80, 110, 140]);
        // The weight decides: the tempo most ask for is never moved.
        let heavy = asked(&[(50, 1), (60, 1), (100, 1), (104, 40), (150, 1)]);
        assert_eq!(choose(&heavy), [50, 104, 150]);
        // And a tie, the slower set.
        assert_eq!(
            choose(&asked(&[(60, 1), (80, 1), (100, 1), (120, 1)])),
            [60, 80, 100]
        );
    }

    #[test]
    fn a_tempo_past_the_editors_is_asked_for_as_the_rom_plays_it() {
        let mut asks = Asks::new();
        ask(&mut asks, "Song", 20);
        ask(&mut asks, "SONG", 50);
        ask(&mut asks, "song", 400);
        assert_eq!(asks["song"], asked(&[(50, 2), (150, 1)]));
    }

    #[test]
    fn the_nearest_to_100_keeps_the_songs_number() {
        let numbers = [("a", 1), ("b", 2), ("c", 3)]
            .map(|(s, n)| (s.to_string(), n))
            .into();
        let mut asks = Asks::new();
        for (song, tempo) in [("a", 130), ("b", 150), ("b", 90), ("b", 50), ("c", 100)] {
            ask(&mut asks, song, tempo);
        }
        asks.get_mut("c").unwrap().insert(80, 1);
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
