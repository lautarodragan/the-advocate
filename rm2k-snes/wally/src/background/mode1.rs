//! A map with a panorama and something above the hero: mode 1.
//!
//! Mode 3 has two layers and that map needs three —the panorama, the map
//! behind the hero and the layer in front of it—, so it goes in mode 1:
//! BG1 is the map at 4 bits, BG2 the layer above and the message window as
//! in mode 3, and BG3 the panorama at 2 bits, behind everything.
//!
//! The map loses what the 8-bit background never had to do: **split its
//! colours into palettes of fifteen**, one per cell. The lower half of
//! colour memory goes, in order:
//!
//! ```text
//!   palette 0     the backdrop and the message window, as in mode 3
//!   palette 1     the panorama: BG3's palettes 4 to 7, three colours each
//!   palettes 2..  the map, as few as fit it, five at most
//!   the last ones the layer above, as many as are left —one at least—
//! ```
//!
//! The map chooses first, as the 8-bit background does: it keeps the
//! palettes it needs for its colours without merging, if five are enough,
//! and the layer above takes what is left.
//!
//! **A map with shades and no panorama** goes the same way, with its
//! shades in BG3 where the panorama would be —[`PanoramaAsk::shade`]—: at
//! 2 bits in BG3's palettes 4 to 7 as a veil is, with no backdrop, since
//! where a shade draws nothing the map has to show whole; and with the
//! map's tilemap, which the blocks carry. See `runtime/shade.s` in
//! the-advocate, which blends it.
//!
//! **And a map with neither, whose ground does not fit VRAM at 8 bits**
//! —[`ground`]—: BG3 is off, its palette is the map's too, and what a tile
//! takes is half. See `FourBits` in `map.rs`, which decides when.

use crate::background::fail::{Bad, Result};
use crate::background::grid::{colors, counts, Grid, CELL};
use crate::background::layers::{
    animations, cgram_reserved, convert_above, decided, memory, paint, split_above, split_above_by,
    Background, Converted, Decided, PanoramaAsk, Run, BG_PALETTES, COLORS_PER_PALETTE, MAX_TILES,
};
use crate::background::panorama::{self, Panorama};
use crate::background::Merge;
use adeleine::Color;
use rm2k_render::{Family, Layers};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use voodoo::{Options, Picture};

/// The map's first palette: after the window's and the panorama's.
pub const FIRST_MAP_PALETTE: usize = 2;
/// The most the map can take, so that the layer above keeps one.
pub const MAX_MAP_PALETTES: usize = BG_PALETTES - FIRST_MAP_PALETTE - 1;
/// The first palette of a map with nothing in BG3: after the window's.
const FIRST_GROUND_PALETTE: usize = 1;

/// [`panorama::reduce`] for the places of the map: the colours each place
/// draws in any drawing of the animation have to fit in one palette.
pub(crate) fn reduce_places(
    grids: &[&Grid],
    places: &[BTreeSet<Color>],
) -> Result<(Vec<HashMap<Color, Color>>, Vec<Vec<Color>>, Vec<Merge>)> {
    let totals = counts(grids);
    let reduced = super::reduce_colors(&totals, places, MAX_MAP_PALETTES, adeleine::USABLE_COLORS)?;
    Ok(by_place(places, reduced))
}

/// Adeleine's answer by place: where each one's colours go, the palettes,
/// each in order, and what was merged.
fn by_place(
    places: &[BTreeSet<Color>],
    reduced: adeleine::Reduced,
) -> (Vec<HashMap<Color, Color>>, Vec<Vec<Color>>, Vec<Merge>) {
    let mappings = places
        .iter()
        .zip(&reduced.tiles)
        .map(|(tile, decided)| {
            tile.iter()
                .copied()
                .zip(decided.mapping.iter().copied())
                .collect()
        })
        .collect();
    (
        mappings,
        reduced
            .palettes
            .into_iter()
            .map(|g| g.into_iter().collect())
            .collect(),
        reduced.merges.into_iter().map(Merge::from).collect(),
    )
}

/// A map's two layers with their colours reduced to the palettes each got.
struct Reduced {
    base: Grid,
    variants: Vec<(Family, Vec<Grid>)>,
    palettes: Vec<Vec<Color>>,
    merges: Vec<Merge>,
    above: Grid,
    above_palettes: Vec<Vec<Color>>,
    above_merges: Vec<Merge>,
}

