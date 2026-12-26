//! Where everything goes on the screens: the geometry they are drawn with,
//! which is also what the cartridge's code needs to write on them.
//!
//! **It lives here and nowhere else.** The emission of the cartridge —the
//! tables and constants its code reads— writes these same numbers, and it
//! gets them from [`publish`], by the names below, instead of keeping a
//! copy: a screen drawn with one number and written with another is a
//! screen that breaks without anyone having touched it.
//!
//! RM2k draws these screens at 320x240, with windows and the font at six
//! pixels. The console's are 256x224, and most text goes one letter per
//! 8x8 cell, so the geometry is the port's and not RM2k's: it is cosmetic,
//! and declared. What does come from RM2k —the terms, the order of
//! things, how a window is drawn— comes from the game.

use crate::cells::{CELL, COLS, HEIGHT, WIDTH};
use rm2k_snes_battle::screen::list_columns;
use rm2k_snes_text::font;
use serde_json::{json, Map, Value};

// --- the slot screen ---------------------------------------------------------
//
// Both ends use it: "load" on the title, and a save point. It is a screen of
// its own, so it has VRAM all to itself and everything can go at 4bpp.
//
// **The text that does not depend on the save is pre-rendered**, including
// the two variants of each slot —empty and taken— and the level term. What
// does depend on it —the leader's name and level— is composed one letter per
// cell with loose glyphs: baked, each actor's text added some seven tiles it
// shared with nobody, and the bank grew with every actor that could be in
// the party.
//
// What the cartridge does on the fly is **choose which block of cells it
// writes on each row**: per slot there are two —empty or full—. The cursor
// is the System's, on BG1 with the actor choice's tiles —see `slot_bar`—,
// so moving it is erasing one rectangle and painting another. Until
// 2026-10-16 it was a ">" baked into two more variants per slot.
//
// The row is **48 pixels, six cells**, which is the size of a FaceSet face:
// `Window_SaveFile::Refresh` in easyrpg draws, per file, the file name, the
// leader's, the level and the hit points, and the faces of up to four of the
// party. Here there are three lines of text on the left —the file, the
// leader's name, and the level and the hit points— and up to three faces on
// the right: the fourth does not fit in 256 pixels. Four rows of 48 plus
// the header end at line 216 of the 224.
/// Where the first row starts, in pixels.
pub const SLOT_Y: usize = 24;
/// And how far apart the next one is. **A multiple of 8 on purpose**: each
/// row is uploaded to the tilemap as a block of whole cells.
pub const SLOT_STEP: usize = 48;
/// The 8 px cells each row takes.
pub const SLOT_ROWS: usize = 6;
/// Where the text starts: eight pixels from the left edge, as RPG_RT
/// writes "File 1" and the leader's name, which leaves the name the
/// thirteen cells up to the first face —`Window_SaveFile` leaves it 88
/// pixels, up to its faces at 92—. Until 2026-10-20 it was 56, from when
/// the cursor was a ">" baked to the left of the text: the name had seven
/// cells, and "Royal Dalia" showed as "Royal D".
pub const SLOT_X: usize = 8;
/// The slot cursor: `Window_SaveFile`'s, only over "File N", from four
/// pixels left of the text and one line tall; its width is the file term's,
/// two and a half spaces and eight more —see `slot_bar` in `borders`—.
/// Measured against RPG_RT 2015 under Wine on 2026-10-16: on the first
/// window, at y = 40, its red goes from x = 5 to 49 and y = 49 to 62.
pub const SLOT_BAR_X: usize = SLOT_X - 4;
/// How far apart the text lines in a row are.
pub const LINE: usize = 16;
pub const HEADER_Y: usize = 4;
pub const HEADER_ROWS: usize = 2;
/// What a slot without a save says. RM2k has no term for this —its menu
/// shows the empty gap— so the text is the port's, and is written here and
/// not taken from the database.
///
/// Measured against A Blurred Line: an assumption of the engine, not a fact
/// of the game.
pub const EMPTY: &str = "- Empty -";
/// What a slot whose save does not add up to its checksum says —half
/// written when the power went—, in place of the leader's name. The port's
/// too, like [`EMPTY`]: RM2k has no term for it, and EasyRPG writes its
/// "Savegame corrupted" in the code.
pub const DAMAGED: &str = "- Damaged -";
/// The faces: where the first one goes, in cells from the left edge, and
/// how far apart the next one is. Six wide by six tall, touching.
pub const FACE: usize = 48;
pub const FACE_CELLS: usize = FACE / CELL;
pub const FACE_COL: usize = 14;
pub const FACE_STEP: usize = FACE_CELLS;
pub const FACES_MAX: usize = 3;
/// The leader's name, on the second line: from the text to the first face.
pub const NAME_COL: usize = SLOT_X / CELL;
pub const NAME_COLS: usize = FACE_COL - NAME_COL;
// The slot screen reads the leader's name from the row the menu keeps for
// it, `MENU_NAME_COLS` letters: a wider field would show the row cut.
const _: () = assert!(NAME_COLS <= MENU_NAME_COLS);
pub const NAME_ROW: usize = LINE / CELL;
/// The third line, the level: the two digits after the level term, which
/// is baked because it is the same for everyone. The number starts in the
/// cell after the term, which is two of the font's letters wide.
pub const LEVEL_ROW: usize = 2 * LINE / CELL;
/// `"%2d"`, which is what RM2k shows.
pub const LEVEL_DIGITS: usize = 2;
pub const LEVEL_COL: usize = (SLOT_X + 2 * font::WIDTH) / CELL;
/// And the leader's hit points on the same line, as `Window_SaveFile::
/// Refresh` writes them: the `hp_short` term 46 pixels into the window's
/// contents —which start four left of the text, so 42 right of it—, in
/// system colour 1 and baked like the level's, and the number `"%3d"`
/// after it, one glyph per cell from the first whole cell past the term.
pub const HP_X: usize = SLOT_X + 42;
pub const HP_DIGITS: usize = 3;
pub const HP_COL: usize = (HP_X + 2 * font::WIDTH).div_ceil(CELL);
const _: () = assert!(HP_COL + HP_DIGITS <= FACE_COL);
/// How many tiles fit in the screen's bank: see the VRAM checks.
pub const SLOT_TILES_MAX: usize = 448;
/// The faces **are not in the bank**: each screen uploads the ones it shows
/// when it opens, each to a **face slot** of its own —its tiles and its
/// palette—, so no face is left out however many actors can join (taro's,
/// 2026-12-14: until then the bank held one per possible member and the
/// converter dropped the last actors' when it did not fit, Vampires Dawn's
/// story characters among them). Slot k's tiles are the `FACE_TILES` right
/// below slot k - 1's, from the bank's top down —[`face_slot_tile`]—, so
/// a slot is in the same place on every screen and the names composed
/// from below stop at the lowest slot a screen has.
pub const FACE_TILES: usize = FACE_CELLS * FACE_CELLS;
/// The pause menu's and the actor choice's slots: one per party row.
pub const MENU_FACE_SLOTS: usize = MENU_PARTY_ROWS;
/// The most slots a screen can have, which the palettes say: BG2 at 4bpp
/// has eight, 0 is the text's, and 2 to 7 are a face's each, and so is 1
/// —the disabled commands'— on the slot screen, which shows none of
/// those. The menu's four take 2 to 5. See [`face_slot_palette`]. How many
/// the slot screen gets is the converter's, by the room its text leaves.
pub const FACE_SLOTS_MAX: usize = 7;
/// Where the menu's names stop: below its lowest face slot.
pub const MENU_FACES_FLOOR: usize = face_slot_tile(MENU_FACE_SLOTS - 1);

/// The first tile of face slot `k`.
pub const fn face_slot_tile(k: usize) -> usize {
    SLOT_TILES_MAX - (k + 1) * FACE_TILES
}

/// The BG2 palette of face slot `k`: 2 to 7, then 1.
pub const fn face_slot_palette(k: usize) -> usize {
    if k < 6 {
        2 + k
    } else {
        1
    }
}
const _: () = assert!(
    MENU_FACE_SLOTS <= 6,
    "the menu's slots would take palette 1, its disabled commands'"
);
const _: () = assert!(
    FACE_SLOTS_MAX <= 7,
    "BG2 has eight palettes and 0 is the text's"
);

// --- what depends on the actor ----------------------------------------------------
//
// The name, the level and the max HP **are not baked** per actor: the only
// thing that grows per actor is the faces. The numbers go **one per cell**,
// like the gold, from glyphs —the digits, the slash, the dash and the
// space—, and the price is declared: they go at an 8-pixel pitch and not at
// the font's. The names are **composed**, since 2026-10-03, into tiles of
// their own each time the screen opens: one per cell they left gaps of three
// pixels between the letters of a variable-width font. See `tl_strip` in
// the runtime.
//
// Both are drawn **from the same place in the cell** —one in x, two in y—,
// which is also the text screens' (`SCR_TEXT_X`, `SCR_TEXT_Y`).
/// The cell where a loose glyph is drawn; both are arbitrary.
pub const GLYPH_COL: usize = 3;
pub const GLYPH_ROW: usize = 25;
/// Centered in the cell: 6 px of font in 8.
pub const GLYPH_DX: usize = 1;
pub const GLYPH_DY: usize = 2;

