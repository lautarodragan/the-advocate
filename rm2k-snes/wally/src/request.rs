//! What the cartridge decided about a map, which the game's dump does not
//! say: the request, as the caller writes it —[`Asked`]—, and what this
//! stage makes of it, [`MapRequest`] and the [`LayersRequest`] in it. The converter builds an [`Asked`]
//! and this stage reads it back with serde, so a field renamed on one side
//! does not compile on the other; [`read`] reads the same types from a
//! request file.
//!
//! **The fields go in the order the converter wrote them by hand** when
//! the request was a `json!`: the request is part of the key the
//! converter caches the answer under, and a field moved is every answer
//! computed again once.

use crate::background::panorama::Way;
use crate::fail::{Bad, Result};
use crate::game::Game;
use crate::map::{MapRequest, PictureAsked};
use crate::map_pictures::MapPicture;
use crate::moves::ScannedPage;
use crate::sprites::character::Key;
use crate::sprites::extras::Image;
use crate::substitutions::Triple;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A request for one map's layers:
///
/// ```json
/// {"map": 7,
///  "baked": [[412, 10005]],
///  "window_colors": 13,
///  "panorama": {"layouts": [[3, 256, 384, 1, 576], [1, 256, 256, 128, 768]],
///               "baked_tiles": 544}}
/// ```
///
/// `baked` are the cells of the upper layer the caller painted a tile
/// into, as `[cell, tile id]`: the events it bakes into the map.
/// `window_colors` are the colour-memory entries the message window takes
/// after the backdrop, which the background starts after: the game's
/// System decides them, so the caller counts them —see
/// [`crate::background::layers::cgram_reserved`]—.
///
/// `panorama`, if it is there and not null, says the cartridge can show the
/// map's panorama, and gives the VRAM layouts it has for a map that does,
/// as `[mode, background, sprites, upper, panorama]` tiles —the
/// background's in 64-byte units—, and in `baked_tiles` the most
/// background tiles the others leave. Without it a panorama is not drawn and
/// the map is black where it would show, as it always was. With it, how
/// the map shows its panorama is decided here, from the map and the
/// panorama alone: see [`crate::background::panorama::Way`]. `"way"`, if
/// it is there, forces one by its name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayersRequest {
    pub map: i32,
    pub baked: Vec<(usize, i16)>,
    pub window_colors: usize,
    pub panorama: Option<PanoramaBudget>,
    /// If set, the background is drawn with at most this many tiles, the
    /// cells that look most alike fused: see [`crate::background::fuse`].
    pub fuse_tiles: Option<usize>,
    /// Whether a map that ends with nothing in BG3 and no panorama in BG2
    /// goes in mode 1, with its ground at 4 bits: see
    /// `background::mode1::ground`. Not from the request: the map's
    /// conversion tries it, see [`crate::map::convert`].
    pub four_bits: bool,
    /// The decorative events painted into the lower layer: see
    /// [`crate::decor`]. Not from the request: the map's conversion picks
    /// them.
    pub decor: Vec<crate::decor::Decoration>,
    /// The `(lower, upper)` tile pairs the map's `TileSubstitution`s will
    /// need and the map does not draw: see `Drawn::extended`. Not from
    /// the request: the map's conversion works them out.
    pub extra: Vec<(i32, i32)>,
    /// Whether some of `extra` cannot be built out of halves of what the
    /// map draws —see `substitutions::beyond_halves`—: only then does a map
    /// on a layer of its own other than flattened convert with them. Drawn
    /// for nothing, they move the colours Adeleine merges and with them
    /// what is seen.
    pub extra_needed: bool,
    /// The cells whose tiles above the hero are drawn below, because no
    /// character can ever cover them: see [`crate::layers::below`]. Not
    /// from the request: the map's conversion works them out.
    pub below: Vec<usize>,
    /// The poses of the still events drawn into the background, each in a
    /// cell of its own below the map —see `Drawn::extended`—: the cell the
    /// event stands on, whose tiles that cell repeats, and the pose's 24x32
    /// drawing, painted over it. Not from the request: the map's
    /// conversion picks them, see [`crate::posed`]. With what the others
    /// draw past their cells onto it, in order: see [`crate::posed::cells`].
    pub posed: Vec<crate::posed::Cell>,
    /// What those draw past their cells, painted into the map over the
    /// decorations, back to front: see [`crate::posed::spills`].
    pub spills: Vec<(usize, rm2k_render::Picture)>,
    /// The still pieces painted into the map's panorama, with the ChipSet's
    /// layers folded in under and over them: see [`crate::pieces`]. Not from
    /// the request: the map's conversion picks them, and only for a map the
    /// project asks it of, whose panorama is fixed to it. `None` for every
    /// other map; an empty list still folds the layers.
    pub pieces: Option<Vec<crate::pieces::Piece>>,
    /// The VRAM layouts a map whose shades go in BG3 can get, in the order
    /// they are tried: see [`ShadeLayout`]. Read only if `decor` has
    /// shades.
    pub shade: Vec<ShadeLayout>,
}

