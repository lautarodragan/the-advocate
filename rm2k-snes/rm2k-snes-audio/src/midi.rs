//! A minimal MIDI file reader: the notes and the controllers that are heard.
//!
//! When each note starts and ends, on which channel and with which velocity,
//! the tempo changes, the first instrument of each channel, and the
//! controllers that change how an already sounding note sounds: volume
//! (CC7), pan (CC10), expression (CC11) and pitch bend, which are returned as
//! [`Control`]s. The sustain pedal (CC64) is not returned: it lengthens the
//! notes, which is what a synthesizer does with it. The rest —reverb,
//! chorus, modulation, NRPNs, aftertouch— is dropped.
//!
//! And the clock: [`timeline`] turns ticks into frames of 60 Hz, which is
//! the unit everything downstream counts in.

use crate::fail::{Bad, Result};
use std::collections::{BTreeMap, HashMap};

const NOTE_OFF: u8 = 0x80;
const NOTE_ON: u8 = 0x90;
const CONTROL: u8 = 0xB0;
const PROGRAM: u8 = 0xC0;
const BEND_STATUS: u8 = 0xE0;
const META: u8 = 0xFF;
const TEMPO: u8 = 0x51;
const END_OF_TRACK: u8 = 0x2F;
/// The standard's channel 10, counting from zero.
pub const DRUM_CHANNEL: u8 = 9;

/// The controllers that are returned, with their General MIDI number.
pub const VOLUME: u16 = 7;
pub const PAN: u16 = 10;
pub const EXPRESSION: u16 = 11;
/// Pitch bend is not a controller, but it travels the same way: it is
/// numbered outside the CC range so it does not clash with any of them. Its
/// value already comes in semitones, with the channel's range applied.
pub const BEND: u16 = 0x100;

/// The value a channel has before the MIDI says anything: General MIDI's,
/// which are fluidsynth's.
pub fn default_of(number: u16) -> f64 {
    match number {
        VOLUME => 100.0,
        PAN => 64.0,
        EXPRESSION => 127.0,
        _ => 0.0,
    }
}

const SUSTAIN: u8 = 64;
// What the pitch bend range needs: RPN 0 is selected with CC101 and CC100 at
// zero, and the value arrives through CC6 (semitones) and CC38 (cents).
// CC99 and CC98 select an NRPN, and from then on CC6 no longer belongs to
// the RPN.
const DATA_MSB: u8 = 6;
const DATA_LSB: u8 = 38;
const NRPN_LSB: u8 = 98;
const NRPN_MSB: u8 = 99;
const RPN_LSB: u8 = 100;
const RPN_MSB: u8 = 101;
const RAW_CONTROLLERS: [u8; 10] = [
    VOLUME as u8,
    PAN as u8,
    EXPRESSION as u8,
    SUSTAIN,
    DATA_MSB,
    DATA_LSB,
    NRPN_LSB,
    NRPN_MSB,
    RPN_LSB,
    RPN_MSB,
];
/// Semitones: General MIDI's, as long as nobody changes it.
const BEND_RANGE: f64 = 2.0;

/// One tick per frame: the unit in which the port counts time.
pub const TICKS_PER_SECOND: i64 = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub start: i64,
    pub end: i64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    /// The program its channel had when it started, if it is a hit: which
    /// drum kit it belongs to. 0, the standard one, for a melodic note.
    pub kit: u8,
}

impl Note {
    pub fn new(start: i64, end: i64, channel: u8, pitch: u8, velocity: u8) -> Note {
        Note {
            start,
            end,
            channel,
            pitch,
            velocity,
            kit: 0,
        }
    }
}

/// A controller that changes on a channel: `number` is [`VOLUME`], [`PAN`],
/// [`EXPRESSION`] or [`BEND`].
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub start: i64,
    pub channel: u8,
    pub number: u16,
    pub value: f64,
}

/// What a MIDI file says, in ticks.
#[derive(Clone, Debug)]
pub struct Midi {
    pub notes: Vec<Note>,
    /// (tick, microseconds per quarter note).
    pub tempos: Vec<(i64, i64)>,
    pub division: i64,
    /// The first program of each channel.
    pub programs: BTreeMap<u8, u8>,
    pub controls: Vec<Control>,
    /// Where RPG_RT's loop goes: see [`Bounds`].
    pub bounds: Bounds,
}

/// What RPG_RT's loop needs from the file, in ticks, as easyrpg-player
/// reads it (`midisequencer.cpp`): the song ends at the **file's last
/// event** —the end-of-track of its longest track, not its last note—,
/// goes back to the last CC111 of any channel or to the start if there is
/// none, and the first time starts at the first [`Mark`]. See
/// [`Midi::rm2k_loop`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bounds {
    /// Where each track ends: its end-of-track, or its last event.
    pub ends: Vec<i64>,
    /// The last CC111, which is the one RPG_RT keeps.
    pub loop_tick: Option<i64>,
    /// The first [`Mark`] in the order the sequencer reads them: by tick,
    /// and with a tie, the earlier track.
    pub first: Option<(i64, Mark)>,
    /// The deltas written in more than four bytes, which the standard does
    /// not allow and fluidsynth refuses —the whole file, rendering
    /// silence—. See [`for_fluidsynth`].
    pub long_deltas: Vec<LongDelta>,
    /// Where each tempo change keeps its three bytes, in the file: what
    /// [`at_tempo`] writes over.
    pub tempo_bytes: Vec<usize>,
    /// Whether one of them is at tick 0.
    pub sets_the_tempo_at_the_start: bool,
    /// Where each CC10 keeps its value, and where each SysEx that puts every
    /// channel back as it powers on ends: what [`at_balance`] writes over,
    /// and after.
    pub pan_bytes: Vec<usize>,
    pub resets: Vec<usize>,
}

