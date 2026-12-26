//! The bank the slot screen and the pause menu share: the text that does
//! not depend on the save, drawn once; the loose glyphs the cartridge
//! writes numbers with; and the font precomposed for the bank's text
//! palette, which the cartridge composes names with. And apart from it, the
//! faces, each with its palette, which the cartridge uploads to a face slot
//! when a screen shows them —see `FACE_TILES` in `layout`—.
//!
//! It is a single bank and a single set of palettes, because the menu opens
//! the save screen: every variant is drawn before deduplicating, so every
//! block indexes the same tiles.

use crate::cells::{self, Bank, Color, Counts, BLACK, CELL, COLS};
use crate::fail::{Bad, Result};
use crate::game::{Game, Skin};
use crate::items::ink_colors;
use crate::layout::*;
use crate::message_window;
use crate::texts::{padded, NUMBER_GLYPHS};
use ditto::schema::State;
use rm2k_render::picture::Picture;
use rm2k_snes_text::font;
use std::collections::{BTreeMap, HashMap};
use voodoo::pack::Indices;

/// The pause menu's blocks, in the bank of the slot screen.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct MenuBlocks {
    /// `options[order][disabled]`: each command in white and, in the
    /// disabled palette, in gray.
    pub options: Vec<[Vec<u16>; 2]>,
    /// The two cells of each letter of the numbers, which the cartridge
    /// writes one per cell.
    pub glyphs: BTreeMap<char, Vec<u16>>,
    /// The currency term, after the gold.
    pub currency: Vec<u16>,
    /// The text of a party row that does not depend on the actor: one for
    /// the four rows and every actor.
    pub row: Vec<u16>,
    /// The experience term, loose like a glyph: sprites draw it.
    pub exp_term: Vec<u16>,
    /// The SP term, the same way: the actor choice draws it in sprites,
    /// and the pause menu in cells.
    pub sp_term: Vec<u16>,
    /// The pause menu's sign that its party goes on, the System's two
    /// arrows as four tiles —the up one's two, then the down one's—, which
    /// the cartridge draws in sprites with `arrow_colors`: see
    /// `MENU_ARROW_Y`. Their words say palette 0, which is not theirs: the
    /// sprite carries its own.
    pub arrows: Vec<u16>,
    /// The arrows' colours, transparent first: sprite palette 2 on the
    /// menu.
    pub arrow_colors: Vec<Color>,
}

/// The slot screen and the menu, cut.
#[derive(Debug, Clone, Default)]
pub struct Slots {
    pub tiles: Vec<Indices>,
    /// 0 the text's, 1 the disabled commands'.
    pub palettes: Vec<Vec<Color>>,
    /// The screen's title, `[loading, saving]`.
    pub headers: Vec<Vec<u16>>,
    /// `rows[slot][state]`: a whole row —0 empty, 1 full, 2 damaged—,
    /// with the face, name and level cells blank. The cursor is not in
    /// them: it is the System's, on BG1.
    pub rows: Vec<[Vec<u16>; 3]>,
    /// Each actor's face, an index into `face_art`: see [`faces`].
    pub faces: BTreeMap<i32, usize>,
    pub face_art: Vec<Face>,
    /// Each face a `ChangeActorFace` gives, an index into `face_art`, None
    /// for none: see [`actor_faces`].
    pub actor_face_art: Vec<Option<usize>>,
    /// How many face slots the slot screen has: the converter's, by the
    /// room its text leaves —see `slots_with_room`—. Up to
    /// `FACE_SLOTS_MAX`; the menu's are `MENU_FACE_SLOTS`.
    pub slot_faces: usize,
    pub menu: MenuBlocks,
    /// The colours the font takes in palette 0: what the cartridge's
    /// `tl_strip` composes names with —see `text_layer.s`—.
    pub ink: message_window::FontInk,
    /// How many of `tiles`, from the first, the menu and the actor choice
    /// show: their names are composed from the first even tile after
    /// these. All of them unless the bank went [`Order::MenuFirst`] or
    /// [`Order::Apart`].
    pub menu_tiles: usize,
    /// Where the slot screen composes its leaders' names: from the first
    /// even tile at or after `.0`, and up to `.1`, which is not taken.
    /// After the whole bank, up to its tilemap, unless it went
    /// [`Order::Apart`]: then over the menu's own text.
    pub slot_names: (usize, usize),
    /// The party's conditions where the rows say "Normal": see
    /// [`StateInks`].
    pub states: StateInks,
}

