//! What the cartridge carries per map, ready for ca65: the map record and
//! its table, the ChipSet's animation, the event pages, the tables of the
//! drawn events, of the poses and of the leaders, each map's data blocks,
//! and the poses of whoever changes pose, for the whole cartridge.
//!
//! Everything here reads what the map's conversion already decided, and
//! writes text: nothing here decides anything about a map.

use crate::asm::{block, hex, or_zero, pointer, Inc};
use crate::cgram::BACKDROP;
use crate::fail::{Bad, Result};
use crate::materials::{
    grid_high_used, map_ram, Materials, BEHIND_ROOM, COMPRESSED_KINDS, LZ2_CAP_CODE,
};
use crate::objects::{
    block_tile, page_oam, pose_record, LAYER_ABOVE, OBJ_COLORS, OBJ_PRIORITY, OBJ_PRIORITY_ABOVE,
    POSE_BYTES, POSE_TILES, SPRITE_POSES, TILE_BYTES,
};
use crate::request::{Map, Page, Run, Variant};
use crate::snes::{cgram_word, BYTES_PER_TILE, COLORS_PER_PALETTE};
use crate::text::quoted;
use crate::vram::{self, Layout};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;
use wally::answer::Slot;

/// A map's record in the table. The stride is a power of two so that going
/// from index to offset is shifts and not a multiplication, and there is
/// room to spare on purpose: adding a field must not move anything already
/// there.
pub const MAP_STRIDE: usize = 128;

/// The record's 16-bit fields, with their comment.
pub const MAP_SCALARS: [(&str, &str); 26] = [
    ("MAP_BW", "width in 16x16 cells"),
    ("MAP_BH", "height in 16x16 cells"),
    ("CAM_MAX_X", "how far the camera reaches without going out"),
    ("CAM_MAX_Y", ""),
    ("HERO_MAX_X", "how far the hero reaches"),
    ("HERO_MAX_Y", ""),
    ("HERO_START_X", "where it starts, in pixels"),
    ("HERO_START_Y", ""),
    ("VRAM_TILES", "the VRAM layout, in words"),
    // Where the background tilemap goes. The upper layer's base has no
    // field: it is the high nibble of BG12NBA_VALUE, and the record is full.
    ("VRAM_MAP", ""),
    ("VRAM_SPRITE", ""),
    ("VRAM_WINDOW", "0 if this ROM carries no message window"),
    ("VRAM_WINDOW_MAP", "and its own 32x32 tilemap"),
    ("MAP_TILES", "how many background tiles, for the DMA"),
    ("MAP_CGRAM", "how many CGRAM words"),
    ("ABOVE_TILES", ""),
    ("ABOVE_CGRAM", ""),
    ("SPRITE_TILES", ""),
    ("SPRITE_CGRAM", ""),
    ("NPC_COUNT", "how many NPCs with a CharSet"),
    (
        "EV_COUNT",
        "how many events the map has, with or without a graphic",
    ),
    (
        "TIMER_BASE",
        "the first tile of the timer digits, 0 if there are none",
    ),
    (
        "RAIN_BASE",
        "the first tile of the raindrops, 0 if there are none",
    ),
    ("ACTOR_COUNT", "how many party leader candidates"),
    ("PAGE_COUNT", "how many event pages have to be resolved"),
    (
        "ROUTE_GRAPHIC_COUNT",
        "how many distinct graphics command 34 asks for",
    ),
];

/// The record's 8-bit fields.
pub const MAP_BYTES: [(&str, &str); 8] = [
    (
        "OBSEL_VALUE",
        "8x8 and 32x32 objects, and the page of their tiles",
    ),
    ("BG12NBA_VALUE", "the tile pages of BG1 and BG2"),
    ("ABOVE_FIRST", "which CGRAM entry the upper layer starts at"),
    ("TIMER_PAL", "the sprite palette of the timer digits"),
    ("RAIN_PAL", "the sprite palette of the raindrops"),
    // A byte and not a scalar because the record is at exactly its 128. A
    // block's tile is always a multiple of four and less than 512.
    (
        "TURN_TILE4",
        "the tile of the turn slot divided by four, or $FF",
    ),
    // The terrain, which is what `StoreTerrainID` answers: an index into the
    // database's terrains, which does not go over 255.
    ("TERRAIN_OUTSIDE", "the terrain of a cell outside the map"),
    (
        "TERRAIN_PLANE",
        "the terrain of the whole map, or 0 if there is a table",
    ),
];

/// The record's pointers, to the map's data blocks.
pub const MAP_POINTERS: [&str; 17] = [
    "map_tiles",
    "map_cgram",
    "above_tiles",
    "above_cgram",
    "sprite_tiles",
    "sprite_cgram",
    "map_cells",
    "map_blocks",
    "block_pass",
    "block_terrain",
    "npc_table",
    "actor_table",
    "pages",
    "ev_pos",
    "npc_poses",
    "route_graphic",
    // The ChipSet animation: the two tile runs and their drawings.
    "anim_tiles",
];

/// The pointers go four bytes at a time even though they are three: the
/// low part of each always lands on an even address, which is how it is
/// read with the accumulator in 16 bits.
pub const MAP_PTR_STEP: usize = 4;

/// Where the pointers start: right after the scalars and the bytes, rounded
/// up to their step. **It is computed and not written by hand**: written by
/// hand it already failed once —a scalar more left `ABOVE_FIRST` and the
/// first pointer at the same offset, and the screen came out a flat
/// colour—, and neither end can see that.
pub const MAP_PTR_BASE: usize =
    (MAP_SCALARS.len() * 2 + MAP_BYTES.len()).div_ceil(MAP_PTR_STEP) * MAP_PTR_STEP;

const _: () = assert!(
    MAP_PTR_BASE + MAP_POINTERS.len() * MAP_PTR_STEP <= MAP_STRIDE,
    "the map record doesn't fit in its stride"
);

/// An event page: which event it belongs to, what activates it, and where
/// its code is.
pub const PAGE_BYTES: usize = 32;
/// How many pages a map's table can have: the console walks it with a
/// 16-bit offset (`page_ofs`, and `pick_by_ev` keeps it per event, with
/// `$FFFD` and up as sentinels), so the last page has to start below
/// `$FFFD` —2048 pages of 32 bytes—. It is the bound of the test pages too,
/// which are one event of one map, with that map's own pages.
pub const MAX_PAGES: usize = 0x1_0000 / PAGE_BYTES;
/// No turn slot: the map has no still event that turns around.
pub const TURN_NONE: u32 = 0xFFFF;
/// A leader candidate's colours, as CGRAM words.
pub const ACTOR_COLORS: usize = 2 * OBJ_COLORS;
/// A leader candidate: id, palette, its colours and twelve 24-bit pointers
/// to its poses.
pub const ACTOR_BYTES: usize = 2 + ACTOR_COLORS + 3 * 12;
/// How many distinct graphics command 34 can ask for in a map: the route
/// carries the index in a byte. The RAM table is not this big: it is sized
/// by the cartridge's map that asks for most —`route_gfx_buf` in the
/// runtime's far_ram.s—. Until 2026-10-19 it was eight, in bank 0, and
/// Frozen World's plate menu asks for 28.
pub const ROUTE_GFX_MAX: usize = 255;

/// An event in the position table: x and y in cells, 16 bits each.
pub const EV_STRIDE: usize = 4;
/// How many events the console's RAM holds per map. Measured against A
/// Blurred Line, whose most populated map has 114.
pub const EV_MAX: usize = 120;
/// A twin behind the positions: x and y in cells and its event's index,
/// 16 bits each. See [`ev_pos_bytes`].
pub const TWIN_STRIDE: usize = 6;
/// How many forced routes can be running at once on events.
pub const ROUTE_EV_MAX: usize = 12;
/// How many flashes can be running at once.
pub const FLASH_MAX: usize = 4;
/// How many events with a parallel page there can be at once in a map.
/// Measured against A Blurred Line: forty obstacles of the car chase.
pub const PARALLEL_MAX: usize = 48;
/// A drawn event in the console's RAM: position, sort key, tile and
/// attributes, its event, its pose table entry, where it faces, the pose in
/// VRAM, its speed, whether it is drawn and what its tile lets through.
pub const NPC_STRIDE: usize = 16;
/// In +9: this NPC does not walk.
pub const NPC_STILL: u8 = 0xFF;
/// How many drawn events the table holds: Wally's, which leaves out the
/// rows that do not fit.
pub const NPC_MAX: usize = wally::sprites::npc::NPC_MAX;

/// The ChipSet's animation table: one entry per map, eight bytes a family.
pub const ANIM_STRIDE: usize = 16;
pub const ANIM_FAM_STRIDE: usize = ANIM_STRIDE / 2;

/// The two tile families the ChipSet animates, with how many drawings each
/// one has, in the order their runs go to VRAM, by the name the maps'
/// stage gives them.
pub const FAMILIES: [(&str, usize); 2] = [("water", 3), ("animated", 4)];

/// The 4-byte pointer to a map's block, by the record's name.
pub type Labels = HashMap<&'static str, String>;

/// The poses of each changing character, by the labels of their blocks.
pub type PoseLabels = HashMap<(String, i64), Vec<String>>;

/// A map's layout.
pub fn layout_of(map: &Map) -> Result<&'static Layout> {
    vram::LAYOUTS
        .iter()
        .find(|l| l.name == map.layout)
        .ok_or_else(|| {
            Bad::new(format!(
                "map {}: there is no VRAM layout {:?}",
                map.id, map.layout
            ))
        })
}

/// A drawn event, as the console's table carries it.
#[derive(Debug, Clone)]
pub struct NpcRow {
    pub x: i64,
    pub y: i64,
    pub tile: u32,
    pub palette: u32,
    pub layer: i64,
    pub event: i64,
    pub dir: i64,
    pub pose: i64,
    pub poses: Option<usize>,
    pub speed: i64,
    /// Whether it starts stepping in place: bit 7 of its +13.
    pub animates: bool,
    /// Whether some page of it can make it step in place: what the row
    /// count of `anim_table` counts.
    pub can_step: bool,
    /// Whether others animate in its slot: it uploads its pose even hidden.
    pub leads: bool,
    pub visible: bool,
    /// Whether the page it is seen with at load is translucent.
    pub translucent: bool,
    pub tile_pass: Option<i64>,
    /// Drawn into the background: its number among them and which of its
    /// characters it starts with. See [`crate::posed`].
    pub posed: Option<(i64, i64)>,
    /// A mask behind BG1: a decoration painted below the hero and kept as
    /// an event, at object priority 0. See wally's `Decoration::mask`.
    pub mask: bool,
    /// Drawn with a tile, as 8x8 objects: its tile byte is its look, and
    /// bit 7 of its attributes says so. See [`crate::tiled`].
    pub tiled: bool,
}

/// The drawn events ready for the console, already sorted the way RM2k draws
/// them: first by layer, then by Y, X and id, from front to back —on the
/// console the object with the lowest OAM index is shown on top—. This
/// initial order also rules afterwards: the console re-sorts the walking ones
/// with an insertion that keeps the order of ties.
///
/// The ones that walk carry which entry of the pose table their twelve are
/// in, so the console uploads them on the fly.
pub fn npc_table(map: &Map) -> Result<Vec<NpcRow>> {
    let sprite = map.sprite.as_ref();
    let movable: BTreeSet<i64> = map.movable.iter().copied().collect();
    let with: BTreeMap<i64, i64> = map
        .animates_with
        .iter()
        .map(|&[e, whose]| (e, whose))
        .collect();
    let leaders: BTreeSet<i64> = with.values().copied().collect();
    // The ones some page makes step in place.
    let stepping: BTreeSet<i64> = map
        .pages
        .iter()
        .filter(|p| p.steps && p.own_route.is_none())
        .map(|p| p.event)
        .collect();
    let mut order: Vec<&crate::request::Npc> = map.npcs.iter().collect();
    // `GetScreenZ`: the layer on top, then Y, X and the id. The table index
    // stands for the id: the events come sorted by id.
    order.sort_by_key(|n| std::cmp::Reverse((n.layer, n.y, n.x, n.event)));
    let mut rows = Vec::new();
    let shared = sprite.and_then(|s| s.shared.as_ref());
    for npc in order {
        // Drawn into the background: no slot, no palette; the row says
        // which and the console writes its cell. See [`crate::posed`].
        if let Some([p, g]) = npc.posed {
            rows.push(NpcRow {
                x: npc.x * 16,
                y: npc.y * 16,
                tile: p as u32,
                palette: 0,
                layer: npc.layer,
                event: npc.event,
                dir: npc.pose / 3,
                pose: npc.pose,
                poses: None,
                speed: npc.speed,
                animates: false,
                can_step: false,
                leads: false,
                visible: npc.visible,
                translucent: npc.translucent,
                tile_pass: npc.tile_pass,
                posed: Some((p, g)),
                mask: false,
                tiled: false,
            });
            continue;
        }
        // Drawn with a tile, as 8x8 objects: no slot and no poses; its
        // tile byte says which look, and the console draws its quarters.
        // See [`crate::tiled`].
        let looks = sprite.and_then(|s| s.tiled.as_ref());
        if looks.is_some_and(|t| t.events.contains(&(npc.event as usize))) {
            let (Some(look), Some(looks)) = (npc.tiled, looks) else {
                return Err(Bad::new(format!(
                    "map {}: event {} is drawn with a tile and its row has no look",
                    map.id, npc.event
                )));
            };
            rows.push(NpcRow {
                x: npc.x * 16,
                y: npc.y * 16,
                tile: look as u32,
                palette: looks.looks[look as usize].2 as u32,
                layer: npc.layer,
                event: npc.event,
                dir: npc.pose / 3,
                pose: npc.pose,
                poses: None,
                speed: npc.speed,
                animates: false,
                can_step: false,
                leads: false,
                visible: npc.visible,
                translucent: npc.translucent,
                tile_pass: npc.tile_pass,
                posed: None,
                mask: false,
                tiled: true,
            });
            continue;
        }
        let walks = movable.contains(&npc.event);
        // One that takes turns in a shared slot is drawn with its own
        // character's palette: the slot's is only the first one's.
        let turns = shared.and_then(|s| s.events.iter().find(|e| e.0 as i64 == npc.event));
        let wanted = if let Some(&(_, slot, ..)) = turns {
            Slot::Shared { shared: slot }
        } else if walks {
            Slot::Event {
                event: npc.event as usize,
            }
        } else if let Some(&whose) = with.get(&npc.event) {
            // A still one that animates in its twin's slot: it shows the
            // pose the other uploads, and uploads nothing.
            Slot::Event {
                event: whose as usize,
            }
        } else {
            Slot::Still {
                charset: npc.charset.clone(),
                index: npc.index as i32,
                pose: npc.pose as i32,
            }
        };
        // In a map with a cache of slots nobody has one: the row carries the
        // still pose it starts with in its tile byte —0 if it walks—, and
        // the console finds it a slot when it comes into view. See
        // `cache_table`.
        //
        // A still one that animates in its twin's slot asks for that one's
        // own: it carries its key, 128 plus the twin, in the tile byte, and
        // its twelve poses, which the console uploads from when it is the
        // first of them to come into view. See `cache_want`.
        let cached = sprite
            .and_then(|s| s.cache.as_ref())
            .map(|c| c.events.iter().find(|e| e.0 as i64 == npc.event));
        let twin = with.get(&npc.event).copied().filter(|_| cached.is_some());
        let (tile, palette) = match cached {
            Some(Some(&(_, _, palette))) if twin.is_some() => {
                let whose = twin.unwrap();
                if !(0..0x80).contains(&whose) {
                    return Err(Bad::new(format!(
                        "map {}: event {} animates in {whose}'s slot of the cache, and a cache's key names \
                         events below 128",
                        map.id, npc.event
                    )));
                }
                (0x80 | whose as u32, palette as u32)
            }
            Some(Some(&(_, key, palette))) => (key.unwrap_or(0) as u32, palette as u32),
            Some(None) => {
                return Err(Bad::new(format!(
                    "map {}: event {} is drawn and the cache does not know it",
                    map.id, npc.event
                )))
            }
            None => {
                let place = sprite.and_then(|s| s.place.iter().find(|(slot, ..)| *slot == wanted));
                let Some(&(_, block, palette)) = place else {
                    return Err(Bad::new(format!(
                        "map {}: event {} is drawn and has no slot in the sprite bank",
                        map.id, npc.event
                    )));
                };
                (block_tile(block), turns.map_or(palette, |t| t.3 as u32))
            }
        };
        let poses = if walks || twin.is_some() {
            let animated = sprite.map(|s| s.animated.as_slice()).unwrap_or(&[]);
            Some(
                animated
                    .iter()
                    .position(|(c, i)| *c == npc.charset && *i == npc.index)
                    .ok_or_else(|| {
                        Bad::new(format!(
                            "map {}: event {} walks without its poses",
                            map.id, npc.event
                        ))
                    })?,
            )
        } else {
            None
        };
        // One that draws others beside it too stands past its cell: see
        // `wally::joined`. Nothing moves it, so nothing puts it back.
        let nudge = sprite
            .and_then(|s| s.cache.as_ref())
            .and_then(|c| c.joined.get(&(npc.event as usize)))
            .map_or(0, |&n| n as i64);
        rows.push(NpcRow {
            x: npc.x * 16 + nudge,
            y: npc.y * 16,
            tile,
            palette,
            layer: npc.layer,
            event: npc.event,
            dir: npc.pose / 3,
            pose: npc.pose,
            poses,
            speed: npc.speed,
            // The ones that step in place: their column comes from the
            // game clock until a route takes them, and then from its slot.
            // One with poses to step with: a still one whose look did not
            // fit has none. From there on it is its page's to say: see
            // `row_steps` in the runtime's event_pages.s.
            animates: twin.is_some() || walks && npc.steps,
            can_step: twin.is_some() || walks && (npc.steps || stepping.contains(&npc.event)),
            leads: leaders.contains(&npc.event),
            visible: npc.visible,
            translucent: npc.translucent,
            tile_pass: npc.tile_pass,
            posed: None,
            mask: npc.mask,
            tiled: false,
        });
    }
    if rows.len() > NPC_MAX {
        return Err(Bad::new(format!(
            "map {} has {} NPCs and {NPC_MAX} fit in OAM",
            map.id,
            rows.len()
        )));
    }
    Ok(rows)
}

/// How RM2k sorts: first the layer and only then the Y, in one 16-bit key.
pub fn sort_key(layer: i64, y: i64) -> i64 {
    (layer << 12) | (y & 0x0FFF)
}

/// The table of drawn events: [`NPC_STRIDE`] bytes each.
pub fn npc_bytes(rows: &[NpcRow]) -> Vec<u8> {
    let mut out = Vec::with_capacity(NPC_STRIDE * rows.len());
    let word = |out: &mut Vec<u8>, v: i64| out.extend_from_slice(&(v as u16).to_le_bytes());
    for npc in rows {
        word(&mut out, npc.x);
        word(&mut out, npc.y);
        // The key goes with the Y in pixels, which is how the console
        // computes the hero's.
        word(&mut out, sort_key(npc.layer, npc.y));
        out.push((npc.tile & 0xFF) as u8);
        // vhoopppN: the events marked "above" go at priority 2, the rest
        // share 1 with the hero; a mask at 0, behind BG1, which draws its
        // piece —see wally's `Decoration::mask`—. Its row sorts as the
        // events above the hero do, before him in OAM, which is what makes
        // it hide him. Its one page never changes —a decoration has no
        // conditions and nobody names it—, so `page_graphic` never puts
        // the page's priority back.
        let priority = if npc.mask {
            0
        } else if npc.layer == LAYER_ABOVE {
            OBJ_PRIORITY_ABOVE
        } else {
            OBJ_PRIORITY
        };
        out.push(match npc.posed {
            Some((_, g)) => crate::posed::attributes(g as u8),
            // Its look in the tile byte, and bit 7: see [`crate::tiled`].
            None if npc.tiled => crate::tiled::attributes(priority, npc.palette),
            None => (priority | ((npc.palette & 0x07) << 1) | ((npc.tile >> 8) & 0x01)) as u8,
        });
        // The event's index goes always: it is the last tie-breaker of the
        // drawing order.
        out.push(npc.event as u8);
        out.push(npc.poses.map_or(NPC_STILL, |k| k as u8));
        out.push(npc.dir as u8);
        out.push(0);
        // +12: the pose in VRAM, which on loading is its page's.
        out.push(npc.pose as u8);
        // +13: its page's speed, in bit 7 whether it steps in place and no
        // route's slot does it for it, and in bit 6 whether others animate
        // in its slot —`animate_still` uploads its pose even when it is
        // hidden—. The console keeps bits 3 to 5 for one that is stopping:
        // see `row_steps` in event_pages.s.
        out.push(
            (npc.speed | if npc.animates { 0x80 } else { 0 } | if npc.leads { 0x40 } else { 0 })
                as u8,
        );
        // +14: 0 if it is not drawn, else one plus twice its transparency,
        // which starts at 3 on a translucent page —see `ev_transparency` in
        // runtime/far_npcs.s—; +15: the passage bits its tile imposes.
        out.push(match (npc.visible, npc.translucent) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 1 + 2 * 3,
        });
        out.push(npc.tile_pass.map_or(0xFF, |t| t as u8));
    }
    out
}

/// The terrain the whole map has, or 0 if it has more than one: 0 is not
/// a terrain, so it says "there is a table".
pub fn terrain_plane(terrain: &[u8]) -> u8 {
    let unique: BTreeSet<u8> = terrain.iter().copied().collect();
    if unique.len() == 1 {
        *unique.iter().next().unwrap()
    } else {
        0
    }
}

