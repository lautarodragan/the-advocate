//! The music as a stage of a converter: what `cartridge` answers, as the
//! files it makes, by name. The converter calls [`cartridge`] as a
//! function, which compiles its job through [`compile`]; the crate's tests
//! call [`compile`] with jobs of their own.
//!
//! **It writes nothing**: what goes beside the cartridge and the `.msu`
//! come back as [`Files`], and whoever called it writes them where they go. **What it
//! says goes to standard output**, as it did when it was a process whose
//! output went out with the converter's: the lines `compile`'s library
//! prints while it decides —a package that does not fit, a directory that
//! drops samples— are printed from deep inside it, and are not an answer.
//!
//! The converter does not keep its answer in its cache: it is one per
//! cartridge, and it reads the runtime's `far_ram.s` (see
//! `cartridge::boot_frames_floor`), which its flags do not name.

use crate::bank::{self, Key, Samples};
use crate::cartridge::{self, Cartridge};
use crate::fail::{Bad, Result};
use crate::game::Game;
use crate::relief::Loss;
use crate::samples::SoundFontSamples;
use crate::tempos::{self, Asks};
use crate::{compile as compiler, emit, job, msu, msu_data, stream, versions};
use ditto::dump::Dump;
use ditto::schema::{EventCommandCode, System, TreeMapMapType};
use rm2k_project::{outln, suite, Project};
use rm2k_rules::tree::Tree;
use rm2k_snes_bytecode::level::Level;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What a command answers: every file it makes, by name.
pub type Files = BTreeMap<String, Vec<u8>>;

/// The name the `.msu` goes by among [`cartridge`]'s files: it does not go
/// into [`Flags::out`] with the rest, but where [`Flags::msu`] says.
pub const MSU: &str = ".msu";

/// The `.msu`'s index, `[[where, length]]` per entry, as JSON beside the
/// ROM: what a game's tests read to find an entry of the `.msu` they look
/// at, instead of a reader of the format of their own. Until 2026-11-27
/// they asked `rm2k-snes-audio msu-index`.
pub const MSU_INDEX: &str = "msu-index.json";

/// The directory beside the ROM with what each song's stream writes to the
/// DSP, one `<song index>.json.gz` each: see [`song_writes`]. Whoever
/// writes the files empties it first, so a cartridge with fewer songs
/// leaves no song of the last build behind.
pub const WRITES: &str = "music-writes";

/// Where the game, its RTP and its project are, as the converter's flags
/// give them.
#[derive(Debug, Clone, Default)]
pub struct Place {
    pub game_dir: PathBuf,
    pub rtp_dir: Option<PathBuf>,
    /// The directory where `advocate.toml` is; without it, it is looked up
    /// from the current directory upwards.
    pub project: Option<PathBuf>,
}

impl Place {
    pub fn game(&self) -> Result<Game> {
        Ok(Game {
            game_dir: self.game_dir.clone(),
            rtp_dir: self.rtp_dir.clone(),
            project: Project::locate(self.project.as_deref())?,
        })
    }
}

/// What [`cartridge`] reads besides its request: what the converter hands
/// it, which were the binary's flags while the crate had one.
#[derive(Debug, Clone)]
pub struct Flags {
    pub place: Place,
    /// The game's Ditto dump: the map tree and the database's System.
    pub data: PathBuf,
    /// The bank the samples come from.
    pub soundfont: PathBuf,
    /// Where the files and the `.msu` are going to be written. Only what it
    /// prints names them: it writes nothing there.
    pub out: PathBuf,
    pub msu: PathBuf,
    /// The converter's disk cache, where each song's volume ceiling is kept
    /// per mix —see `ceilings`—; None with `NO_CACHE=1`. What it keeps is
    /// a value of what was played, so the answer is the same with it and
    /// without it.
    pub cache: Option<PathBuf>,
}

/// What a person may open: indented, with a newline at the end.
pub fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a value is JSON") + "\n"
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// A job's music, compiled: what `audio.json` says, and with `emit`, the
/// sound effects' MSU-1 versions.
pub struct Compiled {
    pub music: compiler::Music,
    pub audio: Map<String, Value>,
    pub quality: Option<msu::Effects>,
    /// With `emit` and `Emit::msu_versions`, each package's own versions of
    /// its music's samples: see [`crate::versions`].
    pub versions: Option<versions::Versions>,
    /// With `emit`, `musicdata.inc` and `music.json`. `audio.json` is the
    /// caller's to write, with whatever it adds.
    pub files: Files,
}

