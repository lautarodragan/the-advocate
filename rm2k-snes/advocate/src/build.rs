//! `advocate build`: the game's cartridges, the ones its project file
//! declares in `[cartridges]`, and `build/advocate.json`.
//!
//! What each cartridge carries and when it is up to date is the cartridge
//! library's, `rm2k-snes-cartridge`; this reads the command line, builds,
//! leaves the file and says how much room each cartridge has left. A new
//! cartridge is one more table in `[cartridges]`, and nothing here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use cartridge::cartridges::{Cartridges, Profile, FROM_ENVIRONMENT, RELEASE};
use clap::{Arg, ArgAction, ArgMatches, Command};
use rm2k_project::cache::{self, Eviction};
use rm2k_project::environment::{arguments, Environment};
use rm2k_project::Project;
use rm2k_snes_convert::left_out::{self, LeftOut};
use serde_json::Value;

pub fn command() -> Command {
    Command::new("build")
        .about("Builds the cartridges of advocate.toml that are not up to date, and leaves build/advocate.json")
        .arg(
            Arg::new("project")
                .long("project")
                .value_name("DIRECTORY")
                .help("the directory where advocate.toml is. Without this, it is looked up from the current directory upwards"),
        )
        .args(arguments(FROM_ENVIRONMENT))
        .arg(
            Arg::new("list")
                .long("list")
                .action(ArgAction::SetTrue)
                .help("which case goes in which cartridge, without building anything"),
        )
        .arg(
            Arg::new("into")
                .long("into")
                .value_name("DIR")
                .conflicts_with("list")
                .help("convert and assemble the one cartridge named into DIR, without a stamp, even if it is up to date, and without touching build/advocate.json; what follows `--` goes to the converter"),
        )
        .arg(
            Arg::new("release")
                .short('r')
                .long("release")
                .action(ArgAction::SetTrue)
                .help("the clean cartridges, as `cargo build --release`: without the debug screen, phasing or the maps each cartridge's exclude_maps names —the debug map—, into build/release/. Without this, the debug ones, with every debugging aid, into build/debug/: what the suites run and taro plays"),
        )
        .arg(
            Arg::new("force")
                .long("force")
                .action(ArgAction::SetTrue)
                .conflicts_with_all(["list", "into"])
                .help("build them even if they are up to date: the RTP and the SoundFont go into the fingerprint by their path and not their content, so after changing one in place this is how the cartridges see it"),
        )
        .arg(
            Arg::new("game_commit")
                .long("game-commit")
                .value_name("ID")
                .help("the game's half of the build's id, which the ROM carries and the debug screen shows: the project's commit, with a + if its tree has uncommitted changes in what goes into the ROM. Without this, `unknown`; the tools' half is their checkout's. A project's [rom] fixed_build_id fixes both"),
        )
        .arg(
            Arg::new("without_tracks")
                .long("without-tracks")
                .action(ArgAction::SetTrue)
                .help("do not make the MSU-1 tracks of release"),
        )
        .arg(
            Arg::new("write_patches")
                .long("write-patches")
                .action(ArgAction::SetTrue)
                .conflicts_with_all(["list", "into"])
                .help("write release's decisions over the versioned patches, patches/auto/, once it is built: every build compares them and says which are stale"),
        )
        .arg(
            Arg::new("names")
                .value_name("CARTRIDGE")
                .num_args(0..)
                .help("only these; without names, all of them"),
        )
        .arg(
            Arg::new("extra")
                .value_name("CONVERTER_FLAGS")
                .num_args(0..)
                .last(true)
                .requires("into")
                .help("with --into: more flags for the converter"),
        )
}