/// A delta of more than four bytes: where it is in the file, how long it
/// is, and whether what follows it is an end-of-track.
///
/// Vampires Dawn has three MIDIs (`6`, `legaia_end`, `1-00 reset`), all
/// "Generated by Quart" with a Soft Karaoke track, whose end-of-track
/// comes after a five-byte delta that is a negative number in 32 bits
/// —-384 ticks in `6.mid`—. easyrpg-player reads it as a tick past 2^31
/// microseconds, which does not fit its `int` and sorts last: the song ends
/// at its other tracks' end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongDelta {
    pub at: usize,
    pub length: usize,
    pub end_of_track: bool,
}

/// The longest a delta can be, by the standard: 28 bits.
const DELTA_BYTES: usize = 4;

/// What decides where the first pass starts: see [`Midi::rm2k_loop`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// A note-on, also with velocity 0.
    Note,
    /// A CC111.
    Loop,
    /// A SysEx that starts with `F0`; the `F7` ones easyrpg drops.
    SysEx,
}

/// RPG_RT's loop in seconds: see [`Midi::rm2k_loop`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    /// Where the first pass starts.
    pub start: f64,
    /// Where it goes back to on reaching `end`.
    pub to: f64,
    pub end: f64,
}

/// The loop control: a CC111, on any channel.
const LOOP_CONTROLLER: u8 = 111;

fn varlen(data: &[u8], mut pos: usize) -> Result<(i64, usize)> {
    let mut value: i64 = 0;
    loop {
        let byte = *data.get(pos).ok_or_else(truncated)?;
        pos += 1;
        value = (value << 7) | (byte & 0x7F) as i64;
        if byte & 0x80 == 0 {
            return Ok((value, pos));
        }
    }
}

fn truncated() -> Bad {
    Bad::new("the MIDI ends in the middle of an event")
}

fn at(data: &[u8], pos: usize) -> Result<u8> {
    data.get(pos).copied().ok_or_else(truncated)
}

/// A raw controller: (tick, channel, number, value), resolved later with
/// all the tracks together.
type Raw = (i64, u8, u16, i64);

/// Walks a track collecting notes, tempos and instruments, in ticks.
///
/// The controllers go raw into `raw` and are resolved later with all the
/// tracks together: a channel spreads its events over several tracks, so the
/// bend range or the pedal one track chose is used by another.
fn track(
    data: &[u8],
    mut pos: usize,
    end: usize,
    notes: &mut Vec<Note>,
    tempos: &mut Vec<(i64, i64)>,
    programs: &mut BTreeMap<u8, u8>,
    kits: &mut Vec<(i64, u8)>,
    raw: &mut Vec<Raw>,
    bounds: &mut Bounds,
) -> Result<()> {
    let mut time: i64 = 0;
    let mut end_of_track = None;
    // Only the track's first mark: it is the earliest of this track, and a
    // later track only wins with an earlier tick.
    let mark = |time: i64, kind: Mark, bounds: &mut Bounds| {
        if bounds.first.is_none_or(|(t, _)| time < t) {
            bounds.first = Some((time, kind));
        }
    };
    let mut status: u8 = 0;
    // (channel, pitch) -> index in `notes` of the note sounding there.
    let mut sounding: Vec<((u8, u8), usize)> = Vec::new();

    while pos < end {
        let (delta, p) = varlen(data, pos)?;
        if p - pos > DELTA_BYTES {
            bounds.long_deltas.push(LongDelta {
                at: pos,
                length: p - pos,
                end_of_track: data.get(p..p + 2) == Some(&[META, END_OF_TRACK]),
            });
        }
        pos = p;
        time += delta;
        if pos >= end {
            break; // the track ends right after the last delta
        }
        if at(data, pos)? & 0x80 != 0 {
            status = at(data, pos)?;
            pos += 1;
        }
        // Otherwise it is "running status": the last one repeats and the byte
        // is already data.
        let (kind, channel) = (status & 0xF0, status & 0x0F);

        if status == META {
            let meta = at(data, pos)?;
            let (length, p) = varlen(data, pos + 1)?;
            pos = p;
            if meta == TEMPO {
                let bytes = &data[pos.min(data.len())..(pos + 3).min(data.len())];
                let us = bytes.iter().fold(0i64, |v, &b| v << 8 | b as i64);
                tempos.push((time, us));
                if length == 3 && pos + 3 <= data.len() {
                    bounds.tempo_bytes.push(pos);
                    bounds.sets_the_tempo_at_the_start |= time == 0;
                }
            }
            if meta == END_OF_TRACK && end_of_track.is_none() {
                end_of_track = Some(time);
            }
            pos += length as usize;
        } else if status == 0xF0 || status == 0xF7 {
            if status == 0xF0 {
                mark(time, Mark::SysEx, bounds);
            }
            let (length, p) = varlen(data, pos)?;
            pos = p + length as usize;
            if status == 0xF0 && data.get(p..pos).is_some_and(is_reset) {
                bounds.resets.push(pos);
            }
        } else if kind == NOTE_ON || kind == NOTE_OFF {
            let (pitch, velocity) = (at(data, pos)?, at(data, pos + 1)?);
            pos += 2;
            if kind == NOTE_ON {
                mark(time, Mark::Note, bounds);
            }
            let key = (channel, pitch);
            let here = sounding.iter().position(|(k, _)| *k == key);
            if kind == NOTE_ON && velocity != 0 {
                if let Some(i) = here {
                    notes[sounding[i].1].end = time;
                    sounding.remove(i);
                }
                notes.push(Note::new(time, time, channel, pitch, velocity));
                sounding.push((key, notes.len() - 1));
            } else if let Some(i) = here {
                notes[sounding[i].1].end = time;
                sounding.remove(i);
            }
        } else if kind == PROGRAM {
            // The first one of each channel.
            let program = at(data, pos)?;
            programs.entry(channel).or_insert(program);
            if channel == DRUM_CHANNEL {
                kits.push((time, program));
            }
            pos += 1;
        } else if kind == 0xD0 {
            pos += 1; // channel aftertouch
        } else if kind == CONTROL {
            let number = at(data, pos)?;
            if number == LOOP_CONTROLLER {
                mark(time, Mark::Loop, bounds);
                bounds.loop_tick = Some(bounds.loop_tick.map_or(time, |t| t.max(time)));
            }
            if number as u16 == PAN && pos + 1 < data.len() {
                bounds.pan_bytes.push(pos + 1);
            }
            if RAW_CONTROLLERS.contains(&number) {
                raw.push((time, channel, number as u16, at(data, pos + 1)? as i64));
            }
            pos += 2;
        } else if kind == BEND_STATUS {
            let value = (at(data, pos)? as i64 | (at(data, pos + 1)? as i64) << 7) - 8192;
            raw.push((time, channel, BEND, value));
            pos += 2;
        } else {
            pos += 2; // the rest are two bytes
        }
    }

    for (_, i) in sounding {
        notes[i].end = time;
    }
    bounds.ends.push(end_of_track.unwrap_or(time));
    Ok(())
}

