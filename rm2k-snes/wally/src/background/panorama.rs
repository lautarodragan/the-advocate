//! A map's panorama —RM2k's parallax background— as a tile layer of its own.
//!
//! Mode 3 has two background layers and the map takes both, so a panorama
//! goes one of two ways, and which one is the map's to say, not this
//! module's:
//!
//! * **in mode 3, in BG2, at 4 bits**, where the layer above the hero would
//!   go: only a map that draws nothing above the hero. Its palettes are the
//!   ones the 8-bit background leaves, as the layer above's would be;
//! * **in mode 1, in BG3, at 2 bits**, behind everything: the map keeps its
//!   two layers, at 4 bits each. A 2-bit palette is three colours, and BG3
//!   names the first 32 entries of colour memory: palettes 0 to 3 fall on
//!   the message window's, so the panorama gets 4 to 7, entries 16 to 31.
//!   The colour it draws most goes to entry 0, the screen's backdrop, which
//!   shows wherever no layer draws: that is a fourth colour in every cell.
//!
//! Either way the panorama has far more distinct cells than video memory
//! holds next to a map —a 640x320 one with grain, well over a thousand—,
//! so they are grouped into as many as fit: Adeleine's `group_tiles`.

use crate::background::fail::{Bad, Result};
use crate::background::grid::{colors, counts, Cell, Grid, CELL};
use crate::background::layers::{memory, paint, COLORS_PER_PALETTE, MAX_TILES};
use crate::background::Merge;
use adeleine::{Color, Dither};
use std::collections::{BTreeSet, HashMap};
use voodoo::{Options, Picture};

/// The first BG3 palette the panorama takes in mode 1: 0 to 3 are the
/// message window's entries.
pub const MODE1_FIRST_PALETTE: usize = 4;
/// BG3 palettes the panorama can take: 4 to 7.
pub const MODE1_PALETTES: usize = 4;
/// Colours in a 2-bit palette, the transparent one left out.
pub const MODE1_COLORS: usize = 3;
/// Entries in a 2-bit palette.
const MODE1_ENTRIES: usize = 4;

/// `adeleine::reduce_colors`, for grids: groups their places by colour and
/// chooses a palette for each group. Answers the remapped grids, the palettes
/// and the palette-local changes.
pub(crate) fn reduce(
    grids: &[&Grid],
    limit: usize,
    per: usize,
) -> Result<(Vec<Grid>, Vec<Vec<Color>>, Vec<Merge>)> {
    reduce_over(grids, limit, per, None)
}

/// [`reduce`] for grids whose cells all show the colour `beneath` where they
/// draw nothing: what becomes it is drawn with it, not taken out.
fn reduce_over(
    grids: &[&Grid],
    limit: usize,
    per: usize,
    beneath: Option<Color>,
) -> Result<(Vec<Grid>, Vec<Vec<Color>>, Vec<Merge>)> {
    let totals = counts(grids);
    let tiles: Vec<BTreeSet<Color>> = grids
        .iter()
        .flat_map(|g| g.at.iter().map(|&i| colors(&g.cells[i])))
        .collect();
    let reduced = super::reduce_colors_over(&totals, &tiles, limit, per, beneath)?;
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
    let mut at = 0;
    let mapped = grids
        .iter()
        .map(|grid| {
            let end = at + grid.at.len();
            let out = grid.remap_places(&mappings[at..end]);
            at = end;
            out
        })
        .collect();
    Ok((
        mapped,
        reduced
            .palettes
            .into_iter()
            .map(|g| g.into_iter().collect())
            .collect(),
        reduced.merges.into_iter().map(Merge::from).collect(),
    ))
}

/// [`reduce`] for grids of one size that take turns in the same cells: each
/// place's colours are the ones any of them draws there, so a place has one
/// palette in all of them, and one mapping.
pub(crate) fn reduce_in_place(
    grids: &[&Grid],
    limit: usize,
    per: usize,
) -> Result<(Vec<Grid>, Vec<Vec<Color>>, Vec<Merge>)> {
    let totals = counts(grids);
    let places = grids[0].at.len();
    let tiles: Vec<BTreeSet<Color>> = (0..places)
        .map(|k| {
            grids
                .iter()
                .flat_map(|g| colors(&g.cells[g.at[k]]))
                .collect()
        })
        .collect();
    let reduced = super::reduce_colors(&totals, &tiles, limit, per)?;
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
    Ok((
        grids.iter().map(|g| g.remap_places(&mappings)).collect(),
        reduced
            .palettes
            .into_iter()
            .map(|g| g.into_iter().collect())
            .collect(),
        reduced.merges.into_iter().map(Merge::from).collect(),
    ))
}

