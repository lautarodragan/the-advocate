//! What the emission gets: what each domain of the conversion answered, as
//! data. Bytes travel as hex.

use crate::fail::{Bad, Result};
use crate::hex;
use crate::snes::Color;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::Path;
// What the objects carry that Wally answered as the emission takes it —a
// slot's owner, a route's graphic, the cache, the shared slots, the battle
// animation's box, a still event drawn into the cells—: one type each, the
// producer's, so a field renamed there does not compile here.
use wally::answer::{Animation, Cache, RouteGraphic, Slot};
use wally::map::SharedObjects;
use wally::posed::Placed;

/// A request file, read into `T`.
pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let whose = path.display();
    let text = std::fs::read_to_string(path).map_err(|e| Bad::new(format!("{whose}: {e}")))?;
    serde_json::from_str(&text).map_err(|e| Bad::new(format!("{whose}: {e}")))
}

/// `maps`: the cartridge's maps, in the order of its table.
#[derive(Serialize, Deserialize)]
pub struct Maps {
    pub maps: Vec<Map>,
}

/// A map, as the conversion left it: what `wally` answered, the
/// pages the event compiler compiled, and what the cartridge decided.
#[derive(Serialize, Deserialize)]
pub struct Map {
    /// Its RM2k number, and its name in the map tree.
    pub id: i64,
    /// The RM2k number the game knows it by, if it is not `id`: a map that
    /// goes twice, by a switch —`by_switch.rs` in rm2k-snes-convert—.
    #[serde(default)]
    pub is: Option<i64>,
    pub name: String,
    /// The background's tilemap, in 8x8 cells: `[width, height]`.
    pub tilemap: [i64; 2],
    /// The map, in RM2k's 16x16 cells.
    pub size: [i64; 2],
    /// Where the hero starts, in cells.
    pub start: [i64; 2],
    /// The VRAM layout it got, by name: see [`crate::vram::LAYOUTS`].
    pub layout: String,
    /// The background: its tiles and its CGRAM words. 8bpp, or 4bpp in a
    /// map whose panorama goes in mode 1: `bpp` says.
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    #[serde(default = "eight")]
    pub bpp: usize,
    #[serde(with = "hex")]
    pub cgram: Vec<u8>,
    /// The upper layer: its 4bpp tiles, its CGRAM words, and the palette it
    /// starts at.
    #[serde(with = "hex")]
    pub above_tiles: Vec<u8>,
    #[serde(with = "hex")]
    pub above_cgram: Vec<u8>,
    pub above_first: i64,
    /// The ChipSet's animation: each family's run, with its drawings.
    pub runs: Vec<Run>,
    /// The map in 16x16 blocks: one block per cell, the table, and each
    /// block's passability and terrain; and the terrain outside the map.
    /// The cells come two bytes each, little-endian; what the cartridge
    /// carries is [`Map::grid`].
    #[serde(with = "hex")]
    pub cells: Vec<u8>,
    #[serde(with = "hex")]
    pub blocks: Vec<u8>,
    #[serde(with = "hex")]
    pub block_pass: Vec<u8>,
    #[serde(with = "hex")]
    pub block_terrain: Vec<u8>,
    /// On a map with shades, each block's four BG3 cells, a word each,
    /// numbered for its layout: what lives in WRAM behind the passability
    /// —see [`crate::materials::map_ram`]—. Empty on any other.
    #[serde(default, with = "hex", skip_serializing_if = "Vec::is_empty")]
    pub block_shade: Vec<u8>,
    /// And the shades' tiles: see [`Shade`]. Missing, none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shade: Option<Shade>,
    pub terrain_outside: i64,
    /// Whether the map loops across and down, `[x, y]`: the converter
    /// decided it from RM2k's `scroll_type`. Missing, it does not.
    #[serde(default)]
    pub wrap: [bool; 2],
    /// The objects, as `wally` answered them.
    pub sprite: Option<Sprite>,
    /// The events that are drawn, and who among them walks and who
    /// animates standing still.
    pub npcs: Vec<Npc>,
    /// The still events drawn into the background, in the order their
    /// rows number them. Missing, none.
    #[serde(default)]
    pub posed: Vec<Placed>,
    /// The groups of still events drawn into the background, each its
    /// leader and its cells: see `group` in Wally and [`crate::posed`].
    /// Missing, none.
    #[serde(default)]
    pub groups: Vec<wally::group::Placed>,
    pub movable: Vec<i64>,
    pub animates_still: Vec<i64>,
    /// The still ones that animate in another one's slot, as `[event,
    /// whose]`: drawn with that slot, which the other keeps up to date.
    /// Missing, none.
    #[serde(default)]
    pub animates_with: Vec<[i64; 2]>,
    /// Every event's starting cell, in the map's order, drawn or not.
    pub events: Vec<[i64; 2]>,
    /// The cells of the events that share another's row, as `[x, y, the
    /// index of that event]`: the converter's twins, in a map with more
    /// events than the RAM holds. Missing, none.
    #[serde(default)]
    pub twins: Vec<[i64; 3]>,
    /// The event pages, and their code and own routes in one block.
    pub pages: Vec<Page>,
    #[serde(with = "hex")]
    pub evcode: Vec<u8>,
    /// The events whose graphic follows the page, those that only appear
    /// and disappear with it, and those that turn toward the hero.
    pub changing: Vec<i64>,
    pub appearing: Vec<i64>,
    pub turning: Vec<i64>,
    /// The `ShowPicture` pictures the map carries in its sprite bank, if
    /// any: see [`MapPictures`].
    #[serde(default)]
    pub pictures: Option<MapPictures>,
    /// The panorama, if the cartridge shows it: see [`Panorama`].
    #[serde(default)]
    pub panorama: Option<Panorama>,
    /// What the map forbids once the tree's "the parent's" are resolved,
    /// as the bits of the ROM's `FAR_ACCESS`: see `map_access_enter` in
    /// runtime/enter_map.s. Missing, nothing.
    #[serde(default)]
    pub access: u8,
    /// Whether the hero's feet in a bush are mixed by their place on the
    /// screen: see runtime/bush_window.s. Missing, no.
    #[serde(default)]
    pub bush_window: bool,
    /// How many BG palettes under the layer above's hold the text's copies
    /// of them, for a message without its background over the layer: 0
    /// none. It is not in the request: [`crate::layer_text::bake_all`]
    /// decides it.
    #[serde(default)]
    pub layer_text: u8,
    /// The positions of the window —a bit each: 1 the top, 2 the middle, 4
    /// the bottom— where a message without its background goes with it on
    /// this map, the panorama being behind its letters: see
    /// `crate::text_over` in Wally. Missing, none.
    #[serde(default)]
    pub boxed: u8,
    /// Whether the map can show a message without its background over what
    /// it draws: only then is its layer above arranged for the text, which
    /// may cost it colours. Missing, yes. See [`crate::layer_text`].
    #[serde(default = "yes")]
    pub bare_messages: bool,
    /// The background palette a message's face takes on it. It is not in
    /// the request: [`crate::face_palette::choose_all`] decides it.
    #[serde(default)]
    pub face_palette: u8,
    /// How many tiles past the bank and how many sprite palettes it keeps for
    /// the common events' pictures the game's project puts first —its
    /// `[graphics] hud`—, before the message's arrow: see `arrow_room` in
    /// record.rs. None where Wally found no room for them, or the project
    /// names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hud: Option<(usize, usize)>,
    /// The ChipSets its pages swap in with `ChangeMapTileset`, each
    /// converted over its grid, in the order the bytecode numbers them from
    /// 1. Missing, none. See [`Variant`].
    #[serde(default)]
    pub variants: Vec<Variant>,
}

