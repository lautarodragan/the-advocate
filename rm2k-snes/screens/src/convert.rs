//! A cartridge's screens, whole: what the conversion asks for once per
//! cartridge, and what it answers.

use crate::answer;
use crate::borders::{self, compact_shop, compact_target};
use crate::cells::CELL;
use crate::checks::{items_border_first, Vram, ITEM_MORE_PAIRS, TEXT_POOL_PAIRS};
use crate::end_game;
use crate::fail::{Bad, Result};
use crate::fit;
use crate::game::Game;
use crate::items;
use crate::layout::{self, *};
use crate::message_window;
use crate::render;
use crate::slots;
use crate::status;
use crate::texts::{self, item_text, split_description};
use crate::title;
use serde_json::Value;

/// What the cartridge decided that the screens depend on.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// How many save slots there are.
    pub slots: usize,
    /// The actors that can be in the party: their faces go in the bank,
    /// and their names have to fit in what it leaves free.
    pub actors: Vec<i32>,
    /// The items the cartridge knows, in its order: their names and
    /// descriptions go as text.
    pub items: Vec<i32>,
    /// Whether the cartridge has a title screen.
    pub title: bool,
    /// Where what follows the message window starts in colour memory.
    pub cgram_reserved: usize,
    /// The Latin-1 letters the message boxes draw, in the order of their
    /// indices after the console's 96 glyphs: the event compiler's
    /// `messages.letters`. Their glyphs go into the message window's
    /// tables, and the text screens reach them too —see
    /// `texts::ScreenLetters`—.
    pub letters: Vec<char>,
    /// The Latin-1 letters the converter found in the texts the screens
    /// compose at run time, `screen_letters`: the database's names, items,
    /// skills, enemies, conditions and terms. None, the screens write their
    /// stand-ins, as they did until 2026-11-22.
    pub screen_letters: Vec<char>,
    pub vram: Vram,
    /// The custom menus the project declares, by name, each its file as
    /// JSON, in the order the cartridge numbers them; and what the
    /// cartridge decided they need —see `custom_menu`—.
    pub menus: Vec<(String, Value)>,
    pub menu_context: crate::custom_menu::Context,
    /// The glyph rows the message window's text takes an entry each for,
    /// the same in every System the cartridge switches between, or None if
    /// it never switches: see `message_window::TextRows`. The `window`
    /// stage answers it.
    pub text_rows: Option<message_window::TextRows>,
    /// Every name a `ChangeHeroName` of the game gives, as (actor, name), in
    /// the order the event compiler counts them: each is one more row of the
    /// actors' text, which the menu and the slot screen show when the actor
    /// carries it. See the runtime's `actor_names.s`.
    pub names: Vec<(i32, String)>,
    /// The actors the player names, with the name screen: none, and the
    /// cartridge does not carry it.
    pub typed: Vec<i32>,
    /// Every face a `ChangeActorFace` of the game gives, as (actor, FaceSet,
    /// index), in the order the event compiler counts them: each is in ROM
    /// with the database's, and the menu and the slot screen show it when
    /// the actor carries it. See the runtime's `actor_faces.s`.
    pub actor_faces: Vec<(i32, String, i32)>,
    /// Whether the cartridge carries the debug screen —the project's
    /// `[debug] debug_screen`—: its windows and names, which START opens
    /// from the map. See `debug_screen`.
    pub debug: bool,
    /// The cartridge's maps in the order of its table, its RM2k id and its
    /// name in the map tree: the debug screen's state's page shows the
    /// one the hero is on. Empty without `debug`.
    pub maps: Vec<(i32, String)>,
    /// The menu's bank puts the slot screen's text last even when the
    /// text in the order it is drawn fits —[`slots::Order::MenuFirst`] at
    /// least—: the converter's `--slot-text-last`, so a cartridge that
    /// lints the runtime assembles the branch a full bank takes. Nothing
    /// that is played carries it.
    pub slot_text_last: bool,
    /// The pause menu's status and order commands, none by default: see
    /// `status`.
    pub commands: crate::status::Commands,
}

/// The cartridge's one font table, colour-free —see
/// `message_window::font_prerender`—, as `font_bytes_with`' rows: the console's
/// 96 glyphs, then what the text screens draw after them
/// —`items::glyphs_after`: `TL_FIGURE`'s blank and the ExFont icons'
/// halves—, then `letters.all`, the Latin-1 the message boxes draw and,
/// after them, the letters only the text screens write. A box names its
/// letter k as glyph 96 + k, and the message composer moves it to
/// `letters.at` + k; a screen names it as `letters.at` + k plus 32.
///
/// Until 2026-11-20 each writer had its own table, coloured for it, and
/// the boxes' and the screens' differed from glyph 96 on.
pub fn font_glyphs(game: &Game, letters: &texts::ScreenLetters) -> Result<Vec<u8>> {
    let (_, mut all) = items::glyphs_after(
        &game.font,
        &texts::screen_icons(game),
        !letters.screens.is_empty(),
    )?;
    if rm2k_snes_text::font::CONSOLE_GLYPHS + all.len() != letters.at {
        return Err(Bad::new(format!(
            "the screens' letters start at glyph {} and the font puts them at {}",
            letters.at,
            rm2k_snes_text::font::CONSOLE_GLYPHS + all.len()
        )));
    }
    all.extend(&letters.all);
    // A glyph's number is a byte: the composers multiply it.
    let glyphs = rm2k_snes_text::font::CONSOLE_GLYPHS + all.len();
    if glyphs > 256 {
        return Err(Bad::new(format!(
            "the font carries {glyphs} glyphs —{} letters, {} glyphs for the screens before them— \
             and a byte names 256",
            letters.all.len(),
            letters.at - rm2k_snes_text::font::CONSOLE_GLYPHS
        )));
    }
    message_window::font_bytes_with(&game.font, &all)
}

