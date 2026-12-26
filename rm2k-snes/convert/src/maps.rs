//! A whole map, converted: its layers, its sprites, its blocks and its VRAM
//! layout, gathered into what the emission reads.
//!
//! **The conversion is `wally::stage::map`'s**, one call per map: it reads the map
//! from the dump, draws and converts its layers, bakes the opaque events
//! into them, splits the object palettes and builds the sprite bank. What
//! is here is what the stage gets from other domains —the event compiler's
//! scan of the map's pages, from which the stage says who walks, and which
//! graphics the routes change to; the test cases; the timer's System, the
//! pictures and whether a battle animation is drawn; the
//! `TileSubstitution`s that can run in the map— and what the rest of the
//! conversion reads back of its answer.

use crate::animations::{self, Animations};
use crate::compiler;
use crate::fail::{Result, Stop};
use crate::game::{Command, Event, Game, GameMap, COPY_SUFFIX, TILE_PREFIX};
use crate::pictures::{self, Big, ForMap};
use crate::settings::Settings;
use crate::stage;
use crate::stages::{self, WALLY_MAP};
use crate::threads;
use crate::together::Together;
use rm2k_project::outln;
use rm2k_snes_events::answer::{Landed, OwnRoute, Page, Scan};
use rm2k_snes_events::codes::{FLASH_SPRITE, MOVE_EVENT, ROUTE_CHANGE_GRAPHIC, TILE_SUBSTITUTION};
use rm2k_snes_events::request::{Carried, Picture};
use rm2k_snes_events::route;
use rm2k_snes_mapdata::{request, vram};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use wally::answer;
use wally::bands::BandColors;

/// `MoveEvent`'s targets that are not an event: the hero, and "this
/// event", the page's owner.
pub const ROUTE_HERO: i32 = 10001;
pub const ROUTE_THIS_EVENT: i32 = 10005;

/// The background layers' palettes: the lower half of CGRAM. How many
/// the upper layer takes comes from what the background does not need.
pub const BG_PALETTES: i64 = 8;

/// The tiles of the 8bpp background, 64 bytes each, and of the 4bpp layers,
/// 32.
const BYTES_PER_TILE: usize = rm2k_snes_mapdata::snes::BYTES_PER_TILE;

/// What a graphic is: a CharSet, its character and its pose.
pub type Graphic = (String, i64, i64);

/// The name of the made-up sheet of an event drawn with upper-layer tile
/// `index` of a ChipSet.
pub fn tile_name(chipset: &str, index: i32) -> String {
    format!("{TILE_PREFIX}{chipset}:{index}")
}

/// What a page draws: `(CharSet, index, pose)`, or None if nothing. Those
/// drawn with a ChipSet tile go with a made-up CharSet; tile 0 is "no
/// graphic". The pose's column is the pattern the page stands on, which is
/// its own only with a fixed graphic or spinning —see
/// `rm2k_rules::charset::standing_pattern`—.
pub fn page_graphic(page: &crate::game::Page, chipset: &str) -> Option<Graphic> {
    use ditto::schema::{EventPageAnimType, EventPageFrame};
    use rm2k_rules::charset::{column, standing_pattern};
    if page.character_name.is_empty() && page.character_index == 0 {
        return None;
    }
    let column = column(standing_pattern(
        EventPageAnimType::from_i32(page.animation_type),
        EventPageFrame::from_i32(page.pattern),
    ));
    Some(if page.character_name.is_empty() {
        (
            tile_name(chipset, page.character_index),
            0,
            (page.direction * 3 + column) as i64,
        )
    } else {
        (
            page.character_name.clone(),
            page.character_index as i64,
            (page.direction * 3 + column) as i64,
        )
    })
}

/// The four passage bits an event drawn with `charset` on `layer` imposes
/// on its cell, or None: `Game_Map::IsPassableTile`'s rule —an event on
/// the lower layer drawn with a tile replaces the terrain's passability
/// with its tile's, unless the tile goes above—.
pub fn event_tile_passability(flags: &[u8], charset: &str, layer: i32) -> Option<i64> {
    let base = match charset.find(&format!("{}:", crate::game::BAKED_SUFFIX)) {
        Some(at) => &charset[..at],
        None => charset,
    };
    if layer != 0 || !base.starts_with(TILE_PREFIX) {
        return None;
    }
    let index: usize = base.rsplit(':').next()?.parse().ok()?;
    let value = flags[rm2k_rules::chipset::UPPER as usize + index];
    if value & rm2k_rules::passability::ABOVE != 0 {
        return None;
    }
    Some((value & rm2k_rules::passability::ALL) as i64)
}

/// The translation of a map's event ids to the ROM's table: **RM2k's
/// event id is not the index**, there are maps with gaps in the numbering.
pub fn route_target(events: &[Event], who: i32) -> Option<usize> {
    if who == ROUTE_HERO {
        return Some(0);
    }
    if who == ROUTE_THIS_EVENT {
        return None;
    }
    events.iter().position(|e| e.id == who).map(|n| n + 1)
}

/// How many maps of the ROM each (CharSet, index) appears in. The palette
/// split uses it to choose who can lose a colour without breaking
/// anything: the pose bank is the whole ROM's, so a character that is in
/// two maps has to be quantized the same in both.
pub fn maps_per_character(maps: &[&GameMap]) -> BTreeMap<(String, i32), usize> {
    let mut counts = BTreeMap::new();
    for map in maps {
        let mut theirs = BTreeSet::new();
        for event in &map.events {
            for page in &event.pages {
                let name = page.character_name.trim();
                if !name.is_empty() {
                    theirs.insert((name.to_string(), page.character_index));
                }
            }
        }
        for c in theirs {
            *counts.entry(c).or_insert(0) += 1;
        }
    }
    counts
}

/// If something flashes the hero, the NPCs with a leader's graphic go with
/// another palette. On the console the flash is done on the character's
/// palette, and a leader that is also an NPC in the map shares a palette
/// with that NPC, so both flashed. It is solved by counting those NPCs'
/// graphic as another one, with `COPY_SUFFIX`: the same drawing, with its
/// own palette. `commands` are those of the test pages that run here.
pub fn separate_from_hero(
    game: &Game,
    map: &mut GameMap,
    leaders: &[i32],
    commands: &[Command],
) -> Result<()> {
    let flashes = commands
        .iter()
        .chain(map.all_commands())
        .any(|c| c.code == FLASH_SPRITE && c.parameters.first() == Some(&ROUTE_HERO));
    if !flashes {
        return Ok(());
    }
    let mut owned = HashSet::new();
    for actor in leaders {
        let a = game.db.actor(*actor)?;
        owned.insert((a.character_name.clone(), a.character_index));
    }
    copy_leaders_graphics(map, &owned);
    Ok(())
}

/// `separate_from_hero`'s half that reads no database: the pages drawn
/// with one of the `owned` graphics get `COPY_SUFFIX`.
///
/// **A leader without a CharSet owns nothing**: an actor whose
/// `character_name` is empty —Vampires Dawn's `Unsichtbar`— draws no
/// hero, so there is no palette to share. Matched, its `("", 0)` was every
/// page that draws nothing and its `("", n)` every page drawn with upper
/// tile `n`; the suffix gave the first a name, `~aparte`, that Wally took
/// for a graphic, and the second lost its tile. On Vampires Dawn's Shannar
/// (map 15) 22 events without a graphic became rows with a blank 32x32
/// object each, eight of them on the road's two rows, and the hero walking
/// there passed the console's 34 sprite tiles a line and lost his body:
/// see `tasks/vampires-dawn-shannar-s-road-is-drawn-over-the-hero.md` in
/// the tasks repository.
pub fn copy_leaders_graphics(map: &mut GameMap, owned: &HashSet<(String, i32)>) {
    for event in &mut map.events {
        for page in &mut event.pages {
            if !page.character_name.is_empty()
                && owned.contains(&(page.character_name.clone(), page.character_index))
            {
                page.character_name.push_str(COPY_SUFFIX);
            }
        }
    }
}

/// The `(upper layer, old, new)` of the `TileSubstitution`s in `lists`,
/// each once, in the order they are met.
pub fn substitution_triples<'a>(
    lists: impl IntoIterator<Item = &'a Command>,
    into: &mut Vec<(bool, i32, i32)>,
) {
    for cmd in lists {
        if cmd.code != TILE_SUBSTITUTION || cmd.parameters.len() < 3 {
            continue;
        }
        let p = &cmd.parameters;
        let triple = (p[0] != 0, p[1], p[2]);
        if !into.contains(&triple) {
            into.push(triple);
        }
    }
}

/// The common events' `TileSubstitution`s, which a `CallEvent` can bring
/// into any map.
pub fn common_substitutions(game: &Game) -> Vec<(bool, i32, i32)> {
    let mut out = Vec::new();
    for commands in game.db.common_events.values() {
        substitution_triples(commands.iter(), &mut out);
    }
    out
}

/// What the cartridge as a whole decided before converting its maps: what
/// every map's request carries.
pub struct Cartridge<'a> {
    pub game: &'a Game,
    pub settings: &'a Settings<'a>,
    pub scan: &'a Scan,
    pub order: Vec<i32>,
    pub start_index: usize,
    pub has_cases: bool,
    /// The test cases, as `(map where it runs, commands)`.
    pub cases: Vec<(i32, Vec<Command>)>,
    pub test_graphics: Option<Vec<(String, i32)>>,
    pub test_maps: BTreeSet<i32>,
    pub leaders: Vec<i32>,
    /// The graphics only actors that never lead are given: see
    /// `scan::others_dressed`.
    pub others_dressed: BTreeSet<(String, i64)>,
    pub timer_maps: BTreeSet<i32>,
    /// What each set of the common events' small pictures goes up in, tiles
    /// and palettes: see `CommonPictures::least`.
    pub common_sets: Vec<(usize, usize)>,
    /// The tiles and the sprite palettes the project's `[graphics] hud` takes:
    /// see [`crate::game::Game::hud`].
    pub hud: Option<(usize, usize)>,
    /// And the maps where it can be up.
    pub hud_maps: BTreeSet<i32>,
    pub with_rain: bool,
    /// The maps where it can rain —see `scan::rain_reach`—: empty without
    /// `with_rain`.
    pub rain_maps: BTreeSet<i32>,
    /// The maps that carry the sandstorm's grains —see
    /// `scan::sandstorm_reach`—, or `None` if no page starts one.
    pub sand_maps: Option<BTreeSet<i32>>,
    /// The maps whose way of showing their panorama the project forces:
    /// `[maps] panorama_ways`, which can be missing. Every other map's is
    /// Wally's to decide: see `Way` in its `background::panorama`.
    pub panorama_ways: BTreeMap<i32, String>,
    pub maps_per_character: BTreeMap<(String, i32), usize>,
    pub search_dirs: Vec<PathBuf>,
    pub common_substitutions: Vec<(bool, i32, i32)>,
    /// The pictures that are part of each map: see [`crate::map_pictures`].
    pub map_pictures: crate::map_pictures::MapPictures,
    /// The colour-memory entries the message window takes: see
    /// [`crate::screens::window_colors`].
    pub window_colors: u32,
    /// The automatic common events copied into the maps: see
    /// [`crate::common_pages`].
    pub common_pages: crate::common_pages::CommonPages,
    /// Where the hero can arrive on each map: see [`crate::reach`].
    pub arrivals: crate::reach::Arrivals,
    /// The panoramas the pages that jump to each map ask for there: see
    /// [`crate::landed`].
    pub landed: BTreeMap<i32, Vec<wally::request::LandedPanorama>>,
    /// The maps that can show a box with no background over what they draw,
    /// and the boxes of those with a panorama: see
    /// [`crate::bare_messages`].
    pub texts: BTreeSet<i32>,
    pub bare: BTreeMap<i32, Vec<crate::bare_messages::Bare>>,
    /// Whether the window of one carries what BG2 shows beside its letters:
    /// `Text::of` in rm2k-snes-mapdata's `layer_text.rs`.
    pub beside_the_letters: bool,
    /// The pages that jump to each map, for what they show there: see
    /// [`crate::together`].
    pub visitors: crate::together::Visitors<'a>,
}

impl Cartridge<'_> {
    /// The commands of the test pages that run in `map_id`.
    fn case_commands(&self, map_id: i32) -> Vec<Command> {
        self.cases
            .iter()
            .filter(|(m, _)| *m == map_id)
            .flat_map(|(_, c)| c.iter().cloned())
            .collect()
    }
}

/// A map as it goes to the stage.
pub struct Prepared {
    pub map: GameMap,
    pub chipset_filename: String,
    pub passability: Vec<u8>,
    pub route_graphics: Vec<(String, i64)>,
    pub pictures: Option<ForMap>,
    /// The map's own pictures, without those of the common events copied
    /// into it, when those have some: what goes in if theirs do not fit.
    /// See [`crate::common_pages`].
    pub pictures_own: Option<Option<ForMap>>,
    /// The two with the ones its still pictures' rule leaves to the objects
    /// —see `as_objects` in [`crate::map_pictures`]—, when there are some:
    /// what goes in first, if the map loses nothing for it.
    pub pictures_tries: Vec<Option<ForMap>>,
    /// The opaque pictures that stay still over the map and go as objects,
    /// as Wally was asked about them: `still` in [`crate::map_pictures`].
    pub still: Vec<crate::map_pictures::OnMap>,
    /// The map's place titles alone —its pictures that go as bands of
    /// BG2—, when it has other pictures too: what goes in if all of them
    /// do not fit. See [`pictures::bands_alone`].
    pub pictures_title: Option<ForMap>,
    /// The map's place titles alone, whether or not it has other pictures:
    /// what borrows the cache's slots when the bank has no room for them.
    /// See [`pictures::lend`].
    pub pictures_lend: Option<ForMap>,
    pub big_pictures: Vec<Big>,
    /// The map's pictures with those of `big_pictures` that draw little
    /// enough to go over the map, when there are some: what goes in if the
    /// map loses nothing for them. See [`pictures::over_map`].
    /// With `pictures_tries`, two: with those too, and without them.
    pub pictures_over_map: Vec<Option<ForMap>>,
    /// The map's pictures taking turns in the bank, and its own alone so,
    /// when that saves something: what goes in if all at once do not. See
    /// [`pictures::in_turns`].
    pub pictures_turns: Vec<Option<ForMap>>,
    /// What the project leaves out of the map, as its loss says it: see
    /// `left_out_pictures` in [`Game`].
    pub pictures_left_out: Option<String>,
    /// The small pictures the map shows over a black screen, as big ones:
    /// what goes in the background layer if the sprites have no room for the
    /// map's pictures. See [`pictures::over_black`].
    pub big_over_black: Vec<Big>,
    /// What the build says of the big ones shown outside the screen, if
    /// some are: see [`pictures::lost_outside`].
    pub big_outside: Option<String>,
    /// The boxes with no background Wally was asked about, in its order:
    /// see [`crate::bare_messages`].
    pub bare: Vec<crate::bare_messages::Bare>,
    /// Whether the map can show one: [`Cartridge::texts`].
    pub texts: bool,
    /// The map's veil, if it has one: see [`pictures::veil_for_map`].
    pub veil: Option<pictures::Veil>,
    /// Whether the map has a panorama of its own: then Wally draws the
    /// veil only if that panorama goes hidden, and if not it is left out.
    /// See [`pictures::veil_fate`].
    pub own_panorama: bool,
    /// Whether a page that jumps to the map asks for a panorama there.
    pub panorama_landed: bool,
    pub request: wally::request::Asked,
}

