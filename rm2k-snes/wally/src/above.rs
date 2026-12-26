//! What a map draws above the hero, by the ChipSet's tiles: which cells to
//! draw again so that layer takes fewer 8x8 tiles, the cheapest first. Only
//! the report of a map left out asks for it: see [`crate::report`].

use std::collections::{BTreeMap, BTreeSet};

/// A cell that draws something above the hero.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub x: usize,
    pub y: usize,
    /// The ChipSet's tiles there that go above him, by RM2k id. Empty where an
    /// event is painted there: its tiles are not the map's to change.
    pub ids: Vec<i32>,
    /// The layer's 8x8 tiles it shows, but the blank one.
    pub shows: BTreeSet<u16>,
}

/// Cells that show the same tiles of the ChipSet above the hero, and what
/// drawing something else there saves.
#[derive(Clone, Debug, PartialEq)]
pub struct Redraw {
    pub ids: Vec<i32>,
    pub cells: Vec<(usize, usize)>,
    /// The 8x8 tiles nobody shows any more, once the ones before it are gone.
    pub fewer: usize,
}

/// The cells of a map `width` wide that draw something above the hero:
/// `tilemap`, the layer's, two entries a cell each way; `blank`, whether a
/// tile of it draws nothing; `ids`, what a cell has of the ChipSet above him;
/// `painted`, the cells an event painted there reaches.
pub fn cells(
    (width, height): (usize, usize),
    tilemap: &[Vec<u16>],
    blank: impl Fn(u16) -> bool,
    ids: impl Fn(usize) -> Vec<i32>,
    painted: &BTreeSet<(i64, i64)>,
) -> Vec<Cell> {
    let entry = |x: usize, y: usize| tilemap.get(y).and_then(|row| row.get(x)).copied();
    let mut out = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)];
            let shows: BTreeSet<u16> = corners
                .iter()
                .filter_map(|(dx, dy)| Some(entry(x * 2 + dx, y * 2 + dy)? & 0x3FF))
                .filter(|&t| !blank(t))
                .collect();
            if shows.is_empty() {
                continue;
            }
            let ids = match painted.contains(&(x as i64, y as i64)) {
                true => Vec::new(),
                false => ids(y * width + x),
            };
            out.push(Cell { x, y, ids, shows });
        }
    }
    out
}

/// What to draw again to take at least `goal` tiles off the layer: each time
/// the tiles of the ChipSet that save the most for each cell drawn again. All
/// there are, if they do not reach it.
pub fn redraws(cells: &[Cell], goal: usize) -> Vec<Redraw> {
    let mut left: BTreeMap<&[i32], (Vec<(usize, usize)>, BTreeSet<u16>)> = BTreeMap::new();
    for cell in cells {
        let of = left.entry(&cell.ids).or_default();
        of.0.push((cell.x, cell.y));
        of.1.extend(&cell.shows);
    }
    let mut out: Vec<Redraw> = Vec::new();
    let mut saved = 0;
    while saved < goal {
        let mut shown_by: BTreeMap<u16, usize> = BTreeMap::new();
        for t in left.values().flat_map(|(_, shows)| shows) {
            *shown_by.entry(*t).or_default() += 1;
        }
        let fewer = |shows: &BTreeSet<u16>| shows.iter().filter(|t| shown_by[t] == 1).count();
        // By cells for each tile, and then the fewest cells.
        let best = left
            .iter()
            .filter(|(ids, _)| !ids.is_empty())
            .map(|(ids, (cells, shows))| (*ids, cells.len(), fewer(shows)))
            .min_by(|a, b| {
                (a.2 == 0)
                    .cmp(&(b.2 == 0))
                    .then((a.1 * b.2).cmp(&(b.1 * a.2)))
                    .then(a.1.cmp(&b.1))
            });
        let Some((ids, _, fewer)) = best else {
            break;
        };
        let (cells, _) = left.remove(ids).expect("just found");
        saved += fewer;
        out.push(Redraw {
            ids: ids.to_vec(),
            cells,
            fewer,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(x: usize, ids: &[i32], shows: &[u16]) -> Cell {
        Cell {
            x,
            y: 0,
            ids: ids.to_vec(),
            shows: shows.iter().copied().collect(),
        }
    }

    /// The rarest first; a tile two share is saved with the last of them; and
    /// what an event painted there shows is never saved.
    #[test]
    fn the_cheapest_cells_come_first_and_a_shared_tile_goes_with_the_last() {
        let cells = [
            cell(0, &[10001], &[1, 2, 3, 4]),
            cell(1, &[10001], &[1, 2, 3, 4]),
            cell(2, &[10002], &[5, 6, 7]),
            cell(3, &[10003], &[7, 8, 9]),
            cell(4, &[], &[9, 10]),
        ];
        let said = |goal| -> Vec<(i32, usize, usize)> {
            let all = redraws(&cells, goal);
            let each = all.iter().map(|r| (r.ids[0], r.cells.len(), r.fewer));
            each.collect()
        };
        // 10002 saves 5 and 6 on one cell; then 10003, 7 and 8: 9 stays.
        assert_eq!(said(2), [(10002, 1, 2)]);
        assert_eq!(said(100), [(10002, 1, 2), (10003, 1, 2), (10001, 2, 4)]);
        assert!(said(0).is_empty());
    }

    #[test]
    fn a_cell_with_nothing_above_is_not_one_of_them() {
        let tilemap = vec![vec![0, 0, 0x4001, 0, 2, 2], vec![0, 0, 0, 0, 2, 2]];
        let painted = BTreeSet::from([(2, 0)]);
        let found = cells((3, 1), &tilemap, |t| t == 0, |at| vec![at as i32], &painted);
        assert_eq!(found, [cell(1, &[1], &[1]), cell(2, &[], &[2])]);
    }
}
