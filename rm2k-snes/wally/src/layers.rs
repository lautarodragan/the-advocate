//! A map's two background layers: drawn by `rm2k-render`, converted by
//! [`crate::background`], and written for the caller; and the map as
//! blocks of 16x16, which are made of what the two layers were converted to.

use crate::answer;
use crate::background::blocks::{self, Blocks};
use crate::background::panorama::{Mode, Way};
use crate::background::{Converted, Run};
use crate::fail::{Bad, Result};
use crate::game::Game;
use crate::map_pictures::MapPicture;
use crate::report::Strategy;
use crate::request::{LandedPanorama, LayersRequest, UnderTheVeil};
use crate::stage::Files;
use ditto::schema::Chipset;
use rm2k_render::{picture, Atlas, Layers, Map};
use rm2k_rules::chipset::{passability_table, terrain_of, CHIPSET_HEIGHT, CHIPSET_WIDTH};
use rm2k_rules::picture::Up;
use rm2k_rules::whereabouts::{Line, Place, UpByMap, Whereabouts};

use std::collections::{BTreeMap, BTreeSet};

/// The file what the caller needs to know is written to.
pub const ANSWER_FILE: &str = "layers.json";
/// The background's tiles.
pub const BACKGROUND_TILES: &str = "background.bin";
/// The layer above's tiles and its colour-memory words.
pub const ABOVE_TILES: &str = "above.bin";
pub const ABOVE_CGRAM: &str = "above-cgram.bin";
/// The panorama's tiles, if the map shows it.
pub const PANORAMA_TILES: &str = "panorama.bin";
/// The veil's tiles, if it goes in BG3: see `Way::Veiled`.
pub const VEIL_TILES: &str = "veil.bin";
/// A map's shades' tiles, and each block's BG3 cells: see
/// [`answer::ShadeLayer`].
pub const SHADE_TILES: &str = "shade.bin";
pub const SHADE_BLOCKS: &str = "blocks-shade.bin";
/// The block table, and each block's passability and terrain.
pub const BLOCK_TABLE: &str = "blocks.bin";
pub const BLOCK_PASSABILITY: &str = "block-passability.bin";
pub const BLOCK_TERRAIN: &str = "block-terrain.bin";

/// The file drawing `d` of a family's run is written to.
pub fn run_file(run: &Run, d: usize) -> String {
    format!("run-{}-{d}.bin", run.family.name())
}

/// A map as it is drawn: the dump's, or the project's file, with the baked
/// cells painted into its upper layer; its ChipSet entry; and, if the
/// cartridge shows its panorama, the stretch of it the console can show.
pub struct Drawn {
    pub map: Map,
    pub chipset: Chipset,
    pub layers: Layers,
    /// How many distinct cells of the background were fused into others to
    /// fit `request.fuse_tiles`; zero if it was not asked or already fit.
    pub fused: usize,
    /// Whether it was not asked and [`fused_first`] did it.
    pub fused_first: bool,
    /// The ground as it was before the fusion, if it was asked: what
    /// [`seen_loss`] compares with.
    pub unfused: Option<picture::Picture>,
    pub panorama: Option<Panorama>,
    /// The map with rows added below it that draw the `(lower, upper)`
    /// pairs a `TileSubstitution` will need and the map does not draw, if
    /// there are any. A flattened map draws the two layers into one, so a
    /// substitution can build no block out of halves; and in any map a tile
    /// no cell draws has no 8x8 cells in VRAM to build one with —Zounds'
    /// spikes swap through a lower tile 1 the map never shows—. So the
    /// blocks it needs are drawn here, converted with the map and cut off
    /// after the blocks are made. A map with a panorama uses them
    /// flattened, and in mode 3 or 1 only if halves are not enough
    /// (`LayersRequest::extra_needed`); black it converts the map as it is,
    /// and baked too unless still events' poses need the rows and no
    /// substitution does —see `convert_ways`—.
    pub extended: Option<(Map, Layers)>,
    /// The cells a decorative event on the hero's layer closes, and the
    /// walls the caller left out —[`Game::walls`]—: the map's passability
    /// says it, since the event is not in the table any more.
    pub blocked: Vec<usize>,
    /// The map's pixels that its pictures put in front of the hero, if they
    /// are drawn into a panorama fixed to the map: see
    /// [`crate::map_pictures`].
    pub front: Option<Vec<bool>>,
    /// [`crate::map_pictures::alike`]'s answer.
    pub alike: Vec<bool>,
    /// The cells whose tiles above the hero were drawn into the layer
    /// below: see [`lower_cells`].
    pub lowered: Vec<usize>,
    /// Where in [`Drawn::extended`] the cells of `LayersRequest::posed`
    /// start, one per pose in their order; 0 without them.
    pub posed_at: usize,
    /// Under a veil, the layers are flattened over black as they are drawn,
    /// before the ground is fused —the fusion has to count what the layer
    /// above brings to the background—, and this is the layer above as it
    /// was, of the extension if there is one: what goes in front of the
    /// hero. See `veil_way`.
    pub veil_upper: Option<picture::Picture>,
    /// And, for a veil over mode 1 and no other, the layers over black but
    /// not flattened, of the extension if there is one: what it draws, the
    /// ground in BG1 and the layer above in BG2. See `veil_way`.
    pub veil_layers: Option<Layers>,
    /// The map's shades —`request.decor`'s [`crate::decor::Decoration::shade`]—
    /// over a transparent picture of the size the layers are converted at,
    /// the extension's if there is one: what goes in BG3. `None` without
    /// any. See [`shaded`].
    pub shade: Option<picture::Picture>,
}

/// What the rest of the map's conversion reads of a [`Drawn`] once its
/// layers are converted: everything but the pictures.
///
/// **They are let go on purpose**: four bytes a pixel of the whole map, once
/// per layer and per drawing of its animated tiles, again for its extension
/// and under a veil, and the conversion remembers several drawings of the
/// map at a time —see `layered` in `map.rs`— on every core at once. Kept,
/// they were most of what a cold build held at its peak. What anything asks
/// of them afterwards is worked out here, before.
pub struct Settled {
    /// [`Drawn::map`].
    pub map: Map,
    /// The map of [`Drawn::extended`].
    pub extended: Option<Map>,
    pub chipset: Chipset,
    pub fused: usize,
    /// [`Drawn::fused_first`].
    pub fused_first: bool,
    pub panorama: Option<Panorama>,
    pub blocked: Vec<usize>,
    pub lowered: Vec<usize>,
    pub posed_at: usize,
    /// By cell of the map, whether its lower layer hides whole, in every
    /// drawing, the panorama behind it. Empty on a map without one, where
    /// nothing asks.
    pub opaque: Vec<bool>,
}

impl Drawn {
    /// This without its pictures: see [`Settled`].
    pub fn settled(self) -> Settled {
        let opaque = if self.panorama.is_some() {
            opaque_cells(&self.layers, self.map.width, self.map.height)
        } else {
            Vec::new()
        };
        Settled {
            map: self.map,
            extended: self.extended.map(|(map, _)| map),
            chipset: self.chipset,
            fused: self.fused,
            fused_first: self.fused_first,
            // The whole of each picture a `ChangePBG` names goes too: what was
            // drawn into it is in the conversion.
            panorama: self.panorama.map(|mut p| {
                for e in &mut p.extras {
                    e.whole = picture::Picture::transparent(0, 0);
                    e.front = None;
                }
                p
            }),
            blocked: self.blocked,
            lowered: self.lowered,
            posed_at: self.posed_at,
            opaque,
        }
    }
}

/// See [`Settled::opaque`]: the cells of a map of `width`x`height`, whose
/// `layers` these are.
fn opaque_cells(layers: &Layers, width: usize, height: usize) -> Vec<bool> {
    let tile = rm2k_rules::chipset::TILE as usize;
    let stride = layers.lower.width;
    (0..width * height)
        .map(|at| {
            let (x0, y0) = (at % width * tile, at / width * tile);
            std::iter::once(&layers.lower)
                .chain(layers.variants.iter().flat_map(|(_, d)| d.iter()))
                .all(|p| {
                    (y0..y0 + tile).all(|y| {
                        (x0..x0 + tile).all(|x| p.rgba.get((y * stride + x) * 4 + 3) == Some(&255))
                    })
                })
        })
        .collect()
}

/// The stretch of a panorama the console can show, and how it moves: what
/// the map says of it, as RM2k reads it —`Game_Map::Parallax`—.
#[derive(Clone, Debug)]
pub struct Panorama {
    pub name: String,
    /// The whole picture's size; the stretch is `picture`.
    pub size: (usize, usize),
    pub picture: picture::Picture,
    /// The whole picture: what is baked into a map that does not move.
    pub whole: picture::Picture,
    /// Whether it loops on each axis, and by how much a frame it moves on
    /// its own: RM2k's speed, 0 if it does not.
    pub looped: (bool, bool),
    pub auto: (i32, i32),
    /// Whether a `ChangePBG` of the map's own pages, or of one that jumps
    /// here, changes how it moves.
    pub changes: bool,
    /// Whether one of those makes it loop, on each axis.
    pub changed_loops: (bool, bool),
    /// The other pictures those `ChangePBG`s name —see [`named_panoramas`]—, in
    /// the order they are first named, each with the stretch of it the
    /// console can show: the console carries them too if the map shows its
    /// panorama on a layer of its own or goes painted, and swaps them —see
    /// `pano_image` in `runtime/pano.s` and `paint_swap` in `painted.s`—.
    /// One can come more than once: see [`Extra::without`].
    pub extras: Vec<Extra>,
    /// Whether the map has no panorama of its own and starts with none, as
    /// RM2k shows it: then `name` and `picture` are the first picture a
    /// `ChangePBG` names, and the console's first record is an empty one.
    pub none_first: bool,
    /// Why it carries none of [`Panorama::extras`], if it names some and
    /// they are left out before converting.
    pub extras_left: Option<String>,
    /// Whether it is no panorama of the map's but its veil: see
    /// [`crate::request::Veil`]. Then `picture` and `whole` are the veil at
    /// the console's size, carried whole.
    pub veil: bool,
    /// Whether that veil has holes: see `request::Veil::holed`.
    pub holed: bool,
}

impl Panorama {
    /// The whole pictures the map can show: its own, and the ones its
    /// `ChangePBG`s name if it carries them.
    pub fn wholes(&mut self) -> impl Iterator<Item = &mut picture::Picture> {
        let carried = self.extras_left.is_none();
        std::iter::once(&mut self.whole).chain(
            self.extras
                .iter_mut()
                .filter(move |_| carried)
                .map(|e| &mut e.whole),
        )
    }

    /// Whether it is one colour all over, at the console's 15 bits, and the
    /// map shows no other: a flat sky, the same wherever RM2k moves it and
    /// wherever a `ChangePBG` makes it loop. Looked at once everything drawn
    /// into it is there.
    pub fn flat(&self) -> bool {
        let at_15 = |px: &[u8]| [px[0] >> 3, px[1] >> 3, px[2] >> 3];
        let first = self.whole.rgba.get(..4).map(at_15);
        !self.none_first
            && !self.veil
            && self.extras.is_empty()
            && first.is_some()
            && (self.whole.rgba.chunks_exact(4)).all(|px| Some(at_15(px)) == first)
    }

    /// Cuts the stretches from the whole pictures again, once something was
    /// drawn into those.
    pub fn cut_again(&mut self) {
        let cut = |whole: &picture::Picture, stretch: &mut picture::Picture| {
            *stretch = whole.crop(0, 0, stretch.width, stretch.height);
        };
        cut(&self.whole, &mut self.picture);
        for e in &mut self.extras {
            cut(&e.whole, &mut e.picture);
        }
    }
}

/// A picture other than the map's own that a `ChangePBG` names: see
/// [`Panorama::extras`].
#[derive(Clone, Debug)]
pub struct Extra {
    pub name: String,
    pub size: (usize, usize),
    pub picture: picture::Picture,
    /// The whole picture: what the map's pictures and its still pieces are
    /// drawn into, and what a painted map swaps in.
    pub whole: picture::Picture,
    /// The numbers of the map's pictures the page erased before it asks for
    /// this one, which are not drawn into it: the same picture comes once
    /// for each set of them. See [`drawings_of`].
    pub without: BTreeSet<i32>,
    /// And the pictures drawn into it in the place of the map's, by their
    /// number: the ones the page put up before it asks for it.
    pub instead: BTreeMap<i32, String>,
    /// What goes in front of the hero in it, if it is not what does in the
    /// map's own: see [`crate::map_pictures::compose`].
    pub front: Option<Vec<bool>>,
}

impl Extra {
    /// Whether its pictures are not all the map's own.
    pub fn has_its_own(&self) -> bool {
        !self.without.is_empty() || !self.instead.is_empty()
    }

    /// Whether `p`, one of the map's pictures, is drawn into it.
    pub fn draws(&self, p: &MapPicture) -> bool {
        match self.instead.get(&p.number) {
            Some(name) => p.replaces && p.name == *name,
            None => !p.replaces && !self.without.contains(&p.number),
        }
    }
}

/// The map's pictures a page took down, and the ones it put in the place of
/// another: [`Extra::without`] and [`Extra::instead`].
type Changed = (BTreeSet<i32>, BTreeMap<i32, String>);

/// What each `ChangePBG` of the map's pages to `name` finds changed of the
/// map's pictures by its own page, each set once, in their order: the
/// drawings of it the map needs. Sunset Over Imdahl's tutorial, map 60, takes
/// its map apart in steps: the roofs, the lights and the shadows go, a flat
/// green, a sketch, its lines; and then the roofs alone over the green. And
/// Desert Nightmare's dream, 34, asks for the same room twice, with a light
/// under its door and with the door open, each put up under the number of
/// the dark before it. A picture the page left in a way that is not known
/// —a branch decides it, see [`Up`]—, or that is not one of the map's, is
/// the map's own.
///
/// **The map's own panorama, named again, is not one of these**: it is its
/// first record, with the pictures it opens with. Without them it would lose
/// them for good where the page puts them back with no `ChangePBG` after, as
/// the tutorial does with its lights.
fn drawings_of(
    map: &ditto::schema::Map,
    landed: &[LandedPanorama],
    id: i32,
    name: &str,
    pictures: &[MapPicture],
) -> Vec<Changed> {
    let mut out: Vec<Changed> = Vec::new();
    for (asked, (erased, shown)) in changes_of(map, landed, id) {
        if !asked.eq_ignore_ascii_case(name) {
            continue;
        }
        let without = pictures
            .iter()
            .map(|p| p.number)
            .filter(|n| erased.contains(n))
            .collect();
        let instead = pictures
            .iter()
            .filter(|p| p.replaces && shown.get(&p.number) == Some(&p.name.to_lowercase()))
            .map(|p| (p.number, p.name.clone()))
            .collect();
        let changed = (without, instead);
        if !out.contains(&changed) {
            out.push(changed);
        }
    }
    out
}

