//! The whole `.inc`: the header of constants, the maps —see [`record`]—,
//! the message window and its font, the picture, the battle animations,
//! the title and the full screens, the slots screen and the pause menu,
//! the item, equipment and shop screens, the battle and its tables, the
//! troops and their pages, the battle scene, and the tables the console
//! reads from bank 0.

use crate::asm::{hex, or_zero, unplaced, Inc};
use crate::cgram::{cgram_reserved, PRIORITY_ABOVE, WINDOW_PALETTE};
use crate::engine::*;
use crate::fail::{Bad, Result};
use crate::json::{ints, list, text};
use crate::objects::{LAYER_ABOVE, LAYER_SAME, OBJ_COLORS, OBJ_PRIORITY, OBJ_PRIORITY_ABOVE};
use crate::record::{
    self, ACTOR_BYTES, ACTOR_COLORS, ANIM_FAM_STRIDE, ANIM_STRIDE, EV_MAX, EV_STRIDE, FAMILIES,
    FLASH_MAX, MAP_STRIDE, NPC_MAX, NPC_STILL, NPC_STRIDE, PAGE_BYTES, PARALLEL_MAX, ROUTE_EV_MAX,
    TURN_NONE, TWIN_STRIDE,
};
use crate::request::{CommonSet, Emit, MessageFace, MsuData};
use crate::snes::{
    cgram_bytes, cgram_word, entry, pack_tile, words_le, Color, BYTES_PER_TILE, COLORS_PER_PALETTE,
};
use crate::vram::{
    MAP_LAYOUT, SLOTS, SLOT_MAP, SLOT_TEXT_LEVEL, SLOT_TEXT_WIDTH, SLOT_VRAM, VRAM_ABOVE_MAP,
    WINDOW_BASES,
};
use rm2k_snes_battle::db::Db;
use rm2k_snes_battle::encounters;
use rm2k_snes_battle::rules;
use rm2k_snes_events::answer::BattleAudio;
use rm2k_snes_screens::answer::{Answer, OtherSystem, SystemWindow};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod custom_menu;
mod debug_screen;
mod header;
mod name_screen;
mod skills_screen;
mod status_screen;
use header::header;

/// What [`emit`] makes.
pub struct Emitted {
    /// The `.inc`.
    pub text: String,
    /// What it says while it writes, in order.
    pub notes: Vec<String>,
    /// What was shared and compressed.
    pub report: Vec<String>,
    /// Per map, how many frames the console takes to decompress it.
    pub frames: Vec<f64>,
    /// Per map, what the console decompresses, uncompressed.
    pub raw: Vec<crate::materials::RawBlocks>,
}

/// The LDB terms the battle screen uses, in the order the console indexes
/// them, by the name the `.inc` gives them and liblcf's.
pub const BATTLE_TERMS: [(&str, &str); 29] = [
    ("attack", "command_attack"),
    ("defend", "command_defend"),
    ("escape", "battle_escape"),
    ("hp", "hp_short"),
    ("attacks", "attacking"),
    ("defends", "defending"),
    ("critical", "actor_critical"),
    ("damage_enemy", "enemy_damaged"),
    ("no_damage_enemy", "enemy_undamaged"),
    ("damage_actor", "actor_damaged"),
    ("no_damage_actor", "actor_undamaged"),
    ("victory", "victory"),
    ("defeat", "defeat"),
    ("fled", "escape_success"),
    ("no_fled", "escape_failure"),
    ("use", "command_item"),
    ("skill", "command_skill"),
    ("uses", "use_item"),
    ("recovered", "hp_recovery"),
    ("exp_received", "exp_received"),
    ("level", "level"),
    ("level_up", "level_up"),
    ("learned", "skill_learned"),
    ("gold_a", "gold_recieved_a"),
    ("currency", "gold"),
    ("gold_b", "gold_recieved_b"),
    ("obtained", "item_recieved"),
    ("sp", "sp_short"),
    ("normal", "normal_status"),
];

/// The battle's commands, in the order the console puts them —the screen
/// geometry's `BA_COMMANDS`—, by the name [`BATTLE_TERMS`] gives the 2000
/// term of each.
/// `lcf::rpg::Item::Type`'s armors, the first and the last: shield, armor,
/// helmet and accessory.
const ITEM_SHIELD: i32 = 2;
const ITEM_ACCESSORY: i32 = 5;
/// The bit of `item_use` that says an armor spares its wearer a terrain's
/// damage —`no_terrain_damage`—. The others are 1 usable on the map, 4 opens
/// the actor choice and 8 a two-handed weapon.
const ITEM_USE_NO_TERRAIN_DAMAGE: i64 = 0x10;

const BA_COMMAND_TERMS: [&str; 5] = ["attack", "skill", "defend", "use", "escape"];

/// The terms of the lines a skill writes on each target under its using
/// ones, since 2026-10-20 —see `ba_result` in the runtime's battle.s—: the
/// failure, by the skill's `failure_message`, and what moved,
/// `<target> <points> <n><hp_recovery>` and `<target> <attack>
/// <n><parameter_increase>`. A medicine's recovery line writes the points
/// with these too: `GetHpSpRecoveredMessage` asks for `health_points` and
/// `spirit_points`, not the short ones the party's window writes —they
/// differ in The Book of Three, `H` and `HP`—. They go after every other
/// text, so the ones before keep their numbers, and **in this order**: the
/// console adds `failure_message` to `fail_a`'s number and what moved to
/// `hp_points`'.
pub const RESULT_TERMS: [(&str, &str); 12] = [
    ("fail_a", "skill_failure_a"),
    ("fail_b", "skill_failure_b"),
    ("fail_c", "skill_failure_c"),
    ("dodge", "dodge"),
    ("up", "parameter_increase"),
    ("down", "parameter_decrease"),
    ("hp_points", "health_points"),
    ("sp_points", "spirit_points"),
    ("atk", "attack"),
    ("def", "defense"),
    ("spi", "spirit"),
    ("agi", "agility"),
];

/// A term of the database, by liblcf's name: `Terms` serializes each field
/// by that name. In the resolved view, or a term the game left at its
/// default would be left out and read as no term.
fn term(db: &Db, name: &str) -> Result<String> {
    let terms = ditto::lcf::as_resolved(|| serde_json::to_value(&db.terms))
        .expect("the terms are strings, and strings go into JSON");
    terms
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| Bad::new(format!("there is no term {name:?}")))
}

/// The terms of [`BATTLE_TERMS`] that RPG Maker 2003's battle never
/// writes, with the plain English that stands in for each in a 2003 game
/// whose project does not give them. Its battle tells a hit by a number
/// that floats over the target and asks for these only with the 2000
/// battle —easyrpg's `Game_BattleAlgorithm::*::GetStartMessage` and
/// `Scene_Battle_Rpg2k3`—, so whatever a 2003 database holds in them its
/// author never saw: Zounds' are the editor's Japanese defaults, read as
/// Windows-1252, and the console wrote `Kazar 3'I?_???[?W…` until
/// 2026-10-19. The console fights with the 2000 battle, which writes them.
/// Each goes after a name, as `<who><attacking>`, `<target>
/// <n><actor_damaged>`, `<who> <item><use_item>`, `<target> HP
/// <n><hp_recovery>`, `<target><skill_failure_a>` and `<target> Attack
/// <n><parameter_increase>` —see `ba_message` in the runtime's battle.s—.
pub const UNSHOWN_IN_2003: [(&str, &str); 15] = [
    ("attacking", " attacks!"),
    ("defending", " defends."),
    ("actor_critical", " A critical hit!"),
    ("enemy_damaged", " HP lost."),
    ("enemy_undamaged", " takes no damage."),
    ("actor_damaged", " HP lost."),
    ("actor_undamaged", " takes no damage."),
    ("use_item", " used."),
    ("hp_recovery", " recovered."),
    ("skill_failure_a", " is not affected."),
    ("skill_failure_b", " is not affected."),
    ("skill_failure_c", " is not affected."),
    ("dodge", " dodges the attack."),
    ("parameter_increase", " up."),
    ("parameter_decrease", " down."),
];

/// A battle term as the battle writes it: the project's `[battle.terms]`
/// if it gives it, the English stand-in of [`UNSHOWN_IN_2003`] if the game
/// is 2003's and its battle never wrote it, and the database's otherwise.
fn battle_term(given: &BTreeMap<String, String>, db: &Db, name: &str) -> Result<String> {
    if let Some(given) = given.get(name) {
        return Ok(given.clone());
    }
    if db.is_2003 {
        if let Some((_, stand_in)) = UNSHOWN_IN_2003.iter().find(|(n, _)| *n == name) {
            return Ok(stand_in.to_string());
        }
    }
    term(db, name)
}

/// The battle terms that come from the battle's model and not from
/// [`battle_term`]: the commands, trimmed and, in a 2003 game, from its
/// battle commands —see `actor_command_txt`—, and the victory, split. The
/// skill and item commands joined them on 2026-10-20: until then a project
/// could give `command_skill` and `command_item`, and no project did.
const FROM_THE_MODEL: [&str; 6] = ["attack", "defend", "escape", "victory", "use", "skill"];

/// That every term the project gives is one [`battle_term`] answers.
fn check_battle_terms(r: &Emit) -> Result<()> {
    let given = BATTLE_TERMS
        .iter()
        .filter(|(short, _)| !FROM_THE_MODEL.contains(short))
        .chain(RESULT_TERMS.iter());
    for name in r.battle_terms.keys() {
        if !given.clone().any(|(_, liblcf)| liblcf == name) {
            return Err(Bad::new(format!(
                "[battle.terms] gives {name:?}, which is not a term the battle writes: \
                 they are {}",
                given
                    .clone()
                    .map(|(_, liblcf)| *liblcf)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
    }
    Ok(())
}

/// The geometry the screens and the battle screen were drawn with, by
/// name.
struct Geometry<'a>(&'a Value);

impl Geometry<'_> {
    fn n(&self, name: &str) -> i64 {
        self.0
            .get(name)
            .and_then(Value::as_i64)
            .unwrap_or_else(|| panic!("the geometry has no {name}"))
    }

    /// Each of `names`, a constant of the `.inc` under the name it has in
    /// the geometry, with its value there.
    fn consts(&self, out: &mut Inc, names: &[&str]) {
        for name in names {
            out.constant(name, self.n(name));
        }
    }

    fn v(&self, name: &str) -> &Value {
        self.0
            .get(name)
            .unwrap_or_else(|| panic!("the geometry has no {name}"))
    }
}

/// Numbers the runtime does not name, written as equates for whoever reads
/// the cartridge's `.dbg` and `.sym` instead of asking a stage: a game's
/// tests, a debugger. An equate costs no ROM byte, and no `.ifdef` of the
/// runtime looks at these names. Each one is here because a test reads it,
/// by the name it has in its stage —`engine.rs`, the screens' and the
/// battle's geometry—; the ones the `.inc` already writes under their own
/// name are read from there. Until 2026-11-25 the tests asked the stages for
/// all of them: `rm2k-snes-mapdata engine`, `rm2k-snes-screens layout` and
/// `rm2k-snes-battle layout`.
fn for_readers(t: &Geometry, bs: &Geometry) -> String {
    let mut text = String::from(
        "; For the readers of the .dbg —a game's tests, a debugger—: numbers\n\
         ; the runtime does not name, which cost no ROM. See `for_readers`.\n",
    );
    let numbers = [
        // The text block's step, which `OP_MESSAGE` counts in.
        ("MESSAGES_STEP", MESSAGES_STEP as i64),
        // The item screen's geometry, in pixels and cells.
        ("ITEM_HELP_HEIGHT", t.n("ITEM_HELP_HEIGHT")),
        ("ITEM_LIST_Y", t.n("ITEM_LIST_Y")),
        ("ITEM_NAME_WIDTH", t.n("ITEM_NAME_WIDTH")),
        // The battle's message rows and column, in cells; the `.inc` writes
        // them as places in the text layer, `BA_MSG_POS1` and company.
        ("BA_MSG_ROW1", bs.n("BA_MSG_ROW1")),
        ("BA_PAGE_MSG_ROW0", bs.n("BA_PAGE_MSG_ROW0")),
        ("BA_PAGE_MSG_COL", bs.n("BA_PAGE_MSG_COL")),
        // The battle's commands and outcomes, as the console numbers them:
        // see `screen.rs` in rm2k-snes-battle.
        ("COMMAND_ATTACK", bs.n("COMMAND_ATTACK")),
        ("COMMAND_DEFEND", bs.n("COMMAND_DEFEND")),
        ("COMMAND_ITEM", bs.n("COMMAND_ITEM")),
        ("COMMAND_SKILL", bs.n("COMMAND_SKILL")),
        ("VICTORY", bs.n("VICTORY")),
        ("DEFEAT", bs.n("DEFEAT")),
    ];
    for (name, value) in numbers {
        text.push_str(&format!("{name:<17} = {value}\n"));
    }
    text.push('\n');
    text
}

/// What the battle's model answered for the number `n`, or why not.
fn by_number<'a, T>(answered: &'a BTreeMap<i32, T>, n: i64, what: &str) -> Result<&'a T> {
    i32::try_from(n)
        .ok()
        .and_then(|n| answered.get(&n))
        .ok_or_else(|| Bad::new(format!("the battle's model has nothing of {what} {n}")))
}

/// The text block of the text screens, which the console names by index.
struct Texts {
    data: Vec<u8>,
    offsets: Vec<(usize, usize)>,
    first: usize,
    count: usize,
    /// The glyphs past the console's the screens' tables carry: see
    /// [`ScreenGlyphs`].
    glyphs: ScreenGlyphs,
}

/// What the text screens draw past the console's 96 glyphs, as the screens
/// stage decided it: the ExFont icons, in their order —see `Inks` there—,
/// and the Latin-1 letters they reach, the font's from `letters_at` on —see
/// `texts::ScreenLetters` there—. A screen's byte is its glyph plus 32.
#[derive(Debug, Clone, Default)]
struct ScreenGlyphs {
    icons: Vec<usize>,
    letters: Vec<char>,
    letters_at: usize,
}

impl ScreenGlyphs {
    /// The screens stage's: its `text_inks`' icons and its `font`'s
    /// letters.
    fn of(screens: &Answer) -> ScreenGlyphs {
        ScreenGlyphs::new(
            screens.text_inks.icons.clone(),
            screens.font.screen_letters.clone(),
            screens.font.letters_at,
        )
    }

    /// The letters past `SCREEN_GLYPHS` are not carried: a screen's byte
    /// would not hold them. The screens stage already stops there; this is
    /// the emission's half of the same rule.
    fn new(icons: Vec<usize>, mut letters: Vec<char>, letters_at: usize) -> ScreenGlyphs {
        letters.truncate(rm2k_snes_text::font::SCREEN_GLYPHS.saturating_sub(letters_at));
        ScreenGlyphs {
            icons,
            letters,
            letters_at,
        }
    }

    /// `text` as the screens write it: its icons as halves, the letters
    /// they carry as they are, and every other letter as its plain
    /// stand-in —see `rm2k_snes_text::plain::screen_text`—.
    fn text(&self, text: &str) -> String {
        rm2k_snes_text::plain::screen_text(text, &self.letters)
    }

    /// A text's byte for a character of [`ScreenGlyphs::text`]'s, `None`
    /// for an icon's half the tables do not carry and anything else that is
    /// not the console's.
    fn byte(&self, c: char) -> Option<u8> {
        if let Some((icon, side)) = rm2k_snes_text::exfont::half_of(c) {
            let k = self.icons.iter().position(|&i| i == icon)?;
            return Some((ICON_CODE_FIRST + 2 * k + side) as u8);
        }
        if let Some(k) = self.letters.iter().position(|&l| l == c) {
            return Some((32 + self.letters_at + k) as u8);
        }
        (c == ' ' || c.is_ascii_graphic()).then_some(c as u8)
    }
}

/// A name or a term of the database as the text screens write it —an
/// actor's `Unamë`, as `Uname` where the cartridge carries no `ë`, see
/// [`ScreenGlyphs::text`]—, and without its ExFont icons, which the menu's
/// bank and a message box's names do not draw.
fn plain(glyphs: &ScreenGlyphs, text: &str) -> String {
    rm2k_snes_text::exfont::without_icons(&glyphs.text(text))
}

/// A text of the database's for the battle's lists and messages —a
/// skill's name, description and using messages, an enemy's name, a
/// condition's—: [`plain`]'s letters, but **with its ExFont icons**,
/// which [`Texts::add`] writes when the screens' tables carry them —
/// Zounds' `$LLátigo de Seda`, its icon and `Látigo de Seda`—, as
/// `item_text` does in the screens stage. Until 2026-11-22 these went to
/// [`Texts::add`] raw, and every accent was a `?`; and until the screens
/// drew Latin-1, the same day, each was its plain stand-in.
fn db_text(glyphs: &ScreenGlyphs, text: &str) -> String {
    glyphs.text(text)
}

/// A name on the actor choice's line on top, as the screens stage stored
/// it —`target_text`, its letters already the console's or the screens'
/// and its ExFont icons as halves—: its bytes, `width` of them. A half goes
/// as the text layer's byte for it, as [`Texts::add`] writes it: the menu's
/// bank, where the line is composed, carries the same glyphs as the
/// screens' tables. One whose icon they do not carry is dropped, and the
/// name padded again. Anything else is the stage's mistake, said here
/// rather than drawn as another letter.
fn target_name_bytes(name: &str, width: usize, glyphs: &ScreenGlyphs) -> Result<Vec<u8>> {
    let bad = || {
        Bad::new(format!(
            "the actor choice's name {name:?} is not {width} letters of the console's"
        ))
    };
    if name.chars().count() != width {
        return Err(bad());
    }
    let mut out = Vec::with_capacity(width);
    for c in name.chars() {
        match glyphs.byte(c) {
            Some(b) => out.push(b),
            None if rm2k_snes_text::exfont::is_half(c) => {}
            None => return Err(bad()),
        }
    }
    out.resize(width, b' ');
    Ok(out)
}

/// A row of the actors' strips, `width` letters, as the text screens write
/// it: [`target_name_bytes`]'s rule, without the icons the strips never
/// carry, and padded with spaces.
fn strip_bytes(row: &str, width: usize, glyphs: &ScreenGlyphs) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(width);
    for c in row.chars() {
        out.push(glyphs.byte(c).ok_or_else(|| {
            Bad::new(format!(
                "the slot screen's row {row:?} has a letter the screens do not draw: {c:?}"
            ))
        })?);
    }
    if out.len() < width {
        out.resize(width, b' ');
    }
    Ok(out)
}

/// The byte the text layer reads as the first half of the first icon the
/// screens' tables carry: their glyph `ICON_GLYPH_FIRST` —past the console's
/// 96 and `TL_FIGURE`— plus 32, since a letter is its byte less 32.
const ICON_CODE_FIRST: usize = 32 + rm2k_snes_text::font::CONSOLE_GLYPHS + 1;

impl Texts {
    /// What the text screens' font can write: the characters it has, the
    /// letters and icons [`ScreenGlyphs`] carries, a `?` for the others,
    /// cut to `width` —`item_text` in the screens stage—. What comes from
    /// the screens stage has its letters stood in already; what comes from
    /// the database goes through [`plain`] first, or [`db_text`] where its
    /// icons are drawn.
    ///
    /// An ExFont icon —a code of the database's, or the halves the screens
    /// stage left— goes as its two halves' bytes, the text layer's glyph
    /// plus 32, if the screens' tables carry it, and is dropped if they do
    /// not: see `ICON_GLYPH_FIRST` in the screens stage. A letter goes as
    /// its glyph plus 32, past every icon.
    fn add(&mut self, text: &str) -> i64 {
        let fitted: Vec<u8> = rm2k_snes_text::exfont::with_icons(text)
            .chars()
            .filter_map(|c| {
                if rm2k_snes_text::exfont::is_half(c) || self.glyphs.letters.contains(&c) {
                    return self.glyphs.byte(c);
                }
                let n = c as usize;
                Some(if (self.first..self.first + self.count).contains(&n) {
                    n as u8
                } else {
                    b'?'
                })
            })
            .take(255)
            .collect();
        self.offsets.push((self.data.len(), fitted.len()));
        self.data.extend_from_slice(&fitted);
        self.offsets.len() as i64 - 1
    }

    /// A database text per id, through [`db_text`] and [`add`](Self::add),
    /// in the order of `ids` —which is the order they are numbered in, and
    /// the numbers are in the ROM—: each id's number.
    fn add_each<'t>(
        &mut self,
        ids: &[i64],
        text: impl Fn(i64) -> Result<&'t str>,
    ) -> Result<HashMap<i64, i64>> {
        let mut numbers = HashMap::new();
        for &id in ids {
            let shown = db_text(&self.glyphs, text(id)?);
            numbers.insert(id, self.add(&shown));
        }
        Ok(numbers)
    }
}

fn decimal<T: ToString>(values: impl IntoIterator<Item = T>) -> Vec<String> {
    values.into_iter().map(|v| v.to_string()).collect()
}

fn hex2(values: impl IntoIterator<Item = i64>) -> Vec<String> {
    values.into_iter().map(|v| format!("${v:02X}")).collect()
}

fn hex4(values: impl IntoIterator<Item = i64>) -> Vec<String> {
    values.into_iter().map(|v| format!("${v:04X}")).collect()
}

/// Cells of a 4bpp tilemap as words: the index already carries its palette.
fn cell_words(cells: &[u16], priority: u32) -> Vec<u8> {
    words_le(
        cells
            .iter()
            .map(|&c| entry(c.into(), false, false, priority)),
    )
}

/// Tiles in the PPU's format.
fn packed<T: AsRef<[R]>, R: AsRef<[u8]>>(cells: &[T], planes: usize) -> Vec<u8> {
    cells
        .iter()
        .flat_map(|c| pack_tile(c.as_ref(), planes))
        .collect()
}

/// A tilemap's words, little-endian.
fn words(cells: &[u16]) -> Vec<u8> {
    words_le(cells.iter().map(|&w| w.into()))
}

/// Palettes of sixteen, padded with black.
fn palettes_cgram(palettes: &[Vec<Color>]) -> Vec<u8> {
    let mut all = Vec::new();
    for palette in palettes {
        all.extend_from_slice(palette);
        all.extend(std::iter::repeat_n(
            [0, 0, 0],
            MENU_CGRAM.saturating_sub(palette.len()),
        ));
    }
    cgram_bytes(&all)
}

/// A sprite palette: the transparent entry, then `colors`, cut or padded
/// with black to sixteen.
fn palette16(colors: &[Color]) -> Vec<u8> {
    let mut sixteen = vec![[0, 0, 0]];
    sixteen.extend_from_slice(colors);
    sixteen.resize(16, [0, 0, 0]);
    cgram_bytes(&sixteen)
}

/// The CRC-32 of zlib, which signs the save format.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// How many bytes the ROM's switch table takes, a bit per switch from 0 to
/// `top`, the highest the game names. It lives in the cartridge's `SWITCHES`
/// segment of far RAM, and a game past RM2k's 5000 is refused before this:
/// see `switch_top` in the event compiler. Until 2026-12-15 it stopped at
/// 256 bytes, which is what `compar_table`'s byte reached.
pub fn switch_bytes(top: i64) -> Result<i64> {
    if top > 5000 {
        return Err(Bad::new(format!(
            "switch {top} is past RM2k's last, 5000, where the ROM's switch table ends"
        )));
    }
    Ok(top.max(0) / 8 + 1)
}

/// Which build the ROM is, and where a reader finds it: see
/// [`crate::build_id`] and the runtime's `build_id.s`. The id goes as a
/// string the runtime copies; the layout, as the numbers `build_id.s` and
/// `save_game.s` assert theirs against.
fn build_id_section(id: &crate::build_id::BuildId) -> String {
    use crate::build_id::{
        BYTES, COMMIT, HALF, MAGIC, SAVE_AT, SAVE_CRC_AT, SAVE_DATA_AT, SAVE_LENGTH_AT, SAVE_SLOTS,
        SAVE_STRIDE, SEPARATOR,
    };
    format!(
        "; Which build the ROM is: the tools' commit and the game's —see\n\
         ; build_id.s—. It changes the ROM, and nothing else does with it.\n\
         .define BUILD_ID \"{}\"\n\
         .define BUILD_MAGIC \"{MAGIC}\"\n\
         .define BUILD_SEPARATOR \"{SEPARATOR}\"\n\
         BUILD_ID_BYTES = {BYTES}\n\
         BUILD_HALF = {HALF}\n\
         BUILD_COMMIT = {COMMIT}\n\
         BUILD_SAVE_AT = {SAVE_AT}\n\
         BUILD_SAVE_STRIDE = {SAVE_STRIDE}\n\
         BUILD_SAVE_SLOTS = {SAVE_SLOTS}\n\
         BUILD_SAVE_CRC_AT = {SAVE_CRC_AT}\n\
         BUILD_SAVE_LENGTH_AT = {SAVE_LENGTH_AT}\n\
         BUILD_SAVE_DATA_AT = {SAVE_DATA_AT}\n\n",
        String::from_utf8_lossy(&id.bytes())
    )
}

/// Sixteen bits that change when what each byte of the saved game means
/// changes —which variable goes in each slot, which actor each skill pair
/// and each experience slot belongs to—, or how the slot is checked, so that
/// the console rejects a save from another build. It is the assignments and not the whole cartridge on
/// purpose: two builds whose save reads the same can share it.
fn save_signature(
    variables: &[(i64, i64)],
    pairs: &[(i64, i64, i64)],
    experience: &[Option<i64>],
    n_actors: i64,
    switch_bytes: i64,
    items_n: usize,
    typed: &[i64],
    names: &[(i64, String)],
) -> u32 {
    // A struct and not `json!`: its fields go in this order whether or not
    // serde_json preserves the order of an object's keys, which depends on
    // the features other crates of the build ask for.
    #[derive(serde::Serialize)]
    struct Shape<'a> {
        /// The slot's checksum, which the runtime computes: a save summed
        /// another way would not add up, and would show as damaged instead
        /// of empty. A CRC-16 since 2026-11-29; until then an additive sum.
        checksum: &'static str,
        variables: &'a [(i64, i64)],
        items: usize,
        switches: i64,
        actors: i64,
        skills: &'a [(i64, i64, i64)],
        experience: &'a [Option<i64>],
        /// Whose letters each typed name is, and which name each number is,
        /// in a game where the player types one.
        #[serde(skip_serializing_if = "<[i64]>::is_empty")]
        typed: &'a [i64],
        #[serde(skip_serializing_if = "<[(i64, String)]>::is_empty")]
        names: &'a [(i64, String)],
    }
    let shape = Shape {
        checksum: "crc16",
        variables,
        items: items_n,
        switches: switch_bytes,
        actors: n_actors,
        skills: pairs,
        experience,
        typed,
        names: if typed.is_empty() { &[] } else { names },
    };
    let text = serde_json::to_string(&shape).expect("the shape is plain JSON");
    crc32(text.as_bytes()) & 0xFFFF
}

