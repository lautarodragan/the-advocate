//! The game, as much of it as the converter reads to decide what goes in
//! the cartridge: its maps' events and commands, of the database the
//! party, the actors' graphics, the items, the enemies and troops, the
//! terrains' backdrops, the common events, the battle animations and the
//! ChipSets, and the map tree.
//!
//! It comes from a Ditto dump, read with Ditto's own reader into the
//! schema's types: there is no model of the format here. What a port
//! changes in its game it edits in the dump itself; what is applied while
//! reading, the way every stage applies it, is the names the port gives
//! some graphics —a translucent page's, baked against its cell; see
//! [`decorate_translucent`]— and the debug map's start (see
//! [`crate::start`]).
//!
//! Which dump: the game directory's own, if it has one —a `ditto.json`
//! inside—, which is how another game is read; and the project's
//! otherwise. The debug map's start applies only to the project's dump.

use crate::fail::{Result, Stop};
use ditto::dump::Dump;
use ditto::schema;
use rm2k_project::outln;
use rm2k_project::windows::WindowBackground;
use rm2k_project::Project;
use rm2k_snes_events::game::PictureSizes;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// On which maps a knob of the project is on: `true` is every map, a list
/// of ids only those, and `false` or no key none. A list because each map
/// that takes one of those spends something —background tiles, banks of
/// the cartridge— where it saves another, and a cartridge with no bank left
/// —A Blurred Line's— can pay for some maps and not for all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum OnMaps {
    #[default]
    Nowhere,
    Everywhere,
    Only(BTreeSet<i32>),
}

impl OnMaps {
    pub fn read(project: &Project, key: &[&str]) -> Result<OnMaps> {
        let Ok(value) = project.value(key) else {
            return Ok(OnMaps::Nowhere);
        };
        if value.is_array() {
            let maps = project.ints(key)?;
            return Ok(OnMaps::Only(maps.into_iter().map(|m| m as i32).collect()));
        }
        Ok(if project.boolean(key)? {
            OnMaps::Everywhere
        } else {
            OnMaps::Nowhere
        })
    }

    /// The same, and a map's other side where the map is: see
    /// [`crate::by_switch`].
    fn on_both(mut self, sides: &crate::by_switch::Sides) -> OnMaps {
        if let OnMaps::Only(maps) = &mut self {
            *maps = sides.both(std::mem::take(maps));
        }
        self
    }

    /// Whether map `id` takes it.
    pub fn on(&self, id: i32) -> bool {
        match self {
            OnMaps::Nowhere => false,
            OnMaps::Everywhere => true,
            OnMaps::Only(maps) => maps.contains(&id),
        }
    }
}

/// `[graphics] baked_events`: on which maps the still events that change
/// pose go into the background, see [`Game::posed`].
fn baked_events(project: &Project) -> Result<OnMaps> {
    // Its name until 2026-11-16: refused with the new one rather than
    // ignored, since a game that still says it would lose its events'
    // poses from the background without a word.
    if project.value(&["graphics", "posed_events"]).is_ok() {
        crate::stop!("[graphics] posed_events is called baked_events since 2026-11-16");
    }
    OnMaps::read(project, &["graphics", "baked_events"])
}

/// `[graphics] veil_over_mode1`: the maps whose veil goes over mode 1, see
/// [`Game::veil_over_mode1`]. A list and nothing else: `true` would ask it
/// of every map, and every map without a veil would refuse.
fn veil_over_mode1(project: &Project) -> Result<BTreeSet<i32>> {
    listed_maps(project, "veil_over_mode1")
}

/// `[graphics] four_bit_ground`: see [`Game::four_bit_ground`]. A list too:
/// each map is somebody's look at both.
fn four_bit_ground(project: &Project) -> Result<BTreeSet<i32>> {
    listed_maps(project, "four_bit_ground")
}

/// `[graphics] left_out_pictures`: see [`Game::left_out_pictures`]. A table
/// of a list of names for each map, by its number.
fn left_out_pictures(project: &Project) -> Result<BTreeMap<i32, BTreeSet<String>>> {
    let key = ["graphics", "left_out_pictures"];
    let mut out = BTreeMap::new();
    for map in project.table_or_empty(&key)?.keys() {
        let Ok(id) = map.parse() else {
            crate::stop!("[graphics] left_out_pictures: {map:?} is not a map's number");
        };
        let names = project.strings(&["graphics", "left_out_pictures", map])?;
        out.insert(id, names.iter().map(|n| n.to_lowercase()).collect());
    }
    Ok(out)
}

/// `[graphics] <name>`, a list of maps and nothing else; none if it is
/// missing.
fn listed_maps(project: &Project, name: &str) -> Result<BTreeSet<i32>> {
    listed(project, name, "maps")
}

/// [`listed_maps`], of `what`.
fn listed(project: &Project, name: &str, what: &str) -> Result<BTreeSet<i32>> {
    let key = ["graphics", name];
    match project.value(&key) {
        Err(_) => Ok(BTreeSet::new()),
        Ok(v) if v.is_array() => Ok(project.ints(&key)?.into_iter().map(|m| m as i32).collect()),
        Ok(_) => crate::stop!("[graphics] {name} is a list of {what}"),
    }
}

/// `[graphics] veil_dither`: how a veil in BG3, at 2 bits, is dithered
/// —`"off"`, `"ordered"` or `"diffused"`—, see [`Game::veil_dither`]. Off
/// when the key is missing.
fn veil_dither(project: &Project) -> Result<wally::request::VeilDither> {
    use wally::request::VeilDither;
    let key = ["graphics", "veil_dither"];
    if project.value(&key).is_err() {
        return Ok(VeilDither::Off);
    }
    match project.string(&key) {
        Ok("off") => Ok(VeilDither::Off),
        Ok("ordered") => Ok(VeilDither::Ordered),
        Ok("diffused") => Ok(VeilDither::Diffused),
        _ => crate::stop!("[graphics] veil_dither is \"off\", \"ordered\" or \"diffused\""),
    }
}

/// `[graphics] panorama_dither`, see [`Game::panorama_dither`]: on when the
/// key is missing.
fn panorama_dither(project: &Project) -> Result<bool> {
    let key = ["graphics", "panorama_dither"];
    if project.value(&key).is_err() {
        return Ok(true);
    }
    Ok(project.boolean(&key)?)
}

/// `[graphics] layer_under_coloured_text`, see
/// [`Game::layer_under_coloured_text`]: off when the key is missing.
/// The second is [`Game::layer_under_text_exact`].
fn layer_under_coloured_text(project: &Project) -> Result<(bool, bool)> {
    let key = ["graphics", "layer_under_coloured_text"];
    match project.value(&key) {
        Err(_) => Ok((false, false)),
        Ok(v) if v.as_str() == Some("exact") => Ok((true, true)),
        Ok(v) if v.is_str() => {
            crate::stop!("[graphics] layer_under_coloured_text is {v}: true, false or \"exact\"")
        }
        Ok(_) => Ok((project.boolean(&key)?, false)),
    }
}

/// The most inks a box may have: a palette's entries less the transparent one
/// and one for the window.
pub const MOST_INKS: usize = 14;

/// `[text] inks`, see [`Game::inks`]: one when the key is missing.
fn inks(project: &Project) -> Result<usize> {
    match project.int_or(&["text", "inks"], 1)? {
        n if (1..=MOST_INKS as i64).contains(&n) => Ok(n as usize),
        n => crate::stop!("[text] inks is {n}: how many colours a box may type, 1 to {MOST_INKS}"),
    }
}