/// A VRAM layout for a map whose shades —the translucent decorations above
/// the hero, [`crate::decor::Decoration::shade`]— go in BG3, in mode 1: how
/// many tiles it leaves each thing. The background's in 64-byte units, two
/// 4-bit tiles each; the shades' 2-bit tiles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShadeLayout {
    pub background: usize,
    pub sprites: usize,
    pub above: usize,
    pub shade: usize,
}

/// A VRAM layout for a map that shows its panorama: the mode the map goes
/// in, and how many tiles it leaves each thing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PanoramaLayout {
    pub mode: u8,
    /// The background's, in 64-byte units: an 8-bit tile, or two 4-bit.
    pub background: usize,
    pub sprites: usize,
    pub above: usize,
    pub panorama: usize,
}

/// The layouts a panorama can get, in the order they are tried, and the
/// way the caller forces, if it does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PanoramaBudget {
    pub layouts: Vec<PanoramaLayout>,
    /// The most background tiles a map without a panorama layer can get,
    /// in 64-byte units: what a panorama baked into the background has.
    pub baked: usize,
    pub way: Option<crate::background::panorama::Way>,
    /// Whether a map whose panorama is the map itself may go painted: see
    /// `Way::Painted`. `painted` in the request, false if it is missing.
    pub painted: bool,
    /// The map's veil, if the caller gave it one: see [`Veil`].
    pub veil: Option<Veil>,
    /// The 2-bit tiles of the region the layout of mode 5 shares between
    /// the map's 4-bit tiles and a veil in BG3, under which a panorama of
    /// the map's own is seen: the veil gets what the map leaves. See
    /// `Way::Veiled`.
    pub veil_tiles: usize,
    /// What a map whose panorama is its veil does with what it draws above
    /// the hero: see [`UnderTheVeil`].
    pub under_the_veil: UnderTheVeil,
    /// How a veil in BG3, at 2 bits, is dithered: see [`VeilDither`].
    pub veil_dither: VeilDither,
    /// Whether a panorama of the map's own in BG3, at 2 bits, that is a
    /// painting is dithered by Bayer's matrix: see
    /// `panorama::is_a_painting`. The project's, `[graphics]
    /// panorama_dither` in rm2k-snes-convert.
    pub panorama_dither: bool,
    /// What the pages of other maps ask for once they jump to this one.
    pub landed: Vec<LandedPanorama>,
    /// The boxes the map can show without a background: see
    /// [`crate::text_over`].
    pub texts: Vec<TextBox>,
    /// The cells the hero can be on, for those; `None`, any. Not from the
    /// request: the map's conversion works them out.
    pub hero: Option<BTreeSet<usize>>,
    /// And whether the map loops. Not from the request either.
    pub loops: bool,
    /// Whether the panorama stays apart from the map for them. Not from the
    /// request either: `with_its_panorama` in [`crate::map`] tries both.
    pub apart: bool,
}

/// A message box without the window's background, over the map: see
/// [`crate::text_over`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextBox {
    /// Where the window goes: 0 the top, 1 the middle, 2 the bottom.
    pub position: u8,
    /// Whether it moves out of the hero's way.
    pub dodges: bool,
    /// How many lines it writes, and how many letters its longest has, at
    /// most: no end to them if the cartridge carries nothing beside a box's
    /// letters.
    pub lines: usize,
    pub longest: usize,
    /// Whether the camera may not be on the hero when it shows.
    pub panned: bool,
    /// Whether it is not what a page of the map does itself, and so may never
    /// be: a common event that starts on its own shows it, on any map, or it
    /// is without its background only if a page before left the window so.
    pub elsewhere: bool,
}

