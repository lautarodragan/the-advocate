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
//! * **above the hero, translucent** —a shadow, a beam of light—: blended
//!   into both layers, over what each draws there, so that the map looks as
//!   RM2k draws it; the characters walk **over** it, not through it. A
//!   blend into the layer above alone would hide the hero under a copy of
//!   the ground, and one dithered there would checker the ground: the
//!   choice is taro's to make, and this is the one that draws the map right.
//!   Where the blend's shades do not fit, the blend is drawn with the
//!   colours the map already has, its palette's or its 8x8 tile's
//!   ([`Decoration::snapped`]), and only if that does not fit either,
//!   dithered;
//! * **above the hero, translucent, with commands** —a shadow that is also
//!   a door—: painted the same, and it stays an event with no row,
//!   [`Decoration::pages`].
//!
//! * **above the hero, opaque, on a map whose layer above shares BG1 with
//!   the ground** —flattened or veiled—: into the lower layer, as one below
//!   the hero, and kept an object too, a [`Decoration::mask`] behind BG1
//!   that hides whoever stands under it to the pixel. The map's stage
//!   decides it once it knows the way (`map.rs`).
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

use crate::events::{tile_name, unbaked, Event, BAKED_SUFFIX, LAYER_BELOW, LAYER_SAME, UPPER_BASE};
use crate::fail::Result;
use crate::pieces::LAYER_ABOVE;
use crate::sheets::Drawer;
use crate::sprites::split::DITHER_SUFFIX;
use adeleine::Color;
use rm2k_render::{Family, Layers, Picture};
use rm2k_rules::charset::{character_origin, OFFSET_X, OFFSET_Y, POSE_HEIGHT, POSE_WIDTH};
use rm2k_rules::chipset::TILE;
use rm2k_rules::event::TRANSLUCENT_OPACITY;
use rm2k_rules::passability::{cell, ABOVE, ALL};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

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
    /// For a translucent one whose blend does not fit: the colours each
    /// pixel of the map may take, those its layer already has, and the
    /// blend is drawn with the nearest of them. See [`Decoration::snapped`].
    pub snap: Option<Rc<Snap>>,
    /// A translucent one whose page has commands —a shadow that is also a
    /// door—: its looks are painted as any decoration's and its row goes,
    /// but it stays an event, its page in the table, triggered as an
    /// invisible one is.
    pub pages: bool,
}

/// The colours a converted map already draws each pixel of its layers
/// with: what a translucent decoration's blend is brought to when its own
/// shades do not fit. See [`Decoration::snapped`].
#[derive(PartialEq, Eq)]
pub struct Snap {
    pub lower: Palettes,
    /// `None` where the conversion has no layer above of its own.
    pub upper: Option<Palettes>,
    /// Whether each pixel takes only the colours its own 8x8 tile already
    /// has, instead of its palette's: see [`tile_nearest`].
    pub tile: bool,
}

// By hand: the pixels are a map's, and a decoration is printed whole.
impl std::fmt::Debug for Snap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Snap({}x{}, tile {})",
            self.lower.width, self.lower.height, self.tile
        )
    }
}

/// [`adeleine::lab`], of the 32,768 colours, each worked out once.
fn lab_of(color: Color) -> [i64; 3] {
    thread_local! {
        static LABS: Vec<[i64; 3]> = (0..1usize << 15)
            .map(|i| adeleine::lab([(i & 31) as u8, (i >> 5 & 31) as u8, (i >> 10) as u8]))
            .collect();
    }
    let i = color[0] as usize | (color[1] as usize) << 5 | (color[2] as usize) << 10;
    LABS.with(|labs| labs[i])
}

