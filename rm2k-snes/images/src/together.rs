//! A map's small pictures —[`crate::show_picture`]'s— in the sprite palettes
//! they share, for each number of palettes the map may leave them.
//!
//! **The more palettes, the nearer each picture is to its own.** With enough
//! of them each one has the fifteen colours [`show_picture::down_to`] gives
//! it by itself, and two share a palette only if their colours fit in it as
//! they are: the first way. How many the map leaves is known only once its
//! characters are placed, and with fewer the colours are chosen again,
//! **over all of them together**: which pictures share a palette and which
//! fifteen colours it has, so that what lands away from the file's, by its
//! pixels and how far, is the least —[`adeleine::reduce_drawings`]—. There is
//! no tolerance to choose: what is approximated is what does not fit, and
//! only then.
//!
//! The colours a palette can have are the ones each picture keeps by itself.
//! Out of every colour of theirs it comes out no nearer —a tenth or two of a
//! Lab step either way, on Valnar's faces and on Ib's portraits—, and
//! choosing takes far longer: a photo has thousands.
//!
//! Until 2026-12-22 each picture went down to fifteen by itself, whatever the
//! others had, and one went into a palette without room if its colours were
//! within two steps of 31 of one there. Two pictures nearly alike came down
//! to slightly different fifteens and shared nothing, and a map without a
//! palette for each drew none: Vampires Dawn's Valnar, five faces of the same
//! 122 colours, on 34 maps.
//!
//! Together it measures with [`lab_distance`]: a palette for several pictures
//! has a colour or two for each hue, and the luma distance, which barely sees
//! blue, sends hair to skin of its light.

use crate::show_picture::{self, Converted};
use adeleine::{lab_distance, reduce_drawings, try_pack, Color, Colors, Reduced};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One way of drawing the pictures.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    /// The palettes, each its colours from entry one on.
    pub palettes: Vec<Vec<Color>>,
    /// Each picture's palette, and its pixels as indices into it plus one, 0
    /// where it draws nothing.
    pub pictures: Vec<(usize, Vec<Vec<usize>>)>,
}

/// A drawing: how many of its pixels each colour has.
type Pixels = BTreeMap<Color, u64>;

/// One owner's drawings in some palettes: those, and each drawing's with
/// where its colours go in it.
#[derive(Clone)]
struct Shared {
    palettes: Vec<Colors>,
    drawings: Vec<(usize, BTreeMap<Color, Color>)>,
}

impl Shared {
    /// What it shows away from the drawings' own colours.
    fn cost(&self, drawings: &[&Pixels]) -> u128 {
        drawings
            .iter()
            .zip(&self.drawings)
            .flat_map(|(pixels, (_, to))| {
                pixels
                    .iter()
                    .map(|(c, &n)| u128::from(n) * lab_distance(*c, to[c]) as u128)
            })
            .sum()
    }
}

/// `pictures`, converted with every colour they have, in palettes of
/// `colors`: the ways of drawing them, from the most palettes to the fewest,
/// a palette fewer each time. Only pictures of the same one of `owners` share
/// a palette, so the last way has one for each owner. None has more than
/// `most`: if each by itself needs more, the first is `most` palettes chosen
/// together. There is no way at all for more owners than `most`.
///
/// `first` has the owners whose palettes go first, before every other's.
pub fn ways(
    pictures: &[Converted],
    owners: &[usize],
    first: &BTreeSet<usize>,
    colors: usize,
    most: usize,
) -> crate::Result<Vec<Way>> {
    let pixels: Vec<Pixels> = pictures.iter().map(pixels_of).collect();
    // Each owner's drawings, in the order they come. The same drawing shown
    // in several places is one: it does not weigh more for being shown twice.
    let mut names: Vec<usize> = Vec::new();
    let mut drawings: Vec<Vec<&Pixels>> = Vec::new();
    let mut ordered: Vec<usize> = (0..pictures.len()).collect();
    ordered.sort_by_key(|&k| !first.contains(&owners[k]));
    let mut place = vec![(0, 0); pictures.len()];
    for k in ordered {
        let g = position(&mut names, owners[k]);
        if g == drawings.len() {
            drawings.push(Vec::new());
        }
        place[k] = (g, position(&mut drawings[g], &pixels[k]));
    }
    if drawings.is_empty() || drawings.len() > most {
        return Ok(Vec::new());
    }

    // Each owner's drawings in 1, 2, 3 palettes, up to one more than which
    // buys nothing: where each has its own fifteen.
    let room = most - (drawings.len() - 1);
    let mut shared: Vec<Vec<Shared>> = Vec::new();
    for own in &drawings {
        shared.push(by_palettes(own, colors, room)?);
    }

    // How many palettes each owner gets, out of `total`: what costs least.
    let costs: Vec<Vec<u128>> = shared
        .iter()
        .zip(&drawings)
        .map(|(s, own)| s.iter().map(|s| s.cost(own)).collect())
        .collect();
    let full = shared.iter().map(Vec::len).sum::<usize>().min(most);
    let mut ways: Vec<Way> = Vec::new();
    for total in (drawings.len()..=full).rev() {
        let way = way(pictures, &place, &shared, &share_out(&costs, total));
        // A grouping may leave a palette nobody chose, and then the next way
        // is the same one.
        if ways
            .last()
            .is_none_or(|w| way.palettes.len() < w.palettes.len())
        {
            ways.push(way);
        }
    }
    Ok(ways)
}