/// The map drawn and walked with another ChipSet, over its own grid: the
/// converter numbered the map's blocks by every ChipSet at once, so each
/// variant's block table has the map's size and lands where the map's
/// does. What it does not carry —the events, the sprites, the grid— is the
/// map's. See `variants.rs` in rm2k-snes-convert and `tileset.s` in the
/// runtime.
#[derive(Serialize, Deserialize)]
pub struct Variant {
    pub chipset: i64,
    /// Whether it draws otherwise than the map: one that does not carries
    /// the map's tiles, colours and animation, and the console swaps only
    /// its blocks in.
    pub draws: bool,
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    #[serde(with = "hex")]
    pub cgram: Vec<u8>,
    #[serde(with = "hex")]
    pub above_tiles: Vec<u8>,
    #[serde(with = "hex")]
    pub above_cgram: Vec<u8>,
    pub above_first: i64,
    pub runs: Vec<Run>,
    #[serde(with = "hex")]
    pub blocks: Vec<u8>,
    #[serde(with = "hex")]
    pub block_pass: Vec<u8>,
    #[serde(with = "hex")]
    pub block_terrain: Vec<u8>,
    pub terrain_outside: i64,
}

fn yes() -> bool {
    true
}

fn eight() -> usize {
    8
}

/// A map's shades in BG3 —the translucent decorations above the hero, see
/// `Decoration::shade` in Wally—: their 2-bit tiles, and the tilemap word
/// of a cell with none, which goes past the map's edges. Its layout says
/// where they go: [`crate::vram::LAYOUT_SHADE`]. The runtime streams BG3
/// with the map and blends it: `runtime/shade.s`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shade {
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    pub blank: u16,
}

impl Map {
    /// Whether its ground goes at 4 bits with nothing in BG3: in mode 1,
    /// for being too big for VRAM at 8. See `four_bits` in Wally's `map.rs`.
    pub fn ground_at_four_bits(&self) -> bool {
        self.bpp == 4 && self.panorama.is_none() && self.shade.is_none()
    }

    /// What lives in WRAM behind its grid before the bytecode: the block
    /// table, the passability and the shades' cells. See
    /// [`crate::materials::map_ram`].
    pub fn ram_len(&self) -> usize {
        self.blocks.len() + self.block_pass.len() + self.block_shade.len()
    }

    /// How many bytes each cell of its grid takes in WRAM, or `None` if
    /// the grid does not fit: see [`crate::materials::cell_bytes`].
    pub fn cell_bytes(&self) -> Option<usize> {
        let ram = self.ram_len();
        crate::materials::cell_bytes(
            self.cells.len() / 2,
            self.blocks.len() / crate::materials::BLOCK_BYTES,
            ram,
        )
    }

    /// Whether its grid goes one byte a cell: in WRAM, as
    /// [`Map::cell_bytes`] says; in the cartridge —see
    /// [`Map::grid_in_rom`]—, whenever it has at most 256 blocks, which is
    /// what a byte names.
    pub fn narrow(&self) -> bool {
        match self.cell_bytes() {
            Some(bytes) => bytes == 1,
            None => {
                self.blocks.len() / crate::materials::BLOCK_BYTES <= crate::materials::NARROW_BLOCKS
            }
        }
    }

    /// Whether its grid stays in the cartridge, raw, instead of going to
    /// WRAM: only when it fits there neither way —Vampires Dawn's world,
    /// 300x300—. The runtime then reads it where the packing put it,
    /// across whole banks in a row: see `rom_grid.s`. Every map whose grid
    /// fits emits what it did.
    pub fn grid_in_rom(&self) -> bool {
        self.cell_bytes().is_none()
    }

    /// Its grid as each cell's width has it: [`Map::cells`], or its low
    /// bytes if [`Map::narrow`].
    pub fn cells_grid(&self) -> Vec<u8> {
        if self.narrow() {
            crate::materials::narrow(&self.cells)
        } else {
            self.cells.clone()
        }
    }

    /// Its grid as WRAM holds it: [`Map::cells_grid`], or nothing if it
    /// stays in the cartridge —[`Map::grid_in_rom`]—, whose two streams
    /// are then empty and what lives behind the grid starts at `GRID_HIGH`.
    pub fn grid(&self) -> Vec<u8> {
        if self.grid_in_rom() {
            Vec::new()
        } else {
            self.cells_grid()
        }
    }
}

