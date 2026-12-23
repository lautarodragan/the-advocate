//! A big picture's tilemap as VRAM holds it: two 32x32 screens, side by side
//! with the picture's edges mirrored on the second when it is as tall as the
//! screen, one under the other when it is taller.

use rm2k_snes_mapdata::emit::big_tilemap;

const SCREEN: usize = 32;
const HFLIP: u16 = 0x4000;

/// A picture of `rows` rows whose cell (r, c) is tile `1 + r * 32 + c`.
fn cells(rows: usize) -> Vec<u16> {
    (0..rows * SCREEN).map(|k| 1 + k as u16).collect()
}

#[test]
fn as_tall_as_the_screen_it_is_two_screens_side_by_side() {
    let (map, size) = big_tilemap(28, &cells(28), true).unwrap();
    assert_eq!(size, 1, "64x32");
    assert_eq!(map.len(), 2 * SCREEN * SCREEN);
    let right = SCREEN * SCREEN;
    for r in 0..28 {
        let row = r * SCREEN;
        assert_eq!(
            map[row + 5],
            1 + (row + 5) as u16,
            "the left screen is the picture"
        );
        // What a wave brings in on the right: column 31, then 30, mirrored.
        assert_eq!(map[right + row], (1 + (row + 31) as u16) ^ HFLIP);
        assert_eq!(map[right + row + 1], (1 + (row + 30) as u16) ^ HFLIP);
        // And on the left, from the right screen's end: column 0, then 1.
        assert_eq!(map[right + row + 31], (1 + row as u16) ^ HFLIP);
        assert_eq!(map[right + row + 30], (1 + (row + 1) as u16) ^ HFLIP);
        assert_eq!(
            map[right + row + 10],
            0,
            "the middle of the right screen is empty"
        );
    }
    assert!(map[28 * SCREEN..SCREEN * SCREEN].iter().all(|&e| e == 0));
}

#[test]
fn one_that_does_not_go_past_the_sides_has_nothing_beyond_them() {
    let (map, _) = big_tilemap(28, &cells(28), false).unwrap();
    assert!(map[SCREEN * SCREEN..].iter().all(|&e| e == 0));
}

#[test]
fn a_blank_cell_stays_blank_when_mirrored() {
    let mut picture = cells(28);
    picture[31] = 0;
    let (map, _) = big_tilemap(28, &picture, true).unwrap();
    assert_eq!(map[SCREEN * SCREEN], 0, "blank is tile 0, flipped or not");
}

#[test]
fn taller_than_the_screen_it_is_two_screens_one_under_the_other() {
    let (map, size) = big_tilemap(35, &cells(35), true).unwrap();
    assert_eq!(size, 2, "32x64");
    assert_eq!(&map[..35 * SCREEN], &cells(35)[..]);
    assert!(map[35 * SCREEN..].iter().all(|&e| e == 0));
}

#[test]
fn more_than_two_screens_is_an_error() {
    assert!(big_tilemap(65, &cells(65), false).is_err());
    assert!(big_tilemap(28, &cells(27), false).is_err());
}

/// A mode 7 texture as the cartridge carries it: the rows of its map padded
/// to the plane's 128, and its tiles as they came.
#[test]
fn a_texture_s_rows_are_the_plane_s() {
    use rm2k_snes_mapdata::emit::big_mode7;
    use rm2k_snes_mapdata::request::Mode7Texture;
    let t = Mode7Texture {
        tiles: vec![0; 3 * 64],
        map: (0..2 * SCREEN).map(|k| (k % 3) as u8).collect(),
        center: [128, 112],
    };
    let (tiles, rows) = big_mode7(2, &t).unwrap();
    assert_eq!(tiles.len(), 3 * 64);
    assert_eq!(rows.len(), 2 * 128);
    assert_eq!(&rows[..SCREEN], &t.map[..SCREEN]);
    assert!(
        rows[SCREEN..128].iter().all(|&b| b == 0),
        "past the layer, the blank tile"
    );
    assert_eq!(&rows[128..128 + SCREEN], &t.map[SCREEN..]);
    // A map that is not the layer's, or more tiles than the plane names.
    assert!(big_mode7(3, &t).is_err());
    let many = Mode7Texture {
        tiles: vec![0; 257 * 64],
        ..t
    };
    assert!(big_mode7(2, &many).is_err());
}

