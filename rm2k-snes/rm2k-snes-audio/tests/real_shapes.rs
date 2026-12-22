//! The voice allocation and the samples' budgets over songs made in the
//! test, compiled whole —from the MIDI to the stream— with the fixture's
//! SoundFont: the shapes A Blurred Line's songs showed, when the rules were
//! written, that the hand-built notes of `voices/tests.rs` and the bank's
//! own tests do not go through the MIDI and the packages.
//!
//! Until 2026-11-27 these were A Blurred Line's tests, over its songs
//! —`escape_newyork`, the battle's `T_VGFighterMAX_Masako`, `evilrhys`,
//! `lufsorr`, `Fantasia_Of_The_Wind`—, asking `rm2k-snes-audio compile`
//! and `keys`. **What moving them stops catching**: an allocation or a
//! budget that only those songs reach; the rules are the same.

mod fixture;

use fixture::{midi, note};
use rm2k_project::Project;
use rm2k_snes_audio::bank::{self, Key, Samples};
use rm2k_snes_audio::compile::{self, Built, Music};
use rm2k_snes_audio::game::Game;
use rm2k_snes_audio::samples::SoundFontSamples;
use rm2k_snes_audio::{job, sdsp, song};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rm2k-snes-audio-shapes-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The fixture's game with `songs` —(name, MIDI)— added to its `Music/`.
fn game(dir: &Path, songs: &[(&str, Vec<u8>)]) -> (Game, Samples) {
    let game_dir = fixture::write(dir);
    for (name, data) in songs {
        std::fs::write(game_dir.join("Music").join(format!("{name}.mid")), data).unwrap();
    }
    let game = Game {
        game_dir,
        rtp_dir: Some(dir.join("rtp")),
        project: Project::open(&dir.join("project")).unwrap(),
    };
    let samples = Samples {
        font: SoundFontSamples::open(&dir.join("soundfont.sf2")).unwrap(),
    };
    (game, samples)
}

fn compile(game: &Game, samples: &Samples, job: serde_json::Value, aram_end: i64) -> Music {
    let (job, _) = job::parse(&job, aram_end).unwrap();
    compile::build(&job, game, samples).unwrap()
}

/// A program change on `channel`.
fn program(channel: u8, number: u8) -> (u32, Vec<u8>) {
    (0, vec![0xC0 | channel, number])
}

// One beat is 96 ticks: half a second, 30 frames, at the MIDI's default
// tempo.
const BEAT: u32 = 96;

/// The crowded song: on every beat an organ's three-note chord on channel
/// 0, two basses (channels 1 and 3) and five hits —two bass drums, two
/// snares and the hi-hat—, eleven notes for eight voices, all at the same
/// velocity, as `T_VGFighterMAX_Masako` has them; a three-note chord on
/// channel 2 once a bar, as `escape_newyork`'s strings; and
/// channels 5 and 7, which play little, as its clavinet and square wave.
fn crowd() -> Vec<u8> {
    let mut organ = vec![program(0, 0)];
    let mut basses = vec![program(1, 33), program(3, 33)];
    let mut strings = vec![program(2, 0)];
    let mut rare = vec![program(5, 33), program(7, 0)];
    let mut drums = Vec::new();
    for beat in 0..32u32 {
        let t = beat * BEAT;
        let root = [48u8, 53, 55, 50][(beat / 4 % 4) as usize];
        for k in [0u8, 4, 7] {
            note(&mut organ, 0, t, 80, root + 12 + k, 127);
        }
        note(&mut basses, 1, t, 80, root - 12, 127);
        note(&mut basses, 3, t, 80, root - 5, 127);
        for key in [35u8, 36, 38, 40, 42] {
            note(&mut drums, 9, t, 20, key, 127);
        }
        // Between two beats, so that nothing else starts with it.
        if beat % 4 == 1 {
            for k in [0u8, 3, 7] {
                note(&mut strings, 2, t + BEAT / 2, 300, root + k, 127);
            }
        }
        if beat % 8 == 3 {
            note(&mut rare, 5, t + 48, 40, root, 127);
            note(&mut rare, 7, t + 48, 40, root + 24, 127);
        }
    }
    midi(&[organ, basses, strings, rare, drums])
}

