//! How the 64 KB of VRAM are laid out: the tilemap window, the six layouts
//! a map can get, the save slots screen, and the checks that every layout
//! respects the hardware and what the console assumes of it.
//!
//! The input is how many tiles each layer spends; the output, which layout
//! the map gets. The console chooses nothing: the layout travels in the
//! `.inc`. It is the converter's contract with the runtime, and the maps,
//! the screens and the emission read it from here, as a library. Until
//! 2026-11-25 `rm2k-snes-mapdata vram` published it too.

use crate::fail::{Bad, Result};
use crate::snes::BYTES_PER_TILE;

// --- the tilemap window ------------------------------------------------------
// The PPU's tilemap does not go beyond 64x64 cells, and VRAM has to be shared
// with the tiles, so the window left for it is 64x32: 512x256 pixels against
// the 256x224 of the screen. A game's maps can be far bigger, so the whole
// map is never in VRAM: the console keeps redrawing the column and the row
// that come in while the camera moves, from a table of 16x16 blocks.
pub const WINDOW_W: u32 = 64;
pub const WINDOW_H: u32 = 32;
/// Two 32x32 screens side by side, which is 64x32.
pub const MAP_LAYOUT: u32 = 1;

/// Where a piece of a layout starts, in words, and how many tiles it holds
/// —one for the tilemaps, which hold a single map—.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub base: u32,
    pub count: u32,
}

const fn piece(base: u32, count: u32) -> Piece {
    Piece { base, count }
}

/// A VRAM layout, by its pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// What the `.inc` and the runtime's comments call it.
    pub name: &'static str,
    /// The sprites' 4bpp tiles: the OBJ base.
    pub sprites: Piece,
    /// The background's 8bpp tiles: the BG1 base.
    pub tiles: Piece,
    /// The background's tilemap.
    pub map: Piece,
    /// The upper layer's 4bpp tiles: the BG2 base.
    pub above: Piece,
    /// The message window's tiles, behind the upper layer's in BG2.
    pub window: Piece,
    /// The message window's own 32x32 tilemap.
    pub window_map: Piece,
    /// Where a panorama goes, in the layouts made for one: see
    /// [`LAYOUT_PANORAMA_MODE3`] and [`LAYOUT_PANORAMA_MODE1`]. `None` in
    /// the others, which are the only ones [`vram_layout`] gives.
    pub panorama: Option<PanoramaPieces>,
    /// Where a veil goes in BG3, in the one layout that has one: see
    /// [`LAYOUT_PANORAMA_VEIL`].
    pub veil: Option<VeilPieces>,
    /// Where a map's shades go in BG3, in the layouts for a map with them:
    /// see [`LAYOUT_SHADE`].
    pub shade: Option<ShadePieces>,
}

/// Where a layout puts a map's shades —the translucent decorations above
/// the hero, `Decoration::shade` in Wally— in BG3, at 2 bits: their tiles
/// right after BG1's, numbered from BG3's base, and BG3's 64x32 tilemap,
/// which the runtime streams with the map's: see `runtime/shade.s`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadePieces {
    /// The tiles, in 2-bit tiles of eight words.
    pub tiles: Piece,
    /// BG3's base, which BG34NBA gives in steps of $1000 words.
    pub base: u32,
    /// BG3's tilemap: at a multiple of the window's 2048 words, as the
    /// map's, so that a strip's slot in it is the map's by a mask.
    pub map: u32,
}

impl ShadePieces {
    /// The BG3 number of the shades' tile `k`.
    pub fn number(&self, k: u32) -> u32 {
        (self.tiles.base - self.base) / 8 + k
    }
}

/// Where a layout puts a veil in BG3, at 2 bits: in the region it shares
/// with BG1's tiles, right after the map's, and its 64x32 tilemap, which
/// holds it whole.
///
/// The boundary is each map's: the map's 4-bit tiles go first, from BG1's
/// base, and the veil's 2-bit ones right after them, so a map that spends
/// little leaves the veil more and the other way round. The converter
/// numbers the veil's tiles from the map's end and writes where they start
/// in the veil's record —`veil3_table`, see `panorama.rs`—, which
/// `veil3_load` in the runtime reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VeilPieces {
    /// The region, counted in 2-bit tiles: the layout's BG1 tiles piece,
    /// the same words.
    pub shared: Piece,
    /// BG3's base, in steps of 4096 words.
    pub base: u32,
    pub map: u32,
}

impl VeilPieces {
    /// The 2-bit tiles a map that spends `units` 64-byte units of BG1
    /// tiles takes of the region: four each.
    pub const fn map_tiles(units: u32) -> u32 {
        units * BYTES_PER_TILE as u32 / 16
    }

    /// Where the veil's tiles start in VRAM, in words, after a map of
    /// `units`.
    pub fn start(&self, units: u32) -> u32 {
        self.shared.base + Self::map_tiles(units) * 8
    }

    /// How many 2-bit tiles a map of `units` leaves the veil.
    pub fn room(&self, units: u32) -> u32 {
        self.shared.count.saturating_sub(Self::map_tiles(units))
    }

    /// The tilemap's tile number for the veil's `k`-th tile, after a map
    /// of `units`.
    pub fn number(&self, units: u32, k: u32) -> u32 {
        (self.start(units) - self.base) / 8 + k
    }
}

/// What [`PanoramaPieces::count`] says of a painted map: no limit.
pub const PAINTED_ANY: u32 = 0xFFFF;

/// Where a layout puts a panorama.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanoramaPieces {
    /// The mode the map goes in: 3, the panorama in BG2 at 4 bits, or 1,
    /// in BG3 at 2 bits; 4, a painted map; and 5, the panorama in BG2 at 4
    /// bits as in mode 3, with the map in BG1 at 4 and a veil in BG3, which
    /// is mode 1 —see [`LAYOUT_PANORAMA_VEIL`]—.
    pub mode: u8,
    /// Its tiles: up to two stretches, numbered one after the other from
    /// the layer's base. The second has no tiles if there is one.
    pub tiles: [Piece; 2],
    /// Its 64x32 tilemap, which the console fills as a ring while it
    /// scrolls.
    pub map: u32,
}

impl PanoramaPieces {
    /// How many tiles it holds. A painted map's are any number: the
    /// cartridge carries them all and VRAM only the ones on screen.
    pub fn count(&self) -> u32 {
        if self.mode == 4 {
            return PAINTED_ANY;
        }
        self.tiles[0].count + self.tiles[1].count
    }

    /// Words a tile takes at its depth.
    pub fn tile_words(&self) -> u32 {
        if self.in_bg2() {
            16
        } else {
            8
        }
    }

    /// BG3's base for a panorama in mode 1: the hardware's step of $1000
    /// words at or before its tiles, which are numbered from there. Only
    /// [`LAYOUT_PANORAMA_MODE1_ABOVE`]'s do not start on one.
    pub fn bg3_base(&self) -> u32 {
        self.tiles[0].base / 0x1000 * 0x1000
    }

    /// Whether it goes in BG2, numbered from the layer above's base: mode
    /// 3, and 5.
    pub fn in_bg2(&self) -> bool {
        self.mode == 3 || self.mode == 5
    }