/// A map's panorama as `wally` converted it: the mode it goes in, the
/// whole picture's size and the stretch the cartridge carries, how it
/// moves —RM2k's loop flags and auto-scroll speeds—, its tiles, a tilemap
/// entry per cell of the stretch with the tile numbers from 0, and in mode
/// 1 the colour of the screen's backdrop. Its palettes are not here: in
/// mode 3 they travel as the upper layer's, in mode 1 inside the
/// background's.
#[derive(Serialize, Deserialize)]
pub struct Panorama {
    pub name: String,
    pub mode: u8,
    pub size: [i64; 2],
    pub stretch: [i64; 2],
    #[serde(rename = "loop")]
    pub looped: [bool; 2],
    pub auto: [i64; 2],
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    pub tilemap: Vec<Vec<u16>>,
    pub backdrop: Option<u16>,
    /// Whether its map raised what it draws above the hero to BG1's
    /// priority 1: a flattened map, see `Way` in Wally.
    #[serde(default)]
    pub above_bg1: bool,
    /// Its colour-memory words and the entry they start at: what travels
    /// as the layer above's in mode 3 and inside the background's in
    /// mode 1. Only read in a map that swaps pictures, whose every record
    /// carries its own.
    #[serde(default)]
    pub first: usize,
    #[serde(default)]
    pub cgram: Vec<u16>,
    /// The other pictures a `ChangePBG` of the map swaps in, in the order
    /// the bytecode numbers them after this one; and whether the map starts
    /// with none, which puts an empty record before this one. See
    /// `Panorama::extras` in Wally.
    #[serde(default)]
    pub images: Vec<PanoramaImage>,
    #[serde(default)]
    pub none_first: bool,
    /// Whether it is no panorama but the map's veil, which the runtime
    /// scrolls with the screen and blends over the map: see `veil.s`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub veil: bool,
    /// Whether that veil has holes, where the map shows as it is: see
    /// `veil.s`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub holed: bool,
    /// Whether the pages that jump to the map swap it on arriving: see
    /// `pano_ask` in `pano.s`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub landed: bool,
    /// The veil in BG3 over a panorama in mode 5 —see
    /// [`crate::vram::LAYOUT_PANORAMA_VEIL`]—, if the map has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub veil_bg3: Option<VeilBg3>,
}

/// A veil in BG3: its 2-bit tiles, and its tilemap with the tile numbers
/// from 0, which land where the layout puts them, and BG3's palettes.
#[derive(Serialize, Deserialize)]
pub struct VeilBg3 {
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    pub tilemap: Vec<Vec<u16>>,
}

/// One of a map's other panoramas: what its record and its data need,
/// which the map's shares —the mode, the loops, the layout— and its own
/// colours.
#[derive(Serialize, Deserialize)]
pub struct PanoramaImage {
    pub name: String,
    pub size: [i64; 2],
    pub stretch: [i64; 2],
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    pub tilemap: Vec<Vec<u16>>,
    pub backdrop: Option<u16>,
    pub first: usize,
    pub cgram: Vec<u16>,
}

/// A map's `ShowPicture` pictures: the first tile of its sprite bank they
/// start at, and each picture, in the order the bytecode numbers them.
#[derive(Serialize, Deserialize)]
pub struct MapPictures {
    pub base: i64,
    pub images: Vec<PictureImage>,
    /// The tiles its bands borrow from the cache's last slots while one
    /// shows, when the sprite bank has no room for them: see [`Lent`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lent: Option<Lent>,
}

/// A map's place titles that the sprite bank has no room for, in the last
/// `slots` slots of its cache while one shows —`lend_take` in the
/// runtime's band.s—: each tile `[tile, 64 colour indices]`, numbered from
/// 0, sixteen to a slot, by rows of the slot's 4x4. Their bands' cells
/// already name the tiles of those slots. See `picture_tables`.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Lent {
    pub slots: usize,
    pub cells: Vec<(usize, Vec<u8>)>,
}

/// One picture: half its size in RM2k's pixels —the console computes its
/// corner from its centre with it—, its objects —each one's place from the
/// picture's corner and its tile word: see `picture_tables`—, the colours
/// of the palette it shares and which palette that is, from the top; and
/// whether it goes behind what its map draws above the hero —see
/// `picture_tables`—.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PictureImage {
    pub half: [i64; 2],
    pub objects: Vec<[i64; 3]>,
    pub palette: Vec<Color>,
    #[serde(default)]
    pub palette_index: i64,
    #[serde(default)]
    pub behind_map: bool,
    /// Whether it goes behind the map, and so only hides the objects it is
    /// in front of: see `PICTURE_MASK`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mask: bool,
    /// For one shown as a band of BG2 —`band.s` in the runtime—, the
    /// screen's first row it takes and how many: its objects are then its
    /// cells, each the screen's column and row and the word BG2 shows
    /// there, and its palette is a background one. See `picture_tables`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band: Option<[i64; 2]>,
    /// Whether its palette is a character's, which some of the pictures'
    /// went into —`lend_pictures` in Wally—: then `palette_index` is that
    /// one counted from the top too, and the console writes none of its
    /// colours when it shows it, which the map's palette already carries.
    /// See [`Sprite::picture_lent`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lent: bool,
    /// Its number in RM2k, 1 to 50: a big picture up of a higher one covers
    /// it, which the console asks when it draws it —`pic_covered` in the
    /// runtime's big_picture.s—. Absent, 0, under every big one.
    #[serde(default)]
    pub number: i64,
    /// For a shadow, each of its rows' first and last drawn column, from its
    /// corner, or `[255, 0]` for a row with nothing: the console draws none
    /// of it, and darkens what is under it with a window of the PPU —see
    /// shadow.s in the runtime—. Its objects and its palette are empty. See
    /// `picture_tables`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Vec<[i64; 2]>>,
    /// Its tiles, if it takes turns with other pictures of its map in the
    /// same ones of the bank: see [`Turn`]. Absent, they are in the bank.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<Turn>,
}

/// The tiles of a picture that is uploaded when it is shown, over what
/// another that is never up with it left there: the first one from the
/// pictures' base, how many, and each that is drawn, `[tile, 64 colour
/// indices]` from the picture's own first. Its objects name them from the
/// pictures' base, as any other's. See `runtime/picture_turns.s`.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Turn {
    pub at: usize,
    pub tiles: usize,
    pub cells: Vec<(usize, Vec<u8>)>,
}

