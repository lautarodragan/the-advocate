//! Whether some tiles fit in so many palettes, by trying every way: what
//! [`crate::try_pack`] asks when best-fit does not fit them.
//!
//! It places the tile with the fewest palettes left to go to, in each of
//! them in turn, and goes back when the rest does not fit. A way is cut short
//! when the colours no palette has yet are more than the entries left. It
//! can take exponentially many steps and on what games ask for it does not:
//! how many, and how often it finds what best-fit misses, is in the book's
//! research "Real pixels per tile, and a packer that does not give up".

use crate::pack::Colors;
use crate::Color;
use std::collections::BTreeSet;

/// What [`search`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Search {
    Fits(Vec<Colors>),
    /// It tried everything: there is no packing.
    Never,
    /// It ran out of steps: there may be one.
    Unknown,
}

/// Places `tiles` in at most `limit` palettes of at most `per_palette`
/// colours, in at most `steps` tiles placed and taken back.
///
/// Tiles are sorted by their colours before anything else, so the answer
/// depends on which there are and not on the order they came in. The limit
/// counts steps and not time, so it is the same on every machine too.
pub(crate) fn search(tiles: &[Colors], limit: usize, per_palette: usize, steps: u64) -> Search {
    if tiles.iter().any(|t| t.len() > per_palette) {
        return Search::Never;
    }
    let sets = maximal(tiles);
    let colors: Vec<Color> = sets
        .iter()
        .flat_map(|s| s.iter().copied())
        .collect::<Colors>()
        .into_iter()
        .collect();
    // A set of colours is a bit each, in the colours' order: the search is
    // unions and counts.
    let words = colors.len().div_ceil(64);
    let mut finder = Finder {
        tiles: sets
            .iter()
            .map(|set| {
                let mut bits = vec![0u64; words];
                for c in *set {
                    let k = colors.binary_search(c).expect("every colour is there");
                    bits[k / 64] |= 1 << (k % 64);
                }
                bits
            })
            .collect(),
        colors: colors.len(),
        limit,
        per_palette,
        steps,
    };
    let mut palettes = Vec::new();
    let pending: Vec<usize> = (0..sets.len()).collect();
    match finder.place(&mut palettes, &pending) {
        Some(true) => Search::Fits(
            palettes
                .iter()
                .map(|bits| {
                    colors
                        .iter()
                        .enumerate()
                        .filter(|(k, _)| bits[k / 64] >> (k % 64) & 1 == 1)
                        .map(|(_, &c)| c)
                        .collect()
                })
                .collect(),
        ),
        Some(false) => Search::Never,
        None => Search::Unknown,
    }
}

/// The distinct tiles that no other contains —whoever holds the bigger one
/// holds them—, those with the most colours first and then by their colours.
fn maximal(tiles: &[Colors]) -> Vec<&Colors> {
    let distinct: BTreeSet<&Colors> = tiles.iter().filter(|t| !t.is_empty()).collect();
    let mut order: Vec<&Colors> = distinct.into_iter().collect();
    order.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    let mut kept: Vec<&Colors> = Vec::new();
    for set in order {
        if !kept.iter().any(|k| set.is_subset(k)) {
            kept.push(set);
        }
    }
    kept
}

struct Finder {
    tiles: Vec<Vec<u64>>,
    /// How many colours the tiles have between them.
    colors: usize,
    limit: usize,
    per_palette: usize,
    /// The steps left.
    steps: u64,
}

/// A tile that no palette holds yet, and the palettes it can still go to.
struct Choice {
    tile: usize,
    /// Each palette with room for it, after how many colours it adds there.
    options: Vec<(usize, usize)>,
    /// Those, and an empty one if there can be another.
    ways: usize,
}

fn size(a: &[u64]) -> usize {
    a.iter().map(|w| w.count_ones() as usize).sum()
}

fn union_size(a: &[u64], b: &[u64]) -> usize {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x | y).count_ones() as usize)
        .sum()
}

fn add(to: &mut [u64], tile: &[u64]) {
    for (x, y) in to.iter_mut().zip(tile) {
        *x |= y;
    }
}