    /// The tilemap's tile number for its `k`-th tile: the second stretch
    /// is numbered from where it lands, counted from the layer's base.
    pub fn number(&self, k: u32, base: u32) -> u32 {
        if k < self.tiles[0].count {
            (self.tiles[0].base - base) / self.tile_words() + k
        } else {
            (self.tiles[1].base - base) / self.tile_words() + k - self.tiles[0].count
        }
    }
}

// --- the layouts -------------------------------------------------------------
// The 64 KB cannot be split any way one likes: the base of the sprite tiles
// goes in steps of 16 KB, that of each background in steps of 8 KB and that
// of each tilemap in steps of 2 KB.
//
// Every map carries the message window, which needs 8 KB of its own tiles
// —the text is 240 tiles and there is no way to lower that, because a 6 px
// glyph does not align to 8-pixel cells and it is composed pixel by pixel—
// plus 2 KB of its own tilemap. What makes the tiles possible is that the
// upper layer and the window end up adjacent: BG2 has a single base and its
// tile indices are 10 bits, so the window is the upper layer's next bank.
//
// The upper layer gets 128 tiles in five of the six: measured over the maps
// of A Blurred Line, the median use is one tile.
//
// **New ones are added at the end**, never in the middle: `vram_layout`
// returns the first one that fits, so a new layout does not change any
// map's. The numbers each one was made for were measured against A Blurred
// Line; the reasons are in the runtime's comments and in the git log of
// the converter's Python `vram.py`, where they lived until 2026-10-01.

/// The usual one.
///
/// ```text
///   sprites     $0000  14 KB  448 4bpp tiles      OBJ base at 0
///   window_map  $1C00   2 KB  the window's 32x32 tilemap
///   tiles       $2000  28 KB  448 8bpp tiles
///   map         $5800   4 KB
///   above       $6000   4 KB  128 tiles           <- the BG2 base
///   window      $6800   8 KB  256 tiles           <- indices 128..383
///   (the upper tilemap at $7800)
/// ```
pub const LAYOUT_WINDOW: Layout = Layout {
    name: "WINDOW",
    sprites: piece(0x0000, 448),
    window_map: piece(0x1C00, 1),
    tiles: piece(0x2000, 448),
    map: piece(0x5800, 1),
    above: piece(0x6000, 128),
    window: piece(0x6800, 256),
    panorama: None,
    veil: None,
    shade: None,
};

/// Sprite tiles traded for background tiles, for the maps that spend more
/// background: 480 instead of 448, with 256 sprite tiles.
pub const LAYOUT_WINDOW_BG: Layout = Layout {
    name: "WINDOW_BG",
    sprites: piece(0x0000, 256),
    tiles: piece(0x1000, 480),
    window_map: piece(0x4C00, 1),
    map: piece(0x5800, 1),
    above: piece(0x6000, 128),
    window: piece(0x6800, 256),
    panorama: None,
    veil: None,
    shade: None,
};

/// The opposite: background tiles traded for sprite tiles. 512 is the
/// hardware's cap and not a choice: the OAM name field is nine bits, and
/// with `OBSEL`'s name select at zero both tables end up adjacent. The 2 KB
/// free at $5400 are the price of the alignment.
pub const LAYOUT_WINDOW_SPRITE: Layout = Layout {
    name: "WINDOW_SPRITE",
    sprites: piece(0x0000, 512),
    tiles: piece(0x2000, 384),
    window_map: piece(0x5000, 1),
    map: piece(0x5800, 1),
    above: piece(0x6000, 128),
    window: piece(0x6800, 256),
    panorama: None,
    veil: None,
    shade: None,
};

/// **Moves the background's tilemap** from $5800 to $1800, the 2 KB left
/// between the sprites and the background, with the usual BG2 base. It is
/// not the only one with the tilemap elsewhere: [`LAYOUT_WINDOW_ABOVE`]
/// has it at $1800 too, and the panorama layouts and [`LAYOUT_PAINTED`]
/// have it at their own places; the other four of the first six keep it at
/// $5800. The tilemap moving is paid for by `build_column` and `build_row`,
/// which add `FAR_VRAM_MAP`, and by `push_strips`, which masks eleven bits
/// to step to the upper layer: that is why both tilemap bases are multiples
/// of 2048 words, and the map's cannot be zero —`col_addr` at zero means
/// "no column"—.
pub const LAYOUT_WINDOW_BOTH: Layout = Layout {
    name: "WINDOW_BOTH",
    sprites: piece(0x0000, 384),
    map: piece(0x1800, 1),
    tiles: piece(0x2000, 480),
    window_map: piece(0x5C00, 1),
    above: piece(0x6000, 128),
    window: piece(0x6800, 256),
    panorama: None,
    veil: None,
    shade: None,
};

/// The ceiling of the background with 256 sprite tiles: 544. That is
/// 34 KB, more than the LZ2 buffer, which is why a background goes in two
/// streams.
pub const LAYOUT_WINDOW_BG_CEILING: Layout = Layout {
    name: "WINDOW_BG_CEILING",
    sprites: piece(0x0000, 256),
    tiles: piece(0x1000, 544),
    window_map: piece(0x5400, 1),
    map: piece(0x5800, 1),
    above: piece(0x6000, 128),
    window: piece(0x6800, 256),
    panorama: None,
    veil: None,
    shade: None,
};

/// The only one that **moves the BG2 base**, to give the upper layer 256
/// tiles. The window starts then at index 256 and not 128, and its cells
/// carry that index baked in: that is why there are two layouts of the
/// window's cells —see [`WINDOW_BASES`]—.
pub const LAYOUT_WINDOW_ABOVE: Layout = Layout {
    name: "WINDOW_ABOVE",
    sprites: piece(0x0000, 384),
    map: piece(0x1800, 1),
    tiles: piece(0x2000, 384),
    above: piece(0x5000, 256),
    window: piece(0x6000, 256),
    window_map: piece(0x7000, 1),
    panorama: None,
    veil: None,
    shade: None,
};

/// A map that shows its panorama in mode 3: BG2 is the panorama, at 4
/// bits, and the map draws nothing above the hero. The panorama takes
/// what BG2 reaches around the window, which the window has to keep
/// —at BG2 index 256, from $5000 up, where a big picture does not step on
/// it—, and its tilemap is the upper layer's, at $7800, which the map
/// does not use: the console does not upload the upper layer's strips
/// there.
///
/// ```text
///   sprites     $0000  12 KB  384 4bpp tiles      OBJ base at 0
///   map         $1800   4 KB  the background's tilemap
///   tiles       $2000  16 KB  256 8bpp tiles
///   panorama    $4000   8 KB  256 4bpp tiles      <- the BG2 base
///   window      $5000   8 KB  256 tiles           <- indices 256..511
///   window_map  $6000   2 KB
///   panorama    $6400  10 KB  320 4bpp tiles      <- indices 576..895
///   (its tilemap at $7800)
/// ```
pub const LAYOUT_PANORAMA_MODE3: Layout = Layout {
    name: "WINDOW_PANORAMA",
    sprites: piece(0x0000, 384),
    map: piece(0x1800, 1),
    tiles: piece(0x2000, 256),
    // The upper layer is one blank tile: what `load_above` uploads before
    // the panorama.
    above: piece(0x4000, 1),
    window: piece(0x5000, 256),
    window_map: piece(0x6000, 1),
    panorama: Some(PanoramaPieces {
        mode: 3,
        tiles: [piece(0x4000, 256), piece(0x6400, 320)],
        map: VRAM_ABOVE_MAP,
    }),
    veil: None,
    shade: None,
};