/// The pictures the `ChangePBG`s that change this map's panorama name, once
/// each —RM2k finds them by name, as Windows does, whatever the case— and in
/// the order they are first named, leaving out `own` and the empty name,
/// which keeps the picture there is. Its own pages' first, and then
/// `landed`, what the pages that jump here from other maps ask for: The
/// Frozen World's encounters jump to its battle map and then name its
/// backdrop. For the same reason, not the ones of its own pages where a
/// `Teleport` to another map or a `RecallToLocation` took them: those are the
/// other map's, whose request has them. In the `else` of a branch that did,
/// the page is still here: see [`rm2k_rules::whereabouts`].
pub fn named_panoramas(
    map: &ditto::schema::Map,
    landed: &[LandedPanorama],
    own: Option<&str>,
    id: i32,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (name, _) in changes_of(map, landed, id) {
        if name.is_empty()
            || own.is_some_and(|o| o.eq_ignore_ascii_case(name))
            || out.iter().any(|n| n.eq_ignore_ascii_case(name))
        {
            continue;
        }
        out.push(name.to_string());
    }
    out
}

/// Every `ChangePBG` that changes this map's panorama —see
/// [`named_panoramas`]—: the picture it names, with the ones its page took
/// down and put up on the way to it, as [`Up::done`] says them.
fn changes_of<'m>(
    map: &'m ditto::schema::Map,
    landed: &'m [LandedPanorama],
    id: i32,
) -> Vec<(&'m str, Changed)> {
    let mut out = Vec::new();
    for page in map.events.iter().flat_map(|e| &e.pages) {
        let lines: Vec<Line> = page
            .event_commands
            .iter()
            .map(|c| Line {
                code: c.code.to_i32(),
                indent: c.indent,
                number: c.parameters.first().copied().unwrap_or(0),
            })
            .collect();
        if lines.iter().all(|l| l.code != CHANGE_PBG) {
            continue;
        }
        let places = Whereabouts::of(&lines, |i, from| match (lines[i].code, lines[i].number) {
            (TELEPORT, to) if from == Place::Own && to == id => None,
            (TELEPORT, to) => Some(Place::Other(to)),
            (RECALL_TO_LOCATION, _) => Some(Place::Unknown),
            _ => None,
        });
        let mut up = UpByMap::new(Up::default());
        for (i, (c, &line)) in page.event_commands.iter().zip(&lines).enumerate() {
            up.passes(&places, i, line, &c.string, &c.parameters);
            if line.code == CHANGE_PBG && places.at(i).0 == Place::Own {
                out.push((c.string.as_str(), up.up(Place::Own).done()));
            }
        }
    }
    let done = |l: &LandedPanorama| (l.erased.clone(), l.shown.clone());
    out.extend(landed.iter().map(|l| (l.name.as_str(), done(l))));
    out
}

/// `Teleport`'s and `RecallToLocation`'s event command codes.
const TELEPORT: i32 = 10810;
const RECALL_TO_LOCATION: i32 = 10830;

/// The RM2k screen, and the console's, in pixels; and where each puts the
/// hero's cell, from the screen's corner. RM2k's is
/// `Game_Player::GetDefaultPanX`: half the screen in cells, rounded up, less
/// one. The console's is `follow_camera`'s: the cell's centre on the
/// screen's.
const RM2K_SCREEN: (usize, usize) = (320, 240);
/// `ChangePBG`'s event command code.
const CHANGE_PBG: i32 = 11720;
const RM2K_HERO: (usize, usize) = (9 * 16, 7 * 16);
const CONSOLE_SCREEN: (usize, usize) = (256, 224);
const CONSOLE_HERO: (usize, usize) = (128 - 8, 112 - 8);

/// How far into the panorama the console can look along one axis: all of
/// it if it loops, and if it does not, as far as `Game_Map::Parallax`
/// takes it with RM2k's camera, plus how far the console's camera, which
/// shows less, is from that one. That is the whole map walked a pixel at a
/// time. A `PanScreen` can take the camera further, and that is not
/// counted.
pub fn reach(
    map: usize,
    (rm2k, rm2k_hero): (usize, usize),
    (console, console_hero): (usize, usize),
    pano: usize,
    looped: bool,
) -> usize {
    if looped {
        return pano;
    }
    let camera = |h: usize, screen: usize, hero: usize| -> usize {
        h.saturating_sub(hero).min(map.saturating_sub(screen))
    };
    let tiles = map / 16;
    let per_screen = rm2k.div_ceil(16);
    let mut far = 0;
    for h in 0..map {
        let rc = camera(h, rm2k, rm2k_hero);
        let oc = camera(h, console, console_hero);
        let off = if tiles > per_screen && pano > rm2k {
            let w = (tiles - per_screen) * 16;
            w.min(pano - rm2k) * rc / w
        } else {
            0
        };
        far = far.max(off + oc - rc + console);
    }
    far.next_multiple_of(8).min(pano)
}

/// Reads the request's map and draws it.
pub fn draw(game: &Game, request: &LayersRequest) -> Result<Drawn> {
    draw_with(game, request, true, true)
}

/// [`draw`], and with `named` false without the pictures the map's
/// `ChangePBG`s name: the map as it was drawn before those were carried.
/// With `own` false, without its own panorama too: the map as one without
/// a panorama, which gets the request's veil if there is one.
fn draw_with(game: &Game, request: &LayersRequest, named: bool, own: bool) -> Result<Drawn> {
    let id = request.map;
    let map = game.map(id)?;
    let chipset = game.chipset(map.chipset_id)?;
    let mut upper = map.upper_layer.clone();
    for &(cell, tile) in &request.baked {
        let slot = upper.get_mut(cell).ok_or_else(|| {
            Bad::new(format!(
                "map {id}: baked cell {cell} is past its {} cells",
                map.upper_layer.len()
            ))
        })?;
        *slot = tile;
    }
    // A ChipSet with no graphic draws no tile, in RM2k as in EasyRPG
    // (`Spriteset_Map` loads none): what shows is the screen's black. A
    // sheet with nothing on it, as a CharSet without a name in `sheets`.
    let sheet = if chipset.chipset_name.is_empty() {
        picture::Picture::transparent(CHIPSET_WIDTH as usize, CHIPSET_HEIGHT as usize)
    } else {
        let path = game
            .resource("ChipSet", &chipset.chipset_name)
            .ok_or_else(|| {
                Bad::new(format!(
                    "can't find the chipset of map {id}: {:?} is in none of the search directories",
                    chipset.chipset_name
                ))
            })?;
        picture::read_rm2k(&path)?
    };
    let atlas = Atlas::new(&sheet);
    let size = |name: &str, v: i32| {
        usize::try_from(v).map_err(|_| Bad::new(format!("map {id}: `{name}` is {v}")))
    };
    let drawn = Map {
        width: size("width", map.width)?,
        height: size("height", map.height)?,
        lower_layer: map.lower_layer.iter().map(|&t| t as i64).collect(),
        upper_layer: upper.iter().map(|&t| t as i64).collect(),
        passable_lower: chipset.passable_data_lower.clone(),
        passable_upper: chipset.passable_data_upper.clone(),
    };
    // A panorama turned on without a picture is none: RM2k and EasyRPG
    // draw nothing there.
    let own = (own && map.parallax_flag && !map.parallax_name.is_empty())
        .then(|| map.parallax_name.clone());
    // The pictures its `ChangePBG`s name, unless the caller asks for the
    // map as it was before they were carried: see [`draw_converted`].
    let landed: &[LandedPanorama] = request.panorama.as_ref().map_or(&[], |b| &b.landed);
    let named = if named {
        named_panoramas(&map, landed, own.as_deref(), id)
    } else {
        Vec::new()
    };
    let mut panorama = match &request.panorama {
        Some(_) if own.is_some() || !named.is_empty() => {
            let (mw, mh) = (drawn.width * 16, drawn.height * 16);
            // An axis a `ChangePBG` of the map's own pages, or of one that
            // jumps here, makes loop needs
            // the whole picture too, in every picture it may show. One in a
            // common event is not seen.
            let changed = map
                .events
                .iter()
                .flat_map(|e| &e.pages)
                .flat_map(|p| &p.event_commands)
                .filter(|c| c.code.to_i32() == CHANGE_PBG && c.parameters.len() >= 2)
                .map(|c| (c.parameters[0] != 0, c.parameters[1] != 0))
                .chain(landed.iter().map(|l| l.loops))
                .fold((false, false), |(x, y), (lx, ly)| (x || lx, y || ly));
            let (lx, ly) = if own.is_some() {
                (map.parallax_loop_x, map.parallax_loop_y)
            } else {
                (false, false)
            };
            let read = |name: &str| -> Result<(picture::Picture, picture::Picture)> {
                let path = game.resource("Panorama", name).ok_or_else(|| {
                    Bad::new(format!(
                        "can't find the panorama of map {id}: {name:?} is in none of the search directories"
                    ))
                })?;
                // Opaque: RM2k gives a panorama no colour key.
                let whole = picture::read_unkeyed(&path)?;
                let w = reach(
                    mw,
                    (RM2K_SCREEN.0, RM2K_HERO.0),
                    (CONSOLE_SCREEN.0, CONSOLE_HERO.0),
                    whole.width,
                    lx || changed.0,
                );
                let h = reach(
                    mh,
                    (RM2K_SCREEN.1, RM2K_HERO.1),
                    (CONSOLE_SCREEN.1, CONSOLE_HERO.1),
                    whole.height,
                    ly || changed.1,
                );
                Ok((whole.crop(0, 0, w, h), whole))
            };
            // A named picture the game does not have is left out: the
            // compiler keeps the one there is on its `ChangePBG`.
            let mut found = named.iter().filter_map(|n| {
                read(n)
                    .ok()
                    .map(|(picture, whole)| (n.clone(), picture, whole))
            });
            let first = match &own {
                Some(name) => {
                    let (picture, whole) = read(name)?;
                    Some((name.clone(), picture, whole))
                }
                None => found.next(),
            };
            first.map(|(name, picture, whole)| Panorama {
                name,
                size: (whole.width, whole.height),
                picture,
                whole,
                changes: map
                    .events
                    .iter()
                    .flat_map(|e| &e.pages)
                    .flat_map(|p| &p.event_commands)
                    .any(|c| c.code.to_i32() == CHANGE_PBG)
                    || !landed.is_empty(),
                changed_loops: changed,
                looped: (lx, ly),
                auto: (
                    if lx && map.parallax_auto_loop_x {
                        map.parallax_sx
                    } else {
                        0
                    },
                    if ly && map.parallax_auto_loop_y {
                        map.parallax_sy
                    } else {
                        0
                    },
                ),
                extras: found
                    .map(|(name, picture, whole)| Extra {
                        name,
                        size: (whole.width, whole.height),
                        picture,
                        whole,
                        without: BTreeSet::new(),
                        instead: BTreeMap::new(),
                        front: None,
                    })
                    .collect(),
                none_first: own.is_none(),
                extras_left: None,
                veil: false,
                holed: false,
            })
        }
        // A veil, on a map with no panorama of its own nor one a `ChangePBG`
        // names —or whose own goes hidden, see `draw_converted`—: see
        // `request::Veil`.
        Some(budget) => match &budget.veil {
            Some(veil) => Some(veil_panorama(veil)?),
            None => None,
        },
        _ => None,
    };
    // A panorama fixed to its map has what is drawn into it —the map's
    // pictures, its still pieces— drawn into the ones it is swapped for too,
    // which have to be fixed to it as well.
    let size = (drawn.width * 16, drawn.height * 16);
    if let Some(p) = panorama
        .as_mut()
        .filter(|p| !p.none_first && crate::map_pictures::fixed_to_map(p, size))
    {
        if let Some(e) = p
            .extras
            .iter()
            .find(|e| !crate::map_pictures::fits_map(e.size, size))
        {
            p.extras_left = Some(format!(
                "{:?} does not stay put on the map, and its own panorama does",
                e.name
            ));
        }
        p.extras = std::mem::take(&mut p.extras)
            .into_iter()
            .flat_map(|e| {
                drawings_of(&map, landed, id, &e.name, &game.map_pictures)
                    .into_iter()
                    .map(move |(without, instead)| Extra {
                        without,
                        instead,
                        ..e.clone()
                    })
            })
            .collect();
    }
    // Under a veil the map is drawn as with no panorama, and over black
    // when it is converted: see `convert_ways`.
    let over_panorama = panorama.as_ref().is_some_and(|p| !p.veil);
    let mut layers = if over_panorama {
        drawn.render_over_panorama(&atlas)?
    } else {
        drawn.render(&atlas)?
    };
    crate::decor::compose(&mut layers, &request.decor);
    crate::posed::compose_spills(&mut layers, drawn.width, &request.spills);
    // The still pieces and the ChipSet's layers, into the panorama: the map
    // is one picture from here on. The caller asks it only of a map whose
    // panorama is fixed to it. The upper layer goes in front of the hero
    // but where no character can ever be under it: `below`.
    let pieces_front = match (&request.pieces, panorama.as_mut()) {
        (Some(pieces), Some(p)) if !p.none_first && crate::map_pictures::fixed_to_map(p, size) => {
            let never_covered: BTreeSet<usize> = request.below.iter().copied().collect();
            // The same pieces and layers into each one the map can show: what
            // they put in front of the hero is theirs, and so the same.
            let mut front = None;
            let mut folded = None;
            for full in p.wholes() {
                let mut whole = full.crop(0, 0, size.0, size.1);
                let mut under = Layers {
                    lower: layers.lower.clone(),
                    upper: layers.upper.clone(),
                    variants: layers.variants.clone(),
                };
                front = crate::pieces::fold(
                    &mut whole,
                    &mut under,
                    pieces,
                    drawn.width,
                    &never_covered,
                );
                folded = Some(under);
                // Back into the panorama, keeping what lies past the map.
                for y in 0..size.1.min(full.height) {
                    for x in 0..size.0.min(full.width) {
                        let k = (y * full.width + x) * 4;
                        let w = (y * size.0 + x) * 4;
                        full.rgba[k..k + 4].copy_from_slice(&whole.rgba[w..w + 4]);
                    }
                }
            }
            // Emptied: everything is in the panoramas.
            if let Some(empty) = folded {
                layers = empty;
            }
            p.cut_again();
            front
        }
        _ => None,
    };
    // Above everything, as RM2k draws pictures. Not into a picture a
    // `ChangePBG` names in a map without a panorama of its own: there they
    // are drawn into the map, as they were before those were carried.
    let alike = crate::map_pictures::alike(game, id, size, &layers, panorama.as_ref())?;
    let into = panorama.as_mut().filter(|p| !p.none_first && !p.veil);
    let front =
        crate::map_pictures::compose(game, id, &game.map_pictures, size, &mut layers, into)?;
    // In front of the hero, what either puts there.
    let front = match (front, pieces_front) {
        (Some(mut a), Some(b)) => {
            for (x, y) in a.iter_mut().zip(b) {
                *x |= y;
            }
            Some(a)
        }
        (a, b) => a.or(b),
    };
    // Last, over what was drawn into both, as RM2k stacks them: see
    // [`lower_cells`].
    let lowered = lower_cells(&mut layers, drawn.width, &request.below);
    // And the walls the caller left out of the map's events: the same, an
    // event on the hero's layer that is not in the table any more.
    let walls = game.walls.get(&id).map_or(&[][..], Vec::as_slice);
    let blocked: Vec<usize> = request
        .decor
        .iter()
        .filter(|d| d.blocks())
        .map(|d| d.y as usize * drawn.width + d.x as usize)
        // And the pieces that are no events any more, the same way.
        .chain(
            request
                .pieces
                .iter()
                .flatten()
                .filter(|p| p.gone && p.blocks())
                .map(|p| p.y as usize * drawn.width + p.x as usize),
        )
        .chain(
            walls
                .iter()
                .filter(|&&(x, y)| x < drawn.width && y < drawn.height)
                .map(|&(x, y)| y * drawn.width + x),
        )
        .collect();
    // Under a veil, flattened over black before the fusion: see
    // `Drawn::veil_upper`.
    let veil = panorama.as_ref().is_some_and(|p| p.veil);
    let mut veil_upper = None;
    let mut veil_layers = None;
    let over_mode1 = request
        .panorama
        .as_ref()
        .is_some_and(|b| b.under_the_veil == UnderTheVeil::Mode1);
    if veil {
        (layers, veil_upper, veil_layers) = under_a_veil(layers, over_mode1);
    }
    let unfused = request.fuse_tiles.map(|_| layers.lower.clone());
    let fused = request.fuse_tiles.map_or(0, |max| {
        crate::background::fuse::fuse_lower(&mut layers, max)
    });
    // The cells a `TileSubstitution` will need and the map does not draw,
    // in rows of their own below it: see `Drawn::extended`.
    let extra = &request.extra;
    let posed = &request.posed;
    let mut posed_at = 0;
    let extended = if extra.is_empty() && posed.is_empty() {
        None
    } else {
        let mut map = drawn.clone();
        let rows = extra.len().div_ceil(map.width);
        for k in 0..rows * map.width {
            let (l, u) = extra[k.min(extra.len() - 1)];
            map.lower_layer.push(i64::from(l));
            map.upper_layer.push(i64::from(u));
        }
        map.height += rows;
        // And a cell per pose of a still event drawn into the background,
        // with the tiles of the cell it stands on: see [`crate::posed`].
        posed_at = map.width * map.height;
        let mut below = request.below.clone();
        let posed_rows = posed.len().div_ceil(map.width);
        for k in 0..posed_rows * map.width {
            let (cell, _) = &posed[k.min(posed.len() - 1)];
            map.lower_layer.push(drawn.lower_layer[*cell]);
            map.upper_layer.push(drawn.upper_layer[*cell]);
            // Lowered like the cell it copies, or its block would put back
            // above what the map's cell draws below.
            if request.below.contains(cell) {
                below.push(posed_at + k);
            }
        }
        map.height += posed_rows;
        let mut layers = if over_panorama {
            map.render_over_panorama(&atlas)?
        } else {
            map.render(&atlas)?
        };
        crate::decor::compose(&mut layers, &request.decor);
        crate::posed::compose_spills(&mut layers, map.width, &request.spills);
        crate::posed::compose(&mut layers, map.width, posed_at, posed);
        // The map's pictures over it, as over the map without the rows,
        // unless the panorama has them. The rows go without: what a
        // substitution swaps under a picture is not known by its tiles.
        let theirs = (panorama.as_ref()).is_some_and(|p| {
            !p.none_first && !p.veil && crate::map_pictures::fixed_to_map(p, size)
        });
        if !theirs {
            crate::map_pictures::compose(game, id, &game.map_pictures, size, &mut layers, None)?;
        }
        lower_cells(&mut layers, map.width, &below);
        if veil {
            (layers, veil_upper, veil_layers) = under_a_veil(layers, over_mode1);
        }
        // Fused the same as the map, so that its cells are the map's: they
        // are what the blocks are made of, see `blocks`.
        if let Some(max) = request.fuse_tiles {
            crate::background::fuse::fuse_lower(&mut layers, max);
        }
        Some((map, layers))
    };
    // The shades, at the size of what is converted: the map's, or with its
    // extension's rows below, where they draw nothing.
    let size = &extended.as_ref().map_or(&layers, |(_, l)| l).lower;
    let (w, h) = (size.width, size.height);
    let shade = crate::decor::shades(&request.decor, w, h);
    Ok(Drawn {
        shade,
        map: drawn,
        chipset,
        layers,
        fused,
        fused_first: false,
        unfused,
        panorama,
        extended,
        blocked,
        front,
        alike,
        lowered,
        posed_at,
        veil_upper,
        veil_layers,
    })
}