// --- the pause menu ----------------------------------------------------------
//
// RM2k's `Scene_Menu` at 256x224: the command column on the left, the gold at
// the bottom left and the party on the right, **without the windows** —black
// background, like the slot screen— and without what does not fit: the
// actor's title. The party shows **three rows at a time** and scrolls to the
// fourth —see `MENU_SHOWN`—. It lives in the **same tile bank and the same
// palette** as the slot screen: the faces are the same, and the save screen
// is opened from the menu.
pub const MENU_OPTIONS: usize = 5;
pub const MENU_OPT_Y: usize = 8;
pub const MENU_OPT_STEP: usize = 16;
/// x = 8, RM2k's: the command window's frame and nothing else to its left.
/// Until 2026-10-16 it was 24, with a ">" for a cursor in the column
/// before; with the System's cursor there, four pixels left of the text and
/// the column plus eight wide, at 24 it reached under the faces.
pub const MENU_OPT_COL: usize = 1;
pub const MENU_OPT_COLS: usize = 9;
/// Which commands do something. The others would be drawn in the "cannot"
/// colour, system colour 3, the way RM2k draws "Save" when it is
/// forbidden; since 2026-10-12, when the skills got their screen, there
/// are none. Saving also depends on `ChangeSaveAccess`, and the first
/// three on the party not being empty.
pub const MENU_ITEMS: usize = 0;
pub const MENU_SKILL: usize = 1;
pub const MENU_EQUIPMENT: usize = 2;
pub const MENU_SAVE: usize = 3;
pub const MENU_END: usize = 4;
pub const MENU_DONE: [usize; 5] = [MENU_ITEMS, MENU_SKILL, MENU_EQUIPMENT, MENU_SAVE, MENU_END];
/// The gold, at the bottom left: up to six digits **one cell each**, so the
/// cartridge writes them one at a time without rebuilding tiles, and the
/// currency term after them, in colour 1. The term's place is
/// [`menu_currency`]'s.
pub const MENU_GOLD_Y: usize = 200;
pub const MENU_GOLD_COL: usize = 3;
pub const MENU_GOLD_DIGITS: usize = 6;
/// The party: a row per actor, with the face on the left and the text
/// beside it. The row's fixed block —the face, and the name, the level and
/// the HP in three lines of two cells— is **six cells**, a face's height,
/// on both screens: the pause menu writes its SP under it, and the actor
/// choice beside the HP —see `TARGET_SP_COL`—. It was seven until
/// 2026-11-02, when the actor choice's rows were seven cells.
pub const MENU_ACTOR_COL: usize = 12;
pub const MENU_ACTOR_COLS: usize = COLS - MENU_ACTOR_COL;
/// The column the currency term starts at, and the columns it has, up to
/// the party, for a term of `width` pixels: after a gold that starts at
/// `MENU_GOLD_COL`, and one the party would cut starts as many cells before
/// as it needs. The gold ends where it starts, as in RM2k's
/// `DrawCurrencyValue`. Until 2026-12-26 it had three columns whatever its
/// length, and the last letter of a longer one was cut.
///
/// The six digits always fit before it: a term that takes more than the
/// party's column less six cells does not convert, because it does not fit
/// the inn's gold window either —`message_window::gold`—.
pub fn menu_currency(width: usize) -> (usize, usize) {
    let col = (MENU_GOLD_COL + MENU_GOLD_DIGITS)
        .min((MENU_ACTOR_COL * CELL).saturating_sub(width) / CELL)
        .max(MENU_GOLD_DIGITS);
    (col, MENU_ACTOR_COL - col)
}
pub const MENU_ACTOR_ROWS: usize = FACE_CELLS;
/// On the pause menu a row is **nine cells**: the name, the level, the HP
/// and the SP in four lines of cells, and the experience in sprites under
/// them —see `MENU_EXP_X`—. Four of those are 288 lines, so the menu
/// **shows three** and scrolls a whole row when the bar goes past them,
/// which RM2k does not need: its window shows the four. Three rows are
/// 216 lines; the eight left under them take the sign that there is more,
/// `MENU_ARROW_Y`. See the divergence `what-the-party-panel-does-not-model`
/// in the book.
///
/// Measured on 2026-11-01, with four rows of seven: a fifth line of ink
/// does not fit in the row —five lines need some 55 of its 56— nor in
/// sprites —the experience took 120 of the 128—. And with three rows the
/// SP do not fit in sprites either: 3 x (30 + 18) objects are 144.
pub const MENU_LIST_ROWS: usize = 9;
pub const MENU_SHOWN: usize = 3;
/// The SP line of a menu row, in cells: the fourth line, two cells under
/// the HP's. The term in the HP term's column and the number one letter per
/// cell under the HP's —`"%3d"`, the slash and the maximum—.
pub const MENU_SP_ROW: usize = 3 * LINE / CELL;
/// The sign that the list goes on: the System's arrow —`Window::Draw`'s,
/// 16x8—, the down one if someone is below the three rows shown and the
/// up one if someone is above, **both in the eight lines under the third
/// row**, centred on the panel: over the first row the up one would cover
/// the name. In sprites, and still: RM2k's blinks every twenty frames, and
/// a capture of it would depend on the frame.
pub const MENU_ARROW_X: usize =
    MENU_ACTOR_COL * CELL + MENU_ACTOR_COLS * CELL / 2 - ARROW_WIDTH / 2;
pub const MENU_ARROW_Y: usize = MENU_SHOWN * MENU_LIST_ROWS * CELL;
const _: () = assert!(MENU_ARROW_Y + ARROW_HEIGHT <= HEIGHT);
pub const MENU_TEXT_X: usize = MENU_ACTOR_COL * CELL + FACE + 8;
/// "Normal" goes 42 from the level, as in RM2k.
pub const MENU_STATUS_DX: usize = 42;
/// A condition goes where "Normal" is, in its colour —`DrawActorState`—:
/// composed over the row's cells from `MENU_STATE_COL` to the row's end, on
/// the level's line, **one pixel right of where a strip starts**, because
/// "Normal" is baked two pixels into its cell and a strip starts one in:
/// the cartridge moves the composed stage a pixel —see `menu_state_paint`
/// in the runtime—. The name is cut at `MENU_STATE_PX`, the pixels left to
/// the screen's edge.
pub const MENU_STATE_COL: usize = (MENU_TEXT_X + MENU_STATUS_DX) / CELL;
pub const MENU_STATE_COLS: usize = COLS - MENU_STATE_COL;
pub const MENU_STATE_SHIFT: usize = 1;
pub const MENU_STATE_PX: usize = MENU_STATE_COLS * CELL - SCR_TEXT_X - MENU_STATE_SHIFT;
const _: () = assert!(
    (MENU_TEXT_X + MENU_STATUS_DX) % CELL == SCR_TEXT_X + MENU_STATE_SHIFT,
    "a condition is composed one pixel right of a strip, where Normal is"
);
/// The skills screen's condition goes in BG2's palette 4, with its colour
/// uploaded when the screen is drawn: the text screens use 0 to 3 and the
/// windows start past the eighth —`CM_BORDER_CGRAM`—.
pub const SK_STATE_PALETTE: usize = 4;
pub const MENU_PARTY_ROWS: usize = 4;
/// The current HP: three digits **one cell each**, for the same reason as
/// the gold. They go on the third line of the actor's row, where the gold
/// digits land aligned; the maximum goes after, with the slash.
pub const MENU_HP_DIGITS: usize = 3;
pub const MENU_HP_COL: usize = 21;
pub const MENU_HP_ROW: usize = 4;
pub const MENU_MAX_X: usize = (MENU_HP_COL + MENU_HP_DIGITS) * CELL;
/// Where, inside the actor's row, the three strips the cartridge composes
/// with glyphs land: the name, the two level digits and the maximum.
pub const MENU_NAME_COL: usize = MENU_TEXT_X / CELL;
pub const MENU_NAME_COLS: usize = COLS - MENU_NAME_COL;
pub const MENU_NAME_ROW: usize = 0;
pub const MENU_LEVEL_COL: usize = (MENU_TEXT_X + 2 * font::WIDTH) / CELL;
pub const MENU_LEVEL_ROW: usize = LINE / CELL;
pub const MENU_MAX_COL: usize = MENU_MAX_X / CELL;
/// The slash and up to three digits: "/168".
pub const MENU_MAX_DIGITS: usize = 4;
/// How far apart a member's lines go on the pause menu: the name, the
/// level, the HP, the SP and the experience, **all the same**. In the
/// tilemap the four in cells go every [`LINE`], two cells each, with the
/// tiles and the texts of the slot screen and the actor choice; on screen
/// each is raised over the one before it by the blank rows a line has above
/// its glyphs, `GLYPH_DY`, which nothing is drawn on. So this is the least
/// that cuts no glyph, and the five lines and the bar's margins fill the
/// row —see `MENU_BAR`—.
///
/// The faces, the commands and the gold are on the same layer and do not
/// move: the menu is in mode 2, where BG3 is no layer but each column's
/// scroll —"offset per tile"—, and an HDMA says at which line the text's
/// columns take the next one. See `menu_lines.s` in the runtime. Until
/// 2026-12-22 the four went at the tilemap's 16 and the experience, in
/// sprites, 11 under the SP: five at 16 are 80 lines and the row has 72.
pub const MENU_LINE_STEP: usize = LINE - GLYPH_DY;
/// The lines of a member that go in cells: all but the experience's.
pub const MENU_CELL_LINES: usize = 4;
/// The tilemap row from which the menu keeps the offsets of its text's
/// columns: a blank row, another that does not move them, and one per line
/// after the first. The panel, the gold and the commands end above it.
pub const MENU_OFFSETS_ROW: usize = HEIGHT / CELL - 1;
const _: () = assert!(
    MENU_OFFSETS_ROW + 1 + MENU_CELL_LINES <= 32
        && MENU_SHOWN * MENU_LIST_ROWS <= MENU_OFFSETS_ROW
        && (MENU_GOLD_Y + LINE).div_ceil(CELL) <= MENU_OFFSETS_ROW,
    "the menu's column offsets are on rows of its tilemap that show"
);
/// What the last line in cells is raised; the blank lines a row has under
/// it have to be as many, for the next one to start unraised.
pub const MENU_RAISED: usize = (MENU_CELL_LINES - 1) * (LINE - MENU_LINE_STEP);
const _: () = assert!(MENU_CELL_LINES * LINE + MENU_RAISED <= MENU_LIST_ROWS * CELL);
/// The experience, the third line of `Window_MenuStatus`: the term in
/// colour 1, and the current one and the next level's, six digits each with
/// the slash in between, `"%6d/%6d"` like `DrawActorExp`.
///
/// **It goes in sprites, not in the tilemap**: RM2k's two columns do not
/// fit in 256 pixels, and a fifth line of cells does not fit in the row. In
/// sprites it goes at the font's six pixels, on the next line's height. The
/// tiles are the bank's own glyphs.
pub const MENU_EXP_X: usize = MENU_TEXT_X;
pub const MENU_EXP_Y: usize = GLYPH_DY + MENU_CELL_LINES * MENU_LINE_STEP;
pub const MENU_EXP_NUM_DX: usize = 12;
pub const MENU_EXP_DIGITS: usize = 6;
pub const MENU_EXP_LETTERS: usize = 2 * MENU_EXP_DIGITS + 1;
/// The term, "Ex" in A Blurred Line: twelve pixels, two cells wide.
pub const MENU_EXP_TERM_CELLS: usize = 2;
/// The SP on the pause menu, in cells —`MENU_SP_ROW`—: the term is
/// `sp_short`, two cells like the experience's, in the HP term's column,
/// and the number is the HP's —`"%3d"`, the slash and the maximum— one cell
/// per letter, right under the HP's cells. The actor choice writes the same
/// line beside the HP: `TARGET_SP_COL`.
pub const MENU_SP_X: usize = MENU_TEXT_X;
pub const MENU_SP_TERM_CELLS: usize = 2;
// The number goes right after the term, on both screens: the cartridge
// writes them from the term's cell —see `menu_sp_put`—.
const _: () = assert!(MENU_SP_X / CELL + MENU_SP_TERM_CELLS == MENU_HP_COL);
/// The current SP, the slash and the maximum: the HP's seven cells.
pub const MENU_SP_LETTERS: usize = MENU_HP_DIGITS + MENU_MAX_DIGITS;

