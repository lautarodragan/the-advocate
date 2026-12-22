//! The picture of a `ShowPicture` on the console's screen: where it lands
//! and what colour each pixel is.
//!
//! **RM2k's screen is 320x240 and the console's 256x224**, so the picture
//! is scaled like the title: the two corners of its rectangle go through
//! the same arithmetic and the picture is brought to the size between them.
//! **RM2k's position is the picture's centre**, not its corner
//! (`Sprite_Picture` does `SetOx(width / 2)`), so a picture centred near an
//! edge starts off the screen, and that is what the game shows.
//!
//! Its colours are the fifteen of a sprite palette —index 0 is the one not
//! drawn—, merging what shows the least; [`crate::together`] puts a map's in
//! the palettes it leaves them.
//!
//! Two more things a `ShowPicture` can ask for, and [`convert_shown`] does
//! them:
//!
//! * **its zoom**, a percentage the picture is drawn at before anything
//!   else: RM2k's sprite is the file scaled by it, about its centre —over
//!   100, enlarged as RM2k enlarges it, see [`crate::enlarge`]—;
//! * **that it go with the map** (`fixed_to_map`). Such a picture is part
//!   of the world and the map is not scaled to the console's screen —its
//!   tiles are sixteen pixels on both—, so it is not scaled either: only
//!   its zoom. Where it lands is then the console's, at run time, and the
//!   corner answered is relative to its centre.
//!
//! **Unless it was drawn for the console** —a port's own picture, which
//! the project names in `[graphics] console_pictures`—: then it is not
//! scaled at all, since its pixels already are the console's, and it lands
//! with its centre where RM2k's centre lands. Its size on RM2k's screen,
//! which the runtime places it by, is [`Screens::rm_size`]. Text drawn
//! pixel by pixel does not survive a scale of four fifths: its strokes are
//! one pixel wide.
//!
//! And a picture with its transparent colour —or with pixels its file
//! leaves transparent— keeps them as index 0: a pixel is the picture's if
//! the scaled alpha reaches half, as with a battler.

use crate::enlarge;
use crate::pixels::{least_visible, rgb_to_15_bits, scaled_rgb, scaled_rgba, to_15_bits, BLACK};
use adeleine::{merge_least_visible, Color};
use rm2k_render::Picture;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The screens the picture goes between: RM2k's and the console's.
#[derive(Clone, Copy, Debug)]
pub struct Screens {
    pub rm: (i64, i64),
    pub console: (i64, i64),
}

impl Screens {
    /// A horizontal coordinate of RM2k's screen on the console's, rounded
    /// down **with negatives too**: a picture that starts at -16 has both
    /// its ends land on the same side of the rounding.
    fn x(&self, v: i64) -> i64 {
        (v * self.console.0).div_euclid(self.rm.0)
    }

    fn y(&self, v: i64) -> i64 {
        (v * self.console.1).div_euclid(self.rm.1)
    }

    /// Where a picture of `width` x `height` centred at `(cx, cy)` of RM2k's
    /// screen lands on the console's: `(x, y, width, height)`. Both corners
    /// go through the same arithmetic and the size is their difference;
    /// scaling the size on its own gives a pixel less on some pictures,
    /// and the two ends of the picture would not meet the comparison.
    /// The size on RM2k's screen of a picture drawn at `width` x `height`
    /// of the console's: what the runtime takes the half of to place it,
    /// as with any other. Rounded down, and the conversion goes through the
    /// same arithmetic, so both agree on the corner.
    pub fn rm_size(&self, width: i64, height: i64) -> (i64, i64) {
        (
            (width * self.rm.0).div_euclid(self.console.0),
            (height * self.rm.1).div_euclid(self.console.1),
        )
    }

    /// Where a picture drawn for the console, `width` x `height` of its
    /// pixels, centred at `(cx, cy)` of RM2k's screen lands: `(x, y, width,
    /// height)`, the corner the runtime computes from its RM2k size.
    pub fn place_unscaled(
        &self,
        width: i64,
        height: i64,
        cx: i64,
        cy: i64,
    ) -> (i64, i64, i64, i64) {
        let (rw, rh) = self.rm_size(width, height);
        (
            self.x(cx - rw.div_euclid(2)),
            self.y(cy - rh.div_euclid(2)),
            width,
            height,
        )
    }