/// What the party panel needs to show a condition where its rows say
/// "Normal", as `DrawActorState`: its name and its colour.
///
/// **The colour goes in palette 1**, the disabled commands', which in every
/// game of the nine has five entries free or more; palette 0 is full in
/// some and the faces take the rest. A condition's name is composed in
/// white like any strip —`tl_strip`—, and the cartridge then gives each
/// glyph row the entry its ink says and the shadow palette 1's shadow, and
/// writes the cells with palette 1. RM2k draws the System colour's
/// gradient, some eight shades: here each colour gets **one entry**, the
/// mean of its rows weighted by how many of the font's pixels each has, as
/// the message window's ink —see `message_window::inks`—, and each row goes
/// to that entry or to the palette's nearest, whichever is nearer. When the
/// free entries run out, a colour gets none and its rows go to the nearest
/// ones; they are handed out first to the dead one, then to the ones that
/// outlive a battle —the only ones the party holds on the map unless a page
/// gives one— and then by number. A condition in System colour 0 keeps
/// palette 0 and its white.
#[derive(Debug, Clone, Default)]
pub struct StateInks {
    /// By LDB number from 0: each condition's name as the panel composes it
    /// —[`crate::texts::state_text`]—, empty for a number nobody has.
    pub names: Vec<String>,
    /// By LDB number from 0: its ink, an index into `inks`.
    pub ink: Vec<usize>,
    pub inks: Vec<StateInk>,
    /// The shadow's entry in palette 0, which the composed white has, and
    /// in palette 1, which the coloured one takes.
    pub shadow: u8,
    pub gray_shadow: u8,
}

/// One colour of the conditions: see [`StateInks`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StateInk {
    /// The System colour.
    pub color: i32,
    /// The palette the cells go in: 1, or 0 for colour 0.
    pub palette: u16,
    /// Each glyph row's entry in that palette.
    pub rows: Vec<u8>,
}

/// The conditions' inks for the slot bank whose palette 0 has the white
/// `rows` and `shadow` at those entries, adding what they need to
/// `gray`, palette 1: see [`StateInks`].
fn state_inks(
    game: &Game,
    skin: &Skin,
    rows: &[u8],
    shadow: u8,
    gray: &mut Vec<Color>,
) -> Result<StateInks> {
    let font = &game.font;
    let n = game.states.iter().map(|s| s.id).max().unwrap_or(0).max(0) as usize + 1;
    let mut names = vec![String::new(); n];
    for st in &game.states {
        if st.id >= 1 {
            names[st.id as usize] = crate::texts::state_text(font, &st.name);
        }
    }
    let (_, shadow_color) = ink_colors(skin, 0)?;
    if !gray.contains(&shadow_color) {
        if gray.len() >= 16 {
            return Err(Bad::new(
                "the disabled commands' palette has no room for the shadow the conditions' names take",
            ));
        }
        gray.push(shadow_color);
    }
    let gray_shadow = gray
        .iter()
        .rposition(|c| *c == shadow_color)
        .expect("pushed") as u8;
    // The order the entries are handed out in.
    let holdable = |st: &State| st.r#type.to_i32() == 1 && st.auto_release_prob == 0;
    let mut order: Vec<&State> = game.states.iter().filter(|s| s.id >= 1).collect();
    order.sort_by_key(|s| (s.id != 1, !holdable(s), s.id));
    let mut colors: Vec<i32> = Vec::new();
    for st in &order {
        if !names[st.id as usize].is_empty() && !colors.contains(&st.color) {
            colors.push(st.color);
        }
    }
    // How many of the font's pixels each row has, over its printable ASCII.
    let mut weight = [0u32; font::HEIGHT];
    for ch in (33u8..127).map(char::from) {
        for (_, py) in font.pixels(ch) {
            if py < font::HEIGHT {
                weight[py] += 1;
            }
        }
    }
    let total: u32 = weight.iter().sum::<u32>().max(1);
    let mut inks = Vec::new();
    for &color in &colors {
        if color == 0 {
            inks.push(StateInk {
                color,
                palette: 0,
                rows: rows.to_vec(),
            });
            continue;
        }
        let (ink_rows, _) = ink_colors(skin, color)?;
        let mean: Color = std::array::from_fn(|k| {
            let sum: u32 = ink_rows
                .iter()
                .zip(weight)
                .map(|(c, w)| c[k] as u32 * w)
                .sum();
            ((sum + total / 2) / total) as u8
        });
        if !gray.contains(&mean) && gray.len() < 16 {
            gray.push(mean);
        }
        let targets = ink_rows
            .iter()
            .map(|c| message_window::nearest(&gray[1..], *c))
            .collect();
        inks.push(StateInk {
            color,
            palette: 1,
            rows: targets,
        });
    }
    // A cartridge's tables need one, even with nothing to show.
    if inks.is_empty() {
        inks.push(StateInk {
            color: 0,
            palette: 0,
            rows: rows.to_vec(),
        });
    }
    let mut ink = vec![0; n];
    for st in &game.states {
        if st.id >= 1 {
            if let Some(k) = colors.iter().position(|&c| c == st.color) {
                ink[st.id as usize] = k;
            }
        }
    }
    if rows.contains(&shadow) {
        return Err(Bad::new(
            "a row of the white ink is the shadow's entry: the conditions' names cannot be recoloured",
        ));
    }
    Ok(StateInks {
        names,
        ink,
        inks,
        shadow,
        gray_shadow,
    })
}

