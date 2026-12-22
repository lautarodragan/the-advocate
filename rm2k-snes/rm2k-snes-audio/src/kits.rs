//! The drum kits a song asks for with a program change on channel 10 —Power,
//! Electronic, TR-808, Brush, Orchestra—, in the room the rest leaves.
//!
//! **The bank is allocated first as if every song had the standard kit**, and
//! that is what it keeps whatever the kits do: another kit's samples in the
//! allocation would lower somebody's rate —tried on the ports on 2026-12-19,
//! up to half of it, in songs that ask for none—. Then each song's own hits
//! go in what its packages have left, which is not little:
//!
//! * the standard hits they replace, if no other song of the package plays
//!   them;
//! * what the allocation counted twice: it counts keys, and the toms are six
//!   keys with one sample, which the directory has once
//!   —[`Bank::directory`]—;
//! * the allocation's margin, which is for rounding.
//!
//! A hit that does not fit plays as the standard kit's, as all did before.

use crate::bank::{self, Assignment, Bank, Constraint, Group, Key, Samples};
use crate::effects::SE_RATE;
use crate::fail::Result;
use crate::samples::{HitZone, SoundFontSamples, Voice, BLOCK_BYTES};
use crate::song::Parsed;
use rm2k_project::outln;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

/// What is left free in each package: a few blocks, for the rounding.
pub const MARGIN: i64 = 8 * BLOCK_BYTES as i64;

/// The sample of kit `kit`'s `key` among a song's `hits` —by kit and key—,
/// and how it plays it. The standard kit's hit if the song did not get the
/// kit's; None if the kit has nothing at that key.
pub fn hit(
    font: &SoundFontSamples,
    hits: &BTreeMap<(u8, u8), usize>,
    kit: u8,
    key: u8,
) -> Option<(usize, HitZone)> {
    let source = font.hit_source(kit, key)?;
    match hits.get(&source) {
        Some(&sample) => Some((sample, font.hit_zone(kit, key)?)),
        None => Some((*hits.get(&(0, key))?, font.hit_zone(0, key)?)),
    }
}

/// The hits of a song that are another kit's: each key it plays with one,
/// and the sample's.
fn asked(parsed: &Parsed, font: &SoundFontSamples) -> BTreeMap<(u8, u8), Key> {
    parsed
        .hits()
        .into_iter()
        .filter_map(|(kit, key)| Some(((kit, key), font.hit_source(kit, key)?)))
        .filter(|(_, (kit, _))| *kit != 0)
        .map(|(asked, (kit, key))| (asked, Key::hit_of(kit, key)))
        .collect()
}

/// The assignment with each song's kit hits that `kits` has, and without the
/// standard ones they leave with no note.
fn with(
    assignment: &Assignment,
    parsed: &[Option<Parsed>],
    font: &SoundFontSamples,
    kits: &Assignment,
) -> Assignment {
    let mut out = assignment.clone();
    for ((own, parsed), kits) in out.iter_mut().zip(parsed).zip(kits) {
        let Some(parsed) = parsed.as_ref().filter(|_| !kits.is_empty()) else {
            continue;
        };
        let asked = asked(parsed, font);
        let standard: BTreeSet<Key> = parsed
            .hits()
            .into_iter()
            .filter(|hit| asked.get(hit).is_none_or(|k| !kits.contains_key(k)))
            .filter(|&(kit, key)| font.hit_source(kit, key).is_some())
            .map(|(_, key)| Key::hit(key))
            .collect();
        own.retain(|k, _| !k.is_hit() || standard.contains(k));
        own.extend(kits.iter().map(|(k, s)| (k.clone(), s.clone())));
    }
    out
}

/// `groups`, with what the samples of `rest` take in each already taken.
fn beside_the_rest(bank: &Bank, rest: &Assignment, groups: &[Group]) -> Vec<Group> {
    groups
        .iter()
        .map(|g| {
            let own: BTreeSet<Key> = g
                .songs
                .iter()
                .flat_map(|&t| rest[t].values().cloned())
                .collect();
            Group {
                effect_bytes: g.effect_bytes + bank.takes(&own),
                ..g.clone()
            }
        })
        .collect()
}

/// The bank with one key for the ones that are the same sample at the same
/// pitch: the standard kit's six toms, and a copy that reached the rate of what
/// it copies.
///
/// `merge_identical` does it for the directory once the songs are built, and
/// until then each key has its number, which is a byte: a bank near the 255 has
/// no numbers left for the kits without this.
fn one_key_per_sample(bank: Bank) -> Bank {
    let numbered: Vec<usize> = {
        let mut first: HashMap<_, usize> = HashMap::new();
        (bank.keys.iter().zip(&bank.voices).enumerate())
            .map(|(i, (k, v))| {
                // A hit plays at its sample's rate, whatever its root.
                let root = (!k.is_hit()).then_some(v.root);
                let same = (&v.data, v.loop_block, v.rate.to_bits(), root);
                *first.entry(same).or_insert(i)
            })
            .collect()
    };
    let stands_for: HashMap<&Key, &Key> = (bank.keys.iter().zip(&numbered))
        .map(|(k, &i)| (k, &bank.keys[i]))
        .collect();
    let mut assignment = bank.assignment;
    for sample in assignment.iter_mut().flat_map(|own| own.values_mut()) {
        if let Some(&k) = stands_for.get(sample) {
            *sample = k.clone();
        }
    }
    let first = |i: &usize| numbered[*i] == *i;
    let kept: Vec<usize> = (0..bank.keys.len()).filter(first).collect();
    let voices: Vec<Rc<Voice>> = kept.iter().map(|&i| bank.voices[i].clone()).collect();
    Bank {
        keys: kept.iter().map(|&i| bank.keys[i].clone()).collect(),
        // By sample from here, which is what the packages pay for.
        directory: bank::directory(&voices),
        voices,
        assignment,
        ..bank
    }
}