pub fn run(matches: &ArgMatches) -> Result<(), String> {
    let project = Project::locate(matches.get_one::<String>("project").map(Path::new))?;
    // What the machine gave, before a `.zip` is unpacked: the file says
    // both.
    let given = Environment::from_matches(matches, FROM_ENVIRONMENT);
    // Before anything reads the cache, which from then on this process
    // holds: see `cache::evict_and_hold`.
    if !matches.get_flag("list") {
        let cache = given.cache(&project)?;
        if let Eviction::Swept(swept) = cache::evict_and_hold(&cache, SystemTime::now()) {
            if swept.entries > 0 {
                println!(
                    "cache: {} entries nobody used in {} days, {} MB freed, deleted from {}",
                    swept.entries,
                    cache::UNUSED_FOR.as_secs() / 86_400,
                    swept.bytes >> 20,
                    cache.display()
                );
            }
        }
    }
    let profile = if matches.get_flag("release") {
        Profile::Release
    } else {
        Profile::Debug
    };
    if profile == Profile::Release && matches.get_flag("write_patches") {
        return Err(
            "--write-patches writes the debug build's decisions, which is the one the \
                    suites run: build without --release"
                .into(),
        );
    }
    let mut cartridges = Cartridges::load(project, given.clone(), profile)?;
    if let Some(half) = matches.get_one::<String>("game_commit") {
        cartridges.game_commit(half)?;
    }
    let names: Vec<String> = matches
        .get_many::<String>("names")
        .map(|n| n.cloned().collect())
        .unwrap_or_default();
    for name in &names {
        if cartridges.get(name).is_none() {
            return Err(format!(
                "there is no cartridge '{name}': the ones there are {}",
                cartridges.names().join(", ")
            ));
        }
    }

    if matches.get_flag("list") {
        for name in cartridges.names() {
            let cases = cartridges.cases(&name)?;
            println!("{name} ({}): {}", cases.len(), cases.join(" "));
        }
        return Ok(());
    }

    if let Some(dest) = matches.get_one::<String>("into") {
        let [name] = names.as_slice() else {
            return Err("--into takes exactly one cartridge".into());
        };
        let dest = rm2k_project::absolute(dest);
        let file = cartridges
            .rom_of(name)?
            .file_name()
            .map(PathBuf::from)
            .unwrap();
        let extra: Vec<String> = matches
            .get_many::<String>("extra")
            .map(|e| e.cloned().collect())
            .unwrap_or_default();
        return cartridges.convert(name, &dest, &dest.join(file), &extra);
    }

    let inputs = cartridges.fingerprint()?;
    let names = if names.is_empty() {
        cartridges.names()
    } else {
        names
    };
    let force = matches.get_flag("force");
    let tracks = names.iter().any(|n| n == RELEASE) && !matches.get_flag("without_tracks");
    let built = cartridges.build_these(&names, &inputs, force, tracks);
    if built.is_ok() && matches.get_flag("write_patches") {
        crate::patches::write(&cartridges)?;
    }
    // The file, whatever the build answered: a cartridge that failed says
    // there why it is stale.
    let written = crate::file::write(&cartridges, &given)?;
    let mut undecided = BTreeMap::new();
    for name in &names {
        println!("{}", room(name, &written));
        let degradations = cartridges.rom_of(name)?.with_file_name("degradations.json");
        for line in maps_left_out(&degradations) {
            println!("{line}");
        }
        for (key, maps) in suggested(&degradations) {
            let all: &mut Suggestion = undecided.entry(key).or_default();
            for (map, events) in maps {
                all.entry(map).or_default().extend(events);
            }
        }
    }
    for (key, maps) in &undecided {
        println!("{}", suggestion(key, maps));
    }
    if let Some(stale) = written["patches"]["stale"]
        .as_array()
        .filter(|s| !s.is_empty())
    {
        println!(
            "{} versioned patch(es) do not match what the converter decides; \
             `advocate build --write-patches` writes {RELEASE}'s:",
            stale.len()
        );
        for complaint in stale {
            println!("  {}", complaint.as_str().unwrap_or_default());
        }
    }
    built
}

/// The cartridge's line at the end of a build: its free data banks, the
/// tightest of the banks that are not data —the whole of it, by name, is
/// in the file— and how much new code still goes in, which the tightest
/// does not say: the build moves the loose code of one to another. Or why
/// it has none.
fn room(name: &str, written: &Value) -> String {
    let cartridge = written["listing"]["cartridges"]
        .as_array()
        .and_then(|all| all.iter().find(|c| c["name"] == name));
    let Some(cartridge) = cartridge else {
        return format!("{name}: not in the file");
    };
    if let Some(why) = cartridge["stale"].as_str() {
        return format!("{name}: {why}");
    }
    let space = &cartridge["space"];
    let n = |key: &str| space[key].as_i64().unwrap_or(0);
    let tightest = [
        ("bank 0", "bank0"),
        ("bank 1", "bank1"),
        ("bank $C0", "bank_far2"),
        ("bank $C1", "bank_far3"),
        ("bank $FF", "bank_far4"),
    ]
    .into_iter()
    .min_by_key(|(_, key)| n(key))
    .map(|(bank, key)| format!("{bank} with {} B left", n(key)))
    .unwrap();
    format!(
        "{name}: {} free data banks ({} fast) and {} halves; the tightest, {tightest}; room \
         for {} B of loose code",
        n("free"),
        n("free_fast"),
        n("free_halves"),
        n("loose_room"),
    )
}

/// The maps the cartridge goes without because the console has no room for
/// them, a few lines each, from the `degradations.json` beside its ROM, and
/// where the whole of it is: whoever builds has to see that here and not a
/// thousand lines up the converter's log, since the build does not stop for
/// it. None without the file.
fn maps_left_out(degradations: &Path) -> Vec<String> {
    let said = std::fs::read(degradations)
        .ok()
        .and_then(|text| serde_json::from_slice::<Value>(&text).ok())
        .map_or(Value::Null, |mut said| said[left_out::KEY].take());
    if said.is_null() {
        return Vec::new();
    }
    // The build wrote it a moment ago, so not reading it is a mistake of
    // ours: said, since what it hides is a hole in the game.
    let maps: Vec<LeftOut> = match serde_json::from_value(said) {
        Ok(maps) => maps,
        Err(e) => {
            return vec![format!(
                "WARNING: map(s) left out, and `{}` in {} cannot be read: {e}",
                left_out::KEY,
                degradations.display()
            )]
        }
    };
    let mut out = vec![format!(
        "WARNING: {} map(s) left out, for lack of room in the console. What asks for it, every strategy \
         tried or not and why, and every way out: `{}` in {}",
        maps.len(),
        left_out::KEY,
        degradations.display()
    )];
    out.extend(maps.iter().flat_map(LeftOut::summary));
    out
}