/// Each note as the compiler read it, by index.
fn notes(song: &Built) -> &[rm2k_snes_audio::midi::Note] {
    &song.parsed.as_ref().unwrap().notes
}

fn crowd_compiled(name: &str, headroom: Option<f64>) -> Music {
    let dir = scratch(name);
    let (game, samples) = game(&dir, &[("crowd", crowd())]);
    let music = compile(
        &game,
        &samples,
        serde_json::json!({"songs": ["crowd"], "fixed_headroom": headroom}),
        bank::ARAM_END,
    );
    let _ = std::fs::remove_dir_all(&dir);
    music
}

/// The first frame in which channel 2 starts three notes together has to
/// trigger at least three voices: until 2026-09-26 each MIDI channel had
/// its fixed voices, and `escape_newyork`'s strings got one for their
/// three-note chords.
#[test]
fn the_string_chord_sounds_whole() {
    let music = crowd_compiled("chord", None);
    let song = &music.songs[0];
    let mut starts: BTreeMap<i64, usize> = BTreeMap::new();
    for n in notes(song).iter().filter(|n| n.channel == 2) {
        *starts.entry(n.start).or_default() += 1;
    }
    let frame = *starts.iter().find(|(_, &k)| k >= 3).unwrap().0;
    let kon = song
        .writes
        .iter()
        .filter(|w| w.0 == frame && w.1 == sdsp::KON)
        .fold(0u8, |k, w| k | w.2);
    assert!(
        kon.count_ones() >= 3,
        "on frame {frame} three string notes start and KON is ${kon:02X}"
    );
}

/// The top voice of the organ's chords —channel 0— gets a voice on every
/// beat and nobody steals it before its end, with five hits and two basses
/// starting with it: what taro heard in the battle song on 2026-09-26 with
/// the allocation of that day, which gave the eight voices to the hits and
/// the basses before the melody arrived. The order of each frame is
/// `frame_order`, in `voices.rs`. With the usual headroom: it is the
/// allocation that is looked at.
#[test]
fn the_top_voice_of_the_chords_loses_no_notes() {
    let music = crowd_compiled("melody", Some(sdsp::HEADROOM));
    let song = &music.songs[0];
    let notes = notes(song);
    let mut top: BTreeMap<i64, &rm2k_snes_audio::voices::Allotted> = BTreeMap::new();
    for a in &song.allocation {
        let n = &notes[a.note];
        if n.channel == 0
            && top
                .get(&n.start)
                .is_none_or(|b| n.pitch > notes[b.note].pitch)
        {
            top.insert(n.start, a);
        }
    }
    assert_eq!(top.len(), 32, "the melody's notes");
    let lost: Vec<i64> = top
        .values()
        .filter(|a| a.voice.is_none() || a.stolen.is_some_and(|s| s < a.end))
        .map(|a| notes[a.note].start)
        .collect();
    assert!(
        lost.is_empty(),
        "{} notes of the melody do not sound whole, starting on frames {lost:?}",
        lost.len()
    );
}

/// Channels 5 and 7, which play little: some voice plays them, and their
/// samples are in the bank. With the fixed allocation `escape_newyork`'s
/// clavinet and square wave never sounded, and their programs did not even
/// get into the bank.
#[test]
fn the_channels_that_play_little_sound() {
    let music = crowd_compiled("rare", None);
    let song = &music.songs[0];
    let parsed = song.parsed.as_ref().unwrap();
    let srcn: BTreeSet<u8> = song
        .writes
        .iter()
        .filter(|w| w.1 < 0x80 && w.1 & 0x0F == sdsp::V_SRCN)
        .map(|w| w.2)
        .collect();
    let melodic = music.bank.melodic();
    for channel in [5u8, 7] {
        let played = song
            .allocation
            .iter()
            .any(|a| notes(song)[a.note].channel == channel && a.voice.is_some());
        assert!(played, "no note of channel {channel} got a voice");
        let program = parsed.program(channel);
        let index = *melodic
            .get(&program)
            .unwrap_or_else(|| panic!("program {program} of channel {channel} is not in the bank"));
        assert!(
            srcn.contains(&(music.bank.directory[index] as u8)),
            "no voice plays program {program} of channel {channel}"
        );
    }
}