/// The colour of the 8x8 tile of `picture` around `(x, y)` nearest `color`,
/// in Lab, among those the tile draws. At 4 bits a pixel the colour memory
/// is fifteen colours a palette, and which tiles share one Adeleine decides
/// again with every conversion: a tile that takes a colour of its palette
/// it did not have changes the problem, and on Asgars Schloss (Vampires
/// Dawn's map 28) the packing that came out merged a quarter more of the
/// ground than without its shadows. A tile drawn only with its own colours
/// asks nothing new of any palette.
fn tile_nearest(picture: &Picture, x: usize, y: usize, color: Color) -> Option<Color> {
    let (x0, y0) = (x & !7, y & !7);
    let lab = lab_of(color);
    let mut best: Option<(i64, Color)> = None;
    for ty in y0..(y0 + 8).min(picture.height) {
        for tx in x0..(x0 + 8).min(picture.width) {
            let at = (ty * picture.width + tx) * 4;
            if picture.rgba[at + 3] == 0 {
                continue;
            }
            let c: Color = [0, 1, 2].map(|k| picture.rgba[at + k] >> 3);
            let l = lab_of(c);
            let d = (0..3).map(|k| (l[k] - lab[k]).pow(2)).sum::<i64>();
            let key = (d, c);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
    }
    best.map(|(_, c)| c)
}

/// One layer's colours, pixel by pixel: [`Snap`].
#[derive(PartialEq, Eq)]
pub struct Palettes {
    pub width: usize,
    pub height: usize,
    /// Each pixel's palette, an index into `choices`.
    pub palette: Vec<u16>,
    /// Each palette's colours, 15-bit, with their Lab: the colours of that
    /// palette the layer draws somewhere. The last one is all of them,
    /// for a pixel the layer drew nothing on.
    pub choices: Vec<Vec<(Color, [i64; 3])>>,
}

impl Palettes {
    /// From a converted layer, as indices of colour memory: at 4 bits a
    /// pixel each 16 entries are a palette, and a pixel can only take the
    /// colours of its tile's; at 8 bits, any the layer has.
    pub fn new(picture: &voodoo::grid::Picture, bpp: usize) -> Palettes {
        let size = if bpp == 4 { 16 } else { 256 };
        let groups = 256 / size;
        let mut used = vec![BTreeSet::new(); groups + 1];
        for &i in &picture.pixels {
            let i = i as usize;
            if i.is_multiple_of(size) {
                continue;
            }
            if let Some(Some(c)) = picture.colors.get(i) {
                let c: Color = [c.0, c.1, c.2];
                used[i / size].insert(c);
                used[groups].insert(c);
            }
        }
        let palette = picture
            .pixels
            .iter()
            .map(|&i| {
                let i = i as usize;
                (if i.is_multiple_of(size) {
                    groups
                } else {
                    i / size
                }) as u16
            })
            .collect();
        let choices = used
            .into_iter()
            .map(|set| set.into_iter().map(|c| (c, adeleine::lab(c))).collect())
            .collect();
        Palettes {
            width: picture.width,
            height: picture.height,
            palette,
            choices,
        }
    }

    /// The colour of pixel `(x, y)`'s palette nearest `color`, in Lab;
    /// `None` if the pixel is outside the layer or its palette has none.
    fn nearest(&self, x: usize, y: usize, color: Color) -> Option<Color> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let choices = &self.choices[self.palette[y * self.width + x] as usize];
        let lab = adeleine::lab(color);
        choices
            .iter()
            .min_by_key(|(c, l)| ((0..3).map(|k| (l[k] - lab[k]).pow(2)).sum::<i64>(), *c))
            .map(|&(c, _)| c)
    }
}

impl Decoration {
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