// --- the item screen ---------------------------------------------------------
//
// `Scene_Item`: on top the description of the marked item and below the
// inventory list with how many there are, in **one** column —RM2k's two do
// not fit—. The text goes **one letter per cell**: the screen carries its own
// bank with each font character in two cells, in four colours, and the
// cartridge writes two tilemap words per letter. That way the cost does not
// depend on how many items there are.
pub const ITEM_DESC_Y: usize = 8;
pub const ITEM_DESC_COL: usize = 1;
/// The description's cells: a line takes [`DESC_WIDTH_PX`].
pub const ITEM_DESC_WIDTH: usize = 30;
/// The pixels a description line may take: its cells, from where a text
/// starts inside its first one.
pub const DESC_WIDTH_PX: usize = ITEM_DESC_WIDTH * CELL - SCR_TEXT_X;
pub const ITEM_DESC_LINES: usize = 2;
/// With ten rows from 56 both windows leave the same spacing as RM2k.
pub const ITEM_LIST_Y: usize = 56;
pub const ITEM_ROWS: usize = 10;
pub const ITEM_CURSOR_COL: usize = 1;
/// x = 24.
pub const ITEM_NAME_COL: usize = 3;
/// The longest name in A Blurred Line.
pub const ITEM_NAME_WIDTH: usize = 20;
pub const ITEM_COLON_COL: usize = 27;
/// Two digits, 28 and 29.
pub const ITEM_DIGITS_COL: usize = 28;
/// The characters the font has: from the space to the tilde.
pub const ITEM_FIRST_CHAR: usize = font::FIRST as usize;
pub const ITEM_CHARS: usize = font::GLYPHS;
/// The font variants: the index is what the cartridge carries, and also
/// its palette. `ITEM_UP` is system colour 2, `Window_EquipStatus`'s "goes
/// up" one, and only the equipment screen uses it for a parameter's new
/// value, so it carries **only the digits**: the whole font in one more
/// colour is some 150 tiles the battle's bank does not have. `ITEM_RED` is
/// colour 1, the red of the terms, and goes **whole**: tiles are
/// deduplicated by index and the red's gradient lands on the same indices
/// as the white's, so it is ten more tiles.
pub const ITEM_WHITE: usize = 0;
pub const ITEM_GRAY: usize = 1;
pub const ITEM_UP: usize = 2;
pub const ITEM_RED: usize = 3;
/// The system colour of each variant.
pub const ITEM_COLORS: [i32; 4] = [0, 3, 2, 1];
pub const ITEM_UP_CHARS: &str = "0123456789 ";
/// How far the font bank can grow: the battle uploads it and then writes
/// its scene's tilemap at VRAM word $3800, which is tile 384 counting from
/// the bank's base.
pub const ITEMS_TILES_MAX: usize = (0x3800 - 0x2000) / 16;
/// The screen's windows, like `Scene_Item`: the help one on top and the
/// list one below, the System's, right against each other. The help one is
/// taller than RM2k's —32— because the description goes on two lines.
///
/// They go on **BG1**, and the text stays on BG2: that way the text does
/// not have to know anything about the windows. At 8bpp a pixel is
/// directly its colour-memory entry: the frame's colours go from
/// `ITEM_BORDER_CGRAM`, after the four text palettes, and black is 0, the
/// transparent one.
pub const ITEM_HELP_HEIGHT: usize = 48;
pub const ITEM_WINDOWS: [Rect; 2] = [
    (0, 0, WIDTH, ITEM_HELP_HEIGHT),
    (0, ITEM_HELP_HEIGHT, WIDTH, HEIGHT - ITEM_HELP_HEIGHT),
];
pub const ITEM_BORDER_CGRAM: usize = 4 * MENU_CGRAM;
/// The windows' tilemap: where the battle puts its scene's, so nothing of
/// this screen is there.
pub const ITEM_BORDER_MAP: usize = 0x3800;
/// The list's cursor is the System's —RM2k's red bar—: four pixels wider
/// than the text on each side.
pub const ITEM_BAR_X: usize = ITEM_NAME_COL * CELL - 4;
pub const ITEM_BAR_WIDTH: usize = (ITEM_DIGITS_COL + 2 - ITEM_NAME_COL) * CELL + 8;

/// How many colour-memory entries a 4bpp palette takes: the menu's, at the
/// bottom because a 4bpp BG only reaches the low ones.
pub const MENU_CGRAM: usize = 16;

// --- the text layer ------------------------------------------------------------
//
// The text screens' text is composed —see `text_layer.s` in the runtime—: a
// write starts at a cell, and its letters go one after the other at their own
// advance, each line in two cell rows of its own tiles.
/// Where a text starts inside its first cell, in x: the pixel the
/// one-letter-per-cell font drew its letters from, so the text did not move.
pub const SCR_TEXT_X: usize = 1;
/// And where the glyph's first row goes, inside the line's two cell rows.
pub const SCR_TEXT_Y: usize = 2;

/// A window: x, y, width and height.
pub type Rect = (usize, usize, usize, usize);

// --- the actor choice --------------------------------------------------------
//
// `Scene_ActorTarget` at 256 wide: **the item's line on top and the party
// below, the whole width**. RM2k puts the item's name and its count in two
// windows on the left, 136 pixels, and the party in a window of 184 beside
// them, with each face's 48 and its text in two columns; at 256 the two
// sides do not fit: until 2026-11-02 the left column was 104 pixels, a
// name of more than eleven letters went on two lines, and a face that
// fills its 48 —Zounds'— was drawn over the windows' frames. It is taro's
// layout, from that day, for every game: every one of the nine ports has
// faces, and one layout is one screen to draw and to test. See the
// divergence `the-actor-choice-layout` in the book.
//
// * **The item's line**: one System window, 32 pixels —RM2k's help
//   window's—, with the name on the left, composed in the menu's bank like
//   the actors' names, and the term and the count on the right, as
//   `Window_TargetStatus` writes them. The term —"Owned Items", or the
//   skill's `sp_cost`— is **baked into BG1**, in red at the font's six
//   pixels: the red has no free palette on BG2. The count goes with the
//   glyphs, one per cell.
// * **The party**: four rows of 48 pixels, a face's height, from y = 32 to
//   the screen's last line, **without a window**, like the pause menu's
//   panel: four rows and a window's two frames are 208 lines, and with the
//   item's line 240 —RM2k's height, not the console's—. Each row is
//   `Window_ActorTarget`'s: the face, and three lines of text beside it
//   —the name; the level and the condition; the HP, and the SP beside them,
//   where RM2k puts them under the HP—. It is the menu's block, six cells,
//   moved to the left edge.
//
// It is only for medicines and healing skills: whom to equip is chosen on
// the pause menu, with `MENU_BAR`.
pub const TARGET_HEADER_HEIGHT: usize = 32;
pub const TARGET_WINDOWS: [Rect; 1] = [(0, 0, WIDTH, TARGET_HEADER_HEIGHT)];
/// The item's line: y = 8, its two cells inside the window's frame.
pub const TARGET_HEADER_ROW: usize = 1;
pub const TARGET_NAME_COL: usize = 1;
pub const TARGET_NAME_ROW: usize = TARGET_HEADER_ROW;
/// The name's letters and cells at most, what the cartridge stores of it
/// and hands `tl_strip`. What shows of it is what fits before the term
/// —see `texts::target_text`—: the converter cuts it there, by pixels, so
/// a name is never cut by its letters while it has room. Measured on
/// 2026-11-02: sixteen letters cut ABL's "Strength Potion-ATK", 113 pixels,
/// and twenty-two Zounds' "Tostado de Jamón y Queso", 128 pixels with its
/// icon's two halves, both with room for them. Thirty are the window's
/// cells past the name's column, so the strip never leaves the line.
pub const TARGET_NAME_WIDTH: usize = COLS - 2;
/// The count, or a skill's cost: its last digit goes in the window's last
/// cell before its frame, this is the one after it.
pub const TARGET_COUNT_END: usize = COLS - 2;
/// The places of a count of items.
pub const TARGET_COUNT_DIGITS: usize = 2;
pub const TARGET_COUNT_ROW: usize = TARGET_HEADER_ROW;
/// The term ends this far left of the count, and the name this far left of
/// the term: the term is right-aligned to the count, so a longer one leaves
/// the name less room.
pub const TARGET_TERM_GAP: usize = 4;
/// For a skill the count is its cost, and the term next to it the
/// database's `sp_cost`, as `Window_TargetStatus` writes it.
pub const TARGET_TERM_COST: &str = "sp_cost";
/// The party: the cell row of its first row, how many cells a row is, and
/// the column of the menu's block —the face's left edge, eight pixels in,
/// like the item's line—.
pub const TARGET_PARTY_ROW: usize = TARGET_HEADER_HEIGHT / CELL;
pub const TARGET_ROW_CELLS: usize = MENU_ACTOR_ROWS;
pub const TARGET_ACTOR_COL: usize = 1;
const _: () = assert!(
    (TARGET_PARTY_ROW + MENU_PARTY_ROWS * TARGET_ROW_CELLS) * CELL == HEIGHT,
    "the actor choice's four rows end on the screen's last line"
);
/// Where the text of a row starts: the face's 48 and eight more, as in
/// `Window_ActorTarget` —`48 + 8`—.
pub const TARGET_TEXT_X: usize = TARGET_ACTOR_COL * CELL + FACE + 8;
/// The SP: the term two cells past the HP's maximum, on the HP's line, and
/// the number right after it, one cell per letter, like the HP's. RM2k
/// draws them under the HP, on the condition's line; here the condition
/// shares the level's, as on the pause menu.
pub const TARGET_SP_COL: usize =
    TARGET_ACTOR_COL + MENU_MAX_COL - MENU_ACTOR_COL + MENU_MAX_DIGITS + 2;