/// Compiles a job: `musicdata.inc` and `music.json` with `emit`, and what
/// each song and the bank came out as, to standard output.
pub fn compile(
    job: &compiler::Job,
    emit: Option<&emit::Emit>,
    game: &Game,
    soundfont: &Path,
) -> Result<Compiled> {
    let samples = Samples {
        font: SoundFontSamples::open(soundfont)?,
    };
    let music = compiler::build(job, game, &samples)?;
    // What a package lost to fit in the ARAM, said here and in `audio.json`
    // —`losses`—; `cartridge` also answers them, for `degradations.json`.
    // See `relief`.
    for loss in &music.losses {
        outln!("  WARNING, {}", loss.text);
    }

    let bank = &music.bank;
    let mut out = Map::new();
    out.insert(
        "songs".into(),
        music
            .songs
            .iter()
            .map(|t| {
                Ok(json!({
                    "name": t.name,
                    "track": t.track,
                    "tracks": emit::tracks_json(t),
                    "samples": t.samples()?,
                    "seconds": t.seconds,
                    "stream": t.stream.len(),
                    "sounds": t.sounds.len(),
                    "headroom": t.headroom,
                    "notes_sound": t.notes_sound,
                    "lost": t.lost.map(|(l, f)| vec![l, f]),
                    "length": t.length(),
                }))
            })
            .collect::<Result<Vec<Value>>>()?
            .into(),
    );
    out.insert(
        "effects".into(),
        music
            .effects
            .iter()
            .map(|e| {
                json!({"name": e.name, "srcn": music.srcn(&e.name), "bytes": e.data.len(),
                       "rate": e.rate, "repeats": e.repeats})
            })
            .collect::<Vec<_>>()
            .into(),
    );
    out.insert("free".into(), json!(bank.free));
    out.insert("places".into(), json!(music.places));
    out.insert(
        "losses".into(),
        music
            .losses
            .iter()
            .map(|l| json!({"map": l.map, "kind": l.kind, "text": l.text}))
            .collect::<Vec<_>>()
            .into(),
    );
    out.insert("music_samples".into(), json!(bank.entries().len()));
    let key_map = |m: &BTreeMap<Key, Key>| -> Value {
        Value::Object(
            m.iter()
                .map(|(b, s)| (b.to_string(), json!(s.to_string())))
                .collect(),
        )
    };
    out.insert(
        "bank".into(),
        json!({
            "keys": bank.keys.iter().map(|k| k.to_string()).collect::<Vec<_>>(),
            "voices": bank.voices.iter().map(|v| json!({
                "name": v.name, "rate": v.rate, "bytes": v.data.len(), "root": v.root,
                "loop_block": v.loop_block})).collect::<Vec<_>>(),
            // By directory entry, which is what the writes say.
            "melodic": Value::Object(bank.melodic().iter().map(|(p, i)| (p.to_string(), json!(bank.directory[*i]))).collect()),
            "hits": Value::Object(bank.hits().iter().map(|((kit, p), i)| (
                if *kit == 0 { p.to_string() } else { format!("{p}:{kit}") },
                json!(bank.directory[*i]))).collect()),
            "assignment": bank.assignment.iter().map(key_map).collect::<Vec<_>>(),
            "limited_by": Value::Object(bank.limited_by.iter().map(|(k, n)| (k.to_string(), json!(n))).collect()),
            "constraints": bank.constraints.iter().map(|r| json!({
                "name": r.name, "keys": r.keys.iter().map(|k| k.to_string()).collect::<Vec<_>>(),
                "free": r.free})).collect::<Vec<_>>(),
        }),
    );

    let mut files = Files::new();
    let mut quality = None;
    let mut planned = None;
    if let Some(emit) = emit {
        if emit.msu_versions {
            let v = versions::plan(&music, emit, &samples)?;
            out.insert("versions".into(), versions::json(&v));
            planned = Some(v);
        }
        let text = emit::musicdata(&music, emit, planned.as_ref())?;
        files.insert("musicdata.inc".into(), text.into_bytes());
        files.insert(
            "music.json".into(),
            pretty(&emit::songs_json(&music.songs)).into_bytes(),
        );
        let rom = emit::rom_packages(&music, emit);
        out.insert("packages".into(), json!(rom));
        let (frames, bytes) = emit::boot_frames(&music, &rom[emit.start], emit.decompress_frames)?;
        out.insert("boot".into(), json!({"frames": frames, "bytes": bytes}));
        let effects = msu::effects(&music, emit, game)?;
        out.insert(
            "msu".into(),
            json!({
                "versions": effects.versions.iter().map(|v| json!({
                    "effect": v.effect, "rate": v.rate, "brr": hex(&v.data)})).collect::<Vec<_>>(),
                "packages": effects.packages.iter().map(|p| json!({
                    "name": p.name, "versions": p.versions, "rows": p.rows,
                    "pitches": p.pitches})).collect::<Vec<_>>(),
                "rates": Value::Object(effects.rates.iter().map(|(n, own)| (n.clone(), Value::Object(
                    own.iter().map(|(e, r)| (e.clone(), json!(r))).collect()))).collect()),
            }),
        );
        let boot = (emit.boot != 0xFF).then_some(emit.boot as usize);
        for line in compiler::report(&music, boot) {
            outln!("{line}");
        }
        quality = Some(effects);
    }
    Ok(Compiled {
        music,
        audio: out,
        quality,
        versions: planned,
        files,
    })
}