/// What each place of the map draws with, in every drawing of the
/// animation: a tilemap entry names one palette for all of them.
fn place_sets(grids: &[&Grid]) -> Vec<BTreeSet<Color>> {
    let (columns, rows) = (grids[0].columns, grids[0].rows);
    let mut sets = Vec::with_capacity(columns * rows);
    for cy in 0..rows {
        for cx in 0..columns {
            let mut s = BTreeSet::new();
            for g in grids {
                s.extend(colors(g.cell(cx, cy)));
            }
            sets.push(s);
        }
    }
    sets
}

/// The base drawing and every other one of the animation.
fn drawings<'a>(base: &'a Grid, variants: &'a [(Family, Vec<Grid>)]) -> Vec<&'a Grid> {
    std::iter::once(base)
        .chain(variants.iter().flat_map(|(_, gs)| gs))
        .collect()
}

/// `base` and `variants` with the colours of each place sent where its
/// mapping says.
fn remapped(
    base: &Grid,
    variants: &[(Family, Vec<Grid>)],
    mappings: &[HashMap<Color, Color>],
) -> (Grid, Vec<(Family, Vec<Grid>)>) {
    (
        base.remap_places(mappings),
        variants
            .iter()
            .map(|(f, gs)| (*f, gs.iter().map(|g| g.remap_places(mappings)).collect()))
            .collect(),
    )
}

/// The map's palettes beside a panorama's or its shades': the map first, as
/// few as fit it, and the layer above in what is left.
fn map_first(base: &Grid, variants: &[(Family, Vec<Grid>)], above: &Grid) -> Result<Reduced> {
    let all = drawings(base, variants);
    // What a place draws in all the animation drawings goes together: its
    // tilemap entry names one palette for every drawing.
    let (mappings, palettes, merges) = reduce_places(&all, &place_sets(&all))?;
    let (base, variants) = remapped(base, variants, &mappings);
    let free = BG_PALETTES - FIRST_MAP_PALETTE - palettes.len();
    let (above, above_palettes, above_merges) = split_above(above, free)?;
    Ok(Reduced {
        base,
        variants,
        palettes,
        merges,
        above,
        above_palettes,
        above_merges,
    })
}

/// How far what the player sees of two layers is from what they were, with
/// the one above over the other: the sum over its pixels of
/// `adeleine::lab_distance`.
fn seen_loss(base: (&Grid, &Grid), above: (&Grid, &Grid)) -> i64 {
    let mut sums: HashMap<[usize; 4], i64> = HashMap::new();
    let mut total = 0;
    for i in 0..base.0.at.len() {
        let key = [base.0.at[i], base.1.at[i], above.0.at[i], above.1.at[i]];
        total += *sums.entry(key).or_insert_with(|| {
            let cells = [
                &base.0.cells[key[0]],
                &base.1.cells[key[1]],
                &above.0.cells[key[2]],
                &above.1.cells[key[3]],
            ];
            let mut sum = 0;
            for y in 0..CELL {
                for x in 0..CELL {
                    let [b, c, u, v] = cells.map(|cell| cell[y][x]);
                    if let (Some(p), Some(q)) = (u.or(b), v.or(c)) {
                        sum += adeleine::lab_distance(p, q);
                    }
                }
            }
            sum
        });
    }
    total
}

/// The palettes of a map with nothing in BG3: the seven after the window's,
/// split between the map and the layer above **the way the player sees less
/// change**, both reduced in Lab. The map does not go first here: at 4 bits
/// it always has colours to lose, and with six palettes for it a layer above
/// of forty colours was left with fifteen.
fn best_split(base: &Grid, variants: &[(Family, Vec<Grid>)], above: &Grid) -> Result<Reduced> {
    let all = drawings(base, variants);
    let sets = place_sets(&all);
    let totals = counts(&all);
    let palettes = BG_PALETTES - FIRST_GROUND_PALETTE;
    let mut best: Option<(i64, Reduced)> = None;
    let mut most = palettes - 1;
    loop {
        let (mappings, own, merges) = by_place(
            &sets,
            super::reduce_colors_in_lab(&totals, &sets, most, adeleine::USABLE_COLORS)?,
        );
        let taken = own.len();
        let (new_base, new_variants) = remapped(base, variants, &mappings);
        let (new_above, above_palettes, above_merges) =
            split_above_by(above, palettes - taken, super::reduce_colors_in_lab)?;
        let loss = seen_loss((base, &new_base), (above, &new_above));
        if best.as_ref().is_some_and(|(least, _)| loss >= *least) {
            // Giving the layer above one more lost more than it won, and so
            // would another: each one more is worth less to it and costs the
            // map more.
            break;
        }
        // With the layer above whole, fewer palettes for the map only lose.
        let whole = above_merges.is_empty();
        best = Some((
            loss,
            Reduced {
                base: new_base,
                variants: new_variants,
                palettes: own,
                merges,
                above: new_above,
                above_palettes,
                above_merges,
            },
        ));
        if whole || taken <= 1 {
            break;
        }
        most = taken - 1;
    }
    Ok(best.expect("one split at least").1)
}

