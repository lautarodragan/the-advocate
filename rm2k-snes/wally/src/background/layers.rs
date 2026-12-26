//! The map's two background layers in mode 3: how the lower half of colour
//! memory is split between them, and each one converted to tiles.
//!
//! The input is the two layers already drawn —by `rm2k-render`— and the
//! other drawings of the ChipSet's animation; the output, per layer, its
//! tiles, its colour-memory words and its tilemap.
//!
//! Which colours are lost and how they are grouped is Adeleine's; cutting
//! the tiles and reusing mirrored ones, Voodoo's. What is left here is what
//! depends on the hardware:
//!
//! * **colour is 15 bits**, five per channel;
//! * **the background goes at 8 bits per pixel**: each pixel is a colour
//!   memory entry and there is no palette per tile, so its colours are one
//!   pool and never have to be split into groups. It costs twice the VRAM a
//!   tile;
//! * **the layer above the hero goes at 4 bits**, in palettes of sixteen,
//!   because it shares BG2 with the message window, which is 4bpp.
//!
//! Every index stays in the lower half of colour memory: the upper half is
//! the sprites'.

use crate::background::fail::{Bad, Result};
use crate::background::grid::{colors, counts, Cell, Grid, CELL};
use crate::background::panorama::Panorama;
use crate::background::Merge;
use adeleine::Color;
use rm2k_render::layers::NOTHING;
use rm2k_render::{Family, Layers};
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::rc::Rc;
use voodoo::{Options, Picture, Rgb15};

/// Tiles one layer can address: ten bits in each tilemap cell.
pub const MAX_TILES: usize = 1024;

/// Entries in a 4bpp palette, the transparent one included.
pub const COLORS_PER_PALETTE: usize = 16;

/// The lower half of colour memory, in palettes of sixteen. The upper half
/// belongs to the sprites. Where the split between the background and the
/// layer above falls inside it is decided map by map, in [`convert`].
pub const BG_PALETTES: usize = 8;

/// The background has to keep at least one palette: the most the layer
/// above can take.
pub const MAX_ABOVE_PALETTES: usize = BG_PALETTES - 1;

/// The entries at the very bottom the background cannot use: entry 0, the
/// screen's backdrop, and the message window's `window_colors`, which lives
/// in palette 0 for every map. **Counted by the highest entry**: one of the
/// window's colours can be pure black, whose word is zero, and counting the
/// non-zero words gives one less; what rules is the highest entry the
/// window draws with.
///
/// `window_colors` comes in the request: it is the game's System's, not
/// the engine's, and whoever asks counts it once for the whole cartridge.
/// Until 2026-10-04 it was a constant here —eight, and thirteen once the
/// window took the System's arrow and cursor—.
pub fn cgram_reserved(window_colors: usize) -> usize {
    1 + window_colors
}

/// The BG2 priority bit of the layer above. In mode 3 the order from front
/// to back is objects 3, BG1 1, objects 2, BG2 1, objects 1, BG1 0, objects
/// 0: the map in BG1 at 0, the hero at 1, the layer above in BG2 at 1 and
/// the events "above the hero" at 2. RM2k's order, with no tricks.
pub const PRIORITY_ABOVE: u8 = 1;

/// Colour memory's entry 0, the backdrop: black, which is what RM2k draws
/// where the map has nothing and past its edges.
pub const BACKDROP: Color = [0, 0, 0];

/// In the word of the background's first colour, that it is RM2k's clear
/// colour —the black where no tile draws, `NOTHING` in rm2k-render— and no
/// colour a tile draws with: the runtime leaves it out of the screen's tint,
/// as RM2k does, see `nothing_untinted` in `runtime/tint_nothing.s`. It is
/// the bit colour memory has no use for.
///
/// It is an entry of the background's and not the backdrop because what
/// blends with the map —a translucent character, a veil— needs the map
/// opaque: over the backdrop the hardware does not halve. And because a
/// `FlashScreen`, which RM2k draws over the whole screen, does reach it.
pub const NOTHING_MARK: u16 = 0x8000;

/// Where the layer above starts in colour memory, in palettes, if it takes
/// this many.
pub fn above_split(palettes: usize) -> usize {
    BG_PALETTES - palettes
}

/// The colours left for the background below the layer above, which starts
/// at palette `first`: without the `reserved` of the backdrop and the
/// window.
pub fn bg_budget(first: usize, reserved: usize) -> usize {
    first * COLORS_PER_PALETTE - reserved
}

