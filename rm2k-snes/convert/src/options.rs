//! The converter's command line: its flags, the test cases split at each
//! `--case`, and the ROM's maps in table order.

use crate::fail::{Result, Stop};
use crate::game::Command;
use clap::{value_parser, Arg, ArgAction};
use rm2k_project::environment;
use std::path::PathBuf;

/// The machine values the converter takes, and passes on.
pub const MACHINE: &[&str] = &["game_dir", "rtp_dir", "soundfont", "cache"];

const ABOUT: &str = "Converts an rm2k-snes game into the data a Super Nintendo cartridge carries.

It reads its flags, asks the game what it needs to know, has each map
converted and hands everything to the emission, calling each stage of the
conversion —each one a library it is compiled with— in order. `advocate
build` calls it once per cartridge, with the flags the project file writes
for that cartridge.

With a test page, which is the list of RM2k commands from a JSON file; several
in one cartridge, each one after a `--case`, and the cartridge flags before
the first:

    -o … --map-id 6 \\
        --test-commands pan.json --case --test-commands pan-vuelve.json";

fn command() -> clap::Command {
    let mut c = clap::Command::new("rm2k-snes-convert")
        .about(ABOUT)
        .version(env!("CARGO_PKG_VERSION"))
        .arg(
            Arg::new("map_id")
                .long("map-id")
                .value_parser(value_parser!(i32))
                .help(
                    "the boot map, which goes first in the table. Mandatory and with no \
                     default: it belongs to the game, and its project file declares it",
                ),
        )
        .arg(
            Arg::new("project")
                .long("project")
                .value_name("DIRECTORY")
                .help(
                    "the game's directory, where its advocate.toml is. Without this, it is \
                       looked for from the current directory upwards",
                ),
        );
    for arg in environment::arguments(MACHINE) {
        c = c.arg(arg);
    }
    c.arg(
        Arg::new("output")
            .short('o')
            .long("output")
            .value_name("PATH")
            .help(
                "where the .inc goes; everything else the conversion writes goes next to it. \
         Without this, inc/mapdata.inc in the project's build",
            ),
    )
    .arg(Arg::new("msu").long("msu").value_name("PATH").help(
        "where to write the .msu with the data the MSU-1 serves to the ROM: next to the \
         .sfc and with its name, so the emulator finds it. Without this, datos.msu next \
         to --output",
    ))
    .arg(
        Arg::new("no_title")
            .long("no-title")
            .action(ArgAction::SetTrue)
            .help(
                "without the game's title screen and its start and load menu: the ROM boots \
         straight into the map. The title screen would add frames to the boot, and the \
         suite's cases compare frames counted from reset",
            ),
    )
    .arg(
        Arg::new("title_4bpp")
            .long("title-4bpp")
            .action(ArgAction::SetTrue)
            .help(
                "the title screen at four bits per pixel, in mode 1, even if it fits at eight: \
         the path a title too big for the VRAM takes, for a game whose title fits",
            ),
    )
    .arg(
        Arg::new("msu_everything")
            .long("msu-everything")
            .action(ArgAction::SetTrue)
            .help(
                "every piece that may travel in the .msu travels there, even if the ROM has room, \
         and the ROM needs the MSU-1: for the tests, so that the path the ROM reads them by \
         runs in a game that fits. Without this, the project's `[rom] msu` decides",
            ),
    )
    .arg(
        Arg::new("msu_past_16_mb")
            .long("msu-past-16-mb")
            .action(ArgAction::SetTrue)
            .help(
                "what goes to the .msu starts past 16 MB of zeros, so that the ROM reads it as in \
         a game with more than that there, by units of 512 bytes: for the tests of a game \
         without so much",
            ),
    )
    .arg(
        Arg::new("poses_in_msu")
            .long("poses-in-msu")
            .action(ArgAction::SetTrue)
            .help(
                "the characters' poses travel in the .msu and each map's are read into WRAM as \
         it loads, in a ROM that needs the MSU-1: what `[rom] poses_in_msu` turns on for every \
         cartridge of a game, for one cartridge",
            ),
    )
    .arg(
        Arg::new("msu_versions")
            .long("msu-versions")
            .action(ArgAction::SetTrue)
            .help(
                "each audio package's music also goes to the .msu in a version of its own, at \
         the rate the package's ARAM allows, and the ROM uploads those when the .msu is its own \
         and the MSU-1 tracks are missing: what `[music] samples_per_package_in_msu` turns on \
         for every cartridge of a game, for one cartridge",
            ),
    )
    .arg(
        Arg::new("layer_under_coloured_text")
            .long("layer-under-coloured-text")
            .action(ArgAction::SetTrue)
            .help(
                "a message without its background keeps the map's layer above on its lines \
         also in a cartridge whose texts change colour: what `[graphics] \
         layer_under_coloured_text` turns on for every cartridge of a game, for one cartridge",
            ),
    )
    .arg(
        Arg::new("text_inks")
            .long("text-inks")
            .value_name("N")
            .value_parser(value_parser!(u8).range(1..=crate::game::MOST_INKS as i64))
            .help(
                "how many colours a message box may type as they are, each for one of the \
         window's own: `[text] inks`, for one cartridge",
            ),
    )
    .arg(
        Arg::new("debug_screen")
            .long("debug-screen")
            .action(ArgAction::SetTrue)
            .help(
                "START opens RM2k's F9 screen from the map, which turns switches on and off \
         and changes variables: for debugging",
            ),
    )
    .arg(
        Arg::new("phasing")
            .long("phasing")
            .action(ArgAction::SetTrue)
            .help(
                "Select turns on and off the hero walking through walls and events, which \
         RPG_RT's test play does holding Ctrl: for debugging",
            ),
    )
    .arg(
        Arg::new("select_is_shift")
            .long("select-is-shift")
            .action(ArgAction::SetTrue)
            .help(
                "with --phasing, Select starts as RM2k's Shift, which it always is without it, \
         and the debug screen turns it into phasing: what `[pad] debug_select = \"shift\"` \
         gives every cartridge of a game's debug build",
            ),
    )
    .arg(
        Arg::new("build_tools")
            .long("build-tools")
            .value_name("ID")
            .help(
                "the tools' half of the build's id: their commit, with a + if their tree had \
         uncommitted changes. Without this, `unknown`. See `build_id` in rm2k-snes-mapdata",
            ),
    )
    .arg(
        Arg::new("build_game")
            .long("build-game")
            .value_name("ID")
            .help(
                "the game's half of the build's id: its project's commit, with a + if its tree \
         had uncommitted changes. Without this, `unknown`",
            ),
    )
    .arg(
        Arg::new("vblank_probe")
            .long("vblank-probe")
            .action(ArgAction::SetTrue)
            .help(
                "the ROM leaves in RAM the line on which each vblank's work ended, for a \
                 test to say whether it ran past the vblank: for testing",
            ),
    )
    .arg(
        Arg::new("slot_text_last")
            .long("slot-text-last")
            .action(ArgAction::SetTrue)
            .help(
                "the menu's bank puts the slot screen's text last, as a bank too full for the \
                 text in the order it is drawn does on its own: for linting, so the runtime's \
                 branch for it is assembled in a game whose bank has room",
            ),
    )
    .arg(
        Arg::new("menu_status")
            .long("menu-status")
            .value_name("NAME")
            .help(
                "the pause menu of a 2000 game has RPG Maker 2003's Status command, with this \
         name: what `[menu] status` gives every cartridge of a game, for one cartridge",
            ),
    )
    .arg(
        Arg::new("menu_order")
            .long("menu-order")
            .value_name("NAME")
            .help("the same for the Order command: `[menu] order`"),
    )
    .arg(
        Arg::new("no_speed_keys")
            .long("no-speed-keys")
            .action(ArgAction::SetTrue)
            .help("L and R do not change the hero's speed. They are a port addition, not RM2k's"),
    )
    .arg(Arg::new("system").long("system").value_name("NAME").help(
        "the System this cartridge starts with, instead of the project's `[graphics] \
                 system` or the database's: a cartridge's `system` key",
    ))
    .arg(
        Arg::new("no_timer")
            .long("no-timer")
            .action(ArgAction::SetTrue)
            .help(
                "the timer digits only in the maps where a case that uses them runs, and not in \
         the ones the game's timer can reach",
            ),
    )
    .arg(
        Arg::new("test_graphic")
            .long("test-graphic")
            .num_args(2)
            .value_names(["CHARSET", "INDEX"])
            .action(ArgAction::Append)
            .help(
                "puts this graphic in the sprite bank of the maps where some case runs, so \
                 that the test page can change someone's graphic. It can be repeated",
            ),
    )
    .arg(
        Arg::new("party")
            .long("party")
            .value_name("ACTOR")
            .num_args(1..)
            .value_parser(value_parser!(i32))
            .help(
                "the party it starts with, by actor ids. The hero's graphic is the first \
                 one's. By default, the database's",
            ),
    )
    .arg(
        Arg::new("test_commands")
            .long("test-commands")
            .value_name("FILE")
            .help(
                "this case's test page, as the command list of an RM2k page in Ditto's JSON. It \
         is compiled with the context of the map where it runs: that of its Teleport if \
         it starts with one, and otherwise the boot map's",
            ),
    )
    .arg(
        Arg::new("maps")
            .long("maps")
            .value_name("ID")
            .num_args(1..)
            .value_parser(value_parser!(i32))
            .help("other maps to put in the same ROM. The one from --map-id goes first"),
    )
    .arg(
        Arg::new("start_index")
            .long("start-index")
            .value_name("N")
            .value_parser(value_parser!(i64))
            .default_value("0")
            .help("which table index the ROM boots at"),
    )
}

