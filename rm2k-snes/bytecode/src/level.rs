//! How loud, how fast and how gradually a song starts, in the units
//! `OP_BGM` and `OP_SYSTEM_BGM` carry —and the map table of a map's own
//! song, which is the same thing without an opcode—.
//!
//! It lives here, next to the declarations, because three stages write it:
//! the event compiler for `PlayBGM` and `ChangeSystemBGM`, and the music's
//! stage for the song a map plays by its properties. Each writing its own
//! copy is how two of them would drift.

/// The video frames in a second, which is what a fade counts in: `irq_music`
/// ticks the level once per frame.
const FRAMES_PER_SECOND: i64 = 60;

/// The tempos the ROM plays at: the editor's range. What is asked for past it
/// is clamped.
pub const TEMPOS: std::ops::RangeInclusive<i64> = 50..=150;

/// A tempo as [`Level::step`].
pub fn tempo_step(tempo: i64) -> u16 {
    (256.0 * tempo.clamp(*TEMPOS.start(), *TEMPOS.end()) as f64 / 100.0).round() as u16
}

/// What is in the middle: the editor's default.
pub const CENTRED: i64 = 50;

/// The gain of each side of a **recording**, left first, at a balance:
/// easyrpg's curve for audio without MIDI messages —`ApplyLogVolume`—, where
/// the side away from the balance drops 6 dB every 10. Its tracks are made
/// with it; a MIDI's balance is [`side_drops`].
pub fn sides(balance: i64) -> [f64; 2] {
    let balance = balance.clamp(0, 100);
    let drop = |away: i64| 0.5012f64.powf(away.max(0) as f64 / 10.0);
    [drop(balance - CENTRED), drop(CENTRED - balance)]
}

/// How far a side of a **MIDI** drops under the other, as a gain, with the
/// balance `away` from the middle: RPG_RT moves every channel's pan by twice
/// that —see `at_balance` in rm2k-snes-audio's midi.rs—, and this is what the
/// law the stream's own pans are baked with, `volume` in its sdsp.rs, makes
/// of a channel that was at 64. From 32 on it is off.
///
/// Exact between the sides for a channel in the middle; one with a pan of its
/// own is scaled where RPG_RT moves it. And **the near side stays as written
/// where the law raises it**, 3 dB at the most: a voice and the mix have no
/// room for it, see rm2k-snes-audio's ceilings.rs.
pub fn pan_drop(away: i64) -> f64 {
    let pan = (64 - 2 * away).max(0) as f64;
    (pan / 128.0 * std::f64::consts::FRAC_PI_2).tan()
}

/// What the ROM works out a song's two sides with, on the SPC700, whose songs
/// are all MIDIs: [`pan_drop`] in 256ths, by how far from the middle the
/// balance is, 0 to 50. The first one does not fit in its byte, and the ROM
/// does not read it.
///
/// Until 2026-12-19 it was [`sides`], the curve for a recording: at 40 the far
/// side was 6 dB down instead of 4.4, and at 0 and 100 it was still heard.
pub fn side_drops() -> [u8; 51] {
    std::array::from_fn(|away| (256.0 * pan_drop(away as i64)).round().min(255.0) as u8)
}

/// An RM2k song's volume, tempo, balance and fade-in, in the console's units:
/// the volume as a gain in 128ths, the balance as it comes, the music frames
/// per video frame in 256ths and the fade-in's step per frame in 65536ths.
/// 100, 100 and 50 —the editor's defaults— with no fade are 128, 50, 256 and
/// 0: the song as written.
///
/// **The balance is not worked into a gain per side here**, as it was until
/// 2026-12-19: with the MSU-1 it picks the track, see `tempos.rs` in
/// rm2k-snes-audio. `bgm_level_set` works the sides out for the SPC700.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    pub volume: u8,
    pub balance: u8,
    pub step: u16,
    pub fade: u16,
}

impl Default for Level {
    fn default() -> Level {
        Level::WHOLE
    }
}

impl Level {
    /// The song as written.
    pub const WHOLE: Level = Level {
        volume: 128,
        balance: CENTRED as u8,
        step: 256,
        fade: 0,
    };