/// One family of the ChipSet's animation as it lands in VRAM: its tiles are
/// a contiguous run at the end of the bank, and animating it is uploading
/// one drawing over the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub family: Family,
    /// The run's first tile.
    pub base: usize,
    pub tiles: usize,
    /// The run as each drawing has it, drawing 0 first.
    pub drawings: Vec<Vec<u8>>,
}

/// The layer behind the hero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Background {
    /// Its tiles, back to back: 8bpp, or 4bpp in a map whose panorama goes
    /// in mode 1 —see [`crate::background::panorama`]—.
    pub tiles: Vec<u8>,
    pub bpp: usize,
    /// The words of its colours, from entry [`cgram_reserved`] up: what is
    /// below belongs to the whole cartridge.
    pub cgram: Vec<u16>,
    pub tilemap: Vec<Vec<u16>>,
    /// How many distinct colours the drawing brought, before merging.
    pub colors: usize,
    /// How many it keeps.
    pub used: usize,
    /// How many entries the layer above left it.
    pub budget: usize,
    /// Their `pixels` are counted over all the [`Background::drawings`].
    pub merges: Vec<Merge>,
    /// How many drawings of the map its colours were counted over: the base
    /// one and those of its animation.
    pub drawings: usize,
    pub cells: usize,
    pub runs: Vec<Run>,
}

/// The layer in front of the hero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Above {
    /// 4bpp tiles, back to back.
    pub tiles: Vec<u8>,
    /// Its palettes' words, little-endian, from its first palette on; one
    /// empty palette if it has none, because a DMA of zero bytes moves
    /// 65536.
    pub cgram: Vec<u8>,
    pub tilemap: Vec<Vec<u16>>,
    /// The palette it starts at.
    pub first: usize,
    pub merges: Vec<Merge>,
}

/// What Adeleine decided, as indexed pictures whose indices are colour
/// memory entries: they can be opened and looked at without building
/// anything. `name` is `background`, `above`, or a family's drawing,
/// `water-1`.
///
/// Shared, because it never changes and a map's conversion copies its
/// `Converted` once for each way of laying out the slots it keeps: see
/// `Layered` in `map.rs`.
#[derive(Clone)]
pub struct Decided {
    pub name: String,
    pub picture: Rc<Picture>,
}

/// Both layers converted, the panorama if the map shows one, and the
/// pictures of what was decided.
#[derive(Clone)]
pub struct Converted {
    pub background: Background,
    pub above: Above,
    pub panorama: Option<Panorama>,
    pub pictures: Vec<Decided>,
    /// How the map shows its panorama, if it has one: what the caller
    /// decided, which this module does not.
    pub way: Option<crate::background::panorama::Way>,
    /// The ways tried before it that did not fit, and why.
    pub tried: Vec<String>,
    /// And the ones not tried, and why: what the report of a map that does
    /// not fit says of them.
    pub skipped: Vec<(crate::background::panorama::Way, String)>,
    /// In a flattened map, the pixels that went to the wrong side of the
    /// hero: see `raise_above` in `layers.rs`, at the crate's top.
    pub above_lost: usize,
    /// How many distinct cells of the map with its panorama drawn into it
    /// were fused to fit: see `one_picture` in `layers.rs`, at the crate's
    /// top.
    pub fused: usize,
    /// The boxes without a background the panorama is behind, if it is in
    /// BG2: `text_over::places`'s answer, empty if there is none.
    pub texts_over: Vec<u8>,
    /// With the map's pictures drawn into it, the pixels of the opaque ones
    /// on the wrong side of the hero and how many there are: see
    /// `map_pictures::raise` at the crate's top. None without any.
    pub in_front: Option<(usize, usize)>,
    /// Which of the pictures that stay still over the map are masks: see
    /// `map_pictures::alike` at the crate's top. Empty without any.
    pub alike: Vec<bool>,
    /// How far what the map shows is from the game's own drawing of it, in a
    /// conversion that has to say so: see `seen_loss` in `layers.rs`, at the
    /// crate's top.
    pub seen_loss: Option<f64>,
    /// Why the map carries none of the other pictures its `ChangePBG`s
    /// name, if it has some and carries none: see `convert_ways` in
    /// `layers.rs`, at the crate's top.
    pub extras_left: Option<String>,
    /// Each picture a `ChangePBG` names that the map does not carry, and
    /// why: what the converter says of them.
    pub dropped: Vec<(String, String)>,
    /// Whether no panorama of the map would ever be seen: the layer behind
    /// the hero covers it everywhere, its own or the ones its `ChangePBG`s
    /// name. Then keeping the picture there is loses nothing.
    pub unseen: bool,
    /// The veil in BG3, at 2 bits, on a map whose panorama goes
    /// `Way::Veiled`: see [`crate::background::veiled`].
    pub veil: Option<Panorama>,
    /// The shades in BG3, at 2 bits, on a map that has some and no
    /// panorama: the map goes in mode 1 and the colour math blends them
    /// over it. Its tilemap is the whole map's, which the blocks carry. See
    /// `decor::shades` and [`crate::background::mode1`].
    pub shade: Option<Panorama>,
}

