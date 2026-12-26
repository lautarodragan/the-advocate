//! What a map the console has no room for says of itself: what it is, what
//! is in the way, **every strategy the conversion has, tried or not and why**,
//! and what somebody could do about it. taro's shape, on 2026-12-25, in the
//! task `a-map-left-out-says-what-asks-for-its-room`: whoever reads it —a
//! person or an AI— has only the build's output and the book.
//!
//! **Each strategy answers for itself, from the place that decides it**, and
//! here nothing is decided:
//!
//! * the ones that convert the map another way, by being tried: every
//!   conversion goes through `convert_with` in [`crate::map`], which writes
//!   down here what it was asked with —`strategies_of`, which takes the whole
//!   request apart, so a field added to it does not compile until somebody
//!   says there whether it is a strategy— and what it took;
//! * the ones that take events out of the sprites, by what they took and why
//!   not each of the rest: [`Said`];
//! * and what was not tried, by the condition that skipped it:
//!   [`Journal::skip`].
//!
//! One that says nothing is in the report as such —[`UNSAID`]—, and the tests
//! refuse it.
//!
//! **It only says what was measured.** What was not worked out is said to be
//! so: the conversion tries its strategies in an order, and not every
//! combination.

use crate::background::panorama::Way;
use serde::de::Error as _;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

/// The published book, where each strategy and each way out is explained.
pub const BOOK: &str = "https://lautarodragan.github.io/the-advocate-docs/";

/// What the report says of a strategy nobody answered for: a mistake of the
/// converter's, not of the map's.
pub const UNSAID: &str = "the conversion did not say why it did not try it";

/// Every way of making room, declared once: its name in the report, what it
/// does and the book's page.
macro_rules! strategies {
    ($($(#[$doc:meta])* $name:ident = $slug:literal, $what:literal, $page:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Strategy { $($(#[$doc])* $name,)* }

        impl Strategy {
            pub const ALL: &'static [Strategy] = &[$(Strategy::$name,)*];

            /// Its name in the report.
            pub fn slug(self) -> &'static str {
                match self { $(Strategy::$name => $slug,)* }
            }

            /// What it does with a map.
            pub fn what(self) -> &'static str {
                match self { $(Strategy::$name => $what,)* }
            }

            /// Where the book explains it, under [`BOOK`].
            pub fn page(self) -> &'static str {
                match self { $(Strategy::$name => $page,)* }
            }
        }
    };
}

strategies! {
    /// [`crate::baking`].
    OpaqueTiles = "opaque-tile-events", "events drawn with an opaque ChipSet tile go into the map",
        "optimizations/lossless/the-map.html#opaque-fixed-events-baked-into-the-map";
    /// [`crate::decor`].
    Decorative = "decorative-events", "events that are only a drawing are painted into the map",
        "divergences/baked-decorative-events.html";
    /// [`crate::posed`].
    Still = "baked-events", "events that stand still are drawn into the ground, a block per pose",
        "divergences/still-events-drawn-into-the-background.html";
    /// [`crate::group`].
    Grouped = "grouped-events", "still events that come and go together are drawn into the ground as one",
        "divergences/still-events-drawn-into-the-background.html#coming-and-going-together-groups";
    /// [`crate::pieces`].
    Painted = "painted-events", "still events are painted into a panorama that is the map's picture",
        "internals/vram.html#the-still-pieces-painted-in";
    /// [`crate::layers::below`].
    Lowered = "unreachable-above-below", "tiles above the hero that nobody can cover are drawn in the ground",
        "internals/maps.html#what-goes-in-the-layer-above";
    SmallTiles = "small-tile-events", "events drawn with a ChipSet tile go as 8x8 objects, not 32x32",
        "internals/vram.html#an-event-drawn-with-a-tile-goes-as-8x8-objects";
    Turns = "slots-in-turns", "still events never on screen together take turns in one sprite slot",
        "internals/vram.html#when-no-layout-is-enough-the-still-ones-take-turns";
    Cache = "slot-cache", "a slot goes to whoever is in view, instead of one to each drawing",
        "internals/vram.html#when-not-even-taking-turns-is-enough-a-slot-cache";
    FewerAnimated = "fewer-animated-events", "fewer of the still events that animate do",
        "divergences/still-events-that-animate-past-the-sprite-bank.html";
    WithoutPictures = "without-pictures", "the map does not draw its small pictures",
        "internals/vram.html#the-small-pictures-go-at-the-end-of-the-sprite-bank";
    FewerPictures = "fewer-pictures", "only some of its small pictures, or several in the same tiles",
        "internals/vram.html#pictures-that-are-never-up-together-take-turns-in-the-same-tiles";
    WithoutMasks = "without-masks", "events painted above the hero keep no sprite that hides him",
        "divergences/baked-decorative-events.html";
    WithoutAnimations = "without-battle-animations", "the map draws no battle animation",
        "divergences/the-shrunk-battle-animation.html";
    Fused = "ground-fused", "the ground's tiles most like each other become one",
        "optimizations/lossy/tiles.html#similar-background-tiles-are-fused-as-a-last-resort";
    FourBits = "ground-at-4-bits", "the ground goes in mode 1, at half the bytes a tile and 15 colours a cell",
        "internals/vram.html#a-ground-that-does-not-fit-at-8-bits-goes-at-4";
}

/// Where the ways of showing a panorama are explained.
const WAYS_PAGE: &str = "internals/vram.html#a-map-that-shows-its-panorama-uses-one-of-its-own";

/// What a strategy that takes events, or cells, out of what asks for room
/// says of one conversion.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    /// The events it took, by RM2k id.
    pub took: Vec<i32>,
    /// And the ones it did not, by why.
    pub refused: BTreeMap<String, Vec<i32>>,
    /// Why it is not for this map at all.
    pub not_here: Option<String>,
    /// What it did, when it is not events.
    pub did: Option<String>,
}

