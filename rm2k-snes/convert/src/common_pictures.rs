//! The small pictures of the common events compiled without a map: one
//! table the whole cartridge shares, by sets.
//!
//! A small picture belongs to a map —its tiles to the map's sprite bank,
//! its entry to the map's table—, so a body compiled once, without a map,
//! could name none: Zounds' pick-axe, notebook and notes, automatic common
//! events on the switch a switch item turns on, showed nothing. Here the
//! pictures each set shows —see `commons::picture_sets` in the event
//! compiler: a common event with every body it calls— are cut once, as a
//! map's are, but from tile 0 and palette 0: the cartridge carries their
//! tiles once, and the console uploads a set's beside the loaded map's
//! bank when one of its pictures is shown, if it fits there. Which maps it
//! fits on is the emission's to say, with the map's bank laid out: see
//! `picture_common_section` in rm2k-snes-mapdata, and
//! `runtime/picture_common.s`.
//!
//! Each picture gets an entry of the cartridge's common table, named by
//! the bytecode with bit 7 set —the maps' own tables hold far fewer than
//! 128—, and a slot **from the top**: the map's own take theirs from 0, so
//! a set's only meets them on a map that shows sixteen numbers between
//! both. The order of the slots within a set is RM2k's, the highest number
//! in front.

use crate::fail::Result;
use crate::game::{Command, Game};
use crate::pictures::{self, SLOTS};
use rm2k_project::outln;
use rm2k_snes_events::answer::Scan;
use rm2k_snes_events::codes::{CALL_EVENT, SHOW_PICTURE};
use rm2k_snes_events::request::{self, CommonPlane, Picture, Place};
use rm2k_snes_mapdata::request::CommonSet;
use std::collections::BTreeSet;

/// The bit of an image that names an entry of the common table, and how
/// many entries it can name: $FF is the runtime's `PIC_NONE`.
const COMMON_BIT: usize = 0x80;
const COMMON_MAX: usize = 0x7F;
/// The tiles the objects can name: two tables of 256. A set with more fits
/// on no map, whatever its bank leaves.
const OBJ_TILES: usize = 512;

/// What the converter does with the sets: the event compiler's entries and
/// sets, and what the emission writes.
#[derive(Debug, Default)]
pub struct CommonPictures {
    /// For the compiler's `common_pictures`, after the big ones: each picture
    /// in the common plane, with its image, its slot and its set.
    pub entries: Vec<Picture>,
    /// For the compiler's `common_sets`: each set kept, by its index.
    pub sets: Vec<request::CommonSet>,
    /// For the emission's `common_pictures`: each set's tiles, how many it
    /// reserves, its palettes and its pictures, as a map's.
    pub emit: Vec<CommonSet>,
    /// The tiles and the sprite palettes the project's `[graphics] hud` takes
    /// at the most: every map keeps them if it has the room. None without the
    /// key.
    pub hud: Option<(usize, usize)>,
}

impl CommonPictures {
    /// The least each set goes up in: how many tiles and sprite palettes.
    pub fn least(&self) -> Vec<(usize, usize)> {
        let last = |s: &CommonSet| s.fewer.last().map_or(s.palettes, |w| w.palettes);
        self.emit.iter().map(|s| (s.tiles, last(s))).collect()
    }
}

/// A set cut, with what makes it the same as another.
struct Cut {
    bodies: request::CommonSet,
    keys: Vec<pictures::Key>,
    tinted: Vec<i64>,
    cut: pictures::ForMap,
    /// Whether the project's `hud` names one of its events, and whether its
    /// pictures go up one at a time.
    hud: bool,
    one_at_a_time: bool,
}