/// The whole map in mode 1 with something in BG3: see the module.
pub fn convert(layers: &Layers, window_colors: usize, ask: &PanoramaAsk) -> Result<Converted> {
    whole(layers, window_colors, Some(ask))
}

/// The whole map in mode 1 with nothing in BG3: its ground at 4 bits, for
/// one whose tiles do not fit VRAM at 8. See the module.
pub fn ground(layers: &Layers, window_colors: usize) -> Result<Converted> {
    whole(layers, window_colors, None)
}

/// What goes in BG3: the panorama and the others a `ChangePBG` names, or
/// the shades.
fn in_bg3(ask: &PanoramaAsk) -> Result<(Panorama, Picture)> {
    let own = |picture: &rm2k_render::Picture| {
        if ask.checkered && ask.dither.is_none() && panorama::is_a_painting(picture) {
            panorama::painting(picture, ask.tiles)
        } else {
            panorama::mode1(picture, ask.tiles, ask.dither)
        }
    };
    let (mut pano, pano_picture) = if ask.shade {
        panorama::veil(ask.picture, ask.tiles, None)?
    } else {
        own(ask.picture)?
    };
    // The others in the same palettes of BG3, each with its own colours.
    pano.extras = ask
        .extras
        .iter()
        .map(|e| own(e).map(|(q, _)| q).map_err(|e| e.to_string()))
        .collect();
    Ok((pano, pano_picture))
}