/// How a map shows its panorama, which the map and the panorama decide
/// alone —see `convert` in `layers.rs`, at the crate's top—:
///
/// * **hidden**: the layer behind the hero covers it everywhere, so it is
///   never seen and nothing is spent on it;
/// * **baked**: it does not move against the map —a map of one RM2k
///   screen, which RM2k's camera never scrolls, and a panorama that does
///   not scroll on its own—, or it is of a single colour, which looks the
///   same wherever it moves, so it is drawn into the background as the
///   converter reads it, with no layer of its own;
/// * **mode 3**: the panorama in BG2 at 4 bits, where the layer above the
///   hero would be: a map that draws nothing above him;
/// * **flattened**: the same, for a map that does draw above the hero: what
///   it draws there goes into the background, and the 8x8 cells it covers
///   at least half of go to BG1's priority 1, in front of the hero;
/// * **mode 1**: the map at 4 bits in BG1 and BG2 and the panorama at 2 in
///   BG3: for a map that would put much on the wrong side of the hero
///   flattened —see `ABOVE_LOST_MAX` in `layers.rs`—;
/// * **painted**: the panorama is the map —fixed to it, and the ChipSet
///   draws nothing—, and the whole map goes in BG1 at 4 bits, a tile per
///   cell, which the console uploads as they come into view: see
///   [`crate::background::painted`]. Only if the project asks for it;
/// * **black**: it fits none of those, and the map is black where it would
///   show, as before there were panoramas;
/// * **veiled**: with a veil over it —a translucent picture over the whole
///   screen, see `request::Veil`—, the panorama in BG2 at 4 bits as in mode
///   3, the map flattened as in flattened but at 4 bits in BG1, and the veil
///   at 2 bits in BG3: mode 1, see [`crate::background::veiled`]. Instead of
///   mode 3, flattened or mode 1 on a map with a veil, if it fits; if not,
///   the map goes one of those and the veil is left out.
///
/// A request names one by [`Way::name`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    Hidden,
    Baked,
    Mode3,
    Flattened,
    Mode1,
    Painted,
    Black,
    Veiled,
}

impl Way {
    /// The name the request and the answer give it.
    pub fn name(self) -> &'static str {
        match self {
            Way::Hidden => "hidden",
            Way::Baked => "baked",
            Way::Mode3 => "mode3",
            Way::Flattened => "flattened",
            Way::Mode1 => "mode1",
            Way::Painted => "painted",
            Way::Black => "black",
            Way::Veiled => "veiled",
        }
    }

    /// What it is, for the report of a map that does not fit.
    pub fn what(self) -> &'static str {
        match self {
            Way::Hidden => "the map covers its panorama everywhere, which is not drawn",
            Way::Baked => "the panorama is drawn into the ground",
            Way::Mode3 => "the panorama in the layer above the hero, which the map leaves empty",
            Way::Flattened => {
                "what goes above the hero is drawn into the ground, and the panorama takes its layer"
            }
            Way::Mode1 => "the ground at 4 bits and the panorama at 2, in a layer of its own",
            Way::Painted => "the panorama is the map's picture, a tile a cell",
            Way::Black => "the panorama is not drawn: black where it would show",
            Way::Veiled => "the panorama under a translucent picture over the whole screen",
        }
    }

    /// Why a way that comes after the one that went was not tried.
    pub const NOT_NEEDED: &'static str =
        "another way converted before it was reached: whether this one leaves more room was not \
         worked out";

    pub fn from_name(name: &str) -> Option<Way> {
        [
            Way::Hidden,
            Way::Baked,
            Way::Mode3,
            Way::Flattened,
            Way::Mode1,
            Way::Painted,
            Way::Black,
            Way::Veiled,
        ]
        .into_iter()
        .find(|w| w.name() == name)
    }
}

/// How a map shows its panorama, once the way says it gets a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Mode 3, the panorama in BG2 at 4 bits.
    Three,
    /// Mode 1, the panorama in BG3 at 2 bits.
    One,
    /// Mode 1, the panorama is the map, in BG1 at 4 bits: a painted map.
    Painted,
    /// Mode 1, the panorama in BG2 at 4 bits as in mode 3, under a veil in
    /// BG3: [`Way::Veiled`].
    Veiled,
}

impl Mode {
    /// The BGMODE value.
    pub fn number(self) -> u8 {
        match self {
            Mode::Three => 3,
            Mode::One => 1,
            // Not BGMODE: the number the layouts and the `.inc` know it by.
            Mode::Painted => 4,
            Mode::Veiled => 5,
        }
    }
}