/// The set `keys`, which the project's `hud` names, with **each picture's
/// tiles apart, to go up when it is shown**: only if one number shows them all,
/// which holds one at a time. `None` if several do, or one is not small.
fn apart(game: &Game, keys: &[pictures::Key], whose: &str) -> Result<Option<pictures::ForMap>> {
    let Some(first) = keys.first() else {
        return Ok(None);
    };
    if keys.iter().any(|k| k.number != first.number) {
        return Ok(None);
    }
    let mut cuts = Vec::new();
    for key in keys {
        match pictures::alone(&game.game_dir, key, whose, &game.cropped)? {
            Some(cut) if cut.palettes == 1 => cuts.push(cut),
            _ => return Ok(None),
        }
    }
    let tiles = cuts.iter().map(|c| c.tiles).max().unwrap_or(0);
    let mut cuts = cuts.into_iter().enumerate();
    let Some((_, mut all)) = cuts.next() else {
        return Ok(None);
    };
    for (n, cut) in cuts {
        let from = n * tiles as usize;
        all.name = format!("{}, {}", all.name, cut.name);
        all.objects = all.objects.max(cut.objects);
        all.cells
            .extend(cut.cells.into_iter().map(|(t, cell)| (from + t, cell)));
        all.table.extend(cut.table);
        all.images.extend(cut.images);
    }
    all.tiles = tiles;
    all.fewer.clear();
    Ok(Some(all))
}

/// Whether two lists hold the same, in whatever order.
fn same<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// A set's common events.
fn of(bodies: &request::CommonSet) -> impl Iterator<Item = &i32> {
    bodies.shared.iter().chain(&bodies.parallel)
}

/// How the log names a set: by its common events.
fn whose(bodies: &request::CommonSet) -> String {
    let names: Vec<_> = of(bodies).map(i32::to_string).collect();
    format!("common events {}", names.join(", "))
}