/// What the command line says.
#[derive(Debug, Clone)]
pub struct Options {
    pub map_id: i32,
    pub project: Option<PathBuf>,
    pub environment: environment::Environment,
    pub output: Option<PathBuf>,
    pub msu: Option<PathBuf>,
    pub no_title: bool,
    pub title_4bpp: bool,
    pub msu_everything: bool,
    pub msu_past_16_mb: bool,
    pub poses_in_msu: bool,
    pub msu_versions: bool,
    pub layer_under_coloured_text: bool,
    pub text_inks: Option<u8>,
    pub debug_screen: bool,
    pub phasing: bool,
    pub select_is_shift: bool,
    /// Which build this is: `--build-tools` and `--build-game`.
    pub build: rm2k_snes_mapdata::build_id::BuildId,
    pub vblank_probe: bool,
    pub slot_text_last: bool,
    pub menu_status: Option<String>,
    pub menu_order: Option<String>,
    pub no_speed_keys: bool,
    pub no_timer: bool,
    /// `--system`, a cartridge's `system` key: see [`crate::game::Game::system`].
    pub system: Option<String>,
    pub test_graphic: Option<Vec<(String, i32)>>,
    pub party: Option<Vec<i32>>,
    pub maps: Vec<i32>,
    pub start_index: i64,
    /// The test pages' files, case 0 first.
    pub case_files: Vec<String>,
}

