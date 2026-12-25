//! What the ROM gets: `musicdata.inc`, the `.inc` the assembler builds along
//! with the runtime; and what the rest of the build needs to know about it.

use crate::bank::{self, SILENCE};
use crate::compile::{Built, Music};
use crate::effects;
use crate::fail::{Bad, Result};
use crate::samples::BLOCK_BYTES;
use crate::sdsp;
use crate::spc700::DRIVER_ADDR;
use crate::stream::{self, SAMPLES_ADDR};
use crate::tempos;
use crate::versions::Versions;
use crate::voices::{SE_VOICE, SE_VOICE2};
use rm2k_snes_bytecode::level::{side_drops, Level};
use rm2k_snes_bytecode::music::OP_END;
use std::fmt::Write as _;

/// How many directory places can belong to sound effects: the ROM records
/// which sound effect is in each one in `FAR_EFFECT_IN`, which has that size.
const SE_PLACES_MAX: usize = 48;

/// What uploading to the SPC700 costs, in frames, for the boot count. A
/// package's samples go in triplets through the driver's command 3:
/// measured in the ROM, from 1.33 to 1.42 frames per KB across eighteen
/// packages, and a bit more goes here. The driver and the directory go byte
/// by byte through the IPL, which measured 1.4. And loading the map, without
/// audio and without decompressing, is about 8 frames; 10 go here. What
/// decompressing costs depends on the map and goes separately.
const FRAMES_PER_KB_PACKAGE: f64 = 1.45;
const FRAMES_PER_KB_IPL: f64 = 1.5;
const MAP_FRAMES: f64 = 10.0;

/// A sound of the cartridge —an entry of the bytecode's sound table—: the
/// sound effect, its volume, its tempo and its pan, as RM2k says them.
#[derive(Clone, Debug)]
pub struct SoundRequest {
    pub effect: String,
    pub volume: i64,
    pub tempo: i64,
    pub balance: i64,
}

/// What the cartridge's compiler decided that goes into `musicdata.inc`
/// besides the music itself.
#[derive(Clone, Debug)]
pub struct Emit {
    /// How many of the packages are the ROM's, in map table order: the ones
    /// after them only constrain the allocation.
    pub packages: usize,
    /// The song that plays from the first frame, or $FF.
    pub boot: u8,
    /// The title screen's, or $FF.
    pub title: u8,
    /// The Game Over screen's song and its package, or $FF and $FFFF.
    pub game_over: (u8, u16),
    /// The song each map turns on when entered, or $FF.
    pub map_song: Vec<u8>,
    /// And the level it plays it at, the six bytes of
    /// `rm2k_snes_bytecode::level::Level`; empty is the song as written in
    /// every map.
    pub map_level: Vec<[u8; 6]>,
    /// The title's song's level, the same six bytes.
    pub title_level: [u8; 6],
    pub sounds: Vec<SoundRequest>,
    /// Which package the ROM boots with, and how many frames decompressing
    /// that map takes.
    pub start: usize,
    pub decompress_frames: f64,
    /// Whether the samples go marked as pieces that may travel in the
    /// `.msu`, in a cartridge that needs the MSU-1: `upload_sample` reads
    /// them from there when the packing sent them —see `msu_sample_l` in
    /// the runtime's `msu_effects.s`, and `pack_with_msu` in
    /// `rm2k-snes-cartridge`—. They are uploaded when an audio package
    /// loads, which is when a map does.
    pub msu_samples: bool,
    /// Whether each package also gets its own version of its music's
    /// samples, in the `.msu`, which the ROM uploads instead of the bank's
    /// when the `.msu` is its own and the tracks are not there: see
    /// [`crate::versions`].
    pub msu_versions: bool,
    /// The songs another balance starts over with the MSU-1, by number: see
    /// [`crate::tempos::starts_over`]. With none the runtime carries no code
    /// for it.
    pub starts_over: Vec<u8>,
    /// The maps whose sound effects go up before the map is shown, by index:
    /// `Cartridge::on_entry`. With none the runtime carries no code for it.
    pub effects_on_entry: Vec<u16>,
}