/// The raw controllers of all the tracks, in time order, to [`Control`]s:
/// the bend to semitones with its channel's range, and the pedal applied to
/// the notes.
fn controls(mut raw: Vec<Raw>, notes: &mut [Note]) -> Vec<Control> {
    raw.sort_by_key(|e| e.0);
    let mut out = Vec::new();
    // channel -> the selected (is RPN, MSB, LSB)
    let mut param: HashMap<u8, (bool, i64, i64)> = HashMap::new();
    let mut semitones: HashMap<u8, f64> = HashMap::new();
    // channel -> [(down, up)], in the order the pedal went up
    let mut pedal: Vec<(u8, Vec<(i64, i64)>)> = Vec::new();
    // channel -> when it went down, in the order it did
    let mut down: Vec<(u8, i64)> = Vec::new();

    fn pedal_of(pedal: &mut Vec<(u8, Vec<(i64, i64)>)>, channel: u8) -> &mut Vec<(i64, i64)> {
        let i = match pedal.iter().position(|(c, _)| *c == channel) {
            Some(i) => i,
            None => {
                pedal.push((channel, Vec::new()));
                pedal.len() - 1
            }
        };
        &mut pedal[i].1
    }

    for (time, channel, number, value) in raw {
        let range = *semitones.get(&channel).unwrap_or(&BEND_RANGE);
        if number == BEND {
            out.push(Control {
                start: time,
                channel,
                number: BEND,
                value: value as f64 / 8192.0 * range,
            });
        } else if number == VOLUME || number == PAN || number == EXPRESSION {
            out.push(Control {
                start: time,
                channel,
                number,
                value: value as f64,
            });
        } else if number == SUSTAIN as u16 {
            let is_down = down.iter().position(|(c, _)| *c == channel);
            if value >= 64 && is_down.is_none() {
                down.push((channel, time));
            } else if value < 64 {
                if let Some(i) = is_down {
                    let (_, when) = down.remove(i);
                    pedal_of(&mut pedal, channel).push((when, time));
                }
            }
        } else if [RPN_MSB, RPN_LSB, NRPN_MSB, NRPN_LSB].contains(&(number as u8)) {
            let number = number as u8;
            let rpn = number == RPN_MSB || number == RPN_LSB;
            // Unselected, both are 127: the "null" RPN. Measured with
            // fluidsynth: a CC101 at 0 without its CC100 does not touch the
            // range.
            let mut selected = *param.get(&channel).unwrap_or(&(rpn, 127, 127));
            if selected.0 != rpn {
                selected = (rpn, 127, 127);
            }
            let msb = if number == RPN_MSB || number == NRPN_MSB {
                value
            } else {
                selected.1
            };
            let lsb = if number == RPN_LSB || number == NRPN_LSB {
                value
            } else {
                selected.2
            };
            param.insert(channel, (rpn, msb, lsb));
        } else if param.get(&channel) == Some(&(true, 0, 0)) {
            // RPN 0, the bend range. **No cap**: a song can ask for 95
            // semitones and fluidsynth honors them —measured—; a GS
            // synthesizer would cap it at 24. This follows fluidsynth, which
            // is what the result is compared against.
            let whole = range.trunc();
            let fraction = range - whole;
            if number == DATA_MSB as u16 {
                semitones.insert(channel, value as f64 + fraction);
            } else {
                semitones.insert(channel, whole + value as f64 / 100.0);
            }
        }
    }

    if !down.is_empty() || !pedal.is_empty() {
        // A note released with the pedal down keeps sounding until it goes
        // up, or until the same key is played again. If it never goes up,
        // until the end of the song.
        let song_end = notes.iter().map(|n| n.end).max().unwrap_or(0);
        for (channel, time) in down {
            pedal_of(&mut pedal, channel).push((time, song_end));
        }
        let mut next_start: HashMap<(u8, u8), i64> = HashMap::new();
        let mut order: Vec<usize> = (0..notes.len()).collect();
        order.sort_by_key(|&i| -notes[i].start);
        for i in order {
            let key = (notes[i].channel, notes[i].pitch);
            if let Some((_, spans)) = pedal.iter().find(|(c, _)| *c == notes[i].channel) {
                for &(down_at, up_at) in spans {
                    if down_at < notes[i].end && notes[i].end < up_at {
                        notes[i].end = up_at.min(*next_start.get(&key).unwrap_or(&up_at));
                        break;
                    }
                }
            }
            next_start.insert(key, notes[i].start);
        }
    }
    out
}

fn u16_be(data: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_be_bytes([
        *data.get(at).ok_or_else(truncated)?,
        *data.get(at + 1).ok_or_else(truncated)?,
    ]))
}

fn u32_be(data: &[u8], at: usize) -> Result<u32> {
    Ok(((u16_be(data, at)? as u32) << 16) | u16_be(data, at + 2)? as u32)
}

