//! The status and the order screens, which RPG Maker 2003's pause menu
//! opens —`Scene_Status` and `Scene_Order` in easyrpg— and a 2000 game may
//! ask for: their windows on BG1 at 8bpp, what each writes and where. The
//! runtime's `status_screen.s` and `order_screen.s` write with it.
//!
//! **They take the custom menus' VRAM**, as the skills screen: see
//! `skills`. A cartridge whose menu opens neither carries nothing of them.
//!
//! RPG_RT's status screen is five windows on 320x240. Here, at 256x224, the
//! equipment keeps its width and goes across the bottom, the HP, the SP,
//! the experience and the four parameters share one window, and the gold
//! goes beside the face, over the names. All that RPG_RT shows is there
//! but the battle row, which the console's battle does not have. See the
//! divergence `the-status-and-the-order-screens` in the book.

use crate::borders::{self, Screen};
use crate::cells::{self, Color, CELL, COLS, ROWS, WIDTH};
use crate::custom_menu::{CM_BORDER_CGRAM, CM_BORDER_CGRAM_END};
use crate::fail::{Bad, Result};
use crate::game::{Game, Skin};
use crate::layout::{
    Rect, EQUIPMENT_SLOTS, EQ_SLOT_NAME_COL, EQ_SLOT_TERM_WIDTH, MENU_EXP_DIGITS, MENU_PARTY_ROWS,
};
use crate::skills::SK_TILES_MAX;
use rm2k_render::picture::Picture;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use voodoo::pack::Indices;

/// What the two screens write that no term of the database says: RPG_RT
/// 2003 has these in its program, in English. The project's `[menu.words]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Words {
    pub name: String,
    pub class: String,
    pub title: String,
    pub condition: String,
    pub confirm: String,
    pub redo: String,
}

impl Default for Words {
    fn default() -> Words {
        Words {
            name: "Name".into(),
            class: "Class".into(),
            title: "Title".into(),
            condition: "Condition".into(),
            confirm: "Confirm".into(),
            redo: "Redo".into(),
        }
    }
}

/// The commands the pause menu has past RPG Maker 2000's five, each with
/// the name it shows, and the words of their screens.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commands {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    #[serde(default)]
    pub words: Words,
}

impl Commands {
    /// Their names, in the order of their numbers, which follow RPG Maker
    /// 2000's five.
    pub fn labels(&self) -> Vec<String> {
        self.status.iter().chain(&self.order).cloned().collect()
    }
}

/// What a label says: a text of its own, or one the equipment screen
/// already has in the cartridge, by its place there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Says {
    Text(String),
    Param(usize),
    Slot(usize),
}

/// A text that does not depend on the actor, in system colour 1: the cell
/// it starts at and how many it may take.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub row: usize,
    pub col: usize,
    pub cells: usize,
    pub says: Says,
}

/// The windows of one of the screens, as the cartridge keeps them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Windows {
    pub tiles: Vec<Indices>,
    pub colors: Vec<Color>,
    /// The whole tilemap, and after it what changes it: see [`Order`].
    pub map: Vec<u16>,
}

/// The status screen.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Status {
    pub windows: Windows,
    pub labels: Vec<Label>,
    /// Where what depends on the actor goes, by the runtime's names.
    pub places: BTreeMap<String, usize>,
    /// Whether it shows the class: only a 2003 game's actors have one.
    pub class: bool,
    /// The colours of an HP or an SP running low and of a fallen one's, as
    /// `States::inks`' words.
    pub low: Vec<u16>,
    pub fallen: Vec<u16>,
    /// Each actor's title and class, as the database writes them.
    pub titles: BTreeMap<i32, String>,
    pub classes: BTreeMap<i32, String>,
}

/// The order screen. Its tilemap is followed by the rows of cells each
/// cursor changes: the left window's, one per member, and then the
/// question's window with each of its two answers chosen.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Order {
    pub windows: Windows,
    /// Each cursor's first row and how many.
    pub bars: Vec<(usize, usize)>,
    pub places: BTreeMap<String, usize>,
    pub confirm: String,
    pub redo: String,
}

// --- the status screen's geometry --------------------------------------------