/// A map's panorama as the conversion is asked for it: the stretch of it the
/// console can show, already cut, the mode it goes in and how many tiles
/// the layout leaves it.
pub struct PanoramaAsk<'a> {
    pub picture: &'a rm2k_render::Picture,
    pub mode: crate::background::panorama::Mode,
    pub tiles: usize,
    /// The other pictures a `ChangePBG` of the map names, their stretches
    /// cut the same way: see `Panorama::extras`.
    pub extras: Vec<&'a rm2k_render::Picture>,
    /// A veil in BG3 —its panorama, in mode 1— dithered between the colours
    /// its palettes keep: see `request::VeilDither`. `None` for any other
    /// panorama.
    pub dither: Option<adeleine::Dither>,
    /// Whether the pictures that are paintings are dithered in checkers, in
    /// mode 1, with no `dither` of their own: see `panorama::is_a_painting`.
    pub checkered: bool,
    /// Whether `picture` is no panorama but the map's shades, in mode 1:
    /// see [`Converted::shade`].
    pub shade: bool,
}

/// Both layers together, which is the only way to split colour memory well.
///
/// The split between the background and the layer above cannot be decided
/// by either on its own. **The background chooses first**: it keeps the
/// palettes it needs for the colours it really uses, because it goes at 8
/// bits and cannot split them into groups; the layer above takes what is
/// left —up to what it asks for, never more— and merges if that is not
/// enough. The other way round would take colours from the background of
/// every map so that the few whose layer above asks for seven palettes do
/// not merge.
///
/// All the drawings of the animation count for the background: the water
/// of a map can bring colours its drawing 0 does not have, and if the split
/// were decided without them there would be nowhere to put them when the
/// water moves.
///
/// `window_colors` is how many entries the message window takes after the
/// backdrop: see [`cgram_reserved`].
pub fn convert(layers: &Layers, window_colors: usize) -> Result<Converted> {
    convert_with(layers, window_colors, None)
}

