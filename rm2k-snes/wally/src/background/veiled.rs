//! A map with a panorama of its own and a veil over it: mode 1.
//!
//! Mode 3 has two layers, and such a map needs three —the panorama, the
//! map and the veil, a translucent picture over the whole screen, see
//! `request::Veil`—. So it goes in mode 1: BG1 the map flattened at 4 bits,
//! what it draws above the hero raised to BG1's priority 1 as a flattened
//! map's; BG2 the panorama at 4 bits and the message window, as in mode 3;
//! and BG3 the veil at 2 bits, whole. The runtime keeps BG3 off the main
//! screen while the veil is down, and blends it over the rest at half
//! while it is up: see `veil.s`.
//!
//! The lower half of colour memory goes, in order:
//!
//! ```text
//!   palette 0     the backdrop and the message window
//!   palette 1     the veil: BG3's palettes 4 to 7, three colours each
//!   palettes 2..  the map, as few as fit it, five at most
//!   the last ones the panorama, as many as are left —one at least—
//! ```
//!
//! The map chooses first, as in mode 1; the panorama takes what is left, as
//! a panorama in mode 3 takes what the 8-bit background leaves.
//!
//! And so in VRAM: the map's tiles and the veil's share a region with no
//! fixed boundary —`VeilPieces` in rm2k-snes-mapdata's `vram.rs`—, the map's
//! first and the veil's right after them, so the veil gets the 2-bit tiles
//! the map leaves, four fewer for each 64-byte unit of the map's.

use crate::background::fail::{Bad, Result};
use crate::background::grid::{colors, counts, Grid, CELL};
use crate::background::layers::{
    cgram_reserved, convert_above, memory, paint, Background, Converted, Decided, Run, BG_PALETTES,
    COLORS_PER_PALETTE, MAX_TILES,
};
use crate::background::mode1::{reduce_places, FIRST_MAP_PALETTE};
use crate::background::panorama;
use adeleine::Color;
use rm2k_render::{Family, Layers};
use std::collections::{BTreeSet, HashMap};
use voodoo::{Options, Picture};

