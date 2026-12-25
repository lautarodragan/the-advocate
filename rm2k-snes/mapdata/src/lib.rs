//! The data `.inc` of an rm2k-snes cartridge: what every domain of the
//! conversion answered —the maps, the screens, the pictures, the battle,
//! the compiled pages—, written for ca65.
//!
//! It decides nothing that is not about how the cartridge carries it:
//! which blocks are shared, how they are cut into LZ2 streams and whether
//! each stream fits where the console decompresses it, which segment each
//! table goes in. And it owns the cartridge's VRAM layouts —[`vram`]—,
//! which are the contract with the runtime: the maps and the screens read
//! them from here.
//!
//! One thing it does decide about what is seen, because the cap is its own
//! and nobody else's answer has to change: a ChipSet animation whose
//! drawings do not fit in WRAM loses the tiles that move least —see
//! [`animation`]—.

pub mod animation;
pub mod answer;
pub mod asm;
pub mod build_id;
pub mod cgram;
pub mod compress;
pub mod emit;
pub mod engine;
pub mod face_palette;
pub mod fail;
pub mod hex;
pub mod json;
pub mod layer_text;
pub mod light;
pub mod materials;
pub mod objects;
pub mod panorama;
pub mod posed;
pub mod poses_in_msu;
pub mod record;
pub mod request;
pub mod scene;
pub mod snes;
pub mod stage;
pub mod text;
pub mod tiled;
pub mod vram;

pub use fail::{Bad, Result};