fn whole(layers: &Layers, window_colors: usize, ask: Option<&PanoramaAsk>) -> Result<Converted> {
    let reserved = cgram_reserved(window_colors);
    if reserved > COLORS_PER_PALETTE {
        return Err(Bad::new(format!(
            "the message window takes {window_colors} colours and palette 0 holds {}",
            COLORS_PER_PALETTE - 1
        )));
    }
    let base = Grid::quantize(&layers.lower);
    let above = Grid::quantize(&layers.upper);
    let variants: Vec<(Family, Vec<Grid>)> = layers
        .variants
        .iter()
        .map(|(family, drawings)| (*family, drawings.iter().map(Grid::quantize).collect()))
        .collect();
    let colors_before = counts(&[&base]).len();
    let first_palette = match ask {
        Some(_) => FIRST_MAP_PALETTE,
        None => FIRST_GROUND_PALETTE,
    };
    let Reduced {
        base,
        variants,
        palettes,
        merges,
        above,
        above_palettes,
        above_merges,
    } = match ask {
        Some(_) => map_first(&base, &variants, &above)?,
        None => best_split(&base, &variants, &above)?,
    };
    let all = drawings(&base, &variants);
    let sets = place_sets(&all);

    let first_above = BG_PALETTES - above_palettes.len().max(1);
    let (above, above_picture) = convert_above(&above, &above_palettes, first_above, above_merges)?;

    // The map, each place in the first palette that has all it draws.
    let psets: Vec<BTreeSet<Color>> = palettes
        .iter()
        .map(|p| p.iter().copied().collect())
        .collect();
    let mut choice = Vec::with_capacity(sets.len());
    for (i, s) in sets.iter().enumerate() {
        if s.is_empty() {
            choice.push(None);
            continue;
        }
        let found = psets.iter().position(|p| s.is_subset(p)).ok_or_else(|| {
            Bad::new(format!(
                "the map's cell at column {}, row {} fits in none of its palettes",
                i % base.columns,
                i / base.columns
            ))
        })?;
        choice.push(Some(found));
    }
    let tables: Vec<HashMap<Color, u8>> = palettes
        .iter()
        .enumerate()
        .map(|(i, palette)| {
            let at = (first_palette + i) * COLORS_PER_PALETTE;
            palette
                .iter()
                .enumerate()
                .map(|(k, &c)| (c, (at + k + 1) as u8))
                .collect()
        })
        .collect();
    let bg3 = ask.map(|ask| in_bg3(ask)).transpose()?;
    let mut entries: Vec<Option<Color>> = vec![None; voodoo::ENTRIES];
    for (i, palette) in palettes.iter().enumerate() {
        let at = (first_palette + i) * COLORS_PER_PALETTE;
        entries[at] = Some([0, 0, 0]);
        for k in 0..COLORS_PER_PALETTE - 1 {
            entries[at + k + 1] = Some(palette.get(k).copied().unwrap_or([0, 0, 0]));
        }
    }
    let width = base.columns;
    let picture = |g: &Grid| Picture {
        width: g.columns * CELL,
        height: g.rows * CELL,
        pixels: paint(g, &tables, |cx, cy, _| choice[cy * width + cx]),
        colors: memory(&entries),
    };
    let (mut pictures, families) = decided(&base, &variants, picture);
    let mut options = Options::at(4);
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
        runs.push(Run {
            family,
            base: run.first,
            tiles: run.count,
            drawings: run.frames,
        });
    }
    // Colour memory from `reserved` up, as the 8-bit background's: the
    // two entries left in the window's palette, the panorama's palette and
    // the map's.
    let end = (first_palette + palettes.len()) * COLORS_PER_PALETTE;
    let mut cgram: Vec<u16> = (reserved..end)
        .map(|e| u16::from_le_bytes([done.cgram[2 * e], done.cgram[2 * e + 1]]))
        .collect();
    if let Some((pano, _)) = &bg3 {
        for (k, &word) in pano.cgram.iter().enumerate() {
            cgram[pano.first + k - reserved] = word;
        }
    }
    let used = palettes.iter().flatten().collect::<BTreeSet<_>>().len();
    pictures.push(Decided {
        name: "above".to_string(),
        picture: Rc::new(above_picture),
    });
    let shades = ask.is_some_and(|ask| ask.shade);
    let (panorama, shade) = match bg3 {
        Some((pano, picture)) => {
            pictures.push(Decided {
                name: if shades { "shade" } else { "panorama" }.to_string(),
                picture: Rc::new(picture),
            });
            if shades {
                (None, Some(pano))
            } else {
                (Some(pano), None)
            }
        }
        None => (None, None),
    };
    // The record counts a background's tiles in 64-byte units, an 8-bit
    // tile's, and a DMA uploads that many: at 4 bits an odd count gets a
    // blank tile after it.
    let mut tiles = done.tiles;
    if tiles.len() % 64 != 0 {
        tiles.resize(tiles.len().next_multiple_of(64), 0);
    }
    Ok(Converted {
        background: Background {
            cells: done.tilemap.iter().map(Vec::len).sum(),
            tiles,
            bpp: 4,
            cgram,
            tilemap: done.tilemap,
            colors: colors_before,
            used,
            budget: palettes.len() * (COLORS_PER_PALETTE - 1),
            merges,
            drawings: all.len(),
            runs,
        },
        above,
        panorama,
        shade,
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
        pictures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm2k_render::Picture as Drawing;

    /// `cells` 8x8 cells in a row, each with eight colours of its own from
    /// `first` on, in columns; `see_through`, with its last row empty.
    fn row(cells: usize, first: usize, see_through: bool) -> Drawing {
        let mut p = Drawing::transparent(8 * cells, 8);
        for y in 0..if see_through { 7 } else { 8 } {
            for x in 0..8 * cells {
                let k = first + x;
                let c = [k % 32 * 8, k / 32 * 64 + 40, 255 - k % 32 * 8].map(|c| c as u8);
                let at = (y * 8 * cells + x) * 4;
                p.rgba[at..at + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        p
    }

    /// With nothing in BG3 the seven palettes after the window's go where
    /// they lose the least that is seen: a layer above that covers the ground
    /// but for a row keeps more than the one the ground would leave it.
    #[test]
    fn the_palettes_go_where_they_are_seen() {
        let layers = Layers {
            lower: row(16, 0, false),
            upper: row(16, 0, true),
            variants: Vec::new(),
        };
        let done = ground(&layers, 13).unwrap();
        assert_eq!(done.background.bpp, 4);
        let above = BG_PALETTES - done.above.first;
        assert!(above >= 4, "{above} for the layer above");
        // And with nothing above, six are the ground's, from the first.
        let bare = Layers {
            upper: Drawing::transparent(8 * 16, 8),
            ..layers
        };
        let done = ground(&bare, 13).unwrap();
        assert_eq!(done.background.budget, 6 * (COLORS_PER_PALETTE - 1));
        let used: BTreeSet<u16> = done.background.tilemap[0]
            .iter()
            .map(|w| w >> 10 & 7)
            .collect();
        assert_eq!(used, (1..=6).collect());
        assert!(done.panorama.is_none() && done.shade.is_none());
    }
}
