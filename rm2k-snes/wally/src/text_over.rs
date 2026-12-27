//! The boxes without a background whose letters the panorama is behind.
//!
//! RM2k writes them over whatever is there. On the console the letters are
//! BG2's, as a panorama in mode 3 is, and the cell of each letter shows
//! black where the map draws nothing: see `message_layer.s` in the runtime.
//! taro's, on 2026-12-24, in the task
//! `the-letters-of-a-bare-message-go-on-black-over-a-panorama`:
//!
//! 1. **the map and its panorama as one picture**, in BG1, where the
//!    panorama does not move against the map and that loses no more than
//!    showing it apart —`one_picture` in [`crate::layers`]—: then the
//!    letters go over all of it;
//! 2. where it cannot be, a box with its background, on the positions
//!    [`places`] says, and the build says which boxes.
//!
//! **Only where the panorama can be behind the letters**: the caller says
//! which boxes the map shows and this, from where the hero can be, which
//! part of the map each can be over. A panorama seen on some other part of
//! the map takes nothing from them, nor one beside the letters, whose cells
//! the window carries —`message_layer.s`— unless it scrolls on its own: then
//! it is lost on the whole of each line, and the whole line counts.

use crate::request::TextBox;
use std::collections::BTreeSet;

/// The console's screen, and RM2k's window on it: 80 lines at one of three
/// places, its text eight pixels in. `message_place.s` in the runtime.
const SCREEN: (i64, i64) = (256, 224);
const TOPS: [i64; 3] = [0, 72, 144];
const TEXT_IN: i64 = 8;
const LINE: i64 = 16;
/// As far as a letter goes across, at most: a tile.
const LETTER: i64 = 8;
/// `DODGE_…` in `message_place.s`: past which line of the screen the bottom
/// of the hero's cell moves a window.
const DODGE_TOP: i64 = 112;
const DODGE_MIDDLE: (i64, i64) = (104, 152);
const DODGE_BOTTOM: i64 = 144;
/// An RM2k cell, in pixels.
const TILE: i64 = 16;
/// And in the holes' cells.
const CELL: i64 = 8;

/// Where the map draws nothing, by 8x8 cell, counted from the corner: how
/// many are in the rectangle that ends there.
pub struct Holes {
    width: usize,
    height: usize,
    sums: Vec<u32>,
}

impl Holes {
    /// `hole(x, y)` of each 8x8 cell of a map of `width` by `height` of
    /// them.
    pub fn of(width: usize, height: usize, hole: impl Fn(usize, usize) -> bool) -> Holes {
        let mut sums = vec![0u32; (width + 1) * (height + 1)];
        for y in 0..height {
            let mut row = 0;
            for x in 0..width {
                row += u32::from(hole(x, y));
                sums[(y + 1) * (width + 1) + x + 1] = sums[y * (width + 1) + x + 1] + row;
            }
        }
        Holes {
            width,
            height,
            sums,
        }
    }

    fn any(&self) -> bool {
        self.sums.last().is_some_and(|&n| n > 0)
    }

    /// Whether there is one in the pixels from `(x0, y0)` to before
    /// `(x1, y1)`.
    fn within(&self, (x0, y0): (i64, i64), (x1, y1): (i64, i64)) -> bool {
        let low = |v: i64, most: usize| (v.div_euclid(CELL).max(0) as usize).min(most);
        let high =
            |v: i64, most: usize| ((v + CELL - 1).div_euclid(CELL).max(0) as usize).min(most);
        let (x0, x1) = (low(x0, self.width), high(x1, self.width));
        let (y0, y1) = (low(y0, self.height), high(y1, self.height));
        if x0 >= x1 || y0 >= y1 {
            return false;
        }
        let at = |x: usize, y: usize| self.sums[y * (self.width + 1) + x];
        at(x1, y1) + at(x0, y0) > at(x0, y1) + at(x1, y0)
    }
}