/// Every song the game names: each `PlayBGM` and `ChangeSystemBGM` of its
/// maps, its common events and its troops, and each map's song in the tree.
/// Read as plain JSON and not through the schema's types: only two fields
/// matter, and the walk is the same in the three kinds of file. The `code`
/// alone goes through the schema's type, which reads it in every shape the
/// dump has written it —a name since 2026-12, a number before—: compared
/// as a number, a `data/` written with names silently named no song.
///
/// `ChangeSystemBGM` is accepted undone, so its songs do not play yet; they
/// are counted anyway so that doing it does not renumber the tracks of a game
/// whose `Music/` does not fit in the byte: see `Game::track_numbers`.
///
/// And at which tempo and balance each of those commands asks for its song,
/// which is what the MSU-1 tracks are built at: see [`tempos`].
fn named_songs(dump: &Dump) -> Result<(BTreeSet<String>, Asks)> {
    fn walk(v: &Value, out: &mut BTreeSet<String>, asks: &mut Asks) {
        match v {
            Value::Object(o) => {
                let code = o
                    .get("code")
                    .and_then(|c| EventCommandCode::deserialize(c).ok());
                if matches!(
                    code,
                    Some(EventCommandCode::PlayBGM | EventCommandCode::ChangeSystemBGM)
                ) {
                    if let Some(name) = o.get("string").and_then(Value::as_str) {
                        out.insert(name.to_string());
                        // `PlayBGM`'s parameters are `[fade-in, volume,
                        // tempo, balance]`, and `ChangeSystemBGM`'s the same
                        // after the slot. Of those, only the ones the ROM
                        // plays: the battle's, the victory's and the Game
                        // Over's.
                        let at = |i: usize| {
                            let all = o.get("parameters").and_then(Value::as_array);
                            all.and_then(|p| p.get(i)).and_then(Value::as_i64)
                        };
                        let tempo = match code {
                            Some(EventCommandCode::PlayBGM) => Some(2),
                            _ => matches!(at(0).unwrap_or(0), 0 | 1 | 6).then_some(3),
                        };
                        if let Some(i) = tempo {
                            let (tempo, balance) = (at(i), at(i + 1));
                            tempos::ask(asks, name, tempo.unwrap_or(100), balance.unwrap_or(50));
                        }
                    }
                }
                // The tree's nodes: `music` is the song a map plays.
                if let Some(name) = o
                    .get("music")
                    .and_then(|m| m.get("name"))
                    .and_then(Value::as_str)
                {
                    out.insert(name.to_string());
                }
                o.values().for_each(|x| walk(x, out, asks));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out, asks)),
            _ => {}
        }
    }
    let answer = |e: ditto::lcf::Error| Bad::new(e.0);
    let mut out = BTreeSet::new();
    let mut asks = Asks::new();
    for path in dump.map_files().map_err(answer)? {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| Bad::new(format!("{}: {e}", path.display())))?;
        let map: Value = serde_json::from_str(&text)
            .map_err(|e| Bad::new(format!("{}: {e}", path.display())))?;
        walk(&map, &mut out, &mut asks);
    }
    for section in ["commonevents", "troops"] {
        walk(
            &dump.section::<Value>(section).map_err(answer)?,
            &mut out,
            &mut asks,
        );
    }
    let tree =
        serde_json::to_value(dump.tree().map_err(answer)?).map_err(|e| Bad::new(e.to_string()))?;
    walk(&tree, &mut out, &mut asks);
    Ok((out, asks))
}