/// A map [`prepare`]d on a thread of its own, but for whether it shows a
/// battle animation, which the conversion's [`Animations`] answers: see
/// [`prepare_all`].
pub struct Preparing(threads::Done<Result<Pending>>);

/// What [`prepare`] answers: all of it but the animations.
struct Pending {
    /// The battle animations its commands can show: see
    /// [`animations::shown_by`].
    animations: Vec<i32>,
    /// The rest, which can stop the conversion only after the animations
    /// were asked for.
    rest: Result<Prepared>,
}

impl Preparing {
    /// The map prepared, as [`prepare`] did it when it was one function on
    /// one thread: its lines said in the thread's log, and then the
    /// animations asked of `animations`. **Called in the order of the
    /// maps**: a call to the stage converts the animations no map before
    /// asked for, so the order says which call converts which, and that is
    /// a key of the cache.
    pub fn finish(self, game: &Game, animations: &mut Animations) -> Result<Prepared> {
        let pending = self.0.said()?;
        let shows = animations.map_shows_animation(game, &pending.animations)?;
        let mut prepared = pending.rest?;
        prepared.request.battle_animation = shows;
        Ok(prepared)
    }
}

/// Each map of `order` [`prepare`]d, in parallel and handed back in order,
/// to [`Preparing::finish`] one after another. What is dear in it are the
/// big pictures —`pictures::big_for_map`—, which do not depend on each
/// other: until 2026-12-04 the maps went one after another, and in Vampires
/// Dawn that was a minute on one core. A map that stops the conversion does
/// not stop the others being prepared: what they did is only not said.
pub fn prepare_all(c: &Cartridge, order: &[i32]) -> Vec<Preparing> {
    threads::each(order.len(), |k| prepare(c, order[k]))
        .into_iter()
        .map(Preparing)
        .collect()
}

/// What the log says of veil `v` drawn on map `map_id`: in BG2, or in BG3
/// if the project puts it over mode 1 —`[graphics] veil_over_mode1`—.
fn drawn_lines(map_id: i32, v: &pictures::Veil, over_mode1: bool) {
    outln!(
        "  map {map_id}: picture {} {} is its veil, drawn in {} at half over the map (RM2k: {} %)",
        v.number,
        crate::text::quoted(&v.name),
        if over_mode1 {
            "BG3 over mode 1, the layer above in BG2,"
        } else {
            "BG2"
        },
        100 - v.transparency
    );
    if v.wave {
        outln!(
            "  map {map_id}: WARNING, its veil {} goes still: RM2k waves it",
            crate::text::quoted(&v.name)
        );
    }
}

/// What the log and the degradations say of a veil left out on map `map_id`,
/// whose panorama takes its layer.
fn left_out_line(map_id: i32, v: &pictures::Veil) -> String {
    format!(
        "  map {map_id}: WARNING, picture {} {} is left out: RM2k shows it over the map at {} %, \
         and the map's own panorama takes the layer a veil would go in; the map and its panorama \
         are seen without it",
        v.number,
        crate::text::quoted(&v.name),
        100 - v.transparency
    )
}

/// The game's System, for the timer's digits: in the game's `System/`,
/// then in the game's folder itself, and then in the RTP's `System/`;
/// without regard to case, as RPG_RT finds it. The project's
/// `[graphics] system` comes before the database's, and if it is a picture
/// of its own —see `system_choice`— it is not looked for.
fn system_path(game: &Game) -> Result<PathBuf> {
    let name = game.system.as_ref().unwrap_or(&game.db.system_name);
    let own = PathBuf::from(name);
    if own.is_absolute() {
        return Ok(own);
    }
    let rtp: Vec<PathBuf> = game.rtp_dir.iter().cloned().collect();
    crate::resources::find(&[&game.game_dir], "System", name, &[".png", ".bmp"])
        .or_else(|| Some(game.game_dir.join(format!("{name}.png"))).filter(|p| p.exists()))
        .or_else(|| crate::resources::find(&rtp, "System", name, &[".png", ".bmp"]))
        .map(|p| rm2k_project::absolute(&p))
        .ok_or_else(|| {
            Stop::new(format!(
                "System {} is not in {}",
                crate::text::quoted(name),
                game.game_dir.display()
            ))
        })
}

