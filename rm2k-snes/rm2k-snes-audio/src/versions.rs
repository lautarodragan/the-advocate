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

use crate::bank::{self, Constraint, Key, Samples, ARAM_MARGIN, FLOOR, NATIVE};
use crate::compile::Music;
use crate::emit::{self, Emit};
use crate::fail::{Bad, Result};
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

/// Each ROM package's versions.
///
/// A package's music is allocated as the bank allocates the whole
/// cartridge —[`bank::allocate`], progressive filling over the fraction of
/// each sample's native size— but alone: its songs with its sound effects,
/// each exit song alone and each separate song with the sound effects, as
/// the ROM places them. What it does not count is the song that may be
/// playing when it loads: that one keeps its samples and its version, and
/// what does not fit beside it waits for the next `PlayBGM`, as with the
/// bank.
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
    let source: Vec<Key> = source
        .into_iter()
        .enumerate()
        .map(|(e, k)| k.ok_or_else(|| Bad::new(format!("directory entry {e} has no key"))))
        .collect::<Result<_>>()?;
    let mut natives: HashMap<Key, i64> = HashMap::new();
    let unit = |e: usize| Key::hit(0).copy_for(&format!("entry{e}"));
    for (e, k) in source.iter().enumerate() {
        let native = samples
            .sample(k, NATIVE)?
            .ok_or_else(|| Bad::new(format!("the SoundFont has no {k}")))?;
        natives.insert(unit(e), native.data.len() as i64);
    }
    // The ARAM the ROM has for samples: from behind the directory and the
    // silence to the end.
    let free = music.aram_end
        - (i64::from(SAMPLES_ADDR)
            + 4 * (music_n + music.places) as i64
            + bank::SILENCE.len() as i64);
    let song_entries: Vec<Vec<usize>> = music
        .songs
        .iter()
        .map(|s| Ok(s.samples()?.into_iter().map(usize::from).collect()))
        .collect::<Result<_>>()?;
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
        let of = |ts: &[usize]| -> BTreeSet<usize> {
            ts.iter()
                .flat_map(|&t| song_entries[t].iter().copied())
                .collect()
        };
        let mut groups: Vec<(BTreeSet<usize>, i64)> = vec![(of(songs), free - effect_bytes)];
        groups.extend(exits.iter().map(|&t| (of(&[t]), free)));
        groups.extend(separate.iter().map(|&t| (of(&[t]), free - effect_bytes)));
        groups.retain(|(es, _)| !es.is_empty());
        let all: BTreeSet<usize> = groups
            .iter()
            .flat_map(|(es, _)| es.iter().copied())
            .collect();
        let constraints: Vec<Constraint> = groups
            .iter()
            .enumerate()
            .map(|(i, (es, room))| Constraint {
                name: format!("{i}"),
                keys: es.iter().map(|&e| unit(e)).collect(),
                free: *room,
            })
            .collect();
        let keys: BTreeSet<Key> = all.iter().map(|&e| unit(e)).collect();
        let (budget, _) = bank::allocate(&keys, &constraints, ARAM_MARGIN, &natives);
        let mut asked: BTreeMap<usize, i64> = all
            .iter()
            .map(|&e| (e, stepped(budget[&unit(e)], natives[&unit(e)])))
            .collect();
        // As in `Bank::new`: the budget is a guide, the BRR blocks round it
        // up, and a group that goes over its room loses a step on each of
        // its samples until it fits.
        let mut voice: BTreeMap<usize, Rc<Voice>> = BTreeMap::new();
        for (&e, &b) in &asked {
            voice.insert(e, build(e, b)?);
        }
        let takes = |voice: &BTreeMap<usize, Rc<Voice>>, es: &BTreeSet<usize>| -> i64 {
            es.iter().map(|e| voice[e].data.len() as i64).sum()
        };
        let mut rounds = 0;
        while let Some((es, _)) = groups.iter().find(|(es, room)| takes(&voice, es) > *room) {
            rounds += 1;
            if rounds > 200 {
                return Err(Bad::new(format!(
                    "package {} does not fit in the ARAM even at the minimum",
                    music.packages[p].name
                )));
            }
            for &e in es {
                let b = step_down(asked[&e], natives[&unit(e)]);
                asked.insert(e, b);
                voice.insert(e, build(e, b)?);
            }
        }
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
}