/// The keys each song asks for and what each whole sample weighs: what
/// everything weighs before sharing out the ARAM.
fn keys(
    game: &Game,
    samples: &Samples,
    names: &[&str],
) -> (Vec<BTreeSet<Key>>, BTreeMap<Key, i64>) {
    let parsed: Vec<_> = names.iter().map(|n| song::read(n, game).unwrap()).collect();
    let roots = bank::most_used_zones(&parsed, &samples.font);
    let keys: Vec<BTreeSet<Key>> = parsed
        .iter()
        .map(|p| bank::song_keys(p.as_ref(), &roots))
        .collect();
    let mut natives = BTreeMap::new();
    for k in keys.iter().flatten() {
        if let Some(v) = samples.sample(k, bank::NATIVE).unwrap() {
            natives.insert(k.clone(), v.data.len() as i64);
        }
    }
    (keys, natives)
}

/// What the samples of those keys —the bank's own, copies included— take.
fn takes(bank: &bank::Bank, keys: &BTreeSet<&Key>) -> i64 {
    bank.keys
        .iter()
        .zip(&bank.voices)
        .filter(|(k, _)| keys.contains(k))
        .map(|(_, v)| v.data.len() as i64)
        .sum()
}

/// Each song's own samples: a key can have copies.
fn own(bank: &bank::Bank, song: usize) -> BTreeSet<&Key> {
    bank.assignment[song].values().collect()
}

/// A song for the budgets: `beats` beats of `melodic` (channel, program,
/// key) notes and `hits`.
fn plain(melodic: &[(u8, u8, u8)], hits: &[u8]) -> Vec<u8> {
    let mut events = Vec::new();
    for &(channel, number, _) in melodic {
        events.push(program(channel, number));
    }
    for beat in 0..8u32 {
        for &(channel, _, key) in melodic {
            note(&mut events, channel, beat * BEAT, 60, key, 100);
        }
        for &key in hits {
            note(&mut events, 9, beat * BEAT, 20, key, 100);
        }
    }
    midi(&[events])
}

/// Every song with all its samples, and each sample limited only by the
/// packages it is in: three songs and the ARAM shrunk by hand, so that the
/// package of two of them does not fit untrimmed and the third's does.
///
/// Until 2026-09-26 the whole bank had to fit in the ARAM, and the songs
/// that did not fit stopped contributing programs —a note whose program is
/// not in the bank does not reach the stream—. And the inheritance: a
/// package also has to fit with the song that may come playing, without
/// its effects.
#[test]
fn each_samples_budget_is_that_of_its_worst_package() {
    let dir = scratch("budget");
    let names = ["low", "deep", "high"];
    let (game, samples) = game(
        &dir,
        &[
            ("low", plain(&[(0, 0, 55)], &[35])),
            ("deep", plain(&[(1, 33, 40)], &[38])),
            ("high", plain(&[(0, 0, 84)], &[42])),
        ],
    );
    let (keys, native) = keys(&game, &samples, &names);
    let squeezed: BTreeSet<Key> = keys[0].union(&keys[1]).cloned().collect();
    let only_the_thirds: BTreeSet<&Key> = keys[2].difference(&squeezed).collect();
    assert!(
        !only_the_thirds.is_empty(),
        "the third song has no samples of its own"
    );
    // The ARAM is measured, not written: half of what the first two's
    // samples would take whole, plus the directory.
    let free = squeezed.iter().map(|k| native[k]).sum::<i64>() / 2;
    assert!(
        free > keys[2].iter().map(|k| native[k]).sum::<i64>(),
        "the whole third song does not fit in the shrunk ARAM"
    );
    let music = compile(
        &game,
        &samples,
        serde_json::json!({
            "songs": names,
            "packages": [{"name": "full", "songs": [0, 1]}, {"name": "roomy", "songs": [2]}],
            "inheritance": [["roomy", 0]],
        }),
        bank::SAMPLES_ADDR + free + 4 * native.len() as i64 + bank::SILENCE.len() as i64,
    );
    let _ = std::fs::remove_dir_all(&dir);
    let bank = &music.bank;
    for song in &music.songs {
        assert_eq!(
            song.notes_sound,
            Some(1.0),
            "{} is missing notes: every song contributes its samples to the bank",
            song.name
        );
    }
    let full: BTreeSet<&Key> = own(bank, 0).union(&own(bank, 1)).copied().collect();
    assert!(
        takes(bank, &full) <= bank.free,
        "the first two's package takes {} B and there are {}",
        takes(bank, &full),
        bank.free
    );
    assert!(
        takes(bank, &full) < squeezed.iter().map(|k| native[k]).sum::<i64>(),
        "the full package trimmed nothing: the ARAM did not shrink"
    );
    let with_the_first: BTreeSet<&Key> = own(bank, 0).union(&own(bank, 2)).copied().collect();
    assert!(
        takes(bank, &with_the_first) <= bank.free,
        "the third's package does not fit with the first playing"
    );
    for k in &keys[2] {
        let its = &bank.assignment[2][k];
        assert_ne!(
            bank.limited_by.get(its).map(String::as_str),
            Some("full"),
            "the third's sample {k} is limited by the full package, where it is not"
        );
    }
}

