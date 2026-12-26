//! The decorative events: the ones that are only a drawing, painted into the
//! background and gone as events.
//!
//! An event is decorative if nothing about it is anything but its looks: one
//! page, no commands, no conditions, a CharSet or a ChipSet tile, no way of
//! moving —no move type, no route— and **nobody names it**: no command of
//! the map's pages, of the common events or of a test page moves it, places
//! it, flashes it, asks where it looks, draws an animation on it. What is
//! left is a picture that sits in a cell.
//!
//! Where it is painted is where RM2k draws it, by its layer:
//!
//! * **below the hero, or with him**: into the map's lower layer —every
//!   drawing of the layer's animation— over what is there, in the order
//!   RM2k stacks events (layer, then y, x and id), blended at RM2k's opacity
//!   if the page is translucent. One that animates in place goes with **the
//!   water family**: RM2k walks a character's three columns in the cycle 0,
//!   1, 2, 1, which is the water autotiles' cycle, so drawing `d` of the
//!   family shows column `d`. Their pace is the family's and not the
//!   event's speed;
//! * **above the hero, opaque**: into the layer above, over its tiles —RM2k
//!   draws those events over the ChipSet's tiles that go above the hero—, so
//!   the characters walk under it;
//! * **above the hero, translucent** —a shadow, a beam of light—: a
//!   **shade**, not painted. It goes to a layer of its own, BG3, which the
//!   console's colour math blends over the map at half —see
//!   [`Decoration::shade`] and [`shades`]—; on a map that cannot have that
//!   layer it is not drawn at all. Painted into the map's tiles, its blend
//!   brought colours the tiles had no room for, and what was drawn instead
//!   —the map's own colours, or a dither— looked like broken tiles: taro's,
//!   on 2026-12-07, in `vampires-dawn-lights-and-shadows-over-the-hero`;
//! * **above the hero, translucent, with commands** —a shadow that is also
//!   a door—: a shade the same, and it stays an event with no row,
//!   [`Decoration::pages`].
//!
//! * **above the hero, opaque, on a map whose layer above shares BG1 with
//!   the ground** —flattened or veiled—: into the lower layer, as one below
//!   the hero, and over the layer above's tiles only where they draw, and
//!   kept an object too, a [`Decoration::mask`] behind BG1 that hides
//!   whoever stands under it to the pixel. The map's stage decides it once
//!   it knows the way (`map.rs`).
//!
//! Left as they were: one above the hero that animates, since the layer
//! above has no drawings to animate; and one on the hero's own layer whose
//! pose leaves its cell, which would be drawn behind a hero standing in
//! front of it —the hero would walk over the head of what stands in the
//! cell below him—: only the ones that stay inside their 16x16 are baked. An
//! event on the hero's layer blocks, and that moves to the map's
//! passability: [`Decoration::blocks`]. One drawn with a tile below the
//! hero lends its cell the tile's passage, which the map cannot say, unless
//! the tile goes above the hero or its passage is the cell's own: only
//! those are baked.

use crate::events::{
    tile_name, translucent_name, unbaked, Event, Page, LAYER_BELOW, LAYER_SAME, UPPER_BASE,
};
use crate::fail::Result;
use crate::pieces::LAYER_ABOVE;
use crate::sheets::Drawer;
use crate::sprites::split::DITHER_SUFFIX;
use rm2k_render::{Family, Layers, Picture};
use rm2k_rules::charset::{character_origin, OFFSET_X, OFFSET_Y, POSE_HEIGHT, POSE_WIDTH};
use rm2k_rules::chipset::TILE;
use rm2k_rules::event::TRANSLUCENT_OPACITY;
use rm2k_rules::passability::{cell, ABOVE, ALL};
use std::collections::{BTreeMap, BTreeSet};