impl Finder {
    /// Whether the `pending` tiles fit with what `palettes` hold, which is
    /// left as the packing if they do and as it was if not; `None` out of
    /// steps.
    fn place(&mut self, palettes: &mut Vec<Vec<u64>>, pending: &[usize]) -> Option<bool> {
        self.steps = self.steps.checked_sub(1)?;
        if self.too_many_colors(palettes) {
            return Some(false);
        }
        let mut left = Vec::with_capacity(pending.len());
        let mut pick: Option<Choice> = None;
        for &tile in pending {
            let Some(choice) = self.choice(palettes, tile) else {
                continue;
            };
            if choice.ways == 0 {
                return Some(false);
            }
            left.push(tile);
            // `<` and not `<=`: on a tie the earlier tile, with more colours.
            if pick.as_ref().is_none_or(|p| choice.ways < p.ways) {
                pick = Some(choice);
            }
        }
        let Some(Choice {
            tile, mut options, ..
        }) = pick
        else {
            return Some(true);
        };
        left.retain(|&t| t != tile);
        // Where it adds the least first, as best-fit does.
        options.sort_unstable();
        for (_, at) in options {
            let before = palettes[at].clone();
            add(&mut palettes[at], &self.tiles[tile]);
            if self.place(palettes, &left)? {
                return Some(true);
            }
            palettes[at] = before;
        }
        if palettes.len() < self.limit {
            palettes.push(self.tiles[tile].clone());
            if self.place(palettes, &left)? {
                return Some(true);
            }
            palettes.pop();
        }
        Some(false)
    }

    /// Whether the colours no palette has are more than the entries free.
    fn too_many_colors(&self, palettes: &[Vec<u64>]) -> bool {
        let mut held = vec![0u64; self.colors.div_ceil(64)];
        let mut used = 0;
        for palette in palettes {
            add(&mut held, palette);
            used += size(palette);
        }
        self.colors - size(&held) > self.limit * self.per_palette - used
    }

