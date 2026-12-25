//! A System whose windows have a gradient behind a frame that lets it
//! through: Book of Three's, Frozen World's, Vampires Dawn's. Stretched as
//! RM2k stretches it, every row of the gradient is a cell of its own, and
//! until 2026-10-11 that stopped the game —"the window needs 266 tiles —26
//! of its frame and its arrow— and the bank has 256", "the actor choice's
//! windows are 96 8bpp tiles and reach $4C00"—. Now the message window's
//! frame shows the gradient in bands, and the screens that cut their
//! windows into a bank merge their cells that show the least until it holds
//! them.

use rm2k_render::picture::{self, Picture};
use rm2k_rules::system::{BACKGROUND, EDGE, FRAME, PIECE};
use rm2k_snes_screens::checks::Vram;
use rm2k_snes_screens::convert::{self, Request};
use rm2k_snes_screens::Game;
use std::path::PathBuf;

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/game")
}

/// The small game's System, with a gradient of reds by row as its
/// background, and the inner half of each edge of the frame see-through.
fn gradient_system() -> Picture {
    let game = Game::from_dump(&here().join("dump"), &here().join("pictures")).unwrap();
    let mut system = game.skin().unwrap().picture;
    let width = system.width;
    let at = |x: i32, y: i32| (y as usize * width + x as usize) * 4;
    for y in 0..PIECE {
        for x in 0..PIECE {
            let p = at(BACKGROUND.0 + x, BACKGROUND.1 + y);
            system.rgba[p..p + 4].copy_from_slice(&[(y * 8) as u8, 40, 80, 255]);
        }
    }
    for y in 0..PIECE {
        for x in 0..PIECE {
            let inner = |v: i32| {
                (EDGE / 2..EDGE).contains(&v) || (PIECE - EDGE..PIECE - EDGE / 2).contains(&v)
            };
            let corner = !(EDGE..PIECE - EDGE).contains(&x) && !(EDGE..PIECE - EDGE).contains(&y);
            if !corner && (inner(x) || inner(y)) {
                let p = at(FRAME.0 + x, FRAME.1 + y);
                system.rgba[p + 3] = 0;
            }
        }
    }
    system
}

fn game_with(system: &Picture, name: &str) -> Game {
    let path = std::env::temp_dir().join(format!(
        "rm2k-snes-screens-{}-{name}.png",
        std::process::id()
    ));
    picture::write_png(&path, system).unwrap();
    let mut game = Game::from_dump(&here().join("dump"), &here().join("pictures")).unwrap();
    game.use_system(path.to_str().unwrap());
    game
}

fn request() -> Request {
    Request {
        slots: 4,
        actors: (1..=8).collect(),
        items: (1..=12).collect(),
        title: false,
        cgram_reserved: 16,
        letters: Vec::new(),
        screen_letters: Vec::new(),
        vram: Vram {
            slot_vram: 0x2000,
            slot_map: 0x3C00,
            bg1_banks: vec![("WINDOW".into(), 0x1000, 0x4C00)],
        },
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
    }
}

#[test]
fn a_gradient_behind_the_frame_fits_every_bank() {
    let game = game_with(&gradient_system(), "fits");
    let answer = convert::convert(&game, &request()).unwrap();
    let says: Vec<&str> = answer.says.iter().map(String::as_str).collect();
    assert!(
        says.iter()
            .any(|s| s.contains("WARNING") && s.contains("the message window's frame")),
        "the message window's frame should have been fused: {says:#?}"
    );
    // The actor choice's were fused too until 2026-11-02, when its windows
    // became the item's line alone, 32 lines: its cells fit the bank as
    // they are.
    assert!(
        !says
            .iter()
            .any(|s| s.contains("the actor choice's windows")),
        "the actor choice's window should fit without fusing: {says:#?}"
    );
    // The frame and the arrow, before the text area's 240.
    assert!(answer.window.system.base <= 16);
    // And the same System gives the same cartridge.
    let again = convert::convert(&game, &request()).unwrap();
    assert_eq!(
        serde_json::to_value(again).unwrap(),
        serde_json::to_value(&answer).unwrap()
    );
}

