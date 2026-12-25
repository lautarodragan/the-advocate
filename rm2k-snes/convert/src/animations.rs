//! The battle animations drawn over the map: which ones the cartridge
//! carries, for which rooms, and their drawings as they end up in VRAM.
//!
//! **The drawing is `rm2k-snes-images`'**, its `animation`: RM2k's part —which
//! cells each frame has, cut from the sheet, zoomed, faded, and where they
//! go— and the port's after it: toning each cell with the console's tint,
//! stacking them, cutting each frame to what it draws and that into
//! objects, in rows of blocks, and shrinking the whole for a room that
//! does not hold it. What is here is which animations, which rooms, and
//! their bytes.
//!
//! **A room is how many rows of blocks a map has for the animation, and
//! how many entries of its palette** —[`Room`]—: the row
//! Wally reserves in its sprite bank —[`TILES`], which is all Wally
//! knows of this— and the ones past the bank that nothing else draws
//! from, which `rm2k_snes_mapdata::record::animation_rooms` counts once
//! every map is converted. An animation is converted for every room some
//! map of the cartridge has, and the versions that come out the same are
//! one: the ones that fit a row are the same everywhere. What is lost is
//! declared in `divergences/the-shrunk-battle-animation.md` in the book.

use crate::bytecode;
use crate::fail::Result;
use crate::game::{Animation, Command, Game};
use crate::images;
use rm2k_project::Project;
use rm2k_snes_bytecode::events::OP_ANIMATION;
use rm2k_snes_events::codes::SHOW_BATTLE_ANIMATION;
use rm2k_snes_images::animation::{Converted, Drawing, Version, GRID, ROW_TILES};
use rm2k_snes_mapdata::engine::ANIM_TARGET_GLOBAL;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A room: how many rows of blocks a map has for the animations, and how
/// many entries of its palette are theirs —all [`COLORS`], but on a map
/// where they share it: `Animation::colors` in Wally's answer—.
pub type Room = (usize, usize);

/// An animation as the cartridge's commands show it: its RM2k number, and
/// whether `global` —the same drawing at each point of a grid fixed to the
/// map— or once. The two are drawn from versions of their own: one with
/// `screen` scope shown once has nothing past the screen's edge, and a
/// `global` one shows it from the next point of the grid.
pub type Shown = (i32, bool);

/// One row of blocks: what a map's bank keeps for the animations.
pub const TILES: i64 = ROW_TILES as i64;
pub const COLORS: i64 = 15;
/// `character_height` of `BattleAnimationMap::DrawSingle`.
pub const CHARACTER_HEIGHT: i64 = 24;
pub const SCREEN: (i64, i64) = (256, 224);
/// `Animation::Position`, which shifts the animation from the target.
pub const POS_TOP: i32 = 0;
pub const POS_BOTTOM: i32 = 2;
/// `Animation::Scope_screen`.
pub const SCOPE_SCREEN: i32 = 1;
/// The alpha from which a pixel is drawn: half, rounding up.
pub const ALPHA_MIN: i64 = 128;

/// An animation converted for the cartridge's rooms.
#[derive(Debug, Clone)]
pub struct Info {
    pub converted: Converted,
    pub scope: i32,
    pub position: i32,
}

/// The animations asked about so far.
pub struct Animations {
    /// Whether each draws anything, by number.
    draws: BTreeMap<i32, bool>,
    search_dirs: Vec<PathBuf>,
    dump: PathBuf,
}

impl Animations {
    pub fn new(search_dirs: &[PathBuf], dump: &Path) -> Animations {
        Animations {
            draws: BTreeMap::new(),
            search_dirs: search_dirs.to_vec(),
            dump: dump.to_path_buf(),
        }
    }

    /// The path of an animation's `Battle` sheet, or None if it has none or
    /// it is not there.
    fn sheet_file(&self, anim: &crate::game::Animation) -> Option<PathBuf> {
        if anim.sheet.is_empty() {
            return None;
        }
        let folder = if anim.large { "Battle2" } else { "Battle" };
        crate::resources::find(&self.search_dirs, folder, &anim.sheet, &[".png", ".bmp"])
    }