/// Reads a MIDI file's bytes. `name` only goes into the error messages.
pub fn parse(data: &[u8], name: &str) -> Result<Midi> {
    if data.get(..4) != Some(b"MThd") {
        return Err(Bad::new(format!("{name} is not a MIDI file")));
    }
    let header = u32_be(data, 4)? as usize;
    let tracks = u16_be(data, 10)?;
    let division = u16_be(data, 12)?;
    if division & 0x8000 != 0 {
        return Err(Bad::new(format!(
            "{name}: MIDI with SMPTE division, not supported"
        )));
    }

    let (mut notes, mut tempos, mut programs, mut raw) =
        (Vec::new(), Vec::new(), BTreeMap::new(), Vec::new());
    let mut kits: Vec<(i64, u8)> = Vec::new();
    let mut bounds = Bounds::default();
    let mut pos = 8 + header;
    for _ in 0..tracks {
        if data.get(pos..pos + 4) != Some(b"MTrk") {
            break;
        }
        let length = u32_be(data, pos + 4)? as usize;
        track(
            data,
            pos + 8,
            pos + 8 + length,
            &mut notes,
            &mut tempos,
            &mut programs,
            &mut kits,
            &mut raw,
            &mut bounds,
        )
        .map_err(|e| Bad::new(format!("{name}: {e}")))?;
        pos += 8 + length;
    }

    let controls = controls(raw, &mut notes);
    // Every track's together, as the controllers: the program may change on
    // one track and the hits be on another. Unlike a melodic channel's, every
    // change counts and not only the first: a medley changes its kit halfway.
    kits.sort_by_key(|k| k.0);
    for n in notes.iter_mut().filter(|n| n.channel == DRUM_CHANNEL) {
        let before = kits.partition_point(|k| k.0 <= n.start);
        n.kit = before.checked_sub(1).map_or(0, |i| kits[i].1);
    }
    notes.sort_by_key(|n| (n.start, n.pitch));
    if tempos.is_empty() {
        tempos.push((0, 500000));
    }
    Ok(Midi {
        notes,
        tempos,
        division: division as i64,
        programs,
        controls,
        bounds,
    })
}

impl Midi {
    /// Where RPG_RT starts, loops and ends this song, in seconds, as
    /// easyrpg-player measured it (`get_start_skipping_silence` in
    /// `midisequencer.cpp`, `audio_decoder_midi.cpp`).
    ///
    /// The first pass skips the silence before the first note, but
    /// "rewinds a little": a quarter note's microseconds over 2.1, which
    /// easyrpg found by experiment. A CC111 before the first note starts
    /// there, rewound the same; a SysEx before it starts at 0. On reaching
    /// the end it goes back to the CC111 **without** rewinding, or to 0.
    pub fn rm2k_loop(&self) -> Loop {
        let clock = Clock::new(&self.tempos, self.division);
        let start = match self.bounds.first {
            Some((tick, Mark::Note | Mark::Loop)) => {
                (clock.seconds(tick) - clock.tempo(tick) as f64 / 2.1 / 1e6).max(0.0)
            }
            Some((_, Mark::SysEx)) | None => 0.0,
        };
        Loop {
            start,
            to: self.bounds.loop_tick.map_or(0.0, |t| clock.seconds(t)),
            // easyrpg keeps an event's time in an `int` of microseconds: a
            // track's end past it is a broken delta —see [`LongDelta`]— and
            // does not end the song.
            end: self
                .bounds
                .ends
                .iter()
                .map(|&t| clock.seconds(t))
                .filter(|&s| s * 1e6 <= i32::MAX as f64)
                .fold(0.0, f64::max),
        }
    }
}

/// The MIDI played at RM2k's `tempo`, 100 being as written: faster or slower
/// at the same pitch, as easyrpg-player does by running the clock at
/// `pitch / 100` (`AudioDecoderMidi::Update`). `midi` is `data`, parsed.
///
/// Every tempo change is scaled, so a song that has several keeps them in
/// proportion, and the render is cut where the scaled file says. A song that
/// does not set a tempo at its start plays at the standard's 120 beats per
/// minute until it does, so one is written there for it.
///
/// An error for a tempo too slow for the three bytes it is written in: less
/// than a beat every 16.7 seconds.
pub fn at_tempo(data: &[u8], midi: &Midi, tempo: i64) -> std::result::Result<Vec<u8>, String> {
    let scaled = |us: i64| -> std::result::Result<[u8; 3], String> {
        let us = (us * 100 + tempo / 2) / tempo;
        match (us as u32).to_be_bytes() {
            [0, bytes @ ..] if us <= 0xFF_FFFF => Ok(bytes),
            _ => Err(format!(
                "a beat of {us} us does not fit in a MIDI's tempo change"
            )),
        }
    };
    let mut out = data.to_vec();
    for &at in &midi.bounds.tempo_bytes {
        let us = data[at..at + 3].iter().fold(0, |v, &b| v << 8 | b as i64);
        out[at..at + 3].copy_from_slice(&scaled(us)?);
    }
    if !midi.bounds.sets_the_tempo_at_the_start {
        // Before the first track's first event, with a delta of zero, and
        // that track's length with it.
        let body = 8 + u32_be(data, 4).map_err(|e| e.to_string())? as usize + 8;
        let length = u32_be(data, body - 4).map_err(|e| e.to_string())?;
        let mut change = vec![0, META, TEMPO, 3];
        change.extend(scaled(500_000)?);
        out[body - 4..body].copy_from_slice(&(length + change.len() as u32).to_be_bytes());
        out.splice(body..body, change);
    }
    Ok(out)
}

