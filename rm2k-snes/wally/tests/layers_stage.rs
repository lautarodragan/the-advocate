//! A map's two background layers alone, from a request file: the map they
//! read —the dump's, the project's, with what was baked into it—, the files
//! they make, and how they say no. Until 2026-11-27 these ran the `wally`
//! binary's `layers`, and until 2026-11-29 `stage::layers_of`, which went
//! when only these asked it: they compose what it did from the same
//! functions `map` calls —`draw_converted`, `blocks` and `files`—.
//!
//! A small game —one map, one ChipSet entry and its picture— is generated
//! inside each test, so none of this needs a game. What the stage writes is
//! checked against the libraries it is made of, called here directly on
//! the map the test knows it should have read.

use rm2k_render::{picture, Atlas, Map, Picture};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use wally::background::convert;
use wally::{layers as stage_layers, request, Bad, Game, LayersRequest};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wally-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A ChipSet whose pixels come from a formula, written as
/// `<dir>/ChipSet/<file>`.
fn chipset_picture(dir: &Path, file: &str, seed: usize) -> PathBuf {
    let folder = dir.join("ChipSet");
    std::fs::create_dir_all(&folder).unwrap();
    let rgba = (0..256usize)
        .flat_map(|y| {
            (0..480usize).flat_map(move |x| {
                let k = (x / 3 + y / 5 * 7 + seed) % 37;
                [
                    (k * 7) as u8,
                    (k * 29 % 256) as u8,
                    ((x ^ y) & 0xF8) as u8,
                    255,
                ]
            })
        })
        .collect();
    let path = folder.join(file);
    picture::write_png(
        &path,
        &Picture {
            width: 480,
            height: 256,
            rgba,
        },
    )
    .unwrap();
    path
}

const WIDTH: usize = 6;
const HEIGHT: usize = 4;

/// Water, an animated tile, terrain and plain tiles below; a few tiles
/// above, one of them over the hero.
fn lower() -> Vec<i64> {
    (0..WIDTH * HEIGHT)
        .map(|i| match i % 6 {
            0 => 0,
            1 => 3050,
            2 => 4000 + (i as i64 % 3),
            _ => 5000 + i as i64,
        })
        .collect()
}

fn upper() -> Vec<i64> {
    (0..WIDTH * HEIGHT)
        .map(|i| {
            if i % 5 == 0 {
                10001 + i as i64 % 3
            } else {
                10000
            }
        })
        .collect()
}

fn passability() -> (Vec<u8>, Vec<u8>) {
    let mut upper = vec![15u8; 144];
    upper[1] = 0x1F; // the star: above the hero
    (vec![15u8; 162], upper)
}

fn chipset_entry(id: i64, name: &str) -> Value {
    let (lower, upper) = passability();
    json!({"id": id, "chipset_name": name,
           "passable_data_lower": lower, "passable_data_upper": upper})
}