/// The sine the screen shake reads by index, in bank 0's neighbour.
fn sine_table() -> String {
    let mut out = vec![
        "; The sine at scale 127, for the screen shake: `shake_sine` in".to_string(),
        "; rm2k-snes-mapdata's engine.rs.".into(),
        ";".into(),
        "; It goes outside bank 0 —`lda f:sine_shake, x`, one read per".into(),
        "; shake frame— for the same reason as `item_k`: it is 256 bytes".into(),
        "; and the code's bank filled up.".into(),
        ".segment \"RODATA\"".into(),
        ".block 256".into(),
        "sine_shake:".into(),
    ];
    let values = shake_sine();
    for chunk in values.chunks(16) {
        out.push(format!(
            "    .byte {}",
            chunk
                .iter()
                .map(|v| format!("${:02X}", v & 0xFF))
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    // And back to bank 0: what follows is read with absolute indexed
    // addressing and has to stay there.
    out.push(".segment \"TABLES\"".into());
    out.join("\n") + "\n"
}

/// Everything the cartridge carries, as the `.inc` ca65 assembles with
/// the runtime.
pub fn emit(r: &Emit, db: &Db) -> Result<Emitted> {
    check_battle_terms(r)?;
    let screens = &r.screens;
    let t = Geometry(&screens.layout);
    let model = &r.battle_model;
    let bs = Geometry(&model.layout);

    // Everything that goes per map, first: it is also where what each map
    // spends is checked against its VRAM layout.
    let per_map = record::maps_with(&r.maps, r.rom.msu != MsuData::Optional, r.rom.poses_in_msu)?;

    let windows = normalized_windows(&screens.window.system, &r.window_systems)?;
    let window = &windows[0];
    let slots = &screens.slots;
    let title = r.title.as_ref();
    let title_menu = match title {
        Some(_) => Some(
            screens
                .title
                .as_ref()
                .ok_or_else(|| Bad::new("the cartridge has a title and the screens no menu"))?,
        ),
        None => None,
    };
    let variables_n = r.variables.len().max(1);
    // The bytecode's slot is a word with a top, and the converter drops the
    // variables past it before they get here: see VAR_SLOT_MAX. Far RAM is
    // the linker's, which says so if `far_variables` does not fit.
    if variables_n > VAR_SLOT_MAX as usize + 1 {
        return Err(Bad::new(format!(
            "{variables_n} variables: the bytecode's slot holds {}, see VAR_SLOT_MAX",
            VAR_SLOT_MAX + 1
        )));
    }
    let faces: BTreeMap<i64, usize> = slots.faces.iter().map(|(&k, &v)| (k.into(), v)).collect();
    let menu_counts = title_menu.map_or((0, 0), |menu| (menu.tiles.len(), menu.texts.len()));
    let mut out = Inc::new(header(r, window, menu_counts, variables_n, db.items_n())?);

    out.push_str(&for_readers(&t, &bs));

    // Who the cartridge is.
    out.push_str(&format!(
        "; Who the ROM is, from the project file: the header title and\n\
         ; the signature with which the SRAM says a slot holds a save of\n\
         ; this game.\n\
         .define ROM_TITLE \"{:<21}\"\n\
         .define SRAM_MAGIC_TEXT \"{}\"\n\n",
        r.rom.title, r.rom.sram_signature
    ));
    out.push_str(&build_id_section(&r.rom.build));
    // Only in a cartridge that needs the MSU-1: one that does not gets the
    // same `.inc` as before there was a way to need it.
    if r.rom.msu != MsuData::Optional {
        out.push_str(
            "; This cartridge needs the MSU-1: what does not fit in the ROM\n\
             ; goes to the `.msu` —the bank packing decides it, see\n\
             ; `pack_with_msu` in rm2k-snes-cartridge—, and the ROM does not\n\
             ; start without it. See `msu_required` in msu1.s.\n\
             MSU_REQUIRED = 1\n",
        );
        if r.rom.msu == MsuData::Everything {
            out.push_str(
                "; And everything that may go goes, even if it fitted: a test\n\
                 ; cartridge, for the path to run.\n\
                 MSU_SPILL_EVERYTHING = 1\n",
            );
        }
        out.push('\n');
    }
    if r.rom.msu_past_16_mb {
        out.push_str(
            "; What goes to the `.msu` starts past 16 MB of zeros: a test\n\
             ; cartridge, for a region that large. See `pack_with_msu` in\n\
             ; rm2k-snes-cartridge.\n\
             MSU_SPILL_PAST_16_MB = 1\n\n",
        );
    }
    out.push_str(&per_map.offsets);
    out.push_str("\n\n");
    out.line("; Whether L and R change the hero's speed: see `hero_speed_keys.s`.");
    out.constant("HERO_SPEED_KEYS", u8::from(r.speed_keys));
    out.line("");
    out.line("; Whether Select walks the hero through everything: see `phasing.s`.");
    out.constant("DEBUG_PHASING", u8::from(r.phasing));
    out.line("");
    out.line("; What Select starts as in a debug build, Shift or phasing: see `phasing.s`.");
    out.constant("DEBUG_SELECT_SHIFT", u8::from(r.select_is_shift));
    out.line("");
    // RM2k's event touch from another layer, which the runtime looks for on
    // every frame with no page running: only in a cartridge with some page that
    // can fire it, so one with none pays neither the bytes nor the frames.
    out.line(
        "; Whether some page is the event's touch on a layer other than the hero's: see `collision_here` in action_key.s.",
    );
    let elsewhere = r.maps.iter().any(crate::record::touches_elsewhere);
    out.constant("COLLISION_ELSEWHERE", u8::from(elsewhere));
    out.line("");
    // Only in a cartridge where some `Teleport` asks for a facing: one where
    // none does —every RM2k game's— gets the same `.inc` as before there was
    // one, and its runtime only the opcode's entry in the dispatch. See
    // `op_teleport_facing` in interpreter_teleport.s.
    if r.teleport_facing {
        out.push_str(
            "; Some Teleport asks for a facing: see `op_teleport_facing`.\n\
             TELEPORT_FACING = 1\n\n",
        );
    }
    // Only in a cartridge with some `ShowWindow`, RPG Maker 2000 PLUS's: one
    // without gets the same `.inc` as before there was one, and its runtime
    // only the two opcodes' entries in the dispatch. See show_window.s.
    if r.window_slots > 0 {
        out.line("; The game's ShowWindows: a slot per window id. See show_window.s.");
        out.constant("SHOW_WINDOW_SLOTS", r.window_slots);
        out.line("");
    }
    // Only in a cartridge with some picture shown as a band of BG2: one
    // without gets the same `.inc` and runtime as before. The band takes the
    // rows of the window's tilemap ShowWindow takes, so a game does not get
    // both. See band.s.
    let bands = r
        .maps
        .iter()
        .filter_map(|m| m.pictures.as_ref())
        .any(|p| p.images.iter().any(|i| i.band.is_some()));
    // Only in a cartridge with some shadow: one without gets the same `.inc`
    // and runtime as before. See shadow.s.
    let shadows = r
        .maps
        .iter()
        .filter_map(|m| m.pictures.as_ref())
        .any(|p| p.images.iter().any(|i| i.shadow.is_some()));
    if shadows {
        out.line("; Some picture is a shadow. See shadow.s.");
        out.constant("SHADOW_PICTURES", 1);
        out.line("");
    }
    if bands {
        if r.window_slots > 0 {
            return Err(Bad::new(
                "pictures as a band of BG2 and ShowWindow take the same rows of the \
                 window's tilemap: a game does not get both",
            ));
        }
        out.line("; Some picture is shown as a band of BG2. See band.s.");
        out.constant("BAND_PICTURES", 1);
        out.line("");
    }
    // Only in a test cartridge that asks for it: the probe costs cycles in
    // every vblank, so the ROM that gets played does not carry it. See
    // `vblank_probe` in vblank.s.
    if r.vblank_probe {
        out.push_str(
            "; The vblank's last line, to RAM, for a test: see `vblank_probe`.\n\
             VBLANK_PROBE = 1\n\n",
        );
    }
    // The fade ramp, in bank 0: `fade_tick` reads it with `lda fade_ramp, x`.
    out.push_str(
        ".segment \"TABLES\"\n\
         ; The master brightness on each frame of the ramp, from\n\
         ; black to full. Going down it is read backwards.\n",
    );
    out.bytes_unplaced("fade_ramp", fade_ramp());
    out.push('\n');
    // The data goes in RODATA, which the linker spreads over the upper
    // banks; what stays in TABLES —bank 0— is what the console walks with a
    // bare `lda table, x`.
    out.push_str(".segment \"RODATA\"\n");
    out.push_str(&per_map.maps);
    // Each variable's RM2k number, in order, and its slot beside it: what
    // `var_slot_of` searches for a `ControlVars` that names its variable by
    // another one's value. Not the wide variables' high words, which go
    // after every other slot as negative numbers.
    let numbers: BTreeMap<i64, i64> = r
        .variables
        .iter()
        .copied()
        .filter(|&(v, _)| v >= 0)
        .collect();
    out.line("");
    out.line("; Each variable's RM2k number, in order, and its slot: see `var_slot_of`.");
    out.constant("VAR_NUMBERS_N", numbers.len());
    out.words("var_numbers", numbers.keys());
    out.words("var_number_slots", numbers.values());

    let mut notes = per_map.notes.clone();
    window_section(&mut out, r, &windows, &t, screens)?;
    picture_section(&mut out, r, &mut notes)?;
    big_pictures_section(&mut out, r)?;
    big_pieces_section(&mut out, r)?;
    animations_section(&mut out, r, &mut notes)?;
    title_section(&mut out, title_menu)?;
    full_screens_section(&mut out, r)?;
    let rest = Rest {
        r,
        db,
        slots,
        screens,
        t: &t,
        bs: &bs,
        model,
        faces: &faces,
    };
    rest.write(&mut out, &mut notes)?;
    custom_menu::section(&mut out, &screens.custom_menus)?;
    debug_screen::section(&mut out, screens.debug_screen.as_ref(), &r.rom.build)?;
    skills_screen::section(&mut out, screens)?;
    name_screen::section(&mut out, screens, r.typed.len())?;
    out.push_str(&per_map.tables);
    timer_and_case(&mut out, r);
    if let Some(what) = out.out_of_width() {
        return Err(Bad::new(format!("{what}: it does not fit")));
    }
    Ok(Emitted {
        text: out.into_text(),
        notes,
        report: per_map.report,
        frames: per_map.frames,
        raw: per_map.raw,
    })
}

/// The cartridge's one font, colour-free, a table per phase, and the
/// colours each of its three writers puts in it —the message window, the
/// text screens and the slot bank—, as constants: the runtime's
/// `font_ink.inc` composes a letter with them as immediates. And where the
/// boxes' letters start in it. Until 2026-11-20 each writer had its own
/// table, already coloured: `font_pre`, `scr_pre` and `slot_pre`.
fn font_section(out: &mut Inc, screens: &Answer) -> Result<()> {
    let font = &screens.font;
    for (phase, data) in font.prerender.iter().enumerate() {
        out.block(format!("font_pre{phase}"), data);
    }
    out.line("; The console's glyphs, and where a box's letter k is: glyph");
    out.line("; FONT_LETTERS_AT + k of the font, past the screens' own.");
    out.constant("FONT_CONSOLE_GLYPHS", rm2k_snes_text::font::CONSOLE_GLYPHS);
    out.constant("FONT_LETTERS_AT", font.letters_at);
    // And each letter the text screens carry, by its code point: the
    // glyph a screen's byte names, less 32. No byte of the ROM: a test
    // reads them from the symbols to decode what a screen wrote. The
    // halves of the boxes' icons among them are not letters, and the
    // screens write theirs with their own glyphs.
    let shown = ScreenGlyphs::of(screens);
    // How many the text screens reach, if any: with none, no name carries
    // a letter past the screens' icons, so `msg_name_letter` has nothing
    // to take back to the window's numbering, and without the symbol its
    // code is not assembled.
    if !shown.letters.is_empty() {
        out.line("; The letters the text screens reach, from FONT_LETTERS_AT.");
        out.constant("FONT_SCREEN_LETTERS", shown.letters.len());
    }
    for (k, c) in shown.letters.iter().enumerate() {
        if rm2k_snes_text::exfont::is_half(*c) {
            continue;
        }
        out.push_str(&format!(
            "FONT_LETTER_{:04X} = {}\n",
            *c as u32,
            shown.letters_at + k
        ));
    }
    for (prefix, ink) in [
        ("MSG", &screens.window.font_ink),
        ("SCR", &screens.text_inks.font_ink),
        ("SLOT", &screens.slots.font_ink),
    ] {
        for (k, c) in ink.rows.iter().enumerate() {
            out.push_str(&format!("{prefix}_INK_{k} = {c}\n"));
        }
        out.push_str(&format!("{prefix}_INK_SHADOW = {}\n", ink.shadow));
    }
    out.push('\n');
    Ok(())
}

fn window_section(
    out: &mut Inc,
    r: &Emit,
    windows: &[SystemWindow],
    t: &Geometry,
    screens: &Answer,
) -> Result<()> {
    // The window is a single one for the whole cartridge, in palette 0. That
    // the background does not step on it comes from the split —it starts at
    // `reserved`— but it is checked anyway: no single map's comparison
    // would see it.
    let reserved = cgram_reserved(r.window_colors);
    for m in &r.maps {
        let used = (m.cgram.len() / 2) as i64;
        let above = m.above_first * COLORS_PER_PALETTE as i64;
        if used + i64::from(reserved) > above {
            return Err(Bad::new(format!(
                "the background of map {} uses {used} CGRAM entries from {reserved} and steps \
                 on the upper layer, which starts at {above}",
                m.id
            )));
        }
    }
    out.push_str("\n; --- the message window ---\n");
    // One window per System the cartridge switches between, the starting
    // one's with the plain labels: see `normalized_windows`. The background
    // of the text area goes as one line only if it is one in all of them,
    // because `prime_line` reads them all the same way.
    // How many: the runtime reads the pieces through `window_systems` only
    // when there are more than one —see `window_system.s`—.
    out.constant("WINDOW_SYSTEMS", windows.len());
    // How many wide variables the cartridge has: the event compiler lists
    // their high words' slots with the variable's number negated. Without
    // any, the runtime leaves out the code that compares them —see
    // `OP_IF_WIDE` in number_input.s—, which a cartridge tight in `FAR3`
    // has no room for.
    let wide = r.variables.iter().filter(|(v, _)| *v < 0).count();
    out.constant("WIDE_VARIABLES", wide);
    let one_line = windows.iter().all(|w| Backdrop::of(w, t).is_one_line());
    for (k, w) in windows.iter().enumerate() {
        window_pieces(out, r, w, t, &system_suffix(k), one_line)?;
    }
    if r.window_slots > 0 {
        show_window_pieces(out, r, windows)?;
    }
    if windows.len() > 1 {
        window_systems_table(out, windows.len(), r.window_slots > 0);
    }
    message_frames(out, r);
    let window = &screens.window;
    out.block("font_table", &window.font);
    // How far each letter moves the line, and how far it paints: the
    // composer adds the first and checks the second against the edge. The
    // message window's, with the letters its boxes draw; the text screens'
    // are `font_advance` and `font_reach`, further down.
    out.block("msg_font_advance", &window.advances);
    out.block("msg_font_reach", &window.reach);

    font_section(out, screens)?;
    out.block("messages", &r.messages);
    // How big it is and how big it can be, for the space a build measures: the operand
    // of `OP_MESSAGE` is sixteen bits, in steps of `MESSAGES_STEP`.
    out.constant("MESSAGES_BYTES", r.messages.len());
    out.constant("MESSAGES_CAP", 0x10000 * MESSAGES_STEP);
    // The pairs its letters are written with, for `message_tick`.
    out.block("message_pairs", &r.message_pairs.table);
    out.constant("MESSAGE_PAIR_FIRST", r.message_pairs.first);
    message_faces(out, &r.faces, r.rom.msu != MsuData::Optional)?;
    Ok(())
}

/// The bytes one face of the message window takes in the cartridge: its 36
/// 4bpp tiles and its fifteen colour words. `FACE_BYTES` in the runtime's
/// `message_face.s`, which reads them.
pub const MESSAGE_FACE_BYTES: usize = 36 * 32 + 15 * 2;

/// The faces the message window shows, one block each —a block stays whole
/// in one bank, and all the faces together can be more than one—, and the
/// table of long pointers `OP_FACE` indexes, `message_face_ptr`. `faces.rs`
/// in `rm2k-snes-screens` says what each one holds.
///
/// In a cartridge that needs the MSU-1 —`msu`— one may travel in the `.msu`:
/// a box that changes face reads it into WRAM, `face_from_msu`. Not one a
/// battle may show, which is uploaded from the ROM a piece a vblank.
fn message_faces(out: &mut Inc, faces: &[MessageFace], msu: bool) -> Result<()> {
    out.line("; The faces of the message window: `MESSAGE_FACES` of `MESSAGE_FACE_BYTES`");
    out.line("; each, and a long pointer to each one. See the runtime's message_face.s.");
    out.constant("MESSAGE_FACES", faces.len());
    out.constant("MESSAGE_FACE_BYTES", MESSAGE_FACE_BYTES);
    for (k, face) in faces.iter().enumerate() {
        if face.tiles.len() != 36 * 32 || face.palette.len() != 15 {
            return Err(Bad::new(format!(
                "message face {k} has {} bytes of tiles and {} colours, not 1152 and 15",
                face.tiles.len(),
                face.palette.len()
            )));
        }
        let mut data = face.tiles.clone();
        data.extend(words_le(face.palette.iter().map(|&w| w as u32)));
        out.msu_block(format!("message_face_{k}"), &data, msu && !face.in_battle);
    }
    // The pointers, by hand: a word and a bank each, like `window_systems`.
    out.declare("message_face_ptr", (faces.len() * 3).max(1));
    if faces.is_empty() {
        out.push_str("    .byte $FF\n");
    }
    for k in 0..faces.len() {
        out.far(&format!("message_face_{k}"));
    }
    out.push('\n');
    Ok(())
}

/// What goes after the labels of the `k`-th System's window pieces: nothing
/// for the System the cartridge starts with, `_k` for the `k`-th it
/// switches to.
fn system_suffix(k: usize) -> String {
    if k == 0 {
        String::new()
    } else {
        format!("_{k}")
    }
}

/// One System's message window: its tiles, its palette, its two planes of
/// cells for each window base, its arrow's cells, the text area's
/// background and the bar over it. `suffix`, its [`system_suffix`], goes
/// after every label.
fn window_pieces(
    out: &mut Inc,
    r: &Emit,
    window: &SystemWindow,
    t: &Geometry,
    suffix: &str,
    one_line: bool,
) -> Result<()> {
    let reserved = cgram_reserved(r.window_colors);
    out.block(format!("window_tiles{suffix}"), &window.tiles);
    // Only the `reserved` at the bottom: from there up it is the
    // background's.
    let words: Vec<u32> = window
        .cgram
        .iter()
        .take(reserved as usize)
        .map(|&w| w.into())
        .collect();
    out.block(format!("window_cgram{suffix}"), &words_le(words));
    // One layout of the cells per window base the VRAM layouts use, with
    // the upper layer's priority so it covers the hero and the events.
    //
    // Each one is two planes, one after the other, and the console stamps
    // both in the window's tilemap: the window as it is, and below it the
    // same window without its frame —`MessageOptions` without the
    // background—, where only the text cells remain and every other one is
    // cell 0, the BG2 tile that is blank in every map. Which one shows is
    // the scroll: see `msg_hdma_build` in the runtime.
    let text_base = window.base;
    for (base, label) in WINDOW_BASES
        .iter()
        .zip(["window_cells", "window_cells_256"])
    {
        let label = format!("{label}{suffix}");
        let mut framed = Vec::new();
        let mut bare = Vec::new();
        for row in &window.cells {
            for &c in row {
                let cell =
                    entry(base + c as u32, false, false, PRIORITY_ABOVE) | (WINDOW_PALETTE << 10);
                framed.push(cell);
                bare.push(if c >= text_base { cell } else { 0 });
            }
        }
        framed.extend(bare);
        out.block(&label, &words_le(framed));
    }
    // The cells of the arrow of a message waiting for a key, per window base
    // in the order of `window_cells`: with the frame, off and on, and
    // without it, off and on. Off is what the window has there —its frame,
    // or cell 0 without it—. The console writes one of the four on the
    // plane the window shows: see `msg_arrow` in the runtime.
    let arrow = &window.arrow;
    let arrow_row = t.n("WINDOW_ARROW_ROW") as usize;
    let arrow_col = t.n("WINDOW_ARROW_COL") as usize;
    let arrow_cells = t.n("WINDOW_ARROW_CELLS") as usize;
    if arrow.len() != 2 * arrow_cells {
        return Err(Bad::new(format!(
            "the window's arrow has {} tiles and it takes {arrow_cells} cells, with the frame and \
             without it",
            arrow.len()
        )));
    }
    let under: &[usize] = window.cells.get(arrow_row).map_or(&[], Vec::as_slice);
    if under.len() < arrow_col + arrow_cells {
        return Err(Bad::new(format!(
            "the window's arrow goes at row {arrow_row}, columns {arrow_col} to {}, and the \
             window has no cell there",
            arrow_col + arrow_cells - 1
        )));
    }
    let mut arrow_table = Vec::new();
    for base in WINDOW_BASES {
        let cell = |tile: usize| {
            entry(base + tile as u32, false, false, PRIORITY_ABOVE) | (WINDOW_PALETTE << 10)
        };
        for k in 0..arrow_cells {
            arrow_table.push(cell(under[arrow_col + k]));
        }
        for &tile in &arrow[..arrow_cells] {
            arrow_table.push(cell(tile));
        }
        arrow_table.extend(std::iter::repeat_n(0, arrow_cells));
        for &tile in &arrow[arrow_cells..] {
            arrow_table.push(cell(tile));
        }
    }
    out.block(
        format!("window_arrow_cells{suffix}"),
        &words_le(arrow_table),
    );
    // And the arrow over nothing as two objects' tiles, for a window
    // without its background in a map that has room for them: the same
    // tiles the window's cells name, in the window's palette, which the
    // console copies to a sprite palette. See `arrow_obj` in record.rs.
    //
    // A tile the window does not carry goes blank: the screens stage always
    // carries the arrow's, among `tiles` before `base`, and only a made-up
    // window —the tests' carry three tiles— names one past them.
    let tiles = &window.tiles;
    let mut arrow_obj = Vec::with_capacity(arrow_cells * 32);
    for &tile in &arrow[arrow_cells..] {
        let at = tile * 32;
        let mut bytes = tiles
            .get(at..)
            .unwrap_or_default()
            .iter()
            .take(32)
            .copied()
            .collect::<Vec<u8>>();
        bytes.resize(32, 0);
        arrow_obj.extend(bytes);
    }
    out.block(format!("window_arrow_obj{suffix}"), &arrow_obj);
    // And the gold window, which `ShowInn` opens next to its greeting, as
    // objects in the arrow's sprite palette: its 44 tiles, the fifteen words
    // of that palette from entry 1 —the window's own and the colours it
    // adds—, and the twelve entries a greyed option's glyph rows take. See
    // `gold` in rm2k-snes-screens' `message_window.rs`, and the runtime's
    // gold_window.s.
    let gold = &window.gold;
    {
        let mut gold_block = gold.tiles.clone();
        if gold_block.len() != GOLD_TILES * 32 {
            return Err(Bad::new(format!(
                "the gold window has {} bytes of tiles, not {}",
                gold_block.len(),
                GOLD_TILES * 32
            )));
        }
        gold_block.extend(words_le(
            gold.cgram.iter().skip(1).take(15).map(|&w| u32::from(w)),
        ));
        let disabled = &window.disabled;
        if disabled.len() != 12 {
            return Err(Bad::new(format!(
                "the window's disabled ink has {} rows, not twelve",
                disabled.len()
            )));
        }
        gold_block.extend(disabled);
        // And the text's twenty colours, which go with the grey: for each,
        // the word the box's ink entry takes and the entries of the glyph's
        // twelve rows with the ink and without it. See `inks` in
        // rm2k-snes-screens and the runtime's message_pace.s. Only in a
        // cartridge whose boxes type a colour, the one whose window keeps the
        // ink: the others never read them —`colour` in the runtime is 0
        // without an ink—, and half a kilobyte of nothing would only move
        // the rest of the packing.
        if window.ink > 0 {
            gold_block.extend(text_inks(window)?);
        }
        if suffix.is_empty() {
            out.line("; The gold window: its size, where its number ends and its text's top,");
            out.line("; in pixels. See the runtime's gold_window.s.");
            out.constant("GOLD_WIDTH", gold.width);
            out.constant("GOLD_HEIGHT", gold.height);
            out.constant("GOLD_RIGHT", gold.right);
            out.constant("GOLD_TEXT_Y", gold.text_y);
            out.line("; The window's entry a box's ink takes, 0 if its boxes type no");
            out.line("; colour but 0. See the runtime's message_pace.s.");
            out.constant("TEXT_INK_ENTRY", window.ink);
            out.line("; And how many a box has: the second colour's is the entry before.");
            out.constant("TEXT_INKS", window.ink_entries);
        }
        out.block(format!("window_gold{suffix}"), &gold_block);
    }
    // The text area's background, one line —two cell rows— after another,
    // which `prime_line` copies under each line before its letters. When
    // every line is the same —a window over one colour, `[windows.
    // background]`— only the first goes, and `prime_line` copies it under
    // all of them: a quarter of the bytes.
    let backdrop = Backdrop::of(window, t);
    let backdrop_lines = if one_line { 1 } else { backdrop.lines };
    if suffix.is_empty() {
        out.constant("WINDOW_BACKDROP_LINES", backdrop_lines);
    }
    out.block(
        format!("window_backdrop{suffix}"),
        if one_line {
            &backdrop.bytes[..backdrop.line]
        } else {
            &backdrop.bytes
        },
    );
    // And the same background with the System's cursor on each line, and
    // one line's with the cursor over nothing: a choice's highlighted
    // option is composed over these. See `prime_line` in the runtime.
    out.block(format!("window_bar{suffix}"), &window.bar);
    out.block(format!("window_bar_bare{suffix}"), &window.bar_bare);
    Ok(())
}

/// How many text colours a System has, and the bytes each takes in
/// `window_gold` after the grey: the ink's word and two sets of twelve
/// entries. `INK_COLOURS` and `INK_BYTES` in the runtime's message_pace.s.
pub const INK_COLOURS: usize = 20;
pub const INK_BYTES: usize = 2 + 12 + 12;

/// The window's `inks` as the cartridge carries them: see [`INK_BYTES`].
fn text_inks(window: &SystemWindow) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(INK_COLOURS * INK_BYTES);
    let inks = &window.inks;
    if inks.len() != INK_COLOURS {
        return Err(Bad::new(format!(
            "the window has {} text colours, not {INK_COLOURS}",
            inks.len()
        )));
    }
    for ink in inks {
        out.extend(words_le([u32::from(ink.word)]));
        for rows in [&ink.inked, &ink.plain] {
            if rows.len() != 12 {
                return Err(Bad::new(format!(
                    "a text colour has {} rows, not twelve",
                    rows.len()
                )));
            }
            out.extend(rows);
        }
    }
    Ok(out)
}

/// A window's text area background, as `prime_line` reads it: one line
/// —two cell rows— after another.
struct Backdrop {
    bytes: Vec<u8>,
    /// The bytes of a line.
    line: usize,
    /// How many lines the text area has.
    lines: usize,
}

impl Backdrop {
    fn of(window: &SystemWindow, t: &Geometry) -> Backdrop {
        Backdrop {
            bytes: window.background.clone(),
            line: (t.n("WINDOW_TEXT_COLS") * 2 * 32) as usize,
            lines: (t.n("WINDOW_TEXT_ROWS") / 2) as usize,
        }
    }

    /// Whether every line is the same: a window over one colour,
    /// `[windows.background]`.
    fn is_one_line(&self) -> bool {
        let first = &self.bytes[..self.line.min(self.bytes.len())];
        self.bytes.len() == self.line * self.lines
            && self.bytes.chunks(self.line).all(|l| l == first)
    }
}

/// How many bytes a System's entry takes in `window_systems`: the ten
/// 24-bit pointers `window_select` copies to `WINDOW_NOW`, in the order of
/// `WS_TILES` and the rest in the runtime's `window_system.s`; and an
/// eleventh, `WS_SHOW_WINDOW`, in a cartridge with `ShowWindow`s.
pub const WINDOW_SYSTEM_BYTES: usize = 30;

/// The tiles of `ShowWindow`'s pattern —the runtime's `SW_PATTERN_TILES`—,
/// and the bytes of a list's cursor: its eight pieces and what each keeps
/// of what is under it, 32 bytes each. See `message_window::Window`.
const PATTERN_TILES: usize = 16;
const CURSOR_BYTES: usize = 8 * 64;

/// What each System gives `ShowWindow`'s windows, `window_show{suffix}`:
/// what fills them —the sixteen cells of its pattern in a cartridge where a
/// System tiles one, or the one cell `sw_background_up` puts in every
/// window's background otherwise— and, in a cartridge with a list, the
/// System's cursor. See show_window.s.
fn show_window_pieces(out: &mut Inc, r: &Emit, windows: &[SystemWindow]) -> Result<()> {
    out.line("; ShowWindow's background, in tiles, and whether a window is a list. See");
    out.line("; show_window.s.");
    out.constant(
        "SW_PATTERN_TILES",
        if r.window_pattern { PATTERN_TILES } else { 1 },
    );
    out.constant("SW_LISTS", u8::from(r.window_lists));
    for (k, w) in windows.iter().enumerate() {
        if w.pattern.len() != PATTERN_TILES * 32 || w.cursor.len() != CURSOR_BYTES {
            return Err(Bad::new(format!(
                "System {k}'s window has {} bytes of pattern and {} of cursor, not {} and {CURSOR_BYTES}",
                w.pattern.len(),
                w.cursor.len(),
                PATTERN_TILES * 32
            )));
        }
        let mut block = if r.window_pattern {
            w.pattern.clone()
        } else {
            w.pattern[..32].to_vec()
        };
        if r.window_lists {
            block.extend(&w.cursor);
        }
        out.block(format!("window_show{}", system_suffix(k)), &block);
    }
    Ok(())
}

/// The gold window's tiles: 88x32 in 8x8 objects. `GOLD_OBJ_TILES` in
/// record.rs, which keeps room for them past a map's sprite bank.
const GOLD_TILES: usize = crate::record::GOLD_OBJ_TILES;

/// The table the runtime finds each System's window in: per System, in the
/// cartridge's order, a pointer to each of its pieces.
fn window_systems_table(out: &mut Inc, systems: usize, show_window: bool) {
    let bytes = WINDOW_SYSTEM_BYTES + if show_window { 3 } else { 0 };
    out.line("; The message window of each System, for `window_select`.");
    out.constant("WINDOW_SYSTEM_BYTES", bytes);
    out.declare("window_systems", systems * bytes);
    for k in 0..systems {
        let suffix = system_suffix(k);
        for piece in [
            "window_tiles",
            "window_cgram",
            "window_cells",
            "window_cells_256",
            "window_arrow_cells",
            "window_backdrop",
            "window_bar",
            "window_bar_bare",
            "window_arrow_obj",
            "window_gold",
        ] {
            out.far(&format!("{piece}{suffix}"));
        }
        if show_window {
            out.far(&format!("window_show{suffix}"));
        }
    }
    out.push('\n');
}

/// How many of the windows are frames a game draws around its messages with
/// pictures —`MESSAGE_FRAMES`—, and with any, what each window covers,
/// `message_frames`: four bytes per window in `window_systems`' order, the
/// Systems' at zero, which the runtime does not read. Its first column and
/// its last, its first line and how many. And which faces are blank. See
/// `runtime/window_system.s`.
fn message_frames(out: &mut Inc, r: &Emit) {
    let frames = r.window_systems.iter().filter(|s| s.frame.is_some());
    let count = frames.count();
    out.constant("MESSAGE_FRAMES", count);
    if count == 0 {
        return;
    }
    let mut table = vec![0u8; MESSAGE_FRAME_BYTES];
    for s in &r.window_systems {
        table.extend(s.frame.map_or([0; MESSAGE_FRAME_BYTES], |f| {
            [f.left, f.right, f.top, f.rows]
        }));
    }
    out.constant("MESSAGE_FRAME_BYTES", MESSAGE_FRAME_BYTES);
    out.block("message_frames", &table);
    let mut blank: Vec<u8> = r.faces.iter().map(|f| f.blank.into()).collect();
    if blank.is_empty() {
        blank.push(0);
    }
    out.block("message_face_blank", &blank);
}

/// What a window takes in `message_frames`.
const MESSAGE_FRAME_BYTES: usize = 4;

/// The starting System's window and those of the Systems the cartridge
/// switches to, all with the same tile numbers: the text area starts where
/// the largest frame ends —`WINDOW_TEXT_BASE` is one for the whole
/// cartridge— and a smaller frame is padded with blank tiles up to it. The
/// font's composed tables are the starting System's for all of them, so
/// each has to give the text the same entries: the screens stage laid them
/// out that way —see `text_rows` in rm2k-snes-screens' `message_window.rs`—,
/// and this
/// checks it. With one System, its window as it came.
fn normalized_windows(window: &SystemWindow, others: &[OtherSystem]) -> Result<Vec<SystemWindow>> {
    if others.is_empty() {
        return Ok(vec![window.clone()]);
    }
    let mut all = vec![window.clone()];
    let mut base = window.base;
    for o in others {
        let w = &o.window;
        base = base.max(w.base);
        if (&w.color, w.shadow) != (&window.color, window.shadow) {
            return Err(Bad::new(format!(
                "System {:?} gives the text other palette entries than the starting one: the \
                 font's tables are one for all of them",
                o.system
            )));
        }
        all.push(w.clone());
    }
    for w in &mut all {
        let own = w.base;
        w.tiles.resize(base * 32, 0);
        for c in w.cells.iter_mut().flatten() {
            if *c >= own {
                *c = *c - own + base;
            }
        }
        w.base = base;
    }
    Ok(all)
}

/// How many bytes a picture's entry takes in `picture_data`: see
/// [`picture_tables`].
pub const PICTURE_ENTRY: usize = 16;

/// The bit of an entry's palette byte that sends the picture behind what
/// its map draws above the hero: `PIC_BEHIND` in the runtime's
/// picture_far.s, which builds the object's attributes with it.
pub const PICTURE_BEHIND: u8 = 0x10;

/// The bits of an entry's palette byte that send the picture behind the map
/// itself, so that it only hides what it is in front of: `PIC_MASK` in the
/// runtime, with PICTURE_BEHIND's because the two make priority 0.
pub const PICTURE_MASK: u8 = 0x18;

/// The bit of an entry's palette byte that shows the picture as a band of
/// BG2 and not as objects: `PIC_BAND` in the runtime's band.s. Its palette
/// is then a background one, its objects its cells and its entry's bytes 12
/// and 13 its first row and how many: see [`picture_tables`].
pub const PICTURE_BAND: u8 = 0x20;

/// The bit of an entry's palette byte that says the picture is a shadow:
/// none of it is drawn, and its entry's objects are its rows' spans, two
/// bytes each —the first and the last drawn column from its corner, or
/// $FF and 0 for a row with nothing—, its count of objects 0 and its byte
/// 12 how many rows. `PIC_SHADOW` in the runtime's shadow.s. See
/// [`crate::request::PictureImage::shadow`].
pub const PICTURE_SHADOW: u8 = 0x80;

/// The bit of an entry's palette byte that says its palette is a
/// character's, which its colours went into —`lend_pictures` in Wally—:
/// `PIC_LENT` in the runtime's far_ram.s. Showing it writes no palette:
/// the map's already carries its colours, and `pic_lent_raw` keeps them out
/// of the screen's tint. See [`crate::request::PictureImage::lent`].
pub const PICTURE_LENT: u8 = 0x40;

/// The pictures each map carries, as the console reads them with
/// `lda f:picture_data, x`: `picture_maps` has a word per map, the offset of
/// its block in `picture_data`, or 0 if it carries none. A map's block is
///
/// ```text
///   word  the first tile of its sprite bank the pictures start at
///   byte  how many pictures
///   then PICTURE_ENTRY bytes per picture, in the bytecode's order:
///     word  half its width, in RM2k's pixels
///     word  half its height
///     byte  how many objects
///     byte  its sprite palette, counted from the top: 0 is palette 7;
///           and PICTURE_BEHIND if it goes at the characters' priority,
///           behind what the map draws above the hero —`behind_map`—, or
///           PICTURE_MASK if it goes behind the map —`mask`—
///     word  where its objects are: per object dx and dy from its corner,
///           and a word with its tile from the first one in the low nine
///           bits and bit 15 for an 8x8 object instead of a 32x32
///     word  where its sixteen colours are, entry 0 included: the
///           palette's, which the pictures that share it point to once
///     word  the first tile again, so drawing needs the entry alone
///     two bytes of nothing
///     byte  its number in RM2k: a big picture up of a higher one covers
///           it —`pic_covered` in the runtime's big_picture.s—
///     a byte of nothing, so an entry is a shift away
/// ```
///
/// A picture shown as a band of BG2 —`PictureImage::band`— has
/// PICTURE_BAND in its palette byte, whose palette is then a background
/// one, counted from 0; its objects are its cells, the screen's column and
/// row and the word BG2 shows there; and the first two of the four bytes
/// of nothing are the screen's first row it takes and how many. On a map
/// whose bands borrow the cache's slots —`MapPictures::lent`— the last two
/// are how many slots and which of the third answer's blobs their tiles
/// are, which `picture_lent` points at: per slot a pose as the console
/// uploads one, every tile of its 4x4. Zero slots on every other.
///
/// A shadow —`PictureImage::shadow`— has PICTURE_SHADOW in its palette
/// byte and nothing else of it is a sprite's: no objects, so drawing it
/// draws nothing; where its objects would be, its rows' spans; and the
/// first of the four bytes of nothing, how many rows.
///
/// One that takes turns in its tiles —`PictureImage::turn`— has PICTURE_TURN
/// in its last byte, and the first two of the four are which of the fourth
/// answer's [`Turns`] it is, a word.
///
/// All in one `.block` each, so the offsets are sixteen bits and a colour
/// pointer never crosses a bank.
pub fn picture_tables(
    maps: &[crate::request::Map],
) -> Result<(Vec<u8>, Vec<u8>, Vec<Vec<u8>>, Turns)> {
    let mut lent_blobs: Vec<Vec<u8>> = Vec::new();
    let mut turns = Turns::default();
    let mut data = vec![0u8];
    let mut shared = HashMap::new();
    let mut starts = Vec::with_capacity(maps.len());
    for map in maps {
        let Some(p) = &map.pictures else {
            starts.push(0u16);
            continue;
        };
        let whose = |what: String| Bad::new(format!("map {}: {what}", map.id));
        let start = data.len();
        let n = p.images.len();
        if n == 0 || n > 255 {
            return Err(whose(format!("{n} pictures")));
        }
        data.extend(
            u16::try_from(p.base)
                .map_err(|_| whose(format!("pictures at tile {}", p.base)))?
                .to_le_bytes(),
        );
        data.push(n as u8);
        let entries = data.len();
        data.resize(entries + n * PICTURE_ENTRY, 0);
        // The first tile again at the end of each entry, so drawing needs
        // the entry alone.
        let base = i16::try_from(p.base)
            .map_err(|_| whose(format!("a picture's {}", p.base)))?
            .to_le_bytes();
        // Each palette's colours once, by its index.
        let mut colors_of = BTreeMap::new();
        // The bands' borrowed tiles, if they borrow: how many slots and
        // which blob.
        let lent = match &p.lent {
            Some(l) => {
                let slots = u8::try_from(l.slots)
                    .ok()
                    .filter(|&s| s > 0)
                    .ok_or_else(|| whose(format!("{} slots lent", l.slots)))?;
                let index = u8::try_from(lent_blobs.len())
                    .map_err(|_| whose("more than 255 maps lend".into()))?;
                lent_blobs.push(lent_poses(l).map_err(&whose)?);
                [slots, index]
            }
            None => [0, 0],
        };
        for (i, image) in p.images.iter().enumerate() {
            let palette = u8::try_from(image.palette_index)
                .ok()
                .filter(|&p| p < 8)
                .ok_or_else(|| {
                    whose(format!(
                        "sprite palette {} from the top",
                        image.palette_index
                    ))
                })?;
            let entry = match (&image.shadow, image.band) {
                (Some(spans), _) => {
                    let rows = u8::try_from(spans.len())
                        .map_err(|_| whose(format!("a shadow of {} rows", spans.len())))?;
                    let mut bytes = Vec::with_capacity(2 * spans.len());
                    for &[l, r] in spans {
                        let byte = |v: i64| {
                            u8::try_from(v).map_err(|_| whose(format!("a shadow's column {v}")))
                        };
                        bytes.push(byte(l)?);
                        bytes.push(byte(r)?);
                    }
                    let spans_at = put_once(&mut data, &mut shared, bytes);
                    // It has no colours: never shared with a sprite palette
                    // of the same number, whose pictures would be black.
                    let mut own = image.clone();
                    own.palette_index = BAND_COLORS_KEY + i as i64;
                    own.objects.clear();
                    let mut entry = picture_entry(
                        &mut data,
                        &mut shared,
                        &own,
                        &mut colors_of,
                        PICTURE_SHADOW,
                        [base[0], base[1], rows, 0, number(image)?, 0],
                        &whose,
                    )?;
                    entry[6..8].copy_from_slice(
                        &u16::try_from(spans_at)
                            .map_err(|_| whose("the pictures' table passes 64 KB".into()))?
                            .to_le_bytes(),
                    );
                    entry
                }
                // A band's colours are a background palette's: never shared
                // with a sprite palette of the same number.
                (None, Some([top, rows])) => {
                    let byte =
                        |v: i64| u8::try_from(v).map_err(|_| whose(format!("a band's row {v}")));
                    let mut own = image.clone();
                    own.palette_index = BAND_COLORS_KEY + i as i64;
                    picture_entry(
                        &mut data,
                        &mut shared,
                        &own,
                        &mut colors_of,
                        palette | PICTURE_BAND,
                        [base[0], base[1], byte(top)?, byte(rows)?, lent[0], lent[1]],
                        &whose,
                    )?
                }
                (None, None) if image.turn.is_some() => {
                    // Its colours are its own: another with the same palette
                    // may be up at another time with others.
                    let mut own = image.clone();
                    own.palette_index = BAND_COLORS_KEY + i as i64;
                    let which = turns.add(map, p.base, image).map_err(&whose)?;
                    let which = which.to_le_bytes();
                    picture_entry(
                        &mut data,
                        &mut shared,
                        &own,
                        &mut colors_of,
                        palette | if image.behind_map { PICTURE_BEHIND } else { 0 },
                        [
                            base[0],
                            base[1],
                            which[0],
                            which[1],
                            number(image)?,
                            PICTURE_TURN,
                        ],
                        &whose,
                    )?
                }
                (None, None) => picture_entry(
                    &mut data,
                    &mut shared,
                    image,
                    &mut colors_of,
                    palette
                        | if image.behind_map { PICTURE_BEHIND } else { 0 }
                        | if image.mask { PICTURE_MASK } else { 0 }
                        | if image.lent { PICTURE_LENT } else { 0 },
                    [base[0], base[1], 0, 0, number(image)?, 0],
                    &whose,
                )?,
            };
            let at = entries + i * PICTURE_ENTRY;
            data[at..at + PICTURE_ENTRY].copy_from_slice(&entry);
        }
        starts.push(
            u16::try_from(start).map_err(|_| whose("the pictures' table passes 64 KB".into()))?,
        );
    }
    Ok((
        words_le(starts.iter().map(|&s| u32::from(s))),
        data,
        lent_blobs,
        turns,
    ))
}

/// The last byte of the entry of a picture that takes turns in its tiles:
/// `PICT_ENTRY_TURN` in the runtime's picture_turns.s. 0 in any other's.
pub const PICTURE_TURN: u8 = 1;

/// The tiles of the pictures that are uploaded when they are shown
/// —[`crate::request::Turn`]—, as the console takes them up: where each goes,
/// the VRAM word of its first tile, and which of the blobs it is. A drawing
/// that several maps show is one blob.
#[derive(Default, Debug)]
pub struct Turns {
    pub entries: Vec<(u16, usize)>,
    pub blobs: Vec<Vec<u8>>,
}

impl Turns {
    /// The entry of `image`, of `map`'s, whose pictures start at tile `base`.
    fn add(
        &mut self,
        map: &crate::request::Map,
        base: i64,
        image: &crate::request::PictureImage,
    ) -> std::result::Result<u16, String> {
        let turn = image.turn.as_ref().ok_or("a picture with no turn")?;
        let mut tiles = vec![0u8; turn.tiles * COMMON_TILE];
        for (number, cell) in &turn.cells {
            if cell.len() != 64 || *number >= turn.tiles {
                return Err(format!(
                    "tile {number} of a picture's {} with {} pixels",
                    turn.tiles,
                    cell.len()
                ));
            }
            tiles[number * COMMON_TILE..(number + 1) * COMMON_TILE]
                .copy_from_slice(&pack_tile(&cell.chunks(8).collect::<Vec<_>>(), 4));
        }
        let layout = crate::record::layout_of(map).map_err(|e| e.to_string())?;
        let first = base as usize + turn.at;
        if first + turn.tiles > layout.sprites.count as usize {
            return Err(format!(
                "a picture's tiles {first} to {} of {}",
                first + turn.tiles,
                layout.sprites.count
            ));
        }
        // A 32x32 object's rows of tiles are counted within a name table.
        let wraps = |o: &&[i64; 3]| o[2] & 0x8000 == 0 && (base + o[2]).rem_euclid(256) >= 208;
        if let Some(o) = image.objects.iter().find(wraps) {
            return Err(format!(
                "a picture's 32x32 object at tile {} wraps over its name table",
                base + o[2]
            ));
        }
        let vram = u16::try_from(layout.sprites.base as usize + first * 16)
            .map_err(|_| format!("a picture's tile {first} past VRAM"))?;
        let blob = match self.blobs.iter().position(|b| *b == tiles) {
            Some(k) => k,
            None => {
                self.blobs.push(tiles);
                self.blobs.len() - 1
            }
        };
        let entry = (vram, blob);
        let at = match self.entries.iter().position(|e| *e == entry) {
            Some(k) => k,
            None => {
                self.entries.push(entry);
                self.entries.len() - 1
            }
        };
        u16::try_from(at)
            .ok()
            .filter(|&at| usize::from(at) < 0x10000 / TURN_ENTRY)
            .ok_or_else(|| format!("{at} pictures that take turns"))
    }

    /// `picture_turns`, an entry for each, and the blobs: see
    /// `runtime/picture_turns.s`, which is assembled only with some.
    ///
    /// ```text
    ///   long  its tiles, raw
    ///   word  their bytes
    ///   word  the VRAM word they go to
    ///   a byte of nothing
    /// ```
    fn section(&self, out: &mut Inc) {
        if self.entries.is_empty() {
            return;
        }
        out.constant("PICTURE_TURNS", self.entries.len());
        out.declare("picture_turns", TURN_ENTRY * self.entries.len());
        for (vram, blob) in &self.entries {
            out.far(&format!("picture_turn_{blob}"));
            out.push_str(&format!(
                "    .word {}, {vram}\n    .res 1\n",
                self.blobs[*blob].len()
            ));
        }
        out.push('\n');
        for (k, blob) in self.blobs.iter().enumerate() {
            out.block(format!("picture_turn_{k}"), blob);
        }
    }
}

/// The bytes of an entry of `picture_turns`: `PICT_ENTRY` in the runtime.
const TURN_ENTRY: usize = 8;

/// A map's lent tiles as the console uploads them, slot by slot: each a
/// pose of `vram_drain`'s queue, its mask with every tile —what the slot
/// held before is all overwritten— and the sixteen tiles of its 4x4 by
/// rows. See [`picture_tables`].
fn lent_poses(lent: &crate::request::Lent) -> std::result::Result<Vec<u8>, String> {
    let mut tiles = vec![0u8; lent.slots * LENT_SLOT_TILES * COMMON_TILE];
    for (number, cell) in &lent.cells {
        if cell.len() != 64 || *number >= lent.slots * LENT_SLOT_TILES {
            return Err(format!(
                "a lent tile {number} of {} slots with {} pixels",
                lent.slots,
                cell.len()
            ));
        }
        tiles[number * COMMON_TILE..(number + 1) * COMMON_TILE]
            .copy_from_slice(&pack_tile(&cell.chunks(8).collect::<Vec<_>>(), 4));
    }
    let mut out = Vec::with_capacity(lent.slots * (2 + LENT_SLOT_TILES * COMMON_TILE));
    for slot in tiles.chunks(LENT_SLOT_TILES * COMMON_TILE) {
        out.extend(0xFFFFu16.to_le_bytes());
        out.extend(slot);
    }
    Ok(out)
}

/// The tiles of a slot of the cache, a 32x32 block's: see [`lent_poses`].
const LENT_SLOT_TILES: usize = 16;

/// Where `picture_tables` keys a band's colours, past any sprite palette's
/// index: a band's are its own.
const BAND_COLORS_KEY: i64 = 1 << 16;

/// A picture's number in RM2k as its entry's byte 14 carries it: see
/// [`picture_tables`].
fn number(image: &crate::request::PictureImage) -> Result<u8> {
    u8::try_from(image.number)
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(|| Bad::new(format!("a small picture numbered {}", image.number)))
}

/// One picture's objects and its palette's colours, added to `data`, and
/// its entry —see [`picture_tables`]—, whose offsets are indices of `data`.
/// `colors_of` says where each palette's colours already are, so the
/// pictures that share a palette point to it once. The palette byte and
/// the entry's last four bytes are each caller's: a map's picture and a
/// common one say different things there.
///
/// **And the same bytes go once for the whole table**: `shared` says where
/// each run of objects and each sixteen colours already are, whichever map
/// wrote them, since the console only reads them through the entry's two
/// offsets. A game that shows the same message frame on every map —Alter
/// Aila's, 2026-12-15— wrote it once per map, and the table passed its 64
/// KB at map 173 of 302.
fn picture_entry(
    data: &mut Vec<u8>,
    shared: &mut HashMap<Vec<u8>, usize>,
    image: &crate::request::PictureImage,
    colors_of: &mut BTreeMap<i64, usize>,
    palette: u8,
    tail: [u8; 6],
    whose: &dyn Fn(String) -> Bad,
) -> Result<[u8; PICTURE_ENTRY]> {
    let mut objects = Vec::with_capacity(4 * image.objects.len());
    for &[dx, dy, tile] in &image.objects {
        let byte = |v: i64| u8::try_from(v).map_err(|_| whose(format!("an object at {v}")));
        objects.push(byte(dx)?);
        objects.push(byte(dy)?);
        objects.extend(
            u16::try_from(tile)
                .map_err(|_| whose(format!("an object's tile {tile}")))?
                .to_le_bytes(),
        );
    }
    let objects_at = put_once(data, shared, objects);
    let colors_at = match colors_of.get(&image.palette_index) {
        Some(&at) => at,
        None => {
            let at = put_once(data, shared, palette16(&image.palette));
            colors_of.insert(image.palette_index, at);
            at
        }
    };
    let half = |v: i64| -> Result<[u8; 2]> {
        Ok(i16::try_from(v)
            .map_err(|_| whose(format!("a picture's {v}")))?
            .to_le_bytes())
    };
    // The two offsets are unsigned, as the console reads them —an index of
    // `picture_data`—: the table reaches 64 KB, and Desert Nightmare's went
    // past 32 KB on 2026-11-21, when the pictures of RM2k's whole screen
    // that draw little became small ones.
    let offset = |v: usize| -> Result<[u8; 2]> {
        Ok(u16::try_from(v)
            .map_err(|_| whose("the pictures' table passes 64 KB".into()))?
            .to_le_bytes())
    };
    let mut entry = [0u8; PICTURE_ENTRY];
    entry[0..2].copy_from_slice(&half(image.half[0])?);
    entry[2..4].copy_from_slice(&half(image.half[1])?);
    entry[4] = u8::try_from(image.objects.len()).map_err(|_| whose("too many objects".into()))?;
    entry[5] = palette;
    entry[6..8].copy_from_slice(&offset(objects_at)?);
    entry[8..10].copy_from_slice(&offset(colors_at)?);
    entry[10..16].copy_from_slice(&tail);
    Ok(entry)
}

/// Where `bytes` are in `data`: where an earlier call put the same ones, or
/// at its end, now. See [`picture_entry`].
fn put_once(data: &mut Vec<u8>, shared: &mut HashMap<Vec<u8>, usize>, bytes: Vec<u8>) -> usize {
    if let Some(&at) = shared.get(&bytes) {
        return at;
    }
    let at = data.len();
    data.extend(&bytes);
    shared.insert(bytes, at);
    at
}

/// The common events' small pictures' entries, after the maps' in
/// `picture_data`: as a map's —see [`picture_tables`]—, with the base tile
/// at 0 and the palette counted from the set's first, since both are each
/// map's —see [`picture_common_section`]—, the set's index at byte 12 and $80, a
/// common one, at byte 13, and its number at byte 14, as a map's. The base
/// tile is not 0 in a set whose pictures go up one at a time: it is where
/// each one's tiles start in the set's.
/// Answers where the first is, which the console finds as `PICTURE_COMMON`;
/// 0 without any.
pub fn common_entries(sets: &[&CommonSet], data: &mut Vec<u8>) -> Result<usize> {
    let count: usize = sets.iter().map(|s| s.images.len()).sum();
    if count == 0 {
        return Ok(0);
    }
    if count > 0x7F {
        return Err(Bad::new(format!(
            "{count} common pictures, and an image's seven bits name 127"
        )));
    }
    let entries = data.len();
    data.resize(entries + count * PICTURE_ENTRY, 0);
    let mut at = entries;
    let mut shared = HashMap::new();
    for (k, set) in sets.iter().enumerate() {
        let whose = |what: String| Bad::new(format!("{}: {what}", set.name));
        let mut colors_of = BTreeMap::new();
        for (n, image) in set.images.iter().enumerate() {
            let mut from = [0, 0];
            if set.one_at_a_time {
                // Each has the palette to itself while it is up.
                colors_of.clear();
                from = u16::try_from(n * set.tiles)
                    .map_err(|_| whose(format!("tile {}", n * set.tiles)))?
                    .to_le_bytes();
            }
            let palette = u8::try_from(image.palette_index)
                .ok()
                .filter(|&p| (p as usize) < set.palettes.max(1))
                .ok_or_else(|| whose(format!("palette {}", image.palette_index)))?;
            let entry = picture_entry(
                data,
                &mut shared,
                image,
                &mut colors_of,
                palette,
                [from[0], from[1], k as u8, 0x80, number(image)?, 0],
                &whose,
            )?;
            data[at..at + PICTURE_ENTRY].copy_from_slice(&entry);
            at += PICTURE_ENTRY;
        }
    }
    if data.len() > 0x10000 {
        return Err(Bad::new(
            "the pictures' table with the common ones passes 64 KB",
        ));
    }
    Ok(entries)
}

/// What `set` needs of a map: see [`crate::record::CommonRoom::takes`].
fn size_of(set: &CommonSet) -> crate::record::SetSize {
    let mut objects = set.images.iter().flat_map(|i| &i.objects);
    crate::record::SetSize {
        tiles: set.tiles,
        palettes: set.palettes,
        blocks: objects.any(|[_, _, tile]| tile & PICTURE_SMALL == 0),
        hud: set.hud,
    }
}

/// In a picture's object's tile word, the bit of an 8x8 one: `SMALL_BIT` in
/// rm2k-snes-convert's pictures.rs.
const PICTURE_SMALL: i64 = 0x8000;

/// The way each set of the common pictures is drawn, out of its own and those
/// with `fewer` palettes: **the one that goes up on the most maps**, and of
/// those the one with the most palettes, whose pictures are the nearest to
/// their own. The cartridge carries a set once, so it is one way for all of
/// them, and a map where a set does not fit shows none of it.
fn common_ways<'a>(
    sets: &'a [CommonSet],
    rooms: &[crate::record::CommonRoom],
) -> Vec<&'a CommonSet> {
    let maps = |set: &CommonSet| {
        let size = size_of(set);
        rooms.iter().filter(|r| r.takes(&size)).count()
    };
    sets.iter()
        .map(|set| {
            std::iter::once(set)
                .chain(&set.fewer)
                .fold(
                    set,
                    |best, way| {
                        if maps(way) > maps(best) {
                            way
                        } else {
                            best
                        }
                    },
                )
        })
        .collect()
}

