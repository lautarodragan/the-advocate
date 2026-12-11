//! A picture shown **over 100 %**: what RM2k draws of it on its screen,
//! brought to the console's.
//!
//! RPG_RT enlarges a picture by repeating its pixels —nearest neighbour,
//! as EasyRPG's pixman blit does too—, so the picture at 300 % is each
//! pixel of its file three by three. That picture is part of RM2k's
//! 320x240 screen, and **the screen** is what goes to the console's
//! 256x224, with the same LANCZOS as every picture: five columns of RM2k's
//! to four of the console's, fifteen rows to fourteen.
//!
//! **Only the part asked for is drawn**: a picture at 1000 % is ten times
//! its file each way, and only what falls on the screen —or on a layer a
//! little taller, see [`crate::background`]— is ever seen. RM2k's screen
//! is cut on whole cells of that five-by-fifteen grid, a cell more on each
//! side than the part asked for, and scaled; so the part comes out with
//! the same pixels it would have if the whole screen had been scaled, and
//! what it costs is the part's size, whatever the zoom.

use crate::pixels::scaled_rgba;
use crate::show_picture::{zoomed, Screens};
use rm2k_render::Picture;

/// A rectangle, `(x, y, width, height)`.
pub type Rect = (i64, i64, i64, i64);

/// The part `(x, y, w, h)` of `picture` enlarged to `zoom` percent as
/// RPG_RT enlarges it: each pixel of the enlarged picture is the file's
/// pixel it falls on. What falls outside the enlarged picture is
/// transparent.
pub fn nearest(picture: &Picture, zoom: i64, (x, y, w, h): Rect) -> Picture {
    let (pw, ph) = (picture.width as i64, picture.height as i64);
    let (zw, zh) = (zoomed(pw, zoom), zoomed(ph, zoom));
    let mut out = Picture::transparent(w.max(0) as usize, h.max(0) as usize);
    for row in 0..h {
        let v = y + row;
        if !(0..zh).contains(&v) {
            continue;
        }
        let sy = v * ph / zh;
        for column in 0..w {
            let u = x + column;
            if !(0..zw).contains(&u) {
                continue;
            }
            let sx = u * pw / zw;
            let from = ((sy * pw + sx) * 4) as usize;
            let to = ((row * w + column) * 4) as usize;
            out.rgba[to..to + 4].copy_from_slice(&picture.rgba[from..from + 4]);
        }
    }
    out
}

/// The part `window` of the console's screen —its pixels, which may fall
/// off the screen— of `picture` at `zoom` percent centred at `(cx, cy)` of
/// RM2k's: RM2k's screen with the picture enlarged on it, scaled to the
/// console's. See the module.
pub fn on_screen(
    picture: &Picture,
    zoom: i64,
    cx: i64,
    cy: i64,
    screens: Screens,
    window: Rect,
) -> Picture {
    let (pw, ph) = (picture.width as i64, picture.height as i64);
    let (zw, zh) = (zoomed(pw, zoom), zoomed(ph, zoom));
    // The picture's corner on RM2k's screen, as RM2k puts it.
    let (left, top) = (cx - zw.div_euclid(2), cy - zh.div_euclid(2));
    let ((rm_x, console_x), (rm_y, console_y)) = (
        cell(screens.rm.0, screens.console.0),
        cell(screens.rm.1, screens.console.1),
    );
    let (x, y, w, h) = window;
    // The cells the window touches, and one more each side: LANCZOS reads
    // three pixels each side of where it samples, times the ratio, and a
    // cell is four or more. Within the window the result is the whole
    // screen's.
    let (c0x, c1x) = (
        x.div_euclid(console_x) - 1,
        (x + w).div_euclid(console_x) + 2,
    );
    let (c0y, c1y) = (
        y.div_euclid(console_y) - 1,
        (y + h).div_euclid(console_y) + 2,
    );
    let part = nearest(
        picture,
        zoom,
        (
            c0x * rm_x - left,
            c0y * rm_y - top,
            (c1x - c0x) * rm_x,
            (c1y - c0y) * rm_y,
        ),
    );
    let scaled = scaled_rgba(
        &part,
        ((c1x - c0x) * console_x) as usize,
        ((c1y - c0y) * console_y) as usize,
    );
    scaled.crop(
        x - c0x * console_x,
        y - c0y * console_y,
        w.max(0) as usize,
        h.max(0) as usize,
    )
}

/// The smallest cell of RM2k's side `rm` that scales to whole pixels of
/// the console's `console`: 320 to 256 is five to four, 240 to 224 fifteen
/// to fourteen.
fn cell(rm: i64, console: i64) -> (i64, i64) {
    let (mut a, mut b) = (rm, console);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    (rm / a, console / a)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: Screens = Screens {
        rm: (320, 240),
        console: (256, 224),
    };

    #[test]
    fn the_cells_of_the_two_screens() {
        assert_eq!(cell(320, 256), (5, 4));
        assert_eq!(cell(240, 224), (15, 14));
    }

    /// At 300 % each pixel of the file is three by three.
    #[test]
    fn nearest_repeats_each_pixel() {
        let mut p = Picture::transparent(2, 1);
        p.rgba.copy_from_slice(&[255, 0, 0, 255, 0, 0, 255, 255]);
        let big = nearest(&p, 300, (0, 0, 6, 3));
        for y in 0..3 {
            for x in 0..6 {
                let want = if x < 3 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                };
                assert_eq!(big.get(x, y), want, "({x}, {y})");
            }
        }
        // Past the enlarged picture, nothing.
        assert_eq!(nearest(&p, 300, (5, 2, 2, 2)).get(1, 1), [0, 0, 0, 0]);
    }

    /// A checkerboard of the file's pixels, so that any shift of a part
    /// against the whole shows.
    fn checker(w: usize, h: usize) -> Picture {
        let mut p = Picture::transparent(w, h);
        for (i, px) in p.rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % w, i / w);
            let v = ((x * 37 + y * 91) % 256) as u8;
            px.copy_from_slice(&[v, 255 - v, (x * 8) as u8, 255]);
        }
        p
    }

    /// A part of the screen is the same pixels as that part of the whole
    /// screen: wherever the window falls, the scale samples where the whole
    /// screen's would.
    #[test]
    fn a_part_is_the_whole_screens() {
        let p = checker(40, 30);
        let whole = on_screen(&p, 350, 170, 110, SCREENS, (0, 0, 256, 224));
        for window in [
            (0, 0, 9, 7),
            (13, 29, 50, 41),
            (200, 150, 56, 74),
            (1, 1, 3, 3),
        ] {
            let part = on_screen(&p, 350, 170, 110, SCREENS, window);
            let (x, y, w, h) = window;
            assert_eq!(part, whole.crop(x, y, w as usize, h as usize), "{window:?}");
        }
    }

    /// A picture at 1000 % costs what its part on the screen costs: the
    /// whole of it would be 5480x2770 of RM2k's pixels.
    #[test]
    fn at_a_thousand_only_the_screen_is_drawn() {
        let p = checker(548, 277);
        let screen = on_screen(&p, 1000, 160, 180, SCREENS, (0, 0, 256, 224));
        assert_eq!((screen.width, screen.height), (256, 224));
        // The console's (132, 112) samples RM2k's (165, 120), whatever is
        // 5 right of and 60 above the picture's centre: the enlarged
        // picture's (2745, 1325), file pixel (274, 132) and nothing beside
        // it within LANCZOS's reach.
        let at = screen.get(132, 112);
        assert_eq!(at, p.get(274, 132));
    }
}
