//! One picture of a movie as the console takes it: 8-bit tiles and a
//! palette, its colours chosen by Adeleine.
//!
//! A picture is brought to 15 bits and then to 255 colours —the 256th,
//! colour 0, is always black, because it is what is around the picture—
//! with `merge_least_visible`, the one the pictures of a game go through,
//! one picture at a time. Then each pixel takes whichever of the colours
//! left is nearest its own, by the same distance, which errs less than
//! following the merges: 2.01 against 2.20 in CIE Lab over six seconds of a
//! game being played, on 2026-12-22.
//!
//! **Nothing ties one picture's colours to the next one's.** Of the pixels
//! that did not change in the source, one or two in a hundred changed on the
//! two clips that were looked at then, loose ones along edges, and it did
//! not show; both were drawings. A filmed movie, with smooth gradients, is
//! where 255 colours a picture would show first, and was not tried.

use crate::layout::{Layout, PALETTE};
use adeleine::{luma_distance, merge_least_visible, Color};
use std::collections::BTreeMap;

/// The colours a picture has besides black.
pub const COLOURS: usize = 255;
const BLACK: Color = [0; 3];

/// A colour of eight bits a channel at the console's five.
pub fn at_15_bits(rgb: [u8; 3]) -> Color {
    rgb.map(|v| ((u32::from(v) * 31 + 127) / 255) as u8)
}

/// A picture of `layout`'s size, as 24-bit RGB, into its tiles —row by row
/// of tiles, left to right— and its 256 colours: what the stream carries of
/// it, without the numbers.
pub fn reduce(rgb: &[u8], layout: &Layout) -> Vec<u8> {
    let width = layout.settings.width;
    assert_eq!(rgb.len(), width * layout.settings.height * 3);
    let source: Vec<Color> = rgb
        .chunks_exact(3)
        .map(|p| at_15_bits([p[0], p[1], p[2]]))
        .collect();
    let mut counts: BTreeMap<Color, u64> = BTreeMap::new();
    for &c in &source {
        *counts.entry(c).or_default() += 1;
    }
    counts.remove(&BLACK);
    let counts: Vec<(Color, u64)> = counts.into_iter().collect();
    let merged = merge_least_visible(&counts, COLOURS).expect("no colour is given twice");
    let mut palette = merged.mapping;
    palette.sort();
    palette.dedup();
    let key = |c: Color| usize::from(c[0]) << 10 | usize::from(c[1]) << 5 | usize::from(c[2]);
    // Black is index 0, and stays black.
    let mut index = vec![0u8; 1 << 15];
    for &(c, _) in &counts {
        let nearest = palette
            .iter()
            .enumerate()
            .min_by_key(|&(_, &p)| (luma_distance(c, p), p))
            .expect("a colour that is not black leaves one")
            .0;
        index[key(c)] = nearest as u8 + 1;
    }
    let indexed: Vec<u8> = source.iter().map(|&c| index[key(c)]).collect();
    let mut bytes = Vec::with_capacity(source.len() + PALETTE);
    for row in indexed.chunks_exact(width * 8) {
        for column in 0..width / 8 {
            let mut tile = [0u8; 64];
            for y in 0..8 {
                for x in 0..8 {
                    let v = row[y * width + column * 8 + x];
                    // The console's planes: two a 16-byte block, a byte of
                    // each a line.
                    for plane in 0..8 {
                        tile[plane / 2 * 16 + y * 2 + plane % 2] |= (v >> plane & 1) << (7 - x);
                    }
                }
            }
            bytes.extend(tile);
        }
    }
    palette.insert(0, BLACK);
    palette.resize(256, BLACK);
    for c in &palette {
        let word = u16::from(c[0]) | u16::from(c[1]) << 5 | u16::from(c[2]) << 10;
        bytes.extend(word.to_le_bytes());
    }
    bytes
}

/// What [`reduce`] answered, back as 15-bit colours a pixel, row by row:
/// what the console shows. For whoever compares a screen with it.
pub fn drawn(picture: &[u8], layout: &Layout) -> Vec<Color> {
    let width = layout.settings.width;
    let tiles = &picture[..picture.len() - PALETTE];
    let palette: Vec<Color> = picture[tiles.len()..]
        .chunks_exact(2)
        .map(|w| {
            let word = u16::from_le_bytes([w[0], w[1]]);
            [word & 31, word >> 5 & 31, word >> 10 & 31].map(|v| v as u8)
        })
        .collect();
    let mut out = vec![BLACK; width * layout.settings.height];
    for (n, tile) in tiles.chunks_exact(64).enumerate() {
        let (column, row) = (n % layout.columns, n / layout.columns);
        for y in 0..8 {
            for x in 0..8 {
                let mut v = 0usize;
                for plane in 0..8 {
                    v |= usize::from(tile[plane / 2 * 16 + y * 2 + plane % 2] >> (7 - x) & 1)
                        << plane;
                }
                out[(row * 8 + y) * width + column * 8 + x] = palette[v];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Settings;

    fn layout() -> Layout {
        Layout::new(Settings {
            width: 32,
            height: 16,
            fields: 2,
        })
        .unwrap()
    }

    /// A picture with few colours comes back as it went in, at 15 bits, and
    /// its black is colour 0.
    #[test]
    fn a_picture_of_few_colours_is_drawn_as_it_is() {
        let layout = layout();
        let mut rgb = Vec::new();
        for y in 0..16u32 {
            for x in 0..32u32 {
                rgb.extend(match (x / 8 + y / 4) % 4 {
                    0 => [0, 0, 0],
                    1 => [255, 0, 0],
                    2 => [0, 255, 255],
                    _ => [8 * x as u8, 16 * y as u8, 99],
                });
            }
        }
        let picture = reduce(&rgb, &layout);
        assert_eq!(picture.len(), 32 * 16 + 512);
        assert_eq!(&picture[32 * 16..32 * 16 + 2], &[0, 0]);
        let wanted: Vec<Color> = rgb
            .chunks_exact(3)
            .map(|p| at_15_bits([p[0], p[1], p[2]]))
            .collect();
        assert_eq!(drawn(&picture, &layout), wanted);
        // A black pixel is colour 0: the first tile's first line has none of
        // its planes set.
        assert!((0..8).all(|plane| picture[plane / 2 * 16 + plane % 2] == 0));
    }

    /// More colours than fit: every pixel still gets one of 255 and black.
    #[test]
    fn a_picture_of_too_many_colours_keeps_255_and_black() {
        let layout = layout();
        let rgb: Vec<u8> = (0..32 * 16u32)
            .flat_map(|n| [(n * 8) as u8, (n / 2) as u8, (n * 3) as u8])
            .collect();
        let picture = reduce(&rgb, &layout);
        let shown: std::collections::BTreeSet<Color> =
            drawn(&picture, &layout).into_iter().collect();
        assert!(shown.len() > 200 && shown.len() <= 256, "{}", shown.len());
        // An all-black picture is all zeros.
        assert!(reduce(&[0; 32 * 16 * 3], &layout).iter().all(|&b| b == 0));
    }
}