/// A map that shows its panorama and draws something above the hero:
/// mode 1. BG1 is the map at 4 bits —its count here is in 64-byte units, like
/// the 8-bit ones', so 256 are 512 tiles—, BG2 the upper layer and the
/// window as in [`LAYOUT_WINDOW`], and BG3 the panorama at 2 bits.
///
/// ```text
///   sprites     $0000   8 KB  256 4bpp tiles      OBJ base at 0
///   map         $1000   4 KB
///   window_map  $1800   2 KB
///   tiles       $2000  16 KB  512 4bpp tiles
///   panorama    $4000  12 KB  768 2bpp tiles      <- the BG3 base
///   (its tilemap at $5800)
///   above       $6000   4 KB  128 tiles           <- the BG2 base
///   window      $6800   8 KB  256 tiles
///   (the upper tilemap at $7800)
/// ```
pub const LAYOUT_PANORAMA_MODE1: Layout = Layout {
    name: "WINDOW_PANORAMA_M1",
    sprites: piece(0x0000, 256),
    map: piece(0x1000, 1),
    window_map: piece(0x1800, 1),
    tiles: piece(0x2000, 256),
    above: piece(0x6000, 128),
    window: piece(0x6800, 256),
    panorama: Some(PanoramaPieces {
        mode: 1,
        tiles: [piece(0x4000, 768), piece(0x5800, 0)],
        map: 0x5800,
    }),
    veil: None,
    shade: None,
};

/// [`LAYOUT_PANORAMA_MODE3`] with panorama tiles traded for background
/// tiles, for the bigger maps: 384 of each 8-bit, and 320 of panorama. The
/// window keeps BG2's 256 to 511, so the window's tilemap goes after it.
///
/// ```text
///   sprites     $0000  12 KB  384 4bpp tiles      OBJ base at 0
///   map         $1800   4 KB  the background's tilemap
///   tiles       $2000  24 KB  384 8bpp tiles
///   panorama    $5000   8 KB  256 4bpp tiles      <- the BG2 base
///   window      $6000   8 KB  256 tiles           <- indices 256..511
///   window_map  $7000   2 KB
///   panorama    $7400   2 KB   64 4bpp tiles      <- indices 576..639
///   (its tilemap at $7800)
/// ```
pub const LAYOUT_PANORAMA_MODE3_BG: Layout = Layout {
    name: "WINDOW_PANORAMA_BG",
    sprites: piece(0x0000, 384),
    map: piece(0x1800, 1),
    tiles: piece(0x2000, 384),
    above: piece(0x5000, 1),
    window: piece(0x6000, 256),
    window_map: piece(0x7000, 1),
    panorama: Some(PanoramaPieces {
        mode: 3,
        tiles: [piece(0x5000, 256), piece(0x7400, 64)],
        map: VRAM_ABOVE_MAP,
    }),
    veil: None,
    shade: None,
};

/// The same with sprite tiles traded for panorama tiles: 256 sprites and
/// 384 of panorama, for a big map whose panorama does not hold in 320.
///
/// ```text
///   sprites     $0000   8 KB  256 4bpp tiles      OBJ base at 0
///   map         $1000   4 KB  the background's tilemap
///   window_map  $1800   2 KB
///   tiles       $2000  24 KB  384 8bpp tiles
///   panorama    $5000   8 KB  256 4bpp tiles      <- the BG2 base
///   window      $6000   8 KB  256 tiles           <- indices 256..511
///   panorama    $7000   4 KB  128 4bpp tiles      <- indices 512..639
///   (its tilemap at $7800)
/// ```
pub const LAYOUT_PANORAMA_MODE3_BG_SPRITE: Layout = Layout {
    name: "WINDOW_PANORAMA_BG_SPRITE",
    sprites: piece(0x0000, 256),
    map: piece(0x1000, 1),
    window_map: piece(0x1800, 1),
    tiles: piece(0x2000, 384),
    above: piece(0x5000, 1),
    window: piece(0x6000, 256),
    panorama: Some(PanoramaPieces {
        mode: 3,
        tiles: [piece(0x5000, 256), piece(0x7000, 128)],
        map: VRAM_ABOVE_MAP,
    }),
    veil: None,
    shade: None,
};

/// The ceiling of the background with a panorama in mode 3: 448 8-bit
/// tiles, which go past BG2's base. BG2's first 128 tiles are the
/// background's, and nothing in BG2 names them: the window is at 128, as in
/// [`LAYOUT_WINDOW`], and the panorama after it. That is why `load_above`
/// uploads nothing to BG2's base in a map whose panorama goes in mode 3.
///
/// ```text
///   sprites     $0000   8 KB  256 4bpp tiles      OBJ base at 0
///   map         $1000   4 KB  the background's tilemap
///   window_map  $1800   2 KB
///   tiles       $2000  28 KB  448 8bpp tiles      (BG2's base at $5000)
///   window      $5800   8 KB  256 tiles           <- indices 128..383
///   panorama    $6800   8 KB  256 4bpp tiles      <- indices 384..639
///   (its tilemap at $7800)
/// ```
pub const LAYOUT_PANORAMA_MODE3_BG_CEILING: Layout = Layout {
    name: "WINDOW_PANORAMA_BG_CEILING",
    sprites: piece(0x0000, 256),
    map: piece(0x1000, 1),
    window_map: piece(0x1800, 1),
    tiles: piece(0x2000, 448),
    above: piece(0x5000, 1),
    window: piece(0x5800, 256),
    panorama: Some(PanoramaPieces {
        mode: 3,
        tiles: [piece(0x6800, 256), piece(0x7800, 0)],
        map: VRAM_ABOVE_MAP,
    }),
    veil: None,
    shade: None,
};

/// The slots a painted map keeps in VRAM: one per cell the screen can show
/// at once, and a row more. The screen is 256x224, so with the scroll
/// halfway through a cell it shows 33 columns and 29 rows; cell (x, y) goes
/// in slot `(y mod 30) + 30 * (x mod 33)`, so that no two cells on screen
/// share one and a column is one run. The row more is the one the console
/// uploads ahead, a few tiles a frame, because a row is 33 DMAs. See
/// `runtime/painted.s`.
pub const PAINTED_COLUMNS: u32 = 33;
pub const PAINTED_ROWS: u32 = 30;
pub const PAINTED_SLOTS: u32 = PAINTED_COLUMNS * PAINTED_ROWS;
/// The blank tile right after them, which the tilemap names where there is
/// no map: past its edges, or a map smaller than the screen.
pub const PAINTED_BLANK: u32 = PAINTED_SLOTS;