/// The conditions as the party panel and the skills screen show them —see
/// [`slots::StateInks`]—, with each ink's colour as the skills screen
/// uploads it: the System colour's twelve rows and its shadow, in the text
/// screens' layout.
fn states(skin: &crate::game::Skin, states: &slots::StateInks) -> Result<answer::States> {
    let mut inks = Vec::new();
    for ink in &states.inks {
        let (rows, shadow) = crate::items::ink_colors(skin, ink.color)?;
        let cgram: Vec<u16> = rows
            .iter()
            .chain([&shadow])
            .map(|&c| crate::message_window::cgram_word(c))
            .collect();
        inks.push(answer::StateInk {
            palette: ink.palette,
            rows: ink.rows.clone(),
            cgram,
        });
    }
    Ok(answer::States {
        names: states.names.clone(),
        ink: states.ink.clone(),
        inks,
        shadow: states.shadow,
        gray_shadow: states.gray_shadow,
    })
}

/// The pairs of tiles a strip takes: as many columns as its letters reach,
/// from one pixel into its first cell. It is `tl_strip`'s count.
fn strip_tiles(game: &Game, stored: &str, cells: usize) -> usize {
    let text = texts::strip_text(&game.font, stored, cells);
    let width = SCR_TEXT_X + game.font.width(&text);
    if text.is_empty() {
        0
    } else {
        2 * width.div_ceil(crate::cells::CELL)
    }
}

/// The widest name the player can type: the name screen's twelve letters,
/// all of them the widest its keyboard has.
fn widest_name(game: &Game) -> String {
    let widest = crate::name_screen::keys()
        .into_iter()
        .filter(|&c| c != 0)
        .map(char::from)
        .max_by_key(|&c| game.font.advance(c))
        .unwrap_or(' ');
    widest.to_string().repeat(NM_LETTERS)
}

/// The tiles a condition's strip takes, moved a pixel right of a strip's
/// start: `menu_state_paint`'s count.
fn state_tiles(game: &Game, text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        let width = SCR_TEXT_X + MENU_STATE_SHIFT + game.font.width(text);
        2 * width.div_ceil(crate::cells::CELL)
    }
}

/// The tiles the menu's names can take, counted from its first even tile
/// after `tiles` up to its lowest face slot.
fn free_after(tiles: usize) -> usize {
    MENU_FACES_FLOOR.saturating_sub(tiles.div_ceil(2) * 2)
}