const _: () = assert!(
    TARGET_SP_COL + MENU_SP_TERM_CELLS + MENU_SP_LETTERS < COLS,
    "the actor choice's SP line goes past the screen"
);
/// The bar on a party row, `Window_ActorTarget`'s: from four pixels left of
/// the text —`48 + 4`, past the face, which it does not cover— to as far
/// from the right edge as the face is from the left. Over the row's three
/// lines, and **its top on the face's top**: RPG_RT's cursor rectangle is
/// the row's, `{48 + 4, index * 58, 120, 48}`, the face's height from the
/// face's line. So the edges go at y = 0 and y = 47, the row's 48: the
/// name's ink starts at y = 3 of the row, under the edge and two lines of
/// red, and the HP's ends at y = 44 with its shadow, over two.
///
/// Measured against the captures on 2026-11-01: from y = 2 the red started
/// on the name's top row of ink, which is the pixel taro saw left out; it
/// went to y = 1 then, a line under the face's top, which taro saw on
/// 2026-12-14.
pub const TARGET_BAR: Rect = (
    TARGET_TEXT_X - 4,
    0,
    WIDTH - TARGET_ACTOR_COL * CELL - (TARGET_TEXT_X - 4),
    TARGET_ROW_CELLS * CELL,
);
/// How many cell rows a bar on a party row of the actor choice reaches:
/// the row's own.
pub const BAR_CELL_ROWS: usize = (TARGET_BAR.1 + TARGET_BAR.3).div_ceil(CELL);
const _: () = assert!(BAR_CELL_ROWS == TARGET_ROW_CELLS);
/// The bar on the pause menu, where `Scene_Menu` chooses whom to equip
/// over its own party panel —there are no windows under it, so it is drawn
/// over nothing—: four pixels left of the text to the screen's edge, its
/// top on the face's, like `TARGET_BAR`, and as tall as the row, as
/// RPG_RT's: two lines of red over the name, whose ink starts at y = 3, and
/// two under the experience, whose ink ends at y = 68. Until 2026-12-22 it
/// reached three lines into the next row, and until 2026-12-14 it started
/// at y = 1, a line under the face's top.
pub const MENU_BAR: Rect = (
    MENU_TEXT_X - 4,
    0,
    WIDTH - MENU_TEXT_X,
    MENU_LIST_ROWS * CELL,
);
/// The command cursor on the pause menu, on the first command:
/// `Window_Command`'s, four pixels left of the text and the window's width
/// minus eight —the column's plus eight—, one command tall. Measured against
/// RPG_RT 2015 under Wine on 2026-10-16: on a command window at x = 0 its
/// red goes from x = 5 to 82, inside the System's dark pixel of edge. It
/// goes on BG1 with `MENU_BAR`'s tiles, and stays on
/// the command while that bar chooses an actor, as in RM2k. Until
/// 2026-10-16 it was a ">" of the menu's text in the column before.
pub const MENU_CMD_BAR: Rect = (
    MENU_OPT_COL * CELL - 4,
    MENU_OPT_Y,
    MENU_OPT_COLS * CELL + 8,
    MENU_OPT_STEP,
);
/// The pause menu's bars —[`MENU_BAR`] and [`MENU_CMD_BAR`]— have tiles of
/// their own, at 4bpp, because mode 2 has no layer of 8bpp; they go where
/// the actor choice's, and their colours in the first palette the menu's
/// faces leave.
pub const MENU_BARS_PALETTE: usize = face_slot_palette(MENU_FACE_SLOTS);
pub const MENU_BARS_TILES_MAX: usize = (TARGET_MAP - TARGET_VRAM) / 16;
/// BG1's colours: those of sprite palette 0, which on this screen are off.
/// There is no room in 0..127: they are the menu bank's palettes.
pub const TARGET_CGRAM: usize = 128;
pub const TARGET_COLORS_MAX: usize = 16;
/// BG1's tiles and tilemap, after the menu's tilemap: BG1 has its own base
/// at $4000, so they do not touch BG2's bank.
pub const TARGET_VRAM: usize = 0x4000;
pub const TARGET_MAP: usize = 0x4800;

// --- the skills screen --------------------------------------------------------
//
// `Scene_Skill`: the description of the skill under the cursor on top, the
// actor's status line below it, and the list in two columns, which reads by
// rows. A full screen like the custom menus —see `custom_menu.s` in the
// runtime—: its text takes the whole VRAM below the windows' tilemap, which
// a page of eight rows needs, and the map comes back as from a big picture.
//
// **Eight rows and a description in two lines**, where RM2k has ten rows and
// one: RM2k's font is smaller and its screen taller, and here a whole
// description does not fit in one line —a third of A Blurred Line's are
// wider than a line—. 48 + 32 + 144 lines are the 224 of the screen. See the
// divergence `the-skills-screen` in the book.
pub const SK_HELP_HEIGHT: usize = ITEM_HELP_HEIGHT;
pub const SK_STATUS_Y: usize = SK_HELP_HEIGHT;
pub const SK_LIST_Y: usize = SK_STATUS_Y + 32;
pub const SK_WINDOWS: [Rect; 3] = [
    (0, 0, WIDTH, SK_HELP_HEIGHT),
    (0, SK_STATUS_Y, WIDTH, SK_LIST_Y - SK_STATUS_Y),
    (0, SK_LIST_Y, WIDTH, HEIGHT - SK_LIST_Y),
];
/// The description's two lines, as the item screen's, cut where the item
/// screen cuts —[`crate::texts::description_spans`]—.
pub const SK_HELP_ROW0: usize = 1;
pub const SK_HELP_COL: usize = 1;
/// The status line, `Window_SkillStatus`'s: the name, the level term and
/// the level, the state, and the HP and the SP with their maximums, the
/// terms in system colour 1. At 256 pixels and with A Blurred Line's font
/// —six pixels a digit— the SP's run ends at 243, before the frame, with
/// the name cut at six cells.
pub const SK_STATUS_ROW: usize = SK_STATUS_Y / CELL + 1;
pub const SK_NAME_COL: usize = 1;
pub const SK_NAME_WIDTH: usize = 6;
pub const SK_LEVEL_COL: usize = 7;
pub const SK_LEVEL_NUM_COL: usize = 8;
pub const SK_STATE_COL: usize = 10;
pub const SK_STATE_WIDTH: usize = 5;
pub const SK_HP_COL: usize = 15;
pub const SK_HP_NUM_COL: usize = 17;
pub const SK_SP_COL: usize = 23;
pub const SK_SP_NUM_COL: usize = 25;
/// The list: the battle's two columns —the name cut at its cells, a dash
/// and the cost, `list_columns` in `rm2k-snes-battle` by the places the
/// game's costs take—, in eight rows that scroll. **The dash and the cost are one run**, from the
/// dash's cell: the cartridge writes the number where the dash left the
/// pen, and the text layer continues a write that starts there in the same
/// colour, as the battle's list does.
pub const SK_LIST_ROW0: usize = SK_LIST_Y / CELL + 1;
pub const SK_ROWS: usize = 8;
pub const SK_COLUMNS: usize = 2;
pub const SK_COLUMN_DX: usize = 16;
pub const SK_NAME_DX: usize = 1;
const _: () = assert!(SK_NAME_DX as i64 == rm2k_snes_battle::screen::BA_SKILL_NAME_COL);
/// The bar, per column: x and width, the battle's lists'. Each column's
/// stays in its half of the screen —cells 0 to 15 and 16 to 31—, which is
/// what lets the cartridge keep a bar as half a row of BG1's tilemap.
pub const SK_BARS: [(usize, usize); 2] = [(4, 124), (132, 120)];
pub const SK_HALF_COLS: usize = COLS / 2;