/// `ShowBattleAnimation`, `ChangeEventLocation`, `TradeEventLocations`,
/// `FlashSprite`, `MoveEvent` and `ConditionalBranch`, liblcf's codes: the
/// commands that name an event.
const SHOW_BATTLE_ANIMATION: i32 = 11210;
const CHANGE_EVENT_LOCATION: i32 = 10860;
const TRADE_EVENT_LOCATIONS: i32 = 10870;
const FLASH_SPRITE: i32 = 11320;
const MOVE_EVENT: i32 = 11330;
const COND_BRANCH: i32 = 12010;
/// A `ConditionalBranch` of the kind that asks where an event looks.
const BRANCH_EVENT_FACING: i32 = 6;
/// `EraseEvent` and `CallEvent`: one of its own pages that erases it, or
/// calls what may, can hide it.
const ERASE_EVENT: i32 = 12320;
const CALL_EVENT: i32 = 12330;
/// "This event" in a command's event parameter.
const THIS_EVENT: i32 = 10005;

/// The event ids a command names, if it names any.
pub fn names(code: i32, parameters: &[i32]) -> Vec<i32> {
    let at = |i: usize| parameters.get(i).copied();
    match code {
        SHOW_BATTLE_ANIMATION => at(1).into_iter().collect(),
        FLASH_SPRITE | MOVE_EVENT | CHANGE_EVENT_LOCATION => at(0).into_iter().collect(),
        TRADE_EVENT_LOCATIONS => parameters.iter().take(2).copied().collect(),
        COND_BRANCH if at(0) == Some(BRANCH_EVENT_FACING) => at(1).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The ids named by the map's pages, the common events —which a
/// `CallEvent` brings into any map— and the test pages that run here.
pub fn named(
    events: &[Event],
    common: &[(i32, Vec<i32>)],
    tests: &[(i32, Vec<i32>)],
) -> BTreeSet<i32> {
    let own = events
        .iter()
        .flat_map(|e| &e.pages)
        .flat_map(|p| p.commands.iter());
    own.chain(common)
        .chain(tests)
        .flat_map(|(code, parameters)| names(*code, parameters))
        .collect()
}

/// Whether an event is only a drawing that stands in its cell: one page,
/// with no condition, no command and no way of moving, and nobody names
/// it —what [`select`] asks of a decoration before it looks at its layer
/// and its animation, and without the commands it allows a shade—. A
/// window's light that animates above the hero is not a decoration, but it
/// is this, and its palette yields to the characters': see `Ask::yielding`
/// in the split.
pub fn only_a_drawing(event: &Event, named: &BTreeSet<i32>) -> bool {
    let [page] = event.pages.as_slice() else {
        return false;
    };
    page.conditions.is_empty()
        && page.commands.is_empty()
        && page.move_type == 0
        && !page.own_route
        && !named.contains(&event.id)
}

/// Whether an event is a thing on the floor or over the hero that never moves:
/// off his layer on every page that draws it, still, and nobody names it. What
/// its pages do does not count: a trap that bites is as much a stain on the
/// floor as one that does not. A translucent one's palette yields to the
/// characters' too: see `Ask::yielding` in the split. One on the hero's layer
/// is a body, somebody to meet: a ghost is not a stain.
pub fn off_the_hero_s_layer(event: &Event, named: &BTreeSet<i32>) -> bool {
    !named.contains(&event.id)
        && event
            .pages
            .iter()
            .filter(|p| !p.name.is_empty())
            .all(|p| p.layer != LAYER_SAME && p.move_type == 0 && !p.own_route)
}

/// One decorative event, ready to paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Decoration {
    /// Its index in the map's table, or `None` for one the console's RAM
    /// left out of it, which only the painting draws; and its RM2k id.
    pub event: Option<usize>,
    pub id: i32,
    /// Its cell and its layer: 0 below the hero, 1 with him, 2 above him.
    pub x: i64,
    pub y: i64,
    pub layer: i32,
    /// Whether it is painted into the layer above, over its tiles: an
    /// opaque one above the hero. A translucent one there is painted into
    /// both layers instead, over what each draws: see [`compose`].
    pub upper: bool,
    /// Its poses of 24x32: one if it does not animate, the three columns if
    /// it does.
    pub frames: Vec<Picture>,
    pub translucent: bool,
    /// The CharSet it is cut from, or the ChipSet for every tile: what the
    /// colours it brings are grouped by when not all of them fit.
    pub sheet: String,
    /// What a translucent one is drawn with when blending does not fit: its
    /// poses dithered, as a sprite would be.
    pub dithered: Option<Vec<Picture>>,
    /// An opaque one above the hero on a map whose layer above shares BG1
    /// with the ground: painted into the lower layer, under the
    /// characters, and kept an event too, at object priority 0 and before
    /// the hero in OAM. Between objects the PPU keeps, at each pixel, the
    /// opaque one with the lowest index *with its own priority*, and only
    /// then compares it with the backgrounds —bsnes's `PPU::Object::run`,
    /// snes9x's `DrawOBJS`—: where the piece is opaque the mask takes the
    /// hero's pixel and loses it to BG1, which draws the piece in the
    /// background's colours. Nobody under it, the mask is never seen.
    pub mask: bool,
    /// A translucent one whose page has commands —a shadow that is also a
    /// door—: its looks are painted as any decoration's and its row goes,
    /// but it stays an event, its page in the table, triggered as an
    /// invisible one is.
    pub pages: bool,
    /// A translucent one above the hero: drawn in BG3 with its own colours
    /// and blended by the colour math, never painted into the map. See the
    /// module's top, and `runtime/shade.s` in the-advocate.
    pub shade: bool,
    /// The part above its cell of one on the hero's layer: see
    /// [`Decoration::apart`].
    pub head: bool,
}

impl Decoration {
    /// Back to front, as RM2k draws them: by layer, then y, x and id. What
    /// sticks up of one with the hero goes under those above him.
    pub fn order(&self) -> (i32, bool, i64, i64, i32) {
        (self.layer, !self.head, self.y, self.x, self.id)
    }

    /// One on the hero's layer whose drawing sticks out of its cell, in two:
    /// the rows of its cell, with the hero, and the ones above, over him.
    /// Whoever stands above it goes behind it and whoever stands below, before
    /// it, as in RM2k; what is not the same is somebody beside it, whose head
    /// goes under the few pixels it takes of the next cell. So only one that
    /// nothing else may draw goes in like that: see [`Wants::apart`].
    fn apart(self) -> Vec<Decoration> {
        let cell = -OFFSET_Y as usize;
        let rows = |rows: std::ops::Range<usize>| -> Vec<Picture> {
            let only = |f: &Picture| {
                let mut f = f.clone();
                for (y, row) in f.rgba.chunks_exact_mut(4 * f.width).enumerate() {
                    if !rows.contains(&y) {
                        row.fill(0);
                    }
                }
                f
            };
            self.frames.iter().map(only).collect()
        };
        let (above, below) = (rows(0..cell), rows(cell..POSE_HEIGHT as usize));
        let head = Decoration {
            layer: LAYER_ABOVE,
            upper: true,
            head: true,
            frames: above,
            ..self.clone()
        };
        let feet = Decoration {
            frames: below,
            ..self
        };
        vec![feet, head]
    }

    /// Its first pose without the pixels that `picture`, the size of the map,
    /// draws over.
    fn under(&self, picture: &Picture) -> Picture {
        let mut pose = self.frames[0].clone();
        let (left, top) = (
            self.x * TILE as i64 + OFFSET_X as i64,
            self.y * TILE as i64 + OFFSET_Y as i64,
        );
        for (at, p) in pose.rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((at % pose.width) as i64, (at / pose.width) as i64);
            if picture.get(left + x, top + y)[3] != 0 {
                p.fill(0);
            }
        }
        pose
    }

    /// Whether it closes its cell to the hero and to everybody else: an
    /// event on the hero's layer does.
    pub fn blocks(&self) -> bool {
        self.layer == LAYER_SAME
    }

    /// The same event with its translucency done as a dither, which draws
    /// nothing new: the water and the ground's own colours.
    pub fn dithered(&self) -> Decoration {
        match &self.dithered {
            Some(frames) => Decoration {
                frames: frames.clone(),
                translucent: false,
                ..self.clone()
            },
            None => self.clone(),
        }
    }

    pub fn animated(&self) -> bool {
        self.frames.len() > 1
    }
}

