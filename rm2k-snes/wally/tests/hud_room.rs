//! The room of what the project's `[graphics] hud` names, against the
//! pictures the map shows: which of them give way.

use rm2k_render::{picture, Picture};
use serde_json::json;
use std::path::PathBuf;
use wally::map::{convert, MapRequest, PictureAsked};
use wally::sprites::extras::Image;
use wally::Game;

const MAP: i32 = 7;

/// A game of one map of one screen with nothing on it but the hero, in a
/// folder of its own.
fn game(name: &str) -> (PathBuf, Game) {
    let dir = std::env::temp_dir().join(format!("wally-hud-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (maps, db, art) = (dir.join("dump/maps"), dir.join("dump/db"), dir.join("game"));
    for d in [&maps, &db, &art.join("ChipSet"), &art.join("CharSet")] {
        std::fs::create_dir_all(d).unwrap();
    }
    let put = |path: PathBuf, text: String| std::fs::write(path, text).unwrap();
    put(
        dir.join("dump/ditto.json"),
        json!({"ditto": 2, "view": "resolved"}).to_string(),
    );
    put(
        dir.join("dump/maps.json"),
        json!({"maps": [], "start": {"party_map_id": MAP, "party_x": 1, "party_y": 1}}).to_string(),
    );
    put(
        db.join("actors.json"),
        json!([{"id": 1, "character_name": "Hero", "character_index": 0}]).to_string(),
    );
    put(db.join("commonevents.json"), "[]".to_string());
    put(
        maps.join("Map0007.json"),
        json!({"chipset_id": 1, "width": 20, "height": 15, "events": []}).to_string(),
    );
    let rows = |tile: i32| vec![format!("{tile:6}").repeat(20); 15].join("\n");
    put(
        maps.join("Map0007.tiles"),
        format!(
            "# 20x15\n# lower\n{}\n# upper\n{}\n",
            rows(5000),
            rows(10000)
        ),
    );
    put(
        db.join("chipsets.json"),
        json!([{"id": 1, "chipset_name": "Nothing",
                "passable_data_lower": vec![15; 162],
                "passable_data_upper": vec![15; 144]}])
        .to_string(),
    );
    picture::write_png(
        &art.join("ChipSet/Nothing.png"),
        &Picture::transparent(480, 256),
    )
    .unwrap();
    let mut hero = Picture::transparent(288, 256);
    for px in hero.rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&[248, 0, 0, 255]);
    }
    picture::write_png(&art.join("CharSet/Hero.png"), &hero).unwrap();
    let game = Game {
        data: dir.join("dump"),
        search_dirs: vec![art],
        ..Game::default()
    };
    (dir, game)
}

fn asked(name: &str, palettes: usize) -> Option<PictureAsked> {
    Some(PictureAsked {
        name: name.to_string(),
        objects: 1,
        palettes,
        image: Image {
            tiles: 64,
            ..Image::default()
        },
        ..PictureAsked::default()
    })
}

/// A map with a picture of its own, a still one that comes and goes over it
/// and one of a common event's, which all fit together but leave the `hud` no
/// palette: only the common event's give way, and the still one stays.
#[test]
fn the_still_pictures_stay_where_only_the_common_events_give_way() {
    let (dir, game) = game("stills");
    let request = MapRequest {
        map: MAP,
        window_colors: 13,
        leaders: vec![1],
        layouts: vec![(512, 512, 128)],
        picture: asked("Own, Theirs", 3),
        picture_own: Some(asked("Own", 1)),
        picture_tries: vec![
            asked("Own, Still, Theirs", 4).unwrap(),
            asked("Own, Still", 2).unwrap(),
        ],
        hud: Some((64, 5)),
        ..MapRequest::default()
    };
    let without = convert(
        &game,
        &MapRequest {
            hud: None,
            ..request.clone()
        },
    )
    .unwrap();
    assert_eq!(without.pictures_tried, Some(0), "all of them fit");
    let done = convert(&game, &request).unwrap();
    assert!(done.objects.as_ref().unwrap().hud.is_some());
    assert_eq!((done.pictures_tried, done.own_pictures), (Some(1), false));
    std::fs::remove_dir_all(dir).unwrap();
}