/// A `ChangePBG` of a page that jumped here from another map, which changes
/// this map's panorama as one of its own pages' does. Only the caller knows
/// of it: this stage reads one map.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandedPanorama {
    pub name: String,
    /// Whether it makes the panorama loop, across and down.
    #[serde(default, rename = "loop")]
    pub loops: (bool, bool),
    /// The pictures the page erased on the way, since the jump: see
    /// `Extra::without` in [`crate::layers`].
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub erased: BTreeSet<i32>,
    /// And the ones it put up, by number, their names in lowercase: see
    /// `Extra::instead`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shown: BTreeMap<i32, String>,
}

/// How a veil drawn in BG3 at 2 bits —three colours a cell, the fog of a
/// whole map in some thirteen— is dithered between the colours its
/// palettes keep, so that a gradient that falls between two of them is a
/// fine grain and not a band with an edge: Adeleine's `dither`. The veil
/// still blends at half as `veil.s` blends it; this is no checkerboard
/// faking that. It changes the veil's tiles and nothing at run time, and
/// it costs tiles —the grain keeps apart cells the bands had made alike—,
/// which the conversion takes back by grouping the cells tighter. Chosen
/// by the project for every such veil (`[graphics] veil_dither` in
/// rm2k-snes-convert); a veil in BG2, at 4 bits, is never dithered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VeilDither {
    /// Each colour sent to the nearest of its palette, as always.
    #[default]
    Off,
    /// Bayer's ordered dither: a regular cross-hatch.
    Ordered,
    /// Floyd and Steinberg's error diffusion, inside each cell.
    Diffused,
}

impl VeilDither {
    fn is_off(&self) -> bool {
        *self == VeilDither::Off
    }

    /// Adeleine's, if it dithers.
    pub fn how(self) -> Option<adeleine::Dither> {
        match self {
            VeilDither::Off => None,
            VeilDither::Ordered => Some(adeleine::Dither::Ordered),
            VeilDither::Diffused => Some(adeleine::Dither::Diffused),
        }
    }
}

/// What a map whose veil is its panorama —see [`Veil`]— does with what it
/// draws above the hero, which the veil leaves no layer of its own. Chosen
/// per map by the caller, not here: three maps of one path should look
/// alike, which a choice by what each loses does not give (taro's, on
/// 2026-12-05; `[graphics] veil_over_mode1` in rm2k-snes-convert). A new
/// way of drawing it joins as one more of these.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnderTheVeil {
    /// The layer above flattened into BG1 with the ground, at 8 bits, each
    /// 8x8 cell wholly in front of the characters or behind them: see
    /// `Way::Flattened`.
    #[default]
    Flattened,
    /// Mode 1: the ground at 4 bits in BG1, the layer above at 4 bits in
    /// BG2, to the pixel, and the veil a 2-bit panorama in BG3 —the colour
    /// it draws most on the backdrop, as any mode-1 panorama's—, in the
    /// layout of its own the caller sends for it. A map that does not fit
    /// so is an error, not flattened: the caller asked for it.
    Mode1,
}

impl UnderTheVeil {
    fn is_flattened(&self) -> bool {
        *self == UnderTheVeil::Flattened
    }
}

/// A map's veil: a translucent picture over the whole screen, which the
/// console draws in BG2, where a panorama in mode 3 goes, blended with the
/// map by its colour math —see `veil.s` in the runtime—. The caller picks it
/// —`veil_for_map` in rm2k-snes-convert— and says which file, the size it
/// takes on the console's screen —RM2k's scaled as every screen picture is,
/// each side rounded up to a cell— and the tone its shows give it, `[red,
/// green, blue, saturation]` with 100 for nothing.
///
/// Here it is the map's panorama, flattened: the map drawn over black, so
/// BG1 is opaque and hides the veil while it is not up, and what the map
/// draws above the hero raised to BG1's priority 1. A map with a panorama
/// of its own gets it only if that panorama goes hidden —the map covers it
/// everywhere, so BG2 is free—, and then it is drawn as a map without one;
/// a map whose own panorama is seen, or with a `ChangePBG`, gets none here.
/// See `draw_converted` in `layers.rs`. A map whose own panorama is seen
/// may get it in BG3 instead, the panorama in BG2 and the map at 4 bits:
/// see `Way::Veiled`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Veil {
    pub name: String,
    pub path: PathBuf,
    pub size: (usize, usize),
    pub tone: [i32; 4],
    /// Whether it has holes: it is read with its colour key, and where the
    /// key is it draws nothing, so that the map shows as it is —the
    /// runtime blends it the other way round, see `veil.s`—.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub holed: bool,
    /// Only this part of it is drawn, `(x, y, width, height)` on the
    /// console's pixels of the picture at `size`: the part the screen ever
    /// shows of a veil too big for BG3's tilemap —`veil_window` in
    /// rm2k-snes-convert—. Its corner is the layer's first cell, and the
    /// event compiler counts the scroll from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<(i64, i64, i64, i64)>,
    /// RM2k's opacity while it is seen, in percent, if it is under the
    /// console's half: in BG3, over a panorama of the map's own, its
    /// colours are pulled toward the panorama's mean so that the half comes
    /// out as RM2k's blend on average —`pull_toward` in `layers.rs`—.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<i32>,
}