/// The panorama, converted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panorama {
    pub mode: Mode,
    /// Its tiles, at 4 or 2 bits, tile 0 blank.
    pub tiles: Vec<u8>,
    /// One entry per cell of the converted stretch, rows of columns. The
    /// tile numbers count from the layer's base and from 0: where they land
    /// is the VRAM layout's.
    pub tilemap: Vec<Vec<u16>>,
    /// The colour-memory entry its colours start at, and its words.
    pub first: usize,
    pub cgram: Vec<u16>,
    /// In mode 1, the colour that goes to the screen's backdrop.
    pub backdrop: Option<u16>,
    /// How many distinct tiles it had, with flips, before grouping; how many
    /// colours, and how many it kept.
    pub distinct: usize,
    pub colors: usize,
    pub kept: usize,
    pub merges: Vec<Merge>,
    /// The other pictures a `ChangePBG` names, converted the same way and
    /// in the same tiles of VRAM, in the order they were asked for: each
    /// one, or why it could not be. In mode 3 they all start at the same
    /// colour-memory entry, the first of the most palettes any of them
    /// takes, so that swapping them is swapping their words; in mode 1
    /// they are BG3's palettes 4 to 7, as this one; painted, all have this
    /// one's colours and tilemap: see `painted`.
    pub extras: Vec<std::result::Result<Panorama, String>>,
}

impl Panorama {
    /// Its words with as many empty ones in front as take it back to
    /// colour-memory entry `first`, which is not after its own.
    pub fn from_entry(&mut self, first: usize) {
        let pad = self.first - first;
        self.cgram.splice(0..0, std::iter::repeat_n(0, pad));
        self.first = first;
    }
}

/// A cell turned four ways: as it is, mirrored across x, across y, both.
fn flipped(cell: &Cell, k: usize) -> Cell {
    let mut out = *cell;
    if k & 1 != 0 {
        for row in out.iter_mut() {
            row.reverse();
        }
    }
    if k & 2 != 0 {
        out.reverse();
    }
    out
}

/// The way of turning a cell that comes first: what two mirrored cells
/// share, and which of the four turns gives it.
fn canonical(cell: &Cell) -> (Cell, usize) {
    (0..4)
        .map(|k| (flipped(cell, k), k))
        .min_by(|a, b| a.0.cmp(&b.0))
        .unwrap()
}

/// The grid with at most `max` distinct cells, mirrors counted as one: each
/// group of alike cells drawn with one of them, turned the way each cell
/// was. Answers the grid and how many distinct cells there were.
fn grouped(grid: &Grid, max: usize) -> (Grid, usize) {
    let mut index: HashMap<Cell, usize> = HashMap::new();
    let mut tiles: Vec<Cell> = Vec::new();
    let mut weights: Vec<f32> = Vec::new();
    let mut of_cell: Vec<(usize, usize)> = Vec::with_capacity(grid.cells.len());
    let mut uses = vec![0f32; grid.cells.len()];
    for &n in &grid.at {
        uses[n] += 1.0;
    }
    for (i, cell) in grid.cells.iter().enumerate() {
        let (canon, k) = canonical(cell);
        let t = *index.entry(canon).or_insert_with(|| {
            tiles.push(canon);
            weights.push(0.0);
            tiles.len() - 1
        });
        weights[t] += uses[i];
        of_cell.push((t, k));
    }
    let distinct = tiles.len();
    let drawn = adeleine::group_tiles(&tiles, &weights, max);
    let cells = of_cell
        .iter()
        // Turning twice the same way undoes it, so the cell's own turn takes
        // the canonical drawing back to how the cell had it.
        .map(|&(t, k)| flipped(&tiles[drawn[t]], k))
        .collect();
    (
        Grid {
            columns: grid.columns,
            rows: grid.rows,
            at: grid.at.clone(),
            cells,
        },
        distinct,
    )
}

/// Groups and converts, and if the palettes split some group into more
/// tiles than `budget`, groups tighter and tries again.
fn fitted(
    grid: &Grid,
    budget: usize,
    convert: impl Fn(
        &Grid,
    ) -> Result<(
        voodoo::Converted,
        Picture,
        Vec<Vec<Color>>,
        Vec<Merge>,
        Grid,
    )>,
) -> Result<(
    voodoo::Converted,
    Picture,
    Vec<Vec<Color>>,
    Vec<Merge>,
    usize,
)> {
    // Tile 0 is the blank one.
    let mut max = budget - 1;
    loop {
        let (grid_now, distinct) = grouped(grid, max);
        let (done, picture, palettes, merges, _) = convert(&grid_now)?;
        if done.report.tiles <= budget {
            return Ok((done, picture, palettes, merges, distinct));
        }
        let over = done.report.tiles - budget;
        if max <= over + 1 {
            return Err(Bad::new(format!(
                "the panorama does not fit in {budget} tiles however its cells are grouped"
            )));
        }
        max -= over;
    }
}