/// The terrain block: one byte if the map is flat —shared by every flat map
/// with the same terrain—, the table if not.
pub fn map_terrain(terrain: &[u8]) -> Vec<u8> {
    match terrain_plane(terrain) {
        0 => terrain.to_vec(),
        plane => vec![plane],
    }
}

/// The sprite palettes as CGRAM bytes: sixteen entries each, index 0 the
/// backdrop's —it takes its place even if it is transparent—, and the
/// leftover ones padded.
pub fn sprite_colors_bytes(map: &Map) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(sprite) = &map.sprite {
        for palette in &sprite.palettes {
            out.extend_from_slice(&cgram_word(BACKDROP).to_le_bytes());
            for &color in palette {
                out.extend_from_slice(&cgram_word(color).to_le_bytes());
            }
            out.resize(out.len() + 2 * (COLORS_PER_PALETTE - 1 - palette.len()), 0);
        }
    }
    out
}

/// Where each event starts, in cells and in the map's order: the whole map,
/// drawn or not, because a forced route can land on an invisible one.
///
/// Behind them, the twins: a word with how many, and then
/// [`TWIN_STRIDE`] bytes each —x and y in cells, and the index of the event
/// whose row it shares—. The load copies only the positions, `EV_COUNT`
/// of them, to `ev_pos_buf`; `twin_in_cell` reads the rest in place.
pub fn ev_pos_bytes(map: &Map) -> Result<Vec<u8>> {
    if map.events.len() > EV_MAX {
        return Err(Bad::new(format!(
            "map {} has {} events and the ROM's RAM holds {EV_MAX}",
            map.id,
            map.events.len()
        )));
    }
    let mut out = Vec::new();
    for [x, y] in &map.events {
        out.extend_from_slice(&(*x as u16).to_le_bytes());
        out.extend_from_slice(&(*y as u16).to_le_bytes());
    }
    out.extend_from_slice(&(map.twins.len() as u16).to_le_bytes());
    for &[x, y, owner] in &map.twins {
        if !(0..map.events.len() as i64).contains(&owner) {
            return Err(Bad::new(format!(
                "map {}: a twin at ({x}, {y}) shares the row of event {owner}, and the map has {}",
                map.id,
                map.events.len()
            )));
        }
        for v in [x, y, owner] {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
    }
    Ok(out)
}

/// The map's ChipSet animation drawings, one after the other in VRAM order.
pub fn anim_bytes(map: &Map) -> Vec<u8> {
    runs_bytes(&map.runs)
}

/// [`anim_bytes`] of some runs: a map's, or one of its variants'.
pub fn runs_bytes(runs: &[Run]) -> Vec<u8> {
    let mut data = Vec::new();
    for (family, _) in FAMILIES {
        if let Some(run) = runs.iter().find(|r| r.family == family) {
            for drawing in &run.drawings {
                data.extend_from_slice(drawing);
            }
        }
    }
    data
}

/// What the console decompresses of a map's variant, by class, as
/// [`raw_blocks`] says it of a map: its tiles, its animation, and the map's
/// grid with the variant's block table behind it. No sprites and no
/// bytecode: those are the map's.
pub fn variant_raw(map: &Map, v: &Variant) -> crate::materials::RawBlocks {
    let mut raw = crate::materials::RawBlocks::new();
    raw.insert("map_tiles".into(), v.tiles.clone());
    raw.insert("above_tiles".into(), v.above_tiles.clone());
    raw.insert("anim_tiles".into(), runs_bytes(&v.runs));
    raw.insert("map_cells".into(), map.grid());
    raw.insert("map_ram".into(), map_ram(&v.blocks, &v.block_pass, &[]));
    raw
}

/// The most records `map_table` holds: `map_ofs` is the record's offset in
/// sixteen bits —see `enter_map` and `tileset.s` in the runtime—.
pub const RECORDS_MAX: usize = 0x1_0000 / MAP_STRIDE;

/// `tileset_table`'s entries, eight bytes: the record's offset in
/// `map_table`, the 24-bit pointer to its block table alone, compressed,
/// whether it draws otherwise than the map —never the map's own—, and how
/// many entries the map has, the same in each.
pub const TILESET_STRIDE: usize = 8;

/// A map's variants' blocks and records: per variant, its tiles, colours,
/// animation and terrain, its grid with its block table behind it —what
/// `lz2_grid` decompresses when the record is the current one, after a
/// battle—, and its block table alone, which is what `tileset.s`
/// decompresses to swap it in. And the map's own block table alone, for
/// swapping the map's back. `own` is the map's labels, which each variant's
/// record starts from.
pub fn variant_data(
    map: &Map,
    number: usize,
    rows: &[NpcRow],
    own: &Labels,
    materials: &mut Materials,
    out: &mut Inc,
) -> Result<(Vec<VariantRecord>, Vec<String>)> {
    let layout = layout_of(map)?;
    let mut records = Vec::new();
    let mut alone = Vec::new();
    let keep = |out: &mut Inc, (label, text): (String, String)| {
        if !text.is_empty() {
            out.line(&text);
        }
        label
    };
    let ram = map_ram(&map.blocks, &map.block_pass, &map.block_shade);
    alone.push(keep(out, materials.store_compressed("map_ram", &ram)));
    let grid = map.grid();
    for (k, v) in map.variants.iter().enumerate() {
        let whose = format!("map {}, ChipSet {}", map.id, v.chipset);
        if v.blocks.len() != map.blocks.len() || v.block_pass.len() != map.block_pass.len() {
            return Err(Bad::new(format!(
                "{whose}: its block table is not the map's size, and it goes where the map's does"
            )));
        }
        for (count, name, room) in [
            (v.tiles.len() / BYTES_PER_TILE, "tiles", layout.tiles.count),
            (v.above_tiles.len() / 32, "upper tiles", layout.above.count),
        ] {
            if count > room as usize {
                return Err(Bad::new(format!(
                    "{whose}: in the map's VRAM layout, {name} need {count} tiles and {room} fit"
                )));
            }
        }
        let mut labels = own.clone();
        for (name, data) in [
            ("map_tiles", v.tiles.clone()),
            ("map_cgram", v.cgram.clone()),
            ("above_tiles", v.above_tiles.clone()),
            ("above_cgram", v.above_cgram.clone()),
            ("block_terrain", map_terrain(&v.block_terrain)),
            ("anim_tiles", runs_bytes(&v.runs)),
        ] {
            let stored = if COMPRESSED_KINDS.contains(&name) {
                materials.store_compressed(name, &data)
            } else {
                materials.store(name, &data)
            };
            labels.insert(name, keep(out, stored));
        }
        let ram = map_ram(&v.blocks, &v.block_pass, &[]);
        let joined = materials.store_compressed_joined(&[("map_cells", &grid), ("map_ram", &ram)]);
        labels.insert("map_cells", keep(out, joined));
        alone.push(keep(out, materials.store_compressed("map_ram", &ram)));
        let mut fields = map_fields(map, layout, rows);
        for (name, value) in [
            ("MAP_TILES", (v.tiles.len() / BYTES_PER_TILE) as i64),
            ("MAP_CGRAM", (v.cgram.len() / 2) as i64),
            ("ABOVE_TILES", (v.above_tiles.len() / 32) as i64),
            ("ABOVE_CGRAM", (v.above_cgram.len() / 2) as i64),
            ("ABOVE_FIRST", v.above_first * COLORS_PER_PALETTE as i64),
            ("TERRAIN_OUTSIDE", v.terrain_outside),
            ("TERRAIN_PLANE", terrain_plane(&v.block_terrain).into()),
        ] {
            fields.insert(name, value);
        }
        records.push(VariantRecord {
            number,
            k: k + 1,
            chipset: v.chipset,
            draws: v.draws,
            fields,
            labels,
        });
    }
    Ok((records, alone))
}

/// `ChangeMapTileset`'s tables, for `tileset.s`: `tileset_maps`, a word per
/// map in the order of `map_table` —where its entries start in
/// `tileset_table`, or $FFFF if it has no variants—, and `tileset_table`,
/// per map that has them its own entry and then one per variant, of
/// [`TILESET_STRIDE`] bytes. `alone` is, per map, the labels of the block
/// tables alone that [`variant_data`] stored, the map's first.
pub fn tileset_table(
    out: &mut Inc,
    maps: &[Map],
    variants: &[VariantRecord],
    alone: &BTreeMap<usize, Vec<String>>,
) -> Result<()> {
    let records = maps.len() + variants.len();
    if records > RECORDS_MAX {
        return Err(Bad::new(format!(
            "the maps and their ChipSet variants are {records} records, and `map_ofs` reaches \
             {RECORDS_MAX}"
        )));
    }
    let entries: usize = alone.values().map(Vec::len).sum();
    let mut starts = vec!["$FFFF".to_string(); maps.len()];
    out.line(".segment \"RODATA\"");
    out.line("; `ChangeMapTileset`'s variants: see `tileset.s`. Assembled only in a");
    out.line("; cartridge that has some.");
    out.line("tileset_variants = 1");
    out.constant("TILESET_STRIDE", TILESET_STRIDE);
    let mut table = Inc::default();
    table.declare("tileset_table", TILESET_STRIDE * entries);
    let mut at = 0;
    for (&number, labels) in alone {
        starts[number] = format!("${at:04X}");
        let count = labels.len();
        let mut entry = |record: usize, label: &str, draws: bool, what: String| {
            table.line(&format!("    .word ${:04X} ; {what}", record * MAP_STRIDE));
            table.line(&format!(
                "    .byte <({label}), >({label}), ^({label}), {}, {count}, $00",
                u8::from(draws)
            ));
        };
        let map = &maps[number];
        // The map's own does not draw otherwise than the map: coming back to
        // it uploads its drawing again only if the one it leaves drew
        // otherwise, which `tileset.s` reads from that one's entry.
        let ours: Vec<&VariantRecord> = variants.iter().filter(|v| v.number == number).collect();
        entry(
            number,
            &labels[0],
            false,
            format!("map {} {}, its own ChipSet", map.id, quoted(&map.name)),
        );
        for (v, label) in ours.iter().zip(&labels[1..]) {
            let record = maps.len()
                + variants
                    .iter()
                    .position(|w| std::ptr::eq(w, *v))
                    .expect("a variant of the table");
            entry(record, label, v.draws, format!("its ChipSet {}", v.chipset));
        }
        at += TILESET_STRIDE * labels.len();
    }
    out.words("tileset_maps", starts);
    out.push_str(&table.into_text());
    Ok(())
}

/// What the console decompresses of a map, by class.
pub fn raw_blocks(map: &Map) -> Result<crate::materials::RawBlocks> {
    let mut raw = crate::materials::RawBlocks::new();
    raw.insert("map_tiles".into(), map.tiles.clone());
    raw.insert("above_tiles".into(), map.above_tiles.clone());
    raw.insert(
        "sprite_tiles".into(),
        map.sprite
            .as_ref()
            .map_or_else(Vec::new, |s| s.tiles.clone()),
    );
    raw.insert("anim_tiles".into(), anim_bytes(map));
    raw.insert("map_cells".into(), map.grid());
    raw.insert(
        "map_ram".into(),
        map_ram(&map.blocks, &map.block_pass, &map.block_shade),
    );
    // A map whose bytecode stays in the cartridge decompresses none: see
    // [`code_in_rom`].
    let code = if code_in_rom(map) {
        Vec::new()
    } else {
        map.evcode.clone()
    };
    raw.insert("map_code".into(), code);
    // And its page table behind the bytecode, or nothing if it stays in the
    // cartridge: see [`pages_in_wram`].
    let pages = if pages_in_wram(map) {
        page_bytes(map, 0)?
    } else {
        Vec::new()
    };
    raw.insert("map_pages".into(), pages);
    Ok(raw)
}

/// The largest block of a map's bytecode in the cartridge: one bank,
/// because the routes and the battle animation add their offsets to the
/// page's pointer without carrying into the bank byte —see `op_route`—, so
/// a page cannot cross one. A map with more goes in several blocks, each
/// with whole pages: see [`rom_code_chunks`].
pub const ROM_CODE_MAX: usize = 0x10000;

/// A map's code block cut into pieces of up to [`ROM_CODE_MAX`] bytes, each
/// with whole pages and routes, as `(where it starts in the block, its
/// bytes)`. It can be cut anywhere a page or a route starts because nothing
/// in a page points into another: its jumps are offsets from where it
/// starts —see `lay_out_code` in the converter—.
pub fn rom_code_chunks(map: &Map) -> Result<Vec<(usize, &[u8])>> {
    let code = &map.evcode;
    let mut starts: BTreeSet<usize> = BTreeSet::from([0, code.len()]);
    for page in &map.pages {
        if page.has_code {
            starts.insert(page.offset);
        }
        if page.own_route.is_some() {
            starts.insert(page.route_offset);
        }
    }
    let starts: Vec<usize> = starts.into_iter().filter(|&s| s <= code.len()).collect();
    let mut chunks: Vec<(usize, &[u8])> = Vec::new();
    let mut from = 0;
    for pair in starts.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if end - start > ROM_CODE_MAX {
            return Err(Bad::new(format!(
                "map {}: a page's bytecode is {} bytes, and one page has to fit in a bank, \
                 {ROM_CODE_MAX}: see `rom_code_chunks` in rm2k-snes-mapdata",
                map.id,
                end - start
            )));
        }
        if end - from > ROM_CODE_MAX {
            chunks.push((from, &code[from..start]));
            from = start;
        }
    }
    if from < code.len() || chunks.is_empty() {
        chunks.push((from, &code[from..]));
    }
    Ok(chunks)
}

/// Whether a map's bytecode stays in the cartridge, uncompressed, instead of
/// going to WRAM behind its grid: only when it does not fit there, either
/// over its LZ2 reserve —which is also what `CODE_CARRY` holds— or over what
/// the grid and the block table leave of bank $7F's upper half. The other
/// maps stay as they were, byte for byte.
///
/// The page table then points into the cartridge, and nothing else in the
/// runtime has to know: the interpreter, the routes and the battle animation
/// take the bank from the page's pointer; `carry_one` leaves a pointer
/// outside bank $7F where it is, which is right, because the cartridge does
/// not change with the map; and the map's `map_code` entry says the bytecode
/// is 0 bytes long behind the grid and names an empty stream, so `lz2_grid`
/// decompresses nothing and `carry_one` never takes a pointer into
/// `CODE_CARRY` for one of this map's because it fell in its range.
///
/// Why not every map: see the task `map-streams-that-dont-fit-in-wram.md`,
/// where it was measured —in short, the ROM it costs uncompressed against a
/// few frames of decompression when loading—.
///
/// "What the grid leaves" stops short of the half's top, which is
/// `GRID_TOP`'s on every map: see [`BEHIND_ROOM`].
pub fn code_in_rom(map: &Map) -> bool {
    !crate::materials::code_behind_grid(
        map.cells.len() / 2,
        map.blocks.len() / crate::materials::BLOCK_BYTES,
        map.ram_len(),
        map.evcode.len(),
    )
}

/// What the build says of a map whose bytecode stays in the cartridge, with
/// how far over it is: nothing is lost, but it goes there uncompressed, and
/// nothing else tells that a map went from one side to the other.
fn code_in_rom_note(map: &Map) -> Option<String> {
    if !code_in_rom(map) {
        return None;
    }
    let behind = BEHIND_ROOM.saturating_sub(code_offset(map));
    let room = behind.min(LZ2_CAP_CODE);
    let code = map.evcode.len();
    Some(format!(
        "map {}: its bytecode is {code} bytes, {} over the {room} that fit in WRAM, \
         and runs from the cartridge",
        map.id,
        code - room
    ))
}

