//! A whole map, as the cartridge carries it: its layers, the events baked
//! into them, its characters as objects and the extras at the end of their
//! bank, its blocks and where the hero starts.
//!
//! It is the one place that needs both halves of colour memory at once:
//! baking an event takes a sprite into the upper layer, and it is only
//! done if the layers' split of colour memory does not move —and undone if
//! the object palettes had to lend that event someone else's colours—.

use crate::answer::{self, Kind};
use crate::background::blocks::Blocks;
use crate::background::layers::MAX_TILES;
use crate::background::Converted;
use crate::baking::{self, bakeable};
use crate::bands::{band_palette, BandColors};
use crate::decor::{self, Decoration, Obstacle};
use crate::events::{
    changes_graphic, collect_npcs, dressed_by_routes, events, follow_facing, follow_steps, Event,
};
use crate::fail::{Bad, Result};
use crate::game::Game;
use crate::layers::{self as stage_layers, Settled};
use crate::moves::{moves, seen_poses, walks_by_itself, Animate, Moves, ScannedPage};
use crate::report::{
    self, Answer, Attempt, Drawing, Journal, Measured, Refusal, Said, Step, Strategy, Tiles,
};
use crate::request::LayersRequest;
use crate::sheets::Drawer;
use crate::sprites::bank::{build_characters, pose_bank, Slot, SlotPose};
use crate::sprites::cache::{keys, peak, Wants, BLOCKS, CACHE_MAX, STILLS_MAX};
use crate::sprites::character::{
    all_poses, block_tile, character_palette, nearest, pose_tiles, sheet, slot_block,
    sprite_colors, Key, INITIAL_POSE, OBJ_COLORS, OBJ_PALETTES, OBJ_ROW,
};
use crate::sprites::extras::{
    lend_pictures, look_colors, look_with_room, map_animation, picture_of_image, rain_drops,
    sand_grains, spare_columns, spare_squares, tile_looks, timer_digits, timer_looks, timer_mask,
    Image, Lent, TimerLook, BLOCK_ROW, RAIN_COLORS, RAIN_TILES, TIMER_GLYPHS,
};
use crate::sprites::npc::{
    map_poses, map_poses_walking, pin_walkers, pose_facings, Graphic, Npc, NPC_MAX,
};
use crate::sprites::share::{share_slots, Sharer, SHARED_MAX};
use crate::sprites::split::{
    deal_high, deal_mixed, drawable_with_stains, fit_mixed, join_two, palette_mixed,
    poses_that_help, Ask, Joined, Split, MIXED_FIRST, TILE_PREFIX,
};
use crate::stage::Files;
use crate::substitutions::{substitute, Answer as SubstitutionAnswer, Triple};
use crate::waits::{self, apart, worth, Over, Seat, Waits, Worth};
use adeleine::{lab_distance, Color};
use rm2k_render::picture;
use rm2k_rules::chipset::passability_table;
use rm2k_rules::passability::ALL;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

/// The `ShowPicture` pictures this map carries, already decided and cut:
/// their names, for the notes; how many objects; their tiles; and how many
/// sprite palettes they share, from the top.
#[derive(Clone, Debug, Default)]
pub struct PictureAsked {
    pub name: String,
    pub objects: usize,
    pub image: Image,
    pub palettes: usize,
    /// What lets them go in a character's palette: see
    /// [`crate::request::PictureLend`].
    pub lend: Option<crate::request::PictureLend>,
    /// Whether some of them go as a band of BG2: see
    /// [`crate::request::Picture::bands`].
    pub bands: bool,
    /// Whether one of them is a shadow: see
    /// [`crate::request::Picture::shadow`].
    pub shadow: bool,
    /// The same pictures in fewer palettes, from the most to the fewest: see
    /// [`picture_way`].
    pub fewer: Vec<PictureAsked>,
}

impl PictureAsked {
    /// The fewest palettes they can be drawn in: what the rest of the map
    /// leaves them, if it can choose. What it leaves over that is theirs too.
    fn fewest(&self) -> usize {
        self.fewer.last().unwrap_or(self).palettes
    }

    /// Whether some of them, in some way, may go in a character's palette.
    fn lends(&self) -> bool {
        self.lend.is_some() || self.fewer.iter().any(PictureAsked::lends)
    }
}

/// What the cartridge decided about a map, and what other domains answered
/// about it.
#[derive(Clone, Debug, Default)]
pub struct MapRequest {
    pub map: i32,
    /// The names the port gives some graphics, by `(event id, page id)`.
    pub names: BTreeMap<(i32, i32), String>,
    /// Whether a test starts in this map: an empty event goes first.
    pub test_event: bool,
    /// The actors that can lead the party, in order: the first is who
    /// leads when the game starts.
    pub leaders: Vec<i32>,
    /// What the event compiler's scan answered of this map: its pages
    /// —who walks and who turns comes from them, see [`crate::moves`]—
    /// and the graphics routes change to, in the order the bytecode
    /// numbers them.
    pub pages: Vec<ScannedPage>,
    pub route_graphics: Vec<Key>,
    /// Those of `route_graphics` that only the hero ever shows —no route
    /// gives them to an event—: they can share the leaders' palette with
    /// colours of their own, like a leader. See `drawable_npcs`.
    pub hero_graphics: BTreeSet<Key>,
    /// Those of `hero_graphics` the hero himself can be given —not a
    /// `ChangeSpriteAssociation`'s on an actor who never leads—: with no
    /// leader drawn, block 0 of the sprite bank is still his if one of them
    /// is drawn. See `slots` in [`map`].
    pub hero_takes: BTreeSet<Key>,
    /// The events someone other than the map's pages sends walking: a test
    /// page's route.
    pub also_walk: BTreeSet<usize>,
    /// The System picture, if the cartridge carries the timer in this map.
    pub timer: Option<PathBuf>,
    /// The fewest colours its digits may be drawn with: see
    /// [`timer_looks`].
    pub timer_min_colors: usize,
    pub rain: bool,
    /// Whether some page can make it rain on this map —the converter's
    /// `rain_reach`—, where `rain` carries the drops on every map of a game
    /// that sets rain anywhere. A drop drawn with a colour not its own is
    /// only weighed here: see [`loses_more`].
    pub rain_falls: bool,
    /// The sandstorm: `None` when the cartridge has none —missing or
    /// null—, and otherwise whether this map carries its grains, which go
    /// only where it can blow.
    pub sand: Option<bool>,
    pub picture: Option<PictureAsked>,
    /// When `picture` carries the pictures of the common events the map
    /// runs a copy of —see the event compiler's `with_test_event`—, the
    /// map's own without them: what goes in instead when theirs cost the
    /// map anything. None when there are no such copies; `Some(None)` when
    /// the map has no pictures of its own.
    pub picture_own: Option<Option<PictureAsked>>,
    /// The map's with the ones that stay still over it and are not part of
    /// it, which the converter's `map_pictures` leaves to the objects: with
    /// the copies' too, if there are some, and then without them. The first
    /// that costs the map nothing goes in instead of `picture` —and the one
    /// without the copies', only where the copies' do not go in by
    /// themselves—. Empty when there are none. See [`convert`].
    pub picture_tries: Vec<PictureAsked>,
    /// The map's place titles alone —those of `picture` that go as bands
    /// of BG2—, when it has other pictures too: what goes in when all of
    /// them do not fit, before none. See [`convert_fitting_as_asked`].
    pub picture_title: Option<PictureAsked>,
    /// `picture` and, besides, the ones the background layer carries if
    /// they do not go in here, with the map hidden: what goes in only if it
    /// costs the map nothing. Empty when there are no such ones. With
    /// `picture_tries`, two: with those too, and without them, which goes in
    /// only where they did not. See [`convert`].
    pub picture_over_map: Vec<PictureAsked>,
    /// The map's pictures again, the ones that are never up together in the
    /// same tiles of the bank, which are uploaded as each is shown: what goes
    /// in when all of them at once do not. `picture` so, and `picture_own` so
    /// if it is asked: either is none if it saves nothing. See
    /// [`with_turns`].
    pub picture_turns: Vec<Option<PictureAsked>>,
    /// The sets of the common events' small pictures, which go up beside the
    /// map's bank when they are shown: how many tiles and sprite palettes each
    /// needs at the least. See [`palettes_kept`].
    pub common_sets: Vec<(usize, usize)>,
    /// The common events' small pictures the game's project puts before a
    /// character's colours —its `[graphics] hud`—, a health in a corner: how
    /// many tiles past the bank —the inn's gold window's too, where a page
    /// opens one— and how many sprite palettes the largest set of them needs.
    /// See [`convert`].
    pub hud: Option<(usize, usize)>,
    /// Set by the conversion itself, never by the caller: `hud` gets its
    /// palettes and its tiles before the rest. See [`HudKept`].
    pub hud_kept: Option<HudKept>,
    /// Whether some page of the map can draw a battle animation.
    pub battle_animation: bool,
    /// Whether some page of the map opens an inn's gold window, which takes
    /// a sprite palette of its own above the characters' —see `arrow_obj`
    /// in rm2k-snes-mapdata—: when they take them all, two of them share
    /// one. See [`crate::sprites::split::join_two`].
    pub gold_window: bool,
    /// The characters that appear in no other map of the cartridge.
    pub singles: HashSet<Key>,
    pub weights: BTreeMap<String, i64>,
    /// Which dither a translucent CharSet is drawn with, if one is.
    pub dither: String,
    /// The `TileSubstitution`s that can run in this map —its events' and
    /// its test pages'—, whose blocks are built before any page compiles;
    /// and the common events', which are only translated: a `CallEvent`
    /// can bring them into any map. See [`crate::substitutions`].
    pub substitutions: Vec<Triple>,
    pub common_substitutions: Vec<Triple>,
    /// The VRAM layouts the cartridge can give a map, as `(background
    /// tiles, sprite tiles, upper tiles)`. A map that fits none of them is
    /// converted again with still events sharing slots; empty, never.
    pub layouts: Vec<(usize, usize, usize)>,
    /// The layouts for a map whose shades go in BG3, in the order they are
    /// tried: [`crate::request::ShadeLayout`]. Empty, the cartridge has
    /// none, and a map's shades are not drawn.
    pub shade: Vec<crate::request::ShadeLayout>,
    /// The colour-memory entries the message window takes after the
    /// backdrop: the background starts after them. See
    /// [`crate::background::layers::cgram_reserved`].
    pub window_colors: usize,
    /// Whether the map's panorama is shown, and in how many tiles: see
    /// [`crate::request::LayersRequest`].
    pub panorama: Option<crate::request::PanoramaBudget>,
    /// Set by the conversion itself, never by the caller: the background
    /// is drawn with at most this many tiles. See [`convert`].
    pub fuse_tiles: Option<usize>,
    /// The layouts for the map with its ground at 4 bits, in mode 1, if it
    /// does not fit [`MapRequest::layouts`] at 8, its background in the same
    /// units of 64 bytes; empty, it may not go so. See [`four_bits`].
    pub four_bit_layouts: Vec<(usize, usize, usize)>,
    /// Whether the project asks it so where it would fit by fusing.
    pub four_bits_asked: bool,
    /// Set by the conversion itself, never by the caller: it has it so.
    pub four_bits: bool,
    /// Set by the conversion itself, never by the caller: the decorations
    /// above the hero are painted into the layer above even where it shares
    /// BG1, with no masks. See [`convert_fitting`].
    pub no_masks: bool,
    /// Set by the conversion itself, never by the caller: what the RAM left out
    /// is painted only if the map loses nothing for it, as the rest of the
    /// decorations. See [`convert`].
    pub decor_at_no_cost: bool,
    /// Set by the conversion itself, never by the caller: what the map without
    /// it does not show of its events, which painting them may cost its
    /// colours. See [`painting_who_waits`].
    pub waits: Option<Rc<Waits>>,
    /// Set by the conversion itself, never by the caller: two of the
    /// characters' palettes become one while the map's own pictures have
    /// none left. See [`convert_fitting`].
    pub join_for_pictures: bool,
    /// Set by the conversion itself, never by the caller: the pictures go
    /// first in the sprite bank, in the rows of blocks right after the
    /// first —whose block 0 is the hero's—, and the characters after them.
    /// For a band BG2 only reaches in the bank's first tiles: see
    /// [`bands_reached`] and [`convert_fitting_as_asked`].
    pub pictures_first: bool,
    /// Set by the conversion itself, never by the caller: the events drawn
    /// with a ChipSet tile go as 8x8 objects, and not as 32x32 ones. See
    /// [`convert`] and [`crate::tiled`].
    pub small_tiles: bool,
    /// Whether the events that are only a drawing are painted into the
    /// background: see [`crate::decor`]. A project's choice, off unless it
    /// says so.
    pub decorative: bool,
    /// The commands of the test pages that run in this map, as `(code,
    /// parameters)`: only for what they name, so nobody that a test moves
    /// is taken for decoration. Only read if `decorative`.
    pub test_commands: Vec<(i32, Vec<i32>)>,
    /// What the caller knows of where characters can be on the map: with
    /// it, the tiles above the hero that no character can ever cover are
    /// drawn below —see [`crate::layers::below`]—, if `lowers`; without it,
    /// as before, all of them above. The still events drawn into the
    /// background read it too: see [`crate::posed::spill`].
    pub reach: Option<crate::request::Reach>,
    /// Whether `reach` lowers the tiles above the hero nobody can cover, or
    /// is only there for the still events.
    pub lowers: bool,
    /// Whether the cartridge boots on this map, and so the hero can start
    /// where the ROM puts him then. Only the still events drawn past their
    /// cells read it; the lowering takes him there on every map.
    pub boots_here: bool,
    /// Whether the still events that change pose are drawn into the
    /// background's cells, a block per pose: see [`crate::posed`]. A
    /// project's choice, off unless it says so.
    pub posed: bool,
    /// Whether those go into the background also on a map whose panorama
    /// shows: see [`posed_events`]. A project's choice, off unless it says
    /// so —it costs background tiles where `posed` alone costs none—.
    pub posed_over_panoramas: bool,
    /// Whether the project says nothing of `posed`, and of
    /// `posed_over_panoramas`: then the answer names the events that would
    /// have their colours back with it, see [`suggest`]. Nothing the map is
    /// drawn with reads them.
    pub posed_undecided: bool,
    /// Whether its pages swap in a ChipSet that draws it otherwise. Then its
    /// still events stay objects: drawn into the background they name its
    /// blocks, which a swap numbers again, and it would be refused —a town
    /// that never goes dark, to save some sprites—. Not where its panorama
    /// shows, for there it is refused anyway: see `refused` in the converter's
    /// `variants.rs`.
    pub swaps_drawing: bool,
    pub posed_over_panoramas_undecided: bool,
    /// Whether the still pieces are painted into the map's panorama, with
    /// its ChipSet's layers, so the map is one picture: see
    /// [`crate::pieces`]. A project's choice, map by map, off unless it says
    /// so.
    pub painted_events: bool,
    /// `baked_events_nudge`: how many pixels, in x and in y, the poses of one
    /// of those may be moved to fit its cell —see
    /// [`crate::posed::shift_into_the_cell`]—. 0 when the request does not
    /// say: only the ones that already fit.
    pub baked_events_nudge: i32,
    /// What the conversion writes down as it goes, for a map that ends up not
    /// fitting: see [`crate::report`]. Its own, never the caller's, and shared
    /// by every request it makes out of this one.
    pub journal: Rc<Journal>,
}

/// What a map converted for [`MapRequest::hud`] keeps for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudKept {
    /// Its sprite palettes, and the tiles past the bank.
    pub palettes: usize,
    pub tiles: usize,
    /// The palettes the map's own pictures and the battle animation's box
    /// took without it, which they keep. No more: what was not drawn for want
    /// of one is not let in by the palette freed for this.
    pub others: usize,
}

/// Something the conversion says, in order. A `stop` ends it there.
///
/// `loss` is set when what it says is the map drawn with less than RM2k
/// draws it: a stable slug the converter lists in the cartridge's
/// degradations, with the events it is about, by RM2k id, if it is about
/// some.
#[derive(Clone, Debug, Default)]
pub struct Note {
    pub kind: Kind,
    pub text: String,
    pub stop: bool,
    pub loss: Option<&'static str>,
    pub events: Vec<i32>,
    /// For a loss that draws colours with others —`rain-colors-lent`—, how
    /// far the farthest one is drawn from its own, as `lab_distance`
    /// measures it; 0 for every other note. See [`loses_more`].
    pub distance: i64,
}

fn note(text: String) -> Note {
    Note {
        kind: Kind::Note,
        text,
        ..Default::default()
    }
}

/// A note that says a loss: see [`Note`].
fn lost(loss: &'static str, events: Vec<i32>, text: String) -> Note {
    Note {
        kind: Kind::Note,
        text,
        loss: Some(loss),
        events,
        ..Default::default()
    }
}

/// A note as the answer carries it: the loss only on the ones that say one.
fn answer_note(n: &Note) -> answer::Note {
    answer::Note {
        kind: n.kind,
        text: n.text.clone(),
        stop: n.stop,
        loss: n.loss.map(|loss| answer::Loss {
            loss: loss.to_string(),
            events: n.events.clone(),
        }),
    }
}

/// A name quoted for the messages, with Rust's escapes.
fn quoted(name: &str) -> String {
    format!("{name:?}")
}

/// The layers of one baking. Shared with what [`layered`] remembers, so a
/// conversion asked again costs no copy of its pictures: the map's
/// conversion changes `converted` only once, at its end, and that takes a
/// copy of its own —`Rc::make_mut`—.
#[derive(Clone)]
struct Layered {
    drawn: Rc<Settled>,
    converted: Rc<Converted>,
}

thread_local! {
    /// What [`layered`] was asked on this thread since the last [`forget`],
    /// each request once, and its answer while it can be asked again: see
    /// [`layered`].
    static LAYERED: std::cell::RefCell<Vec<(LayersRequest, Option<Result<Layered>>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// How many times [`layered`] was asked, and how many of those it
    /// converted, on this thread since the last [`forget`]: see
    /// [`layered_counts`].
    static LAYERED_COUNTS: std::cell::Cell<(usize, usize)> =
        const { std::cell::Cell::new((0, 0)) };
    /// How the events the RAM left out went in the last time not all did,
    /// since the last [`forget`]: whether before each CharSet's, and how many
    /// drawings. A map is converted in many ways, and in most of them it is
    /// the same and about as many: the next way is asked only that one, from
    /// there. On a map past the tiles a tilemap entry names each try is a
    /// minute.
    static LEFT_OUT_IN: std::cell::Cell<Option<(bool, usize)>> =
        const { std::cell::Cell::new(None) };
    /// The same of the ones that wait for a slot: how many drawings.
    static WAITING_IN: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Empties what [`layered`] remembers: what a map's conversion answered is
/// not another's —the key does not say the game, and a ChipSet variant of
/// the map is the same map read with another `Game`—. [`convert`] calls it
/// on entry, as it does `layers::forget`.
fn forget() {
    LAYERED.with_borrow_mut(Vec::clear);
    LAYERED_COUNTS.set((0, 0));
    LEFT_OUT_IN.set(None);
    WAITING_IN.set(None);
}

/// How many times the last map converted on this thread asked for its
/// layers, how many of those were converted, and how many different
/// requests there were: a test's question, so that a conversion that asks
/// for the same background again converts it once.
#[doc(hidden)]
pub fn layered_counts() -> (usize, usize, usize) {
    let (asked, converted) = LAYERED_COUNTS.get();
    (asked, converted, LAYERED.with_borrow(Vec::len))
}

fn layered(
    game: &Game,
    id: i32,
    window_colors: usize,
    panorama: Option<crate::request::PanoramaBudget>,
    baked: &BTreeMap<usize, (usize, i32)>,
    decor: &[Decoration],
    fuse_tiles: Option<usize>,
    extra: &Extra,
) -> Result<Layered> {
    let mut cells: Vec<(usize, i16)> = baked.values().map(|&(c, t)| (c, t as i16)).collect();
    cells.sort();
    let request = LayersRequest {
        map: id,
        baked: cells,
        window_colors,
        panorama,
        fuse_tiles,
        decor: decor.to_vec(),
        extra: extra.rows.clone(),
        extra_needed: extra.needed,
        below: extra.below.clone(),
        // The groups' cells after the still events', in the same rows: the
        // blocks come back in this order. See [`crate::group`].
        posed: extra.posed.iter().chain(&extra.groups).cloned().collect(),
        spills: extra.spills.clone(),
        pieces: extra.pieces.clone(),
        shade: extra.shade.clone(),
        four_bits: extra.four_bits,
    };
    // A map's conversion asks for the same layers again and again: once for
    // each way of laying out its slots and each count of still events
    // `convert_fitting` tries, which do not change the background, and
    // again as the decoration's `reference`, which is `without`. Vampires
    // Dawn's map 1 asked 102 times for four or five, 18 s each (2026-12-04,
    // "Where a cold build spends its time" in the book). The answer reads
    // only the game, the same for the whole conversion, and the request:
    // the request is the key, whole, and an error is remembered too.
    let (asked, converted) = LAYERED_COUNTS.get();
    LAYERED_COUNTS.set((asked + 1, converted));
    let known = LAYERED.with_borrow(|memo| {
        memo.iter()
            .find(|(k, _)| *k == request)
            .and_then(|(_, answer)| answer.clone())
    });
    if let Some(answer) = known {
        return answer;
    }
    LAYERED_COUNTS.set((asked + 1, converted + 1));
    let answer = stage_layers::draw_converted(game, &request).map(|(drawn, converted)| Layered {
        drawn: Rc::new(drawn.settled()),
        converted: Rc::new(converted),
    });
    LAYERED.with_borrow_mut(|memo| {
        // Only what can be asked again is kept. The fusion asks for fewer
        // tiles each time —`convert_fitting`'s loop— and never again for a
        // count it left, so a fused answer is let go when another count is
        // asked; the unfused ones stay, which a conversion without the
        // battle animation or without the dresses asks again. Kept, map 1
        // held ten answers of half a gigabyte each, and the build's peak
        // memory doubled. The request stays, so one asked again after all
        // is converted again and counted: see [`layered_counts`].
        if request.fuse_tiles.is_some() {
            for (k, answer) in memo.iter_mut() {
                if k.fuse_tiles.is_some() && k.fuse_tiles != request.fuse_tiles {
                    *answer = None;
                }
            }
        }
        match memo.iter_mut().find(|(k, _)| *k == request) {
            Some((_, kept)) => *kept = Some(answer.clone()),
            None => memo.push((request, Some(answer.clone()))),
        }
    });
    answer
}

/// How the map is drawn besides its two layers as the game has them: the
/// rows below it for its substitutions —see `Drawn::extended` and
/// `LayersRequest::extra_needed`—, and the cells whose tiles above the hero
/// go below —`LayersRequest::below`—.
#[derive(Clone)]
struct Extra {
    rows: Vec<(i32, i32)>,
    needed: bool,
    below: Vec<usize>,
    /// The cells of the still events drawn into the background, one per
    /// pose: see [`crate::posed::cells`].
    posed: Vec<crate::posed::Cell>,
    /// And what they draw past their cells: see [`crate::posed::spills`].
    spills: Vec<(usize, rm2k_render::Picture)>,
    /// The cells of the groups of still events drawn into the background,
    /// one per cell they draw on, with all of them: see [`crate::group`].
    groups: Vec<crate::posed::Cell>,
    /// The still pieces painted into the panorama, with the ChipSet's layers
    /// folded in: see [`crate::pieces`].
    pieces: Option<Vec<crate::pieces::Piece>>,
    /// The layouts for the shades in BG3: [`MapRequest::shade`].
    shade: Vec<crate::request::ShadeLayout>,
    /// [`MapRequest::four_bits`].
    four_bits: bool,
}

/// What drawing the tiles above the hero nobody can cover below costs the
/// map, against drawing them above, or `None` if nothing: another way for
/// its panorama, colours the background or the layer above merge, cells of
/// the background fused. They move from the 4-bit layer above to the 8-bit
/// background, with their colours, and a background that was full loses
/// colours elsewhere for them —on 2026-11-02, 36 of Vampires Dawn's maps,
/// one of them 111 colours—, or gets tiles fused to fit its layout. That
/// would be a map that looks worse everywhere so that a window without its
/// background blacks out less of it: the layer above stays.
fn lowering_costs(plain: &Layered, lowered: &Layered) -> Option<String> {
    let (p, l) = (&plain.converted, &lowered.converted);
    if p.way != l.way {
        let name = |w: Option<crate::background::panorama::Way>| w.map_or("none", |w| w.name());
        return Some(format!(
            "its panorama would go {} and not {}",
            name(l.way),
            name(p.way)
        ));
    }
    let more = |a: usize, b: usize| b.saturating_sub(a);
    let colours = more(p.background.merges.len(), l.background.merges.len())
        + more(p.above.merges.len(), l.above.merges.len());
    if colours > 0 {
        return Some(format!("{colours} colours more would be merged"));
    }
    let fused = more(plain.drawn.fused, lowered.drawn.fused);
    if fused > 0 {
        return Some(format!("{fused} background cells more would be fused"));
    }
    None
}

/// Whether baking left everybody else's colours where they were: the layer
/// above identical, the background with the same budget and merging no
/// more. The background's palette having new colours is not a change.
///
/// With `decor` the background may merge colours too, but only as many of
/// the ground's as that says, in pixels: the decoration brings
/// colours —a translucent water blended over every ground it stands on is
/// a hundred of them—, the palette has what it has, and Adeleine merges the
/// least visible. A ground that had merged colours already is not touched.
fn same_split(without: &Converted, with: &Converted, decor: Option<u64>) -> bool {
    same_but_the_background(without, with)
        && if let Some(most) = decor {
            without.background.merges.is_empty() && ground_lost(without, with) <= most
        } else {
            without.background.merges.len() == with.background.merges.len()
        }
}

/// Whether the decorations `decor` fit, painted, or why not.
///
/// On a map that merges no colour and with all of them below the hero,
/// [`same_split`], as it always was. Otherwise —some above the hero, which
/// the layer above draws, or a map that merged colours already— by what
/// the map loses: the panorama goes the same way and keeps its colours,
/// some layout of the cartridge holds both layers' tiles, and the pixels
/// whose colour is merged into another's, in both layers and seen at once,
/// are at most [`GROUND_LOST_MAX`] more than without them. A map in mode 1
/// has five palettes of fifteen for its background and merges already:
/// Asgars Schloss, Vampires Dawn's map 28, merges 88,007 of its
/// background's pixels and 33,394 of the layer above's, and with its tree
/// tops above the hero and its shadows dithered, 56,240 and 33,785 —the
/// shadows cover some of what it merged—. The sprites only get fewer.
///
/// `more` is what they may cost past that: see [`unseen_pixels`]. Where it is
/// known who waits for a slot, it is all they may cost, by how it looks, and
/// not in pixels: see [`Waits`].
fn decor_fits(
    request: &MapRequest,
    without: &Converted,
    with: &Converted,
    decor: &[Decoration],
    more: u64,
) -> std::result::Result<(), &'static str> {
    let or = |fits: bool, why: &'static str| if fits { Ok(()) } else { Err(why) };
    // A mask is painted below the hero, and is weighed as one.
    let above_the_hero = decor
        .iter()
        .any(|d| d.layer == crate::pieces::LAYER_ABOVE && !d.mask);
    if !above_the_hero && without.background.merges.is_empty() && request.waits.is_none() {
        return or(
            same_split(without, with, Some(GROUND_LOST_MAX + more)),
            "painted, they cost the ground its colours",
        );
    }
    let pano = |c: &Converted| c.panorama.as_ref().map(|p| (p.kept, p.tiles.len()));
    let room = |c: &Converted| {
        let background = c.background.tiles.len() / 64;
        let above = c.above.tiles.len() / 32;
        // With the panorama's own tiles, if it has a layer: the layouts trade
        // them for the others.
        let any = match (&c.panorama, &request.panorama) {
            (Some(_), Some(budget)) => budget.layouts.is_empty(),
            _ => request.layouts.is_empty(),
        };
        any || layouts_for(c, request)
            .iter()
            .any(|&(b, _, a)| b >= background && a >= above)
    };
    // A map that fits no layout without them has its tiles fused into the
    // ones most like them afterwards, as with decorations below the hero,
    // whose rule never counted tiles: its loss is not this one's to judge.
    // Vampires Dawn's map 57 has 609 background tiles and 130 above before
    // any decoration, and the cartridge's layouts hold 544 and 128 at most.
    //
    // But what is let cost something may have more of it fused, counted below
    // with the colours, and has to leave some layout that holds the layer
    // above. Not on a map that fits as it is: one that no longer does gives up
    // other things before its ground, as Vampires Dawn's 239 did its battle
    // animation. One being fused to fit does not count as one: the count it
    // aims at is a tile or two off, and is asked again —`fused_to_fit`—.
    let as_it_is = room(without) && request.fuse_tiles.is_none();
    let room = match (as_it_is, more) {
        (true, _) => room(with),
        (false, 0) => room(with) || !room(without),
        (false, _) => past_the_ground(with, request).is_some(),
    };
    // Where painting is let cost something, a panorama in fewer tiles is one
    // more cost.
    let behind = match more {
        0 => 0,
        _ => panorama_lost(without, with),
    };
    or(
        without.way == with.way && (more > 0 || pano(without) == pano(with)),
        "painted, the panorama goes another way or loses colours",
    )?;
    or(
        room,
        "painted, the ground or the layer above pass every layout",
    )?;
    // Where it is known who waits for a slot, what is lost and what is seen for
    // it are weighed by how they look: see [`Waits`].
    if let Some(waits) = &request.waits {
        return or(
            looks_lost(request, waits, without, with) <= more,
            "painted, they cost the map more than they let be seen",
        );
    }
    // One that is a sprite if it is not painted is let what it always was: the
    // ground's tiles are not counted.
    let lost = match more {
        0 => merged(with).saturating_sub(merged(without)),
        _ => lost_more(request, without, with) + behind,
    };
    or(
        lost <= GROUND_LOST_MAX + more,
        "painted, they cost the map its colours",
    )
}

/// The pixels of `decor` nobody sees if they are not painted: those of the
/// events the console's RAM left out, which are drawn by nothing else.
///
/// **What painting one costs is held against what not painting it does.** One
/// that stays an object keeps its colours there, and the ground owes it
/// nothing. One left out is lost whole, every pixel of it, and a pixel that
/// comes out in the colour nearest its own is less than one that does not come
/// out: so painting them may merge as many pixels as they have. A town of
/// Unterwegs in Düsterburg, 312, has two hundred trees left out, and lost them
/// all for the shades of its ground.
fn unseen_pixels<'a>(decor: impl IntoIterator<Item = &'a Decoration>) -> u64 {
    let mut seen: HashSet<(i64, i64)> = HashSet::new();
    for d in decor.into_iter().filter(|d| d.event.is_none()) {
        let Some(pose) = d.frames.first() else {
            continue;
        };
        // A place two of them cover is seen once.
        for (at, _) in (pose.rgba.chunks_exact(4).enumerate()).filter(|(_, p)| p[3] != 0) {
            let (x, y) = ((at % pose.width) as i64, (at / pose.width) as i64);
            seen.insert((16 * d.x + x, 16 * d.y + y));
        }
    }
    seen.len() as u64
}

/// `decor` by what they draw and on which layer, those that draw the most
/// repeated first.
fn by_drawing(decor: &[Decoration]) -> Vec<Vec<Decoration>> {
    // One can be in two: see `Decoration::apart`.
    let mut whole: BTreeMap<i32, Vec<&Decoration>> = BTreeMap::new();
    for d in decor {
        whole.entry(d.id).or_default().push(d);
    }
    let mut out: Vec<Vec<Vec<&Decoration>>> = Vec::new();
    for parts in whole.into_values() {
        let same = |o: &&mut Vec<Vec<&Decoration>>| {
            o[0].len() == parts.len()
                && o[0].iter().zip(&parts).all(|(a, b)| {
                    a.layer == b.layer && a.translucent == b.translucent && a.frames == b.frames
                })
        };
        match out.iter_mut().find(same) {
            Some(all) => all.push(parts),
            None => out.push(vec![parts]),
        }
    }
    out.sort_by_key(|all| std::cmp::Reverse(all.len()));
    let taken = out.into_iter();
    taken
        .map(|all| all.into_iter().flatten().cloned().collect())
        .collect()
}

/// The pixels of the background that would be fused into others, by the tiles
/// it has past the layout with the most room for it that holds the layer above;
/// `None` if none holds that. A tile fused is one of the least repeated, so it
/// is counted once.
fn past_the_ground(c: &Converted, request: &MapRequest) -> Option<u64> {
    if request.layouts.is_empty() {
        return Some(0);
    }
    let above = c.above.tiles.len() / 32;
    let layouts = layouts_for(c, request).into_iter();
    let ground = layouts.filter(|l| l.2 >= above).map(|l| l.0).max()?;
    let past = c.background.tiles.len().saturating_sub(64 * ground);
    Some((past / tile_bytes(c) * 64) as u64)
}

/// The pixels `with` its decorations a map loses more than `without` them, to
/// another colour or to another tile.
fn lost_more(request: &MapRequest, without: &Converted, with: &Converted) -> u64 {
    let lost = |c: &Converted| merged(c) + past_the_ground(c, request).unwrap_or(0);
    lost(with).saturating_sub(lost(without))
}

/// What a conversion with decorations loses more than [`decor_fits`] lets any
/// lose: what the ones before were let, which the next ones find spent.
fn spent(request: &MapRequest, without: &Converted, with: &Converted) -> u64 {
    let lost = lost_more(request, without, with) + panorama_lost(without, with);
    lost.saturating_sub(GROUND_LOST_MAX)
}

/// The pixels a conversion merges into another colour, in both layers, as
/// many as are seen at once ([`seen_at_once`]): the layer above has a
/// single drawing.
fn merged(c: &Converted) -> u64 {
    let background = c.background.merges.iter().map(|m| m.pixels).sum();
    let above: u64 = c.above.merges.iter().map(|m| m.pixels).sum();
    seen_at_once(background, c.background.drawings) + above
}

/// The pixels of `without`'s background whose colour `with` merges into
/// another: those of its own colours, as 5-bit channels, `with` lost, as
/// many as are seen at once.
fn ground_lost(without: &Converted, with: &Converted) -> u64 {
    let counted = lost_ground(without, with).iter().map(|m| m.pixels).sum();
    seen_at_once(counted, with.background.drawings)
}

/// Of the pixels a merge counts over all the drawings of a map's animation,
/// those on screen on average: a still pixel is counted once per drawing
/// and seen once, whether the map has animated tiles elsewhere or not.
fn seen_at_once(counted: u64, drawings: usize) -> u64 {
    counted.div_ceil(drawings as u64)
}

/// The merges of `with` whose colour was one of `without`'s background.
fn lost_ground<'a>(without: &Converted, with: &'a Converted) -> Vec<&'a crate::background::Merge> {
    let ground: HashSet<[u8; 3]> = without
        .background
        .cgram
        .iter()
        .map(|w| [(w & 31) as u8, (w >> 5 & 31) as u8, (w >> 10 & 31) as u8])
        .collect();
    with.background
        .merges
        .iter()
        .filter(|m| ground.contains(&m.victim))
        .collect()
}

/// [`same_split`] but for what the background merges: the panorama's way,
/// the layer above whole, the background's budget.
fn same_but_the_background(without: &Converted, with: &Converted) -> bool {
    let (a, b) = (&without.above, &with.above);
    let picture = |c: &Converted| {
        c.pictures
            .iter()
            .find(|p| p.name == "above")
            .map(|p| p.picture.pixels.clone())
    };
    // And the panorama's way: an event baked above the hero takes a map out
    // of mode 3, and flattened it would be drawn under him.
    // By the reference's rows: a conversion that draws more cells below
    // the map —the still events' poses, see [`crate::posed`]— is the same
    // if the map's are. With rows alike, that is equality.
    let starts = |long: Option<Vec<u8>>, short: Option<Vec<u8>>| match (long, short) {
        (Some(l), Some(s)) => l.starts_with(&s),
        (l, s) => l == s,
    };
    without.way == with.way
        && a.tiles == b.tiles
        && a.cgram == b.cgram
        && b.tilemap.starts_with(&a.tilemap)
        && a.first == b.first
        && a.merges.len() == b.merges.len()
        && starts(picture(with), picture(without))
        && without.background.budget == with.background.budget
}

/// Whether the colours of `with` are those of `without` but for where the
/// background ends and the layer above starts in colour memory: the layer
/// above with the same tiles and the same cells, merging no more, the
/// background merging no more, and the panorama keeping its colours.
///
/// A Blurred Line's Hover-Tram, map 13, leaves its background 35 entries
/// of colour memory and the layer above the rest; its seated people bring
/// 48 colours, and the layer above fits in fewer palettes. What
/// [`same_split`] guards for —a switch drawn a shade off, a layer above
/// that merges for it— is still guarded.
fn only_the_split_moved(without: &Converted, with: &Converted) -> bool {
    let (a, b) = (&without.above, &with.above);
    without.way == with.way
        && a.tiles == b.tiles
        && b.tilemap.starts_with(&a.tilemap)
        && a.merges.len() == b.merges.len()
        && without.background.merges.len() == with.background.merges.len()
        // The panorama shares the colour memory in mode 3: one that keeps
        // fewer colours for them is drawn worse. On the Hover-Tram it went
        // from 46 kept to 32, the first time this was let through.
        && without.panorama.as_ref().map(|p| (p.kept, p.tiles.len()))
            == with.panorama.as_ref().map(|p| (p.kept, p.tiles.len()))
}

/// The most pixels of the ground's own colours that painting decoration into
/// the background may merge into others, and still go, in pixels seen at
/// once ([`seen_at_once`]). Set on Vampires Dawn's map 95 on 2026-10-06: the
/// river, opaque, costs 204 pixels of its ground; blended against its cells,
/// 1557, so it does not go blended. Those two, and the limit of four RM2k
/// cells between them, counted the water's three drawings together, hence
/// the third: it still keeps that river out.
pub const GROUND_LOST_MAX: u64 = 4 * 16 * 16 / 3;

/// The events baked into the map: by event, its cell and its tile id.
type Baked = BTreeMap<usize, (usize, i32)>;

/// The ids of the map's `events` something names, so none of them is only a
/// drawing: [`decor::named`], and those another map's page sends on a route
/// after jumping here, which no command of this one says.
fn named_in(events: &[Event], common: &[(i32, Vec<i32>)], request: &MapRequest) -> BTreeSet<i32> {
    let mut named = decor::named(events, common, &request.test_commands);
    let elsewhere = |p: &&ScannedPage| p.event == ScannedPage::ELSEWHERE;
    let sent = request.pages.iter().filter(elsewhere);
    let sent = sent.flat_map(|p| &p.route_targets);
    named.extend(sent.filter_map(|&e| events.get(e)).map(|e| e.id));
    named
}

/// The scanned pages [`moves`] reads to know who walks. A decoration's go:
/// it is no event any more and its pages do not run. A still one drawn into
/// the background —`posed`— keeps its row and its pages run, so **the routes
/// they send others stay**: only its own walking and turning stop counting,
/// since it is no character. Dropping its pages whole left ABL's Dessen, on
/// map 17, without the route `RunFactoryScene` —ChipSet tile 33, baked—
/// walks him with: a still row, which a route moves without turning or
/// stepping.
fn pages_that_move(
    pages: &[ScannedPage],
    gone: &BTreeSet<usize>,
    posed: &BTreeSet<usize>,
) -> Vec<ScannedPage> {
    pages
        .iter()
        .filter(|p| !gone.contains(&p.event))
        .map(|p| {
            if posed.contains(&p.event) {
                ScannedPage {
                    own_route: false,
                    turns: false,
                    ..p.clone()
                }
            } else {
                p.clone()
            }
        })
        .collect()
}

/// Bakes `baked` unless it moves the split: the layers and what was baked.
fn bake_unless_split_moves(
    game: &Game,
    id: i32,
    window_colors: usize,
    panorama: Option<crate::request::PanoramaBudget>,
    without: Layered,
    baked: Baked,
    decor: &[Decoration],
    fuse_tiles: Option<usize>,
    extra: &Extra,
    notes: &mut Vec<Note>,
) -> Result<(Layered, Baked)> {
    let with = layered(
        game,
        id,
        window_colors,
        panorama.clone(),
        &baked,
        decor,
        fuse_tiles,
        extra,
    )?;
    if same_split(&without.converted, &with.converted, None) {
        return Ok((with, baked));
    }
    notes.push(note(format!(
        "  map {id}: baking {} event(s) moved its CGRAM split, so they are drawn",
        baked.len()
    )));
    Ok((without, BTreeMap::new()))
}

/// The still pieces painted into map `request.map`'s panorama —see
/// [`crate::pieces`]—, the ones the RAM's trim left out of the map among
/// them; `None` if the map cannot be one picture: a panorama that is not
/// fixed to it, ChipSet tiles that animate, or rows of cells its
/// substitutions need (`rows`), which a painting has no room for.
#[allow(clippy::too_many_arguments)]
fn painted_pieces(
    game: &Game,
    request: &MapRequest,
    drawer: &mut Drawer,
    events: &[Event],
    npcs: &[Npc],
    baked: &Baked,
    rows: &[(i32, i32)],
    starts: &[(i32, i32)],
    notes: &mut Vec<Note>,
    said: &mut Said,
) -> Result<Option<Vec<crate::pieces::Piece>>> {
    let id = request.map;
    let raw = game.map(id)?;
    let size = (raw.width as usize, raw.height as usize);
    // Only drawn, to see what the map is made of.
    let drawn = stage_layers::draw(
        game,
        &LayersRequest {
            map: id,
            window_colors: request.window_colors,
            panorama: request.panorama.clone(),
            ..LayersRequest::default()
        },
    )?;
    let why_not = match &drawn.panorama {
        None => Some("it shows no panorama of its own"),
        Some(p) if p.none_first => Some("it shows no panorama of its own"),
        Some(p) if !crate::map_pictures::fixed_to_map(p, (size.0 * 16, size.1 * 16)) => {
            Some("its panorama moves against it")
        }
        Some(_) if !drawn.layers.variants.is_empty() => Some("ChipSet tiles animate on it"),
        Some(_) if !rows.is_empty() => Some("its substitutions need cells it does not draw"),
        Some(_) => None,
    };
    if let Some(why) = why_not {
        notes.push(note(format!(
            "  map {id}: the still pieces are not painted into it: {why}"
        )));
        said.insert(Strategy::Painted, Answer::not_here(why));
        return Ok(None);
    }
    let chipset = game.chipset(raw.chipset_id)?;
    let flags = passability_table(&chipset.passable_data_lower, &chipset.passable_data_upper);
    let starts = if request.boots_here { starts } else { &[] };
    let standing = match &request.reach {
        Some(reach) => crate::layers::standing(game, &raw, &flags, reach, request, starts)?,
        None => None,
    };
    let commons = game.common_events()?;
    let common = game.common_commands()?;
    let named = decor::named(events, &common, &request.test_commands);
    let wants = crate::pieces::Wants {
        pages: &request.pages,
        named: &named,
        also_walk: &request.also_walk,
        commons: &commons,
        standing: standing.as_deref(),
        size,
    };
    let candidates: Vec<Npc> = npcs
        .iter()
        .filter(|n| !baked.contains_key(&n.event))
        .cloned()
        .collect();
    let (mut pieces, not) = crate::pieces::select(drawer, events, &candidates, &wants, false)?;
    let mut answer = Answer {
        took: pieces.iter().map(|p| p.id).collect(),
        ..Answer::default()
    };
    for (why, who) in &not {
        answer.refuse(*why, who.iter().copied());
    }
    said.insert(Strategy::Painted, answer);
    let reasons = |not: &BTreeMap<&str, Vec<i32>>| {
        not.iter()
            .map(|(why, ids)| format!("{} {why}", ids.len()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    notes.push(note(format!(
        "  map {id}: {} still piece(s) painted into it, {} of them with pixels in front of the hero; \
         {} drawn event(s) stay objects{}{}",
        pieces.len(),
        pieces.iter().filter(|p| p.front.iter().any(|&f| f)).count(),
        npcs.len() - pieces.len(),
        if not.is_empty() { "" } else { ": " },
        reasons(&not)
    )));
    // And the ones the RAM's trim left out, which only lose their looks:
    // read from the whole map, with no pages of their own to scan.
    if let Some(dropped) = game.dropped.get(&id).filter(|d| !d.is_empty()) {
        let whole = game.map_untrimmed(id)?;
        let all = crate::events::events(&whole.events, &request.names, request.test_event);
        let left: Vec<Npc> = collect_npcs(&all, &chipset.chipset_name, &flags)
            .into_iter()
            .filter(|n| dropped.contains(&all[n.event].id))
            .collect();
        let named_all = decor::named(&all, &common, &request.test_commands);
        // Their indices are the whole map's: nothing the request says by
        // index is about them.
        let nobody = BTreeSet::new();
        let only_pages = crate::pieces::Wants {
            pages: &[],
            named: &named_all,
            also_walk: &nobody,
            ..wants
        };
        let (more, not_more) = crate::pieces::select(drawer, &all, &left, &only_pages, true)?;
        if !left.is_empty() {
            notes.push(note(format!(
                "  map {id}: {} of the {} drawn event(s) the console's RAM leaves out painted into it{}{}",
                more.len(),
                left.len(),
                if not_more.is_empty() { "" } else { "; not: " },
                reasons(&not_more)
            )));
        }
        pieces.extend(more);
        pieces.sort_by_key(|p| (p.layer, p.y, p.x, p.id));
    }
    Ok(Some(pieces))
}

/// The groups of still events that come and go together, drawn into the
/// background: the ones [`crate::group::select`] lets through whose cells
/// cost the map nothing but background tiles it has room for and, at
/// most, [`GROUND_LOST_MAX`] pixels of the ground merged into their
/// nearest colours —a group brings colours a switch's poses do not, a
/// blood trail eight reds—; the most numerous group first. What it keeps
/// is in `extra` and `layers` when it returns, and the log says it, with
/// the colours merged.
///
/// Before the table of drawn events is trimmed, which the members leave:
/// the ones a full table would not draw are drawn with the group.
#[allow(clippy::too_many_arguments)]
fn group_events(
    game: &Game,
    request: &MapRequest,
    drawer: &mut Drawer,
    events: &[Event],
    npcs: &[Npc],
    baked: &Baked,
    gone: &BTreeSet<usize>,
    decor: &[Decoration],
    extra: &mut Extra,
    layers: &mut Layered,
    notes: &mut Vec<Note>,
    said: &mut Said,
    starts: &[(i32, i32)],
) -> Result<Vec<crate::group::Group>> {
    let id = request.map;
    let taken: BTreeSet<usize> = baked.keys().chain(gone.iter()).copied().collect();
    let (stills, seen) = match stills(game, request, layers, extra, taken, starts)? {
        Ok(stills) => stills,
        Err(why) => {
            said.insert(Strategy::Grouped, Answer::not_here(why));
            return Ok(Vec::new());
        }
    };
    // Over a panorama that shows, every cell would have to hide it: not
    // asked yet of a group.
    if seen {
        said.insert(Strategy::Grouped, Answer::not_here("its panorama shows"));
        return Ok(Vec::new());
    }
    let width = stills.width;
    // Each one-page event's condition, every field of it, by id: what the
    // members of a group share.
    let whole = game.map_untrimmed(id)?;
    let conditions: BTreeMap<i32, String> = whole
        .events
        .iter()
        .filter_map(|e| {
            let [page] = e.pages.as_slice() else {
                return None;
            };
            let f = &page.condition.flags;
            (f.switch_a || f.switch_b || f.variable || f.item || f.actor || f.timer || f.timer2)
                .then(|| (e.id, format!("{:?}", page.condition)))
        })
        .collect();
    // The drawn ones the RAM's trim left out, whose indices are the whole
    // map's, and which nothing may name.
    let (all, left) = match game.dropped.get(&id).filter(|d| !d.is_empty()) {
        Some(dropped) => {
            let all = crate::events::events(&whole.events, &request.names, request.test_event);
            let chipset = game.chipset(whole.chipset_id)?;
            let common = game.common_commands()?;
            let named = decor::named(&all, &common, &request.test_commands);
            let left: Vec<Npc> = collect_npcs(&all, &chipset.chipset_name, &stills.flags)
                .into_iter()
                .filter(|n| dropped.contains(&all[n.event].id) && !named.contains(&all[n.event].id))
                .collect();
            (all, left)
        }
        None => (Vec::new(), Vec::new()),
    };
    // What the map draws into its background on its own.
    let forbidden: BTreeSet<usize> = baked
        .values()
        .map(|&(c, _)| c)
        .chain(decor.iter().map(|d| d.y as usize * width + d.x as usize))
        .chain(
            extra
                .pieces
                .iter()
                .flatten()
                .map(|p| p.y as usize * width + p.x as usize),
        )
        .collect();
    let none = BTreeSet::new();
    let (mut groups, not) = crate::group::select(
        drawer,
        events,
        npcs,
        &all,
        &left,
        &conditions,
        &stills.wants(request, &none),
        &forbidden,
    )?;
    let ids = |list: &[i32]| {
        list.iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    for (why, who) in &not {
        notes.push(note(format!(
            "  map {id}: {} event(s) of a group stay objects, {why}: {}",
            who.len(),
            ids(who)
        )));
    }
    let mut answer = if groups.is_empty() && not.is_empty() {
        Answer::not_here("no two still events drawn past their cells share one condition")
    } else {
        Answer::default()
    };
    for (why, who) in &not {
        answer.refuse(*why, who.iter().copied());
    }
    // The most numerous first, each on top of the ones kept, against the
    // map without any.
    groups.sort_by_key(|g| std::cmp::Reverse(g.members.len()));
    let room = request.layouts.iter().map(|l| l.0).max();
    let mut kept: Vec<crate::group::Group> = Vec::new();
    let mut best: Option<Layered> = None;
    let mut left_over: Vec<i32> = Vec::new();
    for group in groups {
        let mut trial = kept.clone();
        trial.push(group.clone());
        let cells: Vec<crate::posed::Cell> =
            trial.iter().flat_map(|g| g.extension(width)).collect();
        let with = layered(
            game,
            id,
            request.window_colors,
            request.panorama.clone(),
            baked,
            decor,
            request.fuse_tiles,
            &Extra {
                groups: cells,
                ..extra.clone()
            },
        )?;
        let fits = room.is_none_or(|r| with.converted.background.tiles.len() / 64 <= r);
        if fits
            && same_but_the_background(&layers.converted, &with.converted)
            && ground_lost(&layers.converted, &with.converted) <= GROUND_LOST_MAX
        {
            kept = trial;
            best = Some(with);
        } else {
            left_over.extend(group.ids());
        }
    }
    answer.refuse(PAST_THE_MAP, left_over.iter().copied());
    answer.took = kept.iter().flat_map(|g| g.ids()).collect();
    said.insert(Strategy::Grouped, answer);
    if !left_over.is_empty() {
        notes.push(note(format!(
            "  map {id}: {} still event(s) of a group stay objects: drawn into the background they \
             move its colours or its tiles past the layouts: {}",
            left_over.len(),
            ids(&left_over)
        )));
    }
    let Some(best) = best else {
        return Ok(Vec::new());
    };
    for g in &kept {
        let leader = events[g.leader].id;
        notes.push(note(format!(
            "  map {id}: {} still event(s) on one condition drawn into the background as a group, \
             on {} cells written when event {leader}'s page comes and goes: {}",
            g.members.len(),
            g.cells(width).len(),
            ids(&g.ids())
        )));
        let out: Vec<i32> = g.left_out().collect();
        if !out.is_empty() {
            notes.push(note(format!(
                "  map {id}: {} of them the console's RAM leaves out, drawn with their group: {}",
                out.len(),
                ids(&out)
            )));
        }
    }
    let merged = lost_ground(&layers.converted, &best.converted);
    if !merged.is_empty() {
        let members: Vec<i32> = kept.iter().flat_map(|g| g.ids()).collect();
        let five = |c: &[u8; 3]| format!("[{}, {}, {}]", c[0], c[1], c[2]);
        notes.push(lost(
            "ground-merged-for-a-group",
            members,
            format!(
                "  map {id}: WARNING, the groups' colours take {} of the ground's, merged into \
                 their nearest: {} of its pixels move, {}",
                merged.len(),
                ground_lost(&layers.converted, &best.converted),
                merged
                    .iter()
                    .map(|m| format!("{} as {}", five(&m.victim), five(&m.target)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    extra.groups = kept.iter().flat_map(|g| g.extension(width)).collect();
    *layers = best;
    Ok(kept)
}

/// The still events that change pose drawn into the background: the ones
/// [`crate::posed::select`] lets through whose poses cost the map nothing
/// but background tiles it has room for —the layer above as it was, and
/// the background merging the very colours it merged: a decoration may cost
/// the ground a little, but a switch that changes its colours when it
/// moves into the background is not the same switch, and Zounds' ship
/// capsule, map 17, came out a shade off—, all of them
/// or, if not, CharSet by CharSet, the most numerous first. What it keeps
/// is in `extra` and `layers` when it returns, and the log says it.
#[allow(clippy::too_many_arguments)]
fn posed_events(
    game: &Game,
    request: &MapRequest,
    drawer: &mut Drawer,
    events: &[Event],
    npcs: &[Npc],
    baked: &Baked,
    gone: &BTreeSet<usize>,
    decor: &[Decoration],
    extra: &mut Extra,
    layers: &mut Layered,
    notes: &mut Vec<Note>,
    said: &mut Said,
    starts: &[(i32, i32)],
    grouped: &Grouped,
) -> Result<Vec<crate::posed::Posed>> {
    let taken: BTreeSet<usize> = baked
        .keys()
        .chain(gone.iter())
        .chain(&grouped.members)
        .copied()
        .collect();
    let (stills, seen) = match stills(game, request, layers, extra, taken, starts)? {
        Ok(stills) => stills,
        Err(why) => {
            said.insert(Strategy::Still, Answer::not_here(why));
            return Ok(Vec::new());
        }
    };
    let width = stills.width;
    let (mut wanted, mut not) =
        crate::posed::select(drawer, events, npcs, &stills.wants(request, &grouped.cells))?;
    if seen {
        wanted.retain(|p| {
            let ok = hides_the_panorama(p, width, layers);
            if !ok {
                not.entry("the panorama shows through a cell it is drawn on")
                    .or_default()
                    .push(p.id);
            }
            ok
        });
    }
    posed_fit(
        game, request, baked, decor, extra, layers, notes, said, wanted, not,
    )
}

/// What the still events drawn into the background, one by one or as a
/// group, read of the map besides its events: see [`stills`].
struct Stills {
    commons: crate::pieces::Commons,
    taken: BTreeSet<usize>,
    dressed: BTreeSet<usize>,
    apart: BTreeSet<i32>,
    width: usize,
    height: usize,
    lower: Vec<i32>,
    upper: Vec<i32>,
    flags: Vec<u8>,
    standing: Option<Vec<rm2k_rules::reach::Standing>>,
}

impl Stills {
    fn wants<'a>(
        &'a self,
        request: &'a MapRequest,
        grouped: &'a BTreeSet<usize>,
    ) -> crate::posed::Wants<'a> {
        crate::posed::Wants {
            pages: &request.pages,
            also_walk: &request.also_walk,
            taken: &self.taken,
            dressed: &self.dressed,
            tests: &request.test_commands,
            commons: &self.commons,
            apart: &self.apart,
            width: self.width,
            lower: &self.lower,
            upper: &self.upper,
            flags: &self.flags,
            nudge: request.baked_events_nudge,
            standing: self.standing.as_deref(),
            height: self.height,
            grouped,
        }
    }
}

/// What the groups of still events took: their members in the table, by
/// index, and the cells they draw on. See [`crate::group`].
#[derive(Default)]
struct Grouped {
    members: BTreeSet<usize>,
    cells: BTreeSet<usize>,
}

/// Whether the map's still events may be drawn into its background, and
/// what that reads of it, with whether a panorama shows: why, if not.
/// `taken` are the events already out of the table of drawn ones.
fn stills(
    game: &Game,
    request: &MapRequest,
    layers: &Layered,
    extra: &Extra,
    taken: BTreeSet<usize>,
    starts: &[(i32, i32)],
) -> Result<std::result::Result<(Stills, bool), &'static str>> {
    let (seen, over) = over_the_panorama(layers, extra);
    if !request.posed {
        return Ok(Err(if game.map(request.map)?.scroll_type.to_i32() != 0 {
            "the map loops, and the console builds its cells elsewhere"
        } else {
            NOT_ASKED
        }));
    }
    if !game.map_pictures.is_empty() {
        return Ok(Err("pictures are drawn into the map"));
    }
    if request.swaps_drawing && !seen {
        return Ok(Err(SWAPS));
    }
    if seen && !request.posed_over_panoramas {
        return Ok(Err(
            "its panorama shows, and the project does not ask for it there",
        ));
    }
    if seen && !over {
        return Ok(Err(
            "its panorama shows, and goes in a way that has no cells for them",
        ));
    }
    Ok(Ok((read_stills(game, request, taken, starts)?, seen)))
}

/// Why no still event is drawn into a map [`MapRequest::swaps_drawing`].
const SWAPS: &str =
    "its pages swap its ChipSet, which could not be with events drawn into its cells";

/// What a strategy that is a project's choice says where it is not chosen.
const NOT_ASKED: &str = "the project does not ask for it here";

/// Whether the map's panorama is seen, and if it is, whether a still event
/// can be drawn into the background over it: see [`stills`].
fn over_the_panorama(layers: &Layered, extra: &Extra) -> (bool, bool) {
    // A panorama the map covers everywhere is never seen, and the map is
    // drawn as one without it: see `Way::Hidden`. Any other gets its cells
    // from elsewhere —a layer of its own, or baked into the background—.
    // Over one that shows, only if the project asks for it too, on the
    // ways that convert the map with the rows of its extension, which hold
    // the poses —mode 3, flattened, mode 1 and baked—, and only cells it
    // never shows through: see [`hides_the_panorama`]. Mode 1 puts the map at 4 bits, and
    // the poses' colours have to fit the cells' palettes: the colour check
    // of `posed_fit` refuses any that merges a colour more or takes another palette.
    // Baked draws the panorama under the extension's rows at *their* place,
    // not at the event's cell, which an opaque cell never lets through; but
    // a substitution's rows there would carry the wrong stretch of it, so
    // a baked map with them keeps its events as objects, unless the panorama
    // is of one colour, which has no wrong stretch —see
    // `convert_ways` in `layers.rs`—. Painted builds no blocks in BG1, and
    // black is a fallback with no panorama to hide.
    use crate::background::panorama::Way;
    let way = layers.converted.way;
    let seen = layers.drawn.panorama.is_some() && way != Some(Way::Hidden);
    let over = match way {
        Some(Way::Mode3 | Way::Flattened | Way::Mode1) => true,
        Some(Way::Baked) => {
            extra.rows.is_empty() || layers.drawn.panorama.as_ref().is_some_and(|p| p.flat())
        }
        _ => false,
    };
    (seen, over)
}

/// What [`stills`] reads of the map, whatever the project asks.
fn read_stills(
    game: &Game,
    request: &MapRequest,
    taken: BTreeSet<usize>,
    starts: &[(i32, i32)],
) -> Result<Stills> {
    let dressed: BTreeSet<usize> = request
        .pages
        .iter()
        .flat_map(|p| p.given_graphics().map(|(e, _)| e))
        .collect();
    let apart = crate::substitutions::apart(&request.substitutions, &request.common_substitutions);
    let raw = game.map(request.map)?;
    let chipset = game.chipset(raw.chipset_id)?;
    let flags = passability_table(&chipset.passable_data_lower, &chipset.passable_data_upper);
    // Where everyone can stand, for the ones drawn past their cells: only
    // if the cartridge says where the hero arrives from.
    let starts = if request.boots_here { starts } else { &[] };
    let standing = match &request.reach {
        Some(reach) => crate::layers::standing(game, &raw, &flags, reach, request, starts)?,
        None => None,
    };
    Ok(Stills {
        commons: game.common_events()?,
        taken,
        dressed,
        apart,
        width: raw.width as usize,
        height: raw.height as usize,
        lower: raw.lower_layer.iter().map(|&t| t as i32).collect(),
        upper: raw.upper_layer.iter().map(|&t| t as i32).collect(),
        flags,
        standing,
    })
}

/// The still events that lose colours as objects —`losing`, by index: see
/// [`loses_colours`]— and that `[graphics] baked_events`, or
/// `baked_events_over_panoramas`, could draw into the background, where they
/// would have them all: [`posed_events`] takes none that merges a colour.
///
/// Only where the project says nothing of the key: one it says, `false`
/// included, is decided. And only by the events' own rules, the ones
/// [`crate::posed::select`] looks at: whether their tiles and colours fit the
/// map is known by converting it with them, which the build does when the
/// key is on. Nor does it see the ones only [`crate::group`] could take, nor
/// what a test page names —the commands of the test pages are not sent for
/// this, because the map's palettes are chosen with them—.
#[allow(clippy::too_many_arguments)]
fn suggest(
    game: &Game,
    request: &MapRequest,
    drawer: &mut Drawer,
    events: &[Event],
    npcs: &[Npc],
    losing: &BTreeSet<usize>,
    extra: &Extra,
    layers: &Layered,
    taken: BTreeSet<usize>,
    starts: &[(i32, i32)],
) -> Result<answer::Suggested> {
    let mut out = answer::Suggested::default();
    let (seen, over) = over_the_panorama(layers, extra);
    let asked = if seen {
        over && request.posed_over_panoramas_undecided && (request.posed || request.posed_undecided)
    } else {
        request.posed_undecided
    };
    let asked = asked && (seen || !request.swaps_drawing);
    if losing.is_empty() || !asked || !game.map_pictures.is_empty() {
        return Ok(out);
    }
    let stills = read_stills(game, request, taken, starts)?;
    let nowhere = BTreeSet::new();
    let (mut could, _) =
        crate::posed::select(drawer, events, npcs, &stills.wants(request, &nowhere))?;
    if seen {
        could.retain(|p| hides_the_panorama(p, stills.width, layers));
    }
    // One drawn past its cell over a still event that stays an object stays
    // one too: see `posed_fit`.
    loop {
        let set: BTreeSet<usize> = could.iter().map(|p| p.event).collect();
        could.retain(|p| p.relies.is_subset(&set));
        if could.len() == set.len() {
            break;
        }
    }
    let ids = could.iter().filter(|p| losing.contains(&p.event));
    let ids = ids.map(|p| p.id).collect();
    if seen {
        out.over_panoramas = ids;
    } else {
        out.background = ids;
    }
    Ok(out)
}

/// The events of `npcs`, by index, that are drawn as objects in colours that
/// are not all theirs, or not drawn at all —`discarded`, by index— for lack
/// of a sprite palette: some colour of a character of theirs is not in the
/// palette it takes. A palette lent it with every colour of its is no loss,
/// and neither is a mask's —`masks`—, whose colours are never seen.
fn loses_colours(
    npcs: &[Npc],
    sheets: &crate::sprites::character::Sheets,
    split: &crate::sprites::split::Split,
    discarded: &[(usize, String)],
    masks: &BTreeSet<Key>,
) -> Result<BTreeSet<usize>> {
    let mut out: BTreeSet<usize> = discarded.iter().map(|(e, _)| *e).collect();
    let mut known: BTreeMap<Key, bool> = BTreeMap::new();
    for npc in npcs {
        for key in npc.keys() {
            if masks.contains(&key) || !split.palette_of.contains(&key) {
                continue;
            }
            let loses = match known.get(&key) {
                Some(&loses) => loses,
                None => {
                    let Some(sheet) = sheets.get(&key.0).and_then(Option::as_ref) else {
                        continue;
                    };
                    let poses = split.poses.get(&key);
                    let (own, _, _) =
                        character_palette(sheet, key.1, None, poses).map_err(|b| Bad::new(b.0))?;
                    let takes = split.entries(&key, &own);
                    let loses = own.iter().any(|c| !takes.contains(c));
                    known.insert(key.clone(), loses);
                    loses
                }
            };
            if loses {
                out.insert(npc.event);
            }
        }
    }
    Ok(out)
}

/// Whether every cell of the map `p` writes hides the panorama whole, in
/// every drawing: a cell of the background with the panorama in it is drawn
/// once, and the panorama moves.
fn hides_the_panorama(p: &crate::posed::Posed, width: usize, layers: &Layered) -> bool {
    let opaque = |at: usize| layers.drawn.opaque.get(at) == Some(&true);
    crate::posed::written(p, width).into_iter().all(opaque)
}

/// The still events [`posed_events`] wants that fit the map: see there.
#[allow(clippy::too_many_arguments)]
fn posed_fit(
    game: &Game,
    request: &MapRequest,
    baked: &Baked,
    decor: &[Decoration],
    extra: &mut Extra,
    layers: &mut Layered,
    notes: &mut Vec<Note>,
    said: &mut Said,
    wanted: Vec<crate::posed::Posed>,
    mut not: BTreeMap<&'static str, Vec<i32>>,
) -> Result<Vec<crate::posed::Posed>> {
    let id = request.map;
    let width = game.map(id)?.width as usize;
    let room = request.layouts.iter().map(|l| l.0).max();
    let mut kept: Vec<crate::posed::Posed> = Vec::new();
    let build = |set: &[crate::posed::Posed]| -> Result<Layered> {
        let trial = Extra {
            posed: crate::posed::cells(set, width),
            spills: crate::posed::spills(set, width),
            ..extra.clone()
        };
        layered(
            game,
            id,
            request.window_colors,
            request.panorama.clone(),
            baked,
            decor,
            request.fuse_tiles,
            &trial,
        )
    };
    let try_with = |set: &[crate::posed::Posed], layers: &mut Layered| -> Result<bool> {
        let with = build(set)?;
        let fits = room.is_none_or(|r| with.converted.background.tiles.len() / 64 <= r);
        // And the same colours merged, not only as many: with as many, the
        // poses' colours can push others of the ground out, and the ground
        // comes out a shade off —Zounds' desert, map 34, on 2026-11-02—.
        let victims = |c: &Converted| {
            let mut v: Vec<_> = c
                .background
                .merges
                .iter()
                .map(|m| (m.victim, m.target))
                .collect();
            v.sort_unstable();
            v
        };
        // The ones drawn past their cells bring a person's colours where a
        // switch brings a few: the background may take more of the colour
        // memory, and the layer above fewer palettes, if neither merges
        // anything more for it.
        let spills = set.iter().any(|p| p.spill.is_some());
        let split = same_split(&layers.converted, &with.converted, None)
            || (spills && only_the_split_moved(&layers.converted, &with.converted));
        if fits
            && with.converted.way == layers.converted.way
            && split
            && victims(&layers.converted) == victims(&with.converted)
        {
            *layers = with;
            return Ok(true);
        }
        Ok(false)
    };
    // The ones that fit their cell as they are first, as if there were no
    // nudge, and then the shifted ones on top: room taken by a shifted one
    // never leaves out one that went in without the nudge —on Zounds' map
    // 156, on 2026-11-16, three events shifted in took the place of three
    // events that fit as they are—.
    // And last the ones drawn past their cells, which cost the cells around
    // them too.
    let (spilled, rest): (Vec<_>, Vec<_>) = wanted.iter().cloned().partition(|p| p.spill.is_some());
    let (exact, moved): (Vec<_>, Vec<_>) = rest.into_iter().partition(|p| p.shift == (0, 0));
    let mut before_spills = None;
    for tier in [exact, moved, spilled] {
        if tier.iter().any(|p| p.spill.is_some()) {
            before_spills = Some(kept.clone());
        }
        if tier.is_empty() {
            continue;
        }
        let mut all = kept.clone();
        all.extend(tier.iter().cloned());
        all.sort_by_key(|p| p.event);
        if try_with(&all, layers)? {
            kept = all;
            continue;
        }
        let mut groups: BTreeMap<String, Vec<&crate::posed::Posed>> = BTreeMap::new();
        for p in &tier {
            groups.entry(p.graphics[0].0.clone()).or_default().push(p);
        }
        let mut order: Vec<(String, Vec<&crate::posed::Posed>)> = groups.into_iter().collect();
        order.sort_by_key(|(name, ps)| (std::cmp::Reverse(ps.len()), name.clone()));
        for (_, group) in order {
            let mut trial = kept.clone();
            trial.extend(group.into_iter().cloned());
            trial.sort_by_key(|p| p.event);
            if try_with(&trial, layers)? {
                kept = trial;
            }
        }
    }
    // One drawn past its cell over a still event that stays an object
    // would be drawn under it: out, and again, until none is.
    let mut unsure: Vec<i32> = Vec::new();
    loop {
        let set: BTreeSet<usize> = kept.iter().map(|p| p.event).collect();
        let bad: Vec<usize> = kept
            .iter()
            .filter(|p| !p.relies.is_subset(&set))
            .map(|p| p.event)
            .collect();
        if bad.is_empty() {
            break;
        }
        unsure.extend(kept.iter().filter(|p| bad.contains(&p.event)).map(|p| p.id));
        kept.retain(|p| !bad.contains(&p.event));
        if !try_with(&kept, layers)? {
            // Fewer of them may still move the colours: then none of them,
            // drawn again as they went in before them.
            kept = before_spills.clone().unwrap_or_default();
            unsure.extend(wanted.iter().filter(|p| p.spill.is_some()).map(|p| p.id));
            *layers = build(&kept)?;
            break;
        }
    }
    if !unsure.is_empty() {
        unsure.sort_unstable();
        unsure.dedup();
        not.entry("it is drawn past its cell over a still event that stays an object")
            .or_default()
            .extend(unsure);
    }
    extra.posed = crate::posed::cells(&kept, width);
    extra.spills = crate::posed::spills(&kept, width);
    let ids = |list: &mut dyn Iterator<Item = i32>| {
        list.map(|i| i.to_string()).collect::<Vec<_>>().join(", ")
    };
    if !kept.is_empty() {
        notes.push(note(format!(
            "  map {id}: {} still event(s) drawn into the background, a block per pose: {}",
            kept.len(),
            ids(&mut kept.iter().map(|p| p.id))
        )));
    }
    // Drawn a few pixels off from where RM2k draws them: the log says
    // which and by how much, x right and y down, since the same graphic
    // that stays an object elsewhere is drawn where RM2k draws it.
    let moved: Vec<String> = kept
        .iter()
        .filter(|p| p.shift != (0, 0))
        .map(|p| format!("{} by ({:+}, {:+})", p.id, p.shift.0, p.shift.1))
        .collect();
    if !moved.is_empty() {
        notes.push(note(format!(
            "  map {id}: {} of them shifted into their cell, in pixels: {}",
            moved.len(),
            moved.join(", ")
        )));
    }
    let spilling: Vec<i32> = kept
        .iter()
        .filter(|p| p.spill.is_some())
        .map(|p| p.id)
        .collect();
    if !spilling.is_empty() {
        notes.push(note(format!(
            "  map {id}: {} of them drawn past their cells, where nobody can be behind them: {}",
            spilling.len(),
            ids(&mut spilling.iter().copied())
        )));
    }
    let left: Vec<i32> = wanted
        .iter()
        .filter(|w| !kept.iter().any(|k| k.event == w.event))
        .filter(|w| !not.values().flatten().any(|&i| i == w.id))
        .map(|w| w.id)
        .collect();
    if !left.is_empty() {
        notes.push(note(format!(
            "  map {id}: {} still event(s) stay objects: drawn into the background they move its colours or its tiles past the layouts: {}",
            left.len(),
            ids(&mut left.iter().copied())
        )));
    }
    let mut answer = Answer {
        took: kept.iter().map(|p| p.id).collect(),
        ..Answer::default()
    };
    answer.refuse(PAST_THE_MAP, left);
    for (why, who) in &not {
        notes.push(note(format!(
            "  map {id}: {} event(s) stay objects, {why}: {}",
            who.len(),
            ids(&mut who.iter().copied())
        )));
        answer.refuse(*why, who.iter().copied());
    }
    said.insert(Strategy::Still, answer);
    Ok(kept)
}

/// Why an event the rules let through is not drawn into the map.
const PAST_THE_MAP: &str =
    "drawn into the ground they move its colours, or its tiles past every layout";

/// The open cell nearest the centre of the map —open on all four sides and
/// without an event—; the geometric centre in a map with none, which is a
/// cutscene room always reached by teleport.
fn hero_start(
    passable: &[u8],
    width: usize,
    height: usize,
    used: &HashSet<(i32, i32)>,
) -> (i32, i32) {
    let (cx, cy) = ((width / 2) as i64, (height / 2) as i64);
    let mut best: Option<(i64, usize, usize)> = None;
    for y in 0..height {
        for x in 0..width {
            if passable[y * width + x] & ALL == ALL && !used.contains(&(x as i32, y as i32)) {
                let d = (x as i64 - cx).pow(2) + (y as i64 - cy).pow(2);
                if best.is_none_or(|(b, ..)| d < b) {
                    best = Some((d, x, y));
                }
            }
        }
    }
    match best {
        Some((_, x, y)) => (x as i32, y as i32),
        None => ((width / 2) as i32, (height / 2) as i32),
    }
}

/// The objects of the map: what `sprite` in the answer says.
#[derive(Default)]
pub struct Objects {
    pub tiles: Vec<u8>,
    pub palettes: Vec<Vec<Color>>,
    pub place: Vec<(Slot, usize, usize)>,
    /// Per leader candidate: its palette, its pose bank and its colours,
    /// or nothing for one without a graphic.
    pub actors: Vec<(i32, usize, Option<usize>, Vec<u16>)>,
    pub timer: Option<(usize, usize)>,
    /// Which entries of its palette the timer's digits take: see
    /// `timer_mask`. 0 without a timer.
    pub timer_mask: u16,
    pub animated: Vec<Key>,
    /// Each one's palette, for a page that gives an event that walks
    /// another graphic: see `page_graphic` in the runtime.
    pub animated_palettes: Vec<usize>,
    pub banks: Vec<(Key, Vec<u8>)>,
    /// Which of each bank's twelve poses this map can show, in the same
    /// order: see `cartridge_poses`.
    pub shows: Vec<BTreeSet<i32>>,
    /// Each graphic of command 34: its entry in the pose table or $FF, its
    /// palette, and the colours the console uploads into it when the hero
    /// takes it —for one in a leaders' palette, empty otherwise—.
    pub route_gfx: Vec<(usize, usize, Vec<u16>)>,
    pub rain: (usize, usize),
    /// The sandstorm's grains, `(first tile, palette, first entry)`: see
    /// `sand_grains`. All zero when the map has no room for them, and
    /// `None` when the cartridge does not carry them.
    pub sand: Option<(usize, usize, usize)>,
    pub turn_block: Option<usize>,
    pub image: (usize, usize),
    /// How many tiles the pictures reserve from there.
    pub image_tiles: usize,
    /// Whether the pictures went narrow: see `picture_of_image`.
    pub image_narrow: bool,
    /// The characters' palette some of the pictures' went into, which of
    /// them, and the entries they took: see `lend_pictures`.
    pub picture_lent: Option<(usize, Vec<bool>, u16)>,
    /// Which of [`PictureAsked::fewer`] went in, if one did.
    pub picture_fewer: Option<usize>,
    pub animation: Option<(usize, usize, usize, usize)>,
    /// The tiles past the bank that [`MapRequest::hud`] takes, if the map has
    /// room for it: see [`answer::Sprite::hud`].
    pub hud: Option<usize>,
    pub characters: usize,
    /// The still events that take turns in shared slots, if the map needed
    /// them.
    pub shared: Option<SharedObjects>,
    /// The cache of slots, if the map needed one.
    pub cache: Option<CacheObjects>,
    /// Whether the console mixes some of its characters with the colour
    /// math: they are in palettes 4 to 7 and nobody opaque is. See
    /// `fit_mixed` in the split.
    pub mixed: bool,
    /// The events drawn with a tile and their looks, if it has some: see
    /// [`crate::tiled`].
    pub tiled: Option<answer::Tiled>,
}

/// The cache of slots, as the console reads it: see
/// [`crate::sprites::cache`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CacheObjects {
    /// Each event drawn: the still pose it starts with —an index into
    /// `stills`, which is what its row carries instead of a tile—, or
    /// `None` if it walks and has a slot of its own; and its palette.
    pub events: Vec<(usize, Option<usize>, usize)>,
    /// The still poses there can be, in the order they are numbered: the
    /// graphic, its character's entry in the pose table and its palette.
    pub stills: Vec<(Graphic, usize, usize)>,
    /// Each slot's block in the sprite bank.
    pub slots: Vec<usize>,
    /// How many can be on screen at once by where they start: see
    /// `sprites::cache::peak`.
    pub peak: usize,
    /// The events whose row draws others beside them too, and how many pixels
    /// to the right of its cell it stands for it: see [`crate::joined`].
    pub joined: BTreeMap<usize, i32>,
}

/// How many events can wait for a slot of the cache, by where they start:
/// what `events-wait-for-a-slot` warns about. None without a cache.
fn waiting(done: &Whole) -> usize {
    done.objects
        .as_ref()
        .and_then(|o| o.cache.as_ref())
        .map_or(0, |c| c.peak.saturating_sub(c.slots.len()))
}

/// The slots still events take turns in, as the console reads them.
///
/// Its fields are its keys in the map's answer, in this order: see
/// [`crate::answer`].
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SharedObjects {
    /// Each event that takes turns: its slot, its pose —an index into
    /// `poses`— and the palette its character got.
    pub events: Vec<(usize, usize, usize, usize)>,
    /// The poses they show, as `(entry in the pose table, pose)`: the twelve
    /// poses of each character are in the cartridge, and the console uploads
    /// the one that comes into view.
    pub poses: Vec<(usize, i32)>,
    /// Each slot's block in the sprite bank.
    pub slots: Vec<usize>,
}

/// Everything the map came out as.
pub struct Whole {
    pub layers: Final,
    pub baked: BTreeMap<usize, (usize, i32)>,
    /// The decorative events painted into the background, by index: they
    /// are no longer events, so the caller leaves them out of its page
    /// table. See [`crate::decor`].
    pub decorative: Vec<usize>,
    /// The decorations painted below the hero and kept as events, masks
    /// behind BG1, by index. See [`Decoration::mask`].
    pub masks: Vec<usize>,
    pub notes: Vec<Note>,
    pub npcs: Vec<Npc>,
    pub palette_cap: usize,
    pub objects: Option<Objects>,
    pub start: (i32, i32),
    /// Who walks, animates still and turns: what the page table is built
    /// with, so the caller gets it back.
    pub moves: Moves,
    /// Each substitution the map can run, with its block pairs, and the
    /// ones whose blocks could not be built.
    pub substitutions: SubstitutionAnswer,
    /// Whether the pictures that went in are `picture_own` and not
    /// `picture`: see [`MapRequest::picture_own`].
    pub own_pictures: bool,
    /// Or the one of [`MapRequest::picture_tries`] that went in.
    pub pictures_tried: Option<usize>,
    /// Whether the pictures that went in are `picture_title` and not
    /// `picture`: see [`MapRequest::picture_title`].
    pub title_pictures: bool,
    /// Which of [`MapRequest::picture_over_map`] went in, if one did.
    pub over_map_pictures: Option<usize>,
    /// Which of [`MapRequest::picture_turns`] went in, if one did.
    pub turned_pictures: Option<usize>,
    /// The events drawn with a ChipSet tile that can go as 8x8 objects,
    /// whether or not they do: see [`crate::tiled::select`].
    pub tile_events: BTreeSet<usize>,
    /// The map's width, in cells.
    pub width: i32,
    /// The events that got a row only because a route dresses them, by
    /// RM2k id: see `dressed_by_routes`.
    pub dressed: Vec<i32>,
    /// The events the RAM's trim left out that are painted into the map, by
    /// RM2k id: they lose nothing. See [`crate::pieces`].
    pub painted_trimmed: Vec<i32>,
    /// The graphics drawn with someone else's palette.
    pub lent: BTreeSet<Key>,
    /// The still events drawn into the background's cells, in the order
    /// the console numbers them: the row, the graphic it starts with and
    /// its table. See [`crate::posed`].
    pub posed: Vec<(Npc, usize, crate::posed::Placed)>,
    /// The groups of still events drawn into the background: see
    /// [`crate::group`].
    pub groups: Vec<crate::group::Placed>,
    /// The still events that lose colours as objects and the background
    /// could take: see [`suggest`].
    pub suggested: answer::Suggested,
    /// What the strategies that draw events into the map did, and what its
    /// layers and its sprites are: see [`crate::report`].
    pub told: Told,
    /// How many distinct cells of the background were fused to fit: see
    /// `Drawn::fused` in [`crate::layers`].
    pub fused: usize,
    /// Whether some event the RAM left out was painted where not all the
    /// decorations went in at no cost.
    pub decor_at_a_cost: bool,
    /// What the map does not show of its events.
    pub waits: Waits,
    /// The events of its table that are only a drawing, by RM2k id: the ones
    /// [`painting_who_waits`] could paint.
    pub only_drawings: BTreeSet<i32>,
}

/// What a conversion tells of itself besides what it answers: what
/// `convert_with` hands to the [`Journal`].
#[derive(Default)]
pub struct Told {
    said: Said,
    steps: Vec<Step>,
    drawings: Vec<Drawing>,
    /// The events painted into the layer above the hero, by RM2k id.
    above: Vec<i32>,
    /// What each cell draws above him.
    above_cells: Vec<crate::above::Cell>,
    pictures: usize,
    animation: usize,
    /// The sprite tiles with a single slot of a cache none fits in.
    one_slot: Option<usize>,
    /// The events drawn as objects, by RM2k id.
    objects: Vec<i32>,
}

/// The final layers and their blocks.
pub struct Final {
    pub converted: Converted,
    /// The stretch of the panorama the map shows, if it shows one.
    pub panorama: Option<stage_layers::Panorama>,
    pub passability: Vec<u8>,
    pub blocks: Blocks,
}

/// The map `request.map`, whole.
///
/// As it always was, unless that fits none of `request.layouts`: then it is
/// converted again with the still events that are never on screen together
/// taking turns in the same slots —see [`plan_sharing`]—, and that one goes,
/// fitting or not. Only a map that does not fit changes: every other map
/// comes out byte for byte the same as without sharing.
///
/// **The pictures that would hide the map go over it only if the map loses
/// nothing** —[`MapRequest::picture_over_map`]—: it is converted as if it
/// had none of them, and once more with them, and that one goes if they are
/// drawn and nothing is lost that was not. The background layer still has
/// them if not, so they are not worth a character's colours, an event that
/// waits for its slot, nor a picture that fits today.
///
/// **On a map that also has small still ones to try** —`picture_tries`—, the
/// two sets go together first; if that costs the map something, the small
/// ones are settled alone, and the ones over the map are tried again only
/// where those did not go in: neither takes out the other.
///
/// **And one that does not fit, or only with its ground fused, is converted
/// again with its ground at 4 bits**: see [`four_bits`].
///
/// **And one without room for what the project puts before a character's
/// colours** —[`MapRequest::hud`]— is converted again keeping it: two of the
/// characters' palettes become one, the pair that loses least, as for an
/// inn's gold window, and a cache gives up a slot nobody waits for. That one
/// goes if it has the room and the map loses only shades: with the room
/// still missing nobody pays for it.
///
/// **And before the pictures of the common events the map runs a copy of**,
/// which share the bank with it: where those leave it no room the map goes with
/// its own, if so it has it. Every map has a copy of the ones that can run
/// there, and most never do; what `hud` names is read all the time.
///
/// **And one that fits as it is gives nothing up to paint what the RAM left
/// out**: if painting those at a cost —see [`unseen_pixels`]— leaves it without
/// something, it is converted painting only what costs it nothing. Vampires
/// Dawn's 239 lost its battle animation for seventeen pieces of a town. One
/// whose ground has to be fused, or that loses nothing more, keeps them.
///
/// Then, what its events that wait for a slot are worth: see
/// [`with_more_slots`] and [`painting_who_waits`].
pub fn convert(game: &Game, request: &MapRequest) -> Result<Whole> {
    let done = convert_unless_costly(game, request)?;
    let (request, done) = with_more_slots(game, request, done)?;
    painting_who_waits(game, &request, done)
}

/// `done`, with **more of its still events painted into the ground where
/// events wait for a slot of the cache or have no row**, if the map shows more
/// so.
///
/// One that is an object was taken to be seen, and painting it could cost the
/// ground no colour. But the credits of Unterwegs in Düsterburg, map 17, have
/// fifty events on a screen for twenty-two slots: a house and a forest built
/// out of them, of which a piece is missing wherever one looks. So the map is
/// converted again knowing who waits, where painting may cost the ground's
/// colours what it lets be seen —[`Waits`]—, and that one goes if in the end,
/// with the slots it came to have, what it does not show and what it draws in
/// another colour are less than what this one does not show, and it loses
/// nothing else.
fn painting_who_waits(game: &Game, request: &MapRequest, mut done: Whole) -> Result<Whole> {
    let could = &done.waits.concerned() & &done.only_drawings;
    if done.waits.waiting_now() == 0 || could.is_empty() || done.objects.is_none() {
        return Ok(done);
    }
    WAITING_IN.set(None);
    let request = MapRequest {
        waits: Some(Rc::new(done.waits.clone())),
        ..request.clone()
    };
    let with = convert_with_theirs(game, &request);
    let why = shows_no_more(&request, &done, &with);
    let id = request.map;
    let said = format!(
        "still events are painted into it for the {} its events do not show, waiting for a slot or with no row",
        done.waits.said()
    );
    match (with, why) {
        (Ok(mut with), None) => {
            let now = with.waits.said();
            with.notes
                .push(note(format!("  map {id}: more of its {said}; now, {now}")));
            Ok(with)
        }
        (_, why) => {
            let why = why.unwrap_or_default();
            done.notes.push(note(format!(
                "  map {id}: no more of its {said}: with them, {why}"
            )));
            Ok(done)
        }
    }
}

/// `done`, a map with a panorama of its own whose events wait for a slot, with
/// **the panorama in fewer tiles, if the layout that gives it those has more
/// for the sprites** and the map shows more so; and the request that asks it.
///
/// The layouts of a mode trade one for the other, and a map takes the first its
/// ground fits in. Map 37 of Unterwegs in Düsterburg, a cliff in the snow with
/// a strip of sky, kept 768 tiles for the sky and had eight slots for a forest
/// of events; with 640 for it, sixteen, and by where they stand nobody waits.
fn with_more_slots(game: &Game, request: &MapRequest, done: Whole) -> Result<(MapRequest, Whole)> {
    let mode = (done.layers.converted.panorama.as_ref()).map(|p| p.mode.number());
    let mut roomier = request.clone();
    let layouts = match (mode, &mut roomier.panorama) {
        (Some(mode), Some(budget)) if done.waits.waiting_now() > 0 => {
            budget.layouts.sort_by_key(|l| std::cmp::Reverse(l.sprites));
            let first = |of: &[crate::request::PanoramaLayout]| -> Option<usize> {
                of.iter().find(|l| l.mode == mode).map(|l| l.sprites)
            };
            let was = request.panorama.as_ref().and_then(|p| first(&p.layouts));
            first(&budget.layouts) > was
        }
        _ => false,
    };
    if !layouts || done.objects.is_none() {
        return Ok((request.clone(), done));
    }
    let with = convert_with_theirs(game, &roomier);
    if shows_no_more(request, &done, &with).is_some() {
        return Ok((request.clone(), done));
    }
    let mut with = with?;
    with.notes.push(note(format!(
        "  map {}: its panorama goes in fewer tiles, to leave them to the sprites, for the {} its events do \
         not show, waiting for a slot or with no row; now, {}",
        request.map,
        done.waits.said(),
        with.waits.said()
    )));
    Ok((roomier, with))
}

/// Why `with` is no better than `done`, which it is another way of converting
/// for the sake of who waits for a slot, or `None` if it is: what it does not
/// show of its events and what it draws in another colour, they or the ground,
/// are less, and it loses nothing else.
fn shows_no_more(request: &MapRequest, done: &Whole, with: &Result<Whole>) -> Option<String> {
    let with = match with {
        Err(e) => return Some(e.to_string()),
        Ok(with) if with.objects.is_none() => return Some("it does not convert".to_string()),
        Ok(with) if !has_room(with, request) && has_room(done, request) => {
            return Some("it has no room".to_string())
        }
        Ok(with) => with,
    };
    let waits = &done.waits;
    let (a, b) = (&done.layers.converted, &with.layers.converted);
    let cost = looks_lost(request, waits, a, b)
        + waits.fused(64 * with.fused.saturating_sub(done.fused) as u64);
    if with.waits.now() + cost >= waits.now() {
        return Some(format!(
            "{}, and as much as {} goes in the ground's colours",
            with.waits.said(),
            waits.share(cost)
        ));
    }
    let counted = [WAITS_FOR_A_SLOT, EVENTS_NOT_DRAWN];
    loses_more(with, done, &BTreeSet::new(), request.rain_falls, &counted)
        .map(|what| format!("it loses {what}"))
}

/// How much further from its own colours `with` draws the map than `without`:
/// what each merges, by [`waits::apart`], and what it would have fused.
/// See [`merged`] and [`past_the_ground`].
fn looks_lost(request: &MapRequest, waits: &Waits, without: &Converted, with: &Converted) -> u64 {
    let of = |merges: &[crate::background::Merge]| -> u64 {
        let look = |m: &crate::background::Merge| m.pixels * apart(m.victim, m.target);
        merges.iter().map(look).sum()
    };
    let lost = |c: &Converted| {
        seen_at_once(of(&c.background.merges), c.background.drawings)
            + of(&c.above.merges)
            + waits.fused(past_the_ground(c, request).unwrap_or(0))
    };
    let behind = panorama_pixels(without, with);
    let behind: u64 = behind.into_iter().map(|(a, b)| apart(a, b)).sum();
    lost(with).saturating_sub(lost(without)) + behind
}

/// The pixels of the panorama `with` draws in another colour than `without`,
/// which had more tiles or palettes for it.
fn panorama_lost(without: &Converted, with: &Converted) -> u64 {
    panorama_pixels(without, with).len() as u64
}

/// Those of [`panorama_lost`], each with its two colours.
fn panorama_pixels(without: &Converted, with: &Converted) -> Vec<(Color, Color)> {
    let picture = |c: &Converted| {
        let of = c.pictures.iter().find(|p| p.name == report::PANORAMA);
        of.map(|p| p.picture.clone())
    };
    let (Some(a), Some(b)) = (picture(without), picture(with)) else {
        return Vec::new();
    };
    let pairs = a.pixels.iter().zip(&b.pixels);
    pairs
        .map(|(&x, &y)| (color_of(&a, x), color_of(&b, y)))
        .filter(|(x, y)| x != y)
        .collect()
}

/// The colour of entry `i` of a decided picture, black where it draws nothing.
fn color_of(picture: &voodoo::Picture, i: u8) -> Color {
    let known = picture.colors.get(i as usize).copied().flatten();
    known.unwrap_or_default().into()
}

/// What a map shows where no event is: its ground, or what is behind it.
struct Shown {
    ground: Option<Rc<voodoo::Picture>>,
    behind: Option<Rc<voodoo::Picture>>,
}

impl Shown {
    fn of(c: &Converted) -> Shown {
        let picture = |name: &str| {
            let of = c.pictures.iter().find(|p| p.name == name);
            of.map(|p| p.picture.clone())
        };
        Shown {
            ground: picture("background"),
            behind: picture(report::PANORAMA),
        }
    }

    fn at(&self, x: i64, y: i64) -> Color {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return Color::default();
        };
        let entry = |p: &Rc<voodoo::Picture>, x: usize, y: usize| {
            let inside = x < p.width && y < p.height;
            let i = inside.then(|| p.pixels[y * p.width + x]);
            i.filter(|&i| i != 0).map(|i| color_of(p, i))
        };
        let ground = self.ground.as_ref().and_then(|p| entry(p, x, y));
        // The panorama's is as large as the stretch of it that is seen.
        let behind = || {
            let p = self.behind.as_ref()?;
            entry(p, x % p.width.max(1), y % p.height.max(1))
        };
        ground.or_else(behind).unwrap_or_default()
    }
}

/// [`convert`], but for its events that wait for a slot.
fn convert_unless_costly(game: &Game, request: &MapRequest) -> Result<Whole> {
    let done = convert_with_theirs(game, request)?;
    let kinds = |w: &Whole| -> BTreeSet<&'static str> {
        let lost = losses(&w.notes, &w.dressed, request.rain_falls);
        lost.into_iter().map(|(kind, _)| kind).collect()
    };
    let lost = kinds(&done);
    if !done.decor_at_a_cost || done.fused > 0 || lost.is_empty() {
        return Ok(done);
    }
    let request = MapRequest {
        decor_at_no_cost: true,
        ..request.clone()
    };
    let mut plain = convert_with_theirs(game, &request)?;
    let more: Vec<&str> = lost.difference(&kinds(&plain)).copied().collect();
    if more.is_empty() || plain.fused > 0 || !has_room(&plain, &request) {
        return Ok(done);
    }
    plain.notes.push(note(format!(
        "  map {}: of its events the RAM left out only the ones that cost it nothing are painted: with more it \
         loses {}",
        request.map,
        more.join(", ")
    )));
    Ok(plain)
}

/// [`convert`], but for what painting the events the RAM left out costs it.
fn convert_with_theirs(game: &Game, request: &MapRequest) -> Result<Whole> {
    request
        .journal
        .asked
        .set((pictures_asked(&request.picture), request.battle_animation));
    let done = convert_keeping_hud(game, request)?;
    let with_theirs = |w: &Whole| {
        w.objects
            .as_ref()
            .is_some_and(|o| o.image.0 != 0 && o.hud.is_none())
            && !w.own_pictures
            && w.over_map_pictures.is_none()
            && w.turned_pictures.is_none_or(|k| k == 0)
    };
    let (Some(_), Some(own), true) = (request.hud, &request.picture_own, with_theirs(&done)) else {
        return Ok(done);
    };
    let alone = MapRequest {
        picture: own.clone(),
        picture_own: None,
        // The first is with theirs, and the second without.
        picture_tries: request.picture_tries.iter().skip(1).cloned().collect(),
        picture_over_map: Vec::new(),
        // The first is theirs.
        picture_turns: (request.picture_turns.iter().enumerate())
            .map(|(k, asked)| asked.clone().filter(|_| k > 0))
            .collect(),
        ..request.clone()
    };
    let mut mine = convert_keeping_hud(game, &alone)?;
    if mine.objects.as_ref().is_none_or(|o| o.hud.is_none())
        || waiting(&mine) > waiting(&done)
        || mine.fused > done.fused
    {
        return Ok(done);
    }
    mine.pictures_tried = mine.pictures_tried.map(|k| k + 1);
    mine.own_pictures = mine.turned_pictures.is_none() && mine.pictures_tried.is_none();
    mine.notes.push(lost(
        "pictures-not-drawn",
        vec![],
        format!(
            "  map {}: WARNING, {THEIRS} aren't drawn here: with them there is no room for the \
             ones the project's `hud` names",
            request.map
        ),
    ));
    Ok(mine)
}

/// [`convert`], with room for [`MapRequest::hud`] beside the pictures it is asked,
/// if it can.
fn convert_keeping_hud(game: &Game, request: &MapRequest) -> Result<Whole> {
    let mut done = convert_without_hud(game, request)?;
    let Some(hud) = request.hud else {
        return Ok(done);
    };
    // With the inn's gold window's, if a page opens one: its tiles are in the
    // request's. The message's arrow alone yields to it: `arrow_room` in
    // rm2k-snes-mapdata.
    let needs = (hud.0, hud.1 + usize::from(request.gold_window));
    let mut why = "its tiles or its palettes".to_string();
    if !hud_fits(&done, request, needs) {
        let Some(objects) = &done.objects else {
            return Ok(done);
        };
        // The box's is one more only if it shares no strip's.
        let own_palette =
            (objects.animation).is_some_and(|(_, _, p, _)| p >= objects.palettes.len());
        let mut with = convert_without_hud(
            game,
            &MapRequest {
                hud_kept: Some(HudKept {
                    palettes: hud.1,
                    tiles: needs.0,
                    others: objects.image.1 + usize::from(own_palette),
                }),
                ..request.clone()
            },
        )?;
        if hud_fits(&with, request, needs) {
            match more_than_shades(&with, &done, request) {
                None => {
                    with.objects.as_mut().expect("it fits").hud = Some(needs.0);
                    return Ok(with);
                }
                Some(what) => why = what,
            }
        }
        done.notes.push(note(format!(
            "  map {}: no room for the pictures the project's `hud` names: {why}",
            request.map
        )));
        return Ok(done);
    }
    done.objects.as_mut().expect("it fits").hud = Some(needs.0);
    Ok(done)
}

/// Whether `done` leaves the tiles and the palettes `needs` says: the
/// palettes over the characters' and the battle animation's box's and under
/// the pictures', and the tiles past the bank in some layout it fits.
fn hud_fits(done: &Whole, request: &MapRequest, needs: (usize, usize)) -> bool {
    let Some(objects) = &done.objects else {
        return false;
    };
    let converted = &done.layers.converted;
    let low = (objects.palettes.len()).max(objects.animation.map_or(0, |(_, _, p, _)| p + 1));
    low + objects.image.1 + needs.1 <= OBJ_PALETTES
        && fits_in(
            converted.background.tiles.len() / 64,
            converted.above.tiles.len() / 32,
            objects.tiles.len() / 32 + needs.0,
            &layouts_for(converted, request),
        )
}

/// What `with`, the map keeping room for [`MapRequest::hud`], loses that
/// `without` it did not, besides colours drawn with the nearest there are, and
/// a rain that never falls on it.
fn more_than_shades(with: &Whole, without: &Whole, request: &MapRequest) -> Option<String> {
    if with.fused > without.fused {
        return Some("with it more of its background is fused".to_string());
    }
    if waiting(with) > waiting(without) {
        return Some("with it more events wait for a slot".to_string());
    }
    let of = |w: &Whole| losses(&w.notes, &with.dressed, request.rain_falls);
    let before = of(without);
    (of(with).into_iter())
        .filter(|(kind, _)| {
            !matches!(
                *kind,
                "palette-shared" | "timer-colors-lent" | "rain-colors-lent"
            ) && (*kind != "rain-not-drawn" || request.rain_falls)
        })
        .find(|loss| !before.contains(loss))
        .map(|(kind, _)| format!("with it the map loses {kind}"))
}

/// [`convert`] as if there were no `hud`, or keeping [`MapRequest::hud_kept`]:
///
/// **And one whose panorama is behind the letters of a message without its
/// background**, with the two as one picture if it can: see
/// [`with_its_panorama`].
fn convert_without_hud(game: &Game, request: &MapRequest) -> Result<Whole> {
    let Some(budget) = request.panorama.as_ref().filter(|p| !p.texts.is_empty()) else {
        return convert_at_a_depth(game, request);
    };
    let apart = MapRequest {
        panorama: Some(crate::request::PanoramaBudget {
            apart: true,
            ..budget.clone()
        }),
        ..request.clone()
    };
    let done = convert_at_a_depth(game, &apart)?;
    // Only for what the map's own pages say: a message that may never be
    // there is no reason to draw the map another way. And not on a map whose
    // pages swap its ChipSet —sent with no layouts at 4 bits, see
    // [`four_bits`]—: each one's drawing is converted alone, and all have to
    // go the same way.
    let over = &done.layers.converted.texts_over;
    let own = over.iter().zip(&budget.texts);
    let own = own.filter(|(&at, t)| at != 0 && !t.elsewhere).count();
    if own == 0 || budget.apart || request.four_bit_layouts.is_empty() {
        return Ok(done);
    }
    with_its_panorama(game, request, budget, done)
}

/// `done`, a map whose panorama is behind the letters of its messages, or the
/// map and the panorama as one picture —`one_picture` in
/// [`crate::layers`]—, in the most background tiles that cost it nothing
/// else: **its sprite bank is no smaller** —a battle animation's rows, the
/// cache's slots and the pictures are what is left of it—, no event waits
/// that did not and nothing more is lost. A picture with fewer tiles has more
/// cells fused, so past what the panorama loses apart there is none.
///
/// In the most any layout gives, A Blurred Line's map 64 had one of the three
/// rows of blocks of its battle animation.
fn with_its_panorama(
    game: &Game,
    request: &MapRequest,
    budget: &crate::request::PanoramaBudget,
    mut done: Whole,
) -> Result<Whole> {
    let id = request.map;
    let mut rooms: Vec<usize> = request.layouts.iter().map(|l| l.0).collect();
    rooms.sort_unstable();
    rooms.dedup();
    let mut why = "no layout".to_string();
    for &room in rooms.iter().rev() {
        let asked = MapRequest {
            panorama: Some(crate::request::PanoramaBudget {
                baked: room,
                ..budget.clone()
            }),
            ..request.clone()
        };
        let with = convert_at_a_depth(game, &asked)?;
        let converted = &with.layers.converted;
        if converted.way != Some(crate::background::panorama::Way::Baked) {
            why = converted.tried.last().cloned().unwrap_or(why);
            break;
        }
        let (bank, before) = (sprite_room(&with, request), sprite_room(&done, request));
        why = if bank < before {
            format!("in {room} tiles its sprites have {bank} and not {before}")
        } else if waiting(&with) > waiting(&done) {
            format!("in {room} tiles more events wait for a slot")
        } else if let Some(what) = loses_besides_tiles(&with, &done, request) {
            format!("in {room} tiles it loses {what}")
        } else {
            return Ok(with);
        };
    }
    done.notes.push(note(format!(
        "  map {id}: its panorama stays apart, behind the letters of a message without its \
         background: {why}"
    )));
    Ok(done)
}

/// [`loses_more`], but for the cells fused: how far what is seen is from the
/// game's drawing is what `one_picture` weighs.
fn loses_besides_tiles(with: &Whole, without: &Whole, request: &MapRequest) -> Option<String> {
    let of = |w: &Whole| losses(&w.notes, &with.dressed, request.rain_falls);
    let before = of(without);
    let mut more: Vec<String> = of(with)
        .difference(&before)
        .filter(|(kind, _)| *kind != "background-tiles-fused")
        .map(|(kind, _)| kind.to_string())
        .collect();
    more.extend(lent_more(&with.lent, &without.lent, &BTreeSet::new()));
    more.dedup();
    (!more.is_empty()).then(|| more.join(", "))
}

/// The sprite tiles of the layout the map gets, the first that holds it as
/// `vram_layout` in rm2k-snes-mapdata takes it; 0 if none does.
fn sprite_room(done: &Whole, request: &MapRequest) -> usize {
    layouts_for(&done.layers.converted, request)
        .into_iter()
        .find(|&layout| fits(done, &[layout]))
        .map_or(0, |(_, sprites, _)| sprites)
}

/// [`convert`], with its ground at 8 bits or at 4.
fn convert_at_a_depth(game: &Game, request: &MapRequest) -> Result<Whole> {
    let done = convert_at_its_depth(game, request)?;
    four_bits(game, request, done)
}

/// Whether the ground of a converted map is at 4 bits with nothing in BG3
/// and no panorama in BG2: `background::mode1::ground`.
fn ground_at_four_bits(converted: &Converted) -> bool {
    converted.background.bpp == 4 && converted.panorama.is_none() && converted.shade.is_none()
}

/// `done`, or the map with its ground at 4 bits, in mode 1, where a tile
/// takes half the VRAM and its colours go in palettes of fifteen instead of
/// one table.
///
/// Only a map `done` leaves out of every layout or with its ground fused is
/// asked: one that fits whole is not touched. And not one with something in
/// BG3 or a panorama in BG2, whose ways are others —see `Way`—.
///
/// **One that fits no layout goes at 4 bits if it fits so.** One that fits
/// by fusing goes **only if its project lists it**
/// —[`MapRequest::four_bits_asked`]—, and the log says of each how far both
/// are from the game's own drawing, by the same measure, for whoever
/// decides. Not by those numbers here (taro's, 2026-12-21: no number tuned
/// for these maps, and the project's word if there is no rule without one):
/// a fusion is a few cells very wrong and the palettes many a little, and no
/// plain mean weighs one against the other as the eye does. Of the ports'
/// forty-five, the mean of the squares sends three to 4 bits that look worse
/// so —a lake gone speckled, a wallpaper that loses its pink—, and the mean
/// of the distances, which keeps those, keeps one whose ruins the fusion
/// turns green.
fn four_bits(game: &Game, request: &MapRequest, mut done: Whole) -> Result<Whole> {
    let id = request.map;
    let listed = request.four_bits_asked;
    let left = |mut done: Whole, why: &str| {
        request.journal.skip(Strategy::FourBits, why);
        if listed {
            done.notes.push(note(format!(
                "  map {id}: WARNING, the project asks for its ground at 4 bits, and it stays at \
                 8: {why}"
            )));
        }
        Ok(done)
    };
    let converted = &done.layers.converted;
    if converted.panorama.is_some() || converted.shade.is_some() {
        return left(done, "its panorama, its veil or its shades decide its mode");
    }
    if request.four_bit_layouts.is_empty() || request.layouts.is_empty() {
        return left(done, "its pages swap its ChipSet");
    }
    let fit = |w: &Whole| fits(w, &layouts_for(&w.layers.converted, request));
    let fitted = fit(&done);
    if fitted && done.fused == 0 {
        return left(done, "it fits there with nothing fused");
    }
    let asked = MapRequest {
        four_bits: true,
        ..request.clone()
    };
    let mut with = match convert_at_its_depth(game, &asked) {
        Ok(with) => with,
        Err(e) => return left(done, &e.to_string()),
    };
    if !ground_at_four_bits(&with.layers.converted) || !fit(&with) {
        done.notes.push(note(format!(
            "  map {id}: with its ground at 4 bits it fits no VRAM layout either"
        )));
        return left(done, "at 4 it fits no VRAM layout");
    }
    if !fitted {
        with.notes.push(note(format!(
            "  map {id}: its ground goes at 4 bits, in mode 1: at 8 it fits no VRAM layout"
        )));
        return Ok(with);
    }
    let far = |w: &Whole| w.layers.converted.seen_loss.unwrap_or_default();
    let numbers = format!(
        "{:.2} from the game's own drawing at 8 bits, {} tiles fused, and {:.2} at 4{} (the mean \
         over the map of the squared distance in CIE Lab)",
        far(&done),
        done.fused,
        far(&with),
        match with.fused {
            0 => String::new(),
            n => format!(", {n} fused"),
        }
    );
    let other = loses_more(&with, &done, &BTreeSet::new(), request.rain_falls, &[])
        .map_or(String::new(), |what| format!("; at 4 it also loses {what}"));
    if listed {
        with.notes.push(note(format!(
            "  map {id}: its ground goes at 4 bits, in mode 1, as the project asks: \
             {numbers}{other}"
        )));
        return Ok(with);
    }
    done.notes.push(note(format!(
        "  map {id}: its ground stays at 8 bits, and `[graphics] four_bit_ground` would put it at \
         4: {numbers}{other}"
    )));
    Ok(done)
}

/// [`convert`] at the depth it is asked, and no other.
///
/// **Its events drawn with a ChipSet tile stay 32x32 objects unless the map
/// needs them small** —[`crate::tiled`]—: with them as 32x32, a line can go
/// past the slivers the PPU draws, events wait for a slot of the cache, or
/// the map fits no layout. Elsewhere the small ones only cost: four objects
/// a tile took Zounds' map 96, ten of them beside its switches, past a tick
/// per frame. The log says which way each map went, and why (taro's,
/// 2026-12-21, in the task
/// `a-tile-event-as-four-objects-costs-zounds-map-96-its-tick-per-frame`).
fn convert_at_its_depth(game: &Game, request: &MapRequest) -> Result<Whole> {
    // What the last map's conversion worked out of its reach is not this
    // one's: see `Memos` in `layers`.
    stage_layers::forget();
    forget();
    let id = request.map;
    let mut big = convert_whole(game, request)?;
    if big.tile_events.is_empty() {
        let why = "no event that takes a slot is drawn with a ChipSet tile";
        request.journal.skip(Strategy::SmallTiles, why);
        return Ok(big);
    }
    let count = big.tile_events.len();
    let slivers = crate::tiled::busiest_line(&big.npcs, &big.baked, &big.tile_events, big.width);
    let waits = waiting(&big);
    let why = if slivers > crate::tiled::LINE_SLIVERS {
        format!(
            "as 32x32 ones a line would take {slivers} slivers with the hero, of the {} the PPU \
             draws",
            crate::tiled::LINE_SLIVERS
        )
    } else if waits > 0 {
        format!("as 32x32 ones {waits} events could wait for a slot of the cache")
    } else if !request.layouts.is_empty()
        && !fits(&big, &layouts_for(&big.layers.converted, request))
    {
        "as 32x32 ones the map fits no VRAM layout".to_string()
    } else {
        big.notes.push(note(format!(
            "  map {id}: its {count} event(s) drawn with a tile stay 32x32 objects: a line takes \
             {slivers} slivers at most with the hero, and nobody waits for a slot"
        )));
        return Ok(big);
    };
    let mut small = convert_whole(
        game,
        &MapRequest {
            small_tiles: true,
            ..request.clone()
        },
    )?;
    small.notes.push(note(format!(
        "  map {id}: its {count} event(s) drawn with a tile go as 8x8 objects: {why}"
    )));
    Ok(small)
}

/// [`convert`], with the events drawn with a tile as `request` says.
fn convert_whole(game: &Game, request: &MapRequest) -> Result<Whole> {
    let (drawn, done) = convert_still(game, request)?;
    let mut done = with_turns(&drawn, request, done)?;
    // With the still ones the map does not have, if there are some, and then
    // without them. See `MapRequest::picture_over_map`.
    let mut why = None;
    for (k, all) in request.picture_over_map.iter().enumerate() {
        let stills = k == 0 && !request.picture_tries.is_empty();
        // The small ones that went in are not given up for these.
        if !stills && done.pictures_tried.is_some() {
            break;
        }
        stage_layers::forget();
        forget();
        let mut with = convert_dressed(
            if stills { game } else { &drawn },
            &MapRequest {
                picture: Some(all.clone()),
                picture_own: None,
                picture_tries: Vec::new(),
                picture_title: None,
                picture_over_map: Vec::new(),
                picture_turns: Vec::new(),
                ..request.clone()
            },
        )?;
        why = if with.objects.as_ref().is_none_or(|o| o.image.0 == 0) {
            Some(format!(
                "they don't fit, {} tiles in {} palette(s)",
                all.image.tiles, all.palettes
            ))
        } else if with.fused > done.fused {
            Some("with them more of its background is fused".to_string())
        } else if waiting(&with) > waiting(&done) {
            Some("with them more events wait for a slot".to_string())
        } else {
            loses_more(&with, &done, &BTreeSet::new(), request.rain_falls, &[])
                .map(|what| format!("with them the map loses {what}"))
        };
        if why.is_none() {
            if !stills {
                let lost = |n: &Note| n.text.contains(STILLS_LEFT);
                with.notes.extend(done.notes.into_iter().filter(lost));
            }
            with.over_map_pictures = Some(k);
            return Ok(with);
        }
    }
    if let Some(why) = why {
        done.notes.push(note(format!(
            "  map {}: the pictures that could be drawn over the map go in the background layer, \
             which hides it: {why}",
            request.map
        )));
    }
    Ok(done)
}

/// `done`, or the map with its pictures **taking turns in the bank** —the
/// ones that are never up together in the same tiles, uploaded as each is
/// shown: [`MapRequest::picture_turns`]—, if `done` leaves some out and the
/// map loses nothing it has for them: no more of its ground fused, no more
/// events waiting for a slot, nor anything else [`loses_more`] weighs. The
/// map's own alone only if the common events' do not go in so either, and
/// `done` has not the map's.
///
/// Last of all, since a picture in the bank is there on the frame it is
/// shown, and one that takes its turn a few later.
fn with_turns(game: &Game, request: &MapRequest, mut done: Whole) -> Result<Whole> {
    let drawn = |w: &Whole| w.objects.as_ref().is_some_and(|o| o.image.0 != 0);
    if drawn(&done) && !done.own_pictures && !done.title_pictures {
        return Ok(done);
    }
    let mut why = None;
    for (k, asked) in request.picture_turns.iter().enumerate() {
        let Some(asked) = asked else { continue };
        if k > 0 && drawn(&done) {
            break;
        }
        stage_layers::forget();
        forget();
        let mut with = convert_dressed(
            game,
            &MapRequest {
                picture: Some(asked.clone()),
                picture_own: None,
                picture_tries: Vec::new(),
                picture_title: None,
                picture_over_map: Vec::new(),
                picture_turns: Vec::new(),
                ..request.clone()
            },
        )?;
        why = if !drawn(&with) {
            Some(format!(
                "they don't fit, {} tiles in {} palette(s) or fewer",
                asked.image.tiles, asked.palettes
            ))
        } else if with.fused > done.fused {
            Some("with them more of its background is fused".to_string())
        } else if waiting(&with) > waiting(&done) {
            Some("with them more events wait for a slot".to_string())
        } else {
            loses_more(&with, &done, &BTreeSet::new(), request.rain_falls, &[])
                .map(|what| format!("with them the map loses {what}"))
        };
        if why.is_none() {
            if k > 0 {
                let theirs = |n: &Note| n.text.contains(THEIRS);
                with.notes.extend(done.notes.into_iter().filter(theirs));
            }
            with.notes.push(note(format!(
                "  map {}: its pictures take turns in {} tiles of the sprite bank, uploaded as \
                 each is shown: {}",
                request.map,
                asked.image.tiles,
                quoted(&asked.name)
            )));
            with.turned_pictures = Some(k);
            return Ok(with);
        }
    }
    if let Some(why) = why {
        done.notes.push(note(format!(
            "  map {}: its pictures don't go in taking turns either: {why}",
            request.map
        )));
    }
    Ok(done)
}

/// [`convert`] without the pictures that would hide the map: with the still
/// ones that are not part of it as objects, if it loses nothing for them
/// —[`MapRequest::picture_tries`]—, or with one of each number drawn. And the
/// game it was converted with, which says which of the two.
fn convert_still(game: &Game, request: &MapRequest) -> Result<(Game, Whole)> {
    let done = convert_dressed(game, request)?;
    if request.picture_tries.is_empty() {
        return Ok((game.clone(), done));
    }
    let own = request
        .picture_own
        .clone()
        .unwrap_or_else(|| request.picture.clone());
    for (k, asked) in request.picture_tries.iter().enumerate() {
        // Without the copies', only if they are lost anyway.
        if k > 0 && !done.own_pictures {
            break;
        }
        let with = MapRequest {
            picture: Some(asked.clone()),
            picture_own: Some(own.clone()),
            picture_tries: Vec::new(),
            ..request.clone()
        };
        let mut with = convert_dressed(game, &with)?;
        if !with.own_pictures {
            with.pictures_tried = Some(k);
            if k > 0 {
                let lost = |n: &Note| n.text.contains(THEIRS);
                with.notes.extend(done.notes.into_iter().filter(lost));
            }
            return Ok((game.clone(), with));
        }
    }
    // None went in: the map has one of each number drawn, as it had before
    // they were tried.
    let mine: Vec<&str> = own
        .as_ref()
        .map_or(Vec::new(), |p| p.name.split(", ").collect());
    let last = &request.picture_tries[request.picture_tries.len() - 1].name;
    let left: Vec<&str> = last.split(", ").filter(|n| !mine.contains(n)).collect();
    let note = lost(
        "pictures-not-drawn",
        vec![],
        format!(
            "  map {}: WARNING, the pictures {} {STILLS_LEFT}: the map has no \
             room for them besides its own{}",
            request.map,
            quoted(&left.join(", ")),
            if game.fallback_pictures.is_empty() {
                ""
            } else {
                ", and one is drawn into it for good"
            }
        ),
    );
    let (game, mut done) = if game.fallback_pictures.is_empty() {
        (game.clone(), done)
    } else {
        stage_layers::forget();
        forget();
        let mut drawn = Game {
            fallback_pictures: Vec::new(),
            ..game.clone()
        };
        drawn
            .map_pictures
            .extend(game.fallback_pictures.iter().cloned());
        drawn.map_pictures.sort_by_key(|p| p.number);
        let done = convert_dressed(&drawn, request)?;
        (drawn, done)
    };
    done.notes.push(note);
    Ok((game, done))
}

/// What the note of the copies' pictures says, to find it.
pub const THEIRS: &str = "the pictures of its common events and of the pages that jump to it,";
/// And that of the still ones that found no room as objects.
const STILLS_LEFT: &str = "aren't drawn as they come and go";

/// [`convert_still`] with the pictures it is asked and no others: whether the
/// rows a route dresses cost the map something, and [`convert_fitting`].
fn convert_dressed(game: &Game, request: &MapRequest) -> Result<Whole> {
    let with = convert_fitting(game, request)?;
    if with.dressed.is_empty() {
        return Ok(with);
    }
    let bare = MapRequest {
        pages: request
            .pages
            .iter()
            .map(|p| ScannedPage {
                route_graphics: Vec::new(),
                ..p.clone()
            })
            .collect(),
        ..request.clone()
    };
    let mut without = convert_fitting(game, &bare)?;
    let dressing = worn_when_dressed(&with.npcs, request);
    let weighed_not = [WAITS_FOR_A_SLOT];
    let Some(what) = loses_more(&with, &without, &dressing, request.rain_falls, &weighed_not)
    else {
        return Ok(with);
    };
    without.notes.push(lost(
        "dressed-not-drawn",
        with.dressed.clone(),
        format!(
        "  map {}: WARNING, events {} draw nothing on any page and a route dresses them, and they \
         aren't drawn: with them the map loses {what}",
        request.map,
        with.dressed.iter().map(i32::to_string).collect::<Vec<_>>().join(", ")
    ),
    ));
    Ok(without)
}

/// The graphics only the rows a route dresses show: each one's first, which
/// its row carries, and the rest its routes give it —one route stands Garry
/// up and sits him down—, but those another event also shows, on a page or
/// from a route, or the hero takes. Until 2026-12-23 it was only the first,
/// and an event whose second graphic was lent a palette was left out of the
/// map for its own cost.
fn worn_when_dressed(npcs: &[Npc], request: &MapRequest) -> BTreeSet<Key> {
    let dressed: BTreeSet<usize> = npcs
        .iter()
        .filter(|n| n.dressed())
        .map(|n| n.event)
        .collect();
    let mut worn: BTreeSet<Key> = npcs
        .iter()
        .filter(|n| n.dressed())
        .map(|n| (n.charset.clone(), n.index))
        .collect();
    let mut others: BTreeSet<Key> = request.hero_takes.clone();
    others.extend(npcs.iter().filter(|n| !n.dressed()).flat_map(Npc::keys));
    for (event, k) in request.pages.iter().flat_map(|p| p.given_graphics()) {
        if let Some(key) = request.route_graphics.get(k) {
            if dressed.contains(&event) {
                worn.insert(key.clone());
            } else {
                others.insert(key.clone());
            }
        }
    }
    let first =
        |k: &Key| (npcs.iter()).any(|n| n.dressed() && (&n.charset, n.index) == (&k.0, k.1));
    worn.retain(|k| first(k) || !others.contains(k));
    worn
}

/// What the map converted `with` the rows a route dresses loses that it does
/// not `without` them, if anything: a loss of another kind, or of another
/// event, or a graphic lent a palette that is not one of the `dressing`
/// ones nor a tile —see [`lent_more`]—. The dressed characters drawn with someone else's palette, or
/// waiting for a slot of the cache, are their own cost and go; the map's
/// pictures, its animations or its characters' colours are not paid for
/// them.
///
/// **Nor the raindrops lent a palette, unless they can be seen and look like
/// another colour**: a `rain-colors-lent` counts only on a map where some
/// page can make it rain —`rain_falls`—, and there only when a drop is drawn
/// farther than [`RAIN_SHADE`] from its grey. Every map of a game that sets
/// rain anywhere carries the drops, so without this a character a route
/// dresses was left out of a map it never rains on, for drops nobody sees:
/// A Blurred Line's Forem —Kersh, by his sprite— at the factory, map 83,
/// for `(6, 6, 7)` drawn `(6, 6, 6)`. taro chose the drops paying over
/// Kersh missing or the pump's red light, and asked for it as a rule for
/// every map (2026-11-27).
///
/// **Nor the kinds in `unweighed`**, which each comparison chooses: for the
/// rows a route dresses, [`WAITS_FOR_A_SLOT`]. The furthest from the hero
/// waits a moment for a slot, and one not drawn is missing from its whole
/// scene: on map 164 of Unterwegs in Düsterburg, its three heroes.
fn loses_more(
    with: &Whole,
    without: &Whole,
    dressing: &BTreeSet<Key>,
    rain_falls: bool,
    unweighed: &[&str],
) -> Option<String> {
    let mut more = more_losses(
        &with.notes,
        &without.notes,
        &with.dressed,
        rain_falls,
        unweighed,
    );
    more.extend(lent_more(&with.lent, &without.lent, dressing));
    more.dedup();
    (!more.is_empty()).then(|| more.join(", "))
}

/// The losses `with` says that `without` does not, as [`loses_more`] names
/// them.
fn more_losses(
    with: &[Note],
    without: &[Note],
    dressed: &[i32],
    rain_falls: bool,
    unweighed: &[&str],
) -> Vec<String> {
    losses(with, dressed, rain_falls)
        .difference(&losses(without, dressed, rain_falls))
        .filter(|(kind, _)| !unweighed.contains(kind))
        .map(|(kind, e)| match e {
            Some(e) => format!("{kind} (event {e})"),
            None => kind.to_string(),
        })
        .collect()
}

/// The loss a note says, when two tries of a map are compared by what they
/// lose: all but the pictures sharing colours, which is what being drawn
/// costs them where the map leaves few palettes —out of the map they lose
/// all of them— and takes nothing from the rest; and the timer in fewer
/// colours, which is the one that yields to everything else.
fn weighed(note: &Note) -> Option<&'static str> {
    (note.loss).filter(|&kind| kind != PICTURES_TOGETHER && kind != TIMER_FEWER)
}

/// The loss of a timer whose digits are drawn in fewer colours than its
/// System has: see [`timer_looks`].
const TIMER_FEWER: &str = "timer-fewer-colors";

/// The loss of a map whose events may be more at once than its cache has
/// slots.
const WAITS_FOR_A_SLOT: &str = "events-wait-for-a-slot";

/// The loss of a map with more drawn events than the console's table holds.
const EVENTS_NOT_DRAWN: &str = "events-not-drawn";

/// The loss of pictures drawn in fewer palettes than they asked for: see
/// [`picture_way`].
const PICTURES_TOGETHER: &str = "pictures-share-colors";

/// The losses `notes` say that [`loses_more`] weighs, by kind and event: not
/// the `dressed` events' own, nor a palette lent —[`lent_more`] weighs
/// those—, nor the raindrops' colours lent where they do not count.
///
/// **A note about no event is told by its kind alone**, here and in the
/// other comparisons of two tries —the common events' pictures, the pictures
/// first, the fused ground, the pictures' join—, so a second loss of a kind
/// the map already had passes. Counted on 2026-12-18 over the thirteen
/// ports: it never happened in the other four, and here once, Ib's map 104,
/// where Mary —a character a route dresses— makes two more characters share
/// a palette. Telling the notes apart would leave her out of the map, which
/// loses more.
fn losses(
    notes: &[Note],
    dressed: &[i32],
    rain_falls: bool,
) -> BTreeSet<(&'static str, Option<i32>)> {
    let mut out = BTreeSet::new();
    for n in notes {
        let Some(kind) = weighed(n) else { continue };
        if kind == "palette-lent" {
            continue;
        }
        if kind == "rain-colors-lent" && (!rain_falls || n.distance <= RAIN_SHADE) {
            continue;
        }
        if n.events.is_empty() {
            out.insert((kind, None));
        }
        for e in &n.events {
            if !dressed.contains(e) {
                out.insert((kind, Some(*e)));
            }
        }
    }
    out
}

/// How far a raindrop drawn with someone else's colour may be from its own
/// grey and still weigh less than a character a route dresses, as
/// `lab_distance` measures it: a CIE76 difference of 10, squared and in
/// tenths. Under it the drop reads as its grey a shade off —at the factory,
/// `(6, 6, 7)` drawn `(6, 6, 6)` is 5.5—; past it, as another colour, and
/// the character goes as before. See [`loses_more`].
const RAIN_SHADE: i64 = 100 * 100;

/// The graphics drawn with someone else's palette `with` the dressed rows
/// that were not `without` them, as [`loses_more`] names them: not the
/// `dressing` ones, which are their own cost.
///
/// **Nor a tile event's.** The split serves the tiles last, after every
/// character and the routes' graphics —`drawable_npcs`: "a tile goes in
/// only while it fits"—, so a tile that ends up lent is the order the map
/// already chose, not a loss the dressed ones cause. And it is the cheap
/// end of the trade: on The Book of Three's lava tunnels, map 46, the rope
/// bridge's two tiles lent a palette are 344 pixels with one blue for
/// another, against Eilonwy and Gurgi missing from the rescue scene; on A
/// Blurred Line's factory, map 83, the pump's tile is nine pixels against
/// Forem. The log still names them, in the map's "drawn with someone
/// else's" line (2026-10-20).
fn lent_more(
    with: &BTreeSet<Key>,
    without: &BTreeSet<Key>,
    dressing: &BTreeSet<Key>,
) -> Vec<String> {
    with.iter()
        .filter(|k| !without.contains(*k) && !dressing.contains(*k))
        .filter(|k| !k.0.starts_with(TILE_PREFIX))
        .map(|k| format!("{}:{}'s palette", k.0, k.1))
        .collect()
}

/// The map with its pictures drawn, in slots that lose nothing seen, if it
/// fits so: still events taking turns in shared slots, or a cache where, by
/// where they start, no event waits for one. `None` otherwise, and when the
/// pictures did not go in after all —their palettes—: then the map is
/// better converted without them, as it was. The caller still compares its
/// bank with the one without them: see [`no_bigger`].
fn slots_with_pictures(game: &Game, request: &MapRequest) -> Result<Option<Whole>> {
    let drawn = |w: &Whole| w.objects.as_ref().is_some_and(|o| o.image.0 != 0);
    let sharing = |w: &Whole| {
        w.objects.as_ref().is_some_and(|o| o.shared.is_some())
            && drawn(w)
            && fits(w, &layouts_for(&w.layers.converted, request))
    };
    let shared = convert_with(game, request, Mode::Share, None)?;
    if sharing(&shared) {
        let done = first_if_unreached(game, request, shared, Mode::Share, sharing)?;
        return Ok(Some(done));
    }
    let caching = |w: &Whole| {
        w.objects.as_ref().is_some_and(|o| o.cache.is_some())
            && drawn(w)
            && fits(w, &layouts_for(&w.layers.converted, request))
            && waiting(w) == 0
    };
    let cached = convert_with(game, request, Mode::Cache, None)?;
    if caching(&cached) {
        let done = first_if_unreached(game, request, cached, Mode::Cache, caching)?;
        return Ok(Some(done));
    }
    Ok(None)
}

/// Whether `with`'s sprite bank is no longer than `without`'s: what goes
/// past the bank —the common events' small pictures, the message arrow's
/// objects— loses no room to it. Zounds' map 60 took its sign's 384 tiles
/// in a cache of 4 slots, and the record player's pictures stopped fitting
/// there (2026-12-04).
fn no_bigger(with: &Whole, without: &Whole) -> bool {
    let tiles = |w: &Whole| w.objects.as_ref().map_or(0, |o| o.tiles.len());
    tiles(with) <= tiles(without)
}

/// The most of a pair's shown pixels joining its two palettes for the
/// map's pictures may draw in another colour, in percent: Desert
/// Nightmare's map 28 draws 0.83 % so, which taro took for its silhouette
/// (2026-11-29). Sunset Over Imdahl's, El Dorado's and Zounds' maps that
/// would join to show theirs move 2.5 to 17 %, and are a choice of looks
/// not yet made (2026-12-05).
const JOIN_FOR_PICTURES_PERCENT: u64 = 1;

/// [`convert_dressed`] without its question —whether the rows a route
/// dresses cost the map something—: as it always was, fitting a layout,
/// and, if the map's own pictures did not go in, once more with two of its
/// characters' palettes made one for them —`join_for_pictures`—.
///
/// That one is taken only if the pictures go in, the pair loses little
/// —[`JOIN_FOR_PICTURES_PERCENT`]—, nothing else is lost that was not
/// —the shared palette's own loss aside— and the bank is no longer
/// ([`no_bigger`]). Never for the common events' copies, which go in only
/// if they cost nothing: then `picture_own` is set. Desert Nightmare's
/// warehouse, map 28: its silhouette coming down from the cabinet and its
/// green marks found seven palettes taken by its characters and one by
/// the battle animation's box (taro's, 2026-11-29).
fn convert_fitting(game: &Game, request: &MapRequest) -> Result<Whole> {
    let done = convert_fitting_as_asked(game, request)?;
    let drawn = |w: &Whole| w.objects.as_ref().is_some_and(|o| o.image.0 != 0);
    if request.picture.is_none()
        || request.picture_own.is_some()
        || request.join_for_pictures
        || request.fuse_tiles.is_some()
        || drawn(&done)
    {
        return Ok(done);
    }
    let joining = MapRequest {
        join_for_pictures: true,
        ..request.clone()
    };
    let joined = convert_fitting_as_asked(game, &joining)?;
    let kinds = |w: &Whole| -> BTreeSet<&'static str> {
        w.notes
            .iter()
            .filter_map(weighed)
            .filter(|k| !matches!(*k, "palette-shared" | "pictures-not-drawn" | "palette-lent"))
            .collect()
    };
    let shared = joined
        .notes
        .iter()
        .filter(|n| n.loss == Some("palette-shared"))
        .count()
        > done
            .notes
            .iter()
            .filter(|n| n.loss == Some("palette-shared"))
            .count();
    if drawn(&joined)
        && shared
        && kinds(&joined).is_subset(&kinds(&done))
        && no_bigger(&joined, &done)
        && (request.layouts.is_empty()
            || fits(&joined, &layouts_for(&joined.layers.converted, request)))
    {
        return Ok(joined);
    }
    Ok(done)
}

/// [`convert_fitting`] without trying the pictures' join.
///
/// **A map whose background leaves its bands no palette goes without its
/// pictures**, as when they fit no layout: which palettes the ground takes is
/// known only now, and the emission has no words for a band without one
/// —`band_words` in rm2k-snes-convert, which leaves the whole map out—.
/// All of them go, those that are no band too: they are one bank of tiles,
/// all or none, until the task `a-map-s-small-pictures-go-in-all-or-none`.
/// Vampires Dawn's ice forest, map 399, whose trees' shades take palettes 0
/// and 1 and its ground the rest: once its bank had room for its title,
/// "eiswald", the map was missing from the cartridge (2026-12-21).
fn convert_fitting_as_asked(game: &Game, request: &MapRequest) -> Result<Whole> {
    let done = convert_as_they_fit(game, request)?;
    let Some(asked) = &request.picture else {
        return Ok(done);
    };
    let drawn = done.objects.as_ref().is_some_and(|o| o.image.0 != 0);
    // Its own alone, or its titles alone, were asked on their own already.
    if !drawn || done.own_pictures || done.title_pictures || bands_coloured(&done, asked) {
        return Ok(done);
    }
    let without = MapRequest {
        picture: None,
        picture_title: None,
        ..request.clone()
    };
    let mut done = convert_fitting(game, &without)?;
    done.notes.push(lost(
        "pictures-not-drawn",
        vec![],
        format!(
            "  map {}: WARNING, the pictures {} aren't drawn here: some go as a band of BG2, \
             and the map's background leaves it no palette",
            request.map,
            quoted(&asked.name)
        ),
    ));
    Ok(done)
}

/// Whether `asked`, the pictures `done` was converted with, get their
/// colours: either none is a band of BG2, or the background leaves the bands
/// a palette. See [`crate::bands::band_palette`].
fn bands_coloured(done: &Whole, asked: &PictureAsked) -> bool {
    !asked.bands || band_palette(&BandColors::of(&done.layers.converted)).is_some()
}

/// [`convert_fitting_as_asked`] without looking at the bands' palette.
fn convert_as_they_fit(game: &Game, request: &MapRequest) -> Result<Whole> {
    // The pictures of the common events' copies go in only if they cost
    // nothing: the map as it is, with them placed and fitting a layout.
    // Otherwise the map is converted with its own, as if it had no copies,
    // and loses none of what it had before them —a still event's
    // animation, its own pictures—.
    // What it loses is compared by its notes: the rain, a battle
    // animation's box, a palette lent, which the pictures' palettes can
    // take before anything fails to fit.
    if let Some(own) = &request.picture_own {
        let without = MapRequest {
            picture: own.clone(),
            picture_own: None,
            ..request.clone()
        };
        let mut done = convert_fitting(game, &without)?;
        let plain = convert_with(game, request, Mode::Plain, None)?;
        let placed = plain.objects.as_ref().is_some_and(|o| o.image.0 != 0);
        let losses = |w: &Whole| {
            let mut kinds: Vec<&str> = w.notes.iter().filter_map(weighed).collect();
            kinds.sort_unstable();
            kinds
        };
        if placed
            && (request.picture.as_ref()).is_none_or(|asked| bands_coloured(&plain, asked))
            && (request.layouts.is_empty()
                || fits(&plain, &layouts_for(&plain.layers.converted, request)))
            && losses(&plain) == losses(&done)
        {
            return Ok(plain);
        }
        let full = request.picture.as_ref().map_or("", |p| p.name.as_str());
        let mine: Vec<&str> = own
            .as_ref()
            .map_or(Vec::new(), |p| p.name.split(", ").collect());
        // By name: the same picture shown elsewhere is the map's and theirs,
        // and then the note names them all.
        let mut theirs: Vec<&str> = full.split(", ").filter(|n| !mine.contains(n)).collect();
        if theirs.is_empty() {
            theirs = full.split(", ").collect();
        }
        done.notes.push(lost(
            "pictures-not-drawn",
            vec![],
            format!(
                "  map {}: WARNING, {THEIRS} {}, aren't drawn here: the map has no room \
             for them besides its own",
                request.map,
                quoted(&theirs.join(", "))
            ),
        ));
        done.own_pictures = true;
        return Ok(done);
    }
    let plain = convert_with(game, request, Mode::Plain, None)?;
    if request.layouts.is_empty() || fits(&plain, &layouts_for(&plain.layers.converted, request)) {
        let fitting = |w: &Whole| {
            request.layouts.is_empty() || fits(w, &layouts_for(&w.layers.converted, request))
        };
        return first_if_unreached(game, request, plain, Mode::Plain, fitting);
    }
    let looks = plain.moves.looks;
    let journal = &request.journal;
    if request.picture.is_none() {
        let why = "it draws no small picture";
        journal.skip(Strategy::WithoutPictures, why);
        journal.skip(Strategy::FewerPictures, why);
        let why = "a map gives its masks up only to keep its small pictures, and it draws none";
        journal.skip(Strategy::WithoutMasks, why);
    }
    // A map that fits no layout **with its pictures** is converted again
    // without them, before anything else: the pictures are what came last,
    // and they are the one thing whose absence the map survives —their
    // commands are accepted without being done—. Anything but fewer still
    // events animating, which is only looks.
    //
    // **Slots that lose nothing go before both**: still events taking
    // turns, or a cache where nobody waits, are not seen, and the pictures
    // are. The pictures were dropped before them on 2026-10-02, the day
    // before there was a cache; Desert Nightmare's warehouse, map 28, lost
    // the silhouette coming down from its cabinet that way, with never
    // more than 10 events in view and room for a cache of 10 beside its
    // pictures (2026-12-04). As long as the bank grows no longer than
    // without them: past it go things that are seen too.
    if let Some(asked) = &request.picture {
        let without = MapRequest {
            picture: None,
            ..request.clone()
        };
        let mut dropped = None;
        if request.picture_title.is_none() {
            let why = "none of its small pictures can go without the others: none is a title";
            journal.skip(Strategy::FewerPictures, why);
        }
        if plain.masks.is_empty() {
            let why = "no event painted above the hero is kept as a mask";
            journal.skip(Strategy::WithoutMasks, why);
        }
        if let Some(done) = slots_with_pictures(game, request)? {
            let alone = convert_fitting(game, &without)?;
            if no_bigger(&done, &alone) {
                return Ok(done);
            }
            dropped = Some(alone);
        }
        // Then the masks, before anything seen: their sprite tiles are what
        // the map took on last, and without them its pieces are drawn as
        // before them, flattened. Before the join of two characters'
        // palettes too —see `convert_fitting`—, which this conversion
        // without masks still tries if its pictures do not go in.
        // Vampires Dawn's maps 298 and 318 show Valnar's five pictures, which
        // stopped fitting with one and seven masks.
        if !plain.masks.is_empty() && !request.no_masks {
            let without = MapRequest {
                no_masks: true,
                ..request.clone()
            };
            let mut done = convert_fitting(game, &without)?;
            if !done
                .notes
                .iter()
                .any(|n| n.loss == Some("pictures-not-drawn"))
            {
                done.notes.push(lost(
                    "masks-for-pictures",
                    vec![],
                    format!(
                        "  map {}: its decorative events above the hero are painted into the layer \
                         above, flattened, and not kept as masks: with their sprite tiles the \
                         pictures {} fit no VRAM layout",
                        request.map,
                        quoted(&asked.name)
                    ),
                ));
                return Ok(done);
            }
        }
        if let Some(done) = fewer_still_animations(game, request, looks)? {
            return Ok(done);
        }
        let mut done = match dropped {
            Some(done) => done,
            None => convert_fitting(game, &without)?,
        };
        // **A background the map fuses without its pictures is fused with
        // them first**: the fusion is the very last step because it changes
        // what is seen, but a map that ends up fusing its ground anyway
        // loses nothing more for its pictures if they fit beside the same
        // fusion. Taken only if it fuses no more cells than the map without
        // them and loses nothing else they did not. Vampires Dawn's earth
        // shrine, map 321: 401 background tiles fused to 383 either way, and
        // its title and skull, 109 tiles, fit beside them in "+above".
        if done.fused > 0 && request.fuse_tiles.is_none() && request.picture_own.is_none() {
            let veiled = plain.layers.panorama.as_ref().is_some_and(|p| p.veil);
            if let Some(room) = fusable(&plain, request) {
                if let Some(fused) = fused_to_fit(game, request, room, veiled)? {
                    let kinds = |w: &Whole| -> BTreeSet<&'static str> {
                        w.notes
                            .iter()
                            .filter_map(weighed)
                            .filter(|k| {
                                !matches!(*k, "pictures-not-drawn" | "background-tiles-fused")
                            })
                            .collect()
                    };
                    // Drawn, and within BG2's reach if some are bands.
                    let drawn = |w: &Whole| {
                        w.objects.as_ref().is_some_and(|o| {
                            o.image.0 != 0 && bands_reached(w, o.image.0 + o.image_tiles, request)
                        })
                    };
                    if drawn(&fused)
                        && fused.fused <= done.fused
                        && kinds(&fused).is_subset(&kinds(&done))
                    {
                        return Ok(fused);
                    }
                }
            }
        }
        // **Then the place titles alone, before none**: a map's small
        // pictures are one bank of tiles, all or none, and a title as wide
        // as the screen went out with pictures that never show with it.
        // The title goes last (taro's, 2026-12-08, in the task
        // `a-title-the-vram-cannot-hold-is-not-drawn`): Vampires Dawn's
        // Tranak, map 126, fits without the five `Valnar` pictures of the
        // gate guards' scene. This is that rule for titles alone; dropping
        // the costliest of any pictures, round by round, is the task
        // `a-map-s-small-pictures-go-in-all-or-none`'s.
        if let Some(title) = &request.picture_title {
            let alone = MapRequest {
                picture: Some(title.clone()),
                picture_title: None,
                ..request.clone()
            };
            let mut kept = convert_fitting(game, &alone)?;
            if kept.objects.as_ref().is_some_and(|o| {
                o.image.0 != 0 && bands_reached(&kept, o.image.0 + o.image_tiles, request)
            }) {
                let titles: Vec<&str> = title.name.split(", ").collect();
                let rest: Vec<&str> = asked
                    .name
                    .split(", ")
                    .filter(|n| !titles.contains(n))
                    .collect();
                kept.notes.push(lost(
                    "pictures-not-drawn",
                    vec![],
                    format!(
                        "  map {}: WARNING, the pictures {} aren't drawn here: with them its \
                         titles {} fit no VRAM layout, and the titles go in alone",
                        request.map,
                        quoted(&rest.join(", ")),
                        quoted(&title.name)
                    ),
                ));
                kept.title_pictures = true;
                return Ok(kept);
            }
        }
        done.notes.push(lost(
            "pictures-not-drawn",
            vec![],
            format!(
            "  map {}: WARNING, the pictures {} aren't drawn here: with their {} tiles the map \
             fits no VRAM layout",
            request.map,
            quoted(&asked.name),
            asked.image.tiles
        ),
        ));
        return Ok(done);
    }
    let shared = convert_with(game, request, Mode::Share, None)?;
    let shares = shared.objects.as_ref().is_some_and(|o| o.shared.is_some());
    if shares && fits(&shared, &layouts_for(&shared.layers.converted, request)) {
        return Ok(shared);
    }
    // And a map that does not fit even so gets a cache of slots —see
    // `sprites::cache`—, if one fits.
    let cached = convert_with(game, request, Mode::Cache, None)?;
    if cached.objects.as_ref().is_some_and(|o| o.cache.is_some())
        && fits(&cached, &layouts_for(&cached.layers.converted, request))
    {
        // A cache where events can wait for a slot loses more than a torch
        // that stands still: in a cache each one that animates wants a slot
        // of its own while in view —one per speed of a look since
        // 2026-10-17, when twins share it—. Fewer of them first, and if events wait
        // even with none, none if that is fewer waiting. Vampires Dawn's
        // 236 and 240 went from no wait to waiting when they animated.
        if looks == 0 || waiting(&cached) == 0 {
            return Ok(cached);
        }
        if let Some(done) = fewer_still_animations(game, request, looks)? {
            return Ok(done);
        }
        let none = convert_with(game, request, Mode::Cache, Some(0))?;
        let fits_none = none.objects.as_ref().is_some_and(|o| o.cache.is_some())
            && fits(&none, &layouts_for(&none.layers.converted, request));
        return Ok(if fits_none && waiting(&none) < waiting(&cached) {
            none
        } else {
            cached
        });
    }
    // Then fewer still events animating, before anything that loses more
    // than looks: see `fewer_still_animations`.
    if let Some(done) = fewer_still_animations(game, request, looks)? {
        return Ok(done);
    }
    // Last, the battle animation's box, which is 64 tiles of sprites and,
    // unlike the poses, has no way of taking less: a map that fits nothing
    // with it loses the animations —the ROM draws none where the box is
    // not— and not the conversion. After sharing slots and the cache, which
    // keep it: the animations are lost only if nothing else fits.
    if request.battle_animation {
        let without = MapRequest {
            battle_animation: false,
            ..request.clone()
        };
        let mut done = convert_fitting(game, &without)?;
        if fits(&done, &layouts_for(&done.layers.converted, &without)) {
            done.notes.push(lost(
                "battle-animations-not-drawn",
                vec![],
                format!(
                    "  map {}: WARNING, battle animations aren't drawn here: their box's {} tiles \
                 don't fit in the sprite bank",
                    request.map,
                    crate::sprites::extras::ANIMATION_TILES
                ),
            ));
            return Ok(done);
        }
    } else {
        let why = "no page of it shows a battle animation";
        journal.skip(Strategy::WithoutAnimations, why);
    }
    let worst = if shares { shared } else { plain };
    // The very last: the background has more distinct tiles than any layout
    // holds, and the cells most alike are fused until it does. After all the
    // rest, because every one of them changes less of what is seen. Only
    // where a layout would hold the map's sprites and upper tiles: fusing
    // does nothing for a map that is over on those.
    //
    // Those of the conversion with a cache too, which are the fewest: with
    // walkers enough, the slots of the other two hold no layout and only
    // the cache fits, once the background is fused. Vampires Dawn's 163
    // is that since its walkers by a movement type walk, 2026-10-14.
    if request.fuse_tiles.is_none() {
        // Under a veil, the roomier of the two: its layouts are the
        // panorama's, and the one with the most ground —448, with 256
        // sprites— holds only the cached conversion's sprites. Taking the
        // worst's first left Tradan's ground at 384 where 448 fit. Only
        // there, for now: on another map it would move what is fused.
        // The veil drawn, not the one asked: a map whose own panorama is
        // seen does not draw it.
        let veiled = worst.layers.panorama.as_ref().is_some_and(|p| p.veil);
        let room = if veiled {
            fusable(&worst, request).max(fusable(&cached, request))
        } else {
            fusable(&worst, request).or_else(|| fusable(&cached, request))
        };
        if let Some(room) = room {
            if let Some(done) = fused_to_fit(game, request, room, veiled)? {
                return Ok(done);
            }
        } else {
            journal.skip(Strategy::Fused, not_fusable(&cached, request));
        }
    }
    Ok(worst)
}

/// `request` converted with its background fused down to `room` tiles,
/// asking for fewer each time it comes out over, up to [`FUSE_TRIES`]
/// times; `None` if it never fits a layout.
fn fused_to_fit(
    game: &Game,
    request: &MapRequest,
    room: usize,
    veiled: bool,
) -> Result<Option<Whole>> {
    let mut cap = room;
    for _ in 0..FUSE_TRIES {
        let asked = MapRequest {
            fuse_tiles: Some(cap),
            ..request.clone()
        };
        let done = convert_fitting(game, &asked)?;
        if fits(&done, &layouts_for(&done.layers.converted, request)) {
            return Ok(Some(done));
        }
        let bytes = tile_bytes(&done.layers.converted);
        // The count the fusion aims at is not the console's to the
        // tile —the animated families' come after it, and Voodoo
        // keeps a blank one—: it asks for as many fewer as it was
        // over by.
        let spent = done.layers.converted.background.tiles.len() / bytes;
        if spent <= room || cap <= spent - room {
            break;
        }
        // A veil's map is flattened, and a cell fewer fused is
        // hardly a tile fewer: Vampires Dawn's 181 went 449, 449,
        // 449 asking one fewer each time, and ran out of tries. It
        // asks for eight fewer at least.
        let step = if veiled {
            (spent - room).max(VEIL_FUSE_STEP)
        } else {
            spent - room
        };
        if cap <= step {
            break;
        }
        cap -= step;
    }
    Ok(None)
}

/// Whether a band whose tiles end at tile `end` of `done`'s sprite bank is
/// within BG2's reach: in every layout but those whose layer above has more
/// than [`ABOVE_SHARED`] tiles BG2 reaches the whole bank, and in those
/// —"+above", whose BG2 base moves down— only its first [`BAND_REACH`]
/// tiles (`band_words` in rm2k-snes-convert, which stops the conversion
/// otherwise). Vampires Dawn's Tranak, map 126: its title alone went in at
/// tile 192, 110 tiles, in "+above" (2026-12-08).
fn bands_reached(done: &Whole, end: usize, request: &MapRequest) -> bool {
    let layouts: Vec<(usize, usize, usize)> = layouts_for(&done.layers.converted, request)
        .into_iter()
        .filter(|l| l.2 <= ABOVE_SHARED)
        .collect();
    end <= BAND_REACH || fits(done, &layouts)
}

/// `done`, the map with its pictures converted in `mode`, or **the same
/// with them first in the sprite bank** —see [`MapRequest::pictures_first`]—
/// if some are bands that end past BG2's reach in `done` and first they do
/// not: the rows of blocks after the hero's go to them, where BG2 reaches
/// them, and the characters past the first row go after. Only then, so a
/// map whose bands BG2 already reaches keeps its bank as it was; and only
/// if first is still what the caller took `done` for —`taken`: it fits a
/// layout, and its slots are shared, or cached with nobody waiting— and
/// loses nothing `done` did not.
///
/// Vampires Dawn's Tranak, map 126: its title alone went in at tile 192,
/// 110 tiles, in "+above", whose BG2 reaches the bank's first 256, and the
/// conversion stopped it in `band_words`; first, it goes in at 64 (taro's
/// 1, 2026-12-15, in the task
/// `tranak-shannar-and-the-ice-forest-titles-are-still-not-shown`).
fn first_if_unreached(
    game: &Game,
    request: &MapRequest,
    done: Whole,
    mode: Mode,
    taken: impl Fn(&Whole) -> bool,
) -> Result<Whole> {
    if !request.picture.as_ref().is_some_and(|p| p.bands) {
        return Ok(done);
    }
    let reached = |w: &Whole| {
        w.objects
            .as_ref()
            .is_some_and(|o| o.image.0 != 0 && bands_reached(w, o.image.0 + o.image_tiles, request))
    };
    let drawn = done.objects.as_ref().is_some_and(|o| o.image.0 != 0);
    if request.pictures_first || !drawn || reached(&done) {
        return Ok(done);
    }
    let first_request = MapRequest {
        pictures_first: true,
        ..request.clone()
    };
    let first = convert_with(game, &first_request, mode, None)?;
    let kinds =
        |w: &Whole| -> BTreeSet<&'static str> { w.notes.iter().filter_map(weighed).collect() };
    if reached(&first) && taken(&first) && kinds(&first).is_subset(&kinds(&done)) {
        return Ok(first);
    }
    Ok(done)
}

/// The tiles the layer above has in every layout but "+above", which BG2
/// shares with the message window: past them it moves BG2's base. See
/// `LAYOUT_WINDOW_ABOVE` in rm2k-snes-mapdata's `vram.rs`.
const ABOVE_SHARED: usize = 128;

/// How many of the sprite bank's first tiles BG2 reaches past its base in
/// "+above": see [`bands_reached`].
const BAND_REACH: usize = 256;

/// How many times the fusion asks for fewer tiles before giving up.
const FUSE_TRIES: usize = 4;

/// The fewest a veil's map asks for each time: see the fusion's loop.
const VEIL_FUSE_STEP: usize = 8;

/// The map with the most looks of its still events animating that fits a
/// layout the way `convert` would have fitted it with all of them —plain,
/// or sharing slots or with a cache nobody waits for when it has no
/// pictures—, or `None` if
/// it does not fit that way even with none: then what goes is something
/// else, and the animations are kept as long as they can be.
///
/// A still event that animates costs a slot —see `moves`—, and it is the
/// cheapest thing to lose: it only changes how something looks, where the
/// pictures, the battle animations or the fused ground lose what is shown.
/// So it goes before them, and not as a fixed number per map: until
/// 2026-10-15 it was four events, all or none, and The Book of Three's
/// opening hall, whose six torches take four slots, animated none.
///
/// It searches by halves, as if each look more never made the map fit
/// better. It is not exactly so —a look's three poses can move the
/// palette split—, and the cost of being wrong is animating one look
/// fewer than could: not worth a conversion per look on maps with dozens.
fn fewer_still_animations(
    game: &Game,
    request: &MapRequest,
    looks: usize,
) -> Result<Option<Whole>> {
    if looks == 0 {
        let why = "no still event animates";
        request.journal.skip(Strategy::FewerAnimated, why);
        return Ok(None);
    }
    let fitting = |k: usize| -> Result<Option<Whole>> {
        let plain = convert_with(game, request, Mode::Plain, Some(k))?;
        if fits(&plain, &layouts_for(&plain.layers.converted, request)) {
            return Ok(Some(plain));
        }
        if request.picture.is_some() {
            return Ok(None);
        }
        let shared = convert_with(game, request, Mode::Share, Some(k))?;
        if shared.objects.as_ref().is_some_and(|o| o.shared.is_some())
            && fits(&shared, &layouts_for(&shared.layers.converted, request))
        {
            return Ok(Some(shared));
        }
        let cached = convert_with(game, request, Mode::Cache, Some(k))?;
        // A cache only if nobody waits for a slot: see `convert`.
        if cached.objects.as_ref().is_some_and(|o| o.cache.is_some())
            && waiting(&cached) == 0
            && fits(&cached, &layouts_for(&cached.layers.converted, request))
        {
            return Ok(Some(cached));
        }
        Ok(None)
    };
    let Some(mut best) = fitting(0)? else {
        return Ok(None);
    };
    // `low` fits and `high` —all of them, which `convert` already tried— does not.
    let (mut low, mut high) = (0, looks);
    while high - low > 1 {
        let middle = (low + high) / 2;
        match fitting(middle)? {
            Some(done) => {
                low = middle;
                best = done;
            }
            None => high = middle,
        }
    }
    Ok(Some(best))
}

/// The most background tiles a layout that holds the map's sprites and
/// upper tiles gives it, if the background is what it is over on.
fn fusable(done: &Whole, request: &MapRequest) -> Option<usize> {
    let objects = done.objects.as_ref()?;
    let converted = &done.layers.converted;
    let (sprites, above) = (objects.tiles.len() / 32, converted.above.tiles.len() / 32);
    layouts_for(converted, request)
        .into_iter()
        .filter(|&(_, s, a)| sprites <= s && above <= a)
        .map(|(b, _, _)| b * 64 / tile_bytes(converted))
        .max()
}

/// Why [`fusable`] has nothing for `done`, the conversion with the fewest
/// sprites.
fn not_fusable(done: &Whole, request: &MapRequest) -> String {
    let above = done.layers.converted.above.tiles.len() / 32;
    let room = layouts_for(&done.layers.converted, request);
    let most = room.iter().map(|l| l.2).max().unwrap_or(0);
    if above > most {
        format!(
            "its layer above the hero is {above} tiles and no layout has more than {most} for it, \
             however few the ground's"
        )
    } else {
        "no layout holds its sprites and its layer above the hero, however few the ground's tiles"
            .to_string()
    }
}

/// Bytes of a tile of the map's ground: at 4 bits two go in a layout's unit.
fn tile_bytes(converted: &Converted) -> usize {
    converted.background.bpp * 8
}

/// How a conversion lays out the slots: one per pose or walker, as always;
/// with the still ones that are never seen together taking turns —see
/// [`plan_sharing`]—; or with a cache —see [`crate::sprites::cache`]—.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Plain,
    Share,
    Cache,
}

/// What a cache conversion asks of the bank, before knowing how many slots
/// fit: the still poses there can be, who asks for what and how many can
/// be on screen at once by where they start.
struct CacheAsked {
    /// The still poses, sorted: an event showing one asks for its index.
    stills: Vec<Graphic>,
    /// By event drawn: the still pose it starts with, or `None` if it has
    /// a slot of its own while in view.
    events: Vec<(usize, Option<usize>)>,
    peak: usize,
    /// More slots than this are never used at once: one per still pose and
    /// one per event of its own.
    wanted: usize,
    /// See [`CacheObjects::joined`].
    joined: BTreeMap<usize, i32>,
}

/// Whether the map fits some layout: what `rm2k-snes-mapdata` will ask
/// of it. A map that stopped fits: what it says is the stop.
fn fits(done: &Whole, layouts: &[(usize, usize, usize)]) -> bool {
    let Some(objects) = &done.objects else {
        return true;
    };
    let converted = &done.layers.converted;
    let background = converted.background.tiles.len() / 64;
    let above = converted.above.tiles.len() / 32;
    fits_in(background, above, objects.tiles.len() / 32, layouts)
}

/// The layouts a converted map can get: a map that shows its panorama
/// gets one of the panorama's for its mode that hold its panorama's tiles;
/// any other, the request's.
fn layouts_for(converted: &Converted, request: &MapRequest) -> Vec<(usize, usize, usize)> {
    let (behind, rooms) = rooms_for(converted, request);
    let behind = behind.map_or(0, |(_, tiles, _)| tiles);
    rooms
        .into_iter()
        .filter(|room| behind <= room.behind)
        .map(|room| (room.ground, room.sprites, room.above))
        .collect()
}

/// The layouts of [`layouts_for`], the ones too small for its third layer
/// too; and that layer, if it has one: what it is, its tiles, and the bytes
/// of one.
#[allow(clippy::type_complexity)]
fn rooms_for(
    converted: &Converted,
    request: &MapRequest,
) -> (Option<(&'static str, usize, usize)>, Vec<Tiles>) {
    if let Some(shade) = &converted.shade {
        let rooms = request.shade.iter().map(|l| Tiles {
            ground: l.background,
            sprites: l.sprites,
            above: l.above,
            behind: l.shade,
        });
        let behind = (report::SHADES, shade.tiles.len() / 16, 16);
        return (Some(behind), rooms.collect());
    }
    let plain = |&(ground, sprites, above): &(usize, usize, usize)| Tiles {
        ground,
        sprites,
        above,
        behind: 0,
    };
    match (&converted.panorama, &request.panorama) {
        (Some(p), Some(budget)) => {
            let bytes = if p.mode.number() == 1 { 16 } else { 32 };
            let rooms = budget.of_mode(p.mode.number()).map(|l| Tiles {
                ground: l.background,
                sprites: l.sprites,
                above: l.above,
                behind: l.panorama,
            });
            let behind = (report::PANORAMA, p.tiles.len() / bytes, bytes);
            (Some(behind), rooms.collect())
        }
        // A tilemap entry names 1024 tiles, 512 units of two at 4 bits.
        _ if ground_at_four_bits(converted) => {
            let rooms = request.four_bit_layouts.iter().map(|l| Tiles {
                ground: l.0.min(MAX_TILES / 2),
                ..plain(l)
            });
            (None, rooms.collect())
        }
        _ => (None, request.layouts.iter().map(plain).collect()),
    }
}

fn fits_in(
    background: usize,
    above: usize,
    sprites: usize,
    layouts: &[(usize, usize, usize)],
) -> bool {
    layouts
        .iter()
        .any(|&(b, s, a)| background <= b && sprites <= s && above <= a)
}

/// `SetEventLocation` and `SwapEventLocations`: they move an event without
/// a route, so one moved by them is not still where it stands.
const SET_EVENT_LOCATION: i32 = 10860;
const SWAP_EVENT_LOCATIONS: i32 = 10870;
/// "This event" in a command's event parameter.
const THIS_EVENT: i32 = 10005;

/// The events something can place elsewhere: the map's pages' and the
/// common events' `SetEventLocation` and `SwapEventLocations`. "This event" in
/// a common event is whoever can call it: see `callers_that` in
/// [`crate::pieces`].
fn placed(events: &[Event], commons: &crate::pieces::Commons) -> BTreeSet<usize> {
    let targets = |code: i32, params: &[i32]| -> Vec<i32> {
        match code {
            SET_EVENT_LOCATION => params.iter().take(1).copied().collect(),
            SWAP_EVENT_LOCATIONS => params.iter().take(2).copied().collect(),
            _ => Vec::new(),
        }
    };
    let by_id = |id: i32| events.iter().position(|e| e.id == id);
    let mut out = crate::pieces::callers_that(events, commons, |code, params| {
        targets(code, params).contains(&THIS_EVENT)
    });
    for (k, event) in events.iter().enumerate() {
        for page in &event.pages {
            for (code, params) in &page.commands {
                for t in targets(*code, params) {
                    out.extend(if t == THIS_EVENT { Some(k) } else { by_id(t) });
                }
            }
        }
    }
    for (code, params) in commons.values().flatten() {
        out.extend(targets(*code, params).into_iter().filter_map(by_id));
    }
    out
}

/// The still events that go in one object with the ones beside them.
#[derive(Default)]
struct JoinedStills {
    /// How many.
    events: usize,
    /// By event whose row draws several: see [`CacheObjects::joined`].
    nudge: BTreeMap<usize, i32>,
    /// The same, and all the ones it draws.
    members: BTreeMap<usize, Vec<(usize, Graphic)>>,
    /// What each pose of each character made for them draws.
    drawn: BTreeMap<Key, Vec<JoinedPose>>,
}

/// An object of several events: where each one's cell is from its left side,
/// in pixels, and its graphic, back to front.
type JoinedPose = Vec<(i32, Graphic)>;

/// The note of the events `out` that lose their row, by index, of the `all` a
/// map draws.
fn not_drawn(id: i32, all: usize, out: &[usize], events: &[Event]) -> Note {
    let ids: Vec<i32> = out.iter().map(|&e| events[e].id).collect();
    let said: Vec<String> = ids.iter().map(i32::to_string).collect();
    lost(
        EVENTS_NOT_DRAWN,
        ids,
        format!(
            "  map {id}: WARNING, {all} drawn events and the console's table holds {NPC_MAX}: events {} \
             aren't drawn, and still run, block and trigger",
            said.join(", ")
        ),
    )
}

/// `npcs` with as many of the `cut` ones as `room` rows hold when those that
/// `can` share an object do, the first placed first, and which.
fn with_room(
    npcs: &mut Vec<Npc>,
    mut cut: Vec<Npc>,
    can: &BTreeMap<usize, crate::joined::Can>,
    room: usize,
) -> BTreeSet<usize> {
    cut.sort_by_key(|n| n.event);
    loop {
        let mut all: Vec<Npc> = npcs.iter().chain(&cut).cloned().collect();
        let groups = crate::joined::groups(&all, can);
        let spared: usize = groups.iter().map(|g| g.events.len() - 1).sum();
        if cut.is_empty() || all.len() - spared <= room {
            all.sort_by_key(|n| n.event);
            *npcs = all;
            return cut.iter().map(|n| n.event).collect();
        }
        cut.pop();
    }
}

/// The rows of `npcs` that can share an object with the ones beside them, and
/// what [`crate::joined::groups`] asks of each: those nothing moves, turns,
/// animates, dresses, flashes, hides nor changes the look of, whatever the
/// game does; not `others`, which are drawn some other way.
#[allow(clippy::too_many_arguments)]
fn can_join(
    game: &Game,
    request: &MapRequest,
    events: &[Event],
    npcs: &[Npc],
    who: &Moves,
    dressing: &BTreeMap<usize, Vec<Key>>,
    sheets: &crate::sprites::character::Sheets,
    split: &Split,
    others: impl Fn(usize) -> bool,
) -> Result<BTreeMap<usize, crate::joined::Can>> {
    let commons = game.common_events()?;
    // Whoever a common event moves by "this event" too, and whoever another
    // map's page does.
    let moved = crate::posed::named(events, &commons, &request.test_commands);
    let named = named_in(events, &game.common_commands()?, request);
    let leaders: BTreeSet<usize> = who.follows.values().copied().collect();
    let mut can = BTreeMap::new();
    for n in npcs {
        let e = n.event;
        let still = !n.changes
            && n.tile_pass.is_none()
            && n.layers.iter().all(|&l| l == n.layer)
            && !events[e].pages.iter().any(|p| p.translucent)
            && !moved.contains(&e)
            && !named.contains(&events[e].id)
            && !dressing.contains_key(&e)
            && !request.also_walk.contains(&e)
            && !who.movable.contains(&e)
            && !who.animates_still.contains(&e)
            && !who.follows.contains_key(&e)
            && !leaders.contains(&e)
            && !who.turning.contains_key(&e)
            && !who.turners.contains(&e)
            && !others(e);
        if !still || !crate::posed::always_there(events, n, &commons) {
            continue;
        }
        let key = (n.charset.clone(), n.index);
        let Some(palette) = split.palette_of.get(&key) else {
            continue;
        };
        let Some(image) = sheets.get(&key.0).and_then(Option::as_ref) else {
            continue;
        };
        let Some(columns) = crate::joined::columns(image, n.index, n.pose) else {
            continue;
        };
        // Not the leaders', whose colours change with who leads, nor from one
        // the console mixes with what is under it to one it does not.
        let of_its_kind = |k: usize| {
            !split.leader_owned.contains(&k)
                && palette_mixed(split, k) == palette_mixed(split, palette)
        };
        let costs = split.palettes.iter().enumerate().map(|(k, colours)| {
            of_its_kind(k)
                .then(|| crate::joined::cost(image, n.index, n.pose, colours))
                .flatten()
        });
        let cost = costs.collect();
        can.insert(
            e,
            crate::joined::Can {
                palette,
                columns,
                cost,
            },
        );
    }
    Ok(can)
}

/// The rows of `npcs` that `can` share an object, sharing it: the first of
/// each group is left with a graphic made for it, and the others go.
fn join_stills(
    id: i32,
    npcs: &mut Vec<Npc>,
    can: &BTreeMap<usize, crate::joined::Can>,
    split: &mut Split,
    poses: &mut BTreeMap<Key, BTreeSet<i32>>,
) -> JoinedStills {
    let mut out = JoinedStills::default();
    // The characters made, by palette: each holds the poses of twelve objects.
    let mut made: BTreeMap<usize, Vec<JoinedPose>> = BTreeMap::new();
    let mut gone: BTreeSet<usize> = BTreeSet::new();
    let mut looks: Vec<(usize, usize, usize)> = Vec::new();
    for group in crate::joined::groups(npcs, can) {
        // What it draws, from its own left side: the same tree elsewhere is
        // the same object.
        let drawn: JoinedPose = group
            .events
            .iter()
            .filter_map(|e| npcs.iter().find(|n| n.event == *e))
            .map(|n| {
                let left = n.x * rm2k_rules::chipset::TILE - group.left;
                (left, (n.charset.clone(), n.index, n.pose))
            })
            .collect();
        let first = group.events[0];
        let palette = group.palette;
        let of = made.entry(palette).or_default();
        let at = of.iter().position(|d| *d == drawn).unwrap_or_else(|| {
            of.push(drawn);
            of.len() - 1
        });
        looks.push((first, palette, at));
        let graphics = of[at].iter().map(|(_, g)| g.clone());
        let members = group.events.iter().copied().zip(graphics).collect();
        out.members.insert(first, members);
        out.events += group.events.len();
        out.nudge.insert(first, group.nudge);
        gone.extend(&group.events[1..]);
    }
    npcs.retain(|n| !gone.contains(&n.event));
    let twelve = crate::sprites::character::SPRITE_POSES as usize;
    let key = |palette: usize, at: usize| -> Key {
        (format!("@joined~{id}~{palette}"), (at / twelve) as i32)
    };
    for (event, palette, at) in looks {
        if let Some(npc) = npcs.iter_mut().find(|n| n.event == event) {
            (npc.charset, npc.index) = key(palette, at);
            npc.pose = (at % twelve) as i32;
        }
    }
    for (palette, objects) in made {
        for (at, drawn) in objects.into_iter().enumerate() {
            let key = key(palette, at);
            split.palette_of.set(key.clone(), palette);
            poses
                .entry(key.clone())
                .or_default()
                .insert((at % twelve) as i32);
            out.drawn.entry(key).or_default().push(drawn);
        }
    }
    out
}

/// The twelve poses of `key`, a character made for objects of several events,
/// as [`pose_bank`] gives any other's: the ones past the last are blank.
fn joined_poses(
    sheets: &crate::sprites::character::Sheets,
    drawn: &[JoinedPose],
    split: &Split,
    key: &Key,
) -> Result<Vec<u8>> {
    let palette = split.palette_of.get(key).unwrap_or(0);
    let mut out = Vec::new();
    for of in drawn {
        let mut each = Vec::with_capacity(of.len());
        for (cell, graphic) in of {
            let image = sheet(sheets, &graphic.0).map_err(|b| Bad::new(b.0))?;
            each.push((*cell, image, graphic));
        }
        out.extend(crate::joined::compose(&each, &split.palettes[palette]).concat());
    }
    out.resize(
        crate::sprites::character::SPRITE_POSES as usize * crate::sprites::character::POSE_BYTES,
        0,
    );
    Ok(out)
}

/// Which still events take turns in shared slots.
#[derive(Default)]
struct Plan {
    /// By event: its slot and the pose it shows.
    of: BTreeMap<usize, (usize, Graphic)>,
    /// Each slot's poses, in order: the first is the one the bank starts
    /// with.
    slots: Vec<Vec<Graphic>>,
}

/// The still events that take turns in shared slots, or `None` if no slot
/// would hold two different poses.
///
/// One takes turns if nothing moves it —no route, no animation in place,
/// no `SetEventLocation`—, it is not baked into the map, and every page that
/// draws it draws the same pose: the console uploads the pose of whoever
/// comes into view, and that is only right if where it stands and what it
/// shows never change. One whose pose a still event that does not take
/// turns already shows keeps that one's slot, as always. The rest are
/// coloured by [`share_slots`]; a slot where everyone shows the same pose
/// is an ordinary still slot, and only those with more than one go to the
/// console.
fn plan_sharing(
    npcs: &[Npc],
    movable: &BTreeSet<usize>,
    baked: &Baked,
    placed: &BTreeSet<usize>,
) -> Option<Plan> {
    let shows = |npc: &Npc| -> BTreeSet<Graphic> {
        let mut out = BTreeSet::from([(npc.charset.clone(), npc.index, npc.pose)]);
        if npc.changes {
            out.extend(
                npc.graphics
                    .iter()
                    .flatten()
                    .filter(|g| !npc.outside.contains(&(g.0.clone(), g.1)))
                    .cloned(),
            );
        }
        out
    };
    let mut fixed: BTreeSet<Graphic> = BTreeSet::new();
    let mut candidates = Vec::new();
    for npc in npcs.iter().filter(|n| !movable.contains(&n.event)) {
        let poses = shows(npc);
        let takes_turns =
            poses.len() == 1 && !baked.contains_key(&npc.event) && !placed.contains(&npc.event);
        if takes_turns {
            candidates.push(Sharer {
                event: npc.event,
                x: npc.x,
                y: npc.y,
                pose: poses.into_iter().next()?,
            });
        } else {
            fixed.extend(poses);
        }
    }
    let sharers: Vec<Sharer> = candidates
        .into_iter()
        .filter(|c| !fixed.contains(&c.pose))
        .collect();
    let mut plan = Plan::default();
    for group in share_slots(&sharers) {
        let poses: Vec<Graphic> = group
            .iter()
            .map(|&i| sharers[i].pose.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if poses.len() < 2 {
            continue;
        }
        let slot = plan.slots.len();
        for &i in &group {
            plan.of
                .insert(sharers[i].event, (slot, sharers[i].pose.clone()));
        }
        plan.slots.push(poses);
    }
    (!plan.slots.is_empty()).then_some(plan)
}

/// Leaves [`NPC_MAX`] drawn events and returns the indices of the ones that
/// lost their row, in order. Their event stays —its pages run, it blocks on
/// the hero's layer and it triggers, which the console reads from the page
/// tables and not from the row—, like one whose page draws nothing; what is
/// lost is seeing it, and the passage bits a tile it is drawn with imposes.
///
/// The first to go are the ones whose loss is only that: no page has a
/// command or a way of moving, nobody names them —`decor::named`—, nobody
/// walks them and they impose no passage. Then the rest. Within each, the
/// highest index first: a rule anyone can redo by reading the map, and RM2k
/// numbers events in the order they were placed, so the last ones placed go.
fn over_the_table(
    npcs: &mut Vec<Npc>,
    events: &[Event],
    named: &BTreeSet<i32>,
    also_walk: &BTreeSet<usize>,
) -> Vec<usize> {
    let does_something = |n: &Npc| {
        let event = &events[n.event];
        n.tile_pass.is_some()
            || named.contains(&event.id)
            || also_walk.contains(&n.event)
            || event
                .pages
                .iter()
                .any(|p| !p.commands.is_empty() || p.move_type != 0 || p.own_route)
    };
    let mut order: Vec<(bool, usize)> = npcs.iter().map(|n| (does_something(n), n.event)).collect();
    order.sort_by_key(|&(does, event)| (does, std::cmp::Reverse(event)));
    let mut out: Vec<usize> = order
        .iter()
        .take(npcs.len() - NPC_MAX)
        .map(|&(_, e)| e)
        .collect();
    out.sort();
    npcs.retain(|n| out.binary_search(&n.event).is_err());
    out
}

/// The map converted in `mode`, animating the first `looks` looks of its
/// still events that animate —all of them with `None`—: see [`Animate`].
///
/// **The one place a map is converted**, so what it was asked and what it
/// took is written down here, for the report of a map that does not fit.
fn convert_with(
    game: &Game,
    request: &MapRequest,
    mode: Mode,
    looks: Option<usize>,
) -> Result<Whole> {
    let mut done = convert_unsaid(game, request, mode, looks, false);
    if mode == Mode::Cache {
        done = done.and_then(|done| joining_stills(game, request, looks, done));
    }
    // One with more pictures than the map was asked with is no way of making
    // room, and one that stopped —what it says is the stop— took nothing.
    let stopped = done.as_ref().is_ok_and(|w| w.objects.is_none());
    // One in a mode that turned out to have nothing to lay out so is the map
    // without its events' slots, or the plain one again: no conversion to
    // weigh, but a strategy that says why it is not for this map.
    let mode_of = match mode {
        Mode::Plain => None,
        Mode::Share => Some(Strategy::Turns),
        Mode::Cache => Some(Strategy::Cache),
    };
    let idle = done
        .as_ref()
        .ok()
        .zip(mode_of)
        .and_then(|(done, strategy)| {
            let why = done.told.said.get(&strategy)?.not_here.clone()?;
            Some((strategy, why))
        });
    if let Some((strategy, why)) = idle {
        request.journal.skip(strategy, why);
        return done;
    }
    if let Some(on) = strategies_of(request, mode, looks).filter(|_| !stopped) {
        let (said, result) = match &mut done {
            Ok(done) => (
                std::mem::take(&mut done.told.said),
                Ok(measured(done, request)),
            ),
            Err(e) => (
                Said::new(),
                Err(Refusal {
                    why: e.message().to_string(),
                    tried: e.tried.clone(),
                }),
            ),
        };
        let attempts = &request.journal.attempts;
        attempts.borrow_mut().push(Attempt { on, said, result });
    }
    done
}

/// `done`, a map in a cache of slots, with **its still events side by side in
/// one object** —[`crate::joined`]—, if with them so fewer wait for a slot or
/// have no row, and the map loses nothing for it. As it was where nobody waits
/// nor is missing: a slot saved is nothing seen.
fn joining_stills(
    game: &Game,
    request: &MapRequest,
    looks: Option<usize>,
    mut done: Whole,
) -> Result<Whole> {
    let missing = |w: &Whole| -> usize {
        let of = |n: &&Note| n.loss == Some(EVENTS_NOT_DRAWN);
        w.notes.iter().filter(of).map(|n| n.events.len()).sum()
    };
    let has_cache = |w: &Whole| w.objects.as_ref().is_some_and(|o| o.cache.is_some());
    let (waits, lost) = (waiting(&done), missing(&done));
    if !has_cache(&done) || waits + lost == 0 {
        return Ok(done);
    }
    let mut with = convert_unsaid(game, request, Mode::Cache, looks, true)?;
    let together = |o: &Objects| o.cache.as_ref().is_some_and(|c| !c.joined.is_empty());
    if with.objects.as_ref().is_some_and(|o| !together(o)) {
        return Ok(done); // nobody stands beside another
    }
    let (still_wait, still_lost) = (waiting(&with), missing(&with));
    let why = if !has_cache(&with) || !has_room(&with, request) && has_room(&done, request) {
        Some("it has no room".to_string())
    } else if still_wait + still_lost >= waits + lost {
        Some(format!(
            "{still_wait} events could wait for a slot and {still_lost} have no row"
        ))
    } else {
        // Who waits is counted above: one that had no row and waits somewhere is
        // more than it was.
        let counted = [WAITS_FOR_A_SLOT];
        loses_more(&with, &done, &BTreeSet::new(), request.rain_falls, &counted)
            .map(|what| format!("it loses {what}"))
    };
    let id = request.map;
    let before = format!("up to {waits} events could wait for a slot and {lost} had no row");
    if let Some(why) = why {
        done.notes.push(note(format!(
            "  map {id}: its still events side by side stay an object each, though {before}: in \
             one, {why}"
        )));
        return Ok(done);
    }
    with.notes.push(note(format!(
        "  map {id}: with each in its own object {before}; now, {still_wait} and {still_lost}"
    )));
    Ok(with)
}

/// The strategies `request` is converted with, converted in `mode` with `looks`
/// of its still events animating; `None` if it carries more pictures than
/// the map was asked with, which is no way of making room.
///
/// **The whole request, field by field**, so that one added does not compile
/// until whoever adds it says here whether it is a strategy: the report of a
/// map left out would not have it otherwise. The same for [`Mode`].
fn strategies_of(
    request: &MapRequest,
    mode: Mode,
    looks: Option<usize>,
) -> Option<BTreeSet<Strategy>> {
    let MapRequest {
        // What the conversion changes to make room.
        picture,
        battle_animation,
        fuse_tiles,
        four_bits,
        no_masks,
        small_tiles,
        journal,
        // What it goes without is said by the decorations' own answer.
        decor_at_no_cost: _,
        waits: _,
        // What it changes for something else: colours, a picture's place, and
        // room for what the project puts first.
        hud_kept: _,
        join_for_pictures: _,
        pictures_first: _,
        // What `picture` is taken from.
        picture_own: _,
        picture_tries: _,
        picture_title: _,
        picture_over_map: _,
        picture_turns: _,
        // What draws events into the map says so itself: see `Said`. And
        // the rest is what the map is.
        decorative: _,
        posed: _,
        posed_over_panoramas: _,
        posed_undecided: _,
        swaps_drawing: _,
        posed_over_panoramas_undecided: _,
        painted_events: _,
        baked_events_nudge: _,
        reach: _,
        lowers: _,
        boots_here: _,
        map: _,
        names: _,
        test_event: _,
        test_commands: _,
        leaders: _,
        pages: _,
        route_graphics: _,
        hero_graphics: _,
        hero_takes: _,
        also_walk: _,
        timer: _,
        timer_min_colors: _,
        rain: _,
        rain_falls: _,
        sand: _,
        common_sets: _,
        hud: _,
        gold_window: _,
        singles: _,
        weights: _,
        dither: _,
        substitutions: _,
        common_substitutions: _,
        layouts: _,
        shade: _,
        window_colors: _,
        panorama: _,
        four_bit_layouts: _,
        four_bits_asked: _,
    } = request;
    let (asked_pictures, asked_animation) = journal.asked.get();
    let pictures = pictures_asked(picture);
    if pictures > asked_pictures {
        return None;
    }
    let mut on = BTreeSet::new();
    let mut is = |yes: bool, strategy| {
        if yes {
            on.insert(strategy);
        }
    };
    is(
        pictures == 0 && asked_pictures > 0,
        Strategy::WithoutPictures,
    );
    is(
        pictures > 0 && pictures < asked_pictures,
        Strategy::FewerPictures,
    );
    is(
        asked_animation && !battle_animation,
        Strategy::WithoutAnimations,
    );
    is(fuse_tiles.is_some(), Strategy::Fused);
    is(*four_bits, Strategy::FourBits);
    is(*no_masks, Strategy::WithoutMasks);
    is(*small_tiles, Strategy::SmallTiles);
    is(looks.is_some(), Strategy::FewerAnimated);
    match mode {
        Mode::Plain => {}
        Mode::Share => is(true, Strategy::Turns),
        Mode::Cache => is(true, Strategy::Cache),
    }
    Some(on)
}

/// The tiles the map's small pictures take in the bank.
fn pictures_asked(picture: &Option<PictureAsked>) -> usize {
    picture.as_ref().map_or(0, |p| p.image.tiles)
}

/// What `done` took and what it could have got, for the [`Journal`].
fn measured(done: &mut Whole, request: &MapRequest) -> Measured {
    let told = std::mem::take(&mut done.told);
    let converted = &done.layers.converted;
    let (behind, layouts) = rooms_for(converted, request);
    let sprites = done.objects.as_ref().map_or(0, |o| o.tiles.len() / 32);
    Measured {
        takes: Tiles {
            ground: converted.background.tiles.len() / 64,
            sprites: told.one_slot.unwrap_or(sprites),
            above: converted.above.tiles.len() / 32,
            behind: behind.map_or(0, |(_, tiles, _)| tiles),
        },
        layouts,
        ground_bits: converted.background.bpp,
        behind: behind.map(|(what, _, bytes)| (what, bytes)),
        way: converted.way,
        way_tried: converted.tried.clone(),
        way_skipped: converted.skipped.clone(),
        drawings: told.drawings,
        painted_above: told.above,
        above_cells: told.above_cells,
        pictures: told.pictures,
        animation: told.animation,
        steps: told.steps,
        one_slot: told.one_slot.is_some(),
        objects: told.objects,
    }
}

/// What each cell of `map` draws above the hero in the layer `above`, with
/// the `painted` events in it.
fn above_cells(
    map: &baking::Map,
    above: &crate::background::layers::Above,
    painted: &[Decoration],
) -> Vec<crate::above::Cell> {
    // A pose is 24x32 over its cell of 16x16: 4 px each side and 16 up.
    let reached = painted
        .iter()
        .filter(|d| d.upper || d.layer == crate::pieces::LAYER_ABOVE)
        .flat_map(|d| (-1..=1).flat_map(move |dx| [(d.x + dx, d.y), (d.x + dx, d.y - 1)]))
        .collect();
    let tile = |t: u16| above.tiles.get(t as usize * 32..(t as usize + 1) * 32);
    let blank = |t: u16| tile(t).is_none_or(|bytes| bytes.iter().all(|&b| b == 0));
    let ids = |at: usize| {
        let (lower, upper) = (map.lower[at], map.upper[at]);
        let lower = rm2k_rules::passability::lower_above(map.flags, lower).then_some(lower);
        let upper = rm2k_rules::passability::upper_above(map.flags, upper).then_some(upper);
        lower.into_iter().chain(upper).collect()
    };
    let size = (map.width, map.lower.len() / map.width.max(1));
    crate::above::cells(size, &above.tilemap, blank, ids, &reached)
}

/// What the two layers take at a step of the conversion.
fn step(what: &'static str, layers: &Layered) -> Step {
    Step {
        what,
        ground: layers.converted.background.tiles.len() / 64,
        above: layers.converted.above.tiles.len() / 32,
    }
}

/// Why the still events of `done` take no turns.
fn no_turns<S: Into<String>>(done: &mut Whole, why: S) {
    let answer = Answer::not_here(why);
    done.told.said.insert(Strategy::Turns, answer);
}

/// What each of `slots` draws and for whom.
fn drawings_of(slots: &[SlotPose], npcs: &[Npc], events: &[Event]) -> Vec<Drawing> {
    slots
        .iter()
        .map(|s| Drawing {
            sheet: s.charset.clone(),
            events: npcs
                .iter()
                .filter(|n| match &s.slot {
                    Slot::Event(e) => n.event == *e,
                    Slot::Still(charset, index, pose) => {
                        let shown = (charset.clone(), *index, *pose);
                        (n.charset == shown.0 && n.index == shown.1 && n.pose == shown.2)
                            || (n.changes && n.graphics.iter().flatten().any(|g| *g == shown))
                    }
                    // The hero's, and the one whoever turns toward him takes.
                    Slot::Hero | Slot::Turn | Slot::Shared(_) | Slot::Cache(_) => false,
                })
                .map(|n| events[n.event].id)
                .collect(),
        })
        .collect()
}

/// [`convert_with`], without a word.
fn convert_unsaid(
    game: &Game,
    request: &MapRequest,
    mode: Mode,
    looks: Option<usize>,
    joining: bool,
) -> Result<Whole> {
    let id = request.map;
    let raw = game.map(id)?;
    let chipset = game.chipset(raw.chipset_id)?;
    let flags = passability_table(&chipset.passable_data_lower, &chipset.passable_data_upper);
    let events: Vec<Event> = events(&raw.events, &request.names, request.test_event);
    let mut drawer = Drawer::new(game, &request.dither);
    let chipset_name = chipset.chipset_name.clone();
    let mut npcs0 = collect_npcs(&events, &chipset_name, &flags);
    follow_steps(&mut npcs0, &events, walks_by_itself(&request.pages));
    let mut notes = Vec::new();
    let mut said = Said::new();
    let mut steps: Vec<Step> = Vec::new();

    // The layers, and again with the opaque events baked in. **Both** are
    // converted and compared, because baking adds colours to the
    // background: if that moved the split, cells that have nothing to do
    // with the baking would change, and the map goes unbaked.
    let lower: Vec<i32> = raw.lower_layer.iter().map(|&t| t as i32).collect();
    let upper: Vec<i32> = raw.upper_layer.iter().map(|&t| t as i32).collect();
    let map = baking::Map {
        width: raw.width as usize,
        lower: &lower,
        upper: &upper,
        flags: &flags,
        chipset: &chipset_name,
    };
    let (mut baked, not_baked) = bakeable(&mut drawer, &map, &events, &npcs0)?;
    // What is baked later is a part of this, never more.
    baking::hold(&mut drawer, &map, &events, &npcs0, &baked)
        .map_err(|b| Bad::new(format!("map {id}: {b}")))?;
    // What something else may not draw: who waits for a slot or has no row, if
    // it is known.
    let concerned = request.waits.as_ref().map(|w| w.concerned());
    let concerned = concerned.unwrap_or_default();
    let mut only_drawings: Vec<Decoration> = Vec::new();
    let wanted_decor = if request.decorative {
        let common = game.common_commands()?;
        let named = named_in(&events, &common, request);
        let mut wanted = decor::select(
            &mut drawer,
            &events,
            &decor::Wants {
                named: &named,
                also_walk: &request.also_walk,
                baked: &baked,
                map: &map,
                dropped: false,
                apart: &concerned,
            },
        )?;
        if mode == Mode::Cache {
            let any: BTreeSet<i32> = events.iter().map(|e| e.id).collect();
            let wants = decor::Wants {
                named: &named,
                also_walk: &request.also_walk,
                baked: &baked,
                map: &map,
                dropped: false,
                apart: &any,
            };
            only_drawings = decor::select(&mut drawer, &events, &wants)?;
        }
        // And the ones the console's RAM left out, which the converter
        // leaves out first when they are decorative —they lose nothing if
        // they are painted—: read from the whole map, with no pages of
        // their own to scan. What nobody paints of them is lost, as any
        // other the RAM leaves out.
        if let Some(dropped) = game.dropped.get(&id).filter(|d| !d.is_empty()) {
            let whole = game.map_untrimmed(id)?;
            let all = crate::events::events(&whole.events, &request.names, request.test_event);
            let named_all = decor::named(&all, &common, &request.test_commands);
            let left: Vec<Event> = all
                .into_iter()
                .filter(|e| dropped.contains(&e.id))
                .collect();
            let nobody = BTreeSet::new();
            let none = BTreeMap::new();
            let apart = if request.decor_at_no_cost {
                BTreeSet::new()
            } else {
                dropped.iter().copied().collect()
            };
            wanted.extend(decor::select(
                &mut drawer,
                &left,
                &decor::Wants {
                    named: &named_all,
                    also_walk: &nobody,
                    baked: &none,
                    map: &map,
                    dropped: true,
                    apart: &apart,
                },
            )?);
            wanted.sort_by_key(Decoration::order);
        }
        wanted
    } else {
        Vec::new()
    };
    let mut panorama = request.panorama.clone();
    // A panorama map may go flattened, and then it needs every combination
    // drawn; any other map, only those halves cannot build.
    let unseen = crate::substitutions::unseen(&lower, &upper, &request.substitutions);
    let beyond = crate::substitutions::beyond_halves(&lower, &upper, &flags, &unseen);
    // Where the hero starts if the cartridge boots here, as `start` below
    // picks it: the game's start, or the open cell nearest the centre —with
    // or without the events that are not drawn, which may close theirs—.
    let (start_map, start_x, start_y) = game.start()?;
    let mut starts = vec![(start_x, start_y)];
    if id != start_map {
        let (w, h) = (raw.width as usize, raw.height as usize);
        let mut pass = rm2k_rules::passability::map(&flags, &raw.lower_layer, &raw.upper_layer);
        for &(x, y) in game.walls.get(&id).map_or(&[][..], Vec::as_slice) {
            if x < w && y < h {
                pass[y * w + x] = 0;
            }
        }
        let drawn: HashSet<(i32, i32)> = npcs0.iter().map(|n| (n.x, n.y)).collect();
        let all: HashSet<(i32, i32)> = events.iter().map(|e| (e.x, e.y)).collect();
        starts = vec![
            hero_start(&pass, w, h, &drawn),
            hero_start(&pass, w, h, &all),
        ];
    }
    // Where the hero can be, for the boxes whose letters the panorama may
    // be behind: see [`crate::text_over`].
    if let Some(p) = panorama.as_mut().filter(|p| !p.texts.is_empty()) {
        p.loops = raw.scroll_type.to_i32() != 0;
        if let Some(reach) = &request.reach {
            let starts = if request.boots_here { &starts[..] } else { &[] };
            let all = crate::layers::standing(game, &raw, &flags, reach, request, starts)?;
            p.hero = all.and_then(|all| {
                let hero = all
                    .into_iter()
                    .find(|s| s.who == rm2k_rules::reach::Stander::Hero)?;
                Some(hero.cells)
            });
        }
    }
    // In the request too: the still events and their groups convert the map
    // again with what it says, and those are the layers that stay.
    let known;
    let request = if panorama == request.panorama {
        request
    } else {
        known = MapRequest {
            panorama: panorama.clone(),
            ..request.clone()
        };
        &known
    };
    let rows = if panorama.is_some() {
        unseen
    } else {
        beyond.clone()
    };
    // The still pieces, into the panorama, if the project asks for them
    // here and the map can be one picture: see [`crate::pieces`]. They are
    // the decorations' and more, so those are not asked for.
    let pieces = if request.painted_events {
        painted_pieces(
            game,
            request,
            &mut drawer,
            &events,
            &npcs0,
            &baked,
            &rows,
            &starts,
            &mut notes,
            &mut said,
        )?
    } else {
        said.insert(Strategy::Painted, Answer::not_here(NOT_ASKED));
        None
    };
    let wanted_decor = if pieces.is_some() {
        Vec::new()
    } else {
        wanted_decor
    };
    if let Some(pieces) = &pieces {
        let painted: BTreeSet<usize> = pieces.iter().filter_map(|p| p.event).collect();
        npcs0.retain(|n| !painted.contains(&n.event));
    }
    let mut extra = Extra {
        posed: Vec::new(),
        spills: Vec::new(),
        groups: Vec::new(),
        pieces,
        shade: request.shade.clone(),
        four_bits: request.four_bits,
        needed: !beyond.is_empty(),
        rows,
        below: match &request.reach {
            Some(reach) if request.lowers => {
                crate::layers::below(game, &raw, &flags, reach, request, &starts)?
            }
            _ => Vec::new(),
        },
    };
    let mut without = layered(
        game,
        id,
        request.window_colors,
        panorama.clone(),
        &BTreeMap::new(),
        &[],
        request.fuse_tiles,
        &extra,
    );
    // Lowered only if that loses nothing: see [`lowering_costs`].
    if extra.below.is_empty() {
        let why = match request.reach {
            Some(_) if request.lowers => {
                "a character may stand under every cell that draws above the hero, as far as can be told"
            },
            _ => NOT_ASKED,
        };
        said.insert(Strategy::Lowered, Answer::not_here(why));
    } else {
        let plain_extra = Extra {
            below: Vec::new(),
            ..extra.clone()
        };
        let plain = layered(
            game,
            id,
            request.window_colors,
            panorama.clone(),
            &BTreeMap::new(),
            &[],
            request.fuse_tiles,
            &plain_extra,
        )?;
        let costs = match &without {
            Ok(lowered) => lowering_costs(&plain, lowered),
            Err(e) => Some(e.to_string()),
        };
        match costs {
            None => {
                let cells = without.as_ref().map_or(0, |w| w.drawn.lowered.len());
                notes.push(note(format!(
                    "  map {id}: {cells} cells draw their tiles above the hero below: no character can cover them",
                )));
                said.insert(
                    Strategy::Lowered,
                    Answer {
                        did: Some(format!("{cells} cells went to the ground")),
                        ..Answer::default()
                    },
                );
            }
            Some(why) => {
                said.insert(
                    Strategy::Lowered,
                    Answer::not_here(format!("they would cost the map: {why}")),
                );
                notes.push(note(format!(
                    "  map {id}: the tiles above the hero no character can cover stay above: below, {why}"
                )));
                without = Ok(plain);
                extra = plain_extra;
            }
        }
    }
    let without = without?;
    steps.push(step("the map's own tiles", &without));
    // The tiles first, as they always were. Then the decoration, all of it
    // if the split holds, and if not group by group —every CharSet is
    // one—, the most numerous first, keeping what fits: each CharSet brings
    // its own colours into the background's palette, and what costs the
    // ground a colour is not worth an object.
    let tiles_wanted: Vec<i32> = baked.keys().map(|&e| events[e].id).collect();
    let mut layers = if baked.is_empty() {
        without
    } else {
        let (layers, kept) = bake_unless_split_moves(
            game,
            id,
            request.window_colors,
            panorama.clone(),
            without,
            baked,
            &[],
            request.fuse_tiles,
            &extra,
            &mut notes,
        )?;
        baked = kept;
        steps.push(step("with its opaque tile events in it", &layers));
        layers
    };
    let mut answer = Answer {
        took: baked.keys().map(|&e| events[e].id).collect(),
        ..Answer::default()
    };
    if baked.is_empty() {
        answer.refuse("in the map they move its colours", tiles_wanted);
    }
    for (why, who) in not_baked {
        answer.refuse(why, who);
    }
    if answer.took.is_empty() && answer.refused.is_empty() {
        answer = Answer::not_here("no event is drawn with a ChipSet tile");
    }
    said.insert(Strategy::OpaqueTiles, answer);
    let mut kept_decor: Vec<Decoration> = Vec::new();
    let mut decor_at_a_cost = false;
    // What the RAM left out, for the count of what is not seen: see [`Waits`].
    let mut left_out = wanted_decor.clone();
    left_out.retain(|d| d.event.is_none());
    let reference = if wanted_decor.is_empty() {
        None
    } else {
        Some(layered(
            game,
            id,
            request.window_colors,
            panorama.clone(),
            &BTreeMap::new(),
            &[],
            request.fuse_tiles,
            &extra,
        )?)
    };
    // An opaque one above the hero is painted into the layer above only
    // where that layer is a background of its own. Flattened or veiled, it
    // is drawn into BG1 with the ground, and only each 8x8 cell's priority
    // bit puts it in front of the characters or behind them —see `Way` in
    // `background/panorama.rs`—: a piece painted there is a whole cell over
    // every one of them, or under. Vampires Dawn's map 27, Introhaus, goes
    // flattened: the piece of bed over the boy, `EV0011`, hid a corner of
    // his face and lost its edge over his arm. Left an object, its colours
    // came out a shade off the background's (taro found it worse on every
    // map but the bed). So it is painted below the hero, in the
    // background's colours, and stays an event as a mask —see
    // [`Decoration::mask`]—. A translucent one is still painted as it was:
    // it goes only over what the layer above draws already, and moves no
    // cell's priority; a mask would hide the hero whole under a half-seen
    // piece. And so is one the console's RAM left out, which has no row to
    // mask with, and one past the rows the console's table has room for:
    // its row would be trimmed below, and the piece drawn under the hero.
    // The table is counted as it will be with every decoration gone —the
    // groups only take more rows out, a route's hidden rows put some in—,
    // and the lowest indices keep theirs, as `over_the_table` trims the
    // highest first. Vampires Dawn's map 347 has 110 drawn events and four
    // such decorations.
    use crate::background::panorama::Way;
    let wanted_decor = match &reference {
        Some(r)
            if !request.no_masks
                && matches!(r.converted.way, Some(Way::Flattened | Way::Veiled)) =>
        {
            let rows = npcs0.len()
                - wanted_decor
                    .iter()
                    .filter(|d| d.event.is_some_and(|e| npcs0.iter().any(|n| n.event == e)))
                    .count();
            let room = NPC_MAX.saturating_sub(rows);
            let mut candidates: Vec<usize> = wanted_decor
                .iter()
                .filter(|d| d.upper)
                .filter_map(|d| d.event)
                .collect();
            candidates.sort();
            let left: Vec<usize> = candidates.split_off(room.min(candidates.len()));
            if !left.is_empty() {
                let ids: Vec<String> = left.iter().map(|&e| events[e].id.to_string()).collect();
                notes.push(lost("mask-no-row", vec![], format!(
                    "  map {id}: {} decorative event(s) above the hero are painted into the layer above, flattened, since the console's table has no row left for their masks: {}",
                    left.len(),
                    ids.join(", ")
                )));
            }
            wanted_decor
                .into_iter()
                .map(|d| {
                    let mask = d.upper && d.event.is_some_and(|e| candidates.contains(&e));
                    Decoration {
                        upper: d.upper && !mask,
                        mask,
                        ..d
                    }
                })
                .collect()
        }
        _ => wanted_decor,
    };
    // The shades apart: they go in BG3, blended by the colour math, or
    // nowhere —never into the map's tiles—. See [`Decoration::shade`].
    let (shades, wanted_decor): (Vec<Decoration>, Vec<Decoration>) =
        wanted_decor.into_iter().partition(|d| d.shade);
    // What painting them said no with, for the report.
    let mut unpainted: BTreeMap<&'static str, Vec<i32>> = BTreeMap::new();
    let asked_decor: BTreeSet<i32> = wanted_decor.iter().map(|d| d.id).collect();
    if let (false, Some(reference)) = (wanted_decor.is_empty(), reference) {
        // One that does not convert at all —the layer above past what any
        // layout holds, a panorama with no way left— does not fit either.
        let attempt = |decor: &[Decoration],
                       baked: &Baked,
                       more: u64|
         -> Result<std::result::Result<Layered, &'static str>> {
            let with = layered(
                game,
                id,
                request.window_colors,
                panorama.clone(),
                baked,
                decor,
                request.fuse_tiles,
                &extra,
            );
            Ok(match with {
                Err(_) => Err("painted, the map's layers do not convert"),
                Ok(w) => {
                    decor_fits(request, &reference.converted, &w.converted, decor, more).map(|()| w)
                }
            })
        };
        // Translucent ones blended first, and if that does not fit, dithered
        // as the sprites would be: the colours of the ground and the water
        // and none between.
        let dithered: Vec<Decoration> = wanted_decor.iter().map(Decoration::dithered).collect();
        let translucent = dithered
            .iter()
            .zip(&wanted_decor)
            .any(|(a, b)| a.translucent != b.translucent);
        // A background at 4 bits —a map whose panorama goes in mode 1— has
        // five palettes of fifteen, and a blend brings a shade of every
        // colour it covers: it goes dithered straight away. Asked blended,
        // Asgars Schloss (Vampires Dawn's map 28), with its 175 shadows,
        // spent minutes in Adeleine to be told no.
        let four_bits = reference.converted.background.bpp == 4;
        let stages: Vec<&Vec<Decoration>> = match (translucent, four_bits) {
            (false, _) => vec![&wanted_decor],
            (true, false) => vec![&wanted_decor, &dithered],
            (true, true) => vec![&dithered],
        };
        let mut done = false;
        // Where it is known who waits for a slot, the ones painted already stay
        // and, of the ones that leave something to be seen, as many go in as
        // make what is not seen and what the map loses the least.
        if let Some(waits) = &request.waits {
            let all = if waits.blended {
                stages[0]
            } else {
                stages[stages.len() - 1]
            };
            let ids = |of: &[Decoration]| -> BTreeSet<i32> {
                of.iter().filter(|d| !d.mask).map(|d| d.id).collect()
            };
            let (stay, rest): (Vec<Decoration>, Vec<Decoration>) =
                (all.iter().cloned()).partition(|d| waits.painted.contains(&d.id));
            let may = |d: &Decoration| d.event.is_none() || concerned.contains(&d.id);
            let rest: Vec<Decoration> = rest.into_iter().filter(may).collect();
            let mut drawings = by_drawing(&rest);
            drawings.sort_by_key(|of| waits.behind_a_box(&ids(of)));
            let mut tried: BTreeMap<usize, Option<(u64, Vec<Decoration>, Layered)>> =
                BTreeMap::new();
            let mut lost_with = |n: usize| -> Result<u64> {
                if let Some(known) = tried.get(&n) {
                    return Ok(known.as_ref().map_or(u64::MAX, |t| t.0));
                }
                let mut trial = [stay.clone(), drawings[..n].concat()].concat();
                trial.sort_by_key(Decoration::order);
                let answer = attempt(&trial, &baked, u64::MAX)?;
                let answer = answer.ok().map(|with| {
                    let lost = looks_lost(request, waits, &reference.converted, &with.converted)
                        + waits.lost(&ids(&trial));
                    (lost, trial, with)
                });
                let lost = answer.as_ref().map_or(u64::MAX, |t| t.0);
                tried.insert(n, answer);
                Ok(lost)
            };
            let most = drawings.len();
            let (mut at, mut step) = match WAITING_IN.get() {
                Some(n) => (n.min(most), 0),
                None => (most, most.div_ceil(2)),
            };
            let mut least = lost_with(at)?;
            if least == u64::MAX {
                step = at.div_ceil(2);
            }
            while step > 0 {
                for to in [at.saturating_sub(step), (at + step).min(most)] {
                    let lost = lost_with(to)?;
                    // So many that they do not go in: fewer.
                    if lost < least || least == u64::MAX && to < at {
                        (at, least) = (to, lost);
                    }
                }
                step /= 2;
            }
            if let Some((_, kept, with)) = tried.remove(&at).flatten() {
                WAITING_IN.set(Some(at));
                let kept_ids = ids(&kept);
                let out = all.iter().map(|d| d.id).filter(|id| !kept_ids.contains(id));
                let why = "painted, they cost the map more than they let be seen";
                unpainted.insert(why, out.collect());
                kept_decor = kept;
                layers = with;
                decor_at_a_cost = true;
                done = true;
            }
        }
        for (k, stage) in stages.iter().enumerate() {
            if done {
                break;
            }
            if let Ok(with) = attempt(stage, &baked, 0)? {
                if translucent && (k > 0 || four_bits) {
                    notes.push(lost("translucent-dithered", vec![], format!(
                        "  map {id}: the translucent decorative events are dithered: blended against their cells they cost the ground too many colours"
                    )));
                }
                kept_decor = (*stage).clone();
                layers = with;
                done = true;
            }
        }
        let wanted_decor = stages[stages.len() - 1].clone();
        if !done {
            let dropped = wanted_decor.iter().filter(|d| d.event.is_none());
            let dropped: Vec<Decoration> = dropped.cloned().collect();
            // `group` with the ones already in: what it may cost past them is
            // what those of it nothing else draws are.
            let add = |kept: &mut Vec<Decoration>, now: &mut Layered, group: &[Decoration]| {
                let more = if request.decor_at_no_cost {
                    0
                } else {
                    spent(request, &reference.converted, &now.converted) + unseen_pixels(group)
                };
                let mut trial = kept.clone();
                trial.extend(group.iter().cloned());
                trial.sort_by_key(Decoration::order);
                attempt(&trial, &baked, more).map(|with| {
                    with.map(|with| {
                        *kept = trial;
                        *now = with;
                    })
                })
            };
            // The ones the RAM left out that are not in yet, as many as go in,
            // by what they draw and the most repeated first: it leaves the
            // fewest out for the tiles they take. A town of Unterwegs in
            // Düsterburg, 312, has 150 trees over the hero, and the layer above
            // has not room for them all.
            let last = LEFT_OUT_IN.get().filter(|_| !request.decor_at_no_cost);
            let some = |kept: &mut Vec<Decoration>, now: &mut Layered| -> Result<usize> {
                if request.decor_at_no_cost {
                    return Ok(0);
                }
                let out = |d: &&Decoration| !kept.iter().any(|k| k.id == d.id);
                let left: Vec<Decoration> = dropped.iter().filter(out).cloned().collect();
                let drawings = by_drawing(&left);
                let before = (kept.clone(), now.clone());
                let (mut fit, mut past) = (0, drawings.len() + 1);
                while past - fit > 1 {
                    let half = match last {
                        Some((_, n)) if fit < n && n < past => n,
                        Some((_, n)) if fit == n && n > 0 => n + 1,
                        _ => (fit + past) / 2,
                    };
                    let mut with = before.clone();
                    match add(&mut with.0, &mut with.1, &drawings[..half].concat())? {
                        Ok(()) => {
                            (*kept, *now) = with;
                            fit = half;
                        }
                        Err(_) => past = half,
                    }
                }
                Ok(fit)
            };
            let mut unmet: BTreeMap<&'static str, Vec<i32>> = BTreeMap::new();
            // The ones the console's RAM left out first, alone: unpainted
            // they are not drawn at all, where the others stay objects.
            // Vampires Dawn's map 6 has 30 decorations that do not fit
            // together, and the RAM leaves out three of them, which until
            // they were taken as decorations it left out from a group drawn
            // into the background anyway.
            let mut first = (Vec::new(), layers.clone());
            let all = match add(&mut first.0, &mut first.1, &dropped)? {
                Ok(()) => true,
                Err(why) => {
                    unmet.insert(why, dropped.iter().map(|d| d.id).collect());
                    false
                }
            };
            // Then each CharSet's; and if the ones left out did not all go in,
            // as many of them as do, after those or before: what is painted
            // first takes the room, and which is better is a matter of the map.
            let mut best: Option<(u64, (bool, usize), Vec<Decoration>, Layered)> = None;
            for before in [false, true] {
                if before && (all || request.decor_at_no_cost) {
                    break;
                }
                if !all && last.is_some_and(|(so, _)| so != before) {
                    continue;
                }
                let (mut kept, mut now) = first.clone();
                let mut fit = 0;
                if before {
                    fit = some(&mut kept, &mut now)?;
                }
                let mut groups: BTreeMap<&str, Vec<Decoration>> = BTreeMap::new();
                for d in wanted_decor
                    .iter()
                    .filter(|d| !kept.iter().any(|k| k.id == d.id))
                {
                    groups.entry(d.sheet.as_str()).or_default().push(d.clone());
                }
                let mut order: Vec<(&str, Vec<Decoration>)> = groups.into_iter().collect();
                order.sort_by_key(|(name, ds)| (std::cmp::Reverse(ds.len()), *name));
                for (_, group) in order {
                    if let Err(why) = add(&mut kept, &mut now, &group)? {
                        unmet
                            .entry(why)
                            .or_default()
                            .extend(group.iter().map(|d| d.id));
                    }
                }
                if !before && !all {
                    fit = some(&mut kept, &mut now)?;
                }
                let seen = unseen_pixels(&kept);
                if best.as_ref().is_none_or(|(most, ..)| seen > *most) {
                    best = Some((seen, (before, fit), kept, now));
                }
            }
            if let Some((_, how, kept, now)) = best {
                if !all && !request.decor_at_no_cost {
                    LEFT_OUT_IN.set(Some(how));
                }
                kept_decor = kept;
                layers = now;
            }
            unpainted = unmet;
            decor_at_a_cost = kept_decor.iter().any(|d| d.event.is_none());
        }
        let ids = |of: &[Decoration]| of.iter().map(|d| d.id).collect::<BTreeSet<i32>>().len();
        let (kept, wanted) = (ids(&kept_decor), ids(&wanted_decor));
        if kept < wanted {
            notes.push(note(format!(
                "  map {id}: {} of {wanted} decorative event(s) moved the background's CGRAM split, so they are drawn",
                wanted - kept,
            )));
        }
    }
    if !kept_decor.is_empty() {
        steps.push(step(report::PAINTED, &layers));
    }
    said.insert(
        Strategy::Decorative,
        if request.decorative {
            // One tried again on its own may have gone in after all.
            let kept: BTreeSet<i32> = kept_decor.iter().map(|d| d.id).collect();
            let mut answer = Answer {
                took: asked_decor
                    .into_iter()
                    .filter(|id| kept.contains(id))
                    .collect(),
                ..Answer::default()
            };
            for (why, who) in unpainted {
                answer.refuse(why, who.into_iter().filter(|id| !kept.contains(id)));
            }
            answer
        } else {
            Answer::not_here(NOT_ASKED)
        },
    );
    // The shades, over what the others left: the map in mode 1 with them in
    // BG3, if it has no panorama or veil of its own —which takes the layer—
    // and fits a layout for them. If not, they are not drawn at all, and
    // their events go as the painted ones do: taro's, on 2026-12-07, "ni
    // las barras negras ni las sombras con uno o dos colores permiten
    // jugar al juego", in `vampires-dawn-lights-and-shadows-over-the-hero`.
    let mut removed_shades: Vec<Decoration> = Vec::new();
    if !shades.is_empty() {
        let why = if request.shade.is_empty() {
            // The converter offers none on a map that loops or swaps
            // ChipSets, where the runtime cannot stream them.
            Some("no layout was offered for them: the map loops or swaps ChipSets".to_string())
        } else {
            // One with a panorama or a veil of its own is refused there:
            // that takes BG3. See `layers::shaded`.
            let mut trial = kept_decor.clone();
            trial.extend(shades.iter().cloned());
            trial.sort_by_key(Decoration::order);
            match layered(
                game,
                id,
                request.window_colors,
                panorama.clone(),
                &baked,
                &trial,
                request.fuse_tiles,
                &extra,
            ) {
                Ok(with) => {
                    kept_decor = trial;
                    layers = with;
                    None
                }
                Err(e) => Some(e.to_string()),
            }
        };
        match why {
            Some(why) => {
                notes.push(lost("shades-left-out", vec![], format!(
                    "  map {id}: its {} translucent decorative event(s) above the hero are not drawn: {why}",
                    shades.len()
                )));
                removed_shades = shades;
            }
            None => notes.push(note(format!(
                "  map {id}: {} translucent decorative event(s) above the hero go in BG3, blended at half by the colour math",
                shades.len()
            ))),
        }
    }
    let masks: Vec<&Decoration> = kept_decor.iter().filter(|d| d.mask).collect();
    if !masks.is_empty() {
        let ids: Vec<String> = masks.iter().map(|d| d.id.to_string()).collect();
        notes.push(note(format!(
            "  map {id}: {} decorative event(s) above the hero are painted below him and kept as masks behind BG1, the layer above shares BG1 with the ground: {}",
            masks.len(),
            ids.join(", ")
        )));
    }
    // They are not events any more: no row, no slot, no sprite tiles, and
    // no walking or turning of their own for the page scan to count. The
    // cells still count as taken for where the hero starts.
    let used: HashSet<(i32, i32)> = npcs0.iter().map(|n| (n.x, n.y)).collect();
    // And the pieces that are nothing but their looks, the same.
    // A mask stays one: it is drawn in BG1, but its row is what hides.
    // And the shades that are not drawn, the same.
    let gone: BTreeSet<usize> = kept_decor
        .iter()
        .chain(&removed_shades)
        .filter(|d| !d.mask)
        .filter_map(|d| d.event)
        .chain(
            extra
                .pieces
                .iter()
                .flatten()
                .filter(|p| p.gone)
                .filter_map(|p| p.event),
        )
        .collect();
    npcs0.retain(|n| !gone.contains(&n.event));
    // Of those, the ones that are no events at all: one painted that keeps
    // its pages —[`Decoration::pages`]— loses only its row, and its pages
    // still run and send others walking.
    let with_pages: BTreeSet<usize> = kept_decor
        .iter()
        .chain(&removed_shades)
        .filter(|d| d.pages)
        .filter_map(|d| d.event)
        .collect();
    let decorative: BTreeSet<usize> = gone.difference(&with_pages).copied().collect();
    // And the events a route dresses whose pages draw nothing: a hidden row
    // each, with the graphics that draw something —one that dresses an
    // event with a blank slot is hiding it, and that needs no row—. See
    // `dressed_by_routes`.
    let mut dressing: BTreeMap<usize, Vec<Key>> = BTreeMap::new();
    for page in &request.pages {
        for (event, k) in page.given_graphics() {
            let Some(key) = request.route_graphics.get(k) else {
                continue;
            };
            drawer.draw(&key.0)?;
            let draws = drawer
                .sheets()
                .get(&key.0)
                .and_then(Option::as_ref)
                .is_some_and(|s| !sprite_colors(s, key.1, None).is_empty());
            let graphics = dressing.entry(event).or_default();
            if draws && !graphics.contains(key) {
                graphics.push(key.clone());
            }
        }
    }
    let drawn: BTreeSet<usize> = npcs0.iter().map(|n| n.event).collect();
    let dressed = dressed_by_routes(&events, &chipset_name, &drawn, &dressing);
    let dressed_ids: Vec<i32> = dressed.iter().map(|n| events[n.event].id).collect();
    if !dressed.is_empty() {
        notes.push(note(format!(
            "  map {id}: events {} draw nothing on any page and a route dresses them: a hidden row each",
            dressed.iter().map(|n| events[n.event].id.to_string()).collect::<Vec<_>>().join(", ")
        )));
        npcs0.extend(dressed);
        npcs0.sort_by_key(|n| n.event);
    }
    // The still events that come and go together, into the background as
    // a group: see [`crate::group`]. Before the table is trimmed, which
    // they leave —their pages run without a row—.
    let groups = group_events(
        game,
        request,
        &mut drawer,
        &events,
        &npcs0,
        &baked,
        &gone,
        &kept_decor,
        &mut extra,
        &mut layers,
        &mut notes,
        &mut said,
        &starts,
    )?;
    if !groups.is_empty() {
        steps.push(step("with its grouped events in it", &layers));
    }
    let grouped = Grouped {
        members: groups.iter().flat_map(|g| g.in_table()).collect(),
        cells: groups
            .iter()
            .flat_map(|g| g.cells(raw.width as usize))
            .collect(),
    };
    npcs0.retain(|n| !grouped.members.contains(&n.event));
    // More than the console's table holds: some lose their row. Before
    // anything counts poses, slots or palettes, so what is not drawn costs
    // nothing in the sprite bank either.
    //
    // The ones that lose it wait apart: if still events beside each other share
    // an object, there may be rows for them after all. See [`join_stills`].
    let mut cut: Vec<Npc> = Vec::new();
    if npcs0.len() > NPC_MAX {
        let named = named_in(&events, &game.common_commands()?, request);
        let all = npcs0.clone();
        let out = over_the_table(&mut npcs0, &events, &named, &request.also_walk);
        notes.push(not_drawn(id, all.len(), &out, &events));
        cut.extend(all.into_iter().filter(|n| out.contains(&n.event)));
    }
    // Who [`suggest`] cannot name either, as they are now: one baked into the
    // map that its lent palette takes out of there later is still not one
    // `posed_events` would have taken.
    let taken: BTreeSet<usize> = baked
        .keys()
        .chain(gone.iter())
        .chain(&grouped.members)
        .copied()
        .collect();
    // The still events that change pose, into the background's cells: see
    // [`crate::posed`]. After the table is trimmed, since each keeps its
    // row; and out of the characters from here on, which they are not.
    let posed = posed_events(
        game,
        request,
        &mut drawer,
        &events,
        &npcs0,
        &baked,
        &gone,
        &kept_decor,
        &mut extra,
        &mut layers,
        &mut notes,
        &mut said,
        &starts,
        &grouped,
    )?;
    if !posed.is_empty() {
        steps.push(step("with its still events in it", &layers));
    }
    let posed_set: BTreeSet<usize> = posed.iter().map(|p| p.event).collect();
    let posed_npcs: Vec<Npc> = npcs0
        .iter()
        .filter(|n| posed_set.contains(&n.event))
        .cloned()
        .collect();
    npcs0.retain(|n| !posed_set.contains(&n.event));
    let pages = pages_that_move(&request.pages, &decorative, &posed_set);

    // The characters.
    let actors = game.actors()?;
    let leader = |actor: &i32| -> Result<Key> {
        actors
            .get(actor)
            .cloned()
            .ok_or_else(|| Bad::new(format!("actor {actor} is not in the database")))
    };
    let leaders: Vec<Key> = request.leaders.iter().map(leader).collect::<Result<_>>()?;
    let animate = Animate {
        looks,
        cache: mode == Mode::Cache,
    };
    let who = moves(
        &pages,
        &events,
        &npcs0,
        &chipset_name,
        &request.also_walk,
        animate,
    );
    if !who.still_not_animated.is_empty() {
        let ids: Vec<i32> = who
            .still_not_animated
            .iter()
            .map(|&e| events[e].id)
            .collect();
        notes.push(lost("still-animation-dropped", ids, format!(
            "  map {id}: {} still events animate in RM2k and stand still here: their slots don't fit in \
             the sprite bank ({} of {} looks animate)",
            who.still_not_animated.len(),
            looks.unwrap_or(who.looks).min(who.looks),
            who.looks
        )));
    }
    // The pages of who is turned, also if all they change is whether they
    // fix the direction: not the ones that only animate in place.
    follow_facing(&mut npcs0, &events, |e| {
        who.movable.contains(&e) && !who.animates_still.contains(&e)
            || who.turning.contains_key(&e)
            || who.turners.contains(&e)
    });
    let turning = &who.turning;
    let mut wanted: Vec<String> = leaders.iter().map(|k| k.0.clone()).collect();
    for npc in &npcs0 {
        wanted.extend(npc.keys().into_iter().map(|k| k.0));
    }
    wanted.extend(request.route_graphics.iter().map(|k| k.0.clone()));
    let hidden: Vec<(usize, Key)> = events
        .iter()
        .enumerate()
        .flat_map(|(n, e)| {
            e.pages
                .iter()
                .filter_map(move |p| Some((n, p.hidden.clone()?)))
        })
        .collect();
    wanted.extend(turning.values().flatten().map(|k| k.0.clone()));
    wanted.extend(hidden.iter().map(|(_, k)| k.0.clone()));
    for name in &wanted {
        drawer.draw(name)?;
    }
    // Before anything counts poses or palettes: a walker pinned to a blank
    // slot of its CharSet walks unseen. See `pin_walkers`.
    let blank_pages = {
        let sheets = drawer.sheets();
        pin_walkers(&mut npcs0, &who.movable, |key| {
            sheets
                .get(&key.0)
                .and_then(Option::as_ref)
                .is_some_and(|s| sprite_colors(s, key.1, None).is_empty())
        })
    };
    let glyphs = match &request.timer {
        Some(path) => Some(rm2k_render::system::timer(&picture::read_rm2k(path)?)),
        None => None,
    };
    // Without the glyphs, none: it is what says there is no timer.
    let timer = match &glyphs {
        Some(glyphs) => timer_looks(glyphs, request.timer_min_colors).map_err(|b| Bad::new(b.0))?,
        None => Vec::new(),
    };
    let mut poses = map_poses(
        &leaders,
        &npcs0,
        &who.movable,
        turning,
        &request.route_graphics,
        &who.animates_still,
    );
    // The palettes keep counting the twelve poses of what turns toward the
    // hero, although the cartridge carries four: counted over four, the
    // colours come out a little different, and the character's bank stops
    // being the one of the maps where it walks. On ABL that was twelve
    // banks more —7 KB of the 67 the four facings save— and characters
    // quantized differently from what the goldens froze.
    let mut quantized = poses.clone();
    for pair in turning.values().flatten() {
        quantized
            .entry(pair.clone())
            .or_default()
            .extend(all_poses());
    }

    // The characters only masks draw, whose colours are never seen: see
    // `Ask::masks`.
    let mask_events: BTreeSet<usize> = kept_decor
        .iter()
        .filter(|d| d.mask)
        .filter_map(|d| d.event)
        .collect();
    let others: BTreeSet<Key> = npcs0
        .iter()
        .filter(|n| !mask_events.contains(&n.event))
        .flat_map(Npc::keys)
        .chain(leaders.iter().cloned())
        .chain(request.route_graphics.iter().cloned())
        .collect();
    let mask_keys: BTreeSet<Key> = npcs0
        .iter()
        .filter(|n| mask_events.contains(&n.event))
        .flat_map(Npc::keys)
        .filter(|k| !others.contains(k))
        .collect();
    // The blended graphics of the events that are only a drawing, which yield
    // their palettes first: see `Ask::yielding`; and those of the things on the
    // floor or over the hero, which yield them where that serves: see
    // `drawable_with_stains`. Not one some other event, a leader or a route
    // draws too.
    // Only a map with blended graphics reads the common events.
    let any_blended = npcs0
        .iter()
        .flat_map(Npc::keys)
        .any(|k| crate::events::blended(&k));
    let (yielding, stains): (BTreeSet<Key>, BTreeSet<Key>) = if !any_blended {
        Default::default()
    } else {
        let common = game.common_commands()?;
        let named = named_in(&events, &common, request);
        let blended_by = |still: &dyn Fn(&Event) -> bool| -> BTreeSet<Key> {
            let still = |n: &&Npc| !request.also_walk.contains(&n.event) && still(&events[n.event]);
            let elsewhere: BTreeSet<Key> = npcs0
                .iter()
                .filter(|n| !still(n))
                .flat_map(Npc::keys)
                .chain(leaders.iter().cloned())
                .chain(request.route_graphics.iter().cloned())
                .collect();
            npcs0
                .iter()
                .filter(|n| still(n))
                .flat_map(Npc::keys)
                .filter(|k| crate::events::blended(k) && !elsewhere.contains(k))
                .collect()
        };
        let yielding = blended_by(&|e| decor::only_a_drawing(e, &named));
        let stains = blended_by(&|e| {
            decor::only_a_drawing(e, &named) || decor::off_the_hero_s_layer(e, &named)
        });
        (
            yielding.clone(),
            stains.difference(&yielding).cloned().collect(),
        )
    };
    let sheets = drawer.sheets().clone();
    // The translucent graphics the console mixes keep palettes of their
    // own, in 4 to 7: see `fit_mixed` in the split. Only if the map draws one.
    let mut apart = npcs0
        .iter()
        .flat_map(Npc::keys)
        .chain(request.route_graphics.iter().cloned())
        .any(|k| crate::events::mixed(&k));
    // Of one that walks they count the poses its pages and routes can show,
    // and not the rest of its block of the CharSet, where that helps it: El
    // Dorado's raft shares one with a dish and a plant. See `seen_by`.
    let mut seen = map_poses_walking(
        &leaders,
        &npcs0,
        &who.movable,
        turning,
        &request.route_graphics,
        &who.animates_still,
        &|npc, key| {
            let event = &events[npc.event];
            let by_page = seen_poses(event, npc.event, &pages, &request.also_walk);
            seen_by(npc, key, event, &by_page)
        },
    );
    for (key, seen) in seen.iter_mut() {
        if turning.values().any(|keys| keys.contains(key)) {
            seen.extend(all_poses());
        }
    }
    let everyones = Ask {
        sheets: &sheets,
        leaders: &leaders,
        cap: OBJ_PALETTES - usize::from(request.battle_animation),
        route_graphics: &request.route_graphics,
        hero_graphics: &request.hero_graphics,
        timer_looks: &timer,
        only_here: &request.singles,
        poses: &quantized,
        weights: &request.weights,
        masks: &mask_keys,
        yielding: &yielding,
        mixed_apart: apart,
        free_entries: timer.is_empty()
            && !request.rain
            && request.sand.is_none()
            && request.picture.is_none()
            && !request.gold_window,
        hidden: &hidden,
    };
    let helped = poses_that_help(&everyones, &npcs0, &seen).map_err(|b| Bad::new(b.0))?;
    let ask = |cap: usize, apart: bool| Ask {
        cap,
        poses: &helped,
        mixed_apart: apart,
        ..everyones
    };
    // All eight palettes, or seven in a map that shows battle animations:
    // the box needs one. **And where the timer does not fit with seven, the
    // timer opens the eighth and the box shares it** —`timer_opens`—: the
    // digits in its first entries and the animations in the rest, which are
    // more than any of A Blurred Line's needs. Until 2026-12-23 the
    // characters took the eight there and no animation was drawn: the
    // bandits' raid, its maps 9 and 157. A gold window, which wants the
    // palette above everyone's, keeps that: the eight to the characters.
    let mut timer_opens = false;
    let palette_cap = if !request.battle_animation {
        OBJ_PALETTES
    } else if timer.is_empty() {
        OBJ_PALETTES - 1
    } else {
        let d = drawable_with_stains(&ask(OBJ_PALETTES - 1, apart), npcs0.clone(), &stains)
            .map_err(|b| Bad::new(b.0))?;
        notes.extend(d.notes.into_iter().map(note));
        let split = &d.split;
        if split.palettes.len() < OBJ_PALETTES - 1
            || look_with_room(&timer, &split.palettes, &split.leader_owned).is_some()
        {
            OBJ_PALETTES - 1
        } else if request.gold_window {
            OBJ_PALETTES
        } else {
            timer_opens = true;
            OBJ_PALETTES - 1
        }
    };
    let mut d = drawable_with_stains(&ask(palette_cap, apart), npcs0.clone(), &stains)
        .map_err(|b| Bad::new(b.0))?;
    // The opaque characters into four palettes, and the mixed ones into
    // what 4 to 7 leave; or, if they do not fit, the split again with
    // everyone together, and the translucent ones drawn opaque.
    let baked_keys_of = |npcs: &[Npc]| -> BTreeSet<Key> {
        npcs.iter()
            .filter(|n| baked.contains_key(&n.event))
            .map(|n| (n.charset.clone(), n.index))
            .collect()
    };
    if apart {
        let keep = baked_keys_of(&d.npcs);
        match fit_mixed(&ask(palette_cap, true), &mut d.split, palette_cap, &keep)
            .map_err(|b| Bad::new(b.0))?
        {
            Ok(joins) => {
                for (joined, mixed) in &joins {
                    notes.push(joined_note(
                        id,
                        joined,
                        if *mixed {
                            "two sprite palettes of translucent events the colour math mixes share \
                             one to fit in 4 to 7"
                        } else {
                            "two sprite palettes share one to leave 4 to 7 to the translucent \
                             events the colour math mixes"
                        },
                    ));
                }
            }
            Err(why) => {
                notes.push(lost(
                    "translucent-drawn-opaque",
                    vec![],
                    format!(
                        "  map {id}: WARNING, its translucent events that move are drawn opaque: \
                         the colour math wants them in sprite palettes 4 to 7 and everyone else \
                         in 0 to 3, and {why}"
                    ),
                ));
                apart = false;
                d = drawable_with_stains(&ask(palette_cap, false), npcs0.clone(), &stains)
                    .map_err(|b| Bad::new(b.0))?;
            }
        }
    }
    notes.extend(d.notes.iter().cloned().map(note));
    for joined in &d.blended_joins {
        let names = |keys: &[Key]| {
            keys.iter()
                .map(|k| format!("{}:{}", k.0, k.1))
                .collect::<Vec<_>>()
                .join(", ")
        };
        notes.push(lost(
            "palette-shared",
            vec![],
            format!(
                "  map {id}: two palettes of still drawings blended against their cells share \
                 one to leave the characters theirs: {} with {}, {} colour(s) lost, {} of their \
                 {} shown pixels ({:.2}%) drawn in another colour",
                names(&joined.kept),
                names(&joined.joined),
                joined.colors_lost,
                joined.moved,
                joined.total,
                100.0 * joined.moved as f64 / joined.total.max(1) as f64
            ),
        ));
    }
    let mut split = d.split;
    let mut npcs = d.npcs;
    // The mixed ones to 4 to 7, before anything counts the palettes the
    // characters leave. The joins for the pictures and for the inn's gold
    // window are not tried on such a map: they would join an opaque pair
    // that frees nothing above the fourth.
    let mixing = apart && (0..split.palettes.len()).any(|n| palette_mixed(&split, n));
    if mixing {
        deal_mixed(&mut split);
        let mut names: Vec<String> = split
            .palette_of
            .iter()
            .filter(|(k, _)| crate::events::mixed(k))
            .map(|(k, n)| format!("{}:{} in {n}", crate::events::unbaked(&k.0), k.1))
            .collect();
        names.sort();
        notes.push(note(format!(
            "  map {id}: {} translucent graphic(s) mixed by the colour math in sprite palettes 4 \
             to 7: {}",
            names.len(),
            names.join(", ")
        )));
    }
    // **A shadow's map puts its characters in 4 to 7**, the palettes the
    // colour math reaches, so the shadow darkens them with the ground under
    // it, as RM2k's 50 % of black does —shadow.s in the runtime—: if they
    // fit in four, and nothing else wants those —the pictures drawn as
    // objects, which go from the top; the gold window, above everything; the
    // translucent events the math mixes, `mixing`—. Otherwise the shadow
    // darkens the map alone, and the log says so.
    let high = !mixing && request.picture.as_ref().is_some_and(|p| p.shadow) && {
        let pictures = request.picture.as_ref().map_or(0, PictureAsked::fewest);
        let fits = split.palettes.len() <= OBJ_PALETTES - MIXED_FIRST
            && pictures == 0
            && !request.gold_window;
        if !fits {
            notes.push(lost(
                "shadow-over-the-map-alone",
                vec![],
                format!(
                    "  map {id}: WARNING, its shadow darkens the map and not its characters: they \
                     take {} sprite palettes and want 4 to 7{}",
                    split.palettes.len(),
                    if pictures > 0 {
                        ", where its pictures go"
                    } else if request.gold_window {
                        ", and the inn's gold window one above them"
                    } else {
                        ""
                    }
                ),
            ));
        }
        fits
    };
    if high {
        deal_high(&mut split);
        notes.push(note(format!(
            "  map {id}: its characters in sprite palettes 4 to 7, where its shadow darkens them"
        )));
    }
    // An inn's gold window wants a sprite palette above everything else's
    // —see `arrow_obj` in rm2k-snes-mapdata—: the characters', the timer's,
    // the rain's and the sand's, the battle animation's box and the
    // pictures, which count only if they are drawn, as they are while they
    // fit with the box (see `extras`). The extras yield first: the timer,
    // the rain and the sand are lent the nearest colours of a palette there
    // is, as when there are none left, instead of taking one of their own
    // —they are not on screen all the time, and the characters are—. Then,
    // while the characters alone leave none, the pair of theirs that loses
    // least becomes one.
    let box_palette = usize::from(request.battle_animation);
    let pictures = request.picture.as_ref().map_or(0, PictureAsked::fewest);
    let leaves_room = |palettes: usize| {
        if let Some(kept) = &request.hud_kept {
            let gold = usize::from(request.gold_window);
            return palettes + kept.others + kept.palettes + gold <= OBJ_PALETTES;
        }
        let used = palettes + box_palette;
        let top = if used + pictures <= OBJ_PALETTES {
            pictures
        } else {
            0
        };
        used + top < OBJ_PALETTES
    };
    // When asked —see `convert_fitting`—, the map's own pictures get their
    // palettes, which their transparency needs whole: the characters' pair
    // that loses least becomes one while they leave too few, each pair
    // within `JOIN_FOR_PICTURES_PERCENT`. What the pictures show is lost
    // whole without it, and the pair loses a shade here and there.
    if pictures > 0 && request.join_for_pictures && !mixing {
        let baked_keys: BTreeSet<Key> = npcs
            .iter()
            .filter(|n| baked.contains_key(&n.event))
            .map(|n| (n.charset.clone(), n.index))
            .collect();
        // On a copy: if no pair is left before they fit, nothing is joined
        // for pictures that do not go in after all.
        let mut joining = split.clone();
        let mut said = Vec::new();
        while joining.palettes.len() + box_palette + pictures > OBJ_PALETTES {
            let Some(joined) = join_two(&ask(palette_cap, apart), &mut joining, &baked_keys)
                .map_err(|b| Bad::new(b.0))?
            else {
                break;
            };
            if joined.moved * 100 > joined.total * JOIN_FOR_PICTURES_PERCENT {
                break;
            }
            let names = |keys: &[Key]| {
                keys.iter()
                    .map(|k| format!("{}:{}", k.0, k.1))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            said.push(lost(
                "palette-shared",
                vec![],
                format!(
                    "  map {id}: two sprite palettes share one to leave the pictures theirs: {} \
                     with {}, {} colour(s) lost, {} of their {} shown pixels ({:.2}%) drawn in \
                     another colour",
                    names(&joined.kept),
                    names(&joined.joined),
                    joined.colors_lost,
                    joined.moved,
                    joined.total,
                    100.0 * joined.moved as f64 / joined.total.max(1) as f64
                ),
            ));
        }
        if joining.palettes.len() + box_palette + pictures <= OBJ_PALETTES {
            split = joining;
            notes.extend(said);
        }
    }
    // The same for what the project puts before a character's colours: see
    // `HudKept`.
    let keeps = request.gold_window || request.hud_kept.is_some();
    if keeps && !mixing {
        let baked_keys: BTreeSet<Key> = npcs
            .iter()
            .filter(|n| baked.contains_key(&n.event))
            .map(|n| (n.charset.clone(), n.index))
            .collect();
        while !leaves_room(split.palettes.len()) {
            let Some(joined) = join_two(&ask(palette_cap, apart), &mut split, &baked_keys)
                .map_err(|b| Bad::new(b.0))?
            else {
                break;
            };
            let names = |keys: &[Key]| {
                keys.iter()
                    .map(|k| format!("{}:{}", k.0, k.1))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            notes.push(lost(
                "palette-shared",
                vec![],
                format!(
                    "  map {id}: two sprite palettes share one to leave {} its own: {} with {}, \
                     {} colour(s) lost, {} of their {} shown pixels ({:.2}%) drawn in another \
                     colour",
                    if request.gold_window {
                        "the inn's gold window"
                    } else {
                        "the project's `hud`"
                    },
                    names(&joined.kept),
                    names(&joined.joined),
                    joined.colors_lost,
                    joined.moved,
                    joined.total,
                    100.0 * joined.moved as f64 / joined.total.max(1) as f64
                ),
            ));
        }
    }
    // How many palettes the extras may reach: one fewer than the gold window
    // needs, but never fewer than the characters already have.
    let extras_cap = if keeps {
        (split.palettes.len()..=palette_cap)
            .rev()
            .find(|&n| leaves_room(n))
            .unwrap_or(palette_cap)
    } else {
        palette_cap
    };
    // And the timer alone, one more where it opens the box's: see
    // `timer_opens`.
    let timer_cap = if timer_opens {
        OBJ_PALETTES
    } else {
        extras_cap
    };
    if !split.lent.is_empty() {
        let mut names: Vec<String> = split
            .lent
            .iter()
            .map(|k| format!("{}:{}", k.0, k.1))
            .collect();
        names.sort();
        notes.push(lost("palette-lent", vec![], format!(
            "  map {id}: {} graphic(s) without a palette of their own, drawn with someone else's: {}",
            split.lent.len(),
            names.join(", ")
        )));
    }
    if !split.shared_leaders.is_empty() {
        let mut names: Vec<String> = split
            .shared_leaders
            .iter()
            .map(|k| format!("{}:{}", k.0, k.1))
            .collect();
        names.sort();
        notes.push(note(format!(
            "  map {id}: {} leader candidate(s) that are also events here share a palette with other \
             characters: {}",
            split.shared_leaders.len(),
            names.join(", ")
        )));
    }
    // A baked event drawn with someone else's palette can't be hidden: the
    // sprite and the tile would show different colours. It goes back to
    // being a sprite.
    let lent_baked: Vec<usize> = baked
        .keys()
        .copied()
        .filter(|e| {
            npcs.iter()
                .any(|n| n.event == *e && split.lent.contains(&(n.charset.clone(), n.index)))
        })
        .collect();
    if !lent_baked.is_empty() {
        notes.push(note(format!(
            "  map {id}: event {} is drawn with someone else's palette, so it isn't baked",
            lent_baked
                .iter()
                .map(|&e| events[e].id.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )));
        for e in &lent_baked {
            baked.remove(e);
        }
        layers = layered(
            game,
            id,
            request.window_colors,
            panorama.clone(),
            &BTreeMap::new(),
            &kept_decor,
            request.fuse_tiles,
            &extra,
        )?;
        if !baked.is_empty() {
            let (again, kept) = bake_unless_split_moves(
                game,
                id,
                request.window_colors,
                panorama.clone(),
                layers,
                baked,
                &kept_decor,
                request.fuse_tiles,
                &extra,
                &mut notes,
            )?;
            layers = again;
            baked = kept;
        }
    }
    if !baked.is_empty() {
        notes.push(note(format!(
            "  map {id}: {} opaque event(s) baked into the map: {}",
            baked.len(),
            baked
                .keys()
                .map(|&e| events[e].id.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }

    let room = match request.fuse_tiles {
        Some(cap) => Some(format!("the {cap} the layouts leave")),
        None if layers.drawn.fused_first => Some(format!("the {MAX_TILES} a tilemap entry names")),
        None => None,
    };
    if let (fused @ 1.., Some(room)) = (layers.drawn.fused, room) {
        notes.push(lost("background-tiles-fused", vec![], format!(
            "  map {id}: WARNING, {fused} distinct background tiles were fused into the ones most like \
             them to fit {room}: the ground is drawn worse, not walked differently"
        )));
    }
    let apart = crate::substitutions::apart(&request.substitutions, &request.common_substitutions);
    let (passability, mut blocks) =
        stage_layers::blocks(&layers.drawn, Rc::make_mut(&mut layers.converted), &apart)?;
    // Each one's blocks, from the cells below the map; and its cell of the
    // grid starts with the pose its row starts with.
    let map_width = raw.width as usize;
    let first = layers
        .drawn
        .posed_at
        .saturating_sub(map_width * raw.height as usize);
    let posed_placed = if posed.is_empty() {
        Vec::new()
    } else {
        crate::posed::placed(&posed, &blocks.extension[first..], |p| {
            blocks.cells[p.y as usize * map_width + p.x as usize]
        })
    };
    for p in &posed_placed {
        if p.start != crate::posed::HIDDEN {
            blocks.cells[p.y as usize * map_width + p.x as usize] = p.blocks[p.start as usize];
        }
    }
    // And the groups', after the still events' cells; their grid starts
    // without them, as the map draws it, and the console writes them in
    // when it enters the map with their condition met.
    let groups_placed = crate::group::placed(
        &groups,
        map_width,
        &blocks.extension[(first + extra.posed.len()).min(blocks.extension.len())..],
        |at| blocks.cells[at],
    );
    let substituted = substitute(
        id,
        &mut blocks,
        &flags,
        &chipset,
        &request.substitutions,
        &request.common_substitutions,
        layers.converted.way == Some(crate::background::panorama::Way::Flattened),
    )?;
    let (start_map, start_x, start_y) = game.start()?;
    let start = if id == start_map {
        (start_x, start_y)
    } else {
        hero_start(&passability, raw.width as usize, raw.height as usize, &used)
    };
    let losing = if request.posed_undecided || request.posed_over_panoramas_undecided {
        loses_colours(&npcs0, &sheets, &split, &d.discarded, &mask_keys)?
    } else {
        BTreeSet::new()
    };
    let suggested = suggest(
        game,
        request,
        &mut drawer,
        &events,
        &npcs0,
        &losing,
        &extra,
        &layers,
        taken,
        &starts,
    )?;
    let fused = layers.drawn.fused;
    let mut done = Whole {
        suggested,
        told: Told {
            said,
            steps,
            above: (kept_decor.iter().filter(|d| d.upper).map(|d| d.id)).collect(),
            above_cells: above_cells(&map, &layers.converted.above, &kept_decor),
            ..Told::default()
        },
        fused,
        decor_at_a_cost,
        waits: Waits {
            width: raw.width,
            height: raw.height,
            painted: (kept_decor.iter().filter(|d| !d.mask).map(|d| d.id)).collect(),
            blended: kept_decor.iter().any(|d| d.translucent),
            boxes: request.panorama.as_ref().map_or(vec![], |p| {
                let panned = p.texts.iter().filter(|t| t.panned);
                panned.map(crate::text_over::lines).collect()
            }),
            ..Waits::default()
        },
        only_drawings: only_drawings.iter().map(|d| d.id).collect(),
        layers: Final {
            panorama: layers.drawn.panorama.clone(),
            converted: Rc::unwrap_or_clone(layers.converted),
            passability,
            blocks,
        },
        baked: baked.clone(),
        decorative: decorative.iter().copied().collect(),
        masks: kept_decor
            .iter()
            .filter(|d| d.mask)
            .filter_map(|d| d.event)
            .collect(),
        notes,
        npcs: Vec::new(),
        palette_cap,
        objects: None,
        start,
        moves: who.clone(),
        own_pictures: false,
        pictures_tried: None,
        title_pictures: false,
        over_map_pictures: None,
        turned_pictures: None,
        tile_events: BTreeSet::new(),
        width: raw.width,
        substitutions: substituted,
        dressed: dressed_ids,
        painted_trimmed: extra
            .pieces
            .iter()
            .flatten()
            .filter(|p| p.event.is_none())
            .map(|p| p.id)
            .chain(groups.iter().flat_map(|g| g.left_out()))
            // And the decorations among them, painted the same.
            .chain(
                kept_decor
                    .iter()
                    .filter(|d| d.event.is_none() && !d.head)
                    .map(|d| d.id),
            )
            .collect(),
        lent: split.lent.iter().cloned().collect(),
        groups: groups_placed,
        posed: posed_npcs
            .into_iter()
            .zip(posed_placed)
            .map(|(n, p)| {
                let g = p
                    .graphics
                    .iter()
                    .position(|k| *k == (n.charset.clone(), n.index))
                    .unwrap_or(0);
                (n, g, p)
            })
            .collect(),
    };

    for (event, tile) in &d.discarded {
        let text = format!(
            "map {id}: event {}, drawn with tile {}, doesn't fit in the {palette_cap} sprite palettes and \
             isn't drawn",
            events[*event].id,
            tile.get(TILE_PREFIX.len()..).unwrap_or("")
        );
        let stop = changes_graphic(&events[*event]);
        done.notes.push(Note {
            kind: Kind::Discard,
            text,
            stop,
            loss: Some("event-not-drawn"),
            events: vec![events[*event].id],
            ..Default::default()
        });
        if stop {
            return Ok(done);
        }
    }

    // The events drawn with a ChipSet tile go as 8x8 objects out of their
    // looks' tiles, past the extras, and take no slot nor pose bank: see
    // [`crate::tiled`]. They keep their palette.
    let baked_set: BTreeSet<usize> = baked.keys().copied().collect();
    done.tile_events = crate::tiled::select(
        &npcs,
        &who,
        &request.pages,
        &mask_events,
        &baked_set,
        &split.palette_of,
    );
    let tiled = if request.small_tiles {
        done.tile_events.clone()
    } else {
        BTreeSet::new()
    };
    let tiled_looks = crate::tiled::looks(&npcs, &tiled);
    if tiled_looks.len() > crate::tiled::LOOKS_MAX {
        done.notes.push(Note {
            kind: Kind::Stop,
            text: format!(
                "map {id}: its events drawn with a tile show {} tiles, and a row names {}",
                tiled_looks.len(),
                crate::tiled::LOOKS_MAX
            ),
            stop: true,
            ..Default::default()
        });
        return Ok(done);
    }

    // Who changes pose, and carries their twelve to the cartridge: the
    // leader candidates with a graphic —the first leader first— and the
    // events that walk; the graphics routes change to; and the ones that
    // turn toward the hero.
    let mut with_graphic = Vec::new();
    for (actor, key) in request.leaders.iter().zip(&leaders) {
        let Some(image) = sheets.get(&key.0).and_then(Option::as_ref) else {
            done.notes.push(Note {
                kind: Kind::Stop,
                text: format!("can't find CharSet {}", quoted(&key.0)),
                stop: true,
                ..Default::default()
            });
            return Ok(done);
        };
        if !sprite_colors(image, key.1, None).is_empty() {
            with_graphic.push(*actor);
        }
    }
    // None when the game starts with the party empty and nobody in these
    // maps joins it: RM2k draws no hero then, and there are no leader poses.
    let first = leaders.first().cloned();
    let mut animated: Vec<Key> = Vec::new();
    for actor in &with_graphic {
        let key = leader(actor)?;
        if !animated.contains(&key) {
            animated.push(key);
        }
    }
    animated.sort_by_key(|k| Some(k) != first.as_ref());
    for npc in &npcs {
        let key = (npc.charset.clone(), npc.index);
        if who.movable.contains(&npc.event)
            && !tiled.contains(&npc.event)
            && !animated.contains(&key)
        {
            animated.push(key);
        }
    }
    let mut visible = Vec::new();
    for key in &request.route_graphics {
        let colors = sheets
            .get(&key.0)
            .and_then(Option::as_ref)
            .map(|s| sprite_colors(s, key.1, None));
        let shows =
            colors.as_ref().is_some_and(|c| !c.is_empty()) && split.palette_of.contains(key);
        visible.push(shows);
        if shows && !animated.contains(key) {
            animated.push(key.clone());
        }
    }
    for pairs in turning.values() {
        for pair in pairs {
            if split.palette_of.contains(pair) && !animated.contains(pair) {
                animated.push(pair.clone());
            }
        }
    }
    // And every other graphic the pages of an event that walks or animates
    // draw: its row carries one graphic's twelve poses, and a page's graphic
    // with no pose bank of its own is drawn out of the row's —the page's pose
    // of another character—. Desert Nightmare's map items spin on the pages
    // that wait to be taken and stand still on the one after: on maps 16 and
    // 24 that one came out as a white cell of the spinning one's CharSet.
    // Last, so that the banks of the maps without one keep their numbers.
    for npc in npcs
        .iter()
        .filter(|n| who.movable.contains(&n.event) && !tiled.contains(&n.event))
    {
        for key in npc.keys() {
            let opaque = sheets
                .get(&key.0)
                .and_then(Option::as_ref)
                .is_some_and(|s| !sprite_colors(s, key.1, None).is_empty());
            if opaque && split.palette_of.contains(&key) && !animated.contains(&key) {
                animated.push(key);
            }
        }
    }
    for (key, shows) in request.route_graphics.iter().zip(&visible) {
        let opaque = sheets
            .get(&key.0)
            .and_then(Option::as_ref)
            .is_some_and(|s| !sprite_colors(s, key.1, None).is_empty());
        if !shows && opaque {
            done.notes.push(Note {
                kind: Kind::Discard,
                text: format!(
                    "map {id}: graphic {}:{}, which a route changes to, doesn't fit in the {palette_cap} \
                     sprite palettes: that command hides the event instead of changing it",
                    key.0, key.1
                ),
                stop: true,
                ..Default::default()
            });
            return Ok(done);
        }
    }

    // The still ones that take turns, if this conversion is the one that
    // shares: see `plan_sharing`.
    let plan = if mode == Mode::Share {
        // The ones animating in another one's slot are not still: they take
        // no turns.
        let mut taken = who.movable.clone();
        taken.extend(who.follows.keys());
        taken.extend(&tiled);
        let placed = placed(&events, &game.common_events()?);
        let plan = plan_sharing(&npcs, &taken, &baked, &placed);
        if plan.is_none() {
            no_turns(
                &mut done,
                "no two still events that nothing moves are always too far apart to be on screen \
                 together, with different drawings",
            );
        }
        plan
    } else {
        None
    };
    let plan = match plan {
        Some(p) if p.slots.len() > SHARED_MAX => {
            let many = p.slots.len();
            no_turns(
                &mut done,
                format!(
                    "they would take turns in {many} slots, and the console keeps {SHARED_MAX}"
                ),
            );
            done.notes.push(note(format!(
                "  map {id}: still events would take turns in {} slots and the console keeps {SHARED_MAX}",
                p.slots.len()
            )));
            None
        }
        p => p,
    };

    // The slots of the VRAM bank, one pose each: the hero in block 0, each
    // event that walks with its own, the still ones shared by (CharSet,
    // index, pose), and the ones they take turns in.
    //
    // Block 0 is the hero's also when no leader has a graphic but the hero
    // can take one here —`hero_takes`: a `ChangeSpriteAssociation` on a
    // leader, a route's command 34 on the hero—: the console uploads his
    // poses to block 0 whatever the map gave it. The Way's Rhue starts as
    // an empty cell of a CharSet and is given his own on E1Map1; with block
    // 0 handed to the water's ripples, he was drawn with them —dots— and
    // they with him, in light blue in the river. Until it shows, the block
    // holds that graphic's first pose and nothing draws it.
    let hero_key = if with_graphic.is_empty() {
        request
            .route_graphics
            .iter()
            .zip(&visible)
            .find(|(key, shows)| **shows && request.hero_takes.contains(*key))
            .map(|(key, _)| key.clone())
    } else {
        Some(animated[0].clone())
    };
    let mut slots: Vec<SlotPose> = Vec::new();
    if let Some((charset, index)) = hero_key {
        slots.push(SlotPose {
            slot: Slot::Hero,
            charset,
            index,
            pose: INITIAL_POSE,
        });
    }
    for npc in npcs.iter_mut() {
        if tiled.contains(&npc.event) {
            // Its looks go past the extras, and its row follows its page
            // as a still one's does, walking or not.
            continue;
        }
        if who.movable.contains(&npc.event) {
            if npc.changes {
                // Its row walks in one slot, with its own pose bank; each
                // page's graphic reaches that slot from its own bank at run
                // time —`walker_graphic` in the runtime—, and whether the
                // row is visible follows the page too.
                npc.appears = true;
                npc.changes = false;
            }
            // Its pages with a blank slot hide the row, like a page without
            // a graphic: the row now walks with another one's poses.
            if let Some(blanks) = blank_pages.get(&npc.event) {
                npc.outside.extend(blanks.iter().cloned());
            }
            if mode == Mode::Cache {
                continue; // a slot of the cache's while it is in view
            }
            slots.push(SlotPose {
                slot: Slot::Event(npc.event),
                charset: npc.charset.clone(),
                index: npc.index,
                pose: npc.pose,
            });
        } else if who.follows.contains_key(&npc.event) {
            // It is drawn with the slot of the one it animates with. In a
            // cache its row walks, so one that only appears with its page
            // does it as a walker does: see `Animate::cache`.
            if mode == Mode::Cache && npc.changes {
                npc.appears = true;
                npc.changes = false;
            }
        } else if plan.as_ref().is_some_and(|p| p.of.contains_key(&npc.event)) {
            // It takes turns in a shared slot, which goes after the turn's.
        } else if mode == Mode::Cache {
            // Its pose goes to a slot of the cache's while it is in view.
        } else {
            let mut poses = vec![(npc.charset.clone(), npc.index, npc.pose)];
            if npc.changes {
                poses.extend(
                    npc.graphics
                        .iter()
                        .flatten()
                        .filter(|g| !npc.outside.contains(&(g.0.clone(), g.1)))
                        .cloned(),
                );
            }
            for (charset, index, pose) in poses {
                let slot = Slot::Still(charset.clone(), index, pose);
                if !slots.iter().any(|s| s.slot == slot) {
                    slots.push(SlotPose {
                        slot,
                        charset,
                        index,
                        pose,
                    });
                }
            }
        }
    }
    // The turn slot: one more pose, for the still one that turns toward the
    // hero; only the event the hero triggered turns, one at a time.
    let still_turning = npcs.iter().find(|n| {
        turning.contains_key(&n.event)
            && !who.movable.contains(&n.event)
            && turning[&n.event]
                .iter()
                .any(|p| split.palette_of.contains(p))
    });
    if let Some(n) = still_turning {
        slots.push(SlotPose {
            slot: Slot::Turn,
            charset: n.charset.clone(),
            index: n.index,
            pose: n.pose,
        });
    }
    // The shared ones start with their first pose: the console does not
    // trust it anyway and uploads whichever comes into view. Their twelve
    // poses go to the cartridge, which is where it uploads them from.
    let mut shared_poses: Vec<Graphic> = Vec::new();
    if let Some(plan) = &plan {
        for (s, poses) in plan.slots.iter().enumerate() {
            let (charset, index, pose) = poses[0].clone();
            slots.push(SlotPose {
                slot: Slot::Shared(s),
                charset,
                index,
                pose,
            });
            for p in poses {
                let key = (p.0.clone(), p.1);
                if !animated.contains(&key) {
                    animated.push(key);
                }
                if !shared_poses.contains(p) {
                    shared_poses.push(p.clone());
                }
            }
        }
        shared_poses.sort();
        done.notes.push(note(format!(
            "  map {id}: {} still events take turns in {} slots, never two of them on screen at once",
            plan.of.len(),
            plan.slots.len()
        )));
    }
    // The cache's still poses —every graphic a still event can show—, with
    // their characters' twelve poses in the cartridge, which is where the
    // console uploads them from; and how many slots can be wanted at once.
    let mut turned: BTreeMap<Key, BTreeSet<i32>> = BTreeMap::new();
    let shown = Shown::of(&done.layers.converted);
    let behind = |x: i64, y: i64| shown.at(x, y);
    let cells: Vec<(i32, (i64, i64))> = (events.iter())
        .map(|e| (e.id, (i64::from(e.x), i64::from(e.y))))
        .collect();
    // What event `e` is worth drawn with `g`, and all of them together.
    let all = std::cell::Cell::new(Worth::default());
    let counted = |id: i32, w: Worth| -> (i32, u64) {
        let mut sum = all.get();
        sum += w;
        all.set(sum);
        (id, w.look)
    };
    let look = |e: usize, g: &Graphic| -> (i32, u64) {
        let (id, cell) = cells[e];
        let sheet = sheets.get(&g.0).and_then(Option::as_ref);
        let worth = sheet.map(|s| worth(&waits::pose(s, g), cell, behind));
        counted(id, worth.unwrap_or_default())
    };
    let graphic = |n: &Npc| -> Graphic { (n.charset.clone(), n.index, n.pose) };
    // What goes over the hero is behind a box without its background.
    for d in only_drawings.iter().chain(&left_out).filter(|d| d.upper) {
        done.waits.over.push(Over {
            id: d.id,
            y: d.y as i32,
            rows: waits::rows(&d.frames[0], (d.x, d.y), behind),
        });
    }
    for d in &left_out {
        if let Some(pose) = d.frames.first() {
            let one = counted(d.id, worth(pose, (d.x, d.y), behind));
            done.waits.left_out.push(one);
        }
    }
    let mut rowless: Vec<(i32, u64)> = (cut.iter().filter(|n| n.visible))
        .map(|n| look(n.event, &graphic(n)))
        .collect();
    // The still ones side by side in one object first, if asked: each is one
    // more still pose, of a character of its own.
    let joined = if joining {
        let others =
            |e: usize| tiled.contains(&e) || mask_events.contains(&e) || baked.contains_key(&e);
        let ask = |rows: &[Npc], who: &Moves| {
            can_join(
                game, request, &events, rows, who, &dressing, &sheets, &split, others,
            )
        };
        let mut can = ask(&npcs, &who)?;
        // And those the table left out, as far as they are as still as those
        // and somebody else already brought their palette: the split is the
        // one without them.
        let of_cut = moves(
            &pages,
            &events,
            &cut,
            &chipset_name,
            &request.also_walk,
            animate,
        );
        let back = ask(&cut, &of_cut)?;
        cut.retain(|n| back.contains_key(&n.event) && !n.charset.starts_with(TILE_PREFIX));
        can.extend(back);
        let room = NPC_MAX - done.posed.len();
        let returned = with_room(&mut npcs, cut, &can, room);
        if !returned.is_empty() {
            let of = |n: &Note| n.loss == Some(EVENTS_NOT_DRAWN);
            let before: Vec<Note> = done.notes.extract_if(.., |n| of(n)).collect();
            let out: Vec<usize> = (before.iter().flat_map(|n| &n.events))
                .filter_map(|id| events.iter().position(|e| e.id == *id))
                .filter(|e| !returned.contains(e))
                .collect();
            if !out.is_empty() {
                let all = NPC_MAX + out.len() + returned.len();
                done.notes.push(not_drawn(id, all, &out, &events));
            }
            for n in npcs.iter().filter(|n| returned.contains(&n.event)) {
                if let Some(shown) = poses.get_mut(&(n.charset.clone(), n.index)) {
                    shown.insert(n.pose);
                }
            }
        }
        join_stills(id, &mut npcs, &can, &mut split, &mut poses)
    } else {
        JoinedStills::default()
    };
    let no_row = |n: &&Note| n.loss == Some(EVENTS_NOT_DRAWN);
    let out: BTreeSet<i32> = (done.notes.iter().filter(no_row))
        .flat_map(|n| n.events.iter().copied())
        .collect();
    rowless.retain(|(id, _)| out.contains(id));
    done.waits.rowless = rowless;
    if !joined.nudge.is_empty() {
        done.notes.push(note(format!(
            "  map {id}: {} still events side by side go in {} objects, and the others of each have no row",
            joined.events,
            joined.nudge.len()
        )));
    }
    let cache_asked = if mode == Mode::Cache {
        let shows = |npc: &Npc| -> BTreeSet<Graphic> {
            let mut out = BTreeSet::from([(npc.charset.clone(), npc.index, npc.pose)]);
            if npc.changes {
                out.extend(
                    npc.graphics
                        .iter()
                        .flatten()
                        .filter(|g| !npc.outside.contains(&(g.0.clone(), g.1)))
                        .cloned(),
                );
            }
            out
        };
        // What a route can turn a still one to: the four facings of the
        // columns it can turn with, its pages' and the middle one, which is
        // where a route slot starts —`route_for_event`—, unless its page
        // fixes the graphic. The cartridge carries no others.
        let can_turn_to = |npc: &Npc| -> BTreeSet<Graphic> {
            if !who.turners.contains(&npc.event) {
                return BTreeSet::new();
            }
            let mut out = BTreeSet::new();
            for (c, i, pose) in shows(npc) {
                let facings = &pose_facings(pose) | &pose_facings(1);
                out.extend(facings.into_iter().map(|p| (c.clone(), i, p)));
            }
            out
        };
        let mut shown = BTreeSet::new();
        let still = |n: &Npc| {
            !who.movable.contains(&n.event)
                && !who.follows.contains_key(&n.event)
                && !tiled.contains(&n.event)
        };
        for npc in npcs.iter().filter(|n| still(n)) {
            shown.extend(shows(npc));
            for (c, i, pose) in can_turn_to(npc) {
                turned.entry((c, i)).or_default().insert(pose);
            }
        }
        let stills = keys(&shown, &turned);
        if stills.len() > STILLS_MAX {
            done.notes.push(note(format!(
                "  map {id}: its still events show {} poses and a cache names {STILLS_MAX}",
                stills.len()
            )));
            let mut names: BTreeMap<Graphic, crate::cache_names::AskedBy> = BTreeMap::new();
            for npc in npcs.iter().filter(|n| still(n)) {
                let id = events[npc.event].id;
                for g in can_turn_to(npc) {
                    names.entry(g).or_default().turned.insert(id);
                }
                for g in shows(npc) {
                    names.entry(g).or_default().shown.insert(id);
                }
            }
            let turners = who.turners.iter().map(|&e| {
                // By the event whose pages turn it; none, another map's.
                let mut by: BTreeMap<Option<i32>, Vec<i32>> = BTreeMap::new();
                let turns = |p: &&ScannedPage| p.compiles && p.route_turns.contains(&e);
                for p in request.pages.iter().filter(turns) {
                    let of = events.get(p.event).map(|by| by.id);
                    by.entry(of).or_default().push(p.page as i32 + 1);
                }
                let by = by.into_iter().map(|(of, pages)| match of {
                    Some(id) => {
                        let s = if pages.len() == 1 { "" } else { "s" };
                        format!("event {id}, page{s} {}", report::ids(pages))
                    }
                    None => "another map, on the way here".to_string(),
                });
                (events[e].id, by.collect())
            });
            request
                .journal
                .too_many_for_a_cache(crate::cache_names::PastACache {
                    names,
                    turners: turners.collect(),
                    most: STILLS_MAX,
                });
            let why = "its still events show more drawings than a cache names";
            done.told
                .said
                .insert(Strategy::Cache, Answer::not_here(why));
            None
        } else {
            for g in &stills {
                let key = (g.0.clone(), g.1);
                if !animated.contains(&key) {
                    animated.push(key);
                }
            }
            let mut events = Vec::new();
            let mut wants = Vec::new();
            for npc in npcs.iter().filter(|n| !tiled.contains(&n.event)) {
                // A twin animates in its leader's slot —see `moves`—: it
                // asks the cache for that one, which whoever of them comes
                // into view first gets, and the leader keeps up to date.
                let leader = who.follows.get(&npc.event).copied();
                let walks = who.movable.contains(&npc.event) || leader.is_some();
                let start = if walks {
                    None
                } else {
                    stills
                        .iter()
                        .position(|g| *g == (npc.charset.clone(), npc.index, npc.pose))
                };
                let want = match start {
                    Some(v) if shows(npc).len() == 1 => Wants::Still(v),
                    // One that routes turn asks for the pose it shows, and
                    // a page or a turn changes which: the pose it starts
                    // with is what the count can know.
                    Some(v) if who.turners.contains(&npc.event) => Wants::Still(v),
                    _ => Wants::Own(leader.unwrap_or(npc.event)),
                };
                events.push((npc.event, start));
                if npc.visible {
                    let palette = split.palette_of.get(&(npc.charset.clone(), npc.index));
                    let palette = palette.map(|p| &split.palettes[p][..]);
                    let mut far = |e: usize, g: &Graphic| {
                        let sheet = sheets.get(&g.0).and_then(Option::as_ref);
                        if let (Some(sheet), Some(palette)) = (sheet, palette) {
                            let far = waits::astray(&waits::pose(sheet, g), palette);
                            done.waits.astray.push((cells[e].0, far));
                        }
                    };
                    match joined.members.get(&npc.event) {
                        Some(all) => all.iter().for_each(|(e, g)| far(*e, g)),
                        None => far(npc.event, &graphic(npc)),
                    }
                    let drawn = match joined.members.get(&npc.event) {
                        Some(all) => all.iter().map(|(e, g)| look(*e, g)).collect(),
                        None => vec![look(npc.event, &graphic(npc))],
                    };
                    done.waits.seats.push(Seat {
                        x: npc.x,
                        y: npc.y,
                        want: want.clone(),
                        event: npc.event,
                        drawn,
                    });
                }
                wants.push((npc.x, npc.y, want));
            }
            let own: BTreeSet<&Wants> = wants
                .iter()
                .map(|(_, _, w)| w)
                .filter(|w| matches!(w, Wants::Own(_)))
                .collect();
            let own = own.len();
            Some(CacheAsked {
                peak: peak(&wants, raw.width, raw.height),
                wanted: stills.iter().collect::<BTreeSet<_>>().len() + own,
                stills,
                events,
                joined: joined.nudge.clone(),
            })
        }
    } else {
        None
    };
    done.waits.all = all.get();
    let objects = npcs.iter().filter(|n| !done.baked.contains_key(&n.event));
    done.told.objects = objects.map(|n| events[n.event].id).collect();
    if mode == Mode::Plain {
        done.told.drawings = drawings_of(&slots, &npcs, &events);
    }
    // Not the ones made for objects of several events, which have no sheet.
    let mut characters: Vec<Key> = (animated.iter())
        .filter(|k| !joined.drawn.contains_key(k))
        .cloned()
        .collect();
    for s in &slots {
        let key = (s.charset.clone(), s.index);
        if !characters.contains(&key) {
            characters.push(key);
        }
    }
    for key in &tiled_looks {
        if !characters.contains(key) {
            characters.push(key.clone());
        }
    }
    let mut seen_names = HashSet::new();
    for (charset, _) in &characters {
        if !seen_names.insert(charset.clone()) {
            continue;
        }
        if drawer_missing(&sheets, charset) {
            done.notes.push(Note {
                kind: Kind::Stop,
                text: format!("can't find CharSet {}", quoted(charset)),
                stop: true,
                ..Default::default()
            });
            return Ok(done);
        }
    }

    // The rows of blocks the pictures go in when they go first: see
    // `MapRequest::pictures_first`.
    let kept = match &request.picture {
        Some(p) if request.pictures_first => p.image.tiles.div_ceil(BLOCK_ROW),
        _ => 0,
    };
    let bank = match build_characters(&sheets, &characters, &slots, &split, kept) {
        Ok(b) => b,
        Err(b) => {
            done.notes.push(Note {
                kind: Kind::Stop,
                text: b.0,
                stop: true,
                ..Default::default()
            });
            return Ok(done);
        }
    };
    if bank.palettes.len() > palette_cap {
        done.notes.push(Note {
            kind: Kind::Stop,
            text: format!(
                "the map uses {} characters in {} palettes and there are {palette_cap} sprite ones",
                characters.len(),
                bank.palettes.len()
            ),
            stop: true,
            ..Default::default()
        });
        return Ok(done);
    }
    let mut banks = Vec::with_capacity(animated.len());
    for key in &animated {
        if let Some(drawn) = joined.drawn.get(key) {
            banks.push((key.clone(), joined_poses(&sheets, drawn, &split, key)?));
        } else {
            let one = pose_bank(&sheets, std::slice::from_ref(key), &bank.colors);
            banks.extend(one.map_err(|b| Bad::new(b.0))?);
        }
    }
    // Each look's four quarters, with its palette's indices, and which of
    // them draw something.
    let mut look_tiles = Vec::with_capacity(tiled_looks.len());
    let mut look_masks = Vec::with_capacity(tiled_looks.len());
    for key in &tiled_looks {
        let (lookup, mapping) = &bank.colors[key];
        let pose = sheet(&sheets, &key.0)
            .and_then(|image| pose_tiles(image, key.1, 0, lookup, mapping))
            .map_err(|b| Bad::new(b.0))?;
        let (tiles, mask) = crate::tiled::quarters(&pose);
        look_tiles.push(tiles);
        look_masks.push(mask);
    }
    let shows = cartridge_poses(&animated, &poses, &turned, &shared_poses);
    let animated_index: HashMap<Key, usize> = animated
        .iter()
        .enumerate()
        .map(|(k, p)| (p.clone(), k))
        .collect();
    let animated_palettes: Vec<usize> = animated
        .iter()
        .map(|k| split.palette_of.get(k).unwrap_or(0))
        .collect();
    let route_gfx: Vec<(usize, usize)> = request
        .route_graphics
        .iter()
        .zip(&visible)
        .map(|(pair, shows)| {
            if *shows {
                (
                    animated_index[pair],
                    split.palette_of.get(pair).unwrap_or(0),
                )
            } else {
                (0xFF, 0)
            }
        })
        .collect();

    // The palettes a flash can reach, which no picture lends: only read
    // when the pictures may lend one.
    let lend_closed = if request.picture.as_ref().is_some_and(PictureAsked::lends) {
        flashed_palettes(
            &events,
            &game.common_commands()?,
            &request.test_commands,
            &npcs,
            &request.route_graphics,
            &bank.palette_of,
            bank.palettes.len(),
        )
    } else {
        BTreeSet::new()
    };
    let mut place = bank.place;
    let mut bank_tiles = bank.tiles;
    // The rows kept are the bank's even with no character past the first
    // row: what goes after the slots goes after them.
    if kept > 0 && bank_tiles.len() < (1 + kept) * BLOCK_ROW * 32 {
        bank_tiles.resize((1 + kept) * BLOCK_ROW * 32, 0);
    }
    // The cache's slots go blank after the fixed ones, as many as fit: see
    // `cache_slots`.
    let mut cache = None;
    if let Some(asked) = &cache_asked {
        let fixed = place.len();
        let converted = &done.layers.converted;
        let (background, above) = (
            converted.background.tiles.len() / 64,
            converted.above.tiles.len() / 32,
        );
        let with = |slots: usize| -> Option<usize> {
            let mut tiles = bank_tiles.clone();
            grow_blocks(&mut tiles, fixed + slots, kept);
            extras(
                id,
                request,
                glyphs.as_ref(),
                &timer,
                tiles,
                bank.palettes.clone(),
                &split.leader_owned,
                &lend_closed,
                extras_cap,
                timer_cap,
                mixing,
                &look_tiles,
                high,
            )
            .ok()
            .map(|e| e.tiles.len() / 32)
        };
        let fit = |slots: usize, past: usize| -> bool {
            with(slots).is_some_and(|tiles| {
                fits_in(
                    background,
                    above,
                    tiles + past,
                    &layouts_for(converted, request),
                )
            })
        };
        let most = asked
            .wanted
            .min(BLOCKS.saturating_sub(fixed + 4 * kept))
            .min(CACHE_MAX);
        let whole = (1..=most).rev().find(|&n| fit(n, 0));
        // Fewer, to leave the project's `hud` its tiles, if nobody waits for
        // it who did not.
        let fewer = request.hud_kept.zip(whole).and_then(|(kept, whole)| {
            (asked.peak.min(whole)..=whole)
                .rev()
                .find(|&n| n > 0 && fit(n, kept.tiles))
        });
        if asked.wanted == 0 {
            let why = "no event takes a slot";
            done.told
                .said
                .insert(Strategy::Cache, Answer::not_here(why));
        } else if whole.is_none() {
            done.told.one_slot = with(1);
        }
        if let Some(slots) = fewer.or(whole) {
            grow_blocks(&mut bank_tiles, fixed + slots, kept);
            place.extend((0..slots).map(|k| (Slot::Cache(k), slot_block(fixed + k, kept), 0)));
            done.notes.push(note(format!(
                "  map {id}: {} events take a slot of a cache of {slots} when they come into view, \
                 {} still poses among them; by where they start, up to {} are on screen at once",
                asked.events.len(),
                asked.stills.len(),
                asked.peak
            )));
            if asked.peak > slots {
                done.notes.push(lost(WAITS_FOR_A_SLOT, vec![], format!(
                    "  map {id}: WARNING, by where they start up to {} events are on screen at once and \
                     the cache has {slots} slots: the furthest from the hero wait for one",
                    asked.peak
                )));
            }
            cache = Some(slots);
            done.waits.slots = Some(slots);
        }
    }
    let Extras {
        tiles,
        palettes,
        timer_at,
        timer_drawn,
        rain,
        sand,
        image,
        image_tiles,
        image_narrow,
        picture_lent,
        picture_fewer,
        animation,
        tiled_at,
        notes: extra_notes,
    } = match extras(
        id,
        request,
        glyphs.as_ref(),
        &timer,
        bank_tiles,
        bank.palettes,
        &split.leader_owned,
        &lend_closed,
        extras_cap,
        timer_cap,
        mixing,
        &look_tiles,
        high,
    ) {
        Ok(e) => e,
        Err(stop) => {
            done.notes.push(stop);
            return Ok(done);
        }
    };
    done.notes.extend(extra_notes);
    // The baked events' rows start hidden: their tile is already in the
    // map. The row is still whole for its logic.
    for npc in npcs.iter_mut() {
        if baked.contains_key(&npc.event) {
            npc.visible = false;
        }
    }
    // Each leader candidate's palette, pose bank and colours, in the order
    // its poses were packed with.
    let mut actor_rows = Vec::new();
    for (actor, key) in request.leaders.iter().zip(&leaders) {
        if !with_graphic.contains(actor) {
            actor_rows.push((*actor, 0, None, Vec::new()));
            continue;
        }
        let image = crate::sprites::character::sheet(&sheets, &key.0).map_err(|b| Bad::new(b.0))?;
        let palette = bank.palette_of.get(key).unwrap_or(0);
        // One that shares a palette of the map brings that palette's colours,
        // as they end: the console uploads the leader's into its row, and
        // its own would repaint whoever shares it —see `shared_leaders`—;
        // and two leaders whose colours fit in one palette, the two's, which
        // is what their poses were packed with.
        let own = if split.own.contains(key) {
            character_palette(image, key.1, None, None)
                .map_err(|b| Bad::new(b.0))?
                .0
        } else {
            palettes[palette].clone()
        };
        actor_rows.push((
            *actor,
            palette,
            Some(animated_index[key]),
            own.iter()
                .map(|&[r, g, b]| voodoo::cgram_word((r, g, b)))
                .collect(),
        ));
    }
    let turn_block = place
        .iter()
        .find(|(s, ..)| *s == Slot::Turn)
        .map(|(_, b, _)| *b);
    let shared = plan.as_ref().map(|plan| SharedObjects {
        events: plan
            .of
            .iter()
            .map(|(event, (slot, pose))| {
                let key = (pose.0.clone(), pose.1);
                (
                    *event,
                    *slot,
                    shared_poses.iter().position(|p| p == pose).unwrap(),
                    bank.palette_of.get(&key).unwrap_or(0),
                )
            })
            .collect(),
        poses: shared_poses
            .iter()
            .map(|p| (animated_index[&(p.0.clone(), p.1)], p.2))
            .collect(),
        slots: (0..plan.slots.len())
            .map(|s| {
                place
                    .iter()
                    .find(|(slot, ..)| *slot == Slot::Shared(s))
                    .map(|(_, b, _)| *b)
                    .unwrap()
            })
            .collect(),
    });
    let cache = match (cache, &cache_asked) {
        (Some(_), Some(asked)) => {
            let palette = |charset: &str, index: i32| {
                bank.palette_of
                    .get(&(charset.to_string(), index))
                    .unwrap_or(0)
            };
            Some(CacheObjects {
                events: asked
                    .events
                    .iter()
                    .map(|&(event, start)| {
                        let npc = npcs
                            .iter()
                            .find(|n| n.event == event)
                            .expect("the cache's events are drawn");
                        (event, start, palette(&npc.charset, npc.index))
                    })
                    .collect(),
                stills: asked
                    .stills
                    .iter()
                    .map(|g| {
                        (
                            g.clone(),
                            animated_index[&(g.0.clone(), g.1)],
                            palette(&g.0, g.1),
                        )
                    })
                    .collect(),
                slots: place
                    .iter()
                    .filter(|(s, ..)| matches!(s, Slot::Cache(_)))
                    .map(|(_, b, _)| *b)
                    .collect(),
                peak: asked.peak,
                joined: asked.joined.clone(),
            })
        }
        _ => None,
    };
    done.baked = baked;
    done.npcs = npcs;
    // On the palettes as they end: the rain may still have grown the
    // timer's, and a colour's first entry is where the glyphs have it.
    let timer_mask = timer_at.map_or(0, |(_, palette)| {
        timer_mask(&timer_drawn, &palettes[palette])
    });
    // A graphic in a leaders' palette brings the colours its pose bank was
    // drawn with: the console uploads them there when the hero takes it, as
    // it does with a leader's. Its own, for one that shares the slot like a
    // leader; the palette's, for one that went into it whole.
    let mut route_gfx_colored = Vec::with_capacity(route_gfx.len());
    for (pair, (k, palette)) in request.route_graphics.iter().zip(route_gfx) {
        let mut words = Vec::new();
        if k != 0xFF && split.leader_owned.contains(&palette) && !split.lent.contains(pair) {
            let image =
                crate::sprites::character::sheet(&sheets, &pair.0).map_err(|b| Bad::new(b.0))?;
            let (own, _, _) =
                character_palette(image, pair.1, None, None).map_err(|b| Bad::new(b.0))?;
            words = split
                .entries(pair, &own)
                .iter()
                .map(|&[r, g, b]| voodoo::cgram_word((r, g, b)))
                .collect();
        }
        route_gfx_colored.push((k, palette, words));
    }
    let route_gfx = route_gfx_colored;
    let tiled = (!tiled.is_empty()).then(|| {
        let looks: Vec<(Key, usize, usize, u8)> = tiled_looks
            .iter()
            .zip(&tiled_at)
            .zip(&look_masks)
            .map(|((key, &at), &mask)| (key.clone(), at, split.palette_of.get(key).unwrap_or(0), mask))
            .collect();
        done.notes.push(note(format!(
            "  map {id}: {} events drawn with a tile go as 8x8 objects and take no slot, {} tiles of \
             theirs from sprite tile {}",
            tiled.len(),
            looks.len(),
            tiled_at.first().copied().unwrap_or(0)
        )));
        answer::Tiled {
            looks,
            events: tiled.clone(),
        }
    });
    done.told.pictures = if image.0 != 0 { image_tiles } else { 0 };
    done.told.animation = animation.map_or(0, |_| crate::sprites::extras::ANIMATION_TILES);
    done.objects = Some(Objects {
        tiles,
        palettes,
        place,
        actors: actor_rows,
        timer: timer_at,
        timer_mask,
        animated,
        animated_palettes,
        banks,
        shows,
        route_gfx,
        rain,
        sand,
        turn_block,
        image,
        image_tiles,
        image_narrow,
        picture_lent,
        picture_fewer,
        animation,
        hud: None,
        characters: characters.len(),
        shared,
        cache,
        mixed: mixing,
        tiled,
    });
    Ok(done)
}

/// The note of a join of two palettes, `why` its start.
fn joined_note(id: i32, joined: &Joined, why: &str) -> Note {
    let names = |keys: &[Key]| {
        keys.iter()
            .map(|k| format!("{}:{}", k.0, k.1))
            .collect::<Vec<_>>()
            .join(", ")
    };
    lost(
        "palette-shared",
        vec![],
        format!(
            "  map {id}: {why}: {} with {}, {} colour(s) lost, {} of their {} shown pixels \
             ({:.2}%) drawn in another colour",
            names(&joined.kept),
            names(&joined.joined),
            joined.colors_lost,
            joined.moved,
            joined.total,
            100.0 * joined.moved as f64 / joined.total.max(1) as f64
        ),
    )
}

/// What goes at the end of the bank, after the slots: the timer's digits,
/// the raindrops, the pictures and the battle animation's box, and what the
/// conversion says of them.
struct Extras {
    tiles: Vec<u8>,
    palettes: Vec<Vec<Color>>,
    timer_at: Option<(usize, usize)>,
    /// The colours its digits were painted with, which its palette has.
    timer_drawn: Vec<Color>,
    rain: (usize, usize),
    sand: Option<(usize, usize, usize)>,
    image: (usize, usize),
    /// How many tiles the pictures reserve from there.
    image_tiles: usize,
    image_narrow: bool,
    /// The characters' palette some of the pictures' went into, which of
    /// them, and the entries they took: see `lend_pictures`.
    picture_lent: Option<(usize, Vec<bool>, u16)>,
    /// Which of [`PictureAsked::fewer`] went in, if one did.
    picture_fewer: Option<usize>,
    animation: Option<(usize, usize, usize, usize)>,
    /// The first tile of each look of the events drawn with a tile.
    tiled_at: Vec<usize>,
    notes: Vec<Note>,
}

/// How a map's pictures go in: the way of [`PictureAsked::fewer`] or as they
/// asked, how many whole palettes of their own they take, and, if the rest
/// went in a character's, that and the map's palettes with their colours.
struct PictureWay<'a> {
    asked: &'a PictureAsked,
    fewer: Option<usize>,
    own: usize,
    lent: Option<Lent>,
    palettes: Vec<Vec<Color>>,
}

/// How many palettes the pictures `asked` leave for what is drawn beside them
/// and would not be: a picture with other colours is nearer to RM2k's than
/// something else missing.
///
/// * **The inn's gold window**, one: the characters already made room for
///   both, for the pictures at their fewest.
/// * **A set of the common events' small pictures**, the ones it needs at the
///   least and the message arrow's, which goes before them: see `common_room`
///   in rm2k-snes-mapdata. Of the sets with tiles left past the bank and
///   palettes left with the pictures at their fewest, the one that needs the
///   most. None beside the battle animation's box, which goes right under the
///   pictures and leaves them nothing.
fn palettes_kept(
    request: &MapRequest,
    asked: &PictureAsked,
    characters: usize,
    tiles: usize,
) -> usize {
    let gold = usize::from(request.gold_window);
    if request.battle_animation {
        return gold;
    }
    let bank = request.layouts.iter().map(|l| l.1).max().unwrap_or(0);
    let row = |n: usize| n.div_ceil(BLOCK_ROW) * BLOCK_ROW;
    let room = bank.saturating_sub(row(row(tiles) + asked.image.tiles));
    request
        .common_sets
        .iter()
        .filter(|(tiles, _)| *tiles <= room)
        .map(|(_, palettes)| palettes + 1)
        .filter(|kept| characters + asked.fewest() + kept <= OBJ_PALETTES)
        .chain([gold])
        .max()
        .unwrap_or(0)
}

/// How the pictures `asked` go in with the characters' `palettes` and, if
/// there is one, the battle animation's box: **the first way that fits, and
/// they go from what loses nothing on**. As they asked; with some of their
/// palettes in the entries a character's leaves free —[`lend_pictures`], which
/// keeps every colour—; in fewer palettes, the most the map leaves, their
/// colours chosen for those; and in fewer and lending. `None` if not even so.
///
/// Before that, the first way that leaves whole the `kept` palettes that
/// something else would lose to them: see [`palettes_kept`].
fn picture_way<'a>(
    asked: &'a PictureAsked,
    palettes: &[Vec<Color>],
    closed: &BTreeSet<usize>,
    box_palette: usize,
    kept: usize,
) -> Option<PictureWay<'a>> {
    let ways: Vec<(Option<usize>, &PictureAsked)> = std::iter::once((None, asked))
        .chain(asked.fewer.iter().enumerate().map(|(k, w)| (Some(k), w)))
        .collect();
    let whole = |&(fewer, asked): &(Option<usize>, &'a PictureAsked), left: usize| {
        // A map's shadows alone take no palette and no tile: see `deal_high`.
        (asked.palettes <= left || asked.palettes == 0).then(|| PictureWay {
            asked,
            fewer,
            own: asked.palettes,
            lent: None,
            palettes: palettes.to_vec(),
        })
    };
    let lending = |&(fewer, asked): &(Option<usize>, &'a PictureAsked), left: usize| {
        let needed = asked.palettes.saturating_sub(left);
        let mut grown = palettes.to_vec();
        let lent = lend_pictures(
            asked.lend.as_ref()?,
            &asked.image,
            &mut grown,
            closed,
            needed,
        )?;
        Some(PictureWay {
            asked,
            fewer,
            own: asked.palettes - needed,
            lent: Some(lent),
            palettes: grown,
        })
    };
    let (first, fewer) = ways.split_first()?;
    let Some(left) = OBJ_PALETTES.checked_sub(palettes.len() + box_palette) else {
        // Not even the box has one: only what takes none goes in.
        return whole(first, 0);
    };
    [left.checked_sub(kept), Some(left)]
        .into_iter()
        .flatten()
        .find_map(|left| {
            whole(first, left)
                .or_else(|| lending(first, left))
                .or_else(|| fewer.iter().find_map(|w| whole(w, left)))
                .or_else(|| fewer.iter().find_map(|w| lending(w, left)))
        })
}

/// `FlashSprite` and `ShowBattleAnimation`, liblcf's codes: the first
/// flashes its first parameter, the second its second —the flash is a tint
/// of the target's palette, `flash_start` in the runtime—.
const FLASH_SPRITE: i32 = 11320;
const SHOW_BATTLE_ANIMATION: i32 = 11210;

/// The characters' palettes a `FlashSprite` or a battle animation can
/// flash, out of `count`, which no picture lends —see `lend_pictures`—: the
/// palettes of every graphic a flashed event can show, and of every graphic
/// a route gives if some event is flashed, since a route can give one to
/// it. Read from the raw commands of the map's pages, its test pages' and
/// the common events', as the baking reads them. "This event" in a common
/// event or a test page can be anyone, and then it is all of them. The
/// hero's is a leader's, which no picture lends anyway.
fn flashed_palettes(
    events: &[Event],
    common: &[(i32, Vec<i32>)],
    tests: &[(i32, Vec<i32>)],
    npcs: &[Npc],
    route_graphics: &[Key],
    palette_of: &crate::sprites::split::PaletteOf,
    count: usize,
) -> BTreeSet<usize> {
    let target = |code: i32, params: &[i32]| match code {
        FLASH_SPRITE => params.first().copied(),
        SHOW_BATTLE_ANIMATION => params.get(1).copied(),
        _ => None,
    };
    let event_of =
        |who: i32| crate::events::route_target(events, who).and_then(|t| t.checked_sub(1));
    let mut flashed = BTreeSet::new();
    for (k, event) in events.iter().enumerate() {
        for page in &event.pages {
            for (code, params) in &page.commands {
                match target(*code, params) {
                    Some(THIS_EVENT) => {
                        flashed.insert(k);
                    }
                    Some(who) => flashed.extend(event_of(who)),
                    None => {}
                }
            }
        }
    }
    for (code, params) in common.iter().chain(tests) {
        match target(*code, params) {
            Some(THIS_EVENT) => return (0..count).collect(),
            Some(who) => flashed.extend(event_of(who)),
            None => {}
        }
    }
    let mut out = BTreeSet::new();
    for npc in npcs.iter().filter(|n| flashed.contains(&n.event)) {
        out.extend(npc.keys().iter().filter_map(|k| palette_of.get(k)));
    }
    if !flashed.is_empty() {
        out.extend(route_graphics.iter().filter_map(|k| palette_of.get(k)));
    }
    out
}

/// The extras after `tiles`. The timer's digits not fitting stops the
/// conversion: that is the error. Since 2026-10-14 they only do not fit
/// when every palette is a leader's: otherwise they are lent one.
fn extras(
    id: i32,
    request: &MapRequest,
    glyphs: Option<&rm2k_render::Picture>,
    timer_looks: &[TimerLook],
    mut tiles: Vec<u8>,
    mut palettes: Vec<Vec<Color>>,
    leader_owned: &BTreeSet<usize>,
    lend_closed: &BTreeSet<usize>,
    palette_cap: usize,
    timer_cap: usize,
    mixing: bool,
    looks: &[[Vec<u8>; 4]],
    high: bool,
) -> std::result::Result<Extras, Note> {
    // The palettes from here on are the extras' alone: no character is
    // drawn with one, and the battle animations may share it.
    let own_from = palettes.len();
    // The bank's length before them: where the looks find the blocks'
    // spare columns, last of all.
    let blocks = tiles.len() / 32;
    let mut notes = Vec::new();
    // On a map the colour math mixes, the timer, the rain and the sand stay
    // out of 4 to 7, which are mixed while it is on, and open no palette,
    // which would be the next of 4 to 7: they are lent one of 0 to 3 if
    // none has room. See `fit_mixed`.
    let mut avoid = leader_owned.clone();
    let mut small_cap = palette_cap;
    // And on a shadow's map, whose characters are in 4 to 7 (`deal_high`),
    // the same: what is left is 0 to 3.
    let mut timer_cap = timer_cap;
    if mixing || high {
        avoid.extend(MIXED_FIRST..palettes.len());
        small_cap = palettes.len();
        timer_cap = palettes.len();
    }
    let leader_owned = &avoid;
    let mut timer_at = None;
    let mut timer_drawn = Vec::new();
    if let Some(glyphs) = glyphs {
        match timer_digits(
            glyphs,
            timer_looks,
            &mut tiles,
            &mut palettes,
            leader_owned,
            timer_cap,
            request.rain,
        ) {
            Ok(digits) => {
                let palette = digits.palette;
                timer_drawn = look_colors(&digits.look);
                let changed: Vec<String> = (digits.look.iter())
                    .filter(|(c, drawn)| c != drawn)
                    .map(|(c, drawn)| format!("{c:?} as {drawn:?}"))
                    .collect();
                if !changed.is_empty() {
                    let (loss, how) = if digits.lent {
                        (
                            "timer-colors-lent",
                            format!("is lent {palette}, drawn with its nearest colors"),
                        )
                    } else {
                        (
                            TIMER_FEWER,
                            format!("is drawn in {} colors in {palette}", timer_drawn.len()),
                        )
                    };
                    notes.push(lost(
                        loss,
                        vec![],
                        format!(
                            "  map {id}: WARNING, the timer has no palette with room and {how}: {}",
                            changed.join(", ")
                        ),
                    ));
                }
                timer_at = Some((digits.base, palette));
            }
            Err(b) => {
                return Err(Note {
                    kind: Kind::Stop,
                    text: b.0,
                    stop: true,
                    ..Default::default()
                })
            }
        }
    }
    let mut rain = (0, 0);
    if request.rain {
        match rain_drops(&mut tiles, &mut palettes, leader_owned, timer_at, small_cap) {
            Some(at) => {
                let palette = &palettes[at.1];
                let drawn: Vec<String> = RAIN_COLORS
                    .iter()
                    .filter(|c| !palette.contains(c))
                    .map(|c| format!("{c:?} as {:?}", nearest(palette, *c)))
                    .collect();
                if !drawn.is_empty() {
                    let mut note = lost("rain-colors-lent", vec![], format!(
                        "  map {id}: WARNING, the raindrops have no palette with room and are lent {}, \
                         drawn with its nearest colors: {}",
                        at.1,
                        drawn.join(", ")
                    ));
                    note.distance = RAIN_COLORS
                        .iter()
                        .map(|c| lab_distance(nearest(palette, *c), *c))
                        .max()
                        .unwrap_or(0);
                    notes.push(note);
                }
                rain = at;
            }
            None => notes.push(lost("rain-not-drawn", vec![], format!(
                "  map {id}: WARNING, the raindrops have no palette but the leaders' and the timer's, \
                 and it doesn't rain here"
            ))),
        }
    }
    // The sandstorm's grains, in the two rows of the strip before them if
    // they leave room, and with a palette that does not take one the
    // pictures or the battle animation's box will want.
    let mut sand = request.sand.map(|_| (0, 0, 0));
    let mut own_strip = None;
    if request.sand == Some(true) {
        let after = if rain.0 != 0 {
            Some((rain.0, RAIN_TILES))
        } else {
            timer_at.filter(|t| t.0 != 0).map(|t| (t.0, TIMER_GLYPHS))
        };
        let above = request.picture.as_ref().map_or(0, PictureAsked::fewest)
            + usize::from(request.battle_animation)
            + request.hud_kept.map_or(0, |k| k.palettes);
        let cap = small_cap.min(OBJ_PALETTES.saturating_sub(above));
        match sand_grains(&mut tiles, &mut palettes, leader_owned, after, cap) {
            Some(at) => {
                if after.is_none_or(|(b, w)| at.0 != b + w) {
                    own_strip = Some(at.0);
                }
                sand = Some(at);
            }
            None => notes.push(lost(
                "sand-grains-not-drawn",
                vec![],
                format!(
                    "  map {id}: WARNING, the sandstorm's grains have no palette with four free \
                     entries but the leaders', and only its overlay is drawn here"
                ),
            )),
        }
    }
    // The pictures, with the palettes they share from the top. They yield to the
    // battle animation's box, which was there first: a map whose palettes
    // leave room for one of the two keeps the animation, and its pictures
    // are not drawn —the caller sees `image` at zero and compiles none—.
    let mut image = (0, 0);
    let mut image_tiles = 0;
    let mut image_narrow = false;
    let mut picture_lent = None;
    let mut picture_fewer = None;
    // What the characters leave to the pictures and to the box, but for what
    // is kept for the common events' the project names.
    let hud_palettes = request.hud_kept.map_or(0, |k| k.palettes);
    if let Some(whole) = &request.picture {
        let previous = if let Some(base) = own_strip {
            base
        } else if rain.0 != 0 {
            rain.0
        } else {
            timer_at.map_or(0, |t| t.0)
        };
        let box_palette = usize::from(request.battle_animation);
        let way = picture_way(
            whole,
            &palettes,
            &lend_closed.union(leader_owned).copied().collect(),
            box_palette + hud_palettes,
            palettes_kept(request, whole, palettes.len(), tiles.len() / 32),
        );
        let mut trial = tiles.clone();
        let placed = way.and_then(|w| {
            let at = picture_of_image(
                w.lent.as_ref().map_or(&w.asked.image, |l| &l.image),
                &mut trial,
                &palettes,
                previous,
                w.own,
                request.pictures_first,
            )?;
            Some((w, at))
        });
        match placed {
            Some((way, at)) => {
                let asked = way.asked;
                image = (at.0, at.1);
                image_tiles = asked.image.tiles;
                image_narrow = at.2;
                picture_fewer = way.fewer;
                tiles = trial;
                let lent_note = match &way.lent {
                    Some(l) => format!(
                        ", and {} in the free entries of the characters' palette {}, \
                         {} colour(s) the screen's tint leaves alone",
                        asked.palettes - way.own,
                        l.palette,
                        l.mask.count_ones()
                    ),
                    None => String::new(),
                };
                notes.push(note(format!(
                    "  map {id}: the pictures {}, {} objects in {} tiles from {}{}, {} palette(s) from the top{lent_note}",
                    quoted(&asked.name),
                    asked.objects,
                    asked.image.tiles,
                    at.0,
                    if at.2 {
                        " beside the blocks"
                    } else if request.pictures_first {
                        ", first in the bank, before the characters past its first row"
                    } else {
                        ""
                    },
                    at.1
                )));
                if way.fewer.is_some() {
                    notes.push(lost(
                        PICTURES_TOGETHER,
                        vec![],
                        format!(
                            "  map {id}: the pictures {} share {} sprite palette(s), their colours \
                             chosen together: apart they take {}",
                            quoted(&asked.name),
                            asked.palettes,
                            whole.palettes
                        ),
                    ));
                }
                if let Some(l) = way.lent {
                    palettes = way.palettes;
                    picture_lent = Some((l.palette, l.which, l.mask));
                }
            }
            None => notes.push(lost(
                "pictures-not-drawn",
                vec![],
                format!(
                "  map {id}: WARNING, the pictures {} aren't drawn here: the map uses {} sprite \
                 palettes{} and they need {} more",
                quoted(&whole.name),
                palettes.len(),
                if box_palette != 0 { " and the battle animation's box one" } else { "" },
                whole.fewest()
            ),
            )),
        }
    }
    let mut animation = None;
    if request.battle_animation {
        let mut trial = tiles.clone();
        match map_animation(&mut trial, &palettes, image.1 + hud_palettes, high, own_from) {
            None => notes.push(lost("battle-animations-not-drawn", vec![], format!(
                "  map {id}: WARNING, battle animations aren't drawn here: the characters use the \
                 {OBJ_PALETTES} sprite palettes, and the animations need one of their own or one no \
                 character is drawn with"
            ))),
            Some((base, pal, colors)) => {
                if colors < OBJ_COLORS {
                    notes.push(note(format!(
                        "  map {id}: the battle animations share sprite palette {pal} with the \
                         timer's digits, the drops or the grains, which no character is drawn \
                         with: its last {colors} entries are theirs"
                    )));
                }
                animation = Some((trial.len() / 32, base, pal, colors));
                tiles = trial;
            }
        }
    }
    // The looks of the events drawn with a tile, last: see
    // [`crate::tiled`].
    // Beside the blocks and the strips first, where nothing else went: see
    // `spare_squares`. Pictures that go narrow take those columns.
    let mut strips = Vec::new();
    if let Some((at, _)) = timer_at.filter(|t| t.0 != 0) {
        strips.push((at, TIMER_GLYPHS));
    }
    if rain.0 != 0 {
        strips.push((rain.0, RAIN_TILES));
    }
    if let Some((at, ..)) = sand.filter(|s| s.0 != 0) {
        strips.push((at, 2));
    }
    let (spare, columns) = if image_narrow {
        (Vec::new(), Vec::new())
    } else {
        (spare_squares(blocks, &strips), spare_columns(&strips))
    };
    let tiled_at = tile_looks(&mut tiles, looks, &spare, &columns);
    Ok(Extras {
        tiles,
        palettes,
        timer_at,
        timer_drawn,
        rain,
        sand,
        image,
        image_tiles,
        image_narrow,
        picture_lent,
        picture_fewer,
        animation,
        tiled_at,
        notes,
    })
}

/// `tiles` long enough to hold `blocks` blocks of 32x32, the new ones
/// blank, past the `kept` rows of the pictures: see [`slot_block`].
fn grow_blocks(tiles: &mut Vec<u8>, blocks: usize, kept: usize) {
    if blocks == 0 {
        return;
    }
    let needed = (block_tile(slot_block(blocks - 1, kept)) + 3 * OBJ_ROW + 4) * 32;
    if tiles.len() < needed {
        tiles.resize(needed, 0);
    }
}

/// Which of its twelve poses the cartridge carries of each character of the
/// pose table, in its order: what [`map_poses`] says it can show, the
/// facings a cache's turners can turn to —`turned`— and the poses the
/// shared slots name. A character nobody accounts for keeps all twelve.
///
/// mapdata joins them over the maps, emits only those and points the rest
/// of the twelve pointers at one it emitted: see `poses` there, which also
/// checks that every pose a row can ask for is among them.
fn cartridge_poses(
    animated: &[Key],
    poses: &BTreeMap<Key, BTreeSet<i32>>,
    turned: &BTreeMap<Key, BTreeSet<i32>>,
    shared: &[Graphic],
) -> Vec<BTreeSet<i32>> {
    animated
        .iter()
        .map(|key| {
            let Some(own) = poses.get(key) else {
                return all_poses();
            };
            let mut out = own.clone();
            out.extend(turned.get(key).into_iter().flatten());
            out.extend(
                shared
                    .iter()
                    .filter(|g| (&g.0, g.1) == (&key.0, key.1))
                    .map(|g| g.2),
            );
            out
        })
        .collect()
}

/// The poses `npc` can be seen in as `key`, from what each page of its event
/// can show —[`seen_poses`]—: those of the pages that draw it, or of every
/// page if its row draws the same character through them all. The twelve
/// when it is not known, or when no page draws it: a route dressed it.
fn seen_by(
    npc: &Npc,
    key: &Key,
    event: &crate::events::Event,
    by_page: &[Option<BTreeSet<i32>>],
) -> BTreeSet<i32> {
    let draws = |k: usize| {
        !npc.changes
            || npc
                .graphics
                .get(k)
                .is_some_and(|g| g.as_ref().is_some_and(|g| (&g.0, g.1) == (&key.0, key.1)))
    };
    let mut out = BTreeSet::new();
    for (k, poses) in by_page.iter().enumerate().take(event.pages.len()) {
        if !draws(k) {
            continue;
        }
        match poses {
            Some(poses) => out.extend(poses),
            None => return all_poses(),
        }
    }
    if out.is_empty() {
        all_poses()
    } else {
        out
    }
}

fn drawer_missing(sheets: &crate::sprites::character::Sheets, name: &str) -> bool {
    !matches!(sheets.get(name), Some(Some(_)))
}

/// The file the answer is written to.
/// Whether `done` fits some VRAM layout `request` offers: a map that does not
/// has its report, see [`left_out`]. One asked with no layouts is not weighed.
pub fn has_room(done: &Whole, request: &MapRequest) -> bool {
    request.layouts.is_empty() || fits(done, &layouts_for(&done.layers.converted, request))
}

/// The report of map `request.map`, which [`convert`] did not make fit:
/// [`crate::report`]. `error`, why it converted in no way, if it did not.
///
/// What is asked of the map here, beyond what its conversion wrote down, is
/// asked with the rules the conversion asked it with: each event's way into
/// the ground, every reason it has against it, and what a key the project
/// does not have would take.
pub fn left_out(game: &Game, request: &MapRequest, error: Option<&Bad>) -> Result<report::Report> {
    let id = request.map;
    let whole = game.map_untrimmed(id)?;
    let raw = game.map(id)?;
    let chipset = game.chipset(raw.chipset_id)?;
    let flags = passability_table(&chipset.passable_data_lower, &chipset.passable_data_upper);
    let events: Vec<Event> = events(&raw.events, &request.names, request.test_event);
    let mut npcs = collect_npcs(&events, &chipset.chipset_name, &flags);
    follow_steps(&mut npcs, &events, walks_by_itself(&request.pages));
    let lower: Vec<i32> = raw.lower_layer.iter().map(|&t| t as i32).collect();
    let upper: Vec<i32> = raw.upper_layer.iter().map(|&t| t as i32).collect();
    let map = baking::Map {
        width: raw.width as usize,
        lower: &lower,
        upper: &upper,
        flags: &flags,
        chipset: &chipset.chipset_name,
    };
    let mut drawer = Drawer::new(game, &request.dither);
    let (baked, _) = bakeable(&mut drawer, &map, &events, &npcs)?;
    let common = game.common_commands()?;
    let named = named_in(&events, &common, request);
    let wants = decor::Wants {
        named: &named,
        also_walk: &request.also_walk,
        baked: &baked,
        map: &map,
        dropped: false,
        apart: &BTreeSet::new(),
    };
    let switches = game.names("switches");
    let variables = game.names("variables");
    let items = game.names("items");
    let mut could = Vec::new();
    let mut paintable = Vec::new();
    let mut grouped: BTreeMap<(BTreeSet<Obstacle>, String), Vec<i32>> = BTreeMap::new();
    for npc in &npcs {
        let event = &events[npc.event];
        match decor::considered(&mut drawer, npc.event, event, &wants, true)? {
            Ok(_) => paintable.push(event.id),
            Err(obstacles) if obstacles.contains(&Obstacle::Baked) => {}
            Err(obstacles) => {
                let with = if obstacles.contains(&Obstacle::Pages) {
                    let raw = raw.events.iter().find(|e| e.id == event.id);
                    raw.map_or(String::new(), |e| {
                        come_and_go(&e.pages, &switches, &variables, &items)
                    })
                } else {
                    String::new()
                };
                grouped.entry((obstacles, with)).or_default().push(event.id);
            }
        }
    }
    let not_decorative = grouped
        .into_iter()
        .map(|((obstacles, with), events)| {
            let texts = obstacles.iter().map(|o| match o {
                Obstacle::Pages => format!("{}{with}", o.text()),
                _ => o.text().to_string(),
            });
            report::Undecorated {
                why: texts.collect::<Vec<_>>().join(", and "),
                edit: decor::edit(&obstacles),
                events,
                with,
            }
        })
        .collect();
    let loops = raw.scroll_type.to_i32() != 0;
    if !request.posed && !request.swaps_drawing && !loops && game.map_pictures.is_empty() {
        // Not the ones that go into the map already.
        let painted = |n: &&Npc| request.decorative && paintable.contains(&events[n.event].id);
        let taken = npcs.iter().filter(painted).map(|n| n.event);
        let taken = taken.chain(baked.keys().copied()).collect();
        let stills = read_stills(game, request, taken, &[])?;
        let nowhere = BTreeSet::new();
        let (stands, _) = crate::posed::select(
            &mut drawer,
            &events,
            &npcs,
            &stills.wants(request, &nowhere),
        )?;
        if !stands.is_empty() {
            could.push(report::Could {
                strategy: Strategy::Still,
                key: "baked_events",
                events: stands.iter().map(|p| p.id).collect(),
            });
        }
    }
    if !request.decorative && !paintable.is_empty() {
        could.push(report::Could {
            strategy: Strategy::Decorative,
            key: "decorative_events",
            events: paintable,
        });
    }
    if !request.lowers || request.reach.is_none() {
        could.push(report::Could {
            strategy: Strategy::Lowered,
            key: "unreachable_above_below",
            events: Vec::new(),
        });
    }
    let subject = report::Subject {
        map: id,
        stats: report::Stats {
            width: raw.width,
            height: raw.height,
            chipset: chipset.chipset_name.clone(),
            panorama: raw.parallax_flag.then(|| raw.parallax_name.clone()),
            loops,
            open_cell: hero_start(
                &rm2k_rules::passability::map(&flags, &raw.lower_layer, &raw.upper_layer),
                raw.width as usize,
                raw.height as usize,
                &events.iter().map(|e| (e.x, e.y)).collect(),
            ),
            events: whole.events.len(),
            events_left_out_for_ram: whole.events.len() - raw.events.len(),
            project_has_on: project_has_on(request),
            ..report::Stats::default()
        },
        events: whole
            .events
            .iter()
            .map(|e| {
                (
                    e.id,
                    format!("event {:04} {:?} at ({}, {})", e.id, e.name, e.x, e.y),
                )
            })
            .collect(),
        left_out_for_ram: game
            .dropped
            .get(&id)
            .into_iter()
            .flatten()
            .copied()
            .collect(),
        not_decorative,
        could,
    };
    Ok(report::report(
        subject,
        &request.journal,
        error.map(Bad::message),
    ))
}

/// The keys of `[graphics]` that make room, of those `request` has on.
fn project_has_on(request: &MapRequest) -> Vec<String> {
    [
        ("decorative_events", request.decorative),
        ("baked_events", request.posed),
        ("baked_events_over_panoramas", request.posed_over_panoramas),
        ("painted_events", request.painted_events),
        (
            "unreachable_above_below",
            request.lowers && request.reach.is_some(),
        ),
    ]
    .into_iter()
    .filter(|(_, on)| *on)
    .map(|(key, _)| key.to_string())
    .collect()
}

/// What `pages` come and go with, named as the game does: ` with switch 0003
/// "night"`.
fn come_and_go(
    pages: &[ditto::schema::EventPage],
    switches: &BTreeMap<i32, String>,
    variables: &BTreeMap<i32, String>,
    items: &BTreeMap<i32, String>,
) -> String {
    let mut with: BTreeSet<String> = BTreeSet::new();
    let named = |what: &str, id: i32, names: &BTreeMap<i32, String>| {
        let name = names.get(&id).map_or("", String::as_str);
        format!("{what} {id:04} {name:?}")
    };
    for page in pages {
        let (c, f) = (&page.condition, &page.condition.flags);
        if f.switch_a {
            with.insert(named("switch", c.switch_a_id, switches));
        }
        if f.switch_b {
            with.insert(named("switch", c.switch_b_id, switches));
        }
        if f.variable {
            with.insert(named("variable", c.variable_id, variables));
        }
        if f.item {
            with.insert(named("item", c.item_id, items));
        }
        if f.actor {
            with.insert(format!("actor {:04} in the party", c.actor_id));
        }
        if f.timer || f.timer2 {
            with.insert("the timer".to_string());
        }
    }
    if with.is_empty() {
        return String::new();
    }
    format!(
        " with {}",
        with.into_iter().collect::<Vec<_>>().join(" and ")
    )
}

pub const ANSWER_FILE: &str = "map.json";
/// The sprite bank's tiles.
pub const SPRITE_TILES: &str = "sprites.bin";

/// The map as files by name: the layers as `layers` answers them, the
/// sprite bank and each pose bank as binaries, and the rest in `map.json`,
/// an [`answer::Map`].
pub fn files(done: &Whole) -> Result<Files> {
    let layers = &done.layers;
    let mut out = stage_layers::files(
        &layers.converted,
        layers.panorama.as_ref(),
        &layers.passability,
        &layers.blocks,
    )?;
    let mut file = |name: &str, bytes: &[u8]| {
        out.insert(name.to_string(), bytes.to_vec());
    };
    let sprite = done.objects.as_ref().map(|o| {
        file(SPRITE_TILES, &o.tiles);
        let mut banks = Vec::new();
        for (k, (key, data)) in o.banks.iter().enumerate() {
            let name = format!("poses-{k}.bin");
            file(&name, data);
            banks.push((key.0.clone(), key.1, name, o.shows[k].clone()));
        }
        answer::Sprite {
            tiles: SPRITE_TILES.to_string(),
            palettes: o.palettes.clone(),
            place: o.place.iter().map(|(s, b, p)| (s.into(), *b, *p)).collect(),
            actors: o.actors.clone(),
            timer: o.timer,
            timer_mask: o.timer_mask,
            animated: o.animated.clone(),
            animated_palettes: o.animated_palettes.clone(),
            banks,
            route_gfx: o
                .route_gfx
                .iter()
                .map(|(k, p, c)| match c.is_empty() {
                    true => answer::RouteGraphic::Plain(*k, *p),
                    false => answer::RouteGraphic::Uploads(*k, *p, c.clone()),
                })
                .collect(),
            rain: o.rain,
            sand: o.sand,
            turn_block: o.turn_block,
            image: o.image,
            image_narrow: o.image_narrow,
            picture_lent: o.picture_lent.clone().map(|(palette, which, mask)| {
                answer::PictureLent {
                    palette,
                    which,
                    mask,
                }
            }),
            picture_fewer: o.picture_fewer,
            hud: o.hud,
            animation: o
                .animation
                .map(|(count, base, palette, colors)| answer::Animation {
                    count,
                    base,
                    palette,
                    colors,
                }),
            characters: o.characters,
            mixed: o.mixed,
            tiled: o.tiled.clone(),
            shared: o.shared.clone(),
            cache: o.cache.as_ref().map(|c| answer::Cache {
                events: c.events.clone(),
                stills: c
                    .stills
                    .iter()
                    .map(|((cs, i, p), k, pal)| (cs.clone(), *i, *p, *k, *pal))
                    .collect(),
                slots: c.slots.clone(),
                // The still ones routes only turn: the cartridge carries
                // only the facings of their columns, and mapdata checks it.
                turners: done.moves.turners.clone(),
                joined: c.joined.clone(),
            }),
        }
    });
    let row = |npc: &Npc| answer::Row {
        npc: npc.clone(),
        posed: None,
    };
    let answer = answer::Map {
        decorative: done.decorative.clone(),
        masks: done.masks.clone(),
        painted_trimmed: done.painted_trimmed.clone(),
        baked: done.baked.iter().map(|(e, (c, t))| (*e, *c, *t)).collect(),
        notes: done.notes.iter().map(answer_note).collect(),
        npcs: done
            .npcs
            .iter()
            .map(row)
            .chain(
                done.posed
                    .iter()
                    .enumerate()
                    .map(|(k, (n, g, _))| answer::Row {
                        posed: Some((k, *g)),
                        ..row(n)
                    }),
            )
            .collect(),
        posed: done.posed.iter().map(|(_, _, p)| p.clone()).collect(),
        palette_cap: done.palette_cap,
        start: done.start,
        sprite,
        movable: done.moves.movable.clone(),
        animates_still: done.moves.animates_still.clone(),
        animates_with: done.moves.follows.iter().map(|(e, l)| (*e, *l)).collect(),
        substitutions: answer::Substitutions {
            table: done
                .substitutions
                .table
                .iter()
                .map(|((u, o, n), pairs)| (*u, *o, *n, pairs.clone()))
                .collect(),
            missing: done.substitutions.missing.clone(),
        },
        turning: done
            .moves
            .turning
            .iter()
            .map(|(e, keys)| (*e, keys.iter().cloned().collect()))
            .collect(),
        pictures_own: done.own_pictures,
        pictures_tried: done.pictures_tried,
        pictures_title: done.title_pictures,
        pictures_over_map: done.over_map_pictures,
        pictures_in_turns: done.turned_pictures,
        groups: done.groups.clone(),
        suggested: done.suggested.clone(),
    };
    let text = serde_json::to_string(&answer).map_err(|e| Bad::new(e.to_string()))?;
    file(ANSWER_FILE, text.as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_pixel_counts_once_whatever_the_map_animates() {
        // Klennar, Vampires Dawn's map 6: 121 still pixels, three drawings.
        assert_eq!(seen_at_once(121, 1), 121);
        assert_eq!(seen_at_once(3 * 121, 3), 121);
        // Wrong in one drawing of three: a third, rounded up.
        assert_eq!(seen_at_once(4, 3), 2);
        // Weg's river, which the limit is set on: opaque in, blended out.
        assert!(seen_at_once(204, 3) <= GROUND_LOST_MAX);
        assert!(seen_at_once(1557, 3) > GROUND_LOST_MAX);
    }

    /// Pictures that ask for `palettes`, and can do with fewer, down to one.
    fn pictures(palettes: usize) -> PictureAsked {
        let way = |palettes| PictureAsked {
            palettes,
            ..PictureAsked::default()
        };
        PictureAsked {
            fewer: (1..palettes).rev().map(way).collect(),
            ..way(palettes)
        }
    }

    /// The palettes each way that goes in takes, with `characters` of theirs.
    fn taken(asked: &PictureAsked, characters: usize, kept: usize) -> Option<(usize, usize)> {
        let palettes = vec![vec![[1, 1, 1]; 14]; characters];
        picture_way(asked, &palettes, &BTreeSet::new(), 0, kept).map(|w| (w.asked.palettes, w.own))
    }

    #[test]
    fn pictures_take_the_most_palettes_the_map_leaves() {
        assert_eq!(taken(&pictures(3), 5, 0), Some((3, 3)));
        assert_eq!(taken(&pictures(3), 6, 0), Some((2, 2)));
        assert_eq!(taken(&pictures(3), 7, 0), Some((1, 1)));
        assert_eq!(taken(&pictures(3), 8, 0), None);
        // Something else's palette is left whole, while that leaves them one.
        assert_eq!(taken(&pictures(3), 5, 1), Some((2, 2)));
        assert_eq!(taken(&pictures(3), 7, 1), Some((1, 1)));
    }

    /// The palettes left for a set of the common events' pictures: what it
    /// needs and the message arrow's, if it would go up at all.
    #[test]
    fn a_common_set_that_would_go_up_keeps_its_palettes() {
        let request = MapRequest {
            layouts: vec![(0, 512, 0)],
            common_sets: vec![(64, 1), (128, 2), (400, 1)],
            ..MapRequest::default()
        };
        let kept = |characters, tiles| palettes_kept(&request, &pictures(3), characters, tiles);
        assert_eq!(kept(4, 192), 3);
        // Not the one of two: with the arrow and the pictures' one, it is nine.
        assert_eq!(kept(5, 192), 2);
        assert_eq!(kept(6, 192), 0);
        // Nor one without tiles past the bank.
        assert_eq!(kept(4, 448), 2);
        assert_eq!(kept(4, 512), 0);
    }

    /// A palette of one colour goes in the entry a character's leaves free
    /// before the pictures lose any of theirs.
    #[test]
    fn lending_a_palette_goes_before_choosing_the_colours_again() {
        let mut asked = pictures(2);
        asked.lend = Some(crate::request::PictureLend {
            colors: vec![vec![[2, 2, 2]; 15], vec![[3, 3, 3]]],
            lendable: vec![true, true],
            cell_palettes: Vec::new(),
        });
        assert_eq!(taken(&asked, 7, 0), Some((2, 1)));
    }

    fn keys(names: &[(&str, i32)]) -> BTreeSet<Key> {
        names.iter().map(|(n, i)| ((*n).to_string(), *i)).collect()
    }

    #[test]
    fn a_baked_event_still_sends_others_walking() {
        use crate::events::{collect_npcs, Event, Page};
        // ABL's map 17: Dessen (0), who turns toward the hero, and the
        // scene that walks him (1), drawn into the background; and a
        // decoration (2) whose page would send him too.
        let page = |name: &str| Page {
            name: name.into(),
            index: 0,
            pose: 1,
            layer: 1,
            speed: 3,
            animation: 0,
            move_type: 0,
            own_route: false,
            hidden: None,
            translucent: false,
            conditions: Vec::new(),
            commands: Vec::new(),
        };
        let events = [
            Event {
                id: 28,
                x: 0,
                y: 0,
                pages: vec![page("Worker")],
            },
            Event {
                id: 45,
                x: 1,
                y: 0,
                pages: vec![page("")],
            },
            Event {
                id: 46,
                x: 2,
                y: 0,
                pages: vec![page("")],
            },
        ];
        let scanned = |event, trigger, route_targets: Vec<usize>, turns| ScannedPage {
            event,
            page: 0,
            trigger,
            compiles: true,
            route_targets,
            turns,
            ..Default::default()
        };
        let request = [
            scanned(0, 0, vec![], true),
            ScannedPage {
                own_route: true,
                ..scanned(1, 3, vec![0], true)
            },
            scanned(2, 3, vec![0], false),
        ];
        let gone = BTreeSet::from([2]);
        let posed = BTreeSet::from([1]);
        let pages = pages_that_move(&request, &gone, &posed);
        assert_eq!(pages.len(), 2, "the decoration's page goes");
        assert_eq!(pages[1].route_targets, [0], "the baked one's route stays");
        assert!(
            !pages[1].turns && !pages[1].own_route,
            "its own moves do not"
        );
        // Only Dessen is drawn as a character: the scene is in the
        // background.
        let npcs: Vec<_> = collect_npcs(&events, "tiles", &[0; 10200])
            .into_iter()
            .filter(|n| n.event == 0)
            .collect();
        let who = moves(
            &pages,
            &events,
            &npcs,
            "tiles",
            &BTreeSet::new(),
            Animate::ALL,
        );
        assert_eq!(who.movable, [0].into(), "Dessen walks in a slot of his own");
        assert!(
            !who.turning.contains_key(&1),
            "the baked one turns toward nobody"
        );
    }

    // Ib's map 44: one route stands Garry up and sits him down, two graphics
    // of the same sheet, and which of them is lent a palette is his own cost.
    #[test]
    fn what_a_route_dresses_an_event_with_is_its_own_cost() {
        let page = |charset: &str| crate::events::Page {
            name: charset.into(),
            index: 0,
            pose: 7,
            layer: 1,
            speed: 3,
            animation: 0,
            move_type: 0,
            own_route: false,
            hidden: None,
            translucent: false,
            conditions: Vec::new(),
            commands: Vec::new(),
        };
        // 0 is dressed; 1 is a character with a graphic; 2 has one too, and
        // a route changes it.
        let events: Vec<Event> = ["", "Mary", "Rose"]
            .iter()
            .enumerate()
            .map(|(k, charset)| Event {
                id: k as i32 + 1,
                x: 0,
                y: 0,
                pages: vec![page(charset)],
            })
            .collect();
        let key = |n: &str, k: i32| (n.to_string(), k);
        let worn = [key("Garry", 0), key("Garry", 4)];
        let mut npcs = collect_npcs(&events, "tiles", &[0; 10200]);
        npcs.extend(dressed_by_routes(
            &events,
            "tiles",
            &[1, 2].into(),
            &[(0, worn.to_vec())].into(),
        ));
        let request = MapRequest {
            pages: vec![ScannedPage {
                compiles: true,
                route_graphics: vec![(0, 0), (0, 1), (0, 2), (0, 3), (2, 3), (0, 4)],
                ..Default::default()
            }],
            route_graphics: vec![
                key("Garry", 0),
                key("Garry", 4),
                key("Mary", 0),
                key("Rose", 2),
                key("Ib", 0),
            ],
            hero_takes: [key("Ib", 0)].into(),
            ..Default::default()
        };
        // Mary's is another event's, the rose is given to 2 as well, and Ib
        // is the hero's.
        assert_eq!(worn_when_dressed(&npcs, &request), worn.into());
    }

    #[test]
    fn the_cartridge_carries_what_shows_turns_and_takes_turns() {
        let key = |n: &str| (n.to_string(), 0);
        let animated = [key("Switch"), key("Lamp"), key("Hero")];
        // The switch shows its pose and a route turns it in the cache; the
        // lamp takes turns in a shared slot with two poses; nobody accounts
        // for the hero's.
        let poses = BTreeMap::from([
            (key("Switch"), BTreeSet::from([6])),
            (key("Lamp"), BTreeSet::from([1])),
        ]);
        let turned = BTreeMap::from([(key("Switch"), BTreeSet::from([0, 3, 6, 9, 1, 4, 7, 10]))]);
        let shared = [("Lamp".to_string(), 0, 2)];
        let shows = cartridge_poses(&animated, &poses, &turned, &shared);
        assert_eq!(shows[0], BTreeSet::from([0, 1, 3, 4, 6, 7, 9, 10]));
        assert_eq!(shows[1], BTreeSet::from([1, 2]));
        assert_eq!(shows[2], all_poses());
    }

    // The Book of Three's lava tunnels, map 46: with Eilonwy and Gurgi the
    // rope bridge's two tiles take someone else's palette, and Gurgi too.
    #[test]
    fn a_tile_lent_a_palette_does_not_leave_the_dressed_out() {
        let with = keys(&[("@tile:cave4:39", 0), ("@tile:cave4:41", 0), ("Gurgi", 0)]);
        let dressing = keys(&[("Eilonwy", 0), ("Gurgi", 0)]);
        assert!(lent_more(&with, &BTreeSet::new(), &dressing).is_empty());
    }

    #[test]
    fn a_character_lent_a_palette_does() {
        let with = keys(&[("Monster1", 5), ("@tile:cave4:39", 0)]);
        let dressing = keys(&[("Gurgi", 0)]);
        assert_eq!(
            lent_more(&with, &BTreeSet::new(), &dressing),
            ["Monster1:5's palette"]
        );
    }

    #[test]
    fn what_was_lent_without_them_is_not_theirs() {
        let with = keys(&[("Monster1", 5)]);
        assert!(lent_more(&with, &with, &BTreeSet::new()).is_empty());
    }

    /// Somebody else waiting for a slot is not paid with the rows a route
    /// dresses, and is with a picture; an event not drawn is with either.
    #[test]
    fn a_wait_for_a_slot_does_not_leave_out_who_a_route_dresses() {
        let waits = lost(WAITS_FOR_A_SLOT, vec![], String::new());
        let gone = lost("events-not-drawn", vec![97], String::new());
        let with = [waits, gone];
        let more = |unweighed: &[&str]| more_losses(&with, &[], &[78], false, unweighed);
        assert_eq!(more(&[WAITS_FOR_A_SLOT]), ["events-not-drawn (event 97)"]);
        assert_eq!(more(&[]), ["events-not-drawn (event 97)", WAITS_FOR_A_SLOT]);
    }

    /// A `rain-colors-lent` note whose farthest drop is `distance` away.
    fn rain_lent(distance: i64) -> Note {
        Note {
            distance,
            ..lost("rain-colors-lent", vec![], String::new())
        }
    }

    // A Blurred Line's factory, map 83: with Forem the drops are lent a
    // palette, `(6, 6, 7)` drawn `(6, 6, 6)`, and no page makes it rain there.
    #[test]
    fn the_rain_lent_where_it_cannot_rain_weighs_nothing() {
        let factory = lab_distance([6, 6, 7], [6, 6, 6]);
        assert!(factory > 0);
        assert!(losses(&[rain_lent(factory)], &[13], false).is_empty());
        assert!(losses(&[rain_lent(RAIN_SHADE * 4)], &[13], false).is_empty());
    }

    #[test]
    fn where_it_can_rain_it_weighs_its_distance() {
        let factory = lab_distance([6, 6, 7], [6, 6, 6]);
        assert!(factory <= RAIN_SHADE, "a shade off: {factory}");
        assert!(losses(&[rain_lent(factory)], &[13], true).is_empty());
        // A grey drawn as a colour of someone else's palette is not a shade.
        let olive = lab_distance([16, 16, 18], [16, 18, 8]);
        assert!(olive > RAIN_SHADE, "another colour: {olive}");
        assert_eq!(
            losses(&[rain_lent(olive)], &[13], true),
            BTreeSet::from([("rain-colors-lent", None)])
        );
    }

    #[test]
    fn the_other_losses_still_weigh_without_rain() {
        let timer = lost("timer-colors-lent", vec![], String::new());
        let theirs = lost("pose-not-drawn", vec![13], String::new());
        let another = lost("pose-not-drawn", vec![4], String::new());
        assert_eq!(
            losses(&[timer, theirs, another], &[13], false),
            BTreeSet::from([("pose-not-drawn", Some(4)), ("timer-colors-lent", None)])
        );
    }

    /// A common event that places "this event" places who calls it: here 1,
    /// and not the two that call another; and 2 too, where one places it by its
    /// id.
    #[test]
    fn a_common_event_places_only_who_calls_it() {
        let calls = |id: i32, common: i32| still_event(id, &[(12330, vec![0, common, 0])]);
        let events = [calls(1, 5), calls(2, 7), calls(3, 7)];
        let places = |who: i32| vec![(SET_EVENT_LOCATION, vec![who, 0, 5, 1])];
        let commons = crate::pieces::Commons::from([(5, places(THIS_EVENT)), (7, Vec::new())]);
        assert_eq!(placed(&events, &commons), BTreeSet::from([0]));
        let commons = crate::pieces::Commons::from([(5, places(THIS_EVENT)), (8, places(2))]);
        assert_eq!(placed(&events, &commons), BTreeSet::from([0, 1]));
    }

    fn still_event(id: i32, commands: &[(i32, Vec<i32>)]) -> Event {
        Event {
            id,
            x: 0,
            y: 0,
            pages: vec![crate::events::Page {
                name: "Folk".to_string(),
                index: 0,
                pose: 0,
                layer: 0,
                speed: 3,
                animation: 0,
                move_type: 0,
                own_route: false,
                hidden: None,
                translucent: false,
                conditions: Vec::new(),
                commands: commands.to_vec(),
            }],
        }
    }
}
