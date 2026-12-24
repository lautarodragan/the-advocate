//! The pictures as a stage of a converter: what each of the eight commands
//! answers. The converter calls the eight as functions —`fullscreen`,
//! `picture`, `together`, `background`, `pieces`, `backdrops`, `battlers` and
//! `animations`—.
//! Until 2026-11-27 a binary was a `main` over the last three, which a
//! game's tests asked; it went when they stopped.
//!
//! **They read nothing but the request they are given, the pictures it
//! names and, for `animations`, the dump**: the converter keeps their
//! answers in its cache under the key of those, and a function that read
//! anything else would hand back a stale answer.

use crate::fail::{Bad, Result};
use crate::request::{
    Animations, BackdropAnswer, Backdrops, Background, Battlers, Fullscreen, Layer, Over, Pieces,
    PiecesAnswer, ShowPicture, Together,
};
use crate::{animation, background, fullscreen, mode7, pieces, scene, show_picture, together};
use ditto::dump::Dump;
use ditto::schema::Animation;
use rm2k_render::{battle, picture, show_picture as rm2k_picture};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// `fullscreen`: a picture that fills the screen at 8 bits a pixel.
pub fn fullscreen(r: &Fullscreen) -> Result<fullscreen::Screen> {
    Ok(fullscreen::convert(
        &picture::read_unkeyed(&r.file)?,
        r.width,
        r.height,
        r.cell,
        r.first_color,
        r.cap,
    ))
}

/// `picture`: the picture of a `ShowPicture`, where it lands and its
/// colours.
pub fn picture(r: &ShowPicture) -> Result<show_picture::Converted> {
    picture_in(r, r.colors)
}

/// `together`: a map's small pictures in the palettes they share, for each
/// number of them the map may leave.
pub fn together(r: &Together) -> Result<Vec<together::Way>> {
    let pictures = r
        .pictures
        .iter()
        .map(|p| picture_in(p, EVERY_COLOR))
        .collect::<Result<Vec<_>>>()?;
    together::ways(&pictures, &r.owners, &r.first, r.colors, r.most)
}

/// The colours fifteen bits have: a picture brought down to this many keeps
/// all of its own.
const EVERY_COLOR: usize = 1 << 15;

fn picture_in(r: &ShowPicture, colors: usize) -> Result<show_picture::Converted> {
    let drawn = rm2k_picture::picture(
        &picture::read_unkeyed(&r.file)?,
        &picture::read_rm2k(&r.file)?,
        r.use_transparent_color,
        r.top_trans,
    );
    let screens = show_picture::Screens {
        rm: r.rm_screen,
        console: r.screen,
    };
    let shown = show_picture::Shown {
        zoom: r.zoom,
        map_fixed: r.map_fixed,
        for_console: r.for_console,
        ..show_picture::Shown::PLAIN
    };
    show_picture::convert_shown(&drawn, r.x, r.y, screens, colors, shown)
}

/// `background`: the picture of a `ShowPicture` too big for the sprites,
/// as a 4bpp layer, and as a mode 7 texture if asked for; None if not even
/// cut to the screen do its tiles fit.
pub fn background(r: &Background) -> Result<Option<Layer>> {
    let drawn = rm2k_picture::picture(
        &picture::read_unkeyed(&r.file)?,
        &picture::read_rm2k(&r.file)?,
        r.use_transparent_color,
        0,
    );
    let (drawn, x, y) = match &r.under {
        None => (drawn, r.x, r.y),
        Some(under) => background::over_panorama(
            &drawn,
            &picture::read_unkeyed(under)?,
            r.x,
            r.y,
            r.rm_screen,
        ),
    };
    let screens = show_picture::Screens {
        rm: r.rm_screen,
        console: r.screen,
    };
    let room = background::Room {
        palettes: r.palettes,
        first_palette: r.first_palette,
        tiles: r.tiles,
        rows: r.rows,
        distance: adeleine::luma_distance,
        fed: r.fed,
    };
    let layer = background::convert(&drawn, x, y, screens, r.zoom, r.crop, r.for_console, room)?;
    Ok(layer.map(|l| {
        // The texture, if asked for and the layer leaves room for it.
        let texture = match r.mode7 {
            Some(m) if l.tile_count <= m.layer_tiles && l.rows <= m.layer_rows => {
                Some(mode7::texture(&l.pixels, l.columns, &l.colors, m.tiles))
            }
            _ => None,
        };
        Layer::of(l, texture)
    }))
}

