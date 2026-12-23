//! What the cartridges' builder reads from a project, on a small game built
//! inside the test: which maps and cases each cartridge carries, in which
//! order, where it goes, and when it is stale.

use std::fs;
use std::path::{Path, PathBuf};

use cartridge::assemble::sources;
use cartridge::cartridges::{variables_stamp, Cartridges, Profile};
use rm2k_project::environment::Environment;
use rm2k_project::Project;

/// The file of a small game, with `{cartridges}` where the cartridges go.
const SETTINGS: &str = r#"
[rom]
name = "game"

[maps]
below = 8
excluded = [3]
added = [20, 1000]
debug_start = { map = 1000, x = 13, y = 9 }

[cases]
real_game = "nothing"

{cartridges}
"#;

const RELEASE: &str = r#"
[cartridges.release]
start_map = 4
party = [10]
maps = "game"
exclude_maps = [1000]
test_graphics = [["Hero", "0"]]
flags = []
cases = "all"
excluded_cases = ["only-small"]
"#;

const SMALL: &str = r#"
[cartridges.test-small]
start_map = 6
party = []
maps = [6, 1]
test_graphics = []
flags = ["--no-title"]
cases = ["both", "only-small"]
"#;

/// A game on disk: the tree, which starts on map 4 as `release` does, the
/// debug map, the cases.
fn game(name: &str, cartridges: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cartridges")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("data/maps")).unwrap();
    fs::create_dir_all(dir.join("cases")).unwrap();
    fs::write(
        dir.join("advocate.toml"),
        SETTINGS.replace("{cartridges}", cartridges),
    )
    .unwrap();
    // Type 1 is a map; 5 is an area, which the rule leaves out on its own.
    let nodes: Vec<String> = [
        (0, 0),
        (1, 1),
        (2, 1),
        (3, 1),
        (4, 1),
        (5, 2),
        (6, 1),
        (7, 1),
        (20, 1),
        (30, 1),
        (1000, 1),
    ]
    .iter()
    .map(|(id, kind)| format!("{{\"id\": {id}, \"type\": {kind}}}"))
    .collect();
    // What makes `data/` a Ditto dump, and which view it is.
    fs::write(
        dir.join("data/ditto.json"),
        r#"{"ditto": 2, "view": "resolved"}"#,
    )
    .unwrap();
    fs::write(
        dir.join("data/maps.json"),
        format!(
            "{{\"start\": {{\"party_map_id\": 4, \"party_x\": 10, \"party_y\": 12}}, \
             \"maps\": [{}]}}",
            nodes.join(", ")
        ),
    )
    .unwrap();
    // The debug map, which the port added to its dump with its node above;
    // a map of the game below 1000, edited or not, is not one.
    fs::write(dir.join("data/maps/Map1000.json"), "{}").unwrap();
    fs::write(dir.join("data/maps/Map0002.json"), "{}").unwrap();
    for (case, text) in [
        ("nothing", r#"{"event_commands": []}"#),
        ("arrives", r#"{"event_commands": [{"code": "Teleport"}]}"#),
        (
            "both",
            r#"{"event_commands": [{"code": "Teleport"}, {"code": "Wait"}]}"#,
        ),
        ("only-small", r#"{"event_commands": [{"code": "Wait"}]}"#),
    ] {
        fs::write(dir.join("cases").join(format!("{case}.json")), text).unwrap();
    }
    dir
}

/// The debug build's cartridges, `advocate build`'s.
fn load(dir: &Path) -> Result<Cartridges, String> {
    load_as(dir, Profile::Debug)
}

/// The clean build's, `advocate build --release`'s.
fn load_release(dir: &Path) -> Result<Cartridges, String> {
    load_as(dir, Profile::Release)
}

fn load_as(dir: &Path, profile: Profile) -> Result<Cartridges, String> {
    Cartridges::load(
        Project::open(dir).map_err(String::from)?,
        Environment::default(),
        profile,
    )
}

#[test]
fn the_maps_are_the_rule_the_added_ones_and_the_debug_map() {
    let c = load(&game("maps", &(RELEASE.to_string() + SMALL))).unwrap();
    // Below 8, real maps, not excluded; then the added ones and the debug map.
    assert_eq!(c.game_maps, [1, 2, 4, 6, 7, 20, 1000]);
    assert_eq!(c.rule_maps(&[], &[]), [1, 2, 3, 4, 6, 7]);
}

/// A game that is not ABL has no debug map: without new maps and with
/// `debug_map = false` it loads, and the debug map is not anywhere.
#[test]
fn a_game_without_a_debug_map_loads() {
    let dir = game("no-debug-map", RELEASE);
    fs::remove_file(dir.join("data/maps/Map1000.json")).unwrap();
    let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
    fs::write(
        dir.join("advocate.toml"),
        text.replace("added = [20, 1000]", "added = [20]")
            .replace(START, "")
            .replace("exclude_maps = [1000]\n", ""),
    )
    .unwrap();
    for c in [load(&dir).unwrap(), load_release(&dir).unwrap()] {
        assert_eq!(c.debug_map, None);
        assert!(!c.with_debug_map);
        assert_eq!(c.game_maps, [1, 2, 4, 6, 7, 20]);
    }
}

/// The debug map is a map of the dump from 1000 on, and its node is in the
/// dump's tree like any other's: one without it is refused, saying where.
#[test]
fn a_debug_map_without_its_node_is_refused() {
    let dir = game("debug-map-without-node", RELEASE);
    let tree = fs::read_to_string(dir.join("data/maps.json")).unwrap();
    fs::write(
        dir.join("data/maps.json"),
        tree.replace(", {\"id\": 1000, \"type\": 1}", ""),
    )
    .unwrap();
    let e = load(&dir).err().expect("a map without its node");
    assert!(e.contains("map 1000 has no node"), "{e}");
}

/// A cartridge with only its start map —a game's first map, alone— passes
/// no `--maps`: an empty one is an error to the converter.
#[test]
fn a_cartridge_of_one_map_passes_no_maps() {
    let one = SMALL.replace("maps = [6, 1]", "maps = [6]");
    let c = load(&game("one-map", &(RELEASE.to_string() + &one))).unwrap();
    assert_eq!(
        c.get("test-small").unwrap().flags,
        ["--map-id", "6", "--no-title", "--debug-screen", "--phasing"]
    );
}

/// A cartridge's own System, `system`, goes to the converter as
/// `--system`, before the cartridge's `flags`; without the key there is
/// none, and the project's or the database's applies.
#[test]
fn a_cartridge_s_system_goes_as_system() {
    let own = SMALL.replace("party = []", "party = []\nsystem = \"Dusk\"");
    let c = load(&game("system", &(RELEASE.to_string() + &own))).unwrap();
    assert_eq!(
        c.get("test-small").unwrap().flags,
        [
            "--map-id",
            "6",
            "--maps",
            "1",
            "--system",
            "Dusk",
            "--no-title",
            "--debug-screen",
            "--phasing"
        ]
    );
    assert!(!c
        .get("release")
        .unwrap()
        .flags
        .iter()
        .any(|f| f == "--system"));
}

#[test]
fn the_flags_come_out_in_the_usual_order() {
    let c = load(&game("flags", &(RELEASE.to_string() + SMALL))).unwrap();
    let release = c.get("release").unwrap();
    assert_eq!(
        release.flags,
        [
            "--party",
            "10",
            "--map-id",
            "1000",
            "--maps",
            "1",
            "2",
            "4",
            "6",
            "7",
            "20",
            "--test-graphic",
            "Hero",
            "0",
            "--debug-screen",
            "--phasing"
        ]
    );
    let small = c.get("test-small").unwrap();
    assert_eq!(
        small.flags,
        [
            "--map-id",
            "6",
            "--maps",
            "1",
            "--no-title",
            "--debug-screen",
            "--phasing"
        ]
    );
    assert!(c.without_title("test-small").unwrap());
    assert!(!c.without_title("release").unwrap());
}

#[test]
fn release_carries_every_case_with_its_first_page_first() {
    let c = load(&game("cases", &(RELEASE.to_string() + SMALL))).unwrap();
    assert_eq!(c.cases("release").unwrap(), ["nothing", "arrives", "both"]);
    let (cases, teleports) = c.manifest("release").unwrap();
    assert_eq!(cases.len(), teleports.len());
    assert_eq!(teleports, [false, true, true]);
}

/// Page 0 needs no file and no key: without `[cases] real_game` it is the
/// built-in `nothing`, a page that does nothing, which the build writes
/// beside the cartridges for the converter and the stamp to read.
#[test]
fn the_real_game_is_built_in() {
    let dir = game("built-in-real-game", &(RELEASE.to_string() + SMALL));
    fs::remove_file(dir.join("cases/nothing.json")).unwrap();
    let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
    fs::write(
        dir.join("advocate.toml"),
        text.replace("real_game = \"nothing\"\n", ""),
    )
    .unwrap();
    let c = load_release(&dir).unwrap();
    assert_eq!(c.real_game.as_deref(), Some("nothing"));
    assert_eq!(c.cases("release").unwrap(), ["nothing", "arrives", "both"]);
    assert_eq!(c.manifest("release").unwrap().1, [false, true, true]);
    assert_eq!(
        fs::read_to_string(dir.join("build/cases/nothing.json")).unwrap(),
        cartridge::cartridges::REAL_GAME_PAGE
    );
}

/// The small game without cases —no `cases/`, no `[cases]`, no
/// cartridge naming any—.
fn without_cases(name: &str) -> PathBuf {
    let dir = game(name, RELEASE);
    let text = fs::read_to_string(dir.join("advocate.toml"))
        .unwrap()
        .replace("cases = \"cases\"\n", "")
        .replace("[cases]\nreal_game = \"nothing\"\n", "")
        .replace("cases = \"all\"\nexcluded_cases = [\"only-small\"]\n", "");
    fs::write(dir.join("advocate.toml"), text).unwrap();
    fs::remove_dir_all(dir.join("cases")).unwrap();
    dir
}

/// Where "New Game" lands in a cartridge that carries the debug map.
const START: &str = "debug_start = { map = 1000, x = 13, y = 9 }\n";

/// A project whose tests play the game needs no cases: and with a
/// `[maps] debug_start` on the debug map, the cartridge that starts where the game
/// does boots on it, with the game's start map among the others.
#[test]
fn without_cases_the_debug_map_s_start_is_where_release_boots() {
    let dir = without_cases("no-cases");
    let c = load(&dir).unwrap();
    assert_eq!(c.cases("release").unwrap(), Vec::<String>::new());
    assert_eq!(c.all_cases().unwrap(), Vec::<String>::new());
    assert!(c.debug_map_starts);
    assert_eq!(c.game_start, (4, 10, 12));
    assert_eq!(
        c.get("release").unwrap().flags[..7],
        ["--party", "10", "--map-id", "1000", "--maps", "1", "2"]
    );
    assert_eq!(c.get("release").unwrap().flags[7], "4");
    let (cases, teleports) = c.manifest("release").unwrap();
    assert!(cases.is_empty() && teleports.is_empty());
    // A cartridge that starts elsewhere keeps its map: it is a test's.
    let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
    let small = SMALL
        .replace("maps = [6, 1]", "maps = [6, 1, 1000]")
        .replace("cases = [\"both\", \"only-small\"]\n", "");
    fs::write(dir.join("advocate.toml"), text.clone() + &small).unwrap();
    let c = load(&dir).unwrap();
    assert_eq!(c.get("test-small").unwrap().flags[..2], ["--map-id", "6"]);
    // And the clean build starts where the game does, without the map.
    fs::write(dir.join("advocate.toml"), text).unwrap();
    let c = load_release(&dir).unwrap();
    assert!(!c.with_debug_map);
    let flags = c.get("release").unwrap().flags.clone();
    assert_eq!(flags[..4], ["--party", "10", "--map-id", "4"]);
    assert!(!flags.iter().any(|f| f == "1000"));
}

/// Without cases, what names them is refused rather than left unread; and
/// the debug map needs its way in, and has only the one.
#[test]
fn the_cases_are_all_or_nothing_and_the_debug_map_has_one_way_in() {
    let dir = without_cases("no-cases-refused");
    let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
    let refused = |text: String| {
        fs::write(dir.join("advocate.toml"), text).unwrap();
        load(&dir).err().expect("it should have refused")
    };
    let e = refused(text.clone() + "[cases]\nreal_game = \"nothing\"\n");
    assert!(e.contains("[cases] names the cases"), "{e}");
    let e = refused(text.replace("maps = \"game\"\n", "maps = \"game\"\ncases = \"all\"\n"));
    assert!(e.contains("cases of release names cases"), "{e}");
    // A debug map without a `start`, and no page to enter it by.
    let e = refused(text.replace(START, ""));
    assert!(e.contains("the debug map has no way in"), "{e}");
    // A start on a map that is not the debug map.
    let e = refused(text.replace("map = 1000", "map = 4"));
    assert!(e.contains("only the debug map, 1000"), "{e}");
    // Of another shape.
    let e = refused(text.replace("y = 9", "y = \"9\""));
    assert!(e.contains("maps.debug_start"), "{e}");
    // The page that teleported there, the other way until 2026-12-21.
    let dir = game("entry-page", RELEASE);
    let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
    let text = text.replace("[cases]\n", "[cases]\ndebug_map_entry = \"arrives\"\n");
    fs::write(dir.join("advocate.toml"), text).unwrap();
    let e = load(&dir).err().unwrap();
    assert!(e.contains("debug_map_entry is gone"), "{e}");
}

/// `[maps] debug_start` moves the start of the cartridge that starts where the
/// tree does. A `release` that starts elsewhere would carry the debug map and
/// never reach it, so it is refused, naming both maps; in the clean build
/// too, which leaves the map out: it is the same project file.
#[test]
fn a_debug_start_release_would_never_reach_is_refused() {
    let dir = game("start-elsewhere", RELEASE);
    let tree = fs::read_to_string(dir.join("data/maps.json")).unwrap();
    fs::write(
        dir.join("data/maps.json"),
        tree.replace("\"party_map_id\": 4", "\"party_map_id\": 7"),
    )
    .unwrap();
    for loaded in [load(&dir), load_release(&dir)] {
        let e = loaded.err().expect("a start nothing reaches");
        assert!(e.contains("[maps] debug_start"), "{e}");
        assert!(e.contains("starts on map 4"), "{e}");
        assert!(e.contains("tree on 7"), "{e}");
    }
    // A `release` that does not carry the map has nothing to reach.
    let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
    let text = text
        .replace(
            "maps = \"game\"\nexclude_maps = [1000]\n",
            "maps = [1, 2]\n",
        )
        .replace("start_map = 4\n", "start_map = 1\n");
    fs::write(dir.join("advocate.toml"), text).unwrap();
    let c = load(&dir).unwrap();
    assert_eq!(c.get("release").unwrap().flags[2..4], ["--map-id", "1"]);
}

/// `[maps] debug_start` in a game that has no debug map has nowhere to land.
#[test]
fn a_start_without_a_debug_map_is_refused() {
    let dir = game("start-without-debug-map", RELEASE);
    fs::remove_file(dir.join("data/maps/Map1000.json")).unwrap();
    let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
    fs::write(
        dir.join("advocate.toml"),
        text.replace("added = [20, 1000]\n", "added = [20]\n"),
    )
    .unwrap();
    let e = load(&dir).err().expect("a start without a debug map");
    assert!(e.contains("has no debug map"), "{e}");
}

#[test]
fn where_a_case_runs_does_not_depend_on_the_order_of_the_file() {
    // With the small one first, a case in both ran in the small one and
    // moved its golden without anyone touching the case.
    let first = load(&game("order_a", &(RELEASE.to_string() + SMALL))).unwrap();
    let second = load(&game("order_b", &(SMALL.to_string() + RELEASE))).unwrap();
    assert_eq!(second.names(), ["test-small", "release"]);
    for case in first.all_cases().unwrap() {
        assert_eq!(
            first.where_is(&case).unwrap(),
            second.where_is(&case).unwrap()
        );
    }
    assert_eq!(first.where_is("both").unwrap(), ["release", "test-small"]);
    assert_eq!(first.where_is("only-small").unwrap(), ["test-small"]);
}

#[test]
fn each_one_has_its_directory_and_its_rom() {
    let dir = game("where", &(RELEASE.to_string() + SMALL));
    let c = load(&dir).unwrap();
    assert_eq!(
        c.rom_of("release").unwrap(),
        dir.join("build/debug/game.sfc")
    );
    assert_eq!(
        c.msu_of("release").unwrap(),
        dir.join("build/debug/game.msu")
    );
    // The clean build's, beside it, as Cargo's `target/release/`.
    assert_eq!(
        load_release(&dir).unwrap().rom_of("release").unwrap(),
        dir.join("build/release/game.sfc")
    );
    assert_eq!(
        c.rom_of("test-small").unwrap(),
        dir.join("build/tests/small/test.sfc")
    );
    let mut moved = Environment::default();
    moved.set("test_cartridges", "/elsewhere");
    let c = Cartridges::load(Project::open(&dir).unwrap(), moved, Profile::Debug).unwrap();
    assert_eq!(
        c.directory("test-small").unwrap(),
        PathBuf::from("/elsewhere/small")
    );
    assert_eq!(c.directory("release").unwrap(), dir.join("build/debug"));
}

/// **The clean build has none of the debugging aids**, and goes without
/// what `exclude_maps` names; a test cartridge keeps what its own `flags`
/// ask for. The debug build gives every cartridge both aids, once.
#[test]
fn the_clean_build_has_no_aid_and_leaves_out_what_it_excludes() {
    let own = SMALL.replace(
        "flags = [\"--no-title\"]",
        "flags = [\"--no-title\", \"--phasing\"]",
    );
    let dir = game("profiles", &(RELEASE.to_string() + &own));
    let c = load_release(&dir).unwrap();
    assert_eq!(c.profile, Profile::Release);
    assert!(!c.with_debug_map);
    assert_eq!(
        c.get("release").unwrap().flags,
        [
            "--party",
            "10",
            "--map-id",
            "4",
            "--maps",
            "1",
            "2",
            "6",
            "7",
            "20",
            "--test-graphic",
            "Hero",
            "0"
        ]
    );
    assert_eq!(
        c.get("test-small").unwrap().flags,
        ["--map-id", "6", "--maps", "1", "--no-title", "--phasing"]
    );
    // The cases are the same in both.
    assert_eq!(c.cases("release").unwrap(), ["nothing", "arrives", "both"]);
    let c = load(&dir).unwrap();
    assert!(c.with_debug_map);
    assert_eq!(
        c.get("test-small").unwrap().flags,
        [
            "--map-id",
            "6",
            "--maps",
            "1",
            "--no-title",
            "--phasing",
            "--debug-screen"
        ]
    );
    assert_eq!(c.cases("release").unwrap(), ["nothing", "arrives", "both"]);
}

/// `[pad] debug_select`, what Select starts as in the debug build: `shift`
/// reaches every cartridge of it and none of the clean one's, `phasing` is
/// what it is without the key, and anything else is refused.
#[test]
fn debug_select_says_what_select_starts_as() {
    let with = |name: &str, value: &str| {
        let dir = game(name, RELEASE);
        let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
        fs::write(
            dir.join("advocate.toml"),
            format!("{text}\n[pad]\ndebug_select = \"{value}\"\n"),
        )
        .unwrap();
        dir
    };
    let asks = |c: Cartridges| {
        let flags = &c.get("release").unwrap().flags;
        flags.iter().any(|f| f == "--select-is-shift")
    };
    let shift = with("select-shift", "shift");
    assert!(asks(load(&shift).unwrap()));
    assert!(!asks(load_release(&shift).unwrap()));
    assert!(!asks(load(&with("select-phasing", "phasing")).unwrap()));
    assert!(!asks(load(&game("select-unsaid", RELEASE)).unwrap()));
    let e = load(&with("select-wrong", "ctrl"))
        .err()
        .expect("ctrl is not one");
    assert!(e.contains("[pad] debug_select is"), "{e}");
}

/// A project that still has `[debug]` is refused: it would get every aid
/// in the debug build whatever it says.
#[test]
fn a_project_with_debug_is_refused() {
    let dir = game("old-debug", RELEASE);
    let text = fs::read_to_string(dir.join("advocate.toml")).unwrap();
    fs::write(
        dir.join("advocate.toml"),
        text + "\n[debug]\ndebug_screen = false\n",
    )
    .unwrap();
    let e = load(&dir).err().expect("[debug] should be refused");
    assert!(e.contains("[debug] is gone since 2026-12-20"), "{e}");
}

/// What a cartridge leaves unsaid is none: no party but the database's,
/// no test graphics, no flags of its own. Until 2026-12-20 every cartridge
/// wrote them, mostly empty.
#[test]
fn a_cartridge_s_lists_may_be_missing() {
    let bare = SMALL
        .replace("party = []\n", "")
        .replace("test_graphics = []\n", "")
        .replace("flags = [\"--no-title\"]\n", "");
    let c = load(&game("bare", &(RELEASE.to_string() + &bare))).unwrap();
    assert_eq!(
        c.get("test-small").unwrap().flags,
        [
            "--map-id",
            "6",
            "--maps",
            "1",
            "--debug-screen",
            "--phasing"
        ]
    );
}

#[test]
fn a_game_without_release_is_refused() {
    let error = load(&game("no_release", SMALL)).err().unwrap();
    assert!(error.contains("missing [cartridges.release]"), "{error}");
}

#[test]
fn a_missing_setting_names_its_key() {
    let broken = SMALL.replace("start_map = 6\n", "");
    let error = load(&game("no_start", &(RELEASE.to_string() + &broken)))
        .err()
        .unwrap();
    assert!(
        error.ends_with("missing key cartridges.test-small.start_map"),
        "{error}"
    );
    let broken = SMALL.replace("maps = [6, 1]", "maps = \"all\"");
    let error = load(&game("bad_maps", &(RELEASE.to_string() + &broken)))
        .err()
        .unwrap();
    assert!(
        error.contains("maps of test-small is a list or \"game\""),
        "{error}"
    );
}

#[test]
fn the_stamp_says_when_a_cartridge_is_stale() {
    let dir = game("stale", &(RELEASE.to_string() + SMALL));
    let c = load(&dir).unwrap();
    let inputs = "0123456789abcdef";
    assert_eq!(c.stale("test-small", inputs).unwrap(), Some("is not built"));
    assert_eq!(c.stale("nope", inputs).unwrap(), Some("does not exist"));
    let build = c.directory("test-small").unwrap();
    fs::create_dir_all(&build).unwrap();
    fs::write(
        build.join("stamp.txt"),
        c.stamp("test-small", inputs).unwrap(),
    )
    .unwrap();
    assert_eq!(
        c.stale("test-small", inputs).unwrap(),
        Some("does not have its .msu")
    );
    fs::write(c.msu_of("test-small").unwrap(), "").unwrap();
    assert_eq!(c.stale("test-small", inputs).unwrap(), None);
    // Other sources, or a case that changed.
    let other = "fedcba9876543210";
    assert!(c.stale("test-small", other).unwrap().is_some());
    fs::write(dir.join("cases/both.json"), r#"{"event_commands": []}"#).unwrap();
    assert!(c.stale("test-small", inputs).unwrap().is_some());
}

/// A build that fails leaves the cartridge stale, also for the inputs of
/// the last good one: the failure may have left its `raw/` and
/// `mapdata.inc` beside that build's ROM, and going back to those inputs
/// has to rebuild them. This toy game does not convert, which is the
/// failure.
#[test]
fn a_build_that_fails_leaves_the_cartridge_stale() {
    let dir = game("failed", &(RELEASE.to_string() + SMALL));
    let c = load(&dir).unwrap();
    let good = "0123456789abcdef";
    let build = c.directory("test-small").unwrap();
    fs::create_dir_all(&build).unwrap();
    fs::write(
        build.join("stamp.txt"),
        c.stamp("test-small", good).unwrap(),
    )
    .unwrap();
    fs::write(c.msu_of("test-small").unwrap(), "").unwrap();
    assert_eq!(c.stale("test-small", good).unwrap(), None);
    assert!(c.build("test-small", "fedcba9876543210", false).is_err());
    assert_eq!(c.stale("test-small", good).unwrap(), Some("is not built"));
}

#[test]
fn the_converter_variables_are_in_the_stamp() {
    // Through `lookup` and not the process's environment, which the tests
    // running in parallel share.
    let unset = variables_stamp(|_| None);
    let dither = variables_stamp(|name| (name == "TRANSLUCENT_MODE").then(|| "dither".to_string()));
    let empty = variables_stamp(|name| (name == "TRANSLUCENT_MODE").then(String::new));
    assert_ne!(unset, dither);
    assert_ne!(unset, empty);
    assert_ne!(dither, empty);
    let pattern = variables_stamp(|name| (name == "DITHER_PATTERN").then(|| "checker".to_string()));
    assert_ne!(unset, pattern);
}

#[test]
fn everything_that_builds_the_rom_is_in_the_fingerprint() {
    // If not, editing an included file leaves the cartridge "up to date"
    // and the tests run against an old ROM without a warning. On a runtime
    // built by hand, which does not depend on what the real one has.
    let dir = game("fingerprint", &(RELEASE.to_string() + SMALL));
    let runtime = dir.join("runtime");
    fs::create_dir_all(runtime.join("deep")).unwrap();
    fs::write(
        runtime.join("main.s"),
        ".include \"shop.s\"\n.include \"deep/x.s\"\n",
    )
    .unwrap();
    fs::write(runtime.join("shop.s"), "").unwrap();
    fs::write(runtime.join("deep/x.s"), "").unwrap();
    // The tools the fingerprint hashes, as stand-ins on a PATH of their own.
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for tool in ["ca65", "ld65", "builder", "rm2k-snes-cartridges"] {
        let path = bin.join(tool);
        fs::write(&path, tool).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    // Only this test reads the PATH, through the fingerprint.
    std::env::set_var("PATH", &bin);
    // The original game, with a resource the stages read and what they do
    // not: its images and a map, which reach the ROM through the dump, and
    // a save.
    let original = dir.join("original");
    fs::create_dir_all(original.join("ChipSet")).unwrap();
    fs::create_dir_all(original.join("Music")).unwrap();
    fs::write(original.join("ChipSet/Town.png"), "tiles").unwrap();
    fs::write(original.join("Music/Song.mid"), "song").unwrap();
    fs::write(original.join("Music/Recorded.MP3"), "recording").unwrap();
    fs::create_dir_all(dir.join("data/ChipSet")).unwrap();
    fs::write(dir.join("data/ChipSet/Town.png"), "tiles").unwrap();
    fs::write(original.join("Map0001.lmu"), "map").unwrap();
    fs::write(original.join("Save01.lsd"), "save").unwrap();
    let machine = |rtp: &str| {
        let mut e = Environment::default();
        e.set("game_dir", &original);
        e.set("rtp_dir", dir.join(rtp));
        e.set("soundfont", dir.join("bank.sf2"));
        e
    };
    let mut c =
        Cartridges::load(Project::open(&dir).unwrap(), machine("rtp"), Profile::Debug).unwrap();
    // The running binary is the test's: the builder, by a stand-in.
    c.builder = bin.join("builder");
    let files = c.fingerprint_files(&runtime).unwrap();
    for source in sources(&runtime.join("main.s")).unwrap() {
        assert!(
            files.contains(&source),
            "{} is not in the fingerprint",
            source.display()
        );
    }
    assert!(files.contains(&bin.join("builder")));
    // Not a builder of its name on the PATH: the one that runs.
    assert!(!files.contains(&bin.join("rm2k-snes-cartridges")));
    assert!(files.contains(&dir.join("advocate.toml")));
    assert!(files.contains(&dir.join("data/maps/Map1000.json")));
    // And the dump, which `just dump` rewrites when the game changes and
    // which can be edited by hand.
    assert!(files.contains(&dir.join("data/maps.json")));
    assert!(files.contains(&dir.join("data/ditto.json")));
    // The real runtime too: the fingerprint of the cartridges reads it.
    let fingerprint = c.fingerprint().unwrap();
    assert_eq!(fingerprint.len(), 16);
    assert_eq!(fingerprint, c.fingerprint().unwrap());
    // The dump's images, by content and by name: retouching a ChipSet left
    // the cartridge "up to date" with the old ROM.
    fs::write(dir.join("data/ChipSet/Town.png"), "retouched").unwrap();
    let retouched = c.fingerprint().unwrap();
    assert_ne!(retouched, fingerprint);
    fs::rename(
        dir.join("data/ChipSet/Town.png"),
        dir.join("data/ChipSet/Village.png"),
    )
    .unwrap();
    let renamed = c.fingerprint().unwrap();
    assert_ne!(renamed, retouched);
    // And the original game's resources the stages still read there.
    fs::write(original.join("Music/Song.mid"), "another song").unwrap();
    let sung = c.fingerprint().unwrap();
    assert_ne!(sung, renamed);
    // An MP3 too: its MSU-1 track is decoded from it.
    fs::write(original.join("Music/Recorded.MP3"), "another take").unwrap();
    let recorded = c.fingerprint().unwrap();
    assert_ne!(recorded, sung);
    // Not what they do not read: playing the original rewrites its saves,
    // and its images and maps are read from the dump.
    fs::write(original.join("Save01.lsd"), "played").unwrap();
    fs::write(original.join("Map0001.lmu"), "edited").unwrap();
    fs::write(original.join("ChipSet/Town.png"), "retouched").unwrap();
    assert_eq!(c.fingerprint().unwrap(), recorded);
    // The RTP, by its path.
    let mut elsewhere = Cartridges::load(
        Project::open(&dir).unwrap(),
        machine("other-rtp"),
        Profile::Debug,
    )
    .unwrap();
    elsewhere.builder = c.builder.clone();
    assert_ne!(elsewhere.fingerprint().unwrap(), sung);
}

#[test]
fn the_fingerprint_needs_the_game() {
    // Without `--game-dir` it cannot look at the original game, and saying
    // "up to date" without looking is the stale ROM again.
    let c = load(&game("no_game_dir", RELEASE)).unwrap();
    let error = c.fingerprint().err().unwrap();
    assert!(error.contains("--game-dir"), "{error}");
}