/// What the names the menu, the actor choice and the slot screen compose
/// ask for at most: the menu with the four longest names and the actor
/// choice's longest medicine over it, and a save in every slot with the
/// longest leader. `(party, medicine, slots)`.
///
/// Until 2026-10-03 the names went one letter per cell, from glyphs in the
/// bank: what cost was the letters, once. Composed, each name shown takes
/// tiles of its own.
fn strips_asked(
    game: &Game,
    request: &Request,
    medicines: &[(i32, String)],
) -> Result<(usize, usize, usize)> {
    let mut names: Vec<usize> = Vec::new();
    let mut leaders = 0;
    for &actor in &request.actors {
        let stored = texts::name_text(game, actor, MENU_NAME_COLS)?;
        names.push(strip_tiles(game, &stored, MENU_NAME_COLS));
        leaders = leaders.max(strip_tiles(game, &stored, NAME_COLS));
        // One the player names can be as long as the name screen lets.
        if request.typed.contains(&actor) {
            let longest = widest_name(game);
            let last = names.len() - 1;
            names[last] = names[last].max(strip_tiles(game, &longest, MENU_NAME_COLS));
            leaders = leaders.max(strip_tiles(game, &longest, NAME_COLS));
        }
    }
    names.sort_unstable_by(|a, b| b.cmp(a));
    // And the conditions, where the rows say Normal: a strip per distinct
    // one shown, which the cartridge keeps while the screen is up —see
    // `menu_state_paint`—, so the four longest. Only the ones the party
    // can hold on the map: the dead one and the ones that outlive a battle
    // —one a page gives on the map that finds no room shows nothing—.
    let mut states: Vec<usize> = game
        .states
        .iter()
        .filter(|st| st.id == 1 || (st.r#type.to_i32() == 1 && st.auto_release_prob == 0))
        .map(|st| state_tiles(game, &texts::state_text(&game.font, &st.name)))
        .collect();
    states.sort_unstable_by(|a, b| b.cmp(a));
    let party: usize = names.iter().take(MENU_PARTY_ROWS).sum::<usize>()
        + states.iter().take(MENU_PARTY_ROWS).sum::<usize>();
    // The actor choice's line on top: a medicine's name, or a skill's the
    // map can use —the skills screen opens it too—.
    let mut on_top: Vec<String> = medicines
        .iter()
        .map(|&(n, _)| texts::target_name(game, n))
        .collect::<Result<_>>()?;
    for (&id, skill) in &game.skills {
        if rm2k_rules::skill::usable_on_the_map(skill, &game.states) {
            on_top.push(crate::skills::target_name(game, id)?);
        }
    }
    let medicine = on_top
        .iter()
        .map(|stored| strip_tiles(game, stored, TARGET_NAME_WIDTH))
        .max()
        .unwrap_or(0);
    Ok((party, medicine, request.slots * leaders))
}

/// The tiles the slot screen's names can take: whole pairs, from the first
/// even tile of the bank's `slot_names`.
fn slot_free(bank: &slots::Slots) -> usize {
    let (first, end) = bank.slot_names;
    end.saturating_sub(first.div_ceil(2) * 2)
}

/// How many face slots the slot screen can have in `bank`, with its
/// leaders' names asking for `names` tiles, and up to `wanted`: what is
/// left between the last tile it shows or composes and the bank's top, a
/// slot per `FACE_TILES`. With each screen's text apart its names go over
/// the menu's text and what is left starts at the bank's end; otherwise
/// they go after the bank, and it starts after them.
fn slot_face_room(bank: &slots::Slots, names: usize, wanted: usize) -> usize {
    let used = if bank.slot_names.1 < SLOT_TILES_MAX {
        bank.tiles.len()
    } else {
        bank.slot_names.0.div_ceil(2) * 2 + names
    };
    (SLOT_TILES_MAX.saturating_sub(used) / FACE_TILES).min(wanted)
}

/// The slot screen and the menu's bank, in the order that leaves room for
/// their composed names and the slot screen's faces: as they are drawn; if
/// that does not, with the slot screen's text last; and if that does not
/// either, with each screen's text apart, so the slot screen composes over
/// the menu's —see [`slots::Order`]—. What the error says is what is
/// missing in the last.
///
/// **No face is left out**, since 2026-12-14 (taro's): the faces are not in
/// the bank but in face slots each screen uploads when it shows them —see
/// `FACE_TILES` in `layout`—. The menu's four slots are always there, under
/// the bank's top, and its names stop below them; the slot screen gets as
/// many as the room its text and names leave, up to one per different face
/// and to `FACE_SLOTS_MAX`, which the palettes set: an order that gives it
/// more is taken over an earlier one. It needs `FACES_MAX` at least, a
/// save's. Until then the bank held one face per possible member and they
/// were left out, the last actor's first, when it did not fit: Vampires
/// Dawn lost its story's Valnar, the boy and Alaine, and Dooms 2 its Junes.
/// The second thing returned is how many slots the slot screen has.
fn slots_with_room(
    game: &Game,
    skin: &crate::game::Skin,
    request: &Request,
    medicines: &[(i32, String)],
    custom: &[String],
    faces: usize,
) -> Result<(slots::Slots, String)> {
    let asked = strips_asked(game, request, medicines)?;
    let (party, medicine, slot_names) = asked;
    let wanted = faces.min(FACE_SLOTS_MAX);
    let needed = wanted.min(FACES_MAX);
    let build = |order| slots::slots_screen_with(game, skin, request.slots, order, custom);
    // How many slots the slot screen gets with `bank`, if the names fit.
    let room = |bank: &slots::Slots| -> Option<usize> {
        let menu = party + medicine <= free_after(bank.menu_tiles);
        let k = slot_face_room(bank, slot_names, wanted);
        (bank.fits() && menu && slot_names <= slot_free(bank) && k >= needed).then_some(k)
    };
    let mut orders = vec![
        (slots::Order::MenuFirst, ", the slot screen's text last"),
        (slots::Order::Apart, ", each screen's text apart"),
    ];
    if !request.slot_text_last {
        orders.insert(0, (slots::Order::Drawn, ""));
    }
    let mut best: Option<(slots::Slots, &str, usize)> = None;
    let mut last = None;
    for (order, said) in orders {
        let bank = build(order)?;
        if request.slot_text_last
            && order == slots::Order::MenuFirst
            && bank.menu_tiles == bank.tiles.len()
        {
            return Err(Bad::new(
                "the slot screen's text was asked to go last, and no tile of it was left past \
                 the menu's: the branch the knob is for would not be assembled",
            ));
        }
        match room(&bank) {
            Some(k) if best.as_ref().is_none_or(|(_, _, b)| k > *b) => {
                let done = k == wanted;
                best = Some((bank, said, k));
                if done {
                    break;
                }
            }
            Some(_) => {}
            None => last = Some(bank),
        }
    }
    let Some((mut bank, order, k)) = best else {
        let bank = last.expect("an order was tried");
        let tiles = bank.tiles.len();
        let menu_free = free_after(bank.menu_tiles);
        let slot_free = slot_free(&bank);
        return Err(Bad::new(format!(
            "the menu's bank has no room for the composed names and the faces, even with each \
             screen's text apart: the menu shows {} tiles and leaves {menu_free} free up to its \
             face slots, and its names can ask for {}: {party} the party's and {medicine} a \
             medicine's; the bank is {tiles} tiles of {SLOT_TILES_MAX}, the slot screen leaves \
             {slot_free} of the menu's text for its leaders, who can ask for {slot_names}, and \
             it needs {needed} face slots of {FACE_TILES} tiles",
            bank.menu_tiles,
            party + medicine,
        )));
    };
    // The slot screen's names stop below its lowest slot.
    if k > 0 {
        bank.slot_names.1 = bank.slot_names.1.min(face_slot_tile(k - 1));
    }
    bank.slot_faces = k;
    let tiles = bank.tiles.len();
    let said = format!(
        "  menu bank: {tiles} tiles of {SLOT_TILES_MAX}{order}; the composed names ask for {} of \
         the {} the menu leaves and {slot_names} of the {} the slot screen does; face slots: \
         {MENU_FACE_SLOTS} on the menu and {k} on the slot screen, for {faces} different faces",
        party + medicine,
        free_after(bank.menu_tiles),
        slot_free(&bank),
    );
    Ok((bank, said))
}

/// What a place leaves out of the names it writes in counted cells: for
/// each name it cuts, the name, the pixels it takes and what shows. The
/// console cuts what does not fit and says nothing, so it is the converter
/// that names them. A warning and not an error, as with the other things a
/// cartridge carries less of than the game: the screen still works.
///
/// Since 2026-10-03: with `[text] letter_spacing` above 0 every name grows,
/// and which ones stop fitting depends on the knob.
pub fn cut_names(
    font: &rm2k_snes_text::font::Font,
    place: &str,
    room: &str,
    cut: &[(String, String)],
) -> Option<String> {
    if cut.is_empty() {
        return None;
    }
    let names: Vec<String> = cut
        .iter()
        .map(|(full, shown)| format!("{full:?} {} px, shows {shown:?}", font.width(full)))
        .collect();
    Some(format!(
        "  WARNING, {} {place} don't fit in {room} and are cut: {}",
        cut.len(),
        names.join("; ")
    ))
}

/// The names the menu, the actor choice, the slot screen and the
/// equipment screen write in counted cells, and which of them are cut.
fn names_in_cells(
    game: &Game,
    request: &Request,
    medicines: &[(i32, String)],
) -> Result<Vec<String>> {
    let font = &game.font;
    let mut says = Vec::new();
    let mut actor_names = Vec::new();
    for &actor in &request.actors {
        actor_names.push(item_text(&game.actor_name(actor)?, usize::MAX));
    }
    for (place, cells) in [
        ("actor names in the menu", MENU_NAME_COLS),
        ("leader names in the slot screen", NAME_COLS),
    ] {
        let cut: Vec<(String, String)> = actor_names
            .iter()
            .map(|name| {
                (
                    name.clone(),
                    texts::strip_text(font, &texts::padded(name, cells), cells),
                )
            })
            .filter(|(name, shown)| shown != name.trim_end())
            .collect();
        says.extend(cut_names(
            font,
            place,
            &format!("{cells} cells ({} px)", 8 * cells),
            &cut,
        ));
    }
    // The actor choice's line on top: a name has the room before the term,
    // right-aligned to the count.
    let mut cut = Vec::new();
    for (n, name) in medicines {
        let shown = texts::strip_text(font, &texts::target_name(game, *n)?, TARGET_NAME_WIDTH);
        let whole = item_text(name, usize::MAX);
        if shown != whole.trim_end() {
            cut.push((whole, shown));
        }
    }
    let room = crate::borders::target_name_room(game, TI_TERM_OWNED)?;
    says.extend(cut_names(
        font,
        "medicine names in the actor choice",
        &format!("the {room} px before {:?}", game.term(TI_TERM_OWNED)?),
        &cut,
    ));
    let mut cut = Vec::new();
    for &n in &request.items {
        let kind = game.item(n)?.r#type.to_i32();
        // RM2k's weapon, shield, armor, helmet and accessory: what an
        // equipment slot shows.
        if !(1..=5).contains(&kind) {
            continue;
        }
        let name = item_text(&game.item_name(n)?, usize::MAX);
        let shown = texts::fit_cells(font, &item_text(&name, ITEM_NAME_WIDTH), EQ_SLOT_NAME_WIDTH);
        if shown != name {
            cut.push((name, shown));
        }
    }
    says.extend(cut_names(
        font,
        "equipment names in the equipment screen",
        &format!("{EQ_SLOT_NAME_WIDTH} cells ({} px)", 8 * EQ_SLOT_NAME_WIDTH),
        &cut,
    ));
    Ok(says)
}

/// What the shop's busiest lists ask of the text layer's pool of pairs of
/// tiles —see `rm2k_snes_text::cells`—: buying and selling, with the
/// widest names of the items the cartridge knows in every row, the widest
/// description over them, and every count and the gold at their widest.
/// An upper bound: a shop sells a few, and a party owns what it owns.
fn shop_pairs(game: &Game, skin: &crate::game::Skin, request: &Request) -> Result<usize> {
    let font = &game.font;
    let mut by_name: Vec<(usize, i32)> = Vec::new();
    let mut widest_description = (0, None);
    for &n in &request.items {
        let name = item_text(&game.item_name(n)?, ITEM_NAME_WIDTH);
        by_name.push((font.width(&name), n));
        let description: usize = split_description(font, &game.item_description(n)?)
            .iter()
            .map(|l| font.width(l))
            .sum();
        widest_description = widest_description.max((description, Some(n)));
    }
    by_name.sort_by(|a, b| b.cmp(a));
    let mut most = 0;
    for (mode, rows) in [(TI_BUY, TI_LIST_ROWS_BUY), (TI_SELL, TI_LIST_ROWS_SALE)] {
        let mut list: Vec<i32> = widest_description.1.into_iter().collect();
        list.extend(
            by_name
                .iter()
                .map(|(_, n)| *n)
                .filter(|n| Some(*n) != widest_description.1),
        );
        list.truncate(rows);
        for term_set in 0..TI_TERM_SETS {
            let shop = render::Shop {
                kind: 0,
                term_set,
                sells: list.clone(),
                gold: 999_999,
                inventory: list.iter().map(|&n| (n, 99)).collect(),
                party_equipment: Vec::new(),
                mode,
                chosen: 0,
                top: 0,
                count: 99,
                regreeting: false,
                known: None,
            };
            most = most.max(render::shop_text(game, skin, &shop)?.0.pairs(font));
        }
    }
    Ok(most)
}

/// The item screen's busiest list among `items`, as [`shop_pairs`] takes
/// the shop's: the widest names in every row, every count at 99, and the
/// widest description over them. The list, in the screen's order, and the
/// row whose description shows.
pub fn busiest_items(game: &Game, items: &[i32]) -> Result<(Vec<i32>, usize)> {
    let font = &game.font;
    let mut by_name: Vec<(usize, i32)> = Vec::new();
    let mut widest_description = (0, None);
    for &n in items {
        let name = item_text(&game.item_name(n)?, ITEM_NAME_WIDTH);
        by_name.push((font.width(&name), n));
        let description: usize = split_description(font, &game.item_description(n)?)
            .iter()
            .map(|l| font.width(l))
            .sum();
        widest_description = widest_description.max((description, Some(n)));
    }
    by_name.sort_by(|a, b| b.cmp(a));
    let mut list: Vec<i32> = widest_description.1.into_iter().collect();
    list.extend(
        by_name
            .iter()
            .map(|(_, n)| *n)
            .filter(|n| Some(*n) != widest_description.1),
    );
    list.truncate(ITEM_ROWS);
    list.sort_unstable();
    let chosen = widest_description
        .1
        .and_then(|w| list.iter().position(|&n| n == w))
        .unwrap_or(0);
    Ok((list, chosen))
}

/// What the item screen's busiest list —[`busiest_items`]— asks of the
/// pool. Its pool is what the item and equipment windows leave below them
/// —see `items_border_first`—, so a System whose windows take many tiles
/// leaves less, and the [`ITEM_MORE_PAIRS`] past the bank.
pub fn item_pairs(game: &Game, skin: &crate::game::Skin, items: &[i32]) -> Result<usize> {
    let (list, chosen) = busiest_items(game, items)?;
    let inventory = list.iter().map(|&n| (n, 99)).collect();
    Ok(
        render::item_screen_text(game, skin, &inventory, chosen, 0, Some(&list))?
            .0
            .pairs(&game.font),
    )
}

/// The message window as the emission takes it, without the font: what
/// changes from one System to another.
pub fn window_answer(
    window: &message_window::Window,
    gold: &message_window::Gold,
    inks: &message_window::Inks,
) -> answer::SystemWindow {
    answer::SystemWindow {
        disabled: window.disabled.clone(),
        // The box's ink entry, 0 without one, and the twenty colours: see
        // `message_window::inks`.
        ink: window.ink.unwrap_or(0),
        ink_entries: window.inks,
        inks: inks.colours.clone(),
        gold: answer::Gold {
            tiles: gold.tiles.clone(),
            cgram: gold.cgram.clone(),
            right: gold.right,
            width: GOLD_WIDTH,
            height: GOLD_HEIGHT,
            text_y: GOLD_TEXT_Y,
        },
        tiles: window.tiles.clone(),
        cgram: window.cgram.clone(),
        cells: window.cells.clone(),
        base: window.base,
        background: window.background.clone(),
        color: window.color.clone(),
        shadow: window.shadow,
        arrow: window.arrow.clone(),
        bar: window.bar.clone(),
        bar_bare: window.bar_bare.clone(),
        pattern: window.pattern.clone(),
        cursor: window.cursor.clone(),
    }
}

/// Says `line`, if there is one, and notes it as a loss of the cartridge's
/// screens: `kind` is the stable slug the converter lists it by in the
/// cartridge's degradations.
fn lose(says: &mut Vec<String>, losses: &mut Vec<answer::Loss>, kind: &str, line: Option<String>) {
    if let Some(line) = line {
        losses.push(answer::Loss {
            kind: kind.to_string(),
            text: line.trim().to_string(),
        });
        says.push(line);
    }
}

/// What runs into something else in the shop's buy layer, now that it has
/// the party: the gold, at the right end of the message's line, against
/// the message of each mode that shows it; and the two counts' terms
/// against their digits, in a window 120 wide.
fn shop_crowding(game: &Game) -> Result<Vec<String>> {
    let font = &game.font;
    let mut out = Vec::new();
    let gold = font.width("999999");
    let term = font.width(&game.term("gold")?);
    let gold_from = (ti_currency_col(term) * CELL).saturating_sub(gold);
    for set in 0..TI_TERM_SETS {
        for (k, term) in TI_TERMS.iter().enumerate() {
            let mode = match k {
                5 => TI_BUY,
                6 => TI_COUNT_BUY,
                7 => TI_BOUGHT,
                9 => TI_COUNT_SALE,
                10 => TI_SOLD,
                _ => continue,
            };
            if TI_LAYER_OF_MODE[mode] != TI_LAYER_BUY {
                continue;
            }
            let text = game.term(&format!("{term}{}", set + 1))?;
            let line = &split_description(font, &text)[0];
            let end = ITEM_DESC_COL * CELL + font.width(line);
            if end + CELL > gold_from {
                out.push(format!(
                    "  WARNING, the shop message {line:?}, of set {set}, ends at x {end} and a six-digit \
                     gold starts at {gold_from}: they run into each other"
                ));
            }
        }
    }
    let room = (TI_STATUS_NUM - TI_STATUS_COL) * CELL;
    for term in [TI_TERM_OWNED, TI_TERM_CARRIED] {
        let text = game.term(term)?;
        let taken = font.width(&text);
        if taken + CELL / 2 > room {
            out.push(format!(
                "  WARNING, the shop's term {text:?} takes {taken} px and its count starts {room} px in: \
                 they run into each other"
            ));
        }
    }
    Ok(out)
}

/// What a screen whose windows had to be redrawn says: see `fit`.
fn fused_windows(whose: &str, tiles: Option<(usize, usize)>) -> Option<String> {
    tiles.map(|(from, to)| {
        format!(
            "  WARNING, {whose} windows take {from} tiles as RM2k draws them and their bank holds {to}: \
             the cells that show the least were merged into their nearest, and they are drawn worse"
        )
    })
}

/// Everything the conversion needs from the screens, and what it has to
/// say about them, in order.
pub fn convert(game: &Game, request: &Request) -> Result<answer::Answer> {
    let skin = game.skin()?;
    let mut says: Vec<String> = Vec::new();
    // What of the screens the cartridge draws with less than RM2k: the
    // WARNINGs among `says`, each with its kind. See [`lose`].
    let mut losses: Vec<answer::Loss> = Vec::new();

    let window =
        message_window::convert_with(&skin, request.cgram_reserved, request.text_rows.as_ref())?;
    if let Some(had) = window.frame_fused {
        let line = format!(
            "  WARNING, the message window's frame and arrow took {had} tiles and the text area leaves \
             {}: the background seen through the frame was fused into bands, and it is drawn worse",
            message_window::FRAME_TILES_MAX
        );
        lose(&mut says, &mut losses, "window-frame-fused", Some(line));
    }
    let font = message_window::font_bytes_with(&game.font, &request.letters)?;
    let letters = texts::screen_letters(game, &request.letters, &request.screen_letters)?;
    if letters.screens != texts::carried_letters() {
        return Err(Bad::new(
            "the screens' letters were not carried when the game was read",
        ));
    }
    if !letters.past.is_empty() {
        let line = format!(
            "  WARNING, the text screens reach glyph {} and the font carries {} letters from {}: \
             they show {}",
            rm2k_snes_text::font::SCREEN_GLYPHS - 1,
            letters.all.len(),
            letters.at,
            rm2k_snes_text::plain::plain_loss(&letters.past)
                .trim_start_matches("letters the box does not draw are shown plain: ")
        );
        lose(&mut says, &mut losses, "letter-plain", Some(line));
    }
    // The letters past the boxes' that only the screens write go in the
    // message window's tables too: a name in a box, `\N[n]`, is the text
    // the screens write, and a letter of it the boxes do not use is a
    // letter past theirs —see `msg_name_letter` in the runtime—.
    let only_screens: Vec<char> = letters
        .screens
        .iter()
        .filter(|c| !request.letters.contains(c))
        .copied()
        .collect();
    let glyphs = font_glyphs(game, &letters)?;
    let letters_at = letters.at;
    let prerender = message_window::font_prerender(&glyphs);

    // The items the actor choice opens for, whose names it writes: the
    // medicines, since 2026-10-04 the materials, and since 2026-11-01 the
    // special items that cast a skill on someone.
    let mut medicines = Vec::new();
    for &n in &request.items {
        let item = game.item(n)?;
        if texts::item_needs_actor(item, texts::map_skill(game, item)) {
            medicines.push((n, game.item_name(n)?));
        }
    }
    let menus = crate::custom_menu::read_all(game, &request.menus)?;
    // The commands past RM2k's five: the status and the order screens', and
    // then the custom menus'.
    let mut labels = request.commands.labels();
    labels.extend(menus.iter().map(|m| m.label.clone()));
    for label in &labels {
        let taken = game.font.width(label);
        if taken > MENU_OPT_COLS * crate::cells::CELL {
            let line = format!(
                "  WARNING, the menu option {label:?} takes {taken} px and the menu's column {}",
                MENU_OPT_COLS * crate::cells::CELL
            );
            lose(&mut says, &mut losses, "names-cut", Some(line));
        }
    }
    // Over the status screen's window a face's black is not a hole.
    let black = request.commands.status.is_some();
    let (faces, mut face_art) = slots::faces(game, &request.actors, black)?;
    let actor_face_art = slots::actor_faces(game, &mut face_art, &request.actor_faces, black)?;
    let (mut slots, said) =
        slots_with_room(game, &skin, request, &medicines, &labels, face_art.len())?;
    says.push(said);
    if face_art.len() > slots.slot_faces {
        // Only the slot screen: the menu's four rows have a slot each.
        let line = format!(
            "  WARNING, the slot screen holds {} different faces at once and the game has {}: with \
             more different ones among the saves' first {FACES_MAX}, the ones past those show \
             without a face",
            slots.slot_faces,
            face_art.len()
        );
        lose(&mut says, &mut losses, "slot-faces-short", Some(line));
    }
    slots.faces = faces;
    slots.face_art = face_art;
    slots.actor_face_art = actor_face_art;
    for line in names_in_cells(game, request, &medicines)? {
        lose(&mut says, &mut losses, "names-cut", Some(line));
    }
    let shop = shop_pairs(game, &skin, request)?;
    let warning = if shop > TEXT_POOL_PAIRS {
        "WARNING, "
    } else {
        ""
    };
    let line = format!(
        "  {warning}shop text: its lists ask for {shop} pairs of tiles at most, of the {TEXT_POOL_PAIRS} of the pool"
    );
    if shop > TEXT_POOL_PAIRS {
        lose(&mut says, &mut losses, "text-pool-short", Some(line));
    } else {
        says.push(line);
    }
    // Each screen with windows is drawn with the System `fit` gives it: the
    // game's, or with its windows redrawn if they do not fit their bank.
    let (fitted, fused) = fit::skin_for(game, &skin, fit::Screen::Target, 0)?;
    lose(
        &mut says,
        &mut losses,
        "window-tiles-fused",
        fused_windows("the actor choice's", fused),
    );
    let target_screens = borders::target_screens(game, &fitted)?;
    let target = borders::borders(
        &target_screens,
        0,
        TARGET_CGRAM,
        TARGET_CGRAM + TARGET_COLORS_MAX,
    )?;
    request.vram.target(target.tiles.len())?;
    let (fitted, fused) = fit::skin_for(game, &skin, fit::Screen::Menu, 0)?;
    lose(
        &mut says,
        &mut losses,
        "window-tiles-fused",
        fused_windows("the pause menu's", fused),
    );
    let menu_bars = borders::menu_bars(&fitted)?;
    let inks = items::text_inks(
        &skin,
        &game.font,
        &texts::screen_icons(game),
        &letters.screens,
    )?;
    // The item and equipment windows share tiles and colours, and go at the
    // end of the bank: the text has what is below them. Counted first, then
    // numbered from where they land.
    let (fitted, fused) = fit::skin_for(
        game,
        &skin,
        fit::Screen::Items,
        item_pairs(game, &skin, &request.items)?,
    )?;
    lose(
        &mut says,
        &mut losses,
        "window-tiles-fused",
        fused_windows("the item and equipment", fused),
    );
    let border_screens = || {
        [
            borders::item_layers(&fitted),
            borders::equipment_layers(&fitted),
        ]
    };
    let counted = borders::borders(&border_screens(), 0, ITEM_BORDER_CGRAM, 256)?;
    let first = items_border_first(counted.tiles.len());
    let items_border = borders::borders(&border_screens(), first, ITEM_BORDER_CGRAM, 256)?;
    request.vram.items_border(items_border.tiles.len(), 0)?;
    let asked = item_pairs(game, &fitted, &request.items)?;
    let below = first.saturating_sub(1);
    let pool = below + ITEM_MORE_PAIRS;
    let warning = if asked > pool { "WARNING, " } else { "" };
    // Which list it is, so that whoever looks for it in the game can build
    // it: ABL's suite does, in `test_menu_items_drawing.py`.
    let (busiest, chosen) = busiest_items(game, &request.items)?;
    let which = match busiest.get(chosen) {
        Some(described) => format!(
            ": items {}, at 99, with the description of {described}",
            busiest
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        None => String::new(),
    };
    let line = format!(
        "  {warning}item text: its busiest list asks for {asked} pairs of tiles at most, of the {pool} the \
         item and equipment screens have —{below} below their windows and {ITEM_MORE_PAIRS} of the map's—{which}"
    );
    if asked > pool {
        lose(&mut says, &mut losses, "text-pool-short", Some(line));
    } else {
        says.push(line);
    }
    // The shop's, with their own tiles and colours.
    let (fitted, fused) = fit::skin_for(game, &skin, fit::Screen::Shop, 0)?;
    lose(
        &mut says,
        &mut losses,
        "window-tiles-fused",
        fused_windows("the shop's", fused),
    );
    let shop_border = borders::borders(
        &borders::shop_layers(&fitted),
        0,
        ITEM_BORDER_CGRAM,
        TARGET_CGRAM,
    )?;
    request.vram.shop(shop_border.tiles.len())?;
    // And its party, as objects after the windows' tiles: the four members'
    // frames —one up each— and the System's arrows.
    let (arrow_tiles, arrow_colors) = crate::party::arrows(&skin)?;
    let party_objects = TI_PARTY_MEMBERS * crate::party::FRAME_TILES + crate::party::ARROW_TILES;
    // A System whose windows fill their bank leaves the party no room: the
    // shop goes without it rather than the cartridge not building.
    let party_on = match request
        .vram
        .shop_party(shop_border.tiles.len(), party_objects)
    {
        Ok(()) => true,
        Err(e) => {
            let line = format!("  WARNING, {}: the shop shows no party", e.message());
            lose(&mut says, &mut losses, "shop-party-no-room", Some(line));
            false
        }
    };
    let mut members = Vec::new();
    let mut missing = Vec::new();
    for &actor in request.actors.iter().filter(|_| party_on) {
        match crate::party::member(game, actor)? {
            Some(m) => members.push(answer::ShopMember {
                actor,
                drawn: Some(m),
            }),
            None => {
                let name = &game.actors[&actor].character_name;
                if !name.is_empty() {
                    missing.push(format!("{} ({name})", game.actor_name(actor)?));
                }
                members.push(answer::ShopMember { actor, drawn: None });
            }
        }
    }
    if !missing.is_empty() {
        let line = format!(
            "  WARNING, the shop's party has no CharSet for {}: the window leaves their place empty",
            missing.join(", ")
        );
        lose(&mut says, &mut losses, "shop-party-missing", Some(line));
    }
    for line in shop_crowding(game)? {
        lose(&mut says, &mut losses, "shop-crowded", Some(line));
    }
    // End Game's tiles go where the slot screen's do, so what is checked is
    // the same.
    let end = end_game::convert(game, &skin)?;
    request.vram.slots(end.tiles.len())?;
    if end.merged > 0 {
        let line = format!(
            "  WARNING, End Game's windows have more colours than its palette: {} were merged into the ones \
             most like them",
            end.merged
        );
        lose(&mut says, &mut losses, "window-colors-merged", Some(line));
    }
    request.vram.slots(slots.tiles.len())?;
    let title = if request.title {
        Some(title::menu(game, &skin)?)
    } else {
        None
    };
    if let Some(t) = title.as_ref().filter(|t| t.merged > 0) {
        let line = format!(
            "  WARNING, the title menu's window has more colours than its palette: {} were merged into the \
             ones most like them",
            t.merged
        );
        lose(&mut says, &mut losses, "window-colors-merged", Some(line));
    }

    let (fitted, fused) = fit::skin_for(game, &skin, fit::Screen::Battle, 0)?;
    lose(
        &mut says,
        &mut losses,
        "window-tiles-fused",
        fused_windows("the battle's", fused),
    );
    let battle_windows = crate::battle::battle_windows(&fitted)?;
    says.push(format!(
        "  battle windows: {} tiles of {}, {} colours of {}, {} words of bars",
        battle_windows.tiles.len(),
        crate::battle::BATTLE_WINDOW_TILES_MAX,
        battle_windows.colors.len(),
        crate::battle::BATTLE_WINDOW_COLORS,
        battle_windows.patches.len(),
    ));
    // The skills screen: its windows, and what the cartridge needs of each
    // skill. The busiest page is a bound over the whole database.
    let (fitted, fused) = fit::skin_for(game, &skin, fit::Screen::Skills, 0)?;
    lose(
        &mut says,
        &mut losses,
        "window-tiles-fused",
        fused_windows("the skills screen's", fused),
    );
    let skills_windows = crate::skills::screen(&fitted)?;
    let actor = request
        .actors
        .iter()
        .copied()
        .max_by_key(|&a| game.actor_name(a).map(|n| game.font.width(&n)).unwrap_or(0));
    if let Some(actor) = actor {
        let asked = crate::skills::worst_page_pairs(game, actor)?;
        let pool = crate::skills::SK_TEXT_PAIRS;
        let warning = if asked > pool { "WARNING, " } else { "" };
        let line = format!(
            "  {warning}skills screen: {} tiles of windows, and a page asks for {asked} pairs of tiles at most, \
             of the {pool} of its pool",
            skills_windows.tiles.len()
        );
        if asked > pool {
            lose(&mut says, &mut losses, "text-pool-short", Some(line));
        } else {
            says.push(line);
        }
    }
    // The status and the order screens, if the menu opens them.
    let commands = &request.commands;
    let mut status_screen = None;
    if commands.status.is_some() {
        let (fitted, fused) = fit::skin_for(game, &skin, fit::Screen::Status, 0)?;
        lose(
            &mut says,
            &mut losses,
            "window-tiles-fused",
            fused_windows("the status screen's", fused),
        );
        let (screen, cut) = status::status(game, &fitted, &commands.words, &request.actors)?;
        for line in cut {
            let line = format!("  WARNING, {line}");
            lose(&mut says, &mut losses, "names-cut", Some(line));
        }
        status_screen = Some(screen);
    }
    let mut order_screen = None;
    if commands.order.is_some() {
        let (fitted, fused) = fit::skin_for(game, &skin, fit::Screen::Order, 0)?;
        lose(
            &mut says,
            &mut losses,
            "window-tiles-fused",
            fused_windows("the order screen's", fused),
        );
        let (screen, cut) = status::order(game, &fitted, &commands.words)?;
        for line in cut {
            let line = format!("  WARNING, {line}");
            lose(&mut says, &mut losses, "names-cut", Some(line));
        }
        order_screen = Some(screen);
    }
    // The name screen, with tiles and colours of its own, where the shop's.
    let name_screen = if request.typed.is_empty() {
        None
    } else {
        let (fitted, fused) = fit::skin_for(game, &skin, fit::Screen::Name, 0)?;
        lose(
            &mut says,
            &mut losses,
            "window-tiles-fused",
            fused_windows("the name screen's", fused),
        );
        let screen = crate::name_screen::name_screen(game, &fitted)?;
        request.vram.name_screen(screen.tiles.len())?;
        Some(screen)
    };
    let target_compact = compact_target(&target.maps)?;
    let skill_target = borders::compact_target_skill(&target.maps[0], &target.maps[1])?;
    let shop_compact = compact_shop(&shop_border.maps)?;

    // What the cartridge composes as text: each actor's three strips, each
    // medicine's name in two lines, each item's name and description, the
    // equipment screen's terms and the shop's messages.
    // A renamed actor that never joins still has its row: a message's
    // `\N[n]` shows its name.
    let n_actors = request
        .actors
        .iter()
        .chain(request.names.iter().map(|(a, _)| a))
        .chain(&request.typed)
        .copied()
        .max()
        .map_or(0, |m| m + 1)
        .max(0);
    let actor_texts: Vec<[String; 3]> = (0..n_actors)
        .map(|a| {
            Ok([
                texts::name_text(game, a, MENU_NAME_COLS)?,
                texts::level_text(game, a, None),
                texts::max_text(game, a, None),
            ])
        })
        .collect::<Result<_>>()?;
    // And each rename's name strip, after them: see `Request::names`.
    let renamed: Vec<(i32, String)> = request
        .names
        .iter()
        .map(|(a, name)| (*a, texts::name_strip(name, MENU_NAME_COLS)))
        .collect();
    let mut item_texts = Vec::new();
    for &n in &request.items {
        let item = game.item(n)?;
        let mut lines = vec![item_text(&game.item_name(n)?, ITEM_NAME_WIDTH)];
        lines.extend(split_description(&game.font, &game.item_description(n)?));
        item_texts.push(answer::ItemText {
            number: n,
            texts: lines,
            usable: texts::item_usable(item, texts::map_skill(game, item)),
            needs_actor: texts::item_needs_actor(item, texts::map_skill(game, item)),
        });
    }
    let medicine_names: Vec<answer::Medicine> = medicines
        .iter()
        // On the actor choice's line on top: see `texts::target_text`.
        .map(|&(n, _)| {
            Ok(answer::Medicine {
                number: n,
                name: texts::target_name(game, n)?,
            })
        })
        .collect::<Result<_>>()?;
    let params: Vec<String> = ["attack", "defense", "spirit", "agility"]
        .iter()
        .map(|t| Ok(game.term(t)?.chars().take(EQ_PARAM_VALUE - 1).collect()))
        .collect::<Result<_>>()?;
    let equipment: Vec<String> = ["weapon", "shield", "armor", "helmet", "accessory"]
        .iter()
        .map(|t| Ok(game.term(t)?.chars().take(EQ_SLOT_TERM_WIDTH).collect()))
        .collect::<Result<_>>()?;
    let mut shop = Vec::new();
    for set in 0..TI_TERM_SETS {
        let mut messages = Vec::new();
        for (k, term) in TI_TERMS.iter().enumerate() {
            let text = game.term(&format!("{term}{}", set + 1))?;
            let lines = split_description(&game.font, &text);
            // Outside the main screen, the message goes in a one-line
            // window.
            if !lines[1].is_empty() && k >= 2 {
                return Err(Bad::new(format!(
                    "the shop message {text:?}, of set {set}, takes two lines and its window has one"
                )));
            }
            messages.push(lines);
        }
        shop.push(messages);
    }

    let custom_menus = if menus.is_empty() {
        // The geometry goes anyway: the runtime assembles the same with or
        // without menus.
        answer::CustomMenus {
            labels: Vec::new(),
            built: None,
            layout: crate::custom_menu::publish(),
        }
    } else {
        let built = crate::custom_menu::build(game, &skin, menus, &request.menu_context)?;
        says.extend(built.says.iter().cloned());
        crate::custom_menu::answer(&built)
    };
    let debug_screen = if request.debug {
        let built = crate::debug_screen::build(
            game,
            &skin,
            &request.menu_context.variables,
            &request.maps,
        )?;
        says.extend(built.says.iter().cloned());
        Some(crate::debug_screen::answer(&built))
    } else {
        None
    };
    let gold = message_window::gold(&skin, &window, &game.font, &game.term("gold")?)?;
    let mut advances = game.font.console_advances();
    let window_letters: Vec<char> = request
        .letters
        .iter()
        .chain(&only_screens)
        .copied()
        .collect();
    advances.extend(window_letters.iter().map(|&c| game.font.advance(c) as u8));
    let window = answer::Window {
        system: window_answer(
            &window,
            &gold,
            &message_window::inks(&skin, &window, &game.font),
        ),
        font,
        advances,
        reach: message_window::font_reach_with(&game.font, &window_letters),
        font_ink: message_window::FontInk {
            rows: window.color.clone(),
            shadow: window.shadow,
        },
    };
    Ok(answer::Answer {
        font: answer::ScreenFont {
            prerender,
            letters_at,
            // The letters the text screens reach, from `letters_at` on: the
            // emission writes the database's texts with them.
            screen_letters: letters.screens.clone(),
        },
        custom_menus,
        debug_screen,
        window,
        title: title.map(|t| answer::Title {
            texts: t.texts,
            tiles: t.tiles,
            palette: t.palette,
            tilemaps: t.tilemaps,
        }),
        slots: answer::Slots {
            tiles: slots.tiles.clone(),
            menu_tiles: slots.menu_tiles,
            slot_names: slots.slot_names,
            palettes: slots.palettes.clone(),
            headers: slots.headers.clone(),
            rows: slots.rows.clone(),
            faces: slots.faces.clone(),
            face_art: slots.face_art.clone(),
            actor_face_art: slots.actor_face_art.clone(),
            slot_faces: slots.slot_faces,
            menu: slots.menu.clone(),
            font_ink: slots.ink.clone(),
            states: states(&skin, &slots.states)?,
        },
        text_inks: answer::TextInks {
            palettes: inks.palettes,
            font_ink: items::screens_ink(),
            advances: inks.advances,
            reach: inks.reach,
            icons: inks.icons,
        },
        battle_windows,
        skills_screen: skills_windows,
        skills: crate::skills::per_skill(game)?,
        items_border: answer::Borders {
            tiles: items_border.tiles,
            colors: items_border.colors,
            maps: items_border.maps,
        },
        items_border_first: first,
        shop_border: answer::ShopBorder {
            tiles: shop_border.tiles.clone(),
            colors: shop_border.colors.clone(),
            compact: shop_compact,
        },
        shop_party: answer::ShopParty {
            on: party_on,
            members,
            arrows: arrow_tiles,
            arrow_colors,
            tile0: 2 * shop_border.tiles.len(),
        },
        target: answer::Target {
            tiles: target.tiles.clone(),
            colors: target.colors.clone(),
            compact: target_compact,
            skill: skill_target,
            menu: menu_bars,
        },
        name_screen,
        status_screen,
        order_screen,
        end_game: answer::EndGame {
            tiles: end.tiles,
            rows: end.rows,
            row0: end.row0,
            palettes: end.palettes,
        },
        texts: answer::Texts {
            actors: actor_texts,
            renamed,
            items: item_texts,
            medicines: medicine_names,
            params,
            equipment,
            shop,
            owned: game.term(TI_TERM_OWNED)?,
            carried: game.term(TI_TERM_CARRIED)?,
            currency: game.term("gold")?,
        },
        layout: layout::publish(game.cost_digits, game.font.width(&game.term("gold")?)),
        says,
        losses,
    })
}
