//! The maps where a bush does not make anyone transparent.
//!
//! A terrain's `bush_depth` draws the lower part of who stands on it at half
//! its opacity. The console mixes objects by palette, all the ones in 4 to 7
//! at once, so it only does it on a map whose characters fit in 0 to 3: see
//! `bush_oam` in terrain_steps.s in the runtime. Any other map with a bush
//! says so.

use crate::maps::MapInfo;
use rm2k_rules::passability::ALL;
use std::collections::BTreeSet;
use wally::sprites::split::MIXED_FIRST;

/// The warning of a map with a bush somebody can stand in whose characters
/// take a sprite palette the colour math reaches; `None` for any other.
/// `bushes` are the terrains with a `bush_depth`.
pub fn not_drawn(m: &MapInfo, bushes: &BTreeSet<i32>) -> Option<String> {
    let taken = m.sprite.palettes.len();
    if taken <= MIXED_FIRST {
        return None;
    }
    let cells = in_a_bush(&m.cells, &m.block_pass, &m.block_terrain, bushes);
    (cells > 0).then(|| {
        format!(
            "  map {}: WARNING, its bush tiles ({cells} cells) do not make characters transparent: \
             its characters take {taken} sprite palettes, and the colour math would mix every one \
             in 4 to 7",
            m.id
        )
    })
}

/// How many cells are a bush one can step on or off by some side, by the
/// blocks the console reads.
fn in_a_bush(cells: &[u8], pass: &[u8], terrain: &[u8], bushes: &BTreeSet<i32>) -> usize {
    let blocks = cells
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]));
    blocks
        .map(usize::from)
        .filter(|&b| pass[b] & ALL != 0 && bushes.contains(&i32::from(terrain[b])))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a bush's cells, and of them only the ones somebody can be on.
    #[test]
    fn a_bush_counts_where_somebody_can_stand() {
        let bushes = BTreeSet::from([5]);
        // Block 0 is grass, 1 a bush, 2 a bush closed on every side.
        let (pass, terrain) = ([ALL, ALL, 0], [1, 5, 5]);
        let cells: Vec<u8> = [0u16, 1, 2, 1]
            .iter()
            .flat_map(|b| b.to_le_bytes())
            .collect();
        assert_eq!(in_a_bush(&cells, &pass, &terrain, &bushes), 2);
        assert_eq!(in_a_bush(&cells, &pass, &terrain, &BTreeSet::new()), 0);
    }
}
