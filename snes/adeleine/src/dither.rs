//! Drawing a tile with the few colours its palette left, mixed by position
//! where the picture fell between two of them: dithering.
//!
//! A palette reduction sends each colour to one of those left —`mapping` in
//! [`crate::ReducedTile`]—, so a smooth gradient over many colours becomes
//! a few flat bands with a hard edge between them: a fog at two bits, three
//! colours a tile, is the case that asked for this. Dithering draws a pixel
//! whose colour falls between two of the palette's with one or the other,
//! in the proportion that averages back to it, so the edge turns into a
//! fine grain the eye blends.
//!
//! It is a decision about what is seen, so it lives here and not in
//! Voodoo, and it **only ever draws with the palette it is given**: the
//! tile still fits where the reduction put it.
//!
//! Two ways, both **inside one tile**, never across its edge, so that the
//! same tile drawn twice dithers the same and the tile count the grouping
//! decided holds —a tile is what video memory pays for—:
//!
//! * [`Dither::Ordered`]: Bayer's 8x8 threshold matrix. Each pixel takes the
//!   pair of palette colours whose mix comes nearest to it —in linear
//!   light, how the eye adds two pixels side by side, compared in Lab—,
//!   with a penalty for pairs far apart, so that two unrelated colours are
//!   not mixed into a third (Joel Yliluoma's "arbitrary-palette positional
//!   dithering"); the matrix says which of the two at each place. A flat
//!   colour that is in the palette stays flat.
//! * [`Dither::Diffused`]: Floyd and Steinberg's error diffusion, in linear
//!   light, serpentine, each pixel whichever of that same pair comes nearer
//!   in Lab to what it was plus the error its neighbours passed on. Less
//!   regular than Bayer's cross-hatch, and since the error never leaves the
//!   tile, its last row and column carry what they could not pass on.
//!
//! What neither does: mix with a colour outside the palette, or fake
//! transparency with a checkerboard —a translucent picture keeps blending
//! as the console blends it—.

use crate::lab::lab_linear;
use crate::tiles::{Tile, SIDE};
use crate::Color;

/// How a tile is dithered: see the module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dither {
    Ordered,
    Diffused,
}

/// Bayer's 8x8 matrix: 0 to 63, each threshold as far as it can be from the
/// ones before it.
const BAYER: [[u8; SIDE]; SIDE] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];
/// The mixes a pair can make on the matrix: 0 to 64 of its pixels.
const LEVELS: usize = SIDE * SIDE;

/// How much the distance between a pair's two colours counts against
/// mixing them, against how near their mix comes. Yliluoma's 0.1: high
/// enough that a colour between two far ones that are not a gradient
/// —a fog's grey between its white and a dark blue— takes the nearest flat
/// rather than a coarse speckle of both.
const PAIR_PENALTY: f64 = 0.1;

/// How far apart, in Lab, a pair can be and still be mixed by position.
/// Past it the grain is not blended but seen, loose specks: where a
/// palette had nothing between a tan and a near black, the edge of The
/// Longing Ribbon's light on the sea was drawn with black dots, and the
/// lake of Vampires Dawn's valley with white ones. Of 40, 30 and 20, tried
/// on seventeen panoramas on 2026-12-20, 30 is the first that takes them
/// all out, and it keeps most of what the dithering gains; 20 keeps little.
const FARTHEST_PAIR: f64 = 30.0;

/// The tile drawn with `palette` alone, dithered `how`. A pixel that draws
/// nothing stays so. An empty palette leaves the tile as it is.
pub fn dither_tile(tile: &Tile, palette: &[Color], how: Dither) -> Tile {
    if palette.is_empty() {
        return *tile;
    }
    match how {
        Dither::Ordered => ordered(tile, palette),
        Dither::Diffused => diffused(tile, palette),
    }
}

/// A 15-bit colour in linear light, each channel from 0 to 1.
fn linear(c: Color) -> [f64; 3] {
    c.map(crate::lab::linear)
}

fn lab_dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum()
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// For a colour, the pair of the palette and how many of the 64 places go
/// to the second: the mix nearest it, penalised by the pair's spread, of
/// the pairs no farther apart than `farthest`. On a tie the first pair met,
/// in the palette's order.
fn plan(c: Color, palette: &[Color], farthest: f64) -> (Color, Color, usize) {
    let want = lab_linear(linear(c));
    let lin: Vec<[f64; 3]> = palette.iter().map(|&p| linear(p)).collect();
    let labs: Vec<[f64; 3]> = lin.iter().map(|&l| lab_linear(l)).collect();
    let mut best = (palette[0], palette[0], 0usize, f64::INFINITY);
    for i in 0..palette.len() {
        for j in i..palette.len() {
            let spread = lab_dist(labs[i], labs[j]);
            if spread > farthest * farthest {
                continue;
            }
            for n in 0..=LEVELS {
                if i == j && n > 0 {
                    break;
                }
                let t = n as f64 / LEVELS as f64;
                let cost =
                    lab_dist(want, lab_linear(mix(lin[i], lin[j], t))) + PAIR_PENALTY * spread;
                if cost < best.3 {
                    best = (palette[i], palette[j], n, cost);
                }
            }
        }
    }
    (best.0, best.1, best.2)
}

