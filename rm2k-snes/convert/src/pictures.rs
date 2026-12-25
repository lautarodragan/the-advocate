//! The pictures of `ShowPicture`: which ones each map carries, and how.
//!
//! **The small ones go in OAM objects**, after the map's characters in its
//! sprite bank: the picture is put up and taken down without touching
//! anything underneath, which is also what RM2k does, at the price of
//! fifteen colours —a sprite palette— and the per-line object budget. The
//! map has to have room for them, and `wally` says whether it did; the one
//! that did not is accepted without being done. The console keeps up to
//! [`SLOTS`] at a time, one per RM2k picture number of the map; they share
//! sprite palettes —see `together` in rm2k-snes-images—, and their tiles when
//! they are the same, and a sparse block goes as 8x8 objects.
//!
//! **The big ones go in BG1, in mode 1, while they are shown**, with the
//! map hidden: a picture that goes with the screen and does not fit the
//! objects, or one that goes with the map and covers the whole screen.
//! What fits is what it draws over its transparent colour, not its file:
//! a file of the whole screen with a silhouette in it is a small one (see
//! `sparse`), and one with a title in it is too if its map loses nothing for
//! it (see [`over_map`]).
//! They are the cartridge's, not each map's: the same picture on two maps
//! is one layer.
//!
//! **RM2k's screen is 320x240 and the console's 256x224**, so a picture
//! that goes with the screen is scaled; one that goes with the map is not,
//! since the map is not. **RM2k's position is the centre of the image**:
//! the console computes the corner when it shows it.
//!
//! **Unless the game asks for it to be cropped** —`[graphics]
//! cropped_pictures` of the project—: a picture that is a capture of
//! RM2k's screen showing the map, which scaled no longer matches the map
//! the console shows, gets the console's window of it instead, from the
//! pixel the game says. Which window that is depends on where the camera
//! is when it is shown, and only the game knows that. Such a picture is
//! always a big one: it covers the screen.
//!
//! The pixels are `rm2k-snes-images`'.

use crate::fail::{Result, Stop};
use crate::game::{Command, GameMap};
use crate::images;
use crate::threads;
use rm2k_project::outln;
use rm2k_project::Project;
use rm2k_snes_events::codes::{
    CHANGE_PBG, ERASE_PICTURE, INPUT_NUMBER, MOVE_PICTURE, SHOW_CHOICE, SHOW_MESSAGE, SHOW_PICTURE,
    TELEPORT, TINT_SCREEN,
};
use rm2k_snes_events::compile::PICTURE_ZOOM_MAX;
use rm2k_snes_events::game::PictureSizes;
use rm2k_snes_events::registry::PictureKey;
use rm2k_snes_events::request::{BackgroundPlane, Picture, Place};
use rm2k_snes_mapdata::request::{self, PictureImage};

use crate::together::Together;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use wally::bands::{band_palette, BandColors};

/// RM2k's screen and the console's.
pub const RM_WIDTH: i64 = 320;
pub const RM_HEIGHT: i64 = 240;
pub const WIDTH: i64 = 256;
pub const HEIGHT: i64 = 224;
/// This port's large object, and the 8x8 tiles it measures on a side; and
/// how many tiles a row of the OAM name grid has.
pub const OBJ: i64 = 32;
pub const OBJ_SIDE: i64 = OBJ / 8;
pub const GRID: i64 = 16;
/// A row of blocks of the name grid: four objects side by side.
pub const BLOCK_ROW: i64 = 4 * GRID;
/// The fifteen of a sprite palette: index 0 is not drawn.
pub const COLORS: i64 = 15;
/// How many pictures the console keeps at a time, one per number: `PIC_SLOTS`
/// in the runtime's `far_ram.s`. Until 2026-10-16 it was two, one palette
/// each; how many go in is now what the palettes and the tiles allow.
pub const SLOTS: usize = 16;
/// The biggest picture the plane of objects takes: half the 512 tiles the
/// PPU names, so a map's characters keep the other half.
pub const WIDTH_MAX: i64 = 256;
pub const HEIGHT_MAX: i64 = 128;
/// The big ones' layer: the seven background palettes above the message
/// window's, the 1024 tiles a tilemap entry names, and a 32x64 tilemap.
/// `BIG_*` in the runtime's `big_picture.s` says the same.
pub const BIG_PALETTES: i64 = 7;
pub const BIG_FIRST_PALETTE: i64 = 1;
pub const BIG_TILES: i64 = 1024;
pub const BIG_ROWS: i64 = 64;
/// How many the cartridge's table of them holds: `OP_BIG_SHOW` names one
/// with a word, and the table's entries of 32 bytes are reached with a
/// sixteen-bit index in one bank. Until 2026-12-19 it was a byte, 255, and
/// the build stopped at the maps' of Unterwegs in Düsterburg.
pub const BIG_IMAGES: usize = 2048;
/// A big one that a `MovePicture` zooms is also carried as a mode 7
/// texture, whose map names 256 tiles. While it is still it is shown in
/// mode 1 as the others, but from VRAM's upper half —mode 7 owns the lower
/// one, and its texture goes up there meanwhile—: its tiles from word
/// $4000 to its tilemap, one screen of 32x32 at $7C00. So it takes the 960
/// tiles in between and 32 rows; one that takes more is not zoomed, and
/// fades as before. `BIG_HYBRID_*` in the runtime's `big_picture.s`.
pub const M7_TILES: i64 = 256;
pub const M7_LAYER_TILES: i64 = 960;
pub const M7_LAYER_ROWS: i64 = 32;

/// `zoom` percent of `side`, rounded and never under one.
pub fn zoomed(side: i64, zoom: i64) -> i64 {
    std::cmp::max(1, (side * zoom + 50).div_euclid(100))
}

/// The pictures the console does not scale, by name in lowercase —RM2k
/// finds a file without minding its case—: the ones the game crops, each
/// with the pixel the console's screen is cut from, and the ones drawn for
/// the console.
#[derive(Debug, Clone, Default)]
pub struct Cropped {
    crops: HashMap<String, (i64, i64)>,
    for_console: BTreeSet<String>,
    shadows: BTreeSet<String>,
}

impl Cropped {
    /// `[graphics] cropped_pictures`: a table of `name = [x, y]`; and
    /// `[graphics] console_pictures`, a list of names, if it is there.
    pub fn read(project: &Project) -> Result<Cropped> {
        let keys = ["graphics", "cropped_pictures"];
        let mut out = HashMap::new();
        for (name, at) in project.table_or_empty(&keys)? {
            let pair = at
                .as_array()
                .filter(|a| a.len() == 2)
                .and_then(|a| Some((a[0].as_integer()?, a[1].as_integer()?)));
            let Some(pair) = pair else {
                return Err(project
                    .wrong_type(&["graphics", "cropped_pictures", name], "[x, y]", at)
                    .into());
            };
            out.insert(name.to_lowercase(), pair);
        }
        // **A picture drawn for the console** is a port's own —one it put in
        // its dump's `Picture/`—, whose pixels already are the console's:
        // scaled to four fifths, text drawn pixel by pixel loses its
        // strokes. It is shown at its size, with its centre where RM2k's
        // lands: see `show_picture` in `rm2k-snes-images`.
        let for_console = match project.value(&["graphics", "console_pictures"]) {
            Err(_) => BTreeSet::new(),
            Ok(_) => project
                .strings(&["graphics", "console_pictures"])?
                .into_iter()
                .map(|n| n.to_lowercase())
                .collect(),
        };
        // **A shadow** is a picture the console does not draw: what it covers
        // is darkened instead, background and characters alike, with a
        // window of the PPU shaped line by line —see [`shadow_spans`] and
        // the runtime's shadow.s—. The game says which, by name: whether a
        // picture is one is the game's to know, not the converter's.
        let shadows = match project.value(&["graphics", "shadow_pictures"]) {
            Err(_) => BTreeSet::new(),
            Ok(_) => project
                .strings(&["graphics", "shadow_pictures"])?
                .into_iter()
                .map(|n| n.to_lowercase())
                .collect(),
        };
        Ok(Cropped {
            crops: out,
            for_console,
            shadows,
        })
    }

    /// Whether `name` is a shadow: see [`shadow_spans`].
    pub fn shadow(&self, name: &str) -> bool {
        self.shadows.contains(&name.to_lowercase())
    }

    /// Where the console's screen is cut from `name`, if it is cropped.
    pub fn of(&self, name: &str) -> Option<(i64, i64)> {
        self.crops.get(&name.to_lowercase()).copied()
    }

    /// Whether `name` was drawn for the console, and is not scaled.
    pub fn for_console(&self, name: &str) -> bool {
        self.for_console.contains(&name.to_lowercase())
    }
}

/// The file of the picture `name`, or None if the game does not have it.
/// Without regard to case, as RPG_RT finds it.
pub fn path_of(game_dir: &Path, name: &str) -> Option<PathBuf> {
    crate::resources::find(&[game_dir], "Picture", name, &[".png"])
        .map(|p| rm2k_project::absolute(&p))
}

/// The size of every picture file of the game's, by its name in
/// lowercase: what the event compiler settles a picture that grows by —see
/// `zooms` in rm2k-snes-events—. From the PNGs' headers, as
/// [`path_of`] finds them: in the game's `Picture` folder, whatever its
/// case. A file whose header does not read is left out.
pub fn sizes(game_dir: &Path) -> PictureSizes {
    let mut out = std::collections::HashMap::new();
    let Ok(entries) = std::fs::read_dir(game_dir) else {
        return PictureSizes(out);
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().to_lowercase() != "picture" {
            continue;
        }
        let Ok(files) = std::fs::read_dir(entry.path()) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            let is_png = path
                .extension()
                .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("png"));
            let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else {
                continue;
            };
            if let (true, Ok(size)) = (is_png, png_size(&path)) {
                out.entry(stem).or_insert(size);
            }
        }
    }
    PictureSizes(out)
}

/// A PNG's width and height, from its header.
pub fn png_size(path: &Path) -> Result<(i64, i64)> {
    let file = std::fs::File::open(path).map_err(|e| crate::fail::io(path, e))?;
    let decoder = png::Decoder::new(file);
    let reader = decoder
        .read_info()
        .map_err(|e| Stop::new(format!("{}: {e}", path.display())))?;
    let info = reader.info();
    Ok((info.width as i64, info.height as i64))
}

/// A picture as the scan answers it, and what the converter learns of it
/// on the map that shows it: the event compiler's, since its tables carry
/// it whole.
pub use rm2k_snes_events::request::Key;

/// A key's centre, in the widths the converter computes with.
fn wide((x, y): (i32, i32)) -> (i64, i64) {
    (x.into(), y.into())
}

/// The keys a scan answered, in `pictures`, as the converter keeps them.
pub fn keys(pictures: &[PictureKey]) -> Vec<Key> {
    pictures.iter().cloned().map(Key::from).collect()
}

/// A picture converted, as the stage answers it plus half its size in
/// RM2k's pixels.
#[derive(Clone)]
struct Converted {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    half: (i64, i64),
    palette: Vec<[u8; 3]>,
    indices: Vec<Vec<i64>>,
    /// What the stage was asked, for [`ways`] to ask for it with the rest of
    /// the map's.
    asked: rm2k_snes_images::request::ShowPicture,
}

fn convert(path: &Path, key: &Key, for_console: bool) -> Result<Converted> {
    let (width, height) = png_size(path)?;
    let zoom = i64::from(key.zoom);
    let (zw, zh) = (zoomed(width, zoom), zoomed(height, zoom));
    // One drawn for the console is placed by the size RM2k would scale to
    // it: see `Screens::rm_size` in `rm2k-snes-images`, the same arithmetic.
    let (rw, rh) = if for_console {
        (
            (zw * RM_WIDTH).div_euclid(WIDTH),
            (zh * RM_HEIGHT).div_euclid(HEIGHT),
        )
    } else {
        (zw, zh)
    };
    // Placed by variables, or with the map: converted with its corner on
    // the grid, which is where the size comes out exact.
    let (cx, cy) = key
        .at
        .map(wide)
        .unwrap_or((zw.div_euclid(2), zh.div_euclid(2)));
    let asked = images::asked_picture(
        path,
        key.transparent_color,
        0,
        cx,
        cy,
        COLORS,
        zoom,
        goes_with_map(key),
        for_console,
    );
    let a = images::picture(&asked)?;
    let row = |r: Vec<usize>| r.into_iter().map(|v| v as i64).collect();
    Ok(Converted {
        x: a.x,
        y: a.y,
        width: a.width as i64,
        height: a.height as i64,
        half: (rw.div_euclid(2), rh.div_euclid(2)),
        palette: a.palette,
        indices: a.indices.into_iter().map(row).collect(),
        asked,
    })
}

/// Whether the picture of `key` goes with the map: by its `ShowPicture`, or
/// because it is the part of a drawing the map carries the rest of —see
/// [`crate::map_pictures::Parts`]—, or because RM2k shows it where its map
/// is —see [`screen_on_map`]—, both of which the compiler is told too.
fn goes_with_map(key: &Key) -> bool {
    key.map_fixed || key.with_map || key.screen_on_map
}

/// The file of `key`'s picture: the part's, or the game's by its name.
///
/// A key `with_map` shows only its own part of one of several drawings
/// under a number: see [`crate::map_pictures::Parts`]. Such a part is never
/// a big one —it is what the drawings do not share, a lit option—, and its
/// file is not the game's.
fn file_of(game_dir: &Path, key: &Key) -> Option<PathBuf> {
    match &key.path {
        Some(path) => Some(PathBuf::from(path)),
        None => path_of(game_dir, &key.name),
    }
}

/// Whether a part fits the plane of objects: what it draws within the
/// reach of an object's place from the picture's corner, a byte. The part
/// is the whole drawing's size, mostly transparent, so its corner stays
/// the drawing's.
fn part_fits(info: &Converted) -> bool {
    let mut any = false;
    for (y, row) in info.indices.iter().enumerate() {
        for (x, &i) in row.iter().enumerate() {
            if i != 0 {
                if x as i64 >= WIDTH_MAX || y as i64 >= OBJECTS_HEIGHT_MAX {
                    return false;
                }
                any = true;
            }
        }
    }
    any && !info.palette.is_empty()
}

/// Whether the picture fits the plane of objects.
/// How tall a picture the objects take when it is not a big one —placed by
/// variables, or going with the map without covering the screen—: an
/// object's place in the picture is a byte, `picture_data`'s dy. What it
/// costs is the tiles of what it draws, which `wally` weighs against the
/// map's VRAM: a sparse block goes as 8x8 objects, an empty one as none.
/// Until 2026-10-20 it was [`HEIGHT_MAX`], from when every block was a
/// whole 32x32 object; Zounds' skill list on map 190, two lines of text at
/// the top of a 167x227 picture placed by variables, was left out by it.
pub const OBJECTS_HEIGHT_MAX: i64 = 256;

fn fits(info: &Converted) -> bool {
    0 < info.width
        && info.width <= WIDTH_MAX
        && 0 < info.height
        && info.height <= OBJECTS_HEIGHT_MAX
        && !info.palette.is_empty()
}

/// The first tile of object `block` of the pictures, from their base. A
/// 32x32 object reads four tiles from four consecutive rows of the name
/// grid, which is sixteen wide: a row of blocks fits four objects.
pub fn block_tile(block: i64) -> i64 {
    (block / 4) * (4 * GRID) + (block % 4) * OBJ_SIDE
}

/// The picture's size on the console's screen, as the plane of objects
/// would draw it: at its zoom, scaled unless it goes with the map or was
/// drawn for the console.
fn on_console(path: &Path, key: &Key, for_console: bool) -> Result<(i64, i64)> {
    let (width, height) = png_size(path)?;
    let (w, h) = (
        zoomed(width, i64::from(key.zoom)),
        zoomed(height, i64::from(key.zoom)),
    );
    if goes_with_map(key) || for_console {
        return Ok((w, h));
    }
    let (cx, cy) = key
        .at
        .map(wide)
        .unwrap_or((w.div_euclid(2), h.div_euclid(2)));
    let (x0, y0) = (cx - w.div_euclid(2), cy - h.div_euclid(2));
    Ok((
        ((x0 + w) * WIDTH).div_euclid(RM_WIDTH) - (x0 * WIDTH).div_euclid(RM_WIDTH),
        ((y0 + h) * HEIGHT).div_euclid(RM_HEIGHT) - (y0 * HEIGHT).div_euclid(RM_HEIGHT),
    ))
}

/// Whether the picture goes in the background layer: too big for the
/// objects, and either with the screen or covering it whole; or cropped,
/// which is the screen.
fn is_big(path: &Path, key: &Key, cropped: &Cropped) -> Result<bool> {
    if key.by_variable || key.with_map || key.over_map || cropped.shadow(&key.name) {
        return Ok(false);
    }
    let name = key.name.as_str();
    if cropped.of(name).is_some() {
        return Ok(true);
    }
    let (w, h) = on_console(path, key, cropped.for_console(name))?;
    if w <= WIDTH_MAX && h <= HEIGHT_MAX {
        return Ok(false);
    }
    if sparse(path, key, cropped.for_console(name))? {
        return Ok(false);
    }
    Ok(!key.map_fixed || (w >= WIDTH && h >= HEIGHT))
}

/// Whether the picture at `path`, shown as `key` says, is a small one by
/// what it draws and not by its file: see [`sparse`]. For
/// [`crate::map_pictures`], which says what a picture it does not take
/// loses, and one of these hides nothing.
pub fn draws_little(path: &Path, key: &Key) -> Result<bool> {
    let (w, h) = on_console(path, key, false)?;
    Ok((w > WIDTH_MAX || h > HEIGHT_MAX) && sparse(path, key, false)?)
}

/// How many objects a picture bigger than [`HEIGHT_MAX`] may be cut into
/// and still be a small one: see [`sparse`]. An eighth of the 128 the
/// console has for everything. Desert Nightmare's game over, `GO_Text`, is
/// eight lines of text of 45 objects each, and is shown on forty maps: as
/// small ones they took 35 KB of `picture_data`'s 64, and the maps' sprite
/// tiles, for what RM2k shows over a screen faded to black anyway.
pub const SPARSE_OBJECTS: usize = 16;
/// And how many one that RM2k shows over the map may be cut into where it
/// falls best —[`grids`]—, if the map loses nothing for it, which Wally says:
/// see [`over_map`]. A quarter of the 128.
///
/// Cut from its corner, how many a title takes is where it falls on the
/// grid of blocks as much as its size: of the five of Desert Nightmare's
/// intro, map 9, of a line or two each, three took 6, 6 and 16 and went
/// over the road, and the other two 23 and 31, and covered it with black
/// (taro, 2026-12-18). Where they fall best those two take 8 and 5.
pub const OVER_MAP_OBJECTS: usize = 32;
/// And how many all the numbers that show the same one may take together:
/// copies share their tiles, not their objects. Three quarters of the 128,
/// and the rest for the characters. Desert Nightmare's titles leave with
/// three copies of themselves and the last one with six; its game over,
/// `GO_Text`, comes in as eight, and stays in the background layer.
pub const COPIES_OBJECTS: usize = 96;

/// Whether a picture bigger than [`HEIGHT_MAX`] draws, over its transparent
/// colour, so little that it is cut into no more than [`SPARSE_OBJECTS`]
/// —its empty blocks are no objects, see [`Bank::cut`]—: then the objects
/// take it as a small one, placed where its file puts what it draws, and it
/// is seen over the map as in RM2k. As a big one it hid the map and showed
/// its few pixels over black: Desert Nightmare's roof scene, map 28, drops
/// its monster in four files of RM2k's whole screen, each a 14x19
/// silhouette, and the screen went black for six seconds. What it costs is
/// the tiles of what it draws, which `wally` weighs against the map's as
/// with any small one; and on a map without room for them it is left out
/// as any small one, its commands accepted without being done, and the map
/// is seen: a few pixels are not worth hiding it for —Desert Nightmare's
/// map 28 has none to spare, and loses the monster—.
///
/// The file says it first, cheaply —[`crate::map_pictures::drawn`], twice
/// the limit at its zoom, before the console's scale—, so that a photograph
/// is not converted for it; the conversion says it exactly.
fn sparse(path: &Path, key: &Key, for_console: bool) -> Result<bool> {
    Ok(within_reach(path, key, for_console)?.is_some_and(|info| sparse_info(&info)))
}

/// The picture at `path` converted, if over its transparent colour it draws
/// no more than the objects reach: [`sparse`]'s and [`over_map`]'s first
/// question.
fn within_reach(path: &Path, key: &Key, for_console: bool) -> Result<Option<Converted>> {
    if !key.transparent_color {
        return Ok(None);
    }
    let (dw, dh) = crate::map_pictures::drawn(path)?;
    let (dw, dh) = (
        zoomed(dw as i64, i64::from(key.zoom)),
        zoomed(dh as i64, i64::from(key.zoom)),
    );
    if dw == 0 || dw > 2 * WIDTH_MAX || dh > 2 * HEIGHT_MAX {
        return Ok(None);
    }
    let info = convert(path, key, for_console)?;
    // What it draws within an object's reach from its corner: one that goes
    // with the map is not scaled, and its file is wider than the objects
    // take —Desert Nightmare's warehouse, map 21, drops a 6x7 shadow at the
    // 204th pixel of a 320x240 file—.
    Ok(part_fits(&info).then_some(info))
}

/// The pictures of `keys` that go in the background layer, hiding the map,
/// and that draw little enough to go over it instead if the map has room to
/// spare: the ones [`grids`] cuts, each with its `over_map` on. Not the ones the layer draws as RM2k does: `black`'s, over a black
/// screen —[`over_black`], [`over_a_black_picture`]—, where its fade is exact; nor, on a map with
/// `panorama`, the ones `still` over it, which carry it with them
/// —[`still_over`]—.
pub fn over_map(
    game_dir: &Path,
    keys: &[Key],
    cropped: &Cropped,
    black: &BTreeSet<(i64, String)>,
    still: Option<&BTreeSet<(i64, String)>>,
) -> Result<Vec<Key>> {
    let mut out = Vec::new();
    for key in keys {
        let Some(path) = file_of(game_dir, key) else {
            continue;
        };
        if shown_in(key, black)
            || still.is_some_and(|s| shown_in(key, s))
            || !is_big(&path, key, cropped)?
        {
            continue;
        }
        // A cropped one is the whole screen.
        if cropped.of(&key.name).is_some() {
            continue;
        }
        let Some(info) = within_reach(&path, key, cropped.for_console(&key.name))? else {
            continue;
        };
        let copies: BTreeSet<i32> = keys
            .iter()
            .filter(|k| same_drawing(k, key))
            .map(|k| k.number)
            .collect();
        if !grids(&info, copies.len()).is_empty() {
            out.push(Key {
                over_map: true,
                ..key.clone()
            });
        }
    }
    Ok(out)
}

/// Whether two keys show the same file cut the same.
fn same_drawing(a: &Key, b: &Key) -> bool {
    a.name.eq_ignore_ascii_case(&b.name)
        && (a.zoom, a.transparent_color, a.map_fixed) == (b.zoom, b.transparent_color, b.map_fixed)
        && a.path == b.path
}

/// Whether the objects take a picture that is not a big one: a part, or
/// one small by what it draws —[`sparse`]—, by what it draws; the rest, by
/// their size.
fn takes(info: &Converted, key: &Key) -> bool {
    fits(info) || part_fits(info) && (key.with_map || key.over_map || sparse_info(info))
}

/// [`sparse`]'s count, on the picture converted.
fn sparse_info(info: &Converted) -> bool {
    let objects = Bank::default().cut(info, FROM_ITS_CORNER).len();
    0 < objects && objects <= SPARSE_OBJECTS
}

