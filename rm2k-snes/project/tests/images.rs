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
    Project::from_text(dir, "").unwrap()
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

/// A 2x1 `.xyz` with the indices 0 and `index`. Its zlib stream is made by
/// hand, one stored block, so that this needs no zlib of its own.
fn xyz(index: u8) -> Vec<u8> {
    let mut data: Vec<u8> = (0..=255u8).flat_map(|i| [i, 0, 255 - i]).collect();
    data.extend([0, index]);
    let (mut a, mut b) = (1u32, 0u32);
    for byte in &data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    let length = data.len() as u16;
    let mut out = b"XYZ1\x02\x00\x01\x00\x78\x01\x01".to_vec();
    out.extend(length.to_le_bytes());
    out.extend((!length).to_le_bytes());
    out.extend(data);
    out.extend((b << 16 | a).to_be_bytes());
    out
}

fn as_png(xyz: &[u8]) -> Vec<u8> {
    rm2k_xyz::Xyz::read(xyz).unwrap().to_png().unwrap()
}

/// A game below `dir`, with images, music and its files.
fn game(dir: &Path) -> PathBuf {
    let game = dir.join("game");
    write(&game.join("RPG_RT.ldb"), "database");
    write(&game.join("picture/Menu.bmp"), "theirs, as a BMP");
    write(&game.join("picture/Thumbs.db"), "Windows'");
    write(&game.join("CharSet/Hero.png"), "hero");
    fs::create_dir_all(game.join("Panorama")).unwrap();
    fs::write(game.join("Panorama/Sky.XYZ"), xyz(3)).unwrap();
    write(&game.join("Music/Song.mid"), "song");
    game
}

#[test]
fn import_brings_the_image_folders_as_the_game_spells_them() {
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
    // Only what RM2k reads as an image; no music.
    assert_eq!(listing(&data.join("picture")), ["Menu.bmp"]);
    assert_eq!(read(&data.join("CharSet/Hero.png")), "hero");
    // The `.xyz` is its PNG, and is not there itself.
    assert_eq!(listing(&data.join("Panorama")), ["Sky.png"]);
    assert_eq!(
        fs::read(data.join("Panorama/Sky.png")).unwrap(),
        as_png(&xyz(3))
    );
}

/// Of the images with one name, the dump gets the one RM2k shows: it looks
/// for a `.bmp`, then a `.png`, then an `.xyz`, without regard to case.
#[test]
fn import_takes_the_image_rm2k_finds_first() {
    let dir = scratch("first");
    let game = dir.join("game");
    write(&game.join("Picture/All.png"), "png");
    write(&game.join("Picture/ALL.BMP"), "bmp");
    // Not read, so what is wrong with them does not matter.
    write(&game.join("Picture/all.xyz"), "damaged");
    write(&game.join("Picture/Two.XYZ"), "damaged");
    write(&game.join("Picture/two.png"), "png");
    // The same name in another folder is another image.
    write(&game.join("Title/Two.bmp"), "title");
    let data = dir.join("data");
    images::import(&game, &data).unwrap();
    assert_eq!(listing(&data.join("Picture")), ["ALL.BMP", "two.png"]);
    assert_eq!(listing(&data.join("Title")), ["Two.bmp"]);
}

#[test]
fn a_damaged_xyz_stops_the_import_with_its_name() {
    let dir = scratch("damaged");
    let game = dir.join("game");
    write(&game.join("Picture/Broken.xyz"), "XYZ1");
    let error = images::import(&game, &dir.join("data"))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Picture/Broken.xyz: a damaged XYZ image"),
        "{error}"
    );
}