/// A painted map —see `Way::Painted` in Wally—: mode 1, and BG1 is the
/// whole map as a painting, its slots uploaded as they come into view. Its
/// "tiles" are the slots, counted in 64-byte units like the 8-bit ones', and
/// its tilemap is the map's moving window; BG2 is the layer above and the
/// window as in [`LAYOUT_WINDOW`].
///
/// ```text
///   sprites     $0000   8 KB  256 4bpp tiles      OBJ base at 0
///   tiles       $1000  32 KB  990 4bpp slots and the blank one   <- BG1
///   map         $5000   4 KB  the painting's 64x32 tilemap
///   window_map  $5800   2 KB
///   (free)      $5C00   2 KB
///   above       $6000   4 KB  128 tiles           <- the BG2 base
///   window      $6800   8 KB  256 tiles
///   (the upper tilemap at $7800)
/// ```
pub const LAYOUT_PAINTED: Layout = Layout {
    name: "WINDOW_PAINTED",
    sprites: piece(0x0000, 256),
    // Up to the tilemap, past the blank one: the screens that open over the
    // map write BG1 up to $4C00 —the actor choice— and count on the load to
    // put it back, which `paint_load` does.
    tiles: piece(0x1000, 512),
    map: piece(0x5000, 1),
    window_map: piece(0x5800, 1),
    above: piece(0x6000, 128),
    window: piece(0x6800, 256),
    panorama: Some(PanoramaPieces {
        mode: 4,
        tiles: [piece(0x1000, PAINTED_SLOTS), piece(0x1000, 0)],
        map: 0x5000,
    }),
    veil: None,
    shade: None,
};

/// A map that shows its panorama with a veil over it —a translucent
/// picture over the whole screen, see `veil.s` in the runtime—: mode 1, with
/// the panorama in BG2 at 4 bits as in mode 3, the map flattened in BG1 at
/// 4 bits, and the veil in BG3 at 2, whole. Its BG1 tiles are counted in
/// 64-byte units like the 8-bit ones'.
///
/// BG1's tiles and the veil's share 16 KB, $2000 to $3FFF, with no fixed
/// boundary between them: the map's go first and the veil's right after
/// them —see [`VeilPieces`]—. BG1 and BG3 both have their base at $2000, so
/// the region is the 1024 2-bit tiles BG3's ten bits reach, and 256 units
/// of the map's at most. Not a word is left over. The bank the screens over the map overwrite,
/// $2000 to $4FFF, is BG1's tiles, the veil's and the panorama's first
/// stretch, which `load_above` uploads again on every return; the window,
/// at BG2 index 256 as in [`LAYOUT_PANORAMA_MODE3`], and the four tilemaps
/// are outside it.
///
/// ```text
///   sprites     $0000   8 KB  256 4bpp tiles      OBJ base at 0
///   map         $1000   4 KB  BG1's tilemap
///   veil map    $1800   4 KB  BG3's 64x32 tilemap: the veil, whole
///   tiles       $2000  16 KB  the map's 4bpp tiles <- the BG1 base
///     and veil                and right after them <- BG3's base $2000:
///                             the veil's 2bpp ones    numbers from the
///                                                     map's end to 1023
///   panorama    $4000   8 KB  256 4bpp tiles      <- the BG2 base
///   window      $5000   8 KB  256 tiles           <- indices 256..511
///   panorama    $6000  10 KB  320 4bpp tiles      <- indices 512..831
///   window_map  $7400   2 KB
///   (its tilemap at $7800)
/// ```
pub const LAYOUT_PANORAMA_VEIL: Layout = Layout {
    name: "WINDOW_PANORAMA_VEIL",
    sprites: piece(0x0000, 256),
    map: piece(0x1000, 1),
    tiles: piece(0x2000, 256),
    above: piece(0x4000, 1),
    window: piece(0x5000, 256),
    window_map: piece(0x7400, 1),
    panorama: Some(PanoramaPieces {
        mode: 5,
        tiles: [piece(0x4000, 256), piece(0x6000, 320)],
        map: VRAM_ABOVE_MAP,
    }),
    veil: Some(VeilPieces {
        shared: piece(0x2000, 1024),
        base: 0x2000,
        map: 0x1800,
    }),
    shade: None,
};

/// A veil's map in mode 1, when its project asks for it —the ground at 4
/// bits in BG1, the layer above at 4 bits in BG2, the veil a panorama at 2
/// bits in BG3: `UnderTheVeil::Mode1` in Wally—: [`LAYOUT_PANORAMA_MODE1`]
/// with BG2's base moved as in [`LAYOUT_WINDOW_ABOVE`], for the 256 upper
/// tiles Schauerwald's trees take, and room for a whole veil in BG3, at the
/// ground's cost. Only such a map gets it, and it gets no other: see
/// [`panorama_layouts`].
///
/// ```text
///   sprites     $0000   8 KB  256 4bpp tiles      OBJ base at 0
///   map         $1000   4 KB
///   panorama    $1800   4 KB  its tilemap
///   tiles       $2000   8 KB  256 4bpp tiles
///   panorama    $3000  16 KB  1024 2bpp tiles     <- the BG3 base
///   above       $5000   8 KB  256 tiles           <- the BG2 base
///   window      $6000   8 KB  256 tiles           <- indices 256..511
///   window_map  $7000   2 KB
///   (the upper tilemap at $7800)
/// ```
pub const LAYOUT_PANORAMA_MODE1_VEIL: Layout = Layout {
    name: "WINDOW_PANORAMA_M1_VEIL",
    sprites: piece(0x0000, 256),
    map: piece(0x1000, 1),
    window_map: piece(0x7000, 1),
    tiles: piece(0x2000, 128),
    above: piece(0x5000, 256),
    window: piece(0x6000, 256),
    panorama: Some(PanoramaPieces {
        mode: 1,
        tiles: [piece(0x3000, 1024), piece(0x5000, 0)],
        map: 0x1800,
    }),
    veil: None,
    shade: None,
};

/// A map with shades, in mode 1: the ground at 4 bits in BG1, the layer
/// above at 4 bits in BG2 as in mode 3, and the shades at 2 bits in BG3,
/// which the colour math blends over the map —see `runtime/shade.s` and
/// `layers::shaded` in Wally—. BG2's base as in [`LAYOUT_PANORAMA_MODE1_VEIL`],
/// for 256 upper tiles; the ground's 4-bit tiles to where the shades' start.
/// Only such a map gets it, the first of the two it fits: see
/// [`shade_layout`].
///
/// ```text
///   sprites     $0000   8 KB  256 4bpp tiles      OBJ base at 0
///   map         $1000   4 KB
///   shade map   $1800   4 KB  BG3's tilemap
///   tiles       $2000  22 KB  704 4bpp tiles
///   shade       $4C00   2 KB  128 2bpp tiles      <- BG3 base $4000, 384..511
///   above       $5000   8 KB  256 tiles           <- the BG2 base
///   window      $6000   8 KB  256 tiles           <- indices 256..511
///   window_map  $7000   2 KB
///   (the upper tilemap at $7800)
/// ```
pub const LAYOUT_SHADE: Layout = Layout {
    name: "WINDOW_SHADE",
    sprites: piece(0x0000, 256),
    map: piece(0x1000, 1),
    tiles: piece(0x2000, 352),
    above: piece(0x5000, 256),
    window: piece(0x6000, 256),
    window_map: piece(0x7000, 1),
    panorama: None,
    veil: None,
    shade: Some(ShadePieces {
        tiles: piece(0x4C00, 128),
        base: 0x4000,
        map: 0x1800,
    }),
};