    /// The animations of `shown` that have a sheet, converted for
    /// `rooms` with a single call to the stage; None for one of which
    /// nothing is drawn.
    fn ask(
        &self,
        game: &Game,
        shown: &[Shown],
        rooms: &[Room],
    ) -> Result<Vec<(Shown, Option<Info>)>> {
        let wanted: Vec<(Shown, &crate::game::Animation, PathBuf)> = shown
            .iter()
            .filter_map(|one| {
                let anim = game.db.animations.get(&one.0)?;
                Some((*one, anim, self.sheet_file(anim)?))
            })
            .collect();
        let answers = images::animations(
            COLORS,
            ALPHA_MIN,
            SCREEN,
            rooms,
            &wanted
                .iter()
                .map(|((n, global), _, s)| (*n, *global, s.clone()))
                .collect::<Vec<_>>(),
            &self.dump,
        )?;
        Ok(wanted
            .into_iter()
            .zip(answers)
            .map(|((one, anim, _), a)| {
                let info = a.map(|converted| Info {
                    converted,
                    scope: anim.scope,
                    position: anim.position,
                });
                (one, info)
            })
            .collect())
    }

    /// The animations `shown` that draw something, converted for each
    /// of `rooms`.
    pub fn for_rooms(
        &self,
        game: &Game,
        shown: &[Shown],
        rooms: &[Room],
    ) -> Result<BTreeMap<Shown, Info>> {
        Ok(self
            .ask(game, shown, rooms)?
            .into_iter()
            .filter_map(|(n, info)| info.map(|i| (n, i)))
            .collect())
    }

    /// Whether some page of a map can draw a battle animation. It is
    /// looked at on the raw commands and not on the compiled bytecode, and
    /// on purpose: the VRAM has to be reserved when converting the map and
    /// the pages are compiled afterwards. A superset: a page that in the
    /// end does not compile leaves its row reserved and unused, and it has
    /// to be so, because a bytecode that showed an animation the map did
    /// not reserve would write over a character's tiles. `numbers` are the
    /// ones [`shown_by`] found in its commands. It is asked for no room:
    /// the rooms are known only once the maps are converted.
    pub fn map_shows_animation(&mut self, game: &Game, numbers: &[i32]) -> Result<bool> {
        // As `global`, which drops nothing: it draws if any use of it does.
        let new: Vec<Shown> = numbers
            .iter()
            .filter(|n| !self.draws.contains_key(n))
            .map(|n| (*n, true))
            .collect();
        let asked = self.ask(game, &new, &[])?;
        for (n, _) in new {
            let draws = (asked.iter()).any(|((k, _), info)| *k == n && info.is_some());
            self.draws.insert(n, draws);
        }
        Ok(numbers.iter().any(|n| self.draws[n]))
    }
}

/// The rows of blocks a drawing can take and still be on the screen on its
/// frame: one row goes up a vblank, and RM2k's frame is two of the
/// console's.
pub const ROWS_A_FRAME: usize = 2;

/// The rows of blocks a map needs so that one smooth drawing takes the place
/// of another whole: the new one's go up while the old one is on the screen,
/// and at most one of them may go over it, the last.
pub const SMOOTH_ROWS: usize = 2 * ROWS_A_FRAME - 1;

/// `[graphics] <key>`, a list of battle animations by their number. One the
/// game does not have is a typo, and it would ask for nothing without a word;
/// one this cartridge does not show is another cartridge's.
pub fn listed(
    project: &Project,
    key: &str,
    animations: &BTreeMap<i32, Animation>,
) -> Result<BTreeSet<i32>> {
    let mut out = BTreeSet::new();
    for number in project.ints_or_empty(&["graphics", key])? {
        match i32::try_from(number) {
            Ok(n) if animations.contains_key(&n) => out.insert(n),
            _ => crate::stop!(
                "[graphics] {key} names animation {number}, which the game does not have"
            ),
        };
    }
    Ok(out)
}

/// The room an animation is drawn for on a map whose room is `room`, when
/// it has to be **smooth**: no more rows than go up in a frame, so that no
/// drawing shows late. The map's own room is what a *whole* animation gets:
/// the game's choice, `[graphics] whole_battle_animations`.
pub fn smooth(room: Room) -> Room {
    (room.0.min(ROWS_A_FRAME), room.1)
}

/// Makes `info` smooth: wherever it was converted for a room of more rows
/// than go up in a frame, it is drawn there as for [`smooth`]'s room, which
/// has to be one of `rooms` —the ones it was converted for, in that order—.
pub fn make_smooth(info: &mut Info, rooms: &[Room]) {
    let c = &mut info.converted;
    for (i, room) in rooms.iter().enumerate() {
        if let Some(k) = rooms.iter().position(|r| *r == smooth(*room)) {
            c.rooms[i] = c.rooms[k];
        }
    }
}