/// `emit`: everything the cartridge carries, from every domain.
#[derive(Serialize, Deserialize)]
pub struct Emit {
    /// The maps, in the order of the cartridge's table: see [`Map`].
    pub maps: Vec<Map>,
    /// The map the cartridge boots in, by its index.
    pub start: i64,
    /// Whether L and R change the hero's speed; whether Select walks the
    /// hero through everything, for debugging. The battle drew the
    /// enemies' HP with `enemy_hp` until 2026-12-20: now the debug
    /// screen's `Enemy HP` turns it on, see `ba_line` in the runtime.
    pub speed_keys: bool,
    pub phasing: bool,
    /// Whether Select starts as RM2k's Shift where a debugging aid lets it
    /// be phasing instead: always, in a cartridge without `phasing`.
    #[serde(default)]
    pub select_is_shift: bool,
    /// Whether the ROM leaves in RAM the line on which each vblank's work
    /// ended —`vblank_probe` in vblank.s—, which only a test cartridge
    /// asks for. Absent, no.
    #[serde(default)]
    pub vblank_probe: bool,
    /// Whether some `Teleport` of the cartridge asks for a facing, RPG Maker
    /// 2003's: then the runtime assembles `OP_TELEPORT_FACING`. Absent,
    /// none.
    #[serde(default)]
    pub teleport_facing: bool,
    /// Whether some `MessageOptions` of the cartridge takes the window's
    /// background away: then every map with a layer above is baked for it
    /// —see [`crate::layer_text`]—. Absent, none.
    #[serde(default)]
    pub transparent_messages: bool,
    /// Whether they are baked for in a cartridge whose boxes type colours
    /// too: the project's `[graphics] layer_under_coloured_text`. Absent,
    /// no.
    #[serde(default)]
    pub layer_under_coloured_text: bool,
    /// And under the letters only where the layer loses no colour to the
    /// text: that key at `"exact"`. Absent, no.
    #[serde(default)]
    pub layer_under_text_exact: bool,
    /// How many window ids the cartridge's `ShowWindow`s name —RPG Maker
    /// 2000 PLUS's—: the slots the runtime keeps, and with none it
    /// assembles nothing of them. Absent, none.
    #[serde(default)]
    pub window_slots: usize,
    /// Whether one of them is a list, with the System's cursor under a
    /// line: the cartridge carries the cursor's pieces only then.
    #[serde(default)]
    pub window_lists: bool,
    /// Whether a System of the cartridge tiles a pattern under them: each
    /// System's sixteen cells go in the cartridge, and the windows' text
    /// leaves them sixteen tiles instead of one.
    #[serde(default)]
    pub window_pattern: bool,
    /// The party the game starts with.
    pub party: Vec<i64>,
    /// Who the cartridge is: its header title and its SRAM signature.
    pub rom: Rom,
    /// What `rm2k-snes-screens`' `stage::convert` answered, as it is: the
    /// message window and its font, the title's menu, the slots and the
    /// pause menu, the text screens with their windows, End Game, the texts
    /// they compose, and the geometry they were drawn with.
    pub screens: rm2k_snes_screens::answer::Answer,
    /// The colour-memory entries the message window takes, as
    /// rm2k-snes-screens' `stage::window` counted them from the System:
    /// each map's background starts after them. See
    /// [`crate::cgram::cgram_reserved`].
    pub window_colors: u32,
    /// The message window of every other System the cartridge switches to,
    /// in its order, as rm2k-snes-screens' `stage::window` answered each
    /// in its `systems`. Empty in a cartridge that does not switch.
    #[serde(default)]
    pub window_systems: Vec<rm2k_snes_screens::answer::OtherSystem>,
    /// The text block of every `ShowMessage`, as the event compiler left it.
    #[serde(with = "hex")]
    pub messages: Vec<u8>,
    /// The pair table its letters are written with: see `Pairs` in the
    /// event compiler's `messages.rs`.
    pub message_pairs: MessagePairs,
    /// The faces the message window shows, in the order `OP_FACE` counts
    /// them: as `rm2k-snes-screens`' `stage::faces` drew each, with a face
    /// the converter could not draw already replaced by what it shows
    /// instead. Absent, none.
    #[serde(default)]
    pub faces: Vec<MessageFace>,
    /// The title's picture and the Game Over's, each one stream.
    pub title: Option<FullScreen>,
    pub game_over: Option<FullScreen>,
    /// And the one that says the MSU-1 is missing, in a cartridge that
    /// needs it: see `msu_required` in the runtime's `msu1.s`.
    #[serde(default)]
    pub msu_missing: Option<FullScreen>,
    /// The battle animations the compiled pages show.
    pub animations: Animations,
    /// The troops some battle of the cartridge asks for, in its order.
    pub troops: Vec<i64>,
    /// The battle's songs and sounds, as the compiler numbered them; None
    /// when no battle asks for a troop.
    pub battle_audio: Option<rm2k_snes_events::answer::BattleAudio>,
    /// The battle scene: the backdrops and the battlers, already as bytes.
    pub scene: Scene,
    /// What `rm2k-snes-battle`'s `stage::tables` answered —the experience's
    /// and the encounters' pieces— and its experience slots.
    pub battle_tables: BattleTables,
    /// The troops' event pages, as the compiler answered them, if any.
    pub troop_pages: Option<rm2k_snes_events::answer::TroopPages>,
    /// The parallel common events that compile: `[switch, number, pure,
    /// code]`, with switch 0 for one that runs always and `pure` for one
    /// that only runs when what it reads changes —see `commons::pure` in the
    /// event compiler and `compar_tick` in the runtime's `common_events.s`—.
    #[serde(default)]
    pub parallel_common: Vec<(i64, i64, bool, String)>,
    /// The maps whose pages open an inn's gold window: those without room
    /// for it are a loss. See `arrow_obj` in record.rs.
    #[serde(default)]
    pub gold_maps: Vec<i64>,
    /// The project's `[battle.terms]`: battle terms by liblcf's name, over
    /// the database's. See `battle_term` in emit.rs.
    #[serde(default)]
    pub battle_terms: std::collections::BTreeMap<String, String>,
    /// The shared common event bodies —the automatic ones and what they
    /// call—, as the compiler answered them, if any.
    #[serde(default)]
    pub commons: Option<Commons>,
    /// What rm2k-snes-battle's `stage::model` answered.
    pub battle_model: rm2k_snes_battle::model::Model,
    /// The compiler's indices: each variable's slot, and each (actor,
    /// skill) pair's bit.
    pub variables: Vec<(i64, i64)>,
    pub skill_pairs: Vec<(i64, i64, i64)>,
    /// Every name a `ChangeHeroName` gives, as (actor, name), in the order
    /// `OP_CHANGE_NAME` counts them from one: see `renames` in the event
    /// compiler's indices and the runtime's `actor_names.s`.
    #[serde(default)]
    pub names: Vec<(i64, String)>,
    /// The actors an `EnterHeroName` lets the player name, in the order
    /// `OP_ENTER_NAME` counts them: the first places of `ACTOR_NAME`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub typed: Vec<i64>,
    /// Every face a `ChangeActorFace` gives, as (actor, FaceSet, index), in
    /// the order `OP_ACTOR_FACE` counts them from one: see `actor_faces` in
    /// the event compiler's indices and the runtime's `actor_faces.s`.
    #[serde(default)]
    pub actor_faces: Vec<(i64, String, i64)>,
    /// The highest switch the game names, which the ROM's table holds:
    /// `SWITCH_BYTES` is this over eight plus one. See `switch_top` in
    /// the event compiler.
    pub switch_top: i64,
    /// The items and actors the cartridge knows.
    pub items: Vec<i64>,
    pub actors: Vec<i64>,
    /// Where the harness writes the case number, if there is more than one.
    pub case_slot: Option<i64>,
    /// The switch the test pages turn on, in a cartridge that carries them:
    /// `TEST_SWITCH` in the converter, or the first above it the game does
    /// not name. It goes in the `.inc` as `TEST_SWITCH`, for the harnesses.
    #[serde(default)]
    pub test_switch: Option<i64>,
    /// The big pictures, each as a background layer: see [`BigLayer`].
    #[serde(default)]
    pub big_pictures: Vec<BigLayer>,
    /// The small pictures of the common events compiled without a map, by
    /// set: see [`CommonSet`]. Missing, none.
    #[serde(default)]
    pub common_pictures: Vec<CommonSet>,
    /// The pieces over the big pictures that have them, in the order
    /// `OP_BIG_PIECE` names them: see [`BigPiece`]. Missing, none.
    #[serde(default)]
    pub big_pieces: Vec<BigPiece>,
}