/// A song that shares a program with that of a full package is not limited
/// by that package: its own is another sample, a copy. Until 2026-09-26
/// there was one sample per program in the whole cartridge with the budget
/// of its worst package, so a map's effects left the drums of every song of
/// the game at 10 kHz.
#[test]
fn a_program_does_not_pay_for_a_package_where_it_does_not_play() {
    let dir = scratch("copies");
    let names = ["busy", "light"];
    let (game, samples) = game(
        &dir,
        &[
            ("busy", plain(&[(0, 0, 55)], &[35, 38])),
            ("light", plain(&[(0, 0, 55)], &[35])),
        ],
    );
    let (keys, native) = keys(&game, &samples, &names);
    let shared: BTreeSet<&Key> = keys[0].intersection(&keys[1]).collect();
    assert!(!shared.is_empty(), "the two songs share no sample");
    let free = keys[0].iter().map(|k| native[k]).sum::<i64>() / 2;
    assert!(
        free > keys[1].iter().map(|k| native[k]).sum::<i64>(),
        "the whole second song does not fit in the shrunk ARAM"
    );
    let music = compile(
        &game,
        &samples,
        serde_json::json!({
            "songs": names,
            "packages": [{"name": "full", "songs": [0]}, {"name": "roomy", "songs": [1]}],
        }),
        bank::SAMPLES_ADDR
            + free
            + 4 * (native.len() + shared.len()) as i64
            + bank::SILENCE.len() as i64,
    );
    let _ = std::fs::remove_dir_all(&dir);
    let bank = &music.bank;
    let bytes = |k: &Key| {
        let i = bank.keys.iter().position(|x| x == k).unwrap();
        bank.voices[i].data.len() as i64
    };
    let mut trimmed = Vec::new();
    for k in shared {
        assert!(
            bytes(&bank.assignment[0][k]) < native[k],
            "the busy song's sample {k} was not trimmed: the ARAM did not shrink enough"
        );
        let other = &bank.assignment[1][k];
        if bytes(other) < native[k] {
            trimmed.push(format!(
                "{k} ({} of {} B, limited by {})",
                bytes(other),
                native[k],
                bank.limited_by.get(other).map_or("nobody", String::as_str)
            ));
        }
    }
    assert!(
        trimmed.is_empty(),
        "the light song pays for the busy one's full package, where it is not: {}",
        trimmed.join(", ")
    );
}

/// Eight voices of the same program playing the same note at once, at full
/// velocity and with CC7 at its top: their waves add up in phase, which is
/// as loud as eight voices get.
fn wall() -> Vec<u8> {
    let mut tracks = Vec::new();
    for channel in 0..8u8 {
        let mut events = vec![program(channel, 33), (0, vec![0xB0 | channel, 7, 127])];
        for beat in 0..8u32 {
            note(&mut events, channel, beat * BEAT, 80, 40, 127);
        }
        tracks.push(events);
    }
    midi(&tracks)
}