/// The flags that describe a test case —what its page does— and not the
/// cartridge: the only ones that can go after a `--case`. Where a case runs
/// is not a flag: its `Teleport` says so, see [`case_map`].
const CASE_FLAGS: &[&str] = &["test_commands"];

pub fn parse(argv: Vec<String>) -> Result<Options> {
    let mut stretches: Vec<Vec<String>> = vec![Vec::new()];
    for token in argv {
        if token == "--case" {
            stretches.push(Vec::new());
        } else {
            stretches.last_mut().unwrap().push(token);
        }
    }
    let matches = command()
        .try_get_matches_from(
            std::iter::once("rm2k-snes-convert".to_string()).chain(stretches[0].clone()),
        )
        .map_err(Stop::from)?;
    let mut test_graphic = None;
    if let Some(occurrences) = matches.get_occurrences::<String>("test_graphic") {
        let mut graphics = Vec::new();
        for pair in occurrences {
            let pair: Vec<&String> = pair.collect();
            let index = pair[1]
                .parse::<i32>()
                .map_err(|_| Stop::new(format!("--test-graphic: {} is not a number", pair[1])))?;
            graphics.push((pair[0].clone(), index));
        }
        test_graphic = Some(graphics);
    }
    let mut case_files = Vec::new();
    if let Some(file) = matches.get_one::<String>("test_commands") {
        case_files.push(file.clone());
    }
    for stretch in &stretches[1..] {
        let loose = command()
            .try_get_matches_from(
                std::iter::once("rm2k-snes-convert".to_string()).chain(stretch.clone()),
            )
            .map_err(Stop::from)?;
        for id in loose.ids() {
            let id = id.as_str();
            if CASE_FLAGS.contains(&id) {
                continue;
            }
            if loose.value_source(id) == Some(clap::parser::ValueSource::CommandLine) {
                return Err(Stop::new(format!(
                    "--{} belongs to the cartridge and not to a case: it goes before the first --case",
                    id.replace('_', "-")
                )));
            }
        }
        match loose.get_one::<String>("test_commands") {
            Some(file) => case_files.push(file.clone()),
            None => return Err(Stop::new("a --case with nothing for the test page to do")),
        }
    }
    let map_id = *matches
        .get_one::<i32>("map_id")
        .ok_or_else(|| Stop::new("--map-id is missing, the boot map"))?;
    Ok(Options {
        map_id,
        project: matches.get_one::<String>("project").map(PathBuf::from),
        environment: environment::Environment::from_matches(&matches, MACHINE),
        output: matches.get_one::<String>("output").map(PathBuf::from),
        msu: matches.get_one::<String>("msu").map(PathBuf::from),
        no_title: matches.get_flag("no_title"),
        title_4bpp: matches.get_flag("title_4bpp"),
        msu_everything: matches.get_flag("msu_everything"),
        msu_past_16_mb: matches.get_flag("msu_past_16_mb"),
        poses_in_msu: matches.get_flag("poses_in_msu"),
        msu_versions: matches.get_flag("msu_versions"),
        layer_under_coloured_text: matches.get_flag("layer_under_coloured_text"),
        text_inks: matches.get_one::<u8>("text_inks").copied(),
        debug_screen: matches.get_flag("debug_screen"),
        phasing: matches.get_flag("phasing"),
        select_is_shift: matches.get_flag("select_is_shift"),
        build: {
            let half = |name: &str| {
                matches
                    .get_one::<String>(name)
                    .map_or(rm2k_snes_mapdata::build_id::UNKNOWN, String::as_str)
                    .to_string()
            };
            rm2k_snes_mapdata::build_id::BuildId::new(&half("build_tools"), &half("build_game"))
                .map_err(Stop::new)?
        },
        vblank_probe: matches.get_flag("vblank_probe"),
        slot_text_last: matches.get_flag("slot_text_last"),
        menu_status: matches.get_one::<String>("menu_status").cloned(),
        menu_order: matches.get_one::<String>("menu_order").cloned(),
        no_speed_keys: matches.get_flag("no_speed_keys"),
        no_timer: matches.get_flag("no_timer"),
        system: matches.get_one::<String>("system").cloned(),
        test_graphic,
        party: matches
            .get_many::<i32>("party")
            .map(|v| v.copied().collect()),
        maps: matches
            .get_many::<i32>("maps")
            .map(|v| v.copied().collect())
            .unwrap_or_default(),
        start_index: *matches.get_one::<i64>("start_index").unwrap(),
        case_files,
    })
}

impl Options {
    /// The ROM's maps, in table order and without repeats. **The order is
    /// the contract**: a compiled teleport stores the index in this table,
    /// not the RM2k id.
    pub fn map_order(&self) -> Vec<i32> {
        let mut out = vec![self.map_id];
        out.extend(self.maps.iter().copied().filter(|&m| m != self.map_id));
        out
    }
}

/// The map where a case runs: that of its `Teleport`, if it starts with
/// one, and otherwise the map where the ROM boots. The page still lives in
/// event 0 of the boot map —that is where the ROM finds it and where it
/// runs first—, but what comes after the jump runs in the other map, so it
/// is compiled with that one's context.
pub fn case_map(file: &str, commands: &[Command], order: &[i32], initial: usize) -> Result<i32> {
    let Some(first) = commands.first() else {
        return Ok(order[initial]);
    };
    if first.code != rm2k_snes_events::codes::TELEPORT {
        return Ok(order[initial]);
    }
    let dest = first.parameters[0];
    if !order.contains(&dest) {
        crate::stop!(
            "{file}: the case jumps to map {dest}, which isn't in the cartridge (it carries {})",
            order
                .iter()
                .map(|m| m.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    Ok(dest)
}