/// `pieces`: a big picture with others over it, in one layer, or why not.
pub fn pieces(r: &Pieces) -> Result<PiecesAnswer> {
    let read = |over: &Over| -> Result<pieces::Placed> {
        Ok(pieces::Placed {
            picture: rm2k_picture::picture(
                &picture::read_unkeyed(&over.file)?,
                &picture::read_rm2k(&over.file)?,
                over.use_transparent_color,
                0,
            ),
            x: over.x,
            y: over.y,
        })
    };
    let backdrop = r.backdrop.iter().map(read).collect::<Result<Vec<_>>>()?;
    let numbers = r
        .numbers
        .iter()
        .map(|n| n.iter().map(read).collect::<Result<Vec<_>>>())
        .collect::<Result<Vec<_>>>()?;
    pieces::arrange(
        &backdrop,
        &numbers,
        show_picture::Screens {
            rm: r.rm_screen,
            console: r.screen,
        },
        pieces::Grant {
            palettes: r.palettes,
            first_palette: r.first_palette,
            tiles: r.tiles,
        },
    )
}

/// `backdrops`: battle backdrops, in quality and in the light fallback.
pub fn backdrops(r: &Backdrops) -> Result<Vec<BackdropAnswer>> {
    let g: scene::Geometry = r.scene.into();
    r.backdrops
        .iter()
        .map(|wanted| {
            let drawn = battle::backdrop(&wanted.file)?;
            Ok(BackdropAnswer {
                quality: wanted.quality.then(|| scene::backdrop(&drawn, &g)),
                light: match wanted.light {
                    true => Some(scene::light_backdrop(&drawn, &g)?),
                    false => None,
                },
            })
        })
        .collect()
}

/// `battlers`: battlers, turned by their hue, at the scene's scale.
pub fn battlers(r: &Battlers) -> Result<Vec<scene::Battler>> {
    let g: scene::Geometry = r.scene.into();
    r.battlers
        .iter()
        .map(|b| scene::battler(&battle::battler(&b.file, b.hue)?, &g))
        .collect()
}

/// `animations`: battle animations of the dump in `data`, in the box the
/// console draws them in; None for one of which nothing is drawn.
pub fn animations(data: &Path, r: &Animations) -> Result<Vec<Option<animation::Converted>>> {
    let g = animation::Geometry::from(r);
    let dump = Dump::open(data).map_err(|e| Bad::new(e.0))?;
    let all: Vec<Animation> = dump.section("animations").map_err(|e| Bad::new(e.0))?;
    let by_number: HashMap<i32, &Animation> = all.iter().map(|a| (a.id, a)).collect();
    let mut sheets: HashMap<PathBuf, rm2k_render::Picture> = HashMap::new();
    let mut answer = Vec::with_capacity(r.animations.len());
    for wanted in &r.animations {
        let anim = by_number.get(&wanted.number).ok_or_else(|| {
            Bad::new(format!(
                "{}: the dump has no animation {}",
                data.display(),
                wanted.number
            ))
        })?;
        if !sheets.contains_key(&wanted.sheet) {
            sheets.insert(wanted.sheet.clone(), picture::read_rm2k(&wanted.sheet)?);
        }
        answer.push(animation::convert(
            anim,
            &sheets[&wanted.sheet],
            wanted.global,
            &r.rooms,
            &g,
        ));
    }
    Ok(answer)
}