fn prepare(c: &Cartridge, map_id: i32) -> Result<Pending> {
    let game = c.game;
    let mut map = game.map(map_id)?;
    let chipset = game.chipset(map.chipset_id)?;
    let chipset_filename = chipset.chipset_name.clone();
    let passability = rm2k_rules::chipset::passability_table(
        &chipset.passable_data_lower,
        &chipset.passable_data_upper,
    );
    let test_event = c.has_cases && map_id == c.order[c.start_index];
    if test_event {
        // The test page's event goes **first**: the ROM walks the events
        // from lowest to highest, and the test page has to run before the
        // game's. It has no pages: it only takes index 0 so that
        // everything that numbers events after reading the map numbers
        // the same. The stage puts its own.
        map.events.insert(
            0,
            Event {
                id: 0,
                x: 0,
                y: 0,
                pages: Vec::new(),
            },
        );
    }
    // And the one with the copies of the automatic common events, last:
    // see [`crate::common_pages`]. Wally does not know it, as it does not
    // know a page the compiler adds: it has no graphic and walks nowhere.
    let own_events = map.events.len();
    if let Some(event) = c.common_pages.event(game, &map) {
        map.events.push(event);
    }
    let case_commands = c.case_commands(map_id);
    separate_from_hero(game, &mut map, &c.leaders, &case_commands)?;

    // Who is going to walk and which graphics the routes change to: it
    // comes from the compiler's first call, which walked the bytecode.
    // **The order has to be the same as the real compilation's**, because
    // the bytecode carries the index.
    let scanned = c
        .scan
        .map(map_id)
        .ok_or_else(|| Stop::new(format!("map {map_id} is not in the answer")))?;
    let mut route_graphics = scanned.graphics.clone();
    // And the ones from `--test-graphic`, only in the maps where some case
    // runs, **after** the game's, which is the order the real compilation
    // numbers them in.
    if let Some(graphics) = &c.test_graphics {
        if c.test_maps.contains(&map_id) {
            for (charset, index) in graphics {
                let g = (charset.clone(), *index as i64);
                if !route_graphics.contains(&g) {
                    route_graphics.push(g);
                }
            }
        }
    }
    // The ones no route gives an event —the scan says which ones some
    // does, the test pages' too—: only the hero shows them, and Wally can
    // draw them in the leaders' palette, like a leader.
    let on_events = &scanned.graphics_on_events;
    let hero_graphics: Vec<(String, i32)> = route_graphics
        .iter()
        .filter(|g| !on_events.contains(g))
        .map(graphic)
        .collect();
    // Of those, the ones the hero himself can take: not a
    // `ChangeSpriteAssociation`'s on an actor who never leads.
    let hero_takes = route_graphics
        .iter()
        .filter(|g| !on_events.contains(g) && !c.others_dressed.contains(g))
        .map(graphic)
        .collect();
    // And the ones the test pages send walking, which don't come from the
    // map's pages: they have to be added by hand or the NPC would walk
    // with a single pose.
    let mut also_walk = BTreeSet::new();
    for cmd in &case_commands {
        if cmd.code == MOVE_EVENT && !cmd.parameters.is_empty() && cmd.parameters[0] != ROUTE_HERO {
            if let Some(target) = route_target(&map.events, cmd.parameters[0]) {
                if target > 0 {
                    also_walk.insert(target - 1);
                }
            }
        }
    }

    let timer = if c.timer_maps.contains(&map_id) {
        Some(system_path(game)?)
    } else {
        None
    };
    // The `ShowPicture` pictures this map's pages and test pages can show,
    // which the scan gathered.
    let mut keys = pictures::keys(&scanned.pictures);
    // The map's own come first, and then those only the copies of the
    // common events show, if the map carries them: the scan says how many
    // are its own. See [`crate::common_pages`].
    // And the ones of the pages that jump to the map, which it shows too: see
    // `Pictures::land` in the event compiler.
    let mut own_keys: Option<Vec<pictures::Key>> = scanned
        .pictures_own
        .filter(|&n| n < keys.len())
        .map(|n| keys[..n].to_vec());
    // And the ones its pages show only on another map, which are judged with
    // the rest, since a big one is the cartridge's, and are not cut for this
    // one's sprite bank.
    let away = pictures::keys(&scanned.pictures_away);
    keys.extend(away.iter().cloned());
    // The ones the project leaves out of the map: see `left_out_pictures` in
    // [`Game`].
    let pictures_left_out = game.left_out_pictures.get(&map_id).map(|names| {
        let theirs = |k: &pictures::Key| names.contains(&k.name.to_lowercase());
        let gone: BTreeSet<String> = keys
            .iter()
            .filter(|k| theirs(k))
            .map(|k| k.name.clone())
            .collect();
        keys.retain(|k| !theirs(k));
        if let Some(own) = own_keys.as_mut() {
            own.retain(|k| !theirs(k));
        }
        for name in names {
            if !gone.iter().any(|n| n.to_lowercase() == *name) {
                outln!(
                    "  map {map_id}: WARNING, `[graphics] left_out_pictures` names {name:?}, which \
                     it does not show"
                );
            }
        }
        let gone: Vec<String> = gone.into_iter().collect();
        format!(
            "  map {map_id}: the pictures {} aren't drawn here: the project leaves them out",
            crate::text::quoted(&gone.join(", "))
        )
    });
    // The ones that are part of a map are drawn into it, and their commands
    // are accepted without being done; but a drawing's part, which is
    // shown —see [`crate::map_pictures::Parts`]—: its name can be drawn in
    // under another number.
    let part = |k: &pictures::Key| c.map_pictures.part(map_id, k.number, &k.name);
    let scenes = |k: &pictures::Key| c.map_pictures.as_object(map_id, k.number, &k.name);
    let kept =
        |k: &pictures::Key| part(k).is_some() || scenes(k) || !c.map_pictures.done(map_id, &k.name);
    keys.retain(kept);
    if let Some(own) = own_keys.as_mut() {
        own.retain(kept);
    }
    // And the ones the map cannot have, which the rule leaves to the
    // objects —see [`crate::map_pictures`]—, go in only if the map loses
    // nothing for them: with everything, and then with the map's own alone.
    // The rest of what is asked goes without them.
    let mut tries: Vec<Vec<pictures::Key>> = Vec::new();
    if keys.iter().any(|k| part(k).is_none() && scenes(k)) {
        tries.push(keys.clone());
        tries.extend(own_keys.clone());
        for rest in std::iter::once(&mut keys).chain(&mut own_keys) {
            rest.retain(|k| part(k).is_some() || !scenes(k));
        }
    }
    // The veil is neither a small picture nor a big one: Wally draws it as
    // the map's panorama. See [`pictures::veil_for_map`]. On a map with a
    // panorama of its own, only if that one goes hidden, which only Wally
    // knows: whether it is drawn or left out is said after, by
    // [`pictures::veil_fate`] in [`map_info`]. Either way it is no picture
    // of the map's.
    // Nor on a map whose panorama a page that jumps to it swaps, as one its
    // own pages do.
    let swapped_on_arrival = c.landed.contains_key(&map_id);
    // Nor a picture that is black over the screen, which darkens the map and
    // takes no layer: see [`pictures::blacks_over_the_screen`].
    let blacks = pictures::blacks_on_map(game, &map)?;
    let mut veil = if swapped_on_arrival {
        None
    } else {
        pictures::veil_for_map(&game.game_dir, &map)?
    };
    let own_panorama = game.has_panorama(map_id)?;
    if own_panorama {
        if let Some(v) = veil.as_mut() {
            pictures::veil_window(v);
        }
    }
    if let Some(v) = &veil {
        keys.retain(|k| k.number != v.number);
        if own_panorama {
            for own in own_keys.iter_mut().chain(&mut tries) {
                own.retain(|k| k.number != v.number);
            }
        } else {
            drawn_lines(map_id, v, game.veil_over_mode1.contains(&map_id));
        }
    }
    let every_key = |keys: &mut Vec<pictures::Key>,
                     own: &mut Option<Vec<pictures::Key>>,
                     tries: &mut Vec<Vec<pictures::Key>>,
                     what: &dyn Fn(&mut pictures::Key)| {
        let theirs = own.iter_mut().chain(tries).flatten();
        keys.iter_mut().chain(theirs).for_each(what);
    };
    // And the parts show only what is their own, from the file the rule
    // wrote, with the map.
    every_key(&mut keys, &mut own_keys, &mut tries, &|k| {
        if let Some(path) = part(k) {
            k.path = Some(path.display().to_string());
            k.with_map = true;
        }
        if c.map_pictures.object_on_map(map_id, k.number, &k.name) {
            k.with_map = true;
        }
    });
    // And the ones under a lower number than one the map draws opaque,
    // which RM2k shows under it: see `behind_map` in
    // [`pictures::for_map`].
    let raised: Vec<i64> = c
        .map_pictures
        .of(map_id)
        .iter()
        .filter(|p| p.transparency <= 0)
        .map(|p| i64::from(p.number))
        .collect();
    every_key(&mut keys, &mut own_keys, &mut tries, &|k| {
        if raised.iter().any(|&n| n > i64::from(k.number)) {
            k.behind_map = true;
        }
    });
    // And the ones with the screen that RM2k shows where its map is, which
    // go with the map: see [`pictures::screen_on_map`].
    let on_map = pictures::screen_on_map(&map);
    every_key(&mut keys, &mut own_keys, &mut tries, &|k| {
        if pictures::screen_on_map_in(k, &on_map) {
            k.screen_on_map = true;
        }
    });
    // And the ones RM2k may draw over its room though they say the
    // screen, which the converter only points out: see
    // [`pictures::over_the_room`].
    let black = pictures::over_black(&map);
    let mut over_room = std::collections::BTreeSet::new();
    for k in keys
        .iter()
        .chain(own_keys.iter().flatten())
        .chain(tries.iter().flatten())
    {
        if !pictures::shown_in(k, &black)
            && pictures::over_the_room(&game.game_dir, &map, k, &game.cropped)?
        {
            over_room.insert((k.number, k.name.to_lowercase()));
        }
    }
    if !over_room.is_empty() {
        let file = ditto::dump::Dump::open(&game.dump)?.map_path(map_id as u32);
        for line in pictures::where_shown(&file, &map.events[..own_events], &over_room)? {
            outln!("  NOTE, map {map_id}: {line}");
        }
    }
    // And the numbers the map tones, which do not share a palette.
    let tinted = &scanned.tinted;
    // And the ones it draws half transparent, which no character's palette
    // takes: see `lend_of` in [`pictures`].
    let translucent = &scanned.translucent;
    let whose = format!("map {map_id}");
    // Which can go as a band of BG2, if they are too wide for the objects:
    // none on a map whose BG2 may be something else than the layer above
    // —a panorama of its own, a veil, a painting—. See
    // [`pictures::Bands`]. And only in a game whose window leaves palette 0
    // whole, which a band falls back on: whether the map leaves a palette
    // free is known only once Wally has its colours, after the pictures are
    // cut, and with no fallback the conversion would stop —The Book of
    // Three's credits did— instead of keeping them as objects.
    let window_whole = rm2k_snes_mapdata::cgram::cgram_reserved(c.window_colors) == 16;
    let bands =
        (window_whole && !own_panorama && veil.is_none() && !game.painted_events.on(map_id)).then(
            || {
                pictures::Bands::scan(
                    map.events
                        .iter()
                        .flat_map(|e| e.pages.iter().map(|p| p.commands.as_slice()))
                        .chain(
                            c.cases
                                .iter()
                                .filter(|(m, _)| *m == map_id)
                                .map(|(_, cmds)| cmds.as_slice()),
                        ),
                )
            },
        );
    let shown_here = |k: &pictures::Key| !away.iter().any(|a| a.key == k.key);
    let every = keys;
    let keys: Vec<pictures::Key> = every.iter().filter(|k| shown_here(k)).cloned().collect();
    for tried in &mut tries {
        tried.retain(shown_here);
    }
    let pictures = pictures::for_map(
        &game.game_dir,
        &keys,
        tinted,
        translucent,
        &whose,
        &game.cropped,
        bands.as_ref(),
    )?;
    let cut = |keys: &Vec<pictures::Key>| {
        pictures::for_map(
            &game.game_dir,
            keys,
            tinted,
            translucent,
            &whose,
            &game.cropped,
            bands.as_ref(),
        )
    };
    // If those are big, or missing, there is nothing to choose.
    let pictures_own = (own_keys.as_ref())
        .filter(|_| pictures.is_some())
        .map(cut)
        .transpose()?;
    // And its place titles alone, when it has some beside other pictures:
    // what goes in if all of them do not fit. See `picture_title` in Wally.
    // The map's own ones, if the common events' or an arriving page's go with
    // them: those go in only if they all do.
    let (alone, alone_keys) = match (&pictures_own, &own_keys) {
        (Some(own), Some(keys)) => (own, keys),
        _ => (&pictures, &keys),
    };
    let pictures_title = match alone {
        Some(all) => pictures::bands_alone(
            &game.game_dir,
            alone_keys,
            tinted,
            translucent,
            &whose,
            &game.cropped,
            bands.as_ref(),
            all,
        )?,
        _ => None,
    };
    let pictures_lend = match alone {
        Some(all) if all.images.iter().all(|i| i.band.is_some()) => Some(all.clone()),
        _ => pictures_title.clone(),
    };
    let pictures_tries: Vec<Option<ForMap>> = tries.iter().map(cut).collect::<Result<_>>()?;
    let singles = c
        .maps_per_character
        .iter()
        .filter(|(_, n)| **n == 1)
        .map(|(key, _)| key.clone())
        .collect();
    let zooms = &scanned.zooms;
    // On a map of one screen, the ones shown still over its panorama go
    // with it under them: see [`pictures::still_over`].
    let panorama = game.screen_panorama(map_id)?;
    let still = if swapped_on_arrival {
        BTreeSet::new()
    } else {
        pictures::still_over(&map)
    };
    // Over 100 %, a big one only over black: see
    // [`pictures::big_anywhere`].
    let black = pictures::over_black(&map);
    let anywhere: Vec<pictures::Key> = every
        .iter()
        .filter(|k| pictures::big_anywhere(k) || pictures::shown_in(k, &black))
        .cloned()
        .collect();
    let mut big_pictures = pictures::big_for_map(
        &game.game_dir,
        &anywhere,
        zooms,
        &scanned.slides,
        &scanned.rises,
        &format!("map {map_id}"),
        &game.cropped,
        &|_| false,
        panorama.as_deref().map(|p| (p, &still)),
        &pictures::holes_in_the_black(&game.game_dir, &map)?,
        &blacks,
    )?;
    // And the small ones the map shows over a black screen, in the
    // background layer too: what goes in if the sprites have no room for
    // the map's pictures. See [`pictures::over_black`].
    let big_over_black = if black.is_empty() {
        Vec::new()
    } else {
        let already: Vec<&pictures::Key> = big_pictures.iter().map(|b| &b.key).collect();
        let small: Vec<pictures::Key> = every
            .iter()
            .filter(|k| pictures::shown_in(k, &black) && !already.contains(k))
            .cloned()
            .collect();
        pictures::big_for_map(
            &game.game_dir,
            &small,
            zooms,
            &scanned.slides,
            &scanned.rises,
            &format!("map {map_id}"),
            &game.cropped,
            &|_| true,
            None,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )?
    };
    // Those of them it shows on another map do not wait for what this one's
    // sprites have room for.
    let (big_over_black, theirs): (Vec<_>, Vec<_>) =
        (big_over_black.into_iter()).partition(|b| shown_here(&b.key));
    big_pictures.extend(theirs);
    let big_outside =
        pictures::lost_outside(&big_pictures, &scanned.slides, &format!("map {map_id}"));
    // And the ones that would hide the map and could go over it, with the
    // rest: what goes in if the map loses nothing for them. Only the map's
    // own: what a common event shows its picture over is not known. Nor on a
    // map that is converted once more for each ChipSet it swaps in, where
    // each conversion would choose on its own. See [`pictures::over_map`].
    let own = own_keys.as_ref().unwrap_or(&keys);
    let swaps_drawing = crate::variants::asked(game, &map)
        .iter()
        .any(|&c| !crate::variants::draws_alike(game, map.chipset_id, c));
    let over_map = if crate::variants::asked(game, &map).is_empty() {
        pictures::over_map(
            &game.game_dir,
            own,
            &game.cropped,
            &(&black | &pictures::over_a_black_picture(&game.game_dir, &map)?),
            panorama.is_some().then_some(&still),
        )?
    } else {
        Vec::new()
    };
    // With the still ones the rule leaves to the objects too, if there are
    // some, and then without them: see `picture_over_map` in Wally.
    let mut pictures_over_map = Vec::new();
    if !over_map.is_empty() {
        for set in tries.first().into_iter().chain([&keys]) {
            let mut all = set.clone();
            for k in &mut all {
                k.over_map = over_map.iter().any(|o| o.key == k.key);
            }
            pictures_over_map.push(pictures::for_map_over(
                &game.game_dir,
                &all,
                tinted,
                translucent,
                &whose,
                &game.cropped,
                bands.as_ref(),
            )?);
        }
    }
    // And its pictures taking turns in the bank, the ones never up together:
    // see [`pictures::in_turns`]. Not if one can be up with a big one, which
    // stops the uploads while it is up —`vram_drain` does not run under it—,
    // nor if all of them can go over black in the background layer, where
    // each is whole. Without the ones the still pictures' rule leaves to
    // the objects, which are tried on their own.
    let shown = |k: &pictures::Key| (k.number, k.name.to_lowercase());
    let here_big = || big_pictures.iter().filter(|b| shown_here(&b.key));
    let under_a_big = |all: &ForMap, together: &Together| {
        (all.table.iter())
            .any(|p| (here_big()).any(|b| together.are(&shown(&p.key), &shown(&b.key))))
    };
    let turns = |all: &Option<ForMap>, keys: &[pictures::Key], together: &Together| match all {
        Some(all) if under_a_big(all, together) => Ok(None),
        Some(all) => pictures::in_turns(
            &game.game_dir,
            keys,
            tinted,
            translucent,
            &whose,
            &game.cropped,
            all,
            together,
        ),
        None => Ok(None),
    };
    let over_black_all = |f: &ForMap| {
        (f.table.iter()).all(|p| big_over_black.iter().any(|b| b.key.key == p.key.key))
    };
    let mut pictures_turns = Vec::new();
    if pictures
        .as_ref()
        .is_some_and(|f| f.images.len() > 1 && !over_black_all(f))
    {
        let cases: Vec<&[Command]> = (c.cases.iter())
            .filter(|(m, _)| *m == map_id)
            .map(|(_, cmds)| cmds.as_slice())
            .collect();
        let together = crate::together::of_map(&map, &game.db.common_events, &cases, &c.visitors);
        pictures_turns.push(turns(&pictures, &keys, &together)?);
        if let (Some(own), Some(all)) = (&own_keys, &pictures_own) {
            pictures_turns.push(turns(all, own, &together)?);
        }
        if pictures_turns.iter().all(Option::is_none) {
            pictures_turns.clear();
        }
    }
    let animations = animations::shown_by(map.all_commands(), &case_commands);
    // What is left can stop the conversion too, but only after the
    // animations were asked for, as it did when this was one function: see
    // `Pending`.
    let rest = (|| -> Result<Prepared> {
        let mut triples = Vec::new();
        let mut lists: Vec<&Command> = map.all_commands().collect();
        for (m, cmds) in &c.cases {
            if *m == map_id {
                lists.extend(cmds.iter());
            }
        }
        substitution_triples(lists, &mut triples);
        // A map whose still pieces are painted into it is one picture, and goes
        // painted even if the project does not ask it of the others; and what
        // the test pages name stays an object.
        let painting = game.painted_events.on(map_id);
        // A veil's map whose project asks for its veil over mode 1: see
        // `UnderTheVeil` in Wally.
        let veil_over_mode1 = game.veil_over_mode1.contains(&map_id);
        let commands = || {
            case_commands
                .iter()
                .map(|c| (c.code, c.parameters.clone()))
                .collect::<Vec<_>>()
        };
        // Where characters can be, with what the map does not say: Wally draws
        // below the tiles above the hero that none can ever cover. Only when
        // the project asks, as the painted maps. And where the still events go
        // into the background, for those drawn past their cells, without the
        // lowering if the project does not ask for it; and the pieces painted,
        // for what goes in front of the hero.
        // And for the boxes whose letters its panorama may be behind.
        let texts: Vec<wally::request::TextBox> = c
            .bare
            .get(&map_id)
            .into_iter()
            .flatten()
            .map(|b| b.asked(c.beside_the_letters))
            .collect();
        // Also for the ones the build only suggests to draw there. Not the test
        // pages' commands below, which choose palettes too: the map would not
        // be drawn as without the suggestion.
        let suggesting = game.posed_undecided && map.scroll_type == 0;
        let reach = game.unreachable_above_below
            || game.posed.on(map_id)
            || suggesting
            || painting
            || !texts.is_empty();
        let without_layer = || {
            vram::LAYOUTS
                .iter()
                .filter(|l| l.panorama.is_none() && l.name != vram::LAYOUT_GROUND4.name)
        };
        let still = c
            .map_pictures
            .still
            .get(&map_id)
            .cloned()
            .unwrap_or_default();
        // The inn's gold window takes a sprite palette of its own: from the
        // compiler's first call, as the routes' graphics. The emission checks
        // it got one, with the pages of the real compilation.
        let gold_window = scanned
            .compiled
            .iter()
            .map(|(_, _, code)| crate::bytecode::opens_gold_window(&code.0))
            .collect::<Result<Vec<bool>>>()?
            .contains(&true);
        // A shadow's table takes the gold window's rows in RAM, `GOLD_BUF`,
        // and so does what is beside a message's frame: see shadow.s in the
        // runtime.
        let shadow = pictures
            .as_ref()
            .is_some_and(|p| p.images.iter().any(|i| i.shadow.is_some()));
        if shadow {
            let framed = !crate::systems::frames_up(game, &[&map], &case_commands).is_empty();
            if let Some(why) = against_a_shadow(map_id, gold_window, framed) {
                return Err(Stop::new(why));
            }
        }
        let request = wally::request::Asked {
            map: map_id,
            dropped_events: game
                .dropped
                .get(&map_id)
                .map(|ids| (map_id, ids.clone()))
                .into_iter()
                .collect(),
            // The still walls left out, which Wally closes in the passability.
            walls: game
                .walls
                .get(&map_id)
                .map(|cells| {
                    (
                        map_id,
                        cells
                            .iter()
                            .map(|&(x, y)| (x as usize, y as usize))
                            .collect(),
                    )
                })
                .into_iter()
                .collect(),
            names: compiler::names([&map])
                .into_iter()
                .map(|(_, e, p, n)| (e, p, n))
                .chain(game.dropped_names(map_id)?)
                .collect(),
            test_event,
            leaders: c.leaders.clone(),
            pages: scanned
                .pages
                .iter()
                .map(scanned_page)
                .chain(page_from_elsewhere(&scanned.routes_landed))
                .collect(),
            route_graphics: route_graphics.iter().map(graphic).collect(),
            hero_graphics,
            hero_takes,
            also_walk,
            // What the test pages name, so a decorative event is never one a
            // test moves: only when the project asks for them.
            decorative: game.decorative.on(map_id),
            // And the still events that change pose, into the background: not
            // on a map that loops, whose cells the console builds elsewhere —see
            // `wrap.s`—.
            posed_stills: game.posed.on(map_id) && map.scroll_type == 0,
            posed_over_panoramas: game.posed_over_panoramas.on(map_id),
            posed_undecided: game.posed_undecided && map.scroll_type == 0,
            posed_over_panoramas_undecided: game.posed_over_panoramas_undecided
                && map.scroll_type == 0,
            swaps_drawing,
            baked_events_nudge: game.nudge,
            test_commands: if game.decorative.on(map_id) || game.posed.on(map_id) || painting {
                commands()
            } else {
                Vec::new()
            },
            timer,
            timer_min_colors: game.timer_min_colors,
            map_pictures: c.map_pictures.asked(map_id),
            still_pictures: still.iter().map(|p| p.asked()).collect(),
            fallback_pictures: c
                .map_pictures
                .fallback
                .get(&map_id)
                .into_iter()
                .flatten()
                .map(|p| p.asked())
                .collect(),
            rain: c.with_rain,
            rain_falls: c.rain_maps.contains(&map_id),
            sand: c.sand_maps.as_ref().map(|m| m.contains(&map_id)),
            picture: pictures.as_ref().map(ForMap::asked),
            // Asked of the animations after, in order: see `Preparing::finish`.
            battle_animation: false,
            gold_window,
            singles,
            palette_weight: palette_weights(c.settings)?,
            dither: std::env::var("DITHER_PATTERN").unwrap_or_else(|_| "five_of_eight".to_string()),
            // The `TileSubstitution`s that can run here, whose blocks the stage
            // builds before any page compiles, and the common events', which it
            // only translates.
            substitutions: triples,
            common_substitutions: c.common_substitutions.clone(),
            // The VRAM layouts a map can get, and the ones for a map that shows
            // its panorama, which Wally decides.
            layouts: without_layer()
                .map(|l| {
                    (
                        l.tiles.count as usize,
                        l.sprites.count as usize,
                        l.above.count as usize,
                    )
                })
                .collect(),
            // And the ones for a map whose shades go in BG3 —the translucent
            // decorations above the hero—: none on a map that loops or swaps
            // ChipSets, which the runtime cannot stream them on —see
            // `shade_table` in rm2k-snes-mapdata—, and there Wally does not
            // draw them.
            shade_layouts: if map.scroll_type == 0 && crate::variants::asked(game, &map).is_empty()
            {
                vram::shade_layouts()
                    .filter_map(|l| {
                        Some(wally::request::ShadeLayout {
                            background: l.tiles.count as usize,
                            sprites: l.sprites.count as usize,
                            above: l.above.count as usize,
                            shade: l.shade?.tiles.count as usize,
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            },
            // And the ones for its ground at 4 bits, if it does not fit at 8:
            // none on a map that swaps in a ChipSet that draws, whose drawings
            // have to go at one depth and are each converted alone —see
            // `variants::refused`—. One that draws the same brings only what it
            // lets through.
            four_bit_layouts: if !swaps_drawing {
                vram::plain_layouts(true)
                    .map(|l| {
                        (
                            l.tiles.count as usize,
                            l.sprites.count as usize,
                            l.above.count as usize,
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            },
            four_bits_asked: game.four_bit_ground.contains(&map_id),
            panorama: Some(wally::request::Panorama {
                // A map whose veil goes over mode 1 is sent the layouts for
                // it instead of mode 1's; any other, none of those —see
                // `vram::panorama_layouts`—.
                layouts: vram::LAYOUTS
                    .iter()
                    .filter(|l| {
                        let mode1 = l.panorama.is_some_and(|p| p.mode == 1);
                        vram::veil_over_mode1(l) == (mode1 && veil_over_mode1)
                    })
                    .filter_map(|l| {
                        let p = l.panorama?;
                        let count = |n: u32| n as usize;
                        Some((
                            p.mode,
                            count(l.tiles.count),
                            count(l.sprites.count),
                            count(l.above.count),
                            count(p.count()),
                        ))
                    })
                    .collect(),
                baked_tiles: without_layer()
                    .map(|l| l.tiles.count as usize)
                    .max()
                    .unwrap_or(0),
                way: c.panorama_ways.get(&map_id).map(|w| way(w)).transpose()?,
                // Only when the project asks: a request without the key is the
                // one a game always got.
                painted: game.painted_maps || painting,
                veil: veil.as_ref().map(pictures::Veil::asked),
                // The region the layout of a veil over a panorama shares between
                // the map and the veil in BG3, in 2-bit tiles: see `Way::Veiled`
                // in Wally. Only with a veil.
                veil_tiles: if veil.is_some() {
                    vram::LAYOUTS
                        .iter()
                        .filter_map(|l| l.veil)
                        .map(|v| v.shared.count as usize)
                        .max()
                        .unwrap_or(0)
                } else {
                    0
                },
                under_the_veil: if veil_over_mode1 {
                    wally::request::UnderTheVeil::Mode1
                } else {
                    wally::request::UnderTheVeil::Flattened
                },
                veil_dither: if veil.is_some() {
                    game.veil_dither
                } else {
                    wally::request::VeilDither::Off
                },
                panorama_dither: game.panorama_dither,
                landed: c.landed.get(&map_id).cloned().unwrap_or_default(),
                texts,
            }),
            // Where the background starts: after the backdrop and the window.
            window_colors: c.window_colors as usize,
            painted_events: painting,
            reach: reach.then(|| c.arrivals.reach(map_id, &commands())),
            reach_lowers: reach.then_some(game.unreachable_above_below),
            boots_here: reach.then_some(map_id == c.order[c.start_index]),
            // Only on a map whose copies of common events show pictures of their
            // own: see `picture_own` in Wally.
            picture_own: pictures_own
                .as_ref()
                .map(|own| own.as_ref().map(ForMap::asked)),
            picture_tries: pictures_tries.iter().flatten().map(ForMap::asked).collect(),
            picture_title: pictures_title.as_ref().map(ForMap::asked),
            picture_over_map: (pictures_over_map.iter().flatten())
                .map(ForMap::asked)
                .collect(),
            picture_turns: (pictures_turns.iter())
                .map(|f| f.as_ref().map(ForMap::asked))
                .collect(),
            chipsets: BTreeMap::new(),
            // Only a map with pictures can take the palettes from them.
            common_sets: if pictures.is_some() || pictures_over_map.iter().any(Option::is_some) {
                c.common_sets.clone()
            } else {
                Vec::new()
            },
            // Past the inn's gold window, on a map that opens one.
            hud: (c.hud.filter(|_| c.hud_maps.contains(&map_id))).map(|(tiles, palettes)| {
                (tiles + if gold_window { GOLD_PAST } else { 0 }, palettes)
            }),
        };
        Ok(Prepared {
            map,
            chipset_filename,
            passability,
            route_graphics,
            pictures,
            pictures_own,
            pictures_tries,
            still,
            pictures_title,
            pictures_lend,
            big_pictures,
            pictures_over_map,
            pictures_turns,
            pictures_left_out,
            big_over_black,
            big_outside,
            bare: c.bare.get(&map_id).cloned().unwrap_or_default(),
            texts: c.texts.contains(&map_id),
            veil,
            own_panorama,
            panorama_landed: swapped_on_arrival,
            request,
        })
    })();
    Ok(Pending { animations, rest })
}

/// Why a map with a shadow is refused: the runtime keeps the shadow's lines
/// in the rows it composes these two in, `GOLD_BUF`, and no game has asked for
/// both on one map, which is what other rows would be spent on.
fn against_a_shadow(map_id: i32, gold_window: bool, framed: bool) -> Option<String> {
    let (what, or) = if gold_window {
        ("the inn's gold window", "")
    } else if framed {
        (
            "what is beside a message's frame",
            ", or the frame's in `[graphics] not_message_frames`",
        )
    } else {
        return None;
    };
    Some(format!(
        "map {map_id}: a shadow and {what} take the same RAM, and a map does not get both: \
         leave its picture out of `[graphics] shadow_pictures`{or}"
    ))
}

/// A route graphic as Wally's request carries it.
fn graphic((charset, index): &(String, i64)) -> (String, i32) {
    (charset.clone(), *index as i32)
}

/// The tiles an inn's gold window takes past the bank, its arrow's included.
const GOLD_PAST: usize =
    rm2k_snes_mapdata::record::ARROW_OBJ_TILES + rm2k_snes_mapdata::record::GOLD_OBJ_TILES;

/// What Wally reads of a page the scan answered.
fn scanned_page(p: &Page) -> wally::moves::ScannedPage {
    wally::moves::ScannedPage {
        event: p.event,
        page: p.page,
        trigger: p.trigger,
        compiles: p.code.is_some(),
        route_targets: p.route_targets.clone(),
        route_graphics: p.route_graphics.iter().map(|&[e, g]| (e, g)).collect(),
        route_turns: p.route_turns.clone(),
        route_poses: p.route_poses.clone(),
        own_route: p.own_route.is_some(),
        own_poses: p.own_route.as_ref().map_or(0, own_poses),
        own_graphics: p.own_route.as_ref().map_or_else(Vec::new, own_graphics),
        turns: p.turns,
    }
}

/// And of what other maps' pages send this one's events after jumping here:
/// one more page, of no event of it. None if nothing does.
fn page_from_elsewhere(landed: &[Landed]) -> Option<wally::moves::ScannedPage> {
    if landed.is_empty() {
        return None;
    }
    let graphics = |l: &Landed| {
        let event = l.event;
        l.graphics.clone().into_iter().map(move |g| (event, g))
    };
    Some(wally::moves::ScannedPage {
        event: wally::moves::ScannedPage::ELSEWHERE,
        compiles: true,
        route_targets: landed.iter().map(|l| l.event).collect(),
        route_graphics: landed.iter().flat_map(graphics).collect(),
        route_turns: landed
            .iter()
            .filter(|l| l.only_turns)
            .map(|l| l.event)
            .collect(),
        route_poses: landed.iter().map(|l| (l.event, l.poses)).collect(),
        ..Default::default()
    })
}

/// What a page's own route can make its event show. Its commands carry the
/// switches' operands in between, as a compiled path does.
fn own_poses(own: &OwnRoute) -> u16 {
    let path: Vec<u8> = own.commands.iter().map(|&c| c as u8).collect();
    let commands = route::path_commands(&path).map(|(command, _)| command);
    route::poses(commands)
}

/// The graphics a page's own route gives its event, by index in the map's
/// table.
fn own_graphics(own: &OwnRoute) -> Vec<usize> {
    let path: Vec<u8> = own.commands.iter().map(|&c| c as u8).collect();
    let mut out: Vec<usize> = route::path_commands(&path)
        .filter(|(command, _)| *command == ROUTE_CHANGE_GRAPHIC)
        .filter_map(|(_, operands)| operands.first().map(|&k| k as usize))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// `[graphics] palette_weight`: how much each CharSet weighs when Wally
/// splits the object palettes, by name.
fn palette_weights(settings: &Settings) -> Result<BTreeMap<String, i64>> {
    let table = settings.table_or_empty(&["graphics", "palette_weight"])?;
    let Value::Object(table) = table else {
        return Ok(BTreeMap::new());
    };
    table
        .iter()
        .map(|(name, weight)| {
            let weight = weight.as_i64().ok_or_else(|| {
                Stop::new(format!(
                    "`graphics.palette_weight.{name}` of the project file is {weight}, not a whole number"
                ))
            })?;
            Ok((name.clone(), weight))
        })
        .collect()
}

/// A way of showing a panorama the project forces, by its name.
fn way(name: &str) -> Result<wally::background::panorama::Way> {
    wally::background::panorama::Way::from_name(name).ok_or_else(|| {
        Stop::new(format!(
            "`maps.panorama_ways` names {}, which is no way of showing a panorama",
            crate::text::quoted(name)
        ))
    })
}

/// Runs the stage on each `(map, request)` —every prepared map's, and the
/// ones of its ChipSet variants, see `variants.rs`—, in parallel, and hands
/// back what each wrote, in order.
///
/// `took` gets each request's wall time and whether the cache answered it,
/// in the same order: what the build says of Wally's dearest maps.
pub fn run_requests(
    c: &Cartridge,
    prepared: &[(i32, &wally::request::Asked)],
    took: &mut Vec<(std::time::Duration, bool)>,
) -> Result<Vec<BTreeMap<String, Vec<u8>>>> {
    let search_dirs: Vec<PathBuf> = c.search_dirs.iter().map(rm2k_project::absolute).collect();
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(prepared.len())
        .max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<std::sync::Mutex<Option<Result<BTreeMap<String, Vec<u8>>>>>> = prepared
        .iter()
        .map(|_| std::sync::Mutex::new(None))
        .collect();
    let timed: Vec<std::sync::Mutex<(std::time::Duration, bool)>> = prepared
        .iter()
        .map(|_| std::sync::Mutex::default())
        .collect();
    // Each worker converts for this conversion: its cache, and its log.
    let carried = stage::carried();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                carried.within(|| loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= prepared.len() {
                        break;
                    }
                    let request = prepared[k].1;
                    let started = std::time::Instant::now();
                    let done = stages::wally_map(&c.game.dump, &search_dirs, request)
                        .map_err(|e| e.in_map(prepared[k].0));
                    *timed[k].lock().unwrap() = (started.elapsed(), stage::last_cached());
                    *results[k].lock().unwrap() = Some(done);
                })
            });
        }
    });
    took.extend(timed.into_iter().map(|t| t.into_inner().unwrap()));
    every_map_that_stops(
        results
            .into_iter()
            .map(|r| r.into_inner().unwrap().unwrap())
            .collect(),
    )
}

/// The answers, or a stop that names **every** map that stopped, each in a
/// line of its own and the first as the stop's first line: all of them were
/// converted, so saying only the first left a game with many such maps a
/// build per map to find them —Unterwegs in Düsterburg's, at five minutes
/// a build—. The ones that went through are already in the cache.
pub fn every_map_that_stops<T>(results: Vec<Result<T>>) -> Result<Vec<T>> {
    let mut answers = Vec::new();
    let mut stops: Vec<String> = Vec::new();
    for r in results {
        match r {
            Ok(a) => answers.push(a),
            // A map's ChipSet variants are requests of their own, and stop
            // with the map's own words: said once.
            Err(e) if stops.contains(&e.message) => {}
            Err(e) => stops.push(e.message),
        }
    }
    match stops.len() {
        0 => Ok(answers),
        1 => Err(Stop::new(stops.remove(0))),
        n => Err(Stop::new(format!(
            "{}\n{n} maps stop in all; the others:\n{}",
            stops[0],
            stops[1..].join("\n")
        ))),
    }
}

/// A page as the converter keeps it: the compiler's record, with what it
/// draws, and what the second round puts in.
#[derive(Debug, Clone)]
pub struct PageRecord {
    pub event: i64,
    pub page: i64,
    pub trigger: i64,
    pub switch_a: i32,
    pub switch_b: i32,
    pub actor: i32,
    pub variable: Option<(i64, i64, i64)>,
    pub item: i32,
    pub layer: i32,
    pub frequency: i32,
    pub speed: i32,
    pub code: Vec<u8>,
    /// What the map carries in place of `code`, where that is one of the
    /// cartridge's shared bodies: the call to it. `code` is still what the
    /// page runs, for whoever looks at that. See [`crate::shared_copies`].
    pub call: Option<Vec<u8>>,
    pub has_code: bool,
    pub own_route: Option<OwnRoute>,
    pub graphic: Option<Graphic>,
    pub tile_pass: Option<i64>,
    pub turns: bool,
    pub fixed_direction: bool,
    /// `AnimType_fixed_graphic`: it shows its page's column always, even
    /// when a move route turns it or walks it. See `animate_ev_route`.
    pub fixed_graphic: bool,
    /// Whether it animates standing: `animation_type` 1 and 3.
    pub steps: bool,
    /// Whether the page is translucent: an event's transparency starts at 3
    /// on it, and a route's 40 and 41 count from there. See
    /// `ev_transparency` in runtime/far_npcs.s.
    pub translucent: bool,
    /// A test page: it does not come from the game.
    pub test: bool,
    /// A parallel page that runs only when what it reads changes: see
    /// `pure_page` in the events compiler.
    pub pure: bool,
    pub offset: usize,
    pub route_offset: usize,
    pub draws: Option<request::Draws>,
}

/// A converted map, as the rest of the conversion reads it.
pub struct MapInfo {
    pub id: i32,
    /// The events Wally painted into the background: they are no events,
    /// so they have no page in the table. Their indices, not their ids.
    pub decorative: BTreeSet<i64>,
    /// The decorations painted below the hero and kept as events, masks
    /// behind BG1, by index: their rows go at object priority 0.
    pub masks: BTreeSet<i64>,
    /// The events the RAM's trim left out that Wally painted into the map,
    /// by RM2k id: they lose nothing. See [`crate::trim::Loss::Painted`].
    pub painted_trimmed: BTreeSet<i64>,
    pub name: String,
    pub map: GameMap,
    pub route_graphics: Vec<(String, i64)>,
    pub tile_data: Vec<u8>,
    pub cgram: Vec<u8>,
    /// The background's tilemap, columns by rows.
    pub tilemap: (usize, usize),
    pub above_tiles: Vec<u8>,
    pub above_cgram: Vec<u8>,
    pub above_first: i64,
    pub above_png: Vec<u8>,
    /// The background's depth: 8, or 4 in a map whose panorama goes in
    /// mode 1.
    pub bpp: i64,
    /// The panorama, as Wally answered it, if the map shows it; and its
    /// tiles, then each of its other images', then its veil's in BG3 if it
    /// has one, as Wally wrote them.
    pub panorama: Option<answer::Panorama>,
    pub panorama_tiles: Vec<Vec<u8>>,
    /// Each background picture Adeleine decided, by name.
    pub pictures_bg: Vec<(String, Vec<u8>)>,
    pub runs: Vec<request::Run>,
    /// What its layers and its panorama lost, for the patches.
    pub patches: rm2k_snes_patches::MapDecision,
    /// How it shows its panorama, Wally's name for it, if it has one.
    pub panorama_way: Option<String>,
    /// Whether no panorama of the map is ever seen: a `ChangePBG` there
    /// that keeps the picture loses nothing. See `unseen` in Wally.
    pub panorama_unseen: bool,
    /// Whether a page that jumps to the map asks for a panorama there: see
    /// [`crate::landed`].
    pub panorama_landed: bool,
    pub start: (i64, i64),
    pub cells: Vec<u8>,
    pub blocks: Vec<u8>,
    pub block_pass: Vec<u8>,
    pub block_terrain: Vec<u8>,
    /// On a map with shades, each block's BG3 cells numbered for its
    /// layout, and their tiles: see `Shade` in rm2k-snes-mapdata. Empty and
    /// `None` on any other.
    pub block_shade: Vec<u8>,
    pub shade: Option<request::Shade>,
    pub terrain_outside: i32,
    pub layout_name: String,
    /// What it keeps for the project's `hud`: `Map::hud` in rm2k-snes-mapdata.
    pub hud: Option<(usize, usize)>,
    /// The objects, as the emission takes them: Wally's with the bytes of
    /// the files it names.
    pub sprite: request::Sprite,
    pub npcs: Vec<answer::Row>,
    pub movable: BTreeSet<usize>,
    pub animates_still: BTreeSet<usize>,
    /// The still ones that animate in another one's slot: `(event, whose)`.
    pub animates_with: Vec<(usize, usize)>,
    /// Where each (CharSet, index, pose) ended up in the sprite bank: its
    /// block and its palette.
    pub where_: HashMap<Graphic, (u32, u32)>,
    /// In a map with a cache of slots, each still pose's number and its
    /// palette: what a page carries instead of a block. See
    /// `sprites::cache` in Wally.
    pub cached: HashMap<Graphic, (u32, u32)>,
    /// `(upper, old, new, pairs)` of each substitution Wally built: see
    /// `Substitutions` in its answer.
    pub substitution_table: Vec<(bool, i32, i32, Option<Vec<(u16, u16)>>)>,
    pub missing_substitutions: Vec<(bool, i64, i64)>,
    pub turning: BTreeSet<i64>,
    pub changing: BTreeSet<i64>,
    pub appearing: BTreeSet<i64>,
    /// The still events drawn into the background, by event: their number
    /// in the map's table of them and the characters they draw, in the
    /// order a page's graphic is numbered. See `posed` in Wally.
    pub posed: BTreeMap<i64, (usize, Vec<(String, i64)>)>,
    /// What Wally answered of them, for the emission.
    pub posed_table: Vec<wally::posed::Placed>,
    /// And the groups of them: see `group` in Wally.
    pub groups: Vec<wally::group::Placed>,
    pub outside: HashMap<i64, HashSet<(String, i64)>>,
    /// The ones that take turns in a shared slot: its block, if Wally gave
    /// it one, and the palette their character got.
    pub shared: HashMap<i64, (Option<u32>, u32)>,
    /// The `ShowPicture` pictures that went into the sprite bank: their
    /// first tile, their table for the event compiler and their images.
    pub pictures: Option<(i64, Vec<Picture>, Vec<request::PictureImage>)>,
    /// The tiles its titles borrow from the cache, if they do: see
    /// [`pictures::lend`].
    pub pictures_lent: Option<request::Lent>,
    /// Whether the pictures that went in are the copied common events'
    /// too, and not the map's own instead: a map keeps its copy only if it
    /// draws. See [`crate::common_pages`].
    pub copies_draw: bool,
    pub big_pictures: Vec<Big>,
    /// The pictures drawn over the map that would hide it in the background
    /// layer, by name in lowercase: see [`pictures::over_map`].
    pub over_map: BTreeSet<String>,
    pub big_table: Vec<Picture>,
    /// The veil Wally drew, if the map has one: see
    /// [`pictures::veil_for_map`].
    pub veil: Option<pictures::Veil>,
    pub pages: Vec<PageRecord>,
    pub sub_keys: BTreeSet<i64>,
    pub evcode: Vec<u8>,
    pub chipset_filename: String,
    pub passability: Vec<u8>,
    /// What Wally's notes said the map lost: `(kind, text, events)`, for
    /// the cartridge's degradations.
    pub losses: Vec<(String, String, Vec<i64>)>,
    /// The still events a key the project says nothing of would give their
    /// colours back: see `suggest` in Wally.
    pub suggested: wally::answer::Suggested,
    /// The positions of the window where a message without its background
    /// takes it on this map, a bit each: `boxed_texts` in
    /// rm2k-snes-mapdata.
    pub boxed: u8,
    /// Whether it can show one at all: [`Cartridge::texts`].
    pub texts: bool,
    /// The ChipSets its pages swap in, each converted over its grid: see
    /// [`crate::variants`]. Empty for a map that swaps none.
    pub variants: Vec<crate::variants::Variant>,
    /// What its events came out as, to hold its variants against: see
    /// `variants::Drawn::events`.
    pub events_drawn: crate::variants::Events,
}

fn file<'a>(written: &'a BTreeMap<String, Vec<u8>>, name: &str) -> Result<&'a Vec<u8>> {
    written
        .get(name)
        .ok_or_else(|| Stop::new(format!("{} did not write {name}", WALLY_MAP.binary)))
}