/// `[windows.background]`: the same System over one colour fuses nothing,
/// and every window's background is that colour, one entry of the palette.
#[test]
fn over_one_colour_the_same_system_fuses_nothing() {
    let mut game = game_with(&gradient_system(), "flat");
    game.use_window_background("#102030").unwrap();
    let answer = convert::convert(&game, &request()).unwrap();
    let says: Vec<&str> = answer.says.iter().map(String::as_str).collect();
    let fused = |s: &&str| s.contains("as RM2k draws them") || s.contains("frame and arrow took");
    assert!(
        !says.iter().any(fused),
        "nothing should be fused: {says:#?}"
    );
    let skin = game.skin().unwrap();
    let inside = skin.window_background(40, 24);
    assert!(inside
        .rgba
        .chunks_exact(4)
        .all(|p| p == [0x10, 0x20, 0x30, 255]));
    // The frame is the System's still: it is not the colour.
    let window = skin.window(40, 24);
    assert_ne!(&window.rgba[..4], &[0x10, 0x20, 0x30, 255]);
}

#[test]
fn a_window_background_that_is_not_a_colour_is_refused() {
    let mut game = game_with(&gradient_system(), "bad");
    assert!(game.use_window_background("102030").is_err());
    assert!(game.use_window_background("#10203").is_err());
}

/// The item and equipment windows give way only to the text that does not
/// fit past their bank: the runtime gives those two screens
/// `ITEM_MORE_PAIRS` of the map's besides —`items_pool`—, and until
/// 2026-11-02 their windows were redrawn as if the bank were all the text
/// had. Zounds' were, with 16 tiles of their 25.
#[test]
fn the_item_windows_give_way_only_to_text_past_the_more_pairs() {
    use rm2k_snes_screens::checks::ITEM_MORE_PAIRS;
    use rm2k_snes_screens::fit::{skin_for, Screen, ITEMS_TILES_MAX};
    let game = game_with(&gradient_system(), "items");
    let skin = game.skin().unwrap();
    let fused = |text| skin_for(&game, &skin, Screen::Items, text).unwrap().1;
    // With room for one tile, they say how many they take.
    let (tiles, max) = fused(ITEM_MORE_PAIRS + ITEMS_TILES_MAX - 1).unwrap();
    assert_eq!(max, 1);
    assert!(tiles > 1 && tiles <= ITEMS_TILES_MAX);
    assert_eq!(fused(ITEM_MORE_PAIRS), None);
    assert_eq!(fused(ITEM_MORE_PAIRS + ITEMS_TILES_MAX - tiles), None);
    assert_eq!(
        fused(ITEM_MORE_PAIRS + ITEMS_TILES_MAX - tiles + 1),
        Some((tiles, tiles - 1))
    );
}

/// The name screen, only for a game whose player types a name. Over a flat
/// System every place of the keyboard shares the cursor's cells; over a
/// gradient each row has its own, and the windows are redrawn until their
/// bank holds them.
#[test]
fn the_name_screen_keeps_a_cursors_cells_once() {
    let mut typed = request();
    typed.typed = vec![1];
    let flat = Game::from_dump(&here().join("dump"), &here().join("pictures")).unwrap();
    assert!(convert::convert(&flat, &request())
        .unwrap()
        .name_screen
        .is_none());
    let screen = convert::convert(&flat, &typed)
        .unwrap()
        .name_screen
        .unwrap();
    // Ninety places and twelve letters. A letter's cursor is three cells by
    // two, on whole cells: the one of `A`, and `b`'s, a row below and six
    // places on, differ only in where they go.
    assert_eq!(screen.bars.len(), 90 + 12);
    let (a, b) = (&screen.bars[0], &screen.bars[16]);
    assert_eq!((a.cell, a.width), (9 * 32, 3));
    assert_eq!((b.cell, b.width), (11 * 32 + 19, 3));
    // Each cursor is over the windows and not what is there without it.
    for bar in &screen.bars {
        let under = &screen.map[bar.cell..bar.cell + bar.width];
        let over = &screen.patches[bar.patch..bar.patch + bar.width];
        assert_ne!(under, over);
    }
    let gradient = game_with(&gradient_system(), "names");
    let redrawn = convert::convert(&gradient, &typed)
        .unwrap()
        .name_screen
        .unwrap();
    assert!(redrawn.tiles.len() <= rm2k_snes_screens::fit::SHOP_TILES_MAX);
    assert!(redrawn.patches.len() > screen.patches.len());
}
