//! An rm2k-snes game's pictures brought to the console.
//!
//! Five kinds of picture, and the same road for all of them: the picture as
//! RM2k draws it —`rm2k-render`, as a library—, scaled to the console's
//! screen with LANCZOS —the `image` crate's, through `rm2k-render`—, toned
//! where the console tones, down to fifteen bits a colour and down to the
//! colours its palette holds —[`adeleine`]—, and out as indices into that
//! palette:
//!
//! * [`fullscreen`]: a picture that fills the screen at 8 bits a pixel,
//!   as unique tiles, a palette and a tilemap —the title, the Game Over—;
//! * [`show_picture`]: the picture of a `ShowPicture`, where it lands and
//!   its fifteen colours —[`enlarge`], over 100 %—, and [`together`], a
//!   map's in the palettes they share;
//! * [`background`]: the picture of a `ShowPicture` too big for the
//!   sprites, as a 4bpp layer with a few palettes, and —[`mode7`]— the
//!   same layer as a mode 7 texture, for a `MovePicture` that zooms it;
//! * [`pieces`]: a big picture with others over it, each at its place, in
//!   the same layer;
//! * [`scene`]: a battle's backdrop, in quality and in the light fallback,
//!   and its battlers;
//! * [`animation`]: a battle animation's frames in the box the console
//!   draws them in.
//!
//! **Which** pictures, and the bytes that carry them, are the caller's:
//! this takes files and sizes and gives back pixels. The sizes —the scene,
//! the box, how many colours and from which entry— come in each request,
//! because they are numbers of the cartridge that its caller also writes
//! down for the console, and they are written in one place.
//!
//! The compositing is Pillow's `alpha_composite`, to the bit —see
//! [`composite`]—, and the scaling is the `image` crate's.

pub mod animation;
pub mod background;
pub mod composite;
pub mod enlarge;
pub mod fail;
pub mod fullscreen;
pub mod mode7;
pub mod pieces;
pub mod pixels;
pub mod request;
pub mod scene;
pub mod show_picture;
pub mod stage;
pub mod tint;
pub mod together;

pub use fail::{Bad, Result};