/// The still events each map would have back in their own colours.
type Suggestion = BTreeMap<i64, BTreeSet<i64>>;

/// What the cartridge says a key its project does not have would give back,
/// by key, from the `degradations.json` beside its ROM. None without the
/// file.
fn suggested(degradations: &Path) -> BTreeMap<String, Suggestion> {
    std::fs::read(degradations)
        .ok()
        .and_then(|text| serde_json::from_slice::<Value>(&text).ok())
        .and_then(|mut said| serde_json::from_value(said["suggested"].take()).ok())
        .unwrap_or_default()
}

/// The line for a key of `[graphics]` nobody decided, over every cartridge
/// built: one for the whole game, since it is one decision. Which events, the
/// file has.
fn suggestion(key: &str, maps: &Suggestion) -> String {
    let events: usize = maps.values().map(BTreeSet::len).sum();
    let ids: Vec<String> = maps.keys().map(i64::to_string).collect();
    format!(
        "[graphics] {key} is not decided: {events} still event(s) are not drawn in all their \
         colours, for lack of sprite palettes, and with it could be, in the background, on map(s) \
         {}. It costs background tiles, and whether they fit is known by building with it; `true`, \
         a list of maps, or `false` to leave them as they are. Which events: `suggested` in \
         degradations.json, beside the ROM",
        ids.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::{maps_left_out, room, suggested, suggestion, LeftOut};
    use rm2k_snes_convert::left_out::Report;
    use serde_json::json;

    /// What a build ends with about the maps it left out: a few lines each and
    /// where the whole is, and no other loss; nothing without the file, or in
    /// one that leaves none out; and one it cannot read is not kept quiet.
    #[test]
    fn the_maps_left_out_are_said_at_the_end() {
        let dir = std::env::temp_dir().join(format!("left-out-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("degradations.json");
        assert!(maps_left_out(&file).is_empty());
        let losses = json!([{"map": 7, "kind": "veil-left-out", "text": "map 7: a veil"}]);
        std::fs::write(&file, json!({"losses": losses}).to_string()).unwrap();
        assert!(maps_left_out(&file).is_empty());
        let report = Report {
            problem: vec!["its sprites alone cannot go in".to_string()],
            events: [(12, "event 0012 \"Guard\" at (14, 7)".to_string())].into(),
            ..Report::default()
        };
        let told = [LeftOut::new(9, "Attic", report)];
        let said = json!({"losses": losses, "maps_left_out": told});
        std::fs::write(&file, said.to_string()).unwrap();
        let said = maps_left_out(&file);
        std::fs::write(&file, json!({"maps_left_out": [{"map": 9}]}).to_string()).unwrap();
        let broken = maps_left_out(&file);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            said[0].starts_with("WARNING: 1 map(s) left out"),
            "{said:?}"
        );
        assert!(said[0].ends_with("degradations.json"), "{said:?}");
        assert!(
            said[1].starts_with("Map 0009 \"Attic\" is left out"),
            "{said:?}"
        );
        assert_eq!(said[2], "  problem: its sprites alone cannot go in");
        assert!(broken[0].contains("cannot be read"), "{broken:?}");
    }

    /// A key nobody decided is one line, with its maps and how many events;
    /// and nothing without the file, or in one that suggests nothing.
    #[test]
    fn what_a_key_would_give_back_is_said_in_one_line() {
        let dir = std::env::temp_dir().join(format!("suggested-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("degradations.json");
        assert!(suggested(&file).is_empty());
        std::fs::write(&file, json!({"losses": []}).to_string()).unwrap();
        assert!(suggested(&file).is_empty());
        let said = json!({"suggested": {"baked_events": {"12": [3], "4": [51, 52]}}});
        std::fs::write(&file, said.to_string()).unwrap();
        let said = suggested(&file);
        std::fs::remove_dir_all(&dir).unwrap();
        let line = suggestion("baked_events", &said["baked_events"]);
        assert!(line.starts_with("[graphics] baked_events is not decided: 3 still event(s)"));
        assert!(line.contains("on map(s) 4, 12."), "{line}");
    }

    #[test]
    fn a_cartridge_says_its_free_banks_and_its_tightest_one() {
        let written = json!({"listing": {"cartridges": [
            {"name": "release", "stale": null, "space": {
                "free": 12, "free_fast": 3, "free_halves": 1,
                "bank0": 85, "bank1": 900, "bank_far2": 40, "bank_far3": 7000,
                "bank_far4": 300, "loose_room": 32812}},
            {"name": "test-special", "stale": "is not built", "space": null},
        ]}});
        assert_eq!(
            room("release", &written),
            "release: 12 free data banks (3 fast) and 1 halves; the tightest, bank $C0 with 40 B left; \
             room for 32812 B of loose code"
        );
        assert_eq!(room("test-special", &written), "test-special: is not built");
        assert_eq!(room("other", &written), "other: not in the file");
    }
}
