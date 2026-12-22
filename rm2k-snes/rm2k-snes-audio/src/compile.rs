//! Every song of a cartridge, sharing a single sample bank: [`build`].
//!
//! **Every requested song goes in the cartridge, with all its samples.** An
//! index costs no ARAM: it costs its stream, which lives in the cartridge.
//! What competes for the ARAM is the samples, and that is allocated per
//! package —one per map—: see [`crate::bank`].

use crate::bank::{self, Assignment, Bank, Group, Key, Samples};
use crate::ceilings;
use crate::effects::{self, SoundEffect};
use crate::fail::{Bad, Result};
use crate::game::Game;
use crate::kits;
use crate::midi::{self, TICKS_PER_SECOND};
use crate::relief::{self, Loss, Sizes};
use crate::samples::{KitHit, BLOCK_BYTES};
use crate::sdsp;
use crate::song::{self, Parsed};
use crate::spc700;
use crate::stream::{self, Sound, Write};
use crate::tempos;
use crate::voices::{self, Allotted, Instruments, SampleInfo};
use rm2k_project::outln;
use rm2k_snes_bytecode::music::OP_END;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// An audio package, as the cartridge's compiler hands it over: its songs,
/// by index; its sound effects, by name, in the order the ROM uploads them;
/// its exit songs —which its `PlayBGM` uploads alone, silencing the rest—;
/// and its separate songs —which their `PlayBGM` uploads alone with the
/// package's sound effects—.
#[derive(Clone, Debug, Default)]
pub struct Package {
    pub name: String,
    pub songs: Vec<usize>,
    pub effects: Vec<String>,
    pub exits: Vec<usize>,
    pub separate: Vec<usize>,
}

/// What the music has to know to build a cartridge's music.
#[derive(Clone, Debug, Default)]
pub struct Job {
    /// The songs, in the order the bytecode already numbers them.
    pub songs: Vec<String>,
    /// The sound effects, from most to least requested.
    pub effects: Vec<String>,
    /// The packages; without them, each song is a package without sound
    /// effects.
    pub packages: Option<Vec<Package>>,
    /// (package, song that may be playing when it loads): the package's
    /// samples have to fit alongside that song's —the sound effects do not:
    /// they wait for the next `PlayBGM`—.
    pub inheritance: Vec<(String, usize)>,
    /// Every song's headroom, instead of the ceiling measured for each:
    /// what the crate's tests compile with when the ceiling is not what
    /// they look at.
    pub fixed_headroom: Option<f64>,
    /// The converter's disk cache, where each song's measured peak is kept:
    /// see [`ceilings`]. Without it, a song is played again in each process.
    pub cache: Option<std::path::PathBuf>,
    /// The songs the database's `System` names, for the MSU-1 numbering.
    pub system_songs: Vec<String>,
    /// And every song the game's events and maps name: see
    /// [`crate::game::Game::track_numbers`].
    pub named_songs: Vec<String>,
    /// At which tempos and balances the game asks for each song: what its MSU-1 tracks
    /// are built at. See [`tempos`].
    pub song_tempos: tempos::Asks,
    /// Up to where the ARAM holds samples. Only the tests change it.
    pub aram_end: i64,
    /// Per package, whether its first song plays on entering —the map's own,
    /// the boot's, the battle's—: see `parse` in `job`. A package not listed
    /// here is taken as if it did. It decides whether a package that does
    /// not fit keeps that song or sends every one to its `PlayBGM`: see
    /// `relief`.
    pub enters: Vec<bool>,
}

/// A song, built.
#[derive(Clone, Debug)]
pub struct Built {
    pub name: String,
    pub stream: Vec<u8>,
    pub sounds: Vec<Sound>,
    pub writes: Vec<Write>,
    /// None for a song without a MIDI.
    pub headroom: Option<f64>,
    pub seconds: f64,
    /// The MSU-1 track, if it has something to come from: the song's number,
    /// which is its track nearest to the centre and to tempo 100.
    pub track: Option<u8>,
    /// And every one of its tracks, by balance and tempo, that one among them.
    pub tracks: Vec<tempos::Track>,
    /// What fraction of its notes has its sample, and what fraction of the
    /// note-time is lost for lack of voices —and would be lost with any rule—.
    pub notes_sound: Option<f64>,
    pub lost: Option<(f64, f64)>,
    pub allocation: Vec<Allotted>,
    pub parsed: Option<Parsed>,
}

impl Built {
    /// How long it lasts: one frame past its last write.
    pub fn length(&self) -> i64 {
        self.writes.last().map_or(0, |w| w.0 + 1)
    }

    /// Which samples it uses: the values its stream writes to SRCN.
    pub fn samples(&self) -> Result<Vec<u8>> {
        stream::samples_of(&self.stream, &self.sounds)
    }
}

