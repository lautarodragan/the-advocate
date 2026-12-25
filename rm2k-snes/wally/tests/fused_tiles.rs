//! Wally's `map` stage with a background that has more distinct tiles than any
//! layout holds: the last resort fuses the cells most alike, says so, and
//! leaves untouched a map that already fits.
//!
//! A small game is generated inside each test: a map whose 144 ground tiles
//! are drawn with 576 distinct cells that differ a few pixels from each
//! other. None of this needs a game.

mod common;

use rm2k_render::{picture, Picture};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wally-fused-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, width: usize, height: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) {
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            rgba.extend_from_slice(&pixel(x, y));
        }
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    picture::write_png(
        path,
        &Picture {
            width,
            height,
            rgba,
        },
    )
    .unwrap();
}

fn game(dir: &Path) -> (PathBuf, PathBuf) {
    let dump = dir.join("dump");
    std::fs::create_dir_all(dump.join("maps")).unwrap();
    std::fs::create_dir_all(dump.join("db")).unwrap();
    std::fs::write(
        dump.join("ditto.json"),
        json!({"ditto": 2, "view": "resolved"}).to_string(),
    )
    .unwrap();
    std::fs::write(
        dump.join("db/chipsets.json"),
        json!([{"id": 2, "chipset_name": "tiles", "passable_data_lower": vec![15u8; 162],
                "passable_data_upper": vec![15u8; 144]}])
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        dump.join("db/actors.json"),
        json!([{"id": 1, "character_name": "Folk", "character_index": 1}]).to_string(),
    )
    .unwrap();
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    std::fs::write(
        dump.join("maps.json"),
        json!({"maps": [], "start": {"party_map_id": 9, "party_x": 1, "party_y": 1}}).to_string(),
    )
    .unwrap();
    // 144 different ground tiles, one per cell of the map.
    let lower: Vec<usize> = (0..24 * 6).map(|n| 5000 + n % 144).collect();
    std::fs::write(
        dump.join("maps/Map0007.json"),
        json!({"chipset_id": 2, "width": 24, "height": 6, "events": [],
               "lower_layer": lower, "upper_layer": vec![10000; 24 * 6]})
        .to_string(),
    )
    .unwrap();
    let pictures = dir.join("game");
    // The ChipSet's ground tiles are its 16x16 squares from the third column
    // of its right half: 144 of them, four cells each. A cell is two colours
    // in a pattern that is its number's bits, so no two are alike but all are
    // near each other.
    write(&pictures.join("ChipSet/tiles.png"), 480, 256, |x, y| {
        if x < 192 {
            return [0, 0, 0, 255];
        }
        let col = (x - 192) / 16;
        let tile = col / 6 * 96 + y / 16 * 6 + col % 6;
        // The upper layer draws nothing: its tile 0, the 145th, is clear.
        if tile == 144 {
            return [0, 0, 0, 0];
        }
        // The next two are a few dots over whatever is under them, for a map
        // with more cells than the ground tiles draw.
        if tile == 145 || tile == 146 {
            let at = (x % 8, y % 8);
            let dot = at == (tile - 143, 3) || at == (4, 6);
            return if dot {
                [250, 250, 90, 255]
            } else {
                [0, 0, 0, 0]
            };
        }
        let k = tile * 4 + (y / 8 % 2) * 2 + (x / 8) % 2;
        let bit = ((k >> ((x % 4) + (y % 2) * 4)) ^ (k >> 8)) & 1;
        let (a, b) = (k % 3, k % 5);
        let c = if bit == 1 {
            [200, 60 + a as u8 * 40, 60]
        } else {
            [40, 60 + b as u8 * 40, 180]
        };
        [c[0], c[1], c[2], 255]
    });
    write(&pictures.join("CharSet/Folk.png"), 288, 256, |x, y| {
        if (x * 3 + y * 5) % 7 == 0 {
            return [0, 0, 0, 0];
        }
        let k = (x / 6 + y / 4 * 3) % 9;
        [
            (k * 40 % 256) as u8,
            (k * 90 % 256) as u8,
            (k * 150 % 256) as u8,
            255,
        ]
    });
    (dump, pictures)
}