/// Whether a SysEx —what follows its `F0` and its length— makes a synthesizer
/// start over, pans included: GM's system on, GS's reset and XG's. They are
/// the ones fluidsynth obeys.
fn is_reset(sysex: &[u8]) -> bool {
    matches!(
        sysex,
        [0x7E, _, 0x09, 0x01 | 0x03, ..]
            | [0x41, _, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00, ..]
            | [0x43, _, 0x4C, 0x00, 0x00, 0x7E, 0x00, ..]
    )
}

/// The MIDI played at RM2k's `balance`, 50 being as written: every channel's
/// pan moved by twice what the balance is from the middle, and held inside
/// its 0 to 127. **It is what RPG_RT sends**, measured on 2026-12-19 with the
/// 2000 runtime and a MIDI device that writes down its messages: a CC10 of 64
/// plus that to the sixteen channels as the song starts, and the same added to
/// each one the song says. `AudioDecoderMidi::ChannelPan` in easyrpg-player
/// is the same sum. `midi` is `data`, parsed.
pub fn at_balance(data: &[u8], midi: &Midi, balance: i64) -> std::result::Result<Vec<u8>, String> {
    let moved = |pan: i64| (pan + 2 * (balance - 50)).clamp(0, 127) as u8;
    let mut out = data.to_vec();
    for &at in &midi.bounds.pan_bytes {
        out[at] = moved(data[at].into());
    }
    // With a delta of zero, before the first track's first event, and after
    // each reset, which would undo them.
    let starts: Vec<u8> = (0..16)
        .flat_map(|channel| [0, CONTROL | channel, PAN as u8, moved(64)])
        .collect();
    let mut body = 8 + u32_be(data, 4).map_err(|e| e.to_string())? as usize + 8;
    let mut places = midi.bounds.resets.clone();
    places.push(body);
    // From the last chunk to the first, so that each length is still where it
    // was; `body` is where a chunk's events start.
    let mut chunks = Vec::new();
    while body <= data.len() {
        let length = u32_be(data, body - 4).map_err(|e| e.to_string())? as usize;
        chunks.push((body, length));
        body += length + 8;
    }
    for (body, length) in chunks.into_iter().rev() {
        let mut here: Vec<usize> = places
            .iter()
            .copied()
            .filter(|&at| at >= body && at <= body + length)
            .collect();
        here.sort_unstable();
        for &at in here.iter().rev() {
            out.splice(at..at, starts.iter().copied());
        }
        let longer = (length + here.len() * starts.len()) as u32;
        out[body - 4..body].copy_from_slice(&longer.to_be_bytes());
    }
    Ok(out)
}

/// The MIDI as fluidsynth can read it: None if it already can, the bytes
/// with every [`LongDelta`] written as a zero if each one only comes
/// before an end-of-track, and an error naming the first other one.
///
/// A zero is what easyrpg's reading amounts to for those: the track ends
/// without changing when the song does. Before another event it would move
/// the event, so that is not repaired.
pub fn for_fluidsynth(data: &[u8], midi: &Midi) -> std::result::Result<Option<Vec<u8>>, String> {
    let long = &midi.bounds.long_deltas;
    if long.is_empty() {
        return Ok(None);
    }
    if let Some(d) = long.iter().find(|d| !d.end_of_track) {
        return Err(format!(
            "a delta of {} bytes at byte {} that is not before an end-of-track",
            d.length, d.at
        ));
    }
    // Chunk by chunk, so each MTrk's length can be written again.
    let header = u32_be(data, 4).map_err(|e| e.to_string())? as usize;
    let mut out = data[..(8 + header).min(data.len())].to_vec();
    let mut pos = 8 + header;
    while pos + 8 <= data.len() {
        let length = u32_be(data, pos + 4).map_err(|e| e.to_string())? as usize;
        let (body, end) = (pos + 8, (pos + 8).saturating_add(length).min(data.len()));
        let mut chunk = Vec::with_capacity(end - body);
        let mut at = body;
        for d in long.iter().filter(|d| body <= d.at && d.at < end) {
            chunk.extend_from_slice(&data[at..d.at]);
            chunk.push(0);
            at = d.at + d.length;
        }
        chunk.extend_from_slice(&data[at.min(end)..end]);
        out.extend_from_slice(&data[pos..pos + 4]);
        out.extend_from_slice(&(chunk.len() as u32).to_be_bytes());
        out.extend(chunk);
        pos = end;
    }
    out.extend_from_slice(&data[pos.min(data.len())..]);
    Ok(Some(out))
}

/// Reads a MIDI file.
pub fn read(path: &std::path::Path) -> Result<Midi> {
    let data = std::fs::read(path).map_err(|e| Bad::new(format!("{}: {e}", path.display())))?;
    parse(&data, &path.display().to_string())
}

/// Turns MIDI ticks into frames, with the tempo applied.
pub struct Clock {
    /// (tick, second, microseconds per quarter note from there on).
    marks: Vec<(i64, f64, i64)>,
    division: i64,
}

impl Clock {
    pub fn new(tempos: &[(i64, i64)], division: i64) -> Clock {
        let mut sorted = tempos.to_vec();
        sorted.sort();
        let mut marks = vec![(0, 0.0, sorted[0].1)];
        for &(tick, us) in &sorted[1..] {
            let (last_tick, last_second, last_us) = *marks.last().unwrap();
            marks.push((
                tick,
                last_second + (tick - last_tick) as f64 / division as f64 * last_us as f64 / 1e6,
                us,
            ));
        }
        Clock { marks, division }
    }

    fn mark(&self, tick: i64) -> (i64, f64, i64) {
        *self
            .marks
            .iter()
            .rev()
            .find(|m| m.0 <= tick)
            .unwrap_or(&self.marks[0])
    }

    pub fn seconds(&self, tick: i64) -> f64 {
        let (base_tick, base_second, us) = self.mark(tick);
        base_second + (tick - base_tick) as f64 / self.division as f64 * us as f64 / 1e6
    }

    /// Microseconds per quarter note at `tick`.
    pub fn tempo(&self, tick: i64) -> i64 {
        self.mark(tick).2
    }