/// The face and the names; the points and the parameters; the equipment.
/// Seven lines in the two on top and five in the one below, which with
/// their frames are the 224 lines. The left one's width leaves the right
/// one the thirteen cells `"999999/999999"` and its term take.
pub const ST_WINDOWS: [Rect; 3] = [(0, 0, 136, 128), (136, 0, 120, 128), (0, 128, WIDTH, 96)];
/// The face's corner, inside the first window's frame.
pub const ST_FACE_X: usize = CELL;
pub const ST_FACE_Y: usize = CELL;
/// The first cells of the window on the left, of what is beside the face,
/// and of the one on the right; and the last ones.
const LEFT: usize = 1;
const BESIDE: usize = 8;
const LEFT_END: usize = 15;
const RIGHT: usize = 18;
const RIGHT_END: usize = 30;
/// The slash of a current value and its maximum, `Window_ActorStatus`'s
/// column: right after the current one, whose last digit is in the cell
/// before.
const SLASH: usize = 25;
/// The first row of the names, right under the face.
const NAMES_ROW: usize = 7;
/// The digits of the longest number, the experience and the gold.
const DIGITS: usize = MENU_EXP_DIGITS;

/// The cells a text of `width` pixels takes from the pixel a run starts at.
fn cells_of(width: usize) -> usize {
    (crate::layout::SCR_TEXT_X + width).div_ceil(CELL)
}

fn windows(skin: &Skin, rects: &[Rect], bar: Option<Rect>) -> Picture {
    let mut out = cells::layer();
    for &(x, y, w, h) in rects {
        cells::paste(&mut out, &skin.window(w, h), x as i64, y as i64);
    }
    if let Some((x, y, w, h)) = bar {
        cells::paste(&mut out, &skin.cursor(w, h), x as i64, y as i64);
    }
    skin.redraw(&mut out);
    out
}

/// The status screen as `borders` cuts it: no cursor.
pub fn status_layers(skin: &Skin) -> Screen {
    Screen {
        background: windows(skin, &ST_WINDOWS, None),
        bars: Vec::new(),
    }
}

/// A System colour as the text screens' palettes take it: its twelve rows
/// and its shadow.
fn ink(skin: &Skin, color: i32) -> Result<Vec<u16>> {
    let (rows, shadow) = crate::items::ink_colors(skin, color)?;
    Ok(rows
        .iter()
        .chain([&shadow])
        .map(|&c| crate::message_window::cgram_word(c))
        .collect())
}

fn cut(layers: Screen, what: &str) -> Result<(Windows, Vec<Vec<u16>>)> {
    let made = borders::borders(&[layers], 0, CM_BORDER_CGRAM, CM_BORDER_CGRAM_END)?;
    if made.tiles.len() > SK_TILES_MAX {
        return Err(Bad::new(format!(
            "the {what} screen's windows take {} tiles and there is room for {SK_TILES_MAX}",
            made.tiles.len()
        )));
    }
    let (map, bars) = made.maps.into_iter().next().expect("one screen");
    Ok((
        Windows {
            tiles: made.tiles,
            colors: made.colors,
            map,
        },
        bars,
    ))
}

/// The labels and the places of a screen, as they are laid.
struct Laid<'a> {
    game: &'a Game,
    labels: Vec<Label>,
    places: BTreeMap<String, usize>,
    /// What does not fit where it goes, a line each.
    said: Vec<String>,
}

impl Laid<'_> {
    fn cells(&self, text: &str) -> usize {
        cells_of(self.game.font.width(text))
    }

    /// The cells `n` digits take, right-aligned to a cell's end.
    fn digits(&self, n: usize) -> usize {
        cells_of(n * self.game.font.width("0"))
    }

    fn place(&mut self, name: &str, row: usize, col: usize) {
        self.places
            .insert(name.to_string(), row * 2 * COLS + 2 * col);
    }

    fn check(&mut self, text: &str, cells: usize) {
        if self.cells(text) > cells {
            self.said.push(format!(
                "{text:?} is cut on the status screen, where it has {cells} cells"
            ));
        }
    }

    fn label(&mut self, row: usize, col: usize, cells: usize, says: Says) {
        if let Says::Text(text) = &says {
            self.check(&text.clone(), cells);
        }
        self.labels.push(Label {
            row,
            col,
            cells,
            says,
        });
    }

    /// Term `long`; or `short` if it takes more than `cells`, is empty, or
    /// is one the screens cannot write: RPG Maker 2000 only says the long
    /// ones when a level goes up, so a game may have left them blank, or in
    /// another encoding, without anyone seeing it.
    fn term(&self, long: &str, short: &str, cells: usize) -> Result<Says> {
        Ok(Says::Text(match self.game.term(long) {
            Ok(text) if !text.is_empty() && self.cells(&text) <= cells => text,
            _ => self.game.term(short)?,
        }))
    }
}