/// How many sets of common pictures a map's mask names: see
/// [`picture_common_section`].
pub const COMMON_SETS: usize = 8;
/// The bytes of an entry of `picture_sets` and of `picture_common_maps`.
const COMMON_SET_ENTRY: usize = 8;
const COMMON_MAP_ENTRY: usize = 8;
/// A 4-bit tile.
const COMMON_TILE: usize = 32;

/// The common events' small pictures, as the console uploads them: see
/// `runtime/picture_common.s`.
///
/// ```text
///   picture_sets, an entry per set:
///     long  its tiles, raw, from its first
///     word  their bytes, or one picture's if they go up one at a time
///     byte  how many sprite palettes it takes
///     byte  which of a map's two words says where it goes: 0 or 2
///     a byte of nothing
///   picture_common_maps, an entry per map, in the order of `map_table`:
///     word  the tile of the bank the sets with 32x32 objects go at
///     word  and the ones of 8x8 objects alone, which need no row of blocks
///     byte  the first sprite palette they take, counted from the top
///     byte  which sets fit there, a bit each from bit 0
///     two bytes of nothing
/// ```
///
/// A set fits on a map if its tiles fit past what the map's bank, the
/// message arrow and the gold window take, and its palettes under what its
/// pictures and the arrow take and over its characters': see
/// [`crate::record::common_room`]. Only one set is in VRAM at a time, so
/// each is judged alone. The sprites' tiles are at VRAM word 0 in every
/// layout, so a tile says its word too. The log says on how many maps each one fits.
fn picture_common_section(
    out: &mut Inc,
    r: &Emit,
    sets: &[&CommonSet],
    rooms: &[crate::record::CommonRoom],
    notes: &mut Vec<String>,
) -> Result<()> {
    out.constant("PICTURE_SETS", sets.len());
    if sets.is_empty() {
        out.block("picture_sets", &[0]);
        out.block("picture_common_maps", &[0]);
        return Ok(());
    }
    if sets.len() > COMMON_SETS {
        return Err(Bad::new(format!(
            "{} sets of common pictures, and a map's mask names {COMMON_SETS}",
            sets.len()
        )));
    }
    out.declare("picture_sets", COMMON_SET_ENTRY * sets.len());
    for (k, set) in sets.iter().enumerate() {
        out.far(&format!("picture_set_tiles_{k}"));
        out.push_str(&format!(
            "    .word {}\n    .byte {}\n    .byte {}\n    .res 1\n",
            set.tiles * COMMON_TILE,
            set.palettes,
            if size_of(set).blocks { 0 } else { 2 }
        ));
    }
    out.push('\n');
    let mut maps = Vec::with_capacity(COMMON_MAP_ENTRY * r.maps.len());
    let mut fits = vec![0usize; sets.len()];
    for (map, room) in r.maps.iter().zip(rooms) {
        let layout = crate::record::layout_of(map)?;
        let mut mask = 0u8;
        for (k, set) in sets.iter().enumerate() {
            if room.takes(&size_of(set)) {
                mask |= 1 << k;
                fits[k] += 1;
            }
        }
        if layout.sprites.base != 0 {
            return Err(Bad::new(format!(
                "map {}: its layout's sprites are at {:#06x}, and the common pictures' at 0",
                map.id, layout.sprites.base
            )));
        }
        maps.extend((room.base(true) as u16).to_le_bytes());
        maps.extend((room.base(false) as u16).to_le_bytes());
        maps.push(room.palette as u8);
        maps.push(mask);
        maps.extend([0, 0]);
    }
    out.block("picture_common_maps", &maps);
    for (k, set) in sets.iter().enumerate() {
        // One that fits no map is never uploaded: its tiles stay out.
        if fits[k] == 0 {
            out.block(format!("picture_set_tiles_{k}"), &[0]);
            notes.push(format!(
                "  {}: WARNING, their small pictures fit on none of the {} maps, and aren't shown",
                set.name,
                r.maps.len()
            ));
            continue;
        }
        let count = match set.one_at_a_time {
            true => set.tiles * set.images.len(),
            false => set.tiles,
        };
        let mut tiles = vec![0u8; count * COMMON_TILE];
        for (number, cell) in &set.cells {
            if cell.len() != 64 || *number >= count {
                return Err(Bad::new(format!(
                    "{}: tile {number} of {count} with {} pixels",
                    set.name,
                    cell.len()
                )));
            }
            tiles[number * COMMON_TILE..(number + 1) * COMMON_TILE]
                .copy_from_slice(&pack_tile(&cell.chunks(8).collect::<Vec<_>>(), 4));
        }
        out.block(format!("picture_set_tiles_{k}"), &tiles);
        notes.push(format!(
            "  {}: their small pictures fit on {} of the {} maps",
            set.name,
            fits[k],
            r.maps.len()
        ));
    }
    Ok(())
}

fn picture_section(out: &mut Inc, r: &Emit, notes: &mut Vec<String>) -> Result<()> {
    out.push_str(
        "\n; --- the ShowPicture pictures: see `picture_tables` in rm2k-snes-mapdata ---\n",
    );
    out.constant("PICTURE_ENTRY", PICTURE_ENTRY);
    let (maps, mut data, lent, turns) = picture_tables(&r.maps)?;
    let rooms = (r.maps.iter())
        .map(crate::record::common_room)
        .collect::<Result<Vec<_>>>()?;
    let sets = common_ways(&r.common_pictures, &rooms);
    let common = common_entries(&sets, &mut data)?;
    out.constant("PICTURE_COMMON", common);
    out.block("picture_maps", &maps);
    out.block("picture_data", &data);
    // The bands' tiles that borrow the cache's slots, each map's apart: see
    // `picture_tables`.
    if lent.is_empty() {
        out.block("picture_lent", &[0]);
    } else {
        out.declare("picture_lent", 3 * lent.len());
        for k in 0..lent.len() {
            out.far(&format!("picture_lent_{k}"));
        }
        out.push('\n');
        for (k, blob) in lent.iter().enumerate() {
            out.block(format!("picture_lent_{k}"), blob);
        }
    }
    turns.section(out);
    picture_common_section(out, r, &sets, &rooms, notes)?;
    // The screen flash's products, `d * level // 31`, so the console does not
    // multiply and divide for each of its 96 entries every odd frame.
    let products: Vec<u8> = (0..32u32)
        .flat_map(|n| (0..32u32).map(move |d| (d * n / 31) as u8))
        .collect();
    out.block("prod31_table", &products);
    Ok(())
}

/// The big pictures' tilemap is 32x32 cells to a screen, two screens: side
/// by side when the picture is as tall as the screen —the second one holds
/// the mirrored edges a wave scrolls into view—, one under the other when
/// it is taller. `BG1SC`'s size bits for each.
const BIG_SCREEN: usize = 32;
const BIG_WIDE: u8 = 1;
const BIG_TALL: u8 = 2;
/// And in the same byte, bit 7: the layer keeps the map's small pictures
/// over it, its tiles past the sprite bank. `BIG_KEEPS` in
/// `runtime/big_picture.s`.
const BIG_KEEPS: u8 = 0x80;
/// And bit 5: with BIG_KEEPS, the small pictures under its number are drawn
/// over it too. `BIG_LOWER_SEEN` in `runtime/big_picture.s`.
const BIG_LOWER_SEEN: u8 = 0x20;
/// And bit 6, with BIG_KEEPS: its tiles go from word $1000 and not $2000,
/// past the first 256 object tiles, which the map's pictures are moved
/// down to. `BIG_LOW` in `runtime/big_picture.s`.
const BIG_LOW: u8 = 0x40;
/// And bit 4: the console feeds it row by row as it scrolls. `BIG_FED` in
/// `runtime/big_picture.s`.
const BIG_FED: u8 = 0x10;
/// The rows of cells a fed layer goes round in, and the tiles each owns.
const BIG_FED_ROWS: usize = 32;
const BIG_FED_ROW_TILES: usize = 32;
/// The most tiles a layer that keeps the sprites takes from word $2000, and
/// from $1000, up to its tilemap.
const BIG_KEEP_TILES: usize = 512;
const BIG_LOW_TILES: usize = 768;
/// How many columns of the edge the second screen mirrors on each side: the
/// strongest wave of the editor, 10, moves a line 32 of RM2k's pixels,
/// which is 25.6 of the console's.
const BIG_MIRRORED: usize = 4;
/// The palettes a big picture takes, always uploaded whole: the seven above
/// the window's: the same number as `BIG_PALETTES` in `runtime/big_picture.s`.
const BIG_PALETTES: usize = 7;
/// The bytes of an entry of `big_table`.
const BIG_ENTRY: usize = 32;
/// The bytes of an entry of `big_pieces`: see [`big_pieces_section`].
const BIG_PIECE_ENTRY: usize = 16;
/// RM2k's screen and the console's, down: a picture's corner goes from one
/// to the other as `Screens::place` in rm2k-snes-images takes it.
const BIG_RM_HEIGHT: i64 = 240;
const BIG_CONSOLE_HEIGHT: i64 = 224;
/// And across, for `big_slide`.
const BIG_RM_WIDTH: i64 = 320;
const BIG_CONSOLE_WIDTH: i64 = 256;

/// A big picture's tilemap as VRAM holds it, and its `BG1SC` size bits.
///
/// As tall as the screen, the left screen is the picture and the right one
/// is what a wave brings into view past its sides: a line the wave moves
/// right shows the columns left of 0 —the right screen's last ones— and one
/// it moves left the ones right of 31. In RM2k that is the picture's own
/// pixels if it is `wider` than the screen —`GTest4`—, and nothing
/// otherwise —`ShipFlash`—. The console has no room for the first: it
/// carries the picture's edges mirrored, so the edge goes on the way it was
/// going instead of jumping to the other side, and with no tile of its own,
/// since a tile flipped is the same tile.
pub fn big_tilemap(rows: usize, cells: &[u16], wider: bool) -> Result<(Vec<u16>, u8)> {
    let flip = |e: u16| if e == 0 { 0 } else { e ^ 0x4000 };
    let at = |r: usize, c: usize| cells[r * BIG_SCREEN + c];
    if cells.len() != rows * BIG_SCREEN {
        return Err(Bad::new(format!(
            "a big picture's tilemap has {} cells for {rows} rows of {BIG_SCREEN}",
            cells.len()
        )));
    }
    if rows > 2 * BIG_SCREEN {
        return Err(Bad::new(format!(
            "a big picture of {rows} rows: the tilemap holds 64"
        )));
    }
    let mut map = vec![0u16; 2 * BIG_SCREEN * BIG_SCREEN];
    if rows > BIG_SCREEN {
        map[..cells.len()].copy_from_slice(cells);
        return Ok((map, BIG_TALL));
    }
    let side = BIG_SCREEN * BIG_SCREEN;
    for r in 0..rows {
        for c in 0..BIG_SCREEN {
            map[r * BIG_SCREEN + c] = at(r, c);
        }
        if !wider {
            continue;
        }
        for j in 0..BIG_MIRRORED {
            map[side + r * BIG_SCREEN + j] = flip(at(r, BIG_SCREEN - 1 - j));
            map[side + r * BIG_SCREEN + BIG_SCREEN - 1 - j] = flip(at(r, j));
        }
    }
    Ok((map, BIG_WIDE))
}

/// `big_table`, an entry of `BIG_ENTRY` bytes per big picture, and their
/// streams:
///
/// ```text
///   long  its tiles, raw
///   long  its tilemap, an LZ2 stream of 4 KB
///   long  its colours, BIG_PALETTES × 16 words, raw
///   word  the tiles' bytes
///   byte  BG1SC's size bits, BIG_KEEPS, BIG_LOW, BIG_LOWER_SEEN and
///         BIG_FED —of one fed row by row, whose tiles, tilemap and
///         texture's tiles are others: see [`big_fed_section`]—
///   word  BG1VOFS with the screen's top at the canvas's: the rows above
///         it, minus the line the PPU skips
///   word  half its height, in RM2k's pixels
///   word  its top on the console's screen, where it was drawn
///   long  its mode 7 texture's tiles, raw: 64 bytes each, the first blank
///   long  the rows of its map, raw: 128 bytes each, as many as the layer's
///   word  the texture's bytes, 0 if it has none
///   word  its map rows' bytes
///   word  the texture's point the zoom shrinks it towards: x
///   word  and y, the layer's row: the screen's, plus the rows above it
/// ```
///
/// One that is a hole in the black —`hole` in its request— has nothing but
/// where its lines are, [`hole_table`]'s, in the texture's place, and
/// [`BIG_HOLE`] for the texture's bytes: the runtime's screen_hole.s.
///
/// One that is black over the whole screen —`dims`— has nothing at all but
/// [`BIG_DIM`] there: the runtime's screen_dim.s.
///
/// The last six are a picture's that a `MovePicture` zooms —see
/// `big_picture.s`—, and zero for any other, as all were until then. The
/// texture goes raw for the same reason as the tiles: its map is mostly
/// zeros, but it goes up a piece per vblank, straight from the cartridge.
///
/// The last two are what `OP_BIG_MOVE` needs to scroll it: the corner it
/// goes to is computed by the console from the centre and the half height,
/// against where it was drawn.
///
/// **The tiles go raw**, and are sent to VRAM by DMA straight from the
/// cartridge. Decompressing them was most of the black frames a picture
/// costs —30 KB of LZ2, and the bytecode a page carries from another map,
/// which lives in the same buffer and had to be decompressed again after—,
/// and the montage of map 217 changes picture every six frames. They are
/// photos, which LZ2 hardly shrinks. The tilemap does go compressed: it is
/// mostly empty, and its 4 KB fit in the buffer below the carried bytecode.
///
/// See `big_picture.s` in the runtime.
fn big_pictures_section(out: &mut Inc, r: &Emit) -> Result<()> {
    out.push_str("\n; --- the big pictures: see `big_pictures_section` in rm2k-snes-mapdata ---\n");
    let room = BIG_ENTRY * r.big_pictures.len();
    if room > 0x10000 {
        return Err(Bad::new(format!(
            "{} big pictures: their table takes {room} bytes, and it is read with a word",
            r.big_pictures.len()
        )));
    }
    out.constant("BIG_PICTURES", r.big_pictures.len());
    out.constant("BIG_ENTRY", BIG_ENTRY);
    if r.big_pictures.is_empty() {
        out.block("big_table", &[0]);
        out.block("big_slide", &[0]);
        return Ok(());
    }
    if r.big_pictures.iter().any(|b| b.hole.is_some()) {
        out.line("; Some is a hole in the black. See screen_hole.s.");
        out.constant("SCREEN_HOLES", 1);
        out.constant("BIG_HOLE", BIG_HOLE);
    }
    if r.big_pictures.iter().any(|b| b.dims) {
        out.line("; Some is black over the whole screen. See screen_dim.s.");
        out.constant("SCREEN_DIMS", 1);
        out.constant("BIG_DIM", BIG_DIM);
    }
    let mut raw: Vec<Vec<u8>> = Vec::new();
    let mut sizes = Vec::new();
    for big in &r.big_pictures {
        if !big.fed.is_empty() {
            // Its tilemap goes with its rows: `big_fed_section`.
            raw.push(vec![0; 2]);
            sizes.push(BIG_FED);
            continue;
        }
        let (map, size) = big_tilemap(big.rows, &big.tilemap, big.wider)?;
        raw.push(map.iter().flat_map(|w| w.to_le_bytes()).collect());
        let tiles = big.pieces.map_or(big.tiles.len() / 32, |p| p.tiles);
        if big.keeps_objects && (tiles > BIG_LOW_TILES || big.mode7.is_some()) {
            return Err(Bad::new(format!(
                "a big picture of {tiles} tiles{} keeps the sprites: it takes at most \
                 {BIG_LOW_TILES}, and no texture",
                if big.mode7.is_some() {
                    " with a texture"
                } else {
                    ""
                }
            )));
        }
        let low = big.keeps_objects && tiles > BIG_KEEP_TILES;
        sizes.push(
            size | if big.keeps_objects { BIG_KEEPS } else { 0 }
                | if low { BIG_LOW } else { 0 }
                | if big.keeps_objects && big.over_panorama {
                    BIG_LOWER_SEEN
                } else {
                    0
                },
        );
    }
    let refs: Vec<&[u8]> = raw.iter().map(Vec::as_slice).collect();
    let streams = crate::compress::compress_many(&refs)?;
    let shared = big_shared(&r.big_pictures);
    out.declare("big_table", BIG_ENTRY * r.big_pictures.len());
    for (k, big) in r.big_pictures.iter().enumerate() {
        if big.dims {
            out.push_str(&format!("    .res 24\n    .word {BIG_DIM}\n    .res 6\n"));
            continue;
        }
        if big.hole.is_some() {
            out.push_str("    .res 18\n");
            out.far(&format!("big_hole_{k}"));
            out.push_str(&format!("    .res 3\n    .word {BIG_HOLE}\n    .res 6\n"));
            continue;
        }
        let vofs = (-big.top - 1) as i16 as u16;
        let corner = ((big.center[1] - big.half[1]) * BIG_CONSOLE_HEIGHT).div_euclid(BIG_RM_HEIGHT);
        let j = shared[k];
        let fed = !big.fed.is_empty();
        if fed {
            // What `big_load` uploads as its tiles is one blank one, and
            // its rows are where its tilemap would be.
            out.far("big_fed_blank");
            out.far(&format!("big_fed_rows_{j}"));
            out.far(&format!("big_colors_{j}"));
        } else {
            for piece in ["big_tiles", "big_map", "big_colors"] {
                out.far(&format!("{piece}_{j}"));
            }
        }
        out.push_str(&format!(
            "    .word {}\n    .byte {}\n    .word {vofs}\n\
             \x20   .word {}\n    .word {}\n",
            if fed { 32 } else { big.tiles.len() },
            sizes[k],
            big.half[1] as i16 as u16,
            corner as i16 as u16
        ));
        match &big.mode7 {
            None if fed => out.push_str(&format!("    .word {}\n    .res 12\n", big.rows)),
            None => out.push_str("    .res 14\n"),
            Some(t) => {
                let rows = big.rows * BIG_M7_ROW;
                out.far(&format!("big_m7_tiles_{k}"));
                out.far(&format!("big_m7_rows_{k}"));
                out.push_str(&format!(
                    "    .word {}\n    .word {rows}\n    .word {}\n    .word {}\n",
                    t.tiles.len(),
                    t.center[0] as i16 as u16,
                    (t.center[1] - big.top) as i16 as u16,
                ));
            }
        }
    }
    out.push('\n');
    big_slide_section(out, &r.big_pictures);
    if r.big_pictures.iter().any(|b| !b.fed.is_empty()) {
        out.line("; Some is fed row by row. See \"The layer fed row by row\" in big_picture.s.");
        out.constant("BIG_FED_LAYERS", 1);
        out.block("big_fed_blank", &[0; 32]);
    }
    for (k, big) in r.big_pictures.iter().enumerate() {
        if big.dims {
            continue;
        }
        if let Some(lines) = &big.hole {
            out.block(format!("big_hole_{k}"), &hole_table(lines));
            continue;
        }
        if big.palettes.len() > BIG_PALETTES {
            return Err(Bad::new(format!(
                "big picture {k} has {} palettes and the layer takes {BIG_PALETTES}",
                big.palettes.len()
            )));
        }
        let mut colors = Vec::with_capacity(BIG_PALETTES * 32);
        for p in 0..BIG_PALETTES {
            for i in 0..16 {
                let c = big
                    .palettes
                    .get(p)
                    .and_then(|p| p.get(i))
                    .copied()
                    .unwrap_or([0, 0, 0]);
                colors.extend(cgram_word(c).to_le_bytes());
            }
        }
        // The tiles go whole through `big_dma_vram`, and the tilemap is an
        // LZ2 stream: both may travel in the `.msu`, and a picture is shown
        // with the screen off. See `msu_block`.
        let msu = r.rom.msu != MsuData::Optional;
        if shared[k] == k && !big.fed.is_empty() {
            big_fed_section(out, k, big)?;
            out.block(format!("big_colors_{k}"), &colors);
        } else if shared[k] == k {
            out.msu_block(format!("big_tiles_{k}"), &big.tiles, msu);
            out.msu_block(format!("big_map_{k}"), &streams[k], msu);
            out.block(format!("big_colors_{k}"), &colors);
        }
        if let Some(t) = &big.mode7 {
            let (tiles, rows) = big_mode7(big.rows, t)?;
            out.block(format!("big_m7_tiles_{k}"), &tiles);
            out.block(format!("big_m7_rows_{k}"), &rows);
        }
    }
    Ok(())
}

/// The rows of big picture `k`, which the console feeds as it scrolls: see
/// "The layer fed row by row" in the runtime's `big_picture.s`.
/// `big_fed_rows_k` is a far pointer per row of its canvas, to that row:
///
/// ```text
///   byte  how many tiles it brings, 1 to 32
///   32 words  its tilemap entries
///   its tiles, raw, 32 bytes each
/// ```
///
/// **Nothing, a null pointer, for a row that draws nothing**: the console
/// blanks it by itself, as it does the rows above and below the canvas.
/// The tiles go to the 32 the row owns —`row % 32 * 32` on—, which the
/// entries already name, so a row is two uploads from the cartridge
/// wherever it comes from. They are never in the `.msu`: a row goes up in a
/// vblank, where a seek cannot wait.
///
/// In the entry of `big_table`, the tiles are `big_fed_blank`, one blank
/// tile, which `big_load` uploads before the rows go up; the tilemap's
/// place is this table's; and where a texture's tiles would be, the word of
/// how many rows it has.
fn big_fed_section(out: &mut Inc, k: usize, big: &crate::request::BigLayer) -> Result<()> {
    let rows = big_fed_rows(big).map_err(|e| Bad::new(format!("big picture {k}: {e}")))?;
    out.declare(format!("big_fed_rows_{k}"), 3 * rows.len());
    for (row, record) in rows.iter().enumerate() {
        match record {
            Some(_) => out.far(&format!("big_fed_{k}_{row}")),
            None => out.push_str("    .res 3\n"),
        }
    }
    for (row, record) in rows.iter().enumerate() {
        if let Some(record) = record {
            out.block(format!("big_fed_{k}_{row}"), record);
        }
    }
    Ok(())
}

/// A fed layer's rows as the cartridge carries them, `None` for one that
/// draws nothing: see [`big_fed_section`].
pub fn big_fed_rows(big: &crate::request::BigLayer) -> Result<Vec<Option<Vec<u8>>>> {
    let whole = big.fed.len() == big.rows
        && big.tilemap.len() == big.rows * BIG_SCREEN
        && big.tiles.len() == 32 * big.fed.iter().sum::<usize>()
        && big
            .fed
            .iter()
            .all(|&n| (1..=BIG_FED_ROW_TILES).contains(&n))
        && big.rows <= usize::from(u16::MAX) / 3;
    if !whole || big.mode7.is_some() || big.keeps_objects || big.pieces.is_some() {
        return Err(Bad::new(format!(
            "fed row by row, it is not {} rows of {BIG_SCREEN} cells with 1 to \
             {BIG_FED_ROW_TILES} tiles each, alone in its layer",
            big.rows
        )));
    }
    let mut rows = Vec::new();
    let mut tiles = big.tiles.chunks(32);
    for (row, &n) in big.fed.iter().enumerate() {
        let entries = &big.tilemap[row * BIG_SCREEN..][..BIG_SCREEN];
        let own: Vec<&[u8]> = tiles.by_ref().take(n).collect();
        let first = row % BIG_FED_ROWS * BIG_FED_ROW_TILES;
        if entries
            .iter()
            .any(|&e| !(first..first + n).contains(&usize::from(e & 0x3FF)))
        {
            return Err(Bad::new(format!(
                "its row {row} names a tile that is not one of its {n}"
            )));
        }
        if own.iter().all(|t| t.iter().all(|&b| b == 0)) {
            rows.push(None);
            continue;
        }
        let mut record = vec![n as u8];
        record.extend(entries.iter().flat_map(|e| e.to_le_bytes()));
        record.extend(own.concat());
        rows.push(Some(record));
    }
    Ok(rows)
}

/// `big_pieces`, an entry of `BIG_PIECE_ENTRY` bytes per piece over a big
/// picture, and what they point at; and `big_own_colors`, a word per big
/// picture, the bytes of colours that are its own, which the console tones
/// and leaves the pieces' alone:
///
/// ```text
///   long  its tiles, raw
///   long  its colours, 16 words, and its cells, a tilemap entry each, row
///         by row: together
///   word  the tiles' bytes
///   word  the words from the layer's first tile to where they go
///   word  the words from the tilemap's start to its first cell
///   byte  the cells in a row, in bytes
///   byte  its rows of cells
///   word  the big picture it goes over, in eleven bits, and in the high
///         byte's top three the bytes from the layer's first colour to its own
/// ```
///
/// Only in a cartridge that has them: the runtime assembles what puts them
/// up under `.ifdef BIG_PIECE_COUNT`.
fn big_pieces_section(out: &mut Inc, r: &Emit) -> Result<()> {
    if r.big_pieces.is_empty() {
        return Ok(());
    }
    out.constant("BIG_PIECE_COUNT", r.big_pieces.len());
    out.constant("BIG_PIECE_ENTRY", BIG_PIECE_ENTRY);
    let room = BIG_PIECE_ENTRY * r.big_pieces.len();
    if room > 0x10000 {
        return Err(Bad::new(format!(
            "{} pieces over big pictures: their table takes {room} bytes, and it is read with a \
             word",
            r.big_pieces.len()
        )));
    }
    out.declare("big_pieces", room);
    for (k, p) in r.big_pieces.iter().enumerate() {
        let tiles = p.tiles.len() / 32;
        let whole = p.cells.len() == p.columns * p.rows
            && p.colors.len() == 16
            && (1..=BIG_PALETTES).contains(&p.palette)
            && p.column + p.columns <= BIG_SCREEN
            && p.row + p.rows <= BIG_SCREEN
            && p.backdrop < r.big_pictures.len()
            && r.big_pictures[p.backdrop]
                .pieces
                .is_some_and(|b| p.first_tile + tiles <= b.tiles && p.palette > b.palettes);
        if !whole {
            return Err(Bad::new(format!(
                "piece {k} over big picture {} does not fit the room its backdrop leaves",
                p.backdrop
            )));
        }
        out.far(&format!("big_piece_tiles_{k}"));
        out.far(&format!("big_piece_cells_{k}"));
        out.push_str(&format!(
            "    .word {}, {}, {}\n    .byte {}, {}\n    .word {}\n",
            p.tiles.len(),
            p.first_tile * 16,
            p.row * BIG_SCREEN + p.column,
            p.columns * 2,
            p.rows,
            // `PE_BIG` and, in the three bits its eleven leave, `PE_COLORS`.
            p.backdrop | ((p.palette - 1) * 32) << 8
        ));
    }
    let own: Vec<usize> = r
        .big_pictures
        .iter()
        .map(|b| 32 * b.pieces.map_or(BIG_PALETTES, |p| p.palettes))
        .collect();
    out.declare("big_own_colors", 2 * own.len());
    for bytes in own {
        out.push_str(&format!("    .word {bytes}\n"));
    }
    for (k, p) in r.big_pieces.iter().enumerate() {
        let mut cells: Vec<u8> = Vec::new();
        for &c in &p.colors {
            cells.extend(cgram_word(c).to_le_bytes());
        }
        for &e in &p.cells {
            cells.extend(e.to_le_bytes());
        }
        out.block(format!("big_piece_tiles_{k}"), &p.tiles);
        out.block(format!("big_piece_cells_{k}"), &cells);
    }
    Ok(())
}

/// The texture's bytes in the entry of a big picture that is a hole in the
/// black, which no texture takes: see [`big_pictures_section`].
const BIG_HOLE: u16 = 0xFFFF;
/// And of one that is black over the whole screen.
const BIG_DIM: u16 = 0xFFFE;

