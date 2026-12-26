//! The events baked into the map: an opaque one drawn with a ChipSet tile,
//! always the same and always in the same cell, is painted into the upper
//! layer instead of being drawn as a sprite, and its row starts hidden. The
//! event stays whole for its logic —it triggers, blocks, is the target of a
//! page—; what is saved is its object and its pass through the console's
//! placing of sprites, which is what costs frames in the busiest maps.
//!
//! **Passability does not change**, and that is what allows hiding the row:
//! for an upper tile without the "above" bit the map's table resolves the
//! cell with that tile's bits, which are the ones the event's row imposed.

use crate::events::{route_target, tile_name, unbaked, Event, LAYER_BELOW, UPPER_BASE};
use crate::fail::{Bad, Result};
use crate::sheets::Drawer;
use crate::sprites::npc::Npc;
use crate::sprites::split::TILE_PREFIX;
use rm2k_render::Picture;
use rm2k_rules::charset::{OFFSET_X, OFFSET_Y};
use rm2k_rules::chipset::TILE;
use rm2k_rules::passability::{cell, ABOVE};
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The commands that move an event to another cell or touch its drawing:
/// `MoveEvent`, `SetEventLocation`, `SwapEventLocations`, `FlashSprite`
/// and `ShowBattleAnimation`, liblcf's codes. An event some page can move
/// or flash is not fixed, so it is not baked. The raw commands are looked
/// at and not the compiled pages: it is more conservative, and needs no
/// compiling.
pub const MOVING_COMMANDS: [i32; 5] = [
    11330,
    10860,
    SWAP_EVENT_LOCATIONS,
    11320,
    SHOW_BATTLE_ANIMATION,
];
const SWAP_EVENT_LOCATIONS: i32 = 10870;
/// Its target is the second parameter, and it flashes it: the flash is a
/// tint of the target object's palette —`flash_start` in the runtime—, and
/// a baked row has no object, so it fell on whoever had its palette bits.
const SHOW_BATTLE_ANIMATION: i32 = 11210;
/// "This event" in a command's event parameter: the one whose page it is.
const THIS_EVENT: i32 = 10005;

/// The alpha of the 16x16 pixels of upper-layer tile `index`, from the
/// sheet the event is drawn with: the tile stands on its cell in every
/// pose, so pose 0 has it whole where the cell is. `None` without the
/// ChipSet.
fn tile_alphas(drawer: &mut Drawer, chipset: &str, index: i32) -> Result<Option<Vec<u8>>> {
    let Some(sheet): Option<Picture> = drawer.draw(&tile_name(chipset, index))? else {
        return Ok(None);
    };
    let (x, y) = (-OFFSET_X as i64, -OFFSET_Y as i64);
    let tile = TILE as i64;
    let mut alphas = Vec::with_capacity((tile * tile) as usize);
    for dy in 0..tile {
        for dx in 0..tile {
            alphas.push(sheet.get(x + dx, y + dy)[3]);
        }
    }
    Ok(Some(alphas))
}

/// The events a rule says no to, by why: their RM2k ids.
pub type Refused = BTreeMap<&'static str, Vec<i32>>;

/// What of the map the decision reads.
pub struct Map<'a> {
    pub width: usize,
    pub lower: &'a [i32],
    pub upper: &'a [i32],
    /// The ChipSet's passability, per tile id.
    pub flags: &'a [u8],
    pub chipset: &'a str,
}

