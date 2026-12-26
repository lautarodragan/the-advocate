//! Wally's `map` stage with `decorative` on, above the hero and with tiles:
//! a decorative event above the hero is painted into the layer above if it
//! is opaque, and goes in BG3 as a shade if it is translucent —or nowhere,
//! if the map cannot have that layer—; one drawn with a ChipSet tile is painted like a CharSet's;
//! and one the console's RAM left out is painted too, from the whole map.
//!
//! A small game is generated inside each test, as in `decorative.rs`.

mod common;

use rm2k_render::{picture, Picture};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wally-decor-above-{}-{name}", std::process::id()));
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

/// A page of `name` —a CharSet, or a tile if empty, `index` its index—
/// on `layer`, animated as `animation` says.
fn page(name: &str, index: i32, layer: i32, animation: i32) -> Value {
    json!({"id": 1, "character_name": name, "character_index": index,
           "character_direction": 2, "character_pattern": 1, "layer": layer,
           "move_type": 0, "move_speed": 3, "animation_type": animation,
           "condition": {"flags": {"switch_a": false, "switch_b": false, "variable": false,
                                   "item": false, "actor": false, "timer": false}},
           "move_route": {"move_commands": []}, "event_commands": []})
}

/// A map 8 cells wide and 4 high, its upper layer empty, with `events`.
/// Upper tile 6 closes its cell; the rest let the hero through.
fn game(dir: &Path, events: Value) -> (PathBuf, PathBuf) {
    let dump = dir.join("dump");
    std::fs::create_dir_all(dump.join("maps")).unwrap();
    std::fs::create_dir_all(dump.join("db")).unwrap();
    std::fs::write(
        dump.join("ditto.json"),
        json!({"ditto": 2, "view": "resolved"}).to_string(),
    )
    .unwrap();
    let mut upper = vec![15u8; 144];
    upper[6] = 0;
    std::fs::write(
        dump.join("db/chipsets.json"),
        json!([{"id": 2, "chipset_name": "tiles", "passable_data_lower": vec![15u8; 162],
                "passable_data_upper": upper}])
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        dump.join("db/actors.json"),
        json!([{"id": 1, "character_name": "Roof", "character_index": 1}]).to_string(),
    )
    .unwrap();
    std::fs::write(dump.join("db/commonevents.json"), "[]").unwrap();
    std::fs::write(
        dump.join("maps.json"),
        json!({"maps": [], "start": {"party_map_id": 9, "party_x": 1, "party_y": 1}}).to_string(),
    )
    .unwrap();
    std::fs::write(
        dump.join("maps/Map0007.json"),
        json!({"chipset_id": 2, "width": 8, "height": 4, "events": events}).to_string(),
    )
    .unwrap();
    let lower: Vec<String> = (0..4).map(|_| ["  5000"; 8].concat()).collect();
    let upper: Vec<String> = (0..4).map(|_| [" 10000"; 8].concat()).collect();
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# 8x4\n# lower\n{}\n# upper\n{}\n",
            lower.join("\n"),
            upper.join("\n")
        ),
    )
    .unwrap();
    let pictures = dir.join("game");
    // The ChipSet: a few colours in 8x8 squares, and the upper tiles —from
    // (288, 128), `common_origin` in rm2k-rules— transparent but for tiles
    // 5 and 6, a red square each with its top row transparent: an opaque
    // one below the hero is baked as a tile, see `baking.rs`.
    write(&pictures.join("ChipSet/tiles.png"), 480, 256, |x, y| {
        let upper = (x >= 288 && y >= 128) || x >= 384;
        if upper {
            let (t5, t6) = ((368..384, 128..144), (288..304, 144..160));
            let top = y == 128 || y == 144;
            return if !top
                && ((t5.0.contains(&x) && t5.1.contains(&y))
                    || (t6.0.contains(&x) && t6.1.contains(&y)))
            {
                [200, 20, 20, 255]
            } else {
                [0, 0, 0, 0]
            };
        }
        let k = (x / 8 + y / 8) % 3;
        [(k * 40) as u8, (60 + k * 30) as u8, 90, 255]
    });
    // Roof and Shade draw only the 16x16 where the cell is: a roof in two
    // colours, a black shade.
    write(&pictures.join("CharSet/Roof.png"), 288, 256, |x, y| {
        let (px, py) = (x % 24, y % 32);
        if !(4..20).contains(&px) || py < 16 {
            return [0, 0, 0, 0];
        }
        let column = ((x % 72) / 24) as u8;
        [120 + 40 * column, 80, 40 + (py as u8 % 2) * 30, 255]
    });
    // And a tree, which fills its pose: it sticks out of its cell.
    write(&pictures.join("CharSet/Tree.png"), 288, 256, |x, y| {
        let green = if (x / 4 + y / 4) % 2 == 0 { 90 } else { 150 };
        [20, green, 30, 255]
    });
    write(&pictures.join("CharSet/Shade.png"), 288, 256, |x, y| {
        let (px, py) = (x % 24, y % 32);
        if !(4..20).contains(&px) || py < 16 {
            return [0, 0, 0, 0];
        }
        [0, 0, 0, 255]
    });
    (dump, pictures)
}