/// The sets of the scan's `common_sets`, cut as a map's pictures are. A set
/// whose pictures are all big —those go in the background layer, see
/// `common_bigs`— or missing is no set.
///
/// **The fewest pictures first**: the table names 127, and a set that would
/// pass them is left out, as the log says. Zounds' pick-axe is 104 of them
/// —a digit is a picture under each of its numbers—, and first by number it
/// took the room the notebook needed.
///
/// `in_the_layer` are the common events whose pictures are all in the
/// background layer, as [`crate::pieces`] draws them: what only they show
/// is in no set.
///
/// **Two with the same pictures are one**, with the bodies of both: an
/// automatic common event's and a parallel one's that pastes the same body,
/// which Desert Nightmare had, 320 tiles each.
pub fn sets(game: &Game, scan: &Scan, in_the_layer: &BTreeSet<i32>) -> Result<CommonPictures> {
    let mut cuts: Vec<Cut> = Vec::new();
    for set in &scan.common_sets {
        let rest: Vec<i32> = set
            .commons
            .iter()
            .copied()
            .filter(|n| !in_the_layer.contains(n))
            .collect();
        let mut keys = pictures::keys(&set.pictures);
        if rest.is_empty() {
            continue;
        }
        if rest.len() < set.commons.len() {
            let shown: BTreeSet<(i32, &str)> = rest
                .iter()
                .filter_map(|n| game.db.common_events.get(n))
                .flatten()
                .filter(|c| c.code == SHOW_PICTURE)
                .map(|c| (c.parameters[0], c.string.as_str()))
                .collect();
            keys.retain(|k| shown.contains(&(k.number, k.name.as_str())));
        }
        let hud = set.commons.iter().any(|n| game.hud.contains(n));
        let mut bodies = request::CommonSet::default();
        match set.parallel {
            true => bodies.parallel = set.commons.clone(),
            false => bodies.shared = set.commons.clone(),
        }
        if let Some(same) = cuts
            .iter_mut()
            .find(|c| same(&c.keys, &keys) && same(&c.tinted, &set.tinted))
        {
            same.bodies.parallel.extend(bodies.parallel);
            same.bodies.shared.extend(bodies.shared);
            same.hud |= hud;
            continue;
        }
        if hud {
            if let Some(cut) = apart(game, &keys, &whose(&bodies))? {
                cuts.push(Cut {
                    bodies,
                    keys,
                    tinted: set.tinted.clone(),
                    cut,
                    hud,
                    one_at_a_time: true,
                });
                continue;
            }
        }
        if let Some(cut) = pictures::for_map(
            &game.game_dir,
            &keys,
            &set.tinted,
            &[],
            &whose(&bodies),
            &game.cropped,
            None,
        )? {
            cuts.push(Cut {
                bodies,
                keys,
                tinted: set.tinted.clone(),
                cut,
                hud,
                one_at_a_time: false,
            });
        }
    }
    // In a cartridge with a few of the maps nothing may run it, and it has no
    // set; but one with no picture of its own anywhere is a mistake.
    for number in &game.hud {
        let shows = |c: &Command| matches!(c.code, SHOW_PICTURE | CALL_EVENT);
        if !(game.db.common_events.get(number)).is_some_and(|b| b.iter().any(shows)) {
            crate::stop!("[graphics] hud names common event {number}, which shows no picture");
        }
        if !cuts
            .iter()
            .any(|c| c.hud && of(&c.bodies).any(|n| n == number))
        {
            outln!("  common events {number}: the project's `hud`, with no small picture here");
        }
    }
    // The project's first, whichever else the table has no room for.
    cuts.sort_by_key(|c| (!c.hud, c.cut.table.len()));
    let mut out = CommonPictures::default();
    for Cut {
        bodies,
        cut,
        hud,
        one_at_a_time,
        ..
    } in cuts
    {
        let whose = whose(&bodies);
        // Left out here and not by the emission, which says on how many
        // maps each set fits: its table counts a set's bytes in a word, and
        // Vampires Dawn's options and menus came to 2,289 tiles —73,248 B—
        // when the pages past its 256th variable compiled, on 2026-12-07.
        if cut.tiles as usize > OBJ_TILES {
            outln!(
                "  {whose}: WARNING, their small pictures aren't shown: {} tiles, and the objects \
                 name {OBJ_TILES}",
                cut.tiles
            );
            continue;
        }
        let first = out.entries.len();
        if first + cut.table.len() > COMMON_MAX {
            outln!(
                "  {whose}: WARNING, their {} small pictures aren't shown: with the ones before \
                 they pass the {COMMON_MAX} the common table names",
                cut.table.len()
            );
            continue;
        }
        let k = out.sets.len();
        // The slots from the top: the set's `used` ones end at the last.
        let slot_of = |p: &Picture| match p.place {
            Place::Sprite { slot, palette } => Some((slot as usize, palette)),
            _ => None,
        };
        let used = cut
            .table
            .iter()
            .filter_map(slot_of)
            .map(|(slot, _)| slot)
            .max()
            .map_or(0, |m| m + 1);
        for (i, entry) in cut.table.iter().enumerate() {
            let (slot, palette) = slot_of(entry).unwrap_or_default();
            out.entries.push(Picture {
                key: entry.key.clone(),
                place: Place::Common {
                    slot: (slot + SLOTS - used) as u8,
                    palette,
                    plane: CommonPlane::Common,
                    image: (COMMON_BIT | (first + i)) as u8,
                    set: k,
                },
            });
        }
        outln!(
            "  {whose}: their small pictures {}, {} objects in {} tiles and {} palette(s), go up \
             when shown{}",
            crate::text::quoted(&cut.name),
            cut.objects,
            cut.tiles,
            cut.palettes,
            if one_at_a_time { ", one at a time" } else { "" }
        );
        if hud {
            let fewest = cut.fewer.last().map_or(cut.palettes, |w| w.palettes);
            let (tiles, palettes) = out.hud.unwrap_or_default();
            out.hud = Some((tiles.max(cut.tiles as usize), palettes.max(fewest)));
        }
        out.sets.push(bodies);
        out.emit.push(CommonSet {
            one_at_a_time,
            hud,
            ..emitted(&whose, cut)
        });
    }
    Ok(out)
}

/// The set `cut` as the emission takes it, with the ways of fewer palettes it
/// chooses among: a set is one for the whole cartridge, and how many maps
/// each way fits on is known with their banks laid out.
fn emitted(whose: &str, cut: pictures::ForMap) -> CommonSet {
    CommonSet {
        name: whose.to_string(),
        tiles: cut.tiles as usize,
        cells: cut.cells,
        palettes: cut.palettes,
        images: cut.images,
        one_at_a_time: false,
        hud: false,
        fewer: cut.fewer.into_iter().map(|w| emitted(whose, w)).collect(),
    }
}
