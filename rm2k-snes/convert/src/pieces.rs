//! The common events that draw a screen out of a big picture and others
//! over it, all in the background layer.
//!
//! The layer holds one picture, so a common event whose big ones go under
//! several numbers, which can be up together, shows none of them —see
//! `common_bigs` in `convert.rs`—. Most of those redraw themselves at every
//! key and would not fit. But one whose **backdrop covers the screen and
//! stays still with everything over it** can be taken apart when the
//! cartridge is built: what is always over the backdrop is drawn into it,
//! and the rest are **pieces**, each the cells it covers, which the console
//! writes over the backdrop's. A menu that lists what is held, a picture an
//! item, is that. How they share the layer out is `rm2k-snes-images`'
//! `pieces`; the runtime's part, `big_piece` in `big_picture.s`.
//!
//! **What it takes** is [`parts`]'s: one backdrop, opaque, and after it only
//! pictures of higher numbers, each at a constant place of the screen, at
//! its size, opaque, untoned and never moved; and nothing that erases one
//! of them without the backdrop, since what was under a piece is not put
//! back. [`decide`] asks it only of the common events whose pictures are
//! not shown otherwise: one drawn today, in the sprites or with the
//! backdrop alone in its seven palettes, stays as it was.

use crate::fail::Result;
use crate::game::{Command, Game, GameMap};
use crate::images;
use crate::pictures::{self, BigLayer, BIG_FIRST_PALETTE, BIG_PALETTES, BIG_TILES};
use rm2k_project::outln;
use rm2k_snes_events::codes::{COMMENT, COMMENT_2, ERASE_PICTURE, MOVE_PICTURE, SHOW_PICTURE};
use rm2k_snes_events::registry::PictureKey;
use rm2k_snes_events::request::PieceSet;
use rm2k_snes_images::request::{Over, PiecesAnswer};
use rm2k_snes_mapdata::request::BigPiece;

use std::collections::{BTreeMap, BTreeSet};

/// A common event's pictures taken apart: the backdrop, the ones always
/// over it and the pieces, by number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    pub backdrop: PictureKey,
    pub drawn: Vec<PictureKey>,
    pub pieces: BTreeMap<i32, Vec<PictureKey>>,
}

/// One kept: the common event, its parts, the backdrop's layer and what the
/// emission writes of each piece, in the order of `parts.pieces`. The
/// pieces' backdrop is numbered by [`number`].
#[derive(Debug, Clone)]
pub struct Screen {
    pub common: i32,
    pub parts: Parts,
    pub layer: BigLayer,
    pub pieces: Vec<BigPiece>,
}

fn key_of(c: &Command) -> Option<PictureKey> {
    rm2k_snes_events::compile::picture_key(&rm2k_snes_events::game::Command {
        code: c.code,
        indent: c.indent,
        string: c.string.clone(),
        parameters: c.parameters.clone(),
    })
}

/// Whether a `ShowPicture` is still: at a constant place of the screen, at
/// its size, opaque, untoned and without an effect; and the 2003 bottom's
/// transparency, if there is one, at 0.
fn still(p: &[i32]) -> bool {
    p.len() >= 14
        && p[1] == 0
        && p[4] == 0
        && p[5] == 100
        && p[6] == 0
        && p[8..12] == [100, 100, 100, 100]
        && p[12] == 0
        && p.get(14).is_none_or(|&b| b == 0)
}