/// The note of a mechanism that is not drawn stops the build: it was a
/// line among fifty, and on 2026-09-07 it cost an afternoon —a door that
/// did not change tile, and the player could not get through—. A
/// decorative one only says so.
fn discard_warning(text: &str, dangerous: bool) -> Result<()> {
    if !dangerous {
        outln!("  {text}");
        return Ok(());
    }
    Err(Stop::new(format!(
        "{text}\n\nThe ROM is not built: that event **changes graphic between its pages**,\nthat \
         is, it is a mechanism and not decoration. Without being drawn, the\nchange is never \
         seen, and since the event still blocks the way and\ntriggers, what is left is an \
         invisible wall where the game expected a door."
    )))
}

/// The most tiles any of a map's panoramas takes: the layout holds the one
/// shown, and a `ChangePBG` uploads another over it.
fn panorama_tiles(pano: &answer::Panorama) -> usize {
    pano.images
        .iter()
        .map(|i| i.tiles)
        .fold(pano.tiles, usize::max)
}

/// On a painted map, how many cells each of its paintings brings that the
/// ones before it do not have, its own first: what the cartridge carries of
/// it, see `paint_table` in rm2k-snes-mapdata. `None` on any other.
fn painted_cells(pano: &answer::Panorama, written: &stage::Files) -> Result<Option<Vec<usize>>> {
    if pano.mode != wally::background::panorama::Mode::Painted.number() {
        return Ok(None);
    }
    let mut seen: BTreeSet<&[u8]> = BTreeSet::new();
    let mut out = Vec::new();
    let files = std::iter::once("panorama.bin").chain(pano.images.iter().map(|i| i.file.as_str()));
    for name in files {
        let before = seen.len();
        seen.extend(file(written, name)?.chunks(32));
        out.push(seen.len() - before);
    }
    Ok(Some(out))
}