/// [`convert`], for a map that shows a panorama. Without one it is
/// `convert`, byte for byte. With one, in the mode it is asked in: in mode
/// 3 the panorama takes the layer above's place —BG2, its palettes the ones
/// the background leaves—, so the map must draw nothing above the hero; in
/// mode 1 the map goes at 4 bits and the panorama in BG3: see
/// [`crate::background::panorama`].
pub fn convert_with(
    layers: &Layers,
    window_colors: usize,
    panorama: Option<&PanoramaAsk>,
) -> Result<Converted> {
    if let Some(ask) = panorama {
        if ask.mode == crate::background::panorama::Mode::One {
            return crate::background::mode1::convert(layers, window_colors, ask);
        }
        let above = Grid::quantize(&layers.upper);
        if above.cells.iter().any(|c| !colors(c).is_empty()) {
            return Err(Bad::new(
                "the panorama goes in mode 3, where the layer above the hero would, and the map draws above the hero",
            ));
        }
    }
    // The window lives in palette 0, so it can take fifteen at most: past
    // that the background's budget would not even be a number.
    if window_colors >= COLORS_PER_PALETTE {
        return Err(Bad::new(format!(
            "the message window takes {window_colors} colours and palette 0 holds {}",
            COLORS_PER_PALETTE - 1
        )));
    }
    let reserved = cgram_reserved(window_colors);
    let base = Grid::quantize(&layers.lower);
    let above = Grid::quantize(&layers.upper);
    let variants: Vec<(Family, Vec<Grid>)> = layers
        .variants
        .iter()
        .map(|(family, drawings)| (*family, drawings.iter().map(Grid::quantize).collect()))
        .collect();

    let mut all: Vec<&Grid> = vec![&base];
    all.extend(variants.iter().flat_map(|(_, gs)| gs));
    let used = counts(&all).len();
    // The backdrop and the window, and the palettes of sixteen that makes.
    let needed = (used + reserved).div_ceil(COLORS_PER_PALETTE);
    let free = (BG_PALETTES as i64 - needed as i64).clamp(1, MAX_ABOVE_PALETTES as i64) as usize;

    let (above, above_palettes, above_merges) = split_above(&above, free)?;
    // A panorama in mode 3 takes the layer above's palettes: the map draws
    // nothing above the hero, so they would be empty.
    let (pano, pano_picture) = match panorama {
        Some(ask) => {
            let (mut p, picture) =
                crate::background::panorama::mode3(ask.picture, free, ask.tiles)?;
            p.extras = ask
                .extras
                .iter()
                .map(|e| {
                    crate::background::panorama::mode3(e, free, ask.tiles)
                        .map(|(q, _)| q)
                        .map_err(|e| e.to_string())
                })
                .collect();
            // All of them from the same entry: the first of the most
            // palettes any takes. The background starts below it.
            let first = p
                .extras
                .iter()
                .flatten()
                .map(|q| q.first)
                .fold(p.first, usize::min);
            p.from_entry(first);
            for q in p.extras.iter_mut().flatten() {
                q.from_entry(first);
            }
            (Some(p), Some(picture))
        }
        None => (None, None),
    };
    // Without a layer above nothing is reserved, but the DMA still sends an
    // empty palette, so the split counts one.
    let first = match &pano {
        Some(p) => p.first / COLORS_PER_PALETTE,
        None => above_split(above_palettes.len().max(1)),
    };
    let (mut above, above_picture) = convert_above(&above, &above_palettes, first, above_merges)?;
    if let Some(p) = &pano {
        // Its colours travel as the layer above's, which is what the record
        // uploads, tints and puts back after a battle.
        above.cgram = p.cgram.iter().flat_map(|w| w.to_le_bytes()).collect();
    }
    if first < 1 {
        return Err(Bad::new(
            "the upper layer took all eight palettes and none is left for the background",
        ));
    }

    // The background reaches up to where the layer above starts, with no
    // palettes in between: at 8 bits it needs no alignment.
    let budget = bg_budget(first, reserved);
    let others: Vec<&Grid> = variants.iter().flat_map(|(_, gs)| gs).collect();
    let colors_before = counts(&[&base]).len();
    // RM2k's clear colour in an entry of its own: see [`Clear`]. Under a
    // veil too, whose map is drawn over it; over a panorama of the map's own
    // there is none, since what shows there is the panorama.
    let clear = Clear::of(layers, budget);
    let (palette, base, others, merges) = match &clear {
        Clear::Apart(base, others) => {
            let others: Vec<&Grid> = others.iter().collect();
            build_palette(base, budget - 1, &others)?
        }
        _ => build_palette(&base, budget, &others)?,
    };
    let marked = match clear {
        Clear::Apart(..) => true,
        // A colour merged into the black would stay black with it.
        Clear::Alone => merges.iter().all(|m| m.target != BACKDROP),
        Clear::Shared | Clear::Nowhere => false,
    };
    let mut drawings: Vec<(Family, Vec<Grid>)> = Vec::new();
    let mut rest = others.into_iter();
    for (family, gs) in &variants {
        drawings.push((*family, rest.by_ref().take(gs.len()).collect()));
    }
    let (mut background, mut pictures) = convert_background(
        &base,
        &palette,
        &drawings,
        reserved,
        matches!(clear, Clear::Apart(..)),
        colors_before,
        budget,
        merges,
    )?;
    if marked {
        // The first: black sorts before any other colour.
        background.cgram[0] |= NOTHING_MARK;
    }
    pictures.push(Decided {
        name: "above".to_string(),
        picture: Rc::new(above_picture),
    });
    if let Some(picture) = pano_picture {
        pictures.push(Decided {
            name: "panorama".to_string(),
            picture: Rc::new(picture),
        });
    }
    Ok(Converted {
        background,
        above,
        panorama: pano,
        way: None,
        tried: Vec::new(),
        skipped: Vec::new(),
        above_lost: 0,
        fused: 0,
        texts_over: Vec::new(),
        in_front: None,
        alike: Vec::new(),
        seen_loss: None,
        extras_left: None,
        dropped: Vec::new(),
        unseen: false,
        veil: None,
        shade: None,
        pictures,
    })
}

/// Which palettes the layer above takes, with `limit` as the cap. Returns
/// the grid —another one if colours changed—, the palettes, each sorted,
/// and the palette-local changes.
///
/// There are two reasons for not fitting, and one fix: that the colours are
/// too many for the palettes granted, or that a single tile has more than
/// fifteen, which fits no palette however many there are. Both are fixed by
/// choosing the colours of each group and mapping every cell locally.
pub(crate) fn split_above(
    grid: &Grid,
    limit: usize,
) -> Result<(Grid, Vec<Vec<Color>>, Vec<Merge>)> {
    split_above_by(grid, limit, super::reduce_colors)
}