/// Where the pointers into what lives behind the grid land: WRAM addresses,
/// which the converter knows because it is the one that lays it out —the
/// grid's second half, then the block table, then its passability, then
/// the bytecode—, and the runtime does not compute: `lz2_grid` only
/// decompresses each stream where the one before ended. If both sides
/// disagreed, `test_decompressed_load.py` sees it. `evcode` is where the
/// bytecode starts, which the page table adds each page's offset to.
pub fn map_ram_pointers(map: &Map) -> [(&'static str, String); 3] {
    let start = grid_high_used(map.grid().len());
    let pass = start + map.blocks.len();
    let code = pass + map.block_pass.len() + map.block_shade.len();
    [
        ("map_blocks", format!("GRID_HIGH + ${start:04X}")),
        ("block_pass", format!("GRID_HIGH + ${pass:04X}")),
        ("evcode", format!("GRID_HIGH + ${code:04X}")),
    ]
}

/// The grid's second half in WRAM, as a number: see
/// [`crate::materials::GRID_HIGH_AT`]. `test_decompressed_load.py` checks
/// that what is built with it lands where the runtime says.
const GRID_HIGH: usize = crate::materials::GRID_HIGH_AT;

/// Where a map's bytecode starts behind its grid, as an offset from
/// `GRID_HIGH`: the same as `evcode` in [`map_ram_pointers`].
fn code_offset(map: &Map) -> usize {
    grid_high_used(map.grid().len()) + map.ram_len()
}

/// Whether a map's page table goes to WRAM, right behind its bytecode, in
/// an LZ2 stream joined to the bytecode's —see `lz2_grid` in the runtime's
/// `decompress.s`—, instead of staying in the cartridge raw. The console
/// reads it with `[page_ptr], y` wherever the record's `pages` points, so
/// nothing else has to know.
///
/// Only a map whose bytecode is in WRAM too: the table's code pointers have
/// to be numbers to be compressed, and those of a map whose bytecode stayed
/// in the cartridge are labels the linker sets —see [`code_in_rom`]—. And
/// only if it fits in what the grid, the block table and the bytecode leave
/// of bank $7F's upper half; a map with no pages keeps its one-byte block.
///
/// Until 2026-11-16 every table stayed in the cartridge: 193 KB raw in A
/// Blurred Line's `release`, about 68 KB in LZ2. See the task
/// `event-page-records-compressed-behind-the-grid.md`.
pub fn pages_in_wram(map: &Map) -> bool {
    !map.pages.is_empty()
        && !code_in_rom(map)
        && code_offset(map) + map.evcode.len() + PAGE_BYTES * map.pages.len() <= BEHIND_ROOM
}

/// Where a map's page table lands in WRAM when [`pages_in_wram`], as an
/// offset from `GRID_HIGH`: right where its bytecode ends, which is where
/// the decompressor leaves off.
fn pages_offset(map: &Map) -> usize {
    code_offset(map) + map.evcode.len()
}

/// The bytes of a map's page table with its code pointers resolved into
/// WRAM, for [`pages_in_wram`]: the same lines [`page_table_with`] writes
/// for the cartridge, assembled here, so both places carry one layout.
pub fn page_bytes(map: &Map, number: usize) -> Result<Vec<u8>> {
    let code = GRID_HIGH + code_offset(map);
    let text = page_table_with(&PageMap::of(map), number, &|offset| {
        format!("${:06X}", code + offset)
    });
    let bytes = crate::asm::numeric_bytes(&text).map_err(|operand| {
        Bad::new(format!(
            "map {}: the page table carries `{operand}`, which is not a number, and it goes to \
             WRAM compressed",
            map.id
        ))
    })?;
    debug_assert_eq!(bytes.len(), PAGE_BYTES * map.pages.len());
    Ok(bytes)
}

/// The values of a map's record, by field.
fn map_fields(map: &Map, layout: &Layout, rows: &[NpcRow]) -> HashMap<&'static str, i64> {
    let [width, height] = map.tilemap;
    let sprite = map.sprite.as_ref();
    let cell = 8;
    let turn_tile = sprite
        .and_then(|s| s.turn_block)
        .map_or(TURN_NONE, block_tile);
    let name_select = second_table_in(map, layout).0 as i64;
    let fields: [(&'static str, i64); 34] = [
        ("MAP_BW", map.size[0]),
        ("MAP_BH", map.size[1]),
        ("CAM_MAX_X", (width * cell - 256).max(0)),
        ("CAM_MAX_Y", (height * cell - 224).max(0)),
        ("HERO_MAX_X", width * cell - 16),
        ("HERO_MAX_Y", height * cell - 16),
        ("HERO_START_X", map.start[0] * 16),
        ("HERO_START_Y", map.start[1] * 16),
        ("VRAM_TILES", layout.tiles.base.into()),
        ("VRAM_MAP", layout.map.base.into()),
        ("VRAM_SPRITE", layout.sprites.base.into()),
        ("VRAM_WINDOW", layout.window.base.into()),
        ("VRAM_WINDOW_MAP", layout.window_map.base.into()),
        ("MAP_TILES", (map.tiles.len() / BYTES_PER_TILE) as i64),
        ("MAP_CGRAM", (map.cgram.len() / 2) as i64),
        ("ABOVE_TILES", (map.above_tiles.len() / 32) as i64),
        ("ABOVE_CGRAM", (map.above_cgram.len() / 2) as i64),
        (
            "SPRITE_TILES",
            sprite.map_or(0, |s| (s.tiles.len() / 32) as i64),
        ),
        // One more than the colours: sprite index 0 is transparent and also
        // takes its place in CGRAM.
        (
            "SPRITE_CGRAM",
            sprite.map_or(0, |s| (COLORS_PER_PALETTE * s.palettes.len()) as i64),
        ),
        (
            "NPC_COUNT",
            if sprite.is_some() {
                rows.len() as i64
            } else {
                0
            },
        ),
        ("EV_COUNT", map.events.len() as i64),
        (
            "TIMER_BASE",
            sprite.and_then(|s| s.timer).map_or(0, |t| t.0),
        ),
        ("RAIN_BASE", sprite.map_or(0, |s| s.rain.0)),
        ("ACTOR_COUNT", sprite.map_or(0, |s| s.actors.len() as i64)),
        ("PAGE_COUNT", map.pages.len() as i64),
        (
            "ROUTE_GRAPHIC_COUNT",
            sprite.map_or(0, |s| s.route_gfx.len() as i64),
        ),
        (
            "OBSEL_VALUE",
            // The name select, where the battle animations' rows are: see
            // [`second_table`].
            (0x20 | (layout.sprites.base / 0x2000)) as i64 | (name_select << 3),
        ),
        (
            "BG12NBA_VALUE",
            (((layout.above.base / 0x1000) << 4) | (layout.tiles.base / 0x1000)).into(),
        ),
        ("ABOVE_FIRST", map.above_first * COLORS_PER_PALETTE as i64),
        (
            "TIMER_PAL",
            sprite.and_then(|s| s.timer).and_then(|t| t.1).unwrap_or(0),
        ),
        ("RAIN_PAL", sprite.map_or(0, |s| s.rain.1)),
        (
            "TURN_TILE4",
            if sprite.is_some() && turn_tile != TURN_NONE {
                (turn_tile / 4).into()
            } else {
                0xFF
            },
        ),
        ("TERRAIN_OUTSIDE", map.terrain_outside),
        ("TERRAIN_PLANE", terrain_plane(&map.block_terrain).into()),
    ];
    fields.into_iter().collect()
}

/// The names of the record's fields, so that the runtime does not repeat
/// them: if a field is added here, there is no number to update there.
pub fn offsets() -> String {
    let mut out = vec!["; Where each field falls inside a map's record.".to_string()];
    let mut used = 0;
    for (name, _) in MAP_SCALARS {
        out.push(format!("M_{name:<14} = {used}"));
        used += 2;
    }
    for (name, _) in MAP_BYTES {
        out.push(format!("M_{name:<14} = {used}"));
        used += 1;
    }
    for (number, name) in MAP_POINTERS.iter().enumerate() {
        out.push(format!(
            "M_PTR_{:<10} = {}",
            name.to_uppercase(),
            MAP_PTR_BASE + number * MAP_PTR_STEP
        ));
    }
    out.push(format!("M_GRID_NARROW  = {}", grid_narrow_offset()));
    out.push(format!("M_WRAP         = {}", wrap_offset()));
    out.push(format!("M_TOUCHES      = {}", wrap_offset()));
    out.push("TOUCHES_ELSEWHERE = $04".to_string());
    out.join("\n")
}

/// Where the record says whether the grid goes one byte a cell —see
/// [`Map::narrow`]—: the fourth byte of the grid's pointer, which a pointer
/// does not use. The record has no other room.
pub fn grid_narrow_offset() -> usize {
    let cells = MAP_POINTERS
        .iter()
        .position(|&p| p == "map_cells")
        .expect("the grid has a pointer");
    MAP_PTR_BASE + cells * MAP_PTR_STEP + 3
}

/// The maps whose grid stays in the cartridge —see [`Map::grid_in_rom`]—,
/// five bytes each: the map's index in `map_table` and where its grid is;
/// ended by $FFFF. `grid_find` in `rom_grid.s` looks the map up in it
/// when it loads. With `rom_grids`, which is what assembles that file.
pub fn rom_grid_table(out: &mut Inc, maps: &[Map], labels: &[Labels]) {
    out.line("; The grids that stay in the cartridge: see `rom_grid.s`.");
    out.line("rom_grids = 1");
    let rows: Vec<String> = maps
        .iter()
        .enumerate()
        .filter(|(_, map)| map.grid_in_rom())
        .map(|(number, map)| {
            let label = &labels[number]["rom_grid"];
            format!(
                "    .word {number}\n    .byte <({label}), >({label}), ^({label}) ; map {}",
                map.id
            )
        })
        .collect();
    out.ended("rom_grid_table", 5, &rows);
}

/// Where the record says which axes the map loops on —bit 0 across, bit 1
/// down; see `wrap.s`— and, in bit 2, whether [`touches_elsewhere`]: the
/// fourth byte of the last pointer, the ChipSet animation's, which nobody
/// reads. Like [`grid_narrow_offset`], because
/// the record has no other room; and zero in a map with none of it, so
/// a cartridge without one comes out as before.
pub fn wrap_offset() -> usize {
    MAP_PTR_BASE + (MAP_POINTERS.len() - 1) * MAP_PTR_STEP + 3
}

/// The bits of [`grid_narrow_offset`]: bit 0, the grid goes one byte a cell
/// —see [`Map::narrow`]—; bit 1, it stays in the cartridge —see
/// [`Map::grid_in_rom`] and `rom_grid.s`—. Zero in a wide grid in WRAM, so
/// a cartridge without a grid in the cartridge comes out as before.
fn grid_bits(map: &Map) -> u8 {
    u8::from(map.narrow()) | u8::from(map.grid_in_rom()) << 1
}

/// Whether some page of the map is the event's touch on a layer other than the
/// hero's: `collision_here`, in action_key.s, goes through the events of these
/// maps on every frame, and of no other.
pub fn touches_elsewhere(map: &Map) -> bool {
    map.pages.iter().any(|p| {
        p.has_code
            && p.trigger == i64::from(crate::engine::TRIGGER_COLLISION)
            && p.layer != crate::objects::LAYER_SAME
    })
}

/// The bits of [`wrap_offset`].
fn wrap_bits(map: &Map) -> u8 {
    u8::from(map.wrap[0]) | u8::from(map.wrap[1]) << 1 | u8::from(touches_elsewhere(map)) << 2
}

/// A map's record's lines: its fields, and its pointers to the blocks
/// `labels` names, with the grid's width and the axes it loops on in their
/// fourth bytes.
fn record_lines(
    out: &mut Inc,
    fields: &HashMap<&'static str, i64>,
    labels: &Labels,
    grid: u8,
    wrap: u8,
) {
    let mut used = 0;
    for (name, comment) in MAP_SCALARS {
        let comment = if comment.is_empty() {
            String::new()
        } else {
            format!("  {comment}")
        };
        out.line(&format!(
            "    .word {:<6} ; +{used:<3} {name}{comment}",
            fields[name]
        ));
        used += 2;
    }
    for (name, comment) in MAP_BYTES {
        out.line(&format!(
            "    .byte ${:02X}    ; +{used:<3} {name}  {comment}",
            fields[name]
        ));
        used += 1;
    }
    let padding = MAP_PTR_BASE - used;
    // Without padding the line does not go: a `.byte` without operands
    // is an error for ca65.
    if padding > 0 {
        out.line(&format!(
            "    .byte {} ; +{used}  padding up to the pointers",
            vec!["$00"; padding].join(",")
        ));
    }
    used += padding;
    for name in MAP_POINTERS {
        let label = &labels[name];
        let fourth = if name == "map_cells" && grid != 0 {
            format!("${grid:02X}")
        } else if name == MAP_POINTERS[MAP_POINTERS.len() - 1] {
            format!("${wrap:02X}")
        } else {
            "$00".to_string()
        };
        out.line(&format!(
            "    .byte <({label}), >({label}), ^({label}), {fourth} ; +{used}  {name}"
        ));
        used += MAP_PTR_STEP;
    }
    if used < MAP_STRIDE {
        out.line(&format!(
            "    .byte {}",
            vec!["$00"; MAP_STRIDE - used].join(",")
        ));
    }
}

/// A map drawn with another ChipSet, as its record and its animation's
/// entry go behind the maps': see [`Variant`] and `tileset.s` in the
/// runtime.
pub struct VariantRecord {
    /// The map it is of, by its place in the table.
    pub number: usize,
    /// Its place among the map's, from 1, and its ChipSet.
    pub k: usize,
    pub chipset: i64,
    pub draws: bool,
    pub fields: HashMap<&'static str, i64>,
    pub labels: Labels,
}

/// The table the console walks to know what to load. `labels` says, per
/// map, which block each pointer points to; and behind the maps, the
/// records of their `variants`, which only `tileset.s` points `map_ofs`
/// at.
pub fn map_table(
    out: &mut Inc,
    maps: &[Map],
    labels: &[Labels],
    rows: &[Vec<NpcRow>],
    variants: &[VariantRecord],
) -> Result<()> {
    let head: Vec<String> = vec![
        ".segment \"RODATA\"".into(),
        format!("; The map table: one record of {MAP_STRIDE} bytes per map, with everything"),
        "; the ROM needs to load it. The pointers are 24 bits because the".into(),
        "; data lives spread over all the banks.".into(),
        ";".into(),
        "; **It lives in RODATA and is read with `lda f:map_table + campo, x`.**".into(),
        "; It is 144 bytes per map, and in bank 0 —where the table has to be".into(),
        "; if it is walked with the data bank register— that was enough for".into(),
        "; fourteen maps and no more: with the whole of Lashe City it is 33".into(),
        "; and the bank went over by 3739 bytes. It is the third table that".into(),
        "; moves for the same reason; the price is one byte per instruction".into(),
        "; and that the two uses with Y had to switch to X, because long".into(),
        "; absolute indexed addressing only exists with X.".into(),
        ";".into(),
        "; **Whole within one bank**, which is what `.block` asks for. In".into(),
        "; LoROM what follows $03FFFF isn't bank 4's ROM but RAM, and the".into(),
        "; first version of this landed at $03FFB1: the 144 bytes of the only".into(),
        "; record were split in half and map 5 started black. The other maps".into(),
        "; of the suite didn't see it because their table landed somewhere".into(),
        "; else, which is exactly the kind of error that shows up when adding".into(),
        "; a byte anywhere else.".into(),
    ];
    out.line(&head.join("\n"));
    out.declare("map_table", MAP_STRIDE * (maps.len() + variants.len()));
    for (number, map) in maps.iter().enumerate() {
        let fields = map_fields(map, layout_of(map)?, &rows[number]);
        // The console's tests read the table order from this line.
        out.line(&format!(
            "    ; --- {number}: map {} {} ---",
            map.id,
            quoted(&map.name)
        ));
        record_lines(
            out,
            &fields,
            &labels[number],
            grid_bits(map),
            wrap_bits(map),
        );
    }
    // Not `--- N: map`, which the tests read the maps' order from.
    for (n, v) in variants.iter().enumerate() {
        let map = &maps[v.number];
        out.line(&format!(
            "    ; --- record {}: ChipSet {} of map {} {}, its variant {} ---",
            maps.len() + n,
            v.chipset,
            map.id,
            quoted(&map.name),
            v.k
        ));
        record_lines(out, &v.fields, &v.labels, grid_bits(map), wrap_bits(map));
    }
    // And each map's RM2k id, by index: `MemorizeLocation` writes it into a
    // variable and `RecallToLocation` looks it up.
    out.line("");
    out.line("; Each map's RM2k id, in the order of `map_table`.");
    out.words("map_rm2k", maps.iter().map(|m| m.is.unwrap_or(m.id)));
    Ok(())
}

/// How many shared slots the runtime keeps track of: its `SHARE_MAX`, which
/// the `.inc` asserts against.
pub const SHARED_MAX: usize = 15;

/// The slots still events take turns in, for the maps that have them: see
/// `sprites::share` in Wally and `share_want` in the runtime.
///
/// `share_maps` has a word per map, in the order of `map_table`: where its
/// record starts inside `share_data`, or 0 if it shares nothing —offset 0 is
/// a byte nobody points at—. A record is
///
/// ```text
///   +0  word  where its event table starts, inside share_data
///   +2  word  where its pose table starts
///   +4  byte  how many slots
///   +5  word per slot: where it starts in VRAM, in words from the sprites'
///   then, per event of the map: the slot or $FF, and its pose
///   then, per pose: where it is in `npc_poses`, (entry * 12 + pose) * 3
/// ```
///
/// Both in one `.block`: `share_want` reads them with `lda f:share_data, x`,
/// and the offsets are sixteen bits.
pub fn share_table(out: &mut Inc, maps: &[Map]) -> Result<()> {
    let mut data = Inc::default();
    data.line("    .byte $00 ; offset 0: no map shares");
    let mut size = 1usize;
    let mut starts = Vec::with_capacity(maps.len());
    for map in maps {
        let Some(shared) = map.sprite.as_ref().and_then(|s| s.shared.as_ref()) else {
            starts.push(0);
            continue;
        };
        let n = shared.slots.len();
        if n == 0 || n > SHARED_MAX {
            return Err(Bad::new(format!(
                "map {}: {n} shared slots, and the console keeps between 1 and {SHARED_MAX}",
                map.id
            )));
        }
        let start = size;
        let events_at = start + 5 + 2 * n;
        let poses_at = events_at + 2 * map.events.len();
        starts.push(start);
        data.line(&format!("    ; map {} {}", map.id, quoted(&map.name)));
        data.line(&format!("    .word {events_at}, {poses_at}"));
        data.line(&format!("    .byte {n}"));
        data.line(&format!(
            "    .word {}",
            shared
                .slots
                .iter()
                .map(|&b| (block_tile(b as u32) * 16).to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        let mut by_event = vec![(0xFFu8, 0u8); map.events.len()];
        for &(event, slot, pose, _) in &shared.events {
            let e = Some(event).filter(|&e| e < by_event.len()).ok_or_else(|| {
                Bad::new(format!(
                    "map {}: event {event} takes turns and is not in the map",
                    map.id
                ))
            })?;
            by_event[e] = (slot as u8, pose as u8);
        }
        for chunk in by_event.chunks(8) {
            data.line(&format!(
                "    .byte {}",
                chunk
                    .iter()
                    .map(|(s, p)| format!("${s:02X},{p}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        data.line(&format!(
            "    .word {}",
            shared
                .poses
                .iter()
                .map(|&(k, pose)| ((k * SPRITE_POSES + pose as usize) * 3).to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        data.line(&format!(
            ".assert {n} <= SHARE_MAX, error, \"map {}: more shared slots than SHARE_MAX\"",
            map.id
        ));
        size = poses_at + 2 * shared.poses.len();
    }
    out.line(".segment \"RODATA\"");
    out.line("; The slots still events take turns in: see `share_table` in rm2k-snes-mapdata.");
    out.words("share_maps", starts);
    out.declare("share_data", size);
    out.push_str(&data.into_text());
    Ok(())
}

/// How many slots a cache can have: the runtime's `CACHE_MAX` and Wally's,
/// which the `.inc` asserts against. And how many still poses it can name:
/// below 128, which is how a slot that holds one tells it from one that
/// holds an event's own.
pub const CACHE_MAX: usize = wally::sprites::cache::CACHE_MAX;
pub const CACHE_STILLS_MAX: usize = wally::sprites::cache::STILLS_MAX;

/// The caches of slots, for the maps that have one: see `sprites::cache`
/// in Wally and cache_slots.s in the runtime.
///
/// `cache_maps` has a word per map, in the order of `map_table`: where its
/// record starts inside `cache_data`, or 0 if it has none —offset 0 is a
/// byte nobody points at—. A record is
///
/// ```text
///   +0  byte  how many slots
///   +1  word  where its still poses start, inside cache_data
///   +3  word per slot: its first tile in the sprite bank
///   then, per still pose: where it is in `npc_poses`, (entry * 12 + pose) * 3
/// ```
///
/// Which still pose each event starts with is not here: its row carries it
/// in the tile byte, and so do the pages of the ones that change graphic.
pub fn cache_table(out: &mut Inc, maps: &[Map]) -> Result<()> {
    let mut data = Inc::default();
    data.line("    .byte $00 ; offset 0: no map has a cache");
    let mut size = 1usize;
    let mut starts = Vec::with_capacity(maps.len());
    for map in maps {
        let Some(cache) = map.sprite.as_ref().and_then(|s| s.cache.as_ref()) else {
            starts.push(0);
            continue;
        };
        let n = cache.slots.len();
        if n == 0 || n > CACHE_MAX {
            return Err(Bad::new(format!(
                "map {}: a cache of {n} slots, and the console keeps between 1 and {CACHE_MAX}",
                map.id
            )));
        }
        if cache.stills.len() > CACHE_STILLS_MAX {
            return Err(Bad::new(format!(
                "map {}: {} still poses in its cache, and the console names {CACHE_STILLS_MAX}",
                map.id,
                cache.stills.len()
            )));
        }
        let start = size;
        let stills_at = start + 3 + 2 * n;
        starts.push(start);
        data.line(&format!("    ; map {} {}", map.id, quoted(&map.name)));
        data.line(&format!("    .byte {n}"));
        data.line(&format!("    .word {stills_at}"));
        data.line(&format!(
            "    .word {}",
            cache
                .slots
                .iter()
                .map(|&b| block_tile(b as u32).to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        if !cache.stills.is_empty() {
            data.line(&format!(
                "    .word {}",
                cache
                    .stills
                    .iter()
                    .map(|&(_, _, pose, k, _)| ((k * SPRITE_POSES + pose as usize) * 3).to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        data.line(&format!(
            ".assert {n} <= CACHE_MAX, error, \"map {}: a bigger cache than CACHE_MAX\"",
            map.id
        ));
        size = stills_at + 2 * cache.stills.len();
    }
    out.line(".segment \"RODATA\"");
    out.line("; The caches of slots: see `cache_table` in rm2k-snes-mapdata.");
    out.words("cache_maps", starts);
    out.declare("cache_data", size);
    out.push_str(&data.into_text());
    Ok(())
}

/// The 32x32 blocks the sprite bank has, the 512 tiles an object names.
pub const POSE_BLOCKS: usize = 32;

/// Which tiles of each 32x32 block of the sprite bank hold something once
/// the bank is uploaded, per map: a word per block, bit *i* tile *i* of the
/// 4x4 by rows, as a pose's mask (see [`pose_record`]). `vram_drain` zeroes
/// the tiles a slot held and its new pose does not draw, and it has to know
/// what the bank left there: `load_sprite` copies the map's 64 bytes to
/// `pose_slot_masks`. Without them every slot started as "anything" and its
/// first pose zeroed all its empty tiles, which in the first steps after
/// entering a map made the vblank longer than uploading the poses whole.
///
/// A tile the bank does not reach is "anything": VRAM there holds whatever
/// was before.
///
/// `pose_masks_maps` has a word per map, in the order of `map_table`: where
/// its 64 bytes start inside `pose_masks_data`. Maps with the same masks
/// share them. It goes here and not in the record because the record is
/// full.
pub fn pose_masks_table(out: &mut Inc, maps: &[Map]) {
    let mut distinct: Vec<Vec<u16>> = Vec::new();
    let mut starts = Vec::with_capacity(maps.len());
    for map in maps {
        let masks = block_masks(map.sprite.as_ref().map_or(&[][..], |s| s.tiles.as_slice()));
        let at = match distinct.iter().position(|d| *d == masks) {
            Some(k) => k,
            None => {
                distinct.push(masks);
                distinct.len() - 1
            }
        };
        starts.push(at * 2 * POSE_BLOCKS);
    }
    out.line(".segment \"RODATA\"");
    out.line(
        "; What each block of the sprite bank holds when a map loads: see `pose_masks_table` in rm2k-snes-mapdata.",
    );
    out.words("pose_masks_maps", starts);
    out.declare("pose_masks_data", 2 * POSE_BLOCKS * distinct.len().max(1));
    if distinct.is_empty() {
        out.line(&format!(
            "    .word {}",
            vec!["$FFFF"; POSE_BLOCKS].join(", ")
        ));
    }
    for masks in &distinct {
        for half in masks.chunks(POSE_BLOCKS / 2) {
            out.line(&format!(
                "    .word {}",
                half.iter()
                    .map(|m| format!("${m:04X}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
}

/// The sprite palettes an object names: OAM has three bits for them.
pub const OBJ_PALETTES: usize = 8;

/// The tiles the message window's arrow takes as objects: two 8x8, side by
/// side —`WINDOW_ARROW_CELLS`, which the runtime checks against this—.
pub const ARROW_OBJ_TILES: usize = 2;

/// The tiles the gold window takes as objects, after the arrow's: 88x32 in
/// 8x8 tiles. See the runtime's gold_window.s.
pub const GOLD_OBJ_TILES: usize = 11 * 4;

/// The bit of [`arrow_obj`]'s word that says the gold window fits too.
pub const GOLD_ROOM: u16 = 0x4000;

/// Where a window without its background draws its arrow as two objects,
/// per map: the first of its two tiles and a sprite palette nobody else
/// takes, as a word —the tile in bits 0 to 8, the palette in 9 to 11, bit
/// 14 if the gold window's [`GOLD_OBJ_TILES`] fit after the arrow's two, and
/// bit 15 set—; 0 if the map has no room for one of the two, and there the
/// arrow stays in the window's cells and keeps BG2 on its eight lines, and
/// an inn shows no gold window.
///
/// **The tiles are the two past the bank**, if the layout's sprite tiles
/// reach them: everything the console writes into the bank —the slots, the
/// cache's, the animation's box, a picture's 8x8 objects— is inside its
/// length, so what is past it nobody touches. **The palette is the top one
/// the pictures leave**, if it is above the characters' and the animation
/// box's: the pictures take theirs from 7 down and the rest from 0 up. On a
/// map whose pages open an inn's gold window Wally leaves one free —the
/// timer, the rain and the sand lent colours, and two characters' palettes
/// made one if that is not enough—: see `gold_window` in its request. The
/// console copies the window's colours into it, and the arrow's tiles from
/// the window's own, when the window appears: see `arrow_obj_load` in the
/// runtime's message_arrow.s. Nobody tints it —the tint runs over the
/// map's palettes only—, and RM2k does not tint the window either.
pub fn arrow_obj(map: &Map) -> Result<u16> {
    Ok(arrow_room(map)?.unwrap_or(0))
}

/// [`arrow_obj`]'s word, or why there is no room: what the converter's log
/// says of each map that keeps the arrow in the cells.
fn arrow_room(map: &Map) -> Result<std::result::Result<u16, String>> {
    let layout = layout_of(map)?;
    let (tiles, characters, animation, top) = match &map.sprite {
        None => (0, 0, None, 0),
        Some(s) => (
            s.tiles.len() / TILE_BYTES,
            s.palettes.len(),
            s.animation.as_ref().map(|a| a.palette),
            s.image.1.max(0) as usize,
        ),
    };
    let cap = layout.sprites.count as usize;
    // What the project puts first yields nothing to it: see `Map::hud`.
    let (hud_tiles, hud_palettes) = map.hud.unwrap_or((0, 0));
    let hud = match map.hud {
        Some(_) => ", with what the project's `hud` keeps",
        None => "",
    };
    if tiles + ARROW_OBJ_TILES + hud_tiles > cap {
        return Ok(Err(format!(
            "its sprite bank takes {tiles} of the {cap} sprite tiles of its layout{hud}"
        )));
    }
    let low = characters.max(animation.map_or(0, |a| a + 1));
    if low + top + hud_palettes >= OBJ_PALETTES {
        return Ok(Err(format!(
            "its {OBJ_PALETTES} sprite palettes are taken: up to {} by the characters{}, and the top {top} by the pictures{hud}",
            low - 1,
            if animation.is_some() { " and the battle animation's box" } else { "" }
        )));
    }
    let palette = OBJ_PALETTES - 1 - top;
    // And the gold window's tiles after the arrow's, in the same palette, if
    // the bank's room reaches them.
    let gold = if tiles + ARROW_OBJ_TILES + GOLD_OBJ_TILES + hud_tiles <= cap {
        GOLD_ROOM
    } else {
        0
    };
    Ok(Ok(0x8000 | gold | (palette as u16) << 9 | tiles as u16))
}

/// What a set of the common events' small pictures needs to go up on a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetSize {
    pub tiles: usize,
    pub palettes: usize,
    /// Whether some object of it is a 32x32 one, which starts at a row of
    /// blocks; a set of 8x8 ones alone goes at any tile.
    pub blocks: bool,
    /// Whether the project's `hud` names it: see [`Map::hud`].
    pub hud: bool,
}

/// Where a map takes the common events' small pictures —see
/// `picture_common_section` in emit.rs—: the tiles past its bank and what the
/// arrow and the gold window take after it, and the first sprite palette from
/// the top past its pictures' and the arrow's, with how many are left there.
pub struct CommonRoom {
    pub end: usize,
    pub cap: usize,
    pub palette: usize,
    pub palettes: usize,
    /// The palettes for a set the project's `hud` does not name: without the
    /// one the arrow gave up for it. Two characters shared a palette for the
    /// `hud`'s, and nothing else gets in for that.
    pub others: usize,
}

impl CommonRoom {
    /// The first tile of a set: past what is there, or at the next row of
    /// blocks if it has some.
    pub fn base(&self, blocks: bool) -> usize {
        if blocks {
            self.end.div_ceil(BLOCK_ROW_TILES) * BLOCK_ROW_TILES
        } else {
            self.end
        }
    }

    /// Whether `set` goes up here.
    pub fn takes(&self, set: &SetSize) -> bool {
        let palettes = if set.hud { self.palettes } else { self.others };
        self.base(set.blocks) + set.tiles <= self.cap && set.palettes <= palettes
    }
}

pub fn common_room(map: &Map) -> Result<CommonRoom> {
    let layout = layout_of(map)?;
    let (tiles, characters, animation, top) = match &map.sprite {
        None => (0, 0, None, 0),
        Some(s) => (
            s.tiles.len() / TILE_BYTES,
            s.palettes.len(),
            s.animation.as_ref().map(|a| a.palette),
            s.image.1.max(0) as usize,
        ),
    };
    let arrow = arrow_obj(map)?;
    let mut end = tiles;
    let mut palette = top;
    if arrow & 0x8000 != 0 {
        end += ARROW_OBJ_TILES;
        palette += 1;
        if arrow & GOLD_ROOM != 0 {
            end += GOLD_OBJ_TILES;
        }
    }
    let low = characters.max(animation.map_or(0, |a| a + 1));
    let left = |palette: usize| OBJ_PALETTES.saturating_sub(low + palette);
    Ok(CommonRoom {
        end,
        cap: layout.sprites.count as usize,
        palette,
        palettes: left(palette),
        others: match map.hud {
            Some(_) => left(top + 1),
            None => left(palette),
        },
    })
}

/// A row of 32x32 blocks in the sprites' name grid: four across its
/// sixteen tiles, four tall. A picture's blocks start at one.
pub const BLOCK_ROW_TILES: usize = 64;

/// The most rows of blocks a map can have for the battle animations: the
/// 512 tiles the OAM names.
pub const ANIMATION_ROWS: usize = 8;

/// What a map has for the battle animations: the row of blocks in its
/// bank, and `more` rows besides it —`at`, the rows of blocks of the name
/// grid they are, in the order they are used—.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimationRoom {
    pub more: usize,
    pub at: Vec<usize>,
    /// The tiles past the bank, and the ones of them kept for the largest
    /// set of a common event's pictures that fits the map: what the log
    /// says of why the rows are these.
    pub past: usize,
    pub set: usize,
    /// The rows of them outside the sprites' own tiles, in a second name
    /// table pointed elsewhere: see [`second_table`].
    pub elsewhere: usize,
}

impl AnimationRoom {
    pub fn rows(&self) -> usize {
        1 + self.more
    }

    /// The rows of blocks besides the bank's, a bit each: what the
    /// cartridge carries.
    pub fn mask(&self) -> u8 {
        self.at.iter().fold(0, |m, r| m | 1 << r)
    }
}

/// The rows of blocks in a name table: 256 tiles.
pub const TABLE_ROWS: usize = 4;

/// **The sprites' second name table, pointed where the map leaves room.**
/// The OAM names 512 tiles in two tables of 256, and `OBSEL`'s name
/// select puts the second one 4, 8, 12 or 16 KB words past the first.
/// A layout whose sprite tiles end with the first table —256 of them—
/// has nothing of the map's in the second: no bank, arrow, window or
/// picture is numbered past 255 there. So the second table goes over
/// the stretch of VRAM where this map leaves most whole rows of blocks
/// unused, and those rows are the battle animations'.
///
/// What a map leaves unused is **the end of its ground's tiles**: from
/// the last tile of the map and of its other ChipSets to the end of the
/// layout's piece, in a layout where nothing else lives in it —not a
/// painted map, whose piece is its slots, nor one with a veil in BG3,
/// whose tiles follow the map's—. What writes there —a big picture, the
/// screens that open over the map— puts the map's tiles back when it
/// leaves, and the animation's rows are forgotten with them:
/// `anim_buf_clear` in the runtime.
///
/// Answers the name select and the rows of the second table that are
/// free, from 0; `(0, [])` for a layout whose sprites go past the first
/// table, where the second is theirs, and for a map with no row free.
pub fn second_table(map: &Map) -> Result<(usize, Vec<usize>)> {
    Ok(second_table_in(map, layout_of(map)?))
}

fn second_table_in(map: &Map, layout: &Layout) -> (usize, Vec<usize>) {
    // Only a map that draws animations: nothing else is numbered there.
    if map.sprite.as_ref().is_none_or(|s| s.animation.is_none()) {
        return (0, Vec::new());
    }
    let first_table = TABLE_ROWS * BLOCK_ROW_TILES;
    if layout.sprites.count as usize != first_table
        || layout.veil.is_some()
        || layout.panorama.is_some_and(|p| p.mode == 4)
    {
        return (0, Vec::new());
    }
    // In words: a tile of the ground's piece is counted in 64-byte units.
    let unit = BYTES_PER_TILE / 2;
    let used = std::iter::once(map.tiles.len())
        .chain(map.variants.iter().map(|v| v.tiles.len()))
        .max()
        .unwrap_or(0)
        .div_ceil(2);
    let free = layout.tiles.base as usize + used
        ..layout.tiles.base as usize + layout.tiles.count as usize * unit;
    let row_words = BLOCK_ROW_TILES * TILE_BYTES / 2;
    let mut best = (0, Vec::new());
    for select in 1..4 {
        let table = layout.sprites.base as usize + (select + 1) * first_table * TILE_BYTES / 2;
        let rows: Vec<usize> = (0..TABLE_ROWS)
            .filter(|r| {
                let start = table + r * row_words;
                free.start <= start && start + row_words <= free.end
            })
            .collect();
        if rows.len() > best.1.len() {
            best = (select, rows);
        }
    }
    best
}

/// The room each map has for the battle animations, None where it draws
/// none: the row Wally kept in its bank, **the rows of blocks past the
/// bank nothing else draws from**, at the top of the layout's sprite
/// tiles, and the rows of a second name table pointed elsewhere
/// —[`second_table`]—. Past the bank go the message's arrow, the inn's
/// gold window and a common event's set of pictures —[`common_room`]—,
/// which keep what they had: `sets` is each set the cartridge carries, and
/// the rows start past where the largest that fits the map ends.
pub fn animation_rooms(maps: &[Map], sets: &[SetSize]) -> Result<Vec<Option<AnimationRoom>>> {
    maps.iter().map(|map| animation_room(map, sets)).collect()
}

fn animation_room(map: &Map, sets: &[SetSize]) -> Result<Option<AnimationRoom>> {
    if map.sprite.as_ref().is_none_or(|s| s.animation.is_none()) {
        return Ok(None);
    }
    let room = common_room(map)?;
    let past = room.base(true);
    let set = sets
        .iter()
        .filter(|s| room.takes(s))
        .map(|s| (room.base(s.blocks) + s.tiles).div_ceil(BLOCK_ROW_TILES))
        .max()
        .map_or(0, |rows| (rows * BLOCK_ROW_TILES).saturating_sub(past));
    let tiles = room.cap.saturating_sub(past);
    let top = room.cap / BLOCK_ROW_TILES;
    let past = tiles.saturating_sub(set) / BLOCK_ROW_TILES;
    let mut at: Vec<usize> = (top - past..top).collect();
    let (_, moved) = second_table(map)?;
    at.extend(moved.iter().map(|r| TABLE_ROWS + r));
    at.truncate(ANIMATION_ROWS - 1);
    let elsewhere = if moved.is_empty() {
        0
    } else {
        at.iter().filter(|r| **r >= TABLE_ROWS).count()
    };
    Ok(Some(AnimationRoom {
        more: at.len(),
        elsewhere,
        at,
        past: tiles,
        set,
    }))
}

/// **A layout with room for `rows` rows of blocks for the animations**, if
/// the map's has fewer and it holds the map as well: the map's own is the
/// first it fits in, chosen before anything counted these rows, and another
/// may trade ground tiles it leaves unused for sprite tiles. The first that
/// reaches `rows`, or if none does, the one with the most. Only one with no
/// fewer sprite tiles than the map's, so that nothing else drawn past its
/// bank —a common event's pictures— loses its place; and not for a map
/// whose layout something else was fitted to: a panorama, shades, or a
/// picture shown as a band of BG2, which reaches only some of the sprites'.
///
/// Leaves it in the map, and answers the rows it had and the ones it has,
/// or `None` if it stays as it was.
pub fn roomier_layout(
    map: &mut Map,
    sets: &[SetSize],
    rows: usize,
) -> Result<Option<(usize, usize)>> {
    let Some(had) = animation_room(map, sets)?.map(|r| r.rows()) else {
        return Ok(None);
    };
    let bands = (map.pictures.as_ref())
        .is_some_and(|p| p.lent.is_some() || p.images.iter().any(|i| i.band.is_some()));
    if had >= rows || map.panorama.is_some() || map.shade.is_some() || bands {
        return Ok(None);
    }
    let own = layout_of(map)?;
    let most = |own: usize, others: &mut dyn Iterator<Item = usize>| {
        others.max().unwrap_or(0).max(own) as u32
    };
    let ground = most(
        map.tiles.len(),
        &mut map.variants.iter().map(|v| v.tiles.len()),
    )
    .div_ceil(BYTES_PER_TILE as u32);
    let above = most(
        map.above_tiles.len(),
        &mut map.variants.iter().map(|v| v.above_tiles.len()),
    ) / TILE_BYTES as u32;
    let mut best = (had, own.name);
    for layout in vram::plain_layouts(map.bpp == 4) {
        if layout.sprites.count < own.sprites.count
            || ground > layout.tiles.count
            || above > layout.above.count
        {
            continue;
        }
        map.layout = layout.name.into();
        let has = animation_room(map, sets)?.map_or(0, |r| r.rows());
        if has > best.0 {
            best = (has, layout.name);
        }
        if has >= rows {
            break;
        }
    }
    map.layout = best.1.into();
    Ok((best.0 > had).then_some((had, best.0)))
}

/// What the converter's log says of each map that keeps the arrow in the
/// window's cells.
fn arrow_notes(maps: &[Map]) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    for map in maps {
        if let Err(why) = arrow_room(map)? {
            notes.push(format!(
                "  map {}: the message arrow stays in the window's cells, and a window without its \
                 background that does not carry the layer above keeps it off its bottom row: {why}",
                map.id
            ));
        }
    }
    Ok(notes)
}

/// `arrow_obj` for every map, a word each in the order of `map_table`:
/// `arrow_objs`. It goes here and not in the record because the record is
/// full.
pub fn arrow_objs_table(out: &mut Inc, maps: &[Map]) -> Result<()> {
    let words = maps.iter().map(arrow_obj).collect::<Result<Vec<u16>>>()?;
    out.line(".segment \"RODATA\"");
    out.line(
        "; Where a window without its background draws its arrow as objects, per map: see `arrow_obj` in rm2k-snes-mapdata.",
    );
    out.constant("ARROW_OBJ_TILES", ARROW_OBJ_TILES);
    out.words("arrow_objs", words.iter().map(|w| format!("${w:04X}")));
    Ok(())
}

/// [`Map::layer_text`] for every map, a byte each in the order of
/// `map_table`: `layer_texts`. Here and not in the record, which is full.
pub fn layer_texts_table(out: &mut Inc, maps: &[Map]) {
    let bytes: Vec<String> = maps.iter().map(|m| m.layer_text.to_string()).collect();
    // The runtime assembles `message_layer.s` only in a cartridge with some.
    let on = if maps.iter().any(|m| m.layer_text > 0) {
        "layer_text_on = 1"
    } else {
        ";"
    };
    out.line(on);
    out.line(".segment \"RODATA\"");
    out.line(
        "; How many palettes under the layer above's hold the text's copies, per map: see `layer_text` in rm2k-snes-mapdata.",
    );
    out.bytes("layer_texts", or_zero(bytes));
}

/// [`Map::boxed`] for every map, a byte each in the order of `map_table`:
/// `boxed_texts`. Only in a cartridge with some, which is what the runtime
/// assembles its side for: see `bare_boxed` in message_place.s.
pub fn boxed_texts_table(out: &mut Inc, maps: &[Map]) {
    if maps.iter().all(|m| m.boxed == 0) {
        return;
    }
    out.line("boxed_texts_on = 1");
    out.line(".segment \"RODATA\"");
    out.line(
        "; Where a window without its background takes it, the panorama being behind its letters, per map: a bit a position.",
    );
    out.bytes("boxed_texts", maps.iter().map(|m| m.boxed.to_string()));
}

/// [`Map::face_palette`] for every map, a byte each in the order of
/// `map_table`: `face_palettes`. Only if some map's is not the usual one,
/// which is all the runtime knows otherwise.
pub fn face_palettes_table(out: &mut Inc, maps: &[Map]) {
    if maps
        .iter()
        .all(|m| m.face_palette == crate::face_palette::USUAL)
    {
        return;
    }
    out.line("face_palettes_on = 1");
    out.line(".segment \"RODATA\"");
    out.line(
        "; The background palette a message's face takes on each map: see `face_palette.rs` in rm2k-snes-mapdata.",
    );
    out.bytes(
        "face_palettes",
        maps.iter().map(|m| m.face_palette.to_string()),
    );
}

/// Each block's mask, from the sprite bank's tiles as they are uploaded:
/// a tile beyond the bank holds whatever VRAM had.
fn block_masks(tiles: &[u8]) -> Vec<u16> {
    (0..POSE_BLOCKS as u32)
        .map(|b| {
            (0..POSE_TILES).fold(0u16, |mask, i| {
                let t = block_tile(b) as usize + (i / 4) * 16 + i % 4;
                let held = tiles
                    .get(t * TILE_BYTES..(t + 1) * TILE_BYTES)
                    .is_none_or(|tile| tile.iter().any(|&b| b != 0));
                if held {
                    mask | 1 << i
                } else {
                    mask
                }
            })
        })
        .collect()
}

/// One entry per map, `MAP_CODE_STRIDE` bytes: where its bytecode's LZ2
/// stream is, where in bank $7F the bytecode lands behind the grid, and
/// how long it is. It is what the console needs to carry a page that goes
/// on running after a teleport: see `code_carry_before` in the runtime's
/// `decompress.s`.
pub fn map_code_table(out: &mut Inc, maps: &[Map], labels: &[Labels]) {
    out.line(".segment \"RODATA\"");
    out.line("MAP_CODE_STRIDE = 8");
    out.constant("LZ2_CAP_CODE", hex(4, LZ2_CAP_CODE));
    out.declare("map_code", 8 * maps.len().max(1));
    for (map, labels) in maps.iter().zip(labels) {
        // One in the cartridge is 0 bytes behind the grid: see
        // [`code_in_rom`].
        let length = if code_in_rom(map) {
            0
        } else {
            map.evcode.len()
        };
        out.line(&format!(
            "    .byte {}, $00\n    .word .loword({}), {}",
            pointer(&labels["code_stream"]),
            labels["evcode"],
            length
        ));
    }
    if maps.is_empty() {
        out.line("    .byte 0, 0, 0, 0, 0, 0, 0, 0");
    }
}

/// One entry per map with both runs of the ChipSet's animation already
/// resolved: per family, the VRAM address in words, where drawing 0 is
/// inside the block, how many bytes a drawing is, and how many tiles. The
/// padding of the second family carries whether the map has some still
/// event with continuous animation.
pub fn anim_table(
    out: &mut Inc,
    maps: &[Map],
    rows: &[Vec<NpcRow>],
    variants: &[(usize, &[Run])],
) -> Result<()> {
    let head: Vec<String> = vec![
        ".segment \"RODATA\"".into(),
        format!("; The ChipSet animation, one entry of {ANIM_STRIDE} bytes per map."),
        "; See `anim_table` in rm2k-snes-mapdata's record.rs and `anim_flush` in runtime/chipset_animation.s.".into(),
        ";".into(),
        "; **It lives in RODATA and is read with `lda f:anim_table + campo, x`**,".into(),
        "; for the same reason as `map_table`: it is 16 bytes per map, and".into(),
        "; with the maps the tests ask for bank 0 went over by 361. Whole".into(),
        "; within one bank, because what follows $xxFFFF isn't the next one's ROM.".into(),
    ];
    out.line(&head.join("\n"));
    out.declare("anim_table", ANIM_STRIDE * (maps.len() + variants.len()));
    for (number, map) in maps.iter().enumerate() {
        out.line(&format!(
            "    ; --- map {} {} ---",
            map.id,
            quoted(&map.name)
        ));
        anim_entry(out, map, &map.runs, &rows[number])?;
    }
    // Behind the maps', their ChipSet variants', in the order of their
    // records in `map_table`: `anim_where` finds the entry from `map_ofs`.
    for &(number, runs) in variants {
        let map = &maps[number];
        out.line(&format!(
            "    ; --- a ChipSet variant of map {} {} ---",
            map.id,
            quoted(&map.name)
        ));
        anim_entry(out, map, runs, &rows[number])?;
    }
    Ok(())
}

/// A map's entry in [`anim_table`], with its runs or a variant's.
fn anim_entry(out: &mut Inc, map: &Map, runs: &[Run], rows: &[NpcRow]) -> Result<()> {
    let layout = layout_of(map)?;
    let mut offset = 0;
    // A background at 4bpp —a map whose panorama goes in mode 1— has
    // tiles of half the bytes.
    let bytes_per_tile = (BYTES_PER_TILE * map.bpp / 8) as i64;
    for (k, (family, count)) in FAMILIES.iter().enumerate() {
        let run = runs.iter().find(|r| r.family == *family);
        let tiles = run.map_or(0, |r| r.tiles);
        let vram = i64::from(layout.tiles.base) + run.map_or(0, |r| r.base) * bytes_per_tile / 2;
        out.line(&format!("    .word {vram:<6} ; VRAM of {family}"));
        out.line(&format!(
            "    .word {offset:<6} ; drawing 0, inside the block"
        ));
        out.line(&format!(
            "    .word {:<6} ; bytes per drawing",
            tiles * bytes_per_tile
        ));
        // The last family's padding: how many rows can animate standing
        // still and upload their pose, so `animate_still` stops walking
        // the table after the last one, if every one of them is at it.
        let padding = if k == FAMILIES.len() - 1 {
            rows.iter()
                .filter(|n| n.can_step)
                .count()
                .min(u8::MAX as usize)
        } else {
            0
        };
        out.line(&format!(
            "    .byte {tiles}, {padding}   ; {tiles} tile(s){}",
            if padding != 0 {
                ", and the map has still events that animate"
            } else {
                ""
            }
        ));
        offset += tiles * bytes_per_tile * *count as i64;
    }
    Ok(())
}

/// The map's event pages, with the pointer to their code: `evcode` is the
/// label of its code block, which two maps can share.
///
/// It does not go through [`block`] because its pointers are symbolic, but
/// it is declared with `.block`: the console walks it with `[page_ptr], y`,
/// and a table that crosses a bank continues wherever the next bank is.
pub fn page_table(map: &PageMap, number: usize, evcode: &str) -> String {
    page_table_with(map, number, &|offset| format!("{evcode} + {offset}"))
}

/// [`page_table`], with where each offset of the code block lands said by
/// `dest`: a map whose bytecode stays in the cartridge has it in several
/// blocks, one per bank —see [`rom_code_chunks`]—.
pub fn page_table_with(map: &PageMap, number: usize, dest: &dyn Fn(usize) -> String) -> String {
    let mut out = Inc::default();
    out.declare(format!("pages_{number}"), PAGE_BYTES * map.pages.len());
    let events_where = |f: &dyn Fn(&Page) -> bool| -> BTreeSet<i64> {
        map.pages.iter().filter(|p| f(p)).map(|p| p.event).collect()
    };
    // Which events have some page with its own route: the refresh only looks
    // at the pages of those. And of the ones whose pages differ in what a
    // route forced on them takes from the page: the speed, the frequency, the
    // layer and whether it always faces the same way. See `page_applied` and
    // `page_stands` in the runtime's `event_pages.s`.
    let lent = |p: &Page| {
        let (speed, frequency, fixed) = match &p.own_route {
            Some(own) => (own.speed, own.frequency, own.fixed_direction),
            None => (p.speed, p.frequency, p.fixed_direction),
        };
        (speed, frequency, p.layer, fixed)
    };
    let mut first = BTreeMap::new();
    let mut with_route = events_where(&|p| p.own_route.is_some());
    for page in map.pages {
        if *first.entry(page.event).or_insert_with(|| lent(page)) != lent(page) {
            with_route.insert(page.event);
        }
    }
    // And which ones have some automatic or parallel page that compiled:
    // bit 7, "look at this event's pages in the refresh".
    let with_autostart = events_where(&|p| {
        (p.trigger == TRIGGER_AUTOSTART || p.trigger == TRIGGER_PARALLEL) && p.has_code
    });
    // Bit 5: the graphic follows the page, or the event only appears and
    // disappears with it —the console tells them apart by whether the row
    // walks—.
    // A group's leader too, whose page says whether its group shows: see
    // `group_apply` in `posed.s`. It has no row, so `page_graphic` draws
    // nothing for it.
    let follows = |e: i64| {
        map.changing.contains(&e) || map.appearing.contains(&e) || map.leaders.contains(&e)
    };
    for page in map.pages {
        let pointer = if page.has_code {
            let dest = dest(page.offset);
            format!("<({dest}), >({dest}), ^({dest})")
        } else {
            "$00, $00, $00".to_string()
        };
        out.line(&format!(
            "    .word {:<4} ; +0  the event it belongs to",
            page.event
        ));
        // Which of its event's routes its own one is, by RM2k's codes —see
        // `families` in rm2k-snes-events—: a page change between two pages
        // of one family goes on where the route was, `route_keep_note` in
        // the runtime's `event_pages.s`. 0 for a route no other page of the
        // event shares, or none. Until 2026-12-15 it was the page's number,
        // its low byte, which the console never read: the comment names it
        // now.
        out.line(&format!(
            "    .byte {:<4} ; +2  its route's family; it is page {} of its event",
            page.own_route.as_ref().map_or(0, |own| own.family),
            page.page
        ));
        // Bit 7: a parallel page that runs only when what it reads changes
        // —`pure_page` in the events compiler—; the console masks it off
        // where it reads the trigger, and the parallels' list keeps it.
        out.line(&format!(
            "    .byte {:<4} ; +3  what triggers it",
            page.trigger | if page.pure { 0x80 } else { 0 }
        ));
        out.line(&format!(
            "    .word {:<4} ; +4  switch it asks for, or 0",
            page.switch_a
        ));
        out.line(&format!(
            "    .word {:<4} ; +6  the second, or 0",
            page.switch_b
        ));
        out.line(&format!("    .byte {pointer} ; +8  its code"));
        out.line(&format!(
            "    .byte {:<4} ; +11 the actor it asks for in the party, or 0",
            page.actor
        ));
        out.line(&format!(
            "    .byte {:<4} ; +12 its layer: 1 is the hero's, the one that blocks its way",
            page.layer
        ));
        let bit = |on: bool, b: i64| if on { b } else { 0 };
        if let Some(own) = &page.own_route {
            // Bit 0 it has one, 1 it repeats, 2 it skips what is blocked, 3
            // it always faces the same way, 4 the animation continues while
            // still.
            let flags = 1
                | bit(own.repeats, 2)
                | bit(own.skippable, 4)
                | bit(own.fixed_direction, 8)
                | bit(own.animation_continues, 16)
                | 64
                | bit(follows(page.event), 32)
                | bit(with_autostart.contains(&page.event), 128);
            let dest = dest(page.route_offset);
            out.line(&format!(
                "    .byte {flags:<4} ; +13 the flags of its own route"
            ));
            out.line(&format!(
                "    .byte {:<4} ; +14 its frequency",
                own.frequency
            ));
            // The speed is 1 to 6, so the spin rides in its high bits: the
            // byte at +13 is full. Bit 7 it turns in place, bits 4 and 5
            // the column it shows. See `load_page_into_slot`. And bit 3,
            // its slot can be lent, which a walker by a movement type's
            // can: see `walk_may_take`.
            let speed = own.speed
                | bit(own.lends, 8)
                | bit(own.spin, 128)
                | if own.spin { own.pattern << 4 } else { 0 }
                | fixed_graphic(page);
            // The comment names the speed alone: the other bits are told
            // above.
            out.line(&format!("    .byte {speed:<4} ; +15 and its speed"));
            out.line(&format!(
                "    .byte <({dest}), >({dest}), ^({dest}) ; +16 its commands"
            ));
            out.line(&format!("    .byte {:<4} ; +19 how many", own.orders));
        } else {
            let flags = bit(with_route.contains(&page.event), 64)
                | bit(follows(page.event), 32)
                | bit(with_autostart.contains(&page.event), 128)
                | bit(page.fixed_direction, 8)
                | bit(page.steps, 16);
            out.line(&format!(
                "    .byte {flags:<4} ; +13 no own route; bit 6 says whether another page of the \
                 event has one or lends a route another speed, frequency, layer or lock, 5 whether the graphic follows the page, 7 whether the event has \
                 some automatic one, 3 whether it always faces the same way, 4 whether it steps \
                 in place"
            ));
            out.line(&format!(
                "    .byte {:<4} ; +14 its frequency",
                page.frequency
            ));
            out.line(&format!(
                "    .byte {:<4} ; +15 and its speed, that of a route forced on the event",
                page.speed | fixed_graphic(page)
            ));
            out.line("    .byte 0,0,0,0");
        }
        // +20: what the page draws, for the events that change graphic.
        match page.draws.as_ref().map(|d| page_oam(d, page.layer)) {
            None => out.line("    .byte $00, $00, $00, $FF ; +20 no graphic"),
            Some([a, b, c, d]) => out.line(&format!(
                "    .byte ${a:02X}, ${b:02X}, ${c:02X}, ${d:02X} ; +20 its graphic: tile, attributes, \
                 pose, passage"
            )),
        }
        use crate::engine::{PAGE_VAR_COMPARISON_SHIFT, PAGE_VAR_NONE, PAGE_VAR_SLOT};
        // +24: the variable condition: one word with the slot and how it
        // is compared —see PAGE_VAR_SLOT—, or PAGE_VAR_NONE; and against
        // what, signed.
        match page.variable {
            None => {
                out.line(&format!(
                    "    .word ${PAGE_VAR_NONE:04X} ; +24 no variable condition"
                ));
                out.line("    .word 0");
            }
            Some((slot, comparison, against)) => {
                // The event compiler only writes slots below the timer's and
                // RM2k's six comparisons: see `variable_slot` in its pages.
                assert!(
                    (0..=PAGE_VAR_SLOT as i64).contains(&slot)
                        && (0..PAGE_VAR_NONE as i64 >> PAGE_VAR_COMPARISON_SHIFT)
                            .contains(&comparison),
                    "page {} of event {}: the variable condition ({slot}, {comparison}) does not fit in its word",
                    page.page,
                    page.event
                );
                let packed = slot | comparison << PAGE_VAR_COMPARISON_SHIFT;
                out.line(&format!(
                    "    .word ${packed:04X} ; +24 the variable it asks for, slot {slot}, and the comparison, {comparison}"
                ));
                out.line(&format!(
                    "    .word {} ; +26 against what",
                    against & 0xFFFF
                ));
            }
        }
        out.line(&format!(
            "    .word {:<4} ; +28 the item it asks for, or 0",
            page.item
        ));
        // +30: which entry of `npc_poses` the poses of its graphic are in,
        // or $FF; +31 its pose, bit 7 if it does **not** turn toward the
        // hero, and in bits 4 to 6 its graphic's palette. Two readers: the
        // turn toward the hero, and an event that walks, whose row carries
        // one graphic's twelve poses and takes the page's from here —see
        // `page_graphic`—. Until 2026-10-05 only the turn had it, and an
        // event that walked kept its first page's graphic for good: Boss
        // Wick, on ABL's map 40, came back from the vidcasts as one of his
        // girls.
        //
        // One that comes while the event is turned leaves it so if it draws the
        // same: `turn_check`. Not if it fixes the direction or spins, whose pose
        // is written [`POSE_OF_ITS_OWN`], which is nobody's. Bit 7 alone does not
        // say so: a page without commands has it, and RM2k leaves who gets one
        // facing the hero.
        let turning = map.turning.contains(&page.event);
        let turns = page.turns && turning;
        let own_way = page.fixed_direction || page.own_route.as_ref().is_some_and(|r| r.spin);
        let keeps = turning && !own_way;
        let k = match &page.graphic {
            Some((charset, index, _)) if keeps || map.movable.contains(&page.event) => map
                .animated
                .iter()
                .position(|(c, i)| c == charset && i == index),
            _ => None,
        };
        let pose = match (&k, &page.graphic) {
            (Some(k), Some((_, _, pose))) => {
                let palette = map.animated_palettes.get(*k).copied().unwrap_or(0) & 0x07;
                (if own_way { POSE_OF_ITS_OWN } else { *pose }) | palette << 4
            }
            _ => 0,
        };
        let pose = pose | bit(!(turns && k.is_some()), 0x80);
        out.line(&format!(
            "    .byte ${:02X}, ${pose:02X} ; +30 its poses and +31 its pose, palette and whether it turns",
            k.map_or(0xFF, |k| k as i64)
        ));
    }
    if map.pages.is_empty() {
        // A label cannot be left empty.
        out.line("    .byte $00");
    }
    out.into_text()
}

/// What `AnimType_fixed_graphic` adds to a page's speed byte, +15: bit 6,
/// and its column in bits 4 and 5 —the ones the spin uses, which never
/// comes with it—. A move route that takes the event does not change its
/// column, which is how ABL's missile silos (map 92) open: they turn and
/// show the first column of each row of their sheet, and the middle one is
/// a soldier. See `route_for_event` and `animate_ev_route`.
fn fixed_graphic(page: &Page) -> i64 {
    match &page.graphic {
        Some((_, _, pose)) if page.fixed_graphic => 0x40 | (pose % 3) << 4,
        _ => 0,
    }
}

/// What +31 gives for a pose, the twelve being 0 to 11, on a page that faces its
/// own way: it never matches the turned one's. See `turn_check`.
const POSE_OF_ITS_OWN: i64 = 0x0F;

/// RM2k's triggers the page table looks at.
pub const TRIGGER_AUTOSTART: i64 = 3;
pub const TRIGGER_PARALLEL: i64 = 4;

/// What a page table reads of its map.
pub struct PageMap<'a> {
    pub pages: &'a [Page],
    pub changing: &'a [i64],
    pub appearing: &'a [i64],
    /// The leaders of the groups of still events drawn into the background,
    /// which have no row: their page is what the console asks whether the
    /// group shows. See `group_find` in `posed.s`.
    pub leaders: Vec<i64>,
    pub turning: &'a [i64],
    /// The events that walk: their rows carry a pose bank.
    pub movable: &'a [i64],
    /// The characters that change pose, in the order of the pose table,
    /// and each one's palette.
    pub animated: &'a [(String, i64)],
    pub animated_palettes: &'a [i64],
}

impl<'a> PageMap<'a> {
    pub fn of(map: &'a Map) -> Self {
        PageMap {
            pages: &map.pages,
            changing: &map.changing,
            appearing: &map.appearing,
            leaders: map.groups.iter().map(|g| g.leader as i64).collect(),
            turning: &map.turning,
            movable: &map.movable,
            animated: map.sprite.as_ref().map_or(&[], |s| s.animated.as_slice()),
            animated_palettes: map
                .sprite
                .as_ref()
                .map_or(&[], |s| s.animated_palettes.as_slice()),
        }
    }
}

/// The pointers to the twelve poses of each character that changes pose,
/// one entry per character —the same index the drawn event's row carries
/// in +9 and the leader in its table—: its size and its lines.
///
/// **Stored once for the whole cartridge** when two maps bring the same
/// one (see [`Materials::store_symbolic`]): 307 maps of ABL carried 191
/// different ones. The record points to it with 24 bits, so the console
/// does not notice which map's it is.
fn npc_poses_asm(animated: &[(String, i64)], poses: &PoseLabels) -> (usize, Vec<String>) {
    let mut out = Vec::new();
    for pair in animated {
        for label in &poses[pair] {
            out.push(format!("    .byte {}", pointer(label)));
        }
    }
    if animated.is_empty() {
        out.push("    .byte $00".into());
    }
    (3 * SPRITE_POSES * animated.len().max(1), out)
}

/// The leader candidates: id, palette, their fifteen colours and the
/// pointer to each of their poses; twelve at `$FFFFFF` for one without a
/// graphic, which is the sentinel `place_hero` looks at. Its size and its
/// lines, without the label: two maps that give the same lines share the
/// table —see `map_data`—.
fn actor_table_asm(map: &Map, poses: &PoseLabels) -> (usize, String) {
    let sprite = map.sprite.as_ref();
    let actors = sprite.map_or(&[][..], |s| s.actors.as_slice());
    let animated = sprite.map_or(&[][..], |s| s.animated.as_slice());
    let mut out = Vec::new();
    for (actor, palette, k, colors) in actors {
        out.push(format!(
            "    .byte ${:02X}, ${:02X}",
            actor & 0xFF,
            palette & 0x07
        ));
        let mut words = colors.clone();
        words.resize(OBJ_COLORS.max(words.len()), 0);
        out.push(format!(
            "    .byte {}",
            words
                .iter()
                .map(|w| format!("${:02X},${:02X}", w & 0xFF, w >> 8))
                .collect::<Vec<_>>()
                .join(",")
        ));
        match k {
            None => out.extend(std::iter::repeat_n(
                "    .byte $FF, $FF, $FF".to_string(),
                SPRITE_POSES,
            )),
            Some(k) => out.extend(
                poses[&animated[*k]]
                    .iter()
                    .map(|l| format!("    .byte {}", pointer(l))),
            ),
        }
    }
    if actors.is_empty() {
        out.push("    .byte $00".into());
    }
    (ACTOR_BYTES * actors.len().max(1), out.join("\n"))
}

/// A map's data blocks, and which label each record pointer gets.
pub fn map_data(
    map: &Map,
    number: usize,
    rows: &[NpcRow],
    poses: &PoseLabels,
    image: Option<&crate::poses_in_msu::Image>,
    hero_colors: &HeroColors,
    materials: &mut Materials,
    out: &mut Inc,
) -> Result<Labels> {
    let sprite = map.sprite.as_ref();
    // Two bytes per graphic, and behind them one per graphic: its entry in
    // `hero_colors`, from 1, or 0. See `hero_poses_of_graphic`.
    let route_graphic: Vec<u8> = sprite
        .map(|s| {
            let mut out: Vec<u8> = s
                .route_gfx
                .iter()
                .flat_map(|g| [g.entry() as u8, g.palette() as u8])
                .collect();
            out.extend(s.route_gfx.iter().map(|g| hero_colors.entry(g.colors())));
            out
        })
        .unwrap_or_default();
    let pairs: [(&'static str, Vec<u8>); 11] = [
        ("map_tiles", map.tiles.clone()),
        ("map_cgram", map.cgram.clone()),
        ("above_tiles", map.above_tiles.clone()),
        ("above_cgram", map.above_cgram.clone()),
        (
            "sprite_tiles",
            sprite.map_or_else(Vec::new, |s| s.tiles.clone()),
        ),
        ("sprite_cgram", sprite_colors_bytes(map)),
        // The terrain per block, or one byte for a flat map: see
        // `TERRAIN_PLANE`.
        ("block_terrain", map_terrain(&map.block_terrain)),
        (
            "npc_table",
            if sprite.is_some() {
                npc_bytes(rows)
            } else {
                Vec::new()
            },
        ),
        // Two bytes per graphic of command 34: its entry in `npc_poses` —or
        // $FF, which is hiding— and its palette.
        ("route_graphic", route_graphic),
        ("ev_pos", ev_pos_bytes(map)?),
        ("anim_tiles", anim_bytes(map)),
    ];
    let mut labels = Labels::new();
    for (name, data) in pairs {
        let (label, text) = if COMPRESSED_KINDS.contains(&name) {
            materials.store_compressed(name, &data)
        } else {
            materials.store(name, &data)
        };
        labels.insert(name, label);
        if !text.is_empty() {
            out.line(&text);
        }
    }
    let animated = sprite.map_or(&[][..], |s| s.animated.as_slice());
    if let Some(image) = image {
        // Its table is in WRAM with its poses, which the load reads from
        // the `.msu`: see [`crate::poses_in_msu`].
        let (label, text) = materials.store("pose_image", &image.bytes);
        if !text.is_empty() {
            out.line(&format!(".msu_only\n{text}"));
        }
        labels.insert("pose_image", label);
        labels.insert("npc_poses", format!("${:06X}", image.table));
    } else {
        let (size, lines) = npc_poses_asm(animated, poses);
        let (label, text) = materials.store_symbolic("npc_poses", number, size, &lines);
        if !text.is_empty() {
            out.line(&text);
        }
        labels.insert("npc_poses", label);
    }
    // The leader candidates are the party's, so most maps of a cartridge
    // carry the same table: shared by its text, pointers included, under the
    // label of the first map that has it. Until 2026-10-14 each map had its
    // own, and ABL's whole game carried 307 of them and 22 different.
    let (size, body) = actor_table_asm(map, poses);
    let (label, text) =
        materials.store_text("actor_table", &format!("actor_table_{number}"), size, &body);
    if !text.is_empty() {
        out.line(&text);
    }
    labels.insert("actor_table", label);
    // The grid, in its two streams, and the block table and its passability
    // in a third: see `lz2_grid`.
    let ram = map_ram(&map.blocks, &map.block_pass, &map.block_shade);
    let grid = map.grid();
    let (label, text) =
        materials.store_compressed_joined(&[("map_cells", &grid), ("map_ram", &ram)]);
    if !text.is_empty() {
        out.line(&text);
    }
    labels.insert("map_cells", label);
    // Or the grid stays in the cartridge, raw, and those two streams are
    // empty: see [`Map::grid_in_rom`]. More than a bank, so the packing
    // starts it at a whole bank and goes on into the next ones, which
    // continue it: `rom_grid.s` walks it carrying into the bank byte. Two
    // maps with the same grid share it.
    if map.grid_in_rom() {
        let (label, text) = materials.store("rom_grid", &map.cells_grid());
        if !text.is_empty() {
            out.line(&text);
        }
        labels.insert("rom_grid", label);
    }
    // And the bytecode, which lands behind them, in a block of its own:
    // `map_code_table` names it. Joined to the others, two maps with the
    // same grid and different events would not share the grid. Its page
    // table goes in a second stream of that block, which lands behind the
    // bytecode —see [`pages_in_wram`]—: the console sometimes decompresses
    // the bytecode alone, which stops at the end of its own stream —see
    // `code_carry_after`—.
    let in_rom = code_in_rom(map);
    let stream: &[u8] = if in_rom { &[] } else { &map.evcode };
    let in_wram = pages_in_wram(map);
    let pages = if in_wram {
        page_bytes(map, number)?
    } else {
        Vec::new()
    };
    let (label, text) =
        materials.store_compressed_joined(&[("map_code", stream), ("map_pages", &pages)]);
    if !text.is_empty() {
        out.line(&text);
    }
    labels.insert("code_stream", label);
    for (name, address) in map_ram_pointers(map) {
        labels.insert(name, address);
    }
    // Or it stays in the cartridge, in blocks of up to a bank, and the
    // pages point there: see [`code_in_rom`]. Two maps with the same block
    // share it.
    let mut chunks: Vec<(usize, String)> = Vec::new();
    if in_rom {
        for (start, bytes) in rom_code_chunks(map)? {
            let (label, text) = materials.store("rom_code", bytes);
            if !text.is_empty() {
                out.line(&text);
            }
            chunks.push((start, label));
        }
        labels.insert("evcode", chunks[0].1.clone());
    }
    if in_wram {
        // Nothing in the cartridge: the record points behind the bytecode.
        labels.insert("pages", format!("GRID_HIGH + ${:04X}", pages_offset(map)));
        return Ok(labels);
    }
    if in_rom {
        let dest = |offset: usize| {
            let (start, label) = chunks
                .iter()
                .rev()
                .find(|(start, _)| *start <= offset)
                .unwrap();
            format!("{label} + {}", offset - start)
        };
        out.push_str(&page_table_with(&PageMap::of(map), number, &dest));
    } else {
        out.push_str(&page_table(&PageMap::of(map), number, &labels["evcode"]));
    }
    // The page table is not shared: it carries symbolic pointers inside,
    // whose bytes the linker sets, so there is no content to compare it by.
    // The npc_poses and the actor table are shared, and already have their
    // labels.
    labels.insert("pages", format!("pages_{number}"));
    Ok(labels)
}

/// That what each map spends fits the VRAM layout it got.
pub fn check_counts(map: &Map) -> Result<()> {
    let layout = layout_of(map)?;
    let sprite_tiles = map.sprite.as_ref().map_or(0, |s| s.tiles.len() / 32);
    for (count, name, room) in [
        (
            map.tiles.len() / BYTES_PER_TILE,
            "tiles",
            layout.tiles.count,
        ),
        (map.above_tiles.len() / 32, "above", layout.above.count),
        (sprite_tiles, "sprites", layout.sprites.count),
    ] {
        if count > room as usize {
            return Err(Bad::new(format!(
                "map {}: with this VRAM layout, {name} needs {count} tiles and {room} fit",
                map.id
            )));
        }
    }
    if map.pages.len() > MAX_PAGES {
        return Err(Bad::new(format!(
            "map {} has {} event pages and {MAX_PAGES} fit: see MAX_PAGES",
            map.id,
            map.pages.len()
        )));
    }
    // By event, counted from the first page's and round past the last one:
    // the console halves the table to find an event's pages, which come
    // together —`pages_of` in the runtime's action_key.s—. The test pages,
    // event 0's behind the rest, are why it may go round.
    if let Some(first) = map.pages.first() {
        let from_first = |p: &Page| (p.event - first.event) as u16;
        if !map.pages.is_sorted_by_key(from_first) {
            return Err(Bad::new(format!(
                "map {}: its event pages are not in the order of their events",
                map.id
            )));
        }
    }
    if let Some(sprite) = &map.sprite {
        if sprite.route_gfx.len() > ROUTE_GFX_MAX {
            return Err(Bad::new(format!(
                "map {} has {} graphics of command 34 and {ROUTE_GFX_MAX} fit: see ROUTE_GFX_MAX",
                map.id,
                sprite.route_gfx.len()
            )));
        }
    }
    Ok(())
}

/// The poses of each character that changes pose, **once per quantization**
/// and not once per cartridge: two maps that draw the same character with
/// the same palette share its bank, and one that quantized it differently
/// carries its own. And each pose once, even if several banks repeat it:
/// the pose tables point to it.
///
/// **Only the poses some map can show** —Wally's `shows`, joined over the
/// maps that share the bank—: a still event that only turns shows four of
/// its twelve. The entry keeps its twelve pointers, so the console's table
/// does not change; the ones of a pose nobody shows point at one that is
/// there —see [`stand_in`]—. Before emitting, [`requested`] reads from the
/// map's tables every pose the console can ask for, and one that is not
/// there stops the build: it would show another one.
pub struct Poses {
    /// Each distinct pose as the cartridge stores it, by its number in its
    /// label, `pose_<n>`: see [`pose_record`].
    pub records: Vec<Vec<u8>>,
    /// Per map, the labels of each character's poses.
    pub per_map: Vec<PoseLabels>,
    /// What it says, in order.
    pub notes: Vec<String>,
}

impl Poses {
    /// The section of the `.inc` with the poses the ROM keeps: all but in a
    /// cartridge with [`crate::poses_in_msu`].
    fn text(&self, stays: impl Fn(usize) -> bool) -> String {
        let mut text = String::from(
            "; --- the poses of the characters that change pose, for the whole ROM ---\n",
        );
        for (n, record) in self.records.iter().enumerate().filter(|(n, _)| stays(*n)) {
            let _ = writeln!(text, "{}", block(&format!("pose_{n}"), record));
        }
        text.push('\n');
        text
    }

    /// Which of each map's poses travel in the `.msu`, and where they go:
    /// `raw` is what each map's load leaves in WRAM.
    fn in_msu(
        &self,
        maps: &[Map],
        raw: &[crate::materials::RawBlocks],
    ) -> crate::poses_in_msu::Plan {
        let number = |label: &String| label["pose_".len()..].parse::<usize>().unwrap();
        let of = |map: usize, k: usize| {
            let pair = &maps[map].sprite.as_ref().unwrap().animated[k];
            self.per_map[map][pair].iter().map(number)
        };
        let mut leaders = BTreeSet::new();
        let mut asks = Vec::new();
        for (m, map) in maps.iter().enumerate() {
            let sprite = map.sprite.as_ref();
            for (_, _, k, _) in sprite.map_or(&[][..], |s| s.actors.as_slice()) {
                leaders.extend(k.iter().flat_map(|&k| of(m, k)));
            }
            asks.push(crate::poses_in_msu::Asks {
                rooms: crate::poses_in_msu::rooms(map, &raw[m]),
                table: (0..sprite.map_or(0, |s| s.animated.len()))
                    .flat_map(|k| of(m, k))
                    .collect(),
            });
        }
        crate::poses_in_msu::plan(&asks, &self.records, &leaders)
    }
}

pub fn poses(maps: &[Map], rows: &[Vec<NpcRow>]) -> Result<Poses> {
    let mut global: Vec<((String, i64), Vec<u8>)> = Vec::new();
    let mut banks: Vec<Vec<u8>> = Vec::new();
    let mut shown: Vec<BTreeSet<usize>> = Vec::new();
    let mut index_per_map: Vec<Vec<((String, i64), usize)>> = Vec::new();
    let mut notes = Vec::new();
    for map in maps {
        let mut own = Vec::new();
        for bank in map.sprite.as_ref().map_or(&[][..], |s| s.banks.as_slice()) {
            let data = bank.poses().to_vec();
            let (charset, index) = (bank.charset(), bank.index());
            let pair = (charset.to_string(), index);
            let found = global.iter().position(|(p, d)| *p == pair && *d == data);
            let g = match found {
                Some(g) => g,
                None => {
                    if global.iter().any(|(p, _)| *p == pair) {
                        notes.push(format!(
                            "  map {}: {charset}:{index} goes with a pose bank of its own, quantized \
                             differently than in another map",
                            map.id
                        ));
                    }
                    global.push((pair.clone(), data.clone()));
                    banks.push(data);
                    shown.push(BTreeSet::new());
                    banks.len() - 1
                }
            };
            shown[g].extend(bank.shows());
            own.push((pair, g));
        }
        index_per_map.push(own);
    }
    for ((map, own), rows) in maps.iter().zip(&index_per_map).zip(rows) {
        for (k, asked) in requested(map, rows)? {
            let Some((pair, g)) = own.get(k) else {
                return Err(Bad::new(format!(
                    "map {}: a row asks for entry {k} of the pose table and it has {}",
                    map.id,
                    own.len()
                )));
            };
            let missing: Vec<usize> = asked.difference(&shown[*g]).copied().collect();
            if !missing.is_empty() {
                return Err(Bad::new(format!(
                    "map {}: {}:{} can show poses {missing:?} and its pose bank carries {:?}: see \
                     `map_poses` in Wally",
                    map.id, pair.0, pair.1, shown[*g]
                )));
            }
        }
    }
    let mut records: Vec<Vec<u8>> = Vec::new();
    let mut label_of: HashMap<Vec<u8>, String> = HashMap::new();
    let mut bank_poses: Vec<Vec<String>> = Vec::new();
    let mut drawn = 0;
    let mut left_out = 0;
    for (data, shows) in banks.iter().zip(&shown) {
        let mut theirs: Vec<Option<String>> = Vec::new();
        for pose in 0..SPRITE_POSES {
            if !shows.contains(&pose) {
                theirs.push(None);
                left_out += 1;
                continue;
            }
            let bytes = data
                [(pose * POSE_BYTES).min(data.len())..((pose + 1) * POSE_BYTES).min(data.len())]
                .to_vec();
            let label = match label_of.get(&bytes) {
                Some(l) => l.clone(),
                None => {
                    let l = format!("pose_{}", label_of.len());
                    let record = pose_record(&bytes);
                    drawn += (record.len() - 2) / TILE_BYTES;
                    records.push(record);
                    label_of.insert(bytes, l.clone());
                    l
                }
            };
            theirs.push(Some(label));
        }
        let theirs = (0..SPRITE_POSES)
            .map(|pose| theirs[stand_in(pose, shows)].clone().unwrap_or_default())
            .collect();
        bank_poses.push(theirs);
    }
    let total = SPRITE_POSES * banks.len();
    if left_out > 0 {
        notes.push(format!(
            "  poses: {left_out} of {total} never shown and left out, {:.1} KB less",
            left_out as f64 * POSE_BYTES as f64 / 1024.0
        ));
    }
    notes.push(format!(
        "  poses: {} distinct out of {}, {:.1} KB less",
        label_of.len(),
        total - left_out,
        (total - left_out - label_of.len()) as f64 * POSE_BYTES as f64 / 1024.0
    ));
    // And what leaving out their empty tiles saves, the masks paid.
    let tiles = label_of.len() * POSE_TILES;
    notes.push(format!(
        "  poses: {} of their {tiles} tiles empty, {:.1} KB less",
        tiles - drawn,
        ((tiles - drawn) * TILE_BYTES) as f64 / 1024.0 - (2 * label_of.len()) as f64 / 1024.0
    ));
    let per_map = index_per_map
        .into_iter()
        .map(|own| {
            own.into_iter()
                .map(|(pair, g)| (pair, bank_poses[g].clone()))
                .collect()
        })
        .collect();
    Ok(Poses {
        records,
        per_map,
        notes,
    })
}

/// Which pose a pointer of `pose` aims at when no map shows it: itself if
/// some map does, else one that is there in the same direction, else in the
/// same column, else the first. Nobody asks for it —[`requested`] checks
/// it—, so this only decides what the mistake would look like: the
/// character facing the right way in another frame.
pub fn stand_in(pose: usize, shows: &BTreeSet<usize>) -> usize {
    if shows.contains(&pose) || shows.is_empty() {
        return pose;
    }
    let row = pose / 3 * 3..pose / 3 * 3 + 3;
    shows
        .iter()
        .copied()
        .find(|p| row.contains(p))
        .or_else(|| shows.iter().copied().find(|p| p % 3 == pose % 3))
        .unwrap_or_else(|| *shows.iter().next().unwrap())
}

/// Every pose of each entry of the map's pose table the console can ask
/// for, read from the tables it emits and not from Wally's reasons:
///
/// * a leader candidate's and a graphic of command 34's, all twelve: the
///   hero walks, and so does an event that takes one;
/// * a row that carries an entry: all twelve if it walks, the three of its
///   pose's row if it only steps in place —`animate_still`—, all twelve if
///   it does and turns toward the hero;
/// * a page's +30 entry —see `page_table`—: an event that walks takes the
///   page's twelve —`walker_graphic`—, or its row if it animates; a still
///   one that turns toward the hero, the four facings of the page's column
///   —`TURN_DIR` and the column in `turn_toward_hero.s`—;
/// * a shared slot's poses, each one;
/// * a cache's still poses its events start with or a page brings and, for
///   one of its `turners` —the still ones routes only turn—, the four
///   facings of the middle column and of each of those: a route slot starts
///   in the middle column unless the page fixes it —`route_for_event`,
///   `animation_type_into_slot`—. Who the turners are is Wally's to say: the
///   tables do not show which events a route reaches.
pub fn requested(map: &Map, rows: &[NpcRow]) -> Result<BTreeMap<usize, BTreeSet<usize>>> {
    let mut out: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let Some(sprite) = map.sprite.as_ref() else {
        return Ok(out);
    };
    let all = || (0..SPRITE_POSES).collect::<BTreeSet<usize>>();
    let row = |pose: usize| (pose / 3 * 3..pose / 3 * 3 + 3).collect::<BTreeSet<usize>>();
    let facings = |pose: usize| {
        (0..4)
            .map(|d| d * 3 + pose % 3)
            .collect::<BTreeSet<usize>>()
    };
    let mut add = |k: usize, poses: BTreeSet<usize>| out.entry(k).or_default().extend(poses);
    let entry = |charset: &str, index: i64| {
        sprite
            .animated
            .iter()
            .position(|(c, i)| c == charset && *i == index)
    };
    for (_, _, k, _) in &sprite.actors {
        if let Some(k) = k {
            add(*k, all());
        }
    }
    for g in &sprite.route_gfx {
        if g.entry() != 0xFF {
            add(g.entry(), all());
        }
    }
    let turning: BTreeSet<i64> = map.turning.iter().copied().collect();
    let turns = |event: i64| {
        turning.contains(&event) && map.pages.iter().any(|p| p.event == event && p.turns)
    };
    // The ones that only step in place and walk nowhere, and their twins.
    let in_place: BTreeSet<i64> = map
        .animates_still
        .iter()
        .copied()
        .chain(map.animates_with.iter().map(|&[e, _]| e))
        .collect();
    for r in rows {
        if let Some(k) = r.poses {
            let pose = r.pose as usize;
            add(
                k,
                if !in_place.contains(&r.event) || turns(r.event) {
                    all()
                } else {
                    row(pose)
                },
            );
        }
    }
    let movable: BTreeSet<i64> = map.movable.iter().copied().collect();
    for page in &map.pages {
        let Some((charset, index, pose)) = &page.graphic else {
            continue;
        };
        let page_turns = page.turns && turning.contains(&page.event);
        if !(page_turns || movable.contains(&page.event)) {
            continue;
        }
        let Some(k) = entry(charset, *index) else {
            continue;
        };
        let pose = *pose as usize;
        let poses = if movable.contains(&page.event) {
            if in_place.contains(&page.event) && !turns(page.event) {
                row(pose)
            } else {
                all()
            }
        } else {
            facings(pose)
        };
        add(k, poses);
    }
    if let Some(shared) = &sprite.shared {
        for &(k, pose) in &shared.poses {
            add(k, BTreeSet::from([pose as usize]));
        }
    }
    if let Some(cache) = &sprite.cache {
        let turners: BTreeSet<i64> = cache.turners.iter().map(|&e| e as i64).collect();
        let mut started: Vec<(i64, u32)> = cache
            .events
            .iter()
            .filter_map(|e| e.1.map(|key| (e.0 as i64, key as u32)))
            .collect();
        started.extend(map.pages.iter().filter_map(|p| {
            p.draws
                .as_ref()
                .and_then(|d| d.key)
                .map(|key| (p.event, key))
        }));
        for (event, key) in started {
            let Some((_, _, pose, k, _)) = cache.stills.get(key as usize) else {
                continue;
            };
            let pose = *pose as usize;
            add(*k, BTreeSet::from([pose]));
            if turners.contains(&event) {
                let mut turned = facings(pose);
                turned.extend(facings(1));
                add(*k, turned);
            }
        }
    }
    Ok(out)
}

/// The colours of the graphics only the hero shows, which go in the
/// leaders' palette with colours of their own —see `drawable_npcs` in
/// Wally—: each set once for the whole cartridge, thirty bytes each, and
/// the console uploads the one the graphic names when the hero takes it.
pub struct HeroColors {
    sets: Vec<Vec<u16>>,
}

impl HeroColors {
    /// The entries a graphic can name: one byte, and 0 is none.
    pub const MAX: usize = 255;

    pub fn of(maps: &[Map]) -> Result<HeroColors> {
        let mut sets: Vec<Vec<u16>> = Vec::new();
        for map in maps {
            for g in map
                .sprite
                .as_ref()
                .map_or(&[][..], |s| s.route_gfx.as_slice())
            {
                let colors = g.colors();
                if colors.is_empty() || sets.iter().any(|s| s == colors) {
                    continue;
                }
                if colors.len() > OBJ_COLORS {
                    return Err(Bad::new(format!(
                        "map {}: a graphic of command 34 brings {} colours and a palette holds {OBJ_COLORS}",
                        map.id,
                        colors.len()
                    )));
                }
                sets.push(colors.to_vec());
            }
        }
        if sets.len() > Self::MAX {
            return Err(Bad::new(format!(
                "the graphics only the hero shows bring {} sets of colours and `hero_colors` names {}",
                sets.len(),
                Self::MAX
            )));
        }
        Ok(HeroColors { sets })
    }

    /// Which entry holds `colors`, from 1; 0 for none.
    pub fn entry(&self, colors: &[u16]) -> u8 {
        if colors.is_empty() {
            return 0;
        }
        self.sets
            .iter()
            .position(|s| s == colors)
            .map_or(0, |k| k as u8 + 1)
    }

    /// The table, with one byte when it is empty: the runtime names it
    /// always.
    pub fn asm(&self) -> String {
        let mut bytes = Vec::new();
        for set in &self.sets {
            let mut words = set.clone();
            words.resize(OBJ_COLORS, 0);
            bytes.extend(
                words
                    .iter()
                    .flat_map(|w| [(w & 0xFF) as u8, (w >> 8) as u8]),
            );
        }
        if bytes.is_empty() {
            bytes.push(0);
        }
        format!("{}\n\n", block("hero_colors", &bytes))
    }
}

/// What [`maps`] writes: three pieces of the `.inc` and what it says.
pub struct Written {
    /// The record's offsets.
    pub offsets: String,
    /// The poses, the LZ2 caps and each map's data blocks, in `RODATA`.
    pub maps: String,
    /// The map table and the ChipSet animation's.
    pub tables: String,
    /// What it says while it writes, in order.
    pub notes: Vec<String>,
    /// What was shared and compressed.
    pub report: Vec<String>,
    /// Per map, how many frames the console takes to decompress it.
    pub frames: Vec<f64>,
    /// Per map, what the console decompresses, uncompressed.
    pub raw: Vec<crate::materials::RawBlocks>,
}

/// Everything the cartridge carries per map.
pub fn maps(maps: &[Map]) -> Result<Written> {
    maps_with(maps, false, false)
}

/// [`maps`], and with `msu` each LZ2 stream marked as one that may go to
/// the `.msu`: see [`Materials::msu`]. With `poses_in_msu`, the characters'
/// poses go there: see [`crate::poses_in_msu`].
pub fn maps_with(maps: &[Map], msu: bool, poses_in_msu: bool) -> Result<Written> {
    for map in maps {
        check_counts(map)?;
    }
    let rows: Vec<Vec<NpcRow>> = maps.iter().map(npc_table).collect::<Result<_>>()?;
    let raw: Vec<crate::materials::RawBlocks> =
        maps.iter().map(raw_blocks).collect::<Result<_>>()?;
    // And the ChipSet variants', compressed with the maps' and not written to
    // `raw/`, which is what the console loads on entering a map.
    let variants_raw: Vec<(i64, crate::materials::RawBlocks)> = maps
        .iter()
        .flat_map(|m| m.variants.iter().map(move |v| (m.id, variant_raw(m, v))))
        .collect();
    let refs: Vec<(i64, &crate::materials::RawBlocks)> = maps
        .iter()
        .zip(&raw)
        .map(|(m, r)| (m.id, r))
        .chain(variants_raw.iter().map(|(id, r)| (*id, r)))
        .collect();
    let compressed = crate::materials::compress_blocks(&refs)?;
    let frames = raw
        .iter()
        .map(|r| crate::materials::decompress_frames(r, &compressed))
        .collect();
    let mut poses = poses(maps, &rows)?;
    let plan = poses_in_msu.then(|| poses.in_msu(maps, &raw));
    let hero_colors = HeroColors::of(maps)?;
    let mut text = Inc::new(poses.text(|n| plan.as_ref().is_none_or(|p| p.in_rom.contains(&n))));
    text.push_str(&hero_colors.asm());
    {
        use crate::materials::*;
        text.line("; The LZ2 caps, which decompress.s enforces");
        text.constant("LZ2_CAP_BACKDROP", hex(4, LZ2_CAP_BACKDROP));
        text.constant("LZ2_CAP_ABOVE_Y_SPRITES", hex(4, LZ2_CAP_ABOVE_AND_SPRITES));
        text.constant("LZ2_CAP_ANIM", hex(4, LZ2_CAP_ANIM));
        text.constant("LZ2_CAP_GRID", hex(5, LZ2_CAP_GRID));
        text.line("; The top of $7F's upper half, which nothing behind the grid reaches:");
        text.line("; `GRID_TOP` in far_ram.s, and `GRID_TOP_BYTES` in materials.rs");
        text.constant("GRID_TOP_GOLD", GRID_TOP_GOLD);
        text.constant("GRID_TOP_POSED", GRID_TOP_POSED);
        text.line("; Where the grid is in WRAM, as this wrote it into what it compressed:");
        text.line("; far_ram.s asserts it is where the linker put `GRID` and `GRID_HIGH`");
        text.constant("GRID_AT", hex(6, GRID_AT));
        text.constant("GRID_HIGH_AT", hex(6, GRID_HIGH_AT));
        text.line("; What of the grid's first half a painted map's grid may take: `PAINT_Q`");
        text.line("; in painted.s goes right after it");
        text.constant("PAINT_ROOM", hex(4, PAINT_ROOM));
        text.line("");
    }
    let mut materials = Materials::new(true, compressed);
    materials.msu = msu;
    let mut labels = Vec::new();
    let mut variants: Vec<VariantRecord> = Vec::new();
    let mut alone: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (number, map) in maps.iter().enumerate() {
        // The console's tests read the table order from this line. In a
        // cartridge whose streams may go to the `.msu`, it goes behind a
        // `.segment` line: the packing carries a comment inside the piece
        // before it, and the one before is the map's last stream —since
        // 2026-11-16 the bytecode's and page table's block—, which leaves
        // the text when it goes to the `.msu`. After a `.segment` it stays
        // in the text on its own: see `pack_with_msu` in rm2k-snes-cartridge.
        if msu {
            text.line(".segment \"RODATA\"");
        }
        text.line(&format!(
            "; --- {number}: map {} {} ---",
            map.is.unwrap_or(map.id),
            quoted(&map.name)
        ));
        let mut data = Inc::default();
        let theirs = map_data(
            map,
            number,
            &rows[number],
            &poses.per_map[number],
            plan.as_ref().and_then(|p| p.images[number].as_ref()),
            &hero_colors,
            &mut materials,
            &mut data,
        )?;
        // And its ChipSet variants', right behind: see [`variant_data`].
        if !map.variants.is_empty() {
            let (records, blocks) = variant_data(
                map,
                number,
                &rows[number],
                &theirs,
                &mut materials,
                &mut data,
            )?;
            variants.extend(records);
            alone.insert(number, blocks);
        }
        text.push_str(&data.into_text());
        labels.push(theirs);
    }
    let variant_runs: Vec<(usize, &[Run])> = variants
        .iter()
        .map(|v| (v.number, maps[v.number].variants[v.k - 1].runs.as_slice()))
        .collect();
    // Each table, and a blank line between two.
    let mut tables = Inc::default();
    map_table(&mut tables, maps, &labels, &rows, &variants)?;
    tables.line("");
    anim_table(&mut tables, maps, &rows, &variant_runs)?;
    tables.line("");
    map_code_table(&mut tables, maps, &labels);
    tables.line("");
    share_table(&mut tables, maps)?;
    tables.line("");
    cache_table(&mut tables, maps)?;
    tables.line("");
    pose_masks_table(&mut tables, maps);
    // And where the poses are in the `.msu`, only in a cartridge that reads
    // them from there: `poses_from_msu.s` assembles nothing without
    // `POSES_IN_MSU`.
    if let Some(plan) = &plan {
        tables.line("");
        let images: Vec<Option<String>> = labels
            .iter()
            .map(|l| l.get("pose_image").cloned())
            .collect();
        crate::poses_in_msu::tables(&mut tables, plan, &images);
        poses.notes.push(plan.note(&poses.records));
    }
    tables.line("");
    arrow_objs_table(&mut tables, maps)?;
    tables.line("");
    layer_texts_table(&mut tables, maps);
    boxed_texts_table(&mut tables, maps);
    face_palettes_table(&mut tables, maps);
    // And `ChangeMapTileset`'s, only in a cartridge with a map that swaps its
    // ChipSet: see `tileset.s`, which assembles nothing without
    // `tileset_variants`.
    if !variants.is_empty() {
        tables.line("");
        tileset_table(&mut tables, maps, &variants, &alone)?;
    }
    // And the still events drawn into the background, only in a cartridge
    // that has some: see `posed.s`, which assembles nothing without
    // `posed_stills`.
    if maps.iter().any(|m| !m.posed.is_empty()) {
        tables.line("");
        crate::posed::posed_table(&mut tables, maps)?;
    }
    // And their groups, the same: `posed.s` assembles nothing of them
    // without `posed_groups`.
    if maps.iter().any(|m| !m.groups.is_empty()) {
        tables.line("");
        crate::posed::group_table(&mut tables, maps)?;
    }
    // And the looks of the events drawn with a tile, only in a cartridge
    // that has some: see `tiled_rows.s`, which assembles nothing without
    // `tiled_rows`.
    if maps
        .iter()
        .any(|m| m.sprite.as_ref().is_some_and(|s| s.tiled.is_some()))
    {
        tables.line("");
        crate::tiled::tiled_table(&mut tables, maps)?;
    }
    // Only in a cartridge that shows some panorama, or has a map with
    // shades, which go with the veils: one that does not gets the same
    // `.inc` as before there were any. See `pano.s` and `shade.s`.
    if maps
        .iter()
        .any(|m| m.panorama.is_some() || m.shade.is_some())
    {
        tables.line("");
        crate::panorama::panorama_table(&mut tables, maps, msu)?;
    }
    // And the code of the maps that loop, only in a cartridge that has one:
    // see `wrap.s`, which assembles nothing without `wrap_maps`.
    if maps.iter().any(|m| m.wrap[0] || m.wrap[1]) {
        tables.line("");
        tables.line("; Some map loops: see `wrap.s`.");
        tables.line("wrap_maps = 1");
    }
    // And the grids that stay in the cartridge, only in one that has some:
    // see `rom_grid.s`, which assembles nothing without `rom_grids`.
    if maps.iter().any(Map::grid_in_rom) {
        tables.line("");
        rom_grid_table(&mut tables, maps, &labels);
    }
    // And the painted ones, only in a cartridge that has some: see
    // `painted.s`, which assembles nothing without `paint_table`.
    if maps
        .iter()
        .any(|m| m.panorama.as_ref().is_some_and(|p| p.mode == 4))
    {
        tables.line("");
        crate::panorama::paint_table(&mut tables, maps)?;
    }
    // And the ones with their ground at 4 bits and nothing in BG3, only in a
    // cartridge that has some: see `ground4_find` in `pano.s`.
    let at_four_bits: Vec<String> = maps
        .iter()
        .enumerate()
        .filter(|(_, m)| m.ground_at_four_bits())
        .map(|(number, _)| format!("    .word {number}"))
        .collect();
    if !at_four_bits.is_empty() {
        tables.line("");
        tables.line("; The maps with their ground at 4 bits and nothing in BG3: see `pano.s`.");
        tables.ended("ground4_maps", 2, &at_four_bits);
    }
    Ok(Written {
        offsets: offsets(),
        maps: text.into_text(),
        tables: tables.into_text(),
        notes: poses
            .notes
            .into_iter()
            .chain(arrow_notes(maps)?)
            .chain(maps.iter().filter_map(code_in_rom_note))
            .collect(),
        report: materials.report(),
        frames,
        raw,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `table` writes.
    fn written(table: impl FnOnce(&mut Inc) -> Result<()>) -> String {
        let mut out = Inc::default();
        table(&mut out).unwrap();
        out.into_text()
    }

    #[test]
    fn a_block_s_mask_is_what_the_bank_leaves_in_its_tiles() {
        // Sixty-four tiles: the first row of blocks, 0 to 3, whole, and
        // nothing of the rest.
        let mut tiles = vec![0u8; 64 * TILE_BYTES];
        tiles[0] = 1; // block 0, tile 0
        tiles[(16 + 1) * TILE_BYTES + 31] = 1; // block 0, tile 5: second row
        tiles[(48 + 15) * TILE_BYTES] = 1; // block 3, tile 15: its corner
        let masks = block_masks(&tiles);
        assert_eq!(masks.len(), POSE_BLOCKS);
        assert_eq!(masks[..4], [0x0021, 0, 0, 0x8000]);
        // Beyond the bank, VRAM holds whatever it had.
        assert!(masks[4..].iter().all(|&m| m == 0xFFFF));
    }

    /// Each literal operand of the `.byte`s and `.word`s, with the largest
    /// value its directive holds: what `ca65` checks, and answers with a
    /// `Range error` when it does not fit.
    fn literals(table: &str) -> Vec<(String, i64, i64)> {
        let mut out = vec![];
        for line in table.lines() {
            let code = line.split(';').next().unwrap().trim();
            let (max, operands) = if let Some(rest) = code.strip_prefix(".byte ") {
                (0xFF, rest)
            } else if let Some(rest) = code.strip_prefix(".word ") {
                (0xFFFF, rest)
            } else {
                continue;
            };
            for operand in operands.split(',').map(str::trim) {
                let value = match operand.strip_prefix('$') {
                    Some(hex) => i64::from_str_radix(hex, 16).ok(),
                    None => operand.parse().ok(),
                };
                if let Some(value) = value {
                    out.push((line.to_string(), value, max));
                }
            }
        }
        out
    }

    /// The test event as the converter writes it: one page per case, the
    /// k-th asking for the case variable to be at least k.
    fn test_pages(count: i64) -> Vec<Page> {
        (0..count)
            .map(|k| Page {
                event: 1,
                page: k,
                trigger: TRIGGER_AUTOSTART,
                has_code: true,
                offset: 4 * k as usize,
                variable: (k > 0).then_some((7, 1, k)),
                ..Page::default()
            })
            .collect()
    }

    #[test]
    fn more_than_256_test_pages_fit_in_the_page_table() {
        // On 2026-10-01 the release cartridge reached 256 and the next one
        // did not assemble, because +2 carried the page number whole.
        let pages = test_pages(300);
        let map = PageMap {
            pages: &pages,
            changing: &[],
            appearing: &[],
            leaders: Vec::new(),
            turning: &[],
            movable: &[],
            animated: &[],
            animated_palettes: &[],
        };
        let table = page_table(&map, 0, "evcode_0");
        let operands = literals(&table);
        assert!(operands.len() > 300 * 10, "the table was not read");
        for (line, value, max) in operands {
            assert!(
                (0..=max).contains(&value),
                "{value} does not fit in: {line}"
            );
        }
        // And the page that asks for the case variable at 299 says so whole.
        assert!(table.contains(".word 299 ; +26 against what"), "{table}");
    }

    /// A page that steps in place says so in bit 4 of its +13, as one with
    /// a route of its own does: `row_steps` and `page_pose_into_slot` in
    /// the runtime read it.
    #[test]
    fn a_page_says_whether_it_steps_in_place() {
        let mut pages = test_pages(2);
        pages[1].steps = true;
        let map = PageMap {
            pages: &pages,
            changing: &[1],
            appearing: &[],
            leaders: Vec::new(),
            turning: &[],
            movable: &[1],
            animated: &[],
            animated_palettes: &[],
        };
        let table = page_table(&map, 0, "evcode_0");
        let flags: Vec<u8> = table
            .lines()
            .filter(|l| l.contains("; +13"))
            .map(|l| l.split_whitespace().nth(1).unwrap().parse().unwrap())
            .collect();
        assert_eq!(flags, [0xA0, 0xB0], "{table}");
    }

    /// An event whose pages differ in what a route forced on it takes from
    /// them —the speed, the frequency, the layer, the facing lock— is looked
    /// at by the refresh —bit 6 of +13— though none has a route of its own:
    /// the new page's has to reach its route slot. One whose pages agree is
    /// not.
    #[test]
    fn the_refresh_looks_at_an_event_whose_pages_lend_a_route_something_else() {
        let page = |event, speed, frequency, layer, fixed_direction| Page {
            event,
            speed,
            frequency,
            layer,
            fixed_direction,
            ..Page::default()
        };
        let pages = [
            page(1, 3, 8, 1, false),
            page(1, 5, 8, 1, false),
            page(2, 4, 8, 1, false),
            page(2, 4, 8, 1, false),
            page(3, 4, 8, 1, false),
            page(3, 4, 5, 1, false),
            page(4, 4, 8, 1, false),
            page(4, 4, 8, 0, false),
            page(5, 4, 8, 1, false),
            page(5, 4, 8, 1, true),
        ];
        let map = PageMap {
            pages: &pages,
            changing: &[],
            appearing: &[],
            leaders: Vec::new(),
            turning: &[],
            movable: &[],
            animated: &[],
            animated_palettes: &[],
        };
        let table = page_table(&map, 0, "evcode_0");
        let flags: Vec<u8> = table
            .lines()
            .filter(|l| l.contains("; +13"))
            .map(|l| l.split_whitespace().nth(1).unwrap().parse().unwrap())
            .collect();
        assert_eq!(flags, [64, 64, 0, 0, 64, 64, 64, 64, 64, 72], "{table}");
    }

    /// +30 and +31 of an event that turns toward the hero: a page without
    /// commands does not turn it, bit 7, but says what it draws all the same,
    /// for `turn_check` to leave it turned. One that faces its own way has no
    /// pose that matches, whether the event walks or not.
    #[test]
    fn a_page_that_answers_nobody_says_what_it_draws() {
        let page = |event, turns, fixed_direction| Page {
            event,
            turns,
            fixed_direction,
            graphic: Some(("People".into(), 2, 7)),
            ..Page::default()
        };
        let pages = [
            page(1, true, false),
            page(1, false, false),
            page(1, false, true),
            page(2, true, false),
            page(2, false, true),
            page(3, false, false),
        ];
        let map = PageMap {
            pages: &pages,
            changing: &[],
            appearing: &[],
            leaders: Vec::new(),
            turning: &[1, 2],
            movable: &[2],
            animated: &[("People".into(), 2)],
            animated_palettes: &[3],
        };
        let table = page_table(&map, 0, "evcode_0");
        let got: Vec<&str> = table
            .lines()
            .filter(|l| l.contains("; +30"))
            .map(|l| l.trim().split(" ;").next().unwrap())
            .collect();
        assert_eq!(
            got,
            [
                ".byte $00, $37",
                ".byte $00, $B7",
                ".byte $FF, $80",
                ".byte $00, $37",
                ".byte $00, $BF",
                ".byte $FF, $80",
            ],
            "{table}"
        );
    }

    /// A page with its own route carries two pointers inside the map's
    /// event code —+8 its code, +16 the orders of its route— and both have
    /// to come from the label `page_table` receives, not from the map's
    /// number. The label is set by `Materials`, which numbers by kind and
    /// shares the equal blocks: with a shared code block before this map's,
    /// `evcode_<map>` is **another** map's, or does not exist and `ca65`
    /// falls over with "Symbol 'evcode_82' is undefined".
    ///
    /// The +16 rebuilt the name until 2026-09-27: the deduplication of
    /// 2026-09-07 fixed the +8 and did not see it, because no cartridge had
    /// a shared code block before a map with its own routes. A `release`
    /// with the maps up to 85 uncovered it. Until 2026-11-25 this was ABL's
    /// `tests/tooling/test_pages.py`, through `rm2k-snes-mapdata pages`.
    #[test]
    fn the_own_route_points_to_the_block_it_receives() {
        let pages = [Page {
            event: 0,
            page: 1,
            trigger: crate::engine::TRIGGER_PARALLEL.into(),
            layer: 1,
            has_code: true,
            offset: 0,
            route_offset: 1,
            frequency: 3,
            speed: 4,
            own_route: Some(crate::request::OwnRoute {
                repeats: true,
                skippable: false,
                fixed_direction: false,
                animation_continues: false,
                spin: false,
                pattern: 0,
                lends: false,
                frequency: 3,
                speed: 4,
                orders: 1,
                family: 0,
            }),
            ..Page::default()
        }];
        let map = PageMap {
            pages: &pages,
            changing: &[],
            appearing: &[],
            leaders: Vec::new(),
            turning: &[],
            movable: &[],
            animated: &[],
            animated_palettes: &[],
        };
        // Map 7, whose code is the block evcode_3.
        let table = page_table(&map, 7, "evcode_3");
        let named: BTreeSet<&str> = table
            .match_indices("evcode_")
            .map(|(at, _)| {
                let end = table[at + 7..]
                    .find(|c: char| !c.is_ascii_digit())
                    .map_or(table.len(), |n| at + 7 + n);
                &table[at..end]
            })
            .collect();
        assert_eq!(named, BTreeSet::from(["evcode_3"]), "{table}");
        // Both pointers, the code's and the route's.
        assert!(table.matches("evcode_3").count() >= 2, "{table}");
    }

    /// On a layout whose sprites end with the first name table, the second
    /// one goes over the rows of blocks the ground leaves at the end of its
    /// tiles, and they are the animations'; on any other, and on a map that
    /// draws none, it stays where it is.
    #[test]
    fn the_second_name_table_goes_over_what_the_ground_leaves() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        let animation = Some(wally::answer::Animation {
            count: 0,
            base: 128,
            palette: 3,
            colors: 15,
        });
        let layout = &vram::LAYOUT_PANORAMA_MODE1;
        map.layout = layout.name.into();
        let sprite = map.sprite.as_mut().unwrap();
        sprite.tiles = vec![0; 192 * TILE_BYTES];
        sprite.palettes = vec![vec![[1, 2, 3]]; 3];
        sprite.image = (0, 0);
        sprite.animation = animation;
        // The ground's piece is $2000 to $3FFF: with a quarter of it used,
        // the table at $3000 is all free; with five eighths, its last three
        // rows, from $3400, and with a tile more its last two; with all of
        // it, none.
        let piece = layout.tiles.count as usize * BYTES_PER_TILE;
        for (used, select, rows) in [
            (piece / 4, 2, vec![0, 1, 2, 3]),
            (piece * 5 / 8, 2, vec![1, 2, 3]),
            (piece * 5 / 8 + 2, 2, vec![2, 3]),
            (piece, 0, vec![]),
        ] {
            map.tiles = vec![0; used];
            assert_eq!(
                second_table(&map).unwrap(),
                (select, rows.clone()),
                "{used}"
            );
            let room = animation_rooms(std::slice::from_ref(&map), &[]).unwrap()[0]
                .clone()
                .unwrap();
            // The second table's: the arrow has the row past the bank.
            let at: Vec<usize> = rows.iter().map(|r| 4 + r).collect();
            assert_eq!(
                (room.at.clone(), room.elsewhere),
                (at, rows.len()),
                "{used}"
            );
            let fields = map_fields(&map, layout, &[]);
            assert_eq!(fields["OBSEL_VALUE"], 0x20 | (select << 3) as i64, "{used}");
        }
        // Another ChipSet's tiles count too.
        map.tiles = vec![0; piece / 4];
        let mut variant: crate::request::Variant = serde_json::from_value(serde_json::json!({
            "chipset": 2, "draws": true, "tiles": "", "cgram": "", "above_tiles": "",
            "above_cgram": "", "above_first": 0, "runs": [], "blocks": "",
            "block_pass": "", "block_terrain": "", "terrain_outside": 0
        }))
        .unwrap();
        variant.tiles = vec![0; piece];
        map.variants.push(variant);
        assert_eq!(second_table(&map).unwrap(), (0, vec![]));
        map.variants.clear();
        // A map that draws no animation names nothing there.
        map.sprite.as_mut().unwrap().animation = None;
        assert_eq!(second_table(&map).unwrap(), (0, vec![]));
        // And a layout whose sprites go past the first table keeps the
        // second for them.
        map.sprite.as_mut().unwrap().animation = animation;
        map.layout = vram::LAYOUT_WINDOW.name.into();
        assert_eq!(second_table(&map).unwrap(), (0, vec![]));
        let room = animation_rooms(std::slice::from_ref(&map), &[]).unwrap()[0]
            .clone()
            .unwrap();
        assert_eq!((room.at, room.elsewhere), (vec![4, 5, 6], 0));
    }

    /// A map whose layout leaves few rows for its animations takes another
    /// that has them, if its ground fits there; and stays where it is if it
    /// does not, or if it has enough.
    #[test]
    fn an_animation_s_rows_may_ask_for_another_layout() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        let own = vram::LAYOUT_WINDOW.name;
        let other = vram::LAYOUT_WINDOW_SPRITE;
        map.layout = own.into();
        map.panorama = None;
        map.pictures = None;
        let sprite = map.sprite.as_mut().unwrap();
        sprite.tiles = vec![0; 320 * TILE_BYTES];
        sprite.palettes = vec![vec![[1, 2, 3]]; 3];
        sprite.image = (0, 0);
        sprite.animation = Some(wally::answer::Animation {
            count: 0,
            base: 256,
            palette: 3,
            colors: 15,
        });
        map.tiles = vec![0; other.tiles.count as usize * BYTES_PER_TILE];
        assert_eq!(roomier_layout(&mut map, &[], 2).unwrap(), None);
        assert_eq!(map.layout, own);
        assert_eq!(roomier_layout(&mut map, &[], 3).unwrap(), Some((2, 3)));
        assert_eq!(map.layout, other.name);
        // As many as there are, if not all the ones asked for.
        map.layout = own.into();
        assert_eq!(roomier_layout(&mut map, &[], 4).unwrap(), Some((2, 3)));
        // With a tile more of ground, it does not fit there.
        map.layout = own.into();
        map.tiles.push(0);
        assert_eq!(roomier_layout(&mut map, &[], 3).unwrap(), None);
        assert_eq!(map.layout, own);
    }

    /// The arrow's objects take the two tiles past the bank and the top
    /// palette the pictures leave, and nothing when one of the two is not
    /// there: the tiles past the layout's sprites, or the palettes all
    /// taken between the characters, the animation's box and the pictures.
    #[test]
    fn the_arrow_s_objects_go_past_the_bank_and_under_the_pictures() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        let cap = layout_of(&map).unwrap().sprites.count as usize;
        let sprite = map.sprite.as_mut().unwrap();
        sprite.tiles = vec![0; 300 * TILE_BYTES];
        sprite.palettes = vec![vec![[1, 2, 3]]; 3];
        sprite.image = (0, 0);
        sprite.animation = None;
        assert_eq!(
            arrow_obj(&map).unwrap(),
            0x8000 | GOLD_ROOM | 7 << 9 | 300,
            "tile 300, palette 7, and the gold window after"
        );
        // Under two palettes of pictures, and over an animation's box.
        let sprite = map.sprite.as_mut().unwrap();
        sprite.image = (256, 2);
        sprite.animation = Some(wally::answer::Animation {
            count: 0,
            base: 192,
            palette: 3,
            colors: 15,
        });
        assert_eq!(arrow_obj(&map).unwrap(), 0x8000 | GOLD_ROOM | 5 << 9 | 300);
        // With the eight taken, the cells.
        let sprite = map.sprite.as_mut().unwrap();
        sprite.palettes = vec![vec![[1, 2, 3]]; 4];
        sprite.animation = Some(wally::answer::Animation {
            count: 0,
            base: 192,
            palette: 4,
            colors: 15,
        });
        sprite.image = (256, 3);
        assert_eq!(arrow_obj(&map).unwrap(), 0);
        // The gold window's 44 tiles after the arrow's two, while they reach.
        let sprite = map.sprite.as_mut().unwrap();
        sprite.image = (0, 0);
        sprite.animation = None;
        let gold = ARROW_OBJ_TILES + GOLD_OBJ_TILES;
        sprite.tiles = vec![0; (cap - gold) * TILE_BYTES];
        assert_eq!(
            arrow_obj(&map).unwrap(),
            0x8000 | GOLD_ROOM | 7 << 9 | (cap - gold) as u16
        );
        // And without them, the arrow alone, until the last tile but one.
        let sprite = map.sprite.as_mut().unwrap();
        sprite.tiles = vec![0; (cap - gold + 1) * TILE_BYTES];
        assert_eq!(
            arrow_obj(&map).unwrap(),
            0x8000 | 7 << 9 | (cap - gold + 1) as u16
        );
        let sprite = map.sprite.as_mut().unwrap();
        sprite.tiles = vec![0; (cap - 2) * TILE_BYTES];
        assert_eq!(arrow_obj(&map).unwrap(), 0x8000 | 7 << 9 | (cap - 2) as u16);
        map.sprite.as_mut().unwrap().tiles = vec![0; (cap - 1) * TILE_BYTES];
        assert_eq!(arrow_obj(&map).unwrap(), 0);
        // A map nobody is drawn in has the whole bank.
        map.sprite = None;
        assert_eq!(arrow_obj(&map).unwrap(), 0x8000 | GOLD_ROOM | 7 << 9);
    }

    /// What the project's `hud` keeps goes before the arrow, and
    /// nothing else gets in by the palette freed for it.
    #[test]
    fn the_hud_goes_before_the_arrow() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        let cap = layout_of(&map).unwrap().sprites.count as usize;
        let sprite = map.sprite.as_mut().unwrap();
        sprite.palettes = vec![vec![[1, 2, 3]]; 7];
        sprite.image = (0, 0);
        sprite.animation = None;
        // One palette left: the arrow's, or the hud's.
        sprite.tiles = vec![0; (cap - 17) * TILE_BYTES];
        assert_eq!(
            arrow_obj(&map).unwrap(),
            0x8000 | 7 << 9 | (cap - 17) as u16
        );
        let set = |tiles, hud| SetSize {
            tiles,
            palettes: 1,
            blocks: false,
            hud,
        };
        assert!(!common_room(&map).unwrap().takes(&set(1, true)));
        map.hud = Some((15, 1));
        assert_eq!(arrow_obj(&map).unwrap(), 0);
        let room = common_room(&map).unwrap();
        assert_eq!((room.end, room.palette), (cap - 17, 0));
        assert!(room.takes(&set(17, true)) && !room.takes(&set(18, true)));
        assert!(!room.takes(&set(1, false)), "nobody else in the arrow's");
        assert!(
            !room.takes(&SetSize {
                blocks: true,
                ..set(1, true)
            }),
            "no row of blocks left"
        );
        // Two, and the arrow's tiles before it, while both fit.
        map.sprite.as_mut().unwrap().palettes.pop();
        assert_eq!(
            arrow_obj(&map).unwrap(),
            0x8000 | 7 << 9 | (cap - 17) as u16
        );
        let room = common_room(&map).unwrap();
        assert_eq!((room.end, room.palette), (cap - 15, 1));
        assert!(room.takes(&set(15, true)) && room.takes(&set(15, false)));
        map.hud = Some((16, 1));
        assert_eq!(arrow_obj(&map).unwrap(), 0);
        // And blocks at the next row, past the gold window.
        map.sprite.as_mut().unwrap().tiles = vec![0; (cap - 130) * TILE_BYTES];
        let room = common_room(&map).unwrap();
        assert_eq!((room.base(false), room.base(true)), (cap - 84, cap - 64));
    }

    #[test]
    fn the_twins_go_behind_the_positions_with_how_many() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        map.events = vec![[1, 2], [3, 4]];
        // Without twins, the word says none: the console reads it always.
        assert_eq!(ev_pos_bytes(&map).unwrap(), [1, 0, 2, 0, 3, 0, 4, 0, 0, 0]);
        map.twins = vec![[5, 6, 1], [7, 8, 0]];
        assert_eq!(
            ev_pos_bytes(&map).unwrap(),
            [1, 0, 2, 0, 3, 0, 4, 0, 2, 0, 5, 0, 6, 0, 1, 0, 7, 0, 8, 0, 0, 0]
        );
        assert_eq!(
            ev_pos_bytes(&map).unwrap().len(),
            2 * EV_STRIDE + 2 + 2 * TWIN_STRIDE
        );
        // One that points past the map's events is the converter's mistake.
        map.twins = vec![[5, 6, 2]];
        assert!(ev_pos_bytes(&map).is_err());
    }

    #[test]
    fn a_map_whose_code_does_not_fit_in_wram_keeps_it_in_the_cartridge() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut maps = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps;
        maps.truncate(2);
        // The first one fits, at the cap; the second goes over by a byte.
        maps[0].evcode = vec![1; LZ2_CAP_CODE];
        maps[1].evcode = (0..=LZ2_CAP_CODE).map(|i| i as u8).collect();
        maps[1].pages = test_pages(1);
        assert!(!code_in_rom(&maps[0]));
        assert!(code_in_rom(&maps[1]));
        // The second decompresses nothing behind its grid.
        assert!(raw_blocks(&maps[1]).unwrap()["map_code"].is_empty());
        let written = super::maps(&maps).map(|w| w.maps + &w.tables).unwrap();
        // Its bytecode goes whole in one bank, and its `map_code` entry says
        // 0 bytes behind the grid, so that `carry_one` never matches it.
        assert!(
            written.contains(&format!(".block {}\nrom_code_0:", LZ2_CAP_CODE + 1)),
            "no rom_code_0"
        );
        assert!(
            written.contains(".word .loword(rom_code_0), 0\n"),
            "the entry is not empty"
        );
        assert!(
            written.contains(&format!("), {LZ2_CAP_CODE}\n")),
            "the first lost its length"
        );
        // And its pages point there.
        assert!(
            written.contains("<(rom_code_0 + "),
            "no page points into the cartridge"
        );
        // And the build says which map, and by how much.
        assert_eq!(code_in_rom_note(&maps[0]), None);
        assert_eq!(
            code_in_rom_note(&maps[1]).unwrap(),
            format!(
                "map {}: its bytecode is {} bytes, 1 over the {LZ2_CAP_CODE} that fit in \
                 WRAM, and runs from the cartridge",
                maps[1].id,
                LZ2_CAP_CODE + 1
            )
        );
        // Past one bank it goes in two blocks, cut where a page starts:
        // the second page, in the second block, points at its start.
        maps[1].evcode = vec![1; ROM_CODE_MAX + 10];
        maps[1].pages = test_pages(2);
        maps[1].pages[1].offset = ROM_CODE_MAX;
        let chunks = rom_code_chunks(&maps[1]).unwrap();
        let cuts: Vec<(usize, usize)> = chunks.iter().map(|(s, b)| (*s, b.len())).collect();
        assert_eq!(cuts, [(0, ROM_CODE_MAX), (ROM_CODE_MAX, 10)]);
        let written = super::maps(&maps).map(|w| w.maps + &w.tables).unwrap();
        assert!(
            written.contains("<(rom_code_1 + 0)"),
            "the second page is not in the second block"
        );
        // But a page longer than a bank cannot be laid out.
        maps[1].pages[1].offset = 5;
        let error = super::maps(&maps).err().unwrap().to_string();
        assert!(error.contains("in a bank"), "{error}");
    }

    #[test]
    fn a_map_whose_grid_does_not_fit_in_wram_keeps_it_in_the_cartridge() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut maps = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps;
        maps.truncate(2);
        // The test game's vast: 330x200, past even one byte a cell.
        let (width, height) = (330usize, 200usize);
        maps[1].size = [width as i64, height as i64];
        maps[1].cells = (0..width * height)
            .flat_map(|i| [(i % 3) as u8, 0])
            .collect();
        assert!(!maps[0].grid_in_rom());
        assert!(maps[1].grid_in_rom());
        assert!(
            maps[1].narrow(),
            "few blocks go one byte a cell in the cartridge too"
        );
        assert_eq!(maps[1].cells_grid().len(), width * height);
        // Nothing of its grid goes to WRAM: what lives behind it starts at
        // `GRID_HIGH`, and its bytecode can follow.
        let raw = raw_blocks(&maps[1]).unwrap();
        assert!(raw["map_cells"].is_empty());
        assert_eq!(map_ram_pointers(&maps[1])[0].1, "GRID_HIGH + $0000");
        assert!(!code_in_rom(&maps[1]));
        let written = super::maps(&maps).unwrap();
        let all = written.maps.clone() + &written.tables;
        // The grid, raw, as one block of more than a bank.
        assert!(
            all.contains(&format!(".block {}\nrom_grid_0:", width * height)),
            "no rom_grid_0"
        );
        // The record's grid byte says narrow and in the cartridge; the
        // first map's, which fits, says what it said.
        assert!(written.tables.contains("$03 ; +"), "no grid byte of 3");
        // And the table `grid_find` looks it up in, with the symbol that
        // assembles `rom_grid.s`.
        assert!(written.tables.contains("rom_grids = 1"));
        assert!(
            written
                .tables
                .contains("rom_grid_table:\n    .word 1\n    .byte <(rom_grid_0), >(rom_grid_0), ^(rom_grid_0)"),
            "{}",
            written.tables
        );
        // A cartridge without one has none of it.
        maps.truncate(1);
        let written = super::maps(&maps).unwrap();
        assert!(!written.tables.contains("rom_grid"));
        assert!(!written.maps.contains("rom_grid"));
    }

    #[test]
    fn the_page_table_goes_behind_the_bytecode_when_it_fits() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut maps = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps;
        maps.truncate(1);
        maps[0].evcode = vec![1; 100];
        maps[0].pages = test_pages(3);
        assert!(pages_in_wram(&maps[0]));
        // The bytes are the cartridge's lines, with the code pointers
        // resolved behind the grid: the second page's code, 4 bytes in.
        let bytes = page_bytes(&maps[0], 0).unwrap();
        assert_eq!(bytes.len(), 3 * PAGE_BYTES);
        let code = GRID_HIGH + code_offset(&maps[0]) + 4;
        assert_eq!(
            bytes[PAGE_BYTES + 8..PAGE_BYTES + 11],
            code.to_le_bytes()[..3]
        );
        // They go to WRAM, and the record points behind the bytecode.
        let raw = raw_blocks(&maps[0]).unwrap();
        assert_eq!(raw["map_pages"], bytes);
        let written = super::maps(&maps).map(|w| w.maps + &w.tables).unwrap();
        assert!(
            !written.contains("pages_0:"),
            "the table is still in the cartridge"
        );
        assert!(
            written.contains(&format!("GRID_HIGH + ${:04X}", code_offset(&maps[0]) + 100)),
            "the record does not point behind the bytecode"
        );
        // One that does not fit in what the grid leaves stays in the
        // cartridge, and so does one whose bytecode stayed there.
        let room = BEHIND_ROOM - code_offset(&maps[0]) - 100;
        maps[0].pages = test_pages((room / PAGE_BYTES) as i64 + 1);
        assert!(!pages_in_wram(&maps[0]));
        assert!(raw_blocks(&maps[0]).unwrap()["map_pages"].is_empty());
        let written = super::maps(&maps).map(|w| w.maps + &w.tables).unwrap();
        assert!(
            written.contains("pages_0:"),
            "it did not stay in the cartridge"
        );
        maps[0].pages = test_pages(3);
        maps[0].evcode = vec![1; LZ2_CAP_CODE + 1];
        assert!(code_in_rom(&maps[0]) && !pages_in_wram(&maps[0]));
    }

    #[test]
    fn nothing_behind_the_grid_reaches_the_top_of_7f() {
        use crate::materials::GRID_TOP_BYTES;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut maps = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps;
        maps.truncate(1);
        maps[0].evcode = vec![1; 100];
        // A table that ends right where `GRID_TOP` starts fits; a page more
        // stays in the cartridge.
        let room = BEHIND_ROOM - code_offset(&maps[0]) - 100;
        assert_eq!(BEHIND_ROOM + GRID_TOP_BYTES, crate::materials::HALF_GRID);
        maps[0].pages = test_pages((room / PAGE_BYTES) as i64);
        assert!(pages_in_wram(&maps[0]));
        maps[0].pages = test_pages((room / PAGE_BYTES) as i64 + 1);
        assert!(!pages_in_wram(&maps[0]));
        // A bytecode that would reach it stays in the cartridge too: the
        // block table's passability grown until the bytecode ends one byte
        // past the room.
        maps[0].pages = test_pages(1);
        let pass = maps[0].block_pass.len();
        maps[0].block_pass = vec![0; pass + room];
        assert!(!code_in_rom(&maps[0]));
        maps[0].block_pass.push(0);
        assert!(code_in_rom(&maps[0]) && !pages_in_wram(&maps[0]));
        maps[0].block_pass.truncate(pass);
        // What does not move out and does not fit is refused, saying why.
        let mut raw = raw_blocks(&maps[0]).unwrap();
        raw.insert("map_ram".into(), vec![0; BEHIND_ROOM + 1]);
        raw.insert("map_code".into(), Vec::new());
        let error = crate::materials::check_map(1, &raw)
            .unwrap_err()
            .to_string();
        assert!(error.contains("GRID_TOP"), "{error}");
    }

    #[test]
    fn a_map_with_more_pages_than_the_console_walks_is_refused() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        map.pages = test_pages(MAX_PAGES as i64);
        check_counts(&map).unwrap();
        map.pages = test_pages(MAX_PAGES as i64 + 1);
        let error = check_counts(&map).unwrap_err().to_string();
        assert!(error.contains("2049 event pages and 2048 fit"), "{error}");
    }

    #[test]
    fn the_pages_come_by_event_with_the_test_pages_first_or_last() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut map = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps
            .remove(0);
        let mut check = |events: &[i64]| {
            map.pages = events
                .iter()
                .map(|&event| Page {
                    event,
                    ..Page::default()
                })
                .collect();
            check_counts(&map).map_err(|e| e.to_string())
        };
        check(&[0, 0, 1, 4]).unwrap();
        check(&[1, 4, 4, 0, 0]).unwrap();
        for apart in [&[1, 4, 1][..], &[0, 1, 0], &[4, 1, 0]] {
            let error = check(apart).unwrap_err();
            assert!(
                error.contains("not in the order of their events"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_cache_goes_where_the_console_reads_it_and_its_rows_carry_their_still_pose() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut maps = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps;
        // Nobody has one: a zero per map.
        let none = written(|out| cache_table(out, &maps));
        assert!(
            none.contains(&format!(
                "cache_maps:\n    .word {}\n",
                vec!["0"; maps.len()].join(", ")
            )),
            "{none}"
        );
        // A map with objects gets a cache of two slots, blocks 5 and 6, and
        // two still poses; every event it draws starts with the second, but
        // the first, which walks.
        let k = maps
            .iter()
            .position(|m| m.sprite.is_some() && !m.npcs.is_empty())
            .unwrap();
        let events: Vec<(usize, Option<usize>, usize)> = maps[k]
            .npcs
            .iter()
            .enumerate()
            .map(|(i, n)| (n.event as usize, (i > 0).then_some(1), 3))
            .collect();
        let walker = maps[k].npcs[0].event;
        maps[k].movable = vec![walker];
        maps[k].sprite.as_mut().unwrap().cache = Some(wally::answer::Cache {
            events,
            stills: vec![("Folk".into(), 0, 7, 2, 3), ("Folk".into(), 0, 4, 0, 3)],
            slots: vec![5, 6],
            turners: Default::default(),
            joined: Default::default(),
        });
        let table = written(|out| cache_table(out, &maps));
        let mut starts = vec!["0"; maps.len()];
        starts[k] = "1";
        assert!(
            table.contains(&format!("cache_maps:\n    .word {}\n", starts.join(", "))),
            "{table}"
        );
        // Its record: how many slots, where the still poses start, and each
        // slot's first tile.
        let stills_at = 1 + 3 + 4;
        assert!(
            table.contains(&format!("    .byte 2\n    .word {stills_at}\n")),
            "{table}"
        );
        assert!(
            table.contains(&format!("    .word {}, {}\n", block_tile(5), block_tile(6))),
            "{table}"
        );
        // Each still pose's place in `npc_poses`.
        assert!(
            table.contains(&format!("    .word {}, {}\n", (2 * 12 + 7) * 3, 4 * 3)),
            "{table}"
        );
        assert!(
            table.contains(&format!(".block {}\ncache_data:", stills_at + 4)),
            "{table}"
        );
        for (line, value, max) in literals(&table) {
            assert!(
                (0..=max).contains(&value),
                "{value} does not fit in: {line}"
            );
        }
        // The rows: the still ones carry their pose in the tile byte, the
        // walking one a zero; all with the cache's palette.
        let rows = npc_table(&maps[k]).unwrap();
        for row in &rows {
            let expected = if row.event == walker { 0 } else { 1 };
            assert_eq!(
                (row.tile, row.palette),
                (expected, 3),
                "event {}",
                row.event
            );
        }
        // A twin of the walker —a still one that animates in its slot—
        // carries the walker's key, 128 plus it, its poses and the bit
        // that walks its column; the walker uploads even hidden.
        let twin = maps[k].npcs[1].event;
        let (charset, index) = (maps[k].npcs[0].charset.clone(), maps[k].npcs[0].index);
        maps[k].npcs[1].charset = charset;
        maps[k].npcs[1].index = index;
        maps[k].animates_with = vec![[twin, walker]];
        let rows = npc_table(&maps[k]).unwrap();
        let row = rows.iter().find(|r| r.event == twin).unwrap();
        assert_eq!(row.tile, 0x80 | walker as u32);
        assert!(row.animates && row.poses.is_some() && !row.leads);
        assert!(rows.iter().find(|r| r.event == walker).unwrap().leads);
    }

    #[test]
    fn the_shared_slots_go_where_the_console_reads_them() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/maps.json");
        let mut maps = crate::request::read::<crate::request::Maps>(&path)
            .unwrap()
            .maps;
        // Nobody shares: a zero per map, and the byte offset 0 points at.
        let none = written(|out| share_table(out, &maps));
        assert!(
            none.contains(&format!(
                "share_maps:\n    .word {}\n",
                vec!["0"; maps.len()].join(", ")
            )),
            "{none}"
        );
        // A map with objects and three events shares two slots, blocks 5 and
        // 6, among its first three events; the third one does not take turns.
        let k = maps
            .iter()
            .position(|m| m.sprite.is_some() && m.events.len() >= 3)
            .unwrap();
        let events = maps[k].events.len();
        maps[k].sprite.as_mut().unwrap().shared = Some(wally::map::SharedObjects {
            events: vec![(0, 0, 1, 2), (1, 1, 0, 3)],
            poses: vec![(2, 7), (0, 4)],
            slots: vec![5, 6],
        });
        let table = written(|out| share_table(out, &maps));
        let mut starts = vec!["0"; maps.len()];
        starts[k] = "1";
        assert!(
            table.contains(&format!("share_maps:\n    .word {}\n", starts.join(", "))),
            "{table}"
        );
        // Its record: the event table after the header and two slots, the
        // pose table after one entry per event of the map.
        let events_at = 1 + 5 + 4;
        let poses_at = events_at + 2 * events;
        assert!(
            table.contains(&format!("    .word {events_at}, {poses_at}\n    .byte 2\n")),
            "{table}"
        );
        // A block's VRAM is its first tile times sixteen words.
        assert!(
            table.contains(&format!(
                "    .word {}, {}\n",
                block_tile(5) * 16,
                block_tile(6) * 16
            )),
            "{table}"
        );
        assert!(table.contains("    .byte $00,1, $01,0, $FF,0"), "{table}");
        // Each pose's place in `npc_poses`: three bytes a pose, twelve a
        // character.
        assert!(
            table.contains(&format!("    .word {}, {}\n", (2 * 12 + 7) * 3, 4 * 3)),
            "{table}"
        );
        assert!(
            table.contains(&format!(".block {}\nshare_data:", poses_at + 4)),
            "{table}"
        );
        for (line, value, max) in literals(&table) {
            assert!(
                (0..=max).contains(&value),
                "{value} does not fit in: {line}"
            );
        }
    }
}