/// [`LAYOUT_SHADE`] with upper tiles traded for sprites: 384 sprite
/// tiles and 128 upper ones. The ground keeps its 352 units, since the
/// screens over the map write BG1's bank up to `$4C00` in every layout
/// —the actor choice's windows—, and what is there has to come back with
/// `load_map`; so BG3's tilemap goes where the layer above's second half
/// was, and the shades' tiles in the 2 KB between the window's tilemap and
/// the layer above's, from BG3's base at `$6000`.
///
/// ```text
///   sprites     $0000  12 KB  384 4bpp tiles      OBJ base at 0
///   map         $1800   4 KB
///   tiles       $2000  22 KB  704 4bpp tiles
///   above       $5000   4 KB  128 tiles           <- the BG2 base
///   shade map   $5800   4 KB  BG3's tilemap
///   window      $6000   8 KB  256 tiles           <- indices 256..511
///   window_map  $7000   2 KB
///   shade       $7400   2 KB  128 2bpp tiles      <- BG3 base $6000, 640..767
///   (the upper tilemap at $7800)
/// ```
pub const LAYOUT_SHADE_SPRITE: Layout = Layout {
    name: "WINDOW_SHADE_SPRITE",
    sprites: piece(0x0000, 384),
    map: piece(0x1800, 1),
    tiles: piece(0x2000, 352),
    above: piece(0x5000, 128),
    window: piece(0x6000, 256),
    window_map: piece(0x7000, 1),
    panorama: None,
    veil: None,
    shade: Some(ShadePieces {
        tiles: piece(0x7400, 128),
        base: 0x6000,
        map: 0x5800,
    }),
};

/// A map whose ground goes at 4 bits with nothing in BG3 —`four_bits` in
/// Wally's `map.rs`— gets the same six as any other, whose background is
/// counted in 64-byte units, and this one after them: as many sprites as the
/// OAM names **and** 256 upper tiles, which leaves a ground of 704 4-bit
/// tiles. At 8 bits those are 352, too few for the maps that ask for both:
/// Unterwegs in Düsterburg's inn draws 40 events and 170 upper tiles. Not a
/// word is left over. Only a ground at 4 bits gets it: see [`ground4_layout`].
///
/// ```text
///   sprites     $0000  16 KB  512 4bpp tiles      OBJ base at 0
///   tiles       $2000  22 KB  704 4bpp tiles
///   window_map  $4C00   2 KB
///   above       $5000   8 KB  256 tiles           <- the BG2 base
///   window      $6000   8 KB  256 tiles           <- indices 256..511
///   map         $7000   4 KB
///   (the upper tilemap at $7800)
/// ```
pub const LAYOUT_GROUND4: Layout = Layout {
    name: "WINDOW_GROUND4",
    sprites: piece(0x0000, 512),
    map: piece(0x7000, 1),
    tiles: piece(0x2000, 352),
    above: piece(0x5000, 256),
    window: piece(0x6000, 256),
    window_map: piece(0x4C00, 1),
    panorama: None,
    veil: None,
    shade: None,
};

/// [`LAYOUT_PANORAMA_MODE1`] for a map crowded above its ground and on it:
/// 256 upper tiles instead of 128 and 384 sprite ones instead of 256, for a
/// quarter of the ground's tiles and a sixth of the panorama's. Unterwegs in
/// Düsterburg's Wolfswald, the forest its intro ends in, is that: 166 upper
/// tiles, of the trees, and a sprite cache that asks for all that is left.
///
/// The panorama's tiles start halfway through one of BG3's steps, so they
/// are numbered from 256 —[`PanoramaPieces::bg3_base`]—; the window's
/// tilemap is where [`LAYOUT_GROUND4`] has it, past what the screens over
/// the map write. Not a word is left over.
///
/// ```text
///   sprites     $0000  12 KB  384 4bpp tiles      OBJ base at 0
///   panorama    $1800   4 KB  its tilemap
///   tiles       $2000  12 KB  384 4bpp tiles
///   panorama    $3800  10 KB  640 2bpp tiles      <- BG3 base $3000, 256..895
///   window_map  $4C00   2 KB
///   above       $5000   8 KB  256 tiles           <- the BG2 base
///   window      $6000   8 KB  256 tiles           <- indices 256..511
///   map         $7000   4 KB
///   (the upper tilemap at $7800)
/// ```
pub const LAYOUT_PANORAMA_MODE1_ABOVE: Layout = Layout {
    name: "WINDOW_PANORAMA_M1_ABOVE",
    sprites: piece(0x0000, 384),
    map: piece(0x7000, 1),
    window_map: piece(0x4C00, 1),
    tiles: piece(0x2000, 192),
    above: piece(0x5000, 256),
    window: piece(0x6000, 256),
    panorama: Some(PanoramaPieces {
        mode: 1,
        tiles: [piece(0x3800, 640), piece(0x4C00, 0)],
        map: 0x1800,
    }),
    veil: None,
    shade: None,
};

/// In the order `vram_layout` tries them, and then the panorama's, which
/// it never gives: a map gets one of those only by showing its panorama,
/// and the first of its mode it fits in —[`panorama_layout`]—.
pub const LAYOUTS: [Layout; 18] = [
    LAYOUT_WINDOW,
    LAYOUT_WINDOW_BG,
    LAYOUT_WINDOW_SPRITE,
    LAYOUT_WINDOW_BOTH,
    LAYOUT_WINDOW_BG_CEILING,
    LAYOUT_WINDOW_ABOVE,
    LAYOUT_PANORAMA_MODE3,
    LAYOUT_PANORAMA_MODE1,
    LAYOUT_PANORAMA_MODE3_BG,
    LAYOUT_PANORAMA_MODE3_BG_SPRITE,
    LAYOUT_PANORAMA_MODE3_BG_CEILING,
    LAYOUT_PAINTED,
    LAYOUT_PANORAMA_VEIL,
    LAYOUT_PANORAMA_MODE1_VEIL,
    LAYOUT_SHADE,
    LAYOUT_SHADE_SPRITE,
    LAYOUT_GROUND4,
    LAYOUT_PANORAMA_MODE1_ABOVE,
];

/// The layouts for a map with nothing on a third layer nor a panorama in
/// BG2, in the order they are tried: the six, and with its ground at
/// `four_bits`, [`LAYOUT_GROUND4`] after them.
pub fn plain_layouts(four_bits: bool) -> impl Iterator<Item = &'static Layout> {
    LAYOUTS.iter().filter(move |l| {
        l.panorama.is_none() && l.shade.is_none() && (four_bits || l.name != LAYOUT_GROUND4.name)
    })
}

/// The layouts for a map with shades, in the order they are tried.
pub fn shade_layouts() -> impl Iterator<Item = &'static Layout> {
    LAYOUTS.iter().filter(|l| l.shade.is_some())
}

/// The layout of a map with shades: the first that holds its background,
/// sprite, upper and shade tiles.
pub fn shade_layout(
    background: u32,
    sprites: u32,
    above: u32,
    shade: u32,
) -> Result<&'static Layout> {
    shade_layouts()
        .find(|l| {
            background <= l.tiles.count
                && sprites <= l.sprites.count
                && above <= l.above.count
                && l.shade.is_some_and(|s| shade <= s.tiles.count)
        })
        .ok_or_else(|| {
            Bad::new(format!(
                "there is no layout for shades that holds {background} background units, \
                 {sprites} sprite tiles, {above} upper tiles and {shade} shade tiles"
            ))
        })
}