/// What asks for a song besides the commands [`named_songs`] finds: each
/// map's own, and the songs the `System` gives the screens the ROM has. The
/// vehicles' are not here, because the ROM has none.
///
/// **The Game Over's is asked for at 100 and centred** whatever the `System` says, which
/// is how the ROM plays it: `bgm_level_reset`, in the runtime's
/// `bgm_level.s`.
fn other_asks(dump: &Dump, tree: &Tree, system: &System, asks: &mut Asks) -> Result<()> {
    let answer = |e: ditto::lcf::Error| Bad::new(e.0);
    for node in &dump.tree().map_err(answer)?.maps {
        if let Some(music) = tree
            .music(node.id)
            .filter(|_| node.r#type == TreeMapMapType::Map)
        {
            tempos::ask(asks, &music.name, music.tempo.into(), music.balance.into());
        }
    }
    for music in [
        &system.title_music,
        &system.battle_music,
        &system.battle_end_music,
        &system.inn_music,
    ] {
        tempos::ask(asks, &music.name, music.tempo.into(), music.balance.into());
    }
    tempos::ask(asks, &system.gameover_music.name, 100, 50);
    Ok(())
}

/// The game's four bytes for the `.msu`: `[rom] msu_data_signature`.
pub fn msu_magic(project: &Project) -> Result<[u8; 4]> {
    let text = project.ascii(&["rom", "msu_data_signature"], Some(4), None)?;
    Ok(text
        .as_bytes()
        .try_into()
        .expect("four ASCII characters are four bytes"))
}

/// What [`cartridge`] is asked: what the cartridge decided. The converter
/// builds it; the binary, while the crate had one, read it from
/// `--request`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    /// The event compiler's `songs`, as it answers them.
    pub songs: cartridge::Songs,
    /// The cartridge's maps, by number, in the order of the map table.
    pub maps: Vec<i64>,
    /// The index of the one it boots in.
    pub start: usize,
    /// Whether it has those screens: their songs come from the System.
    pub title: bool,
    pub game_over: bool,
    /// How many frames decompressing the boot map takes.
    pub decompress_frames: f64,
    /// Every quality battle backdrop, by number: its tiles and its colours,
    /// in hex in the JSON.
    #[serde(with = "hex_pairs")]
    pub backdrops: Vec<(Vec<u8>, Vec<u8>)>,
    /// Whether the samples may travel in the `.msu`: see
    /// `Emit::msu_samples`.
    #[serde(default)]
    pub msu_samples: bool,
    /// Whether each package's music goes to the `.msu` in a version of its
    /// own, for this cartridge alone: the converter's `--msu-versions`. The
    /// project's `[music] samples_per_package_in_msu` turns it on for all.
    #[serde(default)]
    pub msu_versions: bool,
    /// The movies the cartridge plays, in the order `OP_MOVIE` counts them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub movies: Vec<Movie>,
}

/// A movie the cartridge plays, already made into what the ROM reads:
/// `rm2k-snes-movies` says what each part is, and this stage only gives them
/// their place —the stream's in the `.msu`, the row's in `movie_table`, the
/// sound's among the tracks—.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Movie {
    pub name: String,
    /// The file, which the sound's track is decoded from.
    pub source: PathBuf,
    /// The MSU-1 track of its sound, or 0 if it has none; and the samples it
    /// lasts, which are its pictures'.
    pub track: u16,
    pub frames: usize,
    /// Its row of `movie_table`, without the place of its entry.
    pub record: Vec<u8>,
    /// Its entry of the `.msu`. Megabytes: not in the JSON.
    #[serde(skip)]
    pub stream: Vec<u8>,
}

/// The backdrops' bytes as `[[tiles, colors]]` of hex strings.
mod hex_pairs {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    type Pairs = Vec<(Vec<u8>, Vec<u8>)>;

