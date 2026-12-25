//! A map whose panorama is the map, with pictures drawn into it, and
//! `ChangePBG`s to others: each one gets the pictures too, painted and in
//! mode 3.
//!
//! A small game —one map of one screen with nothing of the ChipSet on it, a
//! panorama fixed to it and two more, a roof and a light— is generated inside
//! each test. Sunset Over Imdahl's doors, maps 26 and 36, and its tutorial,
//! map 60, are such.

use rm2k_render::{picture, Picture};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use wally::background::panorama::Way;
use wally::background::Converted;
use wally::layers::{draw_converted, Drawn};
use wally::map_pictures::MapPicture;
use wally::request::{LandedPanorama, PanoramaBudget, PanoramaLayout};
use wally::{Game, LayersRequest};

const MAP: i32 = 7;
const SIZE: (usize, usize) = (320, 240);
/// The roof, whole cells and a half one at its right: in cells.
const ROOF: (usize, usize, usize, usize) = (4, 4, 10, 8);
const ROOF_COLOUR: [u8; 4] = [200, 40, 40, 255];
/// The cells the second panorama draws its door in, under no picture.
const DOOR: (usize, usize, usize, usize) = (20, 10, 22, 14);

fn inside(x: usize, y: usize, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> bool {
    (x0 * 8..x1 * 8).contains(&x) && (y0 * 8..y1 * 8).contains(&y)
}

fn write(path: &Path, at: impl Fn(usize, usize) -> [u8; 4]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut p = Picture::transparent(SIZE.0, SIZE.1);
    for y in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            p.rgba[(y * SIZE.0 + x) * 4..][..4].copy_from_slice(&at(x, y));
        }
    }
    picture::write_png(path, &p).unwrap();
}

/// Bricks, in eight greys.
fn bricks(x: usize, y: usize) -> [u8; 4] {
    let v = 64 + ((x / 16 + y / 8) % 8 * 16) as u8;
    [v, v, v, 255]
}

fn change(name: &str) -> Value {
    json!({"code": "ChangePBG", "string": name, "parameters": [0, 0, 0, 0, 0, 0]})
}