/// What of the request the choice reads.
pub struct Wants<'a> {
    pub named: &'a BTreeSet<i32>,
    /// Events someone else sends walking, by index.
    pub also_walk: &'a BTreeSet<usize>,
    /// Events already baked as tiles, by index.
    pub baked: &'a BTreeMap<usize, (usize, i32)>,
    /// The map's tiles: what a tile event's sheet is cut from, and what
    /// says whether one below the hero lends its cell another passage.
    pub map: &'a crate::baking::Map<'a>,
    /// Whether `events` are the ones the console's RAM left out, whose
    /// indices are the whole map's and not the table's.
    pub dropped: bool,
    /// Those that go in two if they are on the hero's layer and stick out of
    /// their cell, by RM2k id: the ones nothing else may draw. See
    /// [`Decoration::apart`].
    pub apart: &'a BTreeSet<i32>,
}

/// Whether every pixel a pose draws is inside the 16x16 of its cell.
fn inside_the_cell(frame: &Picture) -> bool {
    let (left, top) = (-OFFSET_X as usize, -OFFSET_Y as usize);
    let tile = TILE as usize;
    (0..frame.height).all(|y| {
        (0..frame.width).all(|x| {
            let inside = (left..left + tile).contains(&x) && (top..top + tile).contains(&y);
            inside || frame.rgba[(y * frame.width + x) * 4 + 3] == 0
        })
    })
}

