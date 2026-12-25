//! A cartridge's plan and its `.msu`, for the small game of
//! `cartridge.json` —six maps, one without pages, exit songs, separate
//! ones, a jump that never happens, a jump that carries what came in and
//! one that carries its song; with and without title, Game Over and
//! battle— and two backdrops and three packages' sound effects.
//!
//! **The path it guards**: those shapes, which a game may not have. What a
//! real cartridge's plan gives is heard and played in A Blurred Line's
//! suite —which song each map's package carries, what is playing when it
//! loads— and its `.msu` read back by the console in `test_msu_data.py`
//! and `test_msu_effects.py`.

use rm2k_snes_audio::cartridge::{self, Cartridge};
use rm2k_snes_audio::msu::{Effects, PackageEffects, Version};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const GAME: &str = include_str!("cartridge.json");

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn cartridge(name: &str) -> Cartridge {
    let game: Value = serde_json::from_str(GAME).unwrap();
    let c = &game["cartridge"][name];
    let strings = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect()
    };
    let text = |v: &Value| v.as_str().map(String::from);
    Cartridge {
        songs: serde_json::from_value(game["songs"].clone()).unwrap(),
        maps: c["maps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_i64().unwrap())
            .collect(),
        map_music: strings(&c["map_music"]),
        // The fixture is older than them too: every map, and the title, as
        // written.
        map_levels: Vec::new(),
        title_level: Default::default(),
        start: c["start"].as_u64().unwrap() as usize,
        title: text(&c["title"]),
        game_over: text(&c["game_over"]),
        apart: c["apart"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_i64().unwrap(),
                    strings(&p[1]).into_iter().collect::<HashSet<_>>(),
                )
            })
            .collect::<HashMap<_, _>>(),
        not_given: c["not_given"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
            .collect(),
        system_songs: strings(&c["system_songs"]),
        // The fixture is older than them: none, which is what keeps its job.
        named_songs: Vec::new(),
        song_tempos: Default::default(),
        starts_over: Default::default(),
        on_entry: Default::default(),
        decompress_frames: c["decompress_frames"].as_f64().unwrap(),
        msu_samples: false,
        msu_versions: false,
    }
}

/// The job a plan writes is one `compile` reads back, for both games.
#[test]
fn the_job_is_one_compile_reads() {
    for name in ["full", "sparse"] {
        let plan = cartridge::plan(&cartridge(name)).unwrap();
        let (_, emit) = rm2k_snes_audio::job::parse(&plan.job, rm2k_snes_audio::bank::ARAM_END)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(emit.is_some(), "{name}: the plan says what to emit");
    }
}

/// The songs that start over go to the job by their number in the cartridge,
/// however the project spells them; one it does not carry, nowhere.
#[test]
fn the_songs_that_start_over_go_by_number() {
    let mut c = cartridge("full");
    let song = c.songs.names[1].to_lowercase();
    c.starts_over = [song, "elsewhere".to_string()].into();
    let plan = cartridge::plan(&c).unwrap();
    let (_, emit) =
        rm2k_snes_audio::job::parse(&plan.job, rm2k_snes_audio::bank::ARAM_END).unwrap();
    assert_eq!(emit.unwrap().starts_over, [1]);
}

/// The maps whose effects go up on entry reach the ROM by the index each has
/// in this cartridge, and one the cartridge does not carry is not there; a
/// map the game does not have is refused.
#[test]
fn the_maps_whose_effects_go_up_on_entry_go_by_index() {
    let mut c = cartridge("full");
    assert!(c.maps.len() > 2, "the fixture has too few maps for this");
    let absent = c.maps.iter().max().unwrap() + 1;
    c.on_entry = [c.maps[2], c.maps[0], absent].into();
    let plan = cartridge::plan(&c).unwrap();
    let (_, emit) =
        rm2k_snes_audio::job::parse(&plan.job, rm2k_snes_audio::bank::ARAM_END).unwrap();
    assert_eq!(emit.unwrap().effects_on_entry, [0, 2]);

    let known = |map: i64| c.maps.contains(&map);
    assert_eq!(
        cartridge::effects_on_entry(&[c.maps[1]], known).unwrap(),
        [c.maps[1]].into()
    );
    let said = cartridge::effects_on_entry(&[c.maps[1], absent], known)
        .unwrap_err()
        .to_string();
    assert!(
        said.contains("effects_uploaded_on_entry") && said.contains(&absent.to_string()),
        "{said}"
    );
}