/// The panoramas a map carries, in the order the bytecode numbers them —
/// its own, or an empty name if it starts with none, and the ones its
/// `ChangePBG`s name—; empty if it carries one at most. See
/// `Request::panoramas` in rm2k-snes-events.
pub fn panorama_names(panorama: Option<&answer::Panorama>) -> Vec<Carried> {
    let Some(p) = panorama else { return Vec::new() };
    if p.images.is_empty() && !p.none_first {
        return Vec::new();
    }
    let mut out = Vec::new();
    if p.none_first {
        out.push(Carried::default());
    }
    out.push(Carried {
        name: p.name.clone(),
        ..Carried::default()
    });
    out.extend(p.images.iter().map(|i| Carried {
        name: i.name.clone(),
        without: i.without.clone(),
        instead: i.instead.clone(),
    }));
    out
}

/// What `map` is, for the report of one that fits the VRAM and is left out
/// for something else: see [`crate::left_out`].
pub fn stats(game: &Game, map: &GameMap) -> wally::report::Stats {
    let left_out = game.dropped.get(&map.id).map_or(0, |d| d.len());
    wally::report::Stats {
        width: map.width,
        height: map.height,
        loops: map.scroll_type != 0,
        events: map.events.len() + left_out,
        events_left_out_for_ram: left_out,
        open_cell: (map.width / 2, map.height / 2),
        ..wally::report::Stats::default()
    }
}

/// What Wally answered of a map, read: its binaries stay in `written`, by
/// the names the answer gives them. Or that the map does not fit.
pub fn wally_answer(written: &stage::Files) -> Result<answer::Answer> {
    if let Some(why) = written.get(wally::stage::DOES_NOT_FIT) {
        return Err(Stop::unfit(String::from_utf8_lossy(why)));
    }
    answer::Answer::read(written).map_err(|e| Stop::new(format!("{}: {e}", WALLY_MAP.binary)))
}

/// The background's ChipSet animation as the emission takes it: each run
/// with its drawings' bytes.
pub fn runs(bg: &answer::Background, written: &stage::Files) -> Result<Vec<request::Run>> {
    let mut runs = Vec::new();
    for run in &bg.runs {
        let mut drawings = Vec::new();
        for name in &run.drawings {
            drawings.push(file(written, name)?.clone());
        }
        runs.push(request::Run {
            family: run.family.clone(),
            base: run.base as i64,
            tiles: run.tiles as i64,
            drawings,
        });
    }
    Ok(runs)
}