/// Export is import's way back: the game's image folders end up holding the
/// dump's images and nothing else, so importing the game again gives the
/// dump back —an `.xyz` that is a PNG in the dump and a folder in another case
/// included—, and what is not an image stays.
#[test]
fn export_leaves_the_game_s_images_as_the_dump_has_them() {
    let dir = scratch("export");
    let game = game(&dir);
    let data = dir.join("data");
    images::import(&game, &data).unwrap();
    // The port's edits: a new picture in the dump's own spelling of the
    // folder, the hero repainted.
    fs::rename(data.join("picture"), data.join("Picture")).unwrap();
    write(&data.join("Picture/Title.png"), "new");
    write(&data.join("CharSet/Hero.png"), "repainted");

    let done = images::export(&data, &game).unwrap();
    assert_eq!(done.written.len(), 4);
    let removed: Vec<String> = done
        .removed
        .iter()
        .map(|p| p.strip_prefix(&game).unwrap().display().to_string())
        .collect();
    assert_eq!(removed, ["Panorama/Sky.XYZ"]);
    assert_eq!(
        listing(&game),
        ["CharSet", "Music", "Panorama", "Picture", "RPG_RT.ldb"]
    );
    assert_eq!(
        listing(&game.join("Picture")),
        ["Menu.bmp", "Thumbs.db", "Title.png"]
    );
    assert_eq!(read(&game.join("CharSet/Hero.png")), "repainted");
    assert_eq!(read(&game.join("Music/Song.mid")), "song");

    let again = dir.join("again");
    images::import(&game, &again).unwrap();
    for (folder, file) in [
        ("Panorama", "Sky.png"),
        ("Picture", "Menu.bmp"),
        ("Picture", "Title.png"),
        ("CharSet", "Hero.png"),
    ] {
        assert_eq!(
            fs::read(again.join(folder).join(file)).unwrap(),
            fs::read(data.join(folder).join(file)).unwrap()
        );
    }
    assert_eq!(listing(&again), ["CharSet", "Panorama", "Picture"]);
    assert_eq!(listing(&again.join("Panorama")), ["Sky.png"]);
}

/// A game on a disk that marks every file executable —a CIFS or FAT mount,
/// a zip some extractor unpacked so— does not hand that mode to the dump,
/// nor the dump to a game: git would see a mode change on every image of a
/// port. What either side writes is a new file, with the mode any new file
/// gets.
#[cfg(unix)]
#[test]
fn import_and_export_do_not_copy_the_execute_bit() {
    use std::os::unix::fs::PermissionsExt;
    let executable = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o111 != 0;
    let dir = scratch("modes");
    let game = game(&dir);
    let hero = game.join("CharSet/Hero.png");
    fs::set_permissions(&hero, fs::Permissions::from_mode(0o755)).unwrap();
    let data = dir.join("data");
    images::import(&game, &data).unwrap();
    assert!(!executable(&data.join("CharSet/Hero.png")));

    fs::set_permissions(
        data.join("CharSet/Hero.png"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let other = dir.join("other");
    images::export(&data, &other).unwrap();
    assert!(!executable(&other.join("CharSet/Hero.png")));

    let built = images::game(&game, "", &data, &dir.join("built")).unwrap();
    assert!(!executable(&built.join("CharSet/Hero.png")));
}

/// A dump without images —an exact dump, one written by hand— says nothing
/// about the game's pictures, and leaves them as they are.
#[test]
fn export_of_a_dump_without_images_leaves_the_game_s() {
    let dir = scratch("export-none");
    let game = game(&dir);
    let data = dir.join("data");
    write(&data.join("ditto.json"), "{}");
    let done = images::export(&data, &game).unwrap();
    assert!(done.written.is_empty() && done.removed.is_empty());
    assert_eq!(listing(&game.join("picture")), ["Menu.bmp", "Thumbs.db"]);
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

/// A song or a sound in the dump is the port's: the build sees it with the
/// game's, one of a name the game has takes its place, and the game itself
/// is not written.
#[test]
fn the_songs_and_sounds_a_port_adds_go_with_the_game_s() {
    let dir = scratch("audio");
    let game = game(&dir);
    write(&game.join("Music/Other.mid"), "other");
    let data = dir.join("data");
    images::import(&game, &data).unwrap();
    let before = images::game(&game, "", &data, &dir.join("cache")).unwrap();
    write(&data.join("Music/Movie.mp3"), "the movie's");
    write(&data.join("Music/song.wav"), "the port's");
    write(&data.join("Music/README.md"), "not a song");
    write(&data.join("Sound/Bell.wav"), "bell");
    let built = images::game(&game, "", &data, &dir.join("cache")).unwrap();
    assert_ne!(before, built);
    assert_eq!(
        listing(&built.join("Music")),
        ["Movie.mp3", "Other.mid", "song.wav"]
    );
    assert_eq!(read(&built.join("Music/song.wav")), "the port's");
    assert_eq!(read(&built.join("Music/Other.mid")), "other");
    assert_eq!(listing(&built.join("Sound")), ["Bell.wav"]);
    assert_eq!(listing(&game.join("Music")), ["Other.mid", "Song.mid"]);

    // An import leaves them, and an export writes them into the game.
    images::import(&game, &data).unwrap();
    assert_eq!(read(&data.join("Music/Movie.mp3")), "the movie's");
    images::export(&data, &game).unwrap();
    assert_eq!(
        listing(&game.join("Music")),
        ["Movie.mp3", "Other.mid", "song.wav"]
    );
}
