//! The background palette of a picture that goes as a band of BG2: which
//! one a converted map leaves it, if any. Wally asks it to know whether the
//! map's pictures go in —see `bands_coloured` in [`crate::map`]—, and the
//! converter to write the band's cells: one answer for both.

use crate::answer;
use crate::background::mode1::FIRST_MAP_PALETTE;
use crate::background::Converted;

/// What a band's palette depends on, of the map's background: see
/// [`band_palette`].
#[derive(Clone, Copy, Debug)]
pub struct BandColors {
    /// The background's colours in CGRAM, and how many it had room for: at
    /// 4 bits, fifteen for each palette it took.
    pub used: i64,
    pub budget: i64,
    /// The first of the layer above's palettes.
    pub above_first: i64,
    /// Whether BG3 has the map's shades, and so the map is in mode 1: BG3's
    /// 2-bit palettes are CGRAM's first 32 colours, the 4-bit palettes 0 and
    /// 1, and the ground's own go after them, whole.
    pub shades: bool,
}

impl BandColors {
    /// Of a map just converted.
    pub fn of(done: &Converted) -> BandColors {
        BandColors {
            used: done.background.used as i64,
            budget: done.background.budget as i64,
            above_first: done.above.first as i64,
            shades: done.shade.is_some(),
        }
    }

    /// Of a map as the stage answered it.
    pub fn answered(layers: &answer::Layers) -> BandColors {
        BandColors {
            used: layers.background.used as i64,
            budget: layers.background.budget as i64,
            above_first: layers.above.first as i64,
            shades: layers.shade.is_some(),
        }
    }

    /// Where the window's colours end on a map in mode 3, whose 8-bit
    /// ground takes every entry from there to the layer above's.
    fn window_end(&self) -> i64 {
        self.above_first * 16 - self.budget
    }

    /// The first palette past the map's: at 8 bits, past its colours
    /// counted from the window's end; at 4, past its palettes, whatever
    /// colours are in them. Counting colours there took a palette of the
    /// map's, because they repeat colours of one another —Vampires Dawn's
    /// ice forest, map 399, puts 47 colours in five palettes, and its title
    /// drew the trees' trunks red (2026-12-09)—, and left out free ones,
    /// because the ground does not start at the window's end.
    pub fn top(&self) -> i64 {
        if self.shades {
            FIRST_MAP_PALETTE as i64 + self.budget / 15
        } else {
            (self.window_end() + self.used + 15).div_euclid(16)
        }
    }
}

/// **A band's background palette**: the first past the map's
/// —[`BandColors::top`]—, if the layer above's leave it, or else 0, the
/// window's, if the window leaves it all fifteen colours: `CGRAM_BASE` at
/// 16. Never 0 on a map with shades, whose BG3 takes it. `None` if there is
/// none.
pub fn band_palette(colors: &BandColors) -> Option<i64> {
    let free = colors.top();
    if free < colors.above_first {
        Some(free)
    } else if !colors.shades && colors.window_end() == 16 {
        Some(0)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A band's palette on a map with shades is past every palette its
    /// ground took, however few colours are in them: Vampires Dawn's ice
    /// forest, map 399, with 47 colours in palettes 2 to 6 and the layer
    /// above from 7, has none to give; with one palette less it gets 6, and
    /// with one alone, 3. And never the window's, 0, which an 8-bit ground
    /// falls back on.
    #[test]
    fn a_band_s_palette_is_past_the_palettes_the_ground_took() {
        let ice = BandColors {
            used: 47,
            budget: 5 * 15,
            above_first: 7,
            shades: true,
        };
        assert_eq!(band_palette(&ice), None);
        let palettes = |n: i64| BandColors {
            used: 3,
            budget: n * 15,
            ..ice
        };
        assert_eq!(band_palette(&palettes(4)), Some(6));
        assert_eq!(band_palette(&palettes(1)), Some(3));
        let full = BandColors {
            used: 90,
            budget: 96,
            above_first: 7,
            shades: false,
        };
        assert_eq!(band_palette(&full), Some(0));
        assert_eq!(band_palette(&BandColors { used: 40, ..full }), Some(4));
        // A window past palette 0 leaves no fallback.
        let narrow = BandColors {
            used: 99,
            budget: 99,
            ..full
        };
        assert_eq!(band_palette(&narrow), None);
    }
}