/// A piece over a big picture, as `rm2k-snes-images`' `pieces` drew it: the
/// big picture it is over; the cells it covers, from the screen's corner;
/// its number's first tile in the layer and its palette, from 1; its 4bpp
/// tiles, a tilemap entry per cell row by row, which names them from there,
/// and its sixteen colours.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BigPiece {
    pub backdrop: usize,
    pub column: usize,
    pub row: usize,
    pub columns: usize,
    pub rows: usize,
    pub first_tile: usize,
    pub palette: usize,
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    pub cells: Vec<u16>,
    pub colors: Vec<Color>,
}

/// A set of the common events' small pictures, as the converter cut it —see
/// `common_pictures` in rm2k-snes-convert—: like a map's pictures, but from
/// tile 0 and palette 0 of its own, since where they go is each map's.
/// Who shows it, the tiles from its first it reserves, its tiles as
/// `[tile, 64 colour indices]`, its palettes and its pictures, in the order
/// of the common table.
#[derive(Serialize, Deserialize, Debug)]
pub struct CommonSet {
    pub name: String,
    pub tiles: usize,
    pub cells: Vec<(usize, Vec<u8>)>,
    pub palettes: usize,
    pub images: Vec<PictureImage>,
    /// Whether they go up **one at a time**: all are shown under one number, so
    /// no two are ever up together, and VRAM holds the one that is. Each has
    /// its own `tiles`, one after another in `cells`, and its own colours in
    /// the one palette.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_at_a_time: bool,
    /// Whether the project's `hud` names one of its events: see [`Map::hud`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hud: bool,
    /// The same pictures in fewer palettes, from the most to the fewest, for
    /// the maps that leave no more: see `common_ways` in `emit.rs`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fewer: Vec<CommonSet>,
}

/// A `ShowPicture` picture too big for the sprites, as `rm2k-snes-images
/// background` drew it: where its canvas starts from the top of the screen,
/// its rows of 32 cells, its 4bpp tiles, a tilemap entry per cell and its
/// palettes, sixteen colours each from the first background palette above
/// the window's.
#[derive(Serialize, Deserialize)]
pub struct BigLayer {
    pub top: i64,
    /// Where it was drawn: its centre on RM2k's screen, and half its size
    /// in RM2k's pixels at its zoom. A `MovePicture` scrolls it from there.
    pub center: [i64; 2],
    pub half: [i64; 2],
    /// Whether the picture goes past the screen's sides: then a wave shows
    /// its edges mirrored, and if not, black, as RM2k shows what is beyond
    /// it.
    #[serde(default)]
    pub wider: bool,
    pub rows: usize,
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    pub tilemap: Vec<u16>,
    pub palettes: Vec<Vec<Color>>,
    /// Its mode 7 texture, for a `MovePicture` that zooms it: see
    /// [`Mode7Texture`].
    #[serde(default)]
    pub mode7: Option<Mode7Texture>,
    /// Whether the map's small pictures stay up over it: its tiles go past
    /// the sprite bank. See `keep_objects` in rm2k-snes-convert.
    #[serde(default)]
    pub keeps_objects: bool,
    /// Whether it was drawn over its map's panorama —`still_over` in
    /// rm2k-snes-convert—: then the small pictures under its number are
    /// drawn over it too, which RM2k shows through its holes, and it does
    /// not slide, the panorama being part of it.
    #[serde(default)]
    pub over_panorama: bool,
    /// Of one the console does not draw, but blacks the screen around the
    /// hole of: for each line of the screen, the first and the last column
    /// of the hole, `[255, 0]` on a line with none. See `hole_lines` in
    /// rm2k-snes-convert and screen_hole.s in the runtime.
    #[serde(default)]
    pub hole: Option<Vec<[u8; 2]>>,
    /// Whether the console does not draw it, but darkens what is under it
    /// by its transparency: one that is black over the whole screen. See
    /// `blacks_over_the_screen` in rm2k-snes-convert and screen_dim.s in the
    /// runtime.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dims: bool,
    /// What it leaves its pieces, if it has them: see [`WithPieces`].
    #[serde(default)]
    pub pieces: Option<WithPieces>,
    /// Of a layer the console feeds row by row as it scrolls, how many
    /// tiles each row brings: then `tiles` are each row's one after
    /// another, and a row's entries of `tilemap` name them from the 32
    /// tiles the row owns. Empty for any other. See `Background::fed` in
    /// rm2k-snes-images and `big_fed_section`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fed: Vec<usize>,
}