    pub fn frame(&self, tick: i64) -> i64 {
        (self.seconds(tick) * TICKS_PER_SECOND as f64).round() as i64
    }
}

/// Converts the notes and the controllers from ticks to frames. Returns
/// how long the song lasts: the end of its last note.
pub fn timeline(midi: &mut Midi) -> i64 {
    let clock = Clock::new(&midi.tempos, midi.division);
    for note in &mut midi.notes {
        note.start = clock.frame(note.start);
        note.end = clock.frame(note.end);
        note.end = note.end.max(note.start + 1);
    }
    for control in &mut midi.controls {
        control.start = clock.frame(control.start);
    }
    midi.notes.iter().map(|n| n.end).max().unwrap_or(0)
}

/// How long each number of simultaneous spans plays, in frames: {how many:
/// frames}. A span is (start, end).
pub fn note_time(spans: &[(i64, i64)]) -> BTreeMap<i64, i64> {
    let mut edges: BTreeMap<i64, i64> = BTreeMap::new();
    for &(start, end) in spans {
        if end > start {
            *edges.entry(start).or_default() += 1;
            *edges.entry(end).or_default() -= 1;
        }
    }
    let mut out: BTreeMap<i64, i64> = BTreeMap::new();
    let (mut playing, mut previous) = (0, None);
    for (&at, &change) in &edges {
        if let Some(p) = previous {
            if playing > 0 {
                *out.entry(playing).or_default() += at - p;
            }
        }
        playing += change;
        previous = Some(at);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-track MIDI, format 0, 96 ticks per quarter note.
    fn midi(events: &[(u32, &[u8])]) -> Vec<u8> {
        fn varlen(mut n: u32) -> Vec<u8> {
            let mut b = vec![(n & 0x7F) as u8];
            n >>= 7;
            while n != 0 {
                b.insert(0, (n & 0x7F) as u8 | 0x80);
                n >>= 7;
            }
            b
        }
        let mut track: Vec<u8> = Vec::new();
        for (delta, bytes) in events {
            track.extend(varlen(*delta));
            track.extend_from_slice(bytes);
        }
        track.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
        let mut data = b"MThd".to_vec();
        data.extend(6u32.to_be_bytes());
        data.extend(0u16.to_be_bytes());
        data.extend(1u16.to_be_bytes());
        data.extend(96u16.to_be_bytes());
        data.extend(b"MTrk");
        data.extend((track.len() as u32).to_be_bytes());
        data.extend(track);
        data
    }

    fn bend(fraction_of_range: f64, channel: u8) -> [u8; 3] {
        let value = (fraction_of_range * 8192.0) as i64 + 8192;
        [0xE0 | channel, (value & 0x7F) as u8, (value >> 7) as u8]
    }

    /// The range is selected with CC101 and CC100 at zero and arrives
    /// through CC6. A CC101 alone is not enough —measured with fluidsynth: a
    /// song that sends CC101 and CC6 at 64 without CC100 keeps its bend at 2
    /// semitones—.
    #[test]
    fn the_bend_range_needs_a_whole_rpn_0() {
        let b0 = bend(0.5, 0);
        let b1 = bend(0.5, 1);
        let data = midi(&[
            (0, &[0xB0, 101, 0]),
            (0, &[0xB0, 6, 64]),
            (0, &b0),
            (0, &[0xB1, 101, 0]),
            (0, &[0xB1, 100, 0]),
            (0, &[0xB1, 6, 12]),
            (0, &b1),
            (0, &[0x90, 60, 100]),
            (96, &[0x80, 60, 0]),
        ]);
        let m = parse(&data, "t.mid").unwrap();
        let bends: Vec<(u8, f64)> = m
            .controls
            .iter()
            .filter(|c| c.number == BEND)
            .map(|c| (c.channel, c.value))
            .collect();
        assert_eq!(bends, [(0, 1.0), (1, 6.0)]);
    }

    /// CC64: the note released with the pedal down goes on until the pedal
    /// comes up.
    /// A hit is of the kit its channel has when it starts, whichever track the
    /// program change is on, and a change halfway counts. A melodic channel's
    /// programs are not a kit.
    #[test]
    fn a_hit_is_of_the_kit_its_channel_has_when_it_starts() {
        let drum = |key: u8| [0x99, key, 100];
        let mut data = midi(&[
            (0, &drum(36)),
            (0, &[0x90, 60, 100]),
            (96, &drum(38)),
            (96, &drum(36)),
            (96, &drum(38)),
        ]);
        let changes = midi(&[(0, &[0xC0, 5]), (96, &[0xC9, 16]), (120, &[0xC9, 0])]);
        // Two tracks: the second MIDI's, after the first's.
        data[9] = 1;
        data[11] = 2;
        data.extend(&changes[14..]);
        let m = parse(&data, "t.mid").unwrap();
        let kits: Vec<(i64, u8, u8)> = m.notes.iter().map(|n| (n.start, n.pitch, n.kit)).collect();
        assert_eq!(
            kits,
            [
                (0, 36, 0),
                (0, 60, 0),
                (96, 38, 16),
                (192, 36, 16),
                (288, 38, 0)
            ]
        );
    }

    #[test]
    fn a_note_released_with_the_pedal_down_lasts_until_it_comes_up() {
        let data = midi(&[
            (0, &[0xB0, 64, 127]),
            (0, &[0x90, 60, 100]),
            (96, &[0x80, 60, 0]),
            (96, &[0xB0, 64, 0]),
            (0, &[0x90, 62, 100]),
            (96, &[0x80, 62, 0]),
        ]);
        let m = parse(&data, "t.mid").unwrap();
        let ends: Vec<(u8, i64, i64)> = m.notes.iter().map(|n| (n.pitch, n.start, n.end)).collect();
        assert_eq!(ends, [(60, 0, 192), (62, 192, 288)]);
    }

    #[test]
    fn the_clock_follows_the_tempo_changes() {
        // 96 ticks per quarter note: at 500000 us a quarter is half a second,
        // 30 frames; after the change to 250000, 15.
        let clock = Clock::new(&[(0, 500000), (96, 250000)], 96);
        assert_eq!(clock.frame(96), 30);
        assert_eq!(clock.frame(192), 45);
    }

    /// `hzstream`'s shape: no CC111, the first note a hair after 0 and the
    /// end-of-track after the last note. RPG_RT ends at the end-of-track
    /// and loops to 0; the rewind of a quarter over 2.1 takes the start
    /// back to 0.
    #[test]
    fn the_loop_ends_at_the_end_of_track_not_at_the_last_note() {
        let data = midi(&[
            (3, &[0x90, 60, 100]),
            (93, &[0x80, 60, 0]),
            (0, &[0xFF, 0x2F, 0x00]),
        ]);
        let m = parse(&data, "t.mid").unwrap();
        assert_eq!(
            m.bounds,
            Bounds {
                ends: vec![96],
                loop_tick: None,
                first: Some((3, Mark::Note)),
                ..Default::default()
            }
        );
        let l = m.rm2k_loop();
        assert_eq!((l.start, l.to, l.end), (0.0, 0.0, 0.5));

        // Two quarters of silence after the last note: they are part of the
        // song, and the end-of-track says so.
        let data = midi(&[
            (0, &[0x90, 60, 100]),
            (96, &[0x80, 60, 0]),
            (192, &[0xFF, 0x2F, 0x00]),
        ]);
        assert_eq!(parse(&data, "t.mid").unwrap().rm2k_loop().end, 1.5);
    }

    /// Two quarters of silence before the first note: the first pass skips
    /// them but for 500000 / 2.1 microseconds.
    #[test]
    fn the_first_pass_skips_the_silence_but_rewinds_a_little() {
        let data = midi(&[(192, &[0x90, 60, 100]), (96, &[0x80, 60, 0])]);
        let l = parse(&data, "t.mid").unwrap().rm2k_loop();
        assert_eq!(l.start, 1.0 - 500000.0 / 2.1 / 1e6);
        assert_eq!((l.to, l.end), (0.0, 1.5));
    }

    /// A SysEx before the first note: RPG_RT does not skip anything.
    #[test]
    fn a_sysex_before_the_first_note_starts_at_zero() {
        let data = midi(&[
            (96, &[0xF0, 0x05, 0x7E, 0x7F, 0x09, 0x01, 0xF7]),
            (96, &[0x90, 60, 100]),
            (96, &[0x80, 60, 0]),
        ]);
        let m = parse(&data, "t.mid").unwrap();
        assert_eq!(m.bounds.first, Some((96, Mark::SysEx)));
        assert_eq!(m.rm2k_loop().start, 0.0);
    }

    /// CC111 on any channel is the loop point, and with two, the last one.
    /// It goes back there without the rewind.
    #[test]
    fn the_last_cc111_is_the_loop_point() {
        let data = midi(&[
            (96, &[0x90, 60, 100]),
            (96, &[0xB3, 111, 0]),
            (0, &[0x80, 60, 0]),
            (96, &[0xB0, 111, 0]),
            (96, &[0x90, 62, 100]),
            (96, &[0x80, 62, 0]),
        ]);
        let l = parse(&data, "t.mid").unwrap().rm2k_loop();
        assert_eq!((l.to, l.end), (1.5, 2.5));
    }

    /// Vampires Dawn's `6.mid`, in small: a track of notes and a Soft
    /// Karaoke one whose end-of-track comes after a five-byte delta, -384 in
    /// 32 bits. The song ends with the notes' track, not 2^32 ticks later,
    /// and fluidsynth gets the same file with that delta at zero.
    #[test]
    fn a_five_byte_delta_before_an_end_of_track_does_not_end_the_song() {
        let notes: &[u8] = &[
            0x00, 0x90, 60, 100, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00,
        ];
        let karaoke: &[u8] = &[
            0x00, 0xFF, 0x01, 0x02, b'@', b'K', 0x8F, 0xFF, 0xFF, 0xFD, 0x00, 0xFF, 0x2F, 0x00,
        ];
        let file = |tracks: &[&[u8]]| {
            let mut data = b"MThd".to_vec();
            data.extend(6u32.to_be_bytes());
            data.extend(1u16.to_be_bytes());
            data.extend((tracks.len() as u16).to_be_bytes());
            data.extend(96u16.to_be_bytes());
            for t in tracks {
                data.extend(b"MTrk");
                data.extend((t.len() as u32).to_be_bytes());
                data.extend_from_slice(t);
            }
            data
        };
        let data = file(&[notes, karaoke]);
        let m = parse(&data, "6.mid").unwrap();
        assert_eq!(m.rm2k_loop().end, 0.5);
        let fixed: Vec<u8> = karaoke[..6]
            .iter()
            .chain(&[0x00, 0xFF, 0x2F, 0x00])
            .copied()
            .collect();
        assert_eq!(
            for_fluidsynth(&data, &m).unwrap(),
            Some(file(&[notes, &fixed]))
        );
        // And a well-formed file goes as it is.
        let plain = file(&[notes]);
        assert_eq!(
            for_fluidsynth(&plain, &parse(&plain, "t.mid").unwrap()),
            Ok(None)
        );
    }

    /// Before a note it would move the note: that is refused, not repaired.
    #[test]
    fn a_five_byte_delta_before_a_note_is_not_repaired() {
        let data = midi(&[(0, &[0x90, 60, 100]), (96, &[0x80, 60, 0])]);
        // The second delta, 96, written in five bytes.
        let at = data.windows(3).position(|w| w == [0x60, 0x80, 60]).unwrap();
        let mut long = data[..at].to_vec();
        long.extend([0x80, 0x80, 0x80, 0x80, 0x60]);
        long.extend(&data[at + 1..]);
        let length = (long.len() - 22) as u32;
        long[18..22].copy_from_slice(&length.to_be_bytes());
        let m = parse(&long, "t.mid").unwrap();
        assert_eq!(m.rm2k_loop().end, 0.5);
        assert!(for_fluidsynth(&long, &m).is_err());
    }

    /// At 150 everything comes two thirds as late, the tempo change in the
    /// middle too, and the notes are the same: faster and not higher.
    #[test]
    fn a_midi_at_another_tempo_keeps_its_notes_and_scales_its_clock() {
        let data = midi(&[
            (0, &[0xFF, 0x51, 3, 0x09, 0x27, 0xC0]), // 600000 us
            (96, &[0x90, 60, 100]),
            (96, &[0xFF, 0x51, 3, 0x04, 0x93, 0xE0]), // 300000 us
            (96, &[0x80, 60, 0]),
        ]);
        let whole = parse(&data, "t.mid").unwrap();
        assert!((whole.rm2k_loop().end - 1.5).abs() < 1e-9);
        for (tempo, end) in [(150, 1.0), (50, 3.0)] {
            let scaled = at_tempo(&data, &whole, tempo).unwrap();
            let m = parse(&scaled, "t.mid").unwrap();
            assert!((m.rm2k_loop().end - end).abs() < 1e-5, "{tempo}");
            assert_eq!(m.notes, whole.notes);
            assert_eq!(scaled.len(), data.len());
        }
    }

    /// A song that sets no tempo, or not at its start, plays at 120 until it
    /// does: that is written into it to be scaled.
    #[test]
    fn a_midi_that_sets_no_tempo_gets_one() {
        let data = midi(&[(0, &[0x90, 60, 100]), (96, &[0x80, 60, 0])]);
        let scaled = at_tempo(&data, &parse(&data, "t.mid").unwrap(), 125).unwrap();
        let m = parse(&scaled, "t.mid").unwrap();
        assert_eq!(m.tempos, [(0, 400_000)]);
        assert_eq!(m.notes.len(), 1);
        assert!((m.rm2k_loop().end - 0.4).abs() < 1e-9);

        let late = midi(&[
            (0, &[0x90, 60, 100]),
            (96, &[0xFF, 0x51, 3, 0x04, 0x93, 0xE0]), // 300000 us
            (96, &[0x80, 60, 0]),
        ]);
        let scaled = at_tempo(&late, &parse(&late, "t.mid").unwrap(), 50).unwrap();
        let m = parse(&scaled, "t.mid").unwrap();
        assert_eq!(m.tempos, [(0, 1_000_000), (96, 600_000)]);
    }

    /// What RPG_RT was seen sending for a song that says 30 and then 100 on
    /// its channel 0, at 40 and at 100: 44, 10 and 80, and 127 all along.
    #[test]
    fn a_midi_at_a_balance_moves_every_pan() {
        let data = midi(&[
            (0, &[0xB0, 10, 30]),
            (0, &[0x90, 60, 100]),
            (96, &[0xB0, 10, 100]),
            (96, &[0x80, 60, 0]),
        ]);
        let whole = parse(&data, "t.mid").unwrap();
        for (balance, at_the_start, first, then) in [
            (40, 44.0, 10.0, 80.0),
            (100, 127.0, 127.0, 127.0),
            (0, 0.0, 0.0, 0.0),
        ] {
            let m = parse(&at_balance(&data, &whole, balance).unwrap(), "t.mid").unwrap();
            let pans = |channel| -> Vec<(i64, f64)> {
                let of = m
                    .controls
                    .iter()
                    .filter(|c| c.number == PAN && c.channel == channel);
                of.map(|c| (c.start, c.value)).collect()
            };
            assert_eq!(pans(0), [(0, at_the_start), (0, first), (96, then)]);
            assert_eq!(pans(15), [(0, at_the_start)]);
            assert_eq!(m.notes, whole.notes);
            assert_eq!(m.rm2k_loop(), whole.rm2k_loop());
        }
    }

    /// A GM reset puts every pan back in the middle, so they are said again
    /// after it; another SysEx is let be.
    #[test]
    fn a_reset_in_the_song_does_not_undo_the_balance() {
        let data = midi(&[
            (0, &[0xF0, 5, 0x7E, 0x7F, 0x09, 0x01, 0xF7]),
            (0, &[0xF0, 3, 0x7D, 0x00, 0xF7]),
            (0, &[0x90, 60, 100]),
            (96, &[0x80, 60, 0]),
        ]);
        let whole = parse(&data, "t.mid").unwrap();
        let out = at_balance(&data, &whole, 40).unwrap();
        assert_eq!(out.len(), data.len() + 2 * 16 * 4);
        let reset = out
            .windows(4)
            .position(|w| w == [0x7E, 0x7F, 0x09, 0x01])
            .unwrap();
        assert_eq!(out[reset + 5..reset + 9], [0, 0xB0, 10, 44]);
        let m = parse(&out, "t.mid").unwrap();
        assert_eq!(m.notes, whole.notes);
    }

    /// A beat of 16.7 seconds is the slowest a MIDI can say.
    #[test]
    fn a_tempo_too_slow_to_write_is_refused() {
        let data = midi(&[
            (0, &[0xFF, 0x51, 3, 0xA0, 0, 0]),
            (0, &[0x90, 60, 100]),
            (96, &[0x80, 60, 0]),
        ]);
        let m = parse(&data, "t.mid").unwrap();
        assert!(at_tempo(&data, &m, 50).is_err());
        assert!(at_tempo(&data, &m, 150).is_ok());
    }

    #[test]
    fn note_time_counts_how_long_each_polyphony_lasts() {
        let spans = note_time(&[(0, 10), (5, 15), (20, 20)]);
        assert_eq!(spans.into_iter().collect::<Vec<_>>(), [(1, 10), (2, 5)]);
    }
}
