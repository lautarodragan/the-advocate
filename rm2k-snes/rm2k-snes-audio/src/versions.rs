//! **Each audio package's own version of its music's samples**, for the
//! `.msu`: `[music] samples_per_package_in_msu`, or the converter's
//! `--msu-versions` for one cartridge.
//!
//! The cartridge's bank has one version of each sample, at the rate its
//! worst package allows —see [`crate::bank`]—, and the copies soften that
//! inside the 255 entries of the directory. With the `.msu` there is room
//! for every package to have its own: each package's music is allocated
//! alone, with its sound effects as the ROM uploads them, filling its ARAM,
//! and the ROM uploads those versions from the `.msu` instead of the bank's.
//! Without the `.msu`, or with another one, the bank, as always.
//!
//! **No version is at a lower rate than the bank's** (taro's, 2026-12-21).
//! The bank is not one even share: its copies give what is left over to the
//! samples that had lost the most, so an even share of a package alone took
//! from those. The bank's versions fit in every package, which is what the
//! bank is made for, so each sample has at least its own and what is left is
//! shared out evenly: see `fill`.
//!
//! **The directory numbers do not change**: a song's SRCN is still its bank
//! entry, and what changes is which version of that entry is in the ARAM.
//! What does change with the version is the rate, and so the pitch every
//! note and every bend is written with: the ROM keeps, per entry, which
//! version it uploaded —`FAR_VID`, a byte— and each version carries the
//! factor from the bank's rate to its own, which the 65816 multiplies the
//! pitch by when it writes it. That is how the song that goes on playing
//! through a door keeps its samples and its pitch while the new package's
//! other samples go up at their own rate: what is in each entry says how to
//! play it, whichever package put it there.
//!
//! **The budgets go by steps**, `STEPS` per octave of the fraction of the
//! native size, rounded down: two packages whose budgets fall in the same
//! step get the same bytes, and a door between them keeps the entry instead
//! of uploading it again. It loses up to one step of rate in each package.
//!
//! **Each package's versions go together in the `.msu`**, in directory
//! order, which is the order the ROM uploads them in: one seek per package
//! and not one per sample. On the FX Pak a seek with no track playing costs
//! some 48 ms —the firmware checksums the SRAM first, see
//! `msu_save_flush` in the runtime—, and with these the tracks are what is
//! missing. A version two packages share goes twice.

use crate::bank::{self, Key, Samples, ARAM_MARGIN, FLOOR, NATIVE};
use crate::compile::Music;
use crate::effects::SE_RATE;
use crate::emit::{self, Emit};
use crate::fail::{Bad, Result};
use crate::kits;
use crate::samples::Voice;
use crate::stream::SAMPLES_ADDR;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

/// Steps per octave of a budget: see the module's documentation.
pub const STEPS: f64 = 24.0;

/// The pitch factor's fractional bits: the ROM multiplies the bank's pitch
/// by `factor / 2^FACTOR_BITS`. Fifteen bits in all, so that its high byte
/// goes signed into the PPU's multiplier: up to eight times the bank's rate,
/// which no version reaches —24 kHz is the most, and 4 kHz the least—.
pub const FACTOR_BITS: u32 = 12;
pub const FACTOR_MAX: i64 = 0x7FFF;

/// A version of a directory entry's sample that is not the bank's.
#[derive(Clone, Debug)]
pub struct Version {
    pub entry: usize,
    pub data: Vec<u8>,
    pub loop_block: usize,
    pub rate: f64,
    /// Its rate over the bank's, in `FACTOR_BITS` fractional bits.
    pub factor: u16,
}

/// What one package uploads from the `.msu`.
#[derive(Clone, Debug, Default)]
pub struct PackageVersions {
    pub name: String,
    /// (entry, vid) of every music entry the package places, by entry: vid 0
    /// is the bank's version —the package's came out the same, or it has
    /// none— and n the entry's n-th version, `Versions::rows[first[entry] +
    /// n - 1]`.
    pub entries: Vec<(usize, usize)>,
}

pub struct Versions {
    /// Every version that is not the bank's, by entry and then by vid.
    pub rows: Vec<Version>,
    /// Per music entry, where its versions start in `rows`.
    pub first: Vec<usize>,
    pub packages: Vec<PackageVersions>,
    /// Per (package, song, directory entry): the rate of its version, for
    /// `audio.json`.
    pub rates: Vec<(String, String, usize, f64)>,
    /// Per directory entry, the bank's rate: what the factors are over.
    pub bank_rates: Vec<f64>,
}