/// A hole's lines as the console's HDMA reads them: per stretch of lines
/// alike, how many —an entry's count is seven bits— and window 2's two
/// edges; and a zero.
pub fn hole_table(lines: &[[u8; 2]]) -> Vec<u8> {
    let mut table = Vec::new();
    for alike in lines.chunk_by(|a, b| a == b) {
        for part in alike.chunks(127) {
            table.push(part.len() as u8);
            table.extend(part[0]);
        }
    }
    table.push(0);
    table
}

/// `big_slide`, four bytes per big picture beside `big_table`'s entry: what
/// the console scrolls it sideways by —`big_slide` in `big_picture.s`—.
///
/// ```text
///   word  its left edge on the console's screen, where it was drawn
///   word  half its width, in RM2k's pixels; BIG_STILL if it does not slide
/// ```
///
/// The console computes the corner a centre's x puts it at as RM2k does,
/// with half the width of the picture that is up, and scrolls the layer by
/// how far that is from where it was drawn; at the x it was drawn at, by
/// nothing. **What does not slide** is a layer whose left and right
/// screens are not the picture's and nothing: one taller than the screen,
/// whose tilemap is 32 columns that wrap; one fed row by row, the same;
/// one that goes past the screen's
/// sides, whose right screen carries its edges mirrored for the wave
/// —[`big_tilemap`]—; one with a texture, which mode 7 places with its
/// matrix; and one over a map's panorama, which is part of it —one that
/// only keeps the small pictures slides, and they stay where they are, as
/// in RM2k; until 2026-12-14 the two were the same layers—. In a
/// separate table and not in the entry because the entry's 32 bytes are
/// taken, and doubling them is 32 bytes more per picture for four.
fn big_slide_section(out: &mut Inc, bigs: &[crate::request::BigLayer]) {
    out.declare("big_slide", 4 * bigs.len());
    for big in bigs {
        let (left, half) = big_slide(big);
        out.push_str(&format!("    .word {left}, {half}\n"));
    }
}

/// A big picture's entry of `big_slide`: see [`big_slide_section`].
pub fn big_slide(big: &crate::request::BigLayer) -> (u16, u16) {
    let still = big.rows > BIG_SCREEN
        || big.wider
        || big.mode7.is_some()
        || big.over_panorama
        || !big.fed.is_empty();
    if still {
        return (0, BIG_STILL);
    }
    let left = ((big.center[0] - big.half[0]) * BIG_CONSOLE_WIDTH).div_euclid(BIG_RM_WIDTH);
    (left as i16 as u16, big.half[0] as u16)
}

/// `big_slide`'s half width for a layer that does not slide: bit 15, which
/// no half width reaches. `BIG_STILL` in the runtime's `big_picture.s`.
pub const BIG_STILL: u16 = 0x8000;

/// For each big picture, the one whose tiles, tilemap and colours its entry
/// points at: the first with the same three, itself if none before has
/// them. The same picture zoomed on one map and still on others is two
/// layers, one with a mode 7 texture and one without —see `number_big` in
/// rm2k-snes-convert—, and the cartridge carries what they share once.
pub fn big_shared(bigs: &[crate::request::BigLayer]) -> Vec<usize> {
    let same = |a: &crate::request::BigLayer, b: &crate::request::BigLayer| {
        a.tiles == b.tiles
            && a.tilemap == b.tilemap
            && a.rows == b.rows
            && a.wider == b.wider
            && a.palettes == b.palettes
            && a.fed == b.fed
            && a.hole.is_none()
            && b.hole.is_none()
            && !a.dims
            && !b.dims
    };
    (0..bigs.len())
        .map(|k| (0..k).find(|&j| same(&bigs[j], &bigs[k])).unwrap_or(k))
        .collect()
}

/// A row of mode 7's map: 128 tiles, of which a layer takes the first 32.
const BIG_M7_ROW: usize = 128;
/// The most tiles mode 7's map names, each a byte a pixel.
const BIG_M7_TILES: usize = 256;
const BIG_M7_TILE: usize = 64;

/// A big picture's mode 7 texture as the cartridge carries it: its tiles,
/// and its map's rows as VRAM's low bytes take them, padded to 128.
pub fn big_mode7(rows: usize, t: &crate::request::Mode7Texture) -> Result<(Vec<u8>, Vec<u8>)> {
    if !t.tiles.len().is_multiple_of(BIG_M7_TILE) || t.tiles.len() > BIG_M7_TILES * BIG_M7_TILE {
        return Err(Bad::new(format!(
            "a mode 7 texture of {} bytes: it holds {BIG_M7_TILES} tiles of {BIG_M7_TILE}",
            t.tiles.len()
        )));
    }
    if t.map.len() != rows * BIG_SCREEN {
        return Err(Bad::new(format!(
            "a mode 7 texture's map has {} cells for {rows} rows of {BIG_SCREEN}",
            t.map.len()
        )));
    }
    let mut map = vec![0u8; rows * BIG_M7_ROW];
    for r in 0..rows {
        map[r * BIG_M7_ROW..r * BIG_M7_ROW + BIG_SCREEN]
            .copy_from_slice(&t.map[r * BIG_SCREEN..(r + 1) * BIG_SCREEN]);
    }
    Ok((t.tiles.clone(), map))
}

/// A battle animation's row as the cartridge stores it: only the tiles
/// that are not all zero, each with its number in front, and `$FF`. And the
/// last of the `tiles` its objects read, blank or not: `anim_row_build`
/// takes from it how much of the row goes up.
fn frame_without_gaps(data: &[u8], tiles: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for tile in 0..tiles {
        let one = &data[tile * 32..(tile + 1) * 32];
        if tile + 1 == tiles || one.iter().any(|&b| b != 0) {
            out.push(tile as u8);
            out.extend_from_slice(one);
        }
    }
    out.push(0xFF);
    out
}

/// The size of each set of common pictures as the cartridge
/// carries it, which is what [`crate::record::animation_rooms`] leaves
/// room for: the way [`common_ways`] chooses.
pub fn common_set_sizes(
    maps: &[crate::request::Map],
    sets: &[CommonSet],
) -> Result<Vec<crate::record::SetSize>> {
    let rooms = (maps.iter())
        .map(crate::record::common_room)
        .collect::<Result<Vec<_>>>()?;
    Ok(common_ways(sets, &rooms)
        .iter()
        .map(|s| size_of(s))
        .collect())
}

/// How many tiles of a battle animation's row its objects read, counted
/// from the first: what goes up. A 32x32 one reads four from each of four
/// rows of the name grid, **the blank ones too**: with only the drawn ones
/// sent, it shows what the row before left in the rest.
fn tiles_read(objects: &[[i64; 4]]) -> usize {
    objects
        .iter()
        .map(|&[_, _, tile, big]| tile as usize + if big != 0 { 3 * 16 + 4 } else { 1 })
        .max()
        .unwrap_or(1)
}

/// A row of a battle animation as it goes up, for one whose rows travel
/// uncompressed: how many bytes, a word, and the first `read` tiles.
fn row_as_it_goes_up(tiles: &[u8], read: usize) -> Vec<u8> {
    let mut out = (read as u16 * 32).to_le_bytes().to_vec();
    out.extend_from_slice(&tiles[..read * 32]);
    out
}

/// The bytes of an object of a battle animation's drawing, two words as
/// `anim_rows_oam` reads them: x from the drawing's corner, nine bits, with
/// its first tile in its row over it, six, and bit 15 for a 32x32 one; and
/// y, nine bits.
fn animation_object(o: &[i64; 4]) -> Result<[u8; 4]> {
    let [x, y, tile, big] = *o;
    if !(0..512).contains(&x) || !(0..512).contains(&y) || !(0..64).contains(&tile) {
        return Err(Bad::new(format!(
            "a battle animation's object at ({x}, {y}), tile {tile}: out of its entry's reach"
        )));
    }
    let first = (x | tile << 9 | i64::from(big != 0) << 15) as u16;
    let [x_low, tile_high] = first.to_le_bytes();
    let [y_low, y_high] = (y as u16).to_le_bytes();
    Ok([x_low, tile_high, y_low, y_high])
}

fn animations_section(out: &mut Inc, r: &Emit, notes: &mut Vec<String>) -> Result<()> {
    use crate::record::ANIMATION_ROWS;
    let a = &r.animations;
    let mut list: Vec<&crate::request::BattleAnimation> = a.list.iter().collect();
    list.sort_by_key(|x| x.number);
    let cap = list.last().map_or(1, |x| x.number + 1);
    out.line("\n; --- the drawing of the battle animations ---");
    out.line(";");
    out.line("; An animation is drawings, cut into objects that go in rows of blocks");
    out.line("; of the name grid, and a frame is a drawing and where it goes: see");
    out.line("; `animation.rs` in rm2k-snes-images. A map has a row of blocks for");
    out.line("; them in its bank and maybe more past it —`anim_battle_split` and");
    out.line("; `anim_battle_room`—, and an animation has a version for each room.");
    out.constant("ANIM_B_TILES", a.tiles);
    out.constant("ANIM_B_BYTES", a.tiles * 32);
    out.line("ANIM_B_STRIDE = 8");
    out.constant("ANIM_B_ROWS", ANIMATION_ROWS);
    out.line("; How high an animation number `anim_battle` reaches: the bytecode");
    out.line("; carries the RM2k number as is and a larger one isn't in the table,");
    out.line("; so the ROM compares it before reading it.");
    out.constant("ANIM_B_MAX", cap);
    out.line("; The center of the screen, which is where the ones with scope");
    out.line("; `Scope_screen` land: `DrawAt(screen_width / 2, screen_height / 2)`.");
    out.constant("ANIM_B_CENTER_X", a.screen[0] / 2);
    out.constant("ANIM_B_CENTER_Y", a.screen[1] / 2);
    out.constant("ANIM_B_NO", hex(2, ANIM_NO_DRAWING));
    out.constant("ANIM_B_SCREEN", hex(2, ANIM_TARGET_SCREEN));
    out.constant("ANIM_B_GLOBAL", hex(2, ANIM_TARGET_GLOBAL));
    if a.versions.len() > 255 {
        return Err(Bad::new(format!(
            "{} versions of battle animations, and a byte names 255",
            a.versions.len()
        )));
    }
    // By number and room: which version, or $FF. A room is its place among
    // the cartridge's —its rows of blocks and its entries of the palette—,
    // and the columns are the next power of two, which the console shifts
    // the number by.
    // One shown `global` has its own columns, past the others'.
    let shown_global = |[room, _]: &[i64; 2]| *room as usize >= a.rooms.len();
    let uses = if list.iter().flat_map(|x| &x.rooms).any(shown_global) {
        2
    } else {
        1
    };
    let columns = (a.rooms.len() * uses).max(1).next_power_of_two();
    out.constant("ANIM_B_GLOBAL_COLUMN", (uses - 1) * a.rooms.len());
    out.line("; `anim_battle` has two to this many columns, one per room.");
    out.constant("ANIM_B_ROOM_SHIFT", columns.trailing_zeros());
    out.line("; And each room, for who reads the cartridge from outside: its rows of");
    out.line("; blocks, and in the high byte its entries of the palette.");
    out.constant("ANIM_B_ROOMS", a.rooms.len());
    for (k, room) in a.rooms.iter().enumerate() {
        out.constant(&format!("ANIM_B_ROOM_{k}"), room[0] | room[1] << 8);
    }
    let mut numbered = vec![0xFFu8; cap as usize * columns];
    for x in &list {
        for [room, version] in &x.rooms {
            let place = *room as usize % a.rooms.len().max(1);
            let rows = a.rooms.get(place).map_or(0, |r| r[0]);
            if !(1..=ANIMATION_ROWS as i64).contains(&rows) {
                return Err(Bad::new(format!(
                    "battle animation {}: room {room}, of {rows} rows",
                    x.number
                )));
            }
            numbered[x.number as usize * columns + *room as usize] = *version as u8;
        }
    }
    out.block("anim_battle", &numbered);
    let mut table = Vec::new();
    let mut cgram = Vec::new();
    let mut frames = Vec::new();
    let mut first = 0usize;
    // The drawings are numbered over the cartridge, each version's after
    // the one before.
    let mut drawings: Vec<&crate::request::AnimationDrawing> = Vec::new();
    // And which of them are of a version whose rows travel uncompressed.
    let mut uncompressed: Vec<bool> = Vec::new();
    for v in &a.versions {
        // How far right and down of its corner a drawing of the version
        // goes, in eights: what a `global` one's grid point is skipped by.
        let reach = |axis: usize| {
            v.drawings
                .iter()
                .flat_map(|d| &d.rows)
                .flat_map(|r| &r.objects)
                .map(|o| o[axis] + if o[3] != 0 { 32 } else { 8 })
                .max()
                .map_or(0, |far| (far + 7) / 8)
                .min(255) as u8
        };
        // Its colours are the palette's last entries, as its tiles name
        // them —`Row` in rm2k-snes-images—, and the console writes only
        // those: the ones under them may be someone else's.
        if v.palette.len() >= COLORS_PER_PALETTE {
            return Err(Bad::new(format!(
                "a battle animation of {} colours",
                v.palette.len()
            )));
        }
        table.extend_from_slice(&[
            v.frames.len() as u8,
            reach(0),
            reach(1),
            v.palette.len() as u8,
            (first & 0xFF) as u8,
            (first >> 8) as u8,
            0,
            0,
        ]);
        first += v.frames.len();
        let mut colors = vec![[0u8, 0, 0]; COLORS_PER_PALETTE - v.palette.len()];
        colors.extend_from_slice(&v.palette);
        cgram.extend(cgram_bytes(&colors));
        for f in &v.frames {
            let drawing = match f.drawing {
                None => 0xFFFF,
                Some(d) => drawings.len() + d as usize,
            };
            for word in [drawing as i64, f.at[0], f.at[1]] {
                frames.extend(((word & 0xFFFF) as u16).to_le_bytes());
            }
        }
        drawings.extend(&v.drawings);
        uncompressed.resize(drawings.len(), v.uncompressed);
    }
    if first > 0xFFFF / ANIM_FRAME_ENTRY || drawings.len() >= 0xFFFF / 4 {
        return Err(Bad::new(format!(
            "{first} frames and {} drawings of battle animations do not fit their tables",
            drawings.len()
        )));
    }
    out.block("anim_battle_table", &table);
    out.block("anim_battle_cgram", &cgram);
    out.constant("ANIM_B_FRAME_ENTRY", ANIM_FRAME_ENTRY);
    if frames.is_empty() {
        frames.push(0);
    }
    out.block("anim_battle_frames", &frames);
    // Each row's tiles are an LZ2 stream, which `anim_row_build` decompresses
    // when the row is due: one row a tick; or, in a version whose rows travel
    // uncompressed, what the vblank uploads straight from the cartridge, and
    // the row's count of objects says so in bit 7. The same tiles are carried
    // once.
    let mut streams: Vec<Vec<u8>> = Vec::new();
    let mut stream_of: HashMap<(&[u8], usize), usize> = HashMap::new();
    let mut plain: Vec<Vec<u8>> = Vec::new();
    let mut plain_of: HashMap<(&[u8], usize), usize> = HashMap::new();
    out.constant("ANIM_B_PLAIN", hex(2, ANIM_ROW_PLAIN));
    out.declare("anim_battle_drawings", (4 * drawings.len()).max(1));
    if drawings.is_empty() {
        out.line("    .byte 0");
    }
    for k in 0..drawings.len() {
        out.line(&format!("    .dword anim_drawing_{k}"));
    }
    let (mut most_objects, mut bytes) = (0, 0);
    for (k, d) in drawings.iter().enumerate() {
        if d.rows.is_empty() || d.rows.len() > ANIMATION_ROWS {
            return Err(Bad::new(format!(
                "a battle animation's drawing of {} rows",
                d.rows.len()
            )));
        }
        let size: usize = 1 + d
            .rows
            .iter()
            .map(|r| 4 + 4 * r.objects.len())
            .sum::<usize>();
        bytes += size;
        most_objects = most_objects.max(d.rows.iter().map(|r| r.objects.len()).sum::<usize>());
        out.declare(format!("anim_drawing_{k}"), size);
        out.line(&format!("    .byte {}", d.rows.len()));
        for row in &d.rows {
            if row.tiles.len() != a.tiles as usize * 32
                || row.objects.len() >= ANIM_ROW_PLAIN as usize
            {
                return Err(Bad::new(format!(
                    "a battle animation's row with {} bytes of tiles and {} objects",
                    row.tiles.len(),
                    row.objects.len()
                )));
            }
            let mut entry = vec![row.objects.len() as u8];
            let read = tiles_read(&row.objects);
            if read > a.tiles as usize {
                return Err(Bad::new(format!(
                    "a battle animation's row whose objects read {read} tiles"
                )));
            }
            let key = (row.tiles.as_slice(), read);
            if uncompressed[k] {
                let at = *plain_of.entry(key).or_insert_with(|| {
                    plain.push(row_as_it_goes_up(&row.tiles, read));
                    plain.len() - 1
                });
                out.far(&format!("anim_row_plain_{at}"));
                entry[0] |= ANIM_ROW_PLAIN as u8;
            } else {
                let stream = *stream_of.entry(key).or_insert_with(|| {
                    streams.push(frame_without_gaps(&row.tiles, read));
                    streams.len() - 1
                });
                out.far(&format!("anim_row_tiles_{stream}"));
            }
            for o in &row.objects {
                entry.extend(animation_object(o)?);
            }
            let text: Vec<String> = entry.iter().map(|b| b.to_string()).collect();
            out.line(&format!("    .byte {}", text.join(", ")));
        }
    }
    // Where a row lands: two places, one for the row being built and one for
    // the previous one, whose tiles are erased first. The largest a row can
    // be is every tile of it with its number, and the `$FF`.
    out.constant("ANIM_B_FRAME_MAX", (a.tiles as usize) * 33 + 1);
    let refs: Vec<&[u8]> = streams.iter().map(Vec::as_slice).collect();
    for (k, stream) in crate::compress::compress_many(&refs)?.iter().enumerate() {
        bytes += stream.len();
        out.block(format!("anim_row_tiles_{k}"), stream);
    }
    for (k, row) in plain.iter().enumerate() {
        bytes += row.len();
        out.block(format!("anim_row_plain_{k}"), row);
    }
    // Per map, where and with which palette it is drawn: bit 7 "drawn
    // here", the 64-tile block of the row in its bank and the palette,
    // three bits each. And its room: how many rows in all, and which rows
    // of blocks of the name grid the ones besides the bank's are, a bit
    // each —from 4 up, in the second name table, which the map's `OBSEL`
    // may point elsewhere: `second_table` in record.rs—, and which of the
    // cartridge's rooms it is: its column in `anim_battle`. Four bytes a
    // map.
    let sizes = common_set_sizes(&r.maps, &r.common_pictures)?;
    let rooms = crate::record::animation_rooms(&r.maps, &sizes)?;
    let mut split = Vec::new();
    let mut room_bytes = Vec::new();
    for (m, room) in r.maps.iter().zip(&rooms) {
        let (base, pal, colors) = m
            .sprite
            .as_ref()
            .and_then(|s| s.animation.as_ref())
            .map_or((0, 0, 0), |a| (a.base, a.palette, a.colors));
        // Its room among the cartridge's; a map with a room none of them is
        // shows none of the animations it carries.
        let column = room.as_ref().and_then(|room| {
            (a.rooms.iter()).position(|r| *r == [room.rows() as i64, colors as i64])
        });
        match (room, column) {
            (Some(room), Some(column)) if base != 0 => {
                split.push((0x80 | ((base / 64) << 3) | pal) as u8);
                room_bytes.extend([room.rows() as u8, room.mask(), column as u8, 0]);
            }
            _ => {
                split.push(0);
                room_bytes.extend([0, 0, 0, 0]);
            }
        }
    }
    out.block("anim_battle_split", &split);
    out.block("anim_battle_room", &room_bytes);
    if !a.versions.is_empty() {
        notes.push(format!(
            "  battle animations: {} versions, {first} frames of {} drawings in {} rows of tiles, \
             {bytes} B; the most objects in a drawing, {most_objects}",
            a.versions.len(),
            drawings.len(),
            streams.len() + plain.len()
        ));
    }
    Ok(())
}

/// A frame's entry in `anim_battle_frames`: its drawing and where, three
/// words.
const ANIM_FRAME_ENTRY: usize = 6;
/// In a row's count of objects: its tiles travel uncompressed.
const ANIM_ROW_PLAIN: u32 = 0x80;

fn title_section(out: &mut Inc, menu: Option<&rm2k_snes_screens::answer::Title>) -> Result<()> {
    out.push_str("\n; --- the title screen ---\n");
    match menu {
        None => {
            out.block("title_menu_tiles", &[0]);
            out.block("title_menu_cells", &[0]);
        }
        Some(menu) => {
            // A 4-bit tile bank and one tilemap per selected option, one after
            // the other, first the ones without a save and then the ones with:
            // the console indexes them by multiplying.
            out.block("title_menu_tiles", &packed(&menu.tiles, 4));
            let mut plane = Vec::new();
            for tilemap in &menu.tilemaps {
                plane.extend(cell_words(tilemap, PRIORITY_ABOVE));
            }
            out.block("title_menu_cells", &plane);
        }
    }
    Ok(())
}

fn full_screens_section(out: &mut Inc, r: &Emit) -> Result<()> {
    out.push_str("\n; --- the full screens ---\n");
    out.constant(
        "GAME_OVER_TILES",
        r.game_over.as_ref().map_or(0, |g| g.tiles),
    );
    let mut rows = Vec::new();
    if let Some(g) = &r.game_over {
        rows.push(("GAME_OVER", "game_over_lz2", g));
    }
    if let Some(t) = &r.title {
        rows.push(("TITLE", "title_lz2", t));
    }
    // Its stream is not marked as one that may go to the `.msu`, like none
    // of these: it is what the ROM shows when there is no `.msu`.
    if let Some(m) = &r.msu_missing {
        rows.push(("MSU_MISSING", "msu_missing_lz2", m));
    }
    if rows.is_empty() {
        out.block("screens_table", &[0]);
        return Ok(());
    }
    out.push_str(
        "; Each screen's row in `screens_table`: where its stream is,\n\
         ; how many bytes of tiles and colors it brings, and from which\n\
         ; CGRAM color they go. See `screen_upload`.\n\
         SCREEN_ROW = 8\n",
    );
    for (number, (name, _, _)) in rows.iter().enumerate() {
        out.push_str(&format!("SCREEN_{name} = {number}\n"));
    }
    out.declare("screens_table", 8 * rows.len());
    for (_, label, data) in &rows {
        out.far(label);
        out.push_str(&format!(
            "    .word {}, {}\n    .byte {}\n",
            data.tiles * data.bpp * 8,
            data.colors * 2,
            data.first_color
        ));
    }
    out.push('\n');
    for (_, label, data) in &rows {
        out.block(label, &data.stream);
    }
    Ok(())
}

/// Where the custom menus go in [`menu_order`].
pub const MENU_ORDER_CUSTOM: i64 = 0xFE;
/// What ends [`menu_order`].
pub const MENU_ORDER_END: i64 = 0xFF;

/// The pause menu's column, as `menu_rows_build` in `custom_menu.s` walks
/// it: the console's commands —`n` gives the layout's `MENU_ITEMS` and
/// siblings—, [`MENU_ORDER_CUSTOM`] where the custom menus go, and
/// [`MENU_ORDER_END`].
///
/// RPG Maker 2000's column is fixed: Item, Skill, Equipment, Save, Quit.
/// RPG Maker 2003's is the game's `System.menu_commands`, with Quit always
/// after them, as easyrpg's `Scene_Menu::CreateCommandWindow` builds it.
/// Of its commands the console has the first four, Status (5) and Order (7);
/// Row (6) and Wait (8) belong to a battle the console does not have, and
/// are left out. A 2000 game that asks for Status or Order has them after
/// Equipment. The custom menus, the console's own, go before Save, or before
/// Quit with no Save. `status` and `order` are those commands' numbers, in a
/// cartridge that has them.
pub fn menu_order(
    commands: Option<&[i16]>,
    status: Option<i64>,
    order_command: Option<i64>,
    n: impl Fn(&str) -> i64,
) -> Vec<i64> {
    let (items, skill, equipment, save, end) = (
        n("MENU_ITEMS"),
        n("MENU_SKILL"),
        n("MENU_EQUIPMENT"),
        n("MENU_SAVE"),
        n("MENU_END"),
    );
    let mut order: Vec<i64> = match commands {
        None => [items, skill, equipment]
            .into_iter()
            .chain(status)
            .chain(order_command)
            .chain([save])
            .collect(),
        Some(commands) => commands
            .iter()
            .filter_map(|&c| match c {
                1 => Some(items),
                2 => Some(skill),
                3 => Some(equipment),
                4 => Some(save),
                5 => status,
                7 => order_command,
                _ => None,
            })
            .collect(),
    };
    let at = order.iter().position(|&c| c == save).unwrap_or(order.len());
    order.insert(at, MENU_ORDER_CUSTOM);
    order.extend([end, MENU_ORDER_END]);
    order
}

/// What goes after the full screens: the slots screen, the menus and the
/// text screens, the equipment, the battle, the troops and the scene, and
/// the tables of bank 0.
struct Rest<'a> {
    r: &'a Emit,
    db: &'a Db,
    slots: &'a rm2k_snes_screens::answer::Slots,
    screens: &'a Answer,
    t: &'a Geometry<'a>,
    bs: &'a Geometry<'a>,
    model: &'a rm2k_snes_battle::model::Model,
    faces: &'a BTreeMap<i64, usize>,
}