/// Leaves in `info` only the versions for the rooms in `used`, of `rooms`
/// —the ones it was converted for, in that order—.
pub fn keep_used(info: &mut Info, rooms: &[Room], used: &BTreeSet<Room>) {
    let c = &mut info.converted;
    for (room, k) in rooms.iter().zip(c.rooms.iter_mut()) {
        if !used.contains(room) {
            *k = None;
        }
    }
    let kept: Vec<usize> = (0..c.versions.len())
        .filter(|k| c.rooms.contains(&Some(*k)))
        .collect();
    for k in c.rooms.iter_mut() {
        *k = k.and_then(|old| kept.iter().position(|x| *x == old));
    }
    let mut k = 0;
    c.versions.retain(|_| {
        k += 1;
        kept.contains(&(k - 1))
    });
}

/// The battle animations a map's commands and `commands` —the test pages'
/// that run there— can show, by number, for
/// [`Animations::map_shows_animation`]. Apart, so the maps can be prepared
/// in parallel and ask the cache only after, one by one and in order: see
/// `maps::prepare_all`.
pub fn shown_by<'a>(
    map_commands: impl Iterator<Item = &'a Command>,
    commands: &'a [Command],
) -> Vec<i32> {
    let mut numbers = BTreeSet::new();
    for cmd in commands.iter().chain(map_commands) {
        if cmd.code == SHOW_BATTLE_ANIMATION && cmd.parameters.len() >= 3 {
            numbers.insert(cmd.parameters[0]);
        }
    }
    numbers.into_iter().collect()
}

/// The battle animations the already emitted bytecode shows, and how.
/// The bytecode is walked and not the commands, which makes it the truth
/// and not a guess: what counts is what ended up emitted.
pub fn shown<'a>(codes: impl IntoIterator<Item = &'a [u8]>) -> Result<BTreeSet<Shown>> {
    let no_drawing = rm2k_snes_mapdata::engine::ANIM_NO_DRAWING as u8;
    let mut shown = BTreeSet::new();
    for code in codes {
        for i in bytecode::walk(code)? {
            if code[i] == OP_ANIMATION && bytecode::at(code, i + 1) != no_drawing {
                let global = bytecode::at(code, i + 2) as u32 == ANIM_TARGET_GLOBAL;
                shown.insert((bytecode::at(code, i + 1) as i32, global));
            }
        }
    }
    Ok(shown)
}

/// How far down RM2k draws an animation from its target's feet, which
/// is where the console measures from: `Animation::Position`'s shift,
/// fixed per animation. With "screen" scope there is none: `DrawSingle`
/// draws at the centre without asking the target anything.
pub fn feet_shift(info: &Info) -> i64 {
    if info.scope == SCOPE_SCREEN {
        return 0;
    }
    let run = match info.position {
        POS_TOP => -(CHARACTER_HEIGHT / 2),
        POS_BOTTOM => CHARACTER_HEIGHT / 2,
        _ => 0,
    };
    run - CHARACTER_HEIGHT / 2
}

/// A row of blocks as it ends up in VRAM: its 64 4bpp tiles, in the order
/// OAM numbers them.
pub fn row_bytes(row: &rm2k_snes_images::animation::Row) -> Vec<u8> {
    let mut data = vec![0u8; ROW_TILES * 32];
    for (tile, px) in &row.tiles {
        let cell: Vec<Vec<u8>> = px.chunks(8).map(<[u8]>::to_vec).collect();
        data[tile * 32..(tile + 1) * 32]
            .copy_from_slice(&rm2k_snes_mapdata::snes::pack_tile(&cell, 4));
    }
    data
}

/// The numbers of a version, for the log and the patches.
pub struct Report {
    pub frames: usize,
    pub drawings: usize,
    pub rows: usize,
    pub objects: usize,
    pub tiles: usize,
}

pub fn report(v: &Version) -> Report {
    let rows_of = |d: &Drawing| d.rows.len();
    Report {
        frames: v.frames.len(),
        drawings: v.drawings.len(),
        rows: v.drawings.iter().map(rows_of).max().unwrap_or(0),
        objects: v
            .drawings
            .iter()
            .map(|d| d.rows.iter().map(|r| r.objects.len()).sum())
            .max()
            .unwrap_or(0),
        tiles: v
            .drawings
            .iter()
            .flat_map(|d| &d.rows)
            .map(|r| r.tiles.len())
            .sum(),
    }
}

