//! The maps where the hero stands in a bush the console cannot mix by palette.
//!
//! A terrain's `bush_depth` draws the lower part of who stands on it at half
//! its opacity. The console mixes objects by palette, all the ones in 4 to 7
//! at once, so that only does it on a map whose characters fit in 0 to 3: see
//! `bush_oam` in terrain_steps.s in the runtime. On any other it is done by
//! the place on the screen, if nothing else has the colour math —[`by_place`],
//! bush_window.s—; and where that cannot be either, the map says so
//! —[`not_drawn`]—.

use crate::maps::MapInfo;
use rm2k_rules::passability::ALL;
use std::collections::BTreeSet;
use wally::sprites::split::MIXED_FIRST;

/// Whether the map has a bush somebody can stand in and characters in a
/// sprite palette the colour math reaches. `bushes` are the terrains with a
/// `bush_depth`.
fn past_the_palettes(m: &MapInfo, bushes: &BTreeSet<i32>) -> bool {
    m.sprite.palettes.len() > MIXED_FIRST
        && in_a_bush(&m.cells, &m.block_pass, &m.block_terrain, bushes) > 0
}

/// Who has the colour math of the map for good, which the hero's feet would
/// need to be mixed by their place on the screen.
fn against_the_window(m: &MapInfo) -> Option<&'static str> {
    if m.shade.is_some() {
        Some("its shades have the colour math")
    } else if m.sprite.mixed {
        Some("its translucent events have the colour math")
    } else {
        None
    }
}

/// Whether the map's bush is drawn by place: `bush_window_maps`.
pub fn by_place(m: &MapInfo, bushes: &BTreeSet<i32>) -> bool {
    past_the_palettes(m, bushes) && against_the_window(m).is_none()
}

/// The warning of a map whose bush makes nobody transparent, or not while
/// its veil is up; `None` for any other.
pub fn not_drawn(m: &MapInfo, bushes: &BTreeSet<i32>) -> Option<String> {
    let why = against_the_window(m);
    let veil = m.veil.is_some().then_some("its veil has the colour math");
    let when = if why.is_none() {
        " while its veil is up"
    } else {
        ""
    };
    let why = why.or(veil)?;
    past_the_palettes(m, bushes).then(|| {
        format!(
            "  map {}: WARNING, its bush tiles do not make characters transparent{when}: its \
             characters take {} sprite palettes, and the colour math would mix every one in 4 \
             to 7; nor by the place on the screen, since {why}",
            m.id,
            m.sprite.palettes.len()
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