// --- equipment ---------------------------------------------------------------
//
// `Scene_Equip`: the actor, its four parameters, the five slots with what it
// has equipped, and on choosing a slot the list of what can go there, with
// the parameters that would result. The list **replaces** the slots while
// choosing. The actor and the slots do not fit side by side, so there are
// three windows, one below the other: the help, same as the item screen's;
// the actor's, with its parameters in one column; and the bottom one, which
// shows the slots or the list.
pub const EQ_WEAPON: usize = rm2k_rules::actor::SLOT_WEAPON;
pub const EQ_SHIELD: usize = rm2k_rules::actor::SLOT_SHIELD;
/// How many equipment slots an RM2k actor has: weapon, shield, armor,
/// helmet, accessory.
pub const EQUIPMENT_SLOTS: usize = rm2k_rules::actor::EQUIPMENT_SLOTS;
pub const EQ_STATUS_Y: usize = ITEM_HELP_HEIGHT;
/// Four parameters of 16, and RM2k's spacing.
pub const EQ_BOTTOM_Y: usize = 128;
pub const EQ_WINDOWS: [Rect; 3] = [
    (0, 0, WIDTH, ITEM_HELP_HEIGHT),
    (0, EQ_STATUS_Y, WIDTH, EQ_BOTTOM_Y - EQ_STATUS_Y),
    (0, EQ_BOTTOM_Y, WIDTH, HEIGHT - EQ_BOTTOM_Y),
];
pub const EQ_ACTOR_ROW: usize = EQ_STATUS_Y / CELL + 1;
/// Two cells of spacing, and twelve letters up to 30.
pub const EQ_ACTOR_COL: usize = 19;
pub const EQ_PARAMS: [(usize, usize); 4] = [
    (EQ_ACTOR_ROW, 1),
    (EQ_ACTOR_ROW + 2, 1),
    (EQ_ACTOR_ROW + 4, 1),
    (EQ_ACTOR_ROW + 6, 1),
];
/// The value, three digits from here, with spacing.
pub const EQ_PARAM_VALUE: usize = 9;
/// ">" and the new value, while choosing.
pub const EQ_PARAM_ARROW: usize = 12;
pub const EQ_SLOT_ROW0: usize = EQ_BOTTOM_Y / CELL + 1;
/// The three windows start their text in the same column, the
/// parameters'.
pub const EQ_TEXT_COL: usize = EQ_PARAMS[0].1;
/// The term and what is equipped go together, with no cell in between: that
/// is how RM2k puts them, and how the longest name fits before where the
/// bar ends.
pub const EQ_SLOT_TERM_COL: usize = EQ_TEXT_COL;
/// "Right Hand".
pub const EQ_SLOT_TERM_WIDTH: usize = 10;
pub const EQ_SLOT_NAME_COL: usize = EQ_SLOT_TERM_COL + EQ_SLOT_TERM_WIDTH;
/// Up to column 29, like the item count.
pub const EQ_SLOT_NAME_WIDTH: usize = 19;
pub const EQ_LIST_ROW0: usize = EQ_SLOT_ROW0;
/// 17 + 5 * 2 = 27: the bottom frame.
pub const EQ_LIST_ROWS: usize = 5;
pub const EQ_LIST_NAME_COL: usize = EQ_TEXT_COL;
/// The bars, four pixels wider than the text on each side, as on the item
/// screen: x and width.
pub const EQ_BAR_SLOT: (usize, usize) = (
    EQ_TEXT_COL * CELL - 4,
    (ITEM_DIGITS_COL + 2 - EQ_TEXT_COL) * CELL + 8,
);
pub const EQ_BAR_LIST: (usize, usize) = EQ_BAR_SLOT;

// --- the shop ----------------------------------------------------------------
//
// `Scene_Shop`. On the main one, the shopkeeper's greeting and the commands.
// Buying shows what it sells with its price —in gray what the gold does not
// cover or is already at 99— and the gold, how many are owned and how many
// the party has equipped; selling, the inventory at half price. Once one is
// chosen, the quantity. After each purchase or sale the message says "done"
// for one second.
//
// At 256x224 and with 8-pixel letters, the list and RM2k's right column **do
// not fit side by side**, so the right column goes down, between the list and
// the message: "Owned Items" and "Equipped Items" in one window, and the
// party —`Window_ShopParty`, RM2k's 136x48— in another to its right. The
// gold, which was RM2k's third window of that column, goes to the right end
// of the message window, whose line is a short one in every mode that shows
// the party. There are three layouts, which share the help on top: the main
// one, the buy one —which the sale's quantity and both "done"s use too— and
// the sell one.
//
// Until 2026-10-15 the gold had the party's place and there was no party:
// the three ways of making room for it that were drawn are in the
// `party-in-the-shop` task, and this one kept the list's five rows.
pub const TI_MAIN: usize = 0;
pub const TI_BUY: usize = 1;
pub const TI_COUNT_BUY: usize = 2;
pub const TI_BOUGHT: usize = 3;
pub const TI_SELL: usize = 4;
pub const TI_COUNT_SALE: usize = 5;
pub const TI_SOLD: usize = 6;
/// Frames the "done" lasts: `DEFAULT_FPS`.
pub const TI_SECOND: usize = 60;
pub const TI_LAYER_MAIN: usize = 0;
pub const TI_LAYER_BUY: usize = 1;
pub const TI_LAYER_SALE: usize = 2;
pub const TI_LAYER_OF_MODE: [usize; 7] = [
    TI_LAYER_MAIN,
    TI_LAYER_BUY,
    TI_LAYER_BUY,
    TI_LAYER_BUY,
    TI_LAYER_SALE,
    TI_LAYER_BUY,
    TI_LAYER_BUY,
];
pub const TI_MIDDLE_Y: usize = ITEM_HELP_HEIGHT;
/// The main one: the message at the bottom with two lines and the three
/// commands **right after the message**, as in RM2k: with a one-line
/// greeting they start one line higher.
pub const TI_MAIN_MSG_Y: usize = 128;
pub const TI_MAIN_MSG_ROW: usize = TI_MAIN_MSG_Y / CELL + 1;
/// 16 pixels further in than the message: RM2k.
pub const TI_COMMAND_COL: usize = 3;
/// The first, with a one-line greeting.
pub const TI_COMMAND_POSITIONS: usize = 4;
/// The buy one: the count and the party under the list, side by side, and
/// the one-line message with the gold at its right end.
pub const TI_STATUS_Y: usize = 144;
pub const TI_MSG_Y: usize = 192;
/// The party's window: RM2k's, 136 wide and as high as the band.
pub const TI_PARTY_W: usize = 136;
pub const TI_PARTY_X: usize = WIDTH - TI_PARTY_W;
pub const TI_MSG_ROW: usize = TI_MSG_Y / CELL + 1;
pub const TI_OWNED_ROW: usize = TI_STATUS_Y / CELL + 1;
pub const TI_CARRIED_ROW: usize = TI_OWNED_ROW + 2;
pub const TI_STATUS_COL: usize = 1;
/// Two digits, up to the frame.
pub const TI_STATUS_NUM: usize = TI_PARTY_X / CELL - 3;
/// On the message's line.
pub const TI_GOLD_ROW: usize = TI_MSG_ROW;
/// The column the currency term starts at, for a term of `width` pixels:
/// the last one from which it ends inside the window. The gold's last digit,
/// and the total's, is in the column before.
///
/// It is RM2k's `DrawCurrencyValue` —the term against the window's right
/// edge, and the number ending where the term starts— to the cell: a cell of
/// the text layer has one palette, so the white number and the red term
/// cannot share one, and what the term does not fill of its cells, less than
/// one, is left at the edge and not between the two. With no term, the
/// number ends at the edge itself. Until 2026-12-26 the number's place was
/// fixed, with room for some two letters after it, and `Taler` went over the
/// frame.
pub fn ti_currency_col(width: usize) -> usize {
    let taken = if width > 0 { SCR_TEXT_X + width } else { 0 };
    (WIDTH - CELL).saturating_sub(taken) / CELL
}
/// The party, as `Window_ShopParty` draws it —measured against the
/// original on 2026-10-15—: each member's CharSet facing down, 24x32, from
/// four pixels in and 32 apart, and the arrow from the System 20 to the
/// right and 24 down of its member, over the member's last four columns.
/// Four at most.
pub const TI_PARTY_MEMBERS: usize = 4;
pub const TI_PARTY_X0: usize = TI_PARTY_X + 4;
pub const TI_PARTY_Y0: usize = TI_STATUS_Y + 4;
pub const TI_PARTY_STEP: usize = 32;
pub const TI_ARROW_DX: usize = 20;
pub const TI_ARROW_DY: usize = 24;
/// Each walking frame and each arrow frame lasts twelve frames: easyrpg's
/// `anim_rate`. The walk goes 0, 1, 2, 1 and the arrows 0, 1, 2, 3.
pub const TI_PARTY_RATE: usize = 12;
/// The kinds of arrow, in the order of their rows in the System —at x 128,
/// four frames of 8x8—: it goes up, it stays the same, it goes down, it is
/// already on.
pub const TI_ARROW_UP: usize = 0;
pub const TI_ARROW_SAME: usize = 1;
pub const TI_ARROW_DOWN: usize = 2;
pub const TI_ARROW_EQUIPPED: usize = 3;
pub const TI_ARROW_KINDS: usize = 4;
pub const TI_ARROW_FRAMES: usize = 4;
pub const TI_LIST_ROW0: usize = TI_MIDDLE_Y / CELL + 1;
pub const TI_LIST_COL: usize = 1;
/// 7 + 5 * 2 = 17: the bottom frame.
pub const TI_LIST_ROWS_BUY: usize = 5;
pub const TI_LIST_ROWS_SALE: usize = 8;
/// The price's last digit.
pub const TI_PRICE_COL: usize = 29;
/// The quantity: the item, "x" and the two digits, which carry the bar, and
/// the total below.
pub const TI_COUNT_ROW: usize = TI_LIST_ROW0 + 2;
pub const TI_COUNT_X_COL: usize = 24;
pub const TI_COUNT_COL: usize = 26;
pub const TI_TOTAL_ROW: usize = TI_COUNT_ROW + 4;
/// The windows of each layout, under the help on top.
pub fn ti_windows(layer: usize) -> Vec<Rect> {
    match layer {
        TI_LAYER_MAIN => vec![
            (0, TI_MIDDLE_Y, WIDTH, TI_MAIN_MSG_Y - TI_MIDDLE_Y),
            (0, TI_MAIN_MSG_Y, WIDTH, HEIGHT - TI_MAIN_MSG_Y),
        ],
        TI_LAYER_BUY => vec![
            (0, TI_MIDDLE_Y, WIDTH, TI_STATUS_Y - TI_MIDDLE_Y),
            (0, TI_STATUS_Y, TI_PARTY_X, TI_MSG_Y - TI_STATUS_Y),
            (TI_PARTY_X, TI_STATUS_Y, TI_PARTY_W, TI_MSG_Y - TI_STATUS_Y),
            (0, TI_MSG_Y, WIDTH, HEIGHT - TI_MSG_Y),
        ],
        _ => vec![
            (0, TI_MIDDLE_Y, WIDTH, TI_MSG_Y - TI_MIDDLE_Y),
            (0, TI_MSG_Y, WIDTH, HEIGHT - TI_MSG_Y),
        ],
    }
}
/// The bars, x and width. The lists' are the equipment one; the commands'
/// starts where the message does and ends where the others do; the
/// quantity's goes over the two digits.
pub const TI_BAR_LIST: (usize, usize) = (
    TI_LIST_COL * CELL - 4,
    (TI_PRICE_COL + 1 - TI_LIST_COL) * CELL + 8,
);
pub const TI_BAR_COMMAND: (usize, usize) = (12, TI_BAR_LIST.0 + TI_BAR_LIST.1 - 12);
pub const TI_BAR_COUNT: (usize, usize) = (TI_COUNT_COL * CELL - 4, 2 * CELL + 8);
/// Where they go in VRAM: the tiles with **their own BG1 base** —there is
/// no room left in the font's—, and the tilemap where the items' is.
pub const TI_VRAM: usize = 0x4000;
pub const TI_MAP: usize = ITEM_BORDER_MAP;
/// The terms of a message set, in the order the cartridge indexes them, by
/// the database's name without the set's number: `shop_greeting1` is the
/// first of set 0. The first two, the greetings, go on the main screen's
/// two-line message; the rest, on a one-line one.
pub const TI_TERMS: [&str; 11] = [
    "shop_greeting",
    "shop_regreeting",
    "shop_buy",
    "shop_sell",
    "shop_leave",
    "shop_buy_select",
    "shop_buy_number",
    "shop_purchased",
    "shop_sell_select",
    "shop_sell_number",
    "shop_sold",
];
/// How many message sets `OpenShop` can ask for.
pub const TI_TERM_SETS: usize = 3;
pub const TI_TERM_OWNED: &str = "possessed_items";
pub const TI_TERM_CARRIED: &str = "equipped_items";