/// The same picture as two layers, zoomed on one map and still on the
/// others, is carried once: both entries point at the first one's tiles,
/// tilemap and colours. Another picture, or the same with other colours,
/// has its own.
#[test]
fn a_layer_with_the_same_tiles_tilemap_and_colours_shares_them() {
    use rm2k_snes_mapdata::emit::big_shared;
    use rm2k_snes_mapdata::request::{BigLayer, Mode7Texture};
    let layer = |tile: u8, colour: u8, texture: bool| BigLayer {
        top: 0,
        center: [160, 120],
        half: [160, 120],
        wider: false,
        rows: 1,
        tiles: vec![tile; 32],
        tilemap: vec![0; SCREEN],
        palettes: vec![vec![[colour, 0, 0]]],
        mode7: texture.then(|| Mode7Texture {
            tiles: vec![0; 64],
            map: vec![0; SCREEN],
            center: [128, 112],
        }),
        keeps_objects: false,
        over_panorama: false,
        hole: None,
        pieces: None,
    };
    let bigs = [
        layer(1, 0, true),
        layer(2, 0, false),
        layer(1, 0, false),
        layer(1, 9, false),
        layer(2, 0, false),
    ];
    assert_eq!(big_shared(&bigs), [0, 1, 0, 3, 1]);
}

/// What the console scrolls a big picture sideways by: its left edge on the
/// console's screen where it was drawn, and half its width in RM2k's
/// pixels; nothing for a layer whose second screen is not empty, or that
/// mode 7 places.
#[test]
fn a_layer_slides_from_its_left_edge_unless_it_cannot() {
    use rm2k_snes_mapdata::emit::{big_slide, BIG_STILL};
    use rm2k_snes_mapdata::request::{BigLayer, Mode7Texture};
    // Vampires Dawn's Alaine, 119x164, drawn at (160, 80).
    let alaine = || BigLayer {
        top: 0,
        center: [160, 80],
        half: [59, 82],
        wider: false,
        rows: 28,
        tiles: vec![0; 32],
        tilemap: vec![0; 28 * SCREEN],
        palettes: vec![],
        mode7: None,
        keeps_objects: false,
        over_panorama: false,
        hole: None,
        pieces: None,
    };
    assert_eq!(
        big_slide(&alaine()),
        (80, 59),
        "101 of RM2k's pixels, 80 of ours"
    );
    // Drawn at x 20, its left edge falls off the screen: -39 of RM2k, -32 rounded down.
    let left = BigLayer {
        center: [20, 80],
        ..alaine()
    };
    assert_eq!(big_slide(&left), (-32i16 as u16, 59));
    // One that keeps the small pictures slides all the same: they do not
    // go with it, as in RM2k.
    let keeping = BigLayer {
        keeps_objects: true,
        ..alaine()
    };
    assert_eq!(big_slide(&keeping), (80, 59));
    for still in [
        BigLayer {
            rows: 35,
            ..alaine()
        },
        BigLayer {
            wider: true,
            ..alaine()
        },
        BigLayer {
            keeps_objects: true,
            over_panorama: true,
            ..alaine()
        },
        BigLayer {
            mode7: Some(Mode7Texture {
                tiles: vec![0; 64],
                map: vec![0; SCREEN],
                center: [128, 112],
            }),
            ..alaine()
        },
    ] {
        assert_eq!(big_slide(&still).1, BIG_STILL);
    }
}

/// A hole in the black as the console's HDMA reads it: a count of seven bits
/// and the window's two edges per stretch of lines alike, and a zero.
#[test]
fn a_hole_is_a_table_of_stretches() {
    use rm2k_snes_mapdata::emit::hole_table;
    let mut lines = vec![[255, 0]; 130];
    lines.extend([[10, 20], [9, 21], [9, 21]]);
    lines.push([255, 0]);
    assert_eq!(
        hole_table(&lines),
        [127, 255, 0, 3, 255, 0, 1, 10, 20, 2, 9, 21, 1, 255, 0, 0]
    );
}