/// Of a big picture with pieces over it, how many of the layer's palettes
/// are its own, and how many tiles it and the pieces that can be up with it
/// take.
#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub struct WithPieces {
    pub palettes: usize,
    pub tiles: usize,
}

/// A big picture as a mode 7 texture, as `rm2k-snes-images`'
/// `stage::background` drew it: its tiles, a byte a pixel and the first one
/// blank, a tile per cell of the layer, and the point of the screen a zoom
/// shrinks it towards.
#[derive(Serialize, Deserialize)]
pub struct Mode7Texture {
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    pub map: Vec<u8>,
    pub center: [i64; 2],
}

/// The shared common event bodies: see `commons.rs` in the event compiler.
#[derive(Serialize, Deserialize)]
pub struct Commons {
    /// Each body's common event number and its bytecode, by index.
    pub bodies: Vec<(i64, String)>,
    /// The automatic ones: the switch and the body's index.
    pub autostart: Vec<(i64, i64)>,
    /// The deepest chain of calls, or None if they loop.
    pub depth: Option<i64>,
    /// The automatic ones copied into maps, which do not start from here on
    /// those maps: see [`Copies`]. Missing in a cartridge without copies.
    #[serde(default)]
    pub copies: Copies,
}

/// The automatic common events the converter copies into the maps as pages
/// of their event 0, by number, and the maps that carry the copies, by
/// index: see `common_pages.rs` in rm2k-snes-convert and `switch_of` in the
/// runtime's `common_events.s`.
#[derive(Serialize, Deserialize, Default)]
pub struct Copies {
    pub commons: Vec<i64>,
    pub maps: Vec<i64>,
}

#[derive(Serialize, Deserialize)]
pub struct Rom {
    pub title: String,
    pub sram_signature: String,
    /// Whether the cartridge needs the MSU-1: see [`MsuData`].
    #[serde(default)]
    pub msu: MsuData,
    /// Whether the characters' poses travel in the `.msu`, which only a
    /// cartridge that needs the MSU-1 may ask for: see
    /// [`crate::poses_in_msu`].
    #[serde(default)]
    pub poses_in_msu: bool,
    /// Whether what goes to the `.msu` starts past 16 MB of zeros, for the
    /// tests: `MSU_SPILL_PAST_16_MB` in rm2k-snes-cartridge's banks.rs.
    #[serde(default)]
    pub msu_past_16_mb: bool,
    /// Which build it is: see [`crate::build_id`]. Absent, `unknown`.
    #[serde(default)]
    pub build: crate::build_id::BuildId,
}

/// What the `.msu` may carry that the ROM cannot do without. Which pieces
/// go is decided by `pack_with_msu`, in `rm2k-snes-cartridge`: this only
/// marks the ones that may, and says whether they may.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum MsuData {
    /// Nothing: without MSU-1 the game is the same. What every game is
    /// while its ROM reaches.
    #[default]
    Optional,
    /// What does not fit in the ROM, and the ROM refuses to start without
    /// the MSU-1 and its `.msu`.
    Required,
    /// Everything that may go, even if it fitted: for the tests, so that a
    /// game that fits runs the path.
    Everything,
}

impl MsuData {
    /// As the project file and the request write it.
    pub fn name(self) -> &'static str {
        match self {
            MsuData::Optional => "optional",
            MsuData::Required => "required",
            MsuData::Everything => "everything",
        }
    }
}

/// The text block's pair table: the first byte value that stands for a
/// pair, and two bytes per pair from there up.
#[derive(Serialize, Deserialize)]
pub struct MessagePairs {
    pub first: i64,
    #[serde(with = "hex")]
    pub table: Vec<u8>,
}

/// A face of the message window: its 36 4bpp tiles, row by row, and the
/// fifteen colour words of its palette, entries 1 to 15. See `faces.rs` in
/// `rm2k-snes-screens`, which draws them, and `message_face.s` in the
/// runtime, which reads them.
#[derive(Serialize, Deserialize)]
pub struct MessageFace {
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    pub palette: Vec<u16>,
    /// Whether nothing of it is drawn and it only moves the text aside.
    #[serde(default)]
    pub blank: bool,
    /// Whether a battle may show it, and then it stays in the ROM: see
    /// `message_faces` in `emit.rs`.
    #[serde(default)]
    pub in_battle: bool,
}

/// A picture that fills the screen, as one LZ2 stream with its tiles,
/// tilemap and colours.
#[derive(Serialize, Deserialize)]
pub struct FullScreen {
    pub tiles: i64,
    pub colors: i64,
    pub first_color: i64,
    /// Bits per pixel of its tiles: 8, or 4 for a title that does not fit
    /// at 8, which goes on BG1 in mode 1.
    #[serde(default = "eight_bits")]
    pub bpp: i64,
    #[serde(with = "hex")]
    pub stream: Vec<u8>,
}

/// The cartridge's battle scene, as the converter's `scene.rs` decided it:
/// what a backdrop and a battler look like, where each member stands and in
/// which order the troop is drawn, already as bytes and numbers. See
/// [`crate::scene`], which only writes it.
#[derive(Serialize, Deserialize)]
pub struct Scene {
    /// The numbers the scene was drawn with: see [`SceneGeometry`].
    pub geometry: SceneGeometry,
    /// How many backdrops the game has, which the `.msu` carries all of.
    pub game: usize,
    /// The backdrop of each troop that asks for one: `(troop, its index
    /// among the ROM's, or `PLACE_BACKDROP`)`.
    pub troop_backdrop: Vec<(i64, i64)>,
    /// Each map's backdrop, by the cartridge's index, and each terrain's.
    pub map_backdrop: Vec<i64>,
    pub terrains: Vec<i64>,
    /// Which of the ROM's backdrops stands in for each of the game's.
    pub fallback_of: Vec<i64>,
    /// The backdrops the ROM carries, as their light fallback.
    pub backdrops: Vec<SceneBackdrop>,
    pub battlers: Vec<SceneBattler>,
    /// Each troop the cartridge asks for: `(number, [battler or $FF, x,
    /// y] per member, the members in their drawing order)`.
    pub troops: Vec<(i64, Vec<[i64; 3]>, Vec<i64>)>,
}