    pub fn serialize<S: Serializer>(pairs: &Pairs, s: S) -> Result<S::Ok, S::Error> {
        let text: Vec<(String, String)> = pairs
            .iter()
            .map(|(t, c)| (super::hex(t), super::hex(c)))
            .collect();
        text.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Pairs, D::Error> {
        let bytes = |text: &str| super::unhex(text).ok_or_else(|| D::Error::custom("not hex"));
        Vec::<(String, String)>::deserialize(d)?
            .iter()
            .map(|(t, c)| Ok((bytes(t)?, bytes(c)?)))
            .collect()
    }
}

/// What [`cartridge`] answers: its files, and what the music lost to fit in
/// the ARAM —a package's songs that its `PlayBGM` uploads, its sound effects
/// left out—, which `audio.json` also says.
pub struct Answer {
    pub files: Files,
    pub losses: Vec<Loss>,
}

/// `cartridge`: a cartridge's music, from what the event compiler asked
/// for, as `musicdata.inc`, `music.json`, `audio.json`, `audio-job.json`,
/// `effects.json`, the `.msu` —under [`MSU`]—, its index and each song's
/// writes.
pub fn cartridge(flags: &Flags, request: &Request) -> Result<Answer> {
    let game = flags.place.game()?;

    // The game, from the dump.
    let answer = |e: ditto::lcf::Error| Bad::new(e.0);
    let dump = Dump::open(&flags.data).map_err(answer)?;
    let tree = Tree::from(&dump.tree().map_err(answer)?);
    let system: System = dump.section("system").map_err(answer)?;
    // Every song the System names —the title's, the battle's, Game Over's,
    // the vehicles'...—, for the MSU-1 numbering. Song names are ASCII: the
    // Shift-JIS leftovers of the RTP are in four messages of the database.
    let system_songs: BTreeSet<String> = [
        &system.title_music,
        &system.battle_music,
        &system.battle_end_music,
        &system.inn_music,
        &system.boat_music,
        &system.ship_music,
        &system.airship_music,
        &system.gameover_music,
    ]
    .iter()
    .map(|m| m.name.clone())
    .collect();

    // And every song the game names anywhere, for the same numbering: see
    // `Game::track_numbers`.
    let (named_songs, mut song_tempos) = named_songs(&dump)?;
    other_asks(&dump, &tree, &system, &mut song_tempos)?;

    let project = &game.project;
    let (starts_over, warnings) = tempos::starts_over(
        &project.strings_or_empty(&["music", "balance_starts_over"])?,
        &song_tempos,
    )?;
    for line in warnings {
        outln!("{line}");
    }

    // `[sound_effects] effects_uploaded_on_entry`: see `Cartridge::on_entry`.
    // A map the game does not have is a typo, and it would ask for nothing
    // without a word; one this cartridge does not carry is another
    // cartridge's.
    let on_entry = cartridge::effects_on_entry(
        &project.ints_or_empty(&["sound_effects", "effects_uploaded_on_entry"])?,
        |map| i32::try_from(map).ok().and_then(|m| tree.get(m)).is_some(),
    )?;

    let maps = request.maps.clone();
    let start = request.start;
    if start >= maps.len() {
        return Err(Bad::new("the request: `start` is not one of its maps"));
    }
    let c = Cartridge {
        songs: request.songs.clone(),
        map_music: maps
            .iter()
            .map(|&m| {
                tree.music(m as i32)
                    .map(|music| music.name.clone())
                    .unwrap_or_default()
            })
            .collect(),
        map_levels: maps
            .iter()
            .map(|&m| {
                tree.music(m as i32)
                    .map(|music| {
                        Level::new(
                            music.fadein.into(),
                            music.volume.into(),
                            music.tempo.into(),
                            music.balance.into(),
                        )
                    })
                    .unwrap_or_default()
            })
            .collect(),
        maps,
        start,
        title: request.title.then(|| system.title_music.name.clone()),
        game_over: request
            .game_over
            .then(|| system.gameover_music.name.clone()),
        title_level: Level::new(
            system.title_music.fadein.into(),
            system.title_music.volume.into(),
            system.title_music.tempo.into(),
            system.title_music.balance.into(),
        ),
        apart: cartridge::apart_themes(project.list_or_empty(&["music", "apart_themes"])?)?,
        not_given: cartridge::never_happen(
            project.list_or_empty(&["music", "jumps_that_never_happen"])?,
        )?,
        system_songs: system_songs.into_iter().collect(),
        named_songs: named_songs.into_iter().collect(),
        song_tempos,
        starts_over,
        on_entry,
        decompress_frames: request.decompress_frames,
        msu_samples: request.msu_samples,
        msu_versions: request.msu_versions || game.samples_per_package_in_msu()?,
    };
    let magic = msu_magic(project)?;

    // The job stays next to what it makes: what the music was asked for,
    // for whoever wonders why a song or a sound effect is where it is.
    let plan = cartridge::plan(&c)?;
    let job_text = pretty(&plan.job);
    let (mut job, emit) = job::parse(&plan.job, bank::ARAM_END)?;
    job.cache = flags.cache.clone();
    let emit = emit.expect("the plan always says what to emit");
    let done = compile(&job, Some(&emit), &game, &flags.soundfont)?;
    let mut files = done.files;
    files.insert("audio-job.json".into(), job_text.into_bytes());
    files.insert(
        "audio.json".into(),
        serde_json::to_string(&Value::Object(done.audio.clone()))
            .unwrap()
            .into_bytes(),
    );
    let music = &done.music;
    let rom = emit::rom_packages(music, &emit);
    let say = |line: String| outln!("{line}");
    if let Some(songs) = plan.battle_songs {
        // The battle's package goes right after the maps'. Until 2026-09-30
        // this counted the last ROM package's sound effects, which is the
        // Game Over's when there is one, and said 0.
        say(format!(
            "  battle audio package: {songs} song(s), {} sound effect(s)",
            rom[c.maps.len()].1.len()
        ));
    }
    // **And how long the boot waits**: this cartridge's `BOOT_FRAMES`, the
    // ROM's floor or the estimate if it goes over. See
    // `cartridge::boot_frames`.
    let boot = &done.audio["boot"];
    let (frames, bytes) = (
        boot["frames"].as_f64().unwrap_or(0.0),
        boot["bytes"].as_i64().unwrap_or(0),
    );
    let far_ram = suite::runtime().join("far_ram.s");
    let source = std::fs::read_to_string(&far_ram)
        .map_err(|e| Bad::new(format!("{}: {e}", far_ram.display())))?;
    let floor = cartridge::boot_frames_floor(&source)
        .ok_or_else(|| Bad::new(format!("{}: no BOOT_FRAMES_FLOOR", far_ram.display())))?;
    let boot_frames = cartridge::boot_frames(floor, frames).ok_or_else(|| {
        Bad::new(format!(
            "the boot doesn't fit in a byte of frames: the boot map's package is {bytes} B and with the map, \
             the driver and the directory the computation gives {frames:.0} frames, against 255. Shrink \
             that package"
        ))
    })?;
    say(format!(
        "  boot: the boot map's package is {bytes} B, {frames:.0} frames; BOOT_FRAMES = {boot_frames} (the floor is {floor})"
    ));

    // The `.msu`: the quality backdrops and the quality sound effects, to
    // read them through the MSU-1 when it is there. It is always written,
    // even if the cartridge carries neither, because it is also the file
    // that turns on the MSU-1 for the tracks.
    let quality = done
        .quality
        .as_ref()
        .expect("with emit there are quality sound effects");
    // A song's track where the movies' start would be played for a movie's:
    // see `FIRST_TRACK` in `rm2k-snes-movies`.
    let first = request.movies.iter().map(|m| m.track).filter(|&t| t != 0);
    if let (Some(first), Some(last)) = (
        first.min(),
        music
            .songs
            .iter()
            .flat_map(|s| &s.tracks)
            .map(|t| t.number)
            .max(),
    ) {
        if last >= first {
            return Err(Bad::new(format!(
                "the songs' MSU-1 tracks reach number {last}, and the movies' start at {first}"
            )));
        }
    }
    let movies: Vec<(&[u8], &[u8])> = request
        .movies
        .iter()
        .map(|m| (m.record.as_slice(), m.stream.as_slice()))
        .collect();
    let written = cartridge::msu(
        &request.backdrops,
        quality,
        done.versions.as_ref(),
        &movies,
        &magic,
    )?;
    say(format!(
        "  .msu: {} backdrop(s), {} sound effect(s) and {} movie(s) in {} B, signature {} -> {}",
        written.backdrops,
        written.effects,
        written.movies,
        written.blob.len(),
        hex(&written.blob[..msu_data::SIGNATURE_SIZE]),
        flags.msu.display()
    ));
    let musicdata = flags.out.join("musicdata.inc");
    let mut text = String::from_utf8(files["musicdata.inc"].clone())
        .expect("musicdata.inc was made from a String");
    text.push_str(&written.inc);
    // With the header and not at the end: from the first `.segment` on,
    // the assembling packs the file into banks and the comments do
    // not survive it.
    let header = text.find("\n\n").map_or(text.len(), |i| i + 1);
    text.insert_str(
        header,
        &format!(
            "\n; On which frame boot ends: the runtime's BOOT_FRAMES_FLOOR, or the\n\
             ; estimate for the boot map's package ({frames:.1} frames) rounded up\n\
             ; if it goes over. See `boot_frames` in rm2k-snes-audio's cartridge.rs.\n\
             BOOT_FRAMES = {boot_frames}\n"
        ),
    );
    files.insert("musicdata.inc".into(), text.into_bytes());
    files.insert(
        MSU_INDEX.into(),
        (serde_json::to_string(&msu_data::index(&written.blob, &magic)?).unwrap() + "\n")
            .into_bytes(),
    );
    files.insert(MSU.into(), written.blob);
    // The movies' sound, for whoever makes the tracks: `music.json` is what
    // they are made from.
    if request.movies.iter().any(|m| m.track != 0) {
        let mut json: Value = serde_json::from_slice(&files["music.json"])
            .map_err(|e| Bad::new(format!("music.json: {e}")))?;
        json["movies"] = request
            .movies
            .iter()
            .filter(|m| m.track != 0)
            .map(|m| json!({"name": m.name, "track": m.track, "source": m.source, "frames": m.frames}))
            .collect();
        files.insert("music.json".into(), pretty(&json).into_bytes());
    }
    files.extend(song_writes(music)?);
    let rates = &done.audio["msu"]["rates"];
    files.insert(
        "effects.json".into(),
        pretty(&cartridge::effects_json(music, &c.songs.sounds, rates)).into_bytes(),
    );
    for package in &quality.packages {
        if let Some(theirs) = rates
            .get(&package.name)
            .and_then(Value::as_object)
            .filter(|t| !t.is_empty())
        {
            say(format!(
                "  quality sound effects of package {}: {}",
                package.name,
                cartridge::rates_line(theirs)
            ));
        }
    }
    let names = |songs: &[usize]| {
        songs
            .iter()
            .map(|&t| music.songs[t].name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    // The separate songs are the music's and not the plan's: a package that
    // did not fit in the ARAM has more than the project file declared. See
    // `relief`.
    for (i, (owned, theirs, out, separate)) in rom[..c.maps.len()].iter().enumerate() {
        if !owned.is_empty() || !theirs.is_empty() || !out.is_empty() || !separate.is_empty() {
            say(format!(
                "  audio package of map {}: {} song(s), {} sound effect(s){}{}",
                c.maps[i],
                owned.len(),
                theirs.len(),
                if out.is_empty() {
                    String::new()
                } else {
                    format!(", and for exit {}", names(out))
                },
                if separate.is_empty() {
                    String::new()
                } else {
                    format!(", and separate {}", names(separate))
                },
            ));
        }
    }
    if !job.effects.is_empty() {
        let unique: BTreeMap<&str, usize> = music
            .effects
            .iter()
            .map(|e| (e.name.as_str(), e.data.len()))
            .collect();
        say(format!(
            "  sound effects: {}, {} B in the cartridge",
            unique.len(),
            unique.values().sum::<usize>()
        ));
    }
    let all: Vec<usize> = (0..music.songs.len()).collect();
    say(format!(
        "music -> {}: {}",
        musicdata.display(),
        if all.is_empty() {
            "none, it comes out silent".to_string()
        } else {
            names(&all)
        }
    ));
    Ok(Answer {
        files,
        losses: music.losses.clone(),
    })
}

/// What each song's stream writes to the DSP, as `WRITES/<song index>.json.gz`:
/// `{"name", "length", "repeats", "writes"}`, being `writes` each
/// `[frame, register, value]` of one pass, `length` how many bytes the
/// stream takes, its `OP_END` included, and `repeats` each `OP_REPEAT` as
/// `[where it is, where it goes back to]`, in bytes from the stream's start.
///
/// It is the compiler's spec of the song, which a game's tests hold the
/// 65816's decoder to: they record what `music_frame` sends the DSP and
/// compare it with this. **The writes are the stream's with each repeat
/// unfolded** —decoded without following a single jump—, and they are
/// checked here against the writes the compiler kept, which are decoded
/// following them, as the 65816 does: so the file does not lean on the
/// model's handling of the repeats, which could be wrong the same way as
/// the console's.
///
/// One file per song and compressed, because of the size: a whole game's
/// songs write millions, tens of megabytes of JSON, which a test asking for
/// one song would otherwise read whole. Until 2026-11-27
/// the tests decoded the ROM's streams with `rm2k-snes-audio decode`.
pub fn song_writes(music: &compiler::Music) -> Result<Files> {
    use flate2::{write::GzEncoder, Compression};
    use std::io::Write as _;
    let mut files = Files::new();
    for (i, song) in music.songs.iter().enumerate() {
        let (writes, length, repeats) = if song.stream.is_empty() {
            (Vec::new(), 0, Vec::new())
        } else {
            let unfolded = stream::decode(&stream::unfold(&song.stream)?, &song.sounds)?;
            if unfolded != song.writes {
                return Err(Bad::new(format!(
                    "{}: its stream with the repeats unfolded does not write what it writes \
                     following them",
                    song.name
                )));
            }
            let length = stream::decode_counting(&song.stream, &song.sounds)?.1;
            (unfolded, length, stream::repeats(&song.stream)?)
        };
        let text = serde_json::to_vec(&json!({
            "name": song.name,
            "length": length,
            "repeats": repeats,
            "writes": writes,
        }))
        .unwrap();
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        gz.write_all(&text)
            .and_then(|()| gz.finish())
            .map(|bytes| files.insert(format!("{WRITES}/{i}.json.gz"), bytes))
            .map_err(|e| Bad::new(format!("compressing {}'s writes: {e}", song.name)))?;
    }
    Ok(files)
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod named_songs_tests {
    use super::*;
    use ditto::file::Document;
    use ditto::schema::{
        CommonEvent, Database, Event, EventCommand, EventPage, Map as LcfMap, MapInfo,
        MapInfoMusicType, Music, TreeMap, Troop, TroopPage,
    };

    fn with(code: EventCommandCode, song: &str, parameters: &[i32]) -> EventCommand {
        EventCommand {
            parameters: parameters.to_vec(),
            ..command(code, song)
        }
    }

    fn command(code: EventCommandCode, song: &str) -> EventCommand {
        EventCommand {
            code,
            string: song.into(),
            ..Default::default()
        }
    }

    /// The songs of a game unpacked as `advocate import` does, whose
    /// resolved view names each command's `code` since 2026-12: every
    /// `PlayBGM` and `ChangeSystemBGM` of its maps, common events and troops,
    /// and the tree's. The walk compared the code as a number until then,
    /// and over this view it found none of the commands' songs.
    #[test]
    fn the_songs_are_found_in_a_view_that_names_the_codes() {
        let dir = std::env::temp_dir().join(format!(
            "rm2k-snes-audio-named-songs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        let write = |name: &str, doc: Document| {
            std::fs::write(game.join(name), ditto::file::write(&doc).unwrap()).unwrap();
        };
        let data = Database {
            commonevents: vec![CommonEvent {
                id: 1,
                event_commands: vec![
                    with(
                        EventCommandCode::ChangeSystemBGM,
                        "system",
                        &[1, 0, 100, 70, 50],
                    ),
                    with(
                        EventCommandCode::ChangeSystemBGM,
                        "system",
                        &[3, 0, 100, 90, 50],
                    ),
                ],
                ..Default::default()
            }],
            system: System {
                title_music: Music {
                    name: "title".into(),
                    tempo: 80,
                    ..Default::default()
                },
                gameover_music: Music {
                    name: "over".into(),
                    tempo: 150,
                    ..Default::default()
                },
                ..Default::default()
            },
            troops: vec![Troop {
                id: 1,
                pages: vec![TroopPage {
                    id: 1,
                    event_commands: vec![command(EventCommandCode::PlayBGM, "troop")],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        write(
            "RPG_RT.ldb",
            Document::Ldb {
                header: "LcfDataBase".into(),
                data,
            },
        );
        let tree = TreeMap {
            maps: vec![
                MapInfo {
                    id: 0,
                    ..Default::default()
                },
                MapInfo {
                    id: 1,
                    music: Music {
                        name: "tree".into(),
                        tempo: 120,
                        ..Default::default()
                    },
                    r#type: TreeMapMapType::Map,
                    music_type: MapInfoMusicType::Specific,
                    ..Default::default()
                },
                MapInfo {
                    id: 2,
                    music: Music {
                        name: "tree".into(),
                        tempo: 140,
                        ..Default::default()
                    },
                    r#type: TreeMapMapType::Map,
                    music_type: MapInfoMusicType::Event,
                    ..Default::default()
                },
            ],
            tree_order: vec![0, 1, 2],
            ..Default::default()
        };
        write(
            "RPG_RT.lmt",
            Document::Lmt {
                header: "LcfMapTree".into(),
                data: tree,
            },
        );
        let map = LcfMap {
            width: 1,
            height: 1,
            lower_layer: vec![5000],
            upper_layer: vec![10000],
            events: vec![Event {
                id: 1,
                pages: vec![EventPage {
                    id: 1,
                    event_commands: vec![
                        with(EventCommandCode::PlayBGM, "map", &[0, 100, 130, 50]),
                        with(EventCommandCode::PlayBGM, "Map", &[0, 100, 60, 40]),
                        command(EventCommandCode::ShowMessage, "not a song"),
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        write(
            "Map0001.lmu",
            Document::Lmu {
                header: "LcfMapUnit".into(),
                data: map,
            },
        );
        let resolved = dir.join("resolved");
        ditto::dump::unpack(&game, &resolved).unwrap();

        let dump = Dump::open(&resolved).unwrap();
        let (songs, mut asks) = named_songs(&dump).unwrap();
        let system: System = dump.section("system").unwrap();
        let tree = Tree::from(&dump.tree().unwrap());
        other_asks(&dump, &tree, &system, &mut asks).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(
            songs.into_iter().collect::<Vec<_>>(),
            ["Map", "map", "system", "tree", "troop"]
        );
        // The tempo and the balance each one asks at: a command without
        // its parameters is the editor's, a slot the ROM has no song for
        // asks for nothing, a map that leaves its music to an event neither
        // —map 2's `tree` is a leftover—, and the Game Over's is at 100.
        asks.remove("(off)");
        let of = |ats: &[(i64, i64)]| -> BTreeSet<crate::tracks::At> {
            let at = |&(tempo, balance)| crate::tracks::At { balance, tempo };
            ats.iter().map(at).collect()
        };
        assert_eq!(
            asks,
            [
                ("map", of(&[(60, 40), (130, 50)])),
                ("over", of(&[(100, 50)])),
                ("system", of(&[(70, 50)])),
                ("title", of(&[(80, 50)])),
                ("tree", of(&[(120, 50)])),
                ("troop", of(&[(100, 50)])),
            ]
            .map(|(song, asked)| (song.to_string(), asked))
            .into()
        );
    }
}