/// The map with these layouts: its notes and how many background tiles it
/// spends.
fn convert(dir: &Path, dump: &Path, pictures: &Path, layouts: Value) -> (Vec<String>, usize) {
    let (notes, answer) = convert_asking(dir, dump, pictures, layouts, &[]);
    (
        notes,
        answer["layers"]["background"]["tiles"].as_u64().unwrap() as usize,
    )
}

/// [`convert`] with `more` in the request, true, or the same layouts for
/// `four_bit_layouts`; answers `map.json` whole,
/// with `layers.json` in `layers`.
fn convert_asking(
    dir: &Path,
    dump: &Path,
    pictures: &Path,
    layouts: Value,
    more: &[&str],
) -> (Vec<String>, Value) {
    let request = dir.join("request.json");
    let mut body = json!({
        "map": 7, "names": [],
        "test_event": false, "leaders": [1], "pages": [],
        "route_graphics": [], "also_walk": [],
        "timer": null, "rain": false, "picture": null,
        "battle_animation": false, "singles": [], "palette_weight": {},
        "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
        "layouts": layouts, "window_colors": 13,
    });
    for key in more {
        body[key] = match *key {
            "four_bit_layouts" => body["layouts"].clone(),
            _ => json!(true),
        };
    }
    std::fs::write(&request, body.to_string()).unwrap();
    let out = dir.join("out");
    let _ = std::fs::remove_dir_all(&out);
    common::map(dump, pictures, &request, &out);
    let read = |name: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(out.join(name)).unwrap()).unwrap()
    };
    let mut answer = read("map.json");
    answer["layers"] = read("layers.json");
    let notes = answer["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap().to_string())
        .collect();
    (notes, answer)
}

#[test]
fn a_background_that_does_not_fit_is_fused_and_one_that_fits_is_not() {
    let dir = scratch("fuse");
    let (dump, pictures) = game(&dir);
    // Room for all of it: nothing is fused, nothing is said.
    let (notes, whole) = convert(&dir, &dump, &pictures, json!([[1000, 1000, 1000]]));
    assert!(
        whole > 100,
        "the toy map was meant to spend many tiles and spends {whole}"
    );
    assert!(notes.iter().all(|n| !n.contains("fused")), "{notes:?}");
    // Room for a hundred, which is what it is over on: it fits, and says it
    // was fused.
    let (notes, fused) = convert(&dir, &dump, &pictures, json!([[100, 1000, 1000]]));
    assert!(fused <= 100, "{fused} tiles in a layout of 100");
    assert!(
        notes
            .iter()
            .any(|n| n.contains("WARNING") && n.contains("fused")),
        "{notes:?}"
    );
    // And with no layout that can hold its sprites, it is not touched: the
    // background is not what it is over on.
    let (notes, same) = convert(&dir, &dump, &pictures, json!([[100, 0, 1000]]));
    assert_eq!(same, whole);
    assert!(notes.iter().all(|n| !n.contains("fused")), "{notes:?}");
}

/// A map that fits no layout is converted again in every way the
/// conversion tries —sharing slots, a cache, fewer still events, fused—,
/// and most of those ask for the same background: each different one is
/// converted once. Vampires Dawn's map 1 asked 102 times for four or five,
/// 18 s each, until 2026-12-04.
#[test]
fn the_same_background_is_converted_once() {
    let dir = scratch("once");
    let (dump, pictures) = game(&dir);
    for layouts in [json!([[100, 0, 1000]]), json!([[100, 1000, 1000]])] {
        convert(&dir, &dump, &pictures, layouts.clone());
        let (asked, converted, distinct) = wally::map::layered_counts();
        assert!(
            asked > distinct,
            "{layouts}: the toy map was meant to ask for its layers again, and asked {asked} times for {distinct}"
        );
        assert_eq!(
            converted, distinct,
            "{layouts}: {asked} asked, {distinct} different, {converted} converted"
        );
    }
}