impl Answer {
    pub fn not_here<S: Into<String>>(why: S) -> Answer {
        Answer {
            not_here: Some(why.into()),
            ..Answer::default()
        }
    }

    pub fn refuse<S: Into<String>>(&mut self, why: S, events: impl IntoIterator<Item = i32>) {
        let events: Vec<i32> = events.into_iter().collect();
        if !events.is_empty() {
            self.refused.entry(why.into()).or_default().extend(events);
        }
    }
}

/// What each of those said of one conversion.
pub type Said = BTreeMap<Strategy, Answer>;

/// How many tiles of each kind a map takes, or a layout has. The ground's in
/// units of 64 bytes, an 8-bit tile or two 4-bit ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tiles {
    pub ground: usize,
    pub sprites: usize,
    pub above: usize,
    /// The panorama's or the shades', on a map with a third layer.
    pub behind: usize,
}

impl Tiles {
    /// What does not go in `room`.
    fn over(&self, room: &Tiles) -> Tiles {
        Tiles {
            ground: self.ground.saturating_sub(room.ground),
            sprites: self.sprites.saturating_sub(room.sprites),
            above: self.above.saturating_sub(room.above),
            behind: self.behind.saturating_sub(room.behind),
        }
    }

    fn bytes(&self, behind: usize) -> usize {
        self.ground * 64 + (self.sprites + self.above) * 32 + self.behind * behind
    }
}

/// One drawing of the sprite bank, in a conversion with a slot for each.
#[derive(Clone, Debug)]
pub struct Drawing {
    pub sheet: String,
    /// The events that show it, by RM2k id; none, the hero's.
    pub events: BTreeSet<i32>,
}

/// The tiles a slot takes: 32x32 pixels.
pub const SLOT_TILES: usize = 16;

/// What the two layers take once something is drawn into them.
#[derive(Clone, Debug)]
pub struct Step {
    pub what: &'static str,
    pub ground: usize,
    pub above: usize,
}

/// What one conversion took, and what it could have got.
#[derive(Clone, Debug)]
pub struct Measured {
    pub takes: Tiles,
    pub layouts: Vec<Tiles>,
    pub ground_bits: usize,
    /// The third layer: what it is and its tiles' bytes.
    pub behind: Option<(&'static str, usize)>,
    pub way: Option<Way>,
    pub way_tried: Vec<String>,
    pub way_skipped: Vec<(Way, String)>,
    pub drawings: Vec<Drawing>,
    /// The events painted into the layer above the hero.
    pub painted_above: Vec<i32>,
    /// The pictures' tiles and the battle animation's box's, past the slots.
    pub pictures: usize,
    pub animation: usize,
    pub steps: Vec<Step>,
    /// With a cache: `sprites` is what it takes with a single slot, which is
    /// already too much.
    pub one_slot: bool,
    /// The events drawn as objects.
    pub objects: usize,
}

impl Measured {
    /// The layout that lacks the fewest bytes, and what it lacks.
    fn nearest(&self) -> Option<(Tiles, Tiles)> {
        let behind = self.behind.map_or(0, |(_, bytes)| bytes);
        self.layouts
            .iter()
            .map(|room| (*room, self.takes.over(room)))
            .min_by_key(|(_, over)| over.bytes(behind))
    }

    fn lacks(&self) -> usize {
        let behind = self.behind.map_or(0, |(_, bytes)| bytes);
        self.nearest().map_or(0, |(_, over)| over.bytes(behind))
    }

    fn counted(&self, tiles: &Tiles) -> Counted {
        Counted {
            ground: tiles.ground * 8 / self.ground_bits.max(1),
            sprites: tiles.sprites,
            above: tiles.above,
            panorama: self
                .behind
                .filter(|(what, _)| *what == PANORAMA)
                .map(|_| tiles.behind),
            shades: self
                .behind
                .filter(|(what, _)| *what != PANORAMA)
                .map(|_| tiles.behind),
        }
    }
}

/// The third layer when it is a panorama's.
pub const PANORAMA: &str = "panorama";
/// And when it is the shades'.
pub const SHADES: &str = "shades";

/// One conversion of the map.
#[derive(Clone, Debug)]
pub struct Attempt {
    pub on: BTreeSet<Strategy>,
    pub said: Said,
    /// What it took, or why its layers did not convert.
    pub result: Result<Measured, Refusal>,
}

/// Why a map's layers did not convert, and what they tried first, by its name
/// in the report.
#[derive(Clone, Debug)]
pub struct Refusal {
    pub why: String,
    pub tried: Vec<(String, String)>,
}

/// What a map's conversion writes down as it goes.
#[derive(Debug, Default)]
pub struct Journal {
    pub attempts: RefCell<Vec<Attempt>>,
    skipped: RefCell<BTreeMap<Strategy, String>>,
    /// What the map was asked with: the tiles of its small pictures, and
    /// whether it shows battle animations.
    pub asked: Cell<(usize, bool)>,
    /// The conversion that came nearest to a cache, when the still drawings
    /// were more than one can name.
    past_a_cache: RefCell<Option<PastACache>>,
}

/// The still drawings a conversion would have asked a cache for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastACache {
    /// The names it would take: a drawing each, and for a character a route
    /// turns all its poses.
    pub names: usize,
    /// The drawings its still events show without being turned.
    pub shown: usize,
    /// The events a route turns, by RM2k id.
    pub turned: Vec<i32>,
    /// The names there are.
    pub most: usize,
}

impl PastACache {
    /// "135 names, 80 for what they show and 55 for the poses of …".
    fn text(&self) -> String {
        let more = match self.names - self.shown {
            0 => String::new(),
            n => format!(
                ", {} for the drawings they show and {n} for the other poses of the characters a route \
                 turns, all of whose twelve it names (events {})",
                self.shown,
                listed(self.turned.iter().map(i32::to_string))
            ),
        };
        format!("{} names{more}, and there are {}", self.names, self.most)
    }
}