/// What keeps an event from being painted, each one the rule says no with: see
/// [`considered`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Obstacle {
    /// More than one page, or one with a condition.
    Pages,
    Commands,
    Moves,
    Named,
    Walked,
    /// Its tile is in the map already: see [`crate::baking`].
    Baked,
    Spins,
    AnimatesAbove,
    PastItsCell,
    Passage,
    TranslucentTile,
    /// The request names a tile's made-up sheet for it.
    NamedTile,
    Layer,
    Outside,
    DrawsNothing,
    NoSheet,
}

impl Obstacle {
    /// What it is, said of the event.
    pub fn text(self) -> &'static str {
        match self {
            Obstacle::Pages => "it has pages that come and go",
            Obstacle::Commands => "it has commands",
            Obstacle::Moves => "it moves",
            Obstacle::Named => "a command names it",
            Obstacle::Walked => "someone else's route moves it",
            Obstacle::Baked => "its tile is in the map already",
            Obstacle::Spins => "it spins",
            Obstacle::AnimatesAbove => "it animates above the hero",
            Obstacle::PastItsCell => "it is on the hero's layer and drawn past its cell",
            Obstacle::Passage => "its tile gives its cell another passage",
            Obstacle::TranslucentTile => "it is a translucent tile",
            Obstacle::NamedTile => "its page is given a tile's sheet by name",
            Obstacle::Layer => "its layer is none of RM2k's three",
            Obstacle::Outside => "it stands outside the map",
            Obstacle::DrawsNothing => "it draws nothing",
            Obstacle::NoSheet => "its sheet is missing",
        }
    }
}

/// What to change of an event that `obstacles` keep from being painted, if an
/// edit of its page is all it takes: not one that does something.
pub fn edit(obstacles: &BTreeSet<Obstacle>) -> Option<String> {
    let mut edits = Vec::new();
    for obstacle in obstacles {
        edits.push(match obstacle {
            Obstacle::Pages => "leave a single page without conditions, the one to be seen",
            Obstacle::PastItsCell => {
                "put the page's `layer` below or above the hero, who no longer goes behind one and before another"
            }
            Obstacle::AnimatesAbove | Obstacle::Spins => "stop their `animation_type`",
            _ => return None,
        });
    }
    (!edits.is_empty()).then(|| edits.join(", and "))
}

/// What [`considered`] met on its way: it stops at the first, or goes on to
/// say them all.
struct Met {
    all: bool,
    obstacles: BTreeSet<Obstacle>,
}