/// A song a troop page starts goes apart in the battle's package: not with
/// the battle song, and separate, as a map's `apart_themes`. The Python
/// never did this —until 2026-09-30 a troop page's `PlayBGM` was not done—,
/// so it is checked against the plan's own answer.
#[test]
fn a_troop_song_goes_apart_in_the_battle_package() {
    let mut c = cartridge("full");
    let battle = c
        .songs
        .per_package
        .get_mut(&cartridge::Key::Battle)
        .unwrap();
    let radio = c.songs.names.len();
    c.songs.names.push("Radio".into());
    battle.songs.push(radio);
    c.songs.troop_songs = vec![radio];
    let plan = cartridge::plan(&c).unwrap();
    let packages = plan.job["packages"].as_array().unwrap();
    let pelea = packages.iter().position(|p| p["name"] == "pelea").unwrap();
    assert_eq!(packages[pelea]["separate"], serde_json::json!([radio]));
    assert!(!packages[pelea]["songs"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!(radio)));
    assert_eq!(plan.separate[pelea], [radio]);
}

/// A song a `ChangeSystemBGM` gives the Game Over screen goes apart in the
/// screen's package, which keeps the database's song as its own; the
/// database's own —the fixture's `GO`—, given again, is not repeated.
/// Until 2026-12-15 the screen always played the database's.
#[test]
fn a_game_over_song_goes_apart_in_the_screens_package() {
    let mut c = cartridge("full");
    let jack = c.songs.names.len();
    c.songs.names.push("Jack".into());
    c.songs.game_over_songs = vec![jack];
    let plan = cartridge::plan(&c).unwrap();
    let packages = plan.job["packages"].as_array().unwrap();
    let screen = packages
        .iter()
        .position(|p| p["name"] == "gameover")
        .unwrap();
    assert_eq!(packages[screen]["separate"], serde_json::json!([jack]));
    assert_eq!(packages[screen]["songs"].as_array().unwrap().len(), 1);
    assert_eq!(plan.separate[screen], [jack]);
    let own = packages[screen]["songs"][0].as_u64().unwrap() as usize;
    c.songs.game_over_songs = vec![own, jack];
    let plan = cartridge::plan(&c).unwrap();
    let packages = plan.job["packages"].as_array().unwrap();
    assert_eq!(packages[screen]["separate"], serde_json::json!([jack]));
}

/// A map that plays its own song at a level other than the song as written
/// puts every map's level in the job, the six bytes of `Level`, and the rest
/// as written; and a title's song at another level, its own. The Python never did this —until 2026-10-19 a map's own song
/// played as written—, so it is checked against the plan's own answer.
#[test]
fn a_maps_level_and_the_titles_go_into_the_job() {
    use rm2k_snes_bytecode::level::Level;
    let mut c = cartridge("full");
    assert!(cartridge::plan(&c).unwrap().job["emit"]
        .get("map_level")
        .is_none());
    c.map_levels = vec![Level::WHOLE, Level::new(0, 70, 100, 50)];
    let plan = cartridge::plan(&c).unwrap();
    let levels = plan.job["emit"]["map_level"].as_array().unwrap();
    assert_eq!(levels.len(), c.maps.len());
    assert_eq!(levels[1], serde_json::json!([63, 50, 0, 1, 0, 0]));
    assert_eq!(levels[2], serde_json::json!(Level::WHOLE.bytes()));
    assert!(plan.job["emit"].get("title_level").is_none());
    c.title_level = Level::new(0, 90, 130, 50);
    let plan = cartridge::plan(&c).unwrap();
    assert_eq!(
        plan.job["emit"]["title_level"],
        serde_json::json!([104, 50, 77, 1, 0, 0])
    );
}