    /// From RM2k's `[fade-in in ms, volume, tempo, balance]`.
    ///
    /// * **The volume** is what easyrpg's MIDI path does, and the games'
    ///   songs are all MIDI: it scales each channel's CC7
    ///   —`AudioDecoderMidi::SetVolume` sends `channel_volumes[i] * volume`—.
    ///   The stream already went through that CC7 squared —see `volume` in
    ///   rm2k-snes-audio's sdsp.rs—, so a volume of 50 is a quarter of the
    ///   amplitude.
    /// * **The balance** goes as it is. On the SPC700 it is [`side_drops`]:
    ///   RPG_RT moves each channel's pan, which the stream already baked into
    ///   each voice, and scaling the sides by the same law is the cheap
    ///   approximation; few songs ask for a balance other than 50. With the
    ///   MSU-1 it picks the song's track, which is rendered with the pans
    ///   moved: `at_balance` in rm2k-snes-audio's `midi.rs`.
    /// * **The tempo** is the MIDI one, and the SPC700 plays nothing else: the
    ///   song goes faster or slower and the pitch stays —`AudioDecoderMidi` advances its clock by
    ///   `pitch / 100`—. It is clamped to the editor's range, 50 to 150,
    ///   which also keeps `irq_music` at two music frames at most per video
    ///   frame. With the MSU-1 it picks the song's track: see `tempos.rs` in
    ///   rm2k-snes-audio.
    /// * **The fade-in** is `ceil(65536 / frames)`, the same number
    ///   `OP_FADE_BGM` carries to fade out: the level goes up from zero by it
    ///   each frame, and the song reaches its volume **within** the frames
    ///   asked for. easyrpg clamps it to 10 seconds, and so does this.
    pub fn new(fade_ms: i64, volume: i64, tempo: i64, balance: i64) -> Level {
        let gain = (volume.clamp(0, 100) as f64 / 100.0).powi(2);
        Level {
            volume: (128.0 * gain).round() as u8,
            balance: balance.clamp(0, 100) as u8,
            step: tempo_step(tempo),
            fade: fade_step(fade_ms.clamp(0, 10_000)),
        }
    }

    /// The six bytes, in the order the opcodes and the map table carry them.
    pub fn bytes(&self) -> [u8; 6] {
        [
            self.volume,
            self.balance,
            self.step as u8,
            (self.step >> 8) as u8,
            self.fade as u8,
            (self.fade >> 8) as u8,
        ]
    }
}

/// How much a fade of `ms` milliseconds moves the level per frame, in
/// 65536ths: `ceil(65536 / frames)`, at least one frame. Zero milliseconds
/// is no fade, zero.
pub fn fade_step(ms: i64) -> u16 {
    if ms <= 0 {
        return 0;
    }
    let frames = (ms * FRAMES_PER_SECOND / 1000).max(1);
    (-((-0x10000i64).div_euclid(frames))).min(0xFFFF) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_song_as_written() {
        assert_eq!(Level::new(0, 100, 100, 50), Level::WHOLE);
    }

    #[test]
    fn seventy_percent_is_about_half_the_amplitude() {
        let l = Level::new(0, 70, 100, 50);
        assert_eq!((l.volume, l.balance, l.step, l.fade), (63, 50, 256, 0));
    }

    /// A recording's: 6 dB every 10, on the side away from the balance.
    #[test]
    fn the_side_away_from_the_balance_drops() {
        assert_eq!(sides(50), [1.0, 1.0]);
        assert_eq!(sides(40), [1.0, 0.5012]);
        assert_eq!(sides(60), [0.5012, 1.0]);
    }

    /// A MIDI's: at 40 its channels' pan is 44, and at 18 it is 0.
    #[test]
    fn a_midis_far_side_drops_by_the_pan_law() {
        let decibels = |away| 20.0 * pan_drop(away).log10();
        assert!((decibels(0)).abs() < 1e-9);
        assert!((decibels(10) + 4.45).abs() < 0.01, "{}", decibels(10));
        let drops = side_drops();
        assert_eq!((drops[1], drops[10]), (244, 153));
        assert!(drops[31] > 0);
        assert_eq!(drops[32..], [0; 19]);
    }

    #[test]
    fn a_second_of_fade_in_reaches_the_top_in_sixty_frames() {
        let step = Level::new(1000, 100, 100, 50).fade as u32;
        assert_eq!(step, 1093);
        assert!(step * 60 >= 0x10000 && step * 59 < 0x10000);
    }

    #[test]
    fn the_fade_in_is_clamped_to_ten_seconds() {
        assert_eq!(Level::new(20_000, 100, 100, 50).fade, fade_step(10_000));
        assert_eq!(fade_step(10_000), 110);
    }

    #[test]
    fn a_short_fade_is_one_frame() {
        assert_eq!(fade_step(1), 0xFFFF);
    }
}