/// The largest sample of the first package whose kits do not fit even at the
/// minimum, if there is one.
fn over_at_the_minimum(samples: &Samples, constraints: &[Constraint]) -> Result<Option<Key>> {
    for c in constraints {
        let mut least = Vec::new();
        for k in &c.keys {
            let v = samples.sample(k, bank::FLOOR)?;
            least.push((v.map_or(0, |v| v.data.len() as i64), k));
        }
        if least.iter().map(|l| l.0).sum::<i64>() > c.free {
            return Ok(least.into_iter().max().map(|l| l.1.clone()));
        }
    }
    Ok(None)
}

/// `bank` with the songs' kits in what is left of `groups`, which are what it
/// was allocated with; `places` is how many directory entries the sound
/// effects take.
pub fn fit(
    bank: Bank,
    samples: &Samples,
    parsed: &[Option<Parsed>],
    groups: &[Group],
    places: i64,
    aram_end: i64,
) -> Result<Bank> {
    let font = &samples.font;
    let mut keys_of: Vec<BTreeSet<Key>> = Vec::new();
    for p in parsed {
        let mut own = BTreeSet::new();
        for key in p.iter().flat_map(|p| asked(p, font).into_values()) {
            if samples.sample(&key, bank::NATIVE)?.is_some() {
                own.insert(key);
            }
        }
        keys_of.push(own);
    }
    let asking = keys_of.clone();
    if keys_of.iter().all(BTreeSet::is_empty) {
        return Ok(bank);
    }
    // The directory the bank was allocated with had an entry per key, and
    // identical samples are one: the kits take the difference, and what the
    // fullest package can pay for at four bytes an entry.
    let counted = bank.keys.len() as i64;
    let bank = one_key_per_sample(bank);
    let entries = bank.entries().len() as i64;
    let spare = beside_the_rest(&bank, &bank.assignment, groups)
        .iter()
        .map(|g| bank.free - g.effect_bytes)
        .min()
        .unwrap_or(0);
    let room = (counted - entries + spare.max(0) / 4)
        .min(bank::DIRECTORY_MAX - places - entries)
        .min(bank::DIRECTORY_MAX - bank.keys.len() as i64);
    bank::drop_surplus(&mut keys_of, room);
    let taken = bank::DIRECTORY_MAX - room;
    let free = bank
        .free
        .min(bank::free_for(entries + room, places, aram_end));

    let kits = loop {
        if keys_of.iter().all(BTreeSet::is_empty) {
            return Ok(bank);
        }
        let whole: Assignment = keys_of
            .iter()
            .map(|ks| ks.iter().map(|k| (k.clone(), k.clone())).collect())
            .collect();
        let mut rest = with(&bank.assignment, parsed, font, &whole);
        for (own, ks) in rest.iter_mut().zip(&keys_of) {
            own.retain(|k, _| !ks.contains(k));
        }
        let left = beside_the_rest(&bank, &rest, groups);
        let assignment = bank::copies(
            samples, &keys_of, &left, taken, taken, &left, aram_end, MARGIN,
        )?;
        let constraints = bank::constraints_for(&assignment, &left, free);
        let out = match over_at_the_minimum(samples, &constraints)? {
            Some(key) => key,
            None => {
                let all = assignment
                    .iter()
                    .flat_map(|a| a.values().cloned())
                    .collect();
                let own = assignment.clone();
                let kits = Bank::new(samples, &all, constraints, free, own, MARGIN)?;
                // The standard kit's hit sounds better than the right one below
                // the floor rate.
                let lowest = (kits.keys.iter().zip(&kits.voices))
                    .filter(|(_, v)| v.rate < SE_RATE as f64)
                    .min_by(|a, b| a.1.rate.total_cmp(&b.1.rate));
                match lowest {
                    Some((key, _)) => key.clone(),
                    None => break kits,
                }
            }
        };
        // One at a time: what it leaves may be enough for the others.
        for (ks, own) in keys_of.iter_mut().zip(&assignment) {
            ks.retain(|k| own.get(k) != Some(&out));
        }
    };

    for (parsed, (asked, got)) in parsed.iter().zip(asking.iter().zip(&keys_of)) {
        let lacks: Vec<String> = asked.difference(got).map(Key::to_string).collect();
        if let (Some(parsed), false) = (parsed, lacks.is_empty()) {
            outln!(
                "  {}: of its drum kit, {} do not fit and play as the standard one's",
                parsed.name,
                lacks.join(", ")
            );
        }
    }
    let assignment = with(&bank.assignment, parsed, font, &kits.assignment);
    let used: BTreeSet<&Key> = assignment.iter().flat_map(|a| a.values()).collect();
    let voices: BTreeMap<Key, _> = (bank.keys.into_iter().zip(bank.voices))
        .chain(kits.keys.into_iter().zip(kits.voices))
        .filter(|(k, _)| used.contains(k))
        .collect();
    let (hits, programs): (Vec<_>, Vec<_>) = voices.into_iter().partition(|(k, _)| k.is_hit());
    let (keys, voices): (Vec<Key>, Vec<_>) = programs.into_iter().chain(hits).unzip();
    let mut limited_by = bank.limited_by;
    limited_by.extend(kits.limited_by);
    limited_by.retain(|k, _| keys.contains(k));
    Ok(Bank {
        directory: (0..voices.len()).collect(),
        keys,
        voices,
        limited_by,
        constraints: bank::constraints_for(&assignment, groups, free),
        free,
        assignment,
    })
}