/// The fixture's backdrops and sound effect versions for the `.msu`.
fn msu_fixture() -> (Vec<(Vec<u8>, Vec<u8>)>, Effects) {
    let game: Value = serde_json::from_str(GAME).unwrap();
    let m = &game["msu"];
    let backdrops: Vec<(Vec<u8>, Vec<u8>)> = m["backdrops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (unhex(p[0].as_str().unwrap()), unhex(p[1].as_str().unwrap())))
        .collect();
    let indices = |v: &Value| -> Vec<usize> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|i| i.as_u64().unwrap() as usize)
            .collect()
    };
    let quality = Effects {
        versions: m["versions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| Version {
                effect: String::new(),
                rate: 0,
                data: unhex(v.as_str().unwrap()),
            })
            .collect(),
        packages: m["packages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| PackageEffects {
                name: p["name"].as_str().unwrap().into(),
                versions: indices(&p["versions"]),
                rows: indices(&p["rows"]),
                pitches: p["pitches"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|q| (q[0].as_u64().unwrap() as usize, q[1].as_i64().unwrap()))
                    .collect(),
            })
            .collect(),
        rates: Vec::new(),
    };
    (backdrops, quality)
}

#[test]
/// The `.msu` reads back as one of this game's —signed, versioned— with an
/// entry per backdrop's tiles and colours and per package's version, each
/// the bytes it was given.
fn the_msu_reads_back() {
    let (backdrops, quality) = msu_fixture();
    let msu = cartridge::msu(&backdrops, &quality, None, &[], b"TEST").unwrap();
    let entries = rm2k_snes_audio::msu_data::index(&msu.blob, b"TEST").unwrap();
    // The backdrops' tiles and colours, then each package's versions in
    // order, each entry the bytes it was given.
    let mut sources: Vec<&[u8]> = backdrops
        .iter()
        .flat_map(|(t, c)| [t.as_slice(), c.as_slice()])
        .collect();
    for p in &quality.packages {
        sources.extend(
            p.versions
                .iter()
                .map(|&v| quality.versions[v].data.as_slice()),
        );
    }
    assert_eq!(entries.len(), sources.len());
    for (k, (&(at, length), data)) in entries.iter().zip(&sources).enumerate() {
        let (at, length) = (at as usize, length as usize);
        assert_eq!(&msu.blob[at..at + length], *data, "entry {k}");
    }
    assert_eq!((msu.backdrops, msu.effects), (2, 3));
}