fn ordered(tile: &Tile, palette: &[Color]) -> Tile {
    let mut out = *tile;
    for (y, row) in out.iter_mut().enumerate() {
        for (x, pixel) in row.iter_mut().enumerate() {
            if let Some(c) = *pixel {
                let (a, b, n) = plan(c, palette, FARTHEST_PAIR);
                *pixel = Some(if usize::from(BAYER[y][x]) < n { b } else { a });
            }
        }
    }
    out
}

fn diffused(tile: &Tile, palette: &[Color]) -> Tile {
    let lin: Vec<[f64; 3]> = palette.iter().map(|&p| linear(p)).collect();
    let labs: Vec<[f64; 3]> = lin.iter().map(|&l| lab_linear(l)).collect();
    let mut want: [[Option<[f64; 3]>; SIDE]; SIDE] = [[None; SIDE]; SIDE];
    for (y, row) in tile.iter().enumerate() {
        for (x, pixel) in row.iter().enumerate() {
            want[y][x] = pixel.map(linear);
        }
    }
    let mut out = *tile;
    for y in 0..SIDE {
        let forward = y % 2 == 0;
        for i in 0..SIDE {
            let x = if forward { i } else { SIDE - 1 - i };
            let Some(w) = want[y][x] else { continue };
            let w = w.map(|v| v.clamp(0.0, 1.0));
            let lw = lab_linear(w);
            // Between the pair its own colour would be mixed of, as in the
            // ordered way: free among the whole palette, the error a tile's
            // last pixels could not pass on picked a far colour, a dark
            // speck in a light fog. Any pair: a far one's specks are spread
            // by the diffusion, and the fog this is for was looked at so.
            let (a, b, _) = plan(
                tile[y][x].expect("drawn where wanted"),
                palette,
                f64::INFINITY,
            );
            let pair = [a, b].map(|c| palette.iter().position(|&p| p == c).unwrap());
            let k = if lab_dist(lw, labs[pair[1]]) < lab_dist(lw, labs[pair[0]]) {
                pair[1]
            } else {
                pair[0]
            };
            out[y][x] = Some(palette[k]);
            let err = [0, 1, 2].map(|ch| w[ch] - lin[k][ch]);
            let dx: isize = if forward { 1 } else { -1 };
            for (ox, oy, part) in [(dx, 0, 7.0), (-dx, 1, 3.0), (0, 1, 5.0), (dx, 1, 1.0)] {
                let (nx, ny) = (x as isize + ox, y + oy);
                if nx < 0 || nx >= SIDE as isize || ny >= SIDE {
                    continue;
                }
                if let Some(n) = &mut want[ny][nx as usize] {
                    for ch in 0..3 {
                        n[ch] += err[ch] * part / 16.0;
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(c: Color) -> Tile {
        [[Some(c); SIDE]; SIDE]
    }

    fn count(tile: &Tile, c: Color) -> usize {
        tile.iter().flatten().filter(|p| **p == Some(c)).count()
    }

    #[test]
    fn a_colour_of_the_palette_stays_flat() {
        let palette = [[4, 4, 4], [16, 16, 16], [28, 28, 28]];
        for how in [Dither::Ordered, Dither::Diffused] {
            assert_eq!(
                dither_tile(&flat([16, 16, 16]), &palette, how),
                flat([16, 16, 16])
            );
        }
    }

    #[test]
    fn a_grey_between_two_is_drawn_with_both() {
        let palette = [[12, 12, 12], [20, 20, 20]];
        for how in [Dither::Ordered, Dither::Diffused] {
            let out = dither_tile(&flat([16, 16, 16]), &palette, how);
            let (dark, light) = (count(&out, [12, 12, 12]), count(&out, [20, 20, 20]));
            assert_eq!(dark + light, 64);
            // Mixed in linear light, the middle grey takes more dark than
            // light: the light one weighs more to the eye.
            assert!(
                dark > 16 && light > 16,
                "{how:?}: {dark} dark, {light} light"
            );
        }
    }

    /// A grey between black and white is not a grain of both: the specks
    /// would be seen. It goes whole to the nearer.
    #[test]
    fn a_far_pair_is_not_mixed_by_position() {
        let palette = [[0, 0, 0], [31, 31, 31]];
        let out = dither_tile(&flat([14, 14, 14]), &palette, Dither::Ordered);
        let blacks = count(&out, [0, 0, 0]);
        assert!(blacks == 0 || blacks == 64, "{blacks} blacks");
    }

    #[test]
    fn it_draws_only_with_the_palette_and_keeps_holes() {
        let palette = [[2, 3, 9], [20, 21, 25]];
        let mut tile = flat([11, 12, 17]);
        tile[3][4] = None;
        for how in [Dither::Ordered, Dither::Diffused] {
            let out = dither_tile(&tile, &palette, how);
            assert_eq!(out[3][4], None);
            assert!(out.iter().flatten().flatten().all(|c| palette.contains(c)));
        }
    }

    #[test]
    fn two_far_colours_are_not_mixed_into_a_third() {
        // A green between a red and a blue is no mix of them: it takes the
        // nearest whole.
        let palette = [[31, 0, 0], [0, 0, 31]];
        let out = dither_tile(&flat([0, 31, 0]), &palette, Dither::Ordered);
        let reds = count(&out, [31, 0, 0]);
        assert!(reds == 0 || reds == 64, "{reds} reds");
    }
}
