//! Fewer tiles than a dithered drawing has, by taking out those it misses
//! least: the last step of a picture whose colours are already chosen.
//!
//! [`crate::group_tiles`] goes **before** the colours: it makes cells of the
//! original alike so that what is drawn of them fits, and what it flattens
//! no palette brings back. This goes after, over the tiles as they are
//! drawn. And [`crate::merge_least_visible_tiles`] compares pixel by pixel,
//! which for a grain is wrong: the same grey drawn with two grains has half
//! its pixels changed and looks the same. Here two tiles are as far apart as
//! they look from a step back: **the mean light of each square of two by two
//! pixels, in CIE Lab**.
//!
//! It takes out one tile at a time, the one whose cells lose least by going
//! each to the nearest that is left —of its own group, which is the
//! palette it is drawn with, and turned if that is nearer—. A cell is
//! measured against **what it was drawn with and not against the original**:
//! against the original, a sky its palette cannot reach took a tile with a
//! dark line across, nearer in the mean, and a painting of Vampires Dawn's
//! came out full of dashes (2026-12-20).
//!
//! It invents no tile, and it is deterministic: the distances are integers,
//! and a tie goes to the lowest index.

use crate::fuse::Drawn;
use crate::lab::{lab_linear, linear};
use crate::tiles::{Tile, SIDE};
use crate::Color;

/// The squares of two by two pixels on a tile's side.
const SQUARES: usize = SIDE / 2;

/// A tile from a step back: each square's mean light, in tenths of Lab.
type Look = [[i32; 3]; SQUARES * SQUARES];

/// The four ways of turning a tile, across x and across y.
const TURNS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

fn look(tile: &Tile, beneath: Color) -> Look {
    let mut out = [[0; 3]; SQUARES * SQUARES];
    for (at, square) in out.iter_mut().enumerate() {
        let (y, x) = (at / SQUARES * 2, at % SQUARES * 2);
        let mut light = [0.0; 3];
        for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let c = tile[y + dy][x + dx].unwrap_or(beneath);
            for (sum, v) in light.iter_mut().zip(c) {
                *sum += linear(v) / 4.0;
            }
        }
        *square = lab_linear(light).map(|v| (v * 10.0).round() as i32);
    }
    out
}

/// How far `a` is from `b` turned.
fn apart(a: &Look, b: &Look, (flip_x, flip_y): (bool, bool)) -> u32 {
    let mut sum = 0;
    for (at, p) in a.iter().enumerate() {
        let (mut y, mut x) = (at / SQUARES, at % SQUARES);
        if flip_x {
            x = SQUARES - 1 - x;
        }
        if flip_y {
            y = SQUARES - 1 - y;
        }
        let q = &b[y * SQUARES + x];
        sum += (0..3)
            .map(|k| (p[k] - q[k]).unsigned_abs().pow(2))
            .sum::<u32>();
    }
    sum
}

/// The nearest tile left to one, and how far the one after it is: what its
/// cells lose if the nearest goes.
#[derive(Clone, Copy)]
struct Near {
    tile: usize,
    far: u32,
    next: Option<u32>,
}