/// The cartridge's battle animations as `rm2k_snes_mapdata::stage::emit` takes
/// them: per animation and room, which version; and each version's frames,
/// colours and drawings, the rows as they end up in VRAM. `rooms` are the
/// ones the animations were converted for, in that order: an animation's
/// room is its place among them, and shown `global`, that place past all of
/// them. The rows of the ones in `uncompressed`
/// travel as they go up: the game's choice.
pub fn request(
    animations: &BTreeMap<Shown, Info>,
    rooms: &[Room],
    uncompressed: &BTreeSet<i32>,
) -> crate::fail::Result<rm2k_snes_mapdata::request::Animations> {
    use rm2k_snes_mapdata::request as r;
    let mut versions = Vec::new();
    let mut list: Vec<r::BattleAnimation> = Vec::new();
    let mut origins: Vec<(i32, i64, &Version)> = Vec::new();
    for ((number, global), info) in animations {
        let shift = feet_shift(info);
        let mut places = Vec::new();
        for v in &info.converted.versions {
            // The same drawn once and `global`, where its scope drops
            // nothing: carried once.
            if let Some(k) = origins.iter().position(|o| *o == (*number, shift, v)) {
                places.push(k);
                continue;
            }
            places.push(versions.len());
            origins.push((*number, shift, v));
            versions.push(r::AnimationVersion {
                palette: v.palette.clone(),
                frames: v
                    .frames
                    .iter()
                    .map(|f| r::AnimationFrame {
                        drawing: f.drawing.map(|d| d as i64),
                        at: [f.x, f.y + shift],
                    })
                    .collect(),
                drawings: v
                    .drawings
                    .iter()
                    .map(|d| r::AnimationDrawing {
                        rows: d
                            .rows
                            .iter()
                            .map(|row| r::AnimationRow {
                                objects: row
                                    .objects
                                    .iter()
                                    .map(|o| {
                                        [o.x as i64, o.y as i64, o.tile as i64, i64::from(o.big)]
                                    })
                                    .collect(),
                                tiles: row_bytes(row),
                            })
                            .collect(),
                    })
                    .collect(),
                uncompressed: uncompressed.contains(number),
            });
        }
        let past = if *global { rooms.len() } else { 0 };
        let drawn = (info.converted.rooms.iter().enumerate())
            .filter_map(|(at, k)| Some([(past + at) as i64, places[(*k)?] as i64]));
        // In order of number, its two uses together.
        match list.last_mut() {
            Some(one) if one.number == i64::from(*number) => one.rooms.extend(drawn),
            _ => list.push(r::BattleAnimation {
                number: (*number).into(),
                rooms: drawn.collect(),
            }),
        }
    }
    Ok(r::Animations {
        grid: GRID as i64,
        tiles: TILES,
        screen: [SCREEN.0, SCREEN.1],
        rooms: rooms.iter().map(|r| [r.0 as i64, r.1 as i64]).collect(),
        list,
        versions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One the game has is taken, shown in this cartridge or not; one it
    /// does not have stops the build, and so does one no `i32` holds, which
    /// until 2026-12-25 was cut down to another's number.
    #[test]
    fn a_listed_animation_is_one_the_game_has() {
        let flare = Animation {
            name: String::new(),
            sheet: String::new(),
            large: false,
            scope: 0,
            position: 0,
        };
        let game = BTreeMap::from([(2, flare)]);
        let read = |numbers: &str| {
            let text = format!("[graphics]\nwhole_battle_animations = {numbers}");
            let project = Project::from_text(Path::new("/nowhere"), &text).unwrap();
            listed(&project, "whole_battle_animations", &game)
        };
        assert_eq!(read("[2, 2]").unwrap(), BTreeSet::from([2]));
        assert_eq!(read("[]").unwrap(), BTreeSet::new());
        assert!(read("[2, 3]").is_err());
        assert!(read("[4294967298]").is_err());
    }

    /// A smooth animation is drawn, on a map with rows for its size, as on
    /// a map with the rows that go up in a frame; where the map has fewer
    /// it keeps its own, and so does each count of palette entries.
    #[test]
    fn a_smooth_animation_takes_the_room_of_a_frame_s_rows() {
        let rooms = [(1, 15), (2, 13), (2, 15), (3, 13), (5, 15)];
        let mut info = Info {
            converted: Converted {
                rm_box: (384, 384),
                need: 4,
                rooms: vec![Some(0), Some(1), Some(2), Some(3), Some(4)],
                versions: Vec::new(),
            },
            scope: 0,
            position: 0,
        };
        make_smooth(&mut info, &rooms);
        assert_eq!(
            info.converted.rooms,
            [Some(0), Some(1), Some(2), Some(1), Some(2)]
        );
    }
}