fn tiles_file(lower: &[i64], upper: &[i64]) -> String {
    let rows = |layer: &[i64]| {
        layer
            .chunks(WIDTH)
            .map(|r| r.iter().map(|t| format!("{t:6}")).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "# {WIDTH}x{HEIGHT}\n# lower\n{}\n# upper\n{}\n",
        rows(lower),
        rows(upper)
    )
}

/// A Ditto dump in `<dir>/dump` with map 7 and ChipSet 2, and the game's
/// pictures in `<dir>/game`.
fn game(dir: &Path) -> (PathBuf, PathBuf) {
    let dump = dir.join("dump");
    let maps = dump.join("maps");
    let db = dump.join("db");
    std::fs::create_dir_all(&maps).unwrap();
    std::fs::create_dir_all(&db).unwrap();
    std::fs::write(
        dump.join("ditto.json"),
        json!({"ditto": 2, "view": "resolved"}).to_string(),
    )
    .unwrap();
    map_file(&maps.join("Map0007.json"), 2, &lower(), &upper());
    std::fs::write(
        db.join("chipsets.json"),
        json!([chipset_entry(2, "tiles")]).to_string(),
    )
    .unwrap();
    let pictures = dir.join("game");
    chipset_picture(&pictures, "Tiles.png", 0);
    (dump, pictures)
}

fn map_file(path: &Path, chipset: i64, lower: &[i64], upper: &[i64]) {
    std::fs::write(
        path,
        json!({"chipset_id": chipset, "width": WIDTH, "height": HEIGHT}).to_string(),
    )
    .unwrap();
    std::fs::write(path.with_extension("tiles"), tiles_file(lower, upper)).unwrap();
}

fn request(dir: &Path, body: Value) -> PathBuf {
    let path = dir.join("request.json");
    std::fs::write(&path, body.to_string()).unwrap();
    path
}

/// What a request file of these tests says: the map, the project's files
/// over the dump's, the cells baked into it, and the window's colours.
#[derive(serde::Deserialize)]
struct Asked {
    map: i32,
    map_files: BTreeMap<i32, PathBuf>,
    chipset_files: BTreeMap<i32, PathBuf>,
    baked: Vec<(usize, i16)>,
    window_colors: usize,
}

/// The layers of the map the request file `request` names, drawn and
/// converted as `map` does —with no substitutions: nothing is kept
/// apart—, their files written into `out`.
fn layers(dump: &Path, search: &[&Path], request: &Path, out: &Path) -> wally::Result<()> {
    let (asked, whose) = request::read(request)?;
    let asked: Asked = request::typed(&asked, &whose)?;
    let game = Game {
        data: dump.to_path_buf(),
        search_dirs: search.iter().map(|d| d.to_path_buf()).collect(),
        map_files: asked.map_files,
        chipset_files: asked.chipset_files,
        ..Game::default()
    };
    let request = LayersRequest {
        map: asked.map,
        baked: asked.baked,
        window_colors: asked.window_colors,
        ..LayersRequest::default()
    };
    let (drawn, mut converted) = stage_layers::draw_converted(&game, &request)?;
    let (passability, made) = stage_layers::blocks(&drawn, &mut converted, &BTreeSet::new())?;
    let files = stage_layers::files(&converted, drawn.panorama.as_ref(), &passability, &made)?;
    std::fs::create_dir_all(out).unwrap();
    for (name, bytes) in &files {
        std::fs::write(out.join(name), bytes).unwrap();
    }
    Ok(())
}

/// What the libraries make of this map, to hold the stage's files
/// against.
fn expected(chipset: &Path, lower: Vec<i64>, upper: Vec<i64>) -> wally::background::Converted {
    let (passable_lower, passable_upper) = passability();
    let map = Map {
        width: WIDTH,
        height: HEIGHT,
        lower_layer: lower,
        upper_layer: upper,
        passable_lower,
        passable_upper,
    };
    let atlas = Atlas::new(&picture::read_rm2k(chipset).unwrap());
    convert(&map.render(&atlas).unwrap(), 13).unwrap()
}

fn check(out: &Path, want: &wally::background::Converted) {
    assert_eq!(
        std::fs::read(out.join("background.bin")).unwrap(),
        want.background.tiles
    );
    assert_eq!(
        std::fs::read(out.join("above.bin")).unwrap(),
        want.above.tiles
    );
    assert_eq!(
        std::fs::read(out.join("above-cgram.bin")).unwrap(),
        want.above.cgram
    );
    let answer: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("layers.json")).unwrap()).unwrap();
    assert_eq!(answer["background"]["cgram"], json!(want.background.cgram));
    assert_eq!(
        answer["background"]["tilemap"],
        json!(want.background.tilemap)
    );
    assert_eq!(answer["above"]["tilemap"], json!(want.above.tilemap));
    assert_eq!(answer["above"]["first"], json!(want.above.first));
    let runs = answer["background"]["runs"].as_array().unwrap();
    assert_eq!(runs.len(), want.background.runs.len());
    for (run, wanted) in runs.iter().zip(&want.background.runs) {
        assert_eq!(run["family"], json!(wanted.family.name()));
        for (file, drawing) in run["drawings"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&wanted.drawings)
        {
            assert_eq!(
                &std::fs::read(out.join(file.as_str().unwrap())).unwrap(),
                drawing
            );
        }
    }
    let pictures: Vec<&str> = answer["pictures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    let wanted: Vec<&str> = want.pictures.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(pictures, wanted);
    // The blocks: one per cell, each block sixteen bytes of the table and
    // one of passability and one of terrain.
    let cells = answer["blocks"]["cells"].as_array().unwrap();
    assert_eq!(cells.len(), WIDTH * HEIGHT);
    let count = std::fs::read(out.join("block-passability.bin"))
        .unwrap()
        .len();
    assert_eq!(
        std::fs::read(out.join("blocks.bin")).unwrap().len(),
        16 * count
    );
    assert_eq!(
        std::fs::read(out.join("block-terrain.bin")).unwrap().len(),
        count
    );
    assert!(cells.iter().all(|c| (c.as_u64().unwrap() as usize) < count));
    assert_eq!(
        answer["passability"].as_array().unwrap().len(),
        WIDTH * HEIGHT
    );
    for p in answer["pictures"].as_array().unwrap() {
        let read = voodoo::image::read(&out.join(p["file"].as_str().unwrap())).unwrap();
        let decided = &want
            .pictures
            .iter()
            .find(|d| d.name == p["name"])
            .unwrap()
            .picture;
        assert_eq!(read.pixels, decided.pixels);
    }
}