    /// The same event blended as RM2k blends it, and each pixel of the
    /// blend brought to the nearest colour its layer already draws that
    /// pixel's tile with: no colour new to the map, so it costs the ground
    /// none, and no dither. A shade over grass is drawn with the darkest
    /// greens the grass's palette has; where it has none dark enough, it is
    /// lighter than RM2k's. taro's, on 2026-12-04: the shades under the
    /// hero, and without dithering.
    pub fn snapped(&self, snap: &Rc<Snap>) -> Decoration {
        if !self.translucent {
            return self.clone();
        }
        Decoration {
            snap: Some(snap.clone()),
            ..self.clone()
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

/// The events of the map that are decorative, in the order they are drawn:
/// first by layer, then y, x and id, back to front.
pub fn select(drawer: &mut Drawer, events: &[Event], wants: &Wants) -> Result<Vec<Decoration>> {
    let mut out = Vec::new();
    let map = wants.map;
    for (number, event) in events.iter().enumerate() {
        let [page] = event.pages.as_slice() else {
            continue;
        };
        if !page.conditions.is_empty() || page.move_type != 0 || page.own_route {
            continue;
        }
        // One with commands keeps them, and only its looks are painted: see
        // [`Decoration::pages`]. Only a translucent one, which as an object
        // is drawn opaque —Vampires Dawn's Asgars Schloss, map 28, has two
        // shadows that are doors too—; not one on the hero's layer, whose
        // row is what blocks; and none whose commands could change what it
        // looks like or where it stands.
        let commands = !page.commands.is_empty();
        if commands
            && (!page.name.contains(&format!("{BAKED_SUFFIX}:"))
                || page.layer == LAYER_SAME
                || page.commands.iter().any(|(code, parameters)| {
                    matches!(*code, ERASE_EVENT | CALL_EVENT)
                        || names(*code, parameters).contains(&THIS_EVENT)
                }))
        {
            continue;
        }
        // Spin turns on its own; above the hero nothing animates, since the
        // layer above has a single drawing.
        let animates = matches!(page.animation, 1 | 3);
        if page.animation == 5 || (page.layer == LAYER_ABOVE && animates) {
            continue;
        }
        if !matches!(page.layer, LAYER_BELOW | LAYER_SAME | LAYER_ABOVE) {
            continue;
        }
        if wants.named.contains(&event.id)
            || (!wants.dropped
                && (wants.also_walk.contains(&number) || wants.baked.contains_key(&number)))
        {
            continue;
        }
        if event.x < 0 || event.y < 0 || event.x as usize >= map.width {
            continue;
        }
        let at = event.y as usize * map.width + event.x as usize;
        if at >= map.lower.len() {
            continue;
        }
        // A tile: the made-up sheet of upper-layer tile `index`, which
        // stands on its cell in pose 0. Not a translucent one: the port
        // names no blended sheet for a tile.
        if page.name.is_empty() {
            if page.index <= 0 || page.translucent {
                continue;
            }
            let Some(&flags) = map.flags.get((UPPER_BASE + page.index) as usize) else {
                continue;
            };
            // Below the hero its passage is the cell's, unless the tile
            // goes above him —`tile_passability`—: baked, that would be
            // lost, so only one that lends the cell what it has is.
            if page.layer == LAYER_BELOW
                && flags & ABOVE == 0
                && flags & ALL != cell(map.flags, map.lower[at], map.upper[at])
            {
                continue;
            }
            let name = tile_name(map.chipset, page.index);
            let Some(sheet) = drawer.draw(&name)? else {
                continue;
            };
            let frame = sheet.crop(0, 0, POSE_WIDTH as usize, POSE_HEIGHT as usize);
            out.push(Decoration {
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
                snap: None,
                pages: false,
            });
            continue;
        }
        if page.name.starts_with(crate::sprites::split::TILE_PREFIX) {
            continue;
        }
        let translucent = page.name.contains(&format!("{BAKED_SUFFIX}:"));
        let name = if translucent {
            unbaked(&page.name)
        } else {
            page.name.as_str()
        };
        let Some(sheet) = drawer.draw(name)? else {
            continue;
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
        if page.layer == LAYER_SAME && !frames.iter().all(inside_the_cell) {
            continue;
        }
        out.push(Decoration {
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
            snap: None,
            pages: commands,
        });
    }
    out.sort_by_key(|d| (d.layer, d.y, d.x, d.id));
    Ok(out)
}

/// `frame` painted on `picture` at the cell of `d`; with `drawn_only`, only
/// over the pixels `picture` draws, as a translucent one above the hero is
/// over the layer above's tiles —where it has none, the one below shows,
/// and it is painted there—. A translucent one with `snap` is brought to its
/// colours: see [`Decoration::snapped`].
fn paint(
    picture: &mut Picture,
    d: &Decoration,
    frame: &Picture,
    drawn_only: bool,
    snap: Option<&Snap>,
    upper: bool,
) {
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
                let rgb = [0, 1, 2].map(|c| {
                    let (over, under) = (frame.rgba[at + c] as u32, picture.rgba[to + c] as u32);
                    ((over * alpha + under * (255 - alpha)) / 255) as u8
                });
                let blend = rgb.map(|v| v >> 3);
                // Before the pixel is written: by the tile, its own colour
                // is one the tile has.
                let (x, y) = (x as usize, y as usize);
                let snapped = match snap {
                    Some(s) if s.tile => tile_nearest(picture, x, y, blend),
                    Some(s) => (if upper {
                        s.upper.as_ref()
                    } else {
                        Some(&s.lower)
                    })
                    .and_then(|p| p.nearest(x, y, blend)),
                    None => None,
                };
                let rgb = match snapped {
                    Some(c) => c.map(|v| v << 3 | v >> 2),
                    None => rgb,
                };
                picture.rgba[to..to + 3].copy_from_slice(&rgb);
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
        for d in decor.iter().filter(|d| !d.upper) {
            let frame = if d.animated() {
                &d.frames[step]
            } else {
                &d.frames[0]
            };
            paint(picture, d, frame, false, d.snap.as_deref(), false);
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
    // is not: it went into the lower layer above, the last of them, since
    // it sorts after every layer below the hero.
    for d in decor.iter().filter(|d| d.layer == LAYER_ABOVE && !d.mask) {
        paint(
            &mut layers.upper,
            d,
            &d.frames[0],
            !d.upper,
            d.snap.as_deref(),
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A translucent black shade on cell (0, 0) of a light grey cell.
    fn shade() -> (Picture, Decoration) {
        let ground = Picture {
            width: 16,
            height: 16,
            rgba: [200, 200, 200, 255].repeat(256),
        };
        let (w, h) = (POSE_WIDTH as usize, POSE_HEIGHT as usize);
        let mut frame = Picture {
            width: w,
            height: h,
            rgba: vec![0; w * h * 4],
        };
        for y in 16..32 {
            for x in 4..20 {
                frame.rgba[(y * w + x) * 4..][..4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
        let d = Decoration {
            event: Some(0),
            id: 1,
            x: 0,
            y: 0,
            layer: LAYER_ABOVE,
            upper: false,
            frames: vec![frame],
            translucent: true,
            sheet: "Shade".to_string(),
            dithered: None,
            mask: false,
            snap: None,
            pages: false,
        };
        (ground, d)
    }

    #[test]
    fn a_snapped_blend_takes_the_nearest_colour_of_each_pixels_palette() {
        // The converted cell at 4 bits: its left half in palette 0, which
        // has a dark grey, its right half in palette 1, which has nearly a
        // black. RM2k's blend, 160 of black over 200, is 74: the left half
        // is drawn with the dark grey, the right with the near black, and
        // neither with a colour its palette does not have.
        let (mut ground, d) = shade();
        let mut colors = vec![None; 256];
        colors[1] = Some((25, 25, 25));
        colors[2] = Some((12, 12, 12));
        colors[17] = Some((25, 25, 25));
        colors[18] = Some((3, 3, 3));
        let pixels = (0..256)
            .map(|i| {
                let row = i / 16 % 2;
                if i % 16 < 8 {
                    [1u8, 2][row]
                } else {
                    [17u8, 18][row]
                }
            })
            .collect();
        let converted = voodoo::Picture {
            width: 16,
            height: 16,
            pixels,
            colors,
        };
        let snap = snap(Palettes::new(&converted, 4), false);
        let mut plain = ground.clone();
        paint(&mut plain, &d, &d.frames[0], false, None, false);
        assert_eq!(plain.rgba[..3], [74, 74, 74]);
        paint(&mut ground, &d, &d.frames[0], false, Some(&snap), false);
        assert_eq!(ground.rgba[..3], [99, 99, 99]);
        assert_eq!(ground.rgba[15 * 4..][..3], [24, 24, 24]);
    }

    #[test]
    fn at_8_bits_any_colour_of_the_layer_will_do() {
        let (mut ground, d) = shade();
        let mut colors = vec![None; 256];
        colors[1] = Some((25, 25, 25));
        colors[200] = Some((9, 9, 10));
        let pixels = (0..256).map(|i| if i == 255 { 200 } else { 1 }).collect();
        let converted = voodoo::Picture {
            width: 16,
            height: 16,
            pixels,
            colors,
        };
        let snap = snap(Palettes::new(&converted, 8), false);
        paint(&mut ground, &d, &d.frames[0], false, Some(&snap), false);
        assert_eq!(ground.rgba[..3], [74, 74, 82]);
    }

    fn snap(lower: Palettes, tile: bool) -> Snap {
        Snap {
            lower,
            upper: None,
            tile,
        }
    }

    #[test]
    fn by_the_tile_a_pixel_takes_only_what_its_8x8_already_has() {
        // The left 8x8 tiles light grey with one dark pixel, the right ones
        // light grey alone: with the tile's colours the left half of the
        // shade is the dark pixel's colour, and the right half, with
        // nothing darker to take, keeps the ground's.
        let (mut ground, d) = shade();
        for y in [0, 8] {
            ground.rgba[(y * 16) * 4..][..3].copy_from_slice(&[96, 96, 96]);
        }
        let mut colors = vec![None; 256];
        colors[1] = Some((25, 25, 25));
        let converted = voodoo::Picture {
            width: 16,
            height: 16,
            pixels: vec![1; 256],
            colors,
        };
        let snap = snap(Palettes::new(&converted, 4), true);
        paint(&mut ground, &d, &d.frames[0], false, Some(&snap), false);
        assert_eq!(ground.rgba[(16 + 1) * 4..][..3], [99, 99, 99]);
        assert_eq!(ground.rgba[(16 + 9) * 4..][..3], [206, 206, 206]);
    }
}