/// `commands`' pictures taken apart, or why they are not a backdrop with
/// pieces over it.
pub fn parts(commands: &[Command]) -> std::result::Result<Parts, String> {
    let shows: Vec<(usize, &Command)> = commands
        .iter()
        .enumerate()
        .filter(|(_, c)| c.code == SHOW_PICTURE)
        .collect();
    let Some(&(start, first)) = shows.first() else {
        return Err("it shows no picture itself".into());
    };
    let mut by_number: BTreeMap<i32, Vec<PictureKey>> = BTreeMap::new();
    for (_, c) in &shows {
        let name = crate::text::quoted(&c.string);
        if !still(&c.parameters) {
            return Err(format!(
                "{name} is not shown still: at a constant place, at its size, opaque and untoned"
            ));
        }
        let Some(key) = key_of(c) else {
            return Err(format!("{name} is not shown"));
        };
        let of = by_number.entry(key.number).or_default();
        if !of.contains(&key) {
            of.push(key);
        }
    }
    let number = first.parameters[0];
    if by_number.keys().next() != Some(&number) {
        return Err("the first one it shows is not the lowest".into());
    }
    let mut backdrop = by_number.remove(&number).unwrap_or_default();
    if backdrop.len() != 1 {
        return Err(format!(
            "{} pictures go under the lowest number",
            backdrop.len()
        ));
    }
    // Past the block the backdrop is shown in, it may not be up.
    let last = shows.last().map_or(start, |&(i, _)| i);
    if commands[start..=last]
        .iter()
        .any(|c| c.indent < first.indent)
    {
        return Err("some are shown past the branch the backdrop is shown in".into());
    }
    // The ones always over it: shown right after it, with nothing between,
    // and alone under their number. One over a piece's number is a piece
    // too, since the piece would be drawn over it.
    let mut drawn = Vec::new();
    for c in commands[start + 1..]
        .iter()
        .take_while(|c| c.code == SHOW_PICTURE)
    {
        let n = c.parameters[0];
        let lowest_piece = by_number
            .iter()
            .find(|(_, keys)| keys.len() > 1)
            .map(|(&n, _)| n);
        if by_number.get(&n).is_some_and(|keys| keys.len() == 1)
            && lowest_piece.is_none_or(|p| n < p)
        {
            drawn.extend(by_number.remove(&n).unwrap_or_default());
        }
    }
    drawn.sort_by_key(|k: &PictureKey| k.number);
    // And one that a lower piece goes under is not in the backdrop.
    if let Some(&lowest) = by_number.keys().next() {
        let over = drawn.iter().position(|k| k.number > lowest);
        for key in drawn.split_off(over.unwrap_or(drawn.len())) {
            by_number.insert(key.number, vec![key]);
        }
    }
    Ok(Parts {
        backdrop: backdrop.remove(0),
        drawn,
        pieces: by_number,
    })
}

/// Why the rest of the game does not leave `parts` still: a list of commands
/// that moves one of them, or erases one while the backdrop stays: before
/// it, in another run of `ErasePicture`s. A list that shows one of those numbers itself,
/// other than the event's `own`, means its own picture.
pub fn disturbed<'a>(
    parts: &Parts,
    own: &[Command],
    lists: impl IntoIterator<Item = &'a [Command]>,
) -> Option<String> {
    let number = parts.backdrop.number;
    let over: BTreeSet<i32> = parts
        .drawn
        .iter()
        .map(|k| k.number)
        .chain(parts.pieces.keys().copied())
        .collect();
    let of = |c: &Command| c.parameters.first().copied().unwrap_or(0);
    for list in lists {
        let theirs = !std::ptr::eq(list, own)
            && list
                .iter()
                .any(|c| c.code == SHOW_PICTURE && (of(c) == number || over.contains(&of(c))));
        if theirs {
            continue;
        }
        if let Some(c) = list
            .iter()
            .find(|c| c.code == MOVE_PICTURE && (of(c) == number || over.contains(&of(c))))
        {
            return Some(format!("picture {} is moved", of(c)));
        }
        let commands: Vec<&Command> = list
            .iter()
            .filter(|c| c.code != COMMENT && c.code != COMMENT_2)
            .collect();
        let mut gone = false;
        for run in commands.chunk_by(|a, b| (a.code == ERASE_PICTURE) == (b.code == ERASE_PICTURE))
        {
            if run[0].code != ERASE_PICTURE {
                gone &= !run
                    .iter()
                    .any(|c| c.code == SHOW_PICTURE && of(c) == number);
                continue;
            }
            gone |= run.iter().any(|c| of(c) == number);
            if gone {
                continue;
            }
            if let Some(c) = run.iter().find(|c| over.contains(&of(c))) {
                return Some(format!(
                    "picture {} is erased and the backdrop, {number}, stays",
                    of(c)
                ));
            }
        }
    }
    None
}