/// A song that clips even with every voice at half the headroom —three
/// songs of two other games do— is measured again at half that, and gets a
/// ceiling that does not clip, instead of stopping the build.
#[test]
fn a_song_that_clips_at_half_the_headroom_is_measured_lower() {
    use rm2k_snes_audio::ceilings::{self, Song};
    use rm2k_snes_audio::samples::BLOCK_BYTES;
    let dir = scratch("wall-ceiling");
    let (game, samples) = game(&dir, &[("wall", wall())]);
    let play = |music: &Music| {
        let song = &music.songs[0];
        ceilings::loudest(
            &Song::new(&song.name, song.writes.clone(), |srcn| {
                music
                    .bank
                    .voices
                    .get(srcn as usize)
                    .map(|v| (v.data.as_slice(), v.loop_block * BLOCK_BYTES))
            })
            .unwrap(),
        )
    };
    let at_half = compile(
        &game,
        &samples,
        serde_json::json!({"songs": ["wall"], "fixed_headroom": ceilings::MEASURING_HEADROOM}),
        bank::ARAM_END,
    );
    assert_ne!(
        play(&at_half).clipped,
        0,
        "the wall does not clip at half the headroom"
    );
    let music = compile(
        &game,
        &samples,
        serde_json::json!({"songs": ["wall"]}),
        bank::ARAM_END,
    );
    let _ = std::fs::remove_dir_all(&dir);
    let headroom = music.songs[0].headroom.unwrap();
    assert!(headroom < ceilings::MEASURING_HEADROOM, "{headroom}");
    let played = play(&music);
    assert_eq!(played.clipped, 0, "it clips with its ceiling, {headroom}");
    assert!(
        ceilings::db(played.peak) > -1.0,
        "its ceiling, {headroom}, leaves it at {:.2} dB",
        ceilings::db(played.peak)
    );
}