/// The layout's cursor positions, in the order the cartridge counts them:
/// `(x, width, row)`, with `row` the first of the two cell rows it covers.
pub fn shop_bars(layer: usize) -> Vec<(usize, usize, usize)> {
    if layer == TI_LAYER_MAIN {
        return (0..TI_COMMAND_POSITIONS)
            .map(|n| {
                (
                    TI_BAR_COMMAND.0,
                    TI_BAR_COMMAND.1,
                    TI_MAIN_MSG_ROW + 2 + 2 * n,
                )
            })
            .collect();
    }
    let rows = if layer == TI_LAYER_BUY {
        TI_LIST_ROWS_BUY
    } else {
        TI_LIST_ROWS_SALE
    };
    let mut bars: Vec<_> = (0..rows)
        .map(|f| (TI_BAR_LIST.0, TI_BAR_LIST.1, TI_LIST_ROW0 + 2 * f))
        .collect();
    if layer == TI_LAYER_BUY {
        bars.push((TI_BAR_COUNT.0, TI_BAR_COUNT.1, TI_COUNT_ROW));
    }
    bars
}

// --- the name screen ------------------------------------------------------------
//
// `Scene_Name`: RM2k's three windows, 256x224 from (32, 8) of its screen, so
// the console's whole one. See `name_screen`.
/// The face's window, the name's and the keyboard's.
pub const NM_WINDOWS: [Rect; 3] = [(0, 0, 64, 64), (64, 32, 192, 32), (0, 64, WIDTH, 160)];
/// The keyboard: ten places by nine rows of 16 lines, its first row's cells
/// and the cell column of each place, 24 pixels apart and a cell more
/// halfway.
pub const NM_COLUMNS: usize = 10;
pub const NM_ROWS: usize = 9;
pub const NM_KEYS_ROW: usize = 9;
pub const NM_KEY_COLS: [usize; NM_COLUMNS] = [1, 4, 7, 10, 13, 17, 20, 23, 26, 29];
pub const NM_DIGITS_ROW: usize = 6;
/// The button that ends, on the last places of the last row. RM2k's other
/// button, the one that turns the page, is on the two before: without a
/// page of symbols they are two more blank ones.
pub const NM_DONE_PLACES: usize = 2;
pub const NM_DONE_COL: usize = 26;
/// The cursor on a letter, and how far before it it starts.
pub const NM_KEY_CURSOR: usize = 16;
pub const NM_CURSOR_MARGIN: usize = 4;
/// The name: twelve letters at most, as RPG_RT since 2015, each in a place
/// of its own of twelve pixels: the first one's x, and its cell row.
pub const NM_LETTERS: usize = 12;
pub const NM_NAME_X: usize = 83;
pub const NM_NAME_DX: usize = 12;
pub const NM_NAME_ROW: usize = 5;
/// Its windows' tiles go where the shop's, and its tilemap too.
pub const NM_VRAM: usize = TI_VRAM;

// --- End Game ----------------------------------------------------------------
//
// `Scene_End`: two windows over black, the question and "Yes" / "No". In
// RM2k, at 320x240, the question is at y = 72 and the commands 48 further
// down, centered in x; here they are centered on 256 and moved up 8, half
// of the 16 missing rows.
pub const END_Y_QUESTION: usize = 72;
pub const END_Y_COMMANDS: usize = 72 + 48;
pub const END_Y_SHIFT: usize = (240 - HEIGHT) / 2;
/// `Window`'s borders.
pub const BORDER: usize = 8;
pub const END_YES: usize = 0;
pub const END_NO: usize = 1;
/// Which command the cursor marks on entering. The 2015 RPG_RT enters on
/// "Yes", measured under Wine; easyrpg-player enters on "No"
/// (`SetIndex(1)`). The original wins.
pub const END_DEFAULT_CHOICE: usize = END_YES;
pub const END_COLORS_MAX: usize = 16;
/// How many frames the fade to black of "Yes" lasts, and how long the
/// song's: the screen's measured on the 2015 RPG_RT —about 330 ms—, and the
/// song's is `Scene_End`'s `BgmFade(400)`.
pub const END_FADE_FRAMES: usize = 20;
pub const END_SONG_FADE_MS: usize = 400;

/// The INIDISP brightness on each frame of the fade to black: a straight
/// line from 15 to 0 in `END_FADE_FRAMES` steps, the last one black.
pub fn end_ramp() -> Vec<u8> {
    let last = END_FADE_FRAMES - 1;
    (0..END_FADE_FRAMES)
        .map(|n| (15 * (last - n) / last) as u8)
        .collect()
}

// --- the title's menu --------------------------------------------------------
//
// `Scene_Title`'s command window: the database's `new_game`, `load_game` and
// `exit_game` in a window of the System, as wide as the longest plus the
// borders and sixteen per option plus the borders tall, centred in x and
// with its bottom edge at 53/60 of the screen's height —easyrpg's
// `RepositionWindow`; at 320x240 it lands on the pixels of a capture of the
// 2015 RPG_RT, window, bar and text—. Here the screen is 224 tall, and the
// same fraction is kept rather than the pixels.
//
// It goes on **BG2, at four bits per pixel**, and not on BG1 with the
// picture: there the window would have to be mixed with the picture, a new
// tile for every cell it covers. The cursor **is not drawn separately**:
// one tilemap per selected option, and per whether there is a save —with
// none, `load_game` is greyed, as RPG_RT does—.
/// The bottom edge of the window, as a fraction of the screen's height.
pub const TITLE_BOTTOM: (usize, usize) = (53, 60);
/// The colour a command nobody can choose is written in: `Font::ColorDisabled`.
pub const INK_DISABLED: i32 = 3;
/// How many colours the menu has: BG2's palette 0, without the transparent.
pub const TITLE_COLORS: usize = 15;

// --- the gold window ---------------------------------------------------------
//
// RM2k's `Window_Message` opens a `Window_Gold`, 88x32, at the screen's right
// edge —at the top, or at the bottom when the message is at the top— when a
// message asks for it: `ShowInn` does. The same size here, at the right edge
// of 256: it is the System's window as RM2k draws it, and the number and the
// term fit as they are. It goes in objects: see `gold` in `message_window.rs`.
pub const GOLD_WIDTH: usize = 88;
pub const GOLD_HEIGHT: usize = 32;
/// Where its text starts: the contents' top, plus `DrawCurrencyValue`'s 2.
pub const GOLD_TEXT_Y: usize = BORDER + 2;