/// The music of a cartridge.
pub struct Music {
    pub driver: Vec<u8>,
    pub bank: Bank,
    pub songs: Vec<Built>,
    /// The sound effects, in the order they were requested: each one's
    /// number is its place here.
    pub effects: Vec<SoundEffect>,
    /// Each sound effect's place among the directory entries they share.
    pub place: BTreeMap<String, usize>,
    /// How many places they share.
    pub places: usize,
    pub packages: Vec<Package>,
    /// Up to where the ARAM holds samples: the job's.
    pub aram_end: i64,
    /// What the packages that did not fit lost to fit: see [`relief`].
    pub losses: Vec<Loss>,
}

impl Music {
    /// A sound effect's SRCN: its place after the music's samples.
    pub fn srcn(&self, effect: &str) -> Option<usize> {
        self.place
            .get(effect)
            .map(|p| self.bank.entries().len() + p)
    }

    /// A sound effect's number.
    pub fn effect_id(&self, effect: &str) -> Option<usize> {
        self.effects.iter().position(|e| e.name == effect)
    }

    /// Every sample of the cartridge, numbered as the directory: the music's
    /// —each distinct one once—, followed by the sound effects.
    pub fn all_samples(&self) -> Vec<(&[u8], usize)> {
        self.bank
            .entries()
            .into_iter()
            .map(|v| (v.data.as_slice(), v.loop_block))
            .chain(
                self.effects
                    .iter()
                    .map(|e| (e.data.as_slice(), e.loop_block)),
            )
            .collect()
    }
}

/// A song's view of the bank: its programs and its hits point to the
/// samples it was given, copies included.
struct SongBank<'a> {
    bank: &'a Bank,
    samples: &'a Samples,
    melodic: BTreeMap<u8, usize>,
    hits: BTreeMap<(u8, u8), usize>,
    envelopes: &'a RefCell<HashMap<(u8, u8), (u8, u8, u8)>>,
}

impl Instruments for SongBank<'_> {
    fn sample(&self, index: usize) -> SampleInfo {
        let v = &self.bank.voices[index];
        SampleInfo {
            root: v.root as f64,
            rate: v.rate,
            frames: v.frames as i64,
        }
    }
    fn melodic(&self, program: u8) -> Option<usize> {
        self.melodic.get(&program).copied()
    }
    fn hit(&self, kit: u8, key: u8) -> Option<(usize, Option<KitHit>)> {
        kits::hit(&self.samples.font, &self.hits, kit, key)
    }
    fn pan(&self, drums: bool, program: u8, key: u8) -> f64 {
        self.samples.font.pan(drums, program, key)
    }
    fn envelope(&self, program: u8, key: u8) -> Result<(u8, u8, u8)> {
        if let Some(e) = self.envelopes.borrow().get(&(program, key)) {
            return Ok(*e);
        }
        let e = self.samples.envelope(program, key)?;
        self.envelopes.borrow_mut().insert((program, key), e);
        Ok(e)
    }
}

/// That the extra space the whole sound effects take fits, in each package,
/// in what the music left free: the bank is already allocated without
/// counting it, so if it does not fit there is nobody to take it from
/// without lowering an instrument's rate, and this stops saying which one.
///
/// And it says —without stopping— with which song that may be playing a
/// package's sound effects used to fit alongside at their usual size and no
/// longer fit whole: there they wait for the next `PlayBGM`.
#[allow(clippy::too_many_arguments)]
fn whole_effects_fit(
    bank: &Bank,
    packages: &[Package],
    inheritance: &[(String, usize)],
    effects: &BTreeMap<String, SoundEffect>,
    budgeted: &BTreeMap<String, i64>,
    names: &[String],
    whole: &BTreeMap<String, i64>,
    paid: &BTreeSet<String>,
) -> Result<()> {
    let mut keys_of: HashMap<&str, BTreeSet<Key>> = HashMap::new();
    for p in packages {
        keys_of.insert(
            &p.name,
            p.songs.iter().flat_map(|&t| bank.keys_of(t)).collect(),
        );
    }
    fn own_effects<'a>(
        p: &'a Package,
        effects: &BTreeMap<String, SoundEffect>,
    ) -> BTreeSet<&'a String> {
        p.effects
            .iter()
            .filter(|e| effects.contains_key(*e))
            .collect()
    }
    let mut not_fitting = Vec::new();
    for p in packages {
        let own = own_effects(p, effects);
        let whole_ones: Vec<&str> = own
            .iter()
            .filter(|e| whole.contains_key(**e) && !paid.contains(**e))
            .map(|e| e.as_str())
            .collect();
        if whole_ones.is_empty() {
            continue;
        }
        let effect_bytes: i64 = own.iter().map(|e| effects[*e].data.len() as i64).sum();
        // The package, and each of its separate songs, which is uploaded with
        // the same sound effects.
        let mut cases: Vec<Option<usize>> = vec![None];
        cases.extend(p.separate.iter().map(|&t| Some(t)));
        for case in cases {
            let music = match case {
                None => bank.takes(&keys_of[p.name.as_str()]),
                Some(t) => bank.takes(&bank.keys_of(t)),
            };
            if music + effect_bytes > bank.free {
                not_fitting.push(format!(
                    "{} in package {}{} ({} B over)",
                    whole_ones.join(", "),
                    p.name,
                    case.map_or(String::new(), |t| format!(">{}", names[t])),
                    music + effect_bytes - bank.free
                ));
            }
        }
    }
    if !not_fitting.is_empty() {
        return Err(Bad::new(format!(
            "the whole sound effects do not fit without lowering an instrument's rate: {}. \
             Lower their rate in [sound_effects.whole], or remove them",
            not_fitting.join("; ")
        )));
    }
    let mut effects_of: HashMap<&str, BTreeSet<&String>> = HashMap::new();
    for p in packages {
        effects_of.insert(&p.name, own_effects(p, effects));
    }
    for (name, inherited) in inheritance {
        let own = &effects_of[name.as_str()];
        if !own
            .iter()
            .any(|e| whole.contains_key(*e) && !paid.contains(*e))
        {
            continue;
        }
        let keys: BTreeSet<Key> = keys_of[name.as_str()]
            .iter()
            .cloned()
            .chain(bank.keys_of(*inherited))
            .collect();
        let music = bank.takes(&keys);
        let before = music + own.iter().map(|e| budgeted[*e]).sum::<i64>();
        let now = music
            + own
                .iter()
                .map(|e| effects[*e].data.len() as i64)
                .sum::<i64>();
        if before <= bank.free && bank.free < now {
            outln!(
                "  with {} playing, the whole sound effects of package {name} do not fit \
                 alongside: they wait for the PlayBGM",
                names[*inherited]
            );
        }
    }
    Ok(())
}

