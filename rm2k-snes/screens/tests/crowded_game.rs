//! The screens of a small game made to crowd them.
//!
//! The game is in `tests/game/`: a dump with eight actors —seven with a
//! face, one of them with more colours than a palette holds, and as many
//! faces as the slot screen has palettes—, twelve items of every kind the screens treat
//! apart, the terms with a greeting that takes two lines and a command with
//! a leading space, two maps' worth of message boxes; and its System and
//! FaceSet, made by formula.
//!
//!
//! **The paths they guard**: what a game's build does not reach, or does
//! not say. A Blurred Line's suite holds the console's screens —menu,
//! items, target, slots, equipment, shop, End Game, title— and the message
//! window against its goldens; what is here is what
//! that game does not have: names that do not fit, a slot screen with a
//! face slot for every palette, a bank that runs out of room, the System and the faces
//! found in the RTP, and the windows' geometry.

use rm2k_snes_screens::checks::Vram;
use rm2k_snes_screens::convert::{self, Request};
use rm2k_snes_screens::status::{Commands, Says, Status, Words};
use rm2k_snes_screens::{boxes, Game};
use std::path::PathBuf;

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/game")
}

fn game() -> Game {
    Game::from_dump(&here().join("dump"), &here().join("pictures")).unwrap()
}

/// The layouts of a real cartridge's BG1 banks.
fn vram() -> Vram {
    Vram {
        slot_vram: 0x2000,
        slot_map: 0x3C00,
        bg1_banks: vec![
            ("WINDOW".into(), 0x1000, 0x5000),
            ("WINDOW_BG".into(), 0x1000, 0x5000),
        ],
    }
}

/// What the conversion says of the small game: how full the menu's bank
/// is and how many face slots each screen gets —seven faces, one per
/// slot: none is drawn with another's palette since 2026-12-14—, the two
/// names cut and the shop's pool.
#[test]
fn what_a_crowded_game_is_told() {
    let request = Request {
        slots: 4,
        actors: (1..=8).collect(),
        items: (1..=12).collect(),
        title: true,
        cgram_reserved: 9,
        letters: Vec::new(),
        screen_letters: Vec::new(),
        vram: vram(),
        menus: Vec::new(),
        menu_context: Default::default(),
        text_rows: None,
        names: Vec::new(),
        typed: Vec::new(),
        actor_faces: Vec::new(),
        debug: false,
        maps: Vec::new(),
        slot_text_last: false,
        commands: Default::default(),
    };
    let answer = convert::convert(&game(), &request).unwrap();
    // And the answer reads back as what was written: the emission takes it
    // through these same types, and a field one side flattens or leaves
    // out has to come back the same.
    let written = serde_json::to_value(&answer).unwrap();
    let read: rm2k_snes_screens::answer::Answer = serde_json::from_value(written.clone()).unwrap();
    assert_eq!(serde_json::to_value(&read).unwrap(), written);
    assert_eq!(
        answer.says,
        [
            "  menu bank: 192 tiles of 448, each screen's text apart; the composed names ask for 90 \
             of the 188 the menu leaves and 80 of the 92 the slot screen does; face slots: 4 on the \
             menu and 7 on the slot screen, for 7 different faces",
            "  WARNING, 1 actor names in the menu don't fit in 13 cells (104 px) and are cut: \
             \"Bobby-Longname\" 84 px, shows \"Bobby-Longnam\"",
            "  WARNING, 1 leader names in the slot screen don't fit in 13 cells (104 px) and are cut: \
             \"Bobby-Longname\" 84 px, shows \"Bobby-Longnam\"",
            "  shop text: its lists ask for 127 pairs of tiles at most, of the 191 of the pool",
            "  item text: its busiest list asks for 139 pairs of tiles at most, of the 365 the item \
             and equipment screens have —173 below their windows and 192 of the map's—: items 1, \
             2, 3, 4, 6, 7, 8, 9, 11, 12, at 99, with the description of 3",
            "  battle windows: 34 tiles of 192, 4 colours of 16, 224 words of bars",
            "  skills screen: 16 tiles of windows, and a page asks for 0 pairs of tiles at most, of \
             the 447 of its pool"
        ]
    );
}