/// The map, the panorama and the veil, converted: see the module. `layers`
/// are the map's, flattened —nothing above—; `pano_tiles` the 4-bit tiles
/// the layout leaves the panorama, and `shared` the 2-bit ones of the
/// region the map and the veil share: the veil gets what the map leaves.
/// `dither`, how the veil's colours are dithered, if they are: see
/// `request::VeilDither`.
pub fn convert(
    layers: &Layers,
    window_colors: usize,
    pano: &rm2k_render::Picture,
    pano_tiles: usize,
    veil: &rm2k_render::Picture,
    shared: usize,
    dither: Option<adeleine::Dither>,
) -> Result<Converted> {
    let reserved = cgram_reserved(window_colors);
    if reserved > COLORS_PER_PALETTE {
        return Err(Bad::new(format!(
            "the message window takes {window_colors} colours and palette 0 holds {}",
            COLORS_PER_PALETTE - 1
        )));
    }
    let upper = Grid::quantize(&layers.upper);
    if upper.cells.iter().any(|c| !colors(c).is_empty()) {
        return Err(Bad::new(
            "under a veil the map is flattened, and this one still draws above the hero",
        ));
    }
    let base = Grid::quantize(&layers.lower);
    let variants: Vec<(Family, Vec<Grid>)> = layers
        .variants
        .iter()
        .map(|(family, drawings)| (*family, drawings.iter().map(Grid::quantize).collect()))
        .collect();
    let mut all: Vec<&Grid> = vec![&base];
    all.extend(variants.iter().flat_map(|(_, gs)| gs));
    let colors_before = counts(&[&base]).len();

    // What each place draws in every drawing of the animation goes in one
    // palette, as in mode 1.
    let place_sets = |grids: &[&Grid]| -> Vec<BTreeSet<Color>> {
        let mut sets = Vec::with_capacity(base.columns * base.rows);
        for cy in 0..base.rows {
            for cx in 0..base.columns {
                let mut s = BTreeSet::new();
                for g in grids {
                    s.extend(colors(g.cell(cx, cy)));
                }
                sets.push(s);
            }
        }
        sets
    };
    let sets = place_sets(&all);
    let (mappings, palettes, merges) = reduce_places(&all, &sets)?;
    let base = base.remap_places(&mappings);
    let variants: Vec<(Family, Vec<Grid>)> = variants
        .iter()
        .map(|(f, gs)| (*f, gs.iter().map(|g| g.remap_places(&mappings)).collect()))
        .collect();
    let mut all: Vec<&Grid> = vec![&base];
    all.extend(variants.iter().flat_map(|(_, gs)| gs));
    let sets = place_sets(&all);

    // The panorama, in what the map left, as in mode 3.
    let free = BG_PALETTES - FIRST_MAP_PALETTE - palettes.len();
    let (pano, pano_picture) = panorama::mode3(pano, free, pano_tiles)?;
    // No layer above: the blank one, as a mode-3 map's.
    let (mut above, above_picture) =
        convert_above(&upper, &[], pano.first / COLORS_PER_PALETTE, Vec::new())?;
    // Its colours travel as the layer above's, as a panorama's in mode 3.
    above.cgram = pano.cgram.iter().flat_map(|w| w.to_le_bytes()).collect();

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
            let at = (FIRST_MAP_PALETTE + i) * COLORS_PER_PALETTE;
            palette
                .iter()
                .enumerate()
                .map(|(k, &c)| (c, (at + k + 1) as u8))
                .collect()
        })
        .collect();
    let mut entries: Vec<Option<Color>> = vec![None; voodoo::ENTRIES];
    for (i, palette) in palettes.iter().enumerate() {
        let at = (FIRST_MAP_PALETTE + i) * COLORS_PER_PALETTE;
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
    let mut pictures = vec![Decided {
        name: "background".to_string(),
        picture: picture(&base),
    }];
    let mut families = Vec::new();
    let mut animations = Vec::new();
    for (family, gs) in &variants {
        if gs.is_empty() {
            continue;
        }
        let drawn: Vec<Picture> = gs.iter().map(picture).collect();
        for (d, p) in drawn.iter().enumerate() {
            pictures.push(Decided {
                name: format!("{}-{}", family.name(), d + 1),
                picture: Picture {
                    width: p.width,
                    height: p.height,
                    pixels: p.pixels.clone(),
                    colors: p.colors.clone(),
                },
            });
        }
        families.push(*family);
        animations.push(drawn);
    }
    let mut options = Options::at(4);
    options.max_tiles = MAX_TILES;
    let done = voodoo::convert(&pictures[0].picture, &animations, &options)?;
    // Counted in 64-byte units, as a mode-1 map's: an odd count gets a
    // blank tile after it.
    let mut tiles = done.tiles.clone();
    if tiles.len() % 64 != 0 {
        tiles.resize(tiles.len().next_multiple_of(64), 0);
    }
    // And the veil, in BG3's palettes 4 to 7, in the 2-bit tiles the map
    // leaves of the region they share: four for each of its units.
    let room = shared.saturating_sub(tiles.len() / 16);
    if room < 2 {
        return Err(Bad::new(format!(
            "the map spends {} tiles at 4 bits, in 64-byte units, and leaves the veil {room} of {shared}",
            tiles.len() / 64
        )));
    }
    let (veil, veil_picture) = panorama::veil(veil, room, dither)?;
    let mut runs = Vec::new();
    for (family, run) in families.into_iter().zip(done.animations) {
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
    // Colour memory from `reserved` up to the map's last palette, with the
    // veil's words in palette 1: they go with the background's, as a mode-1
    // panorama's do, and the runtime keeps the tint off them —see
    // `apply_tint`—.
    let end = (FIRST_MAP_PALETTE + palettes.len()) * COLORS_PER_PALETTE;
    let mut cgram: Vec<u16> = (reserved..end)
        .map(|e| u16::from_le_bytes([done.cgram[2 * e], done.cgram[2 * e + 1]]))
        .collect();
    for (k, &word) in veil.cgram.iter().enumerate() {
        cgram[veil.first + k - reserved] = word;
    }
    let used = palettes.iter().flatten().collect::<BTreeSet<_>>().len();
    pictures.push(Decided {
        name: "above".to_string(),
        picture: above_picture,
    });
    pictures.push(Decided {
        name: "panorama".to_string(),
        picture: pano_picture,
    });
    pictures.push(Decided {
        name: "veil".to_string(),
        picture: veil_picture,
    });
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
        panorama: Some(panorama::Panorama {
            mode: panorama::Mode::Veiled,
            ..pano
        }),
        veil: Some(veil),
        shade: None,
        way: None,
        tried: Vec::new(),
        above_lost: 0,
        in_front: None,
        extras_left: None,
        dropped: Vec::new(),
        unseen: false,
        pictures,
    })
}