/// Where `value` is in `list`, after adding it if it is not there.
fn position<T: PartialEq>(list: &mut Vec<T>, value: T) -> usize {
    list.iter().position(|v| *v == value).unwrap_or_else(|| {
        list.push(value);
        list.len() - 1
    })
}

fn pixels_of(picture: &Converted) -> Pixels {
    let mut out = Pixels::new();
    for &v in picture.indices.iter().flatten().filter(|&&v| v != 0) {
        *out.entry(picture.palette[v - 1]).or_default() += 1;
    }
    out
}

/// `drawings` in one palette, in two, and so on: the last is each one's own
/// fifteen, in the fewest palettes that hold them, unless `room` is fewer.
fn by_palettes(drawings: &[&Pixels], colors: usize, room: usize) -> crate::Result<Vec<Shared>> {
    let alone = drawings
        .iter()
        .map(|pixels| show_picture::own_colors(pixels, colors))
        .collect::<crate::Result<Vec<_>>>()?;
    let sets: Vec<Colors> = alone
        .iter()
        .map(|to| to.values().copied().collect())
        .collect();
    let used: Vec<Colors> = sets.iter().filter(|s| !s.is_empty()).cloned().collect();
    let every: Colors = used.iter().flatten().copied().collect();
    // Fewer than this cannot hold them, and is not worth the search.
    let fewest = every.len().div_ceil(colors).max(1);
    // Up to the first number of palettes that holds each one's own fifteen.
    let own = (fewest..=room).find_map(|n| try_pack(&used, n, colors).map(|p| (n, p)));
    let last = own.as_ref().map_or(room, |(n, _)| n - 1);
    let pixels: Vec<Pixels> = drawings.iter().map(|&p| p.clone()).collect();
    let mut out: Vec<Shared> = reduce_drawings(&pixels, &sets, 1..=last, colors, lab_distance)?
        .into_iter()
        .map(|reduced| chosen(drawings, reduced))
        .collect();
    if let Some((_, mut packed)) = own {
        let within = |s: &Colors| packed.iter().position(|p| s.is_subset(p)).unwrap_or(0);
        let drawings = sets.iter().map(within).zip(alone).collect();
        if packed.is_empty() {
            // Nothing drawn: a palette all the same, empty.
            packed.push(Colors::new());
        }
        out.push(Shared {
            palettes: packed,
            drawings,
        });
    }
    Ok(out)
}

fn chosen(drawings: &[&Pixels], reduced: Reduced) -> Shared {
    Shared {
        palettes: reduced.palettes,
        drawings: drawings
            .iter()
            .zip(reduced.tiles)
            .map(|(pixels, tile)| {
                let to = pixels.keys().copied().zip(tile.mapping).collect();
                (tile.palette.unwrap_or(0), to)
            })
            .collect(),
    }
}

