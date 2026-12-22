//! Finding one sample in a SoundFont.
//!
//! The selector picks a zone —or a raw sample by name—, and what comes out is
//! everything a player needs to play its audio as the font meant: where the
//! audio is, the root key, the tuning, the loop relative to the extracted
//! audio, and the zone's volume envelope.

use crate::sf2::{self, PitchFall, SoundFont, VolumeEnvelope};

/// Which sample: a program's zone at a key, or a raw sample by name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Selector {
    Program { program: u16, bank: u16, key: u8 },
    Named(String),
}

/// Where a selector leads, before any audio is read: the sample's entry and
/// what the zone says about playing it.
#[derive(Clone, Debug)]
pub struct Contract {
    pub name: String,
    /// The sample's entry in the font: where its audio is.
    pub sample: sf2::Sample,
    pub rate: u32,
    /// Which key sounds at `rate`: the zone's override, or the sample's own.
    pub root_key: u8,
    /// The tuning on top of the root key, from all three places a font
    /// keeps it.
    pub tuning_cents: i32,
    /// How far apart two keys are: a semitone, or less where the font says
    /// so. A drum kit with one zone for several keys says 0.
    pub cents_per_key: i32,
    /// The loop, relative to the extracted audio, if the zone repeats.
    pub loop_start: Option<u32>,
    pub loop_end: Option<u32>,
    /// The zone's volume envelope; `None` for a `sample:NAME`, which has no
    /// zone.
    pub envelope: Option<VolumeEnvelope>,
    /// How the zone lets the pitch fall, if it does.
    pub pitch_fall: Option<PitchFall>,
}

impl Contract {
    pub fn loops(&self) -> bool {
        self.loop_start.is_some()
    }

    /// How many frames the extracted audio has.
    pub fn frames(&self) -> u32 {
        self.sample.frames()
    }
}

/// What the selector picks in the font, or `None` if nothing covers it.
pub fn contract(font: &SoundFont, selector: &Selector) -> Option<Contract> {
    let (zone, envelope, pitch_fall, sample) = match selector {
        Selector::Program { program, bank, key } => {
            let found = font.zone_for(*program, *key, *bank)?;
            (
                Some(found.zone.clone()),
                Some(found.envelope()),
                found.pitch_fall(),
                found.sample,
            )
        }
        Selector::Named(name) => (None, None, None, font.find_sample(name)?.clone()),
    };

    // The loop is reported relative to the extracted audio, because that is
    // the only place it means anything once the sample is out of the file.
    let looped = zone
        .as_ref()
        .map_or(sample.loop_end > sample.loop_start, |z| {
            z.looped() && sample.loop_end > sample.loop_start
        });
    let loop_start = looped.then(|| sample.loop_start.saturating_sub(sample.start));
    let loop_end = looped.then(|| sample.loop_end.saturating_sub(sample.start));

    let root_key = match zone.as_ref().and_then(|z| z.get(sf2::GEN_ROOT_KEY)) {
        Some(k) if (0..=127).contains(&k) => k as u8,
        _ => sample.root_key,
    };
    // A SoundFont corrects tuning from three different places, and a player
    // that reads only one of them plays the sample out of tune.
    let tuning_cents = sample.correction as i32
        + zone.as_ref().map_or(0, |z| z.get_or(sf2::GEN_FINE_TUNE, 0))
        + 100
            * zone
                .as_ref()
                .map_or(0, |z| z.get_or(sf2::GEN_COARSE_TUNE, 0));

    let cents_per_key = zone
        .as_ref()
        .map_or(100, |z| z.get_or(sf2::GEN_SCALE_TUNING, 100));

    Some(Contract {
        name: sample.name.clone(),
        rate: sample.rate,
        root_key,
        tuning_cents,
        cents_per_key,
        loop_start,
        loop_end,
        envelope,
        pitch_fall,
        sample,
    })
}