/// The constants of the converter's `scene.rs` the `.inc` repeats, by
/// their names there.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub struct SceneGeometry {
    pub width: i64,
    pub height: i64,
    pub tiles: i64,
    pub tiles_x: i64,
    pub tiles_y: i64,
    pub colors: i64,
    pub cgram_base: i64,
    pub vram_tiles: i64,
    pub vram_map: i64,
    pub fallback_colors: i64,
    pub fallback_planes: i64,
    pub fallback_width: i64,
    pub fallback_height: i64,
    pub fallback_scale: i64,
    pub battler_palette: i64,
}

/// A backdrop's light fallback: its 4bpp tiles and its colour words.
#[derive(Serialize, Deserialize)]
pub struct SceneBackdrop {
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    #[serde(with = "hex")]
    pub colors: Vec<u8>,
}

/// A battler: its columns of tiles and its height, its colours from entry
/// 1, and its bytes as the console decompresses them.
#[derive(Serialize, Deserialize)]
pub struct SceneBattler {
    pub columns: i64,
    pub height: i64,
    pub palette: Vec<Color>,
    #[serde(with = "hex")]
    pub bytes: Vec<u8>,
}

/// The battle animations drawn over the map: which version of each goes
/// in a room, and the versions.
#[derive(Serialize, Deserialize)]
pub struct Animations {
    /// The name grid's tiles across, a row of blocks' tiles, and the
    /// console's screen.
    pub grid: i64,
    pub tiles: i64,
    pub screen: [i64; 2],
    /// The rooms the cartridge's maps have: `[rows of blocks, entries of
    /// the palette]`. An animation's room is its place here.
    pub rooms: Vec<[i64; 2]>,
    pub list: Vec<BattleAnimation>,
    pub versions: Vec<AnimationVersion>,
}

/// One battle animation: for each room it was converted for —its place
/// in [`Animations::rooms`], and past all of them the same place for where
/// a command shows it `global`—, which of `versions` is drawn there.
#[derive(Serialize, Deserialize)]
pub struct BattleAnimation {
    pub number: i64,
    pub rooms: Vec<[i64; 2]>,
}

/// An animation as drawn in some rooms: its colours, its frames and the
/// drawings they show.
#[derive(Serialize, Deserialize)]
pub struct AnimationVersion {
    pub palette: Vec<Color>,
    pub frames: Vec<AnimationFrame>,
    pub drawings: Vec<AnimationDrawing>,
    /// Its rows travel as they go up, with nothing to decompress: the
    /// game's choice, `[graphics] uncompressed_battle_animations`.
    #[serde(default)]
    pub uncompressed: bool,
}

/// A frame: which of its version's drawings, if any, and where its corner
/// goes from the target's point —the centre of its cell and its feet— or
/// from the centre of the screen.
#[derive(Serialize, Deserialize)]
pub struct AnimationFrame {
    pub drawing: Option<i64>,
    pub at: [i64; 2],
}

#[derive(Serialize, Deserialize)]
pub struct AnimationDrawing {
    pub rows: Vec<AnimationRow>,
}

/// A row of blocks of a drawing: its objects —x and y from the drawing's
/// corner, the first tile in the row, and 1 for a 32x32 one— and its 64
/// tiles as they end up in VRAM.
#[derive(Serialize, Deserialize)]
pub struct AnimationRow {
    pub objects: Vec<[i64; 4]>,
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
}

/// What `rm2k-snes-battle`'s `stage::tables` answered —the experience's
/// and the encounters' pieces of the `.inc`— and its experience slots: see
/// `ExperienceAnswer` there.
#[derive(Serialize, Deserialize)]
pub struct BattleTables {
    pub experience: String,
    pub encounters: String,
    pub slots: Vec<Option<i64>>,
}

/// A family's run of the ChipSet's animation.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Run {
    /// `water` or `animated`.
    pub family: String,
    /// The tile of the background's bank it starts at, and how many.
    pub base: i64,
    pub tiles: i64,
    /// Each drawing's tiles.
    #[serde(with = "hex::each")]
    pub drawings: Vec<Vec<u8>>,
}

/// The objects of a map.
#[derive(Serialize, Deserialize, Clone)]
pub struct Sprite {
    #[serde(with = "hex")]
    pub tiles: Vec<u8>,
    /// The palettes, fifteen colours at most each.
    pub palettes: Vec<Vec<Color>>,
    /// Where each slot ended up: `[slot, block, palette]`.
    pub place: Vec<(Slot, u32, u32)>,
    /// The leader candidates: `[actor, palette, its entry in the pose
    /// table or null, its colours as CGRAM words]`.
    pub actors: Vec<(i64, i64, Option<usize>, Vec<u32>)>,
    /// The timer's digits, `[first tile, palette]`, if this map carries
    /// them; the palette may be missing.
    pub timer: Option<(i64, Option<i64>)>,
    /// Which entries of its palette the digits take, one bit each, as
    /// `wally` answered it: 0 without a timer.
    #[serde(default)]
    pub timer_mask: i64,
    /// The characters' palette some of the pictures' went into and the
    /// entries their colours took in it, one bit each, as `wally` answered
    /// them: the console writes those entries untinted over the screen's
    /// tint —`pic_lent_raw` in the runtime—. None if no picture lent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture_lent: Option<(i64, i64)>,
    /// The characters that change pose, `[CharSet, index]`, in the order of
    /// the pose table.
    pub animated: Vec<(String, i64)>,
    /// Each one's palette, in the same order. An event that walks carries
    /// one graphic's poses in its row, and a page that brings another one
    /// gives the row this entry and this palette: see `page_table`.
    #[serde(default)]
    pub animated_palettes: Vec<i64>,
    /// Each one's twelve poses, as this map quantized them, and which of
    /// them it can show.
    pub banks: Vec<Bank>,
    /// The graphics command 34 changes to: `[pose table entry or $FF,
    /// palette]`, and a third element for one drawn in the leaders'
    /// palette with colours of its own: those, as CGRAM words.
    pub route_gfx: Vec<RouteGraphic>,
    /// The raindrops, the turn slot's block, the `ShowPicture` picture and
    /// the battle animation's box: `[first tile, palette]`, 0 if none.
    pub rain: (i64, i64),
    /// The sandstorm's grains, `[first tile, palette, first entry]`, all
    /// zero on a map without room for them; missing or null when the
    /// cartridge does not carry them. See `sand_grains` in Wally.
    #[serde(default)]
    pub sand: Option<(i64, i64, i64)>,
    pub turn_block: Option<u32>,
    pub image: (i64, i64),
    pub animation: Option<Animation>,
    /// The slots still events take turns in, if the map needed them: see
    /// `sprites::share` in Wally.
    #[serde(default)]
    pub shared: Option<SharedObjects>,
    /// The cache of slots, if the map needed one: see `sprites::cache` in
    /// Wally.
    #[serde(default)]
    pub cache: Option<Cache>,
    /// Whether the console mixes some of the characters with the colour
    /// math, as `wally` answered it: the map's byte of `mixed_table`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mixed: bool,
    /// The events drawn with a tile, as 8x8 objects, and their looks, as
    /// `wally` answered them: see `tiled` there and [`crate::tiled`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiled: Option<wally::answer::Tiled>,
}