/// The same stop, saying in its own line which song it is about and which
/// packages carry it —a map's is named by its number—: whoever reads it is
/// about to leave a map out of the cartridge, and which one is what they
/// need. A `compile` job without packages gives each song its own, named
/// as the song, and that says nothing more.
fn in_song(bad: Bad, packages: &[Package], i: usize, name: &str) -> Bad {
    let carry: Vec<String> = packages
        .iter()
        .filter(|p| {
            p.name != name
                && (p.songs.contains(&i) || p.exits.contains(&i) || p.separate.contains(&i))
        })
        .map(|p| {
            if p.name.parse::<i64>().is_ok() {
                format!("map {}", p.name)
            } else {
                format!("package {}", p.name)
            }
        })
        .collect();
    let whose = if carry.is_empty() {
        format!("song {name:?}")
    } else {
        format!("song {name:?}, in {}", carry.join(", "))
    };
    Bad(format!("{whose}: {}", bad.0))
}

/// Every song of the cartridge, sharing a single sample bank: one directory
/// entry per key, as before identical samples were merged. [`build`] is
/// this and [`merge_identical`].
pub fn build_per_key(job: &Job, game: &Game, samples: &Samples) -> Result<Music> {
    let names = &job.songs;
    let driver = spc700::driver();
    let whole = game.whole_effects()?;
    let paid = game.paid_by_music()?;

    let parsed: Vec<Option<Parsed>> = names
        .iter()
        .map(|n| song::read(n, game))
        .collect::<Result<_>>()?;
    let root_keys = bank::most_used_zones(&parsed, &samples.font);
    let keys_of: Vec<BTreeSet<Key>> = parsed
        .iter()
        .map(|p| bank::song_keys(p.as_ref(), &root_keys))
        .collect();

    // **All** the sound effects go in: which ones fit is decided by the ROM
    // map by map, when it builds its audio package. They are built before
    // the bank because what each package's take is the first thing
    // subtracted.
    let mut effect_list: Vec<SoundEffect> = Vec::new();
    let mut wavs: HashMap<String, Option<(Vec<i64>, i64)>> = HashMap::new();
    for name in &job.effects {
        if effect_list.iter().any(|e| &e.name == name) || wavs.contains_key(name) {
            continue;
        }
        let wav = effects::wav_of(game, name);
        if let Some(e) = effects::build(name, wav.as_ref(), effects::SE_RATE, &whole)? {
            effect_list.push(e);
        }
        wavs.insert(name.clone(), wav);
    }
    let built_effects: BTreeMap<String, SoundEffect> = effect_list
        .iter()
        .map(|e| (e.name.clone(), e.clone()))
        .collect();
    // What the music budgets for each sound effect: the usual one, even if
    // it goes whole.
    let mut budgeted: BTreeMap<String, i64> = built_effects
        .iter()
        .map(|(n, e)| (n.clone(), e.data.len() as i64))
        .collect();
    for n in built_effects.keys() {
        if whole.contains_key(n) && !paid.contains(n) {
            let usual = effects::build(n, wavs[n].as_ref(), effects::SE_RATE, &BTreeMap::new())?
                .expect("it was built once");
            budgeted.insert(n.clone(), usual.data.len() as i64);
        }
    }

    // The keys the SoundFont has; the rest do not play anywhere.
    let mut keys_of_present = Vec::new();
    for ks in &keys_of {
        let mut present = BTreeSet::new();
        for k in ks {
            if samples.sample(k, bank::NATIVE)?.is_some() {
                present.insert(k.clone());
            }
        }
        keys_of_present.push(present);
    }
    let mut packages: Vec<Package> = job.packages.clone().unwrap_or_else(|| {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| Package {
                name: n.clone(),
                songs: vec![i],
                ..Default::default()
            })
            .collect()
    });

    // A package whose music would go below the floor rate, 6 kHz, next to
    // its sound effects is relieved before anything is allocated: its songs
    // after the first go separate and the sound effects at the end of its
    // list are left out. What it takes to know that is what each sample
    // takes at the floor rate, and at the minimum for the pairs with a song
    // that may be playing on arrival. `free` is the ARAM with the directory as it is now —the copies
    // only make it smaller, so a package that fits here may still not; a
    // package that does not fit here surely does not—, and `room` the ARAM
    // with the directory full, less the allocation's margin, so that what is
    // relieved fits whatever the copies add.
    let mut sizes: HashMap<Key, Sizes> = HashMap::new();
    for k in keys_of_present.iter().flatten() {
        if sizes.contains_key(k) {
            continue;
        }
        let (Some(least), Some(native)) = (
            samples.sample(k, bank::FLOOR)?,
            samples.sample(k, bank::NATIVE)?,
        ) else {
            continue;
        };
        let floor = relief::floor_bytes(native.data.len() as i64, native.rate);
        sizes.insert(
            k.clone(),
            Sizes {
                minimum: least.data.len() as i64,
                floor,
            },
        );
    }
    let present: BTreeSet<&Key> = keys_of_present.iter().flatten().collect();
    let places_at_least = packages
        .iter()
        .map(|p| {
            p.effects
                .iter()
                .filter(|e| built_effects.contains_key(*e))
                .collect::<BTreeSet<_>>()
                .len()
        })
        .max()
        .unwrap_or(0) as i64;
    let free_now = bank::free_for(present.len() as i64, places_at_least, job.aram_end);
    let room = bank::free_for(
        bank::DIRECTORY_MAX - places_at_least,
        places_at_least,
        job.aram_end,
    ) - bank::ARAM_MARGIN;
    let enters: Vec<bool> = (0..packages.len())
        .map(|i| job.enters.get(i).copied().unwrap_or(true))
        .collect();
    let mut losses = relief::relieve(
        &mut packages,
        &enters,
        &keys_of_present,
        &sizes,
        &budgeted,
        free_now,
        room,
        names,
    );
    // And the same for a package next to a song that may be playing when it
    // loads: a pair that does not fit at the minimum is not asked for.
    let (inheritance, more) = relief::relieve_inheritance(
        &job.inheritance,
        &packages,
        &keys_of_present,
        &sizes,
        free_now,
        names,
    );
    losses.extend(more);

    // What has to fit together: each package with its sound effects; each
    // exit song alone; and each package with the song that may be playing
    // when it loads, without its sound effects. And the same ones with what
    // the sound effects really take, which is what the copies that lower no
    // one allocate with.
    let (mut groups, mut real) = (Vec::new(), Vec::new());
    let mut songs_of: HashMap<&str, Vec<usize>> = HashMap::new();
    for p in &packages {
        songs_of.insert(&p.name, p.songs.clone());
        let own: BTreeSet<&String> = p
            .effects
            .iter()
            .filter(|e| built_effects.contains_key(*e))
            .collect();
        let effect_bytes: i64 = own.iter().map(|e| budgeted[*e]).sum();
        let real_bytes: i64 = own
            .iter()
            .map(|e| built_effects[*e].data.len() as i64)
            .sum();
        groups.push(Group {
            name: p.name.clone(),
            songs: p.songs.clone(),
            effect_bytes,
        });
        real.push(Group {
            name: p.name.clone(),
            songs: p.songs.clone(),
            effect_bytes: real_bytes,
        });
        for &t in &p.exits {
            let g = Group {
                name: format!("{}>{}", p.name, names[t]),
                songs: vec![t],
                effect_bytes: 0,
            };
            groups.push(g.clone());
            real.push(g);
        }
        for &t in &p.separate {
            let name = format!("{}>{}", p.name, names[t]);
            groups.push(Group {
                name: name.clone(),
                songs: vec![t],
                effect_bytes,
            });
            real.push(Group {
                name,
                songs: vec![t],
                effect_bytes: real_bytes,
            });
        }
    }
    for (name, inherited) in &inheritance {
        let mut songs = songs_of.get(name.as_str()).cloned().ok_or_else(|| {
            Bad::new(format!(
                "inheritance names package {name:?}, which is not one"
            ))
        })?;
        songs.push(*inherited);
        let g = Group {
            name: format!("{name}+{}", names[*inherited]),
            songs,
            effect_bytes: 0,
        };
        groups.push(g.clone());
        real.push(g);
    }
    let effect_names: Vec<String> = effect_list.iter().map(|e| e.name.clone()).collect();
    let place = bank::effect_places(
        &packages
            .iter()
            .map(|p| p.effects.clone())
            .collect::<Vec<_>>(),
        &effect_names,
    );
    let places = place.values().max().map_or(0, |m| m + 1);
    // SRCN is one byte: what does not fit in the directory next to the
    // sound effects' places is left out, and it is silent like a key the
    // SoundFont lacks.
    let dropped = bank::drop_surplus(&mut keys_of_present, bank::DIRECTORY_MAX - places as i64);
    if !dropped.is_empty() {
        outln!(
            "  WARNING, the directory holds {} samples and the music asks for {}: {} left out, so the \
             notes that use them are silent (the least used, ties by key order): {}",
            bank::DIRECTORY_MAX - places as i64,
            bank::DIRECTORY_MAX - places as i64 + dropped.len() as i64,
            dropped.len(),
            dropped.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>().join(", ")
        );
    }
    // Never fewer than the places the effects really take: the copies
    // would fill the directory the sound effects need.
    let usual = (effect_list.len() as i64)
        .min(game.effect_slots_of_first_copies()?)
        .max(places as i64);
    let assignment: Assignment = bank::copies(
        samples,
        &keys_of_present,
        &groups,
        places as i64,
        usual,
        &real,
        job.aram_end,
        bank::ARAM_MARGIN,
    )?;
    let all_keys: BTreeSet<Key> = assignment
        .iter()
        .flat_map(|a| a.values().cloned())
        .collect();
    let free = bank::free_for(all_keys.len() as i64, places as i64, job.aram_end);
    let constraints = bank::constraints_for(&assignment, &real, free);
    let bank = Bank::new(
        samples,
        &all_keys,
        constraints,
        free,
        assignment,
        bank::ARAM_MARGIN,
    )?;
    whole_effects_fit(
        &bank,
        &packages,
        &inheritance,
        &built_effects,
        &budgeted,
        names,
        &whole,
        &paid,
    )?;
    let bank = kits::fit(bank, samples, &parsed, &real, places as i64, job.aram_end)?;
    if bank.keys.len() as i64 > bank::DIRECTORY_MAX {
        return Err(Bad::new(format!(
            "the bank has {} samples and a song names them with a byte",
            bank.keys.len()
        )));
    }

    let numbers = game.track_numbers(&job.system_songs, &job.named_songs)?;
    let tracks = tempos::tracks(&numbers, &job.song_tempos);
    let tracks_of = |name: &str| -> (Option<u8>, Vec<tempos::Track>) {
        let name = name.to_lowercase();
        (
            numbers.get(&name).copied(),
            tracks.get(&name).cloned().unwrap_or_default(),
        )
    };
    let envelopes = RefCell::new(HashMap::new());
    let init = stream::init_writes();
    // What song `i` makes with `headroom`: its frames of writes, and with
    // `allocation`, which voice each note got.
    let frames_of = |i: usize,
                     name: &str,
                     parsed: &Parsed,
                     headroom: f64,
                     allocation: Option<&mut Vec<Allotted>>| {
        let (melodic, hits) = bank.for_song(i);
        let view = SongBank {
            bank: &bank,
            samples,
            melodic,
            hits,
            envelopes: &envelopes,
        };
        voices::build_events(
            &parsed.notes,
            &parsed.voices,
            &parsed.programs,
            &view,
            &parsed.controls,
            allocation,
            headroom,
        )
        .map_err(|e| in_song(e, &packages, i, name))
    };
    // A song's writes as the model of the S-DSP plays them, with the
    // samples they name: by key index, as `bank.voices` has them, which is
    // what the songs are built with until `merge_identical`.
    let to_play = |name: &str, writes: Vec<Write>| {
        ceilings::Song::new(name, writes, |srcn| {
            bank.voices
                .get(srcn as usize)
                .map(|v| (v.data.as_slice(), v.loop_block * BLOCK_BYTES))
        })
    };
    let build_song = |i: usize, name: &String, parsed: Parsed, headroom: f64| -> Result<Built> {
        let (track, tracks) = tracks_of(name);
        let mut allocation = Vec::new();
        let frames = frames_of(i, name, &parsed, headroom, Some(&mut allocation))?;
        let reference = stream::writes(&frames, parsed.length, &init);
        let (flat, sounds) = stream::pack(&frames, parsed.length, &init)
            .map_err(|e| in_song(e, &packages, i, name))?;
        stream::check(name, &flat, &sounds, &reference)?;
        // The same, with what it repeats read from where it first said it:
        // the writes are checked again, following the repeats as the 65816
        // does, write by write and frame by frame.
        let bytes = stream::fold(&flat).map_err(|e| in_song(e, &packages, i, name))?;
        stream::check(name, &bytes, &sounds, &reference)?;
        // How many of its notes reach the stream. A note whose program is not
        // in the bank **does not play quieter: it does not exist**.
        let (melodic, hits) = bank.for_song(i);
        let (mut total, mut sounding) = (0usize, 0usize);
        for note in &parsed.notes {
            if !parsed.voices.contains_key(&note.channel) {
                continue;
            }
            total += 1;
            let has = if note.channel == midi::DRUM_CHANNEL {
                kits::hit(&samples.font, &hits, note.kit, note.pitch).is_some()
            } else {
                melodic.contains_key(&parsed.program(note.channel))
            };
            sounding += has as usize;
        }
        Ok(Built {
            name: name.clone(),
            stream: bytes,
            sounds,
            headroom: Some(headroom),
            seconds: parsed.length as f64 / TICKS_PER_SECOND as f64,
            track,
            tracks,
            notes_sound: Some(sounding as f64 / total.max(1) as f64),
            lost: Some(voices::lost_time(&allocation, &parsed.notes)),
            writes: reference,
            allocation,
            parsed: Some(parsed),
        })
    };

    // Each song's volume ceiling: played at half the headroom in the model
    // of the S-DSP —at half that again if it clips even so—, and the highest
    // that leaves its peak below the cap. See `ceilings`.
    let fixed = job.fixed_headroom.filter(|h| *h != 0.0);
    let mut measured: Vec<Option<ceilings::Played>> = vec![None; names.len()];
    let mut measured_with = vec![ceilings::MEASURING_HEADROOM; names.len()];
    let started = std::time::Instant::now();
    let (mut how_many, mut new) = (0, 0);
    if fixed.is_none() {
        let mut pending: Vec<usize> = (0..names.len()).filter(|&i| parsed[i].is_some()).collect();
        for _halving in 0..=ceilings::HALVINGS {
            if pending.is_empty() {
                break;
            }
            let mut to_measure = Vec::new();
            for &i in &pending {
                let parsed = parsed[i].as_ref().expect("only songs with a MIDI");
                let frames = frames_of(i, &names[i], parsed, measured_with[i], None)?;
                to_measure.push(to_play(
                    &names[i],
                    stream::writes(&frames, parsed.length, &init),
                )?);
            }
            let ceilings::Measured { played, new: n } =
                ceilings::measure(&to_measure, job.cache.as_deref());
            how_many += played.len();
            new += n;
            let mut clipping = Vec::new();
            for (&i, p) in pending.iter().zip(played) {
                if p.clipped == 0 {
                    measured[i] = Some(p);
                } else {
                    measured_with[i] /= 2.0;
                    clipping.push(i);
                }
            }
            pending = clipping;
        }
        if !pending.is_empty() {
            return Err(Bad::new(format!(
                "these songs clip even with every voice at a headroom of {:?}, so their volume \
                 ceiling cannot be measured: {}",
                ceilings::MEASURING_HEADROOM / 2f64.powi(ceilings::HALVINGS as i32),
                pending
                    .iter()
                    .map(|&i| names[i].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
    }
    let headroom_of = |i: usize| -> f64 {
        fixed.unwrap_or_else(|| {
            measured[i].map_or(sdsp::HEADROOM, |p| {
                ceilings::ceiling(p.peak as f64, measured_with[i], sdsp::HEADROOM)
            })
        })
    };

    let mut songs = Vec::new();
    for (i, (name, parsed)) in names.iter().zip(parsed).enumerate() {
        let Some(parsed) = parsed else {
            let (track, tracks) = tracks_of(name);
            songs.push(Built {
                name: name.clone(),
                stream: vec![OP_END],
                sounds: Vec::new(),
                writes: Vec::new(),
                headroom: None,
                seconds: 0.0,
                track,
                tracks,
                notes_sound: None,
                lost: None,
                allocation: Vec::new(),
                parsed: None,
            });
            continue;
        };
        songs.push(build_song(i, name, parsed, headroom_of(i))?);
    }

    // The songs whose ceiling brings them close to the cap, played again
    // with it: each voice's volume is rounded to an integer, so the peak
    // does not scale exactly. One that clips is lowered by as much as it
    // went over, and played again.
    let mut again: Vec<usize> = (0..songs.len())
        .filter(|&i| {
            measured[i]
                .is_some_and(|p| ceilings::is_close(p.peak, measured_with[i], headroom_of(i)))
        })
        .collect();
    let mut went_down = BTreeSet::new();
    for _round in 0..4 {
        if again.is_empty() {
            break;
        }
        let to_measure = again
            .iter()
            .map(|&i| to_play(&songs[i].name, songs[i].writes.clone()))
            .collect::<Result<Vec<_>>>()?;
        let ceilings::Measured { played, new: n } =
            ceilings::measure(&to_measure, job.cache.as_deref());
        how_many += played.len();
        new += n;
        let mut lowered = Vec::new();
        for (&i, p) in again.iter().zip(played) {
            if p.clipped == 0 {
                continue;
            }
            let current = songs[i].headroom.expect("a measured song has a headroom");
            let parsed = songs[i]
                .parsed
                .take()
                .expect("a measured song has its MIDI");
            let name = songs[i].name.clone();
            songs[i] = build_song(i, &name, parsed, ceilings::lowered(current, p.peak))?;
            lowered.push(i);
            went_down.insert(name);
        }
        again = lowered;
    }
    if how_many != 0 {
        outln!(
            "  volume ceilings: {how_many} plays of a song in the S-DSP, {new} of them new and the \
             rest from the cache, in {:.1} s",
            started.elapsed().as_secs_f64()
        );
    }
    if !went_down.is_empty() {
        outln!(
            "  volume ceilings that went down again, played with theirs: {}",
            went_down.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
    if !again.is_empty() {
        return Err(Bad::new(format!(
            "these songs still clip after their volume ceiling went down four times: {}",
            again
                .iter()
                .map(|&i| songs[i].name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    Ok(Music {
        driver,
        bank,
        songs,
        effects: effect_list,
        place,
        places,
        packages,
        aram_end: job.aram_end,
        losses,
    })
}

/// Every song of the cartridge, sharing a single sample bank, with the
/// identical samples merged: what the cartridge gets.
pub fn build(job: &Job, game: &Game, samples: &Samples) -> Result<Music> {
    let mut music = build_per_key(job, game, samples)?;
    merge_identical(&mut music)?;
    Ok(music)
}

/// Two keys whose samples came out the same become one directory entry
/// —see [`Bank::directory`]—, and the songs are renumbered to it: what each
/// sound and each write sends to SRCN. The streams do not change, since
/// they name sounds and not samples.
///
/// After the volume ceilings, on purpose: they are measured with the key
/// numbering, and what is heard is the same —the same BRR and loop behind
/// each note, which `sounds_the_same` checks—, so each song's ceiling is
/// still the one measured.
pub fn merge_identical(music: &mut Music) -> Result<()> {
    let bank = &mut music.bank;
    bank.directory = bank::directory(&bank.voices);
    let bank = &music.bank;
    let entries = bank.entries();
    let entry = |v: u8| -> u8 { bank.directory.get(v as usize).map_or(v, |&e| e as u8) };
    for song in music.songs.iter_mut() {
        if song.sounds.is_empty() {
            continue;
        }
        for sound in song.sounds.iter_mut() {
            sound[2] = entry(sound[2]);
        }
        // What the ROM writes now: the 65816 skips a register that already
        // has its value, so an SRCN that went from one copy to the other
        // and now stays is one write less.
        let writes = stream::decode(&song.stream, &song.sounds)?;
        let sample_before = |i: u8| {
            bank.voices
                .get(i as usize)
                .map(|v| (v.data.as_slice(), v.loop_block))
        };
        let sample_after = |i: u8| {
            entries
                .get(i as usize)
                .map(|v| (v.data.as_slice(), v.loop_block))
        };
        sounds_the_same(
            &song.name,
            &song.writes,
            sample_before,
            &writes,
            sample_after,
        )?;
        song.writes = writes;
    }
    Ok(())
}

/// That two lists of writes make the DSP sound the same, being
/// `sample_before` and `sample_after` what each SRCN value has behind it
/// —its BRR and its loop—: every write that is not an SRCN is the same, in
/// the same frame and order, and when each one is written every voice has
/// the same sample behind its SRCN. An SRCN write may be missing in `after`
/// where it changed nothing.
pub fn sounds_the_same<'a>(
    name: &str,
    before: &[Write],
    sample_before: impl Fn(u8) -> Option<(&'a [u8], usize)>,
    after: &[Write],
    sample_after: impl Fn(u8) -> Option<(&'a [u8], usize)>,
) -> Result<()> {
    let is_srcn = |w: &Write| stream::is_voice_register(w.1) && w.1 & 0x0F == sdsp::V_SRCN;
    let (mut srcn_before, mut srcn_after) = ([None; 8], [None; 8]);
    let mut rest = after.iter();
    let bad = |what: String| {
        Bad::new(format!(
            "the music of {name} sounds different merging its samples: {what}"
        ))
    };
    for w in before {
        if is_srcn(w) {
            srcn_before[(w.1 >> 4) as usize] = sample_before(w.2);
            continue;
        }
        let other = loop {
            match rest.next() {
                Some(x) if is_srcn(x) => srcn_after[(x.1 >> 4) as usize] = sample_after(x.2),
                Some(x) => break x,
                None => return Err(bad(format!("write {w:?} is missing"))),
            }
        };
        if other != w {
            return Err(bad(format!("{other:?} where it was {w:?}")));
        }
        if srcn_before != srcn_after {
            return Err(bad(format!("another sample behind SRCN at {w:?}")));
        }
    }
    if let Some(x) = rest.find(|x| !is_srcn(x)) {
        return Err(bad(format!("{x:?} is more")));
    }
    if before.last().map(|w| w.0) != after.last().map(|w| w.0) {
        return Err(bad("it lasts another length".into()));
    }
    Ok(())
}

/// What the cartridge's compiler prints about the music: each song, the
/// shared bank, and what each package has left over.
pub fn report(music: &Music, boot: Option<usize>) -> Vec<String> {
    let mut out = Vec::new();
    for (i, song) in music.songs.iter().enumerate() {
        // The percentage of notes that reach the stream goes here and not
        // hidden: it is what is heard as "it's missing voices".
        let sound = song.notes_sound;
        // And how much of what does have a sample is lost for lack of
        // voices, against what would be lost with no remedy with eight.
        let (lost, floor) = song.lost.unwrap_or((0.0, 0.0));
        out.push(format!(
            "  {i}. {:<16} {:4.0} s, {:6} B of stream and {:4} of sounds, {} of the notes, \
             {:.0}% of note-time without a voice (floor {:.0}%){}",
            song.name,
            song.seconds,
            song.stream.len(),
            6 * song.sounds.len(),
            match sound {
                Some(s) if s <= 0.999 => format!("{:.0}%", 100.0 * s),
                _ => "all".to_string(),
            },
            100.0 * lost,
            100.0 * floor,
            if Some(i) == boot {
                ", plays from boot"
            } else {
                ""
            }
        ));
    }
    if music.songs.is_empty() {
        return out;
    }
    let bank = &music.bank;
    out.push(format!(
        "  shared bank: {} samples, {} B in the cartridge; each package has {} B of ARAM for its \
         samples",
        bank.entries().len(),
        bank.entries().iter().map(|v| v.data.len()).sum::<usize>(),
        bank.free
    ));
    // What rate each sample ended up at and which package limited it: it is
    // what is heard, and what says where to look for room if needed. A key
    // with copies comes out once per copy, with the songs that use it.
    let mut use_: HashMap<&Key, Vec<&str>> = HashMap::new();
    for (song, its) in music.songs.iter().zip(&bank.assignment) {
        for sample in its.values() {
            use_.entry(sample).or_default().push(&song.name);
        }
    }
    for (key, voice) in bank.keys.iter().zip(&bank.voices) {
        let copied = key.is_copy() || bank.keys.iter().any(|k| k != key && key.is_prefix_of(k));
        let name: String = voice.name.trim().chars().take(10).collect();
        out.push(format!(
            "    {} {:3} {:<10} {:5.1} kHz, {:5} B{}{}{}",
            if key.is_hit() { "hit     " } else { "program " },
            key.number(),
            name,
            voice.rate / 1000.0,
            voice.data.len(),
            if key.is_of_a_kit() {
                format!(", kit {}", key.kit_and_key().0)
            } else if key.is_hit() {
                String::new()
            } else {
                format!(", root {}", voice.root)
            },
            bank.limited_by
                .get(key)
                .map_or(String::new(), |n| format!(", limited by {n}")),
            if copied {
                format!(
                    ", for {}",
                    use_.get(key).map_or(String::new(), |u| u.join(" "))
                )
            } else {
                String::new()
            }
        ));
    }
    // And how much each package has left over, with its sound effects: the
    // whole ones with what they really take.
    for r in &bank.constraints {
        let takes = bank.takes(&r.keys);
        let name: String = r.name.chars().take(28).collect();
        out.push(format!(
            "    package {name:<28} {takes:5} B of samples, {:5} left over",
            r.free - takes
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merging_samples_is_refused_where_it_would_sound_different() {
        let (a, b): (&[u8], &[u8]) = (&[1; 9], &[2; 9]);
        // Voice 0: SRCN, then KON. Before, keys 0 and 1 are the same BRR.
        let srcn = sdsp::V_SRCN;
        let before = [
            (0, srcn, 0),
            (0, sdsp::KON, 1),
            (5, srcn, 1),
            (5, sdsp::KON, 1),
        ];
        let same = |i: u8| Some((if i < 2 { a } else { b }, 0));
        // Merged, key 1 is entry 0, and its write is skipped: the same.
        let after = [(0, srcn, 0), (0, sdsp::KON, 1), (5, sdsp::KON, 1)];
        let merged = |i: u8| Some((if i < 1 { a } else { b }, 0));
        sounds_the_same("x", &before, same, &after, merged).unwrap();
        // With another BRR behind entry 0, or another loop, it is refused.
        let other = |_: u8| Some((b, 0));
        assert!(sounds_the_same("x", &before, same, &after, other).is_err());
        let looped = |_: u8| Some((a, 1));
        assert!(sounds_the_same("x", &before, same, &after, looped).is_err());
        // And so is a write that is not an SRCN going missing.
        assert!(sounds_the_same("x", &before, same, &after[..2], merged).is_err());
    }

    #[test]
    fn a_song_that_stops_says_which_maps_carry_it() {
        let package = |name: &str, songs: Vec<usize>, separate: Vec<usize>| Package {
            name: name.into(),
            songs,
            separate,
            ..Default::default()
        };
        let packages = [
            package("10", vec![0, 1], vec![]),
            package("12", vec![0], vec![]),
            package("63", vec![], vec![1]),
            package("pelea", vec![1], vec![]),
        ];
        assert_eq!(
            in_song(Bad::new("too many"), &packages, 1, "Boss").to_string(),
            "song \"Boss\", in map 10, map 63, package pelea: too many"
        );
        // A `compile` job: each song its own package, named as the song.
        assert_eq!(
            in_song(
                Bad::new("x"),
                &[package("Boss", vec![0], vec![])],
                0,
                "Boss"
            ),
            Bad::new("song \"Boss\": x")
        );
    }
}
