//! Where the screens land in video memory, against the maps' layouts.
//!
//! The screens are opened over a map and closed back to it, and what
//! brings the map back is reloading its BG1 bank —nothing else—. So
//! everything a screen writes has to fall **inside the BG1 bank of every
//! layout** a map can have, and nothing of one screen can step on another
//! it is shown with. The layouts are the maps' business and come in the
//! request; this checks the screens against them.
//!
//! Addresses and sizes are in video-memory words.

use crate::fail::{Bad, Result};
use crate::layout::*;

/// What the request says of video memory.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Vram {
    /// Where the slot screen's and the menu's tiles start: the base of BG1
    /// and BG2 while they are open.
    pub slot_vram: usize,
    /// Where their tilemap goes.
    pub slot_map: usize,
    /// Each layout's BG1 bank: its name, and the words from and to.
    pub bg1_banks: Vec<(String, usize, usize)>,
}

/// The first 8bpp tile of the item and equipment windows, counted from the
/// slot screen's base: `border` tiles **right before the windows' tilemap**,
/// so the text, which goes from the base up, has everything below them. The
/// text is composed and takes a pair of 4bpp tiles per cell with ink —see
/// `text_layer.s`—; until 2026-10-03 it was a font, and the windows went
/// right after it.
pub fn items_border_first(border: usize) -> usize {
    (ITEM_BORDER_MAP - SLOT_VRAM_WORDS) / 32 - border
}

/// The slot screen's base, which is also the text screens', in words. The
/// request says it, and the cartridge checks it is this.
pub const SLOT_VRAM_WORDS: usize = 0x2000;

/// The pairs of tiles the shop's text has: every one from the base up to
/// the text tilemap, but pair 0, the blank one. It is the runtime's
/// `TL_POOL_WHOLE`; the item and equipment screens have fewer in the bank,
/// with their windows at its end, and [`ITEM_MORE_PAIRS`] past it, and the
/// battle more, from word 0 —`TL_POOL_BATTLE`, which the converter counts
/// on its own—.
pub const TEXT_POOL_PAIRS: usize = (ITEM_BORDER_MAP - SLOT_VRAM_WORDS) / 32 - 1;

/// The pairs the text layer's tables have room for: the runtime's
/// `TL_PAIRS`, pair 0 included.
pub const TEXT_LAYER_PAIRS: usize = 448;
/// Where the item and equipment screens' **other** pairs start: the map's
/// tiles and sprites, which neither screen shows, from here up to the
/// text layer's last pair —`items_pool` in `screen_bank.s`, since
/// 2026-10-18—. So their text has these besides what their windows leave
/// in the bank; until 2026-11-02 the converter counted only the bank's,
/// and warned that ABL's busiest list did not fit when it did.
pub const ITEM_MORE_VRAM: usize = 0x4000;
/// How many those are. The cartridge checks it is what `items_pool` gives:
/// the converter emits it as `ITEM_TEXT_MORE`.
pub const ITEM_MORE_PAIRS: usize = TEXT_LAYER_PAIRS - (ITEM_MORE_VRAM - SLOT_VRAM_WORDS) / 32;

impl Vram {
    fn within(&self, what: &str, first: usize, last: usize) -> Result<()> {
        for (name, base, cap) in &self.bg1_banks {
            if first < *base || last > *cap {
                return Err(Bad::new(format!(
                    "{what} at ${first:04X}..${last:04X}, and the BG1 bank of the layout {name} is \
                     ${base:04X}..${cap:04X}: coming back to the map would not restore it"
                )));
            }
        }
        Ok(())
    }