    pub fn place(&self, width: i64, height: i64, cx: i64, cy: i64) -> (i64, i64, i64, i64) {
        let (x0, y0) = (cx - width.div_euclid(2), cy - height.div_euclid(2));
        let (ex0, ey0) = (self.x(x0), self.y(y0));
        (
            ex0,
            ey0,
            self.x(x0 + width) - ex0,
            self.y(y0 + height) - ey0,
        )
    }
}

/// What `picture` answers.
#[derive(Serialize, Deserialize)]
pub struct Converted {
    pub x: i64,
    pub y: i64,
    pub width: usize,
    pub height: usize,
    /// Its colours, fifteen bits each.
    pub palette: Vec<Color>,
    /// The picture as indices into `palette` **plus one**, row by row,
    /// which is how a sprite palette numbers them.
    pub indices: Vec<Vec<usize>>,
}

/// `picture` —as RM2k draws it: its alpha is not the console's and is
/// dropped— centred at `(cx, cy)`, scaled and down to `colors`.
pub fn convert(
    picture: &Picture,
    cx: i64,
    cy: i64,
    screens: Screens,
    colors: usize,
) -> crate::Result<Converted> {
    let (x, y, w, h) = screens.place(picture.width as i64, picture.height as i64, cx, cy);
    if w <= 0 || h <= 0 {
        return Err(crate::Bad::new(format!(
            "a {}x{} picture centred at ({cx}, {cy}) is {w}x{h} on the console's screen",
            picture.width, picture.height
        )));
    }
    let (width, height) = (w as usize, h as usize);
    let pixels = rgb_to_15_bits(&scaled_rgb(picture, width, height));
    let (palette, mapping) = down_to(&pixels, colors)?;
    let slot: HashMap<Color, usize> = palette
        .iter()
        .enumerate()
        .map(|(i, &c)| (c, i + 1))
        .collect();
    let indices = pixels
        .chunks(width)
        .map(|row| row.iter().map(|c| slot[&mapping[c]]).collect())
        .collect();
    Ok(Converted {
        x,
        y,
        width,
        height,
        palette,
        indices,
    })
}

/// The picture's colours down to `keep`, **merging what shows the least**
/// —its pixels times how far it goes—, and where each one went. Until
/// 2026-12-21 the most used ones stayed and the rest went to the nearest,
/// and what is small lost its hue whatever it was: Ib's portraits their
/// blue eyes, Zounds' Unamë her green hair, and a blue face of Vampires
/// Dawn's came out red (taro's, seeing nine of them side by side).
///
/// It is a picture by itself: a map's pictures, which share the palettes its
/// characters leave, are [`crate::together`]'s, and it asks this for the ones
/// that get a palette each.
///
/// A picture with nothing drawn answers black, which no pixel uses: whoever
/// reads the palette finds one colour at least.
fn down_to(colors: &[Color], keep: usize) -> crate::Result<(Vec<Color>, HashMap<Color, Color>)> {
    if colors.is_empty() {
        return Ok((vec![BLACK], HashMap::new()));
    }
    let reduced = least_visible(colors, keep)?;
    Ok((reduced.palette, reduced.mapping))
}

/// Where [`down_to`] sends each colour of a picture, by its `pixels` of each.
pub(crate) fn own_colors(
    pixels: &BTreeMap<Color, u64>,
    keep: usize,
) -> crate::Result<BTreeMap<Color, Color>> {
    if pixels.is_empty() {
        return Ok(BTreeMap::new());
    }
    let counts: Vec<(Color, u64)> = pixels.iter().map(|(&c, &n)| (c, n)).collect();
    let merged = merge_least_visible(&counts, keep)?;
    Ok(pixels.keys().copied().zip(merged.mapping).collect())
}

/// How a `ShowPicture` shows its picture, besides where.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    /// The zoom, in percent.
    pub zoom: i64,
    /// Whether it goes with the map instead of with the screen.
    pub map_fixed: bool,
    /// From what alpha a pixel is the picture's.
    pub alpha_min: u8,
    /// Whether it was drawn for the console, and is not scaled.
    pub for_console: bool,
}