impl Versions {
    /// The bytes of package `p`'s versions in the order the ROM reads them,
    /// and where each one starts: (entry, vid, offset).
    pub fn run(&self, p: usize) -> (Vec<u8>, Vec<(usize, usize, usize)>) {
        let mut data = Vec::new();
        let mut at = Vec::new();
        for &(e, vid) in &self.packages[p].entries {
            if vid == 0 {
                at.push((e, 0, 0));
                continue;
            }
            at.push((e, vid, data.len()));
            data.extend_from_slice(&self.rows[self.first[e] + vid - 1].data);
        }
        (data, at)
    }
}

/// The bytes of step `k` below `native`: see [`STEPS`].
fn step(k: i64, native: i64) -> i64 {
    ((native as f64 * 2f64.powf(-(k as f64) / STEPS)).floor() as i64).max(FLOOR)
}

/// Which step `budget` falls on: the first whose bytes it reaches. From the
/// logarithm, and then back while the previous one fits too —the bytes of a
/// step are rounded down, so the logarithm of a step's own bytes lands a
/// hair past it, and a stepped budget stepped again went one step down—.
fn step_of(budget: i64, native: i64) -> i64 {
    let mut k = (-(budget.max(1) as f64 / native as f64).log2() * STEPS).ceil() as i64;
    while k > 0 && step(k - 1, native) <= budget {
        k -= 1;
    }
    k.max(0)
}

/// The budget rounded down to its step: see [`STEPS`].
fn stepped(budget: i64, native: i64) -> i64 {
    if budget >= native {
        return native;
    }
    step(step_of(budget, native), native)
}

/// One step less than `budget`.
fn step_down(budget: i64, native: i64) -> i64 {
    step(step_of(budget, native) + 1, native)
}

/// What has to fit together, by directory entry, and in how many bytes.
type Room = (BTreeSet<usize>, i64);
type Voices = BTreeMap<usize, Rc<Voice>>;

fn takes(voices: &Voices, entries: &BTreeSet<usize>) -> i64 {
    let own = entries.iter().filter_map(|e| voices.get(e));
    own.map(|v| v.data.len() as i64).sum()
}