/// A merge of Wally's, as the patches write it down.
fn patches_merge(merge: &answer::Merge) -> rm2k_snes_patches::Merge {
    let rgb = |c: &[u8; 3]| c.map(i64::from);
    match merge {
        answer::Merge::Local(palette, from, to, pixels) => {
            rm2k_snes_patches::Merge::Palette((*palette as i64, rgb(from), rgb(to), *pixels as i64))
        }
        answer::Merge::Global(from, to, pixels) => {
            rm2k_snes_patches::Merge::Global((rgb(from), rgb(to), *pixels as i64))
        }
    }
}

/// The words of a colour memory, as the bytes the console takes.
pub fn words(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// What the stage answered, as the rest of the conversion reads it, with
/// its messages printed in the order the conversion said them.
pub fn map_info(game: &Game, p: Prepared, written: BTreeMap<String, Vec<u8>>) -> Result<MapInfo> {
    let map_id = p.map.id;
    let answer::Answer {
        map: answer,
        layers,
    } = wally_answer(&written)?;
    let mut losses = Vec::new();
    if let Some(line) = &p.pictures_left_out {
        outln!("{line}");
        losses.push(("pictures-not-drawn".to_string(), line.clone(), Vec::new()));
    }
    for note in &answer.notes {
        let text = note.text.as_str();
        if let Some(loss) = &note.loss {
            let events = loss.events.iter().map(|&e| i64::from(e)).collect();
            losses.push((loss.loss.clone(), text.to_string(), events));
        }
        if note.kind == answer::Kind::Discard {
            discard_warning(text, note.stop)?;
        } else if note.stop {
            return Err(Stop::new(text));
        } else {
            outln!("{text}");
        }
    }
    let (bg, above) = (&layers.background, &layers.above);
    let tile_data = file(&written, "background.bin")?.clone();
    let above_tiles = file(&written, "above.bin")?.clone();
    let above_cgram = file(&written, "above-cgram.bin")?.clone();
    let tilemap_dims = (bg.tilemap.first().map_or(0, Vec::len), bg.tilemap.len());
    let runs = runs(bg, &written)?;
    let mut pictures_bg = Vec::new();
    let mut above_png = Vec::new();
    for picture in &layers.pictures {
        let name = picture.name.as_str();
        let png = file(&written, &picture.file)?.clone();
        if name == "above" {
            above_png = png;
            continue;
        }
        let name = if name == "background" || name == "panorama" {
            name.to_string()
        } else {
            let (fam, drawing) = name.rsplit_once('-').unwrap_or((name, ""));
            format!("{fam}-{drawing}")
        };
        pictures_bg.push((name, png));
    }
    let s = answer
        .sprite
        .as_ref()
        .ok_or_else(|| Stop::new(format!("{} answered no objects", WALLY_MAP.binary)))?;
    let above_count = above_tiles.len() / 32;
    let tiles_count = tile_data.len() / BYTES_PER_TILE;
    if let Some(animation) = s.animation {
        // The VRAM **stops**: whether the box fits depends on the tile
        // layout and not on the palettes.
        let count = animation.count;
        let layout = match &layers.panorama {
            None if layers.shade.is_some() => vram::shade_layout(
                tiles_count as u32,
                count as u32,
                above_count as u32,
                layers.shade.as_ref().map_or(0, |s| s.tiles as u32),
            )
            .ok(),
            None => vram::plain_layout(
                bg.bpp == 4,
                tiles_count as u32,
                count as u32,
                above_count as u32,
            )
            .ok(),
            Some(pano) => vram::panorama_layout(
                pano.mode,
                pano.veil && pano.mode == 1,
                tiles_count as u32,
                count as u32,
                above_count as u32,
                panorama_tiles(pano) as u32,
            )
            .ok(),
        };
        if layout.is_none() {
            // Not the box: the map's own tiles fit no layout, with or without it.
            return Err(Stop::unfit(format!(
                "map {map_id}: fits no VRAM layout: {tiles_count} background tiles, {count} sprite \
                 tiles (its animation box's {} included) and {above_count} upper tiles",
                animations::TILES
            )));
        }
        if count as i64 > layout.unwrap().sprites.count as i64 {
            return Err(Stop::unfit(format!(
                "map {map_id}: shows battle animations and the {} tiles of its box don't fit in \
                 the sprite bank: it spends {count} of {}. See `map_shows_animation`.",
                animations::TILES,
                layout.map_or(0, |l| l.sprites.count)
            )));
        }
        outln!(
            "  map {map_id}: battle animations are drawn in {} tiles from {}, palette {}",
            animations::TILES,
            animation.base,
            animation.palette
        );
    }
    // The pictures, if the stage found room for them in the bank.
    // The map's own, without the copied common events', if Wally put those
    // in instead.
    let went_in = match &p.pictures_own {
        _ if answer.pictures_over_map.is_some() => {
            let over = answer.pictures_over_map.map(|k| &p.pictures_over_map[k]);
            over.unwrap_or(&None)
        }
        _ if answer.pictures_in_turns.is_some() => {
            let turned = answer.pictures_in_turns.map(|k| &p.pictures_turns[k]);
            turned.unwrap_or(&None)
        }
        _ if answer.pictures_tried.is_some() => {
            let tried = answer.pictures_tried.and_then(|k| p.pictures_tries.get(k));
            tried.unwrap_or(&None)
        }
        Some(own) if answer.pictures_own => own,
        _ if answer.pictures_title => &p.pictures_title,
        _ => &p.pictures,
    };
    let pictures = match went_in {
        Some(f) if s.image.0 != 0 => {
            // In as many palettes as the map left them.
            let f = s.picture_fewer.map_or(f, |k| &f.fewer[k]);
            let mut images = f.images.clone();
            // The ones that are the map's own pixels: see `PIC_MASK` in the
            // runtime.
            for still in p
                .still
                .iter()
                .zip(&layers.pictures_alike)
                .filter_map(|(still, alike)| alike.then_some(still))
            {
                for (picture, image) in f.table.iter().zip(&mut images) {
                    let key = &picture.key.key;
                    if key.number == still.number && key.name.eq_ignore_ascii_case(&still.name) {
                        image.mask = true;
                        outln!(
                            "  map {map_id}: the picture {} under {} is the map's own pixels: a mask",
                            crate::text::quoted(&still.name),
                            still.number
                        );
                    }
                }
            }
            pictures::turns_from(&mut images, &f.turn_places, s.image.0 as i64);
            if s.image_narrow {
                pictures::narrow(&mut images);
            }
            if let Some(lent) = &s.picture_lent {
                pictures::lent(&mut images, lent);
            }
            Some((s.image.0 as i64, f.table.clone(), images))
        }
        _ => None,
    };
    // If it found none, the ones the map shows over a black screen go in
    // the background layer instead: see [`pictures::over_black`]. If that
    // is all of them, the map loses none.
    // The veil a panorama of the map's own that is seen leaves no layer
    // for, which is left out; one that goes hidden leaves BG2 to it, and
    // Wally drew it there. See [`pictures::veil_fate`].
    let bg3 = layers.panorama.as_ref().and_then(|p| p.veil_bg3.as_ref());
    let own = match (p.own_panorama, layers.panorama_unseen) {
        (false, _) => pictures::OwnPanorama::None,
        (true, true) => pictures::OwnPanorama::Hidden,
        (true, false) if bg3.is_some() => pictures::OwnPanorama::UnderVeil,
        (true, false) => pictures::OwnPanorama::Seen,
    };
    let veil = match pictures::veil_fate(p.veil, own) {
        Some(pictures::VeilFate::LeftOut(v)) => {
            let line = left_out_line(map_id, &v);
            outln!("{line}");
            losses.push(("veil-left-out".to_string(), line, Vec::new()));
            None
        }
        Some(pictures::VeilFate::Drawn(v)) => {
            if own == pictures::OwnPanorama::UnderVeil {
                outln!(
                    "  map {map_id}: picture {} {} is its veil, drawn in BG3 at half over the map and its panorama, in mode 1 (RM2k: {} %)",
                    v.number,
                    crate::text::quoted(&v.name),
                    100 - v.transparency
                );
            } else if p.own_panorama {
                outln!("  map {map_id}: its own panorama goes hidden, and leaves BG2 to its veil");
                drawn_lines(
                    map_id,
                    &v,
                    layers
                        .panorama
                        .as_ref()
                        .is_some_and(|p| p.veil && p.mode == 1),
                );
            }
            Some(v)
        }
        None => None,
    };
    let veil = match veil {
        // In BG3, over its own panorama: what it loses besides a veil's.
        Some(v) if bg3.is_some() => {
            let b = bg3.unwrap();
            // Under half, its colours are pulled toward its panorama's
            // mean: see `pull_toward` in Wally.
            let mut lost = vec![if v.transparency > 50 {
                format!(
                    "at 50 %, its colours pulled toward its panorama's mean so that it comes out \
                     at RM2k's {} % on average, and what is under it at half where RM2k keeps \
                     {} % of it",
                    100 - v.transparency,
                    v.transparency
                )
            } else {
                format!("at 50 % where RM2k shows it at {} %", 100 - v.transparency)
            }];
            if v.zoom != v.shown_zoom {
                lost.push(format!(
                    "at {} % where RM2k shows it at {} %, so that its repeat across is what \
                     BG3's tilemap holds",
                    v.zoom, v.shown_zoom
                ));
            }
            if v.fades {
                lost.push(
                    "hidden, then at half halfway through a fade RM2k makes smooth".to_string(),
                );
            }
            if v.wave {
                lost.push("still where RM2k waves it".to_string());
            }
            lost.push(format!(
                "at 2 bits, {} colours of {} in {} tiles of {} distinct; over every sprite; and \
                 the map flattened under it at 4 bits, {} pixels on the wrong side of the hero",
                b.kept, b.colors, b.tiles, b.distinct, layers.panorama_above_lost
            ));
            losses.push((
                "picture-as-veil".to_string(),
                format!(
                    "  map {map_id}: picture {} {} is a veil in BG3, in mode 1: {}",
                    v.number,
                    crate::text::quoted(&v.name),
                    lost.join("; ")
                ),
                Vec::new(),
            ));
            Some(v)
        }
        Some(v) if layers.panorama.as_ref().is_some_and(|p| p.veil) => {
            // What it loses, for the degradations: see `veil.s`.
            let mut lost = vec![format!(
                "at 50 % where RM2k shows it at {} %",
                100 - v.transparency
            )];
            if v.fades {
                lost.push(
                    "hidden, then at half halfway through a fade RM2k makes smooth".to_string(),
                );
            }
            if v.wave {
                lost.push("still where RM2k waves it".to_string());
            }
            // Over mode 1 —`[graphics] veil_over_mode1`— the map is not
            // flattened: what it loses is the veil's colours and the ground's.
            let over_mode1 = layers.panorama.as_ref().is_some_and(|p| p.mode == 1);
            if over_mode1 {
                let p = layers.panorama.as_ref().unwrap();
                lost.push(format!(
                    "at 2 bits, {} colours of {} in {} tiles of {} distinct; over every sprite; \
                     and the ground under it at 4 bits, the layer above in BG2",
                    p.kept, p.colors, p.tiles, p.distinct
                ));
            } else {
                lost.push(format!(
                    "{}; and the map flattened under it, {} pixels on the wrong side of the hero",
                    if v.holed {
                        "under the characters and what the map draws above the hero"
                    } else {
                        "over every sprite"
                    },
                    layers.panorama_above_lost
                ));
            }
            losses.push((
                "picture-as-veil".to_string(),
                format!(
                    "  map {map_id}: picture {} {} is a veil in {}: {}",
                    v.number,
                    crate::text::quoted(&v.name),
                    if over_mode1 {
                        "BG3, over mode 1"
                    } else {
                        "BG2"
                    },
                    lost.join("; ")
                ),
                Vec::new(),
            ));
            Some(v)
        }
        Some(v) => {
            let why = layers
                .panorama_tried
                .iter()
                .find_map(|t| t.strip_prefix("veil: "))
                .unwrap_or("the map shows a panorama of its own");
            let line = format!(
                "  map {map_id}: WARNING, picture {} {} is not shown: as a veil, {why}",
                v.number,
                crate::text::quoted(&v.name)
            );
            outln!("{line}");
            losses.push(("veil-not-shown".to_string(), line, Vec::new()));
            None
        }
        None => None,
    };
    // And if they did not go in, its place titles in the cache's slots
    // while one shows, if it has a cache: see [`pictures::lend`].
    let mut pictures_lent = None;
    let mut lent_order = None;
    // What a band's palette depends on: see [`wally::bands::band_palette`].
    let band_colors = BandColors::answered(&layers);
    // The layout it will get, which the bands' reach depends on, as it is
    // chosen below: no map with a panorama shows a band, since BG2 is its.
    let plain_layout = || -> Result<Option<&vram::Layout>> {
        if layers.panorama.is_some() {
            return Ok(None);
        }
        let sprites = (file(&written, &s.tiles)?.len() / 32 + s.hud.unwrap_or(0)) as u32;
        let count = (tile_data.len() / BYTES_PER_TILE) as u32;
        let above = (above_tiles.len() / 32) as u32;
        Ok(match &layers.shade {
            Some(shade) => vram::shade_layout(count, sprites, above, shade.tiles as u32).ok(),
            None => vram::plain_layout(bg.bpp == 4, count, sprites, above).ok(),
        })
    };
    let lending = match (&pictures, &p.pictures_lend, &s.cache) {
        (None, Some(bands), Some(cache)) => plain_layout()?
            .and_then(|layout| pictures::lend(bands, &cache.slots, layout, &band_colors))
            .map(|lent| (bands, cache, lent)),
        _ => None,
    };
    let pictures = match lending {
        Some((bands, cache, (images, lent, order))) => {
            let titles: BTreeSet<&str> = bands
                .table
                .iter()
                .map(|p| p.key.key.name.as_str())
                .collect();
            outln!(
                "  map {map_id}: the titles {} borrow {} of the cache's {} slots while one \
                     shows: the furthest from the hero wait for one meanwhile",
                crate::text::quoted(&titles.iter().copied().collect::<Vec<_>>().join(", ")),
                lent.slots,
                cache.slots.len()
            );
            let rest: Vec<&str> = p
                .pictures
                .iter()
                .flat_map(|f| &f.table)
                .map(|p| p.key.key.name.as_str())
                .filter(|n| !titles.contains(n))
                .collect();
            losses.retain(|(kind, text, _)| {
                kind != "pictures-not-drawn" || text.contains(wally::map::THEIRS)
            });
            if !rest.is_empty() {
                let line = format!(
                    "  map {map_id}: WARNING, the pictures {} aren't drawn here: the map has \
                         no room for them, and its titles borrow the cache's slots",
                    crate::text::quoted(&rest.join(", "))
                );
                outln!("{line}");
                losses.push(("pictures-not-drawn".to_string(), line, Vec::new()));
            }
            pictures_lent = Some(lent);
            lent_order = Some(order);
            Some((0, bands.table.clone(), images))
        }
        None => pictures,
    };
    let mut big_pictures = p.big_pictures;
    // The ones drawn over the map are not in the background layer.
    let over_map: Vec<pictures::Key> = went_in
        .iter()
        .flat_map(|f| &f.table)
        .filter(|e| e.key.over_map)
        .map(|e| e.key.clone())
        .collect();
    big_pictures.retain(|b| !over_map.iter().any(|o| o.key == b.key.key));
    if let (Some(asked), None, false) = (went_in, &pictures, p.big_over_black.is_empty()) {
        let names = |keys: &mut dyn Iterator<Item = &str>| -> BTreeSet<String> {
            keys.map(str::to_lowercase).collect()
        };
        let rescued = names(&mut p.big_over_black.iter().map(|b| b.key.name.as_str()));
        let lost = names(&mut asked.table.iter().map(|p| p.key.name.as_str()));
        outln!(
            "  map {map_id}: the pictures {} are shown in the background layer instead, over the \
             black screen they are shown on",
            crate::text::quoted(&rescued.iter().cloned().collect::<Vec<_>>().join(", "))
        );
        if lost.is_subset(&rescued) {
            losses.retain(|(kind, text, _)| {
                kind != "pictures-not-drawn" || text.contains(wally::map::THEIRS)
            });
        }
        big_pictures.extend(p.big_over_black);
    }
    if let Some(line) = p.big_outside {
        outln!("{line}");
        losses.push(("pictures-not-drawn".to_string(), line, Vec::new()));
    }
    // Where each still pose landed in the bank: the other slots are
    // someone's, not a graphic's.
    let mut where_ = HashMap::new();
    for (slot, block, palette) in &s.place {
        if let answer::Slot::Still {
            charset,
            index,
            pose,
        } = slot
        {
            let key = (charset.clone(), i64::from(*index), i64::from(*pose));
            where_.insert(key, (*block as u32, *palette as u32));
        }
    }
    let mut cached = HashMap::new();
    for (v, still) in s.cache.iter().flat_map(|c| &c.stills).enumerate() {
        let key = (still.0.clone(), i64::from(still.1), i64::from(still.2));
        // The first: a place left over repeats a drawing, `cache::keys`.
        cached.entry(key).or_insert((v as u32, still.4 as u32));
    }
    let sprite_tiles = file(&written, &s.tiles)?.clone();
    let passable = &layers.passability;
    let start = (i64::from(answer.start.0), i64::from(answer.start.1));
    let name = game.tree.name(map_id).to_string();
    let cells_count = bg.cells;
    outln!(
        "Map {map_id} {}: {}x{} cells of {}x{} px",
        crate::text::quoted(&name),
        tilemap_dims.0,
        tilemap_dims.1,
        8,
        8
    );
    outln!(
        "  {} distinct colors, {} in CGRAM of {} available, {} merged",
        bg.colors,
        bg.used,
        bg.budget,
        bg.merges.len()
    );
    outln!(
        "  {} unique tiles of {} cells ({:.0}% reuse)",
        bg.tiles,
        cells_count,
        100.0 * (1.0 - bg.tiles as f64 / cells_count as f64)
    );
    outln!(
        "  sprites: {} characters, {} slots, {} tiles in VRAM, {} palettes; {} with their twelve poses in the cartridge",
        s.characters,
        s.place.iter().map(|(slot, _, _)| slot).collect::<HashSet<_>>().len(),
        sprite_tiles.len() / 32,
        s.palettes.len(),
        s.animated.len()
    );
    outln!(
        "  {} NPCs with a CharSet out of {} events",
        answer.npcs.len(),
        p.map.events.len()
    );
    let open_ones = passable.iter().filter(|&&b| b == 0x0F).count();
    outln!(
        "  collision: {} cells, {} open on all four sides ({:.0}%), the hero starts at ({},{})",
        passable.len(),
        open_ones,
        100.0 * open_ones as f64 / passable.len() as f64,
        start.0,
        start.1
    );
    let above_first = above.first as i64;
    outln!(
        "  layer above the hero: {} tiles, {} colors in {} palette(s) from {}, {} merged",
        above_count,
        above_cgram.len() / 2,
        BG_PALETTES - above_first,
        above_first,
        above.merges.len()
    );
    let cells_list = &layers.blocks.cells;
    let blocks = file(&written, "blocks.bin")?.clone();
    let block_pass = file(&written, "block-passability.bin")?.clone();
    let block_terrain = file(&written, "block-terrain.bin")?.clone();
    // The shades' cells, as Wally numbered them: see below.
    let shade_cells = match &layers.shade {
        Some(sh) => file(&written, &sh.blocks)?.clone(),
        None => Vec::new(),
    };
    // One byte a cell or two, as the emission will carry it; a grid that
    // fits neither way is said as two, and the map is left out.
    let cell_bytes = rm2k_snes_mapdata::materials::cell_bytes(
        cells_list.len(),
        blocks.len() / rm2k_snes_mapdata::materials::BLOCK_BYTES,
        blocks.len() + block_pass.len() + shade_cells.len(),
    )
    .unwrap_or(2);
    outln!(
        "  the map fits in {} 16x16 blocks for {} cells: {} B of grid plus {} B of table, against the {} B of the expanded tilemap",
        block_pass.len(),
        cells_list.len(),
        cell_bytes * cells_list.len(),
        blocks.len(),
        2 * cells_count
    );
    let windows_x = (tilemap_dims.0 as u32).div_ceil(vram::WINDOW_W);
    let windows_y = (tilemap_dims.1 as u32).div_ceil(vram::WINDOW_H);
    if windows_x > 1 || windows_y > 1 {
        outln!(
            "  it doesn't fit in the {}x{} window: the ROM is going to redraw",
            vram::WINDOW_W,
            vram::WINDOW_H
        );
    }
    let chipset = game.chipset(p.map.chipset_id)?;
    if let Some(way) = &layers.panorama_way {
        if way == "flattened" {
            outln!(
                "  map {map_id}: its panorama goes {way}, {} pixels on the wrong side of the hero",
                layers.panorama_above_lost
            );
        } else {
            outln!("  map {map_id}: its panorama goes {way}");
        }
        for why in &layers.panorama_tried {
            outln!("    not {why}");
        }
    }
    // The boxes without a background whose letters the panorama is behind,
    // in the same layer, which go with the window's: `boxed_texts` in
    // rm2k-snes-mapdata. taro's, on 2026-12-24: better a box than letters
    // on black.
    let mut boxed = 0;
    let mut elsewhere: (BTreeSet<i32>, BTreeSet<String>) = Default::default();
    let mut own: BTreeMap<String, (Option<i64>, BTreeSet<usize>)> = BTreeMap::new();
    for (bare, &at) in p.bare.iter().zip(&layers.texts_over) {
        if at == 0 {
            continue;
        }
        boxed |= at;
        if bare.elsewhere() {
            match (bare.page, bare.common) {
                (None, Some(id)) => elsewhere.0.insert(id),
                _ => elsewhere.1.insert(bare.place(map_id)),
            };
            continue;
        }
        let event = bare.page.filter(|_| bare.from == map_id);
        let entry = own.entry(bare.place(map_id)).or_default();
        entry.0 = event.map(|(event, _)| i64::from(event));
        entry.1.insert(bare.line);
    }
    for (place, (event, at)) in own {
        let at: Vec<String> = at.iter().map(usize::to_string).collect();
        let line = format!(
            "  WARNING, map {map_id}: messages without their background go in a box with it, since \
             the panorama is behind their letters: {place}, line {}",
            at.join(", ")
        );
        outln!("{line}");
        losses.push((
            "message-in-a-box".to_string(),
            line,
            event.into_iter().collect(),
        ));
    }
    // Most of these are never there: what a page leaves is followed from map
    // to map, and nobody can say which way the hero goes, nor where a common
    // event that starts on its own does.
    let (commons, pages) = elsewhere;
    if !commons.is_empty() {
        let all: Vec<String> = commons.iter().map(i32::to_string).collect();
        outln!(
            "  map {map_id}: and so would one of common event {}, which may show it here",
            all.join(", ")
        );
    }
    if !pages.is_empty() {
        outln!(
            "  map {map_id}: and so would the messages of {} page(s), if one before left the \
             window without its background",
            pages.len()
        );
    }
    // What the map's pictures put in front of the hero: see
    // `map_pictures` in Wally.
    if let Some(front) = layers.pictures_in_front {
        outln!(
            "  map {map_id}: its pictures put {} pixels in front of the hero, and {} go to the wrong side of him",
            front.pixels, front.wrong
        );
    }
    // With what the project's `hud` takes past the bank, if Wally found it
    // room: the first layout that holds both.
    let sprite_count = (sprite_tiles.len() / 32 + s.hud.unwrap_or(0)) as u32;
    let shade_layer = layers.shade.as_ref();
    let layout = match &layers.panorama {
        None if shade_layer.is_some() => {
            let s = shade_layer.expect("just asked");
            let layout = vram::shade_layout(
                tiles_count as u32,
                sprite_count,
                above_count as u32,
                s.tiles as u32,
            )
            .map_err(|refused| Stop::unfit(format!("map {map_id}: {}", refused.message())))?;
            outln!(
                "  map {map_id}: its shades in BG3, {} tiles of {} distinct, {} colors of {}, {} merged, in {}",
                s.tiles,
                s.distinct,
                s.kept,
                s.colors,
                s.merges.len(),
                layout.name
            );
            layout
        }
        None => vram::plain_layout(
            bg.bpp == 4,
            tiles_count as u32,
            sprite_count,
            above_count as u32,
        )
        .map_err(|refused| Stop::unfit(format!("map {map_id}: {}", refused.message())))?,
        Some(pano) => {
            let layout = vram::panorama_layout(
                pano.mode,
                pano.veil && pano.mode == 1,
                tiles_count as u32,
                sprite_count,
                above_count as u32,
                panorama_tiles(pano) as u32,
            )
            .map_err(|refused| Stop::unfit(format!("map {map_id}: {}", refused.message())))?;
            outln!(
                "  panorama {}: mode {} in {}, a stretch of {}x{}, {} tiles of {} distinct, {} colors of {}, {} merged{}",
                pano.name,
                pano.mode,
                layout.name,
                pano.stretch.0,
                pano.stretch.1,
                pano.tiles,
                pano.distinct,
                pano.kept,
                pano.colors,
                pano.merges.len(),
                if pano.none_first { "; the map starts with none" } else { "" }
            );
            // The other pictures its `ChangePBG`s swap in, and what each
            // costs: the cartridge carries its tiles and its tilemap. A
            // painted map's, only its cells the ones before do not have, 32
            // bytes each, and a number a cell.
            let painted = painted_cells(pano, &written)?;
            let bytes_per_tile = if pano.mode == 1 { 16 } else { 32 };
            let rom =
                |tiles: usize, (w, h): (usize, usize)| tiles * bytes_per_tile + w / 8 * (h / 8) * 2;
            // Image `k` of the map's, its own the first.
            let costs = |k: usize, tiles: usize, stretch: (usize, usize)| match &painted {
                Some(new) => new[k] * bytes_per_tile + tiles * 2,
                None => rom(tiles, stretch),
            };
            for (k, image) in pano.images.iter().enumerate() {
                outln!(
                    "  panorama {}{}{} too, by a ChangePBG: a stretch of {}x{}, {} tiles of {} distinct, {} colors of {}, {} merged, {} bytes of ROM",
                    image.name,
                    match image.without.as_slice() {
                        [] => String::new(),
                        off => format!(" without picture(s) {off:?}"),
                    },
                    image
                        .instead
                        .iter()
                        .map(|(n, name)| format!(" with {name} for picture {n}"))
                        .collect::<String>(),
                    image.stretch.0,
                    image.stretch.1,
                    image.tiles,
                    image.distinct,
                    image.kept,
                    image.colors,
                    image.merges.len(),
                    costs(k + 1, image.tiles, image.stretch)
                );
            }
            if !pano.images.is_empty() {
                outln!(
                    "  map {map_id}: {} panoramas, {} bytes of ROM, in {} palettes from entry {}",
                    pano.images.len() + 1,
                    costs(0, pano.tiles, pano.stretch)
                        + pano
                            .images
                            .iter()
                            .enumerate()
                            .map(|(k, i)| costs(k + 1, i.tiles, i.stretch))
                            .sum::<usize>(),
                    pano.cgram.len() / 16,
                    pano.first
                );
            }
            layout
        }
    };
    // The shades' cells, numbered where their layout puts their tiles, and
    // the word of a cell with none: their first all-transparent tile's.
    let (block_shade, shade) = match &layers.shade {
        None => (Vec::new(), None),
        Some(s) => {
            let pieces = layout.shade.ok_or_else(|| {
                Stop::new(format!(
                    "map {map_id}: it has shades and its layout {} has none",
                    layout.name
                ))
            })?;
            let tiles = file(&written, &s.file)?.clone();
            let renumber = |w: u16| (w & !0x3FF) | pieces.number(u32::from(w & 0x3FF)) as u16;
            let block_shade: Vec<u8> = shade_cells
                .chunks_exact(2)
                .map(|c| renumber(u16::from_le_bytes([c[0], c[1]])))
                .flat_map(u16::to_le_bytes)
                .collect();
            let blank = tiles
                .chunks_exact(16)
                .position(|t| t.iter().all(|&b| b == 0))
                .ok_or_else(|| {
                    Stop::new(format!("map {map_id}: its shades have no transparent tile"))
                })?;
            (
                block_shade,
                Some(request::Shade {
                    tiles,
                    blank: pieces.number(blank as u32) as u16,
                }),
            )
        }
    };
    for (picture, why) in &layers.panorama_dropped {
        outln!("  map {map_id}: its ChangePBG to {picture:?} keeps the panorama there is: {why}");
    }
    let mut panorama_tiles = Vec::new();
    if let Some(pano) = &layers.panorama {
        panorama_tiles.push(file(&written, "panorama.bin")?.clone());
        for image in &pano.images {
            panorama_tiles.push(file(&written, &image.file)?.clone());
        }
        // And the veil's, in BG3, after them.
        if let Some(v) = &pano.veil_bg3 {
            panorama_tiles.push(file(&written, &v.file)?.clone());
        }
    }
    let mut banks = Vec::new();
    for (charset, index, poses, shows) in &s.banks {
        // And which of its poses the map can show: mapdata emits only
        // those, joined over the maps.
        let shows = shows.iter().map(|&p| i64::from(p)).collect();
        let data = file(&written, poses)?.clone();
        banks.push(request::Bank(
            charset.clone(),
            i64::from(*index),
            data,
            shows,
        ));
    }
    let mut sprite = crate::emit::sprite(s, sprite_tiles, banks);
    // The slots a title borrows go last in the cache's table, which is where
    // the console lends them from: see [`pictures::lend`].
    if let (Some(order), Some(cache)) = (lent_order, sprite.cache.as_mut()) {
        cache.slots = order;
    }
    let mut changing = BTreeSet::new();
    let mut appearing = BTreeSet::new();
    let mut outside = HashMap::new();
    for answer::Row { npc: n, .. } in &answer.npcs {
        let event = n.event as i64;
        if n.changes {
            changing.insert(event);
        }
        if n.appears {
            appearing.insert(event);
        }
        let set = n.outside.iter().map(|(c, i)| (c.clone(), i64::from(*i)));
        outside.insert(event, set.collect());
    }
    let mut shared = HashMap::new();
    if let Some(sh) = &s.shared {
        for &(event, slot, _, palette) in &sh.events {
            let block = sh.slots.get(slot).map(|&b| b as u32);
            shared.insert(event as i64, (block, palette as u32));
        }
    }
    // The bands' cells, to the words BG2 shows, now that the layout and the
    // pictures' place in the sprite bank are known: see
    // [`pictures::band_words`].
    let mut pictures = pictures;
    if let Some((base, _, images)) = pictures.as_mut() {
        pictures::band_words(images, *base, layout, band_colors, &format!("map {map_id}"))?;
    }
    let subs = &answer.substitutions;
    Ok(MapInfo {
        id: map_id,
        name: name.clone(),
        route_graphics: p.route_graphics,
        tile_data,
        cgram: words(&bg.cgram),
        tilemap: tilemap_dims,
        above_tiles,
        above_cgram,
        above_first,
        above_png,
        bpp: bg.bpp as i64,
        panorama: layers.panorama.clone(),
        panorama_tiles,
        pictures_bg,
        runs,
        patches: rm2k_snes_patches::MapDecision {
            id: i64::from(map_id),
            name: name.clone(),
            colors: bg.colors as i64,
            budget: bg.budget as i64,
            background: bg.merges.iter().map(patches_merge).collect(),
            above: above.merges.iter().map(patches_merge).collect(),
            // And how it shows its panorama, and what that lost: the tiles
            // grouped and the colours merged. See `Way` in Wally.
            panorama: layers.panorama_way.as_ref().map(|way| {
                let p = layers.panorama.as_ref();
                rm2k_snes_patches::PanoramaDecision {
                    way: way.clone(),
                    name: p.map(|p| p.name.clone()),
                    mode: p.map(|p| i64::from(p.mode)),
                    tiles: p.map(|p| p.tiles as i64),
                    distinct: p.map(|p| p.distinct as i64),
                    colors: p.map(|p| p.colors as i64),
                    kept: p.map(|p| p.kept as i64),
                    merges: p
                        .map_or_else(Vec::new, |p| p.merges.iter().map(patches_merge).collect()),
                }
            }),
        },
        panorama_way: layers.panorama_way.clone(),
        panorama_unseen: layers.panorama_unseen,
        panorama_landed: p.panorama_landed,
        start,
        cells: cells_list.iter().flat_map(|c| c.to_le_bytes()).collect(),
        blocks,
        block_pass,
        block_terrain,
        block_shade,
        shade,
        // The terrain of a cell **outside the map**: `GetTerrainTag` uses
        // the ChipSet's index 0, that is the first autotile.
        terrain_outside: rm2k_rules::chipset::terrain_of(chipset, 0),
        layout_name: layout.name.to_string(),
        hud: s.hud.map(|tiles| {
            let gold = if p.request.gold_window { GOLD_PAST } else { 0 };
            let palettes = p.request.hud.map_or(0, |(_, palettes)| palettes);
            (tiles - gold, palettes)
        }),
        sprite,
        npcs: answer.npcs.clone(),
        movable: answer.movable.clone(),
        animates_still: answer.animates_still.clone(),
        animates_with: answer.animates_with.clone(),
        where_,
        cached,
        substitution_table: subs.table.clone(),
        missing_substitutions: subs
            .missing
            .iter()
            .map(|&(upper, old, new)| (upper, i64::from(old), i64::from(new)))
            .collect(),
        turning: answer.turning.iter().map(|(e, _)| *e as i64).collect(),
        changing,
        appearing,
        posed: answer
            .posed
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let graphics = p.graphics.iter().map(|(c, i)| (c.clone(), i64::from(*i)));
                (p.event as i64, (k, graphics.collect()))
            })
            .collect(),
        posed_table: answer.posed.clone(),
        groups: answer.groups.clone(),
        outside,
        shared,
        copies_draw: pictures.is_some()
            && !answer.pictures_own
            && answer.pictures_in_turns.is_none_or(|k| k == 0)
            && answer.pictures_tried.is_none_or(|k| k == 0),
        pictures,
        pictures_lent,
        big_pictures,
        over_map: over_map.iter().map(|k| k.name.to_lowercase()).collect(),
        big_table: Vec::new(),
        veil,
        decorative: answer.decorative.iter().map(|&d| d as i64).collect(),
        masks: answer.masks.iter().map(|&d| d as i64).collect(),
        painted_trimmed: answer
            .painted_trimmed
            .iter()
            .map(|&e| i64::from(e))
            .collect(),
        pages: Vec::new(),
        sub_keys: BTreeSet::new(),
        evcode: Vec::new(),
        chipset_filename: p.chipset_filename,
        passability: p.passability,
        map: p.map,
        losses,
        suggested: answer.suggested.clone(),
        boxed,
        texts: p.texts,
        variants: Vec::new(),
        events_drawn: crate::variants::map_events(&answer),
    })
}