impl Journal {
    /// Why `strategy` was not tried, from whoever skips it. The last one
    /// that says so is heard, and only of one no conversion was made with.
    pub fn skip<S: Into<String>>(&self, strategy: Strategy, why: S) {
        self.skipped.borrow_mut().insert(strategy, why.into());
    }

    /// That a cache was not tried because the map's still events ask it for
    /// more names than it has.
    pub fn too_many_for_a_cache(&self, asked: PastACache) {
        let mut fewest = self.past_a_cache.borrow_mut();
        if fewest.as_ref().is_none_or(|f| asked.names < f.names) {
            *fewest = Some(asked);
        }
    }
}

// --- the report ---------------------------------------------------------

/// The report, as the converter puts it in `degradations.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub stats: Stats,
    /// What is in the way.
    pub problem: Vec<String>,
    /// What asks for the sprite tiles, the largest first, with a slot for
    /// each drawing.
    pub sprites_asked_by: Vec<Asks>,
    pub strategies_tried: Vec<Tried>,
    pub strategies_that_do_not_apply: Vec<Tried>,
    pub ways_out: Vec<WayOut>,
    /// Every event the rest names, by id, as RPG Maker's editor would.
    #[serde(deserialize_with = "by_id")]
    pub events: BTreeMap<i32, String>,
}

/// A map by number out of JSON, whose keys are text: serde reads them as
/// numbers on its own, but not under a `flatten`, which the converter's
/// `LeftOut` has.
fn by_id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<i32, String>, D::Error> {
    let named = BTreeMap::<String, String>::deserialize(d)?;
    let number = |(id, name): (String, String)| Ok((id.parse().map_err(D::Error::custom)?, name));
    named.into_iter().map(number).collect()
}

/// What the map is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub width: i32,
    pub height: i32,
    pub chipset: String,
    pub panorama: Option<String>,
    pub loops: bool,
    /// An open cell near its middle, to look at it from.
    pub open_cell: (i32, i32),
    pub events: usize,
    /// The ones the console's RAM has no room for, left out before anything.
    pub events_left_out_for_ram: usize,
    /// The ones that go as sprites, with the map as it is first converted.
    pub events_as_sprites: usize,
    /// The ones painted into the map or drawn into its ground.
    pub events_in_the_map: usize,
    /// How the nearest conversion was: the console's mode, and the bits of a
    /// ground's tile.
    pub snes_mode: Option<u8>,
    pub ground_bits: Option<usize>,
}

/// A count of tiles of each kind.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Counted {
    pub ground: usize,
    pub sprites: usize,
    pub above: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panorama: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shades: Option<usize>,
}

impl Counted {
    fn kinds(&self) -> impl Iterator<Item = (&'static str, usize)> {
        [
            ("ground tiles", Some(self.ground)),
            ("sprite tiles", Some(self.sprites)),
            ("tiles above the hero", Some(self.above)),
            ("panorama tiles", self.panorama),
            ("shade tiles", self.shades),
        ]
        .into_iter()
        .filter_map(|(what, n)| Some((what, n?)))
    }

    /// "926 ground tiles, 1280 sprite tiles and 280 tiles above the hero".
    fn text(&self) -> String {
        listed(self.kinds().map(|(what, n)| format!("{n} {what}")))
    }

    /// The same without what is nothing.
    fn text_of_some(&self) -> String {
        let some = self.kinds().filter(|(_, n)| *n > 0);
        listed(some.map(|(what, n)| format!("{n} {what}")))
    }
}

/// One sheet's drawings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asks {
    pub what: String,
    pub sprite_tiles: usize,
    pub drawings: usize,
    pub events: Vec<i32>,
}

/// A strategy, tried or not.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tried {
    pub strategy: String,
    pub what: String,
    /// Why it was not enough, or why it was not tried.
    pub why: String,
    /// The others that were on in the same conversion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub together_with: Vec<String>,
    /// What the map took so, the nearest layout, and what it lacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<Counted>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearest_layout: Option<Counted>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_by: Option<Counted>,
    /// The events it did not take, by why, the ones that ask for the most
    /// sprite tiles first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events_not_taken: Vec<Group>,
    pub explained_in: String,
}

/// The events a strategy did not take for one same reason.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub why: String,
    /// The tiles of the drawings only they show, with a slot for each.
    pub sprite_tiles_only_theirs: usize,
    pub events: Vec<i32>,
}

/// Something somebody can do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WayOut {
    /// In a few words: what `advocate build` ends with.
    pub what: String,
    /// The key, or the edit and its file.
    pub how: String,
    /// What is known it changes, and what was not worked out.
    pub gives: String,
    pub explained_in: String,
}

impl WayOut {
    /// The one there always is: to go without the map, and not wait for the
    /// build to try it.
    pub fn excluded(map: i32) -> WayOut {
        WayOut {
            what: "leave the map out on purpose".to_string(),
            how: format!("`{map}` in `excluded`, under `[maps]` in advocate.toml"),
            gives:
                "the build stops trying it, which is slow. The game goes without the map as now: a \
                    teleport there shows a message box instead"
                    .to_string(),
            explained_in: page("divergences/a-teleport-to-a-map-not-carried.html"),
        }
    }
}

/// What the report needs that only the caller knows: the map as the game has
/// it, and what it would do with the keys the project does not have.
pub struct Subject {
    pub map: i32,
    pub stats: Stats,
    /// Each event as the editor names it.
    pub events: BTreeMap<i32, String>,
    /// Why each event drawn is not painted, every reason it has, together:
    /// what [`crate::decor::considered`] says. And whether the only one is
    /// its pages, with the switches and the like they come and go with.
    pub not_decorative: Vec<Undecorated>,
    /// The events a key that is off could take, by the key.
    pub could: Vec<Could>,
    /// The common events that move or flash "this event", as the editor
    /// names them: one is enough for no still event to be drawn into the
    /// ground, since whoever calls it may be any.
    pub anyone: Vec<String>,
}