impl PanoramaBudget {
    /// The layouts for `mode`, in the order they are tried.
    pub fn of_mode(&self, mode: u8) -> impl Iterator<Item = &PanoramaLayout> {
        self.layouts.iter().filter(move |l| l.mode == mode)
    }
}

/// A request for a whole map:
///
/// ```json
/// {"map": 7, "dropped_events": {}, "walls": {},
///  "names": [[3, 1, "Ghost~horneado:7:4:5"]],
///  "test_event": false, "leaders": [10, 1],
///  "pages": [{"event": 2, "page": 0, "trigger": 0, "compiles": true,
///             "route_targets": [2], "route_graphics": [[2, 0]],
///             "route_turns": [], "own_route": false, "turns": true}],
///  "route_graphics": [["People1", 3]], "hero_graphics": [], "hero_takes": [],
///  "also_walk": [],
///  "decorative": false, "posed_stills": false, "baked_events_nudge": 0,
///  "test_commands": [], "timer": null, "map_pictures": [], "rain": false,
///  "sand": null, "picture": null, "battle_animation": false,
///  "singles": [["People1", 3]], "palette_weight": {"savept": 1},
///  "dither": "five_of_eight", "substitutions": [[false, 80, 81]],
///  "common_substitutions": [], "layouts": [[448, 448, 128], [480, 256, 128]],
///  "panorama": {"layouts": [[3, 256, 384, 1, 576]], "baked_tiles": 544,
///               "way": null},
///  "window_colors": 13}
/// ```
///
/// What a request leaves out is empty, nothing or no, but for the fields
/// without a default, which it has to say. What each one is for, in
/// [`MapRequest`]; how they become it, in [`Asked::request`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Asked {
    pub map: i32,
    /// [`Game::dropped`], of the request's map alone.
    #[serde(default)]
    pub dropped_events: BTreeMap<i32, BTreeSet<i32>>,
    /// [`Game::walls`], of the request's map alone.
    #[serde(default)]
    pub walls: BTreeMap<i32, Vec<(usize, usize)>>,
    /// `(event id, page id, name)`: [`MapRequest::names`].
    pub names: Vec<(i32, i32, String)>,
    pub test_event: bool,
    pub leaders: Vec<i32>,
    pub pages: Vec<ScannedPage>,
    pub route_graphics: Vec<Key>,
    #[serde(default)]
    pub hero_graphics: Vec<Key>,
    /// [`MapRequest::hero_takes`].
    #[serde(default)]
    pub hero_takes: Vec<Key>,
    pub also_walk: BTreeSet<usize>,
    #[serde(default)]
    pub decorative: bool,
    /// [`MapRequest::posed`].
    #[serde(default)]
    pub posed_stills: bool,
    /// [`MapRequest::posed_over_panoramas`].
    #[serde(default)]
    pub posed_over_panoramas: bool,
    /// [`MapRequest::posed_undecided`], and the other.
    #[serde(default, skip_serializing_if = "is_false")]
    pub posed_undecided: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub posed_over_panoramas_undecided: bool,
    /// [`MapRequest::swaps_drawing`].
    #[serde(default, skip_serializing_if = "is_false")]
    pub swaps_drawing: bool,
    #[serde(default)]
    pub baked_events_nudge: i32,
    #[serde(default)]
    pub test_commands: Vec<(i32, Vec<i32>)>,
    pub timer: Option<PathBuf>,
    /// The game's `[graphics] timer_min_colors`: the fewest colours the
    /// timer's digits may be drawn with where the palettes are full.
    #[serde(default = "timer_min_colors")]
    pub timer_min_colors: usize,
    /// [`Game::map_pictures`].
    #[serde(default)]
    pub map_pictures: Vec<MapPicture>,
    /// [`Game::still_pictures`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub still_pictures: Vec<MapPicture>,
    /// [`Game::fallback_pictures`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback_pictures: Vec<MapPicture>,
    pub rain: bool,
    /// [`MapRequest::rain_falls`].
    #[serde(default)]
    pub rain_falls: bool,
    #[serde(default)]
    pub sand: Option<bool>,
    pub picture: Option<Picture>,
    pub battle_animation: bool,
    /// [`MapRequest::gold_window`].
    #[serde(default, skip_serializing_if = "is_false")]
    pub gold_window: bool,
    pub singles: Vec<Key>,
    /// [`MapRequest::weights`].
    pub palette_weight: BTreeMap<String, i64>,
    pub dither: String,
    pub substitutions: Vec<Triple>,
    pub common_substitutions: Vec<Triple>,
    pub layouts: Vec<(usize, usize, usize)>,
    /// [`MapRequest::shade`]: left out when there are none, so that a
    /// request that does not have them is the one it always was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shade_layouts: Vec<ShadeLayout>,
    /// [`MapRequest::four_bit_layouts`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub four_bit_layouts: Vec<(usize, usize, usize)>,
    /// [`MapRequest::four_bits_asked`].
    #[serde(default, skip_serializing_if = "is_false")]
    pub four_bits_asked: bool,
    #[serde(default)]
    pub panorama: Option<Panorama>,
    pub window_colors: usize,
    #[serde(default, skip_serializing_if = "is_false")]
    pub painted_events: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Reach>,
    /// [`MapRequest::lowers`]: yes if it does not say, as a request from
    /// before 2026-11-18, which sent `reach` only to lower.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach_lowers: Option<bool>,
    /// [`MapRequest::boots_here`]: yes if it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boots_here: Option<bool>,
    /// [`MapRequest::picture_own`]: missing is none, null is a map without
    /// pictures of its own.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub picture_own: Option<Option<Picture>>,
    /// [`MapRequest::picture_tries`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picture_tries: Vec<Picture>,
    /// [`MapRequest::picture_title`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture_title: Option<Picture>,
    /// [`MapRequest::picture_over_map`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picture_over_map: Vec<Picture>,
    /// [`MapRequest::picture_turns`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picture_turns: Vec<Option<Picture>>,
    /// [`Game::chipsets`]: a variant of the map, read with another ChipSet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub chipsets: BTreeMap<i32, i32>,
    /// [`MapRequest::common_sets`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub common_sets: Vec<(usize, usize)>,
    /// [`MapRequest::hud`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hud: Option<(usize, usize)>,
}

