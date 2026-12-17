//! A font colour whose rows are not one exact colour: the text screens
//! paint a glyph's row with one index, so a row one 15-bit step apart takes
//! its most common colour, and one with a real difference stops the build.

use rm2k_snes_screens::game::Skin;
use rm2k_snes_screens::{items, Game};
use std::path::PathBuf;

/// The small game's System with one row of text colour `color`'s 16x16
/// block painted with `row`, its sixteen pixels.
fn skin_with(color: usize, y: usize, row: &[[u8; 3]; 16]) -> Skin {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/game");
    let game = Game::from_dump(&here.join("dump"), &here.join("pictures")).unwrap();
    let mut skin = game.skin().unwrap();
    let width = skin.picture.width;
    for (x, &[r, g, b]) in row.iter().enumerate() {
        let at = ((48 + color / 10 * 16 + y) * width + color % 10 * 16 + x) * 4;
        skin.picture.rgba[at..at + 4].copy_from_slice(&[r, g, b, 255]);
    }
    skin
}

/// The glyph's first row in the block: `TEXT_OFFSET` in rm2k-snes-text.
const GLYPH_TOP: usize = 4;

#[test]
fn a_row_one_step_apart_takes_its_most_common_colour() {
    // Alter Aila's System01, as it is in the game: row 10 of colour 0 and
    // row 12 of colour 8, which its colour 11 repeats.
    const A: [u8; 3] = [159, 159, 158];
    const B: [u8; 3] = [160, 158, 160];
    const C: [u8; 3] = [158, 160, 160];
    let row = [A, B, A, A, B, C, A, C, B, B, A, C, A, A, C, A];
    let (rows, _) = items::ink_colors(&skin_with(0, 10, &row), 0).unwrap();
    // The glyph's eight columns are the block's 2 to 9: A three times,
    // B three and C two, and A is the leftmost.
    assert_eq!(rows[10 - GLYPH_TOP], [19, 19, 19]);

    const D: [u8; 3] = [91, 91, 91];
    const E: [u8; 3] = [88, 87, 88];
    let row = [D, E, D, E, E, E, E, D, D, D, E, E, D, E, E, D];
    for color in [8, 11] {
        let (rows, _) = items::ink_colors(&skin_with(color, 12, &row), color as i32).unwrap();
        // Four and four: the leftmost.
        assert_eq!(rows[12 - GLYPH_TOP], [11, 11, 11]);
    }

    // And the most common wins over the leftmost.
    let mut row = [E; 16];
    row[2] = D;
    let (rows, _) = items::ink_colors(&skin_with(8, 12, &row), 8).unwrap();
    assert_eq!(rows[12 - GLYPH_TOP], [11, 10, 11]);
}

#[test]
fn a_row_with_a_real_difference_stops_the_build() {
    let stops = |row: [[u8; 3]; 16], distinct: usize| {
        let why = items::ink_colors(&skin_with(0, 10, &row), 0)
            .unwrap_err()
            .to_string();
        assert!(
            why.contains(&format!(
                "row 6 of System colour 0 has {distinct} distinct colours"
            )),
            "{why}"
        );
    };
    // Two steps in one channel.
    let mut row = [[160, 160, 160]; 16];
    row[5] = [160, 176, 160];
    stops(row, 2);
    // A gradient along the row: each colour one step from the next, and
    // the ends seven apart.
    stops(std::array::from_fn(|x| [(x * 8) as u8, 160, 160]), 8);
}