#[test]
/// A cartridge's movies go last in the `.msu`, an entry each, and
/// `movie_table` has a row for each: where its entry starts, four bytes,
/// and behind them the record it was given. Without movies the table is not
/// there, and `MOVIES` says so to the runtime, which leaves the player out.
fn the_movies_go_last_and_their_table_says_where() {
    let (backdrops, quality) = msu_fixture();
    let without = cartridge::msu(&backdrops, &quality, None, &[], b"TEST").unwrap();
    assert!(without.inc.contains("\nMOVIES = 0\n"));
    assert!(!without.inc.contains("movie_table:"));
    let streams: [Vec<u8>; 2] = [vec![0xA5; 700], vec![0x5A; 1300]];
    let records: [Vec<u8>; 2] = [vec![1, 2, 3, 4, 5, 6], vec![7, 8, 9, 10, 11, 12]];
    let movies: Vec<(&[u8], &[u8])> = records
        .iter()
        .zip(&streams)
        .map(|(r, s)| (r.as_slice(), s.as_slice()))
        .collect();
    let msu = cartridge::msu(&backdrops, &quality, None, &movies, b"TEST").unwrap();
    assert_eq!(msu.movies, 2);
    assert!(msu.inc.contains("\nMOVIES = 2\n"));
    assert!(msu.inc.contains("\nMOVIE_ROW = 10\n"));
    let entries = rm2k_snes_audio::msu_data::index(&msu.blob, b"TEST").unwrap();
    let before = rm2k_snes_audio::msu_data::index(&without.blob, b"TEST").unwrap();
    assert_eq!(entries.len(), before.len() + 2);
    // What was there is where it was: a movie moves nothing.
    assert_eq!(entries[..before.len()], before[..]);
    let rows = table(&msu.inc, "movie_table");
    assert_eq!(rows.len(), 2 * 10);
    for (k, row) in rows.chunks(10).enumerate() {
        let (at, length) = entries[before.len() + k];
        assert_eq!(
            u32::from_le_bytes(row[..4].try_into().unwrap()) as u64,
            at as u64
        );
        assert_eq!(&row[4..], records[k].as_slice());
        let (at, length) = (at as usize, length as usize);
        assert_eq!(&msu.blob[at..at + length], streams[k].as_slice());
    }
    // Rows of two sizes are a mistake of whoever made them.
    let uneven: Vec<(&[u8], &[u8])> = vec![
        (&records[0][..], &streams[0][..]),
        (&records[1][..4], &streams[1][..]),
    ];
    assert!(cartridge::msu(&backdrops, &quality, None, &uneven, b"TEST").is_err());
}