/// The status screen of `actors`, with the windows drawn by `skin`. The
/// second is what does not fit, a line each.
pub fn status(
    game: &Game,
    skin: &Skin,
    words: &Words,
    actors: &[i32],
) -> Result<(Status, Vec<String>)> {
    let class = game.is_2003();
    let (windows, _) = cut(status_layers(skin), "status")?;
    let mut laid = Laid {
        game,
        labels: Vec::new(),
        places: BTreeMap::new(),
        said: Vec::new(),
    };

    // Beside the face: the level, and the gold with its term on the right.
    let room = LEFT_END + 1 - BESIDE - laid.digits(2);
    let says = laid.term("level", "lvl_short", room)?;
    laid.label(1, BESIDE, room, says);
    laid.place("ST_LEVEL_POS", 1, LEFT_END);
    let gold = game.term("gold")?;
    let cells = laid
        .cells(&gold)
        .clamp(1, LEFT_END + 1 - BESIDE - laid.digits(DIGITS));
    laid.label(5, LEFT_END + 1 - cells, cells, Says::Text(gold));
    laid.place("ST_GOLD_POS", 5, LEFT_END - cells);

    // The names, each on its label's line: RPG_RT has them on the next one,
    // and eight lines do not fit under the face. One column for all, and
    // the condition's further in if its label is longer.
    let mut names = vec![("ST_NAME", &words.name)];
    if class {
        names.push(("ST_CLASS", &words.class));
    }
    names.push(("ST_TITLE", &words.title));
    // A space at least between a label and what it names.
    let after = |label: &str| LEFT + laid.cells(&format!("{label} "));
    let column = names.iter().map(|n| after(n.1)).max().unwrap_or(LEFT);
    let condition = column.max(after(&words.condition));
    names.push(("ST_STATE", &words.condition));
    for (n, (name, label)) in names.into_iter().enumerate() {
        let row = NAMES_ROW + 2 * n;
        let col = if name == "ST_STATE" {
            condition
        } else {
            column
        };
        if col >= LEFT_END {
            return Err(Bad::new(format!(
                "`[menu.words]`: {label:?} leaves no room for what it names on the status screen"
            )));
        }
        laid.label(row, LEFT, col - LEFT, Says::Text(label.clone()));
        laid.place(&format!("{name}_POS"), row, col);
        laid.places
            .insert(format!("{name}_CELLS"), LEFT_END + 1 - col);
    }

    // The points, and the parameters under them.
    for (row, long, short, digits, name) in [
        (1, "health_points", "hp_short", 3, "ST_HP_POS"),
        (3, "spirit_points", "sp_short", 3, "ST_SP_POS"),
        (5, "exp_short", "exp_short", DIGITS, "ST_EXP_POS"),
    ] {
        let room = SLASH - RIGHT - laid.digits(digits);
        let says = laid.term(long, short, room)?;
        laid.label(row, RIGHT, room, says);
        laid.place(name, row, SLASH - 1);
    }
    // The dashes that fit where a number of `DIGITS` digits goes.
    let dash = game.font.width("-").max(1);
    laid.places.insert(
        "ST_DASHES".into(),
        (DIGITS * game.font.width("0") / dash).min(DIGITS),
    );
    let room = RIGHT_END + 1 - RIGHT - laid.digits(3);
    for k in 0..4 {
        laid.label(7 + 2 * k, RIGHT, room, Says::Param(k));
    }
    laid.place("ST_PARAM_POS", 7, RIGHT_END);
    let first = ST_WINDOWS[2].1 / CELL + 1;
    for k in 0..EQUIPMENT_SLOTS {
        laid.label(first + 2 * k, LEFT, EQ_SLOT_TERM_WIDTH, Says::Slot(k));
    }
    laid.place("ST_EQUIP_POS", first, EQ_SLOT_NAME_COL);
    laid.places
        .insert("ST_TO_MAX".into(), 2 * (RIGHT_END + 1 - SLASH));
    laid.places.insert("ST_FACE_X".into(), ST_FACE_X);
    laid.places.insert("ST_FACE_Y".into(), ST_FACE_Y);

    let mut titles = BTreeMap::new();
    let mut classes = BTreeMap::new();
    for a in actors.iter().filter_map(|a| game.actors.get(a)) {
        laid.check(&a.title, laid.places["ST_TITLE_CELLS"]);
        titles.insert(a.id, a.title.clone());
        if let Some(name) = game.classes.get(&a.class_id).filter(|_| class) {
            laid.check(name, laid.places["ST_CLASS_CELLS"]);
            classes.insert(a.id, name.clone());
        }
    }
    Ok((
        Status {
            windows,
            labels: laid.labels,
            places: laid.places,
            class,
            // `Font::ColorCritical` and `Font::ColorKnockout`.
            low: ink(skin, 4)?,
            fallen: ink(skin, 5)?,
            titles,
            classes,
        },
        laid.said,
    ))
}

// --- the order screen's -------------------------------------------------------