/// The order the bank gathers its tiles in. The slot screen and the menu
/// upload it whole, and each composes its names in the tiles after it; but
/// the menu does not show the slot screen's headers and rows, so with
/// those last, it may compose over them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The text in the order it is drawn, and the faces after it: what the
    /// bank has always been, and what it stays while the names fit.
    Drawn,
    /// The menu's text and the faces first, and the slot screen's after:
    /// the menu's names then start where its own tiles end. Since
    /// 2026-10-03, for a `[text] letter_spacing` that leaves the bank short:
    /// spaced, the baked text takes more tiles and the names more columns.
    MenuFirst,
    /// What both screens show first —the glyphs and the faces—, then the
    /// menu's text, then the slot screen's: the menu composes over the slot
    /// screen's text and the free tiles, as with `MenuFirst`, and **the
    /// slot screen over the menu's text**. So the slot screen's text never
    /// takes a tile of the menu's, even one that is the same: it would be
    /// overwritten under it. Since 2026-10-20, for ABL's leaders written
    /// whole: four of them ask for 72 tiles, and after the bank there are
    /// some fifty.
    Apart,
}

/// What each layer drawn is, so the second pass knows where to cut it.
enum Kind {
    Header(usize),
    Row(usize, usize),
    Option(usize, usize),
    Glyph(char),
    Currency,
    MenuRow,
    ExpTerm,
    SpTerm,
}

/// The System's two arrows, `Window::Draw`'s —the up one right above the
/// down one—, drawn on a layer at the glyph cell, the up one on its row and
/// the down one on the next, in **their own colours**: the System's, the
/// fifteen most visible if there are more. With the palette, transparent
/// first.
fn arrow_layer(skin: &Skin) -> Result<(Picture, Vec<Color>)> {
    let (down_x, down_y) = rm2k_rules::system::ARROW_DOWN;
    let (x0, y0) = (down_x as i64, (down_y as usize - ARROW_HEIGHT) as i64);
    let system = &skin.picture;
    let mut order = Vec::new();
    let mut counts: HashMap<Color, u64> = HashMap::new();
    for y in 0..(2 * ARROW_HEIGHT) as i64 {
        for x in 0..ARROW_WIDTH as i64 {
            let p = system.get(x0 + x, y0 + y);
            if p[3] != 0 {
                let c = cells::rgb15(p);
                *counts.entry(c).or_insert_with(|| {
                    order.push(c);
                    0
                }) += 1;
            }
        }
    }
    let counted: Vec<(Color, u64)> = order.iter().map(|&c| (c, counts[&c])).collect();
    let mapping: HashMap<Color, Color> = if counted.len() <= 15 {
        counted.iter().map(|&(c, _)| (c, c)).collect()
    } else {
        let merged = adeleine::merge_least_visible(&counted, 15)?;
        order.iter().copied().zip(merged.mapping).collect()
    };
    let mut palette = vec![BLACK];
    for c in &order {
        let c = mapping[c];
        if !palette[1..].contains(&c) {
            palette.push(c);
        }
    }
    let mut image = cells::layer();
    let wide = |c: u8| (c << 3) | (c >> 2);
    for y in 0..2 * ARROW_HEIGHT {
        for x in 0..ARROW_WIDTH {
            let p = system.get(x0 + x as i64, y0 + y as i64);
            if p[3] == 0 {
                continue;
            }
            let c = mapping[&cells::rgb15(p)];
            let at = ((GLYPH_ROW * CELL + y) * image.width + GLYPH_COL * CELL + x) * 4;
            image.rgba[at..at + 4].copy_from_slice(&[wide(c[0]), wide(c[1]), wide(c[2]), 255]);
        }
    }
    Ok((image, palette))
}