/// A request's `picture`: the map's pictures already cut by whoever
/// decided them —the tiles they reserve from the base, and each one's 64
/// colour indices from there—, and how many sprite palettes they share.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub name: String,
    pub objects: usize,
    pub tiles: usize,
    pub cells: Vec<(usize, Vec<u8>)>,
    /// One if it does not say.
    #[serde(default = "one")]
    pub palettes: usize,
    /// What lets them lend a character's palette when the characters leave
    /// too few: each palette's colours, in order from the top; whether it
    /// may go in a character's; and which of the palettes each of `cells`
    /// is drawn with. Left out when none may: see [`PictureLend`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lend: Option<PictureLend>,
    /// Whether some of them go as a band of BG2, whose cells BG2 reaches
    /// only in the bank's first tiles in some layouts: see
    /// `bands_reached` in [`crate::map`]. Left out when none does.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bands: bool,
    /// Whether one of them is a shadow, which the console does not draw but
    /// darkens what is under it with, the characters too if they are in
    /// sprite palettes 4 to 7: then the map's characters go there, if they
    /// fit —see `deal_high` in the split—. Left out when none is.
    #[serde(default, skip_serializing_if = "is_false")]
    pub shadow: bool,
    /// Whether they take turns in their tiles, which the bank only reserves:
    /// then they stay in a row from a row of blocks, as they are uploaded.
    /// Left out when they are in the bank.
    #[serde(default, skip_serializing_if = "is_false")]
    pub in_turns: bool,
    /// The same pictures in fewer palettes, from the most to the fewest, for
    /// a map that leaves no more: see `picture_way` in [`crate::map`]. Left
    /// out when there is no such way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fewer: Vec<Picture>,
}

