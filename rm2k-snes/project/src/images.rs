//! **The game's images live in the project's dump**, `data/`, beside
//! its maps and its database: `advocate import` brings them there from the
//! game —[`import`]—, and the build reads them from there alone —[`game`]—;
//! `advocate export` writes them back into a game for RPG Maker —[`export`]—.
//! A port that changes a picture, a ChipSet or a System changes it in
//! `data/` and commits it, the same as a map or a common event, and `git
//! diff` after a fresh import is what the port changed. taro's, on
//! 2026-12-12: what the game shows is read from `data/` alone, without a
//! third place to keep in mind.
//!
//! **Music and sounds stay in the game**, and the build reads them from
//! there: they weigh several times what the images do —tens of megabytes
//! in a game—, and the MSU-1 tracks have their own way of replacing a
//! song, `--replacements`. **What a port adds goes in the dump**, in its
//! `Music/` and `Sound/` —[`AUDIO`]—: the build sees the game's files and
//! those together, and one named like a game's takes its place, whatever
//! their extensions, since RM2k names a song without one. An import does
//! not touch them, so they are only ever the port's. Since 2026-12-21, for
//! a movie rebuilt as pictures, whose sound is a song the game never had.
//!
//! **Nobody looks an image up here.** The lookups are three functions in
//! three crates and a few paths joined by hand —see `game_files` in
//! `rm2k-snes-cartridge`—, all of them below `--game-dir`. So [`game`]
//! builds **one directory** that is the game with its image folders taken
//! from the dump instead, and from
//! [`crate::environment::Environment::unpack`] on `--game-dir` is that
//! directory. The game's own image folders are not in it at all: an image
//! the dump lacks is the RTP's, or missing, as it would be in the game.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use rm2k_xyz::Xyz;
use sha2::{Digest, Sha256};

use crate::cache;
use crate::Error;

/// RM2k's image folders —2000's, and 2003's after them—: what
/// [`import`] brings into the dump. Not `Music/`, `Sound/` nor `Movie/`:
/// see the top of this module.
pub const FOLDERS: &[&str] = &[
    "Backdrop",
    "Battle",
    "CharSet",
    "ChipSet",
    "FaceSet",
    "GameOver",
    "Monster",
    "Panorama",
    "Picture",
    "System",
    "Title",
    "Battle2",
    "BattleCharSet",
    "BattleWeapon",
    "Frame",
    "System2",
];

/// RM2k's resource folders, the image folders and the sound ones: the
/// folders right below a game or an RTP that a lookup opens.
pub const RESOURCES: &[&str] = &[
    "Backdrop",
    "Battle",
    "CharSet",
    "ChipSet",
    "FaceSet",
    "GameOver",
    "Monster",
    "Movie",
    "Music",
    "Panorama",
    "Picture",
    "Sound",
    "System",
    "Title",
    "Battle2",
    "BattleCharSet",
    "BattleWeapon",
    "Frame",
    "System2",
];

/// The extensions of the files a game's image folder can hold that RM2k
/// reads, **in the order it looks for them**: of two images with the same
/// name, the first one here is the game's, and the other is never seen. It
/// is easyrpg-player's `IMG_TYPES`, in `filefinder.h`. A `Thumbs.db` Windows
/// left is not the game's.
const GAME: &[&str] = &["bmp", "png", XYZ];

/// RPG Maker's own format. **[`import`] writes it as PNG, and nothing after
/// it knows it exists**: the PNG has the same palette and the same indices,
/// so nothing is lost and there is nothing to choose (taro's, 2026-12-20).
/// From 2026-10-15 until then the import copied it as it was, and a port
/// converted it by hand in its dump.
const XYZ: &str = "xyz";

/// The extensions of the images in a dump: what every lookup reads.
const DUMP: &[&str] = &["bmp", "png"];

/// The sound folders, where the dump holds only what the port adds to the
/// game —see the top of this module—, and the files of theirs the build
/// reads.
pub const AUDIO: &[&str] = &["Music", "Sound"];
const AUDIO_EXTENSIONS: &[&str] = &["mid", "wav", "mp3"];

/// The file inside the directory [`game`] builds that says it is one.
/// Hidden: the fingerprint and the lookups skip it.
pub const RECORD: &str = ".rm2k-game.json";

fn io(path: &Path, e: std::io::Error) -> Error {
    Error(format!("{}: {e}", path.display()))
}

/// **`from`'s bytes into `to`, as a new file**: with the mode any new file
/// gets, the umask's, and not `from`'s, which `fs::copy` would carry. A game
/// unzipped onto a disk that marks every file executable —a FAT, NTFS or
/// CIFS mount, some extractors' way with a zip made on Windows— would hand
/// its 755 to every image of the dump, and git would show a mode change on
/// each. A file `to` already was keeps its own mode: it is the game's.
fn copy(from: &Path, to: &Path) -> Result<(), Error> {
    let bytes = fs::read(from).map_err(|e| io(from, e))?;
    fs::write(to, bytes).map_err(|e| io(to, e))
}