/// [`split_above`], its colours reduced by `reduce`.
pub(crate) fn split_above_by(
    grid: &Grid,
    limit: usize,
    reduce: fn(
        &[(Color, u64)],
        &[adeleine::Colors],
        usize,
        usize,
    ) -> adeleine::Result<adeleine::Reduced>,
) -> Result<(Grid, Vec<Vec<Color>>, Vec<Merge>)> {
    let totals = counts(&[grid]);
    let tiles: Vec<BTreeSet<Color>> = grid.at.iter().map(|&i| colors(&grid.cells[i])).collect();
    let reduced = reduce(&totals, &tiles, limit, adeleine::USABLE_COLORS)?;
    let mappings: Vec<HashMap<Color, Color>> = tiles
        .iter()
        .zip(&reduced.tiles)
        .map(|(tile, decided)| {
            tile.iter()
                .copied()
                .zip(decided.mapping.iter().copied())
                .collect()
        })
        .collect();
    let palettes = reduced
        .palettes
        .into_iter()
        .map(|g| g.into_iter().collect())
        .collect();
    Ok((
        grid.remap_places(&mappings),
        palettes,
        reduced.merges.into_iter().map(Merge::from).collect(),
    ))
}

/// Every colour-memory entry with a colour, black where the picture gives
/// none: what the picture's file says, so what Voodoo reads.
pub(crate) fn memory(colors: &[Option<Color>]) -> Vec<Option<Rgb15>> {
    colors
        .iter()
        .map(|c| {
            let [r, g, b] = c.unwrap_or([0, 0, 0]);
            Some((r, g, b))
        })
        .collect()
}

/// Paints `grid` into an indexed picture: each cell with the table of
/// `tables` that `choose` picks for it, or left transparent.
pub(crate) fn paint(
    grid: &Grid,
    tables: &[HashMap<Color, u8>],
    mut choose: impl FnMut(usize, usize, &Cell) -> Option<usize>,
) -> Vec<u8> {
    let width = grid.columns * CELL;
    let mut pixels = vec![0u8; width * grid.rows * CELL];
    for cy in 0..grid.rows {
        for cx in 0..grid.columns {
            let cell = grid.cell(cx, cy);
            let Some(table) = choose(cx, cy, cell) else {
                continue;
            };
            let entries = &tables[table];
            for (y, line) in cell.iter().enumerate() {
                let offset = (cy * CELL + y) * width + cx * CELL;
                for (x, color) in line.iter().enumerate() {
                    if let Some(c) = color {
                        pixels[offset + x] = entries[c];
                    }
                }
            }
        }
    }
    pixels
}

/// The layer above: its picture as Adeleine leaves it, and converted.
///
/// **It decides nothing**: the palettes were chosen by [`split_above`] and
/// where they start by [`convert`]. Colour `k` of palette `i` is entry
/// `(first + i) * 16 + k + 1`, and transparent is 0; each cell takes the
/// first palette that has all its colours.
pub(crate) fn convert_above(
    grid: &Grid,
    palettes: &[Vec<Color>],
    first: usize,
    merges: Vec<Merge>,
) -> Result<(Above, Picture)> {
    let sets: Vec<BTreeSet<Color>> = palettes
        .iter()
        .map(|p| p.iter().copied().collect())
        .collect();
    let tables: Vec<HashMap<Color, u8>> = palettes
        .iter()
        .enumerate()
        .map(|(i, palette)| {
            let base = (first + i) * COLORS_PER_PALETTE;
            palette
                .iter()
                .enumerate()
                .map(|(k, &c)| (c, (base + k + 1) as u8))
                .collect()
        })
        .collect();
    let mut missing = None;
    let pixels = paint(grid, &tables, |cx, cy, cell| {
        let wanted = colors(cell);
        if wanted.is_empty() {
            return None;
        }
        let found = sets.iter().position(|s| wanted.is_subset(s));
        if found.is_none() {
            missing = Some((cx, cy));
        }
        found
    });
    if let Some((x, y)) = missing {
        return Err(Bad::new(format!(
            "the cell of the upper layer at column {x}, row {y} fits in none of its palettes"
        )));
    }
    let mut entries: Vec<Option<Color>> = vec![None; voodoo::ENTRIES];
    for (i, palette) in palettes.iter().enumerate() {
        let base = (first + i) * COLORS_PER_PALETTE;
        entries[base] = Some(BACKDROP);
        for k in 0..COLORS_PER_PALETTE - 1 {
            entries[base + k + 1] = Some(palette.get(k).copied().unwrap_or([0, 0, 0]));
        }
    }
    let picture = Picture {
        width: grid.columns * CELL,
        height: grid.rows * CELL,
        pixels,
        colors: memory(&entries),
    };
    let mut options = Options::at(4);
    options.priority = PRIORITY_ABOVE;
    options.max_tiles = MAX_TILES;
    let done = voodoo::convert(&picture, &[], &options)?;
    // The layer's palettes and nothing else: the rest of colour memory is
    // other layers'.
    let from = 2 * first * COLORS_PER_PALETTE;
    let to = 2 * (first + palettes.len()) * COLORS_PER_PALETTE;
    let mut cgram = done.cgram[from..to].to_vec();
    if cgram.is_empty() {
        cgram = vec![0; 2 * COLORS_PER_PALETTE];
    }
    Ok((
        Above {
            tiles: done.tiles,
            cgram,
            tilemap: done.tilemap,
            first,
            merges,
        },
        picture,
    ))
}