/// The records the compiler answered for a map's pages, as the converter
/// keeps them, with what each page draws: that is the port's.
pub fn pages(records: &[Page], info: &MapInfo) -> Result<Vec<PageRecord>> {
    let mut out = Vec::new();
    for r in records {
        let event = r.event as i64;
        if info.decorative.contains(&event) {
            continue;
        }
        let page_index = r.page as i64;
        let page = info
            .map
            .events
            .get(event as usize)
            .and_then(|e| e.pages.get(page_index as usize))
            .ok_or_else(|| {
                Stop::new(format!(
                    "map {}: no page {page_index} of event {event}",
                    info.id
                ))
            })?;
        let graphic = page_graphic(page, &info.chipset_filename);
        let code = r.code.as_ref().map(|c| c.0.clone());
        let tile_pass = graphic
            .as_ref()
            .and_then(|g| event_tile_passability(&info.passability, &g.0, page.layer));
        out.push(PageRecord {
            event,
            page: page_index,
            trigger: r.trigger.into(),
            switch_a: r.switch_a,
            switch_b: r.switch_b,
            actor: r.actor,
            variable: r.variable,
            item: r.item,
            layer: r.layer,
            frequency: r.frequency,
            speed: r.speed,
            has_code: code.as_ref().is_some_and(|c| !c.is_empty()),
            code: code.unwrap_or_default(),
            call: None,
            own_route: r.own_route.clone(),
            graphic,
            tile_pass,
            turns: r.turns,
            fixed_direction: matches!(page.animation_type, 2..=4),
            fixed_graphic: page.animation_type == 4,
            steps: matches!(page.animation_type, 1 | 3),
            translucent: page.translucent,
            test: false,
            pure: r.pure,
            offset: 0,
            route_offset: 0,
            draws: None,
        });
    }
    Ok(out)
}