#[test]
fn the_dumps_map_is_drawn_and_converted() {
    let dir = scratch("dump");
    let (dump, pictures) = game(&dir);
    let req = request(
        &dir,
        json!({"map": 7, "map_files": {}, "chipset_files": {}, "baked": [], "window_colors": 13}),
    );
    let out = dir.join("out");
    let done = layers(&dump, &[&dir.join("nowhere"), &pictures], &req, &out);
    assert!(done.is_ok(), "{:?}", done.err());
    let want = expected(&pictures.join("ChipSet/Tiles.png"), lower(), upper());
    assert!(!want.background.runs.is_empty(), "the map should animate");
    check(&out, &want);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_projects_map_and_chipset_win_over_the_dumps() {
    let dir = scratch("fork");
    let (dump, pictures) = game(&dir);
    // The project's map 7, drawn with a ChipSet only the project has, whose
    // picture is in a search directory that comes first.
    let mut changed = lower();
    changed.reverse();
    let forked = dir.join("fork").join("Map0007.json");
    std::fs::create_dir_all(forked.parent().unwrap()).unwrap();
    map_file(&forked, 53, &changed, &upper());
    let added = dir.join("fork").join("0053.json");
    std::fs::write(
        &added,
        json!({"chipset": chipset_entry(53, "Other")}).to_string(),
    )
    .unwrap();
    let built = dir.join("built");
    chipset_picture(&built, "other.png", 11);
    let req = request(
        &dir,
        json!({"map": 7, "map_files": {"7": forked}, "chipset_files": {"53": added},
               "baked": [], "window_colors": 13}),
    );
    let out = dir.join("out");
    let done = layers(&dump, &[&built, &pictures], &req, &out);
    assert!(done.is_ok(), "{:?}", done.err());
    check(
        &out,
        &expected(&built.join("ChipSet/other.png"), changed, upper()),
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_baked_cell_is_painted_into_the_upper_layer() {
    let dir = scratch("baked");
    let (dump, pictures) = game(&dir);
    let req = request(
        &dir,
        json!({"map": 7, "map_files": {}, "chipset_files": {},
               "baked": [[3, 10004], [8, 10006]], "window_colors": 13}),
    );
    let out = dir.join("out");
    let done = layers(&dump, &[&pictures], &req, &out);
    assert!(done.is_ok(), "{:?}", done.err());
    let mut baked = upper();
    baked[3] = 10004;
    baked[8] = 10006;
    check(
        &out,
        &expected(&pictures.join("ChipSet/Tiles.png"), lower(), baked),
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_cannot_be_done_is_an_answer_and_a_wrong_call_is_misuse() {
    let dir = scratch("errors");
    let (dump, pictures) = game(&dir);
    let out = dir.join("out");
    let plain =
        json!({"map": 7, "map_files": {}, "chipset_files": {}, "baked": [], "window_colors": 13});

    // No picture for the ChipSet anywhere.
    let req = request(&dir, plain.clone());
    let done = layers(&dump, &[&dir.join("nowhere")], &req, &out);
    assert!(
        matches!(&done, Err(Bad::Answer(m)) if m.contains("chipset of map 7")),
        "{done:?}"
    );

    // A ChipSet the project adds that the dump already has.
    let added = dir.join("0002.json");
    std::fs::write(
        &added,
        json!({"chipset": chipset_entry(2, "tiles")}).to_string(),
    )
    .unwrap();
    let mut both = plain.clone();
    both["chipset_files"] = json!({"2": added});
    let done = layers(&dump, &[&pictures], &request(&dir, both), &out);
    assert!(
        matches!(&done, Err(Bad::Answer(m)) if m.contains("does not replace")),
        "{done:?}"
    );

    // A baked cell past the map.
    let mut past = plain.clone();
    past["baked"] = json!([[WIDTH * HEIGHT, 10001]]);
    let done = layers(&dump, &[&pictures], &request(&dir, past), &out);
    assert!(matches!(done, Err(Bad::Answer(_))), "{done:?}");

    // A request without what it has to say.
    let done = layers(&dump, &[&pictures], &request(&dir, json!({"map": 7})), &out);
    assert!(matches!(done, Err(Bad::Answer(_))), "{done:?}");

    // No request file.
    let done = layers(&dump, &[&pictures], &dir.join("missing.json"), &out);
    assert!(matches!(done, Err(Bad::Usage(_))), "{done:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