impl Met {
    /// Whether to stop there.
    fn stops(&mut self, obstacle: Obstacle) -> bool {
        self.obstacles.insert(obstacle);
        !self.all
    }
}

/// The events of the map that are decorative, in the order they are drawn:
/// first by layer, then y, x and id, back to front.
pub fn select(drawer: &mut Drawer, events: &[Event], wants: &Wants) -> Result<Vec<Decoration>> {
    let mut out = Vec::new();
    for (number, event) in events.iter().enumerate() {
        let Ok(d) = considered(drawer, number, event, wants, false)? else {
            continue;
        };
        if d.layer == LAYER_SAME && !d.frames.iter().all(inside_the_cell) {
            out.extend(d.apart());
        } else {
            out.push(d);
        }
    }
    out.sort_by_key(Decoration::order);
    Ok(out)
}

/// The event ready to paint, or what keeps it from it: the first thing, or
/// with `all` every one, for whoever has to say it —a map that does not fit,
/// [`crate::report`]—. The same rule either way: a condition added here is
/// said there.
pub fn considered(
    drawer: &mut Drawer,
    number: usize,
    event: &Event,
    wants: &Wants,
    all: bool,
) -> Result<std::result::Result<Decoration, BTreeSet<Obstacle>>> {
    let mut met = Met {
        all,
        obstacles: BTreeSet::new(),
    };
    let one = matches!(event.pages.as_slice(), [page] if page.conditions.is_empty());
    if !one && met.stops(Obstacle::Pages) {
        return Ok(Err(met.obstacles));
    }
    if wants.named.contains(&event.id) && met.stops(Obstacle::Named) {
        return Ok(Err(met.obstacles));
    }
    if !wants.dropped {
        if wants.also_walk.contains(&number) && met.stops(Obstacle::Walked) {
            return Ok(Err(met.obstacles));
        }
        if wants.baked.contains_key(&number) && met.stops(Obstacle::Baked) {
            return Ok(Err(met.obstacles));
        }
    }
    let mut looks = None;
    for page in &event.pages {
        looks = look(drawer, number, event, page, wants, &mut met)?;
        if !met.obstacles.is_empty() && !all {
            break;
        }
    }
    Ok(match looks {
        Some(decoration) if met.obstacles.is_empty() => Ok(decoration),
        _ => Err(met.obstacles),
    })
}