/// Writes what Adeleine decided of each map as images, next to the
/// output: indexed, their indices CGRAM entries.
pub fn write_adeleine(dir: &Path, maps: &[MapInfo]) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| crate::fail::io(dir, e))?;
    for m in maps {
        let mut pictures: Vec<(&str, &Vec<u8>)> =
            m.pictures_bg.iter().map(|(n, p)| (n.as_str(), p)).collect();
        pictures.push(("above", &m.above_png));
        for (name, png) in pictures {
            let path = dir.join(format!("{:04}-{name}.png", m.id));
            std::fs::write(&path, png).map_err(|e| crate::fail::io(&path, e))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each of the two that take a shadow's rows is told by its name, and a
    /// shadow alone is fine.
    #[test]
    fn a_shadow_shares_its_map_with_neither_the_inn_s_gold_nor_a_frame() {
        assert_eq!(against_a_shadow(311, false, false), None);
        let gold = against_a_shadow(311, true, false).unwrap();
        assert!(
            gold.contains("map 311") && gold.contains("gold window"),
            "{gold}"
        );
        let framed = against_a_shadow(311, false, true).unwrap();
        assert!(framed.contains("a message's frame"), "{framed}");
        assert!(framed.contains("not_message_frames"), "{framed}");
    }

    /// Two maps that stop are both named, the first in the stop's first
    /// line; one alone says only itself, and none hands back the answers.
    #[test]
    fn every_map_that_stops_is_named() {
        let stop = |m: &str| Err(Stop::new(m));
        let both = every_map_that_stops(vec![
            Ok(1),
            stop("map 200: wally: too many tiles"),
            Ok(3),
            stop("map 216: wally: too many tiles"),
            stop("map 216: wally: too many tiles"),
        ])
        .unwrap_err()
        .message;
        assert_eq!(
            both,
            "map 200: wally: too many tiles\n2 maps stop in all; the others:\nmap 216: wally: too many tiles"
        );
        let one = every_map_that_stops(vec![Ok(1), stop("map 200: x")]).unwrap_err();
        assert_eq!(one.message, "map 200: x");
        assert_eq!(
            every_map_that_stops(vec![Ok(1), Ok(2)]).unwrap(),
            vec![1, 2]
        );
    }

    /// A page with pattern 2, mid-step, facing down, of each animation
    /// type: RM2k draws it on that pattern only with a fixed graphic (4)
    /// or spinning (5); every other character stands on the middle one,
    /// feet together. ABL's Hover-Tram row is this: `Future3` 6, animation
    /// 0, pattern 2.
    #[test]
    fn a_character_stands_on_its_middle_pattern() {
        for animation_type in 0..=6 {
            let page = crate::game::Page {
                id: 1,
                character_name: "Future3".into(),
                dump_name: "Future3".into(),
                character_index: 6,
                direction: 2,
                pattern: 2,
                layer: 1,
                animation_type,
                translucent: false,
                trigger: 0,
                commands: Vec::new(),
                switches_off: Vec::new(),
                switches_on: Vec::new(),
            };
            let column = if matches!(animation_type, 4 | 5) {
                2
            } else {
                1
            };
            assert_eq!(
                page_graphic(&page, "chipset"),
                Some(("Future3".to_string(), 6, 2 * 3 + column)),
                "animation type {animation_type}"
            );
        }
    }

    /// A leader without a CharSet —Vampires Dawn's `Unsichtbar`— owns no
    /// graphic: the pages that draw nothing stay without one, and those
    /// drawn with an upper tile keep it. One with a CharSet still gets its
    /// copy. Until 2026-12-07 the empty pages became `~aparte`, a blank
    /// object each, and on Shannar's road they took the hero's body off
    /// the line —see `copy_leaders_graphics`—.
    #[test]
    fn a_leader_without_a_charset_owns_no_graphic() {
        let page = |name: &str, index: i32| crate::game::Page {
            id: 1,
            character_name: name.into(),
            dump_name: name.into(),
            character_index: index,
            direction: 2,
            pattern: 1,
            layer: 0,
            animation_type: 0,
            translucent: false,
            trigger: 1,
            commands: Vec::new(),
            switches_off: Vec::new(),
            switches_on: Vec::new(),
        };
        let mut map = GameMap {
            id: 15,
            chipset_id: 1,
            width: 20,
            height: 15,
            scroll_type: 0,
            events: vec![crate::game::Event {
                id: 1,
                x: 0,
                y: 0,
                pages: vec![page("", 0), page("", 8), page("Hero", 2), page("Hero", 3)],
            }],
            twins: Vec::new(),
        };
        let owned = HashSet::from([
            (String::new(), 0),
            (String::new(), 8),
            ("Hero".to_string(), 2),
        ]);
        copy_leaders_graphics(&mut map, &owned);
        let names: Vec<&str> = map.events[0]
            .pages
            .iter()
            .map(|p| p.character_name.as_str())
            .collect();
        assert_eq!(names, ["", "", &format!("Hero{COPY_SUFFIX}"), "Hero"]);
        assert_eq!(page_graphic(&map.events[0].pages[0], "chipset"), None);
        assert_eq!(
            page_graphic(&map.events[0].pages[1], "chipset").map(|g| g.0),
            Some(tile_name("chipset", 8))
        );
    }
}
