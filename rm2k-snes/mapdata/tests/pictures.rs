//! The pictures' tables, which the console walks with nothing but offsets:
//! a map without pictures is a zero, and a map's block is its base, its
//! count and an entry per picture that says where its objects and its
//! colours are.

use rm2k_snes_mapdata::emit::{
    picture_tables, PICTURE_BAND, PICTURE_BEHIND, PICTURE_ENTRY, PICTURE_MASK, PICTURE_SHADOW,
    PICTURE_TURN,
};
use rm2k_snes_mapdata::request::{self, MapPictures, Maps, PictureImage};
use std::path::Path;

fn maps() -> Maps {
    request::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json")).unwrap()
}

fn word(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

#[test]
fn a_map_carries_its_pictures_and_the_others_a_zero() {
    let mut maps = maps().maps;
    assert!(maps.len() >= 2);
    maps[1].pictures = Some(MapPictures {
        base: 192,
        images: vec![
            PictureImage {
                half: [93, 15],
                objects: vec![[0, 0, 0], [32, 0, 4]],
                palette: vec![[31, 0, 0], [0, 31, 0]],
                palette_index: 0,
                behind_map: false,
                mask: false,
                band: None,
                lent: false,
                number: 3,
                shadow: None,
                turn: None,
            },
            PictureImage {
                half: [-1, 4],
                objects: vec![[0, 32, 0x8000 | 70]],
                palette: vec![[1, 2, 3]],
                palette_index: 1,
                behind_map: true,
                mask: false,
                band: None,
                lent: false,
                number: 2,
                shadow: None,
                turn: None,
            },
            // A third that shares the first one's palette.
            PictureImage {
                half: [4, 4],
                objects: vec![[0, 0, 0x8000 | 71]],
                palette: vec![[31, 0, 0], [0, 31, 0]],
                palette_index: 0,
                behind_map: false,
                mask: true,
                band: None,
                lent: false,
                number: 1,
                shadow: None,
                turn: None,
            },
        ],
        lent: None,
    });
    let (starts, data, lent, _) = picture_tables(&maps).unwrap();
    assert!(lent.is_empty(), "nothing borrows the cache's slots");
    assert_eq!(starts.len(), 2 * maps.len());
    assert_eq!(word(&starts, 0), 0, "the first map carries none");
    let start = word(&starts, 2) as usize;
    assert_ne!(start, 0);
    assert_eq!(word(&data, start), 192, "the base");
    assert_eq!(data[start + 2], 3, "how many");
    let first = start + 3;
    let second = first + PICTURE_ENTRY;
    let third = second + PICTURE_ENTRY;
    assert_eq!((word(&data, first), word(&data, first + 2)), (93, 15));
    assert_eq!(
        (data[first + 4], data[first + 5]),
        (2, 0),
        "two objects, palette 0 from the top"
    );
    assert_eq!(word(&data, second) as i16, -1, "a half is signed");
    assert_eq!(
        (data[second + 4], data[second + 5]),
        (1, 1 | PICTURE_BEHIND),
        "one object, palette 1 from the top, and behind the map's layer above"
    );
    assert_eq!(data[third + 5], PICTURE_MASK, "behind the map itself");
    assert_eq!(word(&data, first + 10), 192, "the base, again in the entry");
    assert_eq!(
        (data[first + 14], data[second + 14], data[third + 14]),
        (3, 2, 1),
        "each one's number, which a big picture up of a higher one covers"
    );
    // Its objects —dx, dy and the tile word—, and its colours: black first,
    // then its own, sixteen.
    let objects = word(&data, first + 6) as usize;
    assert_eq!(&data[objects..objects + 8], &[0, 0, 0, 0, 32, 0, 4, 0]);
    let small = word(&data, second + 6) as usize;
    assert_eq!(
        word(&data, small + 2),
        0x8000 | 70,
        "an 8x8 object says so in bit 15"
    );
    let colors = word(&data, first + 8) as usize;
    assert_eq!(word(&data, colors), 0);
    assert_eq!(word(&data, colors + 2), 31, "red, in the low five bits");
    assert_eq!(word(&data, second + 8) as usize, colors + 32 + 4);
    assert_eq!(
        word(&data, third + 8) as usize,
        colors,
        "a shared palette's colours are there once"
    );
}

/// A shadow's entry: no objects, PICTURE_SHADOW for its palette, its rows'
/// spans where the objects would be and how many rows in byte 12. The
/// runtime's shadow.s reads it so.
#[test]
fn a_shadow_s_entry_points_at_its_spans() {
    let mut maps = maps().maps;
    maps[0].pictures = Some(MapPictures {
        base: 128,
        images: vec![PictureImage {
            half: [70, 64],
            objects: vec![],
            palette: vec![],
            palette_index: 0,
            behind_map: false,
            mask: false,
            band: None,
            lent: false,
            number: 17,
            shadow: Some(vec![[3, 9], [255, 0], [0, 139]]),
            turn: None,
        }],
        lent: None,
    });
    let (starts, data, _, _) = picture_tables(&maps).unwrap();
    let entry = word(&starts, 0) as usize + 3;
    assert_eq!((data[entry + 4], data[entry + 5]), (0, PICTURE_SHADOW));
    assert_eq!((word(&data, entry), word(&data, entry + 2)), (70, 64));
    assert_eq!(
        (data[entry + 12], data[entry + 14]),
        (3, 17),
        "its rows and its number"
    );
    let spans = word(&data, entry + 6) as usize;
    assert_eq!(&data[spans..spans + 6], &[3, 9, 255, 0, 0, 139]);
}

/// A shadow has no colours, and its palette is no palette: the picture after
/// it, in the first one from the top, has its own.
#[test]
fn a_picture_beside_a_shadow_has_its_colours() {
    let mut maps = maps().maps;
    let image = |palette: Vec<[u8; 3]>, shadow| PictureImage {
        half: [4, 4],
        objects: match shadow {
            None => vec![[0, 0, 0x8000]],
            Some(_) => vec![],
        },
        palette,
        palette_index: 0,
        behind_map: false,
        mask: false,
        band: None,
        lent: false,
        number: 1,
        shadow,
        turn: None,
    };
    maps[0].pictures = Some(MapPictures {
        base: 128,
        images: vec![
            image(vec![], Some(vec![[3, 9]])),
            image(vec![[31, 0, 0]], None),
        ],
        lent: None,
    });
    let (starts, data, _, _) = picture_tables(&maps).unwrap();
    let entry = word(&starts, 0) as usize + 3 + PICTURE_ENTRY;
    let colors = word(&data, entry + 8) as usize;
    assert_eq!(word(&data, colors + 2), 31, "red");
}

#[test]
fn a_band_that_borrows_the_cache_s_slots_says_how_many_and_whose_tiles() {
    let mut maps = maps().maps;
    let cell = |c: u8| vec![c; 64];
    maps[1].pictures = Some(MapPictures {
        base: 0,
        images: vec![PictureImage {
            half: [128, 20],
            objects: vec![[3, 12, 0x2000 | 300]],
            palette: vec![[31, 0, 0]],
            palette_index: 2,
            behind_map: false,
            mask: false,
            band: Some([12, 2]),
            lent: false,
            number: 0,
            shadow: None,
            turn: None,
        }],
        lent: Some(request::Lent {
            slots: 2,
            cells: vec![(0, cell(1)), (17, cell(2))],
        }),
    });
    let (starts, data, lent, _) = picture_tables(&maps).unwrap();
    let entry = word(&starts, 2) as usize + 3;
    assert_eq!(data[entry + 5], 2 | PICTURE_BAND);
    assert_eq!(
        &data[entry + 12..entry + 16],
        &[12, 2, 2, 0],
        "rows, then two slots of blob 0"
    );
    assert_eq!(lent.len(), 1);
    // Per slot a pose with every tile: its mask, then sixteen tiles of 32.
    let pose = 2 + 16 * 32;
    assert_eq!(lent[0].len(), 2 * pose);
    assert_eq!(&lent[0][0..2], &[0xFF, 0xFF]);
    assert_eq!(&lent[0][pose..pose + 2], &[0xFF, 0xFF]);
    // Colour 1 in every pixel: bitplane 0 all set, the rest clear.
    assert_eq!(&lent[0][2..4], &[0xFF, 0x00]);
    // Tile 17 is the second slot's second, colour 2: bitplane 1 set.
    let t17 = pose + 2 + 32;
    assert_eq!(&lent[0][t17..t17 + 2], &[0x00, 0xFF]);
}

/// The same picture on two maps —a game's message frame, shown on every
/// one— has its objects and its colours in the table once: the second
/// map's entry points where the first one's does, and the table grows by
/// that map's header and entry alone.
#[test]
fn the_same_picture_on_two_maps_is_in_the_table_once() {
    let mut maps = maps().maps;
    assert!(maps.len() >= 2);
    let frame = || MapPictures {
        base: 64,
        images: vec![PictureImage {
            half: [160, 40],
            objects: vec![[0, 0, 0], [32, 0, 4], [64, 0, 8]],
            palette: vec![[31, 31, 31], [0, 0, 12]],
            palette_index: 0,
            behind_map: false,
            mask: false,
            band: None,
            lent: false,
            number: 45,
            shadow: None,
            turn: None,
        }],
        lent: None,
    };
    maps[0].pictures = Some(frame());
    maps[1].pictures = Some(frame());
    let (starts, data, _, _) = picture_tables(&maps).unwrap();
    let (first, second) = (word(&starts, 0) as usize + 3, word(&starts, 2) as usize + 3);
    assert_ne!(first, second, "each map has its own entry");
    assert_eq!(
        word(&data, second + 6),
        word(&data, first + 6),
        "the objects are the first map's"
    );
    assert_eq!(
        word(&data, second + 8),
        word(&data, first + 8),
        "and so are the colours"
    );
    assert_eq!(
        data.len(),
        second + PICTURE_ENTRY,
        "nothing written after the second map's entry"
    );
}

/// A picture that takes turns in its tiles says so in its entry's last byte,
/// with which it is in the two after the base; its tiles go to its own place
/// past the pictures' first; its colours are its own though another has the
/// same palette with others; and a drawing two of them show is one.
#[test]
fn a_picture_that_takes_turns_has_its_tiles_apart() {
    let mut maps = maps().maps;
    let image = |at: usize, shade: u8, color: [u8; 3]| PictureImage {
        half: [4, 4],
        objects: vec![[0, 0, 0x8000 | at as i64]],
        palette: vec![color],
        palette_index: 0,
        behind_map: false,
        mask: false,
        band: None,
        lent: false,
        number: 1,
        shadow: None,
        turn: Some(request::Turn {
            at,
            tiles: 1,
            cells: vec![(0, vec![shade; 64])],
        }),
    };
    maps[1].pictures = Some(MapPictures {
        base: 64,
        images: vec![
            image(0, 1, [31, 0, 0]),
            image(0, 2, [0, 31, 0]),
            image(16, 1, [31, 0, 0]),
        ],
        lent: None,
    });
    let (starts, data, _, turns) = picture_tables(&maps).unwrap();
    let first = word(&starts, 2) as usize + 3;
    let entry = |k: usize| &data[first + k * PICTURE_ENTRY..][..PICTURE_ENTRY];
    for k in 0..3 {
        assert_eq!(entry(k)[15], PICTURE_TURN);
        assert_eq!(word(entry(k), 12) as usize, k);
        assert_eq!(entry(k)[5], 0, "the same palette");
    }
    let colors = |k: usize| word(entry(k), 8);
    assert_ne!(colors(0), colors(1));
    assert_eq!(turns.blobs.len(), 2);
    let (vram, blobs): (Vec<u16>, Vec<usize>) = turns.entries.iter().copied().unzip();
    assert_eq!(blobs, [0, 1, 0]);
    assert_eq!((vram[1], vram[2]), (vram[0], vram[0] + 256));
}