/// Where the window goes with the bottom of the hero's cell at `hero`, a
/// line of the screen: `msg_place` in the runtime.
fn position(text: &TextBox, hero: i64) -> u8 {
    let hero = hero.max(0);
    match (text.dodges, text.position) {
        (false, p) => p.min(2),
        (true, 0) if hero > DODGE_TOP => 0,
        (true, 0) => 2,
        (true, 1) if hero <= DODGE_MIDDLE.0 => 2,
        (true, 1) if hero >= DODGE_MIDDLE.1 => 0,
        (true, 1) => 1,
        (true, _) if hero >= DODGE_BOTTOM => 0,
        (true, _) => 2,
    }
}

/// The lines of the screen `text`'s box draws on, from the first to before the
/// last, where the map asks for it: across all of them it hides what goes
/// above the hero while the camera moves. See `message_layer.s` in the runtime.
pub fn lines(text: &TextBox) -> (i32, i32) {
    let top = TOPS[text.position.min(2) as usize] + TEXT_IN;
    (top as i32, (top + (text.lines as i64).min(4) * LINE) as i32)
}

/// For each of `texts`, the positions the window can take with the
/// panorama behind its letters, a bit each: 1 the top, 2 the middle, 4 the
/// bottom. `beside` says whether the window carries it where there are no
/// letters: if not, the lines count from side to side. `hero` are the cells
/// he can be on, `None` any; and `loops`, a map that loops, whose camera
/// stops at no edge.
///
/// The console boxes a position of the map and not a message, so what the
/// map's own boxes are over goes first: one that is not of its pages
/// —[`TextBox::elsewhere`]— says nothing of a position one of them takes.
pub fn places(
    texts: &[TextBox],
    holes: &Holes,
    beside: bool,
    hero: Option<&BTreeSet<usize>>,
    loops: bool,
) -> Vec<u8> {
    let (width, height) = (holes.width as i64 * CELL, holes.height as i64 * CELL);
    let columns = (width / TILE).max(1) as usize;
    let cells = columns * (height / TILE) as usize;
    let most = ((width - SCREEN.0).max(0), (height - SCREEN.1).max(0));
    let any: Vec<usize> = (0..cells).collect();
    let known: Option<Vec<usize>> = hero.map(|h| h.iter().copied().collect());
    // Each one's positions, and those with the panorama behind.
    let each: Vec<(u8, u8)> = texts
        .iter()
        .map(|text| {
            if !holes.any() {
                return (0, 0);
            }
            if loops {
                return (7, 7);
            }
            let letters = (text.longest as u64).saturating_mul(LETTER as u64);
            let (left, right) = if beside {
                (TEXT_IN, TEXT_IN + letters.min(SCREEN.0 as u64) as i64)
            } else {
                (0, SCREEN.0)
            };
            let tall = (text.lines as i64).min(4) * LINE;
            // A panned camera is anywhere, whoever the hero is beside.
            let from = match &known {
                Some(known) if !text.panned => known,
                _ => &any,
            };
            let (mut taken, mut out) = (0, 0);
            for &cell in from {
                let (cx, cy) = ((cell % columns) as i64, (cell / columns) as i64);
                let camera = (
                    (cx * TILE + TILE / 2 - SCREEN.0 / 2).clamp(0, most.0),
                    (cy * TILE + TILE / 2 - SCREEN.1 / 2).clamp(0, most.1),
                );
                let at = if text.panned && text.dodges {
                    // Nor is it known where on the screen he is.
                    7
                } else {
                    1u8 << position(text, cy * TILE + TILE - camera.1)
                };
                taken |= at;
                for (p, top) in TOPS.iter().enumerate() {
                    let bit = 1 << p;
                    if at & bit == 0 || out & bit != 0 {
                        continue;
                    }
                    let y = camera.1 + top + TEXT_IN;
                    if holes.within((camera.0 + left, y), (camera.0 + right, y + tall)) {
                        out |= bit;
                    }
                }
            }
            (taken, out)
        })
        .collect();
    let own = |t: &TextBox| !t.elsewhere;
    let taken = each.iter().zip(texts).filter(|(_, t)| own(t));
    let taken = taken.fold(0, |all, ((taken, _), _)| all | taken);
    each.iter()
        .zip(texts)
        .map(|((_, behind), t)| if own(t) { *behind } else { behind & !taken })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(position: u8) -> TextBox {
        TextBox {
            position,
            dodges: false,
            lines: 2,
            longest: 20,
            panned: false,
            elsewhere: false,
        }
    }

    /// A map of 20x30 with nothing drawn on its first four rows: a beach
    /// under a sky.
    fn beach() -> Holes {
        Holes::of(40, 60, |_, y| y < 8)
    }

    fn at(x: usize, y: usize) -> BTreeSet<usize> {
        BTreeSet::from([y * 20 + x])
    }

    #[test]
    fn the_sky_is_behind_only_from_where_it_is_seen() {
        let holes = beach();
        // The hero down on the sand: the camera never shows the sky.
        assert_eq!(
            places(&[text(1)], &holes, true, Some(&at(9, 20)), false),
            [0]
        );
        assert_eq!(
            places(&[text(0)], &holes, true, Some(&at(9, 20)), false),
            [0]
        );
        // And up: at the top of the screen, and in the middle of it no.
        assert_eq!(
            places(&[text(0)], &holes, true, Some(&at(9, 5)), false),
            [1]
        );
        assert_eq!(
            places(&[text(1)], &holes, true, Some(&at(9, 5)), false),
            [0]
        );
        // Nobody knows where he is, or the camera was panned.
        assert_eq!(places(&[text(0)], &holes, true, None, false), [1]);
        let panned = TextBox {
            panned: true,
            ..text(0)
        };
        assert_eq!(
            places(&[panned], &holes, true, Some(&at(9, 20)), false),
            [1]
        );
        // A map that loops shows it anywhere.
        assert_eq!(
            places(&[text(2)], &holes, true, Some(&at(9, 20)), true),
            [7]
        );
    }

    #[test]
    fn only_what_the_letters_are_over_counts() {
        // Nothing drawn from the middle of the screen to the right.
        let holes = Holes::of(40, 30, |x, _| x >= 20);
        let short = TextBox {
            longest: 10,
            ..text(0)
        };
        let hero = at(3, 7);
        assert_eq!(
            places(&[short, text(0)], &holes, true, Some(&hero), false),
            [0, 1]
        );
        // Unless the window does not carry what is beside them.
        assert_eq!(places(&[short], &holes, false, Some(&hero), false), [1]);
        // Nor the lines it does not write.
        let holes = Holes::of(40, 30, |_, y| y >= 6);
        let one = TextBox {
            lines: 1,
            ..text(0)
        };
        assert_eq!(
            places(&[one, text(0)], &holes, true, Some(&hero), false),
            [0, 0]
        );
        let four = TextBox {
            lines: 4,
            ..text(0)
        };
        assert_eq!(places(&[four], &holes, true, Some(&hero), false), [1]);
    }

    #[test]
    fn a_window_that_moves_out_of_the_way_is_over_where_it_goes() {
        // The hero at the bottom of the map: the window goes to the top.
        let holes = beach();
        let moves = TextBox {
            dodges: true,
            ..text(2)
        };
        assert_eq!(places(&[moves], &holes, true, Some(&at(9, 5)), false), [0]);
        let holes = Holes::of(40, 30, |_, y| y < 8);
        assert_eq!(places(&[moves], &holes, true, Some(&at(9, 13)), false), [1]);
        assert_eq!(places(&[moves], &holes, true, Some(&at(9, 2)), false), [0]);
    }

    #[test]
    fn the_map_s_own_boxes_go_before_the_ones_a_page_before_would_leave() {
        // The sky from the middle of the screen to the right.
        let holes = Holes::of(40, 30, |x, _| x >= 20);
        let own = TextBox {
            longest: 10,
            ..text(0)
        };
        let left = |position| TextBox {
            longest: 30,
            elsewhere: true,
            ..text(position)
        };
        let texts = [own, left(0), left(2)];
        let hero = at(3, 7);
        // The second would box the first; the third is alone at the bottom.
        assert_eq!(places(&texts, &holes, true, Some(&hero), false), [0, 0, 4]);
        assert_eq!(places(&texts[1..2], &holes, true, Some(&hero), false), [1]);
    }

    #[test]
    fn a_map_drawn_whole_has_none() {
        let holes = Holes::of(40, 30, |_, _| false);
        assert_eq!(places(&[text(0)], &holes, true, None, true), [0]);
    }
}