/// A request's `picture.lend`, the sprites' half's: see [`Picture::lend`].
pub use crate::sprites::extras::PictureLend;

/// A request's `panorama`: see [`LayersRequest`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panorama {
    /// `(mode, background, sprites, upper, panorama)`: a [`PanoramaLayout`].
    pub layouts: Vec<(u8, usize, usize, usize, usize)>,
    pub baked_tiles: usize,
    #[serde(default)]
    pub way: Option<Way>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub painted: bool,
    /// [`PanoramaBudget::veil`]. Left out when there is none, so that a
    /// request without one is the one it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub veil: Option<Veil>,
    /// [`PanoramaBudget::veil_tiles`]: left out with no veil, and so 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub veil_tiles: usize,
    /// [`PanoramaBudget::under_the_veil`]: left out when flattened, so that
    /// a request that does not ask is the one it always was.
    #[serde(default, skip_serializing_if = "UnderTheVeil::is_flattened")]
    pub under_the_veil: UnderTheVeil,
    /// [`PanoramaBudget::veil_dither`]: left out when off, so that a
    /// request that does not ask is the one it always was.
    #[serde(default, skip_serializing_if = "VeilDither::is_off")]
    pub veil_dither: VeilDither,
    /// [`PanoramaBudget::panorama_dither`]: left out when it is not asked,
    /// so that such a request is the one it always was.
    #[serde(default, skip_serializing_if = "is_false")]
    pub panorama_dither: bool,
    /// [`PanoramaBudget::landed`]: left out when nobody does, so that a
    /// request without one is the one it always was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub landed: Vec<LandedPanorama>,
    /// [`PanoramaBudget::texts`]: left out when there is none, as those.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<TextBox>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn timer_min_colors() -> usize {
    crate::sprites::extras::TIMER_MIN_COLORS
}

fn one() -> usize {
    1
}

/// A field that is there, null included, as `Some`: serde's own takes null
/// for missing.
fn present<'de, D, T>(d: D) -> std::result::Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(d).map(Some)
}

/// `T` out of the request `data`, with `whose` starting what is wrong.
pub fn typed<T: serde::de::DeserializeOwned>(data: &Value, whose: &str) -> Result<T> {
    T::deserialize(data).map_err(|e| Bad::new(format!("{whose}: {e}")))
}

/// Reads a request file.
pub fn read(path: &Path) -> Result<(Value, String)> {
    let whose = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| Bad::new(format!("{whose}: {e}")))?;
    let data = serde_json::from_str(&text).map_err(|e| Bad::new(format!("{whose}: {e}")))?;
    Ok((data, whose))
}

impl Panorama {
    fn budget(&self, whose: &str) -> Result<PanoramaBudget> {
        let layouts = self
            .layouts
            .iter()
            .map(|&(mode, background, sprites, above, panorama)| {
                if ![1, 3, 4, 5].contains(&mode) {
                    return Err(Bad::new(format!(
                        "{whose}: a panorama layout's mode is {mode}"
                    )));
                }
                Ok(PanoramaLayout {
                    mode,
                    background,
                    sprites,
                    above,
                    panorama,
                })
            })
            .collect::<Result<_>>()?;
        Ok(PanoramaBudget {
            layouts,
            baked: self.baked_tiles,
            way: self.way,
            painted: self.painted,
            veil: self.veil.clone(),
            veil_tiles: self.veil_tiles,
            under_the_veil: self.under_the_veil,
            veil_dither: self.veil_dither,
            panorama_dither: self.panorama_dither,
            landed: self.landed.clone(),
            texts: self.texts.clone(),
            hero: None,
            loops: false,
            apart: false,
        })
    }
}

fn budget(p: &Option<Panorama>, whose: &str) -> Result<Option<PanoramaBudget>> {
    p.as_ref().map(|p| p.budget(whose)).transpose()
}