/// Every entry of `directory` but the hidden ones, sorted by name.
fn names(directory: &Path) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = fs::read_dir(directory)
        .map_err(|e| io(directory, e))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    out.sort();
    Ok(out)
}

/// Whether `name` is one of [`FOLDERS`], without regard to case, as RM2k
/// looks its folders up.
pub fn is_folder(name: &str) -> bool {
    FOLDERS.iter().any(|f| f.eq_ignore_ascii_case(name))
}

/// `file`'s name without its extension, and where in `extensions` that
/// extension is; None if it is not one of them.
fn split<'a>(file: &'a str, extensions: &[&str]) -> Option<(&'a str, usize)> {
    let (name, extension) = file.rsplit_once('.')?;
    let at = extensions
        .iter()
        .position(|x| x.eq_ignore_ascii_case(extension))?;
    Some((name, at))
}

/// The image folders right below `directory`, as they are spelled there.
pub fn folders_in(directory: &Path) -> Result<Vec<String>, Error> {
    Ok(names(directory)?
        .into_iter()
        .filter(|n| is_folder(n) && directory.join(n).is_dir())
        .collect())
}

/// A file's name without its extension, in lowercase: what RM2k calls it.
fn stem(file: &str) -> String {
    file.rsplit_once('.')
        .map_or(file, |(s, _)| s)
        .to_lowercase()
}

/// `(folder, file)` of every song and sound the port adds in `data`, the
/// folder as [`AUDIO`] spells it.
fn audio_in(data: &Path) -> Result<Vec<(&'static str, PathBuf)>, Error> {
    let mut out = Vec::new();
    if !data.is_dir() {
        return Ok(out);
    }
    for entry in names(data)? {
        let Some(folder) = AUDIO.iter().find(|f| f.eq_ignore_ascii_case(&entry)) else {
            continue;
        };
        let dir = data.join(&entry);
        for file in names(&dir)? {
            let ours = file
                .rsplit_once('.')
                .is_some_and(|(_, e)| AUDIO_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)));
            if ours {
                out.push((*folder, dir.join(file)));
            }
        }
    }
    Ok(out)
}