/// The panorama in mode 3: BG2 at 4 bits, in at most `free` palettes, the
/// last ones of the lower half of colour memory, and `budget` tiles.
/// Answers it with what was decided, as an indexed picture of colour-memory
/// entries.
pub fn mode3(
    picture: &rm2k_render::Picture,
    free: usize,
    budget: usize,
) -> Result<(Panorama, Picture)> {
    let grid = Grid::quantize(picture);
    let colors_before = counts(&[&grid]).len();
    let (done, decided, palettes, merges, distinct) = fitted(&grid, budget, |g| {
        let (mut grids, palettes, merges) = reduce(&[g], free, adeleine::USABLE_COLORS)?;
        let g = grids.remove(0);
        let first = crate::background::layers::BG_PALETTES - palettes.len();
        let (done, picture) = four_bits(&g, &palettes, first)?;
        Ok((done, picture, palettes, merges, g))
    })?;
    let first = (crate::background::layers::BG_PALETTES - palettes.len()) * COLORS_PER_PALETTE;
    let cgram = (first..first + palettes.len() * COLORS_PER_PALETTE)
        .map(|e| u16::from_le_bytes([done.cgram[2 * e], done.cgram[2 * e + 1]]))
        .collect();
    Ok((
        Panorama {
            mode: Mode::Three,
            tiles: done.tiles,
            tilemap: done.tilemap,
            first,
            cgram,
            backdrop: None,
            distinct,
            colors: colors_before,
            kept: palettes.iter().flatten().collect::<BTreeSet<_>>().len(),
            merges,
            extras: Vec::new(),
        },
        decided,
    ))
}

/// A grid at 4 bits in `palettes` from palette `first`: each cell takes the
/// first palette that has all its colours.
fn four_bits(
    grid: &Grid,
    palettes: &[Vec<Color>],
    first: usize,
) -> Result<(voodoo::Converted, Picture)> {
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
            "the panorama's cell at column {x}, row {y} fits in none of its palettes"
        )));
    }
    let mut entries: Vec<Option<Color>> = vec![None; voodoo::ENTRIES];
    for (i, palette) in palettes.iter().enumerate() {
        let base = (first + i) * COLORS_PER_PALETTE;
        entries[base] = Some([0, 0, 0]);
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
    options.max_tiles = MAX_TILES;
    let done = voodoo::convert(&picture, &[], &options)?;
    Ok((done, picture))
}

/// The most colours, at 15 bits, of a picture drawn by hand: each is there
/// on purpose, and a grain between two of them is dirt. Over the panoramas
/// at 2 bits of the thirteen games and the test game, on 2026-12-20, the
/// pixel art has from 6 to 17 and the paintings, photographs and skies from
/// 31 up.
const DRAWN_BY_HAND: usize = 24;

/// Whether a panorama is a painting, which is better dithered than in
/// bands, and not pixel art: by how many colours it has.
pub fn is_a_painting(picture: &rm2k_render::Picture) -> bool {
    counts(&[&Grid::quantize(picture)]).len() > DRAWN_BY_HAND
}

/// The panorama in mode 1: BG3 at 2 bits, palettes 4 to 7, the colour it
/// draws most on the backdrop, and `budget` tiles.
///
/// Its colours can be `dither`ed between the ones its palettes keep: see
/// [`dithered_palettes`].
pub fn mode1(
    picture: &rm2k_render::Picture,
    budget: usize,
    dither: Option<Dither>,
) -> Result<(Panorama, Picture)> {
    let grid = Grid::quantize(picture);
    let colors_before = counts(&[&grid]).len();
    let backdrop = most_drawn(&grid)?;
    let (done, decided, palettes, merges, distinct) = fitted(&grid, budget, |g| {
        // The backdrop's pixels draw nothing: the screen's backdrop shows.
        let holed = without(g, backdrop);
        let (holed, palettes, merges) = match dither {
            None => two_bit_palettes(&holed, Some(backdrop))?,
            Some(how) => dithered_palettes(g, &holed, Some(backdrop), how)?,
        };
        let (done, picture) = two_bits(&holed, &palettes, backdrop)?;
        Ok((done, picture, palettes, merges, holed))
    })?;
    Ok((
        in_mode1(done, &palettes, backdrop, merges, distinct, colors_before),
        decided,
    ))
}

/// The colour a grid draws most, the first of them on a tie: what goes on
/// the screen's backdrop in mode 1.
fn most_drawn(grid: &Grid) -> Result<Color> {
    counts(&[grid])
        .iter()
        .fold(None::<(Color, u64)>, |best, &(c, n)| match best {
            Some((_, m)) if m >= n => best,
            _ => Some((c, n)),
        })
        .map(|(c, _)| c)
        .ok_or_else(|| Bad::new("the panorama draws nothing"))
}

/// A converted panorama in mode 1, as the map carries it.
fn in_mode1(
    done: voodoo::Converted,
    palettes: &[Vec<Color>],
    backdrop: Color,
    merges: Vec<Merge>,
    distinct: usize,
    colors: usize,
) -> Panorama {
    let first = MODE1_FIRST_PALETTE * MODE1_ENTRIES;
    let cgram = (first..first + MODE1_PALETTES * MODE1_ENTRIES)
        .map(|e| u16::from_le_bytes([done.cgram[2 * e], done.cgram[2 * e + 1]]))
        .collect();
    let mut kept: BTreeSet<Color> = palettes.iter().flatten().copied().collect();
    kept.insert(backdrop);
    Panorama {
        mode: Mode::One,
        tiles: done.tiles,
        tilemap: done.tilemap,
        first,
        cgram,
        backdrop: Some(voodoo::cgram_word((backdrop[0], backdrop[1], backdrop[2]))),
        distinct,
        colors,
        kept: kept.len(),
        merges,
        extras: Vec::new(),
    }
}