/// [`considered`], for one page of the event.
fn look(
    drawer: &mut Drawer,
    number: usize,
    event: &Event,
    page: &Page,
    wants: &Wants,
    met: &mut Met,
) -> Result<Option<Decoration>> {
    let map = wants.map;
    if (page.move_type != 0 || page.own_route) && met.stops(Obstacle::Moves) {
        return Ok(None);
    }
    // One with commands keeps them, and only its looks are painted: see
    // [`Decoration::pages`]. Only a translucent one, which as an object
    // is drawn opaque —Vampires Dawn's Asgars Schloss, map 28, has two
    // shadows that are doors too—; not one on the hero's layer, whose
    // row is what blocks; and none whose commands could change what it
    // looks like or where it stands.
    let commands = !page.commands.is_empty();
    if commands
        && (!translucent_name(&page.name)
            || page.layer == LAYER_SAME
            || page.commands.iter().any(|(code, parameters)| {
                matches!(*code, ERASE_EVENT | CALL_EVENT)
                    || names(*code, parameters).contains(&THIS_EVENT)
            }))
        && met.stops(Obstacle::Commands)
    {
        return Ok(None);
    }
    // A page that draws nothing beside others that do: nothing more of it to
    // look at.
    if event.pages.len() > 1 && page.name.is_empty() && page.index <= 0 {
        return Ok(None);
    }
    // Spin turns on its own; above the hero nothing animates, since the
    // layer above has a single drawing.
    let animates = matches!(page.animation, 1 | 3);
    if page.animation == 5 && met.stops(Obstacle::Spins) {
        return Ok(None);
    }
    if page.layer == LAYER_ABOVE && animates && met.stops(Obstacle::AnimatesAbove) {
        return Ok(None);
    }
    if !matches!(page.layer, LAYER_BELOW | LAYER_SAME | LAYER_ABOVE) && met.stops(Obstacle::Layer) {
        return Ok(None);
    }
    let at = event.y as i64 * map.width as i64 + event.x as i64;
    if event.x < 0 || event.y < 0 || event.x as usize >= map.width || at >= map.lower.len() as i64 {
        met.stops(Obstacle::Outside);
        return Ok(None);
    }
    let at = at as usize;
    // A tile: the made-up sheet of upper-layer tile `index`, which
    // stands on its cell in pose 0. Not a translucent one: the port
    // names no blended sheet for a tile.
    if page.name.is_empty() {
        if page.index <= 0 {
            met.stops(Obstacle::DrawsNothing);
            return Ok(None);
        }
        if page.translucent && met.stops(Obstacle::TranslucentTile) {
            return Ok(None);
        }
        let Some(&flags) = map.flags.get((UPPER_BASE + page.index) as usize) else {
            met.stops(Obstacle::NoSheet);
            return Ok(None);
        };
        // Below the hero its passage is the cell's, unless the tile
        // goes above him —`tile_passability`—: baked, that would be
        // lost, so only one that lends the cell what it has is.
        if page.layer == LAYER_BELOW
            && flags & ABOVE == 0
            && flags & ALL != cell(map.flags, map.lower[at], map.upper[at])
            && met.stops(Obstacle::Passage)
        {
            return Ok(None);
        }
        let name = tile_name(map.chipset, page.index);
        let Some(sheet) = drawer.draw(&name)? else {
            met.stops(Obstacle::NoSheet);
            return Ok(None);
        };
        let frame = sheet.crop(0, 0, POSE_WIDTH as usize, POSE_HEIGHT as usize);
        return Ok(Some(Decoration {
            event: (!wants.dropped).then_some(number),
            id: event.id,
            x: event.x as i64,
            y: event.y as i64,
            layer: page.layer,
            upper: page.layer == LAYER_ABOVE,
            frames: vec![frame],
            translucent: false,
            sheet: format!("{}{}", crate::sprites::split::TILE_PREFIX, map.chipset),
            dithered: None,
            mask: false,
            pages: false,
            shade: false,
            head: false,
        }));
    }
    if page.name.starts_with(crate::sprites::split::TILE_PREFIX) {
        met.stops(Obstacle::NamedTile);
        return Ok(None);
    }
    // A mixed one too: painted, it is blended into every drawing of
    // the layer's animation, which is what the console's math was for.
    let translucent = translucent_name(&page.name);
    let name = if translucent {
        unbaked(&page.name)
    } else {
        page.name.as_str()
    };
    let Some(sheet) = drawer.draw(name)? else {
        met.stops(Obstacle::NoSheet);
        return Ok(None);
    };
    let (ox, oy) = character_origin(page.index);
    let row = page.pose / 3;
    let dither_sheet = if translucent {
        drawer.draw(&format!("{name}{DITHER_SUFFIX}"))?
    } else {
        None
    };
    let columns: Vec<i32> = if animates {
        vec![0, 1, 2]
    } else {
        vec![page.pose % 3]
    };
    let cut = |sheet: &Picture| -> Vec<Picture> {
        columns
            .iter()
            .map(|c| {
                sheet.crop(
                    (ox + c * POSE_WIDTH) as i64,
                    (oy + row * POSE_HEIGHT) as i64,
                    POSE_WIDTH as usize,
                    POSE_HEIGHT as usize,
                )
            })
            .collect()
    };
    let frames = cut(&sheet);
    let dithered = dither_sheet.as_ref().map(cut);
    // One nothing else may draw goes in two: see [`Decoration::apart`]. Not
    // one that animates, which the layer above does not, nor a translucent
    // one, which it blends with what it has and not with who goes behind.
    let apart = wants.apart.contains(&event.id) && !animates && !translucent;
    if page.layer == LAYER_SAME
        && !apart
        && !frames.iter().all(inside_the_cell)
        && met.stops(Obstacle::PastItsCell)
    {
        return Ok(None);
    }
    Ok(Some(Decoration {
        event: (!wants.dropped).then_some(number),
        id: event.id,
        x: event.x as i64,
        y: event.y as i64,
        layer: page.layer,
        upper: page.layer == LAYER_ABOVE && !translucent,
        frames,
        translucent,
        sheet: name.to_string(),
        dithered,
        mask: false,
        pages: commands,
        shade: page.layer == LAYER_ABOVE && translucent,
        head: false,
    }))
}