/// A sample's correction is added to its pitch: the bass's, which is stored at
/// the rate it has, is read 5 cents slower for its -5. How it sounds is asked of
/// a real SoundFont, in `soundfont.rs`, which CI does not have.
#[test]
fn a_flat_correction_reads_the_sample_slower() {
    let dir = scratch("tuning");
    let (_, samples) = game(&dir, &[]);
    let bass = samples.font.voice(33, 12_000, 40).unwrap().unwrap();
    let cents = 1200.0 * (bass.rate / 22_050.0).log2();
    assert!((cents + 5.0).abs() < 0.1, "{cents:+.2} cents");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Five hits a bar apart, of a kit if there is one.
fn hits(kit: Option<u8>) -> Vec<u8> {
    let mut events: Vec<_> = kit.map(|k| program(9, k)).into_iter().collect();
    for (i, key) in [36u8, 38, 41, 45, 42].into_iter().enumerate() {
        note(&mut events, 9, i as u32 * 4 * BEAT, 20, key, 100);
    }
    midi(&[events])
}

fn kits_compiled(name: &str, songs: &[(&str, Option<u8>)], aram: i64) -> Music {
    let dir = scratch(name);
    let midis: Vec<_> = songs.iter().map(|(n, kit)| (*n, hits(*kit))).collect();
    let (game, samples) = game(&dir, &midis);
    let names: Vec<&str> = songs.iter().map(|s| s.0).collect();
    let music = compile(
        &game,
        &samples,
        serde_json::json!({"songs": names, "packages": [{"name": "1", "effects": [],
            "songs": (0..names.len()).collect::<Vec<_>>()}], "fixed_headroom": 0.5}),
        0x0400 + aram,
    );
    let _ = std::fs::remove_dir_all(&dir);
    music
}

fn keys_of(music: &Music, song: usize) -> Vec<String> {
    let base = music.bank.assignment[song].keys();
    base.map(|k| k.to_string()).collect()
}

/// A song of the Power kit, which the fixture's SoundFont has: its snare is a
/// sample the standard kit does not have at that key, and its two toms one
/// that loops, asked for once. The bass drum is the standard's, and the
/// hi-hat, which that kit does not have, is silent.
#[test]
fn a_song_plays_the_kit_its_program_change_asks_for() {
    let songs = [
        ("standard", None),
        ("power", Some(16)),
        ("nowhere", Some(99)),
    ];
    let music = kits_compiled("kit", &songs, 60000);
    assert_eq!(keys_of(&music, 0), ["g:36", "g:38", "g:42", "g:45"]);
    assert_eq!(keys_of(&music, 1), ["g:36", "g:38:16", "g:41:16"]);
    assert_eq!(
        keys_of(&music, 2),
        keys_of(&music, 0),
        "a kit the SoundFont does not have is the standard"
    );
    let sounding = |song: usize| music.songs[song].notes_sound.unwrap();
    assert_eq!(sounding(1), 0.8, "all but the hi-hat");
    assert_eq!(
        sounding(0),
        0.8,
        "all but the low tom, which it does not have"
    );
    let toms = Key::hit_of(16, 41);
    let toms = music.bank.keys.iter().position(|k| *k == toms).unwrap();
    assert!(music.bank.voices[toms].loop_block > 0, "they go round");
}

/// How each hit of a kit plays its sample: its zone's root key says how far
/// from it, its envelope when it ends, and one whose pitch falls is heard near
/// where it starts. The standard kit's do too, and one that has the
/// standard's sample plays it as its own kit's zone says.
#[test]
fn a_kits_zones_say_how_its_hits_play() {
    let dir = scratch("zones");
    let (_, samples) = game(&dir, &[]);
    let _ = std::fs::remove_dir_all(&dir);
    let font = &samples.font;
    assert_eq!(font.hit_source(16, 36), Some((0, 36)), "the standard's");
    let high = |kit| font.hit_zone(kit, 36).unwrap().transposed;
    assert_eq!(high(0) - font.hit_zone(0, 35).unwrap().transposed, 1.0);
    assert_eq!((high(16), high(99)), (-12.0, high(0)));
    let hat = |key| font.hit_zone(0, key).unwrap().transposed;
    assert_eq!((hat(42), hat(46)), (0.0, 0.0), "no cents between its keys");
    let snare = font.hit_zone(16, 38).unwrap();
    assert_eq!((snare.transposed, snare.looped), (-6.0, false));
    assert_eq!(font.hit_source(16, 45), Some((16, 41)), "one tom");
    let tom = font.hit_zone(16, 45).unwrap();
    assert_eq!((tom.transposed, tom.looped), (-2.0, true));
    // 100 dB in a second, so 40 in 0.4.
    assert!((tom.dies_out.unwrap() - 0.4).abs() < 1e-9, "{tom:?}");
    let low = font.hit_zone(16, 41).unwrap().transposed;
    assert!((0.0..1.5).contains(&low), "nine down and the fall: {low}");
    assert_eq!(font.hit_source(16, 42), None);
    assert_eq!(font.hit_source(99, 42), Some((0, 42)));
}

/// With a full ARAM the kits go in what is left: the rest of the bank is the
/// one it would be without them, sample by sample, and the hits that do not
/// fit are the standard's, as many as without a kit.
#[test]
fn a_kit_takes_nothing_from_the_rest_of_the_bank() {
    let mut fell_back = 0;
    for aram in [7000, 8000, 9000, 11000, 14000] {
        let compiled = |kit| kits_compiled("room", &[("standard", None), ("power", kit)], aram);
        let (without, with) = (compiled(None), compiled(Some(16)));
        // Song 0 has the standard kit in both: each sound it writes is the
        // same BRR, at the same rate.
        let played = |music: &Music| {
            let entries = music.bank.entries();
            let of = |srcn: u8| {
                (
                    entries[srcn as usize].data.clone(),
                    entries[srcn as usize].rate,
                )
            };
            let writes = music.songs[0].writes.iter();
            writes
                .filter(|w| w.1 < 0x80 && w.1 & 0x0F == sdsp::V_SRCN && w.0 > 0)
                .map(|w| (w.0, of(w.2)))
                .collect::<Vec<_>>()
        };
        assert!(!played(&with).is_empty());
        assert_eq!(played(&with), played(&without), "{aram} B");
        for c in &with.bank.constraints {
            assert!(with.bank.takes(&c.keys) <= c.free, "{aram} B: {}", c.name);
        }
        let keys = keys_of(&with, 1);
        fell_back += keys.contains(&"g:38".to_string()) as usize;
    }
    assert!((1..5).contains(&fell_back), "in {fell_back} of 5");
}