/// A character's twelve poses, `[CharSet, index, the poses in hex, which
/// of them the map can show]`.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Bank(
    pub String,
    pub i64,
    #[serde(with = "hex")] pub Vec<u8>,
    pub Vec<i64>,
);

impl Bank {
    pub fn charset(&self) -> &str {
        &self.0
    }

    pub fn index(&self) -> i64 {
        self.1
    }

    /// Its twelve poses' tiles.
    pub fn poses(&self) -> &[u8] {
        &self.2
    }

    /// Which of the twelve poses the map can show.
    pub fn shows(&self) -> std::collections::BTreeSet<usize> {
        self.3.iter().map(|&p| p as usize).collect()
    }
}

/// An event that is drawn.
#[derive(Serialize, Deserialize)]
pub struct Npc {
    pub event: i64,
    /// Its cell.
    pub x: i64,
    pub y: i64,
    pub charset: String,
    pub index: i64,
    pub pose: i64,
    pub layer: i64,
    pub speed: i64,
    /// Whether the page its row starts with steps in place.
    #[serde(default)]
    pub steps: bool,
    pub visible: bool,
    /// Whether the page it is seen with at load is translucent: its
    /// transparency starts at 3.
    #[serde(default)]
    pub translucent: bool,
    /// The passage bits its tile imposes on its cell, if it is drawn with
    /// one.
    pub tile_pass: Option<i64>,
    /// Drawn into the background and not as an object: its number in
    /// [`Map::posed`] and which of its characters it starts with. See
    /// [`crate::posed`].
    #[serde(default)]
    pub posed: Option<[i64; 2]>,
    /// A mask behind BG1: a decoration painted below the hero and kept as
    /// an event, at object priority 0. See wally's `Decoration::mask`.
    #[serde(default)]
    pub mask: bool,
    /// Drawn with a tile, as 8x8 objects: which of [`Sprite::tiled`]'s
    /// looks it starts with. See [`crate::tiled`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiled: Option<i64>,
}

/// An event page, compiled.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Page {
    pub event: i64,
    pub page: i64,
    pub trigger: i64,
    pub switch_a: i64,
    pub switch_b: i64,
    pub actor: i64,
    pub layer: i64,
    pub item: i64,
    /// Whether it has code to run, and where it starts in the map's block.
    pub has_code: bool,
    pub offset: usize,
    /// Its own route's commands, after its code.
    pub route_offset: usize,
    pub frequency: i64,
    pub speed: i64,
    pub fixed_direction: bool,
    /// `AnimType_fixed_graphic`: its column never changes, not even when a
    /// move route turns it or walks it.
    pub fixed_graphic: bool,
    /// Whether it animates standing —`animation_type` 1 and 3—: with no
    /// route of its own, it steps in place.
    pub steps: bool,
    pub own_route: Option<OwnRoute>,
    /// What it draws, for an event that changes graphic: see [`Draws`].
    /// The emission writes it as the console's OAM wants it
    /// ([`crate::objects::page_oam`]).
    pub draws: Option<Draws>,
    /// The variable condition: slot, comparison and against what.
    pub variable: Option<(i64, i64, i64)>,
    /// Its graphic, `[CharSet, index, pose]`, and whether it turns toward
    /// the hero.
    pub graphic: Option<(String, i64, i64)>,
    pub turns: bool,
    /// A parallel page that runs only when what it reads changes: the
    /// emission marks it in the trigger's bit 7.
    pub pure: bool,
}

/// What a page of an event that changes graphic draws, as the map's
/// conversion placed it.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Draws {
    /// The 32x32 block of the sprite bank its poses start at, and its
    /// palette; no block for an event that only appears, whose own row
    /// already points at its poses.
    pub block: Option<u32>,
    /// In a map with a cache of slots, the still pose instead of the block:
    /// what the row carries in its tile byte. See `sprites::cache` in Wally.
    #[serde(default)]
    pub key: Option<u32>,
    #[serde(default)]
    pub palette: u32,
    /// Drawn into the background: its number among them and which of its
    /// characters, instead of the block. See [`crate::posed`].
    #[serde(default)]
    pub posed: Option<[u32; 2]>,
    /// Drawn with a tile, as 8x8 objects: which look, instead of the
    /// block, with its palette in `palette`. See [`crate::tiled`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiled: Option<u32>,
    /// The pose it shows, and the passage its tile imposes on its cell.
    pub pose: u32,
    pub tile_pass: Option<u32>,
    /// Whether the page is translucent: its transparency starts at 3.
    #[serde(default)]
    pub translucent: bool,
}

/// The route a page walks by itself.
#[derive(Serialize, Deserialize)]
pub struct OwnRoute {
    pub repeats: bool,
    pub skippable: bool,
    pub fixed_direction: bool,
    pub animation_continues: bool,
    /// Whether it turns in place —`AnimType_spin`—, and the column it
    /// shows meanwhile.
    #[serde(default)]
    pub spin: bool,
    #[serde(default)]
    pub pattern: i64,
    /// Whether its slot can be lent, and the route started over in another:
    /// `lends` in rm2k-snes-events. It is what says that it walks by a
    /// movement type too, its one command `ROUTE_BY_TYPE` plus the type: the
    /// console gives that one a slot only while others stay free for forced
    /// routes.
    #[serde(default)]
    pub lends: bool,
    pub frequency: i64,
    pub speed: i64,
    /// How many commands it has.
    pub orders: usize,
    /// Which of its event's routes it is: pages of one event with the same
    /// RM2k codes share it, from 1, and one no other page shares has 0. It
    /// goes at the page's +2; see `families` in rm2k-snes-events.
    #[serde(default)]
    pub family: i64,
}

fn eight_bits() -> i64 {
    8
}