/// A package as the ROM gets it: its songs, its sound effects by number, its
/// exit songs and its separate songs.
pub type RomPackage = (Vec<usize>, Vec<usize>, Vec<usize>, Vec<usize>);

pub fn rom_packages(music: &Music, emit: &Emit) -> Vec<RomPackage> {
    music.packages[..emit.packages]
        .iter()
        .map(|p| {
            (
                p.songs.clone(),
                p.effects
                    .iter()
                    .filter_map(|e| music.effect_id(e))
                    .collect(),
                p.exits.clone(),
                p.separate.clone(),
            )
        })
        .collect()
}

/// One row per sound: the sample —$FF if it did not fit—, the pitch, the
/// volume of each side, how many frames it lasts and the sound effect
/// number, which is what says which of the ones sharing the sample it is.
pub fn sound_table(music: &Music, sounds: &[SoundRequest]) -> Vec<(i64, i64, i64, i64, i64, i64)> {
    sounds
        .iter()
        .map(|s| {
            let (Some(srcn), Some(id)) = (music.srcn(&s.effect), music.effect_id(&s.effect)) else {
                return (0xFF, 0, 0, 0, 0, 0xFF);
            };
            let e = &music.effects[id];
            let (left, right) = effects::volume(s.volume, s.balance);
            (
                srcn as i64,
                effects::pitch(e.rate, s.tempo),
                left,
                right,
                effects::frames(e.seconds, s.tempo),
                id as i64,
            )
        })
        .collect()
}

/// How long boot takes, erring high: the map, the driver and the directory
/// through the IPL, and the samples of the boot map's package. The exit ones
/// count: they are uploaded if there is room, and with an empty ARAM there
/// is. Returns (frames, package bytes).
pub fn boot_frames(music: &Music, package: &RomPackage, decompress: f64) -> Result<(f64, i64)> {
    let (own, effects, exits, _) = package;
    let music_n = music.bank.entries().len();
    let mut indices: std::collections::BTreeSet<usize> =
        effects.iter().map(|e| music_n + e).collect();
    for &t in own.iter().chain(exits) {
        if !music.songs[t].sounds.is_empty() {
            indices.extend(music.songs[t].samples()?.into_iter().map(|s| s as usize));
        }
    }
    let all = music.all_samples();
    let bytes: i64 = indices.iter().map(|&i| all[i].0.len() as i64).sum();
    let ipl = (music.driver.len() + 4 * (music_n + music.places).max(1) + SILENCE.len()) as f64;
    Ok((
        MAP_FRAMES
            + decompress
            + ipl * FRAMES_PER_KB_IPL / 1024.0
            + bytes as f64 * FRAMES_PER_KB_PACKAGE / 1024.0,
        bytes,
    ))
}