    /// That the slot screen —and End Game, whose tiles go in the same
    /// place— lands in the BG1 bank of every layout.
    pub fn slots(&self, tiles: usize) -> Result<()> {
        let end_tiles = self.slot_vram + tiles * 16;
        let end_map = self.slot_map + 32 * 32;
        if !(end_tiles <= self.slot_map || end_map <= self.slot_vram) {
            return Err(Bad::new(format!(
                "the {tiles} tiles of the slot screen reach ${end_tiles:04X} and overwrite its \
                 tilemap at ${:04X}",
                self.slot_map
            )));
        }
        self.within("the slot screen's tiles", self.slot_vram, end_tiles)?;
        self.within("the slot screen's tilemap", self.slot_map, end_map)
    }

    /// That the item and equipment windows leave room for the text below
    /// them —`pool` pairs of tiles—, and that it all stays in the BG1 bank of
    /// the layouts.
    pub fn items_border(&self, border: usize, pool: usize) -> Result<()> {
        if self.slot_vram != SLOT_VRAM_WORDS {
            return Err(Bad::new(format!(
                "the slot screen's base is ${:04X} and the text screens count on ${SLOT_VRAM_WORDS:04X}",
                self.slot_vram
            )));
        }
        if items_border_first(border) < pool + 1 {
            return Err(Bad::new(format!(
                "the item and equipment windows take {border} 8bpp tiles, and below them there is \
                 room for {} pairs of tiles of text and the screens need {pool}",
                items_border_first(border).saturating_sub(1)
            )));
        }
        self.within(
            "the item and equipment windows",
            self.slot_vram,
            ITEM_BORDER_MAP + 32 * 32,
        )
    }

    /// That the actor choice's windows fit between their base and their
    /// tilemap, outside what the menu uses, and in the BG1 bank of every
    /// layout.
    pub fn target(&self, tiles: usize) -> Result<()> {
        let end_tiles = TARGET_VRAM + tiles * 32;
        if end_tiles > TARGET_MAP {
            return Err(Bad::new(format!(
                "the actor choice's windows are {tiles} 8bpp tiles and reach ${end_tiles:04X}, \
                 and their tilemap is at ${TARGET_MAP:04X}"
            )));
        }
        if TARGET_VRAM < self.slot_map + 32 * 32 {
            return Err(Bad::new(
                "the actor choice's windows overwrite the menu's tilemap",
            ));
        }
        self.within(
            "the actor choice's windows",
            TARGET_VRAM,
            TARGET_MAP + 32 * 32,
        )
    }

    /// That the shop's windows, from their base, stay in the BG1 bank of
    /// every layout and off the text's tilemap. Their tilemap is the item
    /// screen's, which `items_border` checks.
    pub fn shop(&self, tiles: usize) -> Result<()> {
        if TI_VRAM < self.slot_map + 32 * 32 {
            return Err(Bad::new("the shop's windows overwrite the text tilemap"));
        }
        self.within("the shop's windows", TI_VRAM, TI_VRAM + tiles * 32)
    }

    /// The same for the name screen's, which go in the same place.
    pub fn name_screen(&self, tiles: usize) -> Result<()> {
        self.within("the name screen's windows", NM_VRAM, NM_VRAM + tiles * 32)
    }

    /// That the shop's party, as objects whose base is the windows' —a
    /// multiple of 8192 words, which `OBSEL` asks for— and whose tiles go
    /// right after them, stays in the BG1 bank of every layout and within
    /// the 256 tiles an object names without its high bit. `tiles` are the
    /// windows' 8bpp ones, `objects` the party's 4bpp ones.
    pub fn shop_party(&self, tiles: usize, objects: usize) -> Result<()> {
        if !TI_VRAM.is_multiple_of(0x2000) {
            return Err(Bad::new(
                "the shop's party takes the windows' base as the objects', and it is not a multiple of $2000",
            ));
        }
        let first = 2 * tiles;
        if first + objects > 256 {
            return Err(Bad::new(format!(
                "the shop's party starts at object tile {first} and takes {objects}: past 255"
            )));
        }
        self.within(
            "the shop's party",
            TI_VRAM + first * 16,
            TI_VRAM + (first + objects) * 16,
        )
    }
}