/// Whether `layout` is one for a veil over mode 1 alone: see
/// [`LAYOUT_PANORAMA_MODE1_VEIL`].
pub fn veil_over_mode1(layout: &Layout) -> bool {
    layout.name == LAYOUT_PANORAMA_MODE1_VEIL.name
}

/// The layouts for a map that shows its panorama in `mode`, in the order
/// they are tried: if `veil_over`, a veil's map in mode 1, only the ones
/// for it, and if not, none of those. Apart because a map that today goes
/// another way would fit in that one, and take it.
pub fn panorama_layouts(mode: u8, veil_over: bool) -> impl Iterator<Item = &'static Layout> {
    LAYOUTS.iter().filter(move |l| {
        l.panorama.is_some_and(|p| p.mode == mode) && veil_over_mode1(l) == veil_over
    })
}

/// The layout of a map that shows its panorama in `mode` —a veil's in mode
/// 1 if `veil_over`—: the first that holds its background, sprite, upper
/// and panorama tiles.
pub fn panorama_layout(
    mode: u8,
    veil_over: bool,
    background: u32,
    sprites: u32,
    above: u32,
    panorama: u32,
) -> Result<&'static Layout> {
    panorama_layouts(mode, veil_over)
        .find(|l| {
            background <= l.tiles.count
                && sprites <= l.sprites.count
                && above <= l.above.count.max(1)
                && l.panorama.is_some_and(|p| panorama <= p.count())
        })
        .ok_or_else(|| {
            Bad::new(format!(
                "there is no layout for a panorama in mode {mode} that holds {background} background tiles, \
                 {sprites} sprite tiles, {above} upper tiles and {panorama} panorama tiles"
            ))
        })
}

/// How many save slots the cartridge has. The same number is in the
/// runtime's `save_game.s` as `SRAM_SLOTS`, and the console checks it.
pub const SLOTS: u32 = 4;

/// Where the slots screen's tiles live, in words. It is opened with a map
/// loaded, and closing it has to restore what it overwrote: that is cheap
/// only if it overwrote the BG1 tile bank, which `load_map` uploads whole
/// again. These fall in the BG1 bank of every layout —the screens check it—.
pub const SLOT_VRAM: u32 = 0x2000;
/// And its tilemap.
pub const SLOT_MAP: u32 = 0x3C00;
/// The row of `slot_actor_text`: an actor's name, the two digits of the
/// level and max HP, one after the other. A power of two even if bytes are
/// left over, so that the actor's index comes out of five `asl`.
pub const SLOT_TEXT_WIDTH: u32 = 32;
/// The name fits in thirteen, and three are left over.
pub const SLOT_TEXT_LEVEL: u32 = 16;

/// The upper layer's tilemap is fixed: the background's is chosen by the
/// layout —see [`LAYOUT_WINDOW_BOTH`]—.
pub const VRAM_ABOVE_MAP: u32 = 0x7800;

/// The BG2 index of the window's first tile in a layout: where the
/// window's bank starts counted from the BG2 base.
pub fn window_base(layout: &Layout) -> u32 {
    (layout.window.base - layout.above.base) / 16
}

/// The bases the layouts use, in the order of their cells in the `.inc`:
/// the first one's is `window_cells` and the second's `window_cells_256`.
/// The console picks between the two by the distance between the window
/// and the BG2 base, so there cannot be a third without touching
/// `stamp_window`; [`check_splits`] enforces it.
pub const WINDOW_BASES: [u32; 2] = [
    (LAYOUT_WINDOW.window.base - LAYOUT_WINDOW.above.base) / 16,
    256,
];

/// Which VRAM layout a map gets, according to what it spends: the first
/// one where the three numbers fit.
pub fn vram_layout(tiles: u32, sprites: u32, above: u32) -> Result<&'static Layout> {
    plain_layout(false, tiles, sprites, above)
}

/// [`vram_layout`] for a map whose ground goes at 4 bits, `units` of 64
/// bytes.
pub fn ground4_layout(units: u32, sprites: u32, above: u32) -> Result<&'static Layout> {
    plain_layout(true, units, sprites, above)
}

/// The first of [`plain_layouts`] where the three numbers fit.
pub fn plain_layout(
    four_bits: bool,
    tiles: u32,
    sprites: u32,
    above: u32,
) -> Result<&'static Layout> {
    plain_layouts(four_bits)
        .find(|l| tiles <= l.tiles.count && sprites <= l.sprites.count && above <= l.above.count)
        .ok_or_else(|| {
            Bad::new(format!(
                "this map can't carry a message window: it spends {tiles} background tiles, \
                 {sprites} sprite tiles and {above} upper tiles, and there is no layout that \
                 leaves 8 KB of tiles plus 2 KB of tilemap for the window"
            ))
        })
}

/// That each layout respects the hardware and what the console assumes of
/// it. None of this depends on the map.
pub fn check_splits() -> Result<()> {
    LAYOUTS.iter().try_for_each(check_layout)
}