/// How many palettes each owner gets when they get `total` between them, at
/// least one each: what adds up to the least of `costs`, by owner and then by
/// palettes. The first owners get the more on a tie.
fn share_out(costs: &[Vec<u128>], total: usize) -> Vec<usize> {
    // By how many are given so far: what it costs, and each owner's.
    let mut best: Vec<Option<(u128, Vec<usize>)>> = vec![None; total + 1];
    best[0] = Some((0, Vec::new()));
    for own in costs {
        let mut next = vec![None; total + 1];
        for (given, so_far) in best.iter().enumerate() {
            let Some((cost, each)) = so_far else { continue };
            for (k, more) in own.iter().enumerate() {
                let Some(slot) = next.get_mut(given + k + 1) else {
                    break;
                };
                let mut each = each.clone();
                each.push(k + 1);
                let new = (cost + more, each);
                let better =
                    |old: &(u128, Vec<usize>)| new.0 < old.0 || new.0 == old.0 && new.1 > old.1;
                if slot.as_ref().is_none_or(better) {
                    *slot = Some(new);
                }
            }
        }
        best = next;
    }
    best.pop()
        .flatten()
        .expect("no more palettes than the owners can take")
        .1
}

/// The pictures with each owner's in as many palettes as `each` says.
fn way(
    pictures: &[Converted],
    place: &[(usize, usize)],
    shared: &[Vec<Shared>],
    each: &[usize],
) -> Way {
    let mut palettes: Vec<Vec<Color>> = Vec::new();
    let mut starts = Vec::new();
    for (own, &k) in shared.iter().zip(each) {
        starts.push(palettes.len());
        let own = own[k - 1].palettes.iter();
        palettes.extend(own.map(|p| p.iter().copied().collect()));
    }
    let drawn = pictures
        .iter()
        .zip(place)
        .map(|(picture, &(g, d))| {
            let (palette, to) = &shared[g][each[g] - 1].drawings[d];
            let at = starts[g] + palette;
            let entry: Vec<usize> = std::iter::once(0)
                .chain(picture.palette.iter().map(|c| {
                    to.get(c)
                        .and_then(|c| palettes[at].iter().position(|p| p == c))
                        .map_or(0, |k| k + 1)
                }))
                .collect();
            let rows = picture.indices.iter();
            (
                at,
                rows.map(|r| r.iter().map(|&v| entry[v]).collect())
                    .collect(),
            )
        })
        .collect();
    Way {
        palettes,
        pictures: drawn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of a row, each colour as many pixels as it says.
    fn picture(colors: &[(Color, usize)]) -> Converted {
        let row: Vec<usize> = colors
            .iter()
            .enumerate()
            .flat_map(|(k, &(_, n))| std::iter::repeat_n(k + 1, n))
            .chain([0])
            .collect();
        Converted {
            x: 0,
            y: 0,
            width: row.len(),
            height: 1,
            palette: colors.iter().map(|&(c, _)| c).collect(),
            indices: vec![row],
        }
    }

    fn all(pictures: &[Converted], owners: &[usize]) -> Vec<Way> {
        ways(pictures, owners, &BTreeSet::new(), 15, 8).unwrap()
    }

    /// The colours `way` draws picture `k` with, pixel by pixel.
    fn drawn(way: &Way, k: usize) -> Vec<Option<Color>> {
        let (palette, rows) = &way.pictures[k];
        let row = rows.iter().flatten();
        row.map(|&v| (v > 0).then(|| way.palettes[*palette][v - 1]))
            .collect()
    }

    fn ramp(channel: usize, n: u8) -> Vec<(Color, usize)> {
        (0..n)
            .map(|v| {
                let mut c = [0; 3];
                c[channel] = v + 1;
                (c, 4)
            })
            .collect()
    }

    #[test]
    fn colours_that_fit_together_share_a_palette_as_they_are() {
        let pictures = [
            picture(&[([1, 1, 1], 3), ([2, 2, 2], 1)]),
            picture(&[([2, 2, 2], 2), ([3, 3, 3], 5)]),
        ];
        let ways = all(&pictures, &[0, 0]);
        assert_eq!(ways.len(), 1, "one palette is all there is to give up");
        assert_eq!(ways[0].palettes, [[[1, 1, 1], [2, 2, 2], [3, 3, 3]]]);
        let two = Some([2, 2, 2]);
        let three = Some([3, 3, 3]);
        assert_eq!(
            drawn(&ways[0], 1),
            [two, two, three, three, three, three, three, None]
        );
    }

    /// Reds, greens and blues that fill a palette each: with three palettes
    /// each picture is as it was, and with fewer all are still drawn, none
    /// with a palette past its fifteen, further from their own each time.
    #[test]
    fn with_fewer_palettes_every_picture_is_still_drawn() {
        let pictures = [0, 1, 2].map(|c| picture(&ramp(c, 15)));
        let ways = all(&pictures, &[0, 0, 0]);
        let sizes: Vec<usize> = ways.iter().map(|w| w.palettes.len()).collect();
        assert_eq!(sizes, [3, 2, 1]);
        let away = |w: &Way| -> i64 {
            (0..3)
                .flat_map(|k| drawn(w, k).into_iter().zip(drawn(&ways[0], k)))
                .map(|(a, b)| match (a, b) {
                    (Some(a), Some(b)) => lab_distance(a, b),
                    (a, b) => i64::from(a != b) * i64::MAX / 1000,
                })
                .sum()
        };
        assert!(ways.iter().flat_map(|w| &w.palettes).all(|p| p.len() <= 15));
        for (k, picture) in pictures.iter().enumerate() {
            let own: Vec<Option<Color>> = picture.indices[0]
                .iter()
                .map(|&v| (v > 0).then(|| picture.palette[v - 1]))
                .collect();
            assert_eq!(drawn(&ways[0], k), own);
        }
        assert!(0 < away(&ways[1]) && away(&ways[1]) < away(&ways[2]));
    }

    /// Two faces of the same forty colours, a few pixels apart: each one's own
    /// fifteen are not the same and take two palettes, and together they go
    /// in one hardly further from the file.
    #[test]
    fn two_pictures_nearly_alike_go_in_one_palette() {
        let face = |extra: usize| {
            let colors: Vec<(Color, usize)> = (0..40u8)
                .map(|v| {
                    let n = 1 + (usize::from(v) * 7 + extra * 5) % 11;
                    ([v / 2, (v * 3) % 32, 31 - v / 2], n)
                })
                .collect();
            picture(&colors)
        };
        let pictures = [face(0), face(1)];
        let ways = all(&pictures, &[0, 0]);
        assert_eq!(ways[0].palettes.len(), 2);
        assert_eq!(ways[1].palettes.len(), 1);
        assert_eq!(ways[1].pictures[0].0, ways[1].pictures[1].0);
    }

    #[test]
    fn an_owner_shares_only_with_itself_and_each_has_a_palette() {
        let one = || picture(&[([1, 1, 1], 1)]);
        let pictures = [one(), one(), one(), one()];
        // Owner 1's go first when asked, and nobody else's in its palette.
        let first = BTreeSet::from([1]);
        let ways = ways(&pictures, &[0, 1, 0, 1], &first, 15, 8).unwrap();
        assert_eq!(ways.len(), 1);
        let palettes: Vec<usize> = ways[0].pictures.iter().map(|p| p.0).collect();
        assert_eq!(palettes, [1, 0, 1, 0]);
        // More owners than palettes: there is no way.
        let nine: Vec<Converted> = (0..9).map(|_| one()).collect();
        assert!(all(&nine, &(0..9).collect::<Vec<_>>()).is_empty());
    }

    /// Ten pictures that share nothing: no way asks for more palettes than
    /// there are.
    #[test]
    fn no_way_has_more_palettes_than_the_most() {
        let pictures: Vec<Converted> = (0..10u8)
            .map(|k| {
                let colors: Vec<(Color, usize)> =
                    (0..15u8).map(|v| ([v * 2, k * 3, v + k], 2)).collect();
                picture(&colors)
            })
            .collect();
        let ways = all(&pictures, &[0; 10]);
        let sizes: Vec<usize> = ways.iter().map(|w| w.palettes.len()).collect();
        assert_eq!(sizes, [8, 7, 6, 5, 4, 3, 2, 1]);
    }

    #[test]
    fn a_picture_that_draws_nothing_goes_anywhere() {
        let ways = all(&[picture(&[]), picture(&[([5, 5, 5], 2)])], &[0, 0]);
        assert_eq!(drawn(&ways[0], 0), [None]);
        assert_eq!(all(&[picture(&[])], &[0])[0].palettes.len(), 1);
    }
}