/// The level term, like `Window_SaveFile::Refresh`: `lvl_short` padded to
/// two characters and in system colour 1. The number does not go here: the
/// cartridge composes it with glyphs, because it depends on the actor.
fn level_term(game: &Game, skin: &Skin, dest: &mut Picture, x: usize, y: usize) -> Result<()> {
    let term: String = game.term("lvl_short")?.chars().take(2).collect();
    skin.draw_line(dest, x as i64, y as i64, &padded(&term, 2), 1, &game.font);
    Ok(())
}

/// Fifteen colours for a face, and where each colour of the picture goes.
///
/// A face can have more colours than a 4bpp palette's fifteen. Index 0 is
/// the transparent one, and black goes there: over the screen's black
/// background it makes no difference and does not spend an entry.
///
/// The reduction is Adeleine's `merge_least_visible`, and not keeping the
/// fifteen most used: at 48x48 a face has a handful of skin tones covering
/// almost all of it and a dozen details of two or three pixels each —the
/// glint of an eye, the edge of a lock of hair—, and the fifteen most used
/// were fifteen variants of the same tone: the face came out flat.
///
/// The message window's faces do not come through here: there a black
/// pixel is a colour and not a hole —the map would show through—, see
/// `faces::palette`.
///
/// With `black` it does not come here either: a cartridge with the status
/// screen shows the same faces over a window, where RM2k's black is black
/// and only its colour key lets the window through. Then black is one more
/// of the fifteen, on the menu too, where nothing tells them apart.
fn face_palette(face: &Picture, black: bool) -> Result<(Vec<Color>, HashMap<Color, u8>)> {
    let mut used = Counts::default();
    for p in face.rgba.chunks_exact(4).filter(|p| p[3] != 0) {
        let color = cells::rgb15([p[0], p[1], p[2], p[3]]);
        if color != BLACK || black {
            used.add(color, 1);
        }
    }
    let (palette, dest): (Vec<Color>, Vec<(Color, Color)>) = if used.len() > 15 {
        let counts: Vec<([u8; 3], u64)> = used.in_order();
        let merged = adeleine::merge_least_visible(&counts, 15)?;
        let mut palette: Vec<Color> = merged.mapping.clone();
        palette.sort();
        palette.dedup();
        let dest = counts.iter().map(|(c, _)| *c).zip(merged.mapping).collect();
        (palette, dest)
    } else {
        let palette = used.by_use();
        let dest = used.in_order().iter().map(|(c, _)| (*c, *c)).collect();
        (palette, dest)
    };
    let mut colors = vec![BLACK];
    colors.extend(palette);
    let mut index = HashMap::from([(BLACK, 0u8)]);
    for (color, target) in dest {
        let at = colors[1..]
            .iter()
            .position(|c| *c == target)
            .expect("the target is in the palette");
        index.insert(color, at as u8 + 1);
    }
    Ok((colors, index))
}