impl Rest<'_> {
    fn write(&self, out: &mut Inc, _notes: &mut Vec<String>) -> Result<()> {
        let (r, db, slots, t) = (self.r, self.db, self.slots, self.t);
        let screens = self.screens;
        let cell = CELL;
        let cols = COLS;
        // --- the slots screen, in every cartridge: the save point opens it
        // from inside the game.
        out.push_str("\n; --- the slots screen ---\n");
        out.block("slot_tiles", &packed(&slots.tiles, 4));
        // Each cell block with its own label, named by a pointer table. The
        // bank of the slots and the menu goes with the priority bit set: the
        // actor choice turns on BG1, which at priority 0 would cover BG2.
        let mut slot_blocks: Vec<String> = Vec::new();
        for (mode, cells) in slots.headers.iter().enumerate() {
            let name = format!("slot_hdr_{mode}");
            out.block(&name, &cell_words(cells, 1));
            slot_blocks.push(name);
        }
        // Three per slot, empty, full and damaged —`SLOT_VARIANTS` in
        // `slots.s`—: the cursor is the System's, on BG1 —`slot_bar_cells`,
        // below—.
        for (number, row) in slots.rows.iter().enumerate() {
            for (state, cells) in row.iter().enumerate() {
                let name = format!("slot_{number}_{state}");
                out.block(&name, &cell_words(cells, 1));
                slot_blocks.push(name);
            }
        }
        // A block per face slot, its tiles in order and its palette: the
        // face uploaded there is cut by rows —see `face_show` in `slots.s`
        // and `FACE_TILES` in rm2k-snes-screens—.
        let face_slot_block = slot_blocks.len();
        let face_tiles = t.n("FACE_TILES");
        let face_slots_max = t.n("FACE_SLOTS_MAX");
        let slot_tiles_max = t.n("SLOT_TILES_MAX");
        let slot_first = |k: i64| slot_tiles_max - (k + 1) * face_tiles;
        let slot_palette = |k: i64| if k < 6 { 2 + k } else { 1 };
        for k in 0..face_slots_max {
            let name = format!("face_slot_{k}");
            let cells: Vec<u16> = (0..face_tiles)
                .map(|i| (slot_first(k) + i) as u16 | (slot_palette(k) as u16) << 10)
                .collect();
            out.block(&name, &cell_words(&cells, 1));
            slot_blocks.push(name);
        }
        // The pause menu's: each command in its two variants, the coin, and
        // a party row's text.
        let menu = &slots.menu;
        let menu_option_block = slot_blocks.len();
        for (order, variants) in menu.options.iter().enumerate() {
            for (disabled, cells) in variants.iter().enumerate() {
                let name = format!("menu_option_{order}_{disabled}");
                out.block(&name, &cell_words(cells, 1));
                slot_blocks.push(name);
            }
        }
        let menu_currency_block = slot_blocks.len();
        out.block("menu_currency", &cell_words(&menu.currency, 1));
        slot_blocks.push("menu_currency".into());
        let menu_row_block = slot_blocks.len();
        out.block("menu_row", &cell_words(&menu.row, 1));
        slot_blocks.push("menu_row".into());

        // The text screens' inks: a palette per colour, all with the same
        // layout —the font's colours for it are `SCR_INK_*`, with the
        // window's—. Until 2026-10-03 this was a font bank, each letter in
        // two cells.
        let inks = &screens.text_inks;
        // How far each of the screens' glyphs moves the line and paints:
        // the console's, `TL_FIGURE`'s place and the icons' halves.
        out.block("font_advance", &inks.advances);
        out.block("font_reach", &inks.reach);
        let item_palettes = &inks.palettes;
        let up = t.n("ITEM_UP") as usize;
        out.block(
            "items_cgram",
            &palettes_cgram(&item_palettes[..up.min(item_palettes.len())]),
        );
        out.block(
            "item_cgram_uploads",
            &palettes_cgram(&item_palettes[up.min(item_palettes.len())..]),
        );
        // The windows of the item and equipment screens, on BG1.
        let border = &screens.items_border;
        let border_tiles = &border.tiles;
        let border_colors = &border.colors;
        let [(border_map, border_bars), (eq_map, eq_bars)] = &border.maps[..] else {
            return Err(Bad::new(format!(
                "the item and equipment windows are {} screens, not two",
                border.maps.len()
            )));
        };
        let bars = |bars: &[Vec<u16>]| -> Vec<u8> { bars.iter().flat_map(|b| words(b)).collect() };
        out.block("items_border_tiles", &packed(border_tiles, 8));
        out.block("items_border_map", &words(border_map));
        out.block("items_border_bars", &bars(border_bars));
        out.block("eq_border_map", &words(eq_map));
        out.block("eq_border_bars", &bars(eq_bars));
        out.block("items_border_cgram", &cgram_bytes(border_colors));
        // The battle's windows, on BG1 at 8bpp in the cells the scene does
        // not take: see `battle.rs` in `rm2k-snes-screens`. Per layout its
        // band's rows, and per layout and set the bars, sixteen records of
        // six bytes —row, column, rows, columns, the first word in
        // `ba_win_patches`— with ten for set A, five for set B and one of
        // padding; a record of no rows is no bar.
        let bw = &screens.battle_windows;
        out.block("ba_win_tiles", &packed(&bw.tiles, 8));
        out.block("ba_win_cgram", &cgram_bytes(&bw.colors));
        let band: Vec<u8> = bw.band.iter().flat_map(|layout| words(layout)).collect();
        out.block("ba_win_band", &band);
        out.block("ba_win_help", &words(&bw.help));
        out.block("ba_win_patches", &words(&bw.patches));
        let mut records = Vec::new();
        for sets in &bw.bars {
            for (set, room) in [(0, 10), (1, 6)] {
                let no_bars = Vec::new();
                let bars = sets.get(set).unwrap_or(&no_bars);
                if bars.len() > room {
                    return Err(Bad::new(format!(
                        "a battle layout has {} bars in a set of {room}",
                        bars.len()
                    )));
                }
                for k in 0..room {
                    match bars.get(k) {
                        Some(b) => {
                            records.extend([b[0] as u8, b[1] as u8, b[2] as u8, b[3] as u8]);
                            records.extend((b[4] as u16 * 2).to_le_bytes());
                        }
                        None => records.extend([0u8; 6]),
                    }
                }
            }
        }
        out.block("ba_win_bars", &records);
        out.constant("BA_WIN_TILES", bw.tiles.len());
        out.constant("BA_WIN_FIRST", bw.first);
        out.constant("BA_WIN_CGRAM", bw.cgram);
        out.constant("BA_WIN_COLORS", bw.colors.len());
        out.constant("BA_WIN_BAND_ROW", bw.band_row);
        out.constant("BA_WIN_BAND_ROWS", bw.band.first().map_or(0, Vec::len) / 32);
        out.constant("BA_WIN_HELP_ROWS", bw.help.len() / 32);
        // The shop windows, on BG1 with their own base.
        let shop = &screens.shop_border;
        let ti_tiles = &shop.tiles;
        let ti_colors = &shop.colors;
        out.block("ti_border_tiles", &packed(ti_tiles, 8));
        out.block("ti_border_cgram", &cgram_bytes(ti_colors));
        let rows_words: Vec<u8> = shop.compact.rows.iter().flat_map(|f| words(f)).collect();
        out.block("ti_border_rows", &rows_words);
        out.block("ti_border_patches", &words(&shop.compact.patches));
        let ti_map = t.n("TI_MAP");
        let mut stretches: Vec<i64> = Vec::new();
        let mut layer_stretches: Vec<i64> = Vec::new();
        for layer in &shop.compact.layers {
            layer_stretches.push(2 * stretches.len() as i64);
            for &(row, origin, how_many) in layer {
                let (row, origin, how_many) = (row as i64, origin as i64, how_many as i64);
                stretches.extend([ti_map + row * cols, origin * 2 * cols, how_many * 2 * cols]);
            }
            stretches.extend([0, 0, 0]);
        }
        out.block(
            "ti_stretches",
            &words_le(stretches.iter().map(|&w| w as u32)),
        );
        out.block(
            "ti_layer_stretches",
            &words_le(layer_stretches.iter().map(|&w| w as u32)),
        );
        let mut ti_bars = Vec::new();
        let mut base_bars = vec![0i64];
        for layer in &shop.compact.bars {
            for &(row, col, rows, width, origin) in layer {
                let (row, col, rows, width, origin) = (
                    row as i64,
                    col as i64,
                    rows as i64,
                    width as i64,
                    origin as i64,
                );
                ti_bars.extend([ti_map + row * cols + col, 2 * origin, 2 * width, rows]);
            }
            base_bars.push(base_bars[base_bars.len() - 1] + layer.len() as i64);
        }
        out.block("ti_bars", &words_le(ti_bars.iter().map(|&w| w as u32)));
        let base_bytes: Vec<u8> = base_bars[..base_bars.len() - 1]
            .iter()
            .map(|&b| b as u8)
            .collect();
        out.block("ti_bar_base", &base_bytes);
        let modes: Vec<u8> = ints(t.v("TI_LAYER_OF_MODE"))?
            .into_iter()
            .map(|b| b as u8)
            .collect();
        out.block("ti_layer_mode", &modes);
        out.constant("TI_BORDER_VRAM", hex(4, t.n("TI_VRAM")));
        out.constant("TI_BORDER_MAP", hex(4, ti_map));
        out.constant("TI_BORDER_TILES", ti_tiles.len());
        out.constant("TI_BORDER_COLORS", ti_colors.len());
        out.constant("TI_BORDER_UP", shop.compact.top);
        // The shop's party: each possible member's three front frames,
        // twelve 4bpp tiles each, behind a pointer per member; its palette in
        // colour and in grey, sixteen colours each with the transparent one
        // first; which member each actor is; and the System's sixteen arrows
        // with their palette. See `party.rs` in `rm2k-snes-screens`.
        out.push_str("\n; --- the shop's party: see shop_party.s ---\n");
        let party = &screens.shop_party;
        let mut party_k = Vec::new();
        let mut party_pointers = Vec::new();
        let mut party_cgram = Vec::new();
        let mut members: Vec<(i64, i64)> = Vec::new();
        // Two actors drawn with the same CharSet share it: in A Blurred Line
        // there are two Kershes and three with the same sheet's index.
        let mut stored: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for m in &party.members {
            let actor = i64::from(m.actor);
            let Some(drawn) = &m.drawn else {
                continue;
            };
            let frames: Vec<_> = drawn.frames.iter().flatten().collect();
            let bytes = packed(&frames, 4);
            let mut cgram = palette16(&drawn.colors);
            cgram.extend(palette16(&drawn.greys));
            if let Some(k) = stored.iter().position(|s| s.0 == bytes && s.1 == cgram) {
                members.push((actor, k as i64));
                continue;
            }
            let k = stored.len() as i64;
            let label = format!("ti_party_tiles_{k}");
            out.block(&label, &bytes);
            party_pointers.push(format!("    .byte {}", crate::asm::pointer(&label)));
            party_cgram.extend(&cgram);
            stored.push((bytes, cgram));
            members.push((actor, k));
        }
        if members.len() > 255 {
            return Err(Bad::new(format!(
                "the shop's party has {} members with a CharSet and a byte names 255",
                members.len()
            )));
        }
        let n_party_actors = members.iter().map(|&(a, _)| a + 1).max().unwrap_or(1);
        for a in 0..n_party_actors {
            party_k.push(
                members
                    .iter()
                    .find(|&&(b, _)| b == a)
                    .map_or(0xFF, |&(_, k)| k as u8),
            );
        }
        out.block("ti_party_k", &party_k);
        out.declare("ti_party_ptr", 3 * party_pointers.len().max(1));
        if party_pointers.is_empty() {
            out.line("    .byte 0, 0, 0");
        }
        for p in &party_pointers {
            out.line(p);
        }
        if party_cgram.is_empty() {
            party_cgram.push(0);
        }
        out.block("ti_party_cgram", &party_cgram);
        out.block("ti_arrow_tiles", &packed(&party.arrows, 4));
        out.block("ti_arrow_cgram", &palette16(&party.arrow_colors));
        let party_tile0 = party.tile0 as i64;
        // The whole OAM the shop opens with: each member's twelve objects,
        // three across by four down with palette `i` over every layer, the
        // four arrows and the rest below the screen, and the high table at
        // zero —x below 256, all small—. See `ti_party_open`. Below the
        // screen is y 248, where an 8x8 object is on no line the PPU
        // evaluates: 224 is, in Mesen2 and bsnes's accurate PPU
        // —`TI_PARTY_HIDDEN` in the runtime's shop_party.s, which says the
        // same—.
        let mut oam = Vec::new();
        let hidden = |oam: &mut Vec<u8>| oam.extend([0, 248, 0, 0]);
        for i in 0..t.n("TI_PARTY_MEMBERS") {
            for j in 0..12 {
                oam.push((t.n("TI_PARTY_X0") + t.n("TI_PARTY_STEP") * i + 8 * (j % 3)) as u8);
                oam.push((t.n("TI_PARTY_Y0") + 8 * (j / 3)) as u8);
                oam.push((party_tile0 + 12 * i + j) as u8);
                oam.push((0x30 | (i << 1)) as u8);
            }
        }
        while oam.len() < 512 {
            hidden(&mut oam);
        }
        oam.resize(544, 0);
        out.block("ti_party_oam", &oam);
        out.constant("TI_PARTY_ACTORS", n_party_actors);
        out.constant("TI_PARTY_TILE0", party_tile0);
        out.constant("TI_PARTY_VRAM", hex(4, t.n("TI_VRAM") + party_tile0 * 16));
        out.constant("TI_ARROW_TILE0", party_tile0 + t.n("TI_PARTY_MEMBERS") * 12);
        out.constant(
            "TI_ARROW_VRAM",
            hex(
                4,
                t.n("TI_VRAM") + (party_tile0 + t.n("TI_PARTY_MEMBERS") * 12) * 16,
            ),
        );
        t.consts(
            out,
            &[
                "TI_PARTY_MEMBERS",
                "TI_PARTY_X0",
                "TI_PARTY_Y0",
                "TI_PARTY_STEP",
                "TI_ARROW_DX",
                "TI_ARROW_DY",
                "TI_PARTY_RATE",
            ],
        );
        out.constant("TI_FRAME_TILES", 12);
        out.constant("TI_FRAME_COLS", 3);
        t.consts(
            out,
            &[
                "TI_ARROW_FRAMES",
                "TI_ARROW_UP",
                "TI_ARROW_SAME",
                "TI_ARROW_DOWN",
                "TI_ARROW_EQUIPPED",
                "TI_LAYER_BUY",
            ],
        );
        out.constant("TI_PARTY_ON", i64::from(party.on));
        out.push_str("; --- the shop's party ends ---\n");
        // The End Game screen, whole: the "Yes" palette first.
        let end = &screens.end_game;
        let end_tiles = &end.tiles;
        let end_rows = &end.rows;
        out.block("end_tiles", &packed(end_tiles, 4));
        out.block("end_map", &words(end_rows));
        out.block("end_cgram", &palettes_cgram(&end.palettes));
        let ramp: Vec<u8> = ints(t.v("END_RAMP"))?
            .into_iter()
            .map(|b| b as u8)
            .collect();
        out.block("end_ramp", &ramp);
        out.constant("END_TILES", end_tiles.len());
        out.constant("END_ROW0", end.row0);
        out.constant("END_ROWS", (end_rows.len() as i64).div_euclid(cols));
        out.constant("END_ENTERS", t.n("END_DEFAULT_CHOICE"));
        t.consts(out, &["END_NO"]);
        out.constant("END_FRAMES", t.n("END_FADE_FRAMES"));
        out.constant("END_STEP_SONG", fade_step(t.n("END_SONG_FADE_MS")));

        // The texts the text screens compose, by index.
        let mut texts = Texts {
            data: Vec::new(),
            offsets: Vec::new(),
            first: t.n("ITEM_FIRST_CHAR") as usize,
            count: t.n("ITEM_CHARS") as usize,
            glyphs: ScreenGlyphs::of(screens),
        };
        let shown = texts.glyphs.clone();
        let textos = &screens.texts;
        for item in &textos.items {
            for text in &item.texts {
                texts.add(text);
            }
        }
        let param_text: Vec<i64> = textos.params.iter().map(|t| texts.add(t)).collect();
        let slot_text: Vec<i64> = textos.equipment.iter().map(|t| texts.add(t)).collect();
        let mut actor_text: HashMap<i64, i64> = HashMap::new();
        // Whether a name a message writes at run time carries an escape, which
        // the runtime then reads: without one it carries none of that.
        let mut name_escapes = r.names.iter().any(|(_, name)| name.contains('\\'));
        // The renamed actors too, who may never join: a message's `\N[n]`
        // writes the name from here. See the runtime's `actor_names.s`.
        let renamed = r.names.iter().map(|(a, _)| a);
        for &a in r.actors.iter().chain(renamed).chain(&r.typed) {
            if actor_text.contains_key(&a) {
                continue;
            }
            let name = &db
                .actor(a as i32)
                .map_err(|b| Bad::new(b.message().to_string()))?
                .name;
            name_escapes |= name.contains('\\');
            actor_text.insert(a, texts.add(&plain(&shown, name)));
        }
        out.line("; Whether a message reads the escapes in an actor's name: some name");
        out.line("; carries a backslash. See the runtime's actor_names.s.");
        out.constant("NAME_ESCAPES", i64::from(name_escapes));
        // And each rename's, in the order `OP_CHANGE_NAME` counts them.
        let name_text: Vec<i64> = r
            .names
            .iter()
            .map(|(_, name)| texts.add(&plain(&shown, name)))
            .collect();
        let mut shop_text = None;
        for l in textos.shop.iter().flatten().flatten() {
            let k = texts.add(l);
            shop_text.get_or_insert(k);
        }
        let owned_text = texts.add(&textos.owned);
        let carried_text = texts.add(&textos.carried);
        let currency_text = texts.add(&textos.currency);
        // The battle's: the LDB's terms —the three commands already trimmed,
        // the victory split as the stage checked it fits— and the rest.
        let model = self.model;
        let mtexts = &model.texts;
        let victory = &mtexts.victory;
        let mut battle_text = None;
        // The commands' texts the cartridge already has, by what they say:
        // an actor's command that says the same points to it —see
        // `actor_command_txt` below—.
        let mut command_texts: HashMap<String, i64> = HashMap::new();
        for (name, liblcf) in BATTLE_TERMS {
            let value = match name {
                "attack" => mtexts.attack.clone(),
                "defend" => mtexts.defend.clone(),
                "escape" => mtexts.escape.clone(),
                "victory" => victory[0].clone(),
                _ => battle_term(&self.r.battle_terms, db, liblcf)?,
            };
            let value = plain(&shown, &value);
            let k = texts.add(&value);
            if BA_COMMAND_TERMS.contains(&name) {
                command_texts.entry(value).or_insert(k);
            }
            battle_text.get_or_insert(k);
        }
        let battle_text = battle_text.unwrap_or(0);
        let revived_text = texts.add(&db_text(&shown, &mtexts.revived));
        let dead_text = texts.add(&db_text(&shown, &mtexts.dead));
        let victory2_text = texts.add(&db_text(&shown, victory.get(1).map_or("", String::as_str)));
        let rom_enemies: Vec<i64> = model.enemies.iter().map(|&e| e.into()).collect();
        let enemy_text = texts.add_each(&rom_enemies, |e| {
            by_number(&mtexts.enemies, e, "enemy").map(String::as_str)
        })?;
        let actions = &model.actions;
        let rom_skills: Vec<i64> = model.skills.iter().map(|&h| h.into()).collect();
        let skill_text = texts.add_each(&rom_skills, |h| {
            Ok(&by_number(&mtexts.skills, h, "skill")?.name)
        })?;
        let skill_desc_text = texts.add_each(&rom_skills, |h| {
            Ok(&by_number(&mtexts.skills, h, "skill")?.description)
        })?;
        // An item's description whole, for the battle's help window, which
        // has one line: the item screens split it in two, `3k + 1` and `3k +
        // 2`. Every item's: the battle lists every one held, grey the ones it
        // cannot use; until 2026-12-15 only the ones it could, and the others
        // pointed to text 0.
        let item_battle = &model.item_battle;
        let item_list = &textos.items;
        if item_battle.len() != item_list.len() {
            return Err(Bad::new(
                "the battle's items and the screens' are not the same list",
            ));
        }
        let mut item_desc_battle = Vec::new();
        for item in item_list {
            let whole: Vec<&str> = item.texts[1..]
                .iter()
                .map(String::as_str)
                .filter(|l| !l.is_empty())
                .collect();
            item_desc_battle.push(texts.add(&whole.join(" ")));
        }
        let skill = |h: i64| {
            db.skill(h as i32)
                .map_err(|b| Bad::new(b.message().to_string()))
        };
        let taught: Vec<i64> = model.taught.iter().map(|&h| h.into()).collect();
        let whole_skill_text = texts.add_each(&taught, |h| Ok(&skill(h)?.name))?;
        let skill_msg1_text = texts.add_each(&rom_skills, |h| Ok(&skill(h)?.using_message1))?;
        let skill_msg2_text = texts.add_each(&rom_skills, |h| Ok(&skill(h)?.using_message2))?;
        let mut skill_command_text = HashMap::new();
        for &a in &r.actors {
            let name = plain(
                &shown,
                by_number(&mtexts.skill_commands, a, "actor")?.as_str(),
            );
            let k = texts.add(&name);
            command_texts.entry(name).or_insert(k);
            skill_command_text.insert(a, k);
        }
        // The conditions' two battle messages, by LDB number —see
        // `battle_states.s`—: the one said while it lasts and the one said
        // when it goes. The empty ones, which are most, share one text.
        // **They are the last texts**, with the empty one first: the ones
        // before keep the numbers they had before 2026-10-12.
        let empty_text = texts.add("");
        let states_n = db.states.keys().max().map_or(1, |&m| m.max(0) as usize + 1);
        let mut state_affected_text = vec![empty_text; states_n];
        let mut state_recovery_text = vec![empty_text; states_n];
        // And since 2026-11-01 the three a skill's result says: given to an
        // actor, given to an enemy, and already held.
        let mut state_actor_text = vec![empty_text; states_n];
        let mut state_enemy_text = vec![empty_text; states_n];
        let mut state_already_text = vec![empty_text; states_n];
        for (&id, st) in &db.states {
            let Ok(k) = usize::try_from(id) else { continue };
            for (message, out) in [
                (&st.message_affected, &mut state_affected_text),
                (&st.message_recovery, &mut state_recovery_text),
                (&st.message_actor, &mut state_actor_text),
                (&st.message_enemy, &mut state_enemy_text),
                (&st.message_already, &mut state_already_text),
            ] {
                if !message.is_empty() {
                    out[k] = texts.add(&db_text(&shown, message));
                }
            }
        }
        // The skills screen's level term, since 2026-10-12: after the
        // conditions', for the same reason they go last.
        let level_text = texts.add(&db_text(&shown, &term(db, "lvl_short")?));
        out.constant("SK_TXT_LEVEL", level_text);
        // And the terms of a skill's result lines, since 2026-10-20: after
        // that, for the same reason, and one after the other —see
        // `RESULT_TERMS`—.
        for (name, liblcf) in RESULT_TERMS {
            let value = battle_term(&self.r.battle_terms, db, liblcf)?;
            let k = texts.add(&plain(&shown, &value));
            out.push_str(&format!("BA_TXT_{:<11}= {}\n", name.to_uppercase(), k));
        }
        // Each actor's commands, as the battle's model names them —a 2003
        // game's from its battle commands, see `command_names` in
        // `rm2k-snes-battle`'s rules—: the text the cartridge already has
        // when it says the same, so a 2000 game adds none, and otherwise a
        // new one, after every other for the same reason as the result
        // terms'.
        let mut command_text = HashMap::new();
        let mut command_kind = HashMap::new();
        for &a in &r.actors {
            let mut row = Vec::new();
            let kinds = by_number(&mtexts.command_kinds, a, "actor")?;
            for (&kind, name) in kinds.iter().zip(by_number(&mtexts.commands, a, "actor")?) {
                let name = plain(&shown, name);
                // A 2000 game's skill command is the one `skill_commands`
                // gave this actor, its own text since before the other
                // four; a 2003 game's rows each say their own.
                let own = skill_command_text
                    .get(&a)
                    .filter(|_| !db.is_2003 && BA_COMMAND_TERMS[kind as usize] == "skill");
                let k = match own.or_else(|| command_texts.get(&name)) {
                    Some(&k) => k,
                    None => {
                        let k = texts.add(&name);
                        command_texts.insert(name, k);
                        k
                    }
                };
                row.push(k);
            }
            command_text.insert(a, row);
            command_kind.insert(a, kinds.clone());
        }
        // The status and the order screens', the last of all.
        let status_texts =
            status_screen::texts(&mut texts, &shown, screens, &param_text, &slot_text);
        let item_texts = if texts.data.is_empty() {
            vec![0]
        } else {
            texts.data.clone()
        };
        out.block("item_texts", &item_texts);
        if slot_blocks.len() > 255 {
            return Err(Bad::new(format!(
                "the slots screen has {} blocks and the tables that name them are one byte",
                slot_blocks.len()
            )));
        }
        // The palette, padded to the sixteen the console uploads at once.
        out.block("slot_cgram", &palettes_cgram(&slots.palettes));

        // The tables that name the cell blocks: outside bank 0, read with
        // `lda f:slot_block_lo, x`, because they grow with every face.
        out.push_str("\n.segment \"RODATA\"\n");
        for (field, prefix) in [("lo", "<"), ("hi", ">"), ("bk", "^")] {
            out.bytes(
                format!("slot_block_{field}"),
                slot_blocks.iter().map(|e| format!("{prefix}{e}")),
            );
        }
        // Where each row goes in the tilemap: in bank 0.
        out.push_str("\n.segment \"TABLES\"\n");
        let row_of: Vec<i64> = (0..i64::from(SLOTS))
            .map(|n| {
                i64::from(SLOT_MAP) + (t.n("SLOT_Y") + n * t.n("SLOT_STEP")).div_euclid(cell) * 32
            })
            .collect();
        out.words_unplaced("slot_vram", &row_of);
        let faces_max = t.n("FACES_MAX");
        let face_vram: Vec<i64> = (0..SLOTS as usize)
            .flat_map(|n| {
                let row = row_of[n];
                let (col, step) = (t.n("FACE_COL"), t.n("FACE_STEP"));
                (0..4).map(move |place| {
                    if place < faces_max {
                        row + col + place * step
                    } else {
                        0
                    }
                })
            })
            .collect();
        out.words_unplaced("slot_face_vram", face_vram);
        let name_vram: Vec<i64> = row_of
            .iter()
            .map(|r| r + t.n("NAME_ROW") * 32 + t.n("NAME_COL"))
            .collect();
        out.words_unplaced("slot_name_vram", name_vram);
        // A renamed actor that never joins has its row too: a message's
        // `\N[n]` and the slot screen look its name up there.
        let n_actors_slots = self
            .faces
            .keys()
            .copied()
            .chain(r.actors.iter().copied())
            .chain(r.names.iter().map(|(a, _)| *a))
            .chain(r.typed.iter().copied())
            .max()
            .unwrap_or(-1)
            .max(-1)
            + 1;
        if slots.face_art.len() > 255 {
            return Err(Bad::new(format!(
                "{} different faces, and `actor_face` names them in one byte with $FF for none",
                slots.face_art.len()
            )));
        }
        let actor_faces =
            (0..n_actors_slots).map(|a| self.faces.get(&a).map_or(0xFF, |&f| f as i64));
        // By actor id: outside bank 0, read with `lda f:actor_face, x`,
        // because it grows with every actor.
        out.push_str(".segment \"RODATA\"\n");
        out.bytes("actor_face", actor_faces);
        // Each face whole in its block, its palette's sixteen entries and
        // then its tiles, which `face_show` uploads with one pointer: a
        // block does not cross a bank.
        let mut face_labels = Vec::new();
        for (k, face) in slots.face_art.iter().enumerate() {
            let name = format!("face_art_{k}");
            let mut bytes = palettes_cgram(std::slice::from_ref(&face.palette));
            bytes.extend(packed(&face.tiles, 4));
            out.block(&name, &bytes);
            face_labels.push(name);
        }
        if face_labels.is_empty() {
            // The tables need an entry to assemble; nobody reads it.
            face_labels.push("actor_face".into());
        }
        out.push_str(".segment \"RODATA\"\n");
        for (field, prefix) in [("lo", "<"), ("hi", ">"), ("bk", "^")] {
            out.bytes(
                format!("face_art_{field}"),
                face_labels.iter().map(|e| format!("{prefix}{e}")),
            );
        }
        // The faces a `ChangeActorFace` gives: the actors it changes, in
        // the order of their first change —each one's place is its byte of
        // ACTOR_FACE—, and each face's place in `face_art`, $FF for none,
        // in the order `OP_ACTOR_FACE` counts them from one. See the
        // runtime's `actor_faces.s`.
        let art = &slots.actor_face_art;
        if art.len() != r.actor_faces.len() {
            return Err(Bad::new(format!(
                "the screens drew {} faces ChangeActorFace gives and the request has {}",
                art.len(),
                r.actor_faces.len()
            )));
        }
        let mut refaced: Vec<i64> = Vec::new();
        for (a, _, _) in &r.actor_faces {
            if !refaced.contains(a) {
                refaced.push(*a);
            }
        }
        if art.len() > 255 {
            return Err(Bad::new(format!(
                "{} faces ChangeActorFace gives, and OP_ACTOR_FACE names them in one byte",
                art.len()
            )));
        }
        out.constant("FACE_ACTORS_N", refaced.len());
        if !refaced.is_empty() {
            out.words("face_actor", refaced.iter().copied());
            out.bytes(
                "actor_face_art",
                art.iter().map(|k| k.map_or(0xFF, |k| k as i64)),
            );
        }
        // Where each face slot goes: its first tile in VRAM, in words, and
        // its palette's first CGRAM entry. In ROM rather than computed,
        // like the rows' places.
        out.words(
            "face_slot_vram",
            (0..face_slots_max).map(|k| i64::from(SLOT_VRAM) + slot_first(k) * 16),
        );
        out.bytes(
            "face_slot_cgram",
            (0..face_slots_max).map(|k| slot_palette(k) * 16),
        );
        out.constant("FACE_SLOT_BLOCK", face_slot_block);
        out.push_str(".segment \"TABLES\"\n");
        // The pause menu: its blocks, and where each thing goes, in words.
        let vram_cell = |row: i64, col: i64| i64::from(SLOT_MAP) + row * 32 + col;
        // After RM2k's five go the status and the order commands, if the
        // game has them, and then the custom menus' options, and the column
        // has a row for each: see `menu_rows_build`. `MENU_OPTIONS` is the
        // first custom one's number.
        let numbers = status_screen::Numbers::of(screens, t.n("MENU_OPTIONS"));
        let custom_n = screens.custom_menus.labels.len() as i64;
        let commands_n = numbers.custom + custom_n;
        let option_rows: Vec<i64> = (0..commands_n)
            .map(|n| (t.n("MENU_OPT_Y") + n * t.n("MENU_OPT_STEP")).div_euclid(cell))
            .collect();
        out.constant("MENU_OPTIONS", numbers.custom);
        t.consts(out, &["MENU_EQUIPMENT", "MENU_SAVE", "MENU_END"]);
        out.constant("MENU_BLK_OPTION", menu_option_block);
        out.constant("MENU_BLK_CURRENCY", menu_currency_block);
        out.constant("MENU_BLK_ROW", menu_row_block);
        t.consts(out, &["MENU_OPT_COLS", "MENU_CURRENCY_COLS"]);
        out.constant(
            "MENU_CURRENCY_VRAM",
            vram_cell(
                t.n("MENU_GOLD_Y").div_euclid(cell),
                t.n("MENU_CURRENCY_COL"),
            ),
        );
        t.consts(out, &["MENU_ACTOR_COLS", "MENU_ACTOR_ROWS"]);
        out.constant("MENU_ROWS_PARTY", t.n("MENU_PARTY_ROWS"));
        out.constant("MENU_ACTORS_N", n_actors_slots);
        t.consts(out, &["MENU_HP_DIGITS"]);
        out.constant(
            "MENU_HP_OFS",
            t.n("MENU_HP_ROW") * 32 + t.n("MENU_HP_COL") - t.n("MENU_ACTOR_COL"),
        );
        out.constant("MENU_FACE_CELLS", t.n("FACE_CELLS"));
        t.consts(out, &["MENU_NAME_COLS"]);
        out.constant(
            "MENU_NAME_OFS",
            t.n("MENU_NAME_ROW") * 32 + t.n("MENU_NAME_COL") - t.n("MENU_ACTOR_COL"),
        );
        out.constant(
            "MENU_LEVEL_OFS",
            t.n("MENU_LEVEL_ROW") * 32 + t.n("MENU_LEVEL_COL") - t.n("MENU_ACTOR_COL"),
        );
        t.consts(out, &["MENU_MAX_DIGITS"]);
        out.constant(
            "MENU_MAX_OFS",
            t.n("MENU_HP_ROW") * 32 + t.n("MENU_MAX_COL") - t.n("MENU_ACTOR_COL"),
        );
        out.constant("MENU_CUSTOM", custom_n);
        out.constant("MENU_ROWS_MAX", commands_n);
        let done: BTreeSet<i64> = ints(t.v("MENU_DONE"))?.into_iter().collect();
        out.bytes_unplaced(
            "menu_done",
            (0..commands_n).map(|n| u8::from(done.contains(&n) || n >= t.n("MENU_OPTIONS"))),
        );
        out.words_unplaced(
            "menu_option_vram",
            option_rows
                .iter()
                .map(|&f| vram_cell(f, t.n("MENU_OPT_COL"))),
        );
        // Where a party row's first cell goes: the actor choice's four
        // rows, and after them, at `MENU_ROWS_PARTY`, the pause menu's
        // first row, where it paints each member's to keep it —see
        // `menu_list_paint`—.
        out.words_unplaced(
            "menu_row_vram",
            (0..t.n("MENU_PARTY_ROWS"))
                .map(|r| {
                    vram_cell(
                        t.n("TARGET_PARTY_ROW") + r * t.n("TARGET_ROW_CELLS"),
                        t.n("TARGET_ACTOR_COL"),
                    )
                })
                .chain([vram_cell(0, t.n("MENU_ACTOR_COL"))]),
        );
        // What the screen composes on the fly goes outside bank 0: it is read
        // with `lda f:`. The glyphs are indexed by character, and the ones
        // this cartridge does not use stay in the empty cell.
        out.push_str(".segment \"RODATA\"\n");
        // Where the command cursor and the slot cursor start on BG1, per
        // command and per slot: their rectangles on the first one, which
        // `alone` in `rm2k-snes-screens` cut, moved down by whole cells.
        let target = &screens.target;
        let compact = &target.compact;
        let bg1_cell = |row: i64, col: i64| t.n("TARGET_MAP") + row * 32 + col;
        // The commands of the column, in order, as `menu_rows_build` walks
        // them: RPG Maker 2003's are the game's.
        out.bytes(
            "menu_cmd_order",
            menu_order(
                db.menu_commands.as_deref(),
                numbers.status,
                numbers.order,
                |n| t.n(n),
            ),
        );
        let bars_on = &target.menu;
        let cmd_at = bars_on.cmd_at;
        out.words(
            "menu_cursor_vram",
            (0..commands_n).map(|n| {
                bg1_cell(
                    cmd_at.0 as i64 + n * t.n("MENU_OPT_STEP").div_euclid(cell),
                    cmd_at.2 as i64,
                )
            }),
        );
        let slot_at = compact.slot_bar_at;
        out.words(
            "slot_bar_vram",
            (0..i64::from(SLOTS)).map(|n| {
                bg1_cell(
                    slot_at.0 as i64 + n * t.n("SLOT_STEP").div_euclid(cell),
                    slot_at.2 as i64,
                )
            }),
        );
        // A cell's word, in the palette `palette` counts.
        let cells = |cells: &[u16], palette: u32| {
            hex4(
                cells
                    .iter()
                    .map(|&c| i64::from(entry(c.into(), false, false, palette))),
            )
        };
        // Two cells a letter, the top and the bottom; the empty cell for the
        // letters the cartridge does not use.
        let first = t.n("ITEM_FIRST_CHAR");
        let chars = t.n("ITEM_CHARS");
        let mut glyph_cells = Vec::new();
        for n in first..first + chars {
            let letter = char::from_u32(n as u32).unwrap_or('?');
            glyph_cells.extend(match menu.glyphs.get(&letter) {
                Some(letter) => cells(letter, 1),
                None => cells(&[0, 0], 0),
            });
        }
        out.words("slot_glyph_cells", glyph_cells);
        out.words("menu_exp_finished", cells(&menu.exp_term, 0));
        // The SP term the same way: the actor choice's fourth line.
        out.words("menu_sp_finished", cells(&menu.sp_term, 0));
        // And the pause menu's arrows, which go in sprites in a palette of
        // their own: see `MENU_ARROW_Y`.
        out.words("menu_arrow_cells", cells(&menu.arrows, 0));
        let mut arrow_colors = menu.arrow_colors.clone();
        arrow_colors.resize(16, [0, 0, 0]);
        out.block("menu_arrow_cgram", &cgram_bytes(&arrow_colors));
        // The actor choice: its windows on BG1, a single tilemap and the bar
        // only where it changes; and each medicine's name in two lines.
        let obj_tiles = &target.tiles;
        let obj_colors = &target.colors;
        out.block("target_tiles", &packed(obj_tiles, 8));
        out.block("target_map", &words(&compact.map));
        out.block("target_bars", &bars(&compact.bars));
        // The pause menu's bar and command cursor, 4bpp tiles of their own
        // in a palette of BG2's, and the slot cursor, of the actor choice's:
        // each on its first row and over nothing. See `alone` in
        // `rm2k-snes-screens`.
        out.block("menu_bars_tiles", &packed(&bars_on.tiles, 4));
        out.block("menu_bars_cgram", &cgram_bytes(&bars_on.colors));
        out.constant("MENU_BARS_TILES", bars_on.tiles.len());
        out.constant("MENU_BARS_COLORS", bars_on.colors.len());
        // Its first entry is the transparent one, which has no colour.
        out.constant(
            "MENU_BARS_CGRAM",
            t.n("MENU_BARS_PALETTE") * t.n("MENU_CGRAM") + 1,
        );
        let palette = (t.n("MENU_BARS_PALETTE") as u16) << 10;
        let on_the_menu = |cells: &[u16]| -> Vec<u16> {
            cells
                .iter()
                .map(|&w| if w == 0 { 0 } else { w | palette })
                .collect()
        };
        for (cells, bar_at, name, prefix) in [
            (
                on_the_menu(&bars_on.bar),
                bars_on.bar_at,
                "menu_bar_cells",
                "MENU_BAR",
            ),
            (
                on_the_menu(&bars_on.cmd),
                bars_on.cmd_at,
                "menu_cmd_cells",
                "MENU_CMD",
            ),
            (
                compact.slot_bar.clone(),
                compact.slot_bar_at,
                "slot_bar_cells",
                "SLOT_BAR",
            ),
        ] {
            out.block(name, &words(&cells));
            out.constant(&format!("{prefix}_ROW0"), bar_at.0);
            out.constant(&format!("{prefix}_ROWS"), bar_at.1);
            out.constant(&format!("{prefix}_COL0"), bar_at.2);
            out.constant(&format!("{prefix}_COLS"), bar_at.3);
        }
        out.block("target_cgram", &cgram_bytes(obj_colors));
        // The same choice for a skill: the cost's term over the count's,
        // and the bar over the whole party as its distinct cell rows and,
        // per party size, which goes on each row. See
        // `compact_target_skill` in `rm2k-snes-screens`.
        let skill = &target.skill;
        let (term_at, all_at) = (skill.term_at, skill.all_at);
        out.block("target_term", &words(&skill.term));
        out.block("target_all_rows", &bars(&skill.all_rows));
        let all_index: Vec<u8> = skill.all.iter().flatten().copied().collect();
        out.block("target_all", &all_index);
        out.constant("TARGET_TERM_ROW0", term_at.0);
        out.constant("TARGET_TERM_ROWS", term_at.1);
        out.constant("TARGET_TERM_COL0", term_at.2);
        out.constant("TARGET_TERM_COLS", term_at.3);
        out.constant("TARGET_ALL_ROW0", all_at.0);
        out.constant("TARGET_ALL_ROWS", all_at.1);
        out.constant("TARGET_ALL_COL0", all_at.2);
        out.constant("TARGET_ALL_COLS", all_at.3);
        // Each medicine's name on the line on top, `TARGET_NAME_WIDTH`
        // letters, as the screens stage stored it: `target_text` there.
        let width = t.n("TARGET_NAME_WIDTH") as usize;
        let mut medicine_names: HashMap<i64, Vec<u8>> = HashMap::new();
        for m in &textos.medicines {
            medicine_names.insert(m.number.into(), target_name_bytes(&m.name, width, &shown)?);
        }
        let medicines: Vec<i64> = r
            .items
            .iter()
            .copied()
            .filter(|n| medicine_names.contains_key(n))
            .collect();
        if medicines.len() > 255 {
            return Err(Bad::new(format!(
                "{} medicines don't fit in `target_name`",
                medicines.len()
            )));
        }
        let target_name: Vec<u8> = r
            .items
            .iter()
            .map(|n| {
                medicines
                    .iter()
                    .position(|m| m == n)
                    .map_or(0xFF, |k| k as u8)
            })
            .collect();
        out.block("target_name", &target_name);
        let mut names: Vec<u8> = medicines
            .iter()
            .flat_map(|n| medicine_names[n].iter().copied())
            .collect();
        if names.is_empty() {
            names.push(b' '); // a label over nothing would be no `.block`
        }
        out.block("target_names", &names);
        out.constant("TARGET_VRAM", hex(4, t.n("TARGET_VRAM")));
        out.constant("TARGET_MAP", hex(4, t.n("TARGET_MAP")));
        out.constant("TARGET_TILES", obj_tiles.len());
        t.consts(out, &["TARGET_CGRAM"]);
        out.constant("TARGET_COLORS", obj_colors.len());
        t.consts(out, &["TARGET_NAME_WIDTH"]);
        out.constant(
            "TARGET_NAME_VRAM",
            vram_cell(t.n("TARGET_NAME_ROW"), t.n("TARGET_NAME_COL")),
        );
        t.consts(out, &["TARGET_COST_DIGITS"]);
        out.constant(
            "TARGET_COUNT_VRAM",
            vram_cell(
                t.n("TARGET_COUNT_ROW"),
                t.n("TARGET_COUNT_END") - t.n("TARGET_COST_DIGITS"),
            ),
        );
        out.constant("TARGET_BAR_ROW0", compact.row0);
        out.constant("TARGET_BAR_ROWS", compact.rows);
        out.constant("TARGET_BAR_COL0", compact.col0);
        out.constant("TARGET_BAR_COLS", compact.cols);
        t.consts(out, &["TARGET_ROW_CELLS"]);
        t.consts(out, &["MENU_EXP_X"]);
        out.constant(
            "MENU_EXP_NUM_X",
            t.n("MENU_EXP_X") + t.n("MENU_EXP_NUM_DX") - t.n("GLYPH_DX"),
        );
        out.constant("MENU_EXP_Y", t.n("MENU_EXP_Y") - t.n("GLYPH_DY"));
        out.constant("MENU_EXP_STEP", t.n("FONT_WIDTH"));
        t.consts(out, &["MENU_EXP_DIGITS", "MENU_EXP_LETTERS"]);
        // The SP line, in cells on both screens: its letters, and on the
        // actor choice where its term goes, counted from a row's first
        // cell like the HP's —on the HP's line, see `TARGET_SP_COL`—. The
        // number follows the term: see `menu_sp_put`.
        t.consts(out, &["MENU_SP_LETTERS", "MENU_SP_TERM_CELLS"]);
        out.constant(
            "TARGET_SP_TERM_OFS",
            t.n("MENU_HP_ROW") * 32 + t.n("TARGET_SP_COL") - t.n("TARGET_ACTOR_COL"),
        );
        // The pause menu's list: three rows of nine cells from the first
        // row's cell, each actor painted there once; and the SP line in
        // cells, counted from the row's first cell like the HP's.
        t.consts(out, &["MENU_LIST_ROWS", "MENU_SHOWN"]);
        out.constant("MENU_LIST_HEIGHT", t.n("MENU_LIST_ROWS") * cell);
        out.constant(
            "MENU_LIST_VRAM",
            i64::from(SLOT_MAP) + t.n("MENU_ACTOR_COL"),
        );
        out.constant(
            "MENU_SP_TERM_OFS",
            t.n("MENU_SP_ROW") * 32 + t.n("MENU_SP_X") / cell - t.n("MENU_ACTOR_COL"),
        );
        out.constant(
            "MENU_SP_NUM_OFS",
            t.n("MENU_SP_ROW") * 32 + t.n("MENU_HP_COL") - t.n("MENU_ACTOR_COL"),
        );
        t.consts(out, &["MENU_ARROW_X", "MENU_ARROW_Y", "MENU_CELL_LINES"]);
        self.menu_lines(out, t);
        self.menu_states(out, t, &slots.states)?;
        // Each actor's text, in ASCII: the name with trailing spaces, the
        // two digits of the level and max HP, in one row per actor.
        if (SLOT_TEXT_LEVEL as i64) < t.n("MENU_NAME_COLS")
            || SLOT_TEXT_LEVEL as i64 + t.n("LEVEL_DIGITS") + t.n("MENU_MAX_DIGITS")
                > SLOT_TEXT_WIDTH as i64
        {
            return Err(Bad::new(format!(
                "the actor's three strips don't fit in the {SLOT_TEXT_WIDTH} bytes of its row"
            )));
        }
        let mut strip: Vec<u8> = Vec::new();
        for a in 0..n_actors_slots {
            let [name, level, max] = textos
                .actors
                .get(a as usize)
                .ok_or_else(|| Bad::new(format!("the screens wrote no strips for actor {a}")))?;
            let row = format!("{name:<w$}{level}{max}", w = SLOT_TEXT_LEVEL as usize);
            strip.extend(strip_bytes(&row, SLOT_TEXT_WIDTH as usize, &shown)?);
        }
        // And after the actors' rows, one per rename, with its name alone:
        // the menu and the slot screen take it instead of the actor's own
        // when the actor carries it. See the runtime's `actor_names.s`.
        let renamed = &textos.renamed;
        if renamed.len() != r.names.len() {
            return Err(Bad::new(format!(
                "the screens wrote {} renamed names and the request has {}",
                renamed.len(),
                r.names.len()
            )));
        }
        for (_, name) in renamed {
            strip.extend(strip_bytes(name, SLOT_TEXT_WIDTH as usize, &shown)?);
        }
        if n_actors_slots as usize + r.names.len() > 256 {
            return Err(Bad::new(format!(
                "{} actors' rows and {} renames don't fit in the byte the runtime counts rows with",
                n_actors_slots,
                r.names.len()
            )));
        }
        // `ACTOR_NAME`'s last value is a typed name's, `NAME_TYPED`.
        if !r.typed.is_empty() && r.names.len() > 254 {
            return Err(Bad::new(format!(
                "{} names an actor can be given, and with the ones the player types they are 254",
                r.names.len()
            )));
        }
        // The ones the player names first: their place is also their typed
        // letters'.
        let mut renamed_actors = r.typed.clone();
        for (a, _) in &r.names {
            if !renamed_actors.contains(a) {
                renamed_actors.push(*a);
            }
        }
        out.line("; The actors whose name changes, the ones the player types first and");
        out.line("; then the rest in the order of their first rename: each one's place");
        out.line("; is its byte of ACTOR_NAME. And the row of slot_actor_text the first");
        out.line("; rename's name is in.");
        out.constant("NAME_SLOTS", renamed_actors.len());
        out.constant("SLOT_TEXT_ROWS", n_actors_slots);
        out.words("name_actor", renamed_actors.iter().copied());
        if !r.typed.is_empty() {
            // Whose each rename is, by that place: the name screen looks up
            // what is typed among its actor's.
            let place = |a: i64| renamed_actors.iter().position(|&x| x == a);
            out.constant("NAMES_N", r.names.len());
            out.bytes(
                "name_whose",
                or_zero(decimal(
                    r.names
                        .iter()
                        .filter_map(|(a, _)| place(*a))
                        .map(|p| p as u8),
                )),
            );
        }
        out.bytes("slot_actor_text", or_zero(decimal(strip)));
        status_screen::section(out, screens, &numbers, &status_texts, n_actors_slots)?;
        out.push_str(".segment \"TABLES\"\n");
        self.items_and_battle(
            out,
            &mut texts,
            ItemTexts {
                param_text,
                slot_text,
                actor_text,
                name_text,
                shop_text: shop_text.unwrap_or(0),
                owned_text,
                carried_text,
                currency_text,
                battle_text,
                revived_text,
                dead_text,
                victory2_text,
                victory_lines: victory.len(),
                enemy_text,
                skill_text,
                skill_desc_text,
                item_desc_battle,
                whole_skill_text,
                skill_msg1_text,
                skill_msg2_text,
                command_text,
                command_kind,
                state_affected_text,
                state_recovery_text,
                state_actor_text,
                state_enemy_text,
                state_already_text,
                rom_enemies,
                rom_skills,
                actions,
                border_tiles: border_tiles.len(),
                border_colors: border_colors.len(),
            },
        )
    }
}