/// `[graphics] timer_min_colors`, from one to the fifteen a palette holds.
fn timer_min_colors(project: &Project) -> Result<usize> {
    use wally::sprites::character::OBJ_COLORS;
    use wally::sprites::extras::TIMER_MIN_COLORS;
    let asked = project.int_or(&["graphics", "timer_min_colors"], TIMER_MIN_COLORS as i64)?;
    match usize::try_from(asked) {
        Ok(n) if (1..=OBJ_COLORS).contains(&n) => Ok(n),
        _ => crate::stop!(
            "[graphics] timer_min_colors is {asked}: a number of colors, 1 to {OBJ_COLORS}"
        ),
    }
}

/// `[graphics] hud_never_in`, a list of maps: see [`Game::hud_never_in`].
fn hud_never_in(project: &Project) -> Result<BTreeSet<i32>> {
    listed_maps(project, "hud_never_in")
}

/// `[graphics] hud`, a list of common events: see [`Game::hud`].
fn hud(project: &Project) -> Result<BTreeSet<i32>> {
    listed(project, "hud", "common events")
}

/// `[graphics] baked_events_nudge` when the project does not say: see
/// [`Game::nudge`]. On by default, taro's; 2 because it is where a drawing
/// that is only misaligned stops: on A Blurred Line, on 2026-11-16, 1 lets
/// 7 events in, 2 lets 41 —its 33 chests, a pixel right and two up—, 3
/// none more, and 4 a missile drawn on purpose above its cell, which is
/// not a misaligned drawing but one that floats.
pub const DEFAULT_NUDGE: i64 = 2;
const _: () = assert!(DEFAULT_NUDGE > 0, "taro's: on by default");

/// `[graphics] baked_events_nudge`, or [`DEFAULT_NUDGE`]. Up to 16: a
/// pose's frame reaches 16 pixels above its cell and 4 to each side, so a
/// larger one would allow nothing more.
fn nudge(project: &Project) -> Result<i32> {
    match project.int_or(&["graphics", "baked_events_nudge"], DEFAULT_NUDGE)? {
        n @ 0..=16 => Ok(n as i32),
        n => crate::stop!("[graphics] baked_events_nudge is {n}: a number of pixels, 0 to 16"),
    }
}

/// One line of a page's script: code, indent, a string and integers,
/// whatever the code is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub code: i32,
    pub indent: i32,
    pub string: String,
    pub parameters: Vec<i32>,
}

impl Command {
    pub fn from_dump(c: &schema::EventCommand) -> Command {
        Command {
            code: c.code.to_i32(),
            indent: c.indent,
            string: c.string.clone(),
            parameters: c.parameters.clone(),
        }
    }
}

/// The commands of a page or a common event, with the zoom of each
/// picture that grows settled, as the event compiler settles it: see
/// `zooms` in rm2k-snes-events.
pub fn commands(raw: &[schema::EventCommand], pictures: &PictureSizes) -> Vec<Command> {
    rm2k_snes_events::zooms::settled(raw, &|name| pictures.of(name))
        .iter()
        .map(Command::from_dump)
        .collect()
}

/// An event page, with what the converter reads of it.
#[derive(Debug, Clone)]
pub struct Page {
    pub id: i32,
    /// The CharSet as the port names it: see [`decorate_translucent`], and
    /// `separate_from_hero` in [`crate::maps`].
    pub character_name: String,
    /// The name as the dump has it.
    pub dump_name: String,
    pub character_index: i32,
    pub direction: i32,
    pub pattern: i32,
    pub layer: i32,
    pub animation_type: i32,
    /// Whether the page is translucent, as the dump has it.
    pub translucent: bool,
    /// RM2k's trigger: 0 the action key, 1 the hero's touch, 2 the event's,
    /// 3 autostart, 4 parallel.
    pub trigger: i32,
    pub commands: Vec<Command>,
    /// The switches its own route turns off: see
    /// `rm2k_rules::reach::page_switches_off`.
    pub switches_off: Vec<i32>,
    /// And the ones it turns on.
    pub switches_on: Vec<i32>,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    /// In the order of their ids.
    pub pages: Vec<Page>,
}

/// A map, with its events in the order of their ids —which is the ROM's
/// table's—.
#[derive(Debug, Clone)]
pub struct GameMap {
    pub id: i32,
    pub chipset_id: i32,
    pub width: i32,
    pub height: i32,
    /// RM2k's `scroll_type`: 0 none, 1 vertical, 2 horizontal, 3 both. A
    /// map that loops on an axis is a torus on it: see `wrap.s` in the
    /// runtime, and [`crate::emit::wrap_axes`] for what the console keeps.
    pub scroll_type: i32,
    pub events: Vec<Event>,
    /// The cells of the events that share another's row, `(x, y, its id)`:
    /// see [`crate::trim::twins`]. Empty in a map whose events fit.
    pub twins: Vec<(i32, i32, i32)>,
}

impl GameMap {
    /// Every command of every page, in order.
    pub fn all_commands(&self) -> impl Iterator<Item = &Command> {
        self.events
            .iter()
            .flat_map(|e| e.pages.iter().flat_map(|p| p.commands.iter()))
    }
}

/// A battle animation, as much as the converter reads of it.
#[derive(Debug, Clone)]
pub struct Animation {
    pub name: String,
    pub sheet: String,
    pub large: bool,
    pub scope: i32,
    pub position: i32,
}

/// A troop: its enemies and where each stands, in the order of the
/// members' ids, and its pages' commands.
#[derive(Debug, Clone)]
pub struct Troop {
    pub members: Vec<i32>,
    pub positions: Vec<(i32, i32)>,
    pub pages: Vec<Vec<Command>>,
}

/// The database, as much of it as the converter reads.
#[derive(Debug, Clone, Default)]
pub struct Database {
    pub actors: BTreeMap<i32, schema::Actor>,
    pub items: BTreeMap<i32, schema::Item>,
    pub skills: BTreeMap<i32, schema::Skill>,
    pub enemies: BTreeMap<i32, schema::Enemy>,
    /// Fit to what a battle holds: see `rm2k_snes_battle::fit`.
    pub troops: BTreeMap<i32, Troop>,
    /// What each troop with too many members lost to fit, by troop.
    pub troop_cuts: BTreeMap<i32, rm2k_snes_battle::fit::Cut>,
    /// The enemies and items whose numbers the console keeps narrower, by
    /// enemy and in order: see `rm2k_snes_battle::widths`.
    pub enemy_cuts: BTreeMap<i32, String>,
    pub item_cuts: Vec<String>,
    /// Each terrain's battle backdrop, "" for none.
    pub terrain_backdrops: BTreeMap<i32, String>,
    /// The terrains that are a bush, by id: they have a `bush_depth`.
    pub bushes: BTreeSet<i32>,
    /// The common events' commands, by number.
    pub common_events: BTreeMap<i32, Vec<Command>>,
    /// The automatic common events with a switch, and their switch: see
    /// [`crate::common_pages`].
    pub autostart_commons: BTreeMap<i32, i32>,
    /// And the parallel ones.
    pub parallel_commons: BTreeSet<i32>,
    pub animations: BTreeMap<i32, Animation>,
    /// The ChipSets, with the ones the project adds.
    pub chipsets: BTreeMap<i32, schema::Chipset>,
    pub party: Vec<i32>,
    pub system_name: String,
    pub title_name: String,
    pub gameover_name: String,
}

impl Database {
    pub fn actor(&self, id: i32) -> Result<&schema::Actor> {
        self.actors
            .get(&id)
            .ok_or_else(|| Stop::new(format!("actor {id} is not in the database")))
    }
}