// --- the message window ------------------------------------------------------
//
// In RM2k the screen is 320x240 and the window takes 320x80 at the bottom;
// here the screen is 256x224, so the window is 256x80.
pub const WINDOW_WIDTH: usize = 256;
pub const WINDOW_HEIGHT: usize = 80;
/// Its size in cells: fixed, stuck to the bottom of the screen.
pub const WINDOW_COLS_INC: usize = WINDOW_WIDTH / CELL;
pub const WINDOW_ROWS_INC: usize = WINDOW_HEIGHT / CELL;
/// The window's bank of 256 tiles is split in two: the empty window,
/// deduplicated, and **the text area, 30 columns by 8 rows of cells, not
/// deduplicated**: each cell has its fixed tile, because the cartridge
/// rewrites them and cannot go around looking for repeats. That is where
/// the width of a line comes from: [`MESSAGE_WIDTH`].
pub const WINDOW_TEXT_ROW: usize = 1;
pub const WINDOW_TEXT_ROWS: usize = 8;
pub const WINDOW_TEXT_COL: usize = 1;
pub const WINDOW_TEXT_COLS: usize = 30;
/// The pixels a line of the window may take: the text area's, from the
/// border. A letter that would paint past it is not drawn —see
/// `font_reach`—. With RM2k's six-pixel font it was 39 characters; RM2k's
/// own window takes about 50 of its letters, and the variable-width font
/// about 49.
pub const MESSAGE_WIDTH: usize = WINDOW_TEXT_COLS * CELL;
/// A box's face, `ChangeFaceGraphic`'s: 48x48 in the text area's cells,
/// where RM2k draws it. On the left at (16, 16) of the window —`LeftMargin`
/// and `TopMargin`, 8, past the border, easyrpg's `Window_Message`—, that is
/// cells 1 to 6 of rows 1 to 6; on the right with RM2k's 8 pixels to the
/// edge, cells 23 to 28. The text of a box with a face on the left starts
/// at `MSG_FACE_TEXT_X` of the text area —`LeftMargin + FaceSize +
/// RightFaceMargin`, 8 + 48 + 16— and with one on the right it stops where
/// the face starts, `MSG_FACE_RIGHT_X`. The same 72 is `FACE_TEXT_X` in the
/// event compiler's `messages.rs`, which lays the lines out for it.
pub const MSG_FACE_ROW: usize = 1;
pub const MSG_FACE_COL_LEFT: usize = 1;
pub const MSG_FACE_COL_RIGHT: usize = (MESSAGE_WIDTH - 8 - FACE) / CELL;
pub const MSG_FACE_TEXT_X: usize = 8 + FACE + 16;
pub const MSG_FACE_RIGHT_X: usize = MSG_FACE_COL_RIGHT * CELL;
/// Where the face lands in the window, in pixels: what its transparent
/// pixels show of the window's background.
pub const MSG_FACE_X: usize = BORDER + MSG_FACE_COL_LEFT * CELL;
pub const MSG_FACE_Y: usize = BORDER + MSG_FACE_ROW * CELL;
/// The glyph, which is what the cartridge composes. `FONT_WIDTH` is RM2k's
/// fixed advance, which the menu's experience line still steps by.
pub const FONT_WIDTH: usize = font::WIDTH;
pub const FONT_HEIGHT: usize = font::HEIGHT;
/// How many glyphs the cartridge's font tables carry —the sheet's and the
/// cursor's blank— and in how many phases each is precomposed: one per
/// column of a cell a letter can start at.
pub const FONT_GLYPHS: usize = font::CONSOLE_GLYPHS;
pub const FONT_PHASES: usize = 8;
/// The precomposed glyphs: per glyph and phase, the cell rows it touches
/// —its twelve, and one more of shadow— and per row the two cells it can
/// step on, two words each —what it inks, and of that the glyph's—. See
/// `message_window::font_prerender`.
pub const FONT_PRE_ROWS: usize = FONT_HEIGHT + 1;
pub const FONT_PRE_CHAR: usize = FONT_PRE_ROWS * 2 * 4;
/// A line of the window, in pixels: RM2k's, which a glyph of twelve and
/// its shadow fit in.
pub const WINDOW_LINE: usize = 16;
/// A `ShowChoice`'s options go `CHOICE_INDENT` pixels further in than the
/// text —`Window_Message::InsertNewLine` adds 12 on a choice's lines—, and
/// the System's cursor goes under the highlighted one, a line tall,
/// `CHOICE_BAR_X` pixels in from the text area and `CHOICE_BAR_TRIM`
/// narrower than it: `Window_Message::UpdateCursorRect`.
pub const CHOICE_INDENT: usize = 12;
pub const CHOICE_BAR_X: usize = 2;
pub const CHOICE_BAR_TRIM: usize = 4;

/// Where the message window's face is, if it has one: the cartridge's
/// `MSG_FACE_DRAW`, 0 to 2, which is this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceSide {
    None,
    Left,
    Right,
}

/// The choice's bar in the text area, `(x, width)`:
/// `Window_Message::UpdateCursorRect`. A face takes `MSG_FACE_TEXT_X` off
/// its width, and with the face on the left the bar starts that much
/// further in, past the face, where the options' text starts; with it on
/// the right the bar stops short of it.
pub const fn choice_bar(side: FaceSide) -> (usize, usize) {
    let width = MESSAGE_WIDTH - CHOICE_BAR_TRIM;
    match side {
        FaceSide::None => (CHOICE_BAR_X, width),
        FaceSide::Left => (CHOICE_BAR_X + MSG_FACE_TEXT_X, width - MSG_FACE_TEXT_X),
        FaceSide::Right => (CHOICE_BAR_X, width - MSG_FACE_TEXT_X),
    }
}
const _: () = assert!(
    choice_bar(FaceSide::Right).0 + choice_bar(FaceSide::Right).1 <= MSG_FACE_RIGHT_X,
    "with the face on the right the choice's bar has to stop before it"
);
/// The arrow of a message waiting for a key, in cells: on the bottom edge
/// and centred, as easyrpg's `Window::Draw` puts it —`x + width / 2 - 8`,
/// `y + height - 8`—. On a window 256 wide that falls on a cell's edge,
/// which is what lets the cartridge show it by changing two cells of the
/// window's tilemap.
pub const WINDOW_ARROW_COL: usize = (WINDOW_WIDTH / 2 - ARROW_WIDTH / 2) / CELL;
pub const WINDOW_ARROW_ROW: usize = WINDOW_ROWS_INC - 1;
/// The arrow's size, in pixels and in cells.
pub const ARROW_WIDTH: usize = rm2k_rules::system::ARROW_WIDTH as usize;
pub const ARROW_HEIGHT: usize = rm2k_rules::system::ARROW_HEIGHT as usize;
pub const WINDOW_ARROW_CELLS: usize = ARROW_WIDTH / CELL;
const _: () = assert!(
    (WINDOW_WIDTH / 2 - ARROW_WIDTH / 2).is_multiple_of(CELL)
        && ARROW_WIDTH.is_multiple_of(CELL)
        && ARROW_HEIGHT == CELL,
    "the window's arrow has to cover whole cells of its bottom row"
);

fn rects(rects: &[Rect]) -> Value {
    Value::from(
        rects
            .iter()
            .map(|r| json!([r.0, r.1, r.2, r.3]))
            .collect::<Vec<_>>(),
    )
}