/// Whether some picture of `keys` is small: one [`for_map`] would cut for
/// the plane of objects, and not [`big_for_map`]'s. A copy of a common
/// event into a map exists for those —see [`crate::common_pages`]—: a big
/// one is the cartridge's, and the same with a map and without one.
pub fn any_small(game_dir: &Path, keys: &[Key], cropped: &Cropped) -> Result<bool> {
    for key in keys {
        let Some(path) = file_of(game_dir, key) else {
            continue;
        };
        if !is_big(&path, key, cropped)?
            && takes(&convert(&path, key, cropped.for_console(&key.name))?, key)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The centre's x a big picture of `width` —RM2k's pixels, at its zoom—
/// is drawn at: `cx`, where it is shown, if the screen's sides do not cut
/// it there; or else the nearest x a move of its number goes to —`slides`,
/// `[number, x]`— that leaves it whole, if there is one.
///
/// **The layer is the width of the screen**, and what the sides cut where
/// it is drawn is not in the cartridge: Vampires Dawn shows its portraits
/// half off the left edge at transparency 100 and slides them to the middle
/// as they appear, so drawn where they are shown half of each would be
/// lost. Drawn where the move leaves them, the console scrolls the layer
/// —BG1's horizontal scroll, `big_slide_to` in the runtime's `big_picture.s`—
/// from where they are shown, and the half off the screen is simply not
/// seen, as in RM2k. Which picture a move of the number moves is not known
/// here, as with `zooms`: a picture is drawn where some move of its number
/// leaves it whole, and a move that goes elsewhere scrolls it all the same.
pub fn slid_center(key: &Key, cx: i64, width: i64, slides: &[(i32, i32)]) -> i64 {
    if key.map_fixed || key.at.is_none() {
        return cx;
    }
    let whole = |x: i64| {
        let left = x - width.div_euclid(2);
        left >= 0 && left + width <= RM_WIDTH
    };
    if whole(cx) {
        return cx;
    }
    slides
        .iter()
        .filter(|&&(number, _)| number == key.number)
        .map(|&(_, x)| i64::from(x))
        .filter(|&x| whole(x))
        .min_by_key(|&x| ((x - cx).abs(), x))
        .unwrap_or(cx)
}

/// Whether a big picture is lost whole without anything failing: it is
/// drawn where its `ShowPicture` puts it, **outside the screen**, and the
/// layer keeps nothing of it —it was cut to the screen, and that is empty—;
/// and some move of its number —`slides`, `[number, x]`— would bring it in.
/// The move scrolls nothing. One no move touches is not seen in RM2k
/// either.
///
/// **One shown above or below the screen is not lost**: the layer keeps
/// its canvas whole, the screen and the picture, in its 64 rows or fed row
/// by row —see [`rises`]—, and the move scrolls it in, as credits that start
/// below the screen and go up. What is left is one shown off a side, which
/// [`slid_center`] does not bring in, or a cropped one. Until 2026-12-23
/// this asked only whether it was shown outside, and said so of Desert
/// Nightmare's credits, six screens that were in their layers.
pub fn moved_from_outside(big: &Big, slides: &[(i32, i32)]) -> bool {
    let [x, y] = big.layer.center;
    let [half_x, half_y] = big.layer.half;
    let outside =
        x + half_x <= 0 || x - half_x >= RM_WIDTH || y + half_y <= 0 || y - half_y >= RM_HEIGHT;
    let empty = big.layer.drawn.tiles.iter().all(|&b| b == 0);
    outside && empty && slides.iter().any(|&(number, _)| number == big.key.number)
}

/// Whether a move of the map takes the picture `key` up or down: one under
/// its number, to another y than the one it is shown at. `rises` is what
/// the scan wrote down, `[number, y]` per move placed by a constant.
///
/// **Such a picture is kept whole however tall**: where the layer's 64 rows
/// or its 1024 tiles do not hold its canvas, the console feeds it row by
/// row as it scrolls —`Background::fed` in rm2k-snes-images, and "The layer
/// fed row by row" in the runtime's `big_picture.s`—. The Longing Ribbon's
/// credits are 939 lines that go up from below the screen. One no move
/// scrolls is cut to the screen as before: nothing would bring the rest in,
/// and a fed layer is alone on the screen —no small pictures over it, no
/// slide, no texture—.
fn rises(key: &Key, rises: &[(i32, i32)]) -> bool {
    !key.map_fixed
        && key.at.is_some_and(|(_, shown)| {
            rises
                .iter()
                .any(|&(number, y)| number == key.number && y != shown)
        })
}

/// What the build says of the big pictures of `whose` that
/// [`moved_from_outside`] finds, if there are some.
pub fn lost_outside(bigs: &[Big], slides: &[(i32, i32)], whose: &str) -> Option<String> {
    let mut names: Vec<&str> = bigs
        .iter()
        .filter(|b| moved_from_outside(b, slides))
        .map(|b| b.key.name.as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        return None;
    }
    Some(format!(
        "  {whose}: WARNING, the pictures {} aren't drawn here: they are shown outside the \
         screen, and the background layer has nothing of them for their move to bring in",
        crate::text::quoted(&names.join(", "))
    ))
}

/// Where the layer is drawn from: the key's centre, or the screen's for
/// one that goes with the map, which covers it whole.
fn big_center(key: &Key) -> (i64, i64) {
    if key.map_fixed {
        return (RM_WIDTH / 2, RM_HEIGHT / 2);
    }
    key.at.map(wide).unwrap_or((0, 0))
}

/// A big picture of a map: its key, and its layer.
#[derive(Debug, Clone)]
pub struct Big {
    pub key: Key,
    pub layer: BigLayer,
}

/// A big picture's layer: as the stage drew it, with its centre and half
/// its size in RM2k's pixels; the panorama it was drawn over, if any —see
/// [`still_over`]—, and whether the map's small pictures stay up over it,
/// which [`keep_objects`] decides.
#[derive(Debug, Clone)]
pub struct BigLayer {
    pub drawn: rm2k_snes_images::request::Layer,
    pub center: [i64; 2],
    pub half: [i64; 2],
    pub under: Option<String>,
    /// Where the map is seen, of one the console does not draw but blacks
    /// the screen around: see [`hole_lines`].
    pub hole: Option<Vec<[u8; 2]>>,
    /// Whether it is black over the whole screen: the console darkens its
    /// palettes by its transparency instead of drawing it. See
    /// [`blacks_over_the_screen`].
    pub dims: bool,
    pub keeps_objects: bool,
    /// Of one with pieces over it, the palettes it was given, from the
    /// layer's first, and the tiles it takes with them: see
    /// [`crate::pieces`].
    pub pieces: Option<(usize, usize)>,
}

impl BigLayer {
    /// As the emission takes it.
    pub fn request(self) -> request::BigLayer {
        let drawn = self.drawn;
        request::BigLayer {
            top: drawn.top,
            center: self.center,
            half: self.half,
            wider: drawn.wider,
            rows: drawn.rows,
            tiles: drawn.tiles,
            tilemap: drawn.tilemap,
            palettes: drawn.palettes,
            mode7: drawn.mode7.map(|t| request::Mode7Texture {
                tiles: t.tiles,
                map: t.map,
                center: [t.center.0, t.center.1],
            }),
            // Zounds' skill list, under the frame its holes clip it with.
            over_panorama: self.under.is_some(),
            hole: self.hole,
            dims: self.dims,
            keeps_objects: self.keeps_objects,
            pieces: self
                .pieces
                .map(|(palettes, tiles)| request::WithPieces { palettes, tiles }),
            fed: drawn.fed,
        }
    }
}

/// Whether a `MovePicture` of the map zooms the picture `key`: one under
/// its number that goes to another size than the one it was shown at.
/// `zooms` is what the scan wrote down, `[number, zoom]` per move.
fn moved_to_another_size(key: &Key, zooms: &[(i32, i32)]) -> bool {
    zooms
        .iter()
        .any(|&(number, zoom)| number == key.number && zoom != key.zoom)
}

/// The big pictures of `keys`. The ones that do not fit even cut to the
/// screen are left out, and their commands are accepted without being
/// done. The ones a move of the map zooms —`zooms`, as the scan wrote it
/// down— carry a mode 7 texture too, if they leave room for it. `whose` is
/// who shows them, for the log: "map 12", or "the common events".
///
/// With `small`, the ones it says of the rest too, which would go in the
/// sprites: see [`over_black`].
///
/// With `under`, a map's still panorama and the pictures [`still_over`]
/// it: those are drawn over the panorama, which fills their holes, and
/// their layer says so with `under`. See [`still_over`].
///
/// `holes` is the map's [`holes_in_the_black`]: those are not drawn, and the
/// console blacks the screen around the hole. And `blacks`, the ones that
/// are [`blacks_over_the_screen`]: not drawn either, the console darkens
/// what is under them.
///
/// `slides` is where the moves of the map take each number sideways, as
/// the scan wrote it down: one that the screen's sides cut where it is
/// shown is drawn where one of them leaves it whole —see [`slid_center`]—.
/// And `moved_up`, where they take it up or down: one of those is kept
/// whole, fed row by row if it has to be —see [`rises`]—.
#[allow(clippy::too_many_arguments)]
pub fn big_for_map(
    game_dir: &Path,
    keys: &[Key],
    zooms: &[(i32, i32)],
    slides: &[(i32, i32)],
    moved_up: &[(i32, i32)],
    whose: &str,
    cropped: &Cropped,
    small: &(dyn Fn(&Key) -> bool + Sync),
    under: Option<(&Path, &BTreeSet<(i64, String)>)>,
    holes: &BTreeSet<(i64, String)>,
    blacks: &BTreeSet<(i64, String)>,
) -> Result<Vec<Big>> {
    let one = |key: &Key| -> Result<Option<Big>> {
        let name = key.name.as_str();
        let Some(path) = file_of(game_dir, key) else {
            return Ok(None);
        };
        // A shadow is never drawn: see [`shadow_spans`].
        if cropped.shadow(name) || !is_big(&path, key, cropped)? && !small(key) {
            return Ok(None);
        }
        let (cx, cy) = big_center(key);
        let zoom = i64::from(key.zoom);
        let (mut width, mut height) = png_size(&path)?;
        // One drawn for the console, by the size RM2k would scale to it, as
        // in `convert`.
        if cropped.for_console(name) {
            (width, height) = (
                (width * RM_WIDTH).div_euclid(WIDTH),
                (height * RM_HEIGHT).div_euclid(HEIGHT),
            );
        }
        let hole =
            if shown_in(key, holes) && cropped.of(name).is_none() && !cropped.for_console(name) {
                hole_lines(&path, (cx, cy))?
            } else {
                None
            };
        if hole.is_some() {
            outln!(
                "  {whose}: the picture {} is black with a hole: the screen is blacked around it, nothing drawn",
                crate::text::quoted(name)
            );
        }
        let dims = shown_in(key, blacks)
            && cropped.of(name).is_none()
            && !cropped.for_console(name)
            && covers_the_screen((cx, cy), (zoomed(width, zoom), zoomed(height, zoom)));
        if dims {
            outln!(
                "  {whose}: the picture {} is black over the whole screen: what is under it is darkened, nothing drawn",
                crate::text::quoted(name)
            );
        }
        let shown = cx;
        let cx = if cropped.of(name).is_none() && !moved_to_another_size(key, zooms) {
            slid_center(key, cx, zoomed(width, zoom), slides)
        } else {
            cx
        };
        if cx != shown {
            outln!(
                "  {whose}: the picture {} is drawn at x {cx}, where a move of its number leaves it whole, and slides from x {shown}",
                crate::text::quoted(name)
            );
        }
        // Only one with holes —a quarter of it or more, as a picture that
        // is part of a map, `map_pictures`—: over an opaque one the small
        // pictures under its number would come out in front of it.
        let panorama = match under {
            Some((panorama, still))
                if cropped.of(name).is_none()
                    && !cropped.for_console(name)
                    && zoom == 100
                    && !moved_to_another_size(key, zooms)
                    && shown_in(key, still)
                    && key.transparent_color
                    && crate::map_pictures::holes(&path)?
                        >= crate::map_pictures::OPAQUE_HOLES_MIN =>
            {
                Some(panorama)
            }
            _ => None,
        };
        let layer = images::background(
            &path,
            key.transparent_color,
            cx,
            cy,
            zoom,
            cropped.of(name),
            cropped.for_console(name),
            BIG_PALETTES,
            BIG_FIRST_PALETTE,
            BIG_TILES,
            BIG_ROWS,
            moved_to_another_size(key, zooms) && !dims,
            panorama,
            // Not one that zooms, whose texture is of a layer that is all
            // in VRAM; nor a cropped one, which is the screen; nor one over
            // its panorama, which no move scrolls.
            rises(key, moved_up)
                && !moved_to_another_size(key, zooms)
                && cropped.of(name).is_none()
                && panorama.is_none()
                && hole.is_none()
                && !dims,
        )?;
        if layer.as_ref().is_some_and(|l| !l.fed.is_empty()) {
            outln!(
                "  {whose}: the picture {} is fed to the background layer row by row as it scrolls: its canvas is {} rows",
                crate::text::quoted(name),
                layer.as_ref().map_or(0, |l| l.rows)
            );
        }
        let Some(layer) = layer else {
            outln!(
                "  {whose}: the picture {} doesn't fit the background layer even cut to the screen",
                crate::text::quoted(name)
            );
            return Ok(None);
        };
        if let Some(panorama) = panorama {
            outln!(
                "  {whose}: the picture {} is drawn over the panorama {}, which shows through its holes",
                crate::text::quoted(name),
                crate::text::quoted(&panorama.file_stem().unwrap_or_default().to_string_lossy())
            );
        }
        Ok(Some(Big {
            key: key.clone(),
            layer: BigLayer {
                drawn: layer,
                center: [cx, cy],
                half: [
                    zoomed(width, zoom).div_euclid(2),
                    zoomed(height, zoom).div_euclid(2),
                ],
                under: panorama.map(|p| p.to_string_lossy().into_owned()),
                hole,
                dims,
                keeps_objects: false,
                pieces: None,
            },
        }))
    };
    // Each on a thread of its own, while there are any: one of the whole
    // screen takes seconds, and until 2026-12-22 a map's went one after
    // another. Ib's map 28 has seventy, a quarter of an hour.
    let mut out = Vec::new();
    for done in threads::each(keys.len(), |k| one(&keys[k])) {
        out.extend(done.said()?);
    }
    Ok(out)
}

/// A map's veil: a translucent picture over the whole screen, which the
/// console draws in BG2 blended with the map —see `request::Veil` in Wally
/// and `veil.s` in the runtime—, instead of as a big picture, which would
/// take the map off the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Veil {
    pub number: i32,
    pub name: String,
    pub path: PathBuf,
    /// Its size on the console's screen: RM2k's, four fifths across and
    /// fourteen fifteenths down, rounded up. Wally carries it rounded up to
    /// a cell; the scroll is counted from half of this.
    pub size: (i64, i64),
    pub tone: [i32; 4],
    /// RM2k's transparency while it is seen, which the console does at
    /// 50 %.
    pub transparency: i32,
    /// Whether its shows ask for RM2k's wave, which the veil does not do.
    pub wave: bool,
    /// Whether it fades: some show or move puts it at transparency 100,
    /// which the console draws as the veil up and not seen. See
    /// [`veil_for_map`].
    pub fades: bool,
    /// Whether it has holes —pixels of its colour key—, where the map shows
    /// as it is: see `request::Veil::holed` in Wally.
    pub holed: bool,
    /// The zoom it is drawn at, in percent: its shows', unless
    /// [`veil_window`] fits its repeat to BG3's tilemap.
    pub zoom: i32,
    /// The zoom its shows give it, in percent.
    pub shown_zoom: i32,
    /// Its file's size, in RM2k's pixels.
    pub art: (i64, i64),
    /// Where its shows and moves put its centre, in RM2k's pixels of the
    /// screen: what [`Veil::seen`] is counted from.
    pub places: Vec<(i32, i32)>,
    /// The part of it the console's screen ever shows, on the console's
    /// pixels of the picture scaled to [`Veil::size`]: see [`Veil::seen`].
    pub seen: Rect,
    /// The smallest shift across that leaves its file the same, in its
    /// file's pixels, if one shorter than its width does: `cloudsky` is two
    /// copies of a 320-pixel mist. See [`veil_window`].
    pub repeat: Option<i64>,
    /// That part, if only it is drawn: a veil too big for BG3's tilemap
    /// over a panorama of the map's own, whose screen never shows more of
    /// it than the tilemap holds. Set by the caller, which knows the map's
    /// panorama: see `veil_window` in `maps.rs`.
    pub window: Option<Rect>,
}

/// A rectangle, `(x, y, width, height)`.
pub type Rect = (i64, i64, i64, i64);

/// The largest veil, its whole on the console's screen, that is scaled:
/// Wally scales it three times each way, as a tile that repeats —see
/// `veil_panorama` there—, and 2^21 pixels are some 72 MB of it at four
/// bytes each. The Way's mist at 290 %, the largest any game shows, is
/// 1485x655.
const VEIL_AREA_MAX: i64 = 1 << 21;

impl Veil {
    /// What Wally is asked: see `request::Veil` there.
    pub fn asked(&self) -> wally::request::Veil {
        wally::request::Veil {
            name: self.name.clone(),
            path: self.path.clone(),
            size: (self.size.0 as usize, self.size.1 as usize),
            tone: self.tone,
            holed: self.holed,
            window: self.window,
            // Under the console's half: see `pull_toward` in Wally.
            opacity: (self.transparency > 50).then_some(100 - self.transparency),
        }
    }

    /// Its size on the console's screen at `zoom`: see [`Veil::size`].
    fn size_at(art: (i64, i64), zoom: i32) -> (i64, i64) {
        let (w, h) = (zoomed(art.0, zoom.into()), zoomed(art.1, zoom.into()));
        (
            (w * WIDTH).div_euclid(RM_WIDTH) + i64::from((w * WIDTH) % RM_WIDTH != 0),
            (h * HEIGHT).div_euclid(RM_HEIGHT) + i64::from((h * HEIGHT) % RM_HEIGHT != 0),
        )
    }

    /// The part of a veil of console size `size` that the console's screen
    /// shows with its centre at each of `places`: the scroll the event
    /// compiler gives each place —half the size less the centre on the
    /// console's screen, see `compile_veil` there— and a screen from it,
    /// all of them together. A move goes in a straight line from one place
    /// to the next, so the part around them all holds every place between.
    fn seen(size: (i64, i64), places: &[(i32, i32)]) -> Rect {
        let scroll = |(x, y): (i32, i32)| {
            (
                size.0 / 2 - (i64::from(x) * 4).div_euclid(5),
                size.1 / 2 - (i64::from(y) * 14).div_euclid(15),
            )
        };
        let mut scrolls = places.iter().map(|&p| scroll(p));
        let Some(first) = scrolls.next() else {
            return (0, 0, WIDTH, HEIGHT);
        };
        let (mut x0, mut y0, mut x1, mut y1) = (first.0, first.1, first.0, first.1);
        for (x, y) in scrolls {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        (x0, y0, x1 - x0 + WIDTH, y1 - y0 + HEIGHT)
    }

    /// Its entry in the map's table for the event compiler.
    pub fn entry(&self) -> Picture {
        Picture {
            key: rm2k_snes_events::request::Key {
                key: PictureKey {
                    number: self.number,
                    name: self.name.clone(),
                    zoom: 100,
                    ..PictureKey::default()
                },
                ..Default::default()
            },
            // The scroll is counted from half its size; if only a window
            // of it is drawn, from the window's corner, which is where the
            // tilemap starts.
            place: Place::Veil {
                plane: rm2k_snes_events::request::VeilPlane::Veil,
                half: {
                    let (x, y, _, _) = self.window.unwrap_or_default();
                    ((self.size.0 / 2 - x) as i32, (self.size.1 / 2 - y) as i32)
                },
            },
        }
    }
}

/// What becomes of the veil a map shows —see [`veil_for_map`]—: drawn in
/// BG2, or left out.
#[derive(Debug)]
pub enum VeilFate {
    Drawn(Veil),
    /// On a map whose own panorama is seen, which takes the layer the veil
    /// would go in —see `draw_converted` in Wally's `layers.rs` for each
    /// way—. As a big picture it took the map off the screen, and on
    /// Vampires Dawn's mountains the clouds were all that was seen; left
    /// out, the map and its panorama are seen without it —taro's, on
    /// 2026-12-01: `vampires-dawn-clouds-over-a-panorama-still-hide-the-map`
    /// in the tasks—.
    LeftOut(Veil),
}

/// A map's own panorama, as the veil sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnPanorama {
    None,
    /// The map covers it everywhere, so it is never seen and BG2 is free:
    /// Wally draws the veil there instead —Vampires Dawn's Schauerwald—.
    Hidden,
    /// It goes any other way, and the veil has no layer.
    Seen,
    /// It is seen, and the veil goes over it in BG3: `Way::Veiled` in
    /// Wally, the map, its panorama and the veil each in a layer of mode
    /// 1 —`a-veil-over-a-scrolling-panorama-in-mode-1` in the tasks,
    /// taro's, 2026-12-01—.
    UnderVeil,
}

/// The fate of `veil` on a map with `own` panorama.
pub fn veil_fate(veil: Option<Veil>, own: OwnPanorama) -> Option<VeilFate> {
    veil.map(|v| match own {
        OwnPanorama::Seen => VeilFate::LeftOut(v),
        OwnPanorama::None | OwnPanorama::Hidden | OwnPanorama::UnderVeil => VeilFate::Drawn(v),
    })
}

/// The translucency the console does: half and half, from a quarter to
/// three quarters —`PIC_HALF` and `PIC_HIDDEN` in the runtime's
/// `picture.s`—.
const VEIL_TRANSPARENCY: std::ops::RangeInclusive<i32> = 25..=75;

/// The transparency a veil is shown or moved to and not seen, which the
/// console draws as the veil up and off the main screen: RM2k's fade in
/// from nothing and out to it.
const VEIL_UNSEEN: i32 = 100;

/// Whether a veil's show or move at `transparency` leaves it seen: the
/// console's half from a quarter to three quarters. The event compiler
/// draws the line at the same place: see `compile_veil` there.
fn veil_seen(transparency: i32) -> bool {
    VEIL_TRANSPARENCY.contains(&transparency)
}

/// The veil `map` shows, if it shows one: a picture under one number that
/// every `ShowPicture` of that number on the map shows by the same name,
/// **with the screen and by a constant, translucent** —from a quarter to
/// three quarters, which the console does at half— **or unseen**, at
/// transparency 100, and all of them at the same zoom, tone and colour
/// key; whose `MovePicture`s go by a constant too, keeping all that but
/// the transparency, which goes between those —still, sliding, fading—;
/// and that is seen somewhere. One such number on the map, or none: two
/// veils would want BG2 both. A wave is not done: the veil goes still, and
/// [`Veil::wave`] says it for the log. A fade is a step: the console draws
/// the veil hidden or at half, and a move from one to the other changes it
/// halfway —see `veil.s` in the runtime—.
///
/// An opaque veil **covers the whole screen** wherever a show or a move
/// puts it: the console blends BG2 whole, and the layer would show its
/// other edge where RM2k shows the map clear. One with holes —its colour
/// key, the only holes it takes— shows the map as it is through them, and
/// may leave RM2k's screen uncovered: the layer repeats, and what goes
/// there is more of it.
///
/// Tradan's clouds in Vampires Dawn, map 170: `cloudsky`, two copies of a
/// sky side by side, at transparency 40, slid one copy's width every ten
/// seconds by a parallel page, which loops with no seam. Zounds' dream,
/// map 30: `fog2` at 110 %, half transparent and reddish, with a wave. And
/// Vampires Dawn's world, map 1: `Night1`, sparse clouds over its colour
/// key, shown at 100, faded to 60, slid and faded out by a parallel page.
///
/// **Not a black one**: that darkens the map by what it asks, and takes no
/// layer. See [`blacks_over_the_screen`].
pub fn veil_for_map(game_dir: &Path, map: &GameMap) -> Result<Option<Veil>> {
    let commands: Vec<&Command> = map.all_commands().collect();
    if commands.iter().any(|c| c.code == CHANGE_PBG) {
        return Ok(None);
    }
    let blacks = blacks_over_the_screen(game_dir, commands.iter().copied())?;
    // The shows, by number: the name; the zoom, colour key and effect; the
    // tone; and the places, with the transparency at each.
    type Shows = (String, [i32; 3], [i32; 4], Vec<(i32, i32, i32)>);
    let mut shows: BTreeMap<i32, Option<Shows>> = BTreeMap::new();
    for c in &commands {
        let p = &c.parameters;
        if c.code != SHOW_PICTURE || p.is_empty() {
            continue;
        }
        let fits = p.len() >= 13
            && p[1] == 0
            && p[4] == 0
            && (1..=PICTURE_ZOOM_MAX).contains(&p[5])
            && (veil_seen(p[6]) || p[6] == VEIL_UNSEEN)
            && (p[12] == 0 || p[12] == 2)
            && p.get(14).is_none_or(|&b| b == 0 || b == p[6]);
        // The transparency apart: a veil fades between its two.
        let how = [p[5], p[7], p[12]];
        let entry = shows.entry(p[0]).or_insert_with(|| {
            fits.then(|| {
                (
                    c.string.to_lowercase(),
                    how,
                    [p[8], p[9], p[10], p[11]],
                    Vec::new(),
                )
            })
        });
        match entry {
            Some((name, h, tone, at))
                if fits
                    && *name == c.string.to_lowercase()
                    && *h == how
                    && *tone == [p[8], p[9], p[10], p[11]] =>
            {
                at.push((p[2], p[3], p[6]));
            }
            _ => *entry = None,
        }
    }
    let mut found = Vec::new();
    for (number, shown) in shows {
        let Some((name, [zoom, keyed, effect], tone, mut at)) = shown else {
            continue;
        };
        if blacks.contains(&(i64::from(number), name.clone())) {
            continue;
        }
        let moves_fit = commands
            .iter()
            .filter(|c| c.code == MOVE_PICTURE && c.parameters.first() == Some(&number))
            .all(|c| {
                let p = &c.parameters;
                let fits = p.len() >= 15
                    && p[1] == 0
                    && p[5] == zoom
                    && (veil_seen(p[6]) || p[6] == VEIL_UNSEEN)
                    && [p[8], p[9], p[10], p[11]] == tone
                    && p[12] == effect;
                if fits {
                    at.push((p[2], p[3], p[6]));
                }
                fits
            });
        if !moves_fit {
            continue;
        }
        // Seen somewhere, at the first translucency it is seen at: the log
        // says it, and the console draws any at half.
        let Some(transparency) = at.iter().map(|a| a.2).find(|&t| veil_seen(t)) else {
            continue;
        };
        let fades = at.iter().any(|a| a.2 == VEIL_UNSEEN);
        let Some(path) = path_of(game_dir, &name) else {
            continue;
        };
        // Read as RM2k reads it, with its colour key if the shows ask for
        // it: a pixel of that colour would be a hole, which the console's
        // veil cannot have.
        let art = if keyed != 0 {
            rm2k_render::picture::read_rm2k(&path)
        } else {
            rm2k_render::picture::read_unkeyed(&path)
        }
        .map_err(|e| Stop::new(format!("picture {name:?}: {e}")))?;
        let (w, h) = (
            zoomed(art.width as i64, zoom.into()),
            zoomed(art.height as i64, zoom.into()),
        );
        // RM2k puts the corner at the centre less half the size.
        let covers = at.iter().all(|&(x, y, _)| {
            let (x0, y0) = (i64::from(x) - w / 2, i64::from(y) - h / 2);
            x0 <= 0 && y0 <= 0 && x0 + w >= RM_WIDTH && y0 + h >= RM_HEIGHT
        });
        // Holes where its colour key makes them, and nowhere else: the
        // console blends a pixel whole or not at all, so a picture's own
        // alpha it cannot do.
        let holed = art.rgba.chunks_exact(4).any(|px| px[3] != 255);
        let alpha = art
            .rgba
            .chunks_exact(4)
            .any(|px| px[3] != 0 && px[3] != 255);
        // With holes it may leave an edge uncovered, but it is a screen at
        // least: a smaller picture with holes is a picture.
        let screen = w >= RM_WIDTH && h >= RM_HEIGHT;
        if (holed && (keyed == 0 || alpha)) || !(covers || (holed && screen)) {
            continue;
        }
        let art_size = (art.width as i64, art.height as i64);
        let size = Veil::size_at(art_size, zoom);
        if size.0 * size.1 > VEIL_AREA_MAX {
            outln!(
                "  map {}: picture {number} {} would be its veil, and at {zoom} % it is {}x{} on \
                 the console: more than the converter scales",
                map.id,
                crate::text::quoted(&name),
                size.0,
                size.1
            );
            continue;
        }
        let places: Vec<(i32, i32)> = at.iter().map(|&(x, y, _)| (x, y)).collect();
        found.push(Veil {
            number,
            name: path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or(name),
            path,
            size,
            tone,
            transparency,
            wave: effect != 0,
            fades,
            holed,
            zoom,
            shown_zoom: zoom,
            art: art_size,
            seen: Veil::seen(size, &places),
            places,
            repeat: repeat_across(&art),
            window: None,
        });
    }
    if found.len() > 1 {
        outln!(
            "  map {}: {} pictures could be its veil, and BG2 holds one: none is",
            map.id,
            found.len()
        );
        return Ok(None);
    }
    Ok(found.pop())
}

/// BG3's tilemap, which holds a veil over a panorama of the map's own: see
/// `Way::Veiled` in Wally.
pub const VEIL_BG3: (i64, i64) = (512, 256);

/// Draws only [`Veil::seen`] of `veil`, if the whole of it does not fit
/// BG3's tilemap and that part does: the only layer a veil has over a
/// panorama of the map's own is BG3, whose tilemap holds 512x256 and is no
/// ring, and a veil enlarged past the screen is mostly never seen. The
/// Way's mist, `cloudsky` at 175 % on map 7, is 896x396 on the console,
/// and the screen shows 256x224 of it, still in the middle.
///
/// **A part wider than the tilemap, of a picture that repeats across**, is
/// drawn at the zoom nearest its own whose repeat —or a few of them, that
/// its width is made of— is the tilemap's width, or a half or a quarter of
/// it: then the tilemap holds whole repeats, and its own wrap carries the
/// slide on as far as it goes. The Way's intro,
/// its map 29, slides `cloudsky` —two copies of a 320-pixel mist— at 250 %
/// from (500, 141) to (0, 120), and the screen shows 656 of its columns
/// on the way; at 200 % its repeat is 640 of RM2k's pixels, 512 of the
/// console's, and the mist slides as far and as fast, a fifth smaller.
/// Only a zoom that makes the repeat a whole number of pixels, so that it
/// wraps with no seam, at which the veil still covers the screen wherever
/// it goes, and whose part fits down.
///
/// A veil whose part does not fit either way stays whole, and Wally says
/// it does not fit.
pub fn veil_window(veil: &mut Veil) {
    let rounded = |(w, h): (i64, i64)| ((w + 7) / 8 * 8, (h + 7) / 8 * 8);
    let fits = |(w, h): (i64, i64)| w <= VEIL_BG3.0 && h <= VEIL_BG3.1;
    if fits(rounded(veil.size)) {
        return;
    }
    let (_, _, w, h) = veil.seen;
    if fits(rounded((w, h))) {
        veil.window = Some(veil.seen);
        return;
    }
    let Some(repeat) = veil.repeat else {
        return;
    };
    // Any whole number of repeats that the file's width is made of repeats
    // too, taken to the zoom that makes it `VEIL_BG3.0 / k` of the
    // console's pixels: five fourths of that on RM2k's screen.
    let repeats = (1..=veil.art.0 / repeat)
        .map(|n| n * repeat)
        .filter(|r| veil.art.0 % r == 0);
    let zooms = repeats.flat_map(|r| {
        [1, 2, 4].into_iter().filter_map(move |k| {
            let rm = VEIL_BG3.0 * RM_WIDTH / WIDTH / k;
            (rm * 100 % r == 0).then_some(rm * 100 / r)
        })
    });
    let best = zooms
        .filter(|&zoom| (1..=i64::from(PICTURE_ZOOM_MAX)).contains(&zoom))
        .filter(|&zoom| {
            let (zw, zh) = (zoomed(veil.art.0, zoom), zoomed(veil.art.1, zoom));
            zw * 100 == veil.art.0 * zoom
                && veil.places.iter().all(|&(x, y)| {
                    let (x0, y0) = (i64::from(x) - zw / 2, i64::from(y) - zh / 2);
                    x0 <= 0 && y0 <= 0 && x0 + zw >= RM_WIDTH && y0 + zh >= RM_HEIGHT
                })
        })
        .filter_map(|zoom| {
            let zoom = i32::try_from(zoom).ok()?;
            let size = Veil::size_at(veil.art, zoom);
            let seen = Veil::seen(size, &veil.places);
            (size.0 * size.1 <= VEIL_AREA_MAX && fits(rounded((VEIL_BG3.0, seen.3))))
                .then_some((zoom, size, seen))
        })
        .min_by_key(|&(zoom, _, _)| (zoom - veil.zoom).abs());
    if let Some((zoom, size, seen)) = best {
        veil.zoom = zoom;
        veil.size = size;
        // One repeat from the picture's left edge: column `x` of the layer
        // is column `x` of the picture, and of every repeat after it.
        veil.seen = (0, seen.1, VEIL_BG3.0, seen.3);
        veil.window = Some(veil.seen);
    }
}

/// The smallest shift across, shorter than its width, that leaves every
/// pixel of `art` the same, wrapping at its right edge: the width of what
/// it repeats.
fn repeat_across(art: &rm2k_render::Picture) -> Option<i64> {
    let (w, h) = (art.width, art.height);
    (1..w).filter(|p| w % p == 0).find_map(|p| {
        let same = (0..h).all(|y| {
            let row = &art.rgba[y * w * 4..(y + 1) * w * 4];
            row[..(w - p) * 4] == row[p * 4..]
        });
        same.then_some(p as i64)
    })
}

/// Whether a big picture is taken wherever it is shown, or only over a
/// black screen —see [`over_black`]—: one enlarged past 100 % only there.
///
/// A big picture hides the map —see the book's "What large pictures do not
/// model"—, and what games show over 100 % on a map is mostly laid over
/// it: The Way's mist, `cloudsky`, at 135 to 290 % and translucent on six
/// maps, its forests' foregrounds at 140 %, its shadows at 110 %. Until
/// the console enlarged pictures, on 2026-12-11, none of those was shown
/// and the map was seen without them; taken as big pictures, those maps
/// went black under a mist or a foreground. Over black nothing is hidden.
/// The mist is `the-way-the-mist-pictures-are-not-drawn`, a layer of its
/// own over the map. A small one over 100 % goes in the sprites as any.
pub fn big_anywhere(key: &Key) -> bool {
    key.zoom <= 100
}

/// The pictures `map`'s pages show **over a black screen**, by number and
/// name in lowercase: a `ShowPicture` after a `TintScreen` to black in its
/// page —red, green and blue at 0—, with no other tint between them; placed
/// by a constant and with the screen, which is how the background layer
/// draws it.
///
/// Those can go in the background layer when the map has no room for them
/// in its sprites: the layer hides the map and its characters, which over
/// black are not seen anyway, and its transparency darkens, which over
/// black is exact. The Book of Three's ending does it: it tints map 69 and
/// map 72 black and shows its credits and its quotes there, centred, fading
/// in and out, and the maps' tiles leave no room for them in the sprites.
/// A tint before the page —the map entered black, another page's— is not
/// seen: the rule only takes what it can be sure of.
pub fn over_black(map: &GameMap) -> BTreeSet<(i64, String)> {
    let mut out = BTreeSet::new();
    for event in &map.events {
        for page in &event.pages {
            let mut black = false;
            for c in &page.commands {
                let p = &c.parameters;
                match c.code {
                    TINT_SCREEN if p.len() >= 3 => black = p[..3] == [0, 0, 0],
                    SHOW_PICTURE if black && p.len() >= 5 && p[1] == 0 && p[4] == 0 => {
                        out.insert((p[0] as i64, c.string.to_lowercase()));
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// The pictures `map`'s pages show **over a black picture** of the whole
/// screen, as [`over_black`] answers the ones over a black tint: a
/// `ShowPicture` with one up under a lower number in its page, opaque or on
/// its way to it. In the background layer, over black too, its fade is
/// exact, and in the objects it would be two jumps: Desert Nightmare's
/// "Once upon a time", `Introtext` on map 6, and its game over, which it
/// shows as RM2k does over `Schwarz`.
pub fn over_a_black_picture(game_dir: &Path, map: &GameMap) -> Result<BTreeSet<(i64, String)>> {
    let mut black: HashMap<(String, bool), bool> = HashMap::new();
    let mut out = BTreeSet::new();
    for page in map.events.iter().flat_map(|e| &e.pages) {
        // The black ones up, and whether each is, or will be, opaque.
        let mut up: BTreeMap<i32, bool> = BTreeMap::new();
        for c in &page.commands {
            let p = &c.parameters;
            match c.code {
                SHOW_PICTURE if p.len() >= 8 => {
                    let name = c.string.to_lowercase();
                    if p[1] == 0 && p[4] == 0 && up.range(..p[0]).any(|(_, &opaque)| opaque) {
                        out.insert((i64::from(p[0]), name.clone()));
                    }
                    let file = (name, p[7] != 0);
                    if !black.contains_key(&file) {
                        let is = match path_of(game_dir, &c.string) {
                            Some(path) => covers_in_black(&path, file.1)?,
                            None => false,
                        };
                        black.insert(file.clone(), is);
                    }
                    up.remove(&p[0]);
                    if black[&file] {
                        up.insert(p[0], p[6] == 0);
                    }
                }
                MOVE_PICTURE if p.len() >= 7 => {
                    if let Some(opaque) = up.get_mut(&p[0]) {
                        *opaque = p[6] == 0;
                    }
                }
                ERASE_PICTURE if !p.is_empty() => {
                    up.remove(&p[0]);
                }
                _ => {}
            }
        }
    }
    Ok(out)
}

/// Whether the picture at `path` is RM2k's whole screen or more, all black
/// and with nothing transparent, shown with its colour key if `keyed`.
fn covers_in_black(path: &Path, keyed: bool) -> Result<bool> {
    // Asked of the same files map after map.
    static ASKED: Mutex<BTreeMap<(PathBuf, bool), bool>> = Mutex::new(BTreeMap::new());
    let file = (path.to_path_buf(), keyed);
    if let Some(&is) = ASKED.lock().expect("no thread panics with it").get(&file) {
        return Ok(is);
    }
    let is = all_black(path, keyed)?;
    ASKED
        .lock()
        .expect("no thread panics with it")
        .insert(file, is);
    Ok(is)
}

fn all_black(path: &Path, keyed: bool) -> Result<bool> {
    let (w, h) = png_size(path)?;
    if w < RM_WIDTH || h < RM_HEIGHT {
        return Ok(false);
    }
    let art = if keyed {
        rm2k_render::picture::read_rm2k(path)
    } else {
        rm2k_render::picture::read_unkeyed(path)
    }
    .map_err(|e| crate::fail::Stop::new(format!("{}: {e}", path.display())))?;
    Ok(art.rgba.chunks(4).all(|px| px == [0, 0, 0, 255]))
}

/// Whether a picture of `size` with its centre at `center`, both in RM2k's
/// pixels, leaves none of RM2k's screen uncovered.
fn covers_the_screen(center: (i64, i64), size: (i64, i64)) -> bool {
    let (x0, y0) = (
        center.0 - size.0.div_euclid(2),
        center.1 - size.1.div_euclid(2),
    );
    x0 <= 0 && y0 <= 0 && x0 + size.0 >= RM_WIDTH && y0 + size.1 >= RM_HEIGHT
}

/// The pictures `commands` show that are **black over the whole screen**,
/// by number and name in lowercase: a file of RM2k's screen or more, all
/// black and opaque, that no show nor move of its number tones past 100
/// —a tone that brightens lifts the black: The Longing Ribbon's flash is a
/// black picture toned white— and shown without an effect, whose wave would
/// uncover the sides.
///
/// Black over the screen at transparency `t` is the screen at `t` per cent
/// of its colours, so the console draws nothing: its palettes are scaled,
/// as a `TintScreen`'s are, and the map stays there, dark —the runtime's
/// screen_dim.s—. As a big picture it took the map off, so what RM2k shows
/// darkened was black: Ib's "Return to title?", at transparency 20, which
/// its common events ask over any map.
///
/// The caller asks where each is put, which has to cover the screen too:
/// see [`big_for_map`]. A move that takes it elsewhere or to another size
/// only changes its transparency.
pub fn blacks_over_the_screen<'a>(
    game_dir: &Path,
    commands: impl IntoIterator<Item = &'a Command>,
) -> Result<BTreeSet<(i64, String)>> {
    let (mut out, mut spoilt) = (BTreeSet::new(), BTreeSet::new());
    let mut brightened: BTreeSet<i64> = BTreeSet::new();
    let brightens = |p: &[i32]| p[8..11].iter().any(|&c| c > 100);
    for c in commands {
        let p = &c.parameters;
        match c.code {
            SHOW_PICTURE if p.len() >= 13 => {
                let Some(path) = path_of(game_dir, &c.string) else {
                    continue;
                };
                let key = (i64::from(p[0]), c.string.to_lowercase());
                if covers_in_black(&path, p[7] != 0)?
                    && !brightens(p)
                    && p[12] == 0
                    && p.get(14).is_none_or(|&b| b == 0 || b == p[6])
                {
                    out.insert(key);
                } else {
                    spoilt.insert(key);
                }
            }
            MOVE_PICTURE if p.len() >= 11 && brightens(p) => {
                brightened.insert(i64::from(p[0]));
            }
            _ => {}
        }
    }
    out.retain(|k| !spoilt.contains(k) && !brightened.contains(&k.0));
    Ok(out)
}

/// [`blacks_over_the_screen`] of a map: its pages' commands, and those of
/// the common events that show one, which its pages may call.
pub fn blacks_on_map(game: &crate::game::Game, map: &GameMap) -> Result<BTreeSet<(i64, String)>> {
    let mut commands: Vec<&Command> = map.all_commands().collect();
    for common in game.db.common_events.values() {
        if !blacks_over_the_screen(&game.game_dir, common)?.is_empty() {
            commands.extend(common);
        }
    }
    blacks_over_the_screen(&game.game_dir, commands)
}

/// What a console's screen shows of RM2k's, unscaled, when both follow the
/// hero: its first column and row on it. `PIC_RM_LEFT` and `PIC_RM_TOP` in
/// the runtime's picture_far.s, which says where they come from.
const RM_LEFT: i64 = 24;
const RM_TOP: i64 = 8;

/// The pictures `map`'s pages show **alone over the map**, by number and
/// name in lowercase, each with where its centre is put: placed by a constant
/// and with the screen, at their size, untoned, without an effect, never
/// moved, opaque as the console draws one —a transparency its objects would
/// not mix, `PIC_HALF` in the runtime's picture.s—, and with no other
/// picture up in the page. What is seen around such a one is it, and
/// through its holes, the map: see [`hole_lines`].
fn alone_over_the_map(map: &GameMap) -> BTreeMap<(i64, String), BTreeSet<(i32, i32)>> {
    let moved: BTreeSet<i32> = map
        .all_commands()
        .filter(|c| c.code == MOVE_PICTURE && !c.parameters.is_empty())
        .map(|c| c.parameters[0])
        .collect();
    let mut out: BTreeMap<(i64, String), BTreeSet<(i32, i32)>> = BTreeMap::new();
    let mut spoilt = BTreeSet::new();
    for page in map.events.iter().flat_map(|e| &e.pages) {
        let mut up: BTreeMap<i32, (i64, String)> = BTreeMap::new();
        for c in &page.commands {
            let p = &c.parameters;
            match c.code {
                SHOW_PICTURE if p.len() >= 13 => {
                    let key = (i64::from(p[0]), c.string.to_lowercase());
                    up.insert(p[0], key.clone());
                    let whole = p[1] == 0
                        && p[4] == 0
                        && p[5] == 100
                        && p[6] < MIXED_FROM
                        && p[7] != 0
                        && p[8..12] == [100, 100, 100, 100]
                        && p[12] == 0
                        && p.get(14).is_none_or(|&b| b < MIXED_FROM)
                        && !moved.contains(&p[0]);
                    if whole {
                        out.entry(key).or_default().insert((p[2], p[3]));
                    } else {
                        spoilt.insert(key);
                    }
                    if up.len() > 1 {
                        spoilt.extend(up.values().cloned());
                    }
                }
                ERASE_PICTURE if !p.is_empty() => {
                    up.remove(&p[0]);
                }
                // A map change erases them.
                TELEPORT => up.clear(),
                _ => {}
            }
        }
    }
    out.retain(|k, _| !spoilt.contains(k));
    out
}

/// The pictures `map`'s pages show that are **a hole in the black**, by
/// number and name in lowercase, as [`over_black`] answers them: alone over
/// the map, and black with a hole wherever they are put. See [`hole_lines`].
/// Nor are they part of their map, which [`crate::map_pictures`] would draw
/// them into: the dark goes with the hero.
pub fn holes_in_the_black(game_dir: &Path, map: &GameMap) -> Result<BTreeSet<(i64, String)>> {
    let mut out = BTreeSet::new();
    for (key, centers) in alone_over_the_map(map) {
        let Some(path) = path_of(game_dir, &key.1) else {
            continue;
        };
        let mut all = true;
        for center in centers {
            all &= hole_lines(&path, wide(center))?.is_some();
        }
        if all {
            out.insert(key);
        }
    }
    Ok(out)
}

/// The transparency from which the console mixes a picture half and half,
/// and under which it draws it opaque: `PIC_HALF` in the runtime's
/// picture.s.
const MIXED_FROM: i32 = 25;

/// Where the map is seen through a picture of the whole screen that is
/// **black with a hole**: for each line of the console's screen, the first
/// and the last column that are not blacked, `[255, 0]` on a line with
/// none. `None` for any other picture, which is drawn: one that does not
/// cover RM2k's screen from `center`, that draws any other colour, with two
/// stretches of hole on a line, or with no hole on the console's screen.
///
/// Such a picture is a light in the dark: Ib's candle, on map 122. Drawn as
/// a big picture it hides the map, and what is seen through its hole is
/// black too. The console has it for nothing instead: its colour math
/// blacks the screen outside a window, characters included, and a window's
/// edges change line by line by HDMA —the runtime's screen_hole.s—. Only
/// black, because that is what the math forces; and one stretch a line,
/// because the other window is the message window's.
///
/// **It is not scaled** as the screen's pictures are: what is seen through
/// it is the map, which is not. The hole is where RM2k has it from the
/// hero, as a picture that goes with the map is placed.
fn hole_lines(path: &Path, center: (i64, i64)) -> Result<Option<Vec<[u8; 2]>>> {
    let art = rm2k_render::picture::read_rm2k(path)
        .map_err(|e| crate::fail::Stop::new(format!("{}: {e}", path.display())))?;
    let (w, h) = (art.width as i64, art.height as i64);
    let (x0, y0) = (center.0 - w.div_euclid(2), center.1 - h.div_euclid(2));
    if x0 > 0 || y0 > 0 || x0 + w < RM_WIDTH || y0 + h < RM_HEIGHT {
        return Ok(None);
    }
    // Black on the console's fifteen bits.
    let black = |px: &[u8]| px[..3].iter().all(|c| c >> 3 == 0);
    if !art.rgba.chunks(4).all(|px| px[3] == 0 || black(px)) {
        return Ok(None);
    }
    let mut lines = Vec::with_capacity(HEIGHT as usize);
    for y in 0..HEIGHT {
        let row = (y + RM_TOP - y0) * w;
        let open: Vec<i64> = (0..WIDTH)
            .filter(|x| art.rgba[(4 * (row + x + RM_LEFT - x0) + 3) as usize] == 0)
            .collect();
        if open.windows(2).any(|p| p[1] != p[0] + 1) {
            return Ok(None);
        }
        lines.push(match (open.first(), open.last()) {
            (Some(&l), Some(&r)) => [l as u8, r as u8],
            _ => [255, 0],
        });
    }
    Ok(lines.iter().any(|l| *l != [255, 0]).then_some(lines))
}

/// Whether the key, as the scan answers it, is one of `shown`'s, as
/// [`over_black`] and [`still_over`] answer them: placed by a constant and
/// with the screen.
pub fn shown_in(key: &Key, shown: &BTreeSet<(i64, String)>) -> bool {
    !key.by_variable
        && !key.map_fixed
        && shown.contains(&(i64::from(key.number), key.name.to_lowercase()))
}

/// The pictures `map`'s pages show by variables **with the screen where
/// RM2k shows its map**, by number and name in lowercase: on a map RM2k
/// never scrolls —its one screen or less, not looping—, the screen
/// pictures shown by the same two variables as one under the same number
/// that goes with the map. A name also shown by other variables with the
/// screen is not one of them.
///
/// The console scales a picture that goes with the screen, four fifths
/// across, and not one that goes with the map, so the two would land in
/// different places where RM2k puts them in the same one. Such a one goes
/// with the map: its image is not scaled, and the compiler gives its
/// `ShowPicture` `PICTURE_SCREEN` too, which lets it move as a screen
/// picture does. Desert Nightmare's dog, on map 11, runs as pictures with
/// the map by its event's screen place, and the hit one is shown at the
/// same variables with the screen and moved behind the warehouse's roof:
/// scaled, it landed sixteen pixels to the left, on the sand. Measured
/// over the eight games on 2026-11-23, it is the only one.
pub fn screen_on_map(map: &GameMap) -> BTreeSet<(i64, String)> {
    let one_screen =
        i64::from(map.width) * 16 <= RM_WIDTH && i64::from(map.height) * 16 <= RM_HEIGHT;
    if !one_screen || map.scroll_type != 0 {
        return BTreeSet::new();
    }
    let by_variable = || {
        map.events
            .iter()
            .flat_map(|e| &e.pages)
            .flat_map(|p| &p.commands)
            .filter(|c| c.code == SHOW_PICTURE && c.parameters.len() >= 5 && c.parameters[1] == 1)
    };
    let with_map: BTreeSet<(i32, i32, i32)> = by_variable()
        .filter(|c| c.parameters[4] != 0)
        .map(|c| (c.parameters[0], c.parameters[2], c.parameters[3]))
        .collect();
    let (mut same, mut other) = (BTreeSet::new(), BTreeSet::new());
    for c in by_variable().filter(|c| c.parameters[4] == 0) {
        let p = &c.parameters;
        let name = (i64::from(p[0]), c.string.to_lowercase());
        if with_map.contains(&(p[0], p[2], p[3])) {
            same.insert(name);
        } else {
            other.insert(name);
        }
    }
    &same - &other
}

/// Whether the picture of `key` **may be drawn over the room** of a map
/// RPG_RT never scrolls, though its `ShowPicture` says the screen: placed
/// by a constant and with the screen, a file of RM2k's whole screen or more
/// that draws little over its colour key —[`sparse`]—, on a map of 20x15
/// or less that does not loop. There RPG_RT's screen is the map
/// —easyrpg-player's `Game_Map::SetPositionX` clamps such a map's display to
/// 0, never centring it—, so the author may have drawn it over the room:
/// Desert Nightmare's roof scene, map 28, drops the warehouse monster's
/// silhouette on the skylight. The console, narrower, scrolls that room and
/// scales a screen picture four fifths across, so such a one lands beside
/// what it was drawn over.
///
/// Or it may be drawn over another picture that covers the screen —a
/// shrine's digits, the credits over a painting—, which scales with it and
/// has to stay with the screen. Which one it is, the converter does not
/// guess: it says where the picture is shown —[`where_shown`]—, and a port
/// whose picture goes over the room shows it with the map in its `data/`,
/// which on such a map RPG_RT draws the same.
pub fn over_the_room(game_dir: &Path, map: &GameMap, key: &Key, cropped: &Cropped) -> Result<bool> {
    let one_screen =
        i64::from(map.width) * 16 <= RM_WIDTH && i64::from(map.height) * 16 <= RM_HEIGHT;
    if !one_screen || map.scroll_type != 0 {
        return Ok(false);
    }
    if key.by_variable || key.map_fixed || key.with_map || cropped.of(&key.name).is_some() {
        return Ok(false);
    }
    let Some(path) = file_of(game_dir, key) else {
        return Ok(false);
    };
    let (w, h) = png_size(&path)?;
    if w < RM_WIDTH || h < RM_HEIGHT {
        return Ok(false);
    }
    sparse(&path, key, cropped.for_console(&key.name))
}

/// Where `events` show the pictures of `shown` —number and name in
/// lowercase, as [`over_the_room`] found them— by a constant and with the
/// screen: one line each to say how to show it with the map instead, with
/// the line of `file`, the map's dump, its parameters are on.
pub fn where_shown(
    file: &Path,
    events: &[crate::game::Event],
    shown: &BTreeSet<(i32, String)>,
) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(file).map_err(|e| crate::fail::io(file, e))?;
    let lines: Vec<&str> = text.lines().collect();
    // By name, as the game writes it: the lines and the events.
    let mut found: BTreeMap<String, (BTreeSet<usize>, BTreeSet<i32>)> = BTreeMap::new();
    for event in events {
        for c in event.pages.iter().flat_map(|p| &p.commands) {
            let q = &c.parameters;
            if c.code != SHOW_PICTURE || q.len() < 5 || q[1] != 0 || q[4] != 0 {
                continue;
            }
            if !shown.contains(&(q[0], c.string.to_lowercase())) {
                continue;
            }
            // The dump writes a command's parameters on one line, with its
            // string on it or on the next one.
            let params = format!(
                "\"parameters\": [{}]",
                q.iter().map(i32::to_string).collect::<Vec<_>>().join(", ")
            );
            let name = format!("\"string\": {}", serde_json::Value::from(c.string.as_str()));
            let entry = found.entry(c.string.clone()).or_default();
            entry.1.insert(event.id);
            for i in 0..lines.len() {
                if lines[i].contains(&params)
                    && lines[i..(i + 2).min(lines.len())]
                        .iter()
                        .any(|l| l.contains(&name))
                {
                    entry.0.insert(i + 1);
                }
            }
        }
    }
    let list = |xs: Vec<String>| xs.join(", ");
    Ok(found
        .into_iter()
        .filter(|(_, (at, _))| !at.is_empty())
        .map(|(name, (at, events))| {
            format!(
                "{} is shown with the screen on a map RPG_RT never scrolls, from a file of its \
                 whole screen that draws little: the console scales it to its narrower screen. If \
                 it is drawn over the room, show it with the map, which RPG_RT draws the same \
                 here: in {}, the ShowPicture on line {} (event {}), its fifth parameter from 0 to 1",
                crate::text::quoted(&name),
                file.display(),
                list(at.iter().map(usize::to_string).collect()),
                list(events.iter().map(i32::to_string).collect()),
            )
        })
        .collect())
}

/// Whether the key, as the scan answers it, is one of `on_map`'s, as
/// [`screen_on_map`] answers them: placed by variables and with the screen.
pub fn screen_on_map_in(key: &Key, on_map: &BTreeSet<(i64, String)>) -> bool {
    key.by_variable
        && !key.map_fixed
        && on_map.contains(&(i64::from(key.number), key.name.to_lowercase()))
}

/// The big pictures `map`'s pages show **still over its panorama**, by
/// number and name in lowercase, as [`over_black`] answers them: placed by a
/// constant and with the screen, at their size, opaque, untoned and without
/// an effect, and never moved —no `MovePicture` of their number on the
/// map—; and the map swaps no panorama with `ChangePBG`.
///
/// On a map of one screen —[`crate::game::Game::screen_panorama`]—, what
/// RM2k shows through such a picture's holes is that panorama, still, and
/// the console draws the two together as one layer, for a picture with a
/// quarter of itself transparent or more; an opaque one is left as it was. And since the layer
/// then covers the screen with what RM2k shows there, the map's small
/// pictures are drawn over it, which they could not be over the black:
/// Zounds' skill screen, map 190, frames its skill list with
/// `Zounds_SystemBox_Pic` —the panorama's own pixels, cut out to clip the
/// list when it scrolls— and puts its selectors and a face over them. See
/// `big_picture.s` in the runtime, and the layer's `keeps_objects` in
/// `crate::convert`.
pub fn still_over(map: &GameMap) -> BTreeSet<(i64, String)> {
    let commands: Vec<&Command> = map.all_commands().collect();
    if commands.iter().any(|c| c.code == CHANGE_PBG) {
        return BTreeSet::new();
    }
    let moved: BTreeSet<i64> = commands
        .iter()
        .filter(|c| c.code == MOVE_PICTURE && !c.parameters.is_empty())
        .map(|c| c.parameters[0] as i64)
        .collect();
    let mut out = BTreeSet::new();
    let mut spoilt = BTreeSet::new();
    for c in &commands {
        let p = &c.parameters;
        if c.code != SHOW_PICTURE || p.len() < 13 {
            continue;
        }
        let key = (p[0] as i64, c.string.to_lowercase());
        // With the screen, by a constant, at 100 %, opaque, untoned —red,
        // green, blue and saturation at 100— and without an effect; and the
        // 2003 bottom's transparency, if there is one, at 0.
        let still = p[1] == 0
            && p[4] == 0
            && p[5] == 100
            && p[6] == 0
            && p[8..12] == [100, 100, 100, 100]
            && p[12] == 0
            && p.get(14).is_none_or(|&b| b == 0)
            && !moved.contains(&key.0);
        if still {
            out.insert(key);
        } else {
            spoilt.insert(key);
        }
    }
    out.retain(|k| !spoilt.contains(k));
    out
}

/// The cartridge's big pictures, numbered: the layers, in the order the
/// maps meet them, and each map's table —each key with its layer's number,
/// its centre and whether it has a texture—, which the event compiler
/// numbers against. The same picture drawn the same way on two maps, or
/// under two numbers, is one layer; but **the one a map zooms, with its
/// texture, is another layer than the one the rest show still**. Shown
/// still, one with a texture goes in VRAM's upper half, over the message
/// window's tiles, and the window's layer is off: Desert Nightmare's black
/// screen, which map 151 zooms, hid every message over it on the other
/// maps —the thoughts after the bar, map 32—. Until 2026-11-23 the two
/// were one layer, with the texture. The emission shares the tiles, the
/// tilemap and the colours of two layers that have the same: see
/// `big_pictures_section` in rm2k-snes-mapdata.
pub fn number_big(maps: &[&[Big]]) -> (Vec<BigLayer>, Vec<Vec<Picture>>) {
    let mut layers: Vec<BigLayer> = Vec::new();
    // What makes two the same layer: the picture, its zoom and colour key,
    // where it is drawn, over which panorama, whether it has a texture,
    // whether it is drawn, is a hole in the black or darkens what is under
    // it, and whether it is fed row by row.
    type Ident<'a> = (
        &'a str,
        i32,
        bool,
        [i64; 2],
        Option<&'a str>,
        bool,
        bool,
        bool,
        bool,
    );
    let mut index: HashMap<Ident, usize> = HashMap::new();
    let mut numbers: Vec<Vec<usize>> = Vec::new();
    for bigs in maps {
        let mut map = Vec::new();
        for big in bigs.iter() {
            let ident = (
                big.key.name.as_str(),
                big.key.zoom,
                big.key.transparent_color,
                big.layer.center,
                big.layer.under.as_deref(),
                big.layer.drawn.mode7.is_some(),
                big.layer.hole.is_some(),
                big.layer.dims,
                !big.layer.drawn.fed.is_empty(),
            );
            let number = *index.entry(ident).or_insert_with(|| {
                layers.push(big.layer.clone());
                layers.len() - 1
            });
            map.push(number);
        }
        numbers.push(map);
    }
    let mut tables = Vec::new();
    for (bigs, map) in maps.iter().zip(&numbers) {
        let mut table = Vec::new();
        for (big, &number) in bigs.iter().zip(map) {
            let [x, y] = big.layer.center;
            table.push(Picture {
                key: big.key.clone(),
                place: Place::Background {
                    plane: BackgroundPlane::Background,
                    // Past the word, the runtime's none: the caller leaves
                    // out what passes `BIG_IMAGES`.
                    image: u16::try_from(number).unwrap_or(u16::MAX),
                    center: (x as i32, y as i32),
                    texture: layers[number].drawn.mode7.is_some(),
                    dims: layers[number].dims,
                },
            });
        }
        tables.push(table);
    }
    (layers, tables)
}

/// The most tiles a layer can take and leave the small pictures up over
/// it: its tiles then go from VRAM word $1000 to its tilemap at $4000,
/// past the first 256 object tiles, which the map's pictures are moved down
/// to when it loads —512 or fewer go from $2000, past all of them—.
/// `BIG_KEEP_*` and `BIG_LOW*` in the runtime's `big_picture.s`.
pub const BIG_KEEP_TILES: i64 = 768;

/// The layers that leave the small pictures up over them: the ones whose
/// tiles leave room for them, `keeps_objects` in the layer, which are all
/// of [`BIG_KEEP_TILES`] or fewer without a mode 7 texture —one
/// with a texture goes in VRAM's upper half, see `big_picture_zoom.s`—. The
/// runtime draws only the pictures' objects while such a layer is up, not
/// the characters, which are the map's; and of the pictures, only those of
/// a higher number than the layer's, which RM2k shows over it —`pic_covered`
/// in the runtime's big_picture.s—. The rest hide the small ones, as every
/// big picture did until 2026-10-20. From then until 2026-12-14 only a
/// layer drawn over its map's still panorama —[`still_over`], Zounds' skill
/// screen— kept them, the one case asked for then; and A Blurred Line's
/// tutorial lost its cursor under `AG717Tutorial1`, Sunset its menu under
/// `GrayScreen`, Desert Nightmare the cursor of its town maps, some 700
/// tiles each.
pub fn keep_objects(layers: &mut [BigLayer]) {
    let mut past = Vec::new();
    for layer in layers.iter_mut() {
        let tiles = match layer.pieces {
            Some((_, tiles)) => tiles as i64,
            None => layer.drawn.tile_count as i64,
        };
        // Nor one fed row by row, which takes every tile of the layer.
        if layer.drawn.mode7.is_some() || !layer.drawn.fed.is_empty() {
            continue;
        }
        if tiles <= BIG_KEEP_TILES {
            layer.keeps_objects = true;
        } else {
            past.push(tiles.to_string());
        }
    }
    if !past.is_empty() {
        outln!(
            "  {} big picture(s) of {} tiles: past {BIG_KEEP_TILES} they would overwrite the \
             sprite bank, and the small pictures are not shown over them",
            past.len(),
            past.join(", ")
        );
    }
}

/// What the log says of [`number_big`]'s layers, once they are final.
pub fn say_big(layers: &[BigLayer]) {
    if !layers.is_empty() {
        outln!(
            "  the cartridge carries {} big picture(s) in the background layer",
            layers.len()
        );
        let kept = layers.iter().filter(|l| l.keeps_objects).count();
        if kept > 0 {
            outln!("  {kept} of them with the small pictures over them");
        }
    }
}

/// What a map carries of the pictures the scan says it can show: what
/// `wally` reserves in the sprite bank (every picture's tiles, as cells
/// from the base, and how many palettes), what the event compiler numbers
/// against (each picture that went in, with its slot) and what the
/// emission writes (each one's half size, its objects, its palette and its
/// colours).
#[derive(Debug, Clone)]
pub struct ForMap {
    /// The pictures' names, joined; how many objects they take; the tiles
    /// they reserve from the base, and each one's 64 colour indices from
    /// there; and how many palettes.
    pub name: String,
    pub objects: usize,
    pub tiles: i64,
    pub cells: Vec<(usize, Vec<u8>)>,
    pub palettes: usize,
    pub table: Vec<Picture>,
    pub images: Vec<PictureImage>,
    /// What lets their palettes go in a character's: see [`lend_of`].
    pub lend: Option<wally::request::PictureLend>,
    /// The same pictures in fewer palettes, from the most to the fewest, their
    /// colours chosen for those: what goes in where the map leaves no more.
    /// See [`ways`].
    pub fewer: Vec<ForMap>,
    /// Where each of its images goes if they take turns, by the row of blocks
    /// of a name table the pictures start at, which is Wally's to say: see
    /// [`turns_from`]. Empty if they are in the bank.
    pub turn_places: Vec<[i64; TABLE_ROWS]>,
}

impl ForMap {
    /// What `wally` is asked to reserve for them: its request's `picture`.
    pub fn asked(&self) -> wally::request::Picture {
        wally::request::Picture {
            name: self.name.clone(),
            objects: self.objects,
            tiles: self.tiles as usize,
            cells: self.cells.clone(),
            palettes: self.palettes,
            lend: self.lend.clone(),
            bands: self.images.iter().any(|i| i.band.is_some()),
            shadow: self.images.iter().any(|i| i.shadow.is_some()),
            in_turns: self.images.iter().any(|i| i.turn.is_some()),
            fewer: self.fewer.iter().map(ForMap::asked).collect(),
        }
    }
}

/// A 32x32 block with this many 8x8 cells drawn or fewer goes as that many
/// 8x8 objects instead of one 32x32: a 7x8 digit is one tile and not
/// sixteen. More cells than this and the tiles saved are not worth the
/// objects, of which the console has 128 for everything.
pub const SMALL_CELLS: usize = 4;
/// And a block whose drawn cells are this many or fewer **and fill no more
/// than two of its four rows of cells** goes as cells too —a frame's top
/// and bottom edge, a line of text—, unless they are two whole rows side
/// by side: a band as wide as the block, where one 32x32 costs the same
/// slivers and a quarter of the objects. A 32x32 object costs four of the
/// 34 slivers the console draws on a line on each of its 32 lines, even
/// where it draws nothing; the cells cost one each, and only on their own
/// eight. Zounds' skill screen, map 190, puts a selector's frame and two
/// lines of the skill list on the same lines as the face: as whole blocks
/// they were 38 slivers on 37 lines, and the PPU dropped the frame. Since
/// 2026-10-20.
pub const THIN_CELLS: usize = 8;
pub const THIN_ROWS: usize = 2;

/// Whether a block whose cells `drawn` —0 to 15, row by row— are drawn
/// goes as 8x8 objects: see [`SMALL_CELLS`] and [`THIN_CELLS`].
///
/// `small` is [`SMALL_CELLS`], or more: see [`Grid`].
fn as_cells(drawn: &[usize], small: usize) -> bool {
    let side = OBJ_SIDE as usize;
    let mut rows: BTreeMap<usize, usize> = BTreeMap::new();
    for &k in drawn {
        *rows.entry(k / side).or_default() += 1;
    }
    let band = rows.len() == 2
        && rows.values().all(|&n| n == side)
        && rows
            .keys()
            .max()
            .zip(rows.keys().min())
            .is_some_and(|(a, b)| a - b == 1);
    drawn.len() <= small || (drawn.len() <= THIN_CELLS && rows.len() <= THIN_ROWS && !band)
}
/// In an object's tile word, the bit that says it is an 8x8 object: the
/// tile is the word's low nine bits, from the pictures' base. `PIC_SMALL`
/// in the runtime's `picture_far.s`.
pub const SMALL_BIT: i64 = 0x8000;
/// The tile's bits in an object's tile word: see [`SMALL_BIT`].
const TILE_BITS: i64 = 0x1FF;

/// The pictures' objects with their tiles numbered as Wally put them when
/// they go narrow, four to a row beside the last row of blocks —see
/// `picture_of_image` in Wally—: only pictures of 8x8 objects go so, their
/// tiles in a row from 0.
pub fn narrow(images: &mut [PictureImage]) {
    for image in images {
        for object in &mut image.objects {
            debug_assert!(
                object[2] & SMALL_BIT != 0,
                "a 32x32 object in narrow pictures"
            );
            let tile = (object[2] & TILE_BITS) as usize;
            object[2] = wally::sprites::extras::narrow(tile) as i64 | (object[2] & !TILE_BITS);
        }
    }
}

/// The pictures' palettes as Wally left them when some went into a
/// character's —`lend_pictures` there—: those, that palette counted from the
/// top, as the console counts a picture's, and `lent`; the rest numbered
/// again from the top, in their order, past none.
pub fn lent(images: &mut [PictureImage], lent: &wally::answer::PictureLent) {
    let own: Vec<i64> = lent
        .which
        .iter()
        .scan(0i64, |next, &went| {
            let at = *next;
            *next += i64::from(!went);
            Some(at)
        })
        .collect();
    for image in images.iter_mut().filter(|i| i.band.is_none()) {
        let k = image.palette_index as usize;
        if lent.which.get(k).copied().unwrap_or(false) {
            image.palette_index =
                (wally::sprites::character::OBJ_PALETTES - 1 - lent.palette) as i64;
            image.lent = true;
        } else if let Some(&at) = own.get(k) {
            image.palette_index = at;
        }
    }
}

/// One converted picture of the map, before its tiles are placed.
#[derive(Clone)]
struct Shown {
    key: Key,
    /// Its slot, its number, and the palette [`ways`] put it in:
    /// all but the number go on to the compiler, in its entry.
    slot: u8,
    number: i64,
    palette: usize,
    name: String,
    info: Converted,
    /// Where its grid of blocks starts: see [`fit_grids`].
    grid: Grid,
    /// As a band of BG2, its first row on the screen and how many: see
    /// [`BAND_SLIVERS`]. None as objects.
    band: Option<[i64; 2]>,
    /// As a shadow, each row's span: see [`shadow_spans`].
    shadow: Option<Vec<[i64; 2]>>,
}

/// The most sprite palettes a map's pictures are given: all of the
/// console's, with no character on the map.
const PALETTES_MOST: usize = wally::sprites::character::OBJ_PALETTES;

/// The map's pictures in the sprite palettes they share, from the most to
/// the fewest: `shown` as [`cut_for_map`] made it, with each one's indices
/// in its palette, and the palettes. How many of them the map's characters
/// leave is Wally's to say, and it takes the first way that goes in: see
/// `rm2k_snes_images::together`, which chooses the colours.
///
/// **A number the map tones** —`tinted`, as the scan wrote it down— shares
/// only with itself: the console tones a picture by toning its palette, and
/// a picture beside it in the same palette would take the tone too. Its
/// pictures are never up at the same time, since a number holds one.
///
/// **The numbers drawn half transparent** —`translucent`— have their
/// palettes first from the top, which the console mixes: 4 to 7.
///
/// A band's colours go in a background palette, see [`band_words`], and a
/// shadow has none: neither takes a palette here, and with nothing else there
/// is one way, of no palettes. None at all if the toned numbers alone are
/// more than the console's palettes.
fn ways(
    shown: &[Shown],
    tinted: &[i64],
    translucent: &[i64],
) -> Result<Vec<(Vec<Shown>, Vec<Vec<[u8; 3]>>)>> {
    let objects: Vec<usize> = (0..shown.len())
        .filter(|&k| shown[k].band.is_none() && shown[k].shadow.is_none())
        .collect();
    if objects.is_empty() {
        return Ok(vec![(shown.to_vec(), Vec::new())]);
    }
    // Owner 0 is anyone's, and then one for each toned number.
    let owner = |number: i64| {
        tinted
            .iter()
            .position(|&t| t == number)
            .map_or(0, |k| k + 1)
    };
    let owners = objects.iter().map(|&k| owner(shown[k].number)).collect();
    let first = objects
        .iter()
        .map(|&k| shown[k].number)
        .filter(|n| translucent.contains(n))
        .map(owner)
        .collect();
    let asked = objects
        .iter()
        .map(|&k| shown[k].info.asked.clone())
        .collect();
    let ways = images::together(asked, owners, first, COLORS, PALETTES_MOST)?;
    Ok(ways
        .into_iter()
        .map(|way| {
            let mut out = shown.to_vec();
            for (&k, (palette, rows)) in objects.iter().zip(way.pictures) {
                let row = |r: Vec<usize>| r.into_iter().map(|v| v as i64).collect();
                out[k].palette = palette;
                out[k].info.indices = rows.into_iter().map(row).collect();
            }
            (out, way.palettes)
        })
        .collect())
}

/// What lets the pictures' palettes go in a character's when the map's
/// characters leave them too few —`lend_pictures` in Wally—: each
/// palette's colours, whether it may, and which palette each tile of
/// `cells` is drawn with —`usize::MAX` if more than one, or a band—.
///
/// **A palette may only if none of its pictures is a number the map tones
/// or draws half transparent** —`tinted`, `translucent`—: the console tones
/// a picture by toning its palette, and the characters in it would take
/// the tone; and it mixes only the objects of sprite palettes 4 to 7, and a
/// character's may be lower. **Nor if a tile of it is drawn by a picture of
/// another palette**, or by a band: the tiles are shared, and moving its
/// indices to the character's entries would move the other's too. None if
/// none may.
fn lend_of(
    shown: &[Shown],
    cuts: &[Vec<(i64, i64, Piece)>],
    cell_tiles: &[i64],
    cells: &[(usize, Vec<u8>)],
    palettes: &[Vec<[u8; 3]>],
    tinted: &[i64],
    translucent: &[i64],
) -> Option<wally::request::PictureLend> {
    let mut owners: BTreeMap<i64, BTreeSet<usize>> = BTreeMap::new();
    let mut lendable = vec![true; palettes.len()];
    for (s, cut) in shown.iter().zip(cuts) {
        if s.shadow.is_some() {
            // No palette and no tiles.
            continue;
        }
        let owner = match s.band {
            Some(_) => usize::MAX,
            None => s.palette,
        };
        if owner != usize::MAX && (tinted.contains(&s.number) || translucent.contains(&s.number)) {
            lendable[owner] = false;
        }
        for &(_, _, piece) in cut {
            let tiles: Vec<i64> = match piece {
                Piece::Block(b) => {
                    let start = block_tile(b as i64);
                    (0..OBJ_SIDE * OBJ_SIDE)
                        .map(|k| start + (k / OBJ_SIDE) * GRID + k % OBJ_SIDE)
                        .collect()
                }
                Piece::Cell(c) => vec![cell_tiles[c]],
            };
            for t in tiles {
                owners.entry(t).or_default().insert(owner);
            }
        }
    }
    for set in owners.values().filter(|o| o.len() > 1) {
        for &k in set.iter().filter(|&&k| k != usize::MAX) {
            lendable[k] = false;
        }
    }
    if !lendable.contains(&true) {
        return None;
    }
    let cell_palettes = cells
        .iter()
        .map(|(tile, _)| match owners.get(&(*tile as i64)) {
            Some(o) if o.len() == 1 => *o.iter().next().unwrap(),
            _ => usize::MAX,
        })
        .collect();
    Some(wally::request::PictureLend {
        colors: palettes.to_vec(),
        lendable,
        cell_palettes,
    })
}

/// The 8x8 cell of `info` at (`x`, `y`), its 64 indices; past the image,
/// index 0.
fn cell_at(info: &Converted, x: i64, y: i64) -> Vec<i64> {
    let mut cell = Vec::with_capacity(64);
    for py in 0..8 {
        for px in 0..8 {
            let (x, y) = (x + px, y + py);
            cell.push(if y >= 0 && x >= 0 && y < info.height && x < info.width {
                info.indices[y as usize][x as usize]
            } else {
                0
            });
        }
    }
    cell
}

/// [`cell_at`], with nothing from `end` on.
fn cell_within(info: &Converted, x: i64, y: i64, end: (i64, i64)) -> Vec<i64> {
    let mut cell = cell_at(info, x, y);
    for (k, v) in cell.iter_mut().enumerate() {
        let k = k as i64;
        if x + k % 8 >= end.0 || y + k / 8 >= end.1 {
            *v = 0;
        }
    }
    cell
}

/// The grid of blocks a picture is cut on: where it starts from its
/// corner, and the most cells a block of any shape draws and still goes as
/// cells, as in [`SMALL_CELLS`].
#[derive(Debug, Clone, Copy, PartialEq)]
struct Grid {
    x: i64,
    y: i64,
    small: usize,
}

/// The grid of every picture, but for the ones [`fit_grids`] cuts.
const FROM_ITS_CORNER: Grid = Grid {
    x: 0,
    y: 0,
    small: SMALL_CELLS,
};

/// The grids a picture that could go over its map could be cut on: the ones
/// that make up to [`OVER_MAP_OBJECTS`] of it, whose `copies` —how many
/// numbers show it— take no more than [`COPIES_OBJECTS`], and with no more
/// slivers on any line than cut from its corner. With the objects counted,
/// a block goes as cells up to half of it, which is half its tiles. Of the
/// ones with as many blocks, the one with the fewest cells; and none with
/// more blocks and no fewer cells than another. [`fit_grids`] chooses among
/// them. None if no grid is so.
fn grids(info: &Converted, copies: usize) -> Vec<Grid> {
    let most = OVER_MAP_OBJECTS.min(COPIES_OBJECTS / copies.max(1));
    let inked: Vec<(i64, i64)> = info
        .indices
        .iter()
        .enumerate()
        .flat_map(|(y, row)| {
            row.iter()
                .enumerate()
                .filter(|(_, &v)| v != 0)
                .map(move |(x, _)| (x as i64, y as i64))
        })
        .collect();
    let slivers = count(info, &inked, FROM_ITS_CORNER).slivers;
    let mut by_blocks: BTreeMap<usize, (Count, Grid)> = BTreeMap::new();
    for y in 1 - OBJ..=0 {
        for x in 1 - OBJ..=0 {
            let grid = Grid {
                x,
                y,
                small: (OBJ_SIDE * OBJ_SIDE / 2) as usize,
            };
            let c = count(info, &inked, grid);
            if c.blocks + c.cells > most || c.slivers > slivers {
                continue;
            }
            let better = by_blocks
                .get(&c.blocks)
                .is_none_or(|(b, _)| (c.cells, c.slivers) < (b.cells, b.slivers));
            if better {
                by_blocks.insert(c.blocks, (c, grid));
            }
        }
    }
    let mut out = Vec::new();
    let mut fewest = usize::MAX;
    for (c, grid) in by_blocks.into_values() {
        if c.cells < fewest {
            fewest = c.cells;
            out.push(grid);
        }
    }
    out
}

/// The grid each of a map's drawings is cut on, out of its own —[`grids`]—:
/// the ones that take the fewest tiles together, as [`Bank::tiles`] lays
/// them out, and of those the fewest objects. From each one's fewest
/// blocks, one drawing changed at a time while that helps: the blocks go
/// four to a row of the name grid and the cells fill what the last row
/// leaves, so what one saves depends on the others. One with no grids goes
/// [`FROM_ITS_CORNER`].
///
/// Only for a map with a picture of [`over_map`]'s, whose pictures all go
/// so: every other one is cut from its corner, as always. Desert
/// Nightmare's map 9 has 320 sprite tiles for its five titles, which cut
/// from their corners take 384.
fn fit_grids(drawings: &[(&Converted, Vec<Grid>)]) -> Vec<Grid> {
    // Each drawing's cuts, its pieces numbered for all of them.
    let mut bank = Bank::default();
    let cuts: Vec<Vec<(Grid, Vec<Piece>)>> = drawings
        .iter()
        .map(|(info, grids)| {
            let grids = match grids.as_slice() {
                [] => &[FROM_ITS_CORNER],
                some => some,
            };
            grids
                .iter()
                .map(|&g| (g, bank.cut(info, g).into_iter().map(|c| c.2).collect()))
                .collect()
        })
        .collect();
    let cost = |chosen: &[usize]| {
        let pieces = || cuts.iter().zip(chosen).flat_map(|(c, &k)| &c[k].1);
        let distinct = |of: fn(&Piece) -> Option<usize>| -> usize {
            pieces().filter_map(of).collect::<BTreeSet<usize>>().len()
        };
        let blocks = distinct(|p| match p {
            Piece::Block(b) => Some(*b),
            Piece::Cell(_) => None,
        });
        let cells = distinct(|p| match p {
            Piece::Cell(c) => Some(*c),
            Piece::Block(_) => None,
        });
        let rows = blocks.div_ceil(4) * BLOCK_ROW as usize;
        let free = rows - (OBJ_SIDE * OBJ_SIDE) as usize * blocks;
        (rows + cells.saturating_sub(free), pieces().count())
    };
    let mut chosen = vec![0; cuts.len()];
    loop {
        let mut best = (cost(&chosen), None);
        for (n, c) in cuts.iter().enumerate() {
            for k in 0..c.len() {
                let mut other = chosen.clone();
                other[n] = k;
                let cost = cost(&other);
                if cost < best.0 {
                    best = (cost, Some(other));
                }
            }
        }
        match best.1 {
            Some(other) => chosen = other,
            None => break,
        }
    }
    cuts.iter().zip(chosen).map(|(c, k)| c[k].0).collect()
}

/// What [`Bank::cut`] makes of a picture, counted without its pixels.
struct Count {
    blocks: usize,
    cells: usize,
    /// On its busiest line: [`widest`].
    slivers: i64,
}

/// [`Bank::cut`]'s objects for a picture that draws at `inked`, with its
/// grid of blocks from `grid`.
fn count(info: &Converted, inked: &[(i64, i64)], grid: Grid) -> Count {
    let side = OBJ_SIDE as usize;
    let columns = ((info.width - grid.x) as usize).div_ceil(8 * side);
    let rows = ((info.height - grid.y) as usize).div_ceil(8 * side);
    // Each block's drawn cells, a bit each.
    let mut blocks = vec![0u16; columns * rows];
    for &(x, y) in inked {
        let (x, y) = ((x - grid.x) as usize / 8, (y - grid.y) as usize / 8);
        blocks[y / side * columns + x / side] |= 1 << (y % side * side + x % side);
    }
    let mut out = Count {
        blocks: 0,
        cells: 0,
        slivers: 0,
    };
    for row in blocks.chunks(columns) {
        let mut lines = vec![0i64; side];
        for &bits in row {
            let drawn: Vec<usize> = (0..side * side).filter(|k| bits & (1 << k) != 0).collect();
            if as_cells(&drawn, grid.small) {
                out.cells += drawn.len();
                for k in drawn {
                    lines[k / side] += 1;
                }
            } else {
                out.blocks += 1;
                for line in &mut lines {
                    *line += OBJ_SIDE;
                }
            }
        }
        out.slivers = out.slivers.max(lines.into_iter().max().unwrap_or(0));
    }
    out
}

/// A piece of a picture: a 32x32 object, one of the map's distinct blocks
/// of sixteen cells, or an 8x8 one, one of its distinct cells.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Piece {
    Block(usize),
    Cell(usize),
}

/// The tiles of the map's pictures, each distinct block and cell once: the
/// same file shown under two numbers, or ten digits that share a zero, take
/// their tiles once.
#[derive(Default)]
struct Bank {
    blocks: Vec<Vec<Vec<i64>>>,
    cells: Vec<Vec<i64>>,
}

impl Bank {
    /// The picture cut into pieces, row by row of 32x32 blocks, leaving out
    /// what has nothing drawn: `(dx, dy, piece)`. A block with
    /// [`SMALL_CELLS`] cells drawn or fewer goes as those cells, and so does
    /// a thin one: see [`THIN_CELLS`].
    ///
    /// The grid of blocks starts at `grid`, [`FROM_ITS_CORNER`] or where
    /// [`fit_grids`] says, up to a block before the picture's corner. A piece
    /// cannot: its place from the corner is a byte, `picture_data`'s dx and
    /// dy. So one that starts before it is drawn at it, with the pixels it
    /// had there and nothing of the next piece's, which it then overlaps
    /// with transparent ones.
    fn cut(&mut self, info: &Converted, grid: Grid) -> Vec<(i64, i64, Piece)> {
        let mut out = Vec::new();
        let mut oy = grid.y;
        while oy < info.height {
            let mut ox = grid.x;
            while ox < info.width {
                // What the block draws, and its cells: of the block moved to
                // the corner, if it starts before it.
                let cells: Vec<Vec<i64>> = (0..OBJ_SIDE * OBJ_SIDE)
                    .map(|k| cell_at(info, ox + (k % OBJ_SIDE) * 8, oy + (k / OBJ_SIDE) * 8))
                    .collect();
                let drawn: Vec<usize> = (0..cells.len())
                    .filter(|&k| cells[k].iter().any(|&v| v != 0))
                    .collect();
                let (bx, by) = (ox.max(0), oy.max(0));
                if !as_cells(&drawn, grid.small) {
                    let cells = if (bx, by) == (ox, oy) {
                        cells
                    } else {
                        (0..OBJ_SIDE * OBJ_SIDE)
                            .map(|k| {
                                let (x, y) = (bx + (k % OBJ_SIDE) * 8, by + (k / OBJ_SIDE) * 8);
                                cell_within(info, x, y, (ox + OBJ, oy + OBJ))
                            })
                            .collect()
                    };
                    let at = self
                        .blocks
                        .iter()
                        .position(|b| *b == cells)
                        .unwrap_or_else(|| {
                            self.blocks.push(cells.clone());
                            self.blocks.len() - 1
                        });
                    out.push((bx, by, Piece::Block(at)));
                } else {
                    for k in drawn {
                        let i = k as i64;
                        let (x, y) = (ox + (i % OBJ_SIDE) * 8, oy + (i / OBJ_SIDE) * 8);
                        let (cx, cy) = (x.max(0), y.max(0));
                        let cell = if (cx, cy) == (x, y) {
                            cells[k].clone()
                        } else {
                            cell_within(info, cx, cy, (x + 8, y + 8))
                        };
                        let at = self
                            .cells
                            .iter()
                            .position(|c| *c == cell)
                            .unwrap_or_else(|| {
                                self.cells.push(cell);
                                self.cells.len() - 1
                            });
                        out.push((cx, cy, Piece::Cell(at)));
                    }
                }
                ox += OBJ;
            }
            oy += OBJ;
        }
        out
    }

    /// The picture as a band of BG2: each 8x8 cell of the screen's grid it
    /// inks, `(column, row, piece)` on the console's screen. Its corner is
    /// where the console shows it, which a band's never leaves: see
    /// [`Bands`].
    fn cut_band(&mut self, info: &Converted) -> Vec<(i64, i64, Piece)> {
        let mut out = Vec::new();
        let (first_col, first_row) = (info.x.div_euclid(8), info.y.div_euclid(8));
        let last_col = (info.x + info.width - 1).div_euclid(8);
        let last_row = (info.y + info.height - 1).div_euclid(8);
        for row in first_row.max(0)..=last_row.min(HEIGHT / 8 - 1) {
            for col in first_col.max(0)..=last_col.min(WIDTH / 8 - 1) {
                let cell = cell_at(info, col * 8 - info.x, row * 8 - info.y);
                if cell.iter().all(|&v| v == 0) {
                    continue;
                }
                let at = self
                    .cells
                    .iter()
                    .position(|c| *c == cell)
                    .unwrap_or_else(|| {
                        self.cells.push(cell);
                        self.cells.len() - 1
                    });
                out.push((col, row, Piece::Cell(at)));
            }
        }
        out
    }

    /// Where each distinct cell goes, from the pictures' base: the blocks
    /// fill rows of the name grid four to a row, and the cells go first in
    /// what the last row of blocks leaves free to its right, then after it.
    fn cell_tiles(&self) -> Vec<i64> {
        let blocks = self.blocks.len() as i64;
        let mut free = Vec::new();
        if blocks % 4 != 0 {
            let row = blocks / 4;
            for gy in 0..OBJ_SIDE {
                for gx in (blocks % 4) * OBJ_SIDE..GRID {
                    free.push(row * BLOCK_ROW + gy * GRID + gx);
                }
            }
        }
        let after = -((-blocks).div_euclid(4)) * BLOCK_ROW;
        (0..self.cells.len() as i64)
            .map(|i| {
                free.get(i as usize)
                    .copied()
                    .unwrap_or(after + i - free.len() as i64)
            })
            .collect()
    }

    /// Every tile of the pictures as `[tile, cell]`, and how many tiles from
    /// the base they reserve.
    fn tiles(&self) -> (Vec<(usize, Vec<u8>)>, i64) {
        let mut out = Vec::new();
        let mut end = 0;
        // A cell's colour indices, which are a palette's: one byte each.
        let indices = |cell: &[i64]| cell.iter().map(|&i| i as u8).collect();
        for (b, cells) in self.blocks.iter().enumerate() {
            let start = block_tile(b as i64);
            for (k, cell) in cells.iter().enumerate() {
                let k = k as i64;
                let tile = start + (k / OBJ_SIDE) * GRID + k % OBJ_SIDE;
                out.push((tile as usize, indices(cell)));
                end = end.max(-((-(b as i64 + 1)).div_euclid(4)) * BLOCK_ROW);
            }
        }
        for (tile, cell) in self.cell_tiles().into_iter().zip(&self.cells) {
            out.push((tile as usize, indices(cell)));
            end = end.max(tile + 1);
        }
        (out, end)
    }

    /// A piece's tile word: its tile from the base, and [`SMALL_BIT`] for an
    /// 8x8 one.
    fn word(&self, piece: Piece, cell_tiles: &[i64]) -> i64 {
        match piece {
            Piece::Block(b) => block_tile(b as i64),
            Piece::Cell(c) => cell_tiles[c] | SMALL_BIT,
        }
    }
}

/// A picture wider than this many slivers at its widest line, as the
/// objects cut it, goes as a band of BG2 if it can —see [`Bands`] and
/// `band.s` in the runtime—. Past 18 it leaves fewer than 16 of the line's
/// [`LINE_SLIVERS`], room for fewer than four characters —a 32x32 object,
/// four each— on its lines. Vampires Dawn's place titles that the objects
/// cut take 20 to 32, and its shortest, which leave four, 12 to 17
/// (2026-12-08, in the task
/// `a-picture-too-wide-for-the-objects-shows-as-a-band-of-bg2`).
pub const BAND_SLIVERS: i64 = 18;

/// The rows of the window's tilemap past the message's two planes, which a
/// band takes: a picture that inks more on the screen's grid stays objects.
pub const BAND_ROWS: i64 = 12;

/// The cells a band inks at most: its entry of the pictures' table counts
/// them in a byte. Unterwegs in Düsterburg's grey frame, 32 cells by ten
/// rows, stopped the whole build at the emission.
pub const BAND_CELLS: usize = u8::MAX as usize;

/// Whether `band`, a picture cut by [`Bank::cut_band`], can go as one: it
/// inks something, in few enough rows and cells.
fn band_holds(band: &[(i64, i64, Piece)]) -> bool {
    let rows = band.iter().map(|c| c.1);
    match (rows.clone().min(), rows.max()) {
        (Some(top), Some(bottom)) => bottom - top < BAND_ROWS && band.len() <= BAND_CELLS,
        _ => false,
    }
}

/// Which pictures of a map can go as a band of BG2, from its commands and
/// its test pages': one placed by constants on the screen and never moved
/// elsewhere —a `MovePicture` of its number that changes no more than its
/// transparency and its tone—, nor zoomed, nor shown with a message in its
/// list while it is up, since a message takes the band's place: Zounds'
/// signs are read under one. What the common events do to it is not
/// looked at: a `MovePicture` of theirs leaves it where it is.
#[derive(Debug, Default)]
pub struct Bands {
    /// Each `MovePicture`: its number, whether by variables, its x, y and
    /// zoom.
    moves: Vec<(i64, bool, i32, i32, i32)>,
    /// The numbers up while a message runs.
    talked: BTreeSet<i64>,
}

impl Bands {
    pub fn scan<'a>(lists: impl IntoIterator<Item = &'a [Command]>) -> Bands {
        let mut bands = Bands::default();
        for list in lists {
            let mut up = BTreeSet::new();
            for c in list {
                let p = |i: usize| c.parameters.get(i).copied().unwrap_or(0);
                match c.code {
                    SHOW_PICTURE => {
                        up.insert(i64::from(p(0)));
                    }
                    ERASE_PICTURE => {
                        up.remove(&i64::from(p(0)));
                    }
                    MOVE_PICTURE => {
                        bands
                            .moves
                            .push((i64::from(p(0)), p(1) != 0, p(2), p(3), p(5)));
                    }
                    SHOW_MESSAGE | SHOW_CHOICE | INPUT_NUMBER => {
                        bands.talked.extend(up.iter().copied());
                    }
                    _ => {}
                }
            }
        }
        bands
    }

    /// Whether `key`'s picture can go as a band, as far as its commands go.
    pub fn allows(&self, key: &Key) -> bool {
        let Some((x, y)) = key.at else {
            return false;
        };
        let number = i64::from(key.number);
        !key.by_variable
            && !key.map_fixed
            && !key.with_map
            && !key.screen_on_map
            && !key.behind_map
            && key.zoom == 100
            && !self.talked.contains(&number)
            && self
                .moves
                .iter()
                .filter(|m| m.0 == number)
                .all(|&(_, by_variable, mx, my, zoom)| {
                    !by_variable && (mx, my) == (x, y) && zoom == key.zoom
                })
    }
}

/// A band's cells to the words BG2 shows: each its tile in the map's
/// sprite bank —from `base`, after [`narrow`]—, reached past BG2's base,
/// which wraps at 32K words, with its palette and the layer above's
/// priority; and the palette, into each band's `palette_index`: see
/// [`band_palette`]. A map that gives a band none, or whose layout leaves
/// its tiles out of BG2's reach, does not fit: [`BAND_SLIVERS`] says which
/// pictures want one. Wally asks the same palette of a map before it lets its
/// pictures in, and leaves them out if there is none, so the first is no map
/// it answers.
pub fn band_words(
    images: &mut [PictureImage],
    base: i64,
    layout: &rm2k_snes_mapdata::vram::Layout,
    colors: BandColors,
    whose: &str,
) -> Result<()> {
    if images.iter().all(|i| i.band.is_none()) {
        return Ok(());
    }
    let Some(palette) = band_palette(&colors) else {
        return Err(Stop::unfit(format!(
            "{whose}: a picture as a band of BG2 and no background palette for it: \
             the map takes up to palette {}, the layer above's start at {}{}",
            colors.top() - 1,
            colors.above_first,
            if colors.shades {
                ", and its shades take 0 and 1"
            } else {
                ", and the window leaves palette 0 fewer than fifteen colours"
            }
        )));
    };
    for image in images.iter_mut().filter(|i| i.band.is_some()) {
        for object in &mut image.objects {
            let tile = base + (object[2] & TILE_BITS);
            let word = (i64::from(layout.sprites.base) + 16 * tile - i64::from(layout.above.base))
                .rem_euclid(0x8000)
                / 16;
            if word >= 1024 {
                return Err(Stop::unfit(format!(
                    "{whose}: a band's tile {tile} of the sprite bank is past BG2's reach \
                     in layout {}",
                    layout.name
                )));
            }
            object[2] = word | palette << 10 | BAND_PRIORITY;
        }
        image.palette_index = palette;
    }
    Ok(())
}

/// **The bands of a map whose bank has no room for them, in its cache's
/// last slots while one shows**: `bands`, cut alone —see [`bands_alone`]—,
/// with its tiles moved to the 4x4s of some of the cache's `slots`,
/// sixteen to a slot; what the emission carries of them; and the cache's
/// slots in a new order, the borrowed ones last, which is where the
/// console lends them from. `None` if they would leave the cache no slot
/// of its own, not enough of its slots are within BG2's reach in `layout`
/// —see [`band_words`]—, or the map leaves them no background palette
/// —[`band_palette`]—: then they stay out.
///
/// The slots are interchangeable —a row asks for any, by its key—, so
/// which ones are last is the emission's to choose: the lowest in the bank
/// first, because in a layout whose layer above has 256 tiles BG2 reaches
/// only the first 256 of the bank, which every map that lends is in.
///
/// The slots go back to the cache when the picture goes; meanwhile the
/// cache has fewer, and the furthest from the hero wait for one —"who
/// waits" in the runtime's `cache_slots.s`—. Vampires Dawn's titles fade
/// in on arrival and out a few seconds later, on maps whose cache fills
/// the bank: Shannar's, map 150, borrows six of its thirteen (taro's (b),
/// 2026-12-08, in the task `a-title-the-vram-cannot-hold-is-not-drawn`).
pub fn lend(
    bands: &ForMap,
    slots: &[usize],
    layout: &rm2k_snes_mapdata::vram::Layout,
    colors: &BandColors,
) -> Option<(Vec<PictureImage>, request::Lent, Vec<usize>)> {
    let tiles = bands.tiles as usize;
    let lent = tiles.div_ceil(SLOT_TILES);
    if lent == 0
        || lent >= slots.len()
        || bands.images.iter().any(|i| i.band.is_none())
        || band_palette(colors).is_none()
    {
        return None;
    }
    let reached = |block: usize| {
        let last = block_tile(block as i64) + (OBJ_SIDE - 1) * GRID + OBJ_SIDE - 1;
        (0..=last).all(|t| reach(t, layout).is_some())
    };
    let mut lowest: Vec<usize> = slots.iter().copied().filter(|&b| reached(b)).collect();
    lowest.sort_unstable();
    if lowest.len() < lent {
        return None;
    }
    let borrowed = &lowest[..lent];
    let mut order: Vec<usize> = slots
        .iter()
        .copied()
        .filter(|b| !borrowed.contains(b))
        .collect();
    order.extend(borrowed);
    let to_slot = |rel: i64| -> i64 {
        let (slot, within) = (rel as usize / SLOT_TILES, rel % SLOT_TILES as i64);
        block_tile(borrowed[slot] as i64) + (within / OBJ_SIDE) * GRID + within % OBJ_SIDE
    };
    let mut images = bands.images.clone();
    for image in &mut images {
        for object in &mut image.objects {
            object[2] = to_slot(object[2] & TILE_BITS) | (object[2] & !TILE_BITS);
        }
    }
    Some((
        images,
        request::Lent {
            slots: lent,
            cells: bands.cells.clone(),
        },
        order,
    ))
}

/// The word BG2 shows sprite tile `tile` with, past its base in `layout`,
/// if it reaches it: see [`band_words`].
fn reach(tile: i64, layout: &rm2k_snes_mapdata::vram::Layout) -> Option<i64> {
    let word = (i64::from(layout.sprites.base) + 16 * tile - i64::from(layout.above.base))
        .rem_euclid(0x8000)
        / 16;
    (word < 1024).then_some(word)
}

/// The tiles of a slot of the cache: a 32x32 block's.
const SLOT_TILES: usize = 16;

/// The priority bit of a band's cells: the layer above's, over the hero.
const BAND_PRIORITY: i64 = 0x2000;

/// The slivers the console draws on a line: 8-pixel columns of objects,
/// which is what a picture spends of the characters' room on its lines.
pub const LINE_SLIVERS: i64 = 34;

/// How many slivers the busiest line of a picture cut as [`Bank::cut`] cuts
/// it takes: four on each line of a 32x32 object, one on each of an 8x8.
/// The most lines a shadow takes: what the runtime's table holds of them,
/// `SHADOW_ROWS` in shadow.s, in the half of `GOLD_BUF` each of its two
/// buffers takes.
pub const SHADOW_ROWS_MAX: usize = 160;

/// A shadow's window, line by line: for each row of the picture as the
/// console shows it, the first and the last column it draws on, or
/// `[255, 0]` for a row with nothing —a window whose left edge is past its
/// right one is empty, which is what the PPU does with it—. A pixel is
/// drawn or not, and its colour is not looked at: the console darkens what
/// is under it by half, which is what RM2k's 50 % of black does, measured
/// under Wine on A Blurred Line's map 311 (the task
/// `abl-the-tram-s-shadow-hides-the-agents-under-it`).
///
/// **One window, one stretch a line**: the PPU has two windows, and the
/// other is the message window's mask of the objects. A row with gaps is
/// darkened from its first drawn pixel to its last, and the answer's
/// second value says how many stretches the worst row has, for the log to
/// warn. `Err` with why if it cannot be one: taller than the runtime's
/// table, or wider than the screen.
fn shadow_spans(info: &Converted) -> std::result::Result<(Vec<[i64; 2]>, usize), String> {
    if info.indices.len() > SHADOW_ROWS_MAX {
        return Err(format!(
            "{} lines on the console, and a shadow takes {SHADOW_ROWS_MAX}",
            info.indices.len()
        ));
    }
    if info.width > WIDTH {
        return Err(format!("{} pixels wide, more than the screen", info.width));
    }
    let mut most = 0;
    let spans = info
        .indices
        .iter()
        .map(|row| {
            let drawn: Vec<i64> = (0..row.len() as i64)
                .filter(|&x| row[x as usize] != 0)
                .collect();
            let stretches = drawn.windows(2).filter(|w| w[1] != w[0] + 1).count()
                + usize::from(!drawn.is_empty());
            most = most.max(stretches);
            match (drawn.first(), drawn.last()) {
                (Some(&l), Some(&r)) => [l, r],
                _ => [255, 0],
            }
        })
        .collect();
    Ok((spans, most))
}

fn widest(cut: &[(i64, i64, Piece)]) -> i64 {
    let mut lines = BTreeMap::new();
    for &(_, dy, piece) in cut {
        let (side, slivers) = match piece {
            Piece::Block(_) => (OBJ, OBJ_SIDE),
            Piece::Cell(_) => (8, 1),
        };
        for y in dy..dy + side {
            *lines.entry(y).or_insert(0) += slivers;
        }
    }
    lines.into_values().max().unwrap_or(0)
}

/// A picture whose file is missing, that does not fit the plane, or whose
/// number is past the console's slots, is left out, and its commands are
/// accepted without being done.
pub fn for_map(
    game_dir: &Path,
    keys: &[Key],
    tinted: &[i64],
    translucent: &[i64],
    whose: &str,
    cropped: &Cropped,
    bands: Option<&Bands>,
) -> Result<Option<ForMap>> {
    cut_for_map(
        game_dir,
        keys,
        tinted,
        translucent,
        whose,
        cropped,
        bands,
        true,
        Cutting::FromTheCorner,
        None,
    )
}

/// One picture of a common event's, cut alone for a set whose pictures go up
/// one at a time —see `common_pictures`—: **in 8x8 objects if it takes no more
/// of them than [`OVER_MAP_OBJECTS`]**, which reserve the tiles they draw and
/// go at any tile, where a block takes a row of 64 for itself. A rose of 24
/// pixels by 37 is 15 tiles and not 64. The log says what the set takes.
pub fn alone(game_dir: &Path, key: &Key, whose: &str, cropped: &Cropped) -> Result<Option<ForMap>> {
    let cut = |way| {
        cut_for_map(
            game_dir,
            std::slice::from_ref(key),
            &[],
            &[],
            whose,
            cropped,
            None,
            false,
            way,
            None,
        )
    };
    match cut(Cutting::InCells)? {
        Some(cells) if cells.objects > OVER_MAP_OBJECTS => cut(Cutting::FromTheCorner),
        cells => Ok(cells),
    }
}

/// [`for_map`] for the same pictures **taking turns in the bank**: each has a
/// place of its own there and is uploaded when it is shown, and two that
/// `together` says are never up at once can have the same. What goes in where
/// `all`, every one in the bank at once, does not: see `with_turns` in Wally,
/// and the runtime's picture_turns.s.
///
/// None if it saves no tile and no palette, or if one of them goes as a band
/// of BG2: its cells would show what the tiles had until it is up.
#[allow(clippy::too_many_arguments)]
pub fn in_turns(
    game_dir: &Path,
    keys: &[Key],
    tinted: &[i64],
    translucent: &[i64],
    whose: &str,
    cropped: &Cropped,
    all: &ForMap,
    together: &Together,
) -> Result<Option<ForMap>> {
    if all.images.iter().any(|i| i.band.is_some()) {
        return Ok(None);
    }
    let turns = cut_for_map(
        game_dir,
        keys,
        tinted,
        translucent,
        whose,
        cropped,
        None,
        false,
        Cutting::FromTheCorner,
        Some(together),
    )?;
    let fewest = |f: &ForMap| f.fewer.last().map_or(f.palettes, |w| w.palettes);
    Ok(turns.filter(|t| t.tiles < all.tiles || fewest(t) < fewest(all)))
}

/// The pictures of `all` that go as bands of BG2, cut alone as
/// [`for_map`] cuts them, if they are some of `all`'s and not every one:
/// what a map whose pictures do not fit keeps before the rest, its place
/// titles. See `picture_title` in Wally's `map::convert`. Its log already
/// said how each one goes.
pub fn bands_alone(
    game_dir: &Path,
    keys: &[Key],
    tinted: &[i64],
    translucent: &[i64],
    whose: &str,
    cropped: &Cropped,
    bands: Option<&Bands>,
    all: &ForMap,
) -> Result<Option<ForMap>> {
    let banded: Vec<&str> = all
        .table
        .iter()
        .zip(&all.images)
        .filter(|(_, image)| image.band.is_some())
        .map(|(picture, _)| picture.key.key.name.as_str())
        .collect();
    if banded.is_empty() || banded.len() == all.images.len() {
        return Ok(None);
    }
    let alone: Vec<Key> = keys
        .iter()
        .filter(|k| banded.contains(&k.name.as_str()))
        .cloned()
        .collect();
    cut_for_map(
        game_dir,
        &alone,
        tinted,
        translucent,
        whose,
        cropped,
        bands,
        false,
        Cutting::FromTheCorner,
        None,
    )
}

/// [`for_map`] for a map's pictures with the ones that could go over it,
/// [`over_map`]'s: the log says how those go, and [`for_map`] the rest.
pub fn for_map_over(
    game_dir: &Path,
    keys: &[Key],
    tinted: &[i64],
    translucent: &[i64],
    whose: &str,
    cropped: &Cropped,
    bands: Option<&Bands>,
) -> Result<Option<ForMap>> {
    let cut = cut_for_map(
        game_dir,
        keys,
        tinted,
        translucent,
        whose,
        cropped,
        bands,
        false,
        Cutting::WhereItFits,
        None,
    )?;
    if let Some(f) = &cut {
        for (picture, image) in f.table.iter().zip(&f.images) {
            if picture.key.over_map {
                outln!(
                    "  {whose}: the picture {} could go over the map: {} {}",
                    crate::text::quoted(&picture.key.name),
                    image.objects.len(),
                    if image.band.is_some() {
                        "cells of a band of BG2"
                    } else {
                        "objects"
                    }
                );
            }
        }
    }
    Ok(cut)
}

/// How [`cut_for_map`] cuts a picture into objects.
#[derive(Clone, Copy, PartialEq)]
enum Cutting {
    /// On the grid that starts at its corner: [`FROM_ITS_CORNER`].
    FromTheCorner,
    /// Where it falls best: [`fit_grids`].
    WhereItFits,
    /// In 8x8 objects alone.
    InCells,
}

/// [`for_map`], saying in the log how each picture goes if `log`, and each
/// one cut as `cutting` says; or, with which ones can be up `together`, as
/// [`in_turns`] answers them.
#[allow(clippy::too_many_arguments)]
fn cut_for_map(
    game_dir: &Path,
    keys: &[Key],
    tinted: &[i64],
    translucent: &[i64],
    whose: &str,
    cropped: &Cropped,
    bands: Option<&Bands>,
    log: bool,
    cutting: Cutting,
    together: Option<&Together>,
) -> Result<Option<ForMap>> {
    let mut slots: Vec<i64> = Vec::new();
    let mut shown: Vec<Shown> = Vec::new();
    for key in keys {
        let number = i64::from(key.number);
        let name = key.name.as_str();
        // The big ones are `big_for_map`'s, and take no slot.
        let Some(path) = file_of(game_dir, key) else {
            continue;
        };
        if is_big(&path, key, cropped)? {
            continue;
        }
        let info = convert(&path, key, cropped.for_console(name))?;
        let shadow = if cropped.shadow(name) {
            match shadow_spans(&info) {
                Ok((spans, most)) => {
                    if log {
                        outln!(
                            "  {whose}: the picture {} is a shadow: {} lines of a window, \
                             nothing drawn",
                            crate::text::quoted(name),
                            spans.len()
                        );
                        if most > 1 {
                            outln!(
                                "  {whose}: WARNING, the shadow {} has {most} stretches on a line \
                                 and the window draws one: what is between them is darkened too",
                                crate::text::quoted(name)
                            );
                        }
                    }
                    Some(spans)
                }
                Err(why) => {
                    if log {
                        outln!(
                            "  {whose}: WARNING, the picture {} is not a shadow: {why}",
                            crate::text::quoted(name)
                        );
                    }
                    None
                }
            }
        } else {
            None
        };
        if shadow.is_none() && !takes(&info, key) {
            if together.is_none() {
                outln!(
                    "  {whose}: the picture {} is {}x{} on the console: bigger than the plane of objects",
                    crate::text::quoted(name),
                    info.width,
                    info.height
                );
            }
            continue;
        }
        if !slots.contains(&number) {
            if slots.len() == SLOTS {
                if together.is_none() {
                    outln!(
                        "  {whose}: the picture {} (number {number}) doesn't go in: the console keeps {SLOTS} at a time",
                        crate::text::quoted(name)
                    );
                }
                continue;
            }
            slots.push(number);
        }
        if let Some((cx, cy)) = key.at.map(wide).filter(|_| !key.with_map) {
            // The corner the console computes from the centre and the half
            // size —`pic_show`— has to be the one the picture was converted
            // at: the same floor of four fifths and fourteen fifteenths.
            let (hw, hh) = info.half;
            let expected = (
                ((cx - hw) * WIDTH).div_euclid(RM_WIDTH),
                ((cy - hh) * HEIGHT).div_euclid(RM_HEIGHT),
            );
            if (info.x, info.y) != expected {
                crate::stop!(
                    "{}: converted at ({}, {}) and the console puts it at {expected:?}",
                    json!(key),
                    info.x,
                    info.y
                );
            }
        }
        shown.push(Shown {
            key: key.clone(),
            slot: 0,
            number,
            palette: 0,
            name: name.to_string(),
            info,
            grid: Grid {
                small: match cutting {
                    Cutting::InCells => (OBJ_SIDE * OBJ_SIDE) as usize,
                    _ => SMALL_CELLS,
                },
                ..FROM_ITS_CORNER
            },
            band: None,
            shadow,
        });
    }
    if cutting == Cutting::WhereItFits {
        // The same file under several numbers is one drawing, cut once.
        let mut drawings: Vec<Vec<usize>> = Vec::new();
        for k in 0..shown.len() {
            match drawings
                .iter_mut()
                .find(|d| same_drawing(&shown[d[0]].key, &shown[k].key))
            {
                Some(drawing) => drawing.push(k),
                None => drawings.push(vec![k]),
            }
        }
        let cuts: Vec<(&Converted, Vec<Grid>)> = drawings
            .iter()
            .map(|d| {
                let numbers: BTreeSet<i64> = d.iter().map(|&k| shown[k].number).collect();
                let info = &shown[d[0]].info;
                (info, grids(info, numbers.len()))
            })
            .collect();
        for (drawing, grid) in drawings.iter().zip(fit_grids(&cuts)) {
            for &k in drawing {
                shown[k].grid = grid;
            }
        }
    }
    if shown.is_empty() {
        return Ok(None);
    }
    // The highest number in slot 0: OAM puts the lowest index in front, and
    // RM2k the highest number.
    slots.sort_by(|a, b| b.cmp(a));
    for s in shown.iter_mut() {
        s.slot = slots.iter().position(|n| *n == s.number).unwrap() as u8;
    }
    if let Some(together) = together {
        return Ok(Some(lay_out_turns(shown, tinted, translucent, together)?));
    }
    // Each one as objects, or, if it is too wide for them and can, as a band:
    // see [`BAND_SLIVERS`]. Before the palettes are shared: a band's colours
    // go in a background palette of their own, and take no sprite one.
    for s in shown.iter_mut().filter(|s| s.shadow.is_none()) {
        let slivers = widest(&Bank::default().cut(&s.info, s.grid));
        let band = Bank::default().cut_band(&s.info);
        let rows = band.iter().map(|c| c.1);
        let (top, bottom) = (rows.clone().min().unwrap_or(0), rows.max().unwrap_or(0));
        let goes =
            slivers > BAND_SLIVERS && bands.is_some_and(|b| b.allows(&s.key)) && band_holds(&band);
        let name = crate::text::quoted(&s.name);
        if !log {
            if goes {
                s.band = Some([top, bottom - top + 1]);
            }
        } else if goes {
            outln!(
                "  {whose}: the picture {name} takes {slivers} of a line's {LINE_SLIVERS} slivers \
                 at its widest: a band of BG2, rows {top} to {bottom}"
            );
            s.band = Some([top, bottom - top + 1]);
        } else {
            outln!(
                "  {whose}: the picture {name} takes {slivers} of a line's {LINE_SLIVERS} slivers \
                 at its widest: objects"
            );
        }
    }
    // Once for each number of palettes the map may leave them: Wally takes the
    // most that goes in.
    let ways = ways(&shown, tinted, translucent)?;
    let mut laid = ways
        .into_iter()
        .map(|(shown, palettes)| lay_out(shown, palettes, tinted, translucent));
    let Some(mut all) = laid.next() else {
        // More toned numbers than palettes the console has: Wally draws none,
        // and says how many they need.
        let numbers: BTreeSet<i64> = shown.iter().map(|s| s.number).collect();
        let mut none = lay_out(shown, vec![Vec::new(); numbers.len()], tinted, translucent);
        none.lend = None;
        return Ok(Some(none));
    };
    all.fewer = laid.collect();
    Ok(Some(all))
}

/// The tiles of a name table of the objects, over which a 32x32 one wraps: its
/// four rows of tiles are counted within the table its first is in.
const NAME_TABLE: i64 = 256;

/// Where the pictures' first tile can be in a name table: it is at a row of
/// blocks.
const TABLE_ROWS: usize = (NAME_TABLE / BLOCK_ROW) as usize;

/// Something [`places`] places: its tiles, and how many rows of blocks they
/// start with.
struct Piled {
    tiles: i64,
    rows: i64,
}

/// `things` placed from tile `base` of the bank on, two that `clash` never
/// overlapping, each at a row of the name grid where none of its blocks wraps
/// over a name table: where each one starts from `base`, and where the last
/// ends. The longest first, each at the first place it fits.
fn places(things: &[Piled], base: i64, clash: &dyn Fn(usize, usize) -> bool) -> (Vec<i64>, i64) {
    let mut order: Vec<usize> = (0..things.len()).collect();
    order.sort_by_key(|&k| (std::cmp::Reverse(things[k].tiles), k));
    let mut at: Vec<Option<i64>> = vec![None; things.len()];
    for &k in &order {
        let taken: Vec<(i64, i64)> = (0..things.len())
            .filter(|&o| o != k && clash(k, o))
            .filter_map(|o| at[o].map(|a| (a, a + things[o].tiles)))
            .collect();
        let fits = |here: i64| {
            taken
                .iter()
                .all(|&(from, to)| here + things[k].tiles <= from || to <= here)
                && (0..things[k].rows).all(|row| {
                    (base + here + row * BLOCK_ROW).rem_euclid(NAME_TABLE) <= NAME_TABLE - BLOCK_ROW
                })
        };
        // A row of blocks past everything fits always.
        at[k] = (0..).map(|n| n * GRID).find(|&here| fits(here));
    }
    let at: Vec<i64> = at.into_iter().map(Option::unwrap_or_default).collect();
    let end = (at.iter().zip(things)).map(|(a, t)| a + t.tiles).max();
    (at, end.unwrap_or(0))
}

/// `images`, placed for a bank whose pictures start in the first row of
/// blocks of a name table, where [`places`] put them for tile `base`, which
/// Wally gave them. See [`ForMap::turn_places`].
pub fn turns_from(images: &mut [PictureImage], places: &[[i64; TABLE_ROWS]], base: i64) {
    let row = (base / BLOCK_ROW) as usize % TABLE_ROWS;
    for (image, at) in images.iter_mut().zip(places) {
        if let Some(turn) = &mut image.turn {
            for object in &mut image.objects {
                object[2] += at[row] - at[0];
            }
            turn.at = at[row] as usize;
        }
    }
}

/// The map's pictures as [`in_turns`] answers them, `shown` with each one in
/// the fifteen colours of its own.
///
/// **The palettes take turns too**: showing a picture writes its palette, so
/// two that are never up at once can have the same number with other colours,
/// and each then has all of its own. Two that can are apart unless their
/// colours are the same, and a number the map tones, apart from every other:
/// see [`ways`]. If the map leaves fewer than that asks for, the ways of
/// [`ways`], where all of them share.
fn lay_out_turns(
    shown: Vec<Shown>,
    tinted: &[i64],
    translucent: &[i64],
    together: &Together,
) -> Result<ForMap> {
    let id = |s: &Shown| (s.key.number, s.name.to_lowercase());
    let clash = |a: &Shown, b: &Shown| together.are(&id(a), &id(b));
    // Its own colours: the ones the console mixes first from the top, as in
    // `ways`, by their place in `order`.
    let toned = |s: &Shown| tinted.contains(&s.number);
    let mut order: Vec<usize> = (0..shown.len())
        .filter(|&k| shown[k].shadow.is_none())
        .collect();
    order.sort_by_key(|&k| !translucent.contains(&shown[k].number));
    let mut own = shown.clone();
    let mut placed: Vec<usize> = Vec::new();
    let mut count = 0;
    for &k in &order {
        let free = (0..=count).find(|&p| {
            placed.iter().filter(|&&o| own[o].palette == p).all(|&o| {
                let (a, b) = (&shown[k], &shown[o]);
                !clash(a, b)
                    || a.info.palette == b.info.palette
                        && (a.number == b.number || !toned(a) && !toned(b))
            })
        });
        own[k].palette = free.unwrap_or(count);
        count = count.max(own[k].palette + 1);
        placed.push(k);
    }
    let mut laid = Vec::new();
    if count <= PALETTES_MOST {
        let colors: Vec<_> = own.iter().map(|s| s.info.palette.clone()).collect();
        laid.push(turns_of(own, &colors, count, &clash));
    }
    for (way, palettes) in ways(&shown, tinted, translucent)? {
        if laid.is_empty() || palettes.len() < count {
            let colors: Vec<_> = way
                .iter()
                .map(|s| palettes.get(s.palette).cloned().unwrap_or_default())
                .collect();
            laid.push(turns_of(way, &colors, palettes.len(), &clash));
        }
    }
    let mut laid = laid.into_iter();
    let Some(mut all) = laid.next() else {
        // More toned numbers up at once than the console has palettes: Wally
        // draws none.
        let colors = vec![Vec::new(); shown.len()];
        return Ok(turns_of(shown, &colors, count, &clash));
    };
    all.fewer = laid.collect();
    Ok(all)
}

/// `shown`, each with the colours of its palette, cut and placed: the tiles
/// of each go in a row from a row of the name grid, over the ones of those it
/// does not `clash` with.
fn turns_of(
    shown: Vec<Shown>,
    colors: &[Vec<[u8; 3]>],
    palettes: usize,
    clash: &dyn Fn(&Shown, &Shown) -> bool,
) -> ForMap {
    struct Drawing {
        cells: Vec<(usize, Vec<u8>)>,
        tiles: i64,
        /// Its rows of blocks.
        rows: i64,
        /// The pictures that show it: one file under two numbers is there once.
        whose: Vec<usize>,
    }
    let mut drawings: Vec<Drawing> = Vec::new();
    let mut objects: Vec<Vec<[i64; 3]>> = Vec::new();
    for (k, s) in shown.iter().enumerate() {
        if s.shadow.is_some() {
            objects.push(Vec::new());
            continue;
        }
        let mut bank = Bank::default();
        let cut = bank.cut(&s.info, s.grid);
        let cell_tiles = bank.cell_tiles();
        let word = |&(dx, dy, piece): &(i64, i64, Piece)| [dx, dy, bank.word(piece, &cell_tiles)];
        objects.push(cut.iter().map(word).collect());
        let (cells, tiles) = bank.tiles();
        match drawings.iter_mut().find(|d| d.cells == cells) {
            Some(d) => d.whose.push(k),
            None => drawings.push(Drawing {
                cells,
                tiles,
                rows: (bank.blocks.len() as i64 * OBJ_SIDE).div_euclid(GRID)
                    + i64::from(!bank.blocks.len().is_multiple_of(4)),
                whose: vec![k],
            }),
        }
    }
    let things: Vec<Piled> = drawings
        .iter()
        .map(|d| Piled {
            tiles: d.tiles,
            rows: d.rows,
        })
        .collect();
    let by_row: [(Vec<i64>, i64); TABLE_ROWS] = std::array::from_fn(|row| {
        places(&things, row as i64 * BLOCK_ROW, &|a, b| {
            drawings[a].whose.iter().any(|&x| {
                let other = &drawings[b].whose;
                other.iter().any(|&y| clash(&shown[x], &shown[y]))
            })
        })
    });
    let at = &by_row[0].0;
    // What the bank reserves is what the worst of them takes.
    let tiles = by_row.iter().map(|(_, end)| *end).max().unwrap_or(0);
    let of = |k: usize| drawings.iter().position(|d| d.whose.contains(&k));
    let turn_places = (0..shown.len())
        .map(|k| std::array::from_fn(|row| of(k).map_or(0, |d| by_row[row].0[d])))
        .collect();
    let mut images = Vec::new();
    for (k, s) in shown.iter().enumerate() {
        let of = of(k);
        let from = of.map_or(0, |d| at[d]);
        images.push(PictureImage {
            half: [s.info.half.0, s.info.half.1],
            objects: objects[k]
                .iter()
                .map(|&[dx, dy, word]| [dx, dy, word + from])
                .collect(),
            palette: colors[k].clone(),
            palette_index: s.palette as i64,
            behind_map: s.key.behind_map,
            mask: false,
            band: None,
            lent: false,
            number: s.number,
            shadow: s.shadow.clone(),
            turn: of.map(|d| request::Turn {
                at: at[d] as usize,
                tiles: drawings[d].tiles as usize,
                cells: drawings[d].cells.clone(),
            }),
        });
    }
    let names: Vec<&str> = shown.iter().map(|s| s.name.as_str()).collect();
    ForMap {
        name: names.join(", "),
        objects: images.iter().map(|i| i.objects.len()).sum(),
        tiles,
        cells: Vec::new(),
        palettes,
        table: shown
            .iter()
            .map(|s| Picture {
                key: s.key.clone(),
                place: Place::Sprite {
                    slot: s.slot,
                    palette: Some(s.palette),
                },
            })
            .collect(),
        images,
        lend: None,
        fewer: Vec::new(),
        turn_places,
    }
}

/// The map's pictures in their `palettes`, cut and numbered: what Wally is
/// asked and what the emission writes, but for the ways with fewer palettes.
fn lay_out(
    shown: Vec<Shown>,
    palettes: Vec<Vec<[u8; 3]>>,
    tinted: &[i64],
    translucent: &[i64],
) -> ForMap {
    let mut bank = Bank::default();
    let cuts: Vec<Vec<(i64, i64, Piece)>> = shown
        .iter()
        .map(|s| match (&s.band, &s.shadow) {
            (_, Some(_)) => Vec::new(),
            (Some(_), None) => bank.cut_band(&s.info),
            (None, None) => bank.cut(&s.info, s.grid),
        })
        .collect();
    let cell_tiles = bank.cell_tiles();
    let (cells, tiles) = bank.tiles();
    let lend = lend_of(
        &shown,
        &cuts,
        &cell_tiles,
        &cells,
        &palettes,
        tinted,
        translucent,
    );
    let mut images = Vec::new();
    let mut objects = 0;
    for (s, cut) in shown.iter().zip(&cuts) {
        let palette = s.palette;
        // `behind_map`: a picture under a lower number than one its map
        // draws opaque —`map_pictures`, which `maps.rs` marks— goes at the
        // characters' priority, behind the cells that one raised, as RM2k
        // shows a lower number under a higher one. Desert Nightmare's dog
        // runs behind a warehouse that way, on map 11: picture 1 under
        // picture 2, the warehouse's roof. What it loses is RM2k's "over
        // everything": it goes behind the ChipSet's layer above the hero
        // too, and the events above the hero go over it.
        images.push(PictureImage {
            half: [s.info.half.0, s.info.half.1],
            objects: cut
                .iter()
                .map(|&(dx, dy, piece)| [dx, dy, bank.word(piece, &cell_tiles)])
                .collect(),
            palette: match (&s.band, &s.shadow) {
                (_, Some(_)) => Vec::new(),
                (Some(_), None) => s.info.palette.clone(),
                (None, None) => palettes[palette].clone(),
            },
            palette_index: palette as i64,
            behind_map: s.key.behind_map,
            mask: false,
            band: s.band,
            lent: false,
            number: s.number,
            shadow: s.shadow.clone(),
            turn: None,
        });
        objects += cut.len();
    }
    let names: Vec<&str> = shown.iter().map(|s| s.name.as_str()).collect();
    let name = names.join(", ");
    let table = shown
        .into_iter()
        .map(|s| Picture {
            key: Key {
                band: s.band.is_some(),
                ..s.key
            },
            place: Place::Sprite {
                slot: s.slot,
                palette: Some(s.palette),
            },
        })
        .collect();
    ForMap {
        name,
        objects,
        tiles,
        cells,
        palettes: palettes.len(),
        table,
        images,
        lend,
        fewer: Vec::new(),
        turn_places: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Of the pictures a map shows, the ones alone over it: with nothing
    /// else up in their page, never moved, and opaque as the console draws
    /// them. Ib's candle, at 5 %, past a teleport that erased the rest.
    #[test]
    fn a_picture_alone_over_the_map_is_with_no_other_and_never_moved() {
        use crate::game::{Command, Event, Page};
        let c = |code: i32, string: &str, parameters: &[i32]| Command {
            code,
            indent: 0,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        };
        let show = |number: i32, name: &str, transparency: i32| {
            let p = [
                number,
                0,
                160,
                120,
                0,
                100,
                transparency,
                1,
                100,
                100,
                100,
                100,
                0,
                60,
            ];
            c(SHOW_PICTURE, name, &p)
        };
        let page = |commands: Vec<Command>| Page {
            id: 1,
            character_name: String::new(),
            dump_name: String::new(),
            character_index: 0,
            direction: 2,
            pattern: 1,
            layer: 0,
            animation_type: 0,
            translucent: false,
            trigger: 0,
            commands,
            switches_off: Vec::new(),
            switches_on: Vec::new(),
        };
        let map = GameMap {
            id: 121,
            chipset_id: 1,
            width: 31,
            height: 34,
            scroll_type: 0,
            events: vec![Event {
                id: 1,
                x: 0,
                y: 0,
                pages: vec![
                    page(vec![
                        show(3, "Old", 0),
                        c(TELEPORT, "", &[122, 20, 26]),
                        show(9, "Candle", 5),
                    ]),
                    page(vec![show(1, "Under", 0), show(2, "Over", 0)]),
                    page(vec![
                        show(4, "First", 0),
                        c(ERASE_PICTURE, "", &[4]),
                        show(5, "Second", 0),
                    ]),
                    page(vec![show(6, "Moved", 0), c(MOVE_PICTURE, "", &[6])]),
                    page(vec![show(7, "Mixed", 25)]),
                    page(vec![show(8, "Twice", 0)]),
                    page(vec![show(8, "Twice", 50)]),
                ],
            }],
            twins: Vec::new(),
        };
        let alone = alone_over_the_map(&map);
        let names: BTreeSet<&str> = alone.keys().map(|(_, n)| n.as_str()).collect();
        assert_eq!(names, BTreeSet::from(["old", "candle", "first", "second"]));
    }

    /// Pictures that take turns: two that clash are apart, two that do not are
    /// one over the other, and no row of blocks starts where a 32x32 object
    /// would wrap over its name table, wherever the pictures start.
    #[test]
    fn turns_never_put_a_block_over_the_end_of_a_name_table() {
        // Ib's portraits: a row of blocks and twelve cells.
        let portrait = || Piled { tiles: 76, rows: 1 };
        let things: Vec<Piled> = (0..4).map(|_| portrait()).collect();
        let clash = |a: usize, b: usize| a < 3 && b < 3;
        for base in [0, 64, 128, 192, 256] {
            let (at, end) = places(&things, base, &clash);
            assert_eq!(at[3], 0, "it clashes with none");
            for a in 0..3 {
                assert!((base + at[a]) % 256 <= 192, "{base}: {at:?}");
                for b in 0..a {
                    assert!((at[a] - at[b]).abs() >= 76, "{base}: {at:?}");
                }
            }
            assert_eq!(end, at.iter().max().unwrap() + 76);
        }
        // From 128, the second one at 80 would be at 208.
        assert_eq!(places(&things, 128, &clash).0, [0, 128, 208, 0]);
    }

    /// The lines of a hole in the black, on the console's screen: 24 columns
    /// and 8 lines into RM2k's, unscaled. And what is not one: another
    /// colour, two stretches on a line, a picture that leaves part of the
    /// screen uncovered, and a hole the console's screen does not reach.
    #[test]
    fn a_hole_in_the_black_is_a_stretch_a_line() {
        let dir = std::env::temp_dir().join(format!("convert-hole-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lines = |paint: &dyn Fn(usize, usize) -> [u8; 4], width: usize| {
            let mut art = rm2k_render::Picture::filled(width, 240, [0, 0, 0, 255]);
            for y in 0..240 {
                for x in 0..width {
                    let at = 4 * (y * width + x);
                    art.rgba[at..at + 4].copy_from_slice(&paint(x, y));
                }
            }
            let path = dir.join("Hole.png");
            rm2k_render::picture::write_png(&path, &art).unwrap();
            hole_lines(&path, (160, 120)).unwrap()
        };
        let (none, black) = ([0, 0, 0, 0], [0, 0, 0, 255]);
        let hole =
            |x: usize, y: usize| (100..110).contains(&y) && (140..=150 + y - 100).contains(&x);
        let found = lines(&|x, y| if hole(x, y) { none } else { black }, 320).unwrap();
        assert_eq!(found.len(), 224);
        assert_eq!(found[91], [255, 0]);
        assert_eq!(found[92], [116, 126]);
        assert_eq!(found[101], [116, 135]);
        assert_eq!(found[102], [255, 0]);
        // A black the console's fifteen bits cannot tell.
        assert!(lines(&|x, y| if hole(x, y) { none } else { [7, 0, 7, 255] }, 320).is_some());
        let blue = |x, y| if hole(x, y) { none } else { [0, 0, 8, 255] };
        assert_eq!(lines(&blue, 320), None);
        let two = |x, y| if hole(x, y) && x != 145 { none } else { black };
        assert_eq!(lines(&two, 320), None);
        assert_eq!(
            lines(&|x, y| if hole(x, y) { none } else { black }, 300),
            None
        );
        assert_eq!(lines(&|_, y| if y < 8 { none } else { black }, 320), None);
        assert_eq!(lines(&|_, _| black, 320), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What darkens the screen: a black that covers it, shown with no tone
    /// that lifts it and no wave, whatever its transparency; not another
    /// colour, nor a black with a hole, nor one a move of its number tones
    /// white, as The Longing Ribbon's flash.
    #[test]
    fn a_black_over_the_whole_screen_darkens_it() {
        let dir = std::env::temp_dir().join(format!("convert-blacks-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Picture")).unwrap();
        let mut hole = rm2k_render::Picture::filled(320, 240, [0, 0, 0, 255]);
        hole.rgba[3] = 0;
        for (name, art) in [
            (
                "Black",
                rm2k_render::Picture::filled(320, 240, [0, 0, 0, 255]),
            ),
            (
                "Blue",
                rm2k_render::Picture::filled(320, 240, [0, 0, 8, 255]),
            ),
            (
                "Small",
                rm2k_render::Picture::filled(300, 240, [0, 0, 0, 255]),
            ),
            ("Hole", hole),
        ] {
            let path = dir.join(format!("Picture/{name}.png"));
            rm2k_render::picture::write_png(&path, &art).unwrap();
        }
        let c = |code: i32, string: &str, parameters: &[i32]| Command {
            code,
            indent: 0,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        };
        let show = |n: i32, name: &str, transparency: i32, tone: i32, effect: i32| {
            let t = transparency;
            c(
                SHOW_PICTURE,
                name,
                &[
                    n, 0, 160, 120, 0, 100, t, 0, tone, tone, tone, 100, effect, 0,
                ],
            )
        };
        let toned = |n: i32, tone: i32| {
            c(
                MOVE_PICTURE,
                "",
                &[
                    n, 0, 160, 120, 0, 100, 0, 0, tone, tone, tone, 100, 0, 0, 10, 1,
                ],
            )
        };
        let found = |commands: &[Command]| blacks_over_the_screen(&dir, commands).unwrap();
        let five = BTreeSet::from([(5, "black".to_string())]);
        for t in [0, 20, 50, 100] {
            assert_eq!(found(&[show(5, "Black", t, 100, 0), toned(5, 0)]), five);
        }
        for other in ["Blue", "Small", "Hole", "Nowhere"] {
            assert!(found(&[show(5, other, 20, 100, 0)]).is_empty(), "{other}");
        }
        assert!(found(&[show(5, "Black", 20, 200, 0)]).is_empty());
        assert!(found(&[show(5, "Black", 20, 100, 2)]).is_empty());
        let black = show(5, "Black", 20, 100, 0);
        assert!(found(&[black.clone(), toned(5, 200)]).is_empty());
        assert_eq!(found(&[black, toned(6, 200)]), five);
        // And where it is put, which the caller asks.
        assert!(covers_the_screen((160, 120), (320, 240)));
        assert!(!covers_the_screen((161, 120), (320, 240)));
        assert!(covers_the_screen((40, 174), (3200, 2400)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn project(graphics: &str) -> Project {
        Project::from_text(Path::new("/nowhere"), &format!("[graphics]\n{graphics}\n")).unwrap()
    }

    /// The Book of Three's map 72, shrunk: the screen tinted black, two
    /// quotes shown over it; then the tint back and one more, which is not
    /// over black; and in another page one by a variable after its own
    /// black tint, which the layer cannot place.
    #[test]
    fn a_translucent_sky_over_the_whole_screen_is_the_maps_veil() {
        use crate::game::{Command, Event, Page};
        let dir = std::env::temp_dir().join(format!("convert-veil-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Picture")).unwrap();
        let sky = rm2k_render::Picture::filled(640, 242, [120, 130, 140, 255]);
        rm2k_render::picture::write_png(&dir.join("Picture/Clouds.png"), &sky).unwrap();
        let c = |code: i32, string: &str, parameters: &[i32]| Command {
            code,
            indent: 0,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        };
        let show = |x: i32, transparency: i32| {
            c(
                SHOW_PICTURE,
                "Clouds",
                &[
                    19,
                    0,
                    x,
                    120,
                    0,
                    100,
                    transparency,
                    0,
                    100,
                    100,
                    100,
                    100,
                    0,
                    0,
                ],
            )
        };
        let slide = c(
            MOVE_PICTURE,
            "",
            &[
                19, 0, 320, 120, 0, 100, 40, 0, 100, 100, 100, 100, 0, 0, 100, 1,
            ],
        );
        let map = |commands: Vec<Command>| GameMap {
            id: 170,
            chipset_id: 1,
            width: 50,
            height: 50,
            scroll_type: 0,
            events: vec![Event {
                id: 29,
                x: 15,
                y: 44,
                pages: vec![Page {
                    id: 1,
                    character_name: String::new(),
                    dump_name: String::new(),
                    character_index: 0,
                    direction: 2,
                    pattern: 1,
                    layer: 0,
                    animation_type: 0,
                    translucent: false,
                    trigger: 4,
                    commands,
                    switches_off: Vec::new(),
                    switches_on: Vec::new(),
                }],
            }],
            twins: Vec::new(),
        };
        // Tradan's: shown at (0, 120) at 40, slid to (320, 120).
        let veil = veil_for_map(&dir, &map(vec![show(0, 40), slide.clone()]))
            .unwrap()
            .expect("a veil");
        assert_eq!(
            (veil.number, veil.size, veil.transparency),
            (19, (512, 226), 40)
        );
        // Drawn on a map without a panorama of its own, and on one whose
        // own goes hidden, which leaves BG2 free —Vampires Dawn's
        // Schauerwald—; left out on one whose panorama is seen, and takes
        // BG2 —Vampires Dawn's mountains—.
        let tradan = |own| {
            let v = veil_for_map(&dir, &map(vec![show(0, 40), slide.clone()])).unwrap();
            veil_fate(v, own)
        };
        assert!(matches!(tradan(OwnPanorama::None), Some(VeilFate::Drawn(v)) if v.number == 19));
        assert!(matches!(tradan(OwnPanorama::Hidden), Some(VeilFate::Drawn(v)) if v.number == 19));
        // And on one whose own goes veiled, the veil in BG3.
        assert!(
            matches!(tradan(OwnPanorama::UnderVeil), Some(VeilFate::Drawn(v)) if v.number == 19)
        );
        assert!(matches!(tradan(OwnPanorama::Seen), Some(VeilFate::LeftOut(v)) if v.number == 19));
        assert!(veil_fate(None, OwnPanorama::Seen).is_none());
        // Opaque, it is a big picture; one whose slide leaves part of the
        // screen uncovered is not a veil either.
        assert!(veil_for_map(&dir, &map(vec![show(0, 0), slide.clone()]))
            .unwrap()
            .is_none());
        assert!(veil_for_map(&dir, &map(vec![show(400, 40)]))
            .unwrap()
            .is_none());
        // Shown at 100 and never seen, it is not one.
        assert!(veil_for_map(&dir, &map(vec![show(0, 100)]))
            .unwrap()
            .is_none());

        // Vampires Dawn's night clouds over the world, map 1: clouds over
        // the colour key, shown at 100 with it, faded to 60, slid down
        // where RM2k leaves the screen's top uncovered, and faded out.
        let mut night = rm2k_render::Picture::transparent(640, 480);
        night.put(
            100,
            100,
            &rm2k_render::Picture::filled(60, 20, [90, 90, 110, 255]),
        );
        rm2k_render::picture::write_png(&dir.join("Picture/Night1.png"), &night).unwrap();
        let fade = |keyed: i32| {
            let move_to = |y: i32, transparency: i32| {
                c(
                    MOVE_PICTURE,
                    "",
                    &[
                        19,
                        0,
                        0,
                        y,
                        0,
                        100,
                        transparency,
                        0,
                        160,
                        160,
                        200,
                        100,
                        0,
                        0,
                        20,
                        1,
                    ],
                )
            };
            vec![
                c(
                    SHOW_PICTURE,
                    "Night1",
                    &[19, 0, 0, 120, 0, 100, 100, keyed, 160, 160, 200, 100, 0, 0],
                ),
                move_to(140, 60),
                move_to(280, 60),
                move_to(280, 100),
                c(rm2k_snes_events::codes::ERASE_PICTURE, "", &[19]),
            ]
        };
        let veil = veil_for_map(&dir, &map(fade(1))).unwrap().expect("a veil");
        assert_eq!(
            (veil.transparency, veil.fades, veil.holed, veil.tone),
            (60, true, true, [160, 160, 200, 100])
        );
        // Its holes are its colour key's: without the key they are the
        // picture's own alpha, which the console cannot blend.
        assert!(veil_for_map(&dir, &map(fade(0))).unwrap().is_none());
        // And smaller than the screen it is a picture with holes.
        let mut small = rm2k_render::Picture::transparent(320, 200);
        small.put(
            10,
            10,
            &rm2k_render::Picture::filled(60, 20, [90, 90, 110, 255]),
        );
        rm2k_render::picture::write_png(&dir.join("Picture/Night1.png"), &small).unwrap();
        assert!(veil_for_map(&dir, &map(fade(1))).unwrap().is_none());

        // The Way's mist, `cloudsky`, 640x242: two copies of a 320-pixel
        // mist side by side. On map 7 at 175 %, still in the middle of the
        // screen: 896x396 on the console, more than BG3's tilemap holds, of
        // which the screen shows 256x224.
        let mut cloudsky = rm2k_render::Picture::transparent(640, 242);
        for (i, px) in cloudsky.rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % 640 % 320, i / 640);
            px.copy_from_slice(&[(x * 7 % 256) as u8, (y % 256) as u8, 128, 255]);
        }
        rm2k_render::picture::write_png(&dir.join("Picture/Mist.png"), &cloudsky).unwrap();
        // And one that does not repeat.
        let mut fog = cloudsky.clone();
        fog.rgba[0] ^= 1;
        rm2k_render::picture::write_png(&dir.join("Picture/Fog.png"), &fog).unwrap();
        let mist = |name: &str, zoom: i32, x: i32, y: i32, to: Option<(i32, i32)>| {
            let mut out = vec![c(
                SHOW_PICTURE,
                name,
                &[19, 0, x, y, 0, zoom, 70, 0, 100, 100, 100, 100, 0, 0],
            )];
            if let Some((tx, ty)) = to {
                out.push(c(
                    MOVE_PICTURE,
                    "",
                    &[
                        19, 0, tx, ty, 0, zoom, 70, 0, 100, 100, 100, 100, 0, 0, 160, 0,
                    ],
                ));
            }
            out
        };
        let mut still = veil_for_map(&dir, &map(mist("Mist", 175, 160, 120, None)))
            .unwrap()
            .expect("a veil");
        assert_eq!((still.size, still.seen), ((896, 396), (320, 86, 256, 224)));
        assert_eq!(still.repeat, Some(320));
        veil_window(&mut still);
        assert_eq!((still.zoom, still.window), (175, Some((320, 86, 256, 224))));
        // The scroll is counted from the window's corner: centred, the
        // screen starts at it.
        let Place::Veil { half, .. } = still.entry().place else {
            panic!("a veil's entry");
        };
        assert_eq!(half, (448 - 320, 198 - 86));
        // On map 29 at 250 %, slid 500 pixels left: 656 across, which the
        // tilemap does not hold. It repeats every 320 pixels, so it is drawn
        // at 200 %, where that is the tilemap's 512, one repeat from its
        // left edge, and as far down as the screen goes on it.
        let slide = |name| mist(name, 250, 500, 141, Some((0, 120)));
        let mut slid = veil_for_map(&dir, &map(slide("Mist")))
            .unwrap()
            .expect("a veil");
        assert_eq!((slid.size, slid.seen), ((1280, 565), (240, 151, 656, 243)));
        veil_window(&mut slid);
        assert_eq!(
            (slid.zoom, slid.size, slid.window),
            (200, (1024, 452), Some((0, 95, 512, 243)))
        );
        let Place::Veil { half, .. } = slid.entry().place else {
            panic!("a veil's entry");
        };
        assert_eq!(half, (512, 226 - 95));
        // One that does not repeat stays whole, and Wally says why.
        let mut fog = veil_for_map(&dir, &map(slide("Fog")))
            .unwrap()
            .expect("a veil");
        assert_eq!(fog.repeat, None);
        veil_window(&mut fog);
        assert_eq!((fog.zoom, fog.window), (250, None));
        // And one the tilemap holds whole is drawn whole.
        let mut whole = veil_for_map(&dir, &map(mist("Mist", 100, 160, 120, None)))
            .unwrap()
            .expect("a veil");
        veil_window(&mut whole);
        assert_eq!((whole.size, whole.window), ((512, 226), None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_pictures_over_black_are_the_ones_after_a_black_tint_in_their_page() {
        use crate::game::{Command, Event, Page};
        let c = |code: i32, string: &str, parameters: &[i32]| Command {
            code,
            indent: 0,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        };
        let show = |name: &str, by_variable: i32| {
            c(
                SHOW_PICTURE,
                name,
                &[
                    20,
                    by_variable,
                    160,
                    120,
                    0,
                    100,
                    100,
                    1,
                    100,
                    100,
                    100,
                    100,
                    0,
                    0,
                ],
            )
        };
        let page = |commands: Vec<Command>| Page {
            id: 1,
            character_name: String::new(),
            dump_name: String::new(),
            character_index: 0,
            direction: 2,
            pattern: 1,
            layer: 0,
            animation_type: 0,
            translucent: false,
            trigger: 0,
            commands,
            switches_off: Vec::new(),
            switches_on: Vec::new(),
        };
        let black = c(TINT_SCREEN, "", &[0, 0, 0, 100, 50, 1]);
        let map = GameMap {
            id: 72,
            chipset_id: 1,
            width: 20,
            height: 15,
            scroll_type: 0,
            events: vec![Event {
                id: 4,
                x: 0,
                y: 0,
                pages: vec![
                    page(vec![
                        show("Before", 0),
                        black.clone(),
                        show("Quote1", 0),
                        show("quote2", 0),
                        c(TINT_SCREEN, "", &[100, 100, 100, 100, 50, 1]),
                        show("After", 0),
                    ]),
                    page(vec![black, show("Placed", 1)]),
                ],
            }],
            twins: Vec::new(),
        };
        let found = over_black(&map);
        assert_eq!(
            found,
            BTreeSet::from([(20, "quote1".to_string()), (20, "quote2".to_string())])
        );
        let key = Key::from(PictureKey {
            number: 20,
            name: "QUOTE1".into(),
            ..PictureKey::default()
        });
        assert!(shown_in(&key, &found));
    }

    /// Desert Nightmare's map 11, shrunk: the dog runs as picture 1 with the
    /// map by variables 14 and 15, and the hit one is shown by the same ones
    /// with the screen. Another number by other variables, or the map
    /// bigger than RM2k's screen, or looping, and it is not.
    #[test]
    fn a_screen_picture_by_the_variables_of_one_with_the_map_goes_with_it() {
        use crate::game::{Command, Event, Page};
        let show = |number: i32, name: &str, vars: (i32, i32), with_map: bool| Command {
            code: SHOW_PICTURE,
            indent: 0,
            string: name.to_string(),
            parameters: vec![
                number,
                1,
                vars.0,
                vars.1,
                i32::from(with_map),
                100,
                0,
                1,
                100,
                100,
                100,
                100,
                0,
                0,
            ],
        };
        let map = |width: i32, scroll_type: i32, commands: Vec<Command>| GameMap {
            id: 11,
            chipset_id: 1,
            width,
            height: 15,
            scroll_type,
            events: vec![Event {
                id: 80,
                x: 0,
                y: 0,
                pages: vec![Page {
                    id: 1,
                    character_name: String::new(),
                    dump_name: String::new(),
                    character_index: 0,
                    direction: 2,
                    pattern: 1,
                    layer: 0,
                    animation_type: 0,
                    translucent: false,
                    trigger: 3,
                    commands,
                    switches_off: Vec::new(),
                    switches_on: Vec::new(),
                }],
            }],
            twins: Vec::new(),
        };
        let dog = || {
            vec![
                show(1, "Hund_Animation1", (14, 15), true),
                show(1, "Hund_Animation4", (14, 15), false),
                show(3, "Selector", (14, 15), false),
                show(1, "Elsewhere", (16, 17), false),
            ]
        };
        let found = screen_on_map(&map(20, 0, dog()));
        assert_eq!(found, BTreeSet::from([(1, "hund_animation4".to_string())]));
        let key = Key::from(PictureKey {
            number: 1,
            name: "Hund_Animation4".into(),
            by_variable: true,
            ..PictureKey::default()
        });
        assert!(screen_on_map_in(&key, &found));
        assert!(screen_on_map(&map(21, 0, dog())).is_empty());
        assert!(screen_on_map(&map(20, 3, dog())).is_empty());
        // Shown by other variables too, it is not: it would land apart.
        let mut twice = dog();
        twice.push(show(1, "Hund_Animation4", (16, 17), false));
        assert!(screen_on_map(&map(20, 0, twice)).is_empty());
    }

    /// Zounds' map 190, shrunk: the frame shown once, still, over the
    /// panorama; a selector at half transparency; a picture moved; and one
    /// shown twice, the second time toned.
    #[test]
    fn the_pictures_still_over_a_panorama_are_shown_untouched_and_never_moved() {
        use crate::game::{Command, Event, Page};
        let c = |code: i32, string: &str, parameters: &[i32]| Command {
            code,
            indent: 0,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        };
        // Number, by variable, place, with the map, zoom, transparency,
        // transparent colour, tone, effect, and 2003's tail: the bottom's
        // transparency at 14.
        let show = |number: i32, name: &str, transparency: i32, red: i32| {
            c(
                SHOW_PICTURE,
                name,
                &[
                    number,
                    0,
                    160,
                    120,
                    0,
                    100,
                    transparency,
                    1,
                    red,
                    100,
                    100,
                    100,
                    0,
                    0,
                    transparency,
                    68,
                ],
            )
        };
        let page = |commands: Vec<Command>| Page {
            id: 1,
            character_name: String::new(),
            dump_name: String::new(),
            character_index: 0,
            direction: 2,
            pattern: 1,
            layer: 0,
            animation_type: 0,
            translucent: false,
            trigger: 0,
            commands,
            switches_off: Vec::new(),
            switches_on: Vec::new(),
        };
        let map = |commands: Vec<Command>| GameMap {
            id: 190,
            chipset_id: 1,
            width: 20,
            height: 15,
            scroll_type: 0,
            events: vec![Event {
                id: 1,
                x: 0,
                y: 0,
                pages: vec![page(commands)],
            }],
            twins: Vec::new(),
        };
        let screen = map(vec![
            show(48, "Box", 0, 100),
            show(49, "Bright", 50, 100),
            show(30, "Moved", 0, 100),
            c(
                MOVE_PICTURE,
                "",
                &[30, 0, 0, 0, 100, 0, 100, 100, 100, 100, 0, 0, 10, 0],
            ),
            show(31, "Toned", 0, 100),
            show(31, "Toned", 0, 50),
        ]);
        assert_eq!(
            still_over(&screen),
            BTreeSet::from([(48, "box".to_string())])
        );
        // A map that swaps its panorama shows none of them over it.
        let swapped = map(vec![
            show(48, "Box", 0, 100),
            c(CHANGE_PBG, "Other", &[0, 0, 0, 0, 0, 0]),
        ]);
        assert!(still_over(&swapped).is_empty());
    }

    #[test]
    fn a_frame_s_edges_and_a_line_of_text_go_as_cells_and_a_band_whole() {
        // Cells are numbered row by row, four to a row.
        let row = |r: usize| -> Vec<usize> { (0..4).map(|c| 4 * r + c).collect() };
        // Four or fewer, as always.
        assert!(as_cells(&[0, 5, 10, 15], SMALL_CELLS));
        // A frame's top and bottom edge: rows 0 and 3, eight cells.
        assert!(as_cells(&[row(0), row(3)].concat(), SMALL_CELLS));
        // A line of text over two rows, not all of them drawn.
        assert!(as_cells(&[1, 2, 3, 5, 6, 7], SMALL_CELLS));
        // Two whole rows side by side: one 32x32 costs the same slivers.
        assert!(!as_cells(&[row(1), row(2)].concat(), SMALL_CELLS));
        // Three rows, or more than eight cells: a block.
        assert!(!as_cells(&[0, 4, 8, 12, 1], SMALL_CELLS));
        assert!(!as_cells(&[row(0), row(3), vec![5]].concat(), SMALL_CELLS));
    }

    #[test]
    fn a_title_is_cut_where_it_falls_best_and_draws_the_same() {
        // A line of text 100 wide and 20 tall at (14, 23): from its corner
        // it takes both sides of a row of blocks, thin ones that go as
        // cells, and where it falls best four blocks.
        let inked: Vec<(usize, usize, i64)> = (14..114)
            .flat_map(|x| (23..43).map(move |y| (x, y, 1 + ((x * 7 + y * 3) % 5) as i64)))
            .collect();
        let info = info(256, 224, vec![[0, 0, 0]; 6], &inked);
        let corner = Bank::default().cut(&info, FROM_ITS_CORNER);
        assert!(corner.len() > SPARSE_OBJECTS, "{} objects", corner.len());
        let found = grids(&info, 1);
        let grid = fit_grids(&[(&info, found.clone())])[0];
        assert!(found.contains(&grid));
        let mut bank = Bank::default();
        let cut = bank.cut(&info, grid);
        assert!(cut.len() < corner.len());
        assert!(widest(&cut) <= widest(&corner));
        // Every piece within the corner, and all of them the picture, each
        // pixel drawn by one alone.
        let mut drawn: Vec<(usize, usize, i64)> = Vec::new();
        for &(dx, dy, piece) in &cut {
            assert!(dx >= 0 && dy >= 0);
            let cells = match piece {
                Piece::Block(b) => bank.blocks[b].clone(),
                Piece::Cell(c) => vec![bank.cells[c].clone()],
            };
            for (k, cell) in cells.iter().enumerate() {
                let k = k as i64;
                for (n, &v) in cell.iter().enumerate().filter(|(_, &v)| v != 0) {
                    let n = n as i64;
                    let x = dx + k % OBJ_SIDE * 8 + n % 8;
                    let y = dy + k / OBJ_SIDE * 8 + n / 8;
                    drawn.push((x as usize, y as usize, v));
                }
            }
        }
        drawn.sort_unstable();
        let mut all = inked;
        all.sort_unstable();
        assert_eq!(drawn, all);
        // Copies share their tiles and not their objects: as many as fit
        // the console's leave none for the rest.
        assert!(grids(&info, COPIES_OBJECTS).is_empty());
    }

    #[test]
    fn a_picture_over_a_black_one_is_not_over_the_map() {
        use crate::game::{Command, Event, Page};
        let command = |code: i32, parameters: &[i32], name: &str| Command {
            code,
            indent: 0,
            string: name.to_string(),
            parameters: parameters.to_vec(),
        };
        let dir = std::env::temp_dir().join(format!("over-black-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Picture")).unwrap();
        for (name, color) in [("Black", [0, 0, 0, 255]), ("Photo", [9, 0, 0, 255])] {
            let art = rm2k_render::Picture::filled(320, 240, color);
            rm2k_render::picture::write_png(&dir.join(format!("Picture/{name}.png")), &art)
                .unwrap();
        }
        let show = |n: i32, name: &str, transparency: i32| {
            command(
                SHOW_PICTURE,
                &[
                    n,
                    0,
                    160,
                    120,
                    0,
                    100,
                    transparency,
                    0,
                    100,
                    100,
                    100,
                    100,
                    0,
                    0,
                ],
                name,
            )
        };
        let fade = |n: i32, transparency: i32| {
            command(
                MOVE_PICTURE,
                &[
                    n,
                    0,
                    160,
                    120,
                    0,
                    100,
                    transparency,
                    0,
                    100,
                    100,
                    100,
                    100,
                    0,
                    0,
                    10,
                    1,
                ],
                "",
            )
        };
        let commands = vec![
            show(1, "Photo", 0),
            show(3, "OverThePhoto", 0),
            show(2, "Black", 100),
            show(4, "Before", 0),
            fade(2, 0),
            show(1, "Under", 0),
            show(4, "Over", 100),
            fade(2, 100),
            show(4, "After", 0),
            show(2, "Black", 0),
            command(ERASE_PICTURE, &[2], ""),
            show(4, "Erased", 0),
        ];
        let map = GameMap {
            id: 6,
            chipset_id: 1,
            width: 20,
            height: 15,
            scroll_type: 0,
            twins: Vec::new(),
            events: vec![Event {
                id: 1,
                x: 0,
                y: 0,
                pages: vec![Page {
                    id: 1,
                    character_name: String::new(),
                    dump_name: String::new(),
                    character_index: 0,
                    direction: 2,
                    pattern: 1,
                    layer: 0,
                    animation_type: 0,
                    translucent: false,
                    trigger: 0,
                    commands,
                    switches_on: Vec::new(),
                    switches_off: Vec::new(),
                }],
            }],
        };
        let over = over_a_black_picture(&dir, &map).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(over, BTreeSet::from([(4, "over".to_string())]));
    }

    #[test]
    fn the_cropped_pictures_are_found_without_minding_case() {
        let cropped = Cropped::read(&project("cropped_pictures = { PhotoA = [8, 16] }")).unwrap();
        assert_eq!(cropped.of("photoa"), Some((8, 16)));
        assert_eq!(cropped.of("PHOTOA"), Some((8, 16)));
        assert_eq!(cropped.of("PhotoB"), None);
        assert!(Cropped::read(&project("cropped_pictures = {}"))
            .unwrap()
            .of("PhotoA")
            .is_none());
    }

    #[test]
    fn the_pictures_drawn_for_the_console_are_named_and_optional() {
        let p = project("cropped_pictures = {}\nconsole_pictures = [\"MenuA\"]");
        let cropped = Cropped::read(&p).unwrap();
        assert!(cropped.for_console("menua"));
        assert!(!cropped.for_console("MenuB"));
        // Without the list, none: the projects that predate it.
        let none = Cropped::read(&project("cropped_pictures = {}")).unwrap();
        assert!(!none.for_console("MenuA"));
    }

    #[test]
    fn a_crop_is_two_numbers_and_a_missing_table_crops_none() {
        for bad in [
            "{ PhotoA = [8] }",
            "{ PhotoA = [8, \"16\"] }",
            "{ PhotoA = 8 }",
        ] {
            let e = Cropped::read(&project(&format!("cropped_pictures = {bad}"))).unwrap_err();
            assert!(
                e.to_string().contains("graphics.cropped_pictures.PhotoA"),
                "{e}"
            );
        }
        // Missing, it is none: since 2026-12-20 no project writes it empty.
        let none = Cropped::read(&project("opaque = []")).unwrap();
        assert!(none.crops.is_empty());
    }

    #[test]
    fn a_layer_has_a_texture_only_on_the_maps_that_zoom_it() {
        // The same photo on three maps: still on the first, zoomed on the
        // second; and another one, still, on the third.
        let key = |name: &str| {
            Key::from(PictureKey {
                number: 20,
                name: name.into(),
                zoom: 100,
                transparent_color: true,
                ..PictureKey::default()
            })
        };
        let layer = |texture: bool| BigLayer {
            drawn: rm2k_snes_images::request::Layer {
                top: 0,
                rows: 1,
                columns: 1,
                wider: false,
                tile_count: 1,
                tiles: vec![0],
                tilemap: Vec::new(),
                palettes: Vec::new(),
                mode7: texture.then(|| rm2k_snes_images::request::LayerTexture {
                    tile_count: 1,
                    tiles: vec![0],
                    map: Vec::new(),
                    distinct: 1,
                    center: (160, 120),
                }),
                fed: Vec::new(),
            },
            center: [160, 120],
            half: [8, 8],
            under: None,
            hole: None,
            dims: false,
            keeps_objects: false,
            pieces: None,
        };
        let still = [Big {
            key: key("Photo"),
            layer: layer(false),
        }];
        let zoomed = [Big {
            key: key("Photo"),
            layer: layer(true),
        }];
        let other = [Big {
            key: key("Other"),
            layer: layer(false),
        }];
        let (layers, tables) = number_big(&[&still, &zoomed, &other, &still]);
        assert_eq!(layers.len(), 3);
        let textured = |l: &BigLayer| l.drawn.mode7.is_some();
        assert!(!textured(&layers[0]) && textured(&layers[1]) && !textured(&layers[2]));
        // Desert Nightmare's black screen, which one map zooms: shown still
        // with the texture, it hid the window of every message over it.
        let place = |p: &Picture| match p.place {
            Place::Background { image, texture, .. } => (image, texture),
            _ => panic!("a big picture in another plane: {p:?}"),
        };
        assert_eq!(
            place(&tables[0][0]),
            (0, false),
            "the map that shows it still goes without the texture"
        );
        assert_eq!(place(&tables[1][0]), (1, true));
        assert!(!place(&tables[2][0]).1);
        assert_eq!(
            place(&tables[3][0]).0,
            0,
            "and the still one is a single layer"
        );
        // Which moves zoom: another size than the one shown, under its number.
        let zooms = [(20, 100), (3, 0)];
        assert!(!moved_to_another_size(&key("Photo"), &zooms));
        assert!(moved_to_another_size(&key("Photo"), &[(20, 0)]));
    }

    #[test]
    fn every_layer_that_leaves_the_sprite_bank_alone_keeps_the_small_pictures() {
        // A Blurred Line's tutorial, 331 tiles and over no panorama; Desert
        // Nightmare's town map, 705, from word $1000; one of 769, past even
        // that; and one with a texture, in VRAM's upper half.
        let layer = |tiles: usize, texture: bool| BigLayer {
            drawn: rm2k_snes_images::request::Layer {
                top: 0,
                rows: 1,
                columns: 1,
                wider: false,
                tile_count: tiles,
                tiles: vec![0],
                tilemap: Vec::new(),
                palettes: Vec::new(),
                mode7: texture.then(|| rm2k_snes_images::request::LayerTexture {
                    tile_count: 1,
                    tiles: vec![0],
                    map: Vec::new(),
                    distinct: 1,
                    center: (160, 120),
                }),
                fed: Vec::new(),
            },
            center: [160, 120],
            half: [8, 8],
            under: None,
            hole: None,
            dims: false,
            keeps_objects: false,
            pieces: None,
        };
        let mut layers = [
            layer(331, false),
            layer(705, false),
            layer(BIG_KEEP_TILES as usize, false),
            layer(BIG_KEEP_TILES as usize + 1, false),
            layer(1, true),
        ];
        keep_objects(&mut layers);
        let kept: Vec<bool> = layers.iter().map(|l| l.keeps_objects).collect();
        assert_eq!(kept, [true, true, true, false, false]);
    }

    #[test]
    fn a_big_picture_cut_by_the_sides_is_drawn_where_a_move_leaves_it_whole() {
        // Vampires Dawn's Alaine, 119 wide, shown at x 0 —half off the left
        // edge—, moved to 160 and then out to 320, under number 1.
        let alaine = Key::from(PictureKey {
            number: 1,
            name: "alaine".into(),
            zoom: 100,
            at: Some((0, 80)),
            ..PictureKey::default()
        });
        let slides = [(1, 160), (1, 320), (2, 100)];
        assert_eq!(slid_center(&alaine, 0, 119, &slides), 160);
        // Of two that leave it whole, the nearest; and none, where it is.
        assert_eq!(slid_center(&alaine, 0, 119, &[(1, 220), (1, 100)]), 100);
        assert_eq!(slid_center(&alaine, 0, 119, &[(1, 300), (2, 160)]), 0);
        // One whole where it is shown stays there, wherever it goes.
        let whole = Key::from(PictureKey {
            at: Some((100, 70)),
            ..alaine.key.clone()
        });
        assert_eq!(slid_center(&whole, 100, 119, &slides), 100);
        // As wide as the screen it is whole at the middle alone: Desert
        // Nightmare's sandstorm, 320 wide, shown at -160 and at 160.
        assert_eq!(slid_center(&alaine, -160, 320, &[(1, 0), (1, 160)]), 160);
    }

    #[test]
    fn a_big_picture_shown_outside_and_moved_in_is_said() {
        // The Longing Ribbon's credits, 320x939, shown at (160, 720) and
        // moved up under number 1.
        let credits = |at: (i32, i32)| Big {
            key: Key::from(PictureKey {
                number: 1,
                name: "CreditsFull".into(),
                zoom: 100,
                at: Some(at),
                ..PictureKey::default()
            }),
            layer: BigLayer {
                drawn: rm2k_snes_images::request::Layer {
                    top: 0,
                    rows: 1,
                    columns: 1,
                    wider: false,
                    tile_count: 1,
                    tiles: vec![0],
                    tilemap: Vec::new(),
                    palettes: Vec::new(),
                    mode7: None,
                    fed: Vec::new(),
                },
                center: [at.0.into(), at.1.into()],
                half: [160, 469],
                under: None,
                hole: None,
                dims: false,
                keeps_objects: false,
                pieces: None,
            },
        };
        let below = [credits((160, 720))];
        assert!(lost_outside(&below, &[(1, 160)], "map 40")
            .is_some_and(|line| line.contains("map 40") && line.contains("CreditsFull")));
        // Never moved, it is not seen in RM2k either; and one with a line on
        // the screen is drawn, what there is of it.
        assert_eq!(lost_outside(&below, &[(2, 160)], "map 40"), None);
        assert_eq!(
            lost_outside(&[credits((160, 700))], &[(1, 160)], "map 40"),
            None
        );
    }

    #[test]
    fn a_zoom_rounds_and_never_gives_zero() {
        assert_eq!(zoomed(233, 100), 233);
        assert_eq!(zoomed(10, 55), 6);
        assert_eq!(zoomed(1, 10), 1);
    }

    #[test]
    fn a_row_of_blocks_fits_four_objects() {
        assert_eq!(block_tile(0), 0);
        assert_eq!(block_tile(1), 4);
        assert_eq!(block_tile(3), 12);
        assert_eq!(block_tile(4), 64);
        assert_eq!(block_tile(5), 68);
    }

    /// A shadow's rows: each from its first drawn pixel to its last, an
    /// empty one past its right edge, and the worst row's stretches counted
    /// for the log, whatever colour each pixel is.
    #[test]
    fn a_shadow_is_a_stretch_a_line() {
        let three = info(
            4,
            3,
            vec![[0, 0, 0], [9, 9, 9]],
            &[(1, 0, 1), (2, 0, 2), (0, 2, 1), (2, 2, 1)],
        );
        let (spans, most) = shadow_spans(&three).unwrap();
        assert_eq!(spans, vec![[1, 2], [255, 0], [0, 2]]);
        assert_eq!(most, 2);
        let tall = info(4, SHADOW_ROWS_MAX as i64 + 1, vec![[0, 0, 0]], &[]);
        assert!(shadow_spans(&tall).unwrap_err().contains("lines"));
        let wide = info(WIDTH + 1, 2, vec![[0, 0, 0]], &[]);
        assert!(shadow_spans(&wide).unwrap_err().contains("wide"));
    }

    /// `[graphics] shadow_pictures`, by name without minding case, and none
    /// without the key.
    #[test]
    fn the_shadows_are_found_without_minding_case() {
        let p = project("cropped_pictures = {}\nshadow_pictures = [\"HoverShadow\"]");
        let c = Cropped::read(&p).unwrap();
        assert!(c.shadow("hovershadow") && !c.shadow("hovertram1"));
        let none = Cropped::read(&project("cropped_pictures = {}")).unwrap();
        assert!(!none.shadow("hovershadow"));
    }

    fn info(
        width: i64,
        height: i64,
        palette: Vec<[u8; 3]>,
        drawn: &[(usize, usize, i64)],
    ) -> Converted {
        let mut indices = vec![vec![0i64; width as usize]; height as usize];
        for &(x, y, v) in drawn {
            indices[y][x] = v;
        }
        Converted {
            x: 0,
            y: 0,
            width,
            height,
            half: (width / 2, height / 2),
            palette,
            indices,
            asked: images::asked_picture(
                Path::new("/nowhere"),
                false,
                0,
                0,
                0,
                COLORS,
                100,
                false,
                false,
            ),
        }
    }

    #[test]
    fn a_sparse_block_goes_as_cells_and_a_full_one_whole() {
        // 40x8: the first block has one cell drawn, the second (from x = 32)
        // one too; and a 32x32 with all sixteen.
        let sparse = info(40, 8, vec![[0, 0, 0], [8, 8, 8]], &[(0, 0, 1), (39, 7, 2)]);
        let full: Vec<(usize, usize, i64)> = (0..32)
            .flat_map(|y| (0..32).map(move |x| (x, y, 1)))
            .collect();
        let full = info(32, 32, vec![[0, 0, 0]], &full);
        let mut bank = Bank::default();
        let cut = bank.cut(&sparse, FROM_ITS_CORNER);
        assert_eq!(cut, [(0, 0, Piece::Cell(0)), (32, 0, Piece::Cell(1))]);
        assert_eq!(bank.cut(&full, FROM_ITS_CORNER), [(0, 0, Piece::Block(0))]);
        // The same picture again takes no tiles of its own.
        assert_eq!(bank.cut(&sparse, FROM_ITS_CORNER), cut);
        assert_eq!((bank.blocks.len(), bank.cells.len()), (1, 2));
        // The two cells go right of the block, in its row of the grid; the
        // block reserves its whole row of blocks.
        assert_eq!(bank.cell_tiles(), [4, 5]);
        let (tiles, end) = bank.tiles();
        assert_eq!(tiles.len(), 16 + 2);
        assert_eq!(end, BLOCK_ROW);
        assert_eq!(bank.word(Piece::Cell(1), &bank.cell_tiles()), 5 | SMALL_BIT);
        assert_eq!(bank.word(Piece::Block(0), &bank.cell_tiles()), 0);
        // What falls past the image is transparent.
        assert_eq!(bank.cells[1][63], 2);
        assert!(fits(&sparse));
    }

    #[test]
    fn the_widest_line_counts_four_slivers_a_block_and_one_a_cell() {
        // Two blocks side by side, and under the second one a cell: the
        // blocks' lines take eight, the cell's line one.
        let cut = [
            (0, 0, Piece::Block(0)),
            (32, 0, Piece::Block(1)),
            (40, 32, Piece::Cell(0)),
        ];
        assert_eq!(widest(&cut), 8);
        // A cell on a block's lines adds to them.
        assert_eq!(
            widest(&[(0, 0, Piece::Block(0)), (64, 24, Piece::Cell(0))]),
            5
        );
        assert_eq!(widest(&[]), 0);
    }

    #[test]
    fn a_band_is_cut_on_the_screen_s_grid() {
        // 16x9 at (4, 3): one pixel at its corner and one at its far
        // corner. On the screen's grid the first is in cell (0, 0), the
        // second, at (19, 11), in cell (2, 1).
        let mut picture = info(16, 9, vec![[0, 0, 0]], &[(0, 0, 1), (15, 8, 1)]);
        picture.x = 4;
        picture.y = 3;
        let mut bank = Bank::default();
        let cut = bank.cut_band(&picture);
        assert_eq!(cut, [(0, 0, Piece::Cell(0)), (2, 1, Piece::Cell(1))]);
        // The first pixel lands at (4, 3) of its cell, the second at (3, 3).
        assert_eq!(bank.cells[0][3 * 8 + 4], 1);
        assert_eq!(bank.cells[1][3 * 8 + 3], 1);
        // Off the screen's left edge: what is past it is left out.
        picture.x = -12;
        assert_eq!(Bank::default().cut_band(&picture), [(0, 1, Piece::Cell(0))]);
    }

    #[test]
    fn a_band_inks_as_many_cells_as_a_byte_counts() {
        let row = |cells: i64, row: i64| (0..cells).map(move |c| (c, row, Piece::Cell(0)));
        let of = |rows: i64| (0..rows).flat_map(|r| row(32, r)).collect::<Vec<_>>();
        assert!(!band_holds(&[]));
        assert!(band_holds(&of(7)), "224 cells");
        assert!(!band_holds(&of(8)), "256");
        // And no more rows than the window's tilemap leaves.
        assert!(band_holds(&[
            (0, 0, Piece::Cell(0)),
            (0, 11, Piece::Cell(0))
        ]));
        assert!(!band_holds(&[
            (0, 0, Piece::Cell(0)),
            (0, 12, Piece::Cell(0))
        ]));
    }

    #[test]
    fn a_band_is_a_picture_placed_by_constants_never_moved_nor_talked_over() {
        use crate::game::Command;
        let c = |code: i32, parameters: &[i32]| Command {
            code,
            indent: 0,
            string: String::new(),
            parameters: parameters.to_vec(),
        };
        let key = |number: i32| Key {
            key: PictureKey {
                number,
                name: "Title".into(),
                zoom: 100,
                transparent_color: true,
                map_fixed: false,
                by_variable: false,
                at: Some((160, 120)),
            },
            ..Key::default()
        };
        let fades = [
            c(SHOW_PICTURE, &[20, 0, 160, 120, 0, 100, 100]),
            // Only its transparency: it stays where it is.
            c(MOVE_PICTURE, &[20, 0, 160, 120, 0, 100, 0]),
            c(ERASE_PICTURE, &[20]),
            // A message after it is erased says nothing of it.
            c(SHOW_MESSAGE, &[]),
            c(SHOW_PICTURE, &[5, 0, 160, 120, 0, 100, 0]),
            c(SHOW_MESSAGE, &[]),
            c(MOVE_PICTURE, &[7, 0, 100, 120, 0, 100, 0]),
        ];
        let bands = Bands::scan([&fades[..]]);
        assert!(bands.allows(&key(20)));
        assert!(!bands.allows(&key(5)), "a message while it is up");
        assert!(!bands.allows(&key(7)), "moved elsewhere");
        let mut zoomed = key(20);
        zoomed.key.zoom = 50;
        assert!(!bands.allows(&zoomed));
        let mut by_variables = key(20);
        by_variables.key.at = None;
        by_variables.key.by_variable = true;
        assert!(!bands.allows(&by_variables));
    }

    #[test]
    fn a_band_takes_a_free_background_palette_or_the_window_s() {
        use rm2k_snes_mapdata::vram::LAYOUTS;
        let layout = |name: &str| LAYOUTS.iter().find(|l| l.name == name).unwrap();
        let band = || PictureImage {
            half: [120, 18],
            objects: vec![[1, 12, SMALL_BIT | 3]],
            palette: vec![[31, 0, 0]],
            palette_index: 0,
            behind_map: false,
            mask: false,
            band: Some([12, 1]),
            lent: false,
            number: 1,
            shadow: None,
            turn: None,
        };
        // The window to 16, the map's colours 40 of them, the layer above
        // from palette 6: palette 4 is free. BG2 at $6000 reaches the
        // sprites at $0000 from its tile 512.
        let window = layout("WINDOW");
        let mut images = [band()];
        band_words(&mut images, 64, window, colors(40, 6 * 16 - 16, 6), "map 1").unwrap();
        let tile = (i64::from(window.sprites.base) + 16 * 67 - i64::from(window.above.base))
            .rem_euclid(0x8000)
            / 16;
        assert_eq!(images[0].objects[0][2], tile | 4 << 10 | BAND_PRIORITY);
        assert_eq!(images[0].palette_index, 4);
        // No free one: palette 0, if the window leaves it whole.
        let mut images = [band()];
        band_words(&mut images, 64, window, colors(96, 7 * 16 - 16, 7), "map 1").unwrap();
        assert_eq!(images[0].palette_index, 0);
        // Not even that: a window that ends at 13 keeps the conversion from
        // going on.
        let mut images = [band()];
        assert!(band_words(&mut images, 64, window, colors(99, 7 * 16 - 13, 7), "map 1").is_err());
    }

    #[test]
    fn cells_without_blocks_start_at_the_base_and_four_blocks_leave_no_gap() {
        let mut bank = Bank {
            blocks: vec![Vec::new(); 4],
            cells: vec![Vec::new(); 2],
        };
        assert_eq!(bank.cell_tiles(), [BLOCK_ROW, BLOCK_ROW + 1]);
        bank.blocks.clear();
        assert_eq!(bank.cell_tiles(), [0, 1]);
    }

    /// A map's background for [`band_words`]: its colours, its budget and
    /// the layer above's first palette.
    fn colors(used: i64, budget: i64, above_first: i64) -> BandColors {
        BandColors {
            used,
            budget,
            above_first,
            shades: false,
        }
    }
}