/// A labelled block of bytes. No `.block` except on the samples, and
/// `.crossbank` instead: the driver goes byte by byte through the ports and
/// the stream is walked by a reader that does the bank jump by hand, so they
/// can end up split. The samples do carry it: they are walked with a 24-bit
/// pointer that does not jump banks.
fn block(label: &str, data: &[u8], as_block: bool) -> String {
    let mut out = if as_block {
        format!(".block {}\n", data.len())
    } else {
        ".crossbank\n".to_string()
    };
    out.push_str(&format!("{label}:"));
    for chunk in data.chunks(16) {
        out.push_str("\n    .byte ");
        out.push_str(
            &chunk
                .iter()
                .map(|b| format!("${b:02X}"))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    out
}

/// Lists of bytes, each part closed with $FF, with an index of offsets in
/// front.
fn lists(label: &str, groups: &[Vec<Vec<u8>>]) -> String {
    let mut body = Vec::new();
    let mut offsets = Vec::new();
    for group in groups {
        offsets.push(2 * groups.len() + body.len());
        for part in group {
            body.extend_from_slice(part);
            body.push(0xFF);
        }
    }
    let mut data: Vec<u8> = offsets
        .iter()
        .flat_map(|o| (*o as u16).to_le_bytes())
        .collect();
    data.extend(body);
    if data.is_empty() {
        data.push(0xFF);
    }
    block(label, &data, true)
}

fn bytes_list(values: impl IntoIterator<Item = u8>) -> String {
    values
        .into_iter()
        .map(|v| format!("${v:02X}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn as_bytes(values: &[usize]) -> Result<Vec<u8>> {
    values
        .iter()
        .map(|&v| u8::try_from(v).map_err(|_| Bad::new(format!("{v} does not fit in a byte"))))
        .collect()
}

/// `musicdata.inc`.
///
/// The songs go in the order the bytecode already numbers them. None of the
/// samples is uploaded at boot: they go to the SPC700 in **packages**, one
/// per map, and the directory starts with all of them pointing to the
/// silence. The sound effects share the directory's last places, so its
/// entries are the music's samples and those places, not one per sample.
///
/// With `versions`, each package's own versions of its music's samples:
/// their rows go behind the bank's in `sample_table`, and the tables the ROM
/// reads them by after them. See [`crate::versions`].
pub fn musicdata(music: &Music, emit: &Emit, versions: Option<&Versions>) -> Result<String> {
    let songs = &music.songs;
    let voices = music.all_samples();
    let music_n = music.bank.entries().len();
    let places = music.places;
    let driver = &music.driver;
    let sounds = sound_table(music, &emit.sounds);
    let packages = rom_packages(music, emit);

    let labels: Vec<String> = if songs.is_empty() {
        vec!["song_stream_0".into()]
    } else {
        (0..songs.len())
            .map(|i| format!("song_stream_{i}"))
            .collect()
    };
    let end = vec![OP_END];
    let streams: Vec<&[u8]> = if songs.is_empty() {
        vec![&end]
    } else {
        songs.iter().map(|t| t.stream.as_slice()).collect()
    };
    // Where each song's stream starts, split into three tables because they
    // are read with an index. Outside bank 0, since 2026-09-30: they are
    // read once per song start, with `lda f:`, and each song the cartridge
    // carries cost bank 0 four bytes —these three and `song_msu`— when it
    // had one left.
    let mut far_songs = [("song_lo", "<"), ("song_hi", ">"), ("song_bk", "^")]
        .iter()
        .map(|(name, prefix)| {
            format!(
                ".block {}\n{name}:\n    .byte {}",
                labels.len(),
                labels
                    .iter()
                    .map(|l| format!("{prefix}{l}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut table = String::new();
    // The DSP prologue, for the MSU-1 path. With a track the stream never
    // runs, and it is the start of the stream that takes the DSP out of the
    // mute the SPC700 boots with, sets its master volume and tells it where
    // the sample directory is. Without this, sound effects fire against a
    // mute DSP and are not heard.
    //
    // KON and KOF are left out on purpose: with a track, the ROM leaves KOF
    // at $FF so the music's voices do not play, and clears it only when a
    // sound effect starts.
    //
    // Two parallel tables and not one of pairs because the 65816 walks them
    // with an index.
    let init: Vec<(u8, u8)> = stream::init_writes()
        .into_iter()
        .filter(|(r, _)| *r != sdsp::KON && *r != sdsp::KOF)
        .collect();
    write!(
        table,
        "dsp_init_reg:\n    .byte {}, $FF",
        bytes_list(init.iter().map(|w| w.0))
    )
    .unwrap();
    write!(
        table,
        "\ndsp_init_val:\n    .byte {}, $00",
        bytes_list(init.iter().map(|w| w.1))
    )
    .unwrap();
    // And which MSU-1 track each one gets, or $FF.
    let tracks: Vec<u8> = if songs.is_empty() {
        vec![0xFF]
    } else {
        songs
            .iter()
            .map(|t| t.track.filter(|&n| n != 0).unwrap_or(0xFF))
            .collect()
    };
    write!(
        far_songs,
        "\n.block {}\nsong_msu:\n    .byte {}",
        tracks.len(),
        bytes_list(tracks)
    )
    .unwrap();
    // And, for a song with several tracks, which one each level gets: the
    // song, the first balance that is no longer the row's, the first step
    // that is not, and the track, which is a word because it can go past the
    // byte. See `tempos::rows`, and `msu_track_pick` in the runtime's
    // bgm_level.s.
    let mut rows = Vec::new();
    for (i, song) in songs.iter().enumerate().filter(|(_, t)| t.tracks.len() > 1) {
        for row in tempos::rows(&song.tracks) {
            rows.extend([i as u8, row.balance]);
            rows.extend(row.step.to_le_bytes());
            rows.extend(row.number.to_le_bytes());
        }
    }
    rows.push(0xFF);
    write!(far_songs, "\n{}", block("song_msu_tempos", &rows, true)).unwrap();
    // And the songs another balance starts over, if there are any: see
    // `starts_over` in the runtime's bgm_level.s.
    let mut starts_over_head = String::new();
    if !emit.starts_over.is_empty() {
        starts_over_head = format!(
            "\n; How many songs start over, with the MSU-1, when they are asked for\n\
             ; at another balance: `[music] balance_starts_over` in the project\n\
             ; file. Not there without any.\n\
             SONGS_STARTING_OVER = {}\n",
            emit.starts_over.len()
        );
        write!(
            far_songs,
            "\n{}",
            block("songs_starting_over", &emit.starts_over, true)
        )
        .unwrap();
    }
    // And the maps whose sound effects do not wait past a teleport's fade,
    // if there are any: see `on_entry` in the runtime's audio_package.s.
    if !emit.effects_on_entry.is_empty() {
        starts_over_head.push_str(&format!(
            "\n; How many maps' sound effects go up whole before the map is shown:\n\
             ; `[sound_effects] effects_uploaded_on_entry` in the project file. Not\n\
             ; there without any.\n\
             EFFECTS_ON_ENTRY = {}\n",
            emit.effects_on_entry.len()
        ));
        let words: Vec<u8> = emit
            .effects_on_entry
            .iter()
            .flat_map(|map| map.to_le_bytes())
            .collect();
        write!(far_songs, "\n{}", block("effects_on_entry", &words, true)).unwrap();
    }
    // And how much a side drops with a balance: see `bgm_level_set`.
    write!(far_songs, "\n{}", block("side_drops", &side_drops(), true)).unwrap();
    // And each map's own song. Outside bank 0: it is read once per teleport.
    let per_map = if emit.map_song.is_empty() {
        vec![0xFF]
    } else {
        emit.map_song.clone()
    };
    let mut map_song_table = format!(
        ".block {}\nmap_song:\n      .byte {}",
        per_map.len(),
        bytes_list(per_map.iter().copied())
    );
    // And the level each one plays it at: its gains, its step and its
    // fade-in, six bytes per map as `OP_BGM` carries them. See
    // `bgm_level_map` in the runtime's bgm_level.s.
    let levels: Vec<u8> = (0..per_map.len())
        .flat_map(|i| {
            emit.map_level
                .get(i)
                .copied()
                .unwrap_or(Level::WHOLE.bytes())
        })
        .collect();
    write!(
        map_song_table,
        "\n.block {}\nmap_song_level:\n      .byte {}",
        levels.len(),
        bytes_list(levels)
    )
    .unwrap();
    // And the title's, as three words: see `bgm_level_title`.
    let t = emit.title_level;
    let word = |i: usize| u16::from(t[i]) | u16::from(t[i + 1]) << 8;
    write!(
        map_song_table,
        "\nSONG_TITLE_LEVEL = ${:04X}\nSONG_TITLE_STEP  = ${:04X}\nSONG_TITLE_FADE  = ${:04X}",
        word(0),
        word(2),
        word(4)
    )
    .unwrap();
    // And the music's sounds —six bytes: the pitch, SRCN, ADSR1, ADSR2 and
    // the release GAIN—, those of every song one after the other, and where
    // each one's start. **In three tables of a word a sound**, which the
    // 65816 reads with one sixteen-bit index: that index does not cross
    // banks, so each table is in a single one, and a word a sound is what
    // makes the most of it, 32,768 sounds. The bank is the cartridge's,
    // sixty-four kilobytes: the packing puts a `.block` of up to that whole
    // inside one —`pack` in `rm2k-snes-cartridge`—.
    //
    // Until 2026-12-19 it was one table of six bytes a sound, 10,922 of them
    // to the bank; Unterwegs in Düsterburg's 333 songs ask for 12,814.
    // Cutting it by columns and not by songs costs the interrupt nothing:
    // a second bank by songs would have needed the data bank changed in it.
    let (mut columns, mut bases) = ([const { Vec::new() }; 3], Vec::new());
    for t in songs {
        bases.push(columns[0].len());
        for sound in &t.sounds {
            for (column, word) in columns.iter_mut().zip(sound.chunks(2)) {
                column.extend_from_slice(word);
            }
        }
    }
    if columns[0].len() > 0x10000 {
        return Err(Bad::new(format!(
            "the music's sounds go over one bank: {} of {}",
            columns[0].len() / 2,
            0x10000 / 2
        )));
    }
    let bases = if bases.is_empty() { vec![0] } else { bases };
    write!(
        map_song_table,
        "\n.block {}\nsong_sounds:\n      .word {}",
        2 * bases.len(),
        bases
            .iter()
            .map(|b| b.to_string())
            .collect::<Vec<_>>()
            .join(", "),
    )
    .unwrap();
    for (label, column) in ["music_pitches", "music_samples", "music_releases"]
        .iter()
        .zip(columns)
    {
        let column = if column.is_empty() {
            vec![0u8; 2]
        } else {
            column
        };
        write!(map_song_table, "\n{}", block(label, &column, true)).unwrap();
    }
    // And the sound effects: seven bytes per sound.
    let rows = if sounds.is_empty() {
        vec![(0xFF, 0, 0, 0, 0, 0xFF)]
    } else {
        sounds.clone()
    };
    let mut se_table = format!(".block {}\nsound_table:\n", 7 * rows.len())
        + &rows
            .iter()
            .map(|(srcn, pitch, left, right, frames, _)| {
                format!("    .byte ${srcn:02X}, <{pitch}, >{pitch}, {left}, {right}, <{frames}, >{frames}")
            })
            .collect::<Vec<_>>()
            .join("\n");
    // And which sound effect each row is, separately so as not to touch the
    // seven columns the ROM walks: the row's sample is a place several sound
    // effects share, and this says whether the one in the ARAM is its own.
    // And each sound effect's place, which is what the package uses to
    // upload it.
    write!(
        se_table,
        "\n.block {}\nsound_effect:\n      .byte {}",
        rows.len(),
        rows.iter()
            .map(|r| format!("${:02X}", r.5))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();
    let mut effect_place: Vec<usize> = music.effects.iter().map(|e| music.place[&e.name]).collect();
    if effect_place.is_empty() {
        effect_place.push(0xFF);
    }
    write!(
        se_table,
        "\n.block {}\neffect_place:\n     .byte {}",
        effect_place.len(),
        effect_place
            .iter()
            .map(|l| format!("${l:02X}"))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();

    // The SPC700 directory, with all of them on the silence, and the silence
    // after it. It is the only thing uploaded at boot besides the driver.
    let n = (music_n + places).max(1);
    if n as i64 > bank::DIRECTORY_MAX {
        return Err(Bad::new(format!("the directory has {n} entries ({music_n} samples, {places} places) and SRCN is one byte")));
    }
    if voices.len() - music_n > 0xFF {
        return Err(Bad::new(format!(
            "there are {} sound effects and their number is one byte",
            voices.len() - music_n
        )));
    }
    if places > SE_PLACES_MAX {
        return Err(Bad::new(format!(
            "the sound effects ask for {places} directory places and the ROM records \
             {SE_PLACES_MAX}: see FAR_EFFECT_IN"
        )));
    }
    let silence = SAMPLES_ADDR as usize + 4 * n;
    let data = silence + SILENCE.len();
    let mut directory: Vec<u8> = Vec::new();
    for _ in 0..n {
        for _ in 0..2 {
            directory.extend((silence as u16).to_le_bytes());
        }
    }
    directory.extend(SILENCE);
    // Each sample, on its own, and its row: the pointer, its length and
    // where it loops back to.
    let sample_blocks: Vec<String> = if voices.is_empty() {
        vec![block("sample_0", &SILENCE, false)]
    } else {
        voices
            .iter()
            .enumerate()
            .map(|(i, (d, _))| {
                let text = block(&format!("sample_{i}"), d, true);
                if emit.msu_samples {
                    format!(".msu\n{text}")
                } else {
                    text
                }
            })
            .collect()
    };
    let rows_of: Vec<(usize, usize)> = if voices.is_empty() {
        vec![(SILENCE.len(), 0)]
    } else {
        voices
            .iter()
            .map(|(d, l)| (d.len(), l * BLOCK_BYTES))
            .collect()
    };
    let mut sample_rows: Vec<String> = rows_of
        .iter()
        .enumerate()
        .map(|(i, (length, lp))| {
            format!(
                "    .byte <(sample_{i}), >(sample_{i}), ^(sample_{i}), <{length}, >{length}, <{lp}, >{lp}"
            )
        })
        .collect();
    // Each package's versions, behind the bank's rows and in the same
    // block, so that `sample_row` reaches them with the same index: their
    // bytes are in the `.msu`, so where the bank's say where they are these
    // say nothing —the package's list says it—.
    let mut versions_text = String::new();
    if let Some(v) = versions {
        let row0 = sample_rows.len();
        for r in &v.rows {
            let (length, lp) = (r.data.len(), r.loop_block * BLOCK_BYTES);
            sample_rows.push(format!(
                "    .byte 0, 0, 0, <{length}, >{length}, <{lp}, >{lp}"
            ));
        }
        if 7 * sample_rows.len() > 0x10000 {
            return Err(Bad::new(format!(
                "sample_table with each package's versions goes over a bank: {} rows",
                sample_rows.len()
            )));
        }
        let probe = songs
            .iter()
            .find_map(|t| t.track.filter(|&n| n != 0))
            .unwrap_or(0);
        let words = |values: Vec<usize>| -> String {
            values
                .iter()
                .map(|w| format!("${w:04X}"))
                .collect::<Vec<_>>()
                .chunks(16)
                .map(|c| format!("\n    .word {}", c.join(",")))
                .collect()
        };
        let firsts: Vec<usize> = v.first.iter().map(|&f| row0 + f).collect();
        let factors: Vec<usize> = v.rows.iter().map(|r| r.factor as usize).collect();
        write!(
            versions_text,
            "\n; Each package's versions of its music's samples: see\n\
             ; rm2k-snes-audio's versions.rs. Per music entry, the row of its\n\
             ; version 1 in `sample_table`; and per version row, from MSV_ROW0,\n\
             ; its rate over the bank's in 1/{} parts.\n\
             .block {}\nmsv_first:{}\n.block {}\nmsv_factor:{}\n",
            1u32 << crate::versions::FACTOR_BITS,
            2 * firsts.len().max(1),
            if firsts.is_empty() {
                words(vec![0])
            } else {
                words(firsts)
            },
            2 * factors.len().max(1),
            if factors.is_empty() {
                words(vec![0])
            } else {
                words(factors)
            },
        )
        .unwrap();
        versions_text.insert_str(
            0,
            &format!(
                "\n; Each package's samples come from the `.msu` when it is this\n\
                 ; cartridge's and the tracks are missing: see versions.rs in\n\
                 ; rm2k-snes-audio and `msv_prepare` in the runtime. MSV_PROBE is\n\
                 ; the track asked for to know whether they are there, 0 for none.\n\
                 MSU_VERSIONS = 1\nMSV_ROW0 = {row0}\nMSV_PROBE = {probe}\n"
            ),
        );
    }
    // Which samples each song uses, and each map's package: two blocks with
    // an index of offsets in front, and each list terminated with $FF.
    let song_samples: Vec<Vec<Vec<u8>>> = if songs.is_empty() {
        vec![vec![vec![]]]
    } else {
        songs
            .iter()
            .map(|t| Ok(vec![t.samples()?]))
            .collect::<Result<_>>()?
    };
    let package_lists: Vec<Vec<Vec<u8>>> = if packages.is_empty() {
        vec![vec![vec![], vec![], vec![], vec![]]]
    } else {
        packages
            .iter()
            .map(|(t, m, s, a)| Ok(vec![as_bytes(t)?, as_bytes(m)?, as_bytes(s)?, as_bytes(a)?]))
            .collect::<Result<_>>()?
    };

    let names = songs
        .iter()
        .map(|t| {
            if t.name.is_empty() {
                "no music"
            } else {
                t.name.as_str()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let (versions_head, versions_tables) = match versions_text.find(".block") {
        Some(i) => versions_text.split_at(i),
        None => (versions_text.as_str(), ""),
    };
    let mut out = String::new();
    // The line after the first, with the "no music" in it, is data: the
    // tools that read the cartridge look for "; Songs: " to know which song
    // each index is.
    out.push_str("; Generated by rm2k-snes-audio. Do not edit.\n");
    writeln!(
        out,
        "; Songs: {}\n",
        if names.is_empty() { "none" } else { &names }
    )
    .unwrap();
    // The paths in this text still say `rom/src/`, where the runtime lived:
    // what is emitted is not changed yet.
    write!(
        out,
        "; How many songs the cartridge carries and which one plays from boot.\n\
         ; The indices are those of `Songs` in rm2k-snes-events, the ones\n\
         ; the PlayBGM bytecode already has emitted.\n\
         ; $FF in SONG_BOOT means 'the ROM boots silent': the song of the\n\
         ; map it boots in does not exist, so an event has to turn it on.\n\
         SONG_TOTAL       = {}\n\
         SONG_BOOT        = ${:02X}\n\
         ; And the title screen's, which comes from the LDB's `title_music`.\n\
         ; $FF means this ROM has no title screen.\n\
         SONG_TITLE       = ${:02X}\n\
         ; And the Game Over screen's —`gameover_music`— with its package,\n\
         ; which goes after all the others: the song alone. $FF and $FFFF\n\
         ; if this ROM has no such screen. See rom/src/game_over.s.\n\
         SONG_GAME_OVER   = ${:02X}\n\
         PACKAGE_GAME_OVER = ${:04X}\n\
         ; The master volume the song plays at and the two DSP registers it\n\
         ; goes in. The compiler emits them, since that is where they come\n\
         ; from: the stream already writes them at start, and a `FadeOutBGM`\n\
         ; writes them again lowering them. Writing them in rom/src/ too\n\
         ; would be two sides that can be wrong in the same way.\n\
         SONG_VOLUME      = ${:02X}\n\
         DSP_MVOL_L       = ${:02X}\n\
         DSP_MVOL_R       = ${:02X}\n\
         SPC_DRIVER_ADDR  = ${:04X}\n\
         SPC_DRIVER_SIZE  = {}\n\
         SPC_SAMPLES_ADDR = ${:04X}\n\
         SPC_SAMPLES_SIZE = {}\n\
         ; Samples go to the SPC700 in packages: see `package_load`.\n\
         ; The directory is at SPC_SAMPLES_ADDR, the silence after it, and\n\
         ; the samples are placed between ARAM_DATA and ARAM_END.\n\
         ; SAMPLES_N is the directory's entries: the music's, and from\n\
         ; SE_FIRST on the SE_PLACES the sound effects share.\n\
         ; Each sound effect has its number —EFFECTS_N in total, which is\n\
         ; what the package lists carry— and its `sample_table` row at\n\
         ; SE_FIRST plus that number. See `effect_places`.\n\
         SAMPLES_N        = {}\n\
         SE_FIRST         = {}\n\
         SE_PLACES        = {}\n\
         EFFECTS_N        = {}\n\
         ARAM_SILENCE     = ${:04X}\n\
         ARAM_DATA        = ${:04X}\n\
         ARAM_END         = ${:04X}\n\
         PACKAGES_N       = {}\n\
         ; The sound effects: which voice they play on and how many entries\n\
         ; `sound_table` has. See sound_effects.s.\n\
         SE_VOICE         = {}\n\
         SE_BIT           = ${:02X}\n\
         SE_REG           = ${:02X}\n\
         SE2_BIT          = ${:02X}\n\
         SE2_REG          = ${:02X}\n\
         SOUNDS_N         = {}\n{}{}\n\
         ; The DSP prologue of the MSU-1 path, in bank 0 like everything\n\
         ; the CPU walks with `lda table, x`. Where each song starts and\n\
         ; its MSU-1 track are outside it, and are read with `f:`.\n\
         .segment \"TABLES\"\n{}\n\n\
         .segment \"RODATA\"\n{}\n{}\n{}\n{}\n{}\n\
         .block {}\nsample_table:\n{}\n{}{}\n{}\n{}\n{}\n",
        songs.len(),
        emit.boot,
        emit.title,
        emit.game_over.0,
        emit.game_over.1,
        sdsp::master(),
        sdsp::MVOL_L,
        sdsp::MVOL_R,
        DRIVER_ADDR,
        driver.len(),
        SAMPLES_ADDR,
        directory.len(),
        n,
        music_n,
        places,
        voices.len() - music_n,
        silence,
        data,
        music.aram_end,
        packages.len().max(1),
        SE_VOICE,
        1u32 << SE_VOICE,
        SE_VOICE as u32 * 16,
        1u32 << SE_VOICE2,
        SE_VOICE2 as u32 * 16,
        emit.sounds.len(),
        versions_head,
        starts_over_head,
        table,
        far_songs,
        se_table,
        map_song_table,
        block("spc_driver", driver, false),
        block("spc_samples", &directory, false),
        7 * sample_rows.len(),
        sample_rows.join("\n"),
        versions_tables,
        lists("song_samples", &song_samples),
        lists("packages", &package_lists),
        sample_blocks.join("\n"),
        labels
            .iter()
            .zip(&streams)
            .map(|(l, s)| block(l, s, false))
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .unwrap();
    Ok(out)
}

/// A song's tracks, as `music.json` and `audio.json` say them.
pub fn tracks_json(song: &Built) -> serde_json::Value {
    song.tracks
        .iter()
        .map(|t| serde_json::json!({"tempo": t.at.tempo, "balance": t.at.balance, "track": t.number}))
        .collect()
}

/// `music.json`: what the MSU-1 tracks need from each song —how long it
/// lasts, its track, and all of them with the tempo and the balance of each—. Until 2026-11-28 it also carried the fingerprint of
/// each song's mix, which the versioned table of volume ceilings was
/// checked against.
pub fn songs_json(songs: &[Built]) -> serde_json::Value {
    serde_json::json!({
        "songs": songs.iter().map(|t| serde_json::json!({
            "name": t.name,
            "length": t.length(),
            "track": t.track,
            "tracks": tracks_json(t),
        })).collect::<Vec<_>>()
    })
}