/// The events that can be baked, as `{event: (cell, tile id)}`.
///
/// The rule is deliberately small, because what holds it up is that **it
/// looks the same**; when in doubt the event keeps being drawn. It is drawn
/// with a tile of the upper layer, not tile 0; every page draws the same
/// tile on the layer below, without continuous animation, and the first has
/// no condition; nothing moves it —no move type, no route of its own, no
/// page that moves or flashes it—; the tile is opaque in all its 16x16 and
/// does not go above the hero; and the cell has room —an empty upper
/// layer— and baking does not open it.
///
/// A ChipSet whose tile 0 draws anything bakes nothing: that is what makes
/// putting the tile in the cell cover nothing, and it is checked.
///
/// And why each other event drawn with a tile is not, by RM2k id: what a map
/// that does not fit says of them, see [`crate::report`].
pub fn bakeable(
    drawer: &mut Drawer,
    map: &Map,
    events: &[Event],
    npcs: &[Npc],
) -> Result<(BTreeMap<usize, (usize, i32)>, Refused)> {
    let mut out = BTreeMap::new();
    let mut not = Refused::new();
    let drawn = |npc: &&Npc| unbaked(&npc.charset).starts_with(TILE_PREFIX) && npc.visible;
    let whole = match tile_alphas(drawer, map.chipset, 0)? {
        None => Some("its ChipSet is missing"),
        Some(zero) if zero.iter().any(|&a| a != 0) => {
            Some("the ChipSet's empty tile draws something")
        }
        Some(_) => None,
    };
    if let Some(why) = whole {
        let ids = npcs.iter().filter(drawn).map(|n| events[n.event].id);
        not.insert(why, ids.collect());
        return Ok((out, not));
    }
    let mut touched = HashSet::new();
    for (number, event) in events.iter().enumerate() {
        for page in &event.pages {
            for (code, parameters) in &page.commands {
                if !MOVING_COMMANDS.contains(code) {
                    continue;
                }
                // `SwapEventLocations` moves the two events it names, not
                // only the first: reading one left the second baked, so a
                // pair of tiles that trade places to animate showed a hole
                // where the second one went, and the second one stayed
                // painted where it started.
                let (first, named) = match *code {
                    SWAP_EVENT_LOCATIONS => (0, 2),
                    SHOW_BATTLE_ANIMATION => (1, 1),
                    _ => (0, 1),
                };
                for &who in parameters.iter().skip(first).take(named) {
                    if who == THIS_EVENT {
                        touched.insert(number);
                    } else if let Some(target) = route_target(events, who).filter(|&t| t != 0) {
                        touched.insert(target - 1);
                    }
                }
            }
        }
    }
    let walking: HashSet<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.pages.iter().any(|p| p.move_type != 0 || p.own_route))
        .map(|(n, _)| n)
        .collect();
    let mut opaque: HashMap<i32, bool> = HashMap::new();
    for npc in npcs {
        let number = npc.event;
        let base = unbaked(&npc.charset);
        if !drawn(&npc) {
            continue;
        }
        let mut refuse = |why| not.entry(why).or_default().push(events[number].id);
        if npc.changes || walking.contains(&number) || touched.contains(&number) {
            refuse("it moves, or a command changes it");
            continue;
        }
        let pages = &events[number].pages;
        if !pages[0].conditions.is_empty() {
            refuse("its page comes and goes");
            continue;
        }
        let first = &npc.graphics[0];
        if first.is_none() || npc.graphics.iter().any(|g| g != first) {
            refuse("its pages do not draw the same");
            continue;
        }
        if npc.layers.iter().any(|&l| l != LAYER_BELOW) {
            refuse("it is not on the layer below the hero");
            continue;
        }
        if pages.iter().any(|p| matches!(p.animation, 1 | 3)) {
            refuse("it animates standing still");
            continue;
        }
        let Some(index) = base.rsplit(':').next().and_then(|i| i.parse::<i32>().ok()) else {
            continue;
        };
        if index == 0 {
            continue; // tile 0 is "no graphic"
        }
        let tile = UPPER_BASE + index;
        if map.flags[tile as usize] & ABOVE != 0 {
            refuse("its tile goes above the hero");
            continue;
        }
        let at = npc.y as usize * map.width + npc.x as usize;
        if map.upper[at] != UPPER_BASE {
            refuse("the map draws a tile of its upper layer there");
            continue;
        }
        // And baking cannot open the cell: a walkable tile over a cell the
        // map closes is a hole that until now only existed while the row
        // was visible.
        let imposed = npc.tile_pass.unwrap_or(0);
        if imposed & !cell(map.flags, map.lower[at], map.upper[at]) != 0 {
            refuse("its tile would open a cell the map closes");
            continue;
        }
        if let Entry::Vacant(slot) = opaque.entry(index) {
            let alphas = tile_alphas(drawer, map.chipset, index)?;
            slot.insert(alphas.is_some_and(|a| a.iter().all(|&v| v == 255)));
        }
        if !opaque[&index] {
            refuse("its tile has transparent pixels");
            continue;
        }
        out.insert(number, (at, tile));
    }
    Ok((out, not))
}

/// Checks what [`bakeable`] decided against the two invariants that make
/// hiding the row safe, and stops the build if one does not hold: it is a
/// bug in the rule, not a limit of the game, so there is no loss to
/// declare —the rule is what has to be fixed—. Neither shows on screen,
/// which is why it is checked at every build and not by a golden:
///
/// * **the cell's passability does not change**: the event's row imposed
///   its tile's bits and `pass_with_event` skips the hidden rows, so the
///   map's table has to give the same once the tile is in it; otherwise the
///   cell is walked differently with no pixel to give it away;
/// * **the tile covers the 16x16**, and tile 0 —an empty cell— draws
///   nothing: a transparent pixel would let what is below show, a few
///   pixels in one cell that a capped golden does not charge for.
///
/// The rule looks at both before baking; this looks again, on its own, at
/// what it answered. Until 2026-11-25 it was ABL's
/// `tests/tooling/test_baked.py`, which asked `wally bakeable` about every
/// map of the cartridge, once in each of its tests.
pub fn hold(
    drawer: &mut Drawer,
    map: &Map,
    events: &[Event],
    npcs: &[Npc],
    baked: &BTreeMap<usize, (usize, i32)>,
) -> Result<()> {
    if baked.is_empty() {
        return Ok(());
    }
    let broken = |what: String| Err(Bad::new(format!("baking an event broke {what}")));
    let zero = tile_alphas(drawer, map.chipset, 0)?;
    if zero.is_none_or(|a| a.iter().any(|&v| v != 0)) {
        return broken(format!(
            "its rule: tile 0 of ChipSet {} draws something, so the empty cell an event is \
             baked into was not empty",
            map.chipset
        ));
    }
    for (&event, &(at, tile)) in baked {
        let opaque = tile_alphas(drawer, map.chipset, tile - UPPER_BASE)?
            .is_some_and(|a| a.iter().all(|&v| v == 255));
        if !opaque {
            return broken(format!(
                "its rule: event {} is baked with tile {tile}, which has transparent pixels",
                events[event].id
            ));
        }
        let imposed = npcs
            .iter()
            .find(|n| n.event == event)
            .and_then(|n| n.tile_pass);
        let after = cell(map.flags, map.lower[at], tile);
        if imposed != Some(after) {
            return broken(format!(
                "the cell's passability: event {} imposed {imposed:?} on cell {at} and, baked, \
                 the map's table says {after:#x}",
                events[event].id
            ));
        }
    }
    Ok(())
}