/// Events of one same set of reasons.
#[derive(Clone, Debug)]
pub struct Undecorated {
    pub why: String,
    pub events: Vec<i32>,
    /// What an edit of the map could do about it, if the one reason they
    /// have is one an edit takes away.
    pub edit: Option<String>,
}

/// Events a strategy that is off could take.
#[derive(Clone, Debug)]
pub struct Could {
    pub strategy: Strategy,
    /// The key of `[graphics]` that turns it on.
    pub key: &'static str,
    pub events: Vec<i32>,
}

fn listed(items: impl Iterator<Item = String>) -> String {
    let items: Vec<String> = items.collect();
    match items.as_slice() {
        [] => "nothing".to_string(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The most tiles any of the layouts of a conversion has above the hero.
fn most_above(m: &Measured) -> usize {
    m.layouts.iter().map(|l| l.above).max().unwrap_or(0)
}

fn events(n: usize) -> String {
    format!("{n} event{}", if n == 1 { "" } else { "s" })
}

fn drawings(n: usize) -> String {
    format!("{n} drawing{}", if n == 1 { "" } else { "s" })
}

/// The sheet a drawing is cut from, as the game has it: the ChipSet's tiles
/// together, and a translucent one's, which is drawn blended with its cell, so
/// a drawing for each place, by its CharSet.
fn sheet_of(name: &str) -> String {
    use crate::sprites::split::TILE_PREFIX;
    let base = crate::events::unbaked(name);
    if base.starts_with(TILE_PREFIX) {
        "tiles of the ChipSet, as 32x32 objects".to_string()
    } else if crate::events::blended(&(name.to_string(), 0)) {
        format!("CharSet {base}, translucent: blended with its cell, a drawing for each place")
    } else {
        format!("CharSet {base}")
    }
}

fn page(of: &str) -> String {
    format!("{BOOK}{of}")
}

/// The report of a map that did not fit, out of what its conversion wrote
/// down in `journal`. `error` is why it converted in no way, if so.
pub fn report(subject: Subject, journal: &Journal, error: Option<&str>) -> Report {
    let attempts = journal.attempts.borrow();
    let skipped = journal.skipped.borrow();
    Writer {
        subject,
        attempts: &attempts,
        skipped: &skipped,
        past_a_cache: journal.past_a_cache.borrow().clone(),
        error,
    }
    .write()
}

struct Writer<'a> {
    subject: Subject,
    attempts: &'a [Attempt],
    skipped: &'a BTreeMap<Strategy, String>,
    past_a_cache: Option<PastACache>,
    error: Option<&'a str>,
}

impl Writer<'_> {
    fn measured(&self) -> impl Iterator<Item = (&Attempt, &Measured)> {
        self.attempts
            .iter()
            .filter_map(|a| Some((a, a.result.as_ref().ok()?)))
    }

    /// The conversion with nothing but the map as it is.
    fn plain(&self) -> Option<(&Attempt, &Measured)> {
        self.measured()
            .find(|(a, _)| a.on.is_empty())
            .or_else(|| self.measured().next())
    }

    fn nearest(&self) -> Option<(&Attempt, &Measured)> {
        self.measured().min_by_key(|(_, m)| m.lacks())
    }

    /// The drawings only `events` show, and their tiles.
    fn only_theirs(&self, events: &[i32]) -> (usize, usize) {
        let events: BTreeSet<i32> = events.iter().copied().collect();
        let n = self.plain().map_or(0, |(_, m)| {
            m.drawings
                .iter()
                .filter(|d| !d.events.is_empty() && d.events.is_subset(&events))
                .count()
        });
        (n, n * SLOT_TILES)
    }

    fn groups(&self, refused: impl Iterator<Item = (String, Vec<i32>)>) -> Vec<Group> {
        let mut groups: Vec<Group> = refused
            .filter(|(_, events)| !events.is_empty())
            .map(|(why, mut events)| {
                events.sort_unstable();
                events.dedup();
                Group {
                    why,
                    sprite_tiles_only_theirs: self.only_theirs(&events).1,
                    events,
                }
            })
            .collect();
        groups.sort_by_key(|g| {
            (
                std::cmp::Reverse(g.sprite_tiles_only_theirs),
                std::cmp::Reverse(g.events.len()),
                g.why.clone(),
            )
        });
        groups
    }

    fn write(self) -> Report {
        let mut tried = Vec::new();
        let mut not = Vec::new();
        if let Some((_, m)) = self.plain().filter(|(a, _)| a.on.is_empty()) {
            tried.push(Tried {
                strategy: "as-it-is".to_string(),
                what: "a sprite slot for each drawing, and every tile of the ground at 8 bits"
                    .to_string(),
                explained_in: page("internals/vram.html"),
                ..self.weighed(m, &BTreeSet::new(), None)
            });
        }
        for &strategy in Strategy::ALL {
            let (was, entry) = self.strategy(strategy);
            if was {
                tried.push(entry);
            } else {
                not.push(entry);
            }
        }
        self.ways(&mut tried, &mut not);
        let mut stats = self.subject.stats.clone();
        if let Some((_, m)) = self.plain() {
            stats.events_as_sprites = m.objects;
        }
        if let Some((a, m)) = self.nearest() {
            stats.snes_mode = Some(match m.way {
                Some(Way::Mode1) => 1,
                Some(Way::Veiled) => 1,
                _ if m.ground_bits == 4 || m.behind.is_some_and(|(what, _)| what == SHADES) => 1,
                _ => 3,
            });
            stats.ground_bits = Some(m.ground_bits);
            let taken: BTreeSet<i32> = a.said.values().flat_map(|s| s.took.clone()).collect();
            stats.events_in_the_map = taken.len();
        }
        let mut report = Report {
            stats,
            problem: self.problem(),
            sprites_asked_by: self.asks(),
            strategies_tried: tried,
            strategies_that_do_not_apply: not,
            ways_out: self.ways_out(),
            events: BTreeMap::new(),
        };
        let groups = report
            .strategies_tried
            .iter()
            .chain(&report.strategies_that_do_not_apply)
            .flat_map(|t| &t.events_not_taken)
            .flat_map(|g| g.events.iter().copied());
        let asks = report.sprites_asked_by.iter();
        let named: BTreeSet<i32> = groups
            .chain(asks.flat_map(|a| a.events.iter().copied()))
            .collect();
        report.events = named
            .into_iter()
            .filter_map(|id| Some((id, self.subject.events.get(&id)?.clone())))
            .collect();
        report
    }

    /// What `measured` took against the nearest layout, with the others that
    /// were `on` beside `this`.
    fn weighed(&self, m: &Measured, on: &BTreeSet<Strategy>, this: Option<Strategy>) -> Tried {
        let Some((room, over)) = m.nearest() else {
            return Tried {
                why: "the console has no layout for it".to_string(),
                ..Tried::default()
            };
        };
        let (takes, room, over) = (m.counted(&m.takes), m.counted(&room), m.counted(&over));
        let slot = if m.one_slot {
            "with a single slot, which is the least a cache has, "
        } else {
            ""
        };
        Tried {
            why: format!(
                "{slot}it takes {}, and the nearest layout has {}: short by {}",
                takes.text(),
                room.text(),
                over.text_of_some()
            ),
            together_with: on
                .iter()
                .filter(|s| Some(**s) != this)
                .map(|s| s.slug().to_string())
                .collect(),
            takes: Some(takes),
            nearest_layout: Some(room),
            short_by: Some(over),
            ..Tried::default()
        }
    }

    /// Whether `strategy` was tried, and what it says.
    fn strategy(&self, strategy: Strategy) -> (bool, Tried) {
        let entry = Tried {
            strategy: strategy.slug().to_string(),
            what: strategy.what().to_string(),
            explained_in: page(strategy.page()),
            ..Tried::default()
        };
        // A conversion made with it: the one it left nearest. One where it
        // turned out to do nothing says why, and is no trial.
        let idle = |a: &&(&Attempt, &Measured)| {
            let said = a.0.said.get(&strategy);
            said.is_none_or(|s| s.not_here.is_none())
        };
        let with: Vec<(&Attempt, &Measured)> = self
            .measured()
            .filter(|(a, _)| a.on.contains(&strategy))
            .collect();
        if let Some((a, m)) = with.iter().filter(idle).min_by_key(|(_, m)| m.lacks()) {
            let weighed = self.weighed(m, &a.on, Some(strategy));
            return (
                true,
                Tried {
                    strategy: entry.strategy,
                    what: entry.what,
                    explained_in: entry.explained_in,
                    ..weighed
                },
            );
        }
        // One tried whose layers did not convert.
        let failed = self.attempts.iter().rev().find_map(|a| {
            let no = a.result.as_ref().err()?;
            if a.on.contains(&strategy) {
                return Some(format!("the map's layers did not convert: {}", no.why));
            }
            let mut inside = no.tried.iter();
            Some(inside.find(|(s, _)| s == strategy.slug())?.1.clone())
        });
        if let Some(why) = failed {
            return (true, Tried { why, ..entry });
        }
        // One that says what it did with each event: in the nearest
        // conversion, which is the one worth improving.
        let said = self
            .nearest()
            .into_iter()
            .chain(self.measured())
            .find_map(|(a, _)| a.said.get(&strategy));
        if let Some(said) = said {
            return self.answered(strategy, said, entry);
        }
        if let (Strategy::Cache, Some(past)) = (strategy, self.no_cache()) {
            let why = format!("its still events ask it for {}", past.text());
            return (false, Tried { why, ..entry });
        }
        if let Some(why) = self.skipped.get(&strategy) {
            return (
                false,
                Tried {
                    why: why.clone(),
                    ..entry
                },
            );
        }
        let why = if self.measured().next().is_none() {
            "not reached: the map's layers did not convert, which comes before".to_string()
        } else {
            UNSAID.to_string()
        };
        (false, Tried { why, ..entry })
    }

    fn answered(&self, strategy: Strategy, said: &Answer, entry: Tried) -> (bool, Tried) {
        let could = self.subject.could.iter().find(|c| c.strategy == strategy);
        if let Some(why) = &said.not_here {
            let more = could.filter(|c| !c.events.is_empty()).map_or(String::new(), |c| {
                let (n, tiles) = self.only_theirs(&c.events);
                format!(
                    "; with `[graphics] {}` it could take {}, whose {} only they show ask for {tiles} sprite tiles",
                    c.key,
                    events(c.events.len()),
                    drawings(n)
                )
            });
            return (
                false,
                Tried {
                    why: format!("{why}{more}"),
                    ..entry
                },
            );
        }
        if let Some(did) = &said.did {
            return (
                true,
                Tried {
                    why: format!("{did}, and it is not enough"),
                    ..entry
                },
            );
        }
        let mut refused: Vec<(String, Vec<i32>)> = said
            .refused
            .iter()
            .map(|(why, ids)| {
                let mut why = why.clone();
                if why == crate::posed::NAMES_ANYONE {
                    let who = listed(self.subject.anyone.iter().cloned());
                    why.push_str(&format!(
                        ", and one is enough for no still event of the game to be taken: {who}"
                    ));
                }
                (why, ids.clone())
            })
            .collect();
        if strategy == Strategy::Decorative {
            let rest = self.subject.not_decorative.iter();
            refused.extend(rest.map(|u| (u.why.clone(), u.events.clone())));
        }
        let groups = self.groups(refused.into_iter());
        let left: BTreeSet<i32> = groups.iter().flat_map(|g| g.events.clone()).collect();
        // The first ones here; every one in `events_not_taken`.
        let mut why = if said.took.is_empty() {
            "it took no event".to_string()
        } else {
            format!("it took {}, and it is not enough", events(said.took.len()))
        };
        if !left.is_empty() {
            let said = groups.iter().take(3).map(|g| {
                format!(
                    "{} because {} ({} sprite tiles only theirs)",
                    g.events.len(),
                    g.why,
                    g.sprite_tiles_only_theirs
                )
            });
            let more = match groups.len().saturating_sub(3) {
                0 => String::new(),
                n => format!("; and {n} more reason(s), in `events_not_taken`"),
            };
            why.push_str(&format!(
                "; {} it did not: {}{more}",
                events(left.len()),
                said.collect::<Vec<_>>().join("; ")
            ));
        }
        (
            !said.took.is_empty(),
            Tried {
                why,
                events_not_taken: groups,
                ..entry
            },
        )
    }

    /// The ways of showing the panorama: the ones the nearest conversion
    /// tried, and the ones it did not.
    fn ways(&self, tried: &mut Vec<Tried>, not: &mut Vec<Tried>) {
        let entry = |way: &str, why: String| Tried {
            strategy: format!("panorama-{way}"),
            what: Way::from_name(way)
                .map_or("the panorama another way", Way::what)
                .to_string(),
            why,
            explained_in: page(WAYS_PAGE),
            ..Tried::default()
        };
        let Some((_, m)) = self.nearest() else {
            // The layers did not convert: the ways are in the refusal.
            let refused = self.attempts.iter().find_map(|a| a.result.as_ref().err());
            for (name, why) in refused.iter().flat_map(|no| &no.tried) {
                if let Some(way) = name.strip_prefix("panorama-") {
                    tried.push(entry(way, why.clone()));
                }
            }
            return;
        };
        let Some(way) = m.way else {
            not.push(Tried {
                strategy: "panorama-ways".to_string(),
                ..entry("", "the map shows no panorama".to_string())
            });
            return;
        };
        for said in &m.way_tried {
            let (name, why) = said.split_once(": ").unwrap_or(("", said));
            tried.push(entry(name, why.to_string()));
        }
        tried.push(Tried {
            strategy: format!("panorama-{}", way.name()),
            what: way.what().to_string(),
            explained_in: page(WAYS_PAGE),
            ..self.weighed(m, &BTreeSet::new(), None)
        });
        for (way, why) in &m.way_skipped {
            not.push(entry(way.name(), why.clone()));
        }
    }

    fn problem(&self) -> Vec<String> {
        let mut out = Vec::new();
        let Some((nearest, m)) = self.nearest() else {
            out.push(format!(
                "the map's layers do not convert: {}",
                self.error.unwrap_or("nothing says why")
            ));
            return out;
        };
        // A kind no conversion brought under what any layout has is in the
        // way on its own, whatever is done with the others.
        let all: Vec<&Measured> = self.measured().map(|(_, m)| m).collect();
        type Kind = (&'static str, fn(&Tiles) -> usize);
        let kinds: [Kind; 4] = [
            ("its ground", |t| t.ground),
            ("its sprites", |t| t.sprites),
            ("its layer above the hero", |t| t.above),
            ("its panorama or its shades", |t| t.behind),
        ];
        for (name, of) in kinds {
            // Against its own layouts, which are not every conversion's.
            let blocked = all.iter().all(|m| {
                let most = m.layouts.iter().map(of).max().unwrap_or(0);
                of(&m.takes) > most
            });
            if !blocked {
                continue;
            }
            let least = all.iter().min_by_key(|m| of(&m.takes)).expect("measured");
            let most = least.layouts.iter().map(of).max().unwrap_or(0);
            let units = if name == "its ground" {
                8 / least.ground_bits.max(1)
            } else {
                1
            };
            out.push(format!(
                "{name} alone cannot go in: {} tiles at the least, of every way tried, and no layout has \
                 room for more than {}. Making room elsewhere does not help",
                of(&least.takes) * units,
                most * units
            ));
        }
        let (takes, on) = (m.counted(&m.takes), &nearest.on);
        if out.is_empty() {
            out.push(
                "nothing is too much on its own, but no VRAM layout holds the map's ground, sprites and \
                 layer above at once"
                    .to_string(),
            );
        }
        if let Some(past) = self.no_cache() {
            out.push(format!(
                "a cache of slots, which gives one only to what is in view, was not tried: its still events \
                 ask it for {}. Whether the map would fit with one was not worked out",
                past.text()
            ));
        }
        if let Some((room, over)) = m.nearest() {
            let with = if on.is_empty() {
                "as it is".to_string()
            } else {
                let on = on.iter().map(|s| s.slug().to_string());
                format!("with {}", listed(on))
            };
            out.push(format!(
                "the nearest it came, {with}: it takes {}{}, the layout has {}, so it is short by {}",
                takes.text(),
                if m.one_slot { " with a single slot of the cache" } else { "" },
                m.counted(&room).text(),
                m.counted(&over).text_of_some()
            ));
        }
        if let Some((_, plain)) = self.plain() {
            out.extend(self.layers_asked(plain));
            let slots = plain.drawings.len();
            out.push(format!(
                "with a slot for each drawing its sprites are {}: {slots} drawings of {SLOT_TILES} tiles \
                 each{}{}",
                plain.takes.sprites,
                match plain.pictures {
                    0 => String::new(),
                    n => format!(", {n} of pictures"),
                },
                match plain.animation {
                    0 => String::new(),
                    n => format!(", {n} of the battle animations' box"),
                },
            ));
        }
        out
    }

    /// The drawings a cache could not name, when that is why no conversion had
    /// one.
    fn no_cache(&self) -> Option<&PastACache> {
        let tried = self
            .attempts
            .iter()
            .any(|a| a.on.contains(&Strategy::Cache));
        self.past_a_cache.as_ref().filter(|_| !tried)
    }

    /// What the two layers took at each step of a conversion.
    fn layers_asked(&self, m: &Measured) -> Option<String> {
        if m.steps.len() < 2 {
            return None;
        }
        let units = 8 / m.ground_bits.max(1);
        let said = m
            .steps
            .iter()
            .map(|s| format!("{}, {} and {}", s.what, s.ground * units, s.above));
        Some(format!(
            "its ground and its layer above the hero, in tiles, as events are drawn into them: {}",
            said.collect::<Vec<_>>().join("; ")
        ))
    }

    fn asks(&self) -> Vec<Asks> {
        let Some((_, m)) = self.plain() else {
            return Vec::new();
        };
        let mut sheets: BTreeMap<String, (usize, BTreeSet<i32>)> = BTreeMap::new();
        let mut hero = 0;
        for d in &m.drawings {
            if d.events.is_empty() {
                hero += 1;
                continue;
            }
            let of = sheets.entry(sheet_of(&d.sheet)).or_default();
            of.0 += 1;
            of.1.extend(&d.events);
        }
        let mut out: Vec<Asks> = sheets
            .into_iter()
            .map(|(sheet, (n, events))| Asks {
                what: sheet,
                sprite_tiles: n * SLOT_TILES,
                drawings: n,
                events: events.into_iter().collect(),
            })
            .collect();
        let mut whole = |what: &str, tiles: usize, n: usize| {
            if tiles > 0 {
                out.push(Asks {
                    what: what.to_string(),
                    sprite_tiles: tiles,
                    drawings: n,
                    events: Vec::new(),
                });
            }
        };
        whole("the hero, and the event he turns", hero * SLOT_TILES, hero);
        whole("the map's small pictures", m.pictures, 0);
        whole("the battle animations' box", m.animation, 0);
        let said = m.drawings.len() * SLOT_TILES + m.pictures + m.animation;
        whole(
            "the timer, the weather, the events drawn with a ChipSet tile as 8x8 objects, and what \
             the bank's rows leave empty",
            m.takes.sprites.saturating_sub(said),
            0,
        );
        out.sort_by_key(|a| (std::cmp::Reverse(a.sprite_tiles), a.what.clone()));
        out
    }

    fn ways_out(&self) -> Vec<WayOut> {
        let mut out = Vec::new();
        let short = self
            .nearest()
            .and_then(|(_, m)| Some(m.nearest()?.1))
            .unwrap_or_default();
        // Its events, and its cells.
        let file = format!("maps/Map{:04}.json in the game's data/", self.subject.map);
        let cells = format!("maps/Map{:04}.tiles in the game's data/", self.subject.map);
        let unknown = "Whether the map fits then was not worked out: build it to know";
        for c in &self.subject.could {
            let (n, tiles) = self.only_theirs(&c.events);
            let map = self.subject.map;
            let what = format!("`[graphics] {}`", c.key);
            let how = format!(
                "`{} = true` under `[graphics]` in advocate.toml{}",
                c.key,
                if c.strategy == Strategy::Lowered {
                    String::new()
                } else {
                    format!(", or a list of maps with {map} in it")
                }
            );
            if c.events.is_empty() {
                if short.above > 0 {
                    out.push(WayOut {
                        what,
                        how,
                        gives: format!(
                            "{}, where that costs no colour. {unknown}",
                            c.strategy.what()
                        ),
                        explained_in: page(c.strategy.page()),
                    });
                }
                continue;
            }
            if short.sprites == 0 {
                continue;
            }
            out.push(WayOut {
                what,
                how,
                gives: format!(
                    "{} go into the map, and with them {} of {tiles} sprite tiles; the ground takes them. \
                     {unknown}",
                    events(c.events.len()),
                    drawings(n)
                ),
                explained_in: page(c.strategy.page()),
            });
        }
        if short.sprites > 0 {
            if let Some(past) = self.no_cache() {
                let turned = match past.turned.as_slice() {
                    [] => String::new(),
                    turned => format!(
                        "; or take out the routes that turn events {}, for whose characters it names all \
                         twelve poses: that is {} of the names",
                        listed(turned.iter().map(i32::to_string)),
                        past.names - past.shown
                    ),
                };
                out.push(WayOut {
                    what: format!(
                        "ask a cache of slots for at least {} still drawings fewer",
                        past.names - past.most
                    ),
                    how: format!(
                        "in {file}, have some of its still events draw what others do, or nothing: the same \
                         character, pose and direction is one drawing, whoever shows it{turned}"
                    ),
                    gives: format!(
                        "the cache, which has {} names and is asked for {}, is tried then. {unknown}",
                        past.most, past.names
                    ),
                    explained_in: page(Strategy::Cache.page()),
                });
            }
            let editable: Vec<(&String, &Undecorated)> = self
                .subject
                .not_decorative
                .iter()
                .filter_map(|u| Some((u.edit.as_ref()?, u)))
                .filter(|(_, u)| self.only_theirs(&u.events).0 > 0)
                .collect();
            if !editable.is_empty() {
                let all: Vec<i32> = editable
                    .iter()
                    .flat_map(|(_, u)| u.events.clone())
                    .collect();
                let mut edits: BTreeMap<&str, usize> = BTreeMap::new();
                for (edit, u) in &editable {
                    *edits.entry(edit.as_str()).or_default() += u.events.len();
                }
                let edits = edits
                    .iter()
                    .map(|(edit, n)| format!("for {n} of them, {edit}"));
                let (n, tiles) = self.only_theirs(&all);
                out.push(WayOut {
                    what: format!(
                        "make {} that do nothing a drawing and no more, to be painted into the map",
                        events(all.len())
                    ),
                    how: format!(
                        "in {file}, the events are among the ones of `events_not_taken` of `{}`: {}",
                        Strategy::Decorative.slug(),
                        edits.collect::<Vec<_>>().join("; ")
                    ),
                    gives: format!(
                        "`[graphics] decorative_events` can paint those {} into the map, and with them go \
                         {} of {tiles} sprite tiles; what they changed with is lost, and the ground takes \
                         them. {unknown}",
                        events(all.len()),
                        drawings(n)
                    ),
                    explained_in: page(Strategy::Decorative.page()),
                });
            }
            if !self.subject.anyone.is_empty() && self.kept_by_anyone() > 0 {
                out.push(WayOut {
                    what: "free its still events of the common event that moves \"this event\""
                        .to_string(),
                    how: format!(
                        "in db/commonevents.json in the game's data/, take out the commands that move or \
                         flash \"this event\" of the common events nobody calls, and in the others name \
                         the event, or move the command to the pages that call them: {}",
                        listed(self.subject.anyone.iter().cloned())
                    ),
                    gives: format!(
                        "`[graphics] baked_events` can then look at the map's still events, {} of which \
                         it does not today. How many it would take, and whether the map fits then, was \
                         not worked out",
                        self.kept_by_anyone()
                    ),
                    explained_in: page(Strategy::Still.page()),
                });
            }
            let most: Vec<String> = self
                .asks()
                .iter()
                .filter(|a| !a.events.is_empty())
                .take(3)
                .map(|a| {
                    format!(
                        "{}, {} tiles in {} for {}",
                        a.what,
                        a.sprite_tiles,
                        drawings(a.drawings),
                        events(a.events.len())
                    )
                })
                .collect();
            if !most.is_empty() {
                out.push(WayOut {
                    what: "take out, or make alike, the events that ask for the most sprite tiles"
                        .to_string(),
                    how: format!("in {file}: {}", most.join("; ")),
                    gives: format!(
                        "{SLOT_TILES} sprite tiles for each different drawing no event shows any more. \
                         {unknown}"
                    ),
                    explained_in: page("internals/vram.html#where-the-ceiling-is"),
                });
            }
        }
        if short.above > 0 {
            if let Some(step) = self.painted_above() {
                out.push(step);
            }
            let (least, most) = self
                .measured()
                .map(|(_, m)| (m.takes.above, most_above(m)))
                .min()
                .unwrap_or_default();
            let cap = if least > most {
                format!(
                    "at least {}, since the map takes {least} and no layout has more than {most} there, and \
                     nothing else helps before; ",
                    least - most
                )
            } else {
                String::new()
            };
            out.push(WayOut {
                what: "draw fewer different tiles above the hero".to_string(),
                how: format!(
                    "in {cells}, the cells of the upper layer, and of the lower one, whose ChipSet tile goes \
                     above him"
                ),
                gives: format!(
                    "how many 8x8 tiles fewer: {cap}{} for the layout it came nearest to. A tile used \
                     again, or mirrored, costs nothing. {unknown}",
                    short.above
                ),
                explained_in: page("internals/maps.html#what-goes-in-the-layer-above"),
            });
        }
        if short.ground > 0 {
            out.push(WayOut {
                what: "draw the ground with fewer different tiles".to_string(),
                how: format!("in {cells}"),
                gives: format!("a tile used again, or mirrored, costs nothing. {unknown}"),
                explained_in: page(Strategy::Fused.page()),
            });
        }
        if let Some((way, skipped)) = self.other_ways() {
            out.push(WayOut {
                what: "ask for another way of showing its panorama".to_string(),
                how: format!(
                    "{} = \"<way>\" under `[maps.panorama_ways]` in advocate.toml: {skipped}",
                    self.subject.map
                ),
                gives: format!(
                    "the panorama goes another way than {}, which the conversion settled on before it \
                     weighed the sprites. {unknown}",
                    way.name()
                ),
                explained_in: page(WAYS_PAGE),
            });
            out.push(WayOut {
                what: "take the panorama out of the map".to_string(),
                how: format!("in {file}, `parallax_flag`"),
                gives: format!(
                    "the panorama's tiles, and the layouts of a map without one. {unknown}"
                ),
                explained_in: page(WAYS_PAGE),
            });
        }
        out.push(WayOut::excluded(self.subject.map));
        out
    }

    /// How many events a common event that moves "this event" keeps as
    /// sprites.
    fn kept_by_anyone(&self) -> usize {
        let said = self
            .nearest()
            .and_then(|(a, _)| a.said.get(&Strategy::Still));
        said.and_then(|s| s.refused.get(crate::posed::NAMES_ANYONE))
            .map_or(0, Vec::len)
    }

    /// The events painted above the hero, when they ask for some of that
    /// layer.
    fn painted_above(&self) -> Option<WayOut> {
        let (_, m) = self.nearest()?;
        let step = m.steps.iter().position(|s| s.what == PAINTED)?;
        let more = m.steps[step].above.saturating_sub(m.steps[step - 1].above);
        let painted = &m.painted_above;
        if more == 0 || painted.is_empty() {
            return None;
        }
        Some(WayOut {
            what: "paint fewer events above the hero".to_string(),
            how: format!(
                "{} are painted there: ids {}. In maps/Map{:04}.json in the game's data/, put some on a `layer` \
                 below, or take them out; or list the maps `[graphics] decorative_events` is for, without \
                 this one",
                events(painted.len()),
                listed(painted.iter().map(i32::to_string)),
                self.subject.map
            ),
            gives: format!(
                "they add {more} of the {} tiles above the hero. Without painting them they are sprites \
                 again. Whether the map fits then was not worked out: build it to know",
                m.takes.above
            ),
            explained_in: page(Strategy::Decorative.page()),
        })
    }

    /// The way the panorama went, and the ones not tried because of it.
    fn other_ways(&self) -> Option<(Way, String)> {
        let (_, m) = self.nearest()?;
        let way = m
            .way
            .filter(|_| m.behind.is_some_and(|(what, _)| what == PANORAMA))?;
        let others: Vec<&str> = m
            .way_skipped
            .iter()
            .filter(|(_, why)| why == Way::NOT_NEEDED)
            .map(|(w, _)| w.name())
            .collect();
        (!others.is_empty()).then(|| (way, format!("{} was not tried", others.join(", "))))
    }
}

/// The step where the decorative events are painted: see [`Step`].
pub const PAINTED: &str = "with its decorative events painted";