/// The map tree: what a map inherits and its encounters are `rm2k-rules`'
/// to say.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    pub rules: rm2k_rules::tree::Tree,
}

impl Tree {
    pub fn name(&self, id: i32) -> &str {
        self.rules.get(id).map_or("?", |n| n.name.as_str())
    }

    /// The battle backdrop of an encounter on this map, or None for the
    /// terrain's.
    pub fn map_background(&self, map_id: i32) -> Option<String> {
        self.rules.background(map_id).map(str::to_string)
    }

    /// The names of the nodes whose backdrop is their own: what a battle
    /// can ask for from the tree.
    pub fn named_backgrounds(&self) -> Vec<String> {
        self.rules
            .nodes
            .values()
            .filter(|n| n.background_type.to_i32() == 2 && !n.background_name.is_empty())
            .map(|n| n.background_name.clone())
            .collect()
    }
}

/// The CharSets drawn opaque even though their page says translucent,
/// lowercase, and how the rest are drawn: what `decorate_translucent`
/// needs.
#[derive(Debug, Clone)]
pub struct Translucent {
    pub opaque: Vec<String>,
    /// `TRANSLUCENT_MODE`: "dither" goes back to the checkerboard, to
    /// compare both on the same tree; anything else bakes.
    pub mode: String,
}

/// The suffixes the port's made-up graphics carry: see `wally`'s
/// `sheets.rs`, which draws them.
pub const BAKED_SUFFIX: &str = "~horneado";
/// The suffix of a translucent CharSet the console mixes with its colour
/// math: the drawing as it is, counted as another graphic so that it gets
/// a palette of 4 to 7. See [`crate::colour_math`].
pub const MIXED_SUFFIX: &str = "~mixed";
pub const DITHER_SUFFIX: &str = "~trama";
pub const COPY_SUFFIX: &str = "~aparte";
pub const TILE_PREFIX: &str = "@tile:";

/// The name the graphic of a translucent page carries. Three ways out,
/// and the first one wins: those in `[graphics] opaque` of the project are
/// drawn opaque —taro's decision, a deliberate divergence from RM2k—, the
/// rest go baked against their cell's background, and `TRANSLUCENT_MODE=
/// dither` goes back to the checkerboard. For the rest of the program it is
/// another CharSet: the baked name carries the map and the cell, which is
/// all `wally` needs to rebuild the background.
pub fn decorate_translucent(t: &Translucent, name: &str, map_id: i32, x: i32, y: i32) -> String {
    if t.opaque.iter().any(|o| *o == name.to_lowercase()) {
        return name.to_string();
    }
    if t.mode == "dither" {
        return format!("{name}{DITHER_SUFFIX}");
    }
    format!("{name}{BAKED_SUFFIX}:{map_id}:{x}:{y}")
}

/// The name of a translucent page the console mixes —see
/// [`crate::colour_math`]—, which only those `decorate_translucent` would
/// bake become: one drawn opaque by the project, or dithered, stays so.
fn decorate_mixed(t: &Translucent, name: &str, map_id: i32, x: i32, y: i32) -> String {
    let baked = decorate_translucent(t, name, map_id, x, y);
    if baked.contains(&format!("{BAKED_SUFFIX}:")) {
        format!("{name}{MIXED_SUFFIX}")
    } else {
        baked
    }
}