impl Picture {
    fn asked(&self, whose: &str) -> Result<PictureAsked> {
        let cells = self
            .cells
            .iter()
            .map(|(tile, values)| {
                if values.len() != 64 {
                    return Err(Bad::new(format!(
                        "{whose}: picture tile {tile} has {} colours, not 64",
                        values.len()
                    )));
                }
                let mut cell = [[0u8; 8]; 8];
                for (i, &v) in values.iter().enumerate() {
                    cell[i / 8][i % 8] = v;
                }
                Ok((*tile, cell))
            })
            .collect::<Result<_>>()?;
        Ok(PictureAsked {
            name: self.name.clone(),
            objects: self.objects,
            image: Image {
                tiles: self.tiles,
                cells,
                in_turns: self.in_turns,
            },
            palettes: self.palettes,
            lend: self.lend.clone(),
            bands: self.bands,
            shadow: self.shadow,
            fewer: (self.fewer.iter())
                .map(|p| p.asked(whose))
                .collect::<Result<_>>()?,
        })
    }
}

impl Asked {
    /// The game in `data`, its pictures looked up in `search_dirs`, with
    /// the project's files the request names over the dump's.
    pub fn game(&self, data: &Path, search_dirs: &[PathBuf]) -> Game {
        Game {
            data: data.to_path_buf(),
            search_dirs: search_dirs.to_vec(),
            dropped: self.dropped_events.clone(),
            walls: self.walls.clone(),
            map_pictures: self.map_pictures.clone(),
            still_pictures: self.still_pictures.clone(),
            fallback_pictures: self.fallback_pictures.clone(),
            chipsets: self.chipsets.clone(),
        }
    }

    /// What the conversion makes of the request.
    ///
    /// `layouts` are the VRAM layouts the cartridge can give a map, as
    /// `(background tiles, sprite tiles, upper tiles)`: a map that fits
    /// none of them with every still pose in VRAM is converted again with
    /// the still ones that are never on screen together sharing slots —see
    /// `crate::sprites::share`—. Empty, nothing is shared.
    ///
    /// `substitutions` are the `TileSubstitution`s the map's events and its
    /// test pages can run, as `(upper layer, old tile, new tile)`: their
    /// blocks are built. `common_substitutions` are the common events',
    /// which a `CallEvent` can bring into any map: they are only translated,
    /// with the blocks there are.
    ///
    /// `picture_own` is only there when the map carries copies of common
    /// events with pictures: the map's own pictures without theirs, which go
    /// in instead when theirs do not fit —see [`crate::map::convert`]—.
    pub fn request(&self, whose: &str) -> Result<MapRequest> {
        if self.baked_events_nudge < 0 {
            return Err(Bad::new(format!(
                "{whose}: `baked_events_nudge` is {}, not a number of pixels",
                self.baked_events_nudge
            )));
        }
        let picture = |p: &Option<Picture>| p.as_ref().map(|p| p.asked(whose)).transpose();
        Ok(MapRequest {
            journal: Default::default(),
            map: self.map,
            names: self
                .names
                .iter()
                .map(|(event, page, name)| ((*event, *page), name.clone()))
                .collect(),
            test_event: self.test_event,
            leaders: self.leaders.clone(),
            pages: self.pages.clone(),
            route_graphics: self.route_graphics.clone(),
            hero_graphics: self.hero_graphics.iter().cloned().collect(),
            hero_takes: self.hero_takes.iter().cloned().collect(),
            also_walk: self.also_walk.clone(),
            timer: self.timer.clone(),
            timer_min_colors: self.timer_min_colors,
            rain: self.rain,
            rain_falls: self.rain_falls,
            sand: self.sand,
            picture: picture(&self.picture)?,
            picture_own: self.picture_own.as_ref().map(picture).transpose()?,
            picture_tries: (self.picture_tries.iter())
                .map(|p| p.asked(whose))
                .collect::<Result<_>>()?,
            picture_title: picture(&self.picture_title)?,
            picture_over_map: (self.picture_over_map.iter())
                .map(|p| p.asked(whose))
                .collect::<Result<_>>()?,
            picture_turns: (self.picture_turns.iter())
                .map(picture)
                .collect::<Result<_>>()?,
            common_sets: self.common_sets.clone(),
            hud: self.hud,
            hud_kept: None,
            battle_animation: self.battle_animation,
            gold_window: self.gold_window,
            singles: self.singles.iter().cloned().collect(),
            weights: self.palette_weight.clone(),
            dither: self.dither.clone(),
            substitutions: self.substitutions.clone(),
            common_substitutions: self.common_substitutions.clone(),
            layouts: self.layouts.clone(),
            shade: self.shade_layouts.clone(),
            window_colors: self.window_colors,
            panorama: budget(&self.panorama, whose)?,
            fuse_tiles: None,
            four_bit_layouts: self.four_bit_layouts.clone(),
            four_bits_asked: self.four_bits_asked,
            four_bits: false,
            no_masks: false,
            decor_at_no_cost: false,
            waits: None,
            join_for_pictures: false,
            pictures_first: false,
            small_tiles: false,
            decorative: self.decorative,
            test_commands: self.test_commands.clone(),
            reach: self.reach.clone(),
            lowers: self.reach_lowers.unwrap_or(true),
            boots_here: self.boots_here.unwrap_or(true),
            posed: self.posed_stills,
            posed_over_panoramas: self.posed_over_panoramas,
            posed_undecided: self.posed_undecided,
            posed_over_panoramas_undecided: self.posed_over_panoramas_undecided,
            painted_events: self.painted_events,
            swaps_drawing: self.swaps_drawing,
            baked_events_nudge: self.baked_events_nudge,
        })
    }
}

