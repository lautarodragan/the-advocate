//! The game's images in the project's dump: copied there by `advocate
//! import`, and read from there alone by every tool after
//! `Environment::unpack`.

use std::fs;
use std::path::{Path, PathBuf};

use rm2k_project::environment::Environment;
use rm2k_project::{images, Project};

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("images")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn project(dir: &Path) -> Project {
    Project::from_text(dir, "[paths]\ndata = \"data\"\n").unwrap()
}

fn listing(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| !n.starts_with('.'))
        .collect();
    out.sort();
    out
}

/// A game below `dir`, with images, music and its files.
fn game(dir: &Path) -> PathBuf {
    let game = dir.join("game");
    write(&game.join("RPG_RT.ldb"), "database");
    write(&game.join("picture/Menu.bmp"), "theirs, as a BMP");
    write(&game.join("picture/Thumbs.db"), "Windows'");
    write(&game.join("CharSet/Hero.png"), "hero");
    write(&game.join("Panorama/Sky.XYZ"), "RM2k's own");
    write(&game.join("Music/Song.mid"), "song");
    game
}

#[test]
fn import_copies_the_image_folders_as_the_game_spells_them() {
    let dir = scratch("import");
    let game = game(&dir);
    let data = dir.join("data");
    // A folder of another import, in another case: it goes, whole.
    write(&data.join("PICTURE/Left.png"), "left over");
    write(&data.join("README.md"), "the dump's own");
    let written = images::import(&game, &data).unwrap();
    assert_eq!(written.len(), 3);
    assert_eq!(
        listing(&data),
        ["CharSet", "Panorama", "README.md", "picture"]
    );
    // Only what RM2k reads as an image, `.xyz` too; no music.
    assert_eq!(listing(&data.join("picture")), ["Menu.bmp"]);
    assert_eq!(read(&data.join("Panorama/Sky.XYZ")), "RM2k's own");
    assert_eq!(read(&data.join("CharSet/Hero.png")), "hero");
}

#[test]
fn the_build_reads_the_images_of_the_dump_and_the_rest_of_the_game() {
    let dir = scratch("game");
    let game = game(&dir);
    let data = dir.join("data");
    images::import(&game, &data).unwrap();
    // The port edits its dump: one replaced, one added, one deleted.
    fs::remove_file(data.join("picture/Menu.bmp")).unwrap();
    write(&data.join("picture/Menu.png"), "ours");
    write(&data.join("System/Box.png"), "a new one");
    fs::remove_file(data.join("CharSet/Hero.png")).unwrap();

    let mut e = Environment::default();
    e.set("game_dir", &game);
    e.unpack(&project(&dir)).unwrap();
    let built = e.game().unwrap().to_path_buf();
    assert!(built.starts_with(dir.join("build/cache/game")));
    assert!(images::is_built(&built));
    assert_eq!(
        listing(&built),
        ["Music", "Panorama", "RPG_RT.ldb", "System", "picture"]
    );
    // The game's own images are not there at all: only the dump's.
    assert_eq!(listing(&built.join("picture")), ["Menu.png"]);
    assert_eq!(read(&built.join("picture/Menu.png")), "ours");
    assert_eq!(read(&built.join("System/Box.png")), "a new one");
    assert_eq!(read(&built.join("Music/Song.mid")), "song");
    // The tools it runs get the directory, and keep it as it comes.
    let flags = e.as_flags(&["game_dir"]);
    let mut again = Environment::default();
    again.set("game_dir", Path::new(&flags[1]));
    again.unpack(&project(&dir)).unwrap();
    assert_eq!(again.game().unwrap(), built);

    // Named by the dump's images: an edit is another directory.
    write(&data.join("picture/Menu.png"), "ours, retouched");
    let mut edited = Environment::default();
    edited.set("game_dir", &game);
    edited.unpack(&project(&dir)).unwrap();
    assert_ne!(edited.game().unwrap(), built);
    assert_eq!(
        read(&edited.game().unwrap().join("picture/Menu.png")),
        "ours, retouched"
    );
    assert_eq!(read(&built.join("picture/Menu.png")), "ours");
}

#[test]
fn a_dump_without_images_is_refused_when_the_game_has_them() {
    let dir = scratch("refused");
    let game = game(&dir);
    write(&dir.join("data/db/system.json"), "{}");
    let mut e = Environment::default();
    e.set("game_dir", &game);
    let error = e.unpack(&project(&dir)).unwrap_err().to_string();
    assert!(error.contains("the dump has no images"), "{error}");
}