/// A face as the cartridge uploads it to a face slot: its palette,
/// transparent first —sixteen entries at most—, and its `FACE_TILES` tiles
/// by rows, undeduplicated, which the slot's block points to in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Face {
    pub palette: Vec<Color>,
    pub tiles: Vec<Indices>,
}

/// The faces of `actors` —an actor without one has no entry—, each its
/// index in the list of different faces: two actors with the same picture
/// —Vampires Dawn's two Valnars— share it, and on screen they share a slot.
pub fn faces(
    game: &Game,
    actors: &[i32],
    black: bool,
) -> Result<(BTreeMap<i32, usize>, Vec<Face>)> {
    let mut of = BTreeMap::new();
    let mut art: Vec<Face> = Vec::new();
    for &actor in actors {
        if let Some(k) = face_art(&mut art, game.face(actor)?, black)? {
            of.insert(actor, k);
        }
    }
    Ok((of, art))
}

/// The faces a `ChangeActorFace` gives, `(actor, FaceSet, index)` in the
/// order the event compiler counts them, added to `art` after the
/// database's: each its index there, None for an empty FaceSet, which
/// leaves the actor without a face. A face the database already gives an
/// actor is not added twice.
pub fn actor_faces(
    game: &Game,
    art: &mut Vec<Face>,
    changes: &[(i32, String, i32)],
    black: bool,
) -> Result<Vec<Option<usize>>> {
    changes
        .iter()
        .map(|(_, name, index)| face_art(art, game.face_of(name, *index)?, black))
        .collect()
}

/// The place of `face` among `art`'s, added if it is a new one; None for no
/// face.
fn face_art(art: &mut Vec<Face>, face: Option<Picture>, black: bool) -> Result<Option<usize>> {
    let Some(face) = face else {
        return Ok(None);
    };
    let (palette, index) = face_palette(&face, black)?;
    let mut layer = cells::layer();
    layer.put(0, 0, &face);
    let mut tiles = Vec::with_capacity(FACE_TILES);
    for row in 0..FACE_CELLS {
        for col in 0..FACE_CELLS {
            tiles.push(cells::cut(&layer, col, row, &index)?);
        }
    }
    let face = Face { palette, tiles };
    Ok(Some(match art.iter().position(|f| *f == face) {
        Some(k) => k,
        None => {
            art.push(face);
            art.len() - 1
        }
    }))
}

impl Slots {
    /// Whether the bank fits its VRAM: see the VRAM checks.
    pub fn fits(&self) -> bool {
        self.tiles.len() <= SLOT_TILES_MAX
    }
}