/// [`mode1`] for a painting —see [`is_a_painting`]—: dithered by Bayer's
/// matrix, and **the colours first and the tiles after**. The palettes are
/// chosen over the whole picture, every cell is drawn with its own, and
/// only then the tiles that are missed least are taken out, until `budget`
/// are left: Adeleine's `thin_tiles`.
///
/// [`mode1`] goes the other way round, [`grouped`] and then the colours,
/// which is right for flat drawings but not here: it made alike cells of
/// the original for a budget the grain then broke, so they were grouped
/// tighter still, and what was flattened no grain brought back. Over
/// fourteen paintings, in the same tiles, the mean distance from afar went
/// from 1.82 to 1.72 in CIEDE2000, and the jump from a cell to the next
/// from 1.98 to 1.80 (2026-12-20, the task
/// `a-palette-could-reach-the-next-cell-s-colour` of the-advocate-work).
pub fn painting(picture: &rm2k_render::Picture, budget: usize) -> Result<(Panorama, Picture)> {
    let grid = Grid::quantize(picture);
    let colors_before = counts(&[&grid]).len();
    let backdrop = most_drawn(&grid)?;
    let distinct: BTreeSet<Cell> = grid.cells.iter().map(|c| canonical(c).0).collect();
    let holed = without(&grid, backdrop);
    let (drawn, palettes, merges) =
        dithered_palettes(&grid, &holed, Some(backdrop), Dither::Ordered)?;
    // Tile 0 is the blank one.
    let fits = thinned(&drawn, &palettes, backdrop, budget - 1);
    let (done, decided) = two_bits(&fits, &palettes, backdrop)?;
    if done.report.tiles > budget {
        return Err(Bad::new(format!(
            "the panorama does not fit in {budget} tiles: {} are left",
            done.report.tiles
        )));
    }
    Ok((
        in_mode1(
            done,
            &palettes,
            backdrop,
            merges,
            distinct.len(),
            colors_before,
        ),
        decided,
    ))
}

/// The grid with at most `max` distinct cells, mirrors counted as one, each
/// drawn with another of its palette that looks like it. A cell that draws
/// nothing stays so, and is not counted: it is the blank tile.
fn thinned(grid: &Grid, palettes: &[Vec<Color>], backdrop: Color, max: usize) -> Grid {
    let mut index: HashMap<Cell, usize> = HashMap::new();
    let mut tiles: Vec<Cell> = Vec::new();
    let mut groups = Vec::new();
    let mut of_cell: Vec<Option<(usize, usize)>> = Vec::with_capacity(grid.cells.len());
    for cell in &grid.cells {
        let drawn = colors(cell);
        if drawn.is_empty() {
            of_cell.push(None);
            continue;
        }
        let (canon, turn) = canonical(cell);
        let tile = *index.entry(canon).or_insert_with(|| {
            tiles.push(canon);
            // The first palette that has it, as `two_bits` paints it.
            groups.push(
                palettes
                    .iter()
                    .position(|p| drawn.iter().all(|c| p.contains(c)))
                    .expect("drawn with one of the palettes"),
            );
            tiles.len() - 1
        });
        of_cell.push(Some((tile, turn)));
    }
    let mut weights = vec![0; tiles.len()];
    for &place in &grid.at {
        if let Some((tile, _)) = of_cell[place] {
            weights[tile] += 1;
        }
    }
    let left = adeleine::thin_tiles(&tiles, &groups, &weights, max, backdrop);
    let cells = of_cell
        .iter()
        .map(|place| match *place {
            None => [[None; CELL]; CELL],
            Some((tile, turn)) => {
                let to = left[tile];
                let turned = adeleine::fuse::flipped(&tiles[to.tile], to.flip_x, to.flip_y);
                flipped(&turned, turn)
            }
        })
        .collect();
    Grid {
        columns: grid.columns,
        rows: grid.rows,
        at: grid.at.clone(),
        cells,
    }
}