/// RM2k's clear colour in a map's background: the black where no tile
/// draws, which no tint reaches. What is asked of it is an entry that no
/// drawn colour shares, so that the runtime can leave it out of the tint.
enum Clear {
    /// The map shows none.
    Nowhere,
    /// The map draws no black of its own: the black there is is this one.
    Alone,
    /// It draws one, and there is an entry left for another: the lower
    /// picture and the animation's other drawings, in the variants' order,
    /// with the clear colour left out of them.
    Apart(Grid, Vec<Grid>),
    /// It draws one, and every entry is taken: the two blacks go together,
    /// and the tint reaches both. Another entry would cost the map one of
    /// its colours under every tint, and what it gives is only seen under
    /// one that brightens.
    Shared,
}

impl Clear {
    fn of(layers: &Layers, budget: usize) -> Clear {
        let shown = |p: &rm2k_render::Picture| p.rgba.chunks_exact(4).any(|p| p == NOTHING);
        let others = || layers.variants.iter().flat_map(|(_, drawings)| drawings);
        if !shown(&layers.lower) && !others().any(shown) {
            return Clear::Nowhere;
        }
        let base = Grid::quantize_drawn(&layers.lower);
        let others: Vec<Grid> = others().map(Grid::quantize_drawn).collect();
        let mut all = vec![&base];
        all.extend(&others);
        let drawn = counts(&all);
        if !drawn.iter().any(|&(c, _)| c == BACKDROP) {
            Clear::Alone
        } else if drawn.len() < budget {
            Clear::Apart(base, others)
        } else {
            Clear::Shared
        }
    }
}

/// What [`build_palette`] makes: the colours, the grid and the other
/// drawings' grids in their indices, and what was merged.
type BuiltPalette = (Vec<Color>, Grid, Vec<Grid>, Vec<Merge>);

/// The background's colours in one table, merging only if there are more
/// than `budget`. `others` are the grids of the animation's other drawings:
/// they count like drawing 0 and come out merged with the same mapping,
/// which is what keeps them comparable with each other.
fn build_palette(grid: &Grid, budget: usize, others: &[&Grid]) -> Result<BuiltPalette> {
    let mut all = vec![grid];
    all.extend(others.iter().copied());
    let totals = counts(&all);
    if totals.len() <= budget {
        let mut palette: Vec<Color> = totals.iter().map(|&(c, _)| c).collect();
        palette.sort();
        return Ok((
            palette,
            grid.clone(),
            others.iter().map(|&g| g.clone()).collect(),
            Vec::new(),
        ));
    }
    let merged = adeleine::merge_least_visible(&totals, budget)?;
    let to: HashMap<Color, Color> = totals
        .iter()
        .map(|&(c, _)| c)
        .zip(merged.mapping.iter().copied())
        .collect();
    let palette: BTreeSet<Color> = merged.mapping.iter().copied().collect();
    Ok((
        palette.into_iter().collect(),
        grid.remap(&to),
        others.iter().map(|g| g.remap(&to)).collect(),
        merged.merges.into_iter().map(Merge::from).collect(),
    ))
}

/// What was decided of the background: `base`'s picture first, and then each
/// family's drawings, which have some; with each of those families, where
/// its drawings are among them. `picture` indexes a grid.
pub(crate) fn decided(
    base: &Grid,
    drawings: &[(Family, Vec<Grid>)],
    picture: impl Fn(&Grid) -> Picture,
) -> (Vec<Decided>, Vec<(Family, Range<usize>)>) {
    let mut pictures = vec![Decided {
        name: "background".to_string(),
        picture: Rc::new(picture(base)),
    }];
    let mut families = Vec::new();
    for (family, gs) in drawings {
        if gs.is_empty() {
            continue;
        }
        let first = pictures.len();
        for (d, g) in gs.iter().enumerate() {
            pictures.push(Decided {
                name: format!("{}-{}", family.name(), d + 1),
                picture: Rc::new(picture(g)),
            });
        }
        families.push((*family, first..pictures.len()));
    }
    (pictures, families)
}