/// The geometry the cartridge's emission writes, by name: numbers, lists
/// of numbers, and texts. `cost_digits` are the places a skill's cost has,
/// and `currency` the pixels the currency term takes.
pub fn publish(cost_digits: usize, currency: usize) -> Value {
    let mut m = Map::new();
    let list = list_columns(cost_digits);
    m.insert("SK_NAME_CELLS".to_string(), json!(list.name_cells));
    m.insert("SK_DASH_DX".to_string(), json!(list.mark_col));
    m.insert("SK_COST_DIGITS".to_string(), json!(list.digits));
    m.insert("TARGET_COST_DIGITS".to_string(), json!(cost_digits));
    let (col, cols) = menu_currency(currency);
    m.insert("MENU_CURRENCY_COL".to_string(), json!(col));
    m.insert("MENU_CURRENCY_COLS".to_string(), json!(cols));
    m.insert(
        "TI_CURRENCY_COL".to_string(),
        json!(ti_currency_col(currency)),
    );
    macro_rules! put {
        ($($name:ident),* $(,)?) => {
            $( m.insert(stringify!($name).to_string(), json!($name)); )*
        };
    }
    put!(
        SLOT_Y,
        SLOT_STEP,
        SLOT_ROWS,
        SLOT_X,
        LINE,
        HEADER_Y,
        HEADER_ROWS,
        EMPTY,
        DAMAGED,
        FACE,
        FACE_CELLS,
        FACE_COL,
        FACE_STEP,
        FACES_MAX,
        NAME_COL,
        NAME_COLS,
        NAME_ROW,
        LEVEL_ROW,
        LEVEL_DIGITS,
        LEVEL_COL,
        HP_X,
        HP_DIGITS,
        HP_COL,
        SLOT_TILES_MAX,
        FACE_TILES,
        MENU_FACE_SLOTS,
        FACE_SLOTS_MAX,
        MENU_FACES_FLOOR,
        GLYPH_COL,
        GLYPH_ROW,
        GLYPH_DX,
        GLYPH_DY,
        MENU_OPTIONS,
        MENU_OPT_Y,
        MENU_OPT_STEP,
        MENU_OPT_COL,
        MENU_OPT_COLS,
        MENU_ITEMS,
        MENU_SKILL,
        MENU_EQUIPMENT,
        MENU_SAVE,
        MENU_END,
        MENU_DONE,
        MENU_GOLD_Y,
        MENU_GOLD_COL,
        MENU_GOLD_DIGITS,
        MENU_ACTOR_COL,
        MENU_ACTOR_COLS,
        MENU_ACTOR_ROWS,
        MENU_LIST_ROWS,
        MENU_SHOWN,
        MENU_SP_ROW,
        MENU_LINE_STEP,
        MENU_CELL_LINES,
        MENU_OFFSETS_ROW,
        MENU_BARS_PALETTE,
        MENU_ARROW_X,
        MENU_ARROW_Y,
        MENU_TEXT_X,
        MENU_STATUS_DX,
        MENU_STATE_COL,
        MENU_STATE_COLS,
        MENU_STATE_SHIFT,
        MENU_STATE_PX,
        SK_STATE_PALETTE,
        MENU_PARTY_ROWS,
        MENU_HP_DIGITS,
        MENU_HP_COL,
        MENU_HP_ROW,
        MENU_MAX_X,
        MENU_NAME_COL,
        MENU_NAME_COLS,
        MENU_NAME_ROW,
        MENU_LEVEL_COL,
        MENU_LEVEL_ROW,
        MENU_MAX_COL,
        MENU_MAX_DIGITS,
        MENU_EXP_X,
        MENU_EXP_Y,
        MENU_EXP_NUM_DX,
        MENU_EXP_DIGITS,
        MENU_EXP_LETTERS,
        MENU_EXP_TERM_CELLS,
        MENU_SP_X,
        MENU_SP_TERM_CELLS,
        MENU_SP_LETTERS,
        ITEM_DESC_Y,
        ITEM_DESC_COL,
        ITEM_DESC_WIDTH,
        DESC_WIDTH_PX,
        SCR_TEXT_X,
        SCR_TEXT_Y,
        ITEM_DESC_LINES,
        ITEM_LIST_Y,
        ITEM_ROWS,
        ITEM_CURSOR_COL,
        ITEM_NAME_COL,
        ITEM_NAME_WIDTH,
        ITEM_COLON_COL,
        ITEM_DIGITS_COL,
        ITEM_FIRST_CHAR,
        ITEM_CHARS,
        ITEM_WHITE,
        ITEM_GRAY,
        ITEM_UP,
        ITEM_RED,
        ITEM_UP_CHARS,
        ITEMS_TILES_MAX,
        ITEM_HELP_HEIGHT,
        ITEM_BORDER_CGRAM,
        ITEM_BORDER_MAP,
        ITEM_BAR_X,
        ITEM_BAR_WIDTH,
        MENU_CGRAM,
        TARGET_HEADER_HEIGHT,
        TARGET_HEADER_ROW,
        TARGET_PARTY_ROW,
        TARGET_ROW_CELLS,
        TARGET_ACTOR_COL,
        TARGET_TEXT_X,
        TARGET_SP_COL,
        TARGET_NAME_COL,
        TARGET_NAME_ROW,
        TARGET_NAME_WIDTH,
        TARGET_COUNT_ROW,
        TARGET_COUNT_END,
        TARGET_CGRAM,
        TARGET_COLORS_MAX,
        TARGET_VRAM,
        TARGET_MAP,
        EQ_WEAPON,
        EQ_SHIELD,
        EQUIPMENT_SLOTS,
        EQ_STATUS_Y,
        EQ_BOTTOM_Y,
        EQ_ACTOR_ROW,
        EQ_ACTOR_COL,
        EQ_PARAMS,
        EQ_PARAM_VALUE,
        EQ_PARAM_ARROW,
        EQ_SLOT_ROW0,
        EQ_TEXT_COL,
        EQ_SLOT_TERM_COL,
        EQ_SLOT_TERM_WIDTH,
        EQ_SLOT_NAME_COL,
        EQ_SLOT_NAME_WIDTH,
        EQ_LIST_ROW0,
        EQ_LIST_ROWS,
        EQ_LIST_NAME_COL,
        TI_MAIN,
        TI_BUY,
        TI_COUNT_BUY,
        TI_BOUGHT,
        TI_SELL,
        TI_COUNT_SALE,
        TI_SOLD,
        TI_SECOND,
        TI_LAYER_MAIN,
        TI_LAYER_BUY,
        TI_LAYER_SALE,
        TI_LAYER_OF_MODE,
        TI_MIDDLE_Y,
        TI_MAIN_MSG_Y,
        TI_MAIN_MSG_ROW,
        TI_COMMAND_COL,
        TI_COMMAND_POSITIONS,
        TI_STATUS_Y,
        TI_MSG_Y,
        TI_PARTY_W,
        TI_PARTY_X,
        TI_PARTY_MEMBERS,
        TI_PARTY_X0,
        TI_PARTY_Y0,
        TI_PARTY_STEP,
        TI_ARROW_DX,
        TI_ARROW_DY,
        TI_PARTY_RATE,
        TI_ARROW_UP,
        TI_ARROW_SAME,
        TI_ARROW_DOWN,
        TI_ARROW_EQUIPPED,
        TI_ARROW_KINDS,
        TI_ARROW_FRAMES,
        TI_MSG_ROW,
        TI_OWNED_ROW,
        TI_CARRIED_ROW,
        TI_STATUS_COL,
        TI_STATUS_NUM,
        TI_GOLD_ROW,
        TI_LIST_ROW0,
        TI_LIST_COL,
        TI_LIST_ROWS_BUY,
        TI_LIST_ROWS_SALE,
        TI_PRICE_COL,
        TI_COUNT_ROW,
        TI_COUNT_X_COL,
        TI_COUNT_COL,
        TI_TOTAL_ROW,
        TI_VRAM,
        TI_MAP,
        TI_TERM_OWNED,
        TI_TERM_CARRIED,
        TI_TERM_SETS,
        SK_HELP_HEIGHT,
        SK_STATUS_Y,
        SK_LIST_Y,
        SK_HELP_ROW0,
        SK_HELP_COL,
        SK_STATUS_ROW,
        SK_NAME_COL,
        SK_NAME_WIDTH,
        SK_LEVEL_COL,
        SK_LEVEL_NUM_COL,
        SK_STATE_COL,
        SK_STATE_WIDTH,
        SK_HP_COL,
        SK_HP_NUM_COL,
        SK_SP_COL,
        SK_SP_NUM_COL,
        SK_LIST_ROW0,
        SK_ROWS,
        SK_COLUMNS,
        SK_COLUMN_DX,
        SK_NAME_DX,
        SK_HALF_COLS,
        BORDER,
        END_YES,
        END_NO,
        END_DEFAULT_CHOICE,
        END_FADE_FRAMES,
        END_SONG_FADE_MS,
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        WINDOW_COLS_INC,
        WINDOW_ROWS_INC,
        WINDOW_TEXT_ROW,
        WINDOW_TEXT_ROWS,
        WINDOW_TEXT_COL,
        WINDOW_TEXT_COLS,
        FONT_WIDTH,
        FONT_HEIGHT,
        FONT_PRE_ROWS,
        FONT_PRE_CHAR,
        MESSAGE_WIDTH,
        FONT_GLYPHS,
        FONT_PHASES,
        WINDOW_LINE,
        CHOICE_INDENT,
        WINDOW_ARROW_COL,
        WINDOW_ARROW_ROW,
        WINDOW_ARROW_CELLS,
        MSG_FACE_ROW,
        MSG_FACE_COL_LEFT,
        MSG_FACE_COL_RIGHT,
        MSG_FACE_TEXT_X,
        MSG_FACE_RIGHT_X,
    );
    m.insert(
        "TEXT_POOL_PAIRS".into(),
        json!(crate::checks::TEXT_POOL_PAIRS),
    );
    m.insert(
        "ITEM_MORE_PAIRS".into(),
        json!(crate::checks::ITEM_MORE_PAIRS),
    );
    m.insert("ITEM_WINDOWS".into(), rects(&ITEM_WINDOWS));
    m.insert("TARGET_WINDOWS".into(), rects(&TARGET_WINDOWS));
    m.insert("EQ_WINDOWS".into(), rects(&EQ_WINDOWS));
    m.insert("SK_WINDOWS".into(), rects(&SK_WINDOWS));
    m.insert(
        "TI_WINDOWS".into(),
        Value::from(
            [TI_LAYER_MAIN, TI_LAYER_BUY, TI_LAYER_SALE]
                .iter()
                .map(|&l| rects(&ti_windows(l)))
                .collect::<Vec<_>>(),
        ),
    );
    m.insert("TI_TERMS".into(), json!(TI_TERMS));
    m.insert("END_RAMP".into(), json!(end_ramp()));
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The money of every term there may be, from none to the widest that
    /// converts: the shop's ends inside the window and less than a cell
    /// short of its edge, and the menu's is whole before the party, with
    /// room for its six digits.
    #[test]
    fn the_currency_ends_inside_whatever_its_width() {
        assert_eq!(ti_currency_col(0) * CELL, WIDTH - CELL, "with no term");
        for width in 1..=WIDTH - 2 * CELL - SCR_TEXT_X {
            let end = ti_currency_col(width) * CELL + SCR_TEXT_X + width;
            assert!(end <= WIDTH - CELL, "{width} px end at {end}");
            assert!(end + CELL > WIDTH - CELL, "{width} px end at {end}");
        }
        for width in 0..=(MENU_ACTOR_COL - MENU_GOLD_DIGITS) * CELL {
            let (col, cols) = menu_currency(width);
            assert!(col >= MENU_GOLD_DIGITS, "{width} px start at {col}");
            assert!(width <= cols * CELL, "{width} px in {cols} columns");
            assert_eq!(col + cols, MENU_ACTOR_COL);
        }
    }
}