/// What [`below`] and [`standing`] are keyed by: the dump, the map, what
/// the cartridge says of its reach and where the hero can start.
type ReachKey = (
    std::path::PathBuf,
    i32,
    crate::request::Reach,
    Vec<(i32, i32)>,
);

/// What [`below`] and [`standing`] already answered **in this map's
/// conversion**: [`forget`] empties it, and [`crate::map::convert`] calls it
/// on entry.
///
/// The key does not say which ChipSet the map is read with, so kept from one
/// conversion to the next it would answer a ChipSet variant of the map —the
/// same map, reach and starts, read with another ChipSet's passability, see
/// `chipsets` in the request— with the cells of the map's own. As a process
/// the stage got it fresh for each map; as a function, a converter converts
/// every map in one process, each on one of its threads, hence one per
/// thread.
#[derive(Default)]
struct Memos {
    below: Vec<(ReachKey, Vec<usize>)>,
    standing: Vec<(ReachKey, Option<Vec<rm2k_rules::reach::Standing>>)>,
}

thread_local! {
    static MEMOS: std::cell::RefCell<Memos> = std::cell::RefCell::new(Memos::default());
}

/// Empties [`Memos`]: what a map's conversion answered is not another's.
pub fn forget() {
    MEMOS.with_borrow_mut(|m| *m = Memos::default());
    crate::background::forget_reductions();
}

/// The cells of map `raw` whose tiles above the hero can go below: those
/// no character can ever cover —`rm2k_rules::reach::covered`, with the
/// common events and what `reach` adds—, but for a cell with a tile a
/// substitution names, whose block is swapped by tile and has to be the
/// same everywhere —see `blocks::Map::apart`—. `starts` are where the hero
/// can start if the cartridge boots on the map.
///
/// What is drawn above the hero where nothing passes under it looks the
/// same drawn below, and below it is in the background: the layer above
/// keeps only what someone can walk behind. A window without a background
/// takes that layer on its lines —the book's divergence "The window without
/// a background does not cover the characters"—, and with less in it, less
/// goes black there; Zounds' caves, whose ceilings are tiles above the hero
/// over nothing, went black whole.
pub fn below(
    game: &Game,
    raw: &ditto::schema::Map,
    flags: &[u8],
    reach: &crate::request::Reach,
    request: &crate::map::MapRequest,
    starts: &[(i32, i32)],
) -> Result<Vec<usize>> {
    // The conversion asks again for each mode it tries: the answer is the
    // same, and on the biggest maps it takes seconds. See [`Memos`].
    let key: ReachKey = (
        game.data.clone(),
        request.map,
        reach.clone(),
        starts.to_vec(),
    );
    let known = MEMOS.with_borrow(|m| {
        m.below
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, cells)| cells.clone())
    });
    if let Some(cells) = known {
        return Ok(cells);
    }
    let mut commands = game.common_commands()?;
    commands.extend(reach.commands.iter().cloned());
    let entries = reach.entries.as_ref().map(|e| {
        let mut e = e.clone();
        e.extend_from_slice(starts);
        e
    });
    let sail = sail(game, raw, &reach.vehicles)?;
    let covered = rm2k_rules::reach::covered(
        request.map,
        raw,
        flags,
        &commands,
        rm2k_rules::reach::Outside {
            entries: entries.as_deref(),
            any_open: reach.any_open,
            sail: &sail,
            off: reach.off.as_deref(),
        },
    );
    let apart = crate::substitutions::apart(&request.substitutions, &request.common_substitutions);
    let cells: Vec<usize> = covered
        .iter()
        .enumerate()
        .filter(|&(at, &c)| {
            let l = i32::from(raw.lower_layer.get(at).copied().unwrap_or(0));
            let u = i32::from(raw.upper_layer.get(at).copied().unwrap_or(10000));
            !c && (rm2k_rules::passability::lower_above(flags, l)
                || rm2k_rules::passability::upper_above(flags, u))
                && !apart.contains(&l)
                && !apart.contains(&u)
        })
        .map(|(at, _)| at)
        .collect();
    MEMOS.with_borrow_mut(|m| m.below.push((key, cells.clone())));
    Ok(cells)
}

/// Where each character's feet can be on map `raw` —see
/// `rm2k_rules::reach::standing`—, from what the caller knows: the same as
/// [`below`] reads. `None` if someone can be anywhere.
pub fn standing(
    game: &Game,
    raw: &ditto::schema::Map,
    flags: &[u8],
    reach: &crate::request::Reach,
    request: &crate::map::MapRequest,
    starts: &[(i32, i32)],
) -> Result<Option<Vec<rm2k_rules::reach::Standing>>> {
    // Asked again for each mode, as [`below`] is.
    let key: ReachKey = (
        game.data.clone(),
        request.map,
        reach.clone(),
        starts.to_vec(),
    );
    let known = MEMOS.with_borrow(|m| {
        m.standing
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, done)| done.clone())
    });
    if let Some(done) = known {
        return Ok(done);
    }
    let mut commands = game.common_commands()?;
    commands.extend(reach.commands.iter().cloned());
    let entries = reach.entries.as_ref().map(|e| {
        let mut e = e.clone();
        e.extend_from_slice(starts);
        e
    });
    let sail = sail(game, raw, &reach.vehicles)?;
    let done = rm2k_rules::reach::standing(
        request.map,
        raw,
        flags,
        &commands,
        rm2k_rules::reach::Outside {
            entries: entries.as_deref(),
            any_open: reach.any_open,
            sail: &sail,
            off: reach.off.as_deref(),
        },
    );
    MEMOS.with_borrow_mut(|m| m.standing.push((key, done.clone())));
    Ok(done)
}

/// The cells of `raw` a boat or a ship of `vehicles` can carry the hero
/// over: those whose terrain lets it through.
fn sail(game: &Game, raw: &ditto::schema::Map, vehicles: &[String]) -> Result<Vec<bool>> {
    let (boat, ship) = (
        vehicles.iter().any(|v| v == "boat"),
        vehicles.iter().any(|v| v == "ship"),
    );
    if !boat && !ship {
        return Ok(Vec::new());
    }
    let chipset = game.chipset(raw.chipset_id)?;
    let terrains = game.terrains()?;
    Ok(raw
        .lower_layer
        .iter()
        .map(|&l| {
            let t = terrain_of(&chipset, i32::from(l));
            terrains
                .iter()
                .find(|x| x.id == t)
                .is_some_and(|x| (boat && x.boat_pass) || (ship && x.ship_pass))
        })
        .collect())
}