impl Shown {
    /// A picture shown at its size and with the screen: nothing besides
    /// [`convert`].
    pub const PLAIN: Shown = Shown {
        zoom: 100,
        map_fixed: false,
        alpha_min: 128,
        for_console: false,
    };
}

/// The highest zoom a picture is drawn at, in percent. Over 100 it is
/// enlarged as RM2k enlarges it —see [`crate::enlarge`]—, and what that
/// costs is what it covers of the screen, not its size: the limit is only
/// there to catch a wrong number. The highest the ported games ask for is
/// 1000, and this is twice that.
pub const ZOOM_MAX: i64 = 2000;

/// `zoom` percent of `side`, rounded to the nearest pixel and never under
/// one.
pub fn zoomed(side: i64, zoom: i64) -> i64 {
    ((side * zoom + 50) / 100).max(1)
}

/// `picture` —as RM2k draws it, with its transparent colour— centred at
/// `(cx, cy)` and shown as `shown` says: zoomed, scaled to the console's
/// screen unless it goes with the map, and down to `colors` with what is
/// transparent at index 0.
///
/// A picture shown plainly and without a transparent pixel is exactly
/// [`convert`]'s, byte for byte: it was the only road until 2026-10-01, and
/// the cartridges that only had that picture come out the same.
pub fn convert_shown(
    picture: &Picture,
    cx: i64,
    cy: i64,
    screens: Screens,
    colors: usize,
    shown: Shown,
) -> crate::Result<Converted> {
    let opaque = picture.rgba.chunks_exact(4).all(|p| p[3] == 255);
    if shown.for_console && (shown.zoom != 100 || shown.map_fixed) {
        return Err(crate::Bad::new(
            "a picture drawn for the console is shown at its size and with the screen: \
             zooming it or fixing it to the map would scale it"
                .to_string(),
        ));
    }
    if shown.zoom == 100 && !shown.map_fixed && opaque && !shown.for_console {
        return convert(picture, cx, cy, screens, colors);
    }
    if !(1..=ZOOM_MAX).contains(&shown.zoom) {
        return Err(crate::Bad::new(format!(
            "a picture at {}% zoom: the console draws from 1 to {ZOOM_MAX}%",
            shown.zoom
        )));
    }
    let (zw, zh) = (
        zoomed(picture.width as i64, shown.zoom),
        zoomed(picture.height as i64, shown.zoom),
    );
    let (x, y, w, h) = if shown.for_console {
        screens.place_unscaled(zw, zh, cx, cy)
    } else if shown.map_fixed {
        (-zw.div_euclid(2), -zh.div_euclid(2), zw, zh)
    } else {
        screens.place(zw, zh, cx, cy)
    };
    // A zoom that leaves it under a pixel on the console's screen draws
    // nothing, as RM2k draws nothing of what it shrinks to nothing: a
    // transparent pixel where it lands, which the rest takes as any
    // picture. An opening's logo shown at 1% to grow from a point is one.
    let (scaled, w, h) = if w <= 0 || h <= 0 {
        (Picture::transparent(1, 1), 1, 1)
    } else if shown.for_console {
        (picture.clone(), w, h)
    } else if shown.zoom > 100 && shown.map_fixed {
        // With the map it is not scaled: RM2k's enlarged picture is it.
        (enlarge::nearest(picture, shown.zoom, (0, 0, w, h)), w, h)
    } else if shown.zoom > 100 {
        let window = (x, y, w, h);
        (
            enlarge::on_screen(picture, shown.zoom, cx, cy, screens, window),
            w,
            h,
        )
    } else {
        (scaled_rgba(picture, w as usize, h as usize), w, h)
    };
    let (width, height) = (w as usize, h as usize);
    let pixels: Vec<Option<Color>> = scaled
        .rgba
        .chunks_exact(4)
        .map(|p| (p[3] >= shown.alpha_min).then(|| to_15_bits(p[0], p[1], p[2])))
        .collect();
    let opaque_pixels: Vec<Color> = pixels.iter().flatten().copied().collect();
    let (palette, mapping) = down_to(&opaque_pixels, colors)?;
    let slot: HashMap<Color, usize> = palette
        .iter()
        .enumerate()
        .map(|(i, &c)| (c, i + 1))
        .collect();
    let indices = pixels
        .chunks(width)
        .map(|row| {
            row.iter()
                .map(|c| c.map_or(0, |c| slot[&mapping[&c]]))
                .collect()
        })
        .collect();
    Ok(Converted {
        x,
        y,
        width,
        height,
        palette,
        indices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: Screens = Screens {
        rm: (320, 240),
        console: (256, 224),
    };

    #[test]
    fn a_picture_past_the_left_edge_starts_off_the_screen() {
        // "One year previously": 233x31 centred at (100, 175).
        assert_eq!(SCREENS.place(233, 31, 100, 175), (-13, 149, 186, 29));
    }

    /// A 4x2 picture with its left half transparent and two colours on the
    /// right.
    fn half_transparent() -> Picture {
        let mut p = Picture::transparent(4, 2);
        for (i, px) in p.rgba.chunks_mut(4).enumerate() {
            if i % 4 >= 2 {
                px.copy_from_slice(if i % 2 == 0 {
                    &[248, 0, 0, 255]
                } else {
                    &[0, 0, 248, 255]
                });
            }
        }
        p
    }

    /// Sixteen greys of many pixels and one green of a few: the green is
    /// far from everything and stays, and two greys that nobody tells apart
    /// are what goes. By use, the green was the first to go.
    #[test]
    fn a_small_spot_of_another_hue_keeps_it() {
        let mut p = Picture::transparent(16, 16);
        for (i, px) in p.rgba.chunks_mut(4).enumerate() {
            let v = 8 * (i / 16) as u8;
            px.copy_from_slice(&if i == 3 {
                [0, 248, 0, 255]
            } else {
                [v, v, v, 255]
            });
        }
        let shown = Shown {
            for_console: true,
            ..Shown::PLAIN
        };
        let c = convert_shown(&p, 160, 120, SCREENS, 15, shown).unwrap();
        assert_eq!(c.palette.len(), 15);
        assert!(c.palette.contains(&[0, 31, 0]), "{:?}", c.palette);
    }

    #[test]
    fn what_is_transparent_is_index_zero() {
        let shown = Shown {
            map_fixed: true,
            ..Shown::PLAIN
        };
        let c = convert_shown(&half_transparent(), 0, 0, SCREENS, 15, shown).unwrap();
        assert_eq!((c.width, c.height), (4, 2));
        for row in &c.indices {
            assert_eq!(&row[..2], &[0, 0]);
            assert!(row[2] > 0 && row[3] > 0 && row[2] != row[3]);
        }
        // The two it draws, and no entry for a black it does not.
        assert_eq!(c.palette.len(), 2);
    }

    /// With the map, the picture keeps its pixels —only its zoom— and its
    /// corner is relative to its centre.
    #[test]
    fn with_the_map_only_the_zoom_scales() {
        let mut p = Picture::transparent(90, 181);
        p.rgba.iter_mut().for_each(|v| *v = 255);
        let shown = Shown {
            zoom: 35,
            map_fixed: true,
            ..Shown::PLAIN
        };
        let c = convert_shown(&p, 153, 154, SCREENS, 15, shown).unwrap();
        assert_eq!((c.width, c.height), (32, 63));
        // RM2k's origin is half the size, rounded down: 32 / 2 and 63 / 2.
        assert_eq!((c.x, c.y), (-16, -31));
    }

    /// Drawn for the console, a picture keeps every pixel and lands with
    /// its centre where RM2k's lands: an 88x56 at RM2k's (160, 120) is the
    /// 110x60 RM2k would scale to it, with its corner at (84, 84).
    #[test]
    fn drawn_for_the_console_it_is_not_scaled() {
        let mut p = Picture::transparent(88, 56);
        for (i, px) in p.rgba.chunks_exact_mut(4).enumerate() {
            let v = if (i % 88 + i / 88) % 2 == 0 { 255 } else { 0 };
            px.copy_from_slice(&[v, v, v, 255]);
        }
        let shown = Shown {
            for_console: true,
            ..Shown::PLAIN
        };
        assert_eq!(SCREENS.rm_size(88, 56), (110, 60));
        let c = convert_shown(&p, 160, 120, SCREENS, 15, shown).unwrap();
        assert_eq!((c.x, c.y, c.width, c.height), (84, 84, 88, 56));
        assert_eq!(SCREENS.place(110, 60, 160, 120), (84, 84, 88, 56));
        // A checkerboard of two colours, every pixel of it: scaled, it
        // would be grey.
        assert_eq!(c.palette.len(), 2);
        let (even, odd) = (c.indices[0][0], c.indices[0][1]);
        assert_ne!(even, odd);
        for (y, row) in c.indices.iter().enumerate() {
            for (x, &i) in row.iter().enumerate() {
                assert_eq!(i, if (x + y) % 2 == 0 { even } else { odd });
            }
        }
        let zoomed = Shown { zoom: 50, ..shown };
        assert!(convert_shown(&p, 160, 120, SCREENS, 15, zoomed).is_err());
    }

    /// Zoomed under a pixel of the console's screen —a 458x60 at 1% is 5x1
    /// of RM2k's, 4x0 of the console's; a 24x32 at 6%, 0x2— it draws
    /// nothing, as RM2k: one transparent pixel, not an error.
    #[test]
    fn zoomed_under_a_pixel_it_draws_nothing() {
        let mut p = Picture::transparent(458, 60);
        p.rgba.iter_mut().for_each(|v| *v = 255);
        for (p, zoom, cx, cy) in [
            (&p, 1, 160, 150),
            (&Picture::filled(24, 32, [255; 4]), 6, 160, 104),
        ] {
            let shown = Shown {
                zoom,
                ..Shown::PLAIN
            };
            let c = convert_shown(p, cx, cy, SCREENS, 15, shown).unwrap();
            assert_eq!((c.width, c.height), (1, 1));
            assert_eq!(c.indices, vec![vec![0]]);
        }
    }

    /// Over 100 % it is enlarged as RM2k enlarges it and then scaled like
    /// the screen: a 24x32 at 300 % is 72x96 of RM2k's pixels, 57x89 of the
    /// console's, two colours side by side and their blend between.
    #[test]
    fn enlarged_it_is_rm2ks_screen_scaled() {
        let mut p = Picture::transparent(24, 32);
        for (i, px) in p.rgba.chunks_exact_mut(4).enumerate() {
            px.copy_from_slice(if i % 24 < 12 {
                &[248, 0, 0, 255]
            } else {
                &[0, 0, 248, 255]
            });
        }
        let shown = Shown {
            zoom: 300,
            ..Shown::PLAIN
        };
        let c = convert_shown(&p, 160, 120, SCREENS, 15, shown).unwrap();
        assert_eq!(SCREENS.place(72, 96, 160, 120), (99, 67, 57, 89));
        assert_eq!((c.x, c.y, c.width, c.height), (99, 67, 57, 89));
        let red = c.indices[45][2];
        let blue = c.indices[45][55];
        assert_ne!(red, blue);
        assert!(c.indices.iter().all(|row| row[2] == red && row[55] == blue));
        // With the map it is not scaled: RM2k's 72x96, each pixel 3x3.
        let shown = Shown {
            map_fixed: true,
            ..shown
        };
        let c = convert_shown(&p, 160, 120, SCREENS, 15, shown).unwrap();
        assert_eq!((c.x, c.y, c.width, c.height), (-36, -48, 72, 96));
        assert_eq!(c.palette.len(), 2, "red and blue, nothing between");
        // And past the highest zoom it is a mistake.
        let shown = Shown {
            zoom: ZOOM_MAX + 1,
            ..Shown::PLAIN
        };
        assert!(convert_shown(&p, 160, 120, SCREENS, 15, shown).is_err());
    }

    /// Plain and opaque, it is the road there always was.
    #[test]
    fn plain_and_opaque_is_convert() {
        let mut p = half_transparent();
        p.rgba.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        let a = convert(&p, 100, 100, SCREENS, 15).unwrap();
        let b = convert_shown(&p, 100, 100, SCREENS, 15, Shown::PLAIN).unwrap();
        assert_eq!((a.x, a.y, a.width, a.height), (b.x, b.y, b.width, b.height));
        assert_eq!(a.indices, b.indices);
        assert_eq!(a.palette, b.palette);
    }
}