/// The game, its map's page running `commands`, in a folder of its own.
fn game(name: &str, commands: Value) -> (PathBuf, Game) {
    let dir = std::env::temp_dir().join(format!("wally-swap-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (maps, db, pictures) = (dir.join("dump/maps"), dir.join("dump/db"), dir.join("game"));
    std::fs::create_dir_all(&maps).unwrap();
    std::fs::create_dir_all(&db).unwrap();
    std::fs::write(
        dir.join("dump/ditto.json"),
        json!({"ditto": 2, "view": "resolved"}).to_string(),
    )
    .unwrap();
    let (w, h) = (SIZE.0 / 16, SIZE.1 / 16);
    std::fs::write(
        maps.join("Map0007.json"),
        json!({
            "chipset_id": 1, "width": w, "height": h,
            "parallax_flag": true, "parallax_name": "Shut",
            "events": [{"id": 1, "name": "Door", "pages": [{"event_commands": commands}]}],
        })
        .to_string(),
    )
    .unwrap();
    let rows = |tile: i32| vec![format!("{tile:6}").repeat(w); h].join("\n");
    std::fs::write(
        maps.join("Map0007.tiles"),
        format!(
            "# {w}x{h}\n# lower\n{}\n# upper\n{}\n",
            rows(5000),
            rows(10000)
        ),
    )
    .unwrap();
    std::fs::write(
        db.join("chipsets.json"),
        json!([{"id": 1, "chipset_name": "Nothing",
                "passable_data_lower": vec![15; 162],
                "passable_data_upper": vec![15; 144]}])
        .to_string(),
    )
    .unwrap();
    std::fs::create_dir_all(pictures.join("ChipSet")).unwrap();
    picture::write_png(
        &pictures.join("ChipSet/Nothing.png"),
        &Picture::transparent(480, 256),
    )
    .unwrap();
    write(&pictures.join("Panorama/Shut.png"), bricks);
    write(&pictures.join("Panorama/Open.png"), |x, y| {
        if inside(x, y, DOOR) {
            [16, 16, 120, 255]
        } else {
            bricks(x, y)
        }
    });
    write(&pictures.join("Panorama/Green.png"), |_, _| {
        [0, 255, 0, 255]
    });
    // Its right half cell makes an edge.
    write(&pictures.join("Picture/Roof.png"), |x, y| {
        if inside(x, y, ROOF) || (inside(x, y, (10, 4, 11, 8)) && x % 8 < 4) {
            ROOF_COLOUR
        } else {
            [0, 0, 0, 0]
        }
    });
    let roof = MapPicture {
        number: 2,
        name: "Roof".to_string(),
        corner: (0, 0),
        transparency: 0,
        tone: [100; 4],
        transparent_color: true,
        repeat: false,
        path: None,
        replaces: false,
    };
    let game = Game {
        data: dir.join("dump"),
        search_dirs: vec![pictures],
        map_pictures: vec![roof],
        ..Game::default()
    };
    (dir, game)
}

fn converted(game: &Game, way: Way) -> (Drawn, Converted) {
    converted_with(game, way, Vec::new())
}

/// [`converted`], with what the pages that jump here ask for.
fn converted_with(game: &Game, way: Way, landed: Vec<LandedPanorama>) -> (Drawn, Converted) {
    let layout = |mode| PanoramaLayout {
        mode,
        background: 256,
        sprites: 256,
        above: 128,
        panorama: 576,
    };
    let request = LayersRequest {
        map: MAP,
        window_colors: 13,
        panorama: Some(PanoramaBudget {
            layouts: vec![layout(3), layout(4)],
            baked: 1024,
            way: Some(way),
            painted: true,
            landed,
            ..PanoramaBudget::default()
        }),
        ..LayersRequest::default()
    };
    draw_converted(game, &request).unwrap()
}

/// The colour a converted panorama shows at a cell's first pixel, 15 bits.
fn shown(
    p: &wally::background::panorama::Panorama,
    painted: bool,
    (cx, cy): (usize, usize),
) -> u16 {
    let entry = p.tilemap[cy][cx];
    let tile = if painted {
        cx * p.tilemap.len() + cy
    } else {
        (entry & 0x3FF) as usize
    };
    let cell = voodoo::unpack_tile(&p.tiles[tile * 32..tile * 32 + 32], 4);
    let (x, y) = (
        if entry & 0x4000 != 0 { 7 } else { 0 },
        if entry & 0x8000 != 0 { 7 } else { 0 },
    );
    let index = cell[y][x] as usize;
    p.cgram[(((entry >> 10) & 7) as usize) * 16 + index - p.first]
}

fn word(c: [u8; 4]) -> u16 {
    voodoo::cgram_word((c[0] >> 3, c[1] >> 3, c[2] >> 3))
}

const IN_FRONT: u16 = 0x2000;

#[test]
fn a_painted_map_carries_its_other_painting_in_the_same_palettes() {
    let (dir, game) = game("painted", json!([change("Open"), change("shut")]));
    let (_, done) = converted(&game, Way::Painted);
    assert!(done.dropped.is_empty(), "{:?}", done.dropped);
    let own = done.panorama.as_ref().unwrap();
    assert_eq!(own.extras.len(), 1);
    let other = own.extras[0].as_ref().unwrap();
    // A swap changes tiles alone.
    assert_eq!(own.cgram, other.cgram);
    assert_eq!(own.tilemap, other.tilemap);
    let rows = own.tilemap.len();
    for cx in 0..own.tilemap[0].len() {
        for cy in 0..rows {
            let at = (cx * rows + cy) * 32;
            assert_eq!(
                own.tiles[at..at + 32] != other.tiles[at..at + 32],
                inside(cx * 8, cy * 8, DOOR),
                "the cell at ({cx}, {cy})"
            );
        }
    }
    // The roof is in both, and in front of the hero; its half cell goes by
    // the exact edge in BG2, which is the same in both.
    for p in [own, other] {
        assert_eq!(shown(p, true, (5, 5)), word(ROOF_COLOUR));
        assert_eq!(p.tilemap[5][5] & IN_FRONT, IN_FRONT);
        assert_eq!(p.tilemap[5][10] & IN_FRONT, 0);
    }
    assert_ne!(done.above.tilemap[5][10] & IN_FRONT, 0);
    assert_eq!(done.in_front.unwrap().0, 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_edge_the_paintings_draw_differently_goes_by_the_whole_cell() {
    // The roof is off in the green one, so BG2's edge, which a swap does not
    // touch, would leave half a cell of it there.
    let erase = json!({"code": "ErasePicture", "parameters": [2]});
    let (dir, game) = game("edges", json!([erase, change("Green")]));
    let (_, done) = converted(&game, Way::Painted);
    let own = done.panorama.as_ref().unwrap();
    let other = own.extras[0].as_ref().unwrap();
    assert_eq!(shown(other, true, (5, 5)), word([0, 255, 0, 255]));
    assert!(done.above.tilemap.iter().flatten().all(|&e| e == 0));
    // Half of it is covered: in front, with the half that is not.
    assert_eq!(own.tilemap[5][10] & IN_FRONT, IN_FRONT);
    assert_eq!(done.in_front.unwrap().0, 4 * 32);
    std::fs::remove_dir_all(dir).unwrap();
}

/// What a page of another map asks for once it jumps here goes with the
/// map's own, after them; and not what its own page asks for after a jump,
/// but what it asks for in the `else`, where it did not.
#[test]
fn a_map_carries_what_the_pages_that_jump_to_it_ask_for() {
    let at = |indent: i32, mut command: Value| {
        command["indent"] = json!(indent);
        command
    };
    let away = json!({"code": "Teleport", "parameters": [9, 0, 0]});
    let commands = json!([
        json!({"code": "ConditionalBranch", "parameters": [0, 1, 0, 0, 0, 1]}),
        at(1, away),
        at(1, change("Elsewhere")),
        json!({"code": "ElseBranch", "parameters": []}),
        at(1, change("Open")),
        json!({"code": "EndBranch", "parameters": []}),
    ]);
    let (dir, game) = game("landed", commands);
    let landed = |name: &str, erased: &[i32]| LandedPanorama {
        name: name.to_string(),
        erased: erased.iter().copied().collect(),
        ..LandedPanorama::default()
    };
    let asked = vec![
        landed("open", &[]),
        landed("Shut", &[]),
        landed("Green", &[2, 5]),
    ];
    let (drawn, done) = converted_with(&game, Way::Mode3, asked);
    assert!(done.dropped.is_empty(), "{:?}", done.dropped);
    let extras = &drawn.panorama.as_ref().unwrap().extras;
    let carried: Vec<(&str, Vec<i32>)> = extras
        .iter()
        .map(|e| (e.name.as_str(), e.without.iter().copied().collect()))
        .collect();
    assert_eq!(carried, [("Open", vec![]), ("Green", vec![2])]);
    let green = done.panorama.as_ref().unwrap().extras[1].as_ref().unwrap();
    assert_eq!(shown(green, false, (5, 5)), word([0, 255, 0, 255]));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn in_mode_3_each_panorama_has_the_pictures_that_are_up_when_it_is_asked_for() {
    let erase = json!({"code": "ErasePicture", "parameters": [2]});
    let show = json!({"code": "ShowPicture", "string": "Roof",
                      "parameters": [2, 0, 160, 120, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0]});
    let (dir, game) = game(
        "mode3",
        json!([
            change("Open"),
            erase,
            change("Green"),
            show,
            change("Green"),
            change("Shut")
        ]),
    );
    let (drawn, done) = converted(&game, Way::Mode3);
    assert!(done.dropped.is_empty(), "{:?}", done.dropped);
    let extras = &drawn.panorama.as_ref().unwrap().extras;
    let asked: Vec<(&str, Vec<i32>)> = extras
        .iter()
        .map(|e| (e.name.as_str(), e.without.iter().copied().collect()))
        .collect();
    assert_eq!(
        asked,
        [("Open", vec![]), ("Green", vec![2]), ("Green", vec![])]
    );
    let own = done.panorama.as_ref().unwrap();
    let [open, bare, roofed] = [0, 1, 2].map(|k| own.extras[k].as_ref().unwrap());
    for p in [own, open, roofed] {
        assert_eq!(shown(p, false, (5, 5)), word(ROOF_COLOUR));
        assert_eq!(p.tilemap[5][5] & IN_FRONT, IN_FRONT);
    }
    let green = word([0, 255, 0, 255]);
    assert_eq!(shown(roofed, false, (0, 0)), green);
    assert_eq!(shown(bare, false, (5, 5)), green);
    assert!(
        bare.tilemap.iter().flatten().all(|e| e & IN_FRONT == 0),
        "nothing is in front of the hero where the roof is off"
    );
    assert_eq!(
        shown(open, false, (DOOR.0, DOOR.1)),
        word([16, 16, 120, 255])
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// Desert Nightmare's dream, map 34: a dark over a room, which a light under
/// the same number takes the place of, and then another, each before a
/// `ChangePBG` to the same panorama. And one a branch puts up, which is not
/// known to be up after it.
#[test]
fn a_picture_put_in_another_s_place_is_drawn_into_the_panorama_asked_for_after_it() {
    let show = |name: &str, indent: i32| {
        json!({"code": "ShowPicture", "string": name, "indent": indent,
               "parameters": [2, 0, 160, 120, 0, 100, 30, 1, 100, 100, 100, 100, 0, 0]})
    };
    let (dir, mut game) = game(
        "replaced",
        json!([
            show("Roof", 0),
            show("lamp", 0),
            change("Open"),
            show("Doorway", 0),
            change("Open"),
            show("Roof", 0),
            show("Lamp", 1),
            change("Green"),
        ]),
    );
    let colours = [
        ("Lamp", [240, 240, 0, 255]),
        ("Doorway", [240, 240, 240, 255]),
    ];
    for (name, colour) in colours {
        write(&dir.join(format!("game/Picture/{name}.png")), |x, y| {
            if inside(x, y, ROOF) {
                colour
            } else {
                [0, 0, 0, 0]
            }
        });
        let other = MapPicture {
            name: name.to_string(),
            replaces: true,
            ..game.map_pictures[0].clone()
        };
        game.map_pictures.push(other);
    }
    let (drawn, done) = converted(&game, Way::Painted);
    assert!(done.dropped.is_empty(), "{:?}", done.dropped);
    let extras = &drawn.panorama.as_ref().unwrap().extras;
    let asked: Vec<(&str, Vec<&str>)> = extras
        .iter()
        .map(|e| {
            let instead = e.instead.iter().map(|(n, name)| {
                assert_eq!(*n, 2);
                name.as_str()
            });
            (e.name.as_str(), instead.collect())
        })
        .collect();
    assert_eq!(
        asked,
        [
            ("Open", vec!["Lamp"]),
            ("Open", vec!["Doorway"]),
            ("Green", vec![])
        ]
    );
    // The map opens with its own, and each of the others with the one up.
    let own = done.panorama.as_ref().unwrap();
    assert_eq!(shown(own, true, (5, 5)), word(ROOF_COLOUR));
    for (k, colour) in [(0, colours[0].1), (1, colours[1].1), (2, ROOF_COLOUR)] {
        let p = own.extras[k].as_ref().unwrap();
        assert_eq!(shown(p, true, (5, 5)), word(colour), "painting {k}");
        assert_eq!(p.cgram, own.cgram);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// A map without a panorama, whose pictures are drawn into its layers, keeps
/// them where a `TileSubstitution` makes it be converted with rows of cells
/// below it.
#[test]
fn a_map_with_rows_for_its_substitutions_keeps_its_pictures() {
    let (dir, game) = game("rows", json!([]));
    let with = |extra: Vec<(i32, i32)>| {
        let request = LayersRequest {
            map: MAP,
            window_colors: 13,
            extra,
            ..LayersRequest::default()
        };
        let (_, done) = draw_converted(&game, &request).unwrap();
        let above = done.pictures.iter().find(|p| p.name == "above").unwrap();
        let (x, y) = (ROOF.0 * 8, ROOF.1 * 8);
        let p = &above.picture;
        p.colors[p.pixels[y * p.width + x] as usize]
    };
    let [r, g, b, _] = ROOF_COLOUR.map(|c| c >> 3);
    assert_eq!(with(Vec::new()), Some((r, g, b)));
    assert_eq!(with(vec![(5001, 10000)]), Some((r, g, b)));
    std::fs::remove_dir_all(dir).unwrap();
}