/// Draws what the layer above has on those of `cells` with nothing under it
/// over the layer below —over each of its drawings— and leaves it empty
/// there; the cells it drew. A cell's tiles stack as RM2k stacks them —its
/// two tiles below the hero, then its two above—, so the map looks the
/// same: only nothing can go between them any more.
///
/// **Only a cell where the layer below shows nothing through the tile
/// above**: black, or the panorama's hole. There the background's new cell
/// is the tile above alone, as many distinct ones as the layer above had,
/// and the cell's block is still one per tile above. Over something drawn
/// —a roof's edge over grass— every pair would be a cell of its own, and on
/// 2026-11-02 that took A Blurred Line past its cartridge. It is also where
/// it is seen: over nothing, the window without a background leaves the
/// cell black; over grass, grass.
fn lower_cells(layers: &mut Layers, width: usize, cells: &[usize]) -> Vec<usize> {
    const T: usize = rm2k_rules::chipset::TILE as usize;
    let stride = layers.upper.width;
    let nothing = |px: &[u8]| px[3] == 0 || px[..3] == [0, 0, 0];
    let mut done = Vec::new();
    for &c in cells {
        let (x0, y0) = (c % width * T, c / width * T);
        let under_nothing = (y0..y0 + T).all(|y| {
            (x0..x0 + T).all(|x| {
                let at = (y * stride + x) * 4;
                layers.upper.rgba.get(at + 3).is_none_or(|&a| a == 255)
                    || std::iter::once(&layers.lower)
                        .chain(layers.variants.iter().flat_map(|(_, d)| d.iter()))
                        .all(|p| p.rgba.get(at..at + 4).is_none_or(nothing))
            })
        });
        if !under_nothing {
            continue;
        }
        done.push(c);
        for y in y0..y0 + T {
            for x in x0..x0 + T {
                let at = (y * stride + x) * 4;
                let Some(px) = layers.upper.rgba.get(at..at + 4) else {
                    continue;
                };
                let px = [px[0], px[1], px[2], px[3]];
                if px[3] == 0 {
                    continue;
                }
                let below = std::iter::once(&mut layers.lower)
                    .chain(layers.variants.iter_mut().flat_map(|(_, d)| d.iter_mut()));
                for picture in below {
                    let dst = &mut picture.rgba[at..at + 4];
                    let a = u32::from(px[3]);
                    for k in 0..3 {
                        dst[k] =
                            ((u32::from(px[k]) * a + u32::from(dst[k]) * (255 - a)) / 255) as u8;
                    }
                    dst[3] = (a + u32::from(dst[3]) * (255 - a) / 255) as u8;
                }
                layers.upper.rgba[at..at + 4].copy_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    done
}

/// The two layers converted, with the panorama if the map shows it, and
/// how it shows it.
///
/// **The way is the map's and the panorama's to say**, and nobody else's:
/// the same game gives the same ways. In order —see [`Way`]—:
///
/// 1. if the layer behind the hero covers it everywhere, it is hidden;
/// 2. if it does not move against the map —a map no bigger than RM2k's
///    screen, which RM2k's camera never scrolls, and no scrolling of its
///    own—, or nobody can tell, being of a single colour
///    ([`Panorama::flat`]), it is baked into the background;
/// 3. if the map draws nothing above the hero, mode 3;
/// 4. if it does, flattened if that puts little on the wrong side of the
///    hero ([`ABOVE_LOST_MAX`]), and mode 1 if it puts more.
///
/// A way that does not fit —more tiles than any layout leaves— gives way
/// to the next that can: baked to the moving ones, mode 1 and flattened to
/// each other, and any of them to black, the map as it was before there
/// were panoramas. A way the request forces is that one, or the error.
pub fn convert(drawn: &Drawn, request: &LayersRequest) -> Result<Converted> {
    let mut done = convert_ways(drawn, request)?;
    under_the_letters(drawn, request, &mut done);
    // A mask's objects go behind the map's layer, so it has to be all in one
    // the objects of priority 0 are behind: BG1, and not a panorama's BG2 or
    // BG3.
    let one_layer = matches!(
        done.way,
        None | Some(Way::Baked | Way::Painted | Way::Hidden)
    );
    done.alike = drawn.alike.iter().map(|&a| a && one_layer).collect();
    // What the map's pictures put in front of the hero, by the priority of
    // the panorama's cells: only in mode 3, where it is BG2. In any other
    // way they are only drawn into the map.
    if let Some(front) = &drawn.front {
        let width = drawn.map.width * 16;
        done.in_front = Some(match (done.way, done.panorama.as_mut()) {
            (Some(Way::Mode3), Some(p)) => {
                // The same cells in the ones it is swapped for, less those of
                // the pictures that are not drawn into each.
                let extras = drawn.panorama.iter().flat_map(|p| &p.extras);
                for (q, extra) in p.extras.iter_mut().zip(extras) {
                    if let Ok(q) = q {
                        let front = extra.front.as_ref().unwrap_or(front);
                        crate::map_pictures::raise(&mut q.tilemap, front, width);
                    }
                }
                crate::map_pictures::raise(&mut p.tilemap, front, width)
            }
            // Already done, with the edges exact: see `painted`.
            (Some(Way::Painted), _) => done.in_front.unwrap_or((0, 0)),
            _ => {
                let total = front.iter().filter(|&&f| f).count();
                (total, total)
            }
        });
    }
    // The pictures its `ChangePBG`s name that it does not carry, and why.
    if let Some(p) = &drawn.panorama {
        let layered = on_a_layer(&done);
        for (k, extra) in p.extras.iter().enumerate() {
            let why = match done.panorama.as_ref().and_then(|q| q.extras.get(k)) {
                Some(Ok(_)) => continue,
                Some(Err(why)) => why.clone(),
                None if layered || done.way == Some(Way::Painted) => {
                    done.extras_left.clone().unwrap_or_default()
                }
                None => format!(
                    "its panorama goes {}, which has no layer of its own to swap",
                    done.way.map_or("nowhere", Way::name)
                ),
            };
            done.dropped.push((extra.name.clone(), why));
        }
        done.unseen = done.way == Some(Way::Hidden);
    }
    Ok(done)
}

/// What is done where a box without a background has the panorama behind
/// its letters and the panorama is BG2, which they are too: the map and the
/// panorama go as [`one_picture`] if that is no farther from what RM2k draws
/// than showing it apart; and if not, which boxes, in
/// [`Converted::texts_over`]. See [`crate::text_over`].
fn under_the_letters(drawn: &Drawn, request: &LayersRequest, done: &mut Converted) {
    let (Some(p), Some(budget)) = (&drawn.panorama, &request.panorama) else {
        return;
    };
    let in_bg2 = matches!(done.way, Some(Way::Mode3 | Way::Flattened | Way::Veiled));
    if budget.texts.is_empty() || p.veil || !in_bg2 {
        return;
    }
    let (lower, upper) = (&drawn.layers.lower, &drawn.layers.upper);
    let holes = crate::text_over::Holes::of(drawn.map.width * 2, drawn.map.height * 2, |x, y| {
        (0..64).any(|i| {
            let at = ((x * 8 + i % 8) as i64, (y * 8 + i / 8) as i64);
            lower.get(at.0, at.1)[3] == 0 && upper.get(at.0, at.1)[3] == 0
        })
    });
    // What `bg2_place` in the runtime's `message_beside.s` can carry.
    let still = p.auto == (0, 0) && p.changed_loops == (false, false);
    let beside = still && done.way != Some(Way::Veiled);
    let hero = budget.hero.as_ref();
    let places = crate::text_over::places(&budget.texts, &holes, beside, hero, budget.loops);
    if places.iter().all(|&at| at == 0) {
        return;
    }
    // Nor under a veil, which goes over a panorama's layer or over black, and
    // not over a baked one: see `draw_converted`.
    if budget.way.is_none() && budget.veil.is_none() && !budget.apart {
        match one_picture(drawn, request, p, budget) {
            Ok(mut one) => {
                let (apart, together) = (shown_far(drawn, done), shown_far(drawn, &one));
                let far = format!(
                    "{together:.2} from the game's own drawing as one picture with the map, {} \
                     tiles fused, and {apart:.2} apart",
                    one.fused
                );
                if together <= apart {
                    one.tried = std::mem::take(&mut done.tried);
                    one.tried.push(format!(
                        "{}: it is behind a message without its background; {far}",
                        done.way.map_or("", Way::name)
                    ));
                    *done = one;
                    return;
                }
                done.tried.push(format!(
                    "baked, behind a message without its background: {far}"
                ));
            }
            Err(why) => done.tried.push(format!(
                "baked, behind a message without its background: {why}"
            )),
        }
    }
    done.texts_over = places;
}

/// The map with its panorama drawn into it, at any size: [`Way::Baked`] for
/// a panorama that is fixed to a map RM2k's camera moves over too, and with
/// the cells most alike fused if it takes more tiles than any layout gives.
/// Why not, if it cannot be one.
fn one_picture(
    drawn: &Drawn,
    request: &LayersRequest,
    p: &Panorama,
    budget: &crate::request::PanoramaBudget,
) -> std::result::Result<Converted, String> {
    let size = (drawn.map.width * 16, drawn.map.height * 16);
    if p.none_first || p.changes || !p.extras.is_empty() || p.extras_left.is_some() {
        return Err("a page changes it".to_string());
    }
    if !crate::map_pictures::fixed_to_map(p, size) {
        return Err("it moves against the map".to_string());
    }
    if drawn.front.is_some() {
        return Err("the map's pictures are drawn into it".to_string());
    }
    // The rows a substitution's blocks are made of are drawn over nothing in
    // particular: baked, they would show the panorama of another cell.
    if !request.extra.is_empty() {
        return Err("a `TileSubstitution` needs cells the map does not draw".to_string());
    }
    let rows = drawn.extended.as_ref().map_or(&drawn.layers, |(_, l)| l);
    // At 4 bits a tile takes half, and what a tilemap entry names is the end.
    let most = if request.four_bits {
        crate::background::layers::MAX_TILES
    } else {
        budget.baked
    };
    let mut most = request.fuse_tiles.map_or(most, |asked| asked.min(most));
    let whole = baked(rows, &p.whole);
    // The fusion's count is not the console's to the tile —Voodoo keeps a
    // blank one—, so it is asked for as many fewer as it was over by: see
    // `fused_to_fit` in `map.rs`.
    let (done, fused) = loop {
        let mut layers = Layers {
            lower: whole.lower.clone(),
            upper: whole.upper.clone(),
            variants: whole.variants.clone(),
        };
        let fused = crate::background::fuse::fuse_lower(&mut layers, most);
        let done = plain(&layers, request).map_err(|e| e.to_string())?;
        let spent = done.background.tiles.len() / 64;
        if spent <= budget.baked {
            break (done, fused);
        }
        let over = spent - budget.baked;
        if over >= most {
            return Err(format!(
                "the background spends {spent} tiles and the most it can get is {}",
                budget.baked
            ));
        }
        most -= over;
    };
    Ok(Converted {
        way: Some(Way::Baked),
        fused,
        ..done
    })
}

/// How far what the player sees of the map is from RM2k's drawing of it, as
/// [`seen_loss`] measures it, with the panorama where the map draws nothing:
/// only for one that is fixed to the map.
fn shown_far(drawn: &Drawn, done: &Converted) -> f64 {
    let shown = |name: &str| done.pictures.iter().find(|p| p.name == name);
    let entry = |name: &str, x: usize, y: usize| {
        let p = &shown(name)?.picture;
        let i = p.pixels[(y % p.height) * p.width + x % p.width];
        (i != 0).then(|| p.colors[i as usize]).flatten()
    };
    let whole = drawn.panorama.as_ref().map(|p| &p.whole);
    let lower = drawn.unfused.as_ref().unwrap_or(&drawn.layers.lower);
    let (width, height) = (drawn.map.width * 16, drawn.map.height * 16);
    let mut sum = 0i64;
    for y in 0..height {
        for x in 0..width {
            let at = (x as i64, y as i64);
            let own = [drawn.layers.upper.get(at.0, at.1), lower.get(at.0, at.1)]
                .into_iter()
                .find(|px| px[3] != 0)
                .or_else(|| whole.map(|w| w.get((x % w.width) as i64, (y % w.height) as i64)))
                .unwrap_or(BLACK);
            let (r, g, b) = entry("above", x, y)
                .or_else(|| entry("background", x, y))
                .or_else(|| entry("panorama", x, y))
                .unwrap_or_default();
            sum += adeleine::lab_distance([own[0] >> 3, own[1] >> 3, own[2] >> 3], [r, g, b]);
        }
    }
    sum as f64 / 100.0 / (width * height).max(1) as f64
}

/// Whether the map shows its panorama on a layer of its own.
fn on_a_layer(done: &Converted) -> bool {
    matches!(done.way, Some(Way::Mode3 | Way::Flattened | Way::Mode1))
}

/// [`draw`] and [`convert`]. A map without a panorama of its own whose
/// `ChangePBG`s name some gets a layer for them if a way gives it one;
/// if not, it is drawn and converted as it was before those were carried,
/// and the pictures go in [`Converted::dropped`].
///
/// And a map whose own panorama goes hidden, with a veil in the request,
/// is drawn again as one without a panorama, under the veil: the panorama
/// is never seen and leaves BG2 free, which the veil takes —Vampires
/// Dawn's Schauerwald, map 8—. Any other way keeps the panorama, and the
/// veil is not drawn: mode 3 and flattened put the panorama in BG2; mode
/// 1 and painted put the map in mode 1's layers, and the veil is mode 3's
/// BG2; baked and black leave BG2 to the map's layer above, but the veil
/// flattens the map over black, and over a baked panorama, or on a map
/// whose panorama fits no layer, that is a way of its own nobody has
/// built —no game asks for it—. The caller says so, from `unseen`.
///
/// A map whose own panorama goes on a layer of its own —mode 3, flattened
/// or mode 1—, with a veil in the request, goes [`Way::Veiled`] instead if
/// it fits: the panorama, the map and the veil, each in a layer of mode 1.
/// If not, it goes as it would, and the veil is left out; why is in
/// [`Converted::tried`], as `veiled: …`.
///
/// A way for a veil's map —[`UnderTheVeil`]— asked of a map that ends up
/// without one as its panorama —none, or its own panorama seen— is the
/// caller's mistake, and an error rather than ignored. Said here and not
/// in [`convert`], which sees a map whose own panorama goes hidden first
/// with that panorama, and only then without it, under the veil.
pub fn draw_converted(game: &Game, request: &LayersRequest) -> Result<(Drawn, Converted)> {
    let (mut drawn, mut done) = match draw_converted_ways(game, request) {
        Err(why) if why.does_not_fit && request.fuse_tiles.is_none() => {
            fused_first(game, request, why)?
        }
        answer => answer?,
    };
    drawn.fused += done.fused;
    if done.way == Some(Way::Veiled) {
        under_the_letters(&drawn, request, &mut done);
    }
    if request.fuse_tiles.is_some() || request.four_bits || drawn.fused > 0 {
        done.seen_loss = seen_loss(&drawn, &done);
    }
    let asked = request
        .panorama
        .as_ref()
        .is_some_and(|b| b.under_the_veil != UnderTheVeil::Flattened);
    if asked && !drawn.panorama.as_ref().is_some_and(|p| p.veil) {
        return Err(Bad::new(format!(
            "map {}: asked for its veil over mode 1, and it has no veil",
            request.map
        )));
    }
    Ok((drawn, done))
}

/// A map that converts in no way, `why`, with its ground fused first to
/// [`FUSE_FIRST`] tiles: past the 1024 a tilemap entry names there is no
/// conversion to weigh against the layouts, and with this one the map goes on
/// as any other, whose ground is fused from the start to what its layout
/// leaves —`fused_to_fit` in `map.rs`— if nothing else makes it fit. The same
/// step [`veil_way`] takes under a veil. `why` again if it is not the tiles
/// it has too many of.
fn fused_first(game: &Game, request: &LayersRequest, why: Bad) -> Result<(Drawn, Converted)> {
    let fewer = LayersRequest {
        fuse_tiles: Some(FUSE_FIRST),
        ..request.clone()
    };
    match draw_converted_ways(game, &fewer) {
        Ok((mut drawn, done)) if drawn.fused + done.fused > 0 => {
            drawn.fused_first = true;
            Ok((drawn, done))
        }
        Ok(_) => Err(why.having_tried(
            Strategy::Fused.slug(),
            "it is not its tiles it has too many of: none could be fused",
        )),
        Err(again) => {
            let mut both =
                Bad::does_not_fit(format!("{why}; fused to {FUSE_FIRST} tiles, {again}"));
            both.tried = why.tried;
            Err(both.having_tried(
                Strategy::Fused.slug(),
                format!("fused to {FUSE_FIRST} tiles, {again}"),
            ))
        }
    }
}

/// How far what the player sees of the map is from the game's own drawing of
/// it: over its pixels, the mean of the squared distance in CIE Lab
/// (CIE76), the layer above over the ground. What the ground is without the
/// fusion is the game's, so it counts what the fusion loses as it counts
/// what the palettes do, by the same measure. `None` for a map with
/// something on a third layer or a panorama in BG2, which is not compared;
/// with one drawn into it, [`shown_far`].
///
/// Only the map as it stands: not the rows of its extension, nor the
/// animation's other drawings. A pixel the ground leaves to a panorama is
/// not counted.
fn seen_loss(drawn: &Drawn, done: &Converted) -> Option<f64> {
    if done.panorama.is_some() || done.shade.is_some() {
        return None;
    }
    if done.way == Some(Way::Baked) {
        return Some(shown_far(drawn, done));
    }
    let shown = |name: &str| done.pictures.iter().find(|p| p.name == name);
    let (ground, above) = (&shown("background")?.picture, &shown("above")?.picture);
    let lower = drawn.unfused.as_ref().unwrap_or(&drawn.layers.lower);
    let upper = &drawn.layers.upper;
    let (mut sum, mut pixels) = (0i64, 0u64);
    // The rows are the map's first ones, as wide.
    for (i, (low, up)) in lower
        .rgba
        .chunks_exact(4)
        .zip(upper.rgba.chunks_exact(4))
        .enumerate()
    {
        let own = if up[3] != 0 { up } else { low };
        if own[3] == 0 {
            continue;
        }
        let picture = if above.pixels[i] != 0 { above } else { ground };
        let (r, g, b) = picture.colors[picture.pixels[i] as usize].unwrap_or_default();
        sum += adeleine::lab_distance([own[0] >> 3, own[1] >> 3, own[2] >> 3], [r, g, b]);
        pixels += 1;
    }
    // `lab_distance` counts in tenths, squared.
    (pixels > 0).then(|| sum as f64 / 100.0 / pixels as f64)
}

/// The map's two layers with no panorama on a layer of its own: in mode 3,
/// or, if the request says so, in mode 1 with the ground at 4 bits.
fn plain(layers: &Layers, request: &LayersRequest) -> crate::background::Result<Converted> {
    if request.four_bits {
        crate::background::mode1::ground(layers, request.window_colors)
    } else {
        crate::background::convert_with(layers, request.window_colors, None)
    }
}

/// [`draw_converted`], each way.
fn draw_converted_ways(game: &Game, request: &LayersRequest) -> Result<(Drawn, Converted)> {
    if request.panorama.as_ref().and_then(|b| b.way) == Some(Way::Veiled) {
        let drawn = draw(game, request)?;
        let done = veiled(&drawn, request).map_err(|why| {
            Bad::new(format!(
                "map {}: its panorama can't go veiled: {why}",
                request.map
            ))
        })?;
        return Ok((drawn, done));
    }
    let (drawn, mut converted) = draw_converted_own(game, request)?;
    let veiled_asked = request.panorama.as_ref().is_some_and(|b| b.veil.is_some());
    let own = drawn
        .panorama
        .as_ref()
        .is_some_and(|p| !p.veil && !p.none_first);
    if veiled_asked
        && own
        && on_a_layer(&converted)
        && request.panorama.as_ref().is_some_and(|b| b.way.is_none())
    {
        match veiled(&drawn, request) {
            Ok(done) => return Ok((drawn, done)),
            Err(why) => converted.tried.push(format!("veiled: {why}")),
        }
    }
    if !(veiled_asked && own && converted.way == Some(Way::Hidden)) {
        return Ok((drawn, converted));
    }
    let drawn = draw_with(game, request, false, false)?;
    let mut under_veil = convert(&drawn, request)?;
    // What the hidden panorama dropped, and that it is never seen: a
    // `ChangePBG` there still loses nothing.
    under_veil.dropped = converted.dropped;
    under_veil.unseen = true;
    Ok((drawn, under_veil))
}

/// [`draw_converted`] with the map's own panorama, if it has one.
fn draw_converted_own(game: &Game, request: &LayersRequest) -> Result<(Drawn, Converted)> {
    let drawn = draw(game, request)?;
    let Some(p) = drawn.panorama.as_ref().filter(|p| p.none_first) else {
        let converted = convert(&drawn, request)?;
        return Ok((drawn, converted));
    };
    let mut names = vec![p.name.clone()];
    names.extend(p.extras.iter().map(|e| e.name.clone()));
    let (why, unseen) = match convert(&drawn, request) {
        Ok(done) if on_a_layer(&done) => return Ok((drawn, done)),
        Ok(done) => (
            format!(
                "its panorama would go {}, which has no layer of its own to swap",
                done.way.map_or("nowhere", Way::name)
            ),
            done.unseen,
        ),
        Err(e) => (e.to_string(), false),
    };
    let drawn = draw_with(game, request, false, true)?;
    let mut converted = convert(&drawn, request)?;
    converted.dropped = names.into_iter().map(|n| (n, why.clone())).collect();
    converted.unseen = unseen;
    Ok((drawn, converted))
}

fn convert_ways(drawn: &Drawn, request: &LayersRequest) -> Result<Converted> {
    if let Some(shade) = &drawn.shade {
        return shaded(drawn, request, shade).map_err(|why| {
            Bad::new(format!(
                "map {}: its shades can't go in BG3: {why}",
                request.map
            ))
        });
    }
    let (Some(p), Some(budget)) = (&drawn.panorama, &request.panorama) else {
        // With the rows its substitutions need, if it has them: they are cut
        // off again in `blocks`.
        return Ok(plain(
            drawn.extended.as_ref().map_or(&drawn.layers, |(_, l)| l),
            request,
        )?);
    };
    let wc = request.window_colors;
    if p.veil {
        return veil_way(drawn, request, p, budget);
    }
    let attempt = |way: Way| -> std::result::Result<Converted, String> {
        let done = match way {
            // Hidden, the map is drawn as one without a panorama, with the
            // rows of its extension: they are cut off again in `blocks`.
            Way::Hidden => plain(
                &on_black(drawn.extended.as_ref().map_or(&drawn.layers, |(_, l)| l)),
                request,
            ),
            Way::Black => plain(&on_black(&drawn.layers), request),
            // Only with a veil, which `draw_converted` decides.
            Way::Veiled => {
                return Err("it goes veiled only under a veil: see `draw_converted`".to_string())
            }
            Way::Painted => {
                // The layer above's tiles the layout leaves: the roofs' edges.
                let above = budget.of_mode(4).map(|l| l.above).max().unwrap_or(1);
                return painted(drawn, p, wc, above);
            }
            Way::Baked => {
                // With the rows of the still events' poses, if there are any
                // and no substitution's: the panorama is drawn under them at
                // their place, not at the event's cell, and the cells they
                // copy hide it whole —see `posed_events` in `map.rs`—, which
                // a substitution's rows do not. A flat one is the same at any
                // place, so there the rows always go. `blocks` cuts them off
                // again.
                let rows = drawn
                    .extended
                    .as_ref()
                    .filter(|_| p.flat() || (!request.posed.is_empty() && request.extra.is_empty()))
                    .map_or(&drawn.layers, |(_, l)| l);
                let done = plain(&baked(rows, &p.whole), request).map_err(|e| e.to_string())?;
                if done.background.tiles.len() / 64 > budget.baked {
                    return Err(format!(
                        "baked, the background spends {} tiles and the most it can get is {}",
                        done.background.tiles.len() / 64,
                        budget.baked
                    ));
                }
                Ok(done)
            }
            Way::Mode3 | Way::Flattened | Way::Mode1 => {
                let (mode, number) = if way == Way::Mode1 {
                    (Mode::One, 1)
                } else {
                    (Mode::Three, 3)
                };
                // With the rows the substitutions need: always flattened,
                // which builds nothing out of halves, and in the other two
                // only if halves are not enough —see `extra_needed`—, or if
                // there are still events' poses in them —see
                // `crate::posed`—. `blocks` cuts them off again.
                let flat;
                let rows = drawn
                    .extended
                    .as_ref()
                    .filter(|_| {
                        way == Way::Flattened || request.extra_needed || !request.posed.is_empty()
                    })
                    .map_or(&drawn.layers, |(_, l)| l);
                let layers = if way == Way::Flattened {
                    flat = flattened(rows);
                    &flat
                } else {
                    rows
                };
                let with =
                    |extras: Vec<&picture::Picture>| -> std::result::Result<Converted, String> {
                        let mut why = format!("there is no layout for mode {number}");
                        for layout in budget.of_mode(number) {
                            let ask = crate::background::PanoramaAsk {
                                picture: &p.picture,
                                mode,
                                tiles: layout.panorama,
                                extras: extras.clone(),
                                dither: None,
                                checkered: budget.panorama_dither,
                                shade: false,
                            };
                            let done = crate::background::convert_with(layers, wc, Some(&ask))
                                .map_err(|e| e.to_string())?;
                            let spent = done.background.tiles.len() / 64;
                            if spent <= layout.background {
                                let mut done = Converted {
                                    way: Some(way),
                                    ..done
                                };
                                if way == Way::Flattened {
                                    let unflat =
                                        drawn.extended.as_ref().map_or(&drawn.layers, |(_, l)| l);
                                    done.above_lost = raise_above(&mut done, &unflat.upper).0;
                                }
                                return Ok(done);
                            }
                            why = format!(
                            "in mode {number} the background spends {spent} tiles and the layouts leave it {} at most",
                            layout.background.max(budget.of_mode(number).map(|l| l.background).max().unwrap_or(0))
                        );
                        }
                        Err(why)
                    };
                // With the other pictures its `ChangePBG`s name, which take
                // VRAM and colours from the same budget; and if they do not
                // fit, the map as it was without them.
                if p.extras.is_empty() || p.extras_left.is_some() {
                    return with(Vec::new()).map(|done| Converted {
                        extras_left: p.extras_left.clone(),
                        ..done
                    });
                }
                return match with(p.extras.iter().map(|e| &e.picture).collect()) {
                    Ok(done) => Ok(done),
                    Err(why) => with(Vec::new()).map(|done| Converted {
                        extras_left: Some(format!("with them, {why}")),
                        ..done
                    }),
                };
            }
        };
        done.map(|d| Converted {
            way: Some(way),
            ..d
        })
        .map_err(|e| e.to_string())
    };
    if let Some(way) = budget.way {
        return attempt(way)
            .map(|done| Converted {
                skipped: if way == Way::Black {
                    Vec::new()
                } else {
                    let why = format!("the project asks for {}, and no other is tried", way.name());
                    vec![(Way::Black, why)]
                },
                ..done
            })
            .map_err(|why| {
                Bad::new(format!(
                    "map {}: its panorama can't go {}: {why}",
                    request.map,
                    way.name()
                ))
            });
    }
    if !shows(&drawn.layers) {
        return attempt(Way::Hidden).map_err(Bad::does_not_fit);
    }
    let mut tried = Vec::new();
    // The ones left out from the start, each with why, for the report of a
    // map that does not fit: the ones after the way that goes are added at
    // the end.
    let mut skipped: Vec<(Way, String)> = Vec::new();
    let mut skip = |way: Way, why: &str| skipped.push((way, why.to_string()));
    let mut order = Vec::new();
    // Baked, what goes in front of the hero would be BG1's at priority 1,
    // which is in front of the message window too.
    // And a flat one —a sky of one colour— is the same wherever it moves: it
    // is the colour behind the map's tiles, with no tile nor layer of its own.
    // **Not the screen's backdrop**, entry 0 of colour memory, though it would
    // look the same: that entry is black behind the message window's lines,
    // and no tint reaches it, where RM2k tones a panorama as it tones the
    // tiles. Not under a veil, which takes the map over a panorama's layer or
    // over black, and not over a baked one: see `draw_converted`.
    if (still(drawn, p) || (p.flat() && budget.veil.is_none())) && drawn.front.is_none() {
        order.push(Way::Baked);
    } else {
        skip(
            Way::Baked,
            "the panorama moves against the map, or a picture stands before it",
        );
    }
    // Painted, if the project asks for it and the panorama is the map: before
    // the ways that group its cells, and after baked, whose 8 bits keep more
    // colours.
    if !budget.painted {
        skip(Way::Painted, "the project does not ask for it here");
    } else if paintable(drawn, p) {
        order.push(Way::Painted);
    } else {
        skip(
            Way::Painted,
            "the ChipSet draws on the map, or the panorama moves against it",
        );
    }
    let above = draws_above(&drawn.layers);
    if above {
        skip(
            Way::Mode3,
            "the map draws tiles above the hero, in the layer the panorama would take",
        );
    }
    if !above {
        for way in [Way::Flattened, Way::Mode1] {
            skip(way, "the map draws nothing above the hero to make room for");
        }
        order.push(Way::Mode3);
    } else if order.is_empty() {
        // Flattened first, kept only if it puts little on the wrong side of
        // the hero; then mode 1; then flattened anyway, if mode 1 does not
        // fit.
        match attempt(Way::Flattened) {
            Ok(mut done) if done.above_lost <= ABOVE_LOST_MAX => {
                done.tried = tried;
                skip(Way::Mode1, Way::NOT_NEEDED);
                skip(Way::Black, Way::NOT_NEEDED);
                done.skipped = skipped;
                return Ok(done);
            }
            Ok(done) => {
                tried.push(format!(
                    "flattened: {} pixels go to the wrong side of the hero, more than {ABOVE_LOST_MAX}",
                    done.above_lost
                ));
                order.extend([Way::Mode1, Way::Flattened]);
            }
            Err(why) => {
                tried.push(format!("flattened: {why}"));
                order.push(Way::Mode1);
            }
        }
    } else {
        order.extend([Way::Flattened, Way::Mode1]);
    }
    for (k, &way) in order.iter().enumerate() {
        match attempt(way) {
            Ok(mut done) => {
                done.tried = tried;
                let after = order[k + 1..].iter().copied().chain([Way::Black]);
                skipped.extend(after.map(|w| (w, Way::NOT_NEEDED.to_string())));
                done.skipped = skipped;
                return Ok(done);
            }
            Err(why) => tried.push(format!("{}: {why}", way.name())),
        }
    }
    let mut done = match attempt(Way::Black) {
        Ok(done) => done,
        Err(why) => {
            tried.push(format!("{}: {why}", Way::Black.name()));
            let tried = tried.iter().filter_map(|t| t.split_once(": "));
            return Err(
                tried.fold(Bad::does_not_fit(why.clone()), |bad, (way, why)| {
                    bad.having_tried(format!("panorama-{way}"), why)
                }),
            );
        }
    };
    done.tried = tried;
    done.skipped = skipped;
    Ok(done)
}

/// A veil's map: flattened, over black —BG1 opaque, so the veil behind it
/// is not seen while it is not up—, with the veil in BG2 as a panorama in
/// mode 3, in the first layout of the mode whose background it fits. **If
/// it fits none, the one that leaves the background most**, which is not a
/// fit: the map's conversion fuses the ground until it is, as for any map
/// —see `layouts_for` in `map.rs`—, since the layouts it is weighed against
/// are the panorama's. If the veil itself does not convert, the map goes
/// without it, as one with no panorama, and the answer says why.
fn veil_way(
    drawn: &Drawn,
    request: &LayersRequest,
    p: &Panorama,
    budget: &crate::request::PanoramaBudget,
) -> Result<Converted> {
    let wc = request.window_colors;
    match budget.under_the_veil {
        UnderTheVeil::Flattened => {}
        UnderTheVeil::Mode1 => {
            return veil_over_mode1(drawn, request, p, budget).map_err(|why| {
                Bad::new(format!(
                    "map {}: asked for its veil over mode 1, and {why}",
                    request.map
                ))
            });
        }
    }
    // Already flattened over black: see `Drawn::veil_upper`.
    let flat = drawn.extended.as_ref().map_or(&drawn.layers, |(_, l)| l);
    let upper = drawn
        .veil_upper
        .as_ref()
        .ok_or_else(|| Bad::new("a veil's map drawn without its layer above"))?;
    let mut layouts: Vec<_> = budget.of_mode(3).collect();
    let roomiest = layouts.iter().max_by_key(|l| l.background).copied();
    layouts.extend(roomiest);
    let attempt = |flat: &Layers| -> std::result::Result<Converted, String> {
        for (k, layout) in layouts.iter().enumerate() {
            let ask = crate::background::PanoramaAsk {
                picture: &p.picture,
                mode: Mode::Three,
                tiles: layout.panorama,
                extras: Vec::new(),
                // At 4 bits in BG2, where a dither has fifteen colours.
                dither: None,
                checkered: false,
                shade: false,
            };
            let done =
                crate::background::convert_with(flat, wc, Some(&ask)).map_err(|e| e.to_string())?;
            let last = k + 1 == layouts.len();
            if done.background.tiles.len() / 64 <= layout.background || last {
                let mut done = Converted {
                    way: Some(Way::Flattened),
                    ..done
                };
                done.above_lost = raise_above(&mut done, upper).0;
                return Ok(done);
            }
        }
        Err("there is no layout for mode 3".to_string())
    };
    // Flattened, a map can pass the 1024 tiles a tilemap entry names
    // before the conversion fuses its ground to a layout —Vampires Dawn's
    // map 179—: then it is fused to those first, and to the layout after,
    // as any map, by the conversion of the map.
    let why = match attempt(flat) {
        Ok(done) => return Ok(done),
        Err(why) if request.fuse_tiles.is_none() => {
            let mut fused = Layers {
                lower: flat.lower.clone(),
                upper: flat.upper.clone(),
                variants: flat.variants.clone(),
            };
            crate::background::fuse::fuse_lower(&mut fused, FUSE_FIRST);
            match attempt(&fused) {
                Ok(done) => return Ok(done),
                Err(again) => format!("{why}; fused to {FUSE_FIRST} tiles, {again}"),
            }
        }
        Err(why) => why,
    };
    // Without it the map is drawn as one with no panorama: the layer above
    // in BG2 again, as it was before flattening.
    let rows = drawn.extended.as_ref().map_or(&drawn.layers, |(_, l)| l);
    let unflat = rm2k_render::Layers {
        lower: rows.lower.clone(),
        upper: upper.clone(),
        variants: rows.variants.clone(),
    };
    let mut done = crate::background::convert_with(&unflat, wc, None)?;
    done.tried = vec![format!("veil: {why}")];
    Ok(done)
}

/// [`UnderTheVeil::Mode1`]: a veil's map in mode 1, the ground at 4 bits
/// in BG1, the layer above at 4 bits in BG2 —a background of its own, so
/// what goes above the hero is drawn to the pixel—, and the veil at 2 bits
/// in BG3 as a mode-1 panorama, in the first layout of mode 1 the caller
/// sends —for this map, the ones of its own, see
/// `LAYOUT_PANORAMA_MODE1_VEIL` in rm2k-snes-mapdata—. The runtime blends
/// BG3 over the rest as it does the veil of [`Way::Veiled`]: see `veil.s`.
/// Its cost is the ground's colours under the fog, and the veil's at 2
/// bits. Why not, if it does not fit: the caller asked, so it is an error.
fn veil_over_mode1(
    drawn: &Drawn,
    request: &LayersRequest,
    p: &Panorama,
    budget: &crate::request::PanoramaBudget,
) -> std::result::Result<Converted, String> {
    // A veil with holes is blended the other way round —the map over it—,
    // which BG3, behind everything in mode 1, cannot be.
    if p.holed {
        return Err("its veil has holes".to_string());
    }
    let layers = drawn
        .veil_layers
        .as_ref()
        .ok_or("a veil's map drawn without its layers")?;
    let mut why = "there is no layout for mode 1".to_string();
    for layout in budget.of_mode(1) {
        let ask = crate::background::PanoramaAsk {
            picture: &p.picture,
            mode: Mode::One,
            tiles: layout.panorama,
            extras: Vec::new(),
            dither: budget.veil_dither.how(),
            checkered: false,
            shade: false,
        };
        let done = crate::background::convert_with(layers, request.window_colors, Some(&ask))
            .map_err(|e| e.to_string())?;
        let spent = done.background.tiles.len() / 64;
        let above = done.above.tiles.len() / 32;
        if spent <= layout.background && above <= layout.above {
            return Ok(Converted {
                way: Some(Way::Mode1),
                ..done
            });
        }
        why = format!(
            "its ground at 4 bits spends {spent} units and its layer above {above} tiles, \
             and the layout leaves them {} and {}",
            layout.background, layout.above
        );
    }
    Err(why)
}

/// A map whose own panorama is seen, under its veil: [`Way::Veiled`]. The
/// map flattened as [`Way::Flattened`] flattens it, at 4 bits in BG1, in
/// the first layout of mode 5 it fits; the panorama in BG2 and the veil in
/// BG3 —see [`crate::background::veiled`]—. Not taken, and why:
///
/// * a veil with holes, which has to repeat where RM2k's screen is left
///   uncovered, or one bigger than BG3's 512x256: BG3's tilemap holds the
///   veil whole, and does not repeat it as the panorama's ring does. Of a
///   veil enlarged past that, the part the screen ever shows, if the
///   caller asks for it —`request::Veil::window`— and it fits;
/// * a map with other pictures its `ChangePBG`s name, or the map's
///   pictures drawn into its panorama, which nobody has asked of this way;
/// * a map that puts more than [`ABOVE_LOST_MAX`] on the wrong side of the
///   hero flattened, as flattened's;
/// * a background over what the layout leaves.
fn veiled(drawn: &Drawn, request: &LayersRequest) -> std::result::Result<Converted, String> {
    let (Some(p), Some(budget)) = (&drawn.panorama, &request.panorama) else {
        return Err("the map has no panorama".to_string());
    };
    let Some(veil) = &budget.veil else {
        return Err("the map has no veil".to_string());
    };
    if veil.holed {
        return Err(format!(
            "its veil {:?} has holes, and BG3 does not repeat it",
            veil.name
        ));
    }
    // Whole, or the part of it the screen shows: see `request::Veil::window`.
    let rounded = |w: usize, h: usize| (w.next_multiple_of(8), h.next_multiple_of(8));
    let (w, h) = match veil.window {
        Some((_, _, w, h)) => rounded(w as usize, h as usize),
        None => rounded(veil.size.0, veil.size.1),
    };
    if w > 512 || h > 256 {
        return Err(match veil.window {
            Some(_) => format!(
                "the screen shows {w}x{h} of its veil {:?} on the console, and BG3 holds 512x256",
                veil.name
            ),
            None => format!(
                "its veil {:?} is {w}x{h} on the console, and BG3 holds 512x256",
                veil.name
            ),
        });
    }
    if !p.extras.is_empty() {
        return Err("its `ChangePBG`s name other pictures".to_string());
    }
    if drawn.front.is_some() {
        return Err("the map's pictures are drawn into its panorama".to_string());
    }
    let mut picture = veil_panorama(veil).map_err(|e| e.to_string())?.picture;
    if let Some(opacity) = veil.opacity {
        pull_toward(&mut picture, &p.picture, opacity);
    }
    let rows = drawn.extended.as_ref().map_or(&drawn.layers, |(_, l)| l);
    let flat = flattened(rows);
    let mut why = "there is no layout for a veil over a panorama".to_string();
    for layout in budget.of_mode(Mode::Veiled.number()) {
        let mut done = crate::background::veiled::convert(
            &flat,
            request.window_colors,
            &p.picture,
            layout.panorama,
            &picture,
            budget.veil_tiles,
            budget.veil_dither.how(),
        )
        .map_err(|e| e.to_string())?;
        let spent = done.background.tiles.len() / 64;
        if spent > layout.background {
            why = format!(
                "the background spends {spent} tiles at 4 bits, in 64-byte units, and the layout \
                 leaves it {}",
                layout.background
            );
            continue;
        }
        done.way = Some(Way::Veiled);
        done.above_lost = raise_above(&mut done, &rows.upper).0;
        if done.above_lost > ABOVE_LOST_MAX {
            return Err(format!(
                "flattened, {} pixels go to the wrong side of the hero, more than {ABOVE_LOST_MAX}",
                done.above_lost
            ));
        }
        return Ok(done);
    }
    Err(why)
}

/// A map with shades: in mode 1, the ground at 4 bits in BG1, the layer
/// above at 4 bits in BG2 as in mode 3, and the shades at 2 bits in BG3,
/// in the first of `request.shade`'s layouts where the ground, the layer
/// above and the shades fit —see `LAYOUT_SHADE` in rm2k-snes-mapdata—. The
/// runtime puts BG3 alone on the subscreen and blends it at half over the
/// map: see `runtime/shade.s`. Not on a map with a panorama of its own or
/// a veil, which takes the layer: the caller does not ask it of one, and
/// it is an error here.
fn shaded(
    drawn: &Drawn,
    request: &LayersRequest,
    shade: &picture::Picture,
) -> std::result::Result<Converted, String> {
    if drawn.panorama.is_some() {
        return Err("it has a panorama or a veil, which takes BG3".to_string());
    }
    let layers = drawn.extended.as_ref().map_or(&drawn.layers, |(_, l)| l);
    let mut why = "the cartridge has no layout for shades".to_string();
    for layout in &request.shade {
        let ask = crate::background::PanoramaAsk {
            picture: shade,
            mode: Mode::One,
            tiles: layout.shade,
            extras: Vec::new(),
            dither: None,
            checkered: false,
            shade: true,
        };
        let done = crate::background::convert_with(layers, request.window_colors, Some(&ask))
            .map_err(|e| e.to_string())?;
        let spent = done.background.tiles.len() / 64;
        let above = done.above.tiles.len() / 32;
        if spent <= layout.background && above <= layout.above {
            return Ok(done);
        }
        why = format!(
            "its ground at 4 bits spends {spent} units and its layer above {above} tiles, \
             and the layout leaves them {} and {}",
            layout.background, layout.above
        );
    }
    Err(why)
}

/// The tiles a map's ground is fused to first if it passes what a tilemap
/// entry names —see [`fused_first`], and [`veil_way`] for a veil's—: under
/// [`crate::background::layers::MAX_TILES`], with room for the blank one
/// and the animated families' runs, which come after the fusion's count.
pub const FUSE_FIRST: usize = 960;

/// A veil RM2k shows at `opacity` percent, under the console's half, with
/// its colours pulled toward the mean of `under`'s, so that halved with
/// what is under it, it comes out as RM2k's blend on average.
///
/// RM2k gives `(1 − a)·map + a·veil`; the console's colour math halves,
/// `(map + veil′)/2`, and with `veil′ = 2a·veil + (1 − 2a)·mean` that is
/// `map/2 + a·veil + (1/2 − a)·mean`: RM2k's where the map is its mean,
/// and the map's contrast at half where RM2k keeps `1 − a` of it. Measured
/// on The Way's map 7, `cloudsky` at 30 % over its panorama, over one
/// screen at 15 bits: 0.67 levels of 31 from RM2k's blend, where the veil
/// as it is comes 2.72 off —a mist at half, twice as thick—, and adding it
/// without halving 1.35, clipping over the bright ground.
fn pull_toward(veil: &mut picture::Picture, under: &picture::Picture, opacity: i32) {
    let (mut sum, mut n) = ([0f64; 3], 0f64);
    for px in under.rgba.chunks_exact(4).filter(|px| px[3] != 0) {
        for (s, &c) in sum.iter_mut().zip(px) {
            *s += f64::from(c);
        }
        n += 1.0;
    }
    if n == 0.0 {
        return;
    }
    let k = 2.0 * f64::from(opacity.clamp(0, 50)) / 100.0;
    for px in veil.rgba.chunks_exact_mut(4) {
        for (c, s) in px.iter_mut().zip(sum) {
            *c = (k * f64::from(*c) + (1.0 - k) * s / n)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
}

/// The veil as a panorama: its picture, toned as its shows tone it,
/// scaled to its size on the console's screen. Scaled **as a tile that
/// repeats** —with its own other side around it—, so that a veil that
/// slides by its period, which is what a drifting sky is, comes out the same
/// at both ends of its slide. One with holes keeps them where its colour
/// key is, each pixel a hole or not by the half of its scaled coverage.
fn veil_panorama(veil: &crate::request::Veil) -> Result<Panorama> {
    let art = if veil.holed {
        picture::read_rm2k(&veil.path)?
    } else {
        picture::read_unkeyed(&veil.path)?
    };
    let mut toned = art.clone();
    for px in toned.rgba.chunks_exact_mut(4) {
        let t = crate::map_pictures::toned([px[0], px[1], px[2], 255], veil.tone);
        px.copy_from_slice(&[t[0], t[1], t[2], px[3]]);
    }
    let (w, h) = (toned.width, toned.height);
    let mut around = picture::Picture::transparent(3 * w, 3 * h);
    for ty in 0..3 {
        for tx in 0..3 {
            around.put(tx * w, ty * h, &toned);
        }
    }
    let (sw, sh) = veil.size;
    let scaled = around.resized(3 * sw, 3 * sh, picture::FilterType::Lanczos3);
    // Each side rounded up to a cell, with what follows it around: the
    // layer repeats whole cells, and the scroll is counted from the
    // picture's own size, which the event compiler got.
    let (pw, ph) = (sw.next_multiple_of(8), sh.next_multiple_of(8));
    let mut picture = match veil.window {
        // Only the part the screen shows, from its corner: the picture
        // repeats, so a corner a whole size away is the same one.
        Some((x, y, w, h)) => scaled.crop(
            sw as i64 + x.rem_euclid(sw as i64),
            sh as i64 + y.rem_euclid(sh as i64),
            (w as usize).next_multiple_of(8),
            (h as usize).next_multiple_of(8),
        ),
        None => scaled.crop(sw as i64, sh as i64, pw, ph),
    };
    let (pw, ph) = (picture.width, picture.height);
    for px in picture.rgba.chunks_exact_mut(4) {
        px[3] = if veil.holed && px[3] < 128 { 0 } else { 255 };
    }
    Ok(Panorama {
        name: veil.name.clone(),
        size: (pw, ph),
        picture: picture.clone(),
        whole: picture,
        looped: (true, true),
        auto: (0, 0),
        changes: false,
        changed_loops: (false, false),
        extras: Vec::new(),
        none_first: false,
        extras_left: None,
        veil: true,
        holed: veil.holed,
    })
}

/// The tilemap priority bit: a BG1 cell with it goes in front of the
/// objects of priority 1 and 2, the hero and the events.
const PRIORITY: u16 = 0x2000;

/// A flattened map's cells that draw something above the hero, raised in
/// front of him: BG1's priority bit. Mode 3 puts BG1 1 in front of objects
/// 2 and 1, so the hero walks behind what RM2k draws above him, as he does
/// behind the layer above in a map without a panorama. What is lost is the
/// grain: a whole 8x8 cell goes in front or behind. So a cell goes in front
/// only if the upper layer draws at least half of it: in front, the
/// background's pixels in it cover the hero too, and on the edge of
/// something —the tip of the Hover-Tram over the captain— a square of floor
/// over his head looked like a mistake, where his head over the edge looks
/// like any RM2k game. The message window is BG2 and would be behind them:
/// the runtime hides BG1 under it, see `pano_ppu`.
///
/// Answers how many pixels end up on the wrong side of the hero —the upper
/// layer's in a cell left behind, the background's in a cell raised— and
/// how many the upper layer draws.
fn raise_above(done: &mut Converted, upper: &picture::Picture) -> (usize, usize) {
    let (mut wrong, mut total) = (0, 0);
    for (cy, row) in done.background.tilemap.iter_mut().enumerate() {
        for (cx, entry) in row.iter_mut().enumerate() {
            let drawn = (0..8)
                .flat_map(|y| (0..8).map(move |x| (x, y)))
                .filter(|&(x, y)| upper.get((cx * 8 + x) as i64, (cy * 8 + y) as i64)[3] != 0)
                .count();
            total += drawn;
            if drawn * 2 >= 64 {
                *entry |= PRIORITY;
                wrong += 64 - drawn;
            } else {
                wrong += drawn;
            }
        }
    }
    (wrong, total)
}

/// The most pixels a flattened map may put on the wrong side of the hero
/// —see [`raise_above`]— and still go flattened rather than in mode 1: four
/// RM2k cells. It is the "little" of "what goes above the hero is little":
/// flattening keeps the panorama's colours and the map's, mode 1 keeps
/// what goes above the hero exactly and loses colours of both, so the line
/// is drawn where the first loss stops being small. Measured on A Blurred
/// Line on 2026-10-05: the intro (1) loses 201 pixels of 167511, the
/// Linkage Block (2) 217, the overlooks (109, 126) 889 and the roof of the
/// escape (33) 192; and the warehouse with the Hover-Tram (32) loses its
/// fences, the bridge's underside (255) its chains, the mountain path
/// (105) 3888 pixels and CoreRetro (6) 9520.
pub const ABOVE_LOST_MAX: usize = 4 * 16 * 16;

/// Whether the panorama shows anywhere: a pixel that neither layer draws,
/// in any drawing of the animation.
fn shows(layers: &Layers) -> bool {
    let upper = &layers.upper.rgba;
    std::iter::once(&layers.lower)
        .chain(layers.variants.iter().flat_map(|(_, gs)| gs))
        .any(|lower| {
            lower
                .rgba
                .chunks_exact(4)
                .zip(upper.chunks_exact(4))
                .any(|(l, u)| l[3] == 0 && u[3] == 0)
        })
}

/// Whether the map can go painted: its panorama is the map —see
/// `map_pictures::fixed_to_map`— and the ChipSet draws nothing on it, in
/// neither layer, so that the painting is all there is. A map whose ChipSet
/// draws, animates or changes its cells with a `TileSubstitution` needs its
/// blocks in BG1, which the painting takes.
fn paintable(drawn: &Drawn, p: &Panorama) -> bool {
    let empty = |pic: &picture::Picture| pic.rgba.chunks_exact(4).all(|px| px[3] == 0);
    crate::map_pictures::fixed_to_map(p, (drawn.map.width * 16, drawn.map.height * 16))
        && drawn.layers.variants.is_empty()
        && drawn.extended.is_none()
        && empty(&drawn.layers.lower)
        && empty(&drawn.layers.upper)
}

/// A painted map: the panorama, with what the map's pictures drew into it,
/// in BG1 at 4 bits, a tile per cell —see `background::painted`—. The map's
/// own layers draw nothing: its background is one black tile and its layer
/// above none, and the painting's palettes travel as the layer above's, as a
/// mode-3 panorama's do.
fn painted(
    drawn: &Drawn,
    p: &Panorama,
    window_colors: usize,
    above: usize,
) -> std::result::Result<Converted, String> {
    let (w, h) = (drawn.map.width * 16, drawn.map.height * 16);
    let on_the_map = |from: &picture::Picture| {
        let mut whole = picture::Picture::transparent(w, h);
        for y in 0..h {
            for x in 0..w {
                let mut px = from.get((x % from.width) as i64, (y % from.height) as i64);
                px[3] = 255;
                whole.rgba[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&px);
            }
        }
        whole
    };
    let whole = on_the_map(&p.whole);
    // The paintings its `ChangePBG`s swap in.
    let others: Vec<picture::Picture> = if p.extras_left.is_none() {
        p.extras.iter().map(|e| on_the_map(&e.whole)).collect()
    } else {
        Vec::new()
    };
    let blank = Layers {
        lower: picture::Picture::transparent(w, h),
        upper: picture::Picture::transparent(w, h),
        variants: Vec::new(),
    };
    let mut done = crate::background::convert_with(&on_black(&blank), window_colors, None)
        .map_err(|e| e.to_string())?;
    // That black tile is never seen —BG1 shows the painting's cells, see
    // `runtime/painted.s`—, so it takes no colour: with a message window of
    // fifteen, its one entry would fall on the painting's first palette.
    done.background.cgram.clear();
    done.background.used = 0;
    let (mut pano, decided) =
        crate::background::painted::painted(&whole, &others.iter().collect::<Vec<_>>())
            .map_err(|e| e.to_string())?;
    // What goes in front of the hero: BG1's priority, and the edges in BG2,
    // the layer above's place, in its tiles but the blank one. The map's, in
    // every painting: a swap changes no tilemap, so one without some of the
    // map's pictures keeps the hero behind where they were.
    if let Some(front) = &drawn.front {
        let (tiles, tilemap, wrong, total) =
            crate::background::painted::roofs(&mut pano, front, w, above.saturating_sub(1));
        done.above.tiles = tiles;
        done.above.tilemap = tilemap;
        done.in_front = Some((wrong, total));
    }
    done.above.first = pano.first / crate::background::layers::COLORS_PER_PALETTE;
    done.above.cgram = pano.cgram.iter().flat_map(|w| w.to_le_bytes()).collect();
    for (k, decided) in decided.into_iter().enumerate() {
        done.pictures.push(crate::background::Decided {
            name: if k == 0 {
                "panorama".to_string()
            } else {
                format!("panorama-{k}")
            },
            picture: std::rc::Rc::new(decided),
        });
    }
    done.panorama = Some(pano);
    done.extras_left.clone_from(&p.extras_left);
    done.way = Some(Way::Painted);
    Ok(done)
}

/// Whether the map draws anything above the hero.
fn draws_above(layers: &Layers) -> bool {
    layers.upper.rgba.chunks_exact(4).any(|p| p[3] != 0)
}

/// Whether the panorama stays where it is against the map: RM2k's camera
/// never moves in a map no bigger than its screen, and then
/// `Game_Map::Parallax` puts the panorama's corner on the map's, unless it
/// scrolls on its own.
fn still(drawn: &Drawn, p: &Panorama) -> bool {
    drawn.map.width * 16 <= RM2K_SCREEN.0
        && drawn.map.height * 16 <= RM2K_SCREEN.1
        && p.auto == (0, 0)
        && !p.changes
}

/// Draws `under` where `picture` draws nothing: `under` repeats, as RM2k
/// draws a panorama smaller than the screen.
fn fill_under(picture: &mut picture::Picture, under: impl Fn(usize, usize) -> [u8; 4]) {
    let w = picture.width;
    for (i, px) in picture.rgba.chunks_exact_mut(4).enumerate() {
        if px[3] == 0 {
            px.copy_from_slice(&under(i % w, i / w));
        }
    }
}

/// Draws `upper` over `picture`, which is as big.
fn draw_over(picture: &mut picture::Picture, upper: &picture::Picture) {
    for (px, up) in picture
        .rgba
        .chunks_exact_mut(4)
        .zip(upper.rgba.chunks_exact(4))
    {
        if up[3] != 0 {
            px.copy_from_slice(up);
        }
    }
}

/// The layer behind the hero, and each drawing of its animation.
fn grounds(layers: &mut Layers) -> impl Iterator<Item = &mut picture::Picture> {
    std::iter::once(&mut layers.lower)
        .chain(layers.variants.iter_mut().flat_map(|(_, gs)| gs.iter_mut()))
}

/// A copy of the layers with `change` done to the one behind the hero and to
/// each drawing of its animation, and `upper` as the one in front.
fn changed(
    layers: &Layers,
    upper: picture::Picture,
    change: impl Fn(&mut picture::Picture),
) -> Layers {
    let mut out = Layers {
        lower: layers.lower.clone(),
        upper,
        variants: layers.variants.clone(),
    };
    grounds(&mut out).for_each(change);
    out
}

const BLACK: [u8; 4] = [0, 0, 0, 255];

/// The layers as they were before panoramas: black where one would show.
fn on_black(layers: &Layers) -> Layers {
    changed(layers, layers.upper.clone(), |p| {
        fill_under(p, |_, _| BLACK)
    })
}

/// The layers with the panorama baked in, its corner on the map's.
fn baked(layers: &Layers, whole: &picture::Picture) -> Layers {
    changed(layers, layers.upper.clone(), |p| {
        fill_under(p, |x, y| {
            let mut p = whole.get((x % whole.width) as i64, (y % whole.height) as i64);
            p[3] = 255;
            p
        })
    })
}

/// The layers with the upper one drawn over the lower one, in every drawing
/// of the animation, and nothing left above.
fn flattened(layers: &Layers) -> Layers {
    let upper = picture::Picture::transparent(layers.upper.width, layers.upper.height);
    changed(layers, upper, |p| draw_over(p, &layers.upper))
}

/// A veil's map from its `layers`: flattened over black, with the layer
/// above as it was; and, only if it goes `over_mode1`, the layers over black
/// and not flattened. See [`Drawn::veil_upper`] and [`Drawn::veil_layers`].
///
/// In the same pictures, with no copy but the one it answers: a map under a
/// veil is drawn on every core at once, and each copy is the whole map.
fn under_a_veil(
    mut layers: Layers,
    over_mode1: bool,
) -> (Layers, Option<picture::Picture>, Option<Layers>) {
    grounds(&mut layers).for_each(|p| fill_under(p, |_, _| BLACK));
    let black = over_mode1.then(|| Layers {
        lower: layers.lower.clone(),
        upper: layers.upper.clone(),
        variants: layers.variants.clone(),
    });
    let blank = picture::Picture::transparent(layers.upper.width, layers.upper.height);
    let upper = std::mem::replace(&mut layers.upper, blank);
    grounds(&mut layers).for_each(|p| draw_over(p, &upper));
    (layers, Some(upper), black)
}

/// Each cell's passability —both layers resolved, as the hero meets them—
/// and the map in blocks.
///
/// A map converted with the rows of [`Drawn::extended`] makes its blocks
/// with them, so that they are in the table, and then loses them: its
/// cells, its passability and its tilemaps are the map's.
/// `apart`: the tiles the map's substitutions name, see
/// [`blocks::Map::apart`].
pub fn blocks(
    drawn: &Settled,
    converted: &mut Converted,
    apart: &BTreeSet<i32>,
) -> Result<(Vec<u8>, Blocks)> {
    let rows = drawn.map.height * 2;
    if converted.background.tilemap.len() > rows {
        let map = drawn
            .extended
            .as_ref()
            .expect("a tilemap past the map comes from its extension");
        let (mut passability, mut made) = blocks_of(drawn, map, converted, apart)?;
        let cells = drawn.map.width * drawn.map.height;
        made.extension = made.cells[cells..].to_vec();
        passability.truncate(cells);
        made.cells.truncate(cells);
        converted.background.tilemap.truncate(rows);
        converted.background.cells = converted.background.tilemap.iter().map(Vec::len).sum();
        converted.above.tilemap.truncate(rows);
        if let Some(s) = converted.shade.as_mut() {
            s.tilemap.truncate(rows);
        }
        return Ok((passability, made));
    }
    blocks_of(drawn, &drawn.map, converted, apart)
}

fn blocks_of(
    drawn: &Settled,
    map: &Map,
    converted: &Converted,
    apart: &BTreeSet<i32>,
) -> Result<(Vec<u8>, Blocks)> {
    let flags = passability_table(&map.passable_lower, &map.passable_upper);
    let lower: Vec<i32> = map.lower_layer.iter().map(|&t| t as i32).collect();
    let upper: Vec<i32> = map.upper_layer.iter().map(|&t| t as i32).collect();
    let mut passability: Vec<u8> = lower
        .iter()
        .zip(&upper)
        .map(|(&l, &u)| rm2k_rules::passability::cell(&flags, l, u))
        .collect();
    // What the blocks carry: the same, and the counters. Two vectors so the
    // one returned stays the sides alone, which is what its readers count.
    let mut by_block: Vec<u8> = lower
        .iter()
        .zip(&upper)
        .map(|(&l, &u)| blocks::passability(&flags, l, u))
        .collect();
    for &cell in &drawn.blocked {
        passability[cell] = 0;
        // A wall an event left keeps the tile's counter: RM2k's is the
        // map's upper layer, whoever stands on it.
        by_block[cell] &= rm2k_rules::passability::COUNTER;
    }
    let terrain: Vec<i32> = lower
        .iter()
        .map(|&l| terrain_of(&drawn.chipset, l))
        .collect();
    let made = blocks::blocks(
        &blocks::Map {
            width: map.width,
            height: map.height,
            lower: &lower,
            upper: &upper,
            passability: &by_block,
            terrain: &terrain,
            apart,
        },
        &converted.background.tilemap,
        &converted.above.tilemap,
        converted.shade.as_ref().map(|s| s.tilemap.as_slice()),
    )?;
    Ok((passability, made))
}

/// The conversion as files by name: the tiles, the runs and the block table
/// as binaries, what was decided as indexed PNGs, and the rest in
/// `layers.json`, an [`answer::Layers`].
pub fn files(
    converted: &Converted,
    panorama: Option<&Panorama>,
    passability: &[u8],
    made: &Blocks,
) -> Result<Files> {
    let mut out = Files::new();
    let mut write_file = |name: &str, bytes: &[u8]| {
        out.insert(name.to_string(), bytes.to_vec());
    };
    let bg = &converted.background;
    let above = &converted.above;
    write_file(BACKGROUND_TILES, &bg.tiles);
    write_file(ABOVE_TILES, &above.tiles);
    write_file(ABOVE_CGRAM, &above.cgram);
    write_file(BLOCK_TABLE, &made.table);
    write_file(BLOCK_PASSABILITY, &made.passability);
    write_file(BLOCK_TERRAIN, &made.terrain);
    let mut runs = Vec::new();
    for run in &bg.runs {
        let mut drawings = Vec::new();
        for (d, drawing) in run.drawings.iter().enumerate() {
            let name = run_file(run, d);
            write_file(&name, drawing);
            drawings.push(name);
        }
        runs.push(answer::Run {
            family: run.family.name().to_string(),
            base: run.base,
            tiles: run.tiles,
            drawings,
        });
    }
    let mut pictures = Vec::new();
    for decided in &converted.pictures {
        let name = format!("{}.png", decided.name);
        let png = voodoo::image::encode(&decided.picture)
            .map_err(|e| Bad::new(format!("{name}: {e}")))?;
        write_file(&name, &png);
        pictures.push(answer::Picture {
            name: decided.name.clone(),
            file: name,
        });
    }
    let tiles = |p: &crate::background::panorama::Panorama| {
        p.tiles.len() / if p.mode.number() == 1 { 16 } else { 32 }
    };
    let pano = match (&converted.panorama, panorama) {
        (Some(p), Some(source)) => {
            write_file(PANORAMA_TILES, &p.tiles);
            if let Some(v) = &converted.veil {
                write_file(VEIL_TILES, &v.tiles);
            }
            // The other pictures its `ChangePBG`s name that it carries, in
            // the order the bytecode numbers them after this one.
            let mut images = Vec::new();
            for (extra, converted) in source.extras.iter().zip(&p.extras) {
                let Ok(q) = converted else { continue };
                let file = format!("panorama-{}.bin", images.len() + 1);
                write_file(&file, &q.tiles);
                images.push(answer::PanoramaImage {
                    name: extra.name.clone(),
                    without: extra.without.iter().copied().collect(),
                    instead: extra.instead.clone(),
                    size: extra.size,
                    stretch: (extra.picture.width, extra.picture.height),
                    tiles: tiles(q),
                    file,
                    tilemap: q.tilemap.clone(),
                    first: q.first,
                    cgram: q.cgram.clone(),
                    backdrop: q.backdrop,
                    distinct: q.distinct,
                    colors: q.colors,
                    kept: q.kept,
                    merges: answer::merges(&q.merges),
                });
            }
            Some(answer::Panorama {
                images,
                none_first: source.none_first,
                name: source.name.clone(),
                mode: p.mode.number(),
                size: source.size,
                stretch: (source.picture.width, source.picture.height),
                looped: source.looped,
                auto: source.auto,
                tiles: tiles(p),
                tilemap: p.tilemap.clone(),
                first: p.first,
                cgram: p.cgram.clone(),
                backdrop: p.backdrop,
                distinct: p.distinct,
                colors: p.colors,
                kept: p.kept,
                merges: answer::merges(&p.merges),
                above_bg1: matches!(converted.way, Some(Way::Flattened | Way::Veiled)),
                veil: source.veil,
                holed: source.holed,
                veil_bg3: converted.veil.as_ref().map(|v| answer::VeilLayer {
                    tiles: v.tiles.len() / 16,
                    file: VEIL_TILES.to_string(),
                    tilemap: v.tilemap.clone(),
                    distinct: v.distinct,
                    colors: v.colors,
                    kept: v.kept,
                    merges: answer::merges(&v.merges),
                }),
            })
        }
        _ => None,
    };
    let answer = answer::Layers {
        panorama: pano,
        panorama_way: converted.way.map(|way| way.name().to_string()),
        panorama_tried: converted.tried.clone(),
        panorama_dropped: converted.dropped.clone(),
        panorama_unseen: converted.unseen,
        panorama_above_lost: converted.above_lost,
        texts_over: converted.texts_over.clone(),
        pictures_in_front: converted
            .in_front
            .map(|(wrong, pixels)| answer::InFront { wrong, pixels }),
        pictures_alike: converted.alike.clone(),
        background: answer::Background {
            bpp: bg.bpp,
            tiles: bg.tiles.len() / 64,
            cgram: bg.cgram.clone(),
            tilemap: bg.tilemap.clone(),
            colors: bg.colors,
            used: bg.used,
            budget: bg.budget,
            merges: answer::merges(&bg.merges),
            cells: bg.cells,
            runs,
        },
        above: answer::Above {
            tilemap: above.tilemap.clone(),
            first: above.first,
            merges: answer::merges(&above.merges),
        },
        pictures,
        passability: passability.to_vec(),
        shade: converted.shade.as_ref().map(|s| {
            write_file(SHADE_TILES, &s.tiles);
            write_file(SHADE_BLOCKS, &made.shade);
            answer::ShadeLayer {
                tiles: s.tiles.len() / 16,
                file: SHADE_TILES.to_string(),
                blocks: SHADE_BLOCKS.to_string(),
                distinct: s.distinct,
                colors: s.colors,
                kept: s.kept,
                merges: answer::merges(&s.merges),
            }
        }),
        blocks: answer::Blocks {
            cells: made.cells.clone(),
            combos: made.combos.iter().map(|&((l, u), b)| (l, u, b)).collect(),
        },
    };
    let text = serde_json::to_string(&answer).map_err(|e| Bad::new(e.to_string()))?;
    write_file(ANSWER_FILE, text.as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm2k_render::picture::Picture;

    /// What a screen shows of two layers, the one above over the one below.
    fn seen(layers: &Layers) -> Vec<[u8; 4]> {
        layers
            .lower
            .rgba
            .chunks(4)
            .zip(layers.upper.rgba.chunks(4))
            .map(|(l, u)| {
                if u[3] == 255 {
                    [u[0], u[1], u[2], 255]
                } else {
                    [l[0], l[1], l[2], l[3]]
                }
            })
            .collect()
    }

    /// A map of two cells by one: the second lets the panorama through in one
    /// pixel of its water's other drawing.
    fn two_cells() -> Layers {
        let ground = Picture::filled(32, 16, [9, 9, 9, 255]);
        let mut moved = ground.clone();
        moved.rgba[(5 * 32 + 20) * 4..][..4].fill(0);
        let mut upper = Picture::transparent(32, 16);
        upper.rgba[(3 * 32 + 4) * 4..][..4].copy_from_slice(&[200, 100, 50, 255]);
        Layers {
            lower: ground,
            upper,
            variants: vec![(rm2k_render::Family::Water, vec![moved])],
        }
    }

    /// A cell hides the panorama only if every drawing of it does.
    #[test]
    fn a_cell_is_opaque_in_every_drawing_or_is_not() {
        let mut layers = two_cells();
        assert_eq!(opaque_cells(&layers, 2, 1), [true, false]);
        layers.variants.clear();
        assert_eq!(opaque_cells(&layers, 2, 1), [true, true]);
    }

    /// Under a veil the map is the one over black, flattened, in every
    /// drawing; the one over black comes back only for the veil over mode 1.
    #[test]
    fn a_veil_s_map_is_flattened_over_black() {
        let (flat, upper, black) = under_a_veil(two_cells(), true);
        let wanted_black = on_black(&two_cells());
        let wanted = flattened(&wanted_black);
        let same = |a: &Layers, b: &Layers| {
            a.lower == b.lower && a.upper == b.upper && a.variants == b.variants
        };
        assert!(same(&flat, &wanted));
        assert!(same(&black.unwrap(), &wanted_black));
        assert_eq!(upper.unwrap(), two_cells().upper);
        assert_eq!(flat.variants[0].1[0].get(20, 5), [0, 0, 0, 255]);
        assert_eq!(flat.variants[0].1[0].get(4, 3), [200, 100, 50, 255]);
        assert!(under_a_veil(two_cells(), false).2.is_none());
    }

    /// A grey mist, 200, at 30 % over ground at 50: RM2k gives 95, and so
    /// does the console's half with the mist pulled to 140.
    #[test]
    fn a_veil_under_half_is_pulled_to_what_is_under_it() {
        let mut veil = picture::Picture::filled(4, 4, [200, 200, 200, 255]);
        let mut under = picture::Picture::filled(4, 4, [50, 50, 50, 255]);
        // What draws nothing does not count in the mean.
        under.rgba[0..4].copy_from_slice(&[255, 255, 255, 0]);
        pull_toward(&mut veil, &under, 30);
        assert_eq!(veil.get(1, 1), [140, 140, 140, 255]);
        assert_eq!((50 + 140) / 2, (50 * 70 + 200 * 30) / 100);
        // At half or over, as it is.
        let mut half = picture::Picture::filled(2, 2, [200, 200, 200, 255]);
        pull_toward(&mut half, &under, 50);
        assert_eq!(half.get(0, 0), [200, 200, 200, 255]);
    }

    /// A veil is carried at the console's size, each side rounded up to a
    /// cell with what comes after it around, toned, and opaque; and a sky
    /// of two copies side by side keeps its two copies, which is what lets
    /// a slide by one of them loop with no seam.
    #[test]
    fn a_veil_is_scaled_as_a_tile_that_repeats() {
        let dir = std::env::temp_dir().join(format!("wally-veil-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut sky = Picture::transparent(640, 242);
        for y in 0..242 {
            for x in 0..640 {
                let v = ((x % 320) * 255 / 320) as u8;
                sky.rgba[(y * 640 + x) * 4..(y * 640 + x) * 4 + 4].copy_from_slice(&[
                    v,
                    (y % 256) as u8,
                    100,
                    255,
                ]);
            }
        }
        let file = dir.join("sky.png");
        picture::write_png(&file, &sky).unwrap();
        let veil = crate::request::Veil {
            name: "sky".into(),
            path: file,
            size: (512, 226),
            tone: [100, 50, 100, 100],
            holed: false,
            window: None,
            opacity: None,
        };
        let p = veil_panorama(&veil).unwrap();
        assert!(p.veil && p.looped == (true, true));
        assert_eq!(p.size, (512, 232));
        assert!(p.picture.rgba.chunks(4).all(|px| px[3] == 255));
        for y in [0, 100, 225] {
            for x in [0, 1, 100, 255] {
                assert_eq!(
                    p.picture.get(x, y),
                    p.picture.get(x + 256, y),
                    "at ({x}, {y})"
                );
            }
        }
        // Green at half: the tone.
        assert_eq!(p.picture.get(10, 100)[2], 100);
        assert!(p.picture.get(10, 100)[1] < 60);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A cell lowered shows the same, and its layer above is left empty;
    /// the cell beside it is not touched, and each drawing of the layer
    /// below gets the tile too.
    #[test]
    fn a_lowered_cell_looks_the_same_with_nothing_above() {
        let mut upper = Picture::transparent(32, 16);
        for at in [0usize, 17, 21] {
            upper.rgba[at * 4..at * 4 + 4].copy_from_slice(&[0, 0, 255, 255]);
        }
        let mut layers = Layers {
            lower: Picture::filled(32, 16, [0, 0, 0, 255]),
            upper,
            variants: vec![(
                rm2k_render::Family::Water,
                vec![Picture::transparent(32, 16)],
            )],
        };
        let before = seen(&layers);
        assert_eq!(lower_cells(&mut layers, 2, &[0]), [0]);
        assert_eq!(seen(&layers), before);
        // Cell 0's blue went below; cell 1's, at x 17 and 21, stayed above.
        assert!(layers.upper.rgba[..16 * 4].iter().all(|&b| b == 0));
        assert_eq!(&layers.upper.rgba[21 * 4..21 * 4 + 4], &[0, 0, 255, 255]);
        assert_eq!(&layers.variants[0].1[0].rgba[..4], &[0, 0, 255, 255]);
        assert_eq!(&layers.variants[0].1[0].rgba[4..8], &[0, 0, 0, 0]);
    }

    /// A cell whose tile above lets something drawn below show through
    /// stays above: lowered, it would be a background cell of its own.
    #[test]
    fn a_cell_over_something_drawn_stays_above() {
        let mut upper = Picture::transparent(16, 16);
        upper.rgba[..4].copy_from_slice(&[0, 0, 255, 255]);
        let mut layers = Layers {
            lower: Picture::filled(16, 16, [0, 128, 0, 255]),
            upper: upper.clone(),
            variants: Vec::new(),
        };
        assert!(lower_cells(&mut layers, 1, &[0]).is_empty());
        assert_eq!(layers.upper.rgba, upper.rgba);
    }
}
