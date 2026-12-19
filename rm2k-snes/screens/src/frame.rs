//! A message's frame drawn with pictures, as the console's message window.
//!
//! A game that frames its messages with pictures —see `message_frames.rs`
//! in rm2k-snes-convert, which finds them— draws them where RM2k's window
//! is, 320 pixels wide; the console's is 256. **It is not scaled, it is cut**:
//! a frame is corners and edges that repeat, and scaling one leaves strokes
//! of one pixel here and none there. What goes is a stretch of columns from
//! its middle, the one whose two ends look most alike, so the corners, the
//! dividers and the edges are the game's pixel by pixel, and only their
//! length changes —which is how RM2k itself would draw the window narrower—.
//! Its sides go where the rest of the screen says, at four fifths: Ib's box
//! starts a quarter of the screen in, to leave the portrait its place, and
//! so it does here. Its height is the window's, 80 lines on both.

use crate::fail::{Bad, Result};
use crate::layout::{WINDOW_HEIGHT, WINDOW_WIDTH};
use crate::request::FramePicture;
use rm2k_render::picture::{self, Picture};
use serde::{Deserialize, Serialize};

/// RM2k's message window, in pixels.
const RM2K_WIDTH: usize = 320;
/// The columns at each end of a frame that are never cut: its corners.
const CORNER: usize = 16;
/// How many columns are compared at each side of a cut.
const SEAM: usize = 8;

/// What a frame covers of the window, which is what hides the characters
/// and the pictures under it: outside it the map goes on, and they with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Covered {
    /// Its first column and its last, of the screen.
    pub left: u8,
    pub right: u8,
    /// Its first line, from the window's, and how many.
    pub top: u8,
    pub rows: u8,
}

/// The frame of `pictures`, the lowest first, as the console's window draws
/// it: 256x80, transparent where they are.
pub fn draw(pictures: &[FramePicture]) -> Result<Picture> {
    let mut whole = Picture::transparent(RM2K_WIDTH, WINDOW_HEIGHT);
    for p in pictures {
        let read = if p.transparent {
            picture::read_rm2k(&p.path)?
        } else {
            picture::read_unkeyed(&p.path)?
        };
        let (w, h) = (read.width as i64, read.height as i64);
        whole.blit(p.x, p.y, &read, 0, 0, w, h);
    }
    fitted(&whole)
}

/// What is not transparent of `picture`: its columns and its lines, the
/// last ones excluded.
fn bounds(picture: &Picture) -> Option<(usize, usize, usize, usize)> {
    let mut out: Option<(usize, usize, usize, usize)> = None;
    for (at, p) in picture.rgba.chunks_exact(4).enumerate() {
        if p[3] != 0 {
            let (x, y) = (at % picture.width, at / picture.width);
            let (x0, y0, x1, y1) = out.unwrap_or((x, y, x + 1, y + 1));
            out = Some((x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)));
        }
    }
    out
}

/// `whole`, RM2k's 320 columns, on the console's 256.
fn fitted(whole: &Picture) -> Result<Picture> {
    let Some((x0, _, x1, _)) = bounds(whole) else {
        return Err(Bad::new("a message's frame draws nothing"));
    };
    let to = |x: usize| (x * WINDOW_WIDTH).div_euclid(RM2K_WIDTH);
    let (left, right) = (to(x0), (x1 * WINDOW_WIDTH).div_ceil(RM2K_WIDTH));
    let (wide, narrow) = (x1 - x0, right - left);
    let gone = wide - narrow.min(wide);
    let keep = if gone == 0 {
        0
    } else {
        cut(whole, x0, x1, gone).ok_or_else(|| {
            Bad::new(format!(
                "a message's frame {wide} pixels wide has no middle to cut"
            ))
        })?
    };
    let mut out = Picture::transparent(WINDOW_WIDTH, WINDOW_HEIGHT);
    let tall = WINDOW_HEIGHT as i64;
    let mut column = |from: usize, at: usize, n: usize| {
        out.blit(at as i64, 0, whole, from as i64, 0, n as i64, tall);
    };
    if gone == 0 {
        column(x0, left, wide);
    } else {
        column(x0, left, keep);
        column(x0 + keep + gone, left + keep, wide - keep - gone);
    }
    Ok(out)
}

/// How many of the frame's columns, `x0` to `x1`, stay before the `gone`
/// that are cut: where the columns that meet look most like the ones that
/// met, and the nearest to the middle of those that tie.
fn cut(whole: &Picture, x0: usize, x1: usize, gone: usize) -> Option<usize> {
    let wide = x1 - x0;
    let last = wide.checked_sub(CORNER + gone)?;
    let column_apart = |a: usize, b: usize| -> u64 {
        (0..whole.height as i64)
            .map(|y| {
                let (p, q) = (whole.get(a as i64, y), whole.get(b as i64, y));
                (0..4)
                    .map(|k| (p[k] as i64 - q[k] as i64).unsigned_abs())
                    .sum::<u64>()
            })
            .sum()
    };
    (CORNER..=last).min_by_key(|&keep| {
        let apart: u64 = (0..2 * SEAM)
            .map(|j| {
                let a = x0 + keep + j - SEAM;
                column_apart(a, a + gone)
            })
            .sum();
        (apart, (2 * keep + gone).abs_diff(wide))
    })
}

/// What `frame`, the window [`draw`] drew, covers.
pub fn covered(frame: &Picture) -> Result<Covered> {
    let Some((x0, y0, x1, y1)) = bounds(frame) else {
        return Err(Bad::new("a message's frame draws nothing"));
    };
    Ok(Covered {
        left: x0 as u8,
        right: (x1 - 1) as u8,
        top: y0 as u8,
        rows: (y1 - y0) as u8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame like Ib's: from column 80 to the screen's edge, a corner of
    /// three pixels, an edge whose columns repeat every two, black inside.
    fn box_at_80() -> Picture {
        let mut p = Picture::transparent(RM2K_WIDTH, WINDOW_HEIGHT);
        for y in 18..77 {
            for x in 80..320 {
                let edge = !(83..317).contains(&x) || !(21..74).contains(&y);
                let corner = !(83..317).contains(&x) && !(21..74).contains(&y);
                let c = match (corner, edge) {
                    (true, _) => [200, 200, 255, 255],
                    (_, true) => [if x % 2 == 0 { 160 } else { 120 }, 80, 0, 255],
                    _ => [0, 0, 0, 255],
                };
                let at = (y * RM2K_WIDTH + x) * 4;
                p.rgba[at..at + 4].copy_from_slice(&c);
            }
        }
        p
    }

    /// The box comes out with its corners and its edges whole, only
    /// shorter, and starts where its place on the screen says.
    #[test]
    fn a_frame_is_cut_in_its_middle_and_not_scaled() {
        let whole = box_at_80();
        let window = fitted(&whole).unwrap();
        assert_eq!((window.width, window.height), (256, 80));
        let c = covered(&window).unwrap();
        assert_eq!((c.left, c.right, c.top, c.rows), (64, 255, 18, 59));
        for y in 0..80 {
            for x in 0..40 {
                assert_eq!(window.get(64 + x, y), whole.get(80 + x, y));
                assert_eq!(window.get(255 - x, y), whole.get(319 - x, y));
            }
            // The edge goes on repeating across the cut.
            for x in 68..250 {
                assert_eq!(window.get(x, y), window.get(x + 2, y), "({x}, {y})");
            }
        }
    }
}