/// The drawings of each of [`decided`]'s families, as Voodoo takes them.
pub(crate) fn animations<'a>(
    pictures: &'a [Decided],
    families: &[(Family, Range<usize>)],
) -> Vec<Vec<&'a Picture>> {
    families
        .iter()
        .map(|(_, at)| pictures[at.clone()].iter().map(|p| &*p.picture).collect())
        .collect()
}

/// The background to tiles, its colours and its tilemap. **It decides
/// nothing**: the palette comes from [`build_palette`], and the grids come
/// merged with it. Colour `k` of the palette is entry `reserved + k`; with
/// `apart`, one more, and entry `reserved` is RM2k's clear colour, which is
/// what the grids leave undrawn: see [`Clear::Apart`].
///
/// The cells that change from one drawing to another get their own tiles,
/// in a contiguous run per family at the end of the bank: Voodoo does that,
/// since it numbers them.
fn convert_background(
    grid: &Grid,
    palette: &[Color],
    drawings: &[(Family, Vec<Grid>)],
    reserved: usize,
    apart: bool,
    colors_before: usize,
    budget: usize,
    merges: Vec<Merge>,
) -> Result<(Background, Vec<Decided>)> {
    let entry: HashMap<Color, u8> = palette
        .iter()
        .enumerate()
        .map(|(k, &c)| (c, (reserved + usize::from(apart) + k) as u8))
        .collect();
    let mut entries: Vec<Option<Color>> = vec![None; voodoo::ENTRIES];
    for (&c, &e) in &entry {
        entries[e as usize] = Some(c);
    }
    let picture = |g: &Grid| {
        let mut pixels = paint(g, std::slice::from_ref(&entry), |_, _, _| Some(0));
        if apart {
            for pixel in pixels.iter_mut().filter(|p| **p == 0) {
                *pixel = reserved as u8;
            }
        }
        Picture {
            width: g.columns * CELL,
            height: g.rows * CELL,
            pixels,
            colors: memory(&entries),
        }
    };
    let (pictures, families) = decided(grid, drawings, picture);
    let mut options = Options::at(8);
    options.max_tiles = MAX_TILES;
    let done = voodoo::convert(
        &pictures[0].picture,
        &animations(&pictures, &families),
        &options,
    )?;

    let mut runs = Vec::new();
    for ((family, _), run) in families.into_iter().zip(done.animations) {
        if run.count == 0 {
            continue;
        }
        if run.frames.len() != family.drawings() {
            return Err(Bad::new(format!(
                "family {} asks for {} drawings and {} arrived",
                family.name(),
                family.drawings(),
                run.frames.len()
            )));
        }
        runs.push(Run {
            family,
            base: run.first,
            tiles: run.count,
            drawings: run.frames,
        });
    }
    // Colour memory: the map carries only its colours, uploaded from
    // `reserved` up.
    let used = palette.len() + usize::from(apart);
    let cgram: Vec<u16> = (reserved..reserved + used)
        .map(|e| u16::from_le_bytes([done.cgram[2 * e], done.cgram[2 * e + 1]]))
        .collect();
    Ok((
        Background {
            cells: done.tilemap.iter().map(Vec::len).sum(),
            tiles: done.tiles,
            bpp: 8,
            cgram,
            tilemap: done.tilemap,
            colors: colors_before,
            used,
            budget,
            merges,
            drawings: 1 + drawings.iter().map(|(_, gs)| gs.len()).sum::<usize>(),
            runs,
        },
        pictures,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::background::panorama::Mode;
    use rm2k_render::Picture;

    /// A picture whose every 8x8 cell has three colours of its own: as many
    /// colours as there are cells times three, more than a palette holds.
    fn colourful(cells: usize) -> Picture {
        let mut p = Picture::filled(8 * cells, 8, [0, 0, 0, 255]);
        for c in 0..cells {
            for y in 0..8 {
                for x in 0..8 {
                    let k = (c * 3 + (x + y) % 3) as u8;
                    let at = (y * 8 * cells + c * 8 + x) * 4;
                    p.rgba[at..at + 4].copy_from_slice(&[k * 8, 255 - k * 8, k * 4, 255]);
                }
            }
        }
        p
    }

    /// In mode 3 the pictures a `ChangePBG` swaps in go in the same colour
    /// entries as the map's own, from the first of the most palettes any of
    /// them takes, and the background stops before them.
    #[test]
    fn the_pictures_a_map_swaps_share_their_colour_entries() {
        let layers = Layers {
            lower: Picture::transparent(64, 8),
            upper: Picture::transparent(64, 8),
            variants: Vec::new(),
        };
        let one = Picture::filled(64, 8, [200, 100, 50, 255]);
        let many = colourful(8);
        let ask = PanoramaAsk {
            picture: &one,
            mode: Mode::Three,
            tiles: 64,
            extras: vec![&many],
            dither: None,
            checkered: false,
            shade: false,
        };
        let done = convert_with(&layers, 0, Some(&ask)).unwrap();
        let p = done.panorama.as_ref().unwrap();
        let other = p.extras[0].as_ref().unwrap();
        assert_eq!(p.first, other.first);
        assert_eq!(p.cgram.len(), other.cgram.len());
        assert!(
            p.cgram.len() >= 2 * COLORS_PER_PALETTE,
            "{} colours",
            p.cgram.len()
        );
        // The map's own, one colour, went to the last palette, past the
        // empty words that take it back to the shared entry.
        assert!(p.cgram[..p.cgram.len() - COLORS_PER_PALETTE]
            .iter()
            .all(|&w| w == 0));
        assert_eq!(p.first + p.cgram.len(), BG_PALETTES * COLORS_PER_PALETTE);
        // What travels as the layer above's is the map's own.
        assert_eq!(done.above.cgram.len(), 2 * p.cgram.len());
    }

    /// A map 8 pixels tall: a cell of RM2k's clear colour, one of a drawn
    /// black, and one per colour of `colours`, all different and none black.
    fn with_both_blacks(colours: usize) -> Layers {
        let width = 8 * (2 + colours);
        let mut lower = Picture::filled(width, 8, NOTHING);
        for y in 0..8 {
            for x in 8..width {
                let k = (x / 8 - 1) as u8;
                let at = (y * width + x) * 4;
                let c = [k % 32 * 8, k / 32 * 8, if k == 0 { 0 } else { 8 }, 255];
                lower.rgba[at..at + 4].copy_from_slice(&c);
            }
        }
        Layers {
            lower,
            upper: Picture::transparent(width, 8),
            variants: Vec::new(),
        }
    }

    /// RM2k's clear colour gets the background's first entry, marked, and a
    /// drawn black another: the tint reaches the second and not the first.
    #[test]
    fn the_clear_colour_is_not_the_drawn_black() {
        let done = convert(&with_both_blacks(3), 13).unwrap();
        let reserved = cgram_reserved(13);
        assert_eq!(done.background.cgram[0], NOTHING_MARK);
        assert_eq!(done.background.cgram[1], 0, "{:?}", done.background.cgram);
        assert_eq!(done.background.cgram.len(), 5);
        let pixels = &done.pictures[0].picture.pixels;
        assert_eq!(pixels[0], reserved as u8);
        assert_eq!(pixels[8], reserved as u8 + 1);
    }

    /// A map that draws no black has the clear colour alone in the black's
    /// entry, however full its background, and nothing else moves.
    #[test]
    fn a_map_that_draws_no_black_has_the_clear_colour_for_free() {
        let budget = bg_budget(MAX_ABOVE_PALETTES, cgram_reserved(13));
        let mut layers = with_both_blacks(budget);
        let width = layers.lower.width;
        for (k, pixel) in layers.lower.rgba.chunks_exact_mut(4).enumerate() {
            if (8..16).contains(&(k % width)) {
                pixel.copy_from_slice(&NOTHING);
            }
        }
        let done = convert(&layers, 13).unwrap();
        assert_eq!(done.background.cgram.len(), budget);
        assert_eq!(done.background.merges.len(), 1);
        assert_eq!(done.background.cgram[0], NOTHING_MARK);
    }

    /// With no entry left for it, it shares the drawn black's, and the map
    /// keeps every colour.
    #[test]
    fn a_full_background_keeps_its_colours_and_shares_its_black() {
        let budget = bg_budget(MAX_ABOVE_PALETTES, cgram_reserved(13));
        let room = convert(&with_both_blacks(budget - 2), 13).unwrap();
        assert_eq!(room.background.cgram[0], NOTHING_MARK);
        assert_eq!(room.background.cgram.len(), budget);
        let full = convert(&with_both_blacks(budget - 1), 13).unwrap();
        assert_eq!(full.background.cgram.len(), budget);
        assert!(full.background.cgram.iter().all(|w| w & NOTHING_MARK == 0));
        assert!(full.background.merges.is_empty());
        let pixels = &full.pictures[0].picture.pixels;
        assert_eq!(pixels[0], pixels[8]);
    }
}