/// [`check_splits`] for one layout.
fn check_layout(layout: &Layout) -> Result<()> {
    {
        let name = layout.name;
        // In words: what each thing takes, and the step its base goes in.
        // The sprite and upper-layer tiles are 4bpp, 16 words.
        let pieces = [
            ("sprites", layout.sprites.count * 16, 0x2000),
            (
                "tiles",
                layout.tiles.count * (BYTES_PER_TILE as u32 / 2),
                0x1000,
            ),
            // In the mode-3 panorama layout the upper layer is the
            // panorama's blank tile 0, and counted there.
            (
                "above",
                if layout.panorama.is_some_and(|p| p.in_bg2()) {
                    0
                } else {
                    layout.above.count * 16
                },
                0x1000,
            ),
            ("window", layout.window.count * 16, 1),
            ("window_map", 32 * 32, 0x400),
            // 2048 and not 1024, which is what `BG1SC` asks for:
            // `push_strips` steps to the upper layer by masking eleven bits.
            ("map", WINDOW_W * WINDOW_H, 0x800),
        ];
        let base_of = |piece: &str| match piece {
            "sprites" => layout.sprites.base,
            "tiles" => layout.tiles.base,
            "above" => layout.above.base,
            "window" => layout.window.base,
            "window_map" => layout.window_map.base,
            _ => layout.map.base,
        };
        let mut stretches = vec![(
            "upper map",
            VRAM_ABOVE_MAP,
            VRAM_ABOVE_MAP + WINDOW_W * WINDOW_H,
        )];
        if let Some(p) = layout.panorama.filter(|p| p.mode == 4) {
            // A painted map: its slots are the tiles piece, and its tilemap
            // the map's; both are checked as any layout's. The slots and the
            // blank one have to fit in it, under BG1's ten bits.
            if p.tiles[0].base != layout.tiles.base
                || p.map != layout.map.base
                || (PAINTED_SLOTS + 1) * 16 > layout.tiles.count * (BYTES_PER_TILE as u32 / 2)
                || PAINTED_BLANK >= 1024
            {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: the painting's slots are not its tiles and its tilemap the map's"
                )));
            }
        } else if let Some(p) = &layout.panorama {
            for piece in p.tiles.iter().filter(|t| t.count > 0) {
                stretches.push((
                    "panorama",
                    piece.base,
                    piece.base + piece.count * p.tile_words(),
                ));
            }
            if p.map != VRAM_ABOVE_MAP {
                stretches.push(("panorama map", p.map, p.map + WINDOW_W * WINDOW_H));
            }
            // A panorama in mode 3 is BG2, and its tiles have to land where
            // BG2's ten bits reach; in mode 1 it is BG3's, from its base.
            let base = if p.in_bg2() {
                layout.above.base
            } else {
                p.bg3_base()
            };
            let last = p.number(p.count() - 1, base);
            if base % 0x1000 != 0 || p.tiles[0].base < base || last >= 1024 {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: the panorama's tiles go past what its layer reaches"
                )));
            }
        }
        // Shades in BG3: their tiles where BG3's ten bits reach from its
        // base, in steps of $1000 words; their tilemap at a multiple of the
        // window's 2048 words, as the map's, since a strip's slot in it is
        // the map's by a mask —`shade_push` in the runtime—.
        if let Some(sh) = &layout.shade {
            stretches.push(("shade map", sh.map, sh.map + WINDOW_W * WINDOW_H));
            stretches.push(("shade", sh.tiles.base, sh.tiles.base + sh.tiles.count * 8));
            if sh.base % 0x1000 != 0
                || sh.tiles.base < sh.base
                || sh.number(sh.tiles.count - 1) >= 1024
            {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: the shades' tiles go past what BG3 reaches from its base"
                )));
            }
            if sh.map % 0x800 != 0 || sh.map == 0 {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: the shades' tilemap is not at a multiple of 2048 words"
                )));
            }
        }
        // A veil in BG3: in the region of BG1's tiles, which it shares
        // —see `VeilPieces`—, so it is that piece's words and starts where
        // BG1's does; its tiles where BG3's ten bits reach from its base,
        // which goes in steps of $1000 words (BG34NBA's nibble); and its
        // tilemap in steps of $400 (BG3SC's six bits). After any map the
        // veil lands on a 2-bit tile's eight words: the map's go in 32.
        if let Some(v) = &layout.veil {
            stretches.push(("veil map", v.map, v.map + WINDOW_W * WINDOW_H));
            if v.shared.base != layout.tiles.base
                || v.shared.count * 8 != layout.tiles.count * (BYTES_PER_TILE as u32 / 2)
            {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: the veil's region is not BG1's tiles piece"
                )));
            }
            if v.base % 0x1000 != 0
                || v.shared.base < v.base
                || v.number(0, v.shared.count - 1) >= 1024
            {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: the veil's tiles go past what BG3 reaches from its base"
                )));
            }
            if v.map % 0x400 != 0 {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: the veil's tilemap is not in a step of $400 words"
                )));
            }
        }
        for (piece, length, step) in pieces {
            let base = base_of(piece);
            if base % step != 0 {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: {piece} at ${base:04X}, and its base goes in steps of ${step:X} \
                     words"
                )));
            }
            if length > 0 {
                stretches.push((piece, base, base + length));
            }
        }
        if layout.map.base == 0 {
            return Err(Bad::new(format!(
                "LAYOUT_{name}: the tilemap at $0000, and `col_addr` at zero means there is no \
                 column"
            )));
        }
        let first = window_base(layout);
        if !WINDOW_BASES.contains(&first) {
            return Err(Bad::new(format!(
                "LAYOUT_{name}: the window starts at BG2 tile {first}, and there are layouts for \
                 ({}, {}): see WINDOW_BASES",
                WINDOW_BASES[0], WINDOW_BASES[1]
            )));
        }
        // And the window has to land inside what BG2 reaches from its base:
        // the tilemap index is ten bits.
        if first + layout.window.count > 1024 {
            return Err(Bad::new(format!(
                "LAYOUT_{name}: the window goes past BG2 index 1023"
            )));
        }
        stretches.sort_by_key(|s| s.1);
        for pair in stretches.windows(2) {
            let ((a, _, end), (b, start, _)) = (pair[0], pair[1]);
            if end > start {
                return Err(Bad::new(format!(
                    "LAYOUT_{name}: {a} ends at ${end:04X} and {b} starts at ${start:04X}"
                )));
            }
        }
        let last = stretches[stretches.len() - 1];
        if last.2 > 0x8000 {
            return Err(Bad::new(format!(
                "LAYOUT_{name}: {} goes past VRAM",
                last.0
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layouts_respect_the_hardware() {
        check_splits().unwrap();
    }

    /// `vram_layout` returns the first that fits: that is what allows adding
    /// a layout at the end without moving any map.
    #[test]
    fn each_map_takes_the_first_layout_it_fits() {
        for background in (0..545).step_by(16) {
            for sprites in (0..513).step_by(16) {
                let fitting: Vec<&Layout> = plain_layouts(false)
                    .filter(|l| background <= l.tiles.count && sprites <= l.sprites.count)
                    .collect();
                if let Some(first) = fitting.first() {
                    assert_eq!(vram_layout(background, sprites, 0).unwrap(), *first);
                }
            }
        }
    }

    #[test]
    fn a_new_layout_goes_at_the_end() {
        let names: Vec<&str> = LAYOUTS.iter().map(|l| l.name).collect();
        assert_eq!(
            names,
            [
                "WINDOW",
                "WINDOW_BG",
                "WINDOW_SPRITE",
                "WINDOW_BOTH",
                "WINDOW_BG_CEILING",
                "WINDOW_ABOVE",
                "WINDOW_PANORAMA",
                "WINDOW_PANORAMA_M1",
                "WINDOW_PANORAMA_BG",
                "WINDOW_PANORAMA_BG_SPRITE",
                "WINDOW_PANORAMA_BG_CEILING",
                "WINDOW_PAINTED",
                "WINDOW_PANORAMA_VEIL",
                "WINDOW_PANORAMA_M1_VEIL",
                "WINDOW_SHADE",
                "WINDOW_SHADE_SPRITE",
                "WINDOW_GROUND4",
                "WINDOW_PANORAMA_M1_ABOVE"
            ]
        );
    }

    /// A ground at 4 bits gets the first of the six it fits, as any, and
    /// the one for it only past them; no ground at 8 gets that one.
    #[test]
    fn only_a_ground_at_4_bits_gets_its_layout() {
        assert_eq!(ground4_layout(300, 300, 100).unwrap(), &LAYOUT_WINDOW);
        assert_eq!(ground4_layout(300, 480, 200).unwrap(), &LAYOUT_GROUND4);
        assert!(vram_layout(300, 480, 200).is_err());
        assert!(ground4_layout(353, 480, 200).is_err());
    }

    /// The veil's layout holds Vampires Dawn's mountains and its peak —the
    /// map at 4 bits in 34 and 49 units, 128 sprite tiles, a panorama of
    /// 576— and is the only one of its mode: an ordinary map in mode 3
    /// never gets it. The veil starts where each map's tiles end, and its
    /// numbers end at BG3's last.
    #[test]
    fn the_veil_layout_holds_a_veil_over_a_panorama() {
        for units in [34, 49] {
            assert_eq!(
                panorama_layout(5, false, units, 128, 1, 576).unwrap(),
                &LAYOUT_PANORAMA_VEIL
            );
        }
        assert_eq!(panorama_layouts(5, false).count(), 1);
        assert!(panorama_layouts(3, false).all(|l| l.veil.is_none()));
        assert!(panorama_layout(5, false, 257, 128, 1, 576).is_err());
        let v = LAYOUT_PANORAMA_VEIL.veil.unwrap();
        // Today's split, 48 units, and the peak's, 49: two 4-bit tiles are
        // eight 2-bit ones.
        assert_eq!(v.start(48), 0x2600);
        assert_eq!(v.number(48, 0), 192);
        assert_eq!(v.room(48), 832);
        assert_eq!(v.start(49), 0x2620);
        assert_eq!(v.number(49, 0), 196);
        assert_eq!(v.room(49), 828);
        assert_eq!(v.number(49, 827), 1023);
        assert_eq!(v.number(0, 0), 0);
        assert_eq!(v.room(256), 0);
        assert_eq!(v.room(300), 0);
        let p = LAYOUT_PANORAMA_VEIL.panorama.unwrap();
        assert_eq!(p.number(575, LAYOUT_PANORAMA_VEIL.above.base), 831);
    }

    /// Each of the veil's checks, red on a layout that breaks it.
    #[test]
    fn a_veil_layout_that_breaks_the_hardware_is_refused() {
        let broken = |f: fn(&mut VeilPieces)| {
            let mut layout = LAYOUT_PANORAMA_VEIL;
            let mut v = layout.veil.unwrap();
            f(&mut v);
            layout.veil = Some(v);
            check_layout(&layout).unwrap_err().message().to_string()
        };
        check_layout(&LAYOUT_PANORAMA_VEIL).unwrap();
        // A region that is not BG1's tiles piece: longer, or elsewhere.
        assert!(broken(|v| v.shared.count = 1025).contains("is not BG1's tiles piece"));
        assert!(broken(|v| v.shared.base = 0x2100).contains("is not BG1's tiles piece"));
        // BG3's base off its $1000 step, or past the region's start, or
        // so far behind it that the last tile passes 1023.
        assert!(broken(|v| v.base = 0x1800).contains("past what BG3 reaches"));
        assert!(broken(|v| v.base = 0x3000).contains("past what BG3 reaches"));
        assert!(broken(|v| v.base = 0x1000).contains("past what BG3 reaches"));
        assert!(broken(|v| v.map = 0x1A00).contains("step of $400"));
        // And its tilemap over another piece.
        assert!(broken(|v| v.map = 0x1000).contains("ends at"));
    }

    /// The maps each one was made for, measured on A Blurred Line.
    #[test]
    fn the_maps_that_asked_for_a_layout_get_it() {
        assert_eq!(vram_layout(476, 347, 0).unwrap(), &LAYOUT_WINDOW_BOTH);
        assert_ne!(LAYOUT_WINDOW_BOTH.map.base, LAYOUT_WINDOW.map.base);
        assert_eq!(vram_layout(527, 222, 0).unwrap(), &LAYOUT_WINDOW_BG_CEILING);
        assert_eq!(vram_layout(544, 256, 0).unwrap(), &LAYOUT_WINDOW_BG_CEILING);
        assert_eq!(vram_layout(329, 283, 157).unwrap(), &LAYOUT_WINDOW_ABOVE);
        assert_eq!(vram_layout(329, 283, 0).unwrap(), &LAYOUT_WINDOW);
    }

    #[test]
    fn the_window_bases_are_those_of_the_layouts() {
        let mut bases: Vec<u32> = LAYOUTS.iter().map(window_base).collect();
        bases.sort();
        bases.dedup();
        assert_eq!(bases, WINDOW_BASES);
    }

    /// The mode-3 panorama's second stretch is numbered from where it
    /// lands: after the window, which is BG2's 256 to 511, and its tilemap.
    /// The veil over mode 1's layout goes to a map that asks for it and
    /// to no other, and such a map gets no other: one that today goes
    /// another way would fit in it, and the cartridge would change.
    #[test]
    fn the_veil_over_mode1_layout_is_for_those_maps_alone() {
        let names = |v| panorama_layouts(1, v).map(|l| l.name).collect::<Vec<_>>();
        assert_eq!(names(true), vec![LAYOUT_PANORAMA_MODE1_VEIL.name]);
        assert!(!names(false).contains(&LAYOUT_PANORAMA_MODE1_VEIL.name));
        assert!(panorama_layouts(3, true).next().is_none());
        assert_eq!(
            panorama_layout(1, true, 128, 256, 256, 1024).unwrap().name,
            LAYOUT_PANORAMA_MODE1_VEIL.name
        );
        assert!(panorama_layout(1, true, 129, 256, 256, 1024).is_err());
    }

    /// The forest of Unterwegs in Düsterburg's intro: 170 units of ground,
    /// 166 upper tiles and 564 of panorama, which start halfway through one
    /// of BG3's steps. And a map that fits in mode 1's first layout keeps it.
    #[test]
    fn a_crowded_map_with_a_panorama_in_mode_1_has_its_layout() {
        let l = panorama_layout(1, false, 170, 384, 166, 564).unwrap();
        assert_eq!(l, &LAYOUT_PANORAMA_MODE1_ABOVE);
        let p = l.panorama.unwrap();
        assert_eq!(p.bg3_base(), 0x3000);
        assert_eq!(p.number(0, p.bg3_base()), 256);
        assert_eq!(p.number(639, p.bg3_base()), 895);
        assert_eq!(
            panorama_layout(1, false, 170, 256, 128, 564).unwrap(),
            &LAYOUT_PANORAMA_MODE1
        );
        for l in LAYOUTS
            .iter()
            .filter(|l| l.name != LAYOUT_PANORAMA_MODE1_ABOVE.name)
        {
            if let Some(p) = l.panorama.filter(|p| p.mode == 1) {
                assert_eq!(p.bg3_base(), p.tiles[0].base, "{}", l.name);
            }
        }
    }

    #[test]
    fn the_panorama_tiles_are_numbered_from_where_they_land() {
        let p = LAYOUT_PANORAMA_MODE3.panorama.unwrap();
        assert_eq!(p.number(0, 0x4000), 0);
        assert_eq!(p.number(255, 0x4000), 255);
        assert_eq!(p.number(256, 0x4000), 576);
        assert_eq!(p.number(575, 0x4000), 895);
        assert_eq!(
            panorama_layout(1, false, 256, 256, 1, 768).unwrap().name,
            "WINDOW_PANORAMA_M1"
        );
        assert!(!panorama_layout(3, false, 300, 300, 0, 500)
            .unwrap_err()
            .message()
            .is_empty());
        assert_eq!(
            panorama_layout(3, false, 300, 300, 0, 320).unwrap().name,
            "WINDOW_PANORAMA_BG"
        );
        assert!(!panorama_layout(3, false, 300, 300, 0, 384)
            .unwrap_err()
            .message()
            .is_empty());
        assert_eq!(
            panorama_layout(3, false, 300, 200, 0, 384).unwrap().name,
            "WINDOW_PANORAMA_BG_SPRITE"
        );
    }

    #[test]
    fn a_map_that_fits_nowhere_is_refused() {
        assert_eq!(
            vram_layout(600, 0, 0).unwrap_err().message(),
            "this map can't carry a message window: it spends 600 background tiles, 0 sprite \
             tiles and 0 upper tiles, and there is no layout that leaves 8 KB of tiles plus 2 KB \
             of tilemap for the window"
        );
    }
}