/// Takes tiles out until at most `keep` are left, and says how each one is
/// drawn. `groups` is the palette each tile is drawn with: one is only
/// drawn with another of its group, and no group is left without any, so
/// more than `keep` can be left if there are more groups. `weights` is how
/// many cells each covers, and `beneath` the colour where a tile draws
/// nothing. The tiles have to be 15-bit, and distinct inside each group, as
/// their mirrors too. If they already fit, each is drawn with itself.
pub fn thin_tiles(
    tiles: &[Tile],
    groups: &[usize],
    weights: &[u64],
    keep: usize,
    beneath: Color,
) -> Vec<Drawn> {
    let n = tiles.len();
    let itself = |tile| Drawn {
        tile,
        flip_x: false,
        flip_y: false,
    };
    if n <= keep {
        return (0..n).map(itself).collect();
    }
    let looks: Vec<Look> = tiles.iter().map(|t| look(t, beneath)).collect();
    // Each group's tiles, and where each tile is in its own.
    let count = groups.iter().max().map_or(0, |g| g + 1);
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut place = Vec::with_capacity(n);
    for (i, &g) in groups.iter().enumerate() {
        place.push(members[g].len());
        members[g].push(i);
    }
    // How far every two of a group are, turned the way that is nearest.
    // Turning both alike changes nothing, so it is the same both ways.
    let tables: Vec<Vec<(u32, u8)>> = members
        .iter()
        .map(|m| {
            let mut table = vec![(0, 0); m.len() * m.len()];
            for a in 0..m.len() {
                for b in 0..a {
                    let best = (0..TURNS.len() as u8)
                        .map(|t| {
                            let far = apart(&looks[m[a]], &looks[m[b]], TURNS[usize::from(t)]);
                            (far, t)
                        })
                        .min()
                        .expect("four ways");
                    table[a * m.len() + b] = best;
                    table[b * m.len() + a] = best;
                }
            }
            table
        })
        .collect();
    let mut alive = vec![true; n];
    let nearest = |i: usize, alive: &[bool]| -> Near {
        let m = &members[groups[i]];
        let row = &tables[groups[i]][place[i] * m.len()..][..m.len()];
        let mut near: Option<Near> = None;
        for (&tile, &(far, _)) in m.iter().zip(row) {
            if !alive[tile] {
                continue;
            }
            near = Some(match near {
                Some(old) if old.far <= far => Near {
                    next: Some(old.next.map_or(far, |next| next.min(far))),
                    ..old
                },
                old => Near {
                    tile,
                    far,
                    next: old.map(|o| o.far),
                },
            });
        }
        near.expect("a group keeps one tile at least")
    };
    let mut near: Vec<Near> = (0..n).map(|i| nearest(i, &alive)).collect();
    for _ in keep..n {
        // What is lost with each tile, and which cannot go: the last of
        // its group.
        let mut loss = vec![Some(0u64); n];
        for (i, at) in near.iter().enumerate() {
            let lost = at.next.map(|next| weights[i] * u64::from(next - at.far));
            loss[at.tile] = loss[at.tile].zip(lost).map(|(a, b)| a + b);
        }
        let Some((_, out)) = (0..n)
            .filter(|&i| alive[i])
            .filter_map(|i| loss[i].map(|l| (l, i)))
            .min()
        else {
            break;
        };
        alive[out] = false;
        let m = &members[groups[out]];
        for &i in m {
            let far = tables[groups[out]][place[i] * m.len() + place[out]].0;
            if near[i].tile == out || near[i].next.is_some_and(|next| far <= next) {
                near[i] = nearest(i, &alive);
            }
        }
    }
    near.iter()
        .enumerate()
        .map(|(i, at)| {
            let m = members[groups[i]].len();
            let (_, turn) = tables[groups[i]][place[i] * m + place[at.tile]];
            let (flip_x, flip_y) = TURNS[usize::from(turn)];
            Drawn {
                tile: at.tile,
                flip_x,
                flip_y,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fuse::flipped;

    const BLACK: Color = [0, 0, 0];

    /// A tile whose pixels `light` says, in greys.
    fn drawn(light: impl Fn(usize, usize) -> u8) -> Tile {
        std::array::from_fn(|y| std::array::from_fn(|x| Some([light(x, y); 3])))
    }

    fn left(drawn: &[Drawn]) -> std::collections::BTreeSet<usize> {
        drawn.iter().map(|d| d.tile).collect()
    }

    #[test]
    fn what_fits_is_drawn_with_itself() {
        let tiles = [drawn(|_, _| 4), drawn(|_, _| 9)];
        let out = thin_tiles(&tiles, &[0, 0], &[1, 1], 2, BLACK);
        assert_eq!(left(&out), [0, 1].into());
    }

    /// Two grains of one grey have half their pixels changed and look the
    /// same: one goes before a flat tile a step lighter does.
    #[test]
    fn two_grains_of_one_grey_are_one() {
        let tiles = [
            drawn(|x, y| if (x + y) % 2 == 0 { 8 } else { 16 }),
            drawn(|x, _| if x % 2 == 0 { 8 } else { 16 }),
            drawn(|_, _| 16),
            drawn(|_, _| 18),
        ];
        let out = thin_tiles(&tiles, &[0; 4], &[1; 4], 3, BLACK);
        assert_eq!(out[0].tile, out[1].tile);
        assert_eq!(left(&out).len(), 3);
    }

    /// A tile is drawn with its mirror, turned, and the picture is the same.
    #[test]
    fn a_tile_goes_to_another_turned() {
        let slope = drawn(|x, y| (x / 2 * 4 + y / 2) as u8);
        // A pixel apart, so that they are two tiles.
        let mut other = flipped(&slope, true, false);
        other[0][0] = Some([13; 3]);
        let far = drawn(|_, _| 31);
        let out = thin_tiles(&[slope, other, far], &[0; 3], &[5, 1, 1], 2, BLACK);
        assert_eq!(
            out[1],
            Drawn {
                tile: 0,
                flip_x: true,
                flip_y: false
            }
        );
        assert_eq!(out[2].tile, 2);
    }

    /// Alike or not, a tile does not go to another palette's, and a palette
    /// is not left without any.
    #[test]
    fn each_group_keeps_its_own() {
        let tiles = [drawn(|_, _| 8), drawn(|_, _| 8), drawn(|_, _| 20)];
        let out = thin_tiles(&tiles, &[0, 1, 1], &[1; 3], 1, BLACK);
        assert_eq!(left(&out).len(), 2);
        assert_eq!(out[0].tile, 0);
        assert_eq!(out[1].tile, out[2].tile);
        assert_ne!(out[1].tile, 0);
    }

    /// Of two as near, the one many cells use stays.
    #[test]
    fn the_least_used_goes() {
        let tiles = [drawn(|_, _| 8), drawn(|_, _| 9), drawn(|_, _| 30)];
        let out = thin_tiles(&tiles, &[0; 3], &[1, 50, 1], 2, BLACK);
        assert_eq!(left(&out), [1, 2].into());
    }
}