/// The game, read once.
pub struct Game {
    /// The original game's folder, where the pictures and the music are.
    pub game_dir: PathBuf,
    /// The size of each of its pictures: see [`commands`].
    pub picture_sizes: PictureSizes,
    /// The RTP, where what the game does not ship is looked for: the
    /// converter sets it, and the stages it calls get it as `--rtp-dir`.
    pub rtp_dir: Option<PathBuf>,
    /// The dump the data is read from.
    pub dump: PathBuf,
    /// The maps it has once for each side of a switch.
    pub sides: crate::by_switch::Sides,
    pub db: Database,
    pub tree: Tree,
    pub translucent: Translucent,
    /// The pictures the game crops instead of scaling.
    pub cropped: crate::pictures::Cropped,
    /// The windows its messages' frames became, whose commands the dump
    /// already has as `ChangeSystemGraphics`: see
    /// [`crate::message_frames`].
    pub frames: crate::message_frames::Frames,
    /// `[graphics] system`, the System the cartridge draws with instead of
    /// the database's —see [`system_choice`]—, or a cartridge's `system`
    /// key, `--system`, over both. None, the database's.
    pub system: Option<String>,
    /// Whether the cartridge's message boxes type a text colour other than
    /// 0, so its message window keeps an entry for the box's ink: see
    /// `scan::types_a_colour`. False until the converter has looked.
    pub text_ink: bool,
    /// `[text] inks`: how many entries that is, one for each colour other
    /// than 0 that a box may type as it is. One when the key is missing.
    ///
    /// Each takes one of the window's own colours away in every box of the
    /// game, so the project says how many its boxes are worth: Ib has a door
    /// whose password is told by three colours.
    pub inks: usize,
    /// `[windows.background]`: what fills the windows of each System
    /// instead of its own background, by its name —see
    /// [`Game::window_background`]—.
    pub window_backgrounds: BTreeMap<String, WindowBackground>,
    /// `[graphics] decorative_events`: on which maps the events that are
    /// only a drawing are painted into the background and stop being
    /// events —`true` every map, a list only those—. Off when the key is
    /// missing: it changes the map of any game that has them, and a game
    /// opts in.
    pub decorative: OnMaps,
    /// `[graphics] baked_events`: on which maps the still events that
    /// change pose —a floor switch, a chest— are drawn into the background's
    /// cells, a block per pose, instead of as objects: see `posed` in Wally.
    /// Off when the key is missing, for the same reason.
    pub posed: OnMaps,
    /// `[graphics] baked_events_over_panoramas`: on which of those maps
    /// they go into the background also when the map's panorama shows —in
    /// mode 3, flattened, mode 1 or baked into the background, every cell
    /// they are drawn on hiding the panorama—. Off when the key is missing:
    /// it spends background tiles on maps that `baked_events` alone leaves
    /// as they were, and a game whose cartridge has no room for them says
    /// nothing. taro's, on 2026-11-28.
    pub posed_over_panoramas: OnMaps,
    /// Whether the project says nothing of `baked_events`, and of
    /// `baked_events_over_panoramas`: `false` is a decision, and no key is
    /// one not taken, which the build says where it would give a still event
    /// its colours back. See `suggest` in Wally.
    pub posed_undecided: bool,
    pub posed_over_panoramas_undecided: bool,
    /// `[graphics] veil_over_mode1`: the maps whose veil —a picture over
    /// the whole screen, see `veil_for_map`— goes over mode 1, the layer
    /// above in a background of its own, instead of flattened with the
    /// ground: `UnderTheVeil` in Wally. Per map and by the project, not by
    /// what each loses, so that the maps of one path look alike (taro's, on
    /// 2026-12-05). A listed map that cannot go so stops the build. None
    /// when the key is missing.
    pub veil_over_mode1: BTreeSet<i32>,
    /// `[graphics] four_bit_ground`: the maps whose ground goes at 4 bits, in
    /// mode 1, instead of at 8 with its tiles fused, of the ones that have to
    /// be one or the other to fit VRAM. By the project, map by map, and not
    /// by how far each way is from the game's drawing, which the log says of
    /// every such map: `four_bits` in Wally's `map.rs` says why. One that
    /// fits neither way at 8 goes at 4 without being listed. None when the
    /// key is missing.
    pub four_bit_ground: BTreeSet<i32>,
    /// `[graphics] left_out_pictures`: the pictures each map goes without, by
    /// name in lowercase, so that the rest of its pictures fit. A map's go in
    /// all or none —some of a scene or of a menu looks broken where nothing
    /// is only missing—, and which ones can go without which is for a person
    /// who looks: The Longing Ribbon's credits without the title and one of
    /// their four cards. None when the key is missing.
    pub left_out_pictures: BTreeMap<i32, BTreeSet<String>>,
    /// `[graphics] veil_dither`: how every veil drawn in BG3 at 2 bits —a
    /// veil over mode 1, or over a panorama of the map's own— is dithered
    /// between the colours its palettes keep: `VeilDither` in Wally. For
    /// the whole project, so that every fog of a game looks alike. Off when
    /// the key is missing.
    pub veil_dither: wally::request::VeilDither,
    /// `[graphics] panorama_dither`: whether the panoramas at 2 bits that
    /// are paintings are dithered, in checkers: `panorama_dither` in
    /// Wally's request. On when the key is missing, taro's, 2026-12-19:
    /// looked at on two televisions. `false` is for who plays without a
    /// tube or its filter and would rather have the bands than the grain.
    pub panorama_dither: bool,
    /// `[graphics] layer_under_coloured_text`: whether a message without its
    /// background keeps the map's layer above on its lines —see `layer_text`
    /// in rm2k-snes-mapdata— in a game whose texts change colour, `\c[n]`.
    /// Off when the key is missing: it takes room of a code bank and of the
    /// far RAM that not every such game has, so the one that wants it asks
    /// (taro's, 2026-12-21). A game whose texts never change colour keeps the layer
    /// always, and the key says nothing there. For one cartridge,
    /// `--layer-under-coloured-text`.
    pub layer_under_coloured_text: bool,
    /// `layer_under_coloured_text = "exact"`: and under the letters only on
    /// the maps where that costs the layer no colour. With coloured text up
    /// to all of a palette's entries are the text's, and the layer's colours
    /// that sit on them show as the text's, untinted: on Ib's map 20 the
    /// statues under the question came out orange and cyan, bright on a map
    /// at 20 % (2026-12-24).
    pub layer_under_text_exact: bool,
    /// `[graphics] baked_events_nudge`: how many pixels, in x and in y, the
    /// poses of one of those may be moved to fit its 16x16 cell when they
    /// are drawn a little past it —see `posed::shift_into_the_cell` in
    /// Wally—. [`DEFAULT_NUDGE`] when the key is missing; 0 turns it off.
    pub nudge: i32,
    /// `[graphics] map_pictures`: whether the `ShowPicture` pictures that
    /// are part of a map are drawn into it —see [`crate::map_pictures`]—.
    /// Off when the key is missing, for the same reason.
    pub map_pictures: bool,
    /// `[graphics] painted_maps`: whether a map whose panorama is the map
    /// itself —fixed to it, with nothing of the ChipSet over it— goes
    /// painted, a tile per cell uploaded as it comes into view: see
    /// `Way::Painted` in Wally. Off when the key is missing, for the same
    /// reason.
    pub painted_maps: bool,
    /// `[graphics] painted_events`: on which maps the still events that
    /// always show one look are painted into a panorama fixed to the map,
    /// with the ChipSet's layers, and the map goes painted —see `pieces` in
    /// Wally—; and the ones the RAM leaves out are those first, see
    /// [`crate::trim::Loss::Painted`]. Off when the key is missing, for the
    /// same reason; a list because each painted map carries every 8x8 cell
    /// of itself, and the cartridge pays for them.
    pub painted_events: OnMaps,
    /// `[graphics] timer_min_colors`: the fewest colours the timer's digits
    /// may be drawn with on a map whose sprite palettes are full, where they
    /// yield to the characters —see `timer_looks` in Wally—; with less room
    /// than that, a character loses what is missing. At 15 the digits keep
    /// all theirs.
    pub timer_min_colors: usize,
    /// `[graphics] hud`: the common events whose small pictures are something
    /// the player has to read all the time, a health in a corner. Every map
    /// keeps them a sprite palette, two of its characters' becoming one if it
    /// has none left, and they go up before the message's arrow: see
    /// `convert` in Wally's `map.rs`. The project's word, because no rule
    /// tells a health from any other picture a parallel event keeps up, and
    /// it costs characters colours (taro's, 2026-12-23). None when the key is
    /// missing.
    pub hud: BTreeSet<i32>,
    /// `[graphics] hud_never_in`: the maps where `hud`'s are never up though
    /// the converter cannot tell —it leaves out on its own the ones no page
    /// takes their switch to, see `switch_reach` in [`crate::scan`]—, and so
    /// no character pays for them.
    pub hud_never_in: BTreeSet<i32>,
    /// `[graphics] unreachable_above_below`: whether the tiles above the
    /// hero no character can ever cover are drawn below, in the background
    /// —see `layers::below` in Wally and [`crate::reach`]—. Off when the key
    /// is missing: it moves tiles from the 4-bit layer above to the 8-bit
    /// background, and a cartridge that is full does not take the bytes.
    pub unreachable_above_below: bool,
    /// The events each map leaves out because they do not fit in the
    /// console's RAM, by map and id: see [`crate::trim`] and
    /// [`Game::trim`]. They are taken out as the map is read.
    pub dropped: BTreeMap<i32, BTreeSet<i32>>,
    /// The twins each map keeps as a cell, by map: `(x, y, id of the event
    /// whose row it shares)`. See [`crate::trim::twins`].
    pub twins: BTreeMap<i32, Vec<(i32, i32, i32)>>,
    /// Of [`Game::dropped`], the ones that lose something —not the twins—:
    /// `(map, event, (x, y), what it loses)`, for the cartridge's
    /// degradations.
    pub trimmed: Vec<(i32, i32, (i32, i32), &'static str)>,
    /// The cells of the still walls each map leaves out, `(x, y)` by map:
    /// Wally closes them in the map's passability, so the wall stays
    /// without its row. See [`crate::trim::still_wall`].
    pub walls: BTreeMap<i32, Vec<(i32, i32)>>,
    /// The exit of each map that keeps its row only to say, in a box, that
    /// the map's exits did not all fit: see [`Game::trim`]. The event
    /// compiler gets it as `boxed_exits` and compiles its pages as that box.
    pub boxed_exits: BTreeMap<i32, BTreeSet<i32>>,
}

/// `[graphics] system`, **optional**: the System to draw with instead of
/// the one the database names. A name, looked for as the database's is
/// —in the game and then in the RTP—; or a picture of the project's own,
/// a path relative to the project file that ends in `.png` or `.bmp`,
/// which comes back absolute. The screens stage takes it as `--system`.
fn system_choice(project: &Project) -> Result<Option<String>> {
    let keys = ["graphics", "system"];
    if project.value(&keys).is_err() {
        return Ok(None);
    }
    let given = project.string(&keys)?;
    let lower = given.to_ascii_lowercase();
    if !(lower.ends_with(".png") || lower.ends_with(".bmp")) {
        return Ok(Some(given.to_string()));
    }
    let path = rm2k_project::absolute(project.directory().join(given));
    if !path.is_file() {
        crate::stop!("[graphics] system: {} is not a file", path.display());
    }
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// The dump a game folder is read from: its own, if it has one, and the
/// project's otherwise.
pub fn dump_dir(game_dir: &Path, project: &Project) -> Result<PathBuf> {
    let own = rm2k_project::absolute(game_dir);
    if ditto::dump::is_dump(&own) {
        return Ok(own);
    }
    Ok(project.data()?)
}

impl Game {
    /// The System the cartridge starts with, by the name
    /// `[windows.background]` keys it with: `[graphics] system`'s —the
    /// stem of its file, if it is a picture of the project's own— or the
    /// database's.
    pub fn starting_system(&self) -> String {
        match &self.system {
            Some(spec) if Path::new(spec).is_absolute() => Path::new(spec)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            Some(name) => name.clone(),
            None => self.db.system_name.clone(),
        }
    }

    /// What fills the windows of System `system` instead of its own
    /// background, or None: then they keep the System's.
    pub fn window_background(&self, system: &str) -> Option<&WindowBackground> {
        let system = system.to_lowercase();
        self.window_backgrounds
            .iter()
            .find(|(name, _)| name.to_lowercase() == system)
            .map(|(_, v)| v)
    }

    /// That every System `[windows.background]` names is one the game can
    /// draw with —in its folder, in the RTP, or `[graphics] system`—: a
    /// misspelt name would leave its windows as they were without a word.
    /// Once the RTP is known.
    pub fn check_window_backgrounds(&self) -> Result<()> {
        let starting = self.starting_system().to_lowercase();
        let rtp: Vec<PathBuf> = self.rtp_dir.iter().cloned().collect();
        for name in self.window_backgrounds.keys() {
            let found = name.to_lowercase() == starting
                || crate::resources::find(&[&self.game_dir], "System", name, &[".png", ".bmp"])
                    .is_some()
                || crate::resources::find(&rtp, "System", name, &[".png", ".bmp"]).is_some();
            if !found {
                crate::stop!(
                    "[windows.background] {}: the game has no System by that name, nor does the RTP; \
                     the key is the System's name without its extension",
                    crate::text::quoted(name)
                );
            }
        }
        Ok(())
    }

    /// The game in `game_dir`, for a cartridge that boots on map `boot`.
    /// The portraits of the maps of `as_faces` are the messages' faces: see
    /// `message_frames/portraits.rs`. `maps` are the cartridge's, of which the
    /// project's `[[maps.by_switch]]` ask for both sides, but for those of
    /// `whole`.
    pub fn read(
        game_dir: &Path,
        project: &Project,
        boot: i32,
        maps: &[i32],
        as_faces: &BTreeSet<i32>,
        whole: &BTreeSet<i32>,
    ) -> Result<Game> {
        let dump_path = dump_dir(game_dir, project)?;
        let this_game = dump_path == project.data()?;
        let into = project.build().join("start");
        let mut by_switch = crate::by_switch::Asked::read(project)?;
        by_switch.0.retain(|map, _| !whole.contains(map));
        let sides = crate::by_switch::split(&dump_path, &by_switch, maps, &into)?;
        let dump_path = sides.dump.clone();
        // `[debug] start`, when the cartridge boots on its map, goes in a
        // dump of its own, which every stage is handed from here on: see
        // `start::with_start`. Only over the project's own dump: another
        // game's has no debug map.
        let start = project
            .debug_start()?
            .filter(|s| this_game && s.map == i64::from(boot));
        let cropped = crate::pictures::Cropped::read(project)?;
        // The frames the game draws around its messages, which become the
        // message window: in a dump of their own too. See `message_frames`.
        let not_frames = match project.value(&["graphics", "not_message_frames"]) {
            Err(_) => Vec::new(),
            Ok(_) => project.strings(&["graphics", "not_message_frames"])?,
        };
        let (dump_path, frames) = crate::message_frames::find(
            &dump_path,
            game_dir,
            &cropped,
            &not_frames,
            as_faces,
            &into,
        )?;
        let dump_path = crate::start::with_start(&dump_path, start.as_ref(), &into)?;
        let dump = Dump::open(&dump_path)?;
        let picture_sizes = crate::pictures::sizes(game_dir);
        let db = database(&dump, &picture_sizes)?;
        let mut tree = Tree::default();
        for node in dump.tree()?.maps {
            tree.rules.insert(node);
        }
        let opaque = project
            .strings_or_empty(&["graphics", "opaque"])?
            .into_iter()
            .map(|s| s.to_lowercase())
            .collect();
        let translucent = Translucent {
            opaque,
            mode: std::env::var("TRANSLUCENT_MODE").unwrap_or_else(|_| "baked".to_string()),
        };
        Ok(Game {
            picture_sizes,
            game_dir: rm2k_project::absolute(game_dir),
            rtp_dir: None,
            dump: dump_path,
            db,
            tree,
            translucent,
            cropped,
            frames,
            system: system_choice(project)?,
            text_ink: false,
            inks: inks(project)?,
            window_backgrounds: project.window_backgrounds()?,
            decorative: OnMaps::read(project, &["graphics", "decorative_events"])?.on_both(&sides),
            posed: baked_events(project)?.on_both(&sides),
            posed_undecided: project.value(&["graphics", "baked_events"]).is_err(),
            posed_over_panoramas_undecided: project
                .value(&["graphics", "baked_events_over_panoramas"])
                .is_err(),
            posed_over_panoramas: OnMaps::read(
                project,
                &["graphics", "baked_events_over_panoramas"],
            )?
            .on_both(&sides),
            nudge: nudge(project)?,
            veil_over_mode1: sides.both(veil_over_mode1(project)?),
            four_bit_ground: sides.both(four_bit_ground(project)?),
            left_out_pictures: {
                let mut out = left_out_pictures(project)?;
                for (&id, side) in &sides.on {
                    if let Some(theirs) = out.get(&side.of).cloned() {
                        out.insert(id, theirs);
                    }
                }
                out
            },
            veil_dither: veil_dither(project)?,
            panorama_dither: panorama_dither(project)?,
            layer_under_coloured_text: layer_under_coloured_text(project)?.0,
            layer_under_text_exact: layer_under_coloured_text(project)?.1,
            map_pictures: match project.value(&["graphics", "map_pictures"]) {
                Err(_) => false,
                Ok(_) => project.boolean(&["graphics", "map_pictures"])?,
            },
            painted_maps: match project.value(&["graphics", "painted_maps"]) {
                Err(_) => false,
                Ok(_) => project.boolean(&["graphics", "painted_maps"])?,
            },
            painted_events: OnMaps::read(project, &["graphics", "painted_events"])?.on_both(&sides),
            timer_min_colors: timer_min_colors(project)?,
            hud: hud(project)?,
            hud_never_in: sides.both(hud_never_in(project)?),
            unreachable_above_below: match project.value(&["graphics", "unreachable_above_below"]) {
                Err(_) => false,
                Ok(_) => project.boolean(&["graphics", "unreachable_above_below"])?,
            },
            dropped: BTreeMap::new(),
            twins: BTreeMap::new(),
            trimmed: Vec::new(),
            walls: BTreeMap::new(),
            boxed_exits: BTreeMap::new(),
            sides,
        })
    }

    /// Decides which events of `maps` do not fit in the console's RAM, and
    /// says it: from here on [`Game::map`] reads them without those, and
    /// the requests carry them —[`Game::dropped`]—. The map where the
    /// test page runs, `test_event_map`, keeps one place for its event.
    /// `test_commands` are the test pages', which can name events too.
    /// How many the RAM holds is `EV_MAX`.
    pub fn trim(
        &mut self,
        maps: &[i32],
        test_commands: &[Command],
        test_event_map: Option<i32>,
    ) -> Result<()> {
        use rm2k_snes_mapdata::record::EV_MAX;
        let common: Vec<&Command> = self
            .db
            .common_events
            .values()
            .flatten()
            .chain(test_commands)
            .collect();
        for &id in maps {
            let raw = self.raw_map(id)?;
            let cap = EV_MAX - usize::from(test_event_map == Some(id));
            if raw.events.len() <= cap {
                continue;
            }
            let named = crate::trim::named(&raw.events, common.iter().copied());
            // First the twins, which lose nothing; then, if they are not
            // enough, what loses the least. A first one left out takes its
            // twins with it.
            let twins = crate::trim::twins(&raw.events, &named);
            let twin_ids: BTreeSet<i32> = twins.iter().map(|&(t, _)| t).collect();
            let rest: Vec<schema::Event> = raw
                .events
                .iter()
                .filter(|e| !twin_ids.contains(&e.id))
                .cloned()
                .collect();
            let painting = self.painted_events.on(id);
            let decor = self.decorative.on(id);
            let mut out = crate::trim::left_out_painting(&rest, &named, cap, painting, decor);
            // An exit left out would do nothing, and nothing would say why:
            // taro walked into the six of Zounds' map 47 and stood there.
            // So if any is, one more event goes, and the lowest exit left
            // out keeps a row for a box that says so; the others share it
            // as twins, so every one of their cells says it.
            let mut boxed = None;
            if out.iter().any(|&(_, l)| l == crate::trim::Loss::Exit) {
                out = crate::trim::left_out_painting(&rest, &named, cap - 1, painting, decor);
                boxed = out
                    .iter()
                    .find(|&&(_, l)| l == crate::trim::Loss::Exit)
                    .map(|&(e, _)| e);
            }
            let gone: BTreeSet<i32> = out
                .iter()
                .map(|&(e, _)| e)
                .filter(|&e| Some(e) != boxed)
                .collect();
            let at = |e: i32| raw.events.iter().find(|r| r.id == e).map(|r| (r.x, r.y));
            let mut kept: Vec<(i32, i32, i32)> = twins
                .iter()
                .filter(|(_, owner)| !gone.contains(owner))
                .filter_map(|&(t, owner)| at(t).map(|(x, y)| (x, y, owner)))
                .collect();
            if let Some(b) = boxed {
                // The exits left out, and the twins of those that had any:
                // twins of the boxed one now, all at once.
                let exits: BTreeSet<i32> = out
                    .iter()
                    .filter(|&&(e, l)| l == crate::trim::Loss::Exit && e != b)
                    .map(|&(e, _)| e)
                    .collect();
                kept.retain(|&(_, _, owner)| !exits.contains(&owner));
                let theirs: Vec<i32> = twins
                    .iter()
                    .filter(|(_, o)| exits.contains(o))
                    .map(|&(t, _)| t)
                    .collect();
                kept.extend(
                    exits
                        .iter()
                        .copied()
                        .chain(theirs)
                        .filter_map(|e| at(e).map(|(x, y)| (x, y, b))),
                );
                self.boxed_exits.entry(id).or_default().insert(b);
            }
            if !twins.is_empty() {
                outln!(
                    "  map {id}: {} events and the console's RAM holds {cap}: {} are twins —the same pages as an \
                     earlier one, nothing drawn, still— and share the row of one of {} events",
                    raw.events.len(),
                    twins.len(),
                    twins.iter().map(|&(_, o)| o).collect::<BTreeSet<_>>().len()
                );
            }
            if !out.is_empty() {
                // The twins of one left out are left out too, with it.
                let mut lost = out.clone();
                for &(t, owner) in &twins {
                    if let Some(&(_, loss)) = out.iter().find(|&&(e, _)| e == owner) {
                        lost.push((t, loss));
                    }
                }
                lost.sort();
                outln!(
                    "{}",
                    crate::trim::warning(id, raw.events.len() - twins.len(), cap, &lost)
                );
                for &(e, loss) in &lost {
                    let at = raw
                        .events
                        .iter()
                        .find(|r| r.id == e)
                        .map_or((0, 0), |r| (r.x, r.y));
                    let blocks = raw
                        .events
                        .iter()
                        .find(|r| r.id == e)
                        .is_some_and(crate::trim::still_wall);
                    if matches!(
                        loss,
                        crate::trim::Loss::StillWall | crate::trim::Loss::LooksAndStillWall
                    ) || (matches!(
                        loss,
                        crate::trim::Loss::Painted | crate::trim::Loss::Decorative
                    ) && blocks)
                    {
                        self.walls.entry(id).or_default().push(at);
                    }
                    if matches!(
                        loss,
                        crate::trim::Loss::Nothing | crate::trim::Loss::StillWall
                    ) {
                        continue;
                    }
                    self.trimmed.push((id, e, at, loss.describe()));
                }
            }
            self.dropped.insert(
                id,
                twin_ids.into_iter().chain(gone.iter().copied()).collect(),
            );
            if !kept.is_empty() {
                self.twins.insert(id, kept);
            }
        }
        Ok(())
    }

    /// The panorama RM2k draws still behind map `id`, if the map is one
    /// screen —20x15, which RM2k's display never scrolls, and that does not
    /// loop— and its panorama does not scroll on its own: its file, in the
    /// game or the RTP. It is what a big picture with holes shows through
    /// them there, as long as no `ChangePBG` swaps it: see
    /// [`crate::pictures::still_over`].
    pub fn screen_panorama(&self, id: i32) -> Result<Option<PathBuf>> {
        let raw = self.raw_map(id)?;
        if (raw.width, raw.height) != (20, 15)
            || raw.scroll_type.to_i32() != 0
            || !raw.parallax_flag
            || raw.parallax_name.is_empty()
            || raw.parallax_auto_loop_x
            || raw.parallax_auto_loop_y
        {
            return Ok(None);
        }
        let rtp: Vec<PathBuf> = self.rtp_dir.iter().cloned().collect();
        let extensions = [".png", ".bmp"];
        Ok(crate::resources::find(
            &[&self.game_dir],
            "Panorama",
            &raw.parallax_name,
            &extensions,
        )
        .or_else(|| crate::resources::find(&rtp, "Panorama", &raw.parallax_name, &extensions))
        .map(|p| rm2k_project::absolute(&p)))
    }

    /// Whether map `id` has a panorama of its own: then it has no room for
    /// a veil, which is drawn where its panorama would go —see
    /// [`crate::pictures::veil_for_map`]—, and Wally would not draw one.
    pub fn has_panorama(&self, id: i32) -> Result<bool> {
        Ok(panorama_of_its_own(&self.raw_map(id)?))
    }

    /// Map `id` as the project has it, with every event.
    fn raw_map(&self, id: i32) -> Result<schema::Map> {
        Ok(Dump::open(&self.dump)?.map(id as u32)?)
    }

    /// Map `id`: the project's file if it has one, the dump's otherwise,
    /// with the translucent pages' graphics decorated.
    pub fn map(&self, id: i32) -> Result<GameMap> {
        let raw = self.raw_map(id)?;
        let map = self.decorated(id, &raw, &crate::colour_math::mixed_events(&raw));
        // A map with a veil leaves the colour math to it —see veil.s in the
        // runtime—, and its translucent events baked. Only where the veil is
        // sure to be drawn, a map without a panorama of its own: with one,
        // whether the veil goes is Wally's —`veil_fate`—, and most leave it
        // out. If one draws it, the veil takes the math while it is up and
        // they are drawn opaque meanwhile.
        if map.events.iter().any(|e| {
            e.pages
                .iter()
                .any(|p| p.character_name.ends_with(MIXED_SUFFIX))
        }) && !panorama_of_its_own(&raw)
            && crate::pictures::veil_for_map(&self.game_dir, &map)?.is_some()
        {
            return Ok(self.decorated(id, &raw, &BTreeSet::new()));
        }
        Ok(map)
    }

    /// Map `id` out of its `raw` dump, the translucent pages of the events
    /// in `mixed` named to be mixed and the rest baked.
    fn decorated(&self, id: i32, raw: &schema::Map, mixed: &BTreeSet<i32>) -> GameMap {
        let dropped = self.dropped.get(&id);
        let mut events: Vec<&schema::Event> = raw
            .events
            .iter()
            .filter(|e| dropped.is_none_or(|d| !d.contains(&e.id)))
            .collect();
        events.sort_by_key(|e| e.id);
        let events = events
            .into_iter()
            .map(|e| {
                let mut pages: Vec<&schema::EventPage> = e.pages.iter().collect();
                pages.sort_by_key(|p| p.id);
                Event {
                    id: e.id,
                    x: e.x,
                    y: e.y,
                    pages: pages
                        .into_iter()
                        .map(|p| {
                            // As Wally's `events` reads it.
                            let looks = rm2k_rules::event::looks_of(e, p);
                            let mut name = looks.character_name.clone();
                            if looks.translucent && !name.is_empty() {
                                name = if mixed.contains(&e.id) {
                                    decorate_mixed(&self.translucent, &name, id, e.x, e.y)
                                } else {
                                    decorate_translucent(&self.translucent, &name, id, e.x, e.y)
                                };
                            }
                            Page {
                                id: p.id,
                                character_name: name,
                                dump_name: looks.character_name.clone(),
                                character_index: looks.character_index,
                                direction: looks.character_direction.to_i32(),
                                pattern: looks.character_pattern.to_i32(),
                                layer: looks.layer.to_i32(),
                                animation_type: looks.animation_type.to_i32(),
                                translucent: looks.translucent,
                                trigger: p.trigger.to_i32(),
                                commands: commands(&p.event_commands, &self.picture_sizes),
                                switches_off: rm2k_rules::reach::page_switches_off(p),
                                switches_on: rm2k_rules::reach::page_switches_on(p),
                            }
                        })
                        .collect(),
                }
            })
            .collect();
        GameMap {
            id,
            chipset_id: raw.chipset_id,
            width: raw.width,
            height: raw.height,
            scroll_type: raw.scroll_type.to_i32(),
            events,
            twins: self.twins.get(&id).cloned().unwrap_or_default(),
        }
    }

    /// The translucent pages of the events the RAM's trim left out of map
    /// `id`, as `(event, page, name)`, their names decorated as [`Game::map`]
    /// decorates the others'. Wally paints the decorative ones among them
    /// from the whole map, and reads whether a page is translucent in its
    /// name: without these it took them for opaque, and Vampires Dawn's
    /// Asgars Schloss (map 28) painted the shadows the table left out as
    /// solid black bars in the layer above, over the hero.
    pub fn dropped_names(&self, id: i32) -> Result<Vec<(i32, i32, String)>> {
        let Some(dropped) = self.dropped.get(&id).filter(|d| !d.is_empty()) else {
            return Ok(Vec::new());
        };
        let raw = self.raw_map(id)?;
        let mut out = Vec::new();
        for e in raw.events.iter().filter(|e| dropped.contains(&e.id)) {
            for p in &e.pages {
                if !p.translucent || p.character_name.is_empty() {
                    continue;
                }
                let name = decorate_translucent(&self.translucent, &p.character_name, id, e.x, e.y);
                if name != p.character_name {
                    out.push((e.id, p.id, name));
                }
            }
        }
        Ok(out)
    }

    /// The numbers of every map in the original game's folder, in order:
    /// what a sweep over the whole game walks.
    pub fn game_map_ids(&self) -> Result<Vec<i32>> {
        let mut ids = Vec::new();
        let entries =
            std::fs::read_dir(&self.game_dir).map_err(|e| crate::fail::io(&self.game_dir, e))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            // `Map[0-9][0-9][0-9][0-9].lmu`, as the glob had it.
            if name.len() == 11
                && name.starts_with("Map")
                && name.ends_with(".lmu")
                && name[3..7].bytes().all(|b| b.is_ascii_digit())
            {
                ids.push(name[3..7].parse().unwrap());
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// The numbers of every map of the dump, in order.
    pub fn dump_map_ids(&self) -> Result<Vec<i32>> {
        let mut ids = Vec::new();
        for path in Dump::open(&self.dump)?.map_files()? {
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if let Some(n) = stem.strip_prefix("Map").and_then(|n| n.parse::<i32>().ok()) {
                ids.push(n);
            }
        }
        ids.sort();
        Ok(ids)
    }

    pub fn chipset(&self, id: i32) -> Result<&schema::Chipset> {
        self.db
            .chipsets
            .get(&id)
            .ok_or_else(|| Stop::new(format!("ChipSet {id} is not in the database")))
    }
}

fn database(dump: &Dump, pictures: &PictureSizes) -> Result<Database> {
    let mut db = Database::default();
    for a in dump.section::<Vec<schema::Actor>>("actors")? {
        db.actors.insert(a.id, a);
    }
    for mut i in dump.section::<Vec<schema::Item>>("items")? {
        if let Some(line) = rm2k_snes_battle::widths::fit_item(&mut i) {
            db.item_cuts.push(line);
        }
        db.items.insert(i.id, i);
    }
    for mut e in dump.section::<Vec<schema::Enemy>>("enemies")? {
        if let Some(line) = rm2k_snes_battle::widths::fit_enemy(&mut e) {
            db.enemy_cuts.insert(e.id, line);
        }
        db.enemies.insert(e.id, e);
    }
    for mut t in dump.section::<Vec<schema::Troop>>("troops")? {
        // Sorted, and cut to what a battle holds: the battle's tables and
        // the event compiler cut it the same way.
        if let Some(cut) = rm2k_snes_battle::fit::fit(&mut t) {
            db.troop_cuts.insert(t.id, cut);
        }
        let members = &t.members;
        let pages = &t.pages;
        db.troops.insert(
            t.id,
            Troop {
                members: members.iter().map(|m| m.enemy_id).collect(),
                positions: members.iter().map(|m| (m.x, m.y)).collect(),
                pages: pages
                    .iter()
                    .map(|p| commands(&p.event_commands, pictures))
                    .collect(),
            },
        );
    }
    for t in dump.section::<Vec<schema::Terrain>>("terrains")? {
        db.terrain_backdrops.insert(t.id, t.background_name.clone());
        if t.bush_depth.to_i32() > 0 {
            db.bushes.insert(t.id);
        }
    }
    for c in dump.section::<Vec<schema::CommonEvent>>("commonevents")? {
        db.common_events
            .insert(c.id, commands(&c.event_commands, pictures));
        if c.trigger.to_i32() == rm2k_snes_events::codes::TRIGGER_AUTOSTART && c.switch_flag {
            db.autostart_commons.insert(c.id, c.switch_id);
        }
        if c.trigger.to_i32() == rm2k_snes_events::codes::TRIGGER_PARALLEL {
            db.parallel_commons.insert(c.id);
        }
    }
    for a in dump.section::<Vec<schema::Animation>>("animations")? {
        db.animations.insert(
            a.id,
            Animation {
                name: a.name.clone(),
                sheet: a.animation_name.clone(),
                large: a.large,
                scope: a.scope.to_i32(),
                position: a.position.to_i32(),
            },
        );
    }
    for c in dump.section::<Vec<schema::Chipset>>("chipsets")? {
        db.chipsets.insert(c.id, c);
    }
    for s in dump.section::<Vec<schema::Skill>>("skills")? {
        db.skills.insert(s.id, s);
    }
    let system: schema::System = dump.section("system")?;
    db.party = system.party.iter().map(|&a| a as i32).collect();
    db.system_name = system.system_name.clone();
    db.title_name = system.title_name.clone();
    db.gameover_name = system.gameover_name.clone();
    Ok(db)
}

/// Whether `map` shows a panorama of its own: turned on and with a
/// picture. One turned on without a name is none —RM2k and EasyRPG draw
/// nothing there, and Wally neither—, so it leaves room for a veil.
fn panorama_of_its_own(map: &schema::Map) -> bool {
    map.parallax_flag && !map.parallax_name.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panorama_turned_on_without_a_name_is_none() {
        let map =
            |value: serde_json::Value| -> schema::Map { serde_json::from_value(value).unwrap() };
        assert!(panorama_of_its_own(&map(
            serde_json::json!({"parallax_flag": true, "parallax_name": "sky"})
        )));
        assert!(!panorama_of_its_own(&map(
            serde_json::json!({"parallax_flag": true, "parallax_name": ""})
        )));
        assert!(!panorama_of_its_own(&map(
            serde_json::json!({"parallax_flag": false, "parallax_name": "sky"})
        )));
    }

    fn posed(text: &str) -> Result<OnMaps> {
        baked_events(&Project::from_text(Path::new("/nowhere"), text).unwrap())
    }

    #[test]
    fn baked_events_is_every_map_a_list_of_them_or_none() {
        assert_eq!(posed("").unwrap(), OnMaps::Nowhere);
        assert_eq!(
            posed("[graphics]\nbaked_events = false").unwrap(),
            OnMaps::Nowhere
        );
        assert!(posed("[graphics]\nbaked_events = true").unwrap().on(96));
        let some = posed("[graphics]\nbaked_events = [8, 11]").unwrap();
        assert!(some.on(8) && some.on(11));
        assert!(!some.on(9));
        assert!(posed("[graphics]\nbaked_events = 8").is_err());
        // The old name is refused, not ignored.
        assert!(posed("[graphics]\nposed_events = true").is_err());
    }

    /// Off when the key is missing: it spends background tiles where
    /// `baked_events` alone spends none.
    #[test]
    fn baked_events_over_panoramas_is_off_unless_the_project_says() {
        let read = |text: &str| {
            OnMaps::read(
                &Project::from_text(Path::new("/nowhere"), text).unwrap(),
                &["graphics", "baked_events_over_panoramas"],
            )
        };
        assert_eq!(read("").unwrap(), OnMaps::Nowhere);
        assert!(read("[graphics]\nbaked_events_over_panoramas = true")
            .unwrap()
            .on(2));
        assert!(read("[graphics]\nbaked_events_over_panoramas = 2").is_err());
    }

    /// On by default; 0 turns it off; a negative number, or more than the
    /// frame has room for, is refused.
    #[test]
    fn baked_events_nudge_is_on_unless_the_project_turns_it_off() {
        let read = |text: &str| nudge(&Project::from_text(Path::new("/nowhere"), text).unwrap());
        assert_eq!(read("").unwrap(), DEFAULT_NUDGE as i32);
        assert_eq!(read("[graphics]\nbaked_events_nudge = 0").unwrap(), 0);
        assert_eq!(read("[graphics]\nbaked_events_nudge = 3").unwrap(), 3);
        assert!(read("[graphics]\nbaked_events_nudge = -1").is_err());
        assert!(read("[graphics]\nbaked_events_nudge = 17").is_err());
        assert!(read("[graphics]\nbaked_events_nudge = true").is_err());
    }

    /// None when the key is missing; a list of maps, and nothing else.
    #[test]
    fn veil_over_mode1_is_a_list_of_maps() {
        let read =
            |text: &str| veil_over_mode1(&Project::from_text(Path::new("/nowhere"), text).unwrap());
        assert!(read("").unwrap().is_empty());
        assert!(read("[graphics]\nveil_over_mode1 = []").unwrap().is_empty());
        assert_eq!(
            read("[graphics]\nveil_over_mode1 = [10, 8]").unwrap(),
            BTreeSet::from([8, 10])
        );
        assert!(read("[graphics]\nveil_over_mode1 = true").is_err());
        assert!(read("[graphics]\nveil_over_mode1 = 8").is_err());
    }

    #[test]
    fn four_bit_ground_is_a_list_of_maps() {
        let read =
            |text: &str| four_bit_ground(&Project::from_text(Path::new("/nowhere"), text).unwrap());
        assert!(read("").unwrap().is_empty());
        assert_eq!(
            read("[graphics]\nfour_bit_ground = [148, 7]").unwrap(),
            BTreeSet::from([7, 148])
        );
        assert!(read("[graphics]\nfour_bit_ground = true").is_err());
    }

    #[test]
    fn hud_is_a_list_of_common_events() {
        let read = |text: &str| hud(&Project::from_text(Path::new("/nowhere"), text).unwrap());
        assert!(read("").unwrap().is_empty());
        assert_eq!(
            read("[graphics]\nhud = [6, 5]").unwrap(),
            BTreeSet::from([5, 6])
        );
        assert!(read("[graphics]\nhud = 5").is_err());
    }

    #[test]
    fn left_out_pictures_are_names_by_map() {
        let read = |text: &str| {
            left_out_pictures(&Project::from_text(Path::new("/nowhere"), text).unwrap())
        };
        assert!(read("").unwrap().is_empty());
        assert_eq!(
            read("[graphics]\nleft_out_pictures = { 12 = [\"Card\", \"TITLE\"] }").unwrap(),
            BTreeMap::from([(
                12,
                BTreeSet::from(["card".to_string(), "title".to_string()])
            )])
        );
        assert!(read("[graphics]\nleft_out_pictures = [12]").is_err());
        assert!(read("[graphics]\nleft_out_pictures = { road = [\"Card\"] }").is_err());
        assert!(read("[graphics]\nleft_out_pictures = { 12 = \"Card\" }").is_err());
    }

    #[test]
    fn panorama_dither_is_on_unless_the_project_says_no() {
        let read =
            |text: &str| panorama_dither(&Project::from_text(Path::new("/nowhere"), text).unwrap());
        assert!(read("").unwrap());
        assert!(!read("[graphics]\npanorama_dither = false").unwrap());
        assert!(read("[graphics]\npanorama_dither = \"ordered\"").is_err());
    }

    /// Off when the key is missing; one of three names, and nothing else.
    #[test]
    fn veil_dither_is_one_of_three_names() {
        use wally::request::VeilDither;
        let read =
            |text: &str| veil_dither(&Project::from_text(Path::new("/nowhere"), text).unwrap());
        assert_eq!(read("").unwrap(), VeilDither::Off);
        assert_eq!(
            read("[graphics]\nveil_dither = \"off\"").unwrap(),
            VeilDither::Off
        );
        assert_eq!(
            read("[graphics]\nveil_dither = \"ordered\"").unwrap(),
            VeilDither::Ordered
        );
        assert_eq!(
            read("[graphics]\nveil_dither = \"diffused\"").unwrap(),
            VeilDither::Diffused
        );
        assert!(read("[graphics]\nveil_dither = true").is_err());
        assert!(read("[graphics]\nveil_dither = \"bayer\"").is_err());
    }
}