/// The stage's answer for map 7, with `extra`'s keys in the request: the
/// map, the layers, and the layer above's and the background's tiles.
fn convert(dir: &Path, dump: &Path, pictures: &Path, extra: Value) -> (Value, Vec<u8>, Vec<u8>) {
    let request = dir.join("request.json");
    let mut body = json!({
        "map": 7, "names": [],
        "test_event": false, "leaders": [1], "pages": [],
        "route_graphics": [], "also_walk": [],
        "timer": null, "rain": false, "picture": null,
        "battle_animation": false, "singles": [], "palette_weight": {},
        "dither": "five_of_eight", "substitutions": [], "common_substitutions": [],
        "layouts": [], "window_colors": 13,
    });
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    std::fs::write(&request, body.to_string()).unwrap();
    let out = dir.join("out");
    let _ = std::fs::remove_dir_all(&out);
    common::map(dump, pictures, &request, &out);
    let map: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("map.json")).unwrap()).unwrap();
    let above = std::fs::read(out.join("above.bin")).unwrap();
    let background = std::fs::read(out.join("background.bin")).unwrap();
    (map, above, background)
}

fn events(map: &Value) -> Vec<i64> {
    map["npcs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["event"].as_i64().unwrap())
        .collect()
}

/// How many of the layer above's 4-bit tiles draw something.
fn drawn_tiles(above: &[u8]) -> usize {
    above
        .chunks(32)
        .filter(|t| t.iter().any(|&b| b != 0))
        .count()
}

#[test]
fn above_the_hero_opaque_into_the_layer_above_and_tiles_too() {
    let dir = scratch("opaque");
    let placed = json!([
        // An opaque CharSet above the hero: into the layer above.
        {"id": 1, "x": 2, "y": 2, "pages": [page("Roof", 0, 2, 0)]},
        // A tile above the hero: the same.
        {"id": 2, "x": 4, "y": 2, "pages": [page("", 5, 2, 0)]},
        // A tile below him that lends its cell the passage it has: into the
        // background.
        {"id": 3, "x": 1, "y": 1, "pages": [page("", 5, 0, 0)]},
        // A tile below him that would close his cell: an object.
        {"id": 4, "x": 3, "y": 1, "pages": [page("", 6, 0, 0)]},
        // One above the hero that animates in place: an object.
        {"id": 5, "x": 6, "y": 1, "pages": [page("Roof", 0, 2, 1)]},
    ]);
    let (dump, pictures) = game(&dir, placed);
    let (plain, plain_above, _) = convert(&dir, &dump, &pictures, json!({}));
    let (map, above, _) = convert(&dir, &dump, &pictures, json!({"decorative": true}));
    assert_eq!(events(&plain), vec![0, 1, 2, 3, 4]);
    assert_eq!(map["decorative"], json!([0, 1, 2]));
    assert_eq!(events(&map), vec![3, 4]);
    // The roof's cell and the tile's, four 8x8 cells each, drawn above.
    assert_eq!(drawn_tiles(&plain_above), 0);
    assert!(drawn_tiles(&above) >= 2, "{}", drawn_tiles(&above));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The layouts for shades the tests give: room for everything.
fn shade_layouts() -> Value {
    json!([{"background": 512, "sprites": 256, "above": 256, "shade": 128}])
}

fn notes(map: &Value) -> Vec<String> {
    map["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn above_the_hero_translucent_goes_in_bg3_or_nowhere() {
    // A shade above the hero, translucent —the port's name for its page
    // says so—. With a layout for shades, it goes in BG3 at 2 bits, the
    // map in mode 1 —its ground at 4 bits—, and neither the ground nor the
    // layer above draws it. Without one, it is not drawn at all: never
    // painted into the map's tiles (taro's, 2026-12-07).
    let dir = scratch("translucent");
    let placed = json!([
        {"id": 1, "x": 2, "y": 2, "pages": [page("Shade", 0, 2, 0)]},
    ]);
    let (dump, pictures) = game(&dir, placed);
    let names = json!({"names": [[1, 1, "Shade~horneado:7:2:2"]]});
    let (plain, plain_above, plain_bg) = convert(&dir, &dump, &pictures, names.clone());
    assert_eq!(events(&plain), vec![0]);

    let mut nowhere = names.clone();
    nowhere["decorative"] = json!(true);
    let (map, above, bg) = convert(&dir, &dump, &pictures, nowhere);
    assert_eq!(map["decorative"], json!([0]));
    assert!(events(&map).is_empty());
    assert_eq!(above, plain_above);
    assert_eq!(bg, plain_bg);
    assert!(!dir.join("out/shade.bin").exists());
    let said = notes(&map);
    assert!(
        said.iter()
            .any(|n| n.contains("1 translucent decorative event(s) above the hero are not drawn")),
        "{said:?}"
    );

    let mut bg3 = names.clone();
    bg3["decorative"] = json!(true);
    bg3["shade_layouts"] = shade_layouts();
    let (map, above, _) = convert(&dir, &dump, &pictures, bg3);
    assert_eq!(map["decorative"], json!([0]));
    assert!(events(&map).is_empty());
    assert_eq!(above, plain_above);
    let layers: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("out/layers.json")).unwrap())
            .unwrap();
    assert_eq!(
        layers["background"]["bpp"],
        json!(4),
        "{}",
        layers["background"]
    );
    let shade = &layers["shade"];
    assert_eq!(shade["file"], json!("shade.bin"));
    // The black square, in 2-bit tiles: something drawn, and a blank.
    let tiles = std::fs::read(dir.join("out/shade.bin")).unwrap();
    assert_eq!(tiles.len(), 16 * shade["tiles"].as_u64().unwrap() as usize);
    assert!(tiles.iter().any(|&b| b != 0));
    // Each block's four BG3 cells, beside the table's sixteen bytes.
    let table = std::fs::read(dir.join("out/blocks.bin")).unwrap();
    let cells = std::fs::read(dir.join("out/blocks-shade.bin")).unwrap();
    assert_eq!(cells.len() * 2, table.len());
    assert!(cells.chunks(2).any(|w| w != [0, 0]));
    let said = notes(&map);
    assert!(
        said.iter()
            .any(|n| n.contains("1 translucent decorative event(s) above the hero go in BG3")),
        "{said:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_translucent_one_with_commands_loses_its_row_and_keeps_its_pages() {
    // A shade above the hero that is a door too: its looks go as the
    // shade's above —here nowhere, without a layout for them—, its row
    // goes, and it stays an event —it is not among the decorative ones,
    // whose pages the table drops—. One on the hero's layer, which blocks
    // with its row, stays an object.
    let dir = scratch("door");
    let door = |layer: i32| {
        let mut p = page("Shade", 0, layer, 0);
        p["event_commands"] = json!([{"code": 10810, "indent": 0, "parameters": [9, 1, 1]}]);
        p
    };
    let placed = json!([
        {"id": 1, "x": 2, "y": 2, "pages": [door(2)]},
        {"id": 2, "x": 5, "y": 2, "pages": [door(1)]},
    ]);
    let (dump, pictures) = game(&dir, placed);
    let names = json!({"names": [[1, 1, "Shade~horneado:7:2:2"], [2, 1, "Shade~horneado:7:5:2"]]});
    let (plain, _, plain_bg) = convert(&dir, &dump, &pictures, names.clone());
    let mut on = names.clone();
    on["decorative"] = json!(true);
    let (map, _, bg) = convert(&dir, &dump, &pictures, on);
    assert_eq!(events(&plain), vec![0, 1]);
    assert_eq!(map["decorative"], json!([]));
    assert_eq!(events(&map), vec![1]);
    assert_eq!(bg, plain_bg);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn one_the_ram_left_out_is_painted_from_the_whole_map() {
    // The converter left event 2 out —it does not fit in the console's
    // RAM—: Wally paints it all the same, and says so.
    let dir = scratch("dropped");
    let placed = json!([
        {"id": 1, "x": 6, "y": 1, "pages": [page("Roof", 0, 2, 1)]},
        {"id": 2, "x": 2, "y": 2, "pages": [page("Roof", 0, 2, 0)]},
    ]);
    let (dump, pictures) = game(&dir, placed);
    let dropped = json!({"dropped_events": {"7": [2]}});
    let (plain, plain_above, _) = convert(&dir, &dump, &pictures, dropped.clone());
    let mut on = dropped.clone();
    on["decorative"] = json!(true);
    let (map, above, _) = convert(&dir, &dump, &pictures, on);
    assert_eq!(plain["painted_trimmed"], json!([]));
    assert_eq!(map["painted_trimmed"], json!([2]));
    // It had no row to leave: the table is the same.
    assert_eq!(map["decorative"], json!([]));
    assert_eq!(events(&map), events(&plain));
    assert!(drawn_tiles(&above) > drawn_tiles(&plain_above));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn one_on_the_hero_s_layer_past_its_cell_goes_in_two_if_nothing_else_draws_it() {
    // A tree on the hero's layer: kept in the table it is a sprite, which who
    // stands above it goes behind; left out, the rows of its cell go in the
    // ground and what sticks up in the layer above, which does the same.
    let dir = scratch("tree");
    let placed = json!([{"id": 1, "x": 3, "y": 2, "pages": [page("Tree", 0, 1, 0)]}]);
    let (dump, pictures) = game(&dir, placed);
    let on = json!({"decorative": true});
    let (kept, kept_above, kept_bg) = convert(&dir, &dump, &pictures, on);
    assert_eq!(events(&kept), vec![0]);
    assert_eq!(kept["decorative"], json!([]));
    let on = json!({"decorative": true, "dropped_events": {"7": [1]}});
    let (map, above, bg) = convert(&dir, &dump, &pictures, on);
    assert_eq!(map["painted_trimmed"], json!([1]));
    assert!(drawn_tiles(&above) > drawn_tiles(&kept_above));
    assert_ne!(bg, kept_bg);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_ones_that_wait_for_a_slot_are_painted_as_those_nobody_draws() {
    // Three trees on the hero's layer, all on one screen. With a slot for each
    // they are seen, and they stay objects; with one slot for the three, two
    // are not seen, and what lets the map show more is to paint them.
    let dir = scratch("waits");
    let tree =
        |id: i32, x: i32| json!({"id": id, "x": x, "y": 2, "pages": [page("Tree", id, 1, 0)]});
    let (dump, pictures) = game(&dir, json!([tree(1, 1), tree(2, 4), tree(3, 6)]));
    let with = |sprites: usize| {
        let on = json!({"decorative": true, "layouts": [[1024, sprites, 256]]});
        convert(&dir, &dump, &pictures, on).0
    };
    let seen = with(512);
    assert_eq!(events(&seen), vec![0, 1, 2]);
    let map = with(56);
    let painted = map["decorative"].as_array().unwrap().len();
    assert!(painted >= 2, "{:?}", notes(&map));
    assert_eq!(events(&map).len(), 3 - painted);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_panorama_leaves_its_tiles_to_the_sprites_if_events_wait() {
    // Three characters who talk, whom nobody can paint, over a panorama in mode
    // 1. The first layout gives the panorama the most tiles and the sprites a
    // single slot; the second takes some from the one for the others.
    let dir = scratch("panorama");
    let talks = |id: i32, x: i32| {
        let mut page = page("Tree", id, 1, 0);
        page["event_commands"] =
            json!([{"code": 10110, "indent": 0, "string": "Hello", "parameters": []}]);
        json!({"id": id, "x": x, "y": 2, "pages": [page]})
    };
    let (dump, pictures) = game(&dir, json!([talks(1, 1), talks(2, 4), talks(3, 6)]));
    let file = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    map["parallax_flag"] = json!(true);
    map["parallax_name"] = json!("sky");
    std::fs::write(&file, map.to_string()).unwrap();
    // A hole on the first cell, where the sky is seen.
    let tiles = dump.join("maps/Map0007.tiles");
    let text = std::fs::read_to_string(&tiles).unwrap();
    std::fs::write(&tiles, text.replacen("  5000", "  5143", 1)).unwrap();
    write(&pictures.join("Panorama/sky.png"), 320, 240, |x, y| {
        // Each cell its own: more than 640 of them.
        let cell = y / 8 * 40 + x / 8;
        let lit = (cell >> ((x % 8 + y % 8 * 3) % 11)) & 1;
        [(lit * 160) as u8, 40, 100, 255]
    });
    let with = |layouts: Value| {
        let on = json!({"layouts": [[1024, 512, 256]],
                        "panorama": {"layouts": layouts, "baked_tiles": 0, "way": "mode1"}});
        convert(&dir, &dump, &pictures, on).0
    };
    let first = json!([1, 256, 56, 256, 1024]);
    let slots = |map: &Value| map["sprite"]["cache"]["slots"].as_array().map(Vec::len);
    assert_eq!(slots(&with(json!([first]))), Some(1));
    let map = with(json!([first, [1, 192, 256, 256, 640]]));
    assert_ne!(slots(&map), Some(1), "{:?}", notes(&map));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn when_not_all_of_those_fit_the_most_repeated_do() {
    // Three left out, two of them the same roof, and room above for one
    // drawing: the two are painted and the shade is not.
    let dir = scratch("repeated");
    let placed = json!([
        {"id": 1, "x": 1, "y": 2, "pages": [page("Shade", 0, 2, 0)]},
        {"id": 2, "x": 3, "y": 2, "pages": [page("Roof", 0, 2, 0)]},
        {"id": 3, "x": 5, "y": 2, "pages": [page("Roof", 0, 2, 0)]},
    ]);
    let (dump, pictures) = game(&dir, placed);
    let on = json!({"decorative": true, "dropped_events": {"7": [1, 2, 3]},
                    "layouts": [[1024, 256, 2]]});
    let (map, _, _) = convert(&dir, &dump, &pictures, on);
    assert_eq!(map["painted_trimmed"], json!([2, 3]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn when_not_all_fit_the_ones_the_ram_left_out_go_first() {
    // Two opaque decorations above the hero, a tile each in the layer
    // above, and a layout with room for one of them: the one the RAM left
    // out is painted —unpainted it would not be drawn at all— and the
    // other stays an object, though its CharSet comes first by name.
    let dir = scratch("first");
    let placed = json!([
        {"id": 1, "x": 2, "y": 2, "pages": [page("Roof", 0, 2, 0)]},
        {"id": 2, "x": 5, "y": 2, "pages": [page("Shade", 0, 2, 0)]},
    ]);
    let (dump, pictures) = game(&dir, placed);
    let extra = json!({"dropped_events": {"7": [2]}, "layouts": [[1024, 256, 2]]});
    let mut on = extra.clone();
    on["decorative"] = json!(true);
    let (map, _, _) = convert(&dir, &dump, &pictures, on);
    assert_eq!(map["painted_trimmed"], json!([2]));
    assert_eq!(map["decorative"], json!([]));
    assert_eq!(events(&map), vec![0]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_map_that_fits_no_layout_without_them_still_takes_them() {
    // The layouts hold less than the map has before any decoration: its
    // tiles are fused afterwards, and the decoration is not refused for it.
    let dir = scratch("no-room");
    let placed = json!([
        {"id": 1, "x": 2, "y": 2, "pages": [page("Roof", 0, 2, 0)]},
    ]);
    let (dump, pictures) = game(&dir, placed);
    let on = json!({"decorative": true, "layouts": [[1, 256, 1]]});
    let (map, _, _) = convert(&dir, &dump, &pictures, on);
    assert_eq!(map["decorative"], json!([0]));
    assert!(events(&map).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn above_the_hero_is_a_mask_where_the_layer_above_shares_bg1() {
    // A map with a panorama: flattened, the layer above is drawn into BG1
    // with the ground and goes in front of the characters or behind them a
    // whole 8x8 cell at a time. So the roof is painted below the hero, in
    // the background, and kept an event too, a mask behind BG1 that hides
    // who stands under it to the pixel —Vampires Dawn's map 27, the piece
    // of bed over the boy—. In mode 1 the layer above is BG2, a background
    // of its own, and the roof is painted into it and gone as an event.
    let dir = scratch("shared-bg1");
    let placed = json!([
        {"id": 1, "x": 2, "y": 2, "pages": [page("Roof", 0, 2, 0)]},
    ]);
    let (dump, pictures) = game(&dir, placed);
    write(&pictures.join("Panorama/pano.png"), 320, 240, |x, _| {
        [10, 200, (x % 2 * 40) as u8, 255]
    });
    let path = dump.join("maps/Map0007.json");
    let mut map: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    map["parallax_flag"] = json!(true);
    map["parallax_name"] = json!("pano");
    std::fs::write(&path, map.to_string()).unwrap();
    let way = |way: &str, decorative: bool| {
        json!({"decorative": decorative,
               "panorama": {"layouts": [[3, 256, 384, 1, 576], [1, 512, 384, 64, 256]],
                            "baked_tiles": 544, "way": way}})
    };
    let (_, plain_above, plain_bg) = convert(&dir, &dump, &pictures, way("flattened", false));
    let (flat, above, bg) = convert(&dir, &dump, &pictures, way("flattened", true));
    assert_eq!(flat["decorative"], json!([]));
    assert_eq!(flat["masks"], json!([0]));
    assert_eq!(events(&flat), vec![0]);
    assert_eq!(above, plain_above);
    assert_ne!(bg, plain_bg);
    let notes: Vec<&str> = flat["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap())
        .collect();
    let mask = "  map 7: 1 decorative event(s) above the hero are painted below him and kept \
                as masks behind BG1, the layer above shares BG1 with the ground: 1";
    assert!(notes.contains(&mask), "{notes:?}");
    let (mode1, above, _) = convert(&dir, &dump, &pictures, way("mode1", true));
    assert_eq!(mode1["decorative"], json!([0]));
    assert_eq!(mode1["masks"], json!([]));
    assert!(events(&mode1).is_empty());
    assert!(drawn_tiles(&above) >= 1, "{}", drawn_tiles(&above));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_mask_with_no_row_left_in_the_table_is_painted_above() {
    // A flattened map whose table, with every decoration gone, has no row
    // left for the roof's mask: trimmed, the roof would be drawn under the
    // hero. So it is painted into the layer above as before the masks
    // —Vampires Dawn's map 347, 110 drawn events for 104 rows—. One row
    // fewer, and it is a mask.
    let mask_with = |fillers: usize| {
        let dir = scratch(&format!("no-row-{fillers}"));
        let wait = json!([{"code": 11410, "indent": 0, "string": "", "parameters": [1]}]);
        let mut placed = vec![json!({"id": 1, "x": 2, "y": 2, "pages": [page("Roof", 0, 2, 0)]})];
        for k in 0..fillers {
            let mut filler = page("Roof", 1, 0, 0);
            filler["event_commands"] = wait.clone();
            placed.push(json!({"id": k + 2, "x": (k % 8) as i64, "y": 0, "pages": [filler]}));
        }
        let (dump, pictures) = game(&dir, Value::Array(placed));
        write(&pictures.join("Panorama/pano.png"), 320, 240, |x, _| {
            [10, 200, (x % 2 * 40) as u8, 255]
        });
        let path = dump.join("maps/Map0007.json");
        let mut map: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        map["parallax_flag"] = json!(true);
        map["parallax_name"] = json!("pano");
        std::fs::write(&path, map.to_string()).unwrap();
        let request = json!({"decorative": true,
            "panorama": {"layouts": [[3, 256, 384, 1, 576], [1, 512, 384, 64, 256]],
                         "baked_tiles": 544, "way": "flattened"}});
        let (map, _, _) = convert(&dir, &dump, &pictures, request);
        std::fs::remove_dir_all(&dir).unwrap();
        map
    };
    let full = mask_with(104);
    assert_eq!(full["masks"], json!([]));
    assert_eq!(full["decorative"], json!([0]));
    let says = full["notes"].as_array().unwrap().iter().any(|n| {
        n["text"]
            .as_str()
            .unwrap()
            .contains("no row left for their masks: 1")
    });
    assert!(says, "{}", full["notes"]);
    let room = mask_with(103);
    assert_eq!(room["masks"], json!([0]));
    assert_eq!(room["decorative"], json!([]));
}

#[test]
fn a_mask_is_drawn_over_the_chipset_s_tiles_above_the_hero() {
    // RM2k draws an event above the hero over the ChipSet's tiles that go
    // above him too. Vampires Dawn's map 91, Asgars Wald, puts its leaf
    // bunches —tile events above the hero— on its dark canopy, an opaque
    // upper tile above the hero: flattened, the mask was painted into the
    // lower layer and the canopy composited over it, and the leaves were
    // not drawn at all. Here the roof sits on upper tile 5, a red square
    // above the hero but for its top row: the background has to come out
    // as with no tile under the roof, which covers the whole cell.
    let flattened = |on_red: bool| {
        let dir = scratch(&format!("mask-over-above-{on_red}"));
        let placed = json!([
            {"id": 1, "x": 2, "y": 2, "pages": [page("Roof", 0, 2, 0)]},
        ]);
        let (dump, pictures) = game(&dir, placed);
        write(&pictures.join("Panorama/pano.png"), 320, 240, |x, _| {
            [10, 200, (x % 2 * 40) as u8, 255]
        });
        let path = dump.join("maps/Map0007.json");
        let mut map: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        map["parallax_flag"] = json!(true);
        map["parallax_name"] = json!("pano");
        std::fs::write(&path, map.to_string()).unwrap();
        // Upper tile 5 above the hero, and under the roof.
        let chipsets = dump.join("db/chipsets.json");
        let mut chipset: Value =
            serde_json::from_str(&std::fs::read_to_string(&chipsets).unwrap()).unwrap();
        chipset[0]["passable_data_upper"][5] = json!(31);
        std::fs::write(&chipsets, chipset.to_string()).unwrap();
        if on_red {
            let lower: Vec<String> = (0..4).map(|_| ["  5000"; 8].concat()).collect();
            let upper: Vec<String> = (0..4)
                .map(|y| {
                    (0..8)
                        .map(|x| if (x, y) == (2, 2) { " 10005" } else { " 10000" })
                        .collect()
                })
                .collect();
            std::fs::write(
                dump.join("maps/Map0007.tiles"),
                format!(
                    "# 8x4\n# lower\n{}\n# upper\n{}\n",
                    lower.join("\n"),
                    upper.join("\n")
                ),
            )
            .unwrap();
        }
        let request = json!({"decorative": true,
            "panorama": {"layouts": [[3, 256, 384, 1, 576], [1, 512, 384, 64, 256]],
                         "baked_tiles": 544, "way": "flattened"}});
        let (map, _, background) = convert(&dir, &dump, &pictures, request);
        std::fs::remove_dir_all(&dir).unwrap();
        (map, background)
    };
    let (bare, bare_bg) = flattened(false);
    let (on_red, on_red_bg) = flattened(true);
    assert_eq!(bare["masks"], json!([0]));
    assert_eq!(on_red["masks"], json!([0]));
    assert_eq!(on_red_bg, bare_bg);
}

/// A place title as wide as the screen goes as a band of BG2, with a palette
/// of the background's. On a map whose shades take palettes 0 and 1 and
/// whose ground takes all the others there is none: the map goes without its
/// title, and says so, instead of with a band the emission has no palette
/// for, which left the whole map out. With a ground of few colours the title
/// goes in.
#[test]
fn a_title_with_no_background_palette_leaves_the_map_without_it() {
    let dir = scratch("title");
    let placed = json!([{"id": 1, "x": 2, "y": 2, "pages": [page("Shade", 0, 2, 0)]}]);
    let (dump, pictures) = game(&dir, placed);
    let title = json!({"name": "eiswald", "objects": 2, "tiles": 2, "bands": true,
                       "cells": [[0, vec![1u8; 64]], [1, vec![2u8; 64]]]});
    let extra = json!({"decorative": true, "names": [[1, 1, "Shade~horneado:7:2:2"]],
                       "shade_layouts": shade_layouts(), "picture": title});
    let not_drawn = |map: &Value| -> Vec<String> {
        let notes = map["notes"].as_array().unwrap();
        let texts = notes.iter().map(|n| n["text"].as_str().unwrap());
        (texts.filter(|t| t.contains("eiswald") && t.contains("aren't drawn")))
            .map(str::to_string)
            .collect()
    };
    let (map, ..) = convert(&dir, &dump, &pictures, extra.clone());
    assert_ne!(map["sprite"]["image"][0], json!(0), "{:?}", map["sprite"]);
    assert_eq!(not_drawn(&map), Vec::<String>::new());

    // The same map over tiles of fifteen colours each, no two alike.
    write(&pictures.join("ChipSet/tiles.png"), 480, 256, |x, y| {
        if (x >= 288 && y >= 128) || x >= 384 {
            return [0, 0, 0, 0];
        }
        let (tile, step) = (x / 16 + y / 16 * 30, (x % 16 + y % 16) % 15);
        let hue = [tile * 72 % 256, tile * 40 % 256, tile * 136 % 256];
        hue.map(|c| ((c / 2 + step * 8) & 0xF8) as u8)
            .into_iter()
            .chain([255])
            .collect::<Vec<u8>>()
            .try_into()
            .unwrap()
    });
    let lower: Vec<String> = (0..4)
        .map(|y| (0..8).map(|x| format!("  {}", 5000 + y * 8 + x)).collect())
        .collect();
    let upper = vec![[" 10000"; 8].concat(); 4];
    std::fs::write(
        dump.join("maps/Map0007.tiles"),
        format!(
            "# 8x4\n# lower\n{}\n# upper\n{}\n",
            lower.join("\n"),
            upper.join("\n")
        ),
    )
    .unwrap();
    let (map, ..) = convert(&dir, &dump, &pictures, extra);
    let said = not_drawn(&map);
    assert_eq!(map["sprite"]["image"][0], json!(0), "{said:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("leaves it no palette"), "{said:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An event drawn with a tile stays a 32x32 object on a map where nothing
/// runs short, and the log says so; two rows of eight, whose lines would take
/// all sixteen, go as 8x8 ones: see `convert` in `map.rs`. The first tile
/// is a sliver off the left edge.
#[test]
fn tile_events_go_small_only_where_a_line_would_run_out() {
    let dir = scratch("small-tiles");
    let gate = |events: usize| -> Value {
        (0..events)
            .map(|k| {
                json!({"id": k + 1, "x": k % 8, "y": 1 + k / 8,
                       "pages": [page("", 5, 1, 0)]})
            })
            .collect()
    };
    let said = |map: &Value| -> Vec<String> {
        notes(map)
            .iter()
            .filter(|n| n.contains("drawn with a tile"))
            .map(|n| n.to_string())
            .collect()
    };
    let (dump, pictures) = game(&dir, gate(3));
    let (map, ..) = convert(&dir, &dump, &pictures, json!({}));
    assert_eq!(map["sprite"].get("tiled"), None, "{:?}", map["sprite"]);
    assert_eq!(
        said(&map),
        [
            "  map 7: its 3 event(s) drawn with a tile stay 32x32 objects: a line takes 15 \
          slivers at most with the hero, and nobody waits for a slot"
        ]
    );
    let (dump, pictures) = game(&dir, gate(16));
    let (map, ..) = convert(&dir, &dump, &pictures, json!({}));
    let tiled = map["sprite"]["tiled"]["events"].as_array().unwrap();
    assert_eq!(tiled.len(), 16);
    let said = said(&map);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[1].contains("go as 8x8 objects: as 32x32 ones a line would take"),
        "{said:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