/// What the first half wrote that the second names.
struct ItemTexts<'a> {
    param_text: Vec<i64>,
    slot_text: Vec<i64>,
    actor_text: HashMap<i64, i64>,
    /// Each rename's text, in the order `OP_CHANGE_NAME` counts them.
    name_text: Vec<i64>,
    shop_text: i64,
    owned_text: i64,
    carried_text: i64,
    currency_text: i64,
    battle_text: i64,
    revived_text: i64,
    dead_text: i64,
    victory2_text: i64,
    victory_lines: usize,
    enemy_text: HashMap<i64, i64>,
    skill_text: HashMap<i64, i64>,
    skill_desc_text: HashMap<i64, i64>,
    item_desc_battle: Vec<i64>,
    whole_skill_text: HashMap<i64, i64>,
    skill_msg1_text: HashMap<i64, i64>,
    skill_msg2_text: HashMap<i64, i64>,
    /// Per actor, its command window's rows, top to bottom: their texts,
    /// and what each does as an index of `BA_COMMANDS`.
    command_text: HashMap<i64, Vec<i64>>,
    command_kind: HashMap<i64, Vec<i64>>,
    state_affected_text: Vec<i64>,
    state_recovery_text: Vec<i64>,
    state_actor_text: Vec<i64>,
    state_enemy_text: Vec<i64>,
    state_already_text: Vec<i64>,
    rom_enemies: Vec<i64>,
    rom_skills: Vec<i64>,
    actions: &'a BTreeMap<i32, Vec<(i64, Option<i32>, bool)>>,
    border_tiles: usize,
    border_colors: usize,
}

impl Rest<'_> {
    /// What raises the text of the pause menu's rows: `menu_line_offsets`,
    /// the tilemap rows with each column's scroll, one per line after the
    /// first; and `menu_line_hdma`, BG3's vertical scroll per stretch of
    /// lines, which picks the row. See `MENU_LINE_STEP` in
    /// `rm2k-snes-screens` and `menu_lines.s` in the runtime.
    fn menu_lines(&self, out: &mut Inc, t: &Geometry) {
        let cell = CELL;
        let (step, lines) = (t.n("MENU_LINE_STEP"), t.n("MENU_CELL_LINES"));
        let raised = |line: i64| line * (t.n("LINE") - step);
        let blank_row = t.n("MENU_OFFSETS_ROW");
        // In mode 2 the PPU takes a column's vertical scroll, instead of
        // BG2VOFS, from the word of the column before it: the leftmost
        // column cannot have one. Bit 14 is "for BG2". The PPU shows line
        // vofs + 1 on the first one.
        const FOR_BG2: i64 = 0x4000;
        let first = t.n("MENU_NAME_COL") - 1;
        out.words(
            "menu_line_offsets",
            (1..lines).flat_map(|line| {
                (0..32).map(move |col| {
                    if (first..31).contains(&col) {
                        FOR_BG2 | (raised(line) - 1)
                    } else {
                        0
                    }
                })
            }),
        );
        out.constant(
            "MENU_LINE_OFFSETS_VRAM",
            i64::from(SLOT_MAP) + (blank_row + 2) * 32,
        );
        // BG3's scroll says which row has the horizontal scrolls and, the
        // next one, the vertical ones. So line `n`'s are the row of the
        // line before it, whose words are vertical scrolls under 8, no
        // horizontal one: that takes whole cells.
        let mut table = Vec::new();
        let mut stretch = |at: &mut i64, end: i64, line: i64| {
            let scroll = (blank_row + line) * cell;
            table.extend([end - *at, scroll & 0xFF, scroll >> 8]);
            *at = end;
        };
        let row = t.n("MENU_LIST_ROWS") * cell;
        let mut at = 0;
        for n in 0..t.n("MENU_SHOWN") {
            // A line's first two rows, blank, are what the raise skips.
            for line in 0..lines - 1 {
                stretch(&mut at, n * row + (line + 1) * step + t.n("GLYPH_DY"), line);
            }
            // The last one until its row's blank lines are over.
            stretch(&mut at, (n + 1) * row - raised(lines - 1), lines - 1);
        }
        stretch(&mut at, (blank_row + 1) * cell, 0);
        table.push(0);
        out.bytes("menu_line_hdma", table);
    }

    /// The party's conditions where the menu's rows and the skills screen
    /// say "Normal" —`menu_state_paint` and `sk_status`—, from the screens
    /// stage's `states`: by LDB number from 0, each name in ASCII padded to
    /// `STATE_NAME_W` letters —at least the cells it may take, so that
    /// `tl_strip` reads as many letters as fit— and its length, and its
    /// ink; per ink, the palette entry of each glyph row, the cells'
    /// palette and the colour the skills screen uploads.
    fn menu_states(
        &self,
        out: &mut Inc,
        t: &Geometry,
        states: &rm2k_snes_screens::answer::States,
    ) -> Result<()> {
        let names = &states.names;
        let cols = t.n("MENU_STATE_COLS") as usize;
        let width = names
            .iter()
            .map(|n| n.chars().count())
            .max()
            .unwrap_or(0)
            .max(cols);
        if width > 255 {
            return Err(Bad::new("a condition's name does not fit in a byte"));
        }
        let mut padded: Vec<u8> = Vec::new();
        for name in names {
            padded.extend(format!("{name:<width$}").bytes());
        }
        let inks = &states.inks;
        let mut rows = Vec::new();
        let mut attr = Vec::new();
        let mut cgram = Vec::new();
        for ink in inks {
            rows.extend(&ink.rows);
            // And the shadow's entry in the ink's palette.
            rows.push(if ink.palette == 0 {
                states.shadow
            } else {
                states.gray_shadow
            });
            attr.push(i64::from(ink.palette) << 10);
            cgram.extend(ink.cgram.iter().map(|&w| i64::from(w)));
        }
        out.line("; The party's conditions, where the rows say Normal.");
        out.constant(
            "MENU_STATE_OFS",
            t.n("MENU_LEVEL_ROW") * 32 + t.n("MENU_STATE_COL") - t.n("MENU_ACTOR_COL"),
        );
        out.constant("MENU_STATE_COLS", cols);
        out.constant("SLOT_SHADOW", states.shadow);
        out.constant("SLOT_GRAY_SHADOW", states.gray_shadow);
        out.constant("STATE_NAMES_N", names.len());
        out.constant("STATE_NAME_W", width);
        out.constant("STATE_INKS_N", inks.len());
        t.consts(out, &["SK_STATE_PALETTE"]);
        out.bytes("state_names", padded.iter());
        out.bytes("state_name_n", names.iter().map(|n| n.chars().count()));
        out.bytes("state_ink", states.ink.iter());
        out.bytes("state_ink_rows", rows);
        out.words("state_ink_attr", hex4(attr));
        out.words("state_ink_cgram", hex4(cgram));
        out.push_str("; The end of the party's conditions.\n");
        Ok(())
    }
}

impl Rest<'_> {
    /// The conditions, one row per LDB number from 0 —which is nobody's—,
    /// outside bank 0: what `battle_states.s` does with them. Every one of
    /// the database's goes, and not only the ones the troop pages give: the
    /// tables are a byte a field, and the bytecode names them by number.
    fn states(&self, out: &mut Inc, x: &ItemTexts, n_actors: i64) -> Result<()> {
        let db = self.db;
        let n = x.state_affected_text.len();
        if n > 256 {
            return Err(Bad::new(format!(
                "{} conditions do not fit in OP_MONSTER_STATE's byte",
                n - 1
            )));
        }
        let per = |f: &dyn Fn(&ditto::schema::State) -> i64| -> Vec<i64> {
            (0..n)
                .map(|k| {
                    db.states
                        .get(&(k as i32))
                        .map_or(0, |st| f(st).clamp(0, 255))
                })
                .collect()
        };
        out.constant("STATES_N", n);
        out.bytes("state_priority", per(&|st| st.priority.into()));
        out.bytes("state_restrict", per(&|st| st.restriction.to_i32().into()));
        out.bytes("state_hold", per(&|st| st.hold_turn.into()));
        out.bytes("state_auto", per(&|st| st.auto_release_prob.into()));
        out.bytes("state_damage", per(&|st| st.release_by_damage.into()));
        out.bytes("state_hit", per(&|st| st.reduce_hit_ratio.into()));
        // Which parameters it halves, one bit each in the order of
        // `BA_ATK`, `BA_DEF`, `BA_SPI`, `BA_AGI`.
        out.bytes(
            "state_halves",
            per(&|st| {
                i64::from(st.affect_attack)
                    | i64::from(st.affect_defense) << 1
                    | i64::from(st.affect_spirit) << 2
                    | i64::from(st.affect_agility) << 3
            }),
        );
        // Whether the battle's end takes it away from an actor:
        // `State::RemoveAllBattle`, which keeps only the ones that persist
        // —`type` 1— and never wear off on their own —`auto_release_prob`
        // 0—.
        out.bytes(
            "state_end",
            per(&|st| i64::from(st.r#type.to_i32() != 1 || st.auto_release_prob > 0)),
        );
        // What it does to its holder on the map, `Game_Party::
        // ApplyStateDamage`: four words per condition —every how many of
        // the party's steps and how many HP, then the same for SP—, the
        // amount signed, negative a loss. Zero steps, zero amount or
        // `ChangeType_nothing` is nothing, and both come out 0.
        let map_change = |steps: i32, val: i32, kind: i32| -> [i64; 2] {
            if steps <= 0 || val <= 0 || kind == 2 {
                [0, 0]
            } else if kind == 0 {
                [steps.into(), -i64::from(val)]
            } else {
                [steps.into(), val.into()]
            }
        };
        let map: Vec<i64> = (0..n)
            .flat_map(|k| {
                db.states.get(&(k as i32)).map_or([0; 4], |st| {
                    let [hs, hv] = map_change(
                        st.hp_change_map_steps,
                        st.hp_change_map_val,
                        st.hp_change_type.to_i32(),
                    );
                    let [ss, sv] = map_change(
                        st.sp_change_map_steps,
                        st.sp_change_map_val,
                        st.sp_change_type.to_i32(),
                    );
                    [hs, hv, ss, sv]
                })
            })
            .map(|v| v & 0xFFFF)
            .collect();
        out.words("state_map", map);
        // And what it does each time its holder acts in battle,
        // `ApplyConditions`: four words per condition —the HP's
        // `hp_change_val` and `hp_change_max`, a percentage of the maximum,
        // and the same with SP—, both 0 with `ChangeType_nothing`; and per
        // condition whether each is a loss, bit 0 the HP's and bit 1 the
        // SP's.
        let turn_change = |kind: i32, val: i32, pct: i32| -> [i64; 2] {
            if kind == 2 {
                [0, 0]
            } else {
                [val.clamp(0, 0x7FFF).into(), pct.clamp(0, 100).into()]
            }
        };
        let turn: Vec<i64> = (0..n)
            .flat_map(|k| {
                db.states.get(&(k as i32)).map_or([0; 4], |st| {
                    let [hv, hp] = turn_change(
                        st.hp_change_type.to_i32(),
                        st.hp_change_val,
                        st.hp_change_max,
                    );
                    let [sv, sp] = turn_change(
                        st.sp_change_type.to_i32(),
                        st.sp_change_val,
                        st.sp_change_max,
                    );
                    [hv, hp, sv, sp]
                })
            })
            .collect();
        out.words("state_turn", turn);
        out.bytes(
            "state_turn_loss",
            per(&|st| {
                i64::from(st.hp_change_type.to_i32() == 0)
                    | i64::from(st.sp_change_type.to_i32() == 0) << 1
            }),
        );
        self.state_odds(out, x, n_actors)?;
        out.words("state_affected", x.state_affected_text.iter());
        out.words("state_recovery", x.state_recovery_text.iter());
        out.words("state_actor", x.state_actor_text.iter());
        out.words("state_enemy", x.state_enemy_text.iter());
        out.words("state_already", x.state_already_text.iter());
        Ok(())
    }
}

impl Rest<'_> {
    /// What a skill or a weapon gives, and the odds it takes hold:
    /// `battle_states.s`'s `ba_st_skill`, and `rm2k-snes-battle`'s
    /// `states` for the model.
    ///
    /// * `st_lists`: lists of conditions by number, each ended by a 0, the
    ///   first one empty. `skill_st_at` gives each skill the byte where its
    ///   `state_effects` start —0, none—, and `item_st_at` each item its
    ///   `state_set`'s: what an equipment gives or guards from, and what a
    ///   medicine removes.
    /// * `item_st_pct`: an armor's `100 - state_chance`, what it leaves of
    ///   the odds of what it lists; a weapon's `state_chance` with bit 7.
    /// * `st_used`: per condition, its column in the ranks —only the ones a
    ///   skill or a weapon gives have one—, or $FF.
    /// * `st_rate`: per column, its five rates, `A` to `E`.
    /// * `st_ranks`: rows of `ST_USED_N` ranks, one per actor —its own,
    ///   before its armor— and then one per enemy, in `enemy_*` order: the
    ///   enemy `k`'s row is `ACTORS_N + k`.
    fn state_odds(&self, out: &mut Inc, x: &ItemTexts, n_actors: i64) -> Result<()> {
        use rm2k_snes_battle::states as st;
        let (r, db) = (self.r, self.db);
        let mut lists: Vec<i64> = vec![0];
        let mut at_of: HashMap<Vec<i64>, i64> = HashMap::new();
        let mut used = BTreeSet::new();
        let mut place = |ids: Vec<i64>, lists: &mut Vec<i64>| -> i64 {
            if ids.is_empty() {
                return 0;
            }
            if let Some(&at) = at_of.get(&ids) {
                return at;
            }
            let at = lists.len() as i64;
            lists.extend(&ids);
            lists.push(0);
            at_of.insert(ids, at);
            at
        };
        let n_states = db.states.keys().max().copied().unwrap_or(0) as i64;
        let fits = |ids: &[i64]| -> Result<()> {
            match ids.iter().find(|&&id| id > n_states || id > 255) {
                Some(id) => Err(Bad::new(format!(
                    "condition {id} is given, and the database has {n_states}"
                ))),
                None => Ok(()),
            }
        };
        let mut skill_at = Vec::new();
        for &h in &x.rom_skills {
            let ids = st::of_skill(&db.skill(h as i32).map_err(bad)?.state_effects);
            fits(&ids)?;
            if rm2k_snes_battle::db::targets_enemies(db.skill(h as i32).map_err(bad)?) {
                used.extend(ids.iter().copied());
            }
            skill_at.push(place(ids, &mut lists));
        }
        let mut item_at = Vec::new();
        let mut item_pct = Vec::new();
        for &n in &r.items {
            let it = db.item(n as i32).map_err(bad)?;
            let kind = it.r#type.to_i32();
            let weapon = kind == rm2k_snes_battle::db::ITEM_WEAPON;
            let armor = (2..=5).contains(&kind);
            // A medicine's are the ones it removes, without the dead one,
            // which is `MED_RAISES`: see `act_st_cure` in party_states.s.
            let medicine = kind == rm2k_snes_battle::db::ITEM_MEDICINE;
            let ids = if weapon || armor {
                st::of_skill(&it.state_set)
            } else if medicine {
                let mut ids = st::of_skill(&it.state_set);
                ids.retain(|&id| id != 1);
                ids
            } else {
                Vec::new()
            };
            fits(&ids)?;
            let chance = i64::from(it.state_chance).clamp(0, 100);
            if weapon {
                used.extend(ids.iter().copied());
                item_pct.push(chance | 0x80);
            } else {
                item_pct.push(100 - chance);
            }
            item_at.push(place(ids, &mut lists));
        }
        if lists.len() > 0x10000 {
            return Err(Bad::new("the conditions' lists don't fit in a bank"));
        }
        let used: Vec<i64> = used.into_iter().filter(|&id| id >= 1).collect();
        if used.len() > 255 {
            return Err(Bad::new(format!("{} conditions given", used.len())));
        }
        out.constant("ST_USED_N", used.len());
        out.bytes("st_lists", lists);
        out.words("skill_st_at", skill_at);
        out.words("item_st_at", item_at);
        out.bytes("item_st_pct", item_pct);
        let states_n = x.state_affected_text.len() as i64;
        out.bytes(
            "st_used",
            (0..states_n).map(|id| {
                used.iter()
                    .position(|&u| u == id)
                    .map_or(0xFF, |k| k as i64)
            }),
        );
        let rates: Vec<i64> = used
            .iter()
            .flat_map(|&id| (0..5).map(move |rank| st::rate(db, id, rank).clamp(0, 100)))
            .collect();
        out.bytes("st_rate", rates);
        let mut ranks = Vec::new();
        for a in 0..n_actors {
            for &id in &used {
                ranks.push(match db.actors.get(&(a as i32)) {
                    Some(_) => st::actor_rank(db, a as i32, id).map_err(bad)?,
                    None => st::ACTOR_RANK,
                });
            }
        }
        for &e in &x.rom_enemies {
            for &id in &used {
                ranks.push(st::enemy_rank(db, e as i32, id).map_err(bad)?);
            }
        }
        if ranks.len() > 0x10000 {
            return Err(Bad::new("the condition ranks don't fit in a bank"));
        }
        out.bytes("st_ranks", ranks);
        Ok(())
    }
}

fn bad(b: rm2k_snes_battle::Bad) -> Bad {
    Bad::new(b.message().to_string())
}