/// A map that has to fuse its ground to fit stays so, and the log says how
/// far it is from the game's drawing both ways; at 4 bits, in mode 1, half
/// the bytes a tile, only if its project lists it. One that fits whole does
/// not change, listed or not, nor says the numbers.
#[test]
fn a_ground_goes_at_4_bits_where_the_project_asks_instead_of_fused() {
    let dir = scratch("four");
    let (dump, pictures) = game(&dir);
    // Half its tiles are enough, and the fusion's time grows with their
    // square.
    let lower: Vec<usize> = (0..12 * 6).map(|n| 5000 + n).collect();
    std::fs::write(
        dump.join("maps/Map0007.json"),
        json!({"chipset_id": 2, "width": 12, "height": 6, "events": [],
               "lower_layer": lower, "upper_layer": vec![10000; 12 * 6]})
        .to_string(),
    )
    .unwrap();
    let asked = |layouts: Value, more: &[&str]| {
        let (notes, answer) = convert_asking(&dir, &dump, &pictures, layouts, more);
        let ground = &answer["layers"]["background"];
        let (bpp, tiles) = (ground["bpp"].clone(), ground["tiles"].as_u64().unwrap());
        (notes.join("\n"), bpp, tiles)
    };
    let (_, _, whole) = asked(json!([[1000, 1000, 1000]]), &[]);
    let room = json!([[whole / 2 + 1, 1000, 1000]]);
    let (notes, bpp, _) = asked(room.clone(), &["four_bit_layouts"]);
    assert_eq!(bpp, json!(8), "{notes}");
    assert!(notes.contains("were fused"), "{notes}");
    assert!(
        notes.contains("its ground stays at 8 bits, and `[graphics] four_bit_ground`"),
        "{notes}"
    );
    let (notes, bpp, tiles) = asked(room, &["four_bit_layouts", "four_bits_asked"]);
    assert_eq!(bpp, json!(4), "{notes}");
    assert!(tiles <= whole / 2 + 1, "{tiles} units of {whole} tiles");
    assert!(!notes.contains("were fused"), "{notes}");
    assert!(notes.contains("in mode 1, as the project asks"), "{notes}");
    let (notes, bpp, tiles) = asked(
        json!([[1000, 1000, 1000]]),
        &["four_bit_layouts", "four_bits_asked"],
    );
    assert_eq!((bpp, tiles), (json!(8), whole), "{notes}");
    assert!(
        notes.contains("WARNING, the project asks for its ground at 4 bits"),
        "{notes}"
    );
}

/// A ground of more than the 1024 tiles a tilemap entry names converts in no
/// way at all, so it is fused first until it does, and then from the start to
/// what its layout holds, as any other: until 2026-12-25 the map was left
/// out. It still is if that is not what it is over on.
#[test]
fn a_background_past_what_an_entry_names_is_fused_too() {
    let dir = scratch("past");
    let (dump, pictures) = game(&dir);
    // Every ground tile bare, and then under each of the dots.
    let (width, height) = (24, 18);
    let lower: Vec<usize> = (0..width * height).map(|n| 5000 + n % 144).collect();
    let upper: Vec<usize> = (0..width * height).map(|n| 10000 + n / 144).collect();
    std::fs::write(
        dump.join("maps/Map0007.json"),
        json!({"chipset_id": 2, "width": width, "height": height, "events": [],
               "lower_layer": lower, "upper_layer": upper})
        .to_string(),
    )
    .unwrap();
    let said = |notes: &[String]| -> Vec<String> {
        let fused = notes.iter().filter(|n| n.contains("were fused"));
        fused.cloned().collect()
    };
    let (notes, tiles) = convert(&dir, &dump, &pictures, json!([[500, 1000, 1000]]));
    assert!(tiles <= 500, "{tiles} tiles in a layout of 500");
    assert_eq!(said(&notes).len(), 1, "{notes:?}");
    assert!(said(&notes)[0].contains("the layouts leave"), "{notes:?}");
    // No layout for its sprites: converted, and what it is over on is said by
    // whoever hands out the VRAM.
    let (notes, tiles) = convert(&dir, &dump, &pictures, json!([[500, 0, 1000]]));
    assert!((501..=1024).contains(&tiles), "{tiles}");
    assert!(
        said(&notes)[0].contains("the 1024 a tilemap entry names"),
        "{notes:?}"
    );
}