/// The same, with the pause menu's options past the five of RM2k, as
/// commands 5 and on: the status and the order screens' —see `status`— and
/// then the custom menus', by their labels —see `custom_menu`—. **It does not check that the bank fits**: the caller
/// does, with [`Slots::fits`], trying the orders —see `slots_with_room` in
/// `convert`—, and needs the bank that was too big to say by how much. Nor
/// does it draw the faces, which do not depend on the order: see [`faces`].
pub fn slots_screen_with(
    game: &Game,
    skin: &Skin,
    slots: usize,
    order: Order,
    custom: &[String],
) -> Result<Slots> {
    let font = &game.font;
    let write = |dest: &mut Picture, x: usize, y: usize, text: &str, color: i32| {
        skin.draw_line(dest, x as i64, y as i64, text, color, font);
    };

    // First all the text layers, so the colours can be gathered at once.
    let mut layers: Vec<(Kind, Picture)> = Vec::new();
    for (mode, term) in ["load_game_message", "save_game_message"]
        .iter()
        .enumerate()
    {
        let mut image = cells::layer();
        write(&mut image, SLOT_X, HEADER_Y, &game.term(term)?, 0);
        layers.push((Kind::Header(mode), image));
    }
    let file = game.term("file")?;
    for number in 0..slots {
        for state in 0..3 {
            let mut image = cells::layer();
            let y = SLOT_Y + number * SLOT_STEP;
            // The term, and the number half a space after it in two places,
            // `"%2d"`: `Window_SaveFile::Refresh`. The slot cursor's width
            // counts on it.
            write(&mut image, SLOT_X, y + 2, &file, 0);
            let number_x = SLOT_X + font.width(&file) + font.width(" ") / 2;
            write(&mut image, number_x, y + 2, &format!("{:2}", number + 1), 0);
            match state {
                0 => write(&mut image, SLOT_X, y + 2 + LINE, EMPTY, 0),
                // A save whose checksum does not add up: where the leader's
                // name would go, as EasyRPG's `Window_SaveFile` writes its
                // "Savegame corrupted". In the text's colour and not in its
                // knockout one, which would add a gradient to palette 0.
                2 => write(&mut image, SLOT_X, y + 2 + LINE, DAMAGED, 0),
                // The level and HP terms go in the row: they are the same
                // for everyone, and a slot without a save does not show
                // them.
                _ => {
                    level_term(game, skin, &mut image, SLOT_X, y + 2 + 2 * LINE)?;
                    let hp: String = game.term("hp_short")?.chars().take(2).collect();
                    skin.draw_line(
                        &mut image,
                        HP_X as i64,
                        (y + 2 + 2 * LINE) as i64,
                        &padded(&hp, 2),
                        1,
                        &game.font,
                    );
                }
            }
            layers.push((Kind::Row(number, state), image));
        }
    }
    // The pause menu's, in the same bank. Each on the topmost row it gets:
    // the blocks work on any other because they are aligned.
    let menu_terms = [
        "command_item",
        "command_skill",
        "menu_equipment",
        "menu_save",
        "menu_quit",
    ];
    let mut labels: Vec<String> = menu_terms
        .iter()
        .map(|t| game.term(t))
        .collect::<Result<_>>()?;
    labels.extend(custom.iter().cloned());
    for (option, text) in labels.iter().enumerate() {
        for disabled in 0..2 {
            let mut image = cells::layer();
            let color = if disabled == 1 { 3 } else { 0 };
            // On the first row: a block works on any row, because they are
            // aligned, and the custom ones are drawn at any.
            write(&mut image, MENU_OPT_COL * CELL, MENU_OPT_Y + 2, text, color);
            layers.push((Kind::Option(option, disabled), image));
        }
    }
    for letter in NUMBER_GLYPHS.chars() {
        let mut image = cells::layer();
        write(
            &mut image,
            GLYPH_COL * CELL + GLYPH_DX,
            GLYPH_ROW * CELL + GLYPH_DY,
            &letter.to_string(),
            0,
        );
        layers.push((Kind::Glyph(letter), image));
    }
    let term = game.term("gold")?;
    let (currency_col, currency_cols) = menu_currency(game.font.width(&term));
    let mut image = cells::layer();
    write(&mut image, currency_col * CELL, MENU_GOLD_Y + 2, &term, 1);
    layers.push((Kind::Currency, image));
    // The text of a party row that **does not depend on the actor**: the
    // level term, the status and the HP term. The name, the level number,
    // the maximum and the current HP are composed by the cartridge.
    let mut image = cells::layer();
    level_term(game, skin, &mut image, MENU_TEXT_X, 2 + LINE)?;
    write(
        &mut image,
        MENU_TEXT_X + MENU_STATUS_DX,
        2 + LINE,
        &game.term("normal_status")?,
        0,
    );
    write(
        &mut image,
        MENU_TEXT_X,
        2 + 2 * LINE,
        &game.term("hp_short")?,
        1,
    );
    layers.push((Kind::MenuRow, image));
    // The experience term: up to two letters, the twelve pixels
    // `DrawActorExp` leaves it before the digits.
    let mut image = cells::layer();
    let exp: String = game.term("exp_short")?.chars().take(2).collect();
    write(
        &mut image,
        GLYPH_COL * CELL,
        GLYPH_ROW * CELL + GLYPH_DY,
        &exp,
        1,
    );
    layers.push((Kind::ExpTerm, image));
    // And the SP's, `sp_short`, which the actor choice writes under the HP
    // —see `MENU_SP_X`—: up to two letters too.
    let mut image = cells::layer();
    let sp: String = game.term("sp_short")?.chars().take(2).collect();
    write(
        &mut image,
        GLYPH_COL * CELL,
        GLYPH_ROW * CELL + GLYPH_DY,
        &sp,
        1,
    );
    layers.push((Kind::SpTerm, image));

    // The disabled commands go in **their own palette**, number 1: system
    // colour 3 is a gradient that, added to the text's, does not fit in a
    // 4bpp palette. It costs the menu's faces one palette.
    let mut seen = Counts::default();
    let mut seen_gray = Counts::default();
    for (kind, image) in &layers {
        match kind {
            Kind::Option(_, 1) => seen_gray.add_picture(image),
            _ => seen.add_picture(image),
        }
    }
    // And every row of the white ink and its shadow, which the composed
    // names paint even if no baked text uses them all.
    let (ink_rows, ink_shadow) = ink_colors(skin, 0)?;
    for &color in ink_rows.iter().chain([&ink_shadow]) {
        seen.add(color, 1);
    }
    for (count, what) in [
        (seen.len(), "the text of the slots and the menu"),
        (seen_gray.len(), "the disabled commands"),
    ] {
        if count > 15 {
            return Err(Bad::new(format!(
                "{what} uses {count} colours and 4bpp fits 15"
            )));
        }
    }
    let mut palette = vec![BLACK];
    palette.extend(seen.by_use());
    let index = cells::index_of(&palette);
    let at = |color: &Color| palette.iter().position(|c| c == color).expect("seen") as u8;
    let rows: Vec<u8> = ink_rows.iter().map(at).collect();
    let ink = message_window::FontInk {
        rows: rows.clone(),
        shadow: at(&ink_shadow),
    };
    debug_assert_eq!(rows.len(), font::HEIGHT);
    let mut gray_palette = vec![BLACK];
    gray_palette.extend(seen_gray.by_use());
    let gray_index = cells::index_of(&gray_palette);
    // The conditions' colours after the gray's own, which the disabled
    // commands' tiles do not index.
    let states = state_inks(game, skin, &rows, at(&ink_shadow), &mut gray_palette)?;

    let mut bank = Bank::default();
    let mut out = Slots {
        headers: vec![Vec::new(); 2],
        rows: vec![Default::default(); slots],
        menu: MenuBlocks {
            options: vec![Default::default(); MENU_OPTIONS + custom.len()],
            ..Default::default()
        },
        ..Default::default()
    };
    // Every block takes a tile of the bank flipped when it is one: since
    // 2026-10-14, when ABL with every map was three tiles short for the
    // slot screen's names. **But the loose glyphs and the experience and
    // SP terms**, which `menu_exp_paint` and `menu_sp_build` also draw as
    // sprites and pass only the tile's number on to the OAM: a flip there
    // would draw the tile unflipped.
    let place = |kind: &Kind, image: &Picture, bank: &mut Bank, out: &mut Slots| -> Result<()> {
        let mirror = !matches!(kind, Kind::Glyph(_) | Kind::ExpTerm | Kind::SpTerm);
        let mut block =
            |row0: usize, rows: usize, index, col0: usize, cols: usize, palette: u16| {
                cells::cell_block(image, row0, rows, bank, index, col0, cols, palette, mirror)
            };
        match kind {
            Kind::Option(option, disabled) => {
                let (idx, pal) = if *disabled == 1 {
                    (&gray_index, 1)
                } else {
                    (&index, 0)
                };
                out.menu.options[*option][*disabled] =
                    block(MENU_OPT_Y / CELL, 2, idx, MENU_OPT_COL, MENU_OPT_COLS, pal)?;
            }
            Kind::Glyph(letter) => {
                let cells = block(GLYPH_ROW, 2, &index, GLYPH_COL, 1, 0)?;
                out.menu.glyphs.insert(*letter, cells);
            }
            Kind::Currency => {
                out.menu.currency = block(
                    MENU_GOLD_Y / CELL,
                    2,
                    &index,
                    currency_col,
                    currency_cols,
                    0,
                )?
            }
            Kind::MenuRow => {
                out.menu.row = block(
                    0,
                    MENU_ACTOR_ROWS,
                    &index,
                    MENU_ACTOR_COL,
                    MENU_ACTOR_COLS,
                    0,
                )?
            }
            Kind::ExpTerm => {
                out.menu.exp_term = block(GLYPH_ROW, 2, &index, GLYPH_COL, MENU_EXP_TERM_CELLS, 0)?
            }
            Kind::SpTerm => {
                out.menu.sp_term = block(GLYPH_ROW, 2, &index, GLYPH_COL, MENU_SP_TERM_CELLS, 0)?
            }
            Kind::Header(mode) => {
                out.headers[*mode] = block(HEADER_Y / CELL, HEADER_ROWS, &index, 0, COLS, 0)?
            }
            Kind::Row(number, state) => {
                let row0 = (SLOT_Y + number * SLOT_STEP) / CELL;
                out.rows[*number][*state] = block(row0, SLOT_ROWS, &index, 0, COLS, 0)?;
            }
        }
        Ok(())
    };
    let slot_only = |kind: &Kind| matches!(kind, Kind::Header(_) | Kind::Row(..));
    let both = |kind: &Kind| matches!(kind, Kind::Glyph(_));
    // `before` goes ahead of the arrows, `menu_text` and `after` behind them.
    let (before, menu_text, after): (Vec<_>, Vec<_>, Vec<_>) = match order {
        Order::Drawn => (layers.iter().collect(), Vec::new(), Vec::new()),
        Order::MenuFirst => {
            let (menu, slot) = layers.iter().partition(|(kind, _)| !slot_only(kind));
            (menu, Vec::new(), slot)
        }
        Order::Apart => {
            let (shared, rest): (Vec<_>, Vec<_>) = layers.iter().partition(|(kind, _)| both(kind));
            let (slot, menu) = rest.into_iter().partition(|(kind, _)| slot_only(kind));
            (shared, menu, slot)
        }
    };
    for (kind, image) in before {
        place(kind, image, &mut bank, &mut out)?;
    }
    // The menu's arrows, ahead of the menu's text: only the menu shows
    // them, and with any order nobody composes over what comes before
    // them. Unflipped, because they go to the OAM like the glyphs. The
    // faces came right after them until 2026-12-14.
    let (arrows, arrow_colors) = arrow_layer(skin)?;
    out.menu.arrows = cells::cell_block(
        &arrows,
        GLYPH_ROW,
        2,
        &mut bank,
        &cells::index_of(&arrow_colors),
        GLYPH_COL,
        ARROW_WIDTH / CELL,
        0,
        false,
    )?;
    out.menu.arrow_colors = arrow_colors;

    let palettes = vec![palette, gray_palette];
    let menu_text_first = bank.len();
    for (kind, image) in menu_text {
        place(kind, image, &mut bank, &mut out)?;
    }
    out.menu_tiles = bank.len();
    if order == Order::Apart {
        bank.forget_from(menu_text_first);
    }
    for (kind, image) in after {
        place(kind, image, &mut bank, &mut out)?;
    }
    out.slot_names = match order {
        Order::Apart => (menu_text_first, out.menu_tiles),
        Order::Drawn | Order::MenuFirst => (bank.len(), SLOT_TILES_MAX),
    };
    out.tiles = bank.tiles;
    out.palettes = palettes;
    out.ink = ink;
    out.states = states;
    Ok(out)
}

#[cfg(test)]
mod face_tests {
    use super::*;

    /// A black pixel and one the colour key leaves out are the same hole
    /// over the menu's black, and not over the status screen's window.
    #[test]
    fn black_is_a_colour_where_a_window_is_behind_the_face() {
        let mut face = Picture::transparent(FACE, FACE);
        face.rgba[..4].copy_from_slice(&[0, 0, 0, 255]);
        face.rgba[4..8].copy_from_slice(&[255, 255, 255, 255]);
        let row = |black: bool| {
            let mut art = Vec::new();
            face_art(&mut art, Some(face.clone()), black).unwrap();
            let face = art.remove(0);
            let drawn: Vec<Color> = face.tiles[0][0][..2]
                .iter()
                .map(|&i| face.palette[i as usize])
                .collect();
            (face.tiles[0][0], face.palette.len(), drawn)
        };
        let (hole, colors, _) = row(false);
        assert_eq!((hole[0], hole[2], colors), (0, 0, 2));
        let (black, colors, drawn) = row(true);
        assert!(black[0] != 0 && black[2] == 0);
        assert_eq!((colors, drawn), (3, vec![BLACK, [31; 3]]));
    }
}