impl Rest<'_> {
    fn items_and_battle(&self, out: &mut Inc, texts: &mut Texts, x: ItemTexts) -> Result<()> {
        let (r, db, t) = (self.r, self.db, self.t);
        let cell = CELL;
        let items = &r.items;
        // A `k` is a word, and the runtime indexes the tables with it in a
        // sixteen-bit X: the widest one, `item_up`, at `12k`. RM2k's editor
        // stops at 5000 items, below this.
        if items.len() * 12 > 0x10000 {
            return Err(Bad::new(format!(
                "{} items: `item_up` is indexed by 12k in sixteen bits",
                items.len()
            )));
        }
        let item = |n: i64| db.item(n as i32).map_err(bad);
        let k_of: HashMap<i64, usize> = items.iter().enumerate().map(|(k, &n)| (n, k)).collect();
        out.constant("ITEMS_ROM", items.len());
        out.constant("ITEMS_CGRAM_N", t.n("ITEM_UP") * MENU_CGRAM as i64);
        t.consts(
            out,
            &[
                "ITEM_ROWS",
                "ITEM_CURSOR_COL",
                "ITEM_NAME_COL",
                "ITEM_DIGITS_COL",
            ],
        );
        out.constant("ITEM_LIST_POS", t.n("ITEM_LIST_Y").div_euclid(cell) * 64);
        t.consts(out, &["ITEM_FIRST_CHAR", "SCR_TEXT_X", "SCR_TEXT_Y"]);
        out.constant(
            "ITEM_BORDER_VRAM",
            hex(
                4,
                i64::from(SLOT_VRAM) + self.screens.items_border_first as i64 * 32,
            ),
        );
        out.constant("ITEM_BORDER_TILES", x.border_tiles);
        out.constant("ITEM_BORDER_MAP", hex(4, t.n("ITEM_BORDER_MAP")));
        t.consts(out, &["ITEM_BORDER_CGRAM"]);
        out.constant("ITEM_BORDER_COLORS", x.border_colors);
        out.constant("ITEM_BORDER_ROWS", ROWS);
        out.constant("ITEM_BORDER_LIST", t.n("ITEM_LIST_Y").div_euclid(cell));
        out.constant("ITEM_TEXT_MORE", t.n("ITEM_MORE_PAIRS"));
        // The item tables go outside bank 0, read with `lda f:item_k, x`:
        // they grow with every item the maps bring. `item_k` is a word per
        // RM2k number, $FFFF for one the cartridge does not carry: ABL's
        // whole game carries 264 items, and until 2026-10-15 it was a byte.
        out.push_str(".segment \"RODATA\"\n");
        out.words(
            "item_k",
            (0..db.items_n() as i64).map(|n| k_of.get(&n).map_or(0xFFFF, |&k| k as i64)),
        );
        out.words("item_id", items.iter());
        // Whether it goes in white and does something on the map, whether
        // it opens the actor choice, and whether it is a two-handed weapon.
        // Whether using it spends it is `item_uses`'s, below.
        let flags: HashMap<i64, (bool, bool)> = self
            .screens
            .texts
            .items
            .iter()
            .map(|i| (i.number.into(), (i.usable, i.needs_actor)))
            .collect();
        let mut uses = Vec::new();
        for &n in items {
            let (usable, needs) = flags
                .get(&n)
                .copied()
                .ok_or_else(|| Bad::new(format!("item {n} has no text")))?;
            let it = item(n)?;
            // And whether it spares its wearer a terrain's damage: only an
            // armor, which is what `PreventsTerrainDamage` walks —its
            // `ForEachEquipment<false, true>`—. See runtime/terrain_steps.s.
            let armor = (ITEM_SHIELD..=ITEM_ACCESSORY).contains(&it.r#type.to_i32());
            uses.push(
                i64::from(usable)
                    | if needs { 4 } else { 0 }
                    | if it.two_handed { 8 } else { 0 }
                    | if armor && it.no_terrain_damage {
                        ITEM_USE_NO_TERRAIN_DAMAGE
                    } else {
                        0
                    },
            );
        }
        out.bytes("item_use", uses);
        out.constant(
            "ITEM_USE_NO_TERRAIN_DAMAGE",
            hex(2, ITEM_USE_NO_TERRAIN_DAMAGE),
        );
        // Each terrain's HP per step, by its id, signed: `damage` of the
        // database, which `terrain_step` takes from every actor as the
        // hero begins a step onto it. Id 0 is no terrain, and a hole in the
        // ids is a terrain that hurts nobody.
        let top = db.terrains.keys().copied().max().unwrap_or(0).max(0);
        let damage: Vec<i64> = (0..=top)
            .map(|id| {
                db.terrains
                    .get(&id)
                    .map_or(0, |t| i64::from(t.damage) & 0xFFFF)
            })
            .collect();
        out.constant("TERRAINS_N", damage.len());
        out.words("terrain_damage", damage);
        // And what each adds to the steps to a battle: its `encounter_rate`,
        // which `encounter_step` adds to the accumulated rate, and the same
        // rate as the factor in 1/256 it multiplies the chance by —see
        // `factor` in `rm2k-snes-battle`—. A hole in the ids is worth 100,
        // liblcf's default.
        let rate: Vec<i64> = (0..=top)
            .map(|id| {
                db.terrains
                    .get(&id)
                    .map_or(100, |t| i64::from(t.encounter_rate).clamp(0, 0xFFFF))
            })
            .collect();
        let factor: Vec<i64> = rate.iter().map(|&r| encounters::factor(r)).collect();
        out.words("terrain_encounter_rate", rate);
        out.words("terrain_encounter_factor", factor);
        // And how much of a character standing on it is half hidden, its
        // `bush_depth`: 0 none, 1 a third, 2 half, 3 all. See `bush_oam` in
        // runtime/terrain_steps.s.
        let bush: Vec<i64> = (0..=top)
            .map(|id| {
                db.terrains
                    .get(&id)
                    .map_or(0, |t| i64::from(t.bush_depth.to_i32()).clamp(0, 3))
            })
            .collect();
        out.bytes("terrain_bush", bush);
        // The skill a special item casts from the items screen, by its RM2k
        // number, 0 for none: the battle stage's `item_map_skill`.
        let map_skills: Vec<i64> = self
            .model
            .item_map_skill
            .iter()
            .map(|&h| h.into())
            .collect();
        if map_skills.len() != items.len() {
            return Err(Bad::new(
                "the battle's `item_map_skill` and the items are not the same list",
            ));
        }
        // A special item whose skill is a switch one goes down the switch
        // items' path on the map —the screens stage gives it no actor
        // choice—, so its switch is the skill's: `Scene_Item` turns on
        // `skill->switch_id` and spends the item, as for a switch item.
        let switch_of = |n: i64, h: i64| -> Result<i64> {
            let own = item(n)?.switch_id.into();
            Ok(match db.skills.get(&(h as i32)) {
                Some(s) if s.r#type == ditto::schema::SkillType::Switch => s.switch_id.into(),
                _ => own,
            })
        };
        out.words(
            "item_switch",
            items
                .iter()
                .zip(&map_skills)
                .map(|(&n, &h)| switch_of(n, h))
                .collect::<Result<Vec<_>>>()?,
        );
        // What each item does in a battle: who can use it —the battle
        // stage's rule, `item_in_battle`— and how much it heals.
        let item_battle: Vec<i64> = self.model.item_battle.iter().map(|&b| b.into()).collect();
        out.bytes("item_battle", item_battle);
        // The skill a special item casts, as its place in the cartridge's
        // skill rows —`skill_*`—, or $FF for every other item: see
        // `ba_items_list` in battle_items.s. The model puts that skill in
        // `skills`.
        let rom_skills: Vec<i64> = self.model.skills.iter().map(|&h| h.into()).collect();
        let place_of = |h: i64, where_: &str| -> Result<i64> {
            if h == 0 {
                return Ok(0xFF);
            }
            Ok(rom_skills.iter().position(|&s| s == h).ok_or_else(|| {
                Bad::new(format!(
                    "an item casts skill {h}{where_}, which the cartridge does not carry"
                ))
            })? as i64)
        };
        let item_skill = self
            .model
            .item_skill
            .iter()
            .map(|&h| place_of(h.into(), ""))
            .collect::<Result<Vec<_>>>()?;
        if item_skill.len() != items.len() {
            return Err(Bad::new(
                "the battle's `item_skill` and the items are not the same list",
            ));
        }
        out.bytes("item_skill", item_skill);
        // And the one it casts from the items screen, the same way: see
        // `item_cast_use` in item_skills.s.
        let item_map_skill = map_skills
            .iter()
            .map(|&h| place_of(h, " on the map"))
            .collect::<Result<Vec<_>>>()?;
        out.bytes("item_map_skill", item_map_skill);
        out.words("ba_item_desc", x.item_desc_battle.iter().copied());
        let per_item = |f: &dyn Fn(&ditto::schema::Item) -> i64| -> Result<Vec<i64>> {
            items.iter().map(|&n| item(n).map(f)).collect()
        };
        out.bytes("item_heal_rate", per_item(&|i| i.recover_hp_rate.into())?);
        out.words(
            "item_heal_hp",
            per_item(&|i| i64::from(i.recover_hp).min(0xFFFF))?,
        );
        out.bytes(
            "item_heal_sp_rate",
            per_item(&|i| i.recover_sp_rate.into())?,
        );
        out.words(
            "item_heal_sp",
            per_item(&|i| i64::from(i.recover_sp).min(0xFFFF))?,
        );
        // The `MED_*` bits of the runtime —`entire_party` is `MED_PARTY`, which
        // only the menu reads—. A material is only what it is
        // —the editor keeps the fields of the type it had before, and RM2k
        // reads none of them for one—.
        out.bytes(
            "item_medicine",
            per_item(&|i| {
                if i.r#type.to_i32() == rm2k_snes_battle::db::ITEM_MATERIAL {
                    return 8;
                }
                i64::from(i.ko_only)
                    | if i.state_set.first() == Some(&true) {
                        2
                    } else {
                        0
                    }
                    | if i.entire_party { 4 } else { 0 }
            })?,
        );
        // How many uses spend one of the item, `uses`, which the runtime
        // counts per item in `FAR_ITEM_USAGE` —`item_spend`—: The Book of
        // Three's bags of five shells. Zero is never spent, and so are the
        // normal items and the equipment, whatever their `uses` says:
        // `Game_Party::ConsumeItemUse` returns before looking at it for
        // them. The editor stops at 99, so it is a byte.
        out.bytes(
            "item_uses",
            per_item(&|i| {
                if i.r#type.to_i32() < rm2k_snes_battle::db::ITEM_MEDICINE {
                    0
                } else {
                    i64::from(i.uses).clamp(0, 255)
                }
            })?,
        );
        // What a material adds to an actor for good, six words per item in
        // the order of the runtime's `level_param`: maximum HP, maximum SP,
        // attack, defense, spirit and agility. Zero for every other type.
        let mut up = Vec::new();
        for &n in items {
            let it = item(n)?;
            let material = it.r#type.to_i32() == rm2k_snes_battle::db::ITEM_MATERIAL;
            for points in [
                it.max_hp_points,
                it.max_sp_points,
                it.atk_points2,
                it.def_points2,
                it.spi_points2,
                it.agi_points2,
            ] {
                up.push(if material {
                    i64::from(points) & 0xFFFF
                } else {
                    0
                });
            }
        }
        out.words("item_up", up);
        // The four text tables outside bank 0, like the ones above. After
        // the cartridge's texts, the names the player types, which are in
        // RAM: see `typed_texts`.
        let mut entries: Vec<(String, usize)> = texts
            .offsets
            .iter()
            .map(|(ofs, n)| (format!("(item_texts + {ofs})"), *n))
            .collect();
        if !r.typed.is_empty() {
            out.constant("TYPED_TXT", entries.len());
            entries.extend(name_screen::typed_texts(r.typed.len()));
        }
        for (field, prefix) in [("lo", "<"), ("hi", ">"), ("bk", "^")] {
            let entries = entries.iter().map(|(at, _)| format!("{prefix}{at}"));
            out.bytes(format!("item_txt_{field}"), or_zero(entries.collect()));
        }
        out.bytes("item_txt_n", entries.iter().map(|(_, n)| *n));
        // --- the equipment: per item its type, what it adds and who can
        // equip it; per actor its parameters and initial equipment.
        let n_actors = db
            .actors
            .keys()
            .copied()
            .max()
            .map_or(0, |m| i64::from(m) + 1);
        let pos = |row: i64, col: i64| row * 64 + col * 2;
        out.bytes("item_type", per_item(&|i| i.r#type.to_i32().into())?);
        let mut points = Vec::new();
        for &n in items {
            points.extend(rules::points(item(n)?).map(|p| p & 0xFFFF));
        }
        out.words("item_points", points);
        out.bytes(
            "item_sp",
            per_item(&|i| {
                if i.r#type.to_i32() == rm2k_snes_battle::db::ITEM_WEAPON {
                    i.sp_cost.into()
                } else {
                    0
                }
            })?,
        );
        let mut equippable = Vec::new();
        for &n in items {
            let it = item(n)?;
            for byte in 0..8 {
                let mut bits = 0;
                for b in 0..8 {
                    let actor = 8 * byte + b + 1;
                    let can = it
                        .actor_set
                        .get(actor as usize - 1)
                        .copied()
                        .unwrap_or(true);
                    if actor < n_actors && can {
                        bits |= 1 << b;
                    }
                }
                equippable.push(bits);
            }
        }
        out.bytes("item_actors", equippable);
        out.push_str(".segment \"RODATA\"\n");
        let actor = |a: i64| db.actors.get(&(a as i32));
        let param = |a: i64, which: &str| -> Result<i64> {
            match actor(a) {
                Some(x) => Ok(rules::param_of(x, which, None).map_err(bad)?),
                None => Ok(0),
            }
        };
        let mut params = Vec::new();
        for a in 0..n_actors {
            for which in ["attack", "defense", "spirit", "agility"] {
                params.push(param(a, which)? & 0xFFFF);
            }
        }
        out.words("actor_params", params);
        // An actor's critical hit is its own `1 / critical_hit_chance` plus
        // its best weapon's bonus, added in floating point: see
        // `critical_percent` in `rm2k-snes-battle`. So the console does not
        // add them —it would get 4 where RM2k gets 3— but looks the result
        // up: each actor has a row of `crit_table`, one per different own
        // part, and each weapon a column, one per different bonus. The
        // columns go by bonus, lowest first and 0 for no weapon, so the
        // best of two weapons is the higher column. See `ba_crit_of`.
        let own = |a: i64| actor(a).and_then(rules::actor_critical_own);
        let mut owns: Vec<Option<i32>> = (0..n_actors).map(own).collect();
        owns.sort();
        owns.dedup();
        let crit_bonus = |i: &ditto::schema::Item| {
            if i.r#type.to_i32() == rm2k_snes_battle::db::ITEM_WEAPON {
                i.critical_hit
            } else {
                0
            }
        };
        let mut bonuses = vec![0];
        for &n in items {
            bonuses.push(crit_bonus(item(n)?));
        }
        bonuses.sort();
        bonuses.dedup();
        let column = |b: i32| bonuses.iter().position(|&x| x == b).unwrap_or(0) as i64;
        out.bytes("item_crit_k", per_item(&|i| column(crit_bonus(i)))?);
        let row = |a: i64| owns.iter().position(|&o| o == own(a)).unwrap_or(0) * bonuses.len();
        out.words("actor_crit_row", (0..n_actors).map(|a| row(a) as i64));
        let mut table = Vec::new();
        for &o in &owns {
            for &b in &bonuses {
                table.push(rules::critical_percent(o, b).clamp(0, 255));
            }
        }
        out.bytes("crit_table", table);
        let mut initial = Vec::new();
        for a in 0..n_actors {
            match actor(a) {
                Some(x) => initial.extend(rules::initial_equipment(x).into_iter().map(i64::from)),
                None => initial.extend([0; EQUIPMENT_SLOTS]),
            }
        }
        out.words("equipment_initial", initial);
        out.push_str("\n.segment \"TABLES\"\n");
        out.words_unplaced(
            "actor_txt",
            hex4((0..n_actors).map(|a| x.actor_text.get(&a).copied().unwrap_or(0xFFFF))),
        );
        // And each rename's, which `actor_name_txt` takes instead when the
        // actor carries it: see the runtime's `actor_names.s`.
        out.words_unplaced("name_txt", hex4(x.name_text.iter().copied()));
        let eq_params: Vec<i64> = list(t.v("EQ_PARAMS"))?
            .iter()
            .map(|p| {
                let p = ints(p)?;
                Ok(pos(p[0], p[1]))
            })
            .collect::<Result<_>>()?;
        out.words_unplaced("eq_param_pos", eq_params);
        out.push_str(".segment \"RODATA\"\n");
        out.words("item_price", per_item(&|i| i.price.into())?);
        out.push_str(".segment \"TABLES\"\n");
        out.constant("TI_TEXT", x.shop_text);
        out.constant("TI_TEXT_HAVE", x.owned_text);
        out.constant("TI_TEXT_CARRIED", x.carried_text);
        out.constant("TI_TEXT_CURRENCY", x.currency_text);
        t.consts(out, &["TI_SECOND"]);
        out.constant(
            "TI_MAIN_MSG_POS",
            pos(t.n("TI_MAIN_MSG_ROW"), t.n("ITEM_DESC_COL")),
        );
        out.constant("TI_MSG_POS", pos(t.n("TI_MSG_ROW"), t.n("ITEM_DESC_COL")));
        out.constant(
            "TI_COMMAND_POS0",
            pos(t.n("TI_MAIN_MSG_ROW") + 2, t.n("TI_COMMAND_COL")),
        );
        // The money's last digit; the currency goes in the next cell. The
        // screens place both by the term's width: `ti_currency_col`.
        let last_digit = t.n("TI_CURRENCY_COL") - 1;
        out.constant("TI_GOLD_POS", pos(t.n("TI_GOLD_ROW"), last_digit));
        out.constant(
            "TI_HAVE_POS",
            pos(t.n("TI_OWNED_ROW"), t.n("TI_STATUS_COL")),
        );
        out.constant(
            "TI_HAVE_NUM",
            pos(t.n("TI_OWNED_ROW"), t.n("TI_STATUS_NUM")),
        );
        out.constant(
            "TI_CARRIED_POS",
            pos(t.n("TI_CARRIED_ROW"), t.n("TI_STATUS_COL")),
        );
        out.constant(
            "TI_CARRIED_NUM",
            pos(t.n("TI_CARRIED_ROW"), t.n("TI_STATUS_NUM")),
        );
        out.constant("TI_LIST_POS0", pos(t.n("TI_LIST_ROW0"), 0));
        t.consts(out, &["TI_LIST_ROWS_BUY", "TI_LIST_ROWS_SALE"]);
        out.constant("TI_NAME", t.n("TI_LIST_COL") * 2);
        out.constant("TI_PRICE", t.n("TI_PRICE_COL") * 2);
        out.constant("TI_COUNT_POS", pos(t.n("TI_COUNT_ROW"), t.n("TI_LIST_COL")));
        out.constant(
            "TI_COUNT_X_POS",
            pos(t.n("TI_COUNT_ROW"), t.n("TI_COUNT_X_COL")),
        );
        out.constant(
            "TI_COUNT_NUM_POS",
            pos(t.n("TI_COUNT_ROW"), t.n("TI_COUNT_COL")),
        );
        out.constant("TI_TOTAL_POS", pos(t.n("TI_TOTAL_ROW"), last_digit));
        out.constant("TI_RED", t.n("ITEM_RED"));
        // `eq_bar` counts the slots' rows and the list's from the same one.
        if t.n("EQ_LIST_ROW0") != t.n("EQ_SLOT_ROW0") {
            return Err(Bad::new(format!(
                "the equipment list starts at row {} and the slots at {}",
                t.n("EQ_LIST_ROW0"),
                t.n("EQ_SLOT_ROW0")
            )));
        }
        out.constant("ACTORS_N", n_actors);
        out.constant("SLOTS_EQUIPMENT", EQUIPMENT_SLOTS);
        out.constant("EQ_TEXT_PARAM", x.param_text[0]);
        out.constant("EQ_TEXT_SLOT", x.slot_text[0]);
        out.constant(
            "EQ_ACTOR_POS",
            pos(t.n("EQ_ACTOR_ROW"), t.n("EQ_ACTOR_COL")),
        );
        out.constant("EQ_BAR_ROW0", t.n("EQ_SLOT_ROW0"));
        out.constant("EQ_BORDER_TEXT", t.n("EQ_SLOT_ROW0"));
        out.constant(
            "EQ_BORDER_TEXT_N",
            (EQUIPMENT_SLOTS as i64).max(t.n("EQ_LIST_ROWS")) * 2,
        );
        out.constant("EQ_PARAM_VALUE", t.n("EQ_PARAM_VALUE") * 2);
        out.constant("EQ_PARAM_ARROW", t.n("EQ_PARAM_ARROW") * 2);
        out.constant("EQ_SLOT_POS0", pos(t.n("EQ_SLOT_ROW0"), 0));
        out.constant("EQ_SLOT_TERM", t.n("EQ_SLOT_TERM_COL") * 2);
        out.constant("EQ_SLOT_NAME", t.n("EQ_SLOT_NAME_COL") * 2);
        out.constant("EQ_SLOT_WIDTH", t.n("EQ_SLOT_NAME_WIDTH"));
        out.constant("EQ_LIST_POS0", pos(t.n("EQ_LIST_ROW0"), 0));
        t.consts(out, &["EQ_LIST_ROWS"]);
        out.constant("EQ_LIST_NAME", t.n("EQ_LIST_NAME_COL") * 2);
        out.constant("SCR_TWO_POINTS", t.n("ITEM_COLON_COL") * 2);
        out.constant(
            "SCR_DESC_POS",
            pos(t.n("ITEM_DESC_Y").div_euclid(cell), t.n("ITEM_DESC_COL")),
        );
        // --- the battle: each actor's max HP and SP at its level.
        out.push_str(".segment \"RODATA\"\n");
        // `GetBaseMaxHp` clamps to 1 and up: an actor whose database
        // entry has no HP curve starts with 1, as `level_param` gives it.
        let hp: Vec<i64> = (0..n_actors)
            .map(|a| match actor(a) {
                Some(_) => Ok(param(a, "maxhp")?.max(1) & 0xFFFF),
                None => Ok(0),
            })
            .collect::<Result<_>>()?;
        out.words("actor_hpmax", hp);
        let sp: Vec<i64> = (0..n_actors)
            .map(|a| Ok(param(a, "maxsp")? & 0xFFFF))
            .collect::<Result<_>>()?;
        out.words("actor_spmax", sp);
        // And each actor's starting level, one byte: what a `ControlVars`
        // asking for the level of an actor who never fights —no `FAR_EXP`
        // slot— answers. See `actor_stat_other` in the runtime.
        let levels: Vec<i64> = (0..n_actors)
            .map(|a| actor(a).map_or(1, rules::level_of))
            .collect();
        out.bytes("actor_level", levels);
        // `rm2k-snes-battle` leaves the segment in RODATA.
        out.push_str(&r.battle_tables.experience);
        self.skills_and_troops(out, texts, x, n_actors)
    }

    fn skills_and_troops(
        &self,
        out: &mut Inc,
        _texts: &mut Texts,
        x: ItemTexts,
        n_actors: i64,
    ) -> Result<()> {
        let (r, db, bs) = (self.r, self.db, self.bs);
        let rom_skills = &x.rom_skills;
        let skill = |h: i64| db.skill(h as i32).map_err(bad);
        let skill_place: HashMap<i64, usize> = rom_skills
            .iter()
            .enumerate()
            .map(|(k, &h)| (h, k))
            .collect();
        let per_skill = |f: &dyn Fn(&ditto::schema::Skill) -> i64| -> Result<Vec<i64>> {
            rom_skills.iter().map(|&h| skill(h).map(f)).collect()
        };
        let from = |m: &HashMap<i64, i64>| rom_skills.iter().map(|h| m[h]).collect::<Vec<_>>();
        // --- the skills, one row per skill the cartridge carries, outside
        // bank 0 and declared: the battle reads them with `lda f:`.
        out.words("skill_id", rom_skills.iter());
        out.words("skill_txt", from(&x.skill_text));
        out.words("skill_desc", from(&x.skill_desc_text));
        out.words("skill_msg1", from(&x.skill_msg1_text));
        out.words("skill_msg2", from(&x.skill_msg2_text));
        out.words("skill_power", per_skill(&|s| s.power.into())?);
        out.words("skill_switch", per_skill(&|s| s.switch_id.into())?);
        out.bytes("skill_sp", per_skill(&|s| s.sp_cost.into())?);
        out.bytes("skill_type", per_skill(&|s| s.r#type.to_i32().into())?);
        // 1 if the battle lets it be chosen, 0 if its list carries it grey
        // for everyone: `usable_in_battle`, a switch skill for the map.
        out.bytes(
            "skill_in_battle",
            per_skill(&|s| rm2k_snes_battle::rules::usable_in_battle(s).into())?,
        );
        out.bytes("skill_phys", per_skill(&|s| s.physical_rate.into())?);
        out.bytes("skill_mag", per_skill(&|s| s.magical_rate.into())?);
        out.bytes("skill_var", per_skill(&|s| s.variance.into())?);
        out.bytes("skill_hit", per_skill(&|s| s.hit.into())?);
        // Which failure it says when it did nothing, 0 to 3: `skill_failure_a`
        // to `_c` and `dodge`, the order of `RESULT_TERMS`. Since 2026-10-20.
        out.bytes(
            "skill_fail",
            per_skill(&|s| s.failure_message.clamp(0, 3).into())?,
        );
        // What it touches, one bit each in the order `Skill::vExecute` looks
        // at them; bit 6 whether it targets enemies, 7 whether it ignores
        // defense.
        let affects: Vec<i64> = rom_skills
            .iter()
            .map(|&h| {
                let s = skill(h)?;
                Ok(i64::from(s.affect_hp)
                    | i64::from(s.affect_sp) << 1
                    | i64::from(s.affect_attack) << 2
                    | i64::from(s.affect_defense) << 3
                    | i64::from(s.affect_spirit) << 4
                    | i64::from(s.affect_agility) << 5
                    | i64::from(rm2k_snes_battle::db::targets_enemies(s)) << 6
                    | i64::from(s.ignore_defense) << 7)
            })
            .collect::<Result<_>>()?;
        out.bytes("skill_affects", hex2(affects));
        // Whether it shifts its target's rank in the attributes it carries,
        // `affect_attr_defence`: see `ba_attr_shift` in battle_attributes.s.
        // Without an attribute it has nothing to shift.
        out.bytes(
            "skill_shifts",
            per_skill(&|s| {
                i64::from(s.affect_attr_defence && s.attribute_effects.iter().any(|&a| a))
            })?,
        );
        out.bytes("skill_scope", per_skill(&|s| s.scope.to_i32().into())?);
        // What the skills screen needs of each one, from the screens stage:
        // the description's two lines as slices of `skill_desc` —the first's
        // length, and where the second starts and its length— and whether
        // the map can use it. See `skills.rs` in `rm2k-snes-screens`.
        let of = |h: i64| {
            i32::try_from(h)
                .ok()
                .and_then(|h| self.screens.skills.get(&h))
                .ok_or_else(|| Bad::new(format!("the screens have nothing of skill {h}")))
        };
        let mut lines: [Vec<i64>; 3] = Default::default();
        let mut field = Vec::new();
        // And the name the actor choice writes on its line on top, for the
        // ones the map can use: `TARGET_NAME_WIDTH` letters each, in
        // `skill_target_names`, and per skill where its name is there —$FF
        // for the others—. Its own copy, as a medicine's: see
        // `target_name` in the screens stage's `skills.rs`.
        let shown = ScreenGlyphs::of(self.screens);
        let mut target_index = Vec::new();
        let mut target_names: Vec<u8> = Vec::new();
        for &h in rom_skills {
            let row = of(h)?;
            for (v, &n) in lines.iter_mut().zip(&row.lines) {
                v.push(n as i64);
            }
            // Bit 0, the map can use it; bit 1, it raises the fallen, which
            // only a skill the map can use is asked.
            let on_map = row.field;
            field.push(i64::from(on_map) | i64::from(on_map && row.revives) << 1);
            if on_map {
                let width = self.t.n("TARGET_NAME_WIDTH") as usize;
                let k = target_names.len() / width;
                if k >= 0xFF {
                    return Err(Bad::new(
                        "the skills the map can use don't fit in `skill_target_name`",
                    ));
                }
                target_index.push(k as i64);
                target_names.extend(target_name_bytes(&row.target_name, width, &shown)?);
            } else {
                target_index.push(0xFF);
            }
        }
        out.bytes("skill_line1_n", lines[0].iter());
        out.bytes("skill_line2_at", lines[1].iter());
        out.bytes("skill_line2_n", lines[2].iter());
        out.bytes("skill_on_map", field);
        out.bytes("skill_target_name", target_index);
        if target_names.is_empty() {
            target_names.push(b' '); // a label over nothing would be no `.block`
        }
        out.block("skill_target_names", &target_names);
        self.states(out, &x, n_actors)?;
        // The parallel common events, in the order of their numbers, which
        // is the order RM2k runs them in: see `compar_tick` in
        // `common_events.s`. One entry of `COMPAR_ENTRY` bytes each: the
        // byte of the table the switch is in, a word, and its mask —$00 for
        // one without a switch, which runs always—, whether it is pure, and
        // where its body starts. The switch's byte was a byte until
        // 2026-12-15, which held every game to 2048 switches.
        let parallel = &r.parallel_common;
        out.constant("COMPAR_N", parallel.len());
        out.declare("compar_table", 7 * parallel.len().max(1));
        if parallel.is_empty() {
            out.push_str("    .byte 0, 0, 0, 0, 0, 0, 0\n");
        }
        for (switch, n, pure, _) in parallel {
            let byte = switch >> 3;
            let mask = if *switch == 0 { 0 } else { 1 << (switch & 7) };
            out.push_str(&format!(
                "    .word {byte}\n    .byte ${mask:02X}, {}\n",
                u8::from(*pure)
            ));
            out.far(&format!("common_parallel_{n}"));
        }
        for (_, n, _, code) in parallel {
            out.block(format!("common_parallel_{n}"), &crate::hex::decode(code)?);
        }
        // The shared common event bodies, by index, and the automatic ones:
        // see `common_events.s`. A cartridge without them carries the
        // labels anyway, with a dummy entry, so the runtime assembles.
        let empty = crate::request::Commons {
            bodies: vec![],
            autostart: vec![],
            depth: Some(0),
            copies: Default::default(),
        };
        let commons = r.commons.as_ref().unwrap_or(&empty);
        let labels: Vec<String> = commons
            .bodies
            .iter()
            .enumerate()
            .map(|(k, (n, _))| {
                // A copy the maps share is one more body of its common
                // event: see `shared_copies.rs` in rm2k-snes-convert.
                if commons.bodies[..k].iter().any(|(m, _)| m == n) {
                    format!("common_body_{n}_{k}")
                } else {
                    format!("common_body_{n}")
                }
            })
            .collect();
        // A loop of calls has no deepest chain: the ROM's stack skips what
        // does not fit.
        out.constant("COMMON_DEPTH", commons.depth.unwrap_or(0));
        out.words(
            "common_body_lo",
            labels.iter().map(|l| format!(".loword({l})")),
        );
        out.words("common_body_bank", labels.iter().map(|l| format!("^{l}")));
        out.constant("COMAUTO_N", commons.autostart.len());
        out.words("comauto_byte", commons.autostart.iter().map(|a| a.0 >> 3));
        out.bytes(
            "comauto_mask",
            or_zero(hex2(commons.autostart.iter().map(|a| 1 << (a.0 & 7)))),
        );
        out.bytes(
            "comauto_body",
            or_zero(decimal(commons.autostart.iter().map(|a| a.1))),
        );
        // Which automatic ones have copies in the maps, and which maps carry
        // them, a bit per map index: see `switch_of` in `common_events.s`.
        let copied = commons.autostart.iter().map(|a| {
            u8::from(
                commons
                    .bodies
                    .get(a.1 as usize)
                    .is_some_and(|(n, _)| commons.copies.commons.contains(n)),
            )
        });
        out.bytes("comauto_copied", or_zero(decimal(copied)));
        let mut bitmap = vec![0u8; r.maps.len().div_ceil(8).max(1)];
        for &m in &commons.copies.maps {
            let m = usize::try_from(m)
                .ok()
                .filter(|&m| m < r.maps.len())
                .ok_or_else(|| {
                    Bad::new(format!(
                        "a copy of a common event on map index {m}, past the cartridge's maps"
                    ))
                })?;
            bitmap[m / 8] |= 1 << (m % 8);
        }
        out.bytes("comcopy_maps", bitmap);
        for ((_, code), label) in commons.bodies.iter().zip(&labels) {
            out.block(label, &crate::hex::decode(code)?);
        }
        // What each actor knows: one bit per (actor, skill) pair, and per
        // actor where its pairs start and how many there are.
        let mut pairs: Vec<(i64, i64, i64)> = r.skill_pairs.clone();
        pairs.sort_by_key(|p| p.2);
        let mut skill_pair_start = Vec::new();
        let mut skill_pair_n = Vec::new();
        for a in 0..n_actors {
            let own: Vec<i64> = pairs.iter().filter(|p| p.0 == a).map(|p| p.2).collect();
            skill_pair_start.push(own.first().copied().unwrap_or(0));
            skill_pair_n.push(own.len() as i64);
            if !own.is_empty() && own != (own[0]..own[0] + own.len() as i64).collect::<Vec<_>>() {
                return Err(Bad::new(format!(
                    "the skill pairs of actor {a} aren't contiguous"
                )));
            }
        }
        if skill_pair_n.iter().copied().max().unwrap_or(0) > 255 {
            return Err(Bad::new(
                "an actor has more than 255 skill pairs and `skill_pair_n` is one byte",
            ));
        }
        let skill_bytes = pairs.len().div_ceil(8).max(1);
        let mut bits = vec![0i64; skill_bytes];
        for &(a, h, slot) in &pairs {
            if let Some(actor) = db.actors.get(&(a as i32)) {
                if rules::learned_skills(actor, None).contains(&(h as i32)) {
                    bits[(slot >> 3) as usize] |= 1 << (slot & 7);
                }
            }
        }
        out.line("; How many bytes the skill bits take in `FAR_SKILL`.");
        out.constant("SKILL_BYTES", skill_bytes);
        let mut variables = r.variables.clone();
        variables.sort_by_key(|v| v.1);
        out.line("; The signature of the save format: see `SRAM_SIGNATURE`.");
        out.constant(
            "GAME_SIGNATURE",
            hex(
                4,
                save_signature(
                    &variables,
                    &pairs,
                    &r.battle_tables.slots,
                    n_actors,
                    switch_bytes(r.switch_top)?,
                    db.items_n(),
                    &r.typed,
                    &r.names,
                ),
            ),
        );
        out.words("skill_pair_init", skill_pair_start);
        out.bytes("skill_pair_n", skill_pair_n);
        let actors: BTreeSet<i64> = r.actors.iter().copied().collect();
        out.bytes(
            "skill_pair_k",
            pairs.iter().map(|&(a, h, _)| {
                if actors.contains(&a) {
                    skill_place.get(&h).map_or(0xFF, |&k| k as i64)
                } else {
                    0xFF
                }
            }),
        );
        out.bytes("skill_initial", hex2(bits));
        // At which level the learning table teaches each pair, or 0.
        let pair_levels = &self.model.pair_levels;
        out.bytes("skill_pair_level", pair_levels.iter());
        // And the name the victory tells it by, or $FFFF.
        out.words(
            "skill_pair_learns_txt",
            hex4(pairs.iter().zip(pair_levels).map(|(&(a, h, _), &level)| {
                match x.whole_skill_text.get(&h) {
                    Some(&k) if actors.contains(&a) && level > 0 => k,
                    _ => 0xFFFF,
                }
            })),
        );
        // 254 and not 256: $FF is the attack and $FE "none left".
        if rom_skills.len() > 254 {
            return Err(Bad::new(format!(
                "the cartridge's skills are {} and `skill_pair_k` is one byte",
                rom_skills.len()
            )));
        }
        // Five words per actor, the texts of its command window's rows
        // —`ba_commands` in the runtime's battle_skills.s—; `$FFFF` for a
        // row it does not have and for an actor the cartridge does not
        // carry.
        let rows = BA_COMMAND_TERMS.len();
        out.words(
            "actor_command_txt",
            hex4((0..n_actors).flat_map(|a| {
                let mut row = x.command_text.get(&a).cloned().unwrap_or_default();
                row.resize(rows, 0xFFFF);
                row
            })),
        );
        // And their commands' battle command ids, five bytes per actor, as
        // `command_ids` in rm2k-snes-battle finds them; 0 in a 2000 game:
        // what a troop page's "the actor uses command N" compares —see
        // `ba_acting_set` in the runtime's battle_events.s—. **By the
        // action's number**, `COMMAND_ATTACK` to `COMMAND_SKILL`, which is
        // what the battle records an actor chose, and not in the menu's
        // order, `BA_COMMANDS`: `by_action` is each one's place there.
        use rm2k_snes_battle::screen::{
            BA_COMMANDS, COMMAND_ATTACK, COMMAND_DEFEND, COMMAND_ESCAPE, COMMAND_ITEM,
            COMMAND_SKILL,
        };
        let by_action: Vec<usize> = [
            (COMMAND_ATTACK, "attack"),
            (COMMAND_DEFEND, "defend"),
            (COMMAND_ESCAPE, "escape"),
            (COMMAND_ITEM, "use"),
            (COMMAND_SKILL, "skill"),
        ]
        .iter()
        .enumerate()
        .map(|(i, &(action, name))| {
            assert_eq!(action, i as i64, "the actions are numbered from 0");
            BA_COMMANDS
                .iter()
                .position(|c| *c == name)
                .expect("a command of the menu")
        })
        .collect();
        let mut command_ids = Vec::new();
        for a in 0..n_actors {
            let ids = match db.actors.get(&(a as i32)) {
                Some(_) => rules::command_ids(db, a as i32).map_err(bad)?,
                None => [0; 5],
            };
            for id in by_action.iter().map(|&place| ids[place]) {
                if !(0..=0xFF).contains(&id) {
                    return Err(Bad::new(format!(
                        "actor {a}'s battle command {id} does not fit in `actor_command_id`'s byte"
                    )));
                }
                command_ids.push(i64::from(id));
            }
        }
        out.bytes("actor_command_id", command_ids);
        // And what each row does, eight bytes per actor so the index is
        // shifts —`ba_kind_of`—, $FF past its last; and how many rows it
        // has, in a battle that can be escaped from and in one that cannot.
        // In the second **a 2000 game leaves the escape out**, which is the
        // last of its five, and a 2003 one shows it in grey, as
        // `SetBattleCommandsDisable` does: `ba_commands`.
        let kinds_of = |a: i64| x.command_kind.get(&a).cloned().unwrap_or_default();
        out.bytes(
            "actor_command_kind",
            (0..n_actors).flat_map(|a| {
                let mut row = kinds_of(a);
                row.resize(8, 0xFF);
                row
            }),
        );
        out.bytes(
            "actor_command_n",
            (0..n_actors).map(|a| kinds_of(a).len() as i64),
        );
        let escape = BA_COMMAND_TERMS
            .iter()
            .position(|&t| t == "escape")
            .unwrap_or(0) as i64;
        out.bytes(
            "actor_command_n_stuck",
            (0..n_actors).map(|a| {
                let kinds = kinds_of(a);
                let hidden = !db.is_2003 && kinds.last() == Some(&escape);
                kinds.len() as i64 - i64::from(hidden)
            }),
        );
        // The troops some battle asks for, by their RM2k number, and their
        // members.
        let used: Vec<i64> = r
            .troops
            .iter()
            .copied()
            .filter(|n| db.troops.contains_key(&(*n as i32)))
            .collect();
        let place_of: HashMap<i64, usize> = x
            .rom_enemies
            .iter()
            .enumerate()
            .map(|(k, &e)| (e, k))
            .collect();
        let mut members = Vec::new();
        let mut starts = Vec::new();
        for &number in &used {
            starts.push(members.len() as i64);
            for m in db.members(number as i32).map_err(bad)? {
                members.push(
                    *place_of.get(&i64::from(m.enemy_id)).ok_or_else(|| {
                        Bad::new(format!("enemy {} is not the battle's", m.enemy_id))
                    })? as i64,
                );
            }
        }
        // A troop's place goes in a word —`BA_TROOP_K`, with $FFFF "the
        // cartridge does not carry it"—, and the ROM indexes the word
        // tables with twice it in sixteen bits: up to 32768. It was a byte
        // until 2026-10-11, when Vampires Dawn asked for 277. Where its
        // members start goes in a word of `troop_init`: they were a byte
        // until 2026-10-10, when its 234 troops took 470 members.
        if used.len() > 0x8000 || members.len() > 0x10000 {
            return Err(Bad::new(format!(
                "the cartridge's troops don't fit: {} troops of 32768, {} members",
                used.len(),
                members.len()
            )));
        }
        out.words("troop_id", used.iter());
        let model_troops = &self.model.troops;
        let answered: Vec<i64> = model_troops.iter().map(|t| t.id.into()).collect();
        if answered != used {
            return Err(Bad::new(format!(
                "the battle stage answered for troops {answered:?} and the cartridge carries {used:?}"
            )));
        }
        for (field, what) in [("exp", "experience"), ("gold", "gold")] {
            let values: Vec<i64> = model_troops
                .iter()
                .map(|t| if field == "exp" { t.exp } else { t.gold })
                .collect();
            // Twenty-four bits, the low word and the high byte in a word
            // table of its own —indexed like the first—: `ba_no_hidden`
            // in the runtime. An enemy gives at most an eighth of them
            // —`rm2k_snes_battle::widths`—, so a troop's sum fits.
            for (n, v) in used.iter().zip(&values) {
                if *v > 0xFF_FFFF {
                    return Err(Bad::new(format!(
                        "troop {n} gives {v} {what} and the ROM adds it in twenty-four bits"
                    )));
                }
            }
            out.words(format!("troop_{field}"), values.iter().map(|v| v & 0xFFFF));
            out.words(format!("troop_{field}_hi"), values.iter().map(|v| v >> 16));
        }
        out.words("troop_init", starts);
        // Which members start hidden, one bit per place.
        let mut hidden = Vec::new();
        let mut counts = Vec::new();
        for &n in &used {
            let ms = db.members(n as i32).map_err(bad)?;
            hidden.push(
                ms.iter()
                    .enumerate()
                    .filter(|(_, m)| m.invisible)
                    .map(|(k, _)| 1i64 << k)
                    .sum::<i64>(),
            );
            counts.push(ms.len() as i64);
        }
        out.bytes("troop_hidden", hex2(hidden));
        out.bytes("troop_n", counts);
        out.bytes("troop_member", members.iter());
        self.troop_pages(out, &used)?;
        // The random encounters, which `rm2k-snes-battle` wrote; they open no
        // segment and land in this RODATA.
        out.push_str(&r.battle_tables.encounters);
        self.enemies_and_scene(out, &x, &used, n_actors, bs)
    }

    /// The attributes, for `battle_attributes.s`: see `attributes.rs` in
    /// `rm2k-snes-battle`, which is the model's and what each number here
    /// comes from. Outside bank 0 and declared, like the rest of the battle.
    ///
    /// Only the attributes something that hits can carry count —a carried
    /// skill's `attribute_effects`, a carried weapon's `attribute_set`—:
    /// one that only armor or an enemy's ranks name never multiplies
    /// anything. They are numbered again from 0 in database order, and
    /// `ATTR_N` says how many; at zero the routine returns at once.
    ///
    /// **The ones a skill can shift go first** —those a carried skill with
    /// `affect_attr_defence` carries, `ATTR_SHIFT_N` of them, still in
    /// database order among themselves—: the battle keeps a shift per
    /// combatant only for those, in `ba_attr_shifts`, and an attribute is
    /// one of them if its number is below `ATTR_SHIFT_N`. The order changes
    /// nothing else: of each kind the best rate counts, whatever the order.
    ///
    /// * `attr_rate`: a word per attribute and rank, `A` to `E`. A negative
    ///   rate counts for nothing in RM2k 2000, and goes as -1.
    /// * `attr_magic`: whether each one is magical.
    /// * `attr_sets`: rows of `ATTR_N` bytes, 1 where the set has the
    ///   attribute; row 0 is the empty set, and equal sets share a row.
    ///   `item_attr` and `skill_attr` give each item and skill its row, as
    ///   the byte where it starts.
    /// * `skill_weapon`: per skill, the row of the attributes it asks a
    ///   weapon for —its physical ones, unless it has
    ///   `affect_attr_defence`: `weapon_attributes_asked` in `rm2k-rules`, through
    ///   `rm2k-snes-battle`'s—;
    ///   row 0, the empty set, asks for nothing. `ba_weapons_allow` greys
    ///   it by them, in battle and in the menu.
    /// * `attr_ranks`: rows of `ATTR_N` ranks, one per actor —its own,
    ///   before its armor— and then one per enemy, in `enemy_*` order: the
    ///   enemy `k`'s row is `ACTORS_N + k`.
    fn attributes(&self, out: &mut Inc, x: &ItemTexts, n_actors: i64) -> Result<()> {
        use rm2k_snes_battle::attributes as at;
        let (r, db) = (self.r, self.db);
        let n_db = db.attributes.len();
        let skill_sets: Vec<Vec<bool>> = x
            .rom_skills
            .iter()
            .map(|&h| Ok(db.skill(h as i32).map_err(bad)?.attribute_effects.clone()))
            .collect::<Result<_>>()?;
        let mut item_sets = Vec::new();
        let mut hitting = skill_sets.clone();
        for &n in &r.items {
            let it = db.item(n as i32).map_err(bad)?;
            item_sets.push(it.attribute_set.clone());
            if it.r#type.to_i32() == rm2k_snes_battle::db::ITEM_WEAPON {
                hitting.push(it.attribute_set.clone());
            }
        }
        let mut used = BTreeSet::new();
        for set in &hitting {
            for (k, &has) in set.iter().enumerate() {
                if has {
                    // easyrpg stops the walk at an attribute the database
                    // lacks; no game does that, and the console does not.
                    if k >= n_db {
                        return Err(Bad::new(format!(
                            "a skill or weapon carries attribute {}, and the database has {n_db}",
                            k + 1
                        )));
                    }
                    used.insert(k);
                }
            }
        }
        let mut shifting = BTreeSet::new();
        for &h in &x.rom_skills {
            let s = db.skill(h as i32).map_err(bad)?;
            if s.affect_attr_defence {
                shifting.extend(
                    s.attribute_effects
                        .iter()
                        .enumerate()
                        .filter(|(_, &has)| has)
                        .map(|(k, _)| k),
                );
            }
        }
        let (first, rest): (Vec<usize>, Vec<usize>) =
            used.into_iter().partition(|k| shifting.contains(k));
        let n_shift = first.len();
        let used: Vec<usize> = first.into_iter().chain(rest).collect();
        let n = used.len();
        if n > 255 {
            return Err(Bad::new(format!(
                "{n} attributes, and `ATTR_N` multiplies as a byte"
            )));
        }
        out.constant("ATTR_N", n);
        out.constant("ATTR_SHIFT_N", n_shift);
        let attrs: Vec<&ditto::schema::Attribute> = db.attributes.values().collect();
        let mut rates = Vec::new();
        for &k in &used {
            for rank in 0..5 {
                let rate = at::rate_of(attrs[k], rank);
                if rate > 0x7FFF {
                    return Err(Bad::new(format!("attribute {}: a rate of {rate}", k + 1)));
                }
                rates.push(rate.max(-1) & 0xFFFF);
            }
        }
        out.words("attr_rate", rates);
        out.bytes(
            "attr_magic",
            used.iter().map(|&k| i64::from(!at::physical(attrs[k]))),
        );
        let mut rows: Vec<i64> = vec![0; n];
        let mut row_of: HashMap<Vec<i64>, usize> = HashMap::new();
        row_of.insert(vec![0; n], 0);
        let mut place = |set: &[bool]| -> usize {
            let row: Vec<i64> = used
                .iter()
                .map(|&k| i64::from(set.get(k).copied().unwrap_or(false)))
                .collect();
            if let Some(&at) = row_of.get(&row) {
                return at;
            }
            let at = rows.len();
            rows.extend(&row);
            row_of.insert(row, at);
            at
        };
        let item_rows: Vec<usize> = item_sets.iter().map(|s| place(s)).collect();
        let skill_rows: Vec<usize> = skill_sets.iter().map(|s| place(s)).collect();
        // A subset of the skill's own, so its attributes are all among
        // `used`.
        let weapon_rows: Vec<usize> = x
            .rom_skills
            .iter()
            .map(|&h| {
                let skill = db.skill(h as i32).map_err(bad)?;
                Ok(place(&rm2k_snes_battle::rules::weapon_attributes_asked(
                    db, skill,
                )))
            })
            .collect::<Result<_>>()?;
        if rows.len() > 0x10000 {
            return Err(Bad::new("the attribute sets don't fit in a bank"));
        }
        out.bytes("attr_sets", rows);
        out.words("item_attr", item_rows);
        out.words("skill_attr", skill_rows);
        out.words("skill_weapon", weapon_rows);
        let mut ranks = Vec::new();
        for a in 0..n_actors {
            for &k in &used {
                ranks.push(match db.actors.get(&(a as i32)) {
                    Some(_) => at::actor_own_rank(db, a as i32, k).map_err(bad)?,
                    None => at::RANK_NEUTRAL,
                });
            }
        }
        for &e in &x.rom_enemies {
            for &k in &used {
                ranks.push(at::enemy_rank(db, e as i32, k).map_err(bad)?);
            }
        }
        if ranks.len() > 0x10000 {
            return Err(Bad::new("the attribute ranks don't fit in a bank"));
        }
        out.bytes("attr_ranks", ranks);
        Ok(())
    }

    fn troop_pages(&self, out: &mut Inc, used: &[i64]) -> Result<()> {
        // Per troop, where its pages start and how many there are; per page,
        // its trigger and where its code is inside `troop_code`. All in
        // RODATA, each table in its `.block`.
        let pt = self.r.troop_pages.as_ref();
        let per_troop: HashMap<i64, Vec<([i64; 13], usize)>> = pt
            .map(|pt| &pt.per_troop[..])
            .unwrap_or_default()
            .iter()
            .map(|(number, pages)| {
                let theirs = pages
                    .iter()
                    .map(|(trigger, offset, _)| (trigger.map(i64::from), *offset))
                    .collect();
                (i64::from(*number), theirs)
            })
            .collect();
        let mut entries = Vec::new();
        let mut page_start = Vec::new();
        let mut page_n = Vec::new();
        for n in used {
            let theirs = per_troop.get(n).cloned().unwrap_or_default();
            page_start.push(entries.len() as i64);
            page_n.push(theirs.len() as i64);
            entries.extend(theirs);
        }
        if page_n.iter().copied().max().unwrap_or(0) > TROOP_PAGES_MAX as i64 {
            return Err(Bad::new(format!(
                "a troop brings {} pages and the battle tracks {TROOP_PAGES_MAX}",
                page_n.iter().max().unwrap()
            )));
        }
        out.push_str(".segment \"RODATA\"\n");
        out.words("troop_page_init", page_start);
        out.bytes("troop_page_n", page_n);
        // A trigger: flags, switch_a, switch_b, slot, value, and the rest.
        out.bytes("tpage_flags", hex2(entries.iter().map(|(d, _)| d[0])));
        out.words("tpage_sw_a", entries.iter().map(|(d, _)| d[1]));
        out.words(
            "tpage_code",
            entries
                .iter()
                .map(|(_, ofs)| format!(".loword(troop_code + {ofs})")),
        );
        // `switch_b` and the variable only if some page uses them: with none
        // the console never reads them, so the label is enough.
        for (name, field, bit) in [
            ("tpage_sw_b", 2usize, TROOP_TRIGGER_SWITCH_B),
            ("tpage_var", 3, TROOP_TRIGGER_VARIABLE),
            ("tpage_value", 4, TROOP_TRIGGER_VARIABLE),
        ] {
            let uses_it = entries.iter().any(|(d, _)| d[0] & i64::from(bit) != 0);
            let values = if uses_it {
                entries.iter().map(|(d, _)| d[field] & 0xFFFF).collect()
            } else {
                Vec::new()
            };
            out.words(name, values);
        }
        // Without pages, no code, and the message block's one byte, its end.
        let (code, messages) = pt.map_or((&[][..], &[0][..]), |pt| {
            (&pt.code.0[..], &pt.messages.0[..])
        });
        out.block("troop_code", if code.is_empty() { &[0] } else { code });
        out.block("messages_troop", messages);
        Ok(())
    }

    fn enemies_and_scene(
        &self,
        out: &mut Inc,
        x: &ItemTexts,
        used: &[i64],
        n_actors: i64,
        bs: &Geometry,
    ) -> Result<()> {
        let (r, db) = (self.r, self.db);
        let enemy = |e: i64| db.enemy(e as i32).map_err(bad);
        let rom_enemies = &x.rom_enemies;
        let per_enemy = |f: &dyn Fn(&ditto::schema::Enemy) -> i64| -> Result<Vec<i64>> {
            rom_enemies.iter().map(|&e| enemy(e).map(f)).collect()
        };
        out.words("enemy_hp", per_enemy(&|e| e.max_hp.into())?);
        out.words("enemy_atk", per_enemy(&|e| e.attack.into())?);
        out.words("enemy_def", per_enemy(&|e| e.defense.into())?);
        out.words("enemy_agi", per_enemy(&|e| e.agility.into())?);
        out.words("enemy_spi", per_enemy(&|e| e.spirit.into())?);
        out.words("enemy_sp", per_enemy(&|e| e.max_sp.into())?);
        // `Game_Enemy::GetHitChance`: 70 if it misses, 90 if not.
        let hit = |e: &ditto::schema::Enemy| if e.miss { 70 } else { 90 };
        out.bytes("enemy_hit", per_enemy(&|e| hit(e))?);
        // The critical hit as a whole percentage: `1 / chance` times a
        // hundred, in floating point as RM2k —see `critical_percent`—.
        out.bytes(
            "enemy_crit",
            per_enemy(&|e| {
                rules::critical_percent(e.critical_hit.then_some(e.critical_hit_chance), 0)
                    .clamp(0, 255)
            })?,
        );
        out.words("enemy_txt", rom_enemies.iter().map(|e| x.enemy_text[e]));
        // Twenty-four bits as the troop's, which `ba_no_hidden` takes them
        // from.
        out.words("enemy_exp", per_enemy(&|e| (e.exp & 0xFFFF).into())?);
        out.words("enemy_exp_hi", per_enemy(&|e| (e.exp >> 16).into())?);
        out.words("enemy_gold", per_enemy(&|e| (e.gold & 0xFFFF).into())?);
        out.words("enemy_gold_hi", per_enemy(&|e| (e.gold >> 16).into())?);
        let known: BTreeSet<i64> = r.items.iter().copied().collect();
        for &e in rom_enemies {
            let drop = i64::from(enemy(e)?.drop_id);
            if drop != 0 && !known.contains(&drop) {
                return Err(Bad::new(format!(
                    "enemy {e} drops item {drop} and the cartridge doesn't carry it"
                )));
            }
        }
        out.words("enemy_drop", per_enemy(&|e| e.drop_id.into())?);
        out.bytes("enemy_drop_pct", per_enemy(&|e| e.drop_prob.into())?);
        // What each enemy can do on its turn: per action, the skill as a `k`
        // or $FF for the attack, and its rating with bit 7 if not effective.
        let skill_place: HashMap<i64, usize> = x
            .rom_skills
            .iter()
            .enumerate()
            .map(|(k, &h)| (h, k))
            .collect();
        let mut eacc_start = Vec::new();
        let mut eacc_skill = Vec::new();
        let mut eacc_weight = Vec::new();
        let mut eacc_n = Vec::new();
        for &e in rom_enemies {
            eacc_start.push(eacc_skill.len() as i64);
            let theirs = by_number(x.actions, e, "enemy")?;
            eacc_n.push(theirs.len() as i64);
            for &(rating, skill, effective) in theirs {
                eacc_skill.push(match skill {
                    None => 0xFF,
                    Some(h) => *skill_place
                        .get(&h.into())
                        .ok_or_else(|| Bad::new(format!("skill {h} is not the battle's")))?
                        as i64,
                });
                eacc_weight.push(rating | if effective { 0 } else { 0x80 });
            }
        }
        // Where each enemy's list starts goes in a word: it was a byte until
        // 2026-10-10, when Vampires Dawn's enemies took 344 actions.
        if eacc_skill.len() > 0x10000 {
            return Err(Bad::new(format!(
                "the actions of the cartridge's enemies are {} and `enemy_acc_init` is a word",
                eacc_skill.len()
            )));
        }
        out.constant("ACTIONS_MAX", bs.n("ACTIONS_MAX"));
        out.words("enemy_acc_init", eacc_start);
        out.bytes("enemy_acc_n", eacc_n);
        out.bytes("eacc_skill", eacc_skill);
        out.bytes("eacc_weight", eacc_weight);
        self.attributes(out, x, n_actors)?;
        // The battle scene: the backdrops and the battlers, in the order of
        // `troop_id`.
        crate::scene::scenes_asm(out, &r.scene, used, r.rom.msu != MsuData::Optional)?;
        out.push_str(".segment \"TABLES\"\n");
        // A product that has to fit in sixteen bits: the hit's `(100 - hit) *
        // agility`. The healing's `recover_hp_rate * hp_max` was the other
        // until both of the ROM's ways to count it stopped overflowing
        // —`per_hundred` in medicine.s builds it in 24 bits, `ba_rate_of` in
        // battle_items.s in two halves since 2026-10-04—, so an actor past
        // 655 HP no longer stops the build.
        for &e in rom_enemies {
            if hit(enemy(e)?) < 70 {
                return Err(Bad::new(format!(
                    "enemy {e} has a hit rate of {}, and the ROM's hit computation is sized for 70",
                    hit(enemy(e)?)
                )));
            }
        }
        let pos = |row: i64, col: i64| row * 64 + col * 2;
        // The battle's geometry, in the text layer's terms: a place is
        // row * 64 + column * 2, and a column offset is the column times two.
        // See `screen.rs` in `rm2k-snes-battle`.
        for (name, value) in [
            ("BA_ENEMY_POS0", pos(bs.n("BA_ENEMY_ROW0"), 0)),
            ("BA_TARGET_ROWS", bs.n("BA_TARGET_ROWS")),
            ("BA_ENEMY_NAME_DX", bs.n("BA_ENEMY_NAME_COL") * 2),
            ("BA_ENEMY_NAME_WIDTH", bs.n("BA_ENEMY_NAME_WIDTH")),
            ("BA_COMMAND_POS0", pos(bs.n("BA_COMMAND_ROW0"), 0)),
            ("BA_COMMAND_DX", bs.n("BA_COMMAND_COL") * 2),
            ("BA_COMMAND_CELLS", bs.n("BA_COMMAND_CELLS")),
            ("BA_PARTY_POS0", pos(bs.n("BA_PARTY_ROW0"), 0)),
            ("BA_NAME_DX", bs.n("BA_NAME_COL") * 2),
            ("BA_NAME_WIDTH", bs.n("BA_NAME_WIDTH")),
            ("BA_STATE_DX", bs.n("BA_STATE_COL") * 2),
            ("BA_STATE_WIDTH", bs.n("BA_STATE_WIDTH")),
            ("BA_HP_DX", bs.n("BA_HP_COL") * 2),
            ("BA_SP_DX", bs.n("BA_SP_COL") * 2),
            ("BA_MSG_POS1", pos(bs.n("BA_MSG_ROW1"), 0)),
            ("BA_MSG_POS2", pos(bs.n("BA_MSG_ROW2"), 0)),
            ("BA_MSG_LINES", bs.n("BA_MSG_LINES")),
            ("BA_MSG_DX", 2),
            ("BA_HELP_POS", pos(bs.n("BA_HELP_ROW"), bs.n("BA_HELP_COL"))),
            ("BA_LAYOUT_COMMAND", bs.n("BA_LAYOUT_COMMAND")),
            ("BA_LAYOUT_TARGET", bs.n("BA_LAYOUT_TARGET")),
            ("BA_LAYOUT_WIDE", bs.n("BA_LAYOUT_WIDE")),
            ("BA_BARS_MAX", bs.n("BA_BARS_MAX")),
            ("BA_HELP_SCENE_ROWS", bs.n("BA_HELP_SCENE_ROWS")),
            ("BA_HELP_WIDTH", bs.n("BA_HELP_WIDTH")),
            ("BA_PAGE_MSG_POS0", pos(bs.n("BA_PAGE_MSG_ROW0"), 0)),
            ("BA_PAGE_MSG_DX", bs.n("BA_PAGE_MSG_COL") * 2),
            ("BA_PAGE_MSG_WIDTH", bs.n("BA_PAGE_MSG_WIDTH")),
            ("BA_ROW_BYTES", 2 * 64),
        ] {
            out.push_str(&format!("{name:<17} = {value}\n"));
        }
        out.constant("TROOPS_N", used.len());
        out.constant("BATTLE_SEED", hex(4, bs.n("BATTLE_SEED")));
        out.constant("BA_TXT_BASE", x.battle_text);
        out.constant("TROOP_PAGE_MAX", TROOP_PAGES_MAX);
        out.constant("TPAGE_SWITCH_A", hex(2, TROOP_TRIGGER_SWITCH_A));
        out.constant("TPAGE_SWITCH_B", hex(2, TROOP_TRIGGER_SWITCH_B));
        out.constant("TPAGE_VARIABLE", hex(2, TROOP_TRIGGER_VARIABLE));
        out.constant("TPAGE_TURN", hex(2, TROOP_TRIGGER_TURN));
        out.constant("TPAGE_ENEMY", hex(2, TROOP_TRIGGER_ENEMY));
        out.constant("TPAGE_ACTOR", hex(2, TROOP_TRIGGER_ACTOR));
        out.constant("TPAGE_WITH_HEADER", hex(2, TROOP_WITH_HEADER));
        out.constant("TPAGE_HEADER", TROOP_HEADER_BYTES);
        // The battle's audio: the songs and the effects with the index they
        // got, $FF or $FFFF when the database has them off. The battle's
        // package goes after the maps', so its index is how many maps there
        // are.
        let audio = r.battle_audio.as_ref();
        let song = |which: fn(&BattleAudio) -> usize| audio.map_or(0xFF, which);
        out.constant("BA_SONG", hex(2, song(|a| a.battle_music)));
        out.constant("BA_SONG_END", hex(2, song(|a| a.battle_end_music)));
        out.constant(
            "BA_PACKAGE",
            hex(
                4,
                if audio.is_some() {
                    r.maps.len() as i64
                } else {
                    0xFFFF
                },
            ),
        );
        // And the levels the two songs start a game with —volume and
        // balance, step and fade-in, as `OP_BGM` carries them—, which a `ChangeSystemBGM`
        // changes: see `bgm_level_reset` in runtime/bgm_level.s. A request
        // without them is the song as written.
        let levels: [(fn(&BattleAudio) -> [u8; 6], &str); 2] = [
            (|a| a.battle_music_level, "BA_SONG"),
            (|a| a.battle_end_music_level, "BA_SONG_END"),
        ];
        for (which, prefix) in levels {
            let level = audio.map_or([128, 50, 0, 1, 0, 0], which);
            let word = |i: usize| u16::from(level[i]) | u16::from(level[i + 1]) << 8;
            out.push_str(&format!(
                "{:<18}= ${:04X}\n{:<18}= ${:04X}\n{:<18}= ${:04X}\n",
                format!("{prefix}_LEVEL"),
                word(0),
                format!("{prefix}_STEP"),
                word(2),
                format!("{prefix}_FADE"),
                word(4)
            ));
        }
        let effects: [(fn(&BattleAudio) -> usize, &str); 7] = [
            (|a| a.dodge_se, "BA_SE_MISS"),
            (|a| a.enemy_attack_se, "BA_SE_ATTACK"),
            (|a| a.enemy_damaged_se, "BA_SE_DAMAGE_ENEMY"),
            (|a| a.actor_damaged_se, "BA_SE_DAMAGE_ACTOR"),
            (|a| a.enemy_death_se, "BA_SE_DEATH"),
            (|a| a.escape_se, "BA_SE_FLEE"),
            (|a| a.item_se, "BA_SE_ITEM"),
        ];
        for (which, constant) in effects {
            out.push_str(&format!(
                "{:<18}= ${:04X}\n",
                constant,
                audio.map_or(0xFFFF, which)
            ));
        }
        out.constant("BA_TXT_VICTORY2", x.victory2_text);
        out.constant("BA_VIC_FINISHED_N", x.victory_lines);
        for (k, (name, _)) in BATTLE_TERMS.iter().enumerate() {
            out.push_str(&format!(
                "BA_TXT_{:<11}= BA_TXT_BASE + {}\n",
                name.to_uppercase(),
                k
            ));
        }
        out.constant("BA_TXT_REVIVED", x.revived_text);
        out.constant("BA_TXT_DEAD", x.dead_text);
        let commands = list(bs.v("BA_COMMANDS"))?;
        out.constant("BA_COMMANDS_N", commands.len());
        out.constant("BA_ITEM_POS0", pos(bs.n("BA_ITEM_ROW0"), 0));
        out.constant("BA_ITEM_ROWS", bs.n("BA_ITEM_ROWS"));
        out.constant("BA_ITEM_NAME_WIDTH", bs.n("BA_ITEM_NAME_WIDTH"));
        out.constant("BA_ITEM_MARK_DX", bs.n("BA_ITEM_MARK_COL") * 2);
        out.constant("BA_ITEM_COUNT_DX", bs.n("BA_ITEM_COUNT_COL") * 2);
        out.constant("BA_ITEM_COUNT_DIGITS", bs.n("BA_ITEM_COUNT_DIGITS"));
        out.constant("BA_COMMAND_USE", bs.n("BA_COMMAND_USE"));
        out.constant("BA_COMMAND_ESCAPE", bs.n("BA_COMMAND_ESCAPE"));
        out.constant("BA_COMMAND_ATTACK", bs.n("BA_COMMAND_ATTACK"));
        out.constant("BA_COMMAND_DEFEND", bs.n("BA_COMMAND_DEFEND"));
        out.constant("BA_COMMAND_SKILL", bs.n("BA_COMMAND_SKILL"));
        out.constant("SKILLS_N", x.rom_skills.len());
        out.constant(
            "BA_SKILL_DESC_POS",
            pos(bs.n("BA_SKILL_DESC_ROW"), bs.n("BA_SKILL_DESC_COL")),
        );
        out.constant("BA_SKILL_POS0", pos(bs.n("BA_SKILL_ROW0"), 0));
        out.constant("BA_SKILL_ROWS", bs.n("BA_SKILL_ROWS"));
        out.constant("BA_SKILL_COLUMNS", bs.n("BA_SKILL_COLUMNS"));
        out.constant("BA_SKILL_COLUMN_DX", bs.n("BA_SKILL_COLUMN_DX") * 2);
        out.constant("BA_SKILL_NAME_DX", bs.n("BA_SKILL_NAME_COL") * 2);
        out.constant("BA_SKILL_NAME_WIDTH", bs.n("BA_SKILL_NAME_WIDTH"));
        out.constant("BA_SKILL_DASH_DX", bs.n("BA_SKILL_DASH_COL") * 2);
        out.constant("BA_SKILL_COST_DX", bs.n("BA_SKILL_COST_COL") * 2);
        out.constant("BA_SKILL_COST_DIGITS", bs.n("BA_SKILL_COST_DIGITS"));
        out.push_str(".segment \"RODATA\"\n");
        if commands.iter().map(text).collect::<Result<Vec<_>>>()? != BA_COMMAND_TERMS {
            return Err(Bad::new(format!(
                "the battle's commands are {commands:?} and `actor_command_txt` has {BA_COMMAND_TERMS:?}"
            )));
        }
        let undone: BTreeSet<i64> = ints(bs.v("BA_COMMAND_UNDONE"))?.into_iter().collect();
        out.bytes(
            "ba_command_gray",
            (0..commands.len() as i64).map(|k| i64::from(undone.contains(&k))),
        );
        out.push_str(".segment \"TABLES\"\n");
        self.tail(out)
    }

    fn tail(&self, out: &mut Inc) -> Result<()> {
        let r = self.r;
        // `font_color` in bank 0: the console reads it with
        // `lda font_color, y`, which addresses the data bank.
        out.line(&unplaced("font_color", &self.screens.window.system.color));
        // And the entries the text takes, which a cell with letters over
        // the layer above finds in the text's copy of the layer's palette:
        // see `layer_text`.
        let mask = crate::layer_text::Text::of(self.screens, r.layer_under_coloured_text)
            .map_or(0, |t| t.mask());
        out.constant("LAYER_TEXT_ENTRIES", hex(4, mask));
        out.line("");
        // A game can start with the party empty, as RM2k allows: the label
        // stays, with no bytes —`.byte` with nothing after it does not
        // assemble—, and `boot` copies none.
        if r.party.is_empty() {
            out.push_str("party_initial:                ; the party starts empty\n\n");
        } else {
            out.bytes_unplaced("party_initial", &r.party);
            out.push('\n');
        }
        out.line(&sine_table());
        // How many frames a character stays still after a step and after a
        // turn, per route frequency: RM2k's stop counters. 0 does not
        // compile, nor 1 in a route; 1 is there for a page that walks by a
        // movement type, with its 256 frames after a step held at the
        // byte's 255 —see `route::own` in the compiler—.
        let per_frequency = |f: fn(u32) -> u32| {
            (0..=ROUTE_FREQUENCY).map(move |q| if q >= 1 { f(q).min(255) } else { 0 })
        };
        out.bytes_unplaced("route_after_step", per_frequency(wait_after_step));
        out.bytes_unplaced("route_after_turn", per_frequency(wait_after_turn));
        out.push('\n');
        Ok(())
    }
}