/// A veil in BG3 —see [`Way::Veiled`]—: at 2 bits in BG3's palettes 4 to 7,
/// three colours each and no backdrop, since the screen's is the window's
/// and shows on the window's lines; and `budget` tiles. A veil is opaque:
/// every pixel draws one of its twelve colours.
/// `dither` as in [`mode1`].
pub fn veil(
    picture: &rm2k_render::Picture,
    budget: usize,
    dither: Option<Dither>,
) -> Result<(Panorama, Picture)> {
    let grid = Grid::quantize(picture);
    let colors_before = counts(&[&grid]).len();
    let (done, decided, palettes, merges, distinct) = fitted(&grid, budget, |g| {
        let (g, palettes, merges) = match dither {
            None => two_bit_palettes(g, None)?,
            Some(how) => dithered_palettes(g, g, None, how)?,
        };
        let (done, picture) = two_bits(&g, &palettes, [0, 0, 0])?;
        Ok((done, picture, palettes, merges, g))
    })?;
    let first = MODE1_FIRST_PALETTE * MODE1_ENTRIES;
    let cgram = (first..first + MODE1_PALETTES * MODE1_ENTRIES)
        .map(|e| u16::from_le_bytes([done.cgram[2 * e], done.cgram[2 * e + 1]]))
        .collect();
    Ok((
        Panorama {
            mode: Mode::One,
            tiles: done.tiles,
            tilemap: done.tilemap,
            first,
            cgram,
            backdrop: None,
            distinct,
            colors: colors_before,
            kept: palettes.iter().flatten().collect::<BTreeSet<_>>().len(),
            merges,
            extras: Vec::new(),
        },
        decided,
    ))
}

/// The grid with the pixels of `color` drawing nothing.
fn without(grid: &Grid, color: Color) -> Grid {
    Grid {
        columns: grid.columns,
        rows: grid.rows,
        at: grid.at.clone(),
        cells: grid
            .cells
            .iter()
            .map(|cell| cell.map(|row| row.map(|p| p.filter(|c| *c != color))))
            .collect(),
    }
}

/// The 2-bit palettes: three colours each, and the `backdrop` in mode 1,
/// which every cell has besides: what is nearer to it than to its
/// palette's three draws nothing, as its own pixels do.
fn two_bit_palettes(
    grid: &Grid,
    backdrop: Option<Color>,
) -> Result<(Grid, Vec<Vec<Color>>, Vec<Merge>)> {
    if grid.cells.iter().all(|c| colors(c).is_empty()) {
        return Ok((grid.clone(), Vec::new(), Vec::new()));
    }
    let (mut grids, palettes, merges) =
        reduce_over(&[grid], MODE1_PALETTES, MODE1_COLORS, backdrop)?;
    let drawn = grids.remove(0);
    let drawn = match backdrop {
        Some(color) => without(&drawn, color),
        None => drawn,
    };
    Ok((drawn, palettes, merges))
}

/// [`two_bit_palettes`], each place then drawn from `source` —the grid
/// before the palettes, which `holed` is with the backdrop's pixels taken
/// out, in mode 1— with its palette's colours alone, and the backdrop's,
/// dithered `how`: Adeleine's [`adeleine::dither_tile`]. Where a colour fell
/// between two the palettes keep, a grain of both instead of a band.
///
/// Each cell is dithered **the way of turning it that comes first** and
/// turned back, as [`grouped`] draws it, so that two mirrored places of
/// one palette stay one tile; what it costs in tiles is the bands the
/// palettes merged into one cell that the grain keeps apart, and
/// [`fitted`] groups tighter if they pass the budget.
fn dithered_palettes(
    source: &Grid,
    holed: &Grid,
    backdrop: Option<Color>,
    how: Dither,
) -> Result<(Grid, Vec<Vec<Color>>, Vec<Merge>)> {
    if holed.cells.iter().all(|c| colors(c).is_empty()) {
        return Ok((holed.clone(), Vec::new(), Vec::new()));
    }
    let totals = counts(&[holed]);
    let tiles: Vec<BTreeSet<Color>> = holed.at.iter().map(|&i| colors(&holed.cells[i])).collect();
    let reduced =
        super::reduce_colors_over(&totals, &tiles, MODE1_PALETTES, MODE1_COLORS, backdrop)?;
    let palettes: Vec<Vec<Color>> = reduced
        .palettes
        .into_iter()
        .map(|g| g.into_iter().collect())
        .collect();
    let mut index: HashMap<Cell, usize> = HashMap::new();
    let mut cells = Vec::new();
    let mut at = Vec::with_capacity(holed.at.len());
    for (place, decided) in source.at.iter().zip(&reduced.tiles) {
        let mut allowed: Vec<Color> = decided
            .palette
            .map(|p| palettes[p].clone())
            .unwrap_or_default();
        allowed.extend(backdrop);
        let (canon, k) = canonical(&source.cells[*place]);
        let drawn = flipped(&adeleine::dither_tile(&canon, &allowed, how), k)
            .map(|row| row.map(|p| p.filter(|c| Some(*c) != backdrop)));
        let number = *index.entry(drawn).or_insert_with(|| {
            cells.push(drawn);
            cells.len() - 1
        });
        at.push(number);
    }
    Ok((
        Grid {
            columns: holed.columns,
            rows: holed.rows,
            at,
            cells,
        },
        palettes,
        reduced.merges.into_iter().map(Merge::from).collect(),
    ))
}