/// `frame` painted on `picture` at the cell of `d`; with `drawn_only`, only
/// over the pixels `picture` draws, as a translucent one above the hero is
/// over the layer above's tiles —where it has none, the one below shows,
/// and it is painted there—.
fn paint(picture: &mut Picture, d: &Decoration, frame: &Picture, drawn_only: bool) {
    let alpha = TRANSLUCENT_OPACITY as u32;
    let (x0, y0) = (
        d.x * TILE as i64 + OFFSET_X as i64,
        d.y * TILE as i64 + OFFSET_Y as i64,
    );
    for py in 0..frame.height {
        let y = y0 + py as i64;
        if y < 0 || y >= picture.height as i64 {
            continue;
        }
        for px in 0..frame.width {
            let x = x0 + px as i64;
            if x < 0 || x >= picture.width as i64 {
                continue;
            }
            let at = (py * frame.width + px) * 4;
            if frame.rgba[at + 3] == 0 {
                continue;
            }
            let to = (y as usize * picture.width + x as usize) * 4;
            if drawn_only && picture.rgba[to + 3] == 0 {
                continue;
            }
            if d.translucent {
                for c in 0..3 {
                    let (over, under) = (frame.rgba[at + c] as u32, picture.rgba[to + c] as u32);
                    picture.rgba[to + c] = ((over * alpha + under * (255 - alpha)) / 255) as u8;
                }
                picture.rgba[to + 3] = 255;
            } else {
                picture.rgba[to..to + 4].copy_from_slice(&frame.rgba[at..at + 4]);
            }
        }
    }
}

/// Paints the decorations where RM2k draws them —see the module's top—:
/// below the hero and with him, into every drawing of the lower layer; above
/// him, into the layer above, or into both over what each draws if it is
/// translucent. An animated one joins the water family, which the layers get
/// if the map has no water.
pub fn compose(layers: &mut Layers, decor: &[Decoration]) {
    if decor.is_empty() {
        return;
    }
    if decor.iter().any(Decoration::animated)
        && !layers.variants.iter().any(|(f, _)| *f == Family::Water)
    {
        let clean = vec![layers.lower.clone(); Family::Water.drawings() - 1];
        layers.variants.insert(0, (Family::Water, clean));
    }
    let each = |picture: &mut Picture, step: usize| {
        for d in decor.iter().filter(|d| !d.upper && !d.shade) {
            let frame = if d.animated() {
                &d.frames[step]
            } else {
                &d.frames[0]
            };
            paint(picture, d, frame, false);
        }
    };
    each(&mut layers.lower, 0);
    for (family, drawings) in layers.variants.iter_mut() {
        for (i, picture) in drawings.iter_mut().enumerate() {
            each(picture, if *family == Family::Water { i + 1 } else { 0 });
        }
    }
    // Above the hero, in RM2k's order, after the layer above's tiles: an
    // opaque one over them, a translucent one only where they draw. A mask
    // went into the lower layer above, the last of them, since it sorts
    // after every layer below the hero; and it goes over the layer above's
    // tiles too, only where they draw, or the flattening puts them over it:
    // Vampires Dawn's map 91 lost its leaf bunches, events above the hero
    // on a canopy of opaque upper tiles above him, which RM2k draws under
    // the events. Only where they draw, the layer above covers what it
    // covered, and no cell's priority moves.
    //
    // What sticks up of one with the hero is over him and under those tiles,
    // which RM2k draws after his layer: only where they do not draw.
    let any_head = decor.iter().any(|d| d.head);
    let tiles = any_head.then(|| layers.upper.clone());
    for d in decor.iter().filter(|d| d.layer == LAYER_ABOVE && !d.shade) {
        if let Some(tiles) = tiles.as_ref().filter(|_| d.head) {
            paint(&mut layers.upper, d, &d.under(tiles), false);
            continue;
        }
        paint(&mut layers.upper, d, &d.frames[0], !d.upper || d.mask);
    }
}