/// The bytes of the table `label` in a generated `.inc`: its `.byte` lines.
fn table(inc: &str, label: &str) -> Vec<u8> {
    let at = inc.find(&format!("{label}:")).unwrap();
    inc[at..]
        .lines()
        .skip(1)
        .take_while(|l| l.trim_start().starts_with(".byte"))
        .flat_map(|l| {
            l.trim_start()[".byte".len()..]
                .split(',')
                .map(|b| u8::from_str_radix(b.trim().trim_start_matches('$'), 16).unwrap())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A table's words.
fn words(inc: &str, label: &str) -> Vec<usize> {
    table(inc, label)
        .chunks(2)
        .map(|w| usize::from(w[0]) | usize::from(w[1]) << 8)
        .collect()
}

#[test]
/// Each package's rows and pitches, read as the ROM reads them: one index
/// for the rows' three tables, another for the pitches' two. And as many
/// packages as Unterwegs in Düsterburg has, whose pitches passed a bank of
/// four-byte pairs with 94546 B and stopped the build.
fn the_sound_effects_rows_and_pitches_take_a_bank_a_column() {
    let (backdrops, mut quality) = msu_fixture();
    // A pitch per sound and package, none of a list like another's.
    let given = quality.packages.clone();
    for n in 0..340 {
        let mut package = given[n % given.len()].clone();
        package.pitches = (0..75).map(|k| (k, (n + 1) as i64)).collect();
        quality.packages.push(package);
    }
    let msu = cartridge::msu(&backdrops, &quality, None, &[], b"TEST").unwrap();
    let of = |label| words(&msu.inc, label);
    let (rows, at, high, sizes) = (
        of("se_msu_pkg"),
        of("se_msu_at"),
        of("se_msu_high"),
        of("se_msu_sizes"),
    );
    let (lists, sounds, pitches) = (
        of("se_msu_pitch_pkg"),
        of("se_msu_sounds"),
        of("se_msu_pitches"),
    );
    assert!(4 * sounds.len() > 0x10000, "not past a bank of whole pairs");
    for (n, package) in quality.packages.iter().enumerate() {
        for (k, &j) in package.rows.iter().enumerate() {
            let row = rows[n] / 2 + k;
            let start = at[row] | high[row] << 16;
            assert_eq!(
                &msu.blob[start..start + sizes[row]],
                quality.versions[package.versions[j]].data,
                "package {n}, row {k}"
            );
        }
        let from = lists[n] / 2;
        let read: Vec<(usize, i64)> = (from..)
            .take_while(|&i| sounds[i] != 0xFFFF)
            .map(|i| (sounds[i], pitches[i] as i64))
            .collect();
        assert_eq!(read, package.pitches, "package {n}");
    }
    while quality.packages.len() < 450 {
        let mut package = given[0].clone();
        package.pitches = (0..75)
            .map(|k| (k, quality.packages.len() as i64))
            .collect();
        quality.packages.push(package);
    }
    let error = cartridge::msu(&backdrops, &quality, None, &[], b"TEST")
        .err()
        .unwrap();
    assert!(format!("{error:?}").contains("pitches go over a bank"));
}

#[test]
/// Each package's versions of its music's samples go behind the sound
/// effects, one entry per package that has any, in its list's order; and
/// `msv_pkg` and `msv_list` say where each one is: per package, where its
/// list starts and where its run starts in the `.msu`, and per entry, its
/// version and where in the run, closed with $FF. A version that is the
/// bank's —0— takes no bytes.
fn each_packages_versions_go_where_its_list_says() {
    use rm2k_snes_audio::versions::{PackageVersions, Version as SampleVersion, Versions};
    let (backdrops, quality) = msu_fixture();
    let version = |entry: usize, fill: u8, blocks: usize| SampleVersion {
        entry,
        data: vec![fill; 9 * blocks],
        loop_block: 0,
        rate: 16000.0,
        factor: 4096,
    };
    // Entry 0 has two versions, entry 1 one, entry 2 none but the bank's.
    let versions = Versions {
        rows: vec![
            version(0, 0xA0, 2),
            version(0, 0xA1, 3),
            version(1, 0xB0, 1),
        ],
        first: vec![0, 2, 3],
        packages: vec![
            PackageVersions {
                name: "a".into(),
                entries: vec![(0, 2), (1, 1), (2, 0)],
            },
            PackageVersions {
                name: "b".into(),
                entries: vec![(2, 0)],
            },
            PackageVersions {
                name: "c".into(),
                entries: vec![(0, 1)],
            },
        ],
        rates: Vec::new(),
        bank_rates: vec![16000.0; 3],
    };
    let plain = cartridge::msu(&backdrops, &quality, None, &[], b"TEST").unwrap();
    let msu = cartridge::msu(&backdrops, &quality, Some(&versions), &[], b"TEST").unwrap();
    let entries = rm2k_snes_audio::msu_data::index(&msu.blob, b"TEST").unwrap();
    let before = rm2k_snes_audio::msu_data::index(&plain.blob, b"TEST").unwrap();
    assert_eq!(
        entries.len(),
        before.len() + 2,
        "a run for a and one for c, none for b"
    );
    assert_eq!(
        (msu.backdrops, msu.effects),
        (plain.backdrops, plain.effects)
    );
    let pkg = table(&msu.inc, "msv_pkg");
    let list = table(&msu.inc, "msv_list");
    assert_eq!(pkg.len(), 6 * 3);
    let mut seen = 0;
    for (p, package) in versions.packages.iter().enumerate() {
        let row = &pkg[6 * p..6 * p + 6];
        let mut at = u16::from_le_bytes([row[0], row[1]]) as usize;
        let start = u32::from_le_bytes([row[2], row[3], row[4], row[5]]) as usize;
        for &(e, vid) in &package.entries {
            assert_eq!(
                (list[at] as usize, list[at + 1] as usize),
                (e, vid),
                "package {p}"
            );
            let off = list[at + 2] as usize
                | (list[at + 3] as usize) << 8
                | (list[at + 4] as usize) << 16;
            if vid != 0 {
                let data = &versions.rows[versions.first[e] + vid - 1].data;
                assert_eq!(
                    &msu.blob[start + off..start + off + data.len()],
                    data.as_slice()
                );
                seen += 1;
            }
            at += 5;
        }
        assert_eq!(list[at], 0xFF, "package {p}'s list is closed");
    }
    assert_eq!(seen, 3);
}
