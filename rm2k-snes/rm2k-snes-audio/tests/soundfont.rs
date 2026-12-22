//! The envelopes of a real SoundFont, the one in `SOUNDFONT`: what these
//! enforce is precisely that the numbers come from there. Without the
//! variable they fail, saying what to give them: a test that passed without
//! its SoundFont would look, in the summary, the same as one that read it
//! (taro's, 2026-12-05). CI has no such SoundFont —the one the games were
//! composed with is not free— and leaves them out by name.

use rm2k_snes_audio::bank::{Samples, NATIVE};
use rm2k_snes_audio::samples::SoundFontSamples;
use rm2k_snes_audio::sdsp;

fn samples() -> Samples {
    let Ok(path) = std::env::var("SOUNDFONT") else {
        panic!(
            "SOUNDFONT is not set: these tests read the envelopes of the SoundFont \
             the games were composed with, Microsoft's GS Wavetable Synth. \
             SOUNDFONT=<that .sf2> cargo test; without it, leave them out by name \
             (`--skip`), as CI does."
        )
    };
    Samples {
        font: SoundFontSamples::open(path.as_ref()).unwrap(),
    }
}

/// The General MIDI synth bass (38) of the SoundFont the game was composed
/// with is released in 30 ms. With the families from before 2026-09-25 it
/// dragged a 2.4 s tail with exponential GAIN; the release is linear GAIN,
/// because the fastest exponential does not reach zero in less than 25 ms.
#[test]
fn the_synth_bass_releases_as_the_soundfont_says() {
    let s = samples();
    let (_, _, gain) = s.envelope(38, 36).unwrap();
    assert_eq!(gain & 0xE0, sdsp::GAIN_LINEAR_DECREASE, "GAIN ${gain:02X}");
    let seconds = (64 * sdsp::PERIOD[(gain & 0x1F) as usize]) as f64 / sdsp::SAMPLE_RATE as f64;
    assert!(seconds < 0.1, "the release lasts {seconds:.3} s");
}

/// The piano (0) has no sustain —1440 centibels: it decays to silence— and
/// its decay gets shorter with the key. So the DSP's sustain level goes at
/// the very top (SL = 7, the decay phase ends immediately) and the sustain
/// rate changes between a low C and a high one: a higher rate is faster.
#[test]
fn the_piano_decays_differently_per_key_until_silent() {
    let s = samples();
    let (_, low, _) = s.envelope(0, 36).unwrap();
    let (_, high, _) = s.envelope(0, 84).unwrap();
    assert_eq!(
        (low >> 5, high >> 5),
        (7, 7),
        "ADSR2 {low:#04x} {high:#04x}"
    );
    assert!(high & 0x1F > low & 0x1F, "ADSR2 {low:#04x} {high:#04x}");
}

/// How far from equal temperament a voice sounds at its own root, in cents:
/// its loop's fundamental, as the DSP reads it, against the root's. By
/// autocorrelation, around the period it should have.
fn off(s: &Samples, program: u8, key: u8) -> f64 {
    let voice = s.font.voice(program, 12_000, key).unwrap().unwrap();
    let pcm = gunter::codec::decode(&voice.data);
    let looped = &pcm[voice.loop_block * 16..];
    let sound: Vec<f64> = looped
        .iter()
        .cycle()
        .take(6000)
        .map(|&v| v as f64)
        .collect();
    let expected = 440.0 * 2f64.powf((voice.root as f64 - 69.0) / 12.0);
    let mut period = voice.rate / expected;
    let at = |lag: usize| -> f64 {
        sound[lag..]
            .iter()
            .zip(&sound)
            .map(|(a, b)| a * b)
            .sum::<f64>()
            / (sound.len() - lag) as f64
    };
    // One period first, and then twice as many each time, which tells the
    // fraction: never so many that the next one over could be taken for it.
    let expected = period;
    let (mut many, mut within) = (1.0, 0.06);
    while period * many < 2000.0 {
        let around = period * many;
        let (low, high) = (around * (1.0 - within), around * (1.0 + within));
        let best = (low as usize..=high.ceil() as usize)
            .max_by(|&a, &b| at(a).total_cmp(&at(b)))
            .unwrap();
        let (l, c, r) = (at(best - 1), at(best), at(best + 1));
        period = (best as f64 + 0.5 * (l - r) / (l - 2.0 * c + r)) / many;
        within = f64::min(0.15 / many, 0.03);
        many *= 2.0;
    }
    1200.0 * (expected / period).log2()
}

/// Every voice sounds in tune at its root: the SoundFont says how far each
/// sample is from it, and that is taken out and not added. Until 2026-12-19 the
/// sign was the other way round, since the first version, and the error came
/// out doubled: the oboe 60 cents flat over a flute 94 sharp, a third over the
/// semitone between them, on notes of nine seconds. It was taro who had heard A Blurred
/// Line's `lufsorr` out of tune, and took it for the samples' low rate.
#[test]
fn every_voice_is_in_tune_at_its_root() {
    let s = samples();
    // Those with the largest corrections, both ways, and their keys: oboe,
    // flute, church organ, reed organ, alto sax, ocarina, synth voice, trumpet.
    let keys = [
        (68, 69),
        (68, 77),
        (73, 65),
        (73, 73),
        (73, 79),
        (19, 66),
        (20, 72),
        (65, 87),
        (79, 72),
        (54, 70),
        (56, 60),
    ];
    for (program, key) in keys {
        let cents = off(&s, program, key);
        assert!(
            cents.abs() < 2.0,
            "program {program}, key {key}: {cents:+.1} cents"
        );
    }
}

/// The standard kit is spread out, as in a GS synthesizer: the bass drum and
/// the snare in the middle, the hi-hat at one side and the ride at the
/// other, the toms from one to the other. And a piano is in the middle.
#[test]
fn the_kit_is_spread_out_and_the_piano_is_not() {
    let s = samples();
    let drum = |key: u8| s.font.pan(true, 0, key);
    assert_eq!((drum(36), drum(38)), (0.0, 0.0));
    assert!(drum(42) > 30.0 && drum(51) < -30.0);
    let toms: Vec<f64> = [41, 43, 45, 47, 48, 50].map(drum).to_vec();
    assert!(
        toms[0] < -40.0 && toms.is_sorted() && toms[5] > 40.0,
        "{toms:?}"
    );
    assert_eq!(s.font.pan(false, 0, 60), 0.0);
}

/// The six toms of the standard kit are one sample, and each key plays it at
/// its own pitch, from the lowest to the highest, going round while it fades:
/// until 2026-12-22 a roll down them was the highest one six times.
#[test]
fn the_six_toms_are_six() {
    let s = samples();
    let zone = |key: u8| s.font.hit_zone(0, key).unwrap();
    let toms: Vec<f64> = [41, 43, 45, 47, 48, 50]
        .map(|k| zone(k).transposed)
        .to_vec();
    assert_eq!(toms, [-16.0, -12.0, -9.0, -5.0, -2.0, 2.0]);
    let native = |key: u8| s.font.drum(0, key, NATIVE).unwrap().unwrap();
    assert_eq!(native(41).data, native(50).data, "in the ARAM they are one");
    assert!(native(41).loop_block > 0);
    assert!(zone(41).looped && zone(41).dies_out.unwrap() > 1.0);
    // And a bass drum is as it was recorded.
    assert_eq!((zone(36).transposed, zone(36).looped), (0.0, false));
}