/// The shades of `decor` —[`Decoration::shade`]— drawn over a transparent
/// picture of `width` by `height` pixels, each with its own colours and
/// opaque where its pose draws, in the order RM2k stacks them: what goes
/// to BG3, where the colour math blends it over the map at half. `None`
/// without any.
pub fn shades(decor: &[Decoration], width: usize, height: usize) -> Option<Picture> {
    let shades: Vec<&Decoration> = decor.iter().filter(|d| d.shade).collect();
    if shades.is_empty() {
        return None;
    }
    let mut picture = Picture {
        width,
        height,
        rgba: vec![0; width * height * 4],
    };
    for d in shades {
        let opaque = Decoration {
            translucent: false,
            ..d.clone()
        };
        paint(&mut picture, &opaque, &d.frames[0], false);
    }
    Some(picture)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Page;

    /// RM2k draws a tile that goes above the hero over the events on his layer,
    /// their heads too.
    #[test]
    fn what_sticks_up_of_one_goes_under_the_tiles_above_the_hero() {
        let full = |width: usize, height: usize, color: [u8; 4]| Picture {
            width,
            height,
            rgba: color.repeat(width * height),
        };
        let mut layers = Layers {
            lower: full(48, 48, [1, 1, 1, 255]),
            upper: full(48, 48, [0; 4]),
            variants: Vec::new(),
        };
        // A leaf over the cell above the event's, on its left half.
        for y in 16..32 {
            for x in 16..24 {
                layers.upper.rgba[(y * 48 + x) * 4..][..4].copy_from_slice(&[9, 9, 9, 255]);
            }
        }
        let tree = Decoration {
            event: Some(0),
            id: 1,
            x: 1,
            y: 2,
            layer: LAYER_SAME,
            upper: false,
            frames: vec![full(24, 32, [5, 5, 5, 255])],
            translucent: false,
            sheet: "Tree".into(),
            dithered: None,
            mask: false,
            pages: false,
            shade: false,
            head: false,
        };
        compose(&mut layers, &tree.apart());
        assert_eq!(layers.upper.get(18, 20), [9, 9, 9, 255], "the leaf");
        assert_eq!(layers.upper.get(28, 20), [5, 5, 5, 255], "the head");
        assert_eq!(layers.lower.get(28, 40), [5, 5, 5, 255], "the foot");
    }

    #[test]
    fn a_trap_on_the_floor_is_a_stain_and_a_ghost_is_not() {
        let page = |name: &str, layer: i32| Page {
            name: name.into(),
            index: 0,
            pose: 7,
            layer,
            speed: 3,
            animation: 1,
            move_type: 0,
            own_route: false,
            hidden: None,
            translucent: true,
            conditions: Vec::new(),
            // It hurts whoever steps on it.
            commands: vec![(10220, vec![0, 21, 21, 2, 0, 1, 0])],
        };
        let event = |pages: Vec<Page>| Event {
            id: 7,
            x: 0,
            y: 0,
            pages,
        };
        let nobody = BTreeSet::new();
        // Its last page draws nothing, on whatever layer.
        let trap = event(vec![page("Stain", LAYER_ABOVE), page("", LAYER_SAME)]);
        assert!(!only_a_drawing(&trap, &nobody));
        assert!(off_the_hero_s_layer(&trap, &nobody));
        assert!(!off_the_hero_s_layer(&trap, &BTreeSet::from([7])), "named");
        let ghost = event(vec![page("Ghost", LAYER_SAME)]);
        assert!(!off_the_hero_s_layer(&ghost, &nobody));
        let mut walks = page("Stain", LAYER_BELOW);
        walks.move_type = 1;
        assert!(!off_the_hero_s_layer(&event(vec![walks]), &nobody));
    }
}