    /// Where `tile` can go; `None` if a palette holds it already.
    fn choice(&self, palettes: &[Vec<u64>], tile: usize) -> Option<Choice> {
        let mut options = Vec::new();
        for (at, palette) in palettes.iter().enumerate() {
            let joined = union_size(palette, &self.tiles[tile]);
            let added = joined - size(palette);
            if added == 0 {
                return None;
            }
            if joined <= self.per_palette {
                options.push((added, at));
            }
        }
        let ways = options.len() + usize::from(palettes.len() < self.limit);
        Some(Choice {
            tile,
            options,
            ways,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::{best_fit, SEARCH_STEPS};
    use crate::try_pack;

    fn tiles(sets: &[&[u8]]) -> Vec<Colors> {
        sets.iter()
            .map(|s| s.iter().map(|&v| [v, v, v]).collect())
            .collect()
    }

    fn check(tiles: &[Colors], limit: usize, per_palette: usize, palettes: &[Colors]) {
        assert!(palettes.len() <= limit, "{} palettes", palettes.len());
        assert!(palettes.iter().all(|p| p.len() <= per_palette));
        for t in tiles {
            assert!(
                palettes.iter().any(|p| t.is_subset(p)),
                "{t:?} in no palette"
            );
        }
    }

    /// Every order of `v`, to `f`.
    fn orders<T>(v: &mut [T], at: usize, f: &mut impl FnMut(&[T])) {
        if at == v.len() {
            return f(v);
        }
        for k in at..v.len() {
            v.swap(at, k);
            orders(v, at + 1, f);
            v.swap(at, k);
        }
    }

    /// {A,B}, {A,C}, {D,E} and {C,F,G} fit in two palettes of four as
    /// {A,B,D,E} and {A,C,F,G}, and best-fit finds it or not by how the
    /// colours sort; with eleven more colours in all four tiles, the same in
    /// two palettes of fifteen.
    #[test]
    fn four_tiles_best_fit_misses() {
        for shared in [0u8, 11] {
            let per_palette = 4 + usize::from(shared);
            let mut missed = 0;
            orders(&mut [0u8, 1, 2, 3, 4, 5, 6], 0, &mut |l| {
                let mut t = tiles(&[
                    &[l[0], l[1]],
                    &[l[0], l[2]],
                    &[l[3], l[4]],
                    &[l[2], l[5], l[6]],
                ]);
                for tile in &mut t {
                    tile.extend((0..shared).map(|v| [100 + v; 3]));
                }
                let palettes = try_pack(&t, 2, per_palette).expect("they fit");
                check(&t, 2, per_palette, &palettes);
                match best_fit(&t, 2, per_palette) {
                    Some(found) => assert_eq!(palettes, found),
                    None => missed += 1,
                }
            });
            assert_eq!(missed, 1008, "with {shared} colours shared");
        }
    }

    /// The nine tiles and thirty colours cut down from the first seed of
    /// `KNOWN`, in `tests/superfamiconv.rs`: best-fit needs four palettes.
    fn nine() -> Vec<Colors> {
        tiles(&[
            &[7, 8, 9, 10, 17, 23],
            &[5, 9, 11, 12, 14, 16, 18, 21, 27],
            &[1, 8, 10, 15, 19, 22, 24, 28],
            &[4, 7, 8, 10, 17, 23, 25],
            &[8, 10, 15, 24, 26, 28],
            &[4, 7, 10, 17, 18],
            &[0, 20, 29],
            &[3, 4, 8, 15, 24, 28],
            &[0, 2, 6, 12, 13, 21, 22, 25, 29],
        ])
    }

    #[test]
    fn nine_tiles_superfamiconv_fits_in_three() {
        let t = nine();
        assert_eq!(best_fit(&t, 3, 15), None);
        check(&t, 3, 15, &try_pack(&t, 3, 15).expect("they fit"));
    }

    /// Best-fit fits them in four, and four is what they get: the search is
    /// asked only when best-fit gives up.
    #[test]
    fn where_best_fit_fits_its_answer_stays() {
        let t = nine();
        let palettes = try_pack(&t, 4, 15);
        assert_eq!(palettes.as_ref().map(Vec::len), Some(4));
        assert_eq!(palettes, best_fit(&t, 4, 15));
    }

    /// The ten pairs of five colours in two palettes of four: two palettes
    /// have eight entries for the five colours and room for twelve pairs, so
    /// counting does not rule it out, and trying does.
    #[test]
    fn a_set_with_no_packing_is_proved() {
        let t = pairs(5);
        assert_eq!(search(&t, 2, 4, SEARCH_STEPS), Search::Never);
        assert_eq!(try_pack(&t, 2, 4), None);
    }

    fn pairs(colors: u8) -> Vec<Colors> {
        (0..colors)
            .flat_map(|a| (a + 1..colors).map(move |b| [a, b]))
            .map(|pair| pair.iter().map(|&v| [v; 3]).collect())
            .collect()
    }

    /// Out of steps the answer is that they do not fit, though they do: the
    /// pairs of thirteen colours are the lines of a projective plane,
    /// thirteen palettes of four and not an entry to spare.
    #[test]
    fn out_of_steps_is_none() {
        let t = pairs(13);
        assert_eq!(search(&t, 13, 4, SEARCH_STEPS), Search::Unknown);
        assert_eq!(try_pack(&t, 13, 4), None);
        // And the count is of steps: the nine tiles fit, and not in one.
        assert_eq!(search(&nine(), 3, 15, 1), Search::Unknown);
    }

    #[test]
    fn the_order_of_the_tiles_does_not_matter() {
        let nine = nine();
        let expected = try_pack(&nine, 3, 15).expect("they fit");
        let mut at: Vec<usize> = (0..nine.len()).collect();
        let mut seen = 0;
        orders(&mut at[2..], 0, &mut |rest| {
            let mut shuffled: Vec<Colors> = rest.iter().map(|&i| nine[i].clone()).collect();
            shuffled.extend([nine[1].clone(), nine[0].clone()]);
            // Repeated, contained in another or empty, they change nothing.
            shuffled.extend([
                nine[4].clone(),
                tiles(&[&[8, 10]])[0].clone(),
                Colors::new(),
            ]);
            assert_eq!(try_pack(&shuffled, 3, 15).as_ref(), Some(&expected));
            seen += 1;
        });
        assert_eq!(seen, 5040);
    }
}
