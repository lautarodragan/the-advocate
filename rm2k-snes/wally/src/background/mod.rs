//! An RPG Maker 2000 map's background, for a Super Nintendo in mode 3.
//!
//! A map is drawn as two pictures —what goes behind the hero and what goes
//! in front—, which `rm2k-render` draws. This takes them to the console:
//!
//! * [`layers`]: the lower half of colour memory split between the two, the
//!   colours at 15 bits, what is lost when they do not fit —Adeleine's
//!   decision— and each layer cut into tiles —Voodoo's work—;
//! * [`blocks`]: the map as indices into a table of 16x16 blocks, each with
//!   its cells of both layers, its passability and its terrain.
//!
//! It knows nothing of the sprites, which get the upper half of colour
//! memory and their own VRAM bank, and nothing of which game the map is
//! from.

pub mod blocks;
pub mod fail;
pub mod fuse;
pub mod grid;
pub mod layers;
pub mod mode1;
pub mod painted;
pub mod panorama;
pub mod veiled;

pub use fail::{Bad, Result};
pub use layers::{convert, convert_with, Above, Background, Converted, Decided, PanoramaAsk, Run};

/// A colour change. A global merge has no palette; a palette-local one does,
/// because the same source colour can go somewhere else in another tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merge {
    pub palette: Option<usize>,
    pub victim: adeleine::Color,
    pub target: adeleine::Color,
    pub pixels: u64,
}

impl From<adeleine::Merge> for Merge {
    fn from(merge: adeleine::Merge) -> Self {
        Merge {
            palette: None,
            victim: merge.victim,
            target: merge.target,
            pixels: merge.pixels,
        }
    }
}

impl From<adeleine::PaletteMerge> for Merge {
    fn from(merge: adeleine::PaletteMerge) -> Self {
        Merge {
            palette: Some(merge.palette),
            victim: merge.victim,
            target: merge.target,
            pixels: merge.pixels,
        }
    }
}

/// One `adeleine::reduce_colors` request, whole: what [`reduce_colors`]
/// remembers it by.
type Reduction = (
    Vec<(adeleine::Color, u64)>,
    Vec<adeleine::Colors>,
    usize,
    usize,
    Option<adeleine::Color>,
    bool,
);

thread_local! {
    /// What [`reduce_colors`] already answered on this thread since the
    /// last [`forget_reductions`].
    static REDUCED: std::cell::RefCell<Vec<(Reduction, adeleine::Reduced)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `adeleine::reduce_colors`, remembered. A map's conversion draws and
/// converts its background once for every way, layout and set of still
/// events it tries, and most of those ask Adeleine the same grouping again;
/// grouping a painting of Sunset Over Imdahl takes seconds, and its
/// conversion asked for each one about eight times (2026-11-28). The key
/// is the whole request, so an answer is never another request's;
/// [`forget_reductions`] only keeps it from growing: the conversion calls
/// it with each map.
pub(crate) fn reduce_colors(
    counts: &[(adeleine::Color, u64)],
    tiles: &[adeleine::Colors],
    limit: usize,
    per_palette: usize,
) -> adeleine::Result<adeleine::Reduced> {
    reduce_remembered(counts, tiles, limit, per_palette, None, false)
}

/// [`reduce_colors`] with distances in CIE Lab, for a map's ground at 4
/// bits with no panorama: see `mode1::ground`. The other grounds in mode 1
/// keep the luma distance they always had.
pub(crate) fn reduce_colors_in_lab(
    counts: &[(adeleine::Color, u64)],
    tiles: &[adeleine::Colors],
    limit: usize,
    per_palette: usize,
) -> adeleine::Result<adeleine::Reduced> {
    reduce_remembered(counts, tiles, limit, per_palette, None, true)
}

/// [`reduce_colors`] for tiles that all show the colour `beneath` where they
/// draw nothing: `adeleine::reduce_colors_over`, remembered too.
///
/// With a colour beneath, distances are in **CIE Lab** and not by luma. Only
/// a panorama in mode 1 has one, a whole painting in twelve colours and the
/// backdrop, and there the luma distance, which barely sees blue, turned a
/// golden stone white and a lilac cloud green. taro's, 2026-12-20, on a
/// television; the measurements, against Oklab too, are in
/// `tasks/a-panorama-s-cells-do-not-know-the-backdrop-is-theirs-too.md` of
/// the-advocate-work.
pub(crate) fn reduce_colors_over(
    counts: &[(adeleine::Color, u64)],
    tiles: &[adeleine::Colors],
    limit: usize,
    per_palette: usize,
    beneath: Option<adeleine::Color>,
) -> adeleine::Result<adeleine::Reduced> {
    let in_lab = beneath.is_some();
    reduce_remembered(counts, tiles, limit, per_palette, beneath, in_lab)
}

/// The two above, by which distance.
fn reduce_remembered(
    counts: &[(adeleine::Color, u64)],
    tiles: &[adeleine::Colors],
    limit: usize,
    per_palette: usize,
    beneath: Option<adeleine::Color>,
    in_lab: bool,
) -> adeleine::Result<adeleine::Reduced> {
    let known = REDUCED.with_borrow(|memo| {
        memo.iter()
            .find(|((c, t, l, p, b, lab), _)| {
                *l == limit
                    && *p == per_palette
                    && *b == beneath
                    && *lab == in_lab
                    && c.as_slice() == counts
                    && t.as_slice() == tiles
            })
            .map(|(_, reduced)| reduced.clone())
    });
    if let Some(reduced) = known {
        return Ok(reduced);
    }
    let reduced = adeleine::reduce_colors_over(
        counts,
        tiles,
        limit,
        per_palette,
        if in_lab {
            adeleine::lab_distance
        } else {
            adeleine::luma_distance
        },
        beneath,
    )?;
    let key = (
        counts.to_vec(),
        tiles.to_vec(),
        limit,
        per_palette,
        beneath,
        in_lab,
    );
    REDUCED.with_borrow_mut(|memo| memo.push((key, reduced.clone())));
    Ok(reduced)
}

/// Empties what [`reduce_colors`] remembers on this thread.
pub fn forget_reductions() {
    REDUCED.with_borrow_mut(Vec::clear);
}