/// What the caller knows of where characters can be on a map that the map
/// itself does not say, for `rm2k_rules::reach::covered`: where the hero
/// can arrive from outside its pages —`None`: anywhere—, whether also on
/// any cell one can step on, the vehicles that can carry him over water,
/// and the commands it runs there besides its pages' and the common
/// events'. With it the tiles above the hero no character can cover are
/// drawn below; without it, all of them above.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reach {
    pub entries: Option<Vec<(i32, i32)>>,
    /// See `rm2k_rules::reach::Outside::any_open`.
    #[serde(default)]
    pub any_open: bool,
    /// By name: `boat`, `ship`.
    #[serde(default)]
    pub vehicles: Vec<String>,
    /// As `(code, parameters)`.
    pub commands: Vec<(i32, Vec<i32>)>,
    /// See `rm2k_rules::reach::Outside::off`.
    #[serde(default)]
    pub off: Option<Vec<(i32, i32)>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the converter writes the stage reads back as it was: the
    /// fields it leaves out when they say nothing, and `picture_own`'s null,
    /// which is not its absence.
    #[test]
    fn a_request_reads_back_as_it_was_written() {
        let asked = Asked {
            map: 7,
            dropped_events: BTreeMap::from([(7, BTreeSet::from([6]))]),
            pages: vec![ScannedPage {
                event: 2,
                compiles: true,
                route_graphics: vec![(2, 0)],
                ..ScannedPage::default()
            }],
            map_pictures: vec![MapPicture {
                number: 3,
                name: "mist".to_string(),
                corner: (-8, 0),
                transparency: 50,
                tone: [100; 4],
                transparent_color: true,
                repeat: false,
                path: Some(PathBuf::from("/build/mist.png")),
                replaces: false,
            }],
            panorama: Some(Panorama {
                layouts: vec![(3, 256, 384, 1, 576)],
                baked_tiles: 544,
                way: Some(Way::Mode3),
                painted: true,
                veil: None,
                veil_tiles: 0,
                under_the_veil: UnderTheVeil::Mode1,
                veil_dither: VeilDither::Ordered,
                panorama_dither: true,
                landed: vec![LandedPanorama {
                    name: "night".to_string(),
                    loops: (true, false),
                    erased: BTreeSet::from([4]),
                    shown: BTreeMap::from([(1, "lamp".to_string())]),
                }],
                texts: vec![TextBox {
                    position: 1,
                    dodges: true,
                    lines: 2,
                    longest: 30,
                    panned: false,
                    elsewhere: true,
                }],
            }),
            reach: Some(Reach {
                entries: None,
                commands: vec![(11330, vec![5, 0])],
                ..Reach::default()
            }),
            boots_here: Some(false),
            picture_own: Some(None),
            chipsets: BTreeMap::from([(7, 2)]),
            ..Asked::default()
        };
        let text = serde_json::to_string(&asked).unwrap();
        let back: Asked = serde_json::from_str(&text).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), text);
        assert_eq!(back.picture_own, Some(None));
        let request = back.request("test").unwrap();
        assert!(!request.boots_here && request.lowers);
        assert!(matches!(request.picture_own, Some(None)));

        let plain = serde_json::to_value(Asked::default()).unwrap();
        for absent in [
            "painted_events",
            "gold_window",
            "hud",
            "reach",
            "reach_lowers",
            "boots_here",
            "picture_own",
            "chipsets",
        ] {
            assert!(plain.get(absent).is_none(), "{absent}");
        }
        let back: Asked = typed(&plain, "test").unwrap();
        assert_eq!(back.picture_own, None);
    }
}