/// A game that uses the RTP's System and faces does not ship them: they
/// are looked for in the RTP after the game's folder, and in any case, as
/// RPG_RT finds them on Windows.
#[test]
fn the_system_and_the_faces_come_from_the_rtp_too() {
    let tmp = std::env::temp_dir().join(format!("screens-rtp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let (empty, rtp) = (tmp.join("game"), tmp.join("rtp"));
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(rtp.join("system")).unwrap();
    std::fs::create_dir_all(rtp.join("FACESET")).unwrap();
    std::fs::copy(
        here().join("pictures/System/Skin.png"),
        rtp.join("system/SKIN.PNG"),
    )
    .unwrap();
    std::fs::copy(
        here().join("pictures/FaceSet/Faces.png"),
        rtp.join("FACESET/faces.png"),
    )
    .unwrap();
    let from_game = game();
    let mut game = Game::from_dump(&here().join("dump"), &empty).unwrap();
    assert!(game.skin().is_err(), "without the RTP there is no System");
    game.rtp_dir = Some(rtp);
    assert_eq!(
        game.skin().unwrap().picture.rgba,
        from_game.skin().unwrap().picture.rgba
    );
    assert_eq!(
        game.face(1).unwrap().unwrap().rgba,
        from_game.face(1).unwrap().unwrap().rgba
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

/// The skills screen's windows: they fit, the
/// tilemap is a whole screen, and each of the sixteen places has its bar as
/// two half rows that differ from the arrangement's.
#[test]
fn the_skills_screen_windows_fit() {
    let skin = game().skin().unwrap();
    let windows = rm2k_snes_screens::skills::screen(&skin).unwrap();
    let tiles = windows.tiles.len();
    assert!(tiles > 0 && tiles <= rm2k_snes_screens::skills::SK_TILES_MAX);
    let map = &windows.map;
    assert_eq!(map.len(), 32 * 28);
    let bars = &windows.bars;
    assert_eq!(bars.len(), 16 * 2 * 16);
    for (p, bar) in bars.chunks(32).enumerate() {
        let row0 = 11 + 2 * (p / 2);
        let col0 = 16 * (p % 2);
        let under: Vec<u16> = (0..2)
            .flat_map(|r| map[(row0 + r) * 32 + col0..(row0 + r) * 32 + col0 + 16].to_vec())
            .collect();
        assert_ne!(bar, under.as_slice(), "the bar on place {p} draws nothing");
    }
}

/// The battle's windows of the small game: every layout's band, its bars
/// and the description's window, in the tiles and colours they have.
#[test]
fn the_battle_windows_fit() {
    let skin = game().skin().unwrap();
    let windows = rm2k_snes_screens::battle::battle_windows(&skin).unwrap();
    let tiles = windows.tiles.len();
    assert!(tiles > 0 && tiles <= rm2k_snes_screens::battle::BATTLE_WINDOW_TILES_MAX);
    assert_eq!(windows.band.len(), 3);
    assert!(windows.band.iter().all(|b| b.len() == 12 * 32));
    assert_eq!(windows.help.len(), 4 * 32);
    // Every bar draws something, inside the band.
    for b in windows.bars.iter().flatten().flatten() {
        assert!(b[0] >= 16 && b[0] + b[2] <= 28 && b[3] > 0, "{b:?}");
    }
}

#[test]
fn names_that_do_not_fit_in_the_bank_are_refused() {
    // The names are composed, each in tiles of its own: a save in each of
    // many slots asks for one name per slot, and the bank's free tiles run
    // out before its rows do.
    let request = Request {
        slots: 24,
        actors: (1..=8).collect(),
        items: (1..=12).collect(),
        title: true,
        cgram_reserved: 9,
        letters: Vec::new(),
        screen_letters: Vec::new(),
        vram: vram(),
        menus: Vec::new(),
        menu_context: Default::default(),
        text_rows: None,
        names: Vec::new(),
        typed: Vec::new(),
        actor_faces: Vec::new(),
        debug: false,
        maps: Vec::new(),
        slot_text_last: false,
        commands: Default::default(),
    };
    let bad = convert::convert(&game(), &request).unwrap_err();
    assert!(
        bad.message().contains("has no room for the composed names"),
        "{}",
        bad.message()
    );
}

/// The two maps' boxes and the common events', in one table.
#[test]
fn the_boxes_of_the_maps_and_the_common_events() {
    let table = boxes::table(
        &here().join("dump"),
        &rm2k_snes_text::refit::Measure::columns(39),
        4,
    )
    .unwrap();
    assert_eq!(table.len(), 4);
}

/// The status and the order screens of a menu that has their commands:
/// where each label goes, the class only in a 2003 game, and a term too
/// long for its place in its short form.
#[test]
fn the_status_and_the_order_screens() {
    let mut game = game();
    game.terms.level = "Level".into();
    game.terms.health_points = "Health Points".into();
    game.terms.spirit_points = "Soul".into();
    game.actors.get_mut(&1).unwrap().title = "Smith".into();
    game.actors.get_mut(&1).unwrap().class_id = 2;
    game.classes.insert(2, "Dwarf".into());
    let request = Request {
        slots: 4,
        actors: (1..=8).collect(),
        items: (1..=12).collect(),
        cgram_reserved: 9,
        vram: vram(),
        commands: Commands {
            status: Some("Status".into()),
            order: Some("Order".into()),
            words: Words::default(),
        },
        ..Default::default()
    };
    let answer = convert::convert(&game, &request).unwrap();
    // The menu has the two, after the five.
    assert_eq!(answer.slots.menu.options.len(), 7);
    let status = answer.status_screen.unwrap();
    let said = |status: &Status| -> Vec<(usize, usize, String)> {
        let text = |says: &Says| match says {
            Says::Text(text) => text.clone(),
            other => format!("{other:?}"),
        };
        let labels = status.labels.iter();
        labels.map(|l| (l.row, l.col, text(&l.says))).collect()
    };
    let names = |status: &Status| -> Vec<String> {
        let mut out = said(status);
        out.retain(|l| l.1 == 1 && l.0 < 16);
        out.into_iter().map(|l| l.2).collect()
    };
    assert_eq!(names(&status), ["Name", "Title", "Condition"]);
    let points: Vec<String> = said(&status)
        .into_iter()
        .filter(|l| l.1 == 18 && l.0 < 7)
        .map(|l| l.2)
        .collect();
    assert_eq!(points, ["HP", "Soul", "Ex"]);
    // The condition's label is the longest, and what it says starts past it
    // and a space; the others' in a column of their own.
    let col = |name: &str| status.places[name] / 2 % 32;
    assert!(col("ST_NAME_POS") == col("ST_TITLE_POS"));
    assert!(col("ST_STATE_POS") > col("ST_NAME_POS"));
    let width = game.font.width("Condition ");
    assert!(col("ST_STATE_POS") * 8 >= 8 + 1 + width);
    assert!(!status.class && status.classes.is_empty());
    assert_eq!(status.titles[&1], "Smith");
    // Its tilemap whole, and the order screen's with its cursors' rows: two
    // per member, and the question's window twice.
    assert_eq!(status.windows.map.len(), 32 * 28);
    let order = answer.order_screen.unwrap();
    assert_eq!(order.windows.map.len(), 32 * (28 + 4 * 2 + 2 * 6));

    game.system.ldb_id = 2003;
    let answer = convert::convert(&game, &request).unwrap();
    let status = answer.status_screen.unwrap();
    assert_eq!(names(&status), ["Name", "Class", "Title", "Condition"]);
    assert_eq!(status.classes[&1], "Dwarf");
    assert!(status.places["ST_CLASS_POS"] < status.places["ST_TITLE_POS"]);
}
