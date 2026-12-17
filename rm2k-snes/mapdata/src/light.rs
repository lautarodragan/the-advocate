//! The tables the console reads a colour's gray from: [`tables`].
//!
//! A tint's saturation needs each colour's luminance, `(r * LUMA_R + g *
//! LUMA_G + b * LUMA_B) >> 16`, and in the ROM that is three 24-bit products
//! for every colour of the map on every step of a fade. Here it is two
//! lookups and a sum: a fifteen-bit colour's two bytes, each in its table,
//! add up to a word whose high byte is **`31 - luminance`**, which is the
//! form the saturation wants it in —see `tint_colors_saturated` in
//! runtime/tint_saturated.s—.
//!
//! **It is exact, and that is not for free.** Rounding each byte's share to
//! eight fractional bits misses the luminance on a few hundred of the 32768
//! colours, whose sum falls just beside a whole number. So the entries are
//! not rounded but solved for: each colour asks its two entries to add up
//! to between its luminance and the next one, and 384 entries that meet all
//! 32768 demands are the longest paths of a graph —a system of difference
//! constraints—, which is what [`tables`] walks. The tests check every
//! colour.

use crate::engine::{LUMA_B, LUMA_G, LUMA_R};

/// What one unit of luminance is worth in the tables: the high byte.
const UNIT: i32 = 256;

/// The luminance of a fifteen-bit colour, five bits: `saturation_tone`'s.
fn luminance(color: usize) -> i32 {
    let channel = |shift: usize| (color >> shift & 31) as u32;
    ((channel(0) * LUMA_R + channel(5) * LUMA_G + channel(10) * LUMA_B) >> 16) as i32
}

/// The two tables, for a colour's low byte and for its high one, whose bit
/// 15 is off.
pub fn tables() -> (Vec<u16>, Vec<u16>) {
    // `low[i] - high[j]` has to be from `floor(i, j)` to `floor(i, j) + 255`:
    // `high` is kept negated, so that both are differences.
    let floor = |i: usize, j: usize| luminance(j << 8 | i) * UNIT;
    let mut low = vec![0; 256];
    let mut high = vec![i32::MIN / 2; 128];
    high[0] = 0;
    loop {
        for (i, entry) in low.iter_mut().enumerate() {
            *entry = (0..128).map(|j| floor(i, j) + high[j]).max().unwrap();
        }
        let mut moved = false;
        for (j, entry) in high.iter_mut().enumerate() {
            let at_least = (0..256)
                .map(|i| low[i] - floor(i, j) - (UNIT - 1))
                .max()
                .unwrap();
            if at_least > *entry {
                *entry = at_least;
                moved = true;
            }
        }
        // The weights are constants: either this ends for them or it never
        // does, and `high[0]` rising says it never would.
        assert!(high[0] == 0, "no pair of tables gives this luminance");
        if !moved {
            break;
        }
    }
    // And mirrored, for the high byte to be `31 - luminance`, with every
    // entry positive so the sum never carries.
    let top = *low.iter().max().unwrap();
    let rest = 32 * UNIT - 1 - top;
    (
        low.iter().map(|v| (top - v) as u16).collect(),
        high.iter().map(|v| (rest + v) as u16).collect(),
    )
}

/// The tables as the macro `LIGHT_TABLES`, which the runtime invokes where
/// it wants them: `light_low` and `light_high`.
pub fn emit() -> String {
    let (low, high) = tables();
    let mut out = String::from(".macro LIGHT_TABLES\n");
    for (name, table) in [("light_low", low), ("light_high", high)] {
        out.push_str(&format!("{name}:\n"));
        for row in table.chunks(16) {
            let words: Vec<String> = row.iter().map(u16::to_string).collect();
            out.push_str(&format!("    .word {}\n", words.join(", ")));
        }
    }
    out.push_str(".endmacro\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_gets_its_luminance() {
        let (low, high) = tables();
        assert_eq!((low.len(), high.len()), (256, 128));
        for color in 0..0x8000 {
            let sum = u32::from(low[color & 255]) + u32::from(high[color >> 8]);
            assert_eq!(
                (sum >> 8) as i32,
                31 - luminance(color),
                "colour {color:04X}"
            );
        }
    }

    #[test]
    fn the_macro_has_both_tables() {
        let text = emit();
        assert!(
            text.starts_with(".macro LIGHT_TABLES\nlight_low:\n"),
            "{text}"
        );
        assert_eq!(text.matches(".word").count(), 16 + 8);
    }
}