/// The screen `common` draws, if its `gathered` pictures —every one it
/// shows, its calls' too— are all its own and a backdrop with pieces over
/// it, and they fit; and what the log says either way.
pub fn decide(
    game: &Game,
    maps: &[&GameMap],
    common: i32,
    gathered: &[PictureKey],
) -> Result<Option<Screen>> {
    let refused = |why: &str| {
        outln!("  common event {common}: nor as one picture with pieces over it: {why}");
        Ok(None)
    };
    let Some(own) = game.db.common_events.get(&common) else {
        return Ok(None);
    };
    let parts = match parts(own) {
        Ok(parts) => parts,
        Err(why) => return refused(&why),
    };
    let every: Vec<&PictureKey> = std::iter::once(&parts.backdrop)
        .chain(&parts.drawn)
        .chain(parts.pieces.values().flatten())
        .collect();
    if gathered.iter().any(|k| !every.contains(&k)) {
        return refused("the common events it calls show others");
    }
    let lists = maps
        .iter()
        .flat_map(|m| &m.events)
        .flat_map(|e| &e.pages)
        .map(|p| p.commands.as_slice())
        .chain(game.db.common_events.values().map(Vec::as_slice));
    if let Some(why) = disturbed(&parts, own, lists) {
        return refused(&why);
    }
    let mut over = BTreeMap::new();
    for key in &every {
        let name = key.name.as_str();
        // Those are not scaled, and a piece is scaled with its backdrop.
        if game.cropped.of(name).is_some() || game.cropped.for_console(name) {
            return refused("the project says how one of them is drawn");
        }
        let (Some(file), Some((x, y))) = (pictures::path_of(&game.game_dir, name), key.at) else {
            return refused(&format!(
                "there is no picture {}",
                crate::text::quoted(name)
            ));
        };
        over.insert(
            (key.number, name),
            Over {
                file,
                use_transparent_color: key.transparent_color,
                x: x.into(),
                y: y.into(),
            },
        );
    }
    let of = |k: &PictureKey| over[&(k.number, k.name.as_str())].clone();
    let arranged = match images::pieces(
        std::iter::once(&parts.backdrop)
            .chain(&parts.drawn)
            .map(of)
            .collect(),
        parts
            .pieces
            .values()
            .map(|keys| keys.iter().map(of).collect())
            .collect(),
        BIG_PALETTES,
        BIG_FIRST_PALETTE,
        BIG_TILES,
    )? {
        PiecesAnswer::Drawn(arranged) => *arranged,
        PiecesAnswer::Refused(why) => return refused(&why),
    };
    let moved = arranged
        .numbers
        .iter()
        .filter(|n| n.moved != (0, 0))
        .count();
    outln!(
        "  common event {common}: one picture with pieces over it: {} in the backdrop, {} of {} \
         palette(s), and {} piece(s) under {} number(s), {moved} of them moved to the grid; at \
         most {} tiles together",
        crate::text::quoted(
            &std::iter::once(&parts.backdrop)
                .chain(&parts.drawn)
                .map(|k| k.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        arranged.backdrop.tile_count,
        arranged.palettes,
        arranged
            .numbers
            .iter()
            .map(|n| n.pieces.len())
            .sum::<usize>(),
        arranged.numbers.len(),
        arranged.tiles
    );
    let pieces = arranged
        .numbers
        .into_iter()
        .flat_map(|n| {
            let (column, row, columns, rows) = (n.column, n.row, n.columns, n.rows);
            let (first_tile, palette) = (n.first_tile, n.palette);
            n.pieces.into_iter().map(move |p| BigPiece {
                backdrop: 0,
                column,
                row,
                columns,
                rows,
                first_tile,
                palette,
                tiles: p.tiles,
                cells: p.cells,
                colors: p.palette,
            })
        })
        .collect();
    Ok(Some(Screen {
        common,
        layer: BigLayer {
            drawn: arranged.backdrop,
            center: [pictures::RM_WIDTH / 2, pictures::RM_HEIGHT / 2],
            half: [pictures::RM_WIDTH / 2, pictures::RM_HEIGHT / 2],
            under: None,
            keeps_objects: false,
            pieces: Some((arranged.palettes, arranged.tiles)),
        },
        parts,
        pieces,
    }))
}

/// The screens' backdrops after `layers`, as far as the cartridge's table
/// names them; and, with their numbers, what the event compiler numbers
/// against and what the emission writes.
pub fn number(screens: Vec<Screen>, layers: &mut Vec<BigLayer>) -> (Vec<PieceSet>, Vec<BigPiece>) {
    let mut sets = Vec::new();
    let mut emit: Vec<BigPiece> = Vec::new();
    for screen in screens {
        let image = layers.len();
        let Some(byte) = u8::try_from(image)
            .ok()
            .filter(|_| image < pictures::BIG_IMAGES)
        else {
            outln!(
                "  common event {}: WARNING, it is not shown: its backdrop passes the {} big \
                 pictures the cartridge's table names",
                screen.common,
                pictures::BIG_IMAGES
            );
            continue;
        };
        let first = emit.len();
        sets.push(PieceSet {
            common: screen.common,
            backdrop: screen.parts.backdrop,
            image: byte,
            drawn: screen.parts.drawn,
            pieces: screen
                .parts
                .pieces
                .into_values()
                .flatten()
                .enumerate()
                .map(|(k, key)| (key, (first + k) as u16))
                .collect(),
        });
        layers.push(screen.layer);
        emit.extend(screen.pieces.into_iter().map(|p| BigPiece {
            backdrop: image,
            ..p
        }));
    }
    (sets, emit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(code: i32, indent: i32, string: &str, parameters: &[i32]) -> Command {
        Command {
            code,
            indent,
            string: string.into(),
            parameters: parameters.to_vec(),
        }
    }

    fn show(indent: i32, number: i32, name: &str, x: i32) -> Command {
        let p = [number, 0, x, 120, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0];
        command(SHOW_PICTURE, indent, name, &p)
    }

    fn erase(number: i32) -> Command {
        command(ERASE_PICTURE, 0, "", &[number])
    }

    fn wait() -> Command {
        command(11410, 0, "", &[0])
    }

    /// The menu of a common event: a backdrop, a portrait always over it,
    /// and two numbers of two pictures each.
    fn menu() -> Vec<Command> {
        vec![
            show(1, 12, "back", 160),
            show(1, 13, "portrait", 80),
            command(12010, 1, "", &[4, 1, 0, 0, 0, 0]),
            show(2, 14, "key", 220),
            command(12010, 1, "", &[4, 2, 0, 0, 0, 0]),
            show(2, 14, "lamp", 220),
            command(12010, 1, "", &[4, 3, 0, 0, 0, 0]),
            show(2, 18, "rose", 40),
        ]
    }

    /// What is shown right after the backdrop is in it; what a branch
    /// shows, alone under its number or not, is a piece.
    #[test]
    fn the_always_shown_go_in_the_backdrop_and_the_rest_are_pieces() {
        let p = parts(&menu()).unwrap();
        assert_eq!(p.backdrop.name, "back");
        let names = |k: &[PictureKey]| k.iter().map(|k| k.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&p.drawn), ["portrait"]);
        assert_eq!(p.pieces.keys().copied().collect::<Vec<_>>(), [14, 18]);
        assert_eq!(names(&p.pieces[&14]), ["key", "lamp"]);
        assert_eq!(names(&p.pieces[&18]), ["rose"]);
    }

    /// One always shown but over a piece is a piece: drawn into the
    /// backdrop, the piece would go over it.
    #[test]
    fn one_over_a_piece_is_not_in_the_backdrop() {
        let mut commands = menu();
        commands.insert(1, show(1, 16, "frame", 220));
        let p = parts(&commands).unwrap();
        assert_eq!(p.drawn.len(), 1);
        assert_eq!(p.pieces.keys().copied().collect::<Vec<_>>(), [14, 16, 18]);
        // Nor over one alone under its number, which a branch shows.
        let commands = [
            show(0, 1, "back", 160),
            show(0, 3, "frame", 80),
            wait(),
            show(0, 2, "under", 80),
        ];
        let p = parts(&commands).unwrap();
        assert!(p.drawn.is_empty());
        assert_eq!(p.pieces.len(), 2);
    }

    #[test]
    fn what_is_not_still_is_refused() {
        let with = |at: usize, v: i32| {
            let mut c = menu();
            c[3].parameters[at] = v;
            parts(&c)
        };
        for (at, v) in [(1, 1), (4, 1), (5, 50), (6, 40), (8, 0), (11, 0), (12, 2)] {
            assert!(with(at, v).unwrap_err().contains("still"), "parameter {at}");
        }
        // A lower number first shown after, two backdrops, and one shown
        // past the backdrop's block.
        assert!(with(0, 3).unwrap_err().contains("lowest"));
        assert!(with(0, 12).unwrap_err().contains("lowest number"));
        let mut past = menu();
        past.push(wait());
        past.push(show(0, 19, "late", 40));
        assert!(parts(&past).unwrap_err().contains("branch"));
    }

    /// Erased with the backdrop, in any order, or by someone who means
    /// another picture of that number, nothing is disturbed; on its own, or
    /// moved, it is.
    #[test]
    fn a_piece_goes_only_with_its_backdrop() {
        let own = menu();
        let p = parts(&own).unwrap();
        let why = |list: &[Command]| disturbed(&p, &own, [own.as_slice(), list]);
        assert_eq!(why(&[erase(14), erase(12), erase(18)]), None);
        assert_eq!(why(&[show(0, 14, "other", 9), wait(), erase(14)]), None);
        assert_eq!(why(&[erase(5), wait(), erase(6)]), None);
        assert_eq!(why(&[erase(12), wait(), erase(14)]), None);
        assert!(why(&[erase(14), wait(), erase(12)]).unwrap().contains("14"));
        let moves = command(MOVE_PICTURE, 0, "", &[18]);
        assert!(why(&[moves]).unwrap().contains("moved"));
    }
}