/// What used to be appended after the `.inc`: which entries of its palette
/// the timer's digits use, per map, and where the harness writes the case
/// number.
fn timer_and_case(out: &mut Inc, r: &Emit) {
    out.push_str("\n.segment \"RODATA\"\n");
    out.words(
        "timer_mask",
        hex4(
            r.maps
                .iter()
                .map(|m| m.sprite.as_ref().map_or(0, |s| s.timer_mask)),
        ),
    );
    // The sandstorm's grains, four bytes per map —first tile, palette and
    // first entry—, only in a cartridge that carries them: the runtime
    // assembles the sandstorm only if this table is there. See
    // `sandstorm.s`.
    if r.maps
        .iter()
        .any(|m| m.sprite.as_ref().is_some_and(|s| s.sand.is_some()))
    {
        let grains = r.maps.iter().flat_map(|m| {
            let (base, palette, first) =
                m.sprite.as_ref().and_then(|s| s.sand).unwrap_or((0, 0, 0));
            [base, palette | first << 8]
        });
        out.words("sand_table", hex4(grains));
    }
    // The characters' palette some of a map's pictures went into, four
    // bytes per map —the entries their colours took, one bit each, and the
    // palette—, only in a cartridge where one did: the runtime assembles
    // `pic_lent_raw` only if this table is there. See picture_far.s.
    if r.maps
        .iter()
        .any(|m| m.sprite.as_ref().is_some_and(|s| s.picture_lent.is_some()))
    {
        let lent = r.maps.iter().flat_map(|m| {
            let (palette, mask) = m
                .sprite
                .as_ref()
                .and_then(|s| s.picture_lent)
                .unwrap_or((0, 0));
            [mask, palette]
        });
        out.words("pic_lent_table", hex4(lent));
    }
    // Whether the console mixes some of a map's characters with the colour
    // math, one byte per map, only in a cartridge where one does: the
    // runtime turns the math on for them only if this table is there. See
    // `bush_blend` in terrain_steps.s.
    if r.maps
        .iter()
        .any(|m| m.sprite.as_ref().is_some_and(|s| s.mixed))
    {
        out.bytes(
            "mixed_table",
            hex2(
                r.maps
                    .iter()
                    .map(|m| i64::from(m.sprite.as_ref().is_some_and(|s| s.mixed))),
            ),
        );
    }
    // And whether the hero's feet in a bush are mixed by their place on the
    // screen, one byte per map, only in a cartridge where some map's are: the
    // runtime assembles bush_window.s only if this table is there.
    if r.maps.iter().any(|m| m.bush_window) {
        out.bytes(
            "bush_window_maps",
            hex2(r.maps.iter().map(|m| i64::from(m.bush_window))),
        );
    }
    // And what each map forbids, one byte per map: `map_access_enter`
    // writes it over the permissions when the map is entered.
    out.bytes(
        "map_access",
        or_zero(hex2(r.maps.iter().map(|m| i64::from(m.access)))),
    );
    if let Some(slot) = r.case_slot {
        out.line("");
        out.constant("CASE_SLOT", slot);
    }
    if let Some(switch) = r.test_switch {
        out.line("");
        out.constant("TEST_SWITCH", switch);
    }
}

#[cfg(test)]
mod menu_order_tests {
    use super::*;

    fn n(name: &str) -> i64 {
        [
            "MENU_ITEMS",
            "MENU_SKILL",
            "MENU_EQUIPMENT",
            "MENU_SAVE",
            "MENU_END",
        ]
        .iter()
        .position(|&m| m == name)
        .unwrap() as i64
    }

    const C: i64 = MENU_ORDER_CUSTOM;
    const E: i64 = MENU_ORDER_END;

    /// The two screens' commands, in a cartridge with both.
    const STATUS: Option<i64> = Some(5);
    const ORDER: Option<i64> = Some(6);

    #[test]
    fn rpg_maker_2000_s_column_is_fixed() {
        assert_eq!(menu_order(None, None, None, n), [0, 1, 2, C, 3, 4, E]);
    }

    #[test]
    fn a_2000_game_s_status_and_order_go_after_equipment() {
        assert_eq!(menu_order(None, STATUS, None, n), [0, 1, 2, 5, C, 3, 4, E]);
        assert_eq!(
            menu_order(None, STATUS, ORDER, n),
            [0, 1, 2, 5, 6, C, 3, 4, E]
        );
    }

    #[test]
    fn rpg_maker_2003_s_column_is_the_game_s() {
        // LISA: The First's, Item alone; Quit always after.
        assert_eq!(menu_order(Some(&[1]), None, None, n), [0, C, 4, E]);
        // Zounds': Item, Skill, Equipment, Status, Wait, Save. Wait has
        // nothing here.
        assert_eq!(
            menu_order(Some(&[1, 2, 3, 5, 8, 4]), STATUS, None, n),
            [0, 1, 2, 5, C, 3, 4, E]
        );
        // In the game's order, with Row left out.
        assert_eq!(
            menu_order(Some(&[7, 4, 6, 3, 5, 1]), STATUS, ORDER, n),
            [6, C, 3, 2, 5, 0, 4, E]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A face travels in the `.msu` only in a cartridge that needs it, and
    /// not if a battle may show it.
    #[test]
    fn only_a_face_no_battle_shows_may_travel_in_the_msu() {
        let face = |in_battle| MessageFace {
            tiles: vec![0; 36 * 32],
            palette: vec![0; 15],
            blank: false,
            in_battle,
        };
        let marked = |msu| {
            let mut out = Inc::new(String::new());
            message_faces(&mut out, &[face(false), face(true)], msu).unwrap();
            let text = out.into_text();
            let lines: Vec<&str> = text.lines().collect();
            (0..2)
                .map(|k| {
                    let at = lines
                        .iter()
                        .position(|l| *l == format!("message_face_{k}:"))
                        .unwrap();
                    lines[at - 2] == ".msu"
                })
                .collect::<Vec<bool>>()
        };
        assert_eq!(marked(true), [true, false]);
        assert_eq!(marked(false), [false, false]);
    }

    /// A common picture's entry goes after the maps' in `picture_data`, as
    /// theirs, but with the base tile at 0, its palette counted from its
    /// set's first, and the set and $80 in bytes 12 and 13: the console adds
    /// the loaded map's base and palette, and tells it from a map's by the
    /// $80. See `runtime/picture_common.s`.
    /// A set goes in the palettes that fit on the most maps, and no fewer.
    #[test]
    fn a_common_set_goes_in_the_palettes_that_fit_on_the_most_maps() {
        let way = |palettes, fewer| CommonSet {
            name: "a".into(),
            tiles: 4,
            cells: vec![],
            palettes,
            images: vec![],
            one_at_a_time: false,
            hud: false,
            fewer,
        };
        let sets = [way(3, vec![way(2, vec![]), way(1, vec![])])];
        let room = |cap, palettes| crate::record::CommonRoom {
            end: 0,
            cap,
            palette: 0,
            palettes,
            others: palettes,
        };
        let chosen = |rooms: &[_]| common_ways(&sets, rooms)[0].palettes;
        assert_eq!(chosen(&[room(9, 5), room(9, 3)]), 3);
        assert_eq!(chosen(&[room(9, 5), room(9, 2)]), 2);
        assert_eq!(chosen(&[room(9, 2), room(9, 1)]), 1);
        // A map without the tiles is not worth a palette.
        assert_eq!(chosen(&[room(9, 2), room(3, 1)]), 2);
        assert_eq!(chosen(&[]), 3);
    }

    #[test]
    fn a_common_picture_s_entry_says_its_set() {
        let image = |palette_index| crate::request::PictureImage {
            half: [4, 3],
            objects: vec![[0, 0, 0x8000], [8, 0, 0x8001]],
            palette: vec![[31, 0, 0]],
            palette_index,
            behind_map: false,
            mask: false,
            band: None,
            lent: false,
            number: 7,
            shadow: None,
            turn: None,
        };
        let set = |name: &str, images| crate::request::CommonSet {
            name: name.into(),
            tiles: 2,
            cells: vec![],
            palettes: 2,
            images,
            one_at_a_time: false,
            hud: false,
            fewer: vec![],
        };
        let sets = [set("a", vec![image(0)]), set("b", vec![image(1), image(1)])];
        let sets = [&sets[0], &sets[1]];
        let mut data = vec![0u8; 5];
        let first = common_entries(&sets, &mut data).unwrap();
        assert_eq!(first, 5);
        let entry = |k: usize| &data[first + k * PICTURE_ENTRY..first + (k + 1) * PICTURE_ENTRY];
        assert_eq!(entry(0)[..6], [4, 0, 3, 0, 2, 0]);
        assert_eq!(entry(0)[10..15], [0, 0, 0, 0x80, 7]);
        assert_eq!(entry(1)[5], 1);
        assert_eq!(entry(1)[10..15], [0, 0, 1, 0x80, 7]);
        // The two of set b share their colours.
        assert_eq!(entry(1)[8..10], entry(2)[8..10]);
        // Each one's objects where the entry says.
        let objects = u16::from_le_bytes([entry(1)[6], entry(1)[7]]) as usize;
        assert_eq!(data[objects..objects + 8], [0, 0, 0, 0x80, 8, 0, 1, 0x80]);
    }

    /// One picture at a time: each entry's base tile is where its own start in
    /// the set's, and each has its own colours in the one palette.
    #[test]
    fn a_set_that_goes_up_one_at_a_time_says_where_each_one_starts() {
        let image = |red| crate::request::PictureImage {
            half: [4, 3],
            objects: vec![[0, 0, 0x8000]],
            palette: vec![[red, 0, 0]],
            palette_index: 0,
            behind_map: false,
            mask: false,
            band: None,
            lent: false,
            number: 5,
            turn: None,
            shadow: None,
        };
        let set = CommonSet {
            name: "a".into(),
            tiles: 300,
            cells: vec![],
            palettes: 1,
            images: vec![image(1), image(2)],
            one_at_a_time: true,
            hud: true,
            fewer: vec![],
        };
        let mut data = vec![];
        let first = common_entries(&[&set], &mut data).unwrap();
        let entry = |k: usize| &data[first + k * PICTURE_ENTRY..first + (k + 1) * PICTURE_ENTRY];
        assert_eq!(entry(0)[10..14], [0, 0, 0, 0x80]);
        assert_eq!(entry(1)[10..14], [(300 - 256) as u8, 1, 0, 0x80]);
        assert_ne!(entry(0)[8..10], entry(1)[8..10], "each one's colours");
    }

    /// Where the bank leaves no whole row of blocks, a set of 8x8 objects
    /// still goes in, and one with a 32x32 object does not.
    #[test]
    fn a_block_needs_a_row_of_its_own() {
        let set = |tile| CommonSet {
            name: "a".into(),
            tiles: 15,
            cells: vec![],
            palettes: 1,
            images: vec![crate::request::PictureImage {
                half: [4, 3],
                objects: vec![[0, 0, tile]],
                palette: vec![[1, 0, 0]],
                palette_index: 0,
                behind_map: false,
                mask: false,
                band: None,
                lent: false,
                number: 5,
                turn: None,
                shadow: None,
            }],
            one_at_a_time: false,
            hud: false,
            fewer: vec![],
        };
        let room = |end, cap| crate::record::CommonRoom {
            end,
            cap,
            palette: 0,
            palettes: 1,
            others: 1,
        };
        assert!(room(300, 320).takes(&size_of(&set(PICTURE_SMALL))));
        assert!(!room(300, 320).takes(&size_of(&set(0))));
        assert!(room(300, 384).takes(&size_of(&set(0))));
    }

    /// The console's 4-bit tile: planes 0 and 1 a row at a time, then 2
    /// and 3, the leftmost pixel in bit 7.
    #[test]
    fn a_cell_packs_as_a_four_bit_tile() {
        let mut cell = [0u8; 64];
        cell[0] = 0xF;
        cell[9] = 0x5;
        let tile = pack_tile(&cell.chunks(8).collect::<Vec<_>>(), 4);
        assert_eq!(tile[0..4], [0x80, 0x80, 0x40, 0x00]);
        assert_eq!(tile[16..20], [0x80, 0x80, 0x40, 0x00]);
        assert!(tile[4..16].iter().chain(&tile[20..]).all(|&b| b == 0));
    }

    #[test]
    fn the_crc_is_zlib_s() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    /// The switch table is the game's: ABL names up to 1008, Vampires Dawn
    /// up to 1643, Unterwegs in Düsterburg up to 4002; and 5000, the last
    /// RM2k's editor makes, is the last it holds.
    #[test]
    fn the_switch_table_is_the_games() {
        assert_eq!(switch_bytes(0).unwrap(), 1);
        assert_eq!(switch_bytes(1008).unwrap(), 127);
        assert_eq!(switch_bytes(1643).unwrap(), 206);
        assert_eq!(switch_bytes(2047).unwrap(), 256);
        assert_eq!(switch_bytes(4002).unwrap(), 501);
        assert_eq!(switch_bytes(5000).unwrap(), 626);
        assert!(switch_bytes(5001).is_err());
    }

    /// Every term the battle and the skills screen name is one of the
    /// database's, whether the game left it at its default or wrote its
    /// own; and a name that is no term is refused.
    #[test]
    fn every_term_the_tables_name_is_the_databases() {
        let names = BATTLE_TERMS
            .iter()
            .chain(RESULT_TERMS.iter())
            .map(|(_, liblcf)| *liblcf)
            .chain(["lvl_short"]);
        let mut db = Db::default();
        for name in names.clone() {
            term(&db, name).unwrap_or_else(|_| panic!("{name} at its default"));
        }
        db.terms.gold_recieved_a = "Found ".to_string();
        db.terms.lvl_short = "Nv".to_string();
        assert_eq!(term(&db, "gold_recieved_a").unwrap(), "Found ");
        assert_eq!(term(&db, "lvl_short").unwrap(), "Nv");
        assert!(term(&db, "gold_received_a").is_err());
        let dump =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../battle/tests/game/dump");
        let game = Db::from_dump(&dump, true).unwrap();
        for name in names {
            term(&game, name).unwrap_or_else(|_| panic!("{name} in the test game"));
        }
    }

    /// Zounds' terms, which taro saw as `Kazar 3'I?_???[?W…` in every
    /// battle until 2026-10-19: what a 2003 database holds in the terms its
    /// battle never writes gives way to the project's, or to the stand-in.
    #[test]
    fn a_2003_games_unshown_battle_terms_are_not_its_databases() {
        let mut db = Db::default();
        // `の攻撃！` in Shift-JIS, read as Windows-1252.
        db.terms.attacking = "\u{201a}\u{cc}\u{8d}U\u{152}\u{201a}\u{81}I".to_string();
        db.terms.victory = "\u{a1}Victoria!".to_string();
        let none = BTreeMap::new();
        let mut given = BTreeMap::new();
        given.insert("attacking".to_string(), " ataca.".to_string());
        // A 2000 game: its own, whatever they are.
        assert_eq!(
            battle_term(&none, &db, "attacking").unwrap(),
            db.terms.attacking
        );
        db.is_2003 = true;
        assert_eq!(battle_term(&none, &db, "attacking").unwrap(), " attacks!");
        assert_eq!(battle_term(&given, &db, "attacking").unwrap(), " ataca.");
        // One its battle writes stays the database's.
        assert_eq!(
            battle_term(&none, &db, "victory").unwrap(),
            "\u{a1}Victoria!"
        );
        for (name, stand_in) in UNSHOWN_IN_2003 {
            assert!(
                BATTLE_TERMS
                    .iter()
                    .chain(RESULT_TERMS.iter())
                    .any(|(_, l)| *l == name),
                "{name}"
            );
            assert!(stand_in.chars().all(|c| (' '..='~').contains(&c)), "{name}");
        }
    }

    /// Zounds' skills, `L?tigo de Seda` in the battle until 2026-11-22: a
    /// database text keeps its icon and stands its accents in.
    #[test]
    fn a_database_text_stands_its_accents_in_and_keeps_its_icons() {
        let glyphs = ScreenGlyphs::new(
            vec![rm2k_snes_text::exfont::icon_of_letter('L').unwrap()],
            Vec::new(),
            99,
        );
        let mut texts = Texts {
            data: Vec::new(),
            offsets: Vec::new(),
            first: 32,
            count: 95,
            glyphs: glyphs.clone(),
        };
        let k = texts.add(&db_text(&glyphs, "$LL\u{e1}tigo de Seda"));
        let bytes = text_bytes(&texts, k);
        let icon = ICON_CODE_FIRST as u8;
        assert_eq!(bytes[..2], [icon, icon + 1]);
        assert_eq!(&bytes[2..], b"Latigo de Seda");
    }

    fn text_bytes(texts: &Texts, k: i64) -> Vec<u8> {
        let (at, len) = texts.offsets[k as usize];
        texts.data[at..at + len].to_vec()
    }

    /// A letter the screens carry is its glyph plus 32, after the icons'
    /// halves; a name loses its icon and keeps its letter. Zounds' `á` and
    /// Unamë's `ë` since 2026-11-22.
    #[test]
    fn a_letter_the_screens_carry_is_its_glyph() {
        let icon = rm2k_snes_text::exfont::icon_of_letter('L').unwrap();
        let glyphs = ScreenGlyphs::new(vec![icon], vec!['\u{eb}', '\u{e1}'], 99);
        let mut texts = Texts {
            data: Vec::new(),
            offsets: Vec::new(),
            first: 32,
            count: 95,
            glyphs: glyphs.clone(),
        };
        let k = texts.add(&db_text(&glyphs, "$LL\u{e1}tigo"));
        let bytes = text_bytes(&texts, k);
        assert_eq!(bytes[2..4], [b'L', 32 + 99 + 1]);
        let k = texts.add(&plain(&glyphs, "$LUnam\u{eb}"));
        assert_eq!(text_bytes(&texts, k), [b'U', b'n', b'a', b'm', 32 + 99]);
        // And one it does not carry is its stand-in.
        let k = texts.add(&plain(&glyphs, "Ni\u{f1}o"));
        assert_eq!(text_bytes(&texts, k), b"Nino");
    }

    /// A screen's byte is its glyph plus 32, so the screens reach glyph
    /// 223 and no further: a letter the font carries past it is shown on
    /// them as its plain stand-in, and nothing wraps around to a low byte.
    #[test]
    fn the_screens_stop_at_glyph_223() {
        let letters = vec!['\u{e1}', '\u{e9}', '\u{ed}', '\u{f3}', '\u{fa}'];
        let glyphs = ScreenGlyphs::new(Vec::new(), letters, 220);
        assert_eq!(glyphs.letters, ['\u{e1}', '\u{e9}', '\u{ed}', '\u{f3}']);
        let mut texts = Texts {
            data: Vec::new(),
            offsets: Vec::new(),
            first: 32,
            count: 95,
            glyphs: glyphs.clone(),
        };
        let k = texts.add(&db_text(&glyphs, "\u{f3}\u{fa}"));
        assert_eq!(text_bytes(&texts, k), [255, b'u']);
    }

    /// What `anim_row_build` in runtime/battle_animation_frames.s does
    /// with a stored frame: erase the tiles the previous one wrote, then
    /// write this one's, each record a tile number and its 32 bytes, up to
    /// the `$FF`. The buffer is never cleared whole, so a frame is right
    /// only if the previous one's tiles are all it has to undo.
    fn build_in(buffer: &mut [u8], previous: Option<&[u8]>, stored: &[u8]) {
        if let Some(previous) = previous {
            for record in previous.chunks(33).take_while(|r| r[0] != 0xFF) {
                let at = record[0] as usize * 32;
                buffer[at..at + 32].fill(0);
            }
        }
        let mut k = 0;
        while stored[k] != 0xFF {
            let at = stored[k] as usize * 32;
            buffer[at..at + 32].copy_from_slice(&stored[k + 1..k + 33]);
            k += 33;
        }
        assert_eq!(k + 1, stored.len(), "bytes after the $FF");
    }

    /// What goes up of a row reaches the last tile its objects read, and in
    /// a 32x32 one that is its corner, drawn or not.
    #[test]
    fn a_row_goes_up_to_the_last_tile_its_objects_read() {
        let mut row = vec![0u8; 64 * 32];
        row[5 * 32 + 31] = 7;
        let read = super::tiles_read(&[[0, 0, 4, 1], [40, 0, 8, 0]]);
        assert_eq!(read, 4 + 3 * 16 + 4);
        let stored = super::row_as_it_goes_up(&row, read);
        assert_eq!(stored[..2], (56u16 * 32).to_le_bytes());
        assert_eq!(stored[2..], row[..56 * 32]);
        let stored = frame_without_gaps(&row, read);
        assert_eq!((stored[0], stored[33], stored[66]), (5, 55, 0xFF));
        assert_eq!(super::tiles_read(&[[0, 0, 9, 0]]), 10);
    }

    /// An object's two words, as `anim_rows_oam` takes them apart.
    #[test]
    fn an_animation_s_object_in_two_words() {
        assert_eq!(
            super::animation_object(&[0x1FF, 0x101, 63, 0]).unwrap(),
            [0xFF, 0x7F, 0x01, 0x01]
        );
        assert_eq!(
            super::animation_object(&[8, 32, 4, 1]).unwrap(),
            [8, 0x88, 32, 0]
        );
        assert!(super::animation_object(&[512, 0, 0, 0]).is_err());
    }

    /// Every frame comes back whole through what the ROM does with it, one
    /// after another in the same buffer: frames with every tile, with none,
    /// with only the first or the last, a tile whose only set byte is its
    /// last or its first, and a run of pseudo-random ones. It was ABL's
    /// `test_animation_frames.py`, against every frame of the game's
    /// animations through the converter's binary, until 2026-11-27; the
    /// ROM side of it stays there, against goldens.
    #[test]
    fn an_animation_frame_comes_back_whole_without_its_gaps() {
        const TILES: usize = 64;
        let empty = vec![0u8; TILES * 32];
        let mut frames: Vec<Vec<u8>> = vec![
            (0..TILES * 32).map(|b| (b % 251) as u8 | 1).collect(),
            empty.clone(),
            {
                let mut f = empty.clone();
                f[..32].fill(0x55);
                f
            },
            {
                let mut f = empty.clone();
                f[(TILES - 1) * 32..].fill(0xAA);
                f
            },
            {
                let mut f = empty.clone();
                f[5 * 32 + 31] = 1;
                f[6 * 32] = 0x80;
                f
            },
        ];
        // A little xorshift: about half the tiles of each frame drawn, so
        // frames in a row share some tiles and not others.
        let mut seed = 0x2545_F491u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for _ in 0..40 {
            let mut f = empty.clone();
            for tile in 0..TILES {
                if next() % 2 == 0 {
                    for b in &mut f[tile * 32..(tile + 1) * 32] {
                        *b = if next() % 4 == 0 { next() as u8 } else { 0 };
                    }
                }
            }
            frames.push(f);
        }
        let stored: Vec<Vec<u8>> = frames
            .iter()
            .map(|f| frame_without_gaps(f, TILES))
            .collect();
        assert_eq!(stored[1].len(), 34, "an empty frame is its last tile");
        assert_eq!(stored[0].len(), TILES * 33 + 1, "a full one, every tile");
        let mut buffer = vec![0u8; TILES * 32];
        for (k, frame) in frames.iter().enumerate() {
            let previous = k.checked_sub(1).map(|p| stored[p].as_slice());
            build_in(&mut buffer, previous, &stored[k]);
            assert!(buffer == *frame, "frame {k} does not come back whole");
        }
    }
}