/// A grid at 2 bits in BG3's palettes 4 to 7.
fn two_bits(
    grid: &Grid,
    palettes: &[Vec<Color>],
    backdrop: Color,
) -> Result<(voodoo::Converted, Picture)> {
    let sets: Vec<BTreeSet<Color>> = palettes
        .iter()
        .map(|p| p.iter().copied().collect())
        .collect();
    let tables: Vec<HashMap<Color, u8>> = palettes
        .iter()
        .enumerate()
        .map(|(i, palette)| {
            let base = (MODE1_FIRST_PALETTE + i) * MODE1_ENTRIES;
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
            "the panorama's cell at column {x}, row {y} fits in none of its palettes"
        )));
    }
    let mut entries: Vec<Option<Color>> = vec![None; voodoo::ENTRIES];
    entries[0] = Some(backdrop);
    for (i, palette) in palettes.iter().enumerate() {
        let base = (MODE1_FIRST_PALETTE + i) * MODE1_ENTRIES;
        entries[base] = Some(backdrop);
        for k in 0..MODE1_COLORS {
            entries[base + k + 1] = Some(palette.get(k).copied().unwrap_or([0, 0, 0]));
        }
    }
    let picture = Picture {
        width: grid.columns * CELL,
        height: grid.rows * CELL,
        pixels,
        colors: memory(&entries),
    };
    let mut options = Options::at(2);
    options.max_tiles = MAX_TILES;
    let done = voodoo::convert(&picture, &[], &options)?;
    Ok((done, picture))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fog's gradient: a grey that goes from dark to light across the
    /// picture, a 15-bit level every eight pixels, with a blue that drifts
    /// down it so that it has more colours than four palettes of three
    /// hold.
    fn gradient() -> rm2k_render::Picture {
        let (width, height) = (256, 32);
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let level = (x / 8) as u8 * 8;
                rgba.extend([level, level, level.saturating_add(y as u8 / 8 * 8), 255]);
            }
        }
        rm2k_render::Picture {
            width,
            height,
            rgba,
        }
    }

    /// A 5-bit channel in linear light, how the eye adds two pixels: a
    /// plain gamma of 2.2 is near enough to compare.
    fn light(v: u8) -> f64 {
        (f64::from(v) / 31.0).powf(2.2)
    }

    /// Each column's mean colour, in linear light, of an indexed picture.
    fn columns(p: &Picture) -> Vec<[f64; 3]> {
        (0..p.width)
            .map(|x| {
                let mut sum = [0.0; 3];
                for y in 0..p.height {
                    let (r, g, b) = p.colors[p.pixels[y * p.width + x] as usize].unwrap();
                    for (k, v) in [r, g, b].into_iter().enumerate() {
                        sum[k] += light(v) / p.height as f64;
                    }
                }
                sum
            })
            .collect()
    }

    /// How far each column's mean is from the source's, summed: what a band
    /// costs, which dithering pays back.
    fn error(p: &Picture, source: &rm2k_render::Picture) -> f64 {
        let want: Vec<[f64; 3]> = (0..source.width)
            .map(|x| {
                let mut sum = [0.0; 3];
                for y in 0..source.height {
                    let at = (y * source.width + x) * 4;
                    for (k, s) in sum.iter_mut().enumerate() {
                        *s += light(source.rgba[at + k] >> 3) / source.height as f64;
                    }
                }
                sum
            })
            .collect();
        columns(p)
            .iter()
            .zip(&want)
            .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f64>())
            .sum()
    }

    /// Dithered, a veil keeps the colours and the palettes it had —the
    /// decision of which ones is the reduction's, before— and draws only
    /// with them, but where the gradient fell between two it mixes both:
    /// the columns' means come nearer the source's, and the cells the bands
    /// had made alike come apart, so there are more tiles.
    #[test]
    fn a_dithered_veil_keeps_its_colours_and_breaks_its_bands() {
        let source = gradient();
        let (flat, flat_picture) = veil(&source, 1024, None).unwrap();
        for how in [Dither::Ordered, Dither::Diffused] {
            let (dithered, picture) = veil(&source, 1024, Some(how)).unwrap();
            assert_eq!(dithered.cgram, flat.cgram, "{how:?}");
            assert_eq!(dithered.kept, flat.kept, "{how:?}");
            assert!(
                dithered.tiles.len() > flat.tiles.len(),
                "{how:?}: {} bytes of tiles against {}",
                dithered.tiles.len(),
                flat.tiles.len()
            );
            let (was, now) = (error(&flat_picture, &source), error(&picture, &source));
            assert!(now < was * 0.6, "{how:?}: {now} against {was}");
        }
    }

    /// A gradient of many colours is a painting, and the same one in four
    /// greys is drawn by hand.
    #[test]
    fn a_painting_is_told_from_pixel_art_by_its_colours() {
        let painting = gradient();
        assert!(is_a_painting(&painting));
        let mut drawn = painting;
        for pixel in drawn.rgba.chunks_exact_mut(4) {
            let grey = pixel[0] & 0xC0;
            pixel[..3].copy_from_slice(&[grey; 3]);
        }
        assert!(!is_a_painting(&drawn));
    }

    /// In mode 1 the backdrop is a fourth colour of every cell, and the
    /// dither draws with it too —as a hole, where the backdrop shows—.
    #[test]
    fn a_dithered_panorama_in_mode1_mixes_the_backdrop_too() {
        let source = gradient();
        let (flat, _) = mode1(&source, 1024, None).unwrap();
        let (dithered, picture) = mode1(&source, 1024, Some(Dither::Ordered)).unwrap();
        assert_eq!(dithered.backdrop, flat.backdrop);
        assert_eq!(dithered.cgram, flat.cgram);
        // Entry 0 of a palette —the backdrop— in cells that also draw
        // another colour.
        let mixed = (0..picture.height / CELL)
            .flat_map(|cy| (0..picture.width / CELL).map(move |cx| (cx, cy)))
            .filter(|&(cx, cy)| {
                let cell: BTreeSet<u8> = (0..CELL * CELL)
                    .map(|i| {
                        picture.pixels
                            [(cy * CELL + i / CELL) * picture.width + cx * CELL + i % CELL]
                            % MODE1_ENTRIES as u8
                    })
                    .collect();
                cell.contains(&0) && cell.len() > 1
            })
            .count();
        assert!(mixed > 0);
    }

    /// A painting gets in whatever tiles it is given, drawn with its own
    /// palettes, which the budget does not move: they are chosen before.
    #[test]
    fn a_painting_fits_by_its_tiles_and_not_by_its_colours() {
        let source = gradient();
        let (whole, whole_picture) = painting(&source, 1024).unwrap();
        let (tight, tight_picture) = painting(&source, 24).unwrap();
        let tiles = |p: &Panorama| p.tiles.len() / 16;
        assert!(tiles(&whole) > 24, "{} tiles", tiles(&whole));
        assert!(tiles(&tight) <= 24, "{} tiles", tiles(&tight));
        assert_eq!(whole.cgram, tight.cgram);
        assert_eq!(whole.backdrop, tight.backdrop);
        // And nearer the source than grouped before its colours.
        let (_, before) = mode1(&source, 24, Some(Dither::Ordered)).unwrap();
        let (was, now) = (error(&before, &source), error(&tight_picture, &source));
        assert!(now < was, "{now} against {was}");
        assert!(error(&whole_picture, &source) <= now);
    }

    /// In mode 1 every cell has the backdrop too, so a colour nearer to it
    /// than to its palette's three is drawn with it: more of the gradient
    /// than the one level that is the backdrop's own.
    #[test]
    fn what_is_near_the_backdrop_in_mode1_is_drawn_with_it() {
        let source = gradient();
        let (panorama, picture) = mode1(&source, 1024, None).unwrap();
        let word = panorama.backdrop.unwrap();
        let own = Grid::quantize(&source);
        let pixels = |c: Color| {
            counts(&[&own])
                .iter()
                .find(|(d, _)| *d == c)
                .map_or(0, |&(_, n)| n as usize)
        };
        let backdrop = [0, 5, 10].map(|k| (word >> k & 31) as u8);
        let holes = picture
            .pixels
            .iter()
            .filter(|&&p| p % MODE1_ENTRIES as u8 == 0)
            .count();
        assert!(
            pixels(backdrop) > 0 && holes > pixels(backdrop),
            "{holes} pixels of the backdrop's, {} its own",
            pixels(backdrop)
        );
    }

    /// The same cell mirrored is one tile dithered as it was flat: each
    /// place is dithered the way of turning it that comes first.
    #[test]
    fn a_mirrored_cell_dithered_is_still_one_tile() {
        // Its levels not on the cells' edges, so that a cell is not its
        // own mirror.
        let mut half = gradient();
        for y in 0..half.height {
            for x in 0..half.width {
                let level = ((x + 3) * 31 / half.width) as u8 * 8;
                let at = (y * half.width + x) * 4;
                half.rgba[at..at + 3].copy_from_slice(&[level, level, level]);
            }
        }
        let (width, height) = (half.width * 2, half.height);
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let sx = if x < half.width { x } else { width - 1 - x };
                let at = (y * half.width + sx) * 4;
                rgba.extend_from_slice(&half.rgba[at..at + 4]);
            }
        }
        let mirrored = rm2k_render::Picture {
            width,
            height,
            rgba,
        };
        for how in [Dither::Ordered, Dither::Diffused] {
            let (one, _) = veil(&half, 1024, Some(how)).unwrap();
            let (two, _) = veil(&mirrored, 1024, Some(how)).unwrap();
            assert_eq!(one.tiles.len(), two.tiles.len(), "{how:?}");
        }
    }
}