/// **Lays the port's songs and sounds over a game's folder of them**: each
/// takes the place of the game's files of its name, if there are any.
/// The folder is made if the game has none.
fn lay_audio(audio: &[(&'static str, PathBuf)], game: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut written = Vec::new();
    for (folder, from) in audio {
        let dir = names(game)?
            .into_iter()
            .find(|n| n.eq_ignore_ascii_case(folder))
            .map_or_else(|| game.join(folder), |n| game.join(n));
        fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let file = from.file_name().unwrap_or_default().to_string_lossy();
        for theirs in names(&dir)? {
            if stem(&theirs) == stem(&file) {
                let path = dir.join(theirs);
                fs::remove_file(&path).map_err(|e| io(&path, e))?;
            }
        }
        let to = dir.join(&*file);
        copy(from, &to)?;
        written.push(to);
    }
    Ok(written)
}

/// `(folder, file)` of every image below `directory`'s image folders —a
/// file with one of `extensions`, [`GAME`] or [`DUMP`]—, with the spelling
/// they have there.
fn images_in(directory: &Path, extensions: &[&str]) -> Result<Vec<(String, String)>, Error> {
    let mut out = Vec::new();
    for folder in folders_in(directory)? {
        for file in names(&directory.join(&folder))? {
            if split(&file, extensions).is_some() && directory.join(&folder).join(&file).is_file() {
                out.push((folder.clone(), file));
            }
        }
    }
    Ok(out)
}

/// The game's images RM2k can show: of the ones with the same name in one
/// folder, only the one it finds first, by the order of [`GAME`].
fn seen(game: &Path) -> Result<Vec<(String, String)>, Error> {
    let key = |folder: &str, file: &str| {
        split(file, GAME).map(|(name, at)| ((folder.to_lowercase(), name.to_lowercase()), at))
    };
    let mut every = images_in(game, GAME)?;
    let mut first: HashMap<(String, String), usize> = HashMap::new();
    for (image, at) in every.iter().filter_map(|(d, f)| key(d, f)) {
        let best = first.entry(image).or_insert(at);
        *best = at.min(*best);
    }
    every.retain(|(d, f)| key(d, f).is_some_and(|(image, at)| first[&image] == at));
    Ok(every)
}

/// **Brings the game's images into the dump**, `data`: those of each of the
/// game's [`FOLDERS`], with the folder's and the file's names as the game
/// spells them. Each is copied as it is but an `.xyz`, which is written as
/// its PNG, `<name>.png`; a damaged one stops the import. Of several with
/// the same name, only the one RM2k shows: the lookups after this take
/// either extension, so the other one could be drawn instead. Every image folder `data`
/// already had goes first, whatever its case, as the dump's `maps/` and
/// `db/` do: a picture left over from another import would otherwise stay
/// in the game. Returns the files written.
pub fn import(game: &Path, data: &Path) -> Result<Vec<PathBuf>, Error> {
    if data.is_dir() {
        for folder in folders_in(data)? {
            let path = data.join(folder);
            fs::remove_dir_all(&path).map_err(|e| io(&path, e))?;
        }
    }
    let mut written = Vec::new();
    for (folder, file) in seen(game)? {
        let into = data.join(&folder);
        fs::create_dir_all(&into).map_err(|e| io(&into, e))?;
        let from = game.join(&folder).join(&file);
        let to = match split(&file, &[XYZ]) {
            Some((name, _)) => {
                let to = into.join(format!("{name}.png"));
                let bytes = fs::read(&from).map_err(|e| io(&from, e))?;
                let png = Xyz::read(&bytes)
                    .and_then(|image| image.to_png())
                    .map_err(|e| Error(format!("{}: {e}", from.display())))?;
                fs::write(&to, png).map_err(|e| io(&to, e))?;
                to
            }
            None => {
                let to = into.join(&file);
                copy(&from, &to)?;
                to
            }
        };
        written.push(to);
    }
    Ok(written)
}

/// What [`export`] did to a game's image folders.
#[derive(Debug, Default)]
pub struct Exported {
    /// The dump's images, written into the game.
    pub written: Vec<PathBuf>,
    /// The game's images the dump does not have, removed.
    pub removed: Vec<PathBuf>,
}

/// **The way back of [`import`]: leaves the game's image folders holding
/// exactly the dump's images**, so that importing the game again gives the
/// dump back. Every image of `data` is copied into `game`, folder and file
/// spelled as the dump spells them —a game folder in another case is
/// renamed to the dump's—; and every image in `game`'s image folders that
/// the dump does not have is removed: an `.xyz`, which is a `.png` in the
/// dump, a picture a port took out, the same file in another case. What
/// is not an image —music, sounds, a `Thumbs.db`— is not touched, but for the
/// songs and sounds the port adds —[`AUDIO`]—, which go in too.
///
/// **A dump without images leaves the game's alone**: an exact dump never
/// carries them, nor does one written by hand, and taking that to mean the
/// game has no pictures would empty every folder.
pub fn export(data: &Path, game: &Path) -> Result<Exported, Error> {
    let ours = images_in(data, DUMP)?;
    let mut done = Exported::default();
    let audio = audio_in(data)?;
    if !audio.is_empty() {
        fs::create_dir_all(game).map_err(|e| io(game, e))?;
        done.written.extend(lay_audio(&audio, game)?);
    }
    if ours.is_empty() {
        return Ok(done);
    }
    let has = |folder: &str, file: &str| ours.iter().any(|(f, n)| f == folder && n == file);
    if game.is_dir() {
        for folder in folders_in(game)? {
            let spelled = ours
                .iter()
                .map(|(f, _)| f)
                .find(|f| f.eq_ignore_ascii_case(&folder))
                .cloned();
            let dir = game.join(&folder);
            for file in names(&dir)? {
                let path = dir.join(&file);
                let kept = spelled.as_ref().is_some_and(|f| has(f, &file));
                if split(&file, GAME).is_some() && path.is_file() && !kept {
                    fs::remove_file(&path).map_err(|e| io(&path, e))?;
                    done.removed.push(path);
                }
            }
            if let Some(spelled) = spelled.filter(|s| *s != folder) {
                let to = game.join(&spelled);
                if to.exists() {
                    return Err(Error(format!(
                        "{} and {} are the same folder for RPG Maker, and the game has both: \
                         leave one",
                        dir.display(),
                        to.display()
                    )));
                }
                fs::rename(&dir, &to).map_err(|e| io(&dir, e))?;
            }
        }
    }
    for (folder, file) in &ours {
        let into = game.join(folder);
        fs::create_dir_all(&into).map_err(|e| io(&into, e))?;
        let to = into.join(file);
        copy(&data.join(folder).join(file), &to)?;
        done.written.push(to);
    }
    Ok(done)
}

/// Whether `directory` is one [`game`] built.
pub fn is_built(directory: &Path) -> bool {
    directory.join(RECORD).is_file()
}

/// **The game as the build reads it**, below `into`: built if it is not
/// there. Everything of `game` but its image folders —its music, its
/// sounds, its files—, through links, and the image folders of `data`,
/// copied, with the songs and sounds the port adds there. `identity` says which game it is —the `.zip`'s hash, or nothing
/// for a directory, whose listing goes into the name instead—.
///
/// **Named by everything it depends on**, as an unpacked `.zip`: the game's
/// identity and the dump's images and sounds, by name and content. So the stages'
/// cache can key on its name alone —see `version` in rm2k-snes-convert's
/// `stage.rs`—, and the images are copied and not linked: a link would let
/// an edit reach a directory named by the old content. Written aside and
/// renamed, because a game's tests ask for it from several processes at
/// once.
///
/// **A dump without images is refused when the game has them**: it was
/// imported before `advocate import` brought them, and building from it
/// would draw every picture from the RTP, or none, without a word.
pub fn game(game: &Path, identity: &str, data: &Path, into: &Path) -> Result<PathBuf, Error> {
    let ours = if data.is_dir() {
        images_in(data, DUMP)?
    } else {
        Vec::new()
    };
    if ours.is_empty() && !images_in(game, GAME)?.is_empty() {
        return Err(Error(format!(
            "{}: the dump has no images and the game has: it was imported before `advocate \
             import` brought them into it. Import it again —`just dump`— and commit the images",
            data.display()
        )));
    }
    let mut h = Sha256::new();
    h.update(format!("game {identity}\n{}\n", game.display()));
    if identity.is_empty() {
        for entry in names(game)? {
            h.update(format!("{entry}\n"));
            let path = game.join(&entry);
            if path.is_dir() && !is_folder(&entry) {
                for file in names(&path)? {
                    h.update(format!("{entry}/{file}\n"));
                }
            }
        }
    }
    for (folder, file) in &ours {
        let path = data.join(folder).join(file);
        h.update(format!("image {folder}/{file}\n"));
        h.update(fs::read(&path).map_err(|e| io(&path, e))?);
    }
    // Only if there are: a game without any keeps the name it had.
    let audio = audio_in(data)?;
    for (folder, path) in &audio {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        h.update(format!("audio {folder}/{file}\n"));
        h.update(fs::read(path).map_err(|e| io(path, e))?);
    }
    let key = cache::hex(&h.finalize());
    let name = game
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let target = into.join(format!("{name}-{}", &key[..16]));
    if target.is_dir() {
        cache::stamp(&target);
        return Ok(target);
    }
    fs::create_dir_all(into).map_err(|e| io(into, e))?;
    let aside = cache::aside(&target);
    let _ = fs::remove_dir_all(&aside);
    let built = build(game, data, &ours, &audio, &aside);
    if let Err(e) = built {
        let _ = fs::remove_dir_all(&aside);
        return Err(e);
    }
    // Another process may have finished first: then its copy stays, which
    // is the same one.
    if fs::rename(&aside, &target).is_err() {
        let _ = fs::remove_dir_all(&aside);
        if !target.is_dir() {
            return Err(Error(format!(
                "{}: could not build the game with the dump's images",
                target.display()
            )));
        }
    }
    Ok(target)
}

/// A link to `from` at `to`, or a copy where links can not be made.
fn link(from: &Path, to: &Path) -> Result<(), Error> {
    #[cfg(unix)]
    if std::os::unix::fs::symlink(from, to).is_ok() {
        return Ok(());
    }
    if from.is_dir() {
        fs::create_dir_all(to).map_err(|e| io(to, e))?;
        for name in names(from)? {
            link(&from.join(&name), &to.join(&name))?;
        }
        return Ok(());
    }
    copy(from, to)
}

fn build(
    game: &Path,
    data: &Path,
    ours: &[(String, String)],
    audio: &[(&'static str, PathBuf)],
    aside: &Path,
) -> Result<(), Error> {
    fs::create_dir_all(aside).map_err(|e| io(aside, e))?;
    for entry in names(game)? {
        let path = game.join(&entry);
        if path.is_dir() && is_folder(&entry) {
            continue;
        }
        // A folder the port adds to is a real one with a link per file: a
        // link to the whole folder would let `lay_audio` write in the game.
        if path.is_dir() && audio.iter().any(|(f, _)| f.eq_ignore_ascii_case(&entry)) {
            let into = aside.join(&entry);
            fs::create_dir_all(&into).map_err(|e| io(&into, e))?;
            for file in names(&path)? {
                link(&path.join(&file), &into.join(&file))?;
            }
            continue;
        }
        link(&path, &aside.join(&entry))?;
    }
    lay_audio(audio, aside)?;
    for (folder, file) in ours {
        let dir = aside.join(folder);
        fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let to = dir.join(file);
        copy(&data.join(folder).join(file), &to)?;
    }
    let record = aside.join(RECORD);
    fs::write(&record, "{\"images\": \"the project's dump\"}\n").map_err(|e| io(&record, e))
}