/// How many bytes each entry gets so that every room keeps `margin`: the
/// progressive filling of [`bank::allocate`] —the fraction of the native size
/// of all of them is raised together until some room fills up, that one's are
/// frozen, and it goes on with the rest—, with each entry at `least` bytes or
/// more: the ones whose fraction does not reach it take it and the others
/// share what they leave.
fn fill(
    rooms: &[&Room],
    margin: i64,
    natives: &[i64],
    least: impl Fn(usize) -> i64,
) -> BTreeMap<usize, i64> {
    let at = |e: usize, level: f64| ((level * natives[e] as f64) as i64).max(least(e));
    let mut budget: BTreeMap<usize, i64> = BTreeMap::new();
    let all: BTreeSet<usize> = rooms.iter().flat_map(|(es, _)| es).copied().collect();
    // The fraction at which a room fills up, with what is frozen already.
    let level = |(es, room): &Room, budget: &BTreeMap<usize, i64>| -> Option<f64> {
        let frozen: i64 = es.iter().filter_map(|e| budget.get(e)).sum();
        let mut left = (room - margin - frozen) as f64;
        let mut sharing: Vec<usize> = es
            .iter()
            .copied()
            .filter(|e| !budget.contains_key(e))
            .collect();
        if sharing.is_empty() {
            return None;
        }
        // Each one that takes its least lowers what the others share, so it
        // is asked again until nobody else does.
        loop {
            let natives_sum: i64 = sharing.iter().map(|&e| natives[e]).sum();
            let level = (left / natives_sum as f64).max(0.0);
            let (below, rest): (Vec<usize>, Vec<usize>) = sharing
                .iter()
                .partition(|&&e| level * (natives[e] as f64) < least(e) as f64);
            if below.is_empty() || rest.is_empty() {
                return Some(level);
            }
            left -= below.iter().map(|&e| least(e)).sum::<i64>() as f64;
            sharing = rest;
        }
    };
    loop {
        let worst = rooms
            .iter()
            .filter_map(|room| Some((level(room, &budget)?, room)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((level, (es, _))) = worst.filter(|w| w.0 < 1.0) else {
            break;
        };
        for &e in es {
            budget.entry(e).or_insert_with(|| at(e, level));
        }
    }
    for e in all {
        budget.entry(e).or_insert(natives[e]);
    }
    budget
}

/// Every entry of `rooms` at the rate its rooms allow, and never below the
/// one it has in `floors`, if it is there; None if they do not fit even at the
/// minimum.
fn share(
    rooms: &[Room],
    margin: i64,
    natives: &[i64],
    floors: &Voices,
    build: &mut impl FnMut(usize, i64) -> Result<Rc<Voice>>,
) -> Result<Option<Voices>> {
    let rooms: Vec<&Room> = rooms.iter().filter(|(es, _)| !es.is_empty()).collect();
    let least = |e: usize| floors.get(&e).map_or(FLOOR, |v| v.data.len() as i64);
    let mut asked = fill(&rooms, margin, natives, least);
    // One that does not come out at a higher rate than its floor is the floor
    // itself: the bank's, which the package then does not carry.
    let mut version = |e: usize, budget: i64| -> Result<Rc<Voice>> {
        let own = build(e, budget)?;
        Ok(match floors.get(&e) {
            Some(floor) if own.rate <= floor.rate => floor.clone(),
            _ => own,
        })
    };
    // As in `Bank::new`: the budget is a guide, the BRR blocks round it
    // up, and a group that goes over its room loses a step on each of
    // its samples until it fits.
    let mut voices = Voices::new();
    for (&e, b) in asked.iter_mut() {
        *b = stepped(*b, natives[e]);
        voices.insert(e, version(e, *b)?);
    }
    let mut rounds = 0;
    while let Some((es, _)) = rooms.iter().find(|(es, room)| takes(&voices, es) > *room) {
        rounds += 1;
        if rounds > 200 {
            return Ok(None);
        }
        for &e in es {
            let b = step_down(asked[&e], natives[e]);
            asked.insert(e, b);
            voices.insert(e, version(e, b)?);
        }
    }
    Ok(Some(voices))
}

/// As the bank does, see [`crate::kits`]: `standard` is what the same songs
/// would play without their kits, which is shared out first and gives every
/// other sample its rate, and the kits go in what it leaves. None if there one
/// would go below the floor rate, or below the bank's.
fn kits_last(
    rooms: &[Room],
    standard: &[Room],
    is_kit: impl Fn(usize) -> bool,
    natives: &[i64],
    floors: &Voices,
    build: &mut impl FnMut(usize, i64) -> Result<Rc<Voice>>,
) -> Result<Option<Voices>> {
    let Some(mut voices) = share(standard, ARAM_MARGIN, natives, floors, build)? else {
        return Ok(None);
    };
    let left: Vec<Room> = rooms
        .iter()
        .map(|(es, room)| {
            let (kits, rest): (BTreeSet<usize>, _) = es.iter().partition(|&&e| is_kit(e));
            (kits, room - takes(&voices, &rest))
        })
        .collect();
    let Some(kits) = share(&left, kits::MARGIN, natives, floors, build)? else {
        return Ok(None);
    };
    if kits.values().any(|v| v.rate < SE_RATE as f64) {
        return Ok(None);
    }
    voices.extend(kits);
    // The standard hits the kits replace may have been given more than the kits
    // can take: over what each one has, that is shared out among all.
    share(rooms, ARAM_MARGIN, natives, &voices, build)
}

/// Each ROM package's versions.
///
/// A package's music is allocated as the bank allocates the whole
/// cartridge —progressive filling over the fraction of each sample's native
/// size—, over what the bank's versions take —see [`fill`]— and alone: its
/// songs with its sound effects, each exit song alone and each separate song
/// with the sound effects, as the ROM places them. What it does not count is
/// the song that may be playing when it loads: that one keeps its samples and
/// its version, and what does not fit beside it waits for the next `PlayBGM`,
/// as with the bank.
///
/// The unit is the directory entry and not the key: the ROM uploads by
/// entry, so two entries of one key —a sample and its copy— are two
/// samples in a package that has both.
pub fn plan(music: &Music, emit: &Emit, samples: &Samples) -> Result<Versions> {
    let bank = &music.bank;
    let entries = bank.entries();
    let music_n = entries.len();
    // The key each entry is built from: the first key behind it, without its
    // copies. Two keys merged into one entry have the same BRR, and so the
    // same source.
    let mut source: Vec<Option<Key>> = vec![None; music_n];
    for (k, &e) in bank.keys.iter().zip(&bank.directory) {
        if source[e].is_none() {
            source[e] = Some(k.base());
        }
    }
    let mut source: Vec<Key> = source
        .into_iter()
        .enumerate()
        .map(|(e, k)| k.ok_or_else(|| Bad::new(format!("directory entry {e} has no key"))))
        .collect::<Result<_>>()?;
    // The ARAM the ROM has for samples: from behind the directory and the
    // silence to the end.
    let free = music.aram_end
        - (i64::from(SAMPLES_ADDR)
            + 4 * (music_n + music.places) as i64
            + bank::SILENCE.len() as i64);
    let song_entries: Vec<BTreeSet<usize>> = music
        .songs
        .iter()
        .map(|s| Ok(s.samples()?.into_iter().map(usize::from).collect()))
        .collect::<Result<_>>()?;
    // The standard hits each song's kit replaces, numbered after the entries:
    // see `kits_last`.
    let mut replaced: Vec<BTreeSet<usize>> = Vec::new();
    for (song, own) in music.songs.iter().zip(&bank.assignment) {
        let mut hits = BTreeSet::new();
        if own.keys().any(Key::is_of_a_kit) {
            hits.extend(song.parsed.iter().flat_map(|p| p.hits()).map(|h| h.1));
        }
        let mut numbers = BTreeSet::new();
        for key in hits.into_iter().map(Key::hit) {
            if own.contains_key(&key) || samples.sample(&key, NATIVE)?.is_none() {
                continue;
            }
            let after = source[music_n..].iter().position(|k| *k == key);
            numbers.insert(music_n + after.unwrap_or(source.len() - music_n));
            if after.is_none() {
                source.push(key);
            }
        }
        replaced.push(numbers);
    }
    // Whether two of them are one sample: the toms are.
    let mut pcm: Vec<Vec<u8>> = Vec::new();
    for k in &source {
        let native = samples.sample(k, NATIVE)?;
        pcm.push(native.map_or_else(Vec::new, |v| v.data.clone()));
    }
    let mut natives: Vec<i64> = Vec::new();
    for k in &source {
        let (native, _) = samples
            .whole(k)?
            .ok_or_else(|| Bad::new(format!("the SoundFont has no {k}")))?;
        natives.push(native);
    }
    let rom = emit::rom_packages(music, emit);

    let mut built: HashMap<(usize, i64), Rc<Voice>> = HashMap::new();
    let mut build = |e: usize, budget: i64| -> Result<Rc<Voice>> {
        if let Some(v) = built.get(&(e, budget)) {
            return Ok(v.clone());
        }
        let v = samples
            .sample(&source[e], budget)?
            .ok_or_else(|| Bad::new(format!("{} does not fit in {budget} B", source[e])))?;
        built.insert((e, budget), v.clone());
        Ok(v)
    };

    let floors: Voices = entries.iter().map(|&v| v.clone()).enumerate().collect();

    // Per entry, its distinct versions: (BRR, loop) -> vid.
    let mut distinct: Vec<Vec<Rc<Voice>>> = vec![Vec::new(); music_n];
    let mut package_ids: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut rates = Vec::new();
    for (p, (songs, effect_ids, exits, separate)) in rom.iter().enumerate() {
        let effect_bytes: i64 = effect_ids
            .iter()
            .collect::<BTreeSet<_>>()
            .iter()
            .map(|&&i| music.effects[i].data.len() as i64)
            .sum();
        // Each group's songs, and what it has for their samples.
        let mut groups: Vec<(&[usize], i64)> = vec![(songs, free - effect_bytes)];
        groups.extend(exits.iter().map(|t| (std::slice::from_ref(t), free)));
        let separate_room = free - effect_bytes;
        groups.extend((separate.iter()).map(|t| (std::slice::from_ref(t), separate_room)));
        let of = |ts: &[usize], all: &[BTreeSet<usize>]| -> BTreeSet<usize> {
            ts.iter().flat_map(|&t| all[t].iter().copied()).collect()
        };
        let rooms: Vec<Room> = (groups.iter())
            .map(|&(ts, room)| (of(ts, &song_entries), room))
            .collect();
        let is_kit = |e: usize| source[e].is_of_a_kit();
        let mut voice = None;
        if rooms.iter().any(|(es, _)| es.iter().any(|&e| is_kit(e))) {
            let standard: Vec<Room> = (groups.iter())
                .map(|&(ts, room)| {
                    let mut es = of(ts, &song_entries);
                    es.retain(|&e| !is_kit(e));
                    for hit in of(ts, &replaced) {
                        if !es.iter().any(|&e| pcm[e] == pcm[hit]) {
                            es.insert(hit);
                        }
                    }
                    (es, room)
                })
                .collect();
            voice = kits_last(&rooms, &standard, is_kit, &natives, &floors, &mut build)?;
        }
        let voice = match voice {
            Some(voice) => voice,
            None => {
                share(&rooms, ARAM_MARGIN, &natives, &floors, &mut build)?.ok_or_else(|| {
                    Bad::new(format!(
                        "package {} does not fit in the ARAM even with the bank's samples",
                        music.packages[p].name
                    ))
                })?
            }
        };
        let mut ids = Vec::new();
        for (&e, v) in &voice {
            let bank_voice = entries[e];
            let vid = if v.data == bank_voice.data && v.loop_block == bank_voice.loop_block {
                0
            } else {
                match distinct[e]
                    .iter()
                    .position(|d| d.data == v.data && d.loop_block == v.loop_block)
                {
                    Some(i) => i + 1,
                    None => {
                        distinct[e].push(v.clone());
                        distinct[e].len()
                    }
                }
            };
            ids.push((e, vid));
        }
        for &t in songs.iter().chain(exits).chain(separate) {
            for &e in &song_entries[t] {
                rates.push((
                    music.packages[p].name.clone(),
                    music.songs[t].name.clone(),
                    e,
                    voice[&e].rate,
                ));
            }
        }
        package_ids.push(ids);
    }

    let mut rows = Vec::new();
    let mut first = Vec::with_capacity(music_n);
    for (e, versions) in distinct.iter().enumerate() {
        first.push(rows.len());
        if versions.len() > 0xFF {
            return Err(Bad::new(format!(
                "directory entry {e} has {} versions and the ROM keeps its version in a byte",
                versions.len()
            )));
        }
        for v in versions {
            let factor = (v.rate / entries[e].rate * f64::from(1u32 << FACTOR_BITS)).round() as i64;
            if !(1..=FACTOR_MAX).contains(&factor) {
                return Err(Bad::new(format!(
                    "directory entry {e}: a version at {:.0} Hz is {:.2} times the bank's, past \
                     what the pitch factor holds",
                    v.rate,
                    v.rate / entries[e].rate
                )));
            }
            rows.push(Version {
                entry: e,
                data: v.data.clone(),
                loop_block: v.loop_block,
                rate: v.rate,
                factor: factor as u16,
            });
        }
    }
    let packages = package_ids
        .into_iter()
        .zip(&music.packages)
        .map(|(entries, p)| PackageVersions {
            name: p.name.clone(),
            entries,
        })
        .collect();
    Ok(Versions {
        rows,
        first,
        packages,
        rates,
        bank_rates: entries.iter().map(|v| v.rate).collect(),
    })
}

/// What `audio.json` says of them, `versions`: each version's entry, rate,
/// size and factor; each package's (entry, vid); and the rate each (package,
/// song, key) plays at. The ROM does not read it.
pub fn json(v: &Versions) -> serde_json::Value {
    serde_json::json!({
        "steps": STEPS,
        "rows": v.rows.iter().map(|r| serde_json::json!({
            "entry": r.entry, "rate": r.rate, "bytes": r.data.len(), "factor": r.factor,
        })).collect::<Vec<_>>(),
        "first": v.first,
        "packages": v.packages.iter().map(|p| serde_json::json!({
            "name": p.name, "entries": p.entries,
        })).collect::<Vec<_>>(),
        "rates": v.rates.iter().map(|(p, s, e, r)| serde_json::json!([p, s, e, r])).collect::<Vec<_>>(),
        "bank_rates": v.bank_rates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A budget goes down to its step: never above itself, at most one step
    /// below, and two budgets in the same step give the same bytes —which
    /// is what lets two neighbouring packages share a version—.
    #[test]
    fn a_budget_goes_down_to_its_step() {
        let native = 40_000;
        assert_eq!(stepped(native, native), native);
        assert_eq!(stepped(native + 5, native), native);
        let one = 2f64.powf(-1.0 / STEPS);
        for budget in (FLOOR..native).step_by(97) {
            let s = stepped(budget, native);
            assert!(s <= budget.max(FLOOR), "{budget} -> {s}");
            assert!(
                s as f64 >= (budget as f64 * one).floor() - 1.0 || s == FLOOR,
                "{budget} -> {s}"
            );
            assert_eq!(stepped(s, native), s, "{budget}: its step is its own");
            assert!(step_down(s, native) < s || s == FLOOR, "{budget}");
        }
    }
    /// A voice of `bytes`, at a rate that goes with them.
    fn voice(bytes: i64) -> Rc<Voice> {
        Rc::new(Voice {
            program: 0,
            name: String::new(),
            data: vec![0; bytes as usize],
            rate: bytes as f64,
            root: 60,
            loop_block: 0,
            frames: 0,
        })
    }

    fn bytes(room: i64, natives: &[i64], bank: &[i64]) -> Vec<i64> {
        let floors: Voices = bank.iter().map(|&b| voice(b)).enumerate().collect();
        let rooms = [((0..natives.len()).collect(), room)];
        let shared = share(&rooms, 0, natives, &floors, &mut |_, b| Ok(voice(b)));
        let shared = shared.unwrap().expect("they fit");
        shared.values().map(|v| v.data.len() as i64).collect()
    }

    /// The bank gave one sample much more than its even share of this room: it
    /// keeps that, itself and not a version, and the other two share the rest.
    #[test]
    fn a_version_is_never_worse_than_the_banks() {
        let natives = [10_000, 10_000, 20_000];
        assert_eq!(fill_of(16_000, &natives, &[0, 0, 0]), [4000, 4000, 8000]);
        let bank = [9000, 1000, 1500];
        assert_eq!(fill_of(16_000, &natives, &bank), [9000, 2333, 4666]);
        let got = bytes(16_000, &natives, &bank);
        assert_eq!(got[0], 9000);
        assert!(got[1] > 2200 && got[2] > 4400, "{got:?}");
        // With no more room than the bank's take, the bank's.
        assert_eq!(bytes(11_500, &natives, &bank), bank);
        // And with room for all, all whole.
        assert_eq!(bytes(40_000, &natives, &bank), natives);
    }

    /// The standard hit a kit replaces, entry 2 here, was given more than the
    /// kit's, entry 1, can take: the rest goes to the others.
    #[test]
    fn what_the_kits_leave_goes_to_the_rest() {
        let natives = [10_000, 1000, 10_000];
        let rooms = [([0, 1].into(), 9000)];
        let standard = [([0, 2].into(), 9000)];
        let floors: Voices = [(0, voice(300)), (1, voice(300))].into();
        let mut build = |_, b| {
            Ok(Rc::new(Voice {
                rate: 20_000.0 * b as f64 / 1000.0,
                ..(*voice(b)).clone()
            }))
        };
        let kits = kits_last(&rooms, &standard, |e| e == 1, &natives, &floors, &mut build);
        let kits = kits.unwrap().expect("they fit");
        assert_eq!(kits.keys().copied().collect::<Vec<_>>(), [0, 1]);
        assert_eq!(kits[&1].data.len(), 1000, "whole");
        assert!(kits[&0].data.len() > 6500, "{}", kits[&0].data.len());
    }

    fn fill_of(room: i64, natives: &[i64], least: &[i64]) -> Vec<i64> {
        let room = ((0..natives.len()).collect(), room);
        let budget = fill(&[&room], 0, natives, |e| least[e]);
        budget.into_values().collect()
    }

    /// With nothing to keep it is the bank's allocation, over several rooms.
    #[test]
    fn with_no_least_it_fills_as_the_bank() {
        let natives = [9000, 14_000, 3000, 22_000, 7000];
        let rooms: [Room; 3] = [
            ([0, 1, 2].into(), 12_000),
            ([1, 3].into(), 20_000),
            ([2, 4].into(), 50_000),
        ];
        let key = |e: usize| Key::hit(e as u8);
        let constraints: Vec<bank::Constraint> = (rooms.iter())
            .map(|(es, room)| bank::Constraint {
                name: String::new(),
                keys: es.iter().map(|&e| key(e)).collect(),
                free: *room,
            })
            .collect();
        let of: HashMap<Key, i64> = natives
            .iter()
            .enumerate()
            .map(|(e, &n)| (key(e), n))
            .collect();
        let (expected, _) = bank::allocate(&of.keys().cloned().collect(), &constraints, 100, &of);
        let rooms: Vec<&Room> = rooms.iter().collect();
        let got = fill(&rooms, 100, &natives, |_| FLOOR);
        for (e, b) in got {
            assert!((b - expected[&key(e)]).abs() <= 1, "{e}: {b}");
        }
    }
}