/// The two lists, `Scene_Order`'s 88 pixels wide and four lines tall, as
/// far from the screen's middle; and the question under them, 80 wide.
pub const OR_LISTS: [Rect; 2] = [(32, 40, 88, 80), (136, 40, 88, 80)];
pub const OR_QUESTION: Rect = (88, 136, 80, 48);

/// The cursor on line `n` of a window, `Window_Selectable`'s: four pixels
/// from the window's edges, a line tall.
fn line_bar((x, y, w, _): Rect, n: usize) -> Rect {
    (x + 4, y + CELL + 2 * CELL * n, w - 8, 2 * CELL)
}

/// The order screen as `borders` cuts it.
pub fn order_layers(skin: &Skin) -> Screen {
    let mut bars: Vec<(Picture, usize, usize)> = (0..MENU_PARTY_ROWS)
        .map(|n| {
            let bar = line_bar(OR_LISTS[0], n);
            (windows(skin, &OR_LISTS, Some(bar)), bar.1 / CELL, 2)
        })
        .collect();
    let all = [OR_LISTS[0], OR_LISTS[1], OR_QUESTION];
    for n in 0..2 {
        bars.push((
            windows(skin, &all, Some(line_bar(OR_QUESTION, n))),
            OR_QUESTION.1 / CELL,
            OR_QUESTION.3 / CELL,
        ));
    }
    Screen {
        background: windows(skin, &OR_LISTS, None),
        bars,
    }
}

/// The order screen, with the windows drawn by `skin`.
pub fn order(game: &Game, skin: &Skin, words: &Words) -> Result<(Order, Vec<String>)> {
    let layers = order_layers(skin);
    let rows: Vec<(usize, usize)> = layers.bars.iter().map(|b| (b.1, b.2)).collect();
    let (mut windows, bars) = cut(layers, "order")?;
    windows.map.truncate(ROWS * COLS);
    for bar in bars {
        windows.map.extend(bar);
    }
    let start = |(x, y, _, _): Rect| (y / CELL + 1) * 2 * COLS + 2 * (x / CELL + 1);
    let cells = |(_, _, w, _): Rect| w / CELL - 2;
    let mut said = Vec::new();
    for text in [&words.confirm, &words.redo] {
        if cells_of(game.font.width(text)) > cells(OR_QUESTION) {
            said.push(format!("{text:?} is cut on the order screen"));
        }
    }
    Ok((
        Order {
            windows,
            bars: rows,
            places: BTreeMap::from([
                ("OR_LEFT_POS".into(), start(OR_LISTS[0])),
                ("OR_RIGHT_POS".into(), start(OR_LISTS[1])),
                ("OR_NAME_CELLS".into(), cells(OR_LISTS[0])),
                ("OR_QUESTION_POS".into(), start(OR_QUESTION)),
                ("OR_WORD_CELLS".into(), cells(OR_QUESTION)),
            ]),
            confirm: words.confirm.clone(),
            redo: words.redo.clone(),
        },
        said,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every line is inside its window's frame, and the windows are the
    /// whole screen without stepping on each other.
    #[test]
    fn the_status_screen_s_windows_are_the_screen() {
        let area: usize = ST_WINDOWS.iter().map(|w| w.2 * w.3).sum();
        assert_eq!(area, WIDTH * cells::HEIGHT);
        // Seven lines beside each other on top, five below.
        assert_eq!((7 + 2 * 3) * CELL + 2 * CELL, ST_WINDOWS[0].3 - CELL);
        let last = ST_WINDOWS[2].1 / CELL + 1 + 2 * (EQUIPMENT_SLOTS - 1);
        assert_eq!((last + 2) * CELL, cells::HEIGHT - CELL);
    }

    #[test]
    fn the_order_screen_s_cursors_are_whole_rows_inside_their_window() {
        for (window, lines) in [(OR_LISTS[0], MENU_PARTY_ROWS), (OR_QUESTION, 2)] {
            let (x, y, w, h) = line_bar(window, lines - 1);
            assert_eq!(y % CELL, 0);
            assert!(x > window.0 && x + w < window.0 + window.2);
            assert_eq!(y + h, window.1 + window.3 - CELL);
        }
    }

    #[test]
    fn the_numbers_of_the_commands_follow_the_ones_there_are() {
        let both = Commands {
            status: Some("Status".into()),
            order: Some("Order".into()),
            ..Default::default()
        };
        assert_eq!(both.labels(), ["Status", "Order"]);
        let order = Commands {
            status: None,
            ..both
        };
        assert_eq!(order.labels(), ["Order"]);
        assert!(Commands::default().labels().is_empty());
    }
}
