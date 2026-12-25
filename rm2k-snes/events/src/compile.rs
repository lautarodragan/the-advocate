//! A page's commands as the bytecode the ROM runs, or nothing if the ROM
//! cannot run all of them.
//!
//! **A page is emitted only if all its commands can be run.** One this
//! compiler does not model leaves the whole page out, and the event does
//! nothing: running half a script would leave the game in a state that
//! does not exist, and a capture taken there would defend it as good.
//!
//! Every operand is resolved here —an RM2k event id to its index in the
//! map's table, a map to its index in the cartridge, a variable to its
//! slot, a text to its offset— so the ROM never looks at the game again.

use crate::codes::*;
use crate::fail::{Bad, Result, Step, Stop};
use crate::game::{frame_of, Command, Game, Sound, FRAME_PREFIX};
use crate::landings::{Followed, Landings, Start};
use crate::losses::{Losses, Origin};
use crate::messages::Messages;
use crate::pages::MapEvents;
use crate::registry::{
    Backdrop, BigPicture, Graphics, Package, PictureKey, Pictures, Songs, Troops, HALF_TRANSPARENT,
    ROUTE_GFX_MAX,
};
use crate::route;
use crate::transparencies::Plane;
use rm2k_rules::leftovers::{Leftover, Leftovers};
use rm2k_rules::whereabouts::{Line, Place, UpByMap};
use rm2k_snes_battle::encounters;
use rm2k_snes_bytecode::events::*;
use rm2k_snes_bytecode::level::Level;
use rm2k_snes_text::refit::refit_measured;
use std::collections::{BTreeMap, BTreeSet, HashMap};

// --- the engine's numbers ------------------------------------------------------

/// RM2k measures waits in tenths of a second, and the ROM in frames.
pub const FRAMES_PER_TENTH: i64 = 6;
/// `DEFAULT_FPS`, which is what the timer counts with.
pub const FRAMES_PER_SECOND: i64 = 60;
/// `Game_Party::SetTimer` stores `seconds * 60 + 59`, not `seconds * 60`.
/// The extra 59 are what makes the first second show whole: without them
/// the timer would show the requested value for a single frame.
const TIMER_EXTRA_FRAMES: i64 = 59;
/// An absurd range of switches is not unrolled: better not to run the page
/// than to emit thousands of opcodes for one line.
const MAX_RANGE: i64 = 64;
/// How many switches the ROM's table can hold at most: every switch RM2k's
/// editor makes, 1 to 5000 —and 0, which none is—, a bit each in the
/// `SWITCHES` segment of far RAM: see `rm2k-snes/cartridge/src/banks.rs`.
/// How many it does hold is the game's: [`Indices::switch_top`].
///
/// Until 2026-12-15 it was 2048, the 256 bytes a byte reaches —the parallel
/// common events' table carried the byte their switch is in in one, see
/// `compar_table` in rm2k-snes-mapdata—, when the most a game had named was
/// 1643, Vampires Dawn's. Unterwegs in Düsterburg reads 2,503 switches, up
/// to 4002.
pub const SWITCH_TABLE_MAX: i32 = 5001;
/// The equipment slots of an actor: weapon, shield, armor, helmet and
/// accessory.
const EQUIPMENT_SLOTS: i64 = rm2k_rules::actor::EQUIPMENT_SLOTS as i64;
/// The highest variable slot: a slot is a word in the bytecode, and a
/// slot times two —its offset in far RAM— still has to leave the top two
/// bits free, which `OP_CELL_TEST` carries `CELL_Y` and `CELL_REFRESH` in.
/// RM2k's variables stop at 5,000, so this never binds; until 2026-12-07
/// the slot was a byte, and Vampires Dawn lost every page that named one of
/// its variables past the 256th.
pub const VAR_SLOT_MAX: usize = 0x1FFF;
/// How many steps a `MovePicture` can have to fit in `OP_PICTURE_MOVE`'s
/// byte. The two of the "1 year earlier" page —see `compile_picture`— last
/// 210 and 120 frames, a step each.
const PICTURE_STEPS_MAX: i64 = 255;
/// And how many frames it can last: past 255 its ramp steps every second one,
/// past 510 every third, and so on up to every eighth, [`PICTURE_PACES`],
/// which is what the three bits of [`PICTURE_PACE`] and the console's own
/// byte of each slot hold. Vampires Dawn's map 88 fades its sentences in for
/// five seconds, 300 frames; until 2026-12-19 a small picture's move past 255
/// was left out whole, and one shown transparent never appeared; and until
/// 2026-12-23 one past 510, and the third card of Desert Nightmare's credits,
/// which goes up for 1200, stayed under the screen. One past this is still
/// left out, and said.
const PICTURE_PACES: i64 = 8;
const PICTURE_FRAMES_MAX: i64 = PICTURE_PACES * PICTURE_STEPS_MAX;
/// And a big picture's: its frames are a word, and the console divides them
/// into as many steps as fit a byte —every second frame past 255, every third
/// past 511…— for its tone, its transparency, its wave and its slide; its
/// scroll up and down moves every frame, however long. See `big_move_fx`
/// and `big_y_step` in the runtime's `big_picture.s`. The limit is what that
/// division takes: the frames' high byte plus one, in a byte. Until
/// 2026-12-23 one past 510 frames was done in 510, arriving early, and The
/// Longing Ribbon's credits go up for 3360; until 2026-12-07 a big picture's
/// move past 255 was left out whole.
const BIG_FRAMES_MAX: i64 = 0xFEFF;

/// `OP_PANORAMA`'s picture that keeps the one there is: `PANO_KEEP_IMAGE`
/// in `pano.s`.
const KEEP_PANORAMA: u8 = 0xFF;
/// How deep a `CallEvent` nests **when pasted** —a parallel page's calls,
/// and the rest `compile_call` cannot make a call—. It is not an abstract
/// precaution: a common event can call itself —the body in place would be
/// infinite— and two can call each other, as Vampires Dawn's 25 and 26 do.
/// A call compiled as a call does not count against it: its depth is the
/// console's stack, `CALL_LEVELS`, and `map_pages` reports the chains that
/// go past it.
pub(crate) const CALL_MAX: usize = 4;

// ControlSwitches: the first parameter says where the ids come from and the
// last what to do with them (liblcf, ControlSwitches::Operation).
const SWITCH_SINGLE: i64 = 0;
const SWITCH_RANGE: i64 = 1;
const SWITCH_ON: i64 = 0;
const SWITCH_TOGGLE: i64 = 2;
// ControlVars: the operations, where the operand comes from, and the "other"
// ones and a character's coordinates.
//
// The operations, all of RM2k's and numbered from 0 to 5: set, add, subtract,
// and since 2026-10-14 multiply, divide and modulo, which the ROM does as
// easyrpg's `VarMult`, `VarDiv` and `VarMod` do —see `var_arith` in
// runtime/variable_arithmetic.s—. The compiler only tells set apart and checks
// the range; the ROM tells the rest apart, with its own constants.
// Which variables it writes, `[0]`: one, a range, or the one another
// variable's value names (liblcf, ControlVariables::Target... in
// `CommandControlVariables`, easyrpg's `DecodeTargetEvaluationMode`).
const VAR_ONE: i64 = 0;
const VAR_RANGE: i64 = 1;
const VAR_POINTER: i64 = 2;
pub const VAR_SET: i64 = 0;
const VAR_ADD: i64 = 1;
const VAR_DIVIDE: i64 = 4;
const VAR_MODULO: i64 = 5;
// And where the operand comes from, with the RM2k number: a constant, another
// variable, a random number between a and b, or "other", which here are the
// gold and the seconds the timer has left. The random one takes any range in
// the signed word; until 2026-10-14 it had to be narrower than 256.
pub const VAR_CONSTANT: i64 = 0;
pub const VAR_VARIABLE: i64 = 1;
/// And the variable whose number another one holds, `V[V[a]]`: its operand
/// is the slot of the one that holds it, as `VAR_VARIABLE`'s.
const VAR_POINTED: i64 = 2;
const VAR_RANDOM: i64 = 3;
// And kind 4, an item: `a` the item and `b` which count, those of
// `ControlVariables::Item`: 0 how many the party carries, 1 how many its
// members have equipped. See `var_item_count` in runtime/variable_arithmetic.s.
const VAR_ITEM: i64 = 4;
const ITEM_COUNT_EQUIPPED: i64 = 1;
// And kind 6: **a character's coordinates**. The sub-operands are those of
// easyrpg-player's `ControlVariables::Event` —the `op` of
// `game_interpreter_control_variables.cpp`—: 0 the map id, 1 x, 2 y, 3 where
// it faces, 4 and 5 the screen coordinates and 6 the event id. They are not
// from memory, which is the house rule.
//
// Of the 829 times the game uses it, **827 ask for x or y** and the other two
// for the screen x and y. So the ROM does 0, 1, 2, 4 and 5, and the rest does
// not compile:
//
// * **3** returns 8, 6, 2 or 4 —the numeric keypad— and not 0..3, and none of
//   the nine games asks for it (2026-11-20);
// * **6** is the Maniac patch's, not RM2k's: RPG_RT 2000 answers 0.
//
// **0**, the map id, is the RM2k id and not the cartridge's index, as
// `MemorizeLocation` writes it: the ROM reads it from `map_rm2k`. RPG_RT
// answers it only for the hero: **for an event it is always 0** —an RPG_RT
// defect easyrpg copies for 2000—, so an event's compiles to that constant.
// It was left out until 2026-11-20, when Desert Nightmare's item use
// —common event 20, every puzzle of the game— turned out to ask for the
// hero's.
//
// **4** and **5** are pixels of **RM2k's** 320x240 screen and not of the
// console's: the ROM works out where RM2k's display would be, the same one
// the pictures are placed on —`pic_on_map`—, so the number is the original
// game's and a `ShowPicture` by those variables lands on the character. They
// were left out until 2026-10-11, when the pictures still did not speak
// RM2k's screen; the two uses are map 207's smoke over its chimney.
pub const VAR_CHARACTER: i64 = 6;
// And kind 5, an actor's data, with `ControlVariables::Actor`'s numbers: 0
// the level, 1 the experience, 2 to 5 the HP, the SP and their maximums, 6
// to 9 attack, defense, spirit and agility with the equipment, and 10 to 14
// the equipped items. The ROM does all fifteen —`actor_stat` in
// runtime/level.s and `actor_stat_other` in runtime/actor_stats.s— and the
// experience is the one that does not fit: see the arm.
const VAR_ACTOR: i64 = 5;
const ACTOR_STAT_LEVEL: i64 = 0;
const ACTOR_STAT_EXP: i64 = 1;
const ACTOR_STAT_ACCESSORY: i64 = 14;
// And kind 7, "other", with `ControlVariables::Other`'s numbers: 0 the gold,
// 1 the seconds the timer has left and 2 how many are in the party
// —`GetActors().size()`, what Vampires Dawn's summons ask before calling
// one—. The rest —saves, battles, wins, defeats, escapes, MIDI ticks— the
// ROM does not count.
const VAR_OTHER: i64 = 7;
// And kind 8, an enemy's datum: `a` its place in the troop, from 0 as
// `Game_EnemyParty::GetEnemy` counts —after the troop is fitted, see
// `fit` in rm2k-snes-battle—, and `b` which, `ControlVariables::Enemy`'s:
// 0 the HP, 1 the SP, 2 and 3 their maximums, 4 to 7 attack, defense,
// spirit and agility, the effective ones. 8, the id, is the Maniac patch's.
// The ROM reads them from the battle's combatants —`enemy_stat` in
// runtime/battle_events.s—, and with no enemy at that place answers 0, as
// easyrpg does for a bad index.
pub const VAR_ENEMY: i64 = 8;
const ENEMY_STAT_AGILITY: i64 = 7;
/// How many enemies a battle holds: the places `VAR_ENEMY` and
/// `COND_BATTLE_TARGET` can name.
const BATTLE_ENEMIES_MAX: i64 = rm2k_snes_battle::db::ENEMIES_MAX as i64;
const OTHER_GOLD: i64 = 0;
// From 3 to 7 how many saves, battles, victories, defeats and escapes. 8, where
// the song is, and 9, RM2k 2003's second timer, are not there.
const OTHER_ESCAPES: i64 = 7;
const CHARACTER_MAP: i64 = 0;
const CHARACTER_X: i64 = 1;
const CHARACTER_Y: i64 = 2;
const CHARACTER_SCREEN_X: i64 = 4;
const CHARACTER_SCREEN_Y: i64 = 5;
const CMP_EQUAL: i64 = 0;
const CMP_NOT_EQUAL: i64 = 5;
/// The top bit of the **flags byte** of every opcode that writes a variable
/// —the operation in OP_VAR, the flags in OP_KEY, the mode in OP_TERRAIN and
/// in OP_LOCATION—: whether this write asks for the page refresh.
///
/// It is `Game_Map::SetNeedRefreshForVarChange`, which does **not** mark the
/// refresh for any write: it asks the `map_cache`, which has the list of the
/// variables some page condition of the loaded map looks at. Here that
/// question does not need to be run: who looks at what is static per map and
/// a page's bytecode is compiled **for its map**, so the converter answers it
/// —`refresh`— and on the console what is left is a `bpl`.
///
/// Without this the port ran at **30 frames per second in half of Lashe
/// City**: maps 8, 20, 23, 26, 28 and 32 have a parallel page that writes
/// four variables per frame —the hero's coordinates against an event's— and
/// each write asked for the whole refresh, which on map 8 is 68 events and
/// 106 pages and **does not fit in a frame**. None of those four variables is
/// looked at by any page condition, neither there nor on any other map of the
/// game.
///
/// **Until 2026-09-27 the bit went in the slot**, which that way fit in seven
/// bits: 128 variables. The game names 127, and `MemorizeLocation` and
/// `RecallToLocation` add nine more —127 to 129 of the droid tutorial and
/// `DisplayNameMenu`, 158 to 160 and 169 to 171 of the opening menus—, so the
/// bit moved to the flags byte, which in the three opcodes had the top one
/// free, and the slot was left at eight bits: 256, which is what far RAM
/// reserves between `FAR_VARIABLES` and `FAR_ITEMS`.
pub const VAR_REFRESH: i64 = 0x80;
// TimerOperation. The parameters are (operation, where the seconds come from,
// seconds, visible, in battle): liblcf, TimerOperation::Operation.
const TIMER_SET: i64 = 0;
const TIMER_START: i64 = 1;
const TIMER_STOP: i64 = 2;
/// The other value takes the seconds from a variable.
const TIMER_FIXED_SECONDS: i64 = 0;
/// The timer's fourth operation: the seconds from a variable. RM2k's three
/// are 0, 1 and 2.
const TIMER_SET_VAR: i64 = 3;
// ConditionalBranch: the kinds, and the actor's questions.
pub const COND_SWITCH: i64 = 0;
pub const COND_VARIABLE: i64 = 1;
/// `OP_CHOICE`'s cancel byte when cancel picks past the options: the
/// table's last entry is cancel's alone, and the cursor does not reach it.
/// See `op_choice`.
const CANCEL_PAST: i64 = 0xFF;
/// The timer's seconds: `CommandConditionalBranch` case 2.
pub const COND_TIMER: i64 = 2;
const COND_GOLD: i64 = 3;
const COND_ITEM: i64 = 4;
pub const COND_ACTOR: i64 = 5;
const COND_FACING: i64 = 6;
/// Whether the page was started by the decision key: `CommandConditionalBranch`
/// case 8. Answered when compiling: see [`decision_key`].
const COND_DECISION_KEY: i64 = 8;
/// A troop page's `ConditionalBranch_B` 4 and 5, which `as_map_command` in
/// [`crate::troops`] gives these kinds, past every map branch's: whether the
/// enemy at a place is the one the action being done targets alone, and
/// whether the actor doing it chose a command. RPG Maker 2003's
/// —`IsRPG2k3Commands` in easyrpg's `CommandConditionalBranchBattle`—: in a
/// 2000 game both are always no. The console keeps the action's actor, its
/// command and its lone target from when an actor acts until the battle
/// ends —`ba_acting` in the runtime—, as easyrpg's `Scene_Battle_Rpg2k3`
/// sets them before each action of the party and an enemy's leaves them.
pub const COND_BATTLE_TARGET: i64 = 0x40;
pub const COND_BATTLE_COMMAND: i64 = 0x41;
const COND_ACTOR_IN_PARTY: i64 = 0;
pub const COND_ACTOR_NAME: i64 = 1;
pub const COND_ACTOR_LEVEL: i64 = 2;
pub const COND_ACTOR_HP: i64 = 3;
pub const COND_ACTOR_SKILL: i64 = 4;
pub const COND_ACTOR_EQUIPMENT: i64 = 5;
pub const COND_ACTOR_STATE: i64 = 6;
// The route targets. 10002 to 10004 are the vehicles —boat, ship, airship—,
// which do not exist here.
pub const ROUTE_HERO: i64 = 10001;
/// "This event", the page's owner.
pub const ROUTE_THIS_EVENT: i64 = 10005;
// ChangePartyMembers: the first parameter says whether it adds or removes, the
// second where the actor's id comes from, and the third the id. From liblcf
// and `Game_Interpreter::CommandChangePartyMember` in easyrpg-player.
const PARTY_ADD: i64 = 0;
const PARTY_REMOVE: i64 = 1;
pub const PARTY_FIXED_ID: i64 = 0;
// ChangeEventLocation: `p[1]` 0 is the written cell, 1 reads it from
// variables, and there is no third: `CommandChangeEventLocation` has two
// branches and nothing else.
const PLACE_CONSTANT: i64 = 0;
const PLACE_BY_VARIABLE: i64 = 1;
// OP_LOCATION: recalling, and the refresh bits of the three writes —the map,
// x and y—.
const PLACE_JUMP: u8 = 0x01;
const PLACE_REFRESHES: [u8; 3] = [0x80, 0x40, 0x20];
// PanScreen's four operations. ABL uses only `pan` and `reset`; Sunset over
// Imdahl and Zounds lock and unlock the camera too.
const PAN_LOCK: i64 = 0;
const PAN_UNLOCK: i64 = 1;
const PAN_SHIFT: i64 = 2;
const PAN_RETURN: i64 = 3;
/// The camera's units inside RM2k: `SCREEN_TILE_SIZE`, that is 1/16 of a
/// pixel, with a 16-pixel cell worth 256. Keeping them is not a whim: speed
/// 2 moves the camera **half a pixel per frame**, and in whole pixels that
/// cannot be counted.
const PAN_UNIT: i64 = 256;
// KeyInputProc's flags: see the command's arm.
/// Bit 0 on purpose: `key_value` reads it with an `lsr`.
const KEY_WAIT: i64 = 0x01;
const KEY_DIRS: i64 = 0x02;
const KEY_DECISION: i64 = 0x04;
const KEY_CANCEL: i64 = 0x08;
const KEY_START: i64 = 0x10;
/// Select's own bit in the pad on purpose: `key_value` ands one with the other.
const KEY_SHIFT: i64 = 0x20;
// The three permissions, and their bit in `FAR_ACCESS`. The bits mean
// "forbidden" so that the reset's zero is "everything allowed", which is how
// RM2k starts. $80 is the menu request —`menu_calling`— and it is not a
// permission.
//
// The operand is the bit and not the permission's number, and that is from the
// third round: the ROM got it with an `inc a` on the number, which gives $01
// and $02 for the first two and **$03 for the third**, that is forbidding the
// other two things at once. With the bit set by the converter the opcode has
// no math to do and accepts whatever permissions are needed.
const ACCESS_BIT: [u8; 3] = [0x01, 0x02, 0x04];
// ChangeScreenTransitions: `[which, transition]`. See the command's arm.
const TRANSITION_ERASE: i64 = 0;
const TRANSITION_SHOW: i64 = 1;
const RM2K_TRANSITION_MOSAIC: i64 = 17;
/// The cut and "none", which both compile to the cut, erasing and showing.
const RM2K_CUT_TRANSITIONS: [i64; 2] = [19, 20];
// What the bytecode carries: what the ROM does, and not the RM2k number.
const TRANSITION_FADE: u8 = 0;
const TRANSITION_MOSAIC: u8 = 1;
const TRANSITION_CUT: u8 = 2;
/// `EraseScreen` and `ShowScreen` with -1: whatever the teleport's is when
/// the command runs. See their arm.
const TRANSITION_TELEPORTS: u8 = 0xFF;

/// The facing a `Teleport` leaves the hero with, as the runtime counts it
/// —0 up, 1 right, 2 down, 3 left—, or `None` to keep his. It is RPG Maker
/// 2003's fourth parameter, 1 to 4 in that order and 0 to keep it:
/// `Game_Interpreter_Map::CommandTeleport`'s "RPG2k3 feature",
/// `parameters[3] - 1`. An RM2k `Teleport` has three parameters. Any other
/// number is not one the editor writes, and is taken as keeping it.
///
/// The converter asks the same of the whole cartridge to decide whether the
/// runtime assembles `OP_TELEPORT_FACING`, which without it ends the page:
/// both have to answer from here.
pub fn teleport_facing(parameters: &[i32]) -> Option<u8> {
    match parameters.get(3) {
        Some(&p @ 1..=4) => Some(p as u8 - 1),
        _ => None,
    }
}
// ShowBattleAnimation: the kinds of entry of its timeline. See
// `compile_animation`.
const ANIM_SOUND: u8 = 0;
const ANIM_SCREEN_FLASH: u8 = 1;
const ANIM_FLASH: u8 = 2;
/// Its last entry: the animation is over. See `compile_animation`.
const ANIM_OVER: u8 = 3;
/// Ten, which is how long RM2k's lasts, and **even** on purpose: the screen
/// flash works in two phases according to the parity of what it has left
/// —see `flash_tick`—, and a `FlashScreen` of the game always lasts tenths
/// times six. With eleven the first phase was the even one, a path no page
/// takes and that therefore tests nothing: the `animation` case showed it.
const ANIM_FLASH_FRAMES: u8 = 10;
/// "This animation is not drawn", and it is used by the ones RM2k repeats
/// three by three to cover the screen —`global`—, which are not done.
const ANIM_NO_DRAWING: u8 = 0xFF;
/// "Screen" scope: goes to the center, no target.
const ANIM_TARGET_SCREEN: u8 = 0xFF;
/// And a `global` one: see `compile_animation`.
const ANIM_TARGET_GLOBAL: u8 = 0xFE;
// EnemyEncounter. Where the backdrop comes from, parameter [2] of
// `CommandEnemyEncounter`: 0 the local one —the map's, or that of the terrain
// the hero stands on: it is `Game_Map::SetupBattle`—, 1 the one the command
// names and 2 that of a given terrain, which is RM2k3's.
const BATTLE_BACKDROP_OF_PLACE: i64 = 0;
const BATTLE_BACKDROP_OF_COMMAND: i64 = 1;
/// The escape parameter: 0 cannot, 1 ends the event processing, 2 has its
/// handler. Only 1 is asked about: `abort_on_escape` in easyrpg's
/// `CommandEnemyEncounter`, whose continuation calls `EndEventProcessing`
/// instead of `SetSubcommandIndex`. Here escaping goes to an `OP_DONE` put
/// right after the battle for it, which ends the whole page —a battle inside
/// a `CallEvent` compiled in place ends the caller too, which is what
/// `EndEventProcessing` does to the whole interpreter—.
const BATTLE_ESCAPE_ENDS: i64 = 1;
const BATTLE_DEFEAT_GAME_OVER: i64 = 0;
/// The destination that means "this does not continue: this is a Game
/// Over". It goes in the defeat's place when the `EnemyEncounter` carries
/// `defeat_mode` 0, which in RM2k is `Scene_Gameover`. It is an impossible
/// destination —all three are absolute within the page and none in the game
/// reaches 64 KB— so no new opcode or extra byte per battle is needed. The
/// ROM looks at it in `op_battle`.
const BATTLE_LOSE: usize = 0xFFFF;
/// `escape_mode` 0: the battle cannot be escaped from, which is easyrpg's
/// `args.allow_escape = (escape_mode != 0)`.
const BATTLE_NO_ESCAPE_MODE: i64 = 0;
/// The destination that means "this battle cannot be escaped from": it goes
/// in the escape's place with `escape_mode` 0, where that destination is
/// never taken, and the ROM's `op_battle` reads it before fighting to leave
/// the Escape command out. Like `BATTLE_LOSE`, an impossible destination,
/// so no new opcode or extra byte per battle is needed. Since 2026-10-04.
const BATTLE_NO_ESCAPE: usize = 0xFFFE;
/// The three handlers, in the order their destinations go in the opcode.
const BATTLE_HANDLERS: [i32; 3] = [VICTORY_HANDLER, ESCAPE_HANDLER, DEFEAT_HANDLER];
/// RM2k shows four options at most, and `GetChoices(4)` discards the ones
/// with a higher index. The ROM's window has four lines, so the cap is the
/// same on both sides.
const CHOICE_MAX: i64 = 4;
/// The editor's "cancel branch": `cancel_type` 5, and its body is a
/// `ShowChoiceOption` with index 4, past the four the window shows.
/// `choice_result` is `cancel_type - 1`, so cancelling runs it.
const CANCEL_BRANCH: i64 = 5;
/// The most digits an `InputNumber` asks for that the ROM takes: seven,
/// RPG_RT's cap —its variables go to 9,999,999—. The ROM writes the number
/// into a sixteen-bit variable saturating, or whole into a wide one —see
/// `number_value` in runtime/number_input.s—, and its line is a cursor
/// column and a digit per digit: fourteen letters.
const NUMBER_DIGITS_MAX: i64 = 7;
// Where the two destinations go inside `OP_CELL_TEST` —see its declaration
// in rm2k-snes-bytecode—, and
// the top two bits of each write, over the variable's offset: y instead of
// x, and the refresh. See `cell_test` in runtime/interpreter_cells.s.
const CELL_DEST_A: usize = 10;
const CELL_DEST_B: usize = 16;
const CELL_Y: i64 = 0x4000;
const CELL_REFRESH: i64 = 0x8000;
// Encounters: RM2k's table as (minimum ratio, pmod exponent), and the rate
// every step adds —the terrain's, 100 in the game this was measured on—.
//
// Everything here comes from easyrpg-player —`Game_Player::UpdateEncounterSteps`,
// `Game_Map::GetEncountersAt` and `Game_Map::PrepareEncounter`— and not from
// intuition, which in this repo has already cost three times.
//
// **Where the data lives**: not in the `.lmu` but in the tree, `RPG_RT.lmt`.
// Each node —map or *area*— carries `encounters` (a list of troops),
// `encounter_steps` (25 by default, 0 = off) and `area_rect`. An area is a
// type 2 node: it has no `.lmu`, hangs from a map and covers a rectangle of
// it.
//
// **How it triggers**, step by step of the hero and only those from the pad
// —a forced route leaves through `IsMoveRouteOverwritten` before `IncSteps`,
// so it does not count—:
//
//     accumulated += encounter_rate of the terrain it stands on
//     ratio = accumulated / encounter_steps         (integer)
//     while ratio >= TABLE[idx + 1][0]: idx++       (idx never goes down)
//     p = (1 / encounter_steps) * pmod * (rate / 100)
//     if it hits, accumulated = 0 and idx = 0, and an encounter is pending
//
// The pending one is collected on the next frame, with the hero already
// standing: the map's troops plus those of each area covering its cell are
// gathered and one is chosen at random. If there is none —the hero is outside
// all areas— nothing happens, which is what `PrepareEncounter` does when it
// returns `false`.
//
// **One simplification, measured over the whole game** and enforced by
// `abl/tests/tooling/test_encounters.py` in the-advocate-ports, which is what
// keeps it from becoming a lie the day someone touches the data: **no troop
// filters by terrain**. The 129 the encounters name have an empty
// `terrain_set`, and in RM2k empty means "on all of them". The terrain's
// rate does count, since 2026-11-01: see `encounter_step` in
// `runtime/encounters.s`.
//
// The model stays in integers, which is what the console can do without
// floating point: `rm2k-snes-battle`'s `encounters` has it, and this
// compiler takes from there the numbers `ChangeEncounterSteps` carries.
// --- the battle's audio -----------------------------------------------------
//
// All from the LDB, nothing made up: the battle song, the victory one and the
// effects `Game_System::GetSystemSE` hands out. Who sounds at what moment
// comes from easyrpg-player and **not from memory**, which is this repo's
// rule:
//
//   battle_music      `Scene_Battle`, on construction
//   battle_end_music  `Scene_Battle_Rpg2k`, on winning (BGM_Victory)
//   dodge_se          `AlgorithmBase::GetFailureSe`: the hit that misses
//   enemy_attack_se   `Normal::GetStartSe` with the enemy as source
//   enemy_damaged_se  the hit's `eMessage` sub-state, enemy target
//   actor_damaged_se  same, party target
//   enemy_death_se    `ProcessBattleActionDeath`
//   escape_se         `Scene_Battle_Rpg2k`, when the party escapes
//
// In the game this was measured on `battle_se` —the battle-start one— is
// "(OFF)", so nothing is registered for it: a name that does not resolve to
// any file still goes into the tables but would take up an entry that is
// forever silent.
//
// **This is registered inside the compilation** —`battle_audio`, when
// compiling the `EnemyEncounter`— and not in the converter: the `Songs`
// indices are carried by the bytecode of each `PlayBGM` and each `PlaySound`,
// so everyone who compiles pages has to number the same way, and a song noted
// from outside would shift all the ones after it.
/// The battle's effects. The order is the contract with the ROM: the
/// converter emits `BA_SE_<n>` with the index each one got from `Songs`, in
/// this order.
pub const BATTLE_AUDIO_SE: [&str; 7] = [
    "dodge_se",
    "enemy_attack_se",
    "enemy_damaged_se",
    "actor_damaged_se",
    "enemy_death_se",
    "escape_se",
    // The one from 2026-09-13, when the battle started letting items be
    // used: easyrpg's `Item::GetStartSe`, which is the LDB's `item_se`.
    "item_se",
];
/// `WeatherEffects`' rain and sandstorm, the two types the ROM draws
/// —`WEATHER_RAIN` in runtime/rain.s and `WEATHER_SAND` in
/// runtime/sandstorm.s—; between them come snow and fog.
const WEATHER_RAIN_TYPE: i64 = 1;
const WEATHER_SAND_TYPE: i64 = 4;

/// A name RM2k uses to say "nothing": neither the song nor the effect exist.
pub const AUDIO_OFF: [&str; 2] = ["", "(OFF)"];

/// Commands accepted while doing nothing, because doing nothing does not
/// show. It is the same criterion as the doors', and it has to be applied
/// with the same distrust: if the command changes something we do draw, it
/// does not go here.
///
/// Empty since 2026-10-04: `MessageOptions` was here, as "where and how the
/// message window is drawn, which without messages is drawn nowhere", and
/// that held for the page that had it but not for the ones after it —it is
/// state, and it lasts—. It is `OP_MESSAGE_OPTIONS` now.
const IGNORABLE: [i32; 0] = [];
/// And this is something else, and the difference matters. The ones above
/// do nothing because there is nothing to do. The ones here **do** do
/// something and the ROM does not do it; they are accepted anyway because
/// what they leave undone does not appear on the screen being compared, and
/// in exchange they let pages run that would otherwise be left out whole.
///
/// It is a debt, not an equivalence, and that is why it is in a separate
/// list with its own name: whoever adds something here has to be able to
/// say what breaks. Each one's is in its arm of [`compile_command`].
///
/// `CallEvent` **is no longer here**: since 2026-09-12 it is compiled in
/// place, see `compile_call`. What is left of that is that a call whose
/// target does not compile is skipped just like before, and that is decided
/// in there and not in this list: the command itself is no longer a whole
/// debt. Neither is `PlayBGM`, which is done since the songs have a
/// registry: see its arm.
pub const ACCEPTED_UNDONE: [i32; 6] = [
    SHOW_PICTURE,
    MOVE_PICTURE,
    ERASE_PICTURE,
    CHANGE_SYSTEM_BGM,
    CHANGE_HERO_TITLE,
    PLAY_MOVIE,
    // `ChangeActorFace` is not here since 2026-12-14: the menu and the slot
    // screen show the face it gives. See its arm.
    // `ChangeMapTileset` is not here since 2026-11-23: on a map the
    // converter made its variants of it is done, and elsewhere it is a
    // loss of its own, `tileset-not-changed`. See its arm.
];

/// What cuts an exit `PlayBGM` before the jump: branches, choices, battles,
/// calls and loops —with them, what follows is no longer a single line—, and
/// the jumps whose destination is not always known —`RecallToLocation` and
/// `PlayMemorizedBGM`—, which are taken as not leaving. The effects too, but
/// those show in `Songs::requested`, which also counts an animation's.
const CUT_THE_EXIT: [i32; 24] = [
    COND_BRANCH,
    COND_ELSE,
    COND_END,
    SHOW_CHOICE,
    SHOW_CHOICE_OPTION,
    SHOW_CHOICE_END,
    ENEMY_ENCOUNTER,
    END_BATTLE,
    CALL_EVENT,
    SHOW_INN,
    INN_STAY,
    INN_NO_STAY,
    INN_END,
    SHOP_TRANSACTION,
    SHOP_NO_TRANSACTION,
    SHOP_END,
    RECALL_TO_LOCATION,
    PLAY_MEMORIZED_BGM,
    VICTORY_HANDLER,
    ESCAPE_HANDLER,
    DEFEAT_HANDLER,
    LABEL,
    JUMP_TO_LABEL,
    LOOP,
];
/// And `BreakLoop`, `EndLoop` and `EndEventProcessing`.
const CUT_THE_EXIT_TOO: [i32; 3] = [BREAK_LOOP, END_LOOP, END_EVENT_PROCESSING];

// --- what the compiler knows before compiling anything -------------------------

/// The indices of the whole game, built once before compiling anything:
/// see [`crate::indices`].
#[derive(Debug, Clone)]
pub struct Indices {
    /// RM2k variable to its slot in the ROM.
    pub variables: BTreeMap<i32, usize>,
    /// The wide variables, to the slot of their high word: see
    /// [`crate::indices::wide`]. Their low word is in `variables`.
    pub wide: BTreeMap<i32, usize>,
    /// (actor, skill) to its bit in `FAR_SKILL`.
    pub skills: BTreeMap<(i32, i32), usize>,
    /// Actor to the name `\N[n]` bakes into the text: see
    /// [`crate::indices::add_names`].
    pub hero_names: BTreeMap<i32, String>,
    /// Every name an actor can be given, as (actor, name), each once: a
    /// `ChangeHeroName`'s, and what a branch asks of an actor the player
    /// names: see [`crate::indices::add_names`]. `OP_CHANGE_NAME` names one
    /// by its place here, and the converter writes their texts in the same
    /// order.
    pub renames: Vec<(i32, String)>,
    /// The actors some `EnterHeroName` lets the player name.
    pub typed: Vec<i32>,
    /// The movies the cartridge's pages play, by name in lowercase:
    /// `OP_MOVIE` names one by its place here, which is its row of the
    /// ROM's `movie_table`. Empty in a game that plays none, or whose
    /// project does not ask for them: see [`crate::Request::movies`].
    pub movies: Vec<String>,
    /// Every face a `ChangeFaceGraphic` names, as (FaceSet, index,
    /// mirrored), each once: see [`crate::indices::faces`]. `OP_FACE` names
    /// one by its place here, and the converter draws them in the same
    /// order. Empty in a game that never shows a face in a box, which is
    /// what tells the compiler not to make room for one.
    pub faces: Vec<crate::indices::Face>,
    /// Every face a `ChangeActorFace` gives an actor, as (actor, FaceSet,
    /// index), each once: see [`crate::indices::actor_faces`].
    /// `OP_ACTOR_FACE` names one by its place here, from one, and the
    /// converter puts them in ROM in the same order.
    pub actor_faces: Vec<crate::indices::ActorFace>,
    /// The highest switch the game names anywhere: see
    /// [`crate::indices::switch_top`]. The ROM's table holds 0 to it and no
    /// more, so a command, a branch or a condition past it does not
    /// compile: it would read or write whatever RAM follows the table.
    pub switch_top: i32,
    /// The switch the harness's test pages may turn on: the one the
    /// request asks for, or the first above it the game does not name. See
    /// [`crate::indices::test_switch`]. None if the request asks for none.
    pub test_switch: Option<i32>,
    /// Which variables some page condition of any of the game's maps looks
    /// at: what a write without a map asks a refresh for. See `refresh`.
    /// None, the tests' default, is "not known", and every such write asks.
    pub watched: Option<BTreeSet<i32>>,
}

/// Only the tests use it: without a game, the table holds every switch it
/// can, and the tests that look at the bound set it.
impl Default for Indices {
    fn default() -> Indices {
        Indices {
            variables: BTreeMap::new(),
            wide: BTreeMap::new(),
            skills: BTreeMap::new(),
            hero_names: BTreeMap::new(),
            renames: Vec::new(),
            typed: Vec::new(),
            movies: Vec::new(),
            faces: Vec::new(),
            actor_faces: Vec::new(),
            switch_top: SWITCH_TABLE_MAX - 1,
            test_switch: None,
            watched: None,
        }
    }
}

impl Indices {
    /// Whether the ROM's switch table holds switch `number`.
    pub fn holds_switch(&self, number: i64) -> bool {
        (0..=self.switch_top as i64).contains(&number)
    }

    pub fn variable_slot(&self, number: i64) -> Step<u16> {
        let slot = *i32::try_from(number)
            .ok()
            .and_then(|n| self.variables.get(&n))
            .ok_or(Stop::Cannot)?;
        if slot > VAR_SLOT_MAX {
            return Err(Stop::Cannot);
        }
        Ok(slot as u16)
    }

    /// The actors whose name changes: first the ones the player names, and
    /// then the ones some `ChangeHeroName` renames, in the order of their
    /// first rename. Each one's place is its byte of far RAM, which says
    /// which of [`Indices::renames`] it carries, and a typed one's is also
    /// its letters'. See `actor_name_txt` in the runtime's `actor_names.s`.
    pub fn renamed_actors(&self) -> Vec<i32> {
        let mut out = self.typed.clone();
        for (a, _) in &self.renames {
            if !out.contains(a) {
                out.push(*a);
            }
        }
        out
    }

    /// The actors some `ChangeActorFace` changes, in the order of their
    /// first change: each one's place is its byte of far RAM, which says
    /// which of [`Indices::actor_faces`] it carries. See `actor_face_now` in
    /// the runtime's `actor_faces.s`.
    pub fn refaced_actors(&self) -> Vec<i32> {
        let mut out: Vec<i32> = Vec::new();
        for (a, _, _) in &self.actor_faces {
            if !out.contains(a) {
                out.push(*a);
            }
        }
        out
    }

    /// Whether `\N[n]` of `actor` is written when the box opens: the
    /// leader, and an actor whose name changes.
    pub fn name_at_run_time(&self, actor: i32) -> bool {
        actor == 0 || self.typed.contains(&actor) || self.renames.iter().any(|(a, _)| *a == actor)
    }

    fn skill_slot(&self, actor: i64, skill: i64) -> Step<i64> {
        match (i32::try_from(actor), i32::try_from(skill)) {
            (Ok(a), Ok(s)) => self
                .skills
                .get(&(a, s))
                .map(|&v| v as i64)
                .ok_or(Stop::Cannot),
            _ => Err(Stop::Cannot),
        }
    }
}

/// The decisions of the game's project file about its sound effects: which
/// ones play with another sample on some map, which ones the routes and the
/// troops leave out of their package. **The game's decisions by ear**, in
/// its project file —`[sound_effects]`— with the reason for each.
#[derive(Debug, Clone, Default)]
pub struct SoundSettings {
    /// (name in RM2k, map id) and the sample that plays there instead. Each
    /// one is one more sound effect, but not one more directory entry: it
    /// shares a place with those of the other packages. From
    /// `[sound_effects] per_map`.
    pub per_map: Vec<(String, i64, String)>,
    /// Per map, the effects that forced move routes ask for —move command
    /// 35, see `ROUTE_SOUND`— and that **do not fit** in their map's audio
    /// package: None is all of them. From `[sound_effects]
    /// route_effects_left_out`.
    pub route_left_out: Vec<(i64, Option<BTreeSet<String>>)>,
    /// The troop pages' effects that **do** go into the battle's package.
    /// From `[sound_effects] troop_effects_in_package`.
    pub troop_in_package: BTreeSet<String>,
}

/// Everything a page is compiled with. What is `None` is something this
/// compilation does not have, and the commands that need it do not compile
/// —or are accepted without being done, each as its comment says—.
pub struct Ctx<'a> {
    pub game: &'a Game,
    pub indices: &'a Indices,
    pub sound: &'a SoundSettings,
    /// An RM2k map id to its index in the cartridge; None if it did not get
    /// in: a teleport to one of those makes the page not runnable, which is
    /// more honest than jumping anywhere.
    pub map_index: &'a dyn Fn(i64) -> Option<usize>,
    /// The ROM's text block. Without it the text boxes do not compile, and
    /// it is not a matter of taste: the window takes 8 KB of VRAM and a
    /// palette, so a ROM that does not carry it has nowhere to draw them.
    pub messages: Option<&'a mut Messages>,
    pub songs: Option<&'a mut Songs>,
    pub graphics: Option<&'a mut Graphics>,
    /// The pictures the map carries —or, in the scan, the ones being
    /// gathered—: see [`Pictures`].
    pub pictures: Option<&'a mut Pictures>,
    /// The troops the cartridge is going to have to carry. **It does not
    /// change the bytecode** —the troop number emitted is RM2k's— so a ROM
    /// without a registry compiles exactly the same; the only thing lost is
    /// knowing which tables have to be emitted.
    pub troops: Option<&'a mut Troops>,
    /// Set when compiling a **shared common event body** —see
    /// [`crate::commons`]—: each common event that has one, by number, and
    /// its index. A `CallEvent` there is an `OP_CALL` to the callee's body
    /// and not its body in place, and the page ends in `OP_RETURN` and not
    /// in `OP_DONE`. None is everything else, which pastes as always.
    pub commons: Option<&'a BTreeMap<i32, u8>>,
    /// Set when compiling a map's page that runs in the foreground: the
    /// shared bodies it may call instead of pasting —see `shares`—. Not a
    /// parallel page's: the ROM has one call stack, the foreground's.
    pub shared: Option<&'a BTreeMap<i32, u8>>,
    /// What this compilation does with less than RM2k, and where: see
    /// [`crate::losses`]. Whoever builds the context enters the page's
    /// frame; a page that does not compile takes its losses back.
    pub losses: Losses,
    /// Whether the page has a face in its boxes where it is: `Some(true)`
    /// after a `ChangeFaceGraphic` that sets one, `Some(false)` after one
    /// that clears it, `None` before any —the page's start, where the face
    /// is whatever the last page left—. It decides how wide a box's lines
    /// are compiled: see [`Ctx::box_faced`]. Walked in the page's order,
    /// like RM2k walks it; a branch that sets different faces on its two
    /// arms leaves the last one seen, which costs a line cut at the edge
    /// and no more.
    pub face: Option<bool>,
    /// The graphics the cartridge's pages give after jumping to each map,
    /// numbered in its table: see [`crate::landings`]. None where nobody
    /// gathered them —a test, a troop page—, and then a route's graphic
    /// after a jump is dropped.
    pub landings: Option<&'a Landings>,
    /// Whether the commands being compiled run after a `Teleport` to another
    /// map: `Some(Some(map))` to that one, `Some(None)` to one that is not
    /// known —a `RecallToLocation` whose destination is not a constant—.
    /// [`Followed`] says which those are; a body pasted after the jump
    /// inherits it. It is what a route's graphic is numbered against: see
    /// `compile_route`.
    pub jump: Option<Option<i32>>,
    /// What `ConditionalBranch` 8, "started by the decision key", answers
    /// in the commands being compiled: see [`decision_key`]. Whoever
    /// builds the context for a map's page sets it from the trigger; a
    /// body pasted for a `CallEvent` answers no, whatever its caller does.
    pub decision_key: DecisionKey,
}

/// What `ConditionalBranch` 8 answers where a page is compiled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionKey {
    /// Always yes: the branch above runs and the `else` is skipped.
    Yes,
    /// Always no: a jump to the `else` or the `end`.
    No,
    /// It depends on how the page was started, and the ROM keeps it:
    /// `OP_IF_DECISION_KEY`.
    Asked,
    /// Nobody can tell, and the branch does not compile.
    Unknown,
}

/// What `ConditionalBranch` 8 answers on a map's page with `trigger`. RPG_RT
/// answers it from how the page's frame was started —easyrpg's
/// `triggered_by_decision_key`—, and for most triggers that is fixed: an
/// action page only starts by the key (`CheckActionEvent`), and an automatic
/// or parallel one never does. A touch or collision page starts either way,
/// by the key in front of it or by walking into it, and the ROM keeps which
/// for the page it starts: see `mark_waiting` in the runtime. A common
/// event is always no, which its builders set: it runs as parallel,
/// automatic or called, and a called frame is pushed with no key. A troop
/// page is yes in RPG_RT —the battle pushes it as an action—, but its
/// calls are pasted flat and would answer yes too, so it stays unknown.
pub fn decision_key(trigger: i32) -> DecisionKey {
    match trigger {
        TRIGGER_ACTION => DecisionKey::Yes,
        TRIGGER_AUTOSTART | TRIGGER_PARALLEL => DecisionKey::No,
        _ => DecisionKey::Asked,
    }
}

impl Ctx<'_> {
    /// Notes that `cmd` is compiled with less than RM2k does: `kind` is the
    /// slug, `text` what is lost.
    fn lose(&mut self, cmd: &Command, kind: &'static str, text: impl Into<String>) {
        self.losses.lose(Some(cmd.code), kind, text);
    }

    /// Whether a box compiled now makes room for a face: it does when the
    /// page set one before it, and when nothing in the page says and the
    /// game shows faces at all. The second case is the leak measured in
    /// the task —in Vampires Dawn 2,160 of the 2,686 pages with a face
    /// command end with a face still set, and 1,865 boxes name none—: a
    /// line clipped at the edge is worse than one box more, and a face the
    /// ROM draws from its own state over text laid out for the whole line
    /// is clipped. A page that cleared the face gets the whole line.
    fn box_faced(&self) -> bool {
        match self.face {
            Some(faced) => faced,
            None => !self.indices.faces.is_empty(),
        }
    }

    /// Notes each escape the boxes `cmd` just added dropped, once per
    /// command, as `message-escape-dropped`: see
    /// [`crate::messages::escape_tail`]. And the letters they showed as
    /// their plain ASCII stand-ins, `é` as `e`, as one `letter-plain`: see
    /// `rm2k_snes_text::plain`. Whoever adds a box calls it right after, so
    /// what one command lost is never noted on the next.
    fn lose_dropped(&mut self, cmd: &Command) {
        let Some(messages) = self.messages.as_deref_mut() else {
            return;
        };
        let mut seen = BTreeSet::new();
        for escape in messages.take_dropped() {
            if seen.insert(escape.clone()) {
                self.losses.lose(
                    Some(cmd.code),
                    "message-escape-dropped",
                    crate::messages::dropped_escape(&escape),
                );
            }
        }
        let plain = messages.take_plain();
        if !plain.is_empty() {
            self.losses.lose(
                Some(cmd.code),
                crate::losses::LETTER_PLAIN,
                rm2k_snes_text::plain::plain_loss(&plain),
            );
        }
    }

    /// The call to the shared body of the common event a `CallEvent`'s
    /// parameters name, if it has one this page can call.
    fn shared_call(&self, p: &[i32]) -> Option<Vec<u8>> {
        let index = self.shared.filter(|_| p[0] == 0)?.get(&p[1])?;
        Some(vec![OP_CALL, *index])
    }

    /// What ends the frame being compiled: the page, or the shared body back
    /// to whoever called it. It is RM2k's `END` of a frame, and also its
    /// `EndEventProcessing`, which ends **only** the frame it runs in
    /// —`Game_Interpreter::EndEventProcessing`, easyrpg—.
    fn end(&self) -> u8 {
        if self.commons.is_some() {
            OP_RETURN
        } else {
            OP_DONE
        }
    }
}

// --- bytes ---------------------------------------------------------------------

/// A value that has to be a byte. One that is not leaves the page out, like
/// any command the ROM cannot carry: until 2026-10-06 it stopped the whole
/// conversion, and a game with a switch past 255 in a route (Vampires Dawn's
/// 263) could not be built for one command.
fn byte(v: i64) -> Step<u8> {
    u8::try_from(v).map_err(|_| Stop::Cannot)
}

/// A word, little-endian: `v & 0xFF` and `v >> 8`, and the second has to fit.
fn word(v: i64) -> Step<[u8; 2]> {
    Ok([(v & 0xFF) as u8, byte(v >> 8)?])
}

fn usize_word(v: usize) -> Step<[u8; 2]> {
    word(v as i64)
}

/// `OP_MESSAGE_OPTIONS`'s bits above the position, which takes 0 and 1:
/// `MSG_BARE`, `MSG_DODGE` and `MSG_CONTINUE` in the runtime's `far_ram.s`.
const MESSAGE_BARE: u8 = 0x04;
const MESSAGE_DODGE: u8 = 0x08;
const MESSAGE_CONTINUE: u8 = 0x10;

fn cannot<T>() -> Step<T> {
    Err(Stop::Cannot)
}

/// The level a `PlayBGM` or a `ChangeSystemBGM` asks for, from the
/// parameters both write the same way after their first: `PlayBGM`'s are
/// `[fade-in, volume, tempo, balance]`, and `ChangeSystemBGM`'s the same
/// after the slot. A missing one is the editor's default.
fn music_level(cmd: &Command) -> Level {
    let skip = usize::from(cmd.code == CHANGE_SYSTEM_BGM);
    let at = |i: usize, default: i64| cmd.parameters.get(skip + i).map_or(default, |&v| v as i64);
    Level::new(at(0, 0), at(1, 100), at(2, 100), at(3, 50))
}

/// `OP_BGM` for song `index` of `Songs` at `level`: `PlayBGM`'s, and the
/// inn's music, which `inn_staging` plays the same way. One place, so a
/// change to the opcode reaches both.
fn op_bgm(index: usize, level: Level) -> Vec<u8> {
    let mut out = vec![OP_BGM, (index & 0xFF) as u8];
    out.extend(level.bytes());
    out
}

/// `OP_FADE_BGM`'s step for a fade of `ms` milliseconds: how much the
/// level, which starts at 65535, drops per frame, rounded up so the fade ends
/// **within** the frames it asks for and not one after. See `FADE_OUT_BGM`
/// in [`compile_command`].
fn bgm_fade_step(ms: i64) -> i64 {
    let frames = (ms * FRAMES_PER_SECOND / 1000).max(1);
    (-((-0x10000i64).div_euclid(frames))).min(0xFFFF)
}

// --- the page ------------------------------------------------------------------

/// Where a branch still has its destination blank: the piece, and for a
/// piece with two destinations —`OP_CELL_TEST`— where in it.
#[derive(Debug, Clone, Copy)]
enum Open {
    End(usize),
    At(usize, usize),
    /// A branch that is always taken and emits nothing: there is no jump
    /// to patch, only its `else` to skip. See `COND_DECISION_KEY`.
    Nowhere,
}

fn with_dest(piece: &[u8], dest: usize) -> Step<Vec<u8>> {
    let mut out = piece[..piece.len() - 2].to_vec();
    out.extend(usize_word(dest)?);
    Ok(out)
}

fn patch(pieces: &mut [Vec<u8>], open: Open, dest: usize) -> Step<()> {
    match open {
        Open::End(i) => pieces[i] = with_dest(&pieces[i], dest)?,
        Open::At(i, at) => {
            let w = usize_word(dest)?;
            pieces[i][at] = w[0];
            pieces[i][at + 1] = w[1];
        }
        Open::Nowhere => {}
    }
    Ok(())
}

struct Choice {
    at: usize,
    n: usize,
    cancel: i64,
    /// Whether cancel picks past the options: see `SHOW_CHOICE`.
    past: bool,
    /// Whether cancel runs the cancel branch, and not the end of the
    /// choice: see [`CANCEL_BRANCH`].
    branch: bool,
    frames: Vec<usize>,
    destinations: Vec<Option<usize>>,
    /// Where the cancel branch's body starts, if the choice has one.
    cancel_body: Option<usize>,
    seen: usize,
    exits: Vec<usize>,
    /// The question's box and its lines, when the options go under a
    /// message's in its window: `OP_ASK` and not `OP_CHOICE`. See
    /// [`questions`].
    question: Option<(usize, usize)>,
}

/// An `OpenShop` with its branches, open until its `EndShop`: see
/// `SHOP_TRANSACTION` in [`compile_page`].
#[derive(Default)]
struct Shop {
    /// The piece whose destination is the next body's start, or the end:
    /// the `Transaction`'s `OP_IF_TRADED`, until the `NoTransaction`.
    open: Option<usize>,
    transaction: bool,
    no_transaction: bool,
    /// The jumps to the end of the block, patched at the `EndShop`.
    exits: Vec<usize>,
}

struct Battle {
    at: usize,
    troop: i64,
    destinations: [Option<usize>; 3],
    game_over: bool,
    /// `escape_mode` 1: escaping ends the page. See `BATTLE_ESCAPE_ENDS`.
    escape_ends: bool,
    /// `escape_mode` 0: it cannot be escaped from. See `BATTLE_NO_ESCAPE`.
    no_escape: bool,
    seen: usize,
    exits: Vec<usize>,
}

/// What the page's last `PlayBGM` is doing, command by command: see
/// [`follow_exit`].
#[derive(Default)]
struct Exit {
    pending: Option<usize>,
    noted: Vec<(usize, bool)>,
    jumps: Vec<(usize, Option<usize>)>,
}

/// The commands, one at a time, except a text box, which is its
/// `ShowMessage` with the `ShowMessage_2`s that follow: one window, one
/// wait. Returns the position of each and the extra lines.
///
/// RM2k emits a `ShowMessage` with the first line and a `ShowMessage_2` for
/// each of the following lines of the same box: they are a single command
/// —one window, one wait for the player— and whoever counts them separately
/// measures nonsense. It already happened: counting them apart, the text
/// boxes seemed to unlock three pages instead of fifty-five.
///
/// A loose `ShowMessage_2` is returned alone and does not compile, which is
/// right: it would be a line with no window to put it in. It is part of the
/// filter and not of the emitter: counting the commands separately is what
/// made that measurement come out wrong.
fn group_boxes(commands: &[Command]) -> Vec<(usize, Vec<String>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < commands.len() {
        let mut j = i + 1;
        if commands[i].code == SHOW_MESSAGE {
            while j < commands.len() && commands[j].code == SHOW_MESSAGE_2 {
                j += 1;
            }
        }
        // A comment with its lines: a `ShowWindow`'s text —see
        // [`crate::windows`]—; any other comment compiles to nothing anyway.
        if commands[i].code == COMMENT {
            while j < commands.len() && commands[j].code == COMMENT_2 {
                j += 1;
            }
        }
        out.push((
            i,
            commands[i + 1..j]
                .iter()
                .map(|c| c.string.clone())
                .collect(),
        ));
        i = j;
    }
    out
}

/// The commands that close a block: what follows a label for a jump into
/// that block to be the same in RM2k and here. See [`label_targets`].
const BLOCK_ENDS: [i32; 7] = [
    COND_END,
    SHOW_CHOICE_END,
    END_BATTLE,
    SHOP_END,
    INN_END,
    END_LOOP,
    BATTLE_COND_END,
];

/// Where each `JumpToLabel` lands: the index of its `Label`, or None if the
/// page has none with its number. It is what `CommandJumpToLabel` does:
///
/// * **The first `Label` of the list with that number wins**, wherever it
///   is: before or after the jump, and at any indentation —the search
///   walks the whole list from the top and looks at nothing but the
///   number—. A second one with the same number is never reached.
/// * **A jump to a number with no `Label` does nothing**: the page goes on
///   with the next command.
/// * The list is the frame's: a `CallEvent`'s body looks only at its own
///   labels, which is what compiling it apart with `page` already does.
///
/// **Landing inside a block is where it stops being free.** RM2k keeps no
/// stack of open blocks, only a sub-index per indentation
/// (`subcommand_path`), and what follows the body decides: an `ElseBranch`,
/// a `ShowChoiceOption` or a battle handler **runs or skips its body by that
/// sub-index**, which a jump does not write. Here those are jumps to the end
/// of the block, always. So a jump compiles only if every block the label is
/// in and the jump is not skips what is below the label's body too:
///
/// * the label is in its **last** body: after it comes the block's end,
///   which does nothing in RM2k and nothing here. The 13 of A Blurred Line's
///   common event 39, into the `else` of a chain of branches, are like that;
/// * or the sub-index is clear there **on every way through the page**: see
///   [`rm2k_rules::leftovers`]. It is what a jump from inside another block's
///   body finds, since entering that one cleared it: The Longing Ribbon's
///   keys, The Way's battles, which are skipped by a jump from a branch to
///   their victory. A false branch without `else` leaves it set, and then
///   the `else` would run in RM2k: that one does not compile.
///
/// And **between two bodies of the same block**, an indentation the page
/// wrote nothing at is taken to be clear, as easyrpg has it. RPG_RT reads
/// whatever its memory had there, so no answer is certain; but Ib's flower,
/// map 33, jumps from an option to another with a choice inside, and on
/// RPG_RT it does what this does. Until 2026-12-18 only the label in the last
/// body compiled.
///
/// Jumping **out** of a block is free: the ROM keeps no state for the ones
/// that compile, not even a `Loop`'s, whose `EndLoop` is only a jump back to
/// it.
fn label_targets(commands: &[Command]) -> Step<HashMap<usize, Option<usize>>> {
    let mut first: HashMap<i32, usize> = HashMap::new();
    for (i, c) in commands.iter().enumerate() {
        if c.code == LABEL {
            first
                .entry(c.parameters.first().copied().unwrap_or(0))
                .or_insert(i);
        }
    }
    let lines: Vec<Line> = commands.iter().map(Command::line).collect();
    let mut leftovers = None;
    let mut out = HashMap::new();
    for (i, c) in commands.iter().enumerate() {
        if c.code != JUMP_TO_LABEL {
            continue;
        }
        let Some(&t) = first.get(&c.parameters.first().copied().unwrap_or(0)) else {
            out.insert(i, None);
            continue;
        };
        // The bodies both are in: the indentations below the shallowest
        // command between them, inclusive. A command at indentation k in
        // between —an `else`, an option, another block— means that from k
        // on they are in different bodies.
        let shared = commands[i.min(t)..=i.max(t)]
            .iter()
            .map(|c| c.indent)
            .min()
            .unwrap_or(0);
        for k in shared..commands[t].indent {
            let after = (t + 1..commands.len()).find(|&n| commands[n].indent <= k);
            let Some(after) = after.filter(|&n| commands[n].indent == k) else {
                return cannot();
            };
            if BLOCK_ENDS.contains(&commands[after].code) {
                continue;
            }
            let leftovers = leftovers.get_or_insert_with(|| Leftovers::of(&lines));
            match leftovers.at(after) {
                Some(Leftover::Clear) => {}
                Some(Leftover::Unwritten) if leftovers.in_one_block(i, t) => {}
                _ => return cannot(),
            }
        }
        out.insert(i, Some(t));
    }
    Ok(out)
}

/// The `Loop` an `EndLoop` jumps back to: RM2k has no loop stack —without
/// the Maniac patch a `Loop` keeps no state—, so `CommandEndLoop` walks the
/// list backwards from itself, skipping what is deeper, and takes the first
/// `Loop` at its own indentation. If it reaches a shallower command first
/// there is none, and RPG_RT stays on the `EndLoop` forever: that does not
/// compile.
fn loop_start(commands: &[Command], end: usize) -> Option<usize> {
    let indent = commands[end].indent;
    for k in (0..end).rev() {
        let c = &commands[k];
        if c.indent > indent {
            continue;
        }
        if c.indent < indent {
            return None;
        }
        if c.code == LOOP {
            return Some(k);
        }
    }
    None
}

/// Where a `BreakLoop` lands: past the **first `EndLoop` after it**,
/// whatever its indentation, which is RPG_RT's bug that easyrpg copies in
/// `CommandBreakLoop` —it ignores the scopes—; past the last command if
/// there is none. It compiles when the jump leaves blocks and enters none:
/// when nothing in between is shallower than that `EndLoop`, which closes a
/// loop the `BreakLoop` is inside, or another one further down the same
/// body. The second is the bug to be seen: The Longing Ribbon's common event
/// 10, "Explore Limits", breaks out of its rows before the loop over the
/// columns, and lands after it, still in the rows; until 2026-12-18 it did
/// not compile, and its random battles' bats looked for a place among none,
/// forever. A jump into another block would land on the leftovers of its
/// `else`, the same as a label's (see [`label_targets`]), and does not
/// compile.
fn break_target(commands: &[Command], at: usize) -> Option<usize> {
    let Some(end) = (at + 1..commands.len()).find(|&k| commands[k].code == END_LOOP) else {
        return Some(commands.len());
    };
    let indent = commands[end].indent;
    if commands[at..end].iter().all(|c| c.indent >= indent) {
        Some(end + 1)
    } else {
        None
    }
}

/// Whether the loop that starts at `start` can let a frame go by: a `Wait`,
/// a message, a choice, a number to input, a `KeyInputProc` that waits for
/// a key or a `MovePicture` that waits for its move, somewhere in its body. RPG_RT runs a loop that does not wait
/// ten thousand commands a frame and goes on with the rest of the game; the
/// ROM's interpreter has no such cap, and that loop would hang the console,
/// so it does not compile unless it can end: see [`loop_ends`]. One that
/// only waits on some of its branches does, and hangs only if it takes the
/// others forever.
fn loop_waits(commands: &[Command], start: usize) -> bool {
    let indent = commands[start].indent;
    commands[start + 1..]
        .iter()
        .take_while(|c| !(c.code == END_LOOP && c.indent == indent))
        .any(|c| {
            matches!(c.code, WAIT | SHOW_MESSAGE | SHOW_CHOICE | INPUT_NUMBER)
                || (c.code == KEY_INPUT_PROC && c.p(1).is_some_and(|w| w != 0))
                || (c.code == MOVE_PICTURE && c.p(15).is_some_and(|w| w != 0))
        })
}

/// Whether the loop that starts at `start` has a way out in its body: a
/// `BreakLoop` that lands past its `EndLoop` —one inside an inner loop ends
/// only that one, see [`break_target`]—, a `JumpToLabel` to a label
/// outside it, or an `EndEventProcessing`. A loop like that compiles without
/// waiting: it is Zounds' counting ones, which take items or add up levels
/// a few dozen times and break, all in one frame, as RPG_RT does them. One
/// that breaks only on a condition that is never met still hangs the
/// console, as one that waits only on some of its branches already does,
/// where RPG_RT would go on drawing at ten thousand commands a frame.
fn loop_ends(commands: &[Command], start: usize) -> bool {
    let indent = commands[start].indent;
    let end = (start + 1..commands.len())
        .find(|&k| commands[k].indent <= indent)
        .unwrap_or(commands.len());
    let label = |n: i32| {
        commands
            .iter()
            .position(|c| c.code == LABEL && c.parameters.first().copied().unwrap_or(0) == n)
    };
    (start + 1..end).any(|k| {
        let c = &commands[k];
        match c.code {
            BREAK_LOOP => break_target(commands, k).is_some_and(|t| t > end),
            END_EVENT_PROCESSING => true,
            JUMP_TO_LABEL => label(c.parameters.first().copied().unwrap_or(0))
                .is_some_and(|t| t < start || t > end),
            _ => false,
        }
    })
}

/// A page's commands as bytes, or None if it cannot be done.
///
/// `map_events` is the map's `MapEvents`, already pointed at the page's
/// owner. Without it a forced route can only be on the hero: there is
/// nothing to translate the RM2k id to the table's index with.
///
/// `base` and `depth` are for what is compiled in place —a `CallEvent`, an
/// equipment common event—: the called event's body is emitted in the place
/// of the call. `base` is where this piece starts inside the outer page,
/// because the branches' destinations are absolute; `depth` is the nesting,
/// which is capped. A piece in place **carries no `OP_DONE`**: in RM2k the
/// called event's `END` returns to the caller, it does not end the page.
pub fn compile_page(
    ctx: &mut Ctx,
    commands: &[Command],
    map_events: Option<MapEvents>,
    base: usize,
    depth: usize,
) -> Result<Option<Vec<u8>>> {
    match judged_page(ctx, commands, map_events, base, depth) {
        Ok(code) => Ok(Some(code)),
        Err((Stop::Cannot, _)) => Ok(None),
        Err((Stop::Fatal(bad), _)) => Err(bad),
    }
}

/// Which command a page stopped at: its index in the page, or None if it
/// stopped at the page as a whole —a block left open, a `JumpToLabel` out of
/// its body—. It is the command being compiled when the "no" came, so a
/// command that is fine and closes a block whose opener was not is the one
/// named. What a `CallEvent` pastes is not looked into: a called body that
/// does not compile is skipped, it does not stop the page.
pub type Culprit = Option<usize>;

/// [`compile_page`], saying where it stopped when it stops: see [`Culprit`].
/// Only the culprit report asks; the code is the same.
pub fn judged_page(
    ctx: &mut Ctx,
    commands: &[Command],
    map_events: Option<MapEvents>,
    base: usize,
    depth: usize,
) -> std::result::Result<Vec<u8>, (Stop, Culprit)> {
    // A page starts not knowing which face the last one left: see
    // `Ctx::face`; or knowing it has none, one the player or an autostart
    // starts and nothing calls —see `MapEvents::faceless`—. A body pasted
    // into it —depth above zero— goes on with the page's.
    let face = if depth == 0 {
        map_events
            .as_ref()
            .is_some_and(|m| m.faceless)
            .then_some(false)
    } else {
        ctx.face
    };
    judged_page_from(ctx, commands, map_events, base, depth, face)
}

/// [`compile_page`] of a troop's page, which starts with `face`: a battle
/// starts with none, so in a troop whose pages name none there is none
/// —`crate::troops::starting_face`—.
pub(crate) fn compile_troop_page(
    ctx: &mut Ctx,
    commands: &[Command],
    face: Option<bool>,
) -> Result<Option<Vec<u8>>> {
    match judged_page_from(ctx, commands, None, 0, 0, face) {
        Ok(code) => Ok(Some(code)),
        Err((Stop::Cannot, _)) => Ok(None),
        Err((Stop::Fatal(bad), _)) => Err(bad),
    }
}

/// [`judged_page`], with the face the page starts with.
fn judged_page_from(
    ctx: &mut Ctx,
    commands: &[Command],
    map_events: Option<MapEvents>,
    base: usize,
    depth: usize,
    face: Option<bool>,
) -> std::result::Result<Vec<u8>, (Stop, Culprit)> {
    let mark = ctx.messages.as_ref().map(|m| m.mark());
    // The losses of a page that does not compile go with it, like its
    // texts: it does not run, so it loses nothing.
    let lost = ctx.losses.mark();
    ctx.face = face;
    // And whether it already jumped to another map, the same: a page starts
    // where it is, a body pasted into it goes on from the caller's, and what
    // the body jumps to stays in the body, as `map_events` does: the caller
    // asks where the call led. A page that is only a question of another's,
    // [`shares`], gives it back too.
    let jump = ctx.jump;
    if depth == 0 {
        ctx.jump = None;
    }
    let mut at = None;
    let jumps = ctx.pictures.as_deref().map_or(0, Pictures::jumps);
    let done = page(ctx, commands, map_events, base, depth, &mut at);
    ctx.jump = jump;
    // And whose pictures it shows: see [`Pictures::land`].
    if let Some(pictures) = ctx.pictures.as_deref_mut() {
        pictures.back(jumps);
    }
    match done {
        Ok(mut code) => {
            whole_instructions(&code).map_err(|bad| (Stop::Fatal(bad), None))?;
            if depth == 0 {
                teleport_tails(&mut code);
            }
            Ok(code)
        }
        Err(Stop::Cannot) => {
            if let (Some(m), Some(mark)) = (ctx.messages.as_deref_mut(), mark) {
                m.rewind(mark);
            }
            ctx.losses.rewind(lost);
            Err((Stop::Cannot, at))
        }
        Err(fatal) => Err((fatal, at)),
    }
}

/// `at` is the command being compiled, for [`judged_page`]: set at the top
/// of each turn of the loop and cleared after it, so a "no" from anywhere
/// in between —however deep, through whichever `?`— names it.
fn page(
    ctx: &mut Ctx,
    commands: &[Command],
    mut map_events: Option<MapEvents>,
    base: usize,
    depth: usize,
    at: &mut Culprit,
) -> Step<Vec<u8>> {
    // The branches are emitted with the destination blank and patched when
    // closing them, which is the only way: until what is inside is compiled
    // it is not known how much it takes. The stack carries the nesting, so
    // there is no need to look at the indentation as `SkipToNextConditional`
    // does —it walks the list of commands, here the blocks already come
    // properly nested—.
    let mut pieces: Vec<Vec<u8>> = Vec::new();
    // See `base`: the branches' destinations are absolute within the outer
    // page.
    let mut length = base;
    let mut stack: Vec<Open> = Vec::new();
    // A `ShowChoice`'s options and whether an `EnemyEncounter` has its
    // handlers are looked ahead, which is what RM2k does —`GetChoices`—: in
    // the loop the commands come one at a time and already grouped.
    //
    // An `EnemyEncounter` comes **without a handler block** when the battle
    // has no branch to write, which is exactly what happens with
    // `defeat_mode` 0: losing is the Game Over screen and not a branch of the
    // page. They are the game's 15 pages that did not compile before
    // 2026-09-13 —among them the Rat Tracks boss—, and all 15 are like this:
    // without this, accepting the Game Over left them falling into "an
    // unclosed battle".
    let options_of: HashMap<usize, Vec<(i64, String)>> = commands
        .iter()
        .enumerate()
        .filter(|(_, c)| c.code == SHOW_CHOICE)
        .map(|(i, _)| (i, choice_options(commands, i)))
        .collect();
    let no_block: BTreeSet<usize> = commands
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            c.code == ENEMY_ENCOUNTER
                && (i + 1 >= commands.len() || !BATTLE_HANDLERS.contains(&commands[i + 1].code))
        })
        .map(|(i, _)| i)
        .collect();
    // The four of "is it on the cell?", which go in a single opcode —see
    // `fadable_cells`—: each command's role —0 and 1 the writes, 2 and 3 the
    // branches— and the pattern's first command; and each pattern's fused
    // piece by its first command, when it is emitted.
    let mut cell_role: HashMap<usize, (usize, usize)> = HashMap::new();
    for i in fadable_cells(commands) {
        for n in 0..4 {
            cell_role.insert(i + n, (n, i));
        }
    }
    let mut cell_piece: HashMap<usize, usize> = HashMap::new();
    // And the two writes some of those have in front —see
    // `cell_own_writes`—, by command: 0 the first, 1 the second.
    let mut cell_own: HashMap<usize, usize> = HashMap::new();
    for i in cell_own_writes(commands) {
        cell_own.insert(i, 0);
        cell_own.insert(i + 1, 1);
    }
    // Each `ShowMessage` an `InputNumber` follows, with the `InputNumber`:
    // they go in one window. See [`compile_number`].
    let numbers = number_inputs(commands);
    // The big pictures' fades to nothing that leave the map to be seen: see
    // [`big_fade_outs`].
    let fade_outs = big_fade_outs(commands, ctx.pictures.as_deref());
    let mut faded_big: BTreeSet<usize> = BTreeSet::new();
    // What the report says of the small pictures' transparencies: where each
    // move starts from, and the shows that put one up. Nothing compiled
    // looks at it. See [`crate::transparencies`].
    let starts = crate::transparencies::starts(ctx.game, commands);
    let mut small_shows: BTreeMap<usize, Plane> = BTreeMap::new();
    // The `ShowPicture`s a `ShowWindow` stands in for: the window is shown
    // by its comment, and the picture is RPG_RT's. See [`crate::windows`].
    let by_window: BTreeSet<usize> = crate::windows::replaced_pictures(commands)
        .map_err(Stop::Fatal)?
        .into_iter()
        .collect();
    let input_after: HashMap<usize, usize> = numbers.iter().copied().collect();
    let joined: BTreeSet<usize> = numbers.iter().map(|&(_, j)| j).collect();
    // Each `ShowMessage` a `ShowChoice` follows in its window, and the
    // question's box once it is compiled, by the choice: see [`questions`].
    let asks = questions(commands, &options_of);
    let mut asked: HashMap<usize, (usize, usize)> = HashMap::new();
    let mut choices: Vec<Choice> = Vec::new();
    let mut battles: Vec<Battle> = Vec::new();
    let mut shops: Vec<Shop> = Vec::new();
    // The pending `PlayBGM`, what was noted and the jumps: see `follow_exit`.
    let mut exit = Exit::default();
    let mut faded: Vec<u8> = Vec::new();
    // Where each `JumpToLabel` lands, where each `Label` was emitted, and the
    // jumps forward, patched at the end: see [`label_targets`].
    let targets = label_targets(commands)?;
    let mut label_at: HashMap<usize, usize> = HashMap::new();
    let mut forward: Vec<(usize, usize)> = Vec::new();

    // On which map the page is at each command, and the one it starts on:
    // `map_events` goes with the command. See `MapEvents::after_jump`, and
    // `Ctx::jump` for a body without a map, which runs wherever it jumps to.
    let (own_events, own_jump) = (map_events.clone(), ctx.jump);
    let own_jumps = ctx.pictures.as_deref().map_or(0, Pictures::jumps);
    let mut skipped_calls: BTreeSet<usize> = BTreeSet::new();
    let mut followed = follow_page(ctx, commands, own_events.as_ref(), &skipped_calls);
    let mut on = (Place::Own, true);
    let mut pictures = UpByMap::new(
        own_events
            .as_ref()
            .map(|m| m.up.clone())
            .unwrap_or_default(),
    );

    for (i, extra) in group_boxes(commands) {
        *at = Some(i);
        ctx.losses.at(i);
        let cmd = &commands[i];
        let here = followed.places.at(i);
        if here != on {
            on = here;
            let jumped = match here.0 {
                Place::Own => None,
                Place::Other(map) => Some(Some(map)),
                Place::Unknown => Some(None),
            };
            ctx.jump = jumped.or(own_jump);
            map_events = own_events.as_ref().map(|own| match jumped {
                None => own.clone().there(here.1 && own.sure),
                // A parallel page does not go on there.
                Some(to) => own.after_jump(to).there(here.1 && own.stack),
            });
            if let Some(registry) = ctx.pictures.as_deref_mut() {
                registry.back(own_jumps);
                if let (Some(me), Some(Some(to))) = (&map_events, jumped) {
                    if me.sure && me.stack {
                        registry.land(to);
                    }
                }
            }
        }
        pictures.passes(
            &followed.places,
            i,
            cmd.line(),
            &cmd.string,
            &cmd.parameters,
        );
        if let Some(me) = map_events.as_mut() {
            me.up = pictures.up(if me.stack { here.0 } else { Place::Own });
        }
        // What follows an `EndLoop` is where a `BreakLoop` lands: see
        // [`break_target`].
        if i > 0 && commands[i - 1].code == END_LOOP {
            label_at.insert(i, length);
        }
        if joined.contains(&i) {
            // Its window is the message's, already emitted.
            continue;
        }
        if by_window.contains(&i) {
            // A picture a window stands in for: the window is up already.
            continue;
        }
        let requested = ctx.songs.as_ref().map_or(0, |s| s.requested);
        let mut role = cell_role.get(&i).copied();
        let mut own_piece = None;
        if cell_own.get(&i) == Some(&0) {
            // The two writes in front of a fused cell test: see
            // `cell_own_piece`. Loose if they cannot be fused, as the four.
            let lost = ctx.losses.mark();
            let writes = [
                compile_command(ctx, &commands[i], &[], map_events.as_ref())?,
                compile_command(ctx, &commands[i + 1], &[], map_events.as_ref())?,
            ];
            own_piece = cell_own_piece(&writes, length)?;
            if own_piece.is_none() {
                ctx.losses.rewind(lost);
                cell_own.remove(&i);
                cell_own.remove(&(i + 1));
            }
        }
        if let Some((0, _)) = role {
            // It is built here and not before because the refresh depends on
            // `map_events`, which changes after a `Teleport`.
            let loose = &commands[i..i + 4];
            // Without the fused shape the four are compiled again one by
            // one, and what these noted would be noted twice.
            let lost = ctx.losses.mark();
            let writes = [
                compile_command(ctx, &loose[0], &[], map_events.as_ref())?,
                compile_command(ctx, &loose[1], &[], map_events.as_ref())?,
            ];
            let branches = [
                branch_bytes(ctx, &loose[2], map_events.as_ref())?,
                branch_bytes(ctx, &loose[3], map_events.as_ref())?,
            ];
            match cell_test_piece(&writes, &branches)? {
                None => {
                    ctx.losses.rewind(lost);
                    for n in 0..4 {
                        cell_role.remove(&(i + n));
                    }
                    role = None;
                }
                Some(piece) => {
                    faded = piece;
                    cell_piece.insert(i, pieces.len());
                }
            }
        }
        let piece: Vec<u8>;
        if let Some(&n) = cell_own.get(&i) {
            piece = if n == 0 {
                own_piece.take().expect("built above")
            } else {
                vec![]
            };
        } else if let Some((n, first)) = role {
            piece = if n == 0 { faded.clone() } else { vec![] };
            if n >= 2 {
                stack.push(Open::At(
                    cell_piece[&first],
                    if n == 2 { CELL_DEST_A } else { CELL_DEST_B },
                ));
            }
        } else if cmd.code == ENEMY_ENCOUNTER {
            // `EnemyEncounter` and its three handlers. It is the sibling of
            // `OP_CHOICE`: the command opens a screen that blocks, and **the
            // outcome chooses where the page continues**, so the opcode
            // carries the three destinations and the converter patches them
            // when closing the block, same as a choice's options.
            //
            // The troop number goes **as RM2k's** and not as an index of
            // ours, on purpose: which ones go in the cartridge is decided by
            // the converter looking at all the pages, and if the bytecode
            // carried the index, the same number would mean another troop
            // depending on which maps each ROM carries. With the RM2k number
            // inside, a page's bytecode is always the same; the ROM resolves
            // it by looking it up in `troop_id`, and a troop that is not
            // there is a battle that does not happen and goes out through
            // the victory branch.
            //
            // The destinations are **absolute within the page**, like
            // `OP_IF`'s. A handler the page does not have points to the end
            // of the block, that is to the `EndBattle`, which is what RM2k
            // does when the sub-index has no branch.
            //
            // OP_BATTLE: troop (word), victory (word), escape (word), defeat
            // (word), abort (word)
            let troop = encounter_troop(cmd)?;
            if cmd.p(5).is_some_and(|f| f != 0) {
                ctx.lose(
                    cmd,
                    "first-strike-dropped",
                    "the battle does not start with the party's first strike",
                );
            }
            if let Some(troops) = ctx.troops.as_deref_mut() {
                troops.request(troop as i32, encounter_backdrop(cmd));
            }
            // The song and effects the battle plays, noted in the battle's
            // package: see `battle_audio`.
            battle_audio(ctx);
            // The battle starts with no face —`Scene_Battle`'s constructor
            // clears it, easyrpg— and what comes after it has the one its
            // troop's pages left, if they name any.
            ctx.face = crate::troops::starting_face(ctx.game, troop as i32);
            let losing_is_game_over = cmd.p(4) == Some(BATTLE_DEFEAT_GAME_OVER);
            let escape_ends = cmd.p(3) == Some(BATTLE_ESCAPE_ENDS);
            let no_escape = cmd.p(3) == Some(BATTLE_NO_ESCAPE_MODE);
            if no_block.contains(&i) {
                // No handlers: the battle closes right here. Winning and
                // escaping continue with the command below —which is what
                // RM2k does when there are no branches— and losing goes to
                // `BATTLE_LOSE`, that is to the Game Over.
                //
                // With `escape_mode` 0 —escape forbidden— the escape's
                // destination says so, `BATTLE_NO_ESCAPE`, and the battle
                // leaves Escape out. Until 2026-10-04 it pointed to the
                // victory's and the battle let you escape anyway.
                //
                // With `escape_mode` 1 the `OP_DONE` that escaping goes to
                // follows the opcode, and the other two skip it.
                //
                // A battle a troop page ended with `TerminateBattle` goes on
                // below too: RM2k's `Abort` picks no handler.
                let done_at = length + 11;
                let next_at = done_at + usize::from(escape_ends);
                let escape = if no_escape {
                    BATTLE_NO_ESCAPE
                } else if escape_ends {
                    done_at
                } else {
                    next_at
                };
                let lose = if losing_is_game_over {
                    BATTLE_LOSE
                } else {
                    next_at
                };
                let mut p = vec![OP_BATTLE];
                p.extend(word(troop)?);
                p.extend(usize_word(next_at)?);
                p.extend(usize_word(escape)?);
                p.extend(usize_word(lose)?);
                p.extend(usize_word(next_at)?);
                if escape_ends {
                    p.push(ctx.end());
                }
                piece = p;
            } else {
                battles.push(Battle {
                    at: pieces.len(),
                    troop,
                    destinations: [None; 3],
                    game_over: losing_is_game_over,
                    escape_ends,
                    no_escape,
                    seen: 0,
                    exits: vec![],
                });
                // The room, filled in at the `EndBattle`.
                piece = vec![0; 11];
            }
        } else if BATTLE_HANDLERS.contains(&cmd.code) {
            let Some(current) = battles.last_mut() else {
                return cannot();
            };
            let n = BATTLE_HANDLERS.iter().position(|&h| h == cmd.code).unwrap();
            // The previous handler's body ends here and is taken out of the
            // block with a jump to the end, patched when closing it. It is
            // the same `ShowChoiceOption` does, and for the same reason: that
            // way there is no need to look at the indentation.
            piece = if current.seen == 0 {
                vec![]
            } else {
                vec![OP_GOTO, 0, 0]
            };
            if !piece.is_empty() {
                current.exits.push(pieces.len());
            }
            current.seen += 1;
            if current.destinations[n].is_some() {
                return cannot();
            }
            current.destinations[n] = Some(length + piece.len());
        } else if cmd.code == END_BATTLE {
            let Some(current) = battles.pop() else {
                return cannot();
            };
            // With `escape_mode` 1 the block ends in an `OP_DONE` for the
            // escape, behind a jump that the last handler's body falls into
            // and that skips it. The handlers' way out is past both.
            let ends = current.escape_ends && current.destinations[1].is_none();
            let end = if ends { length + 4 } else { length };
            let mut table = vec![OP_BATTLE];
            table.extend(word(current.troop)?);
            for (n, dest) in current.destinations.iter().enumerate() {
                // The handler the page does not have falls at the end of the
                // block, which is what RM2k does with a sub-index without a
                // branch: `SetSubcommandIndex` and carry on. **Except the
                // defeat with `defeat_mode` 0**, which there is not a missing
                // branch but the Game Over: see `BATTLE_LOSE`; and the escape
                // with `escape_mode` 1, which ends the page.
                let d = match dest {
                    None if n == 2 && current.game_over => BATTLE_LOSE,
                    None if n == 1 && current.no_escape => BATTLE_NO_ESCAPE,
                    None if n == 1 && ends => length + 3,
                    None => end,
                    Some(d) => *d,
                };
                table.extend(usize_word(d)?);
            }
            // And the battle a troop page ended with `TerminateBattle`: past
            // the handlers, whichever there are —RM2k's `Abort` picks none—.
            table.extend(usize_word(end)?);
            pieces[current.at] = table;
            for out in current.exits {
                pieces[out] = with_dest(&pieces[out], end)?;
            }
            piece = if ends {
                let mut p = vec![OP_GOTO];
                p.extend(usize_word(end)?);
                p.push(ctx.end());
                p
            } else {
                vec![]
            };
        } else if cmd.code == SHOW_CHOICE {
            if ctx.messages.is_none() {
                return cannot();
            }
            let options = &options_of[&i];
            if options.is_empty() {
                return cannot();
            }
            if options.iter().enumerate().any(|(k, (n, _))| *n != k as i64) {
                return cannot();
            }
            let mut cancel = cmd.p(0).unwrap_or(0);
            // **Cancelling to an option that is not there runs none**:
            // `choice_result` is `cancel_type - 1`, no `ShowChoiceOption`
            // carries that index —`CommandOptionGeneric` skips them all— and
            // the page goes on after the `ShowChoiceEnd`. It is the shop of
            // map 348, which gives 4 to a choice of two. Here it is one more
            // entry in the table, after the options, whose destination is the
            // end of the choice; the cursor never reaches it, only cancel.
            // The length counts it —it is what walks the code past the
            // table— and the cancel byte is [`CANCEL_PAST`], which tells the
            // ROM that the last entry is cancel's alone.
            //
            // `cancel_type` 5 is the editor's "cancel branch", whatever the
            // number of options: one more `ShowChoiceOption`, with index 4,
            // that the window does not show —`GetChoices(4)`— and cancel
            // runs. It is the same entry, past the options, with the
            // branch's body as its destination instead of the end. It is
            // The Book of Three's "All Five Dreams", and 21 choices in
            // Sunset and 21 in Vampires Dawn, of two to four options.
            let branch = cancel == CANCEL_BRANCH;
            let past = cancel > options.len() as i64;
            if past {
                cancel = CANCEL_PAST;
            }
            // OP_CHOICE: how many options (byte), what cancel does (byte),
            // and then one entry per option: the text box (word) and the
            // destination (word). It is `ShowChoice`.
            //
            // **One text box per option**, and since 2026-10-04 all of them
            // the same one: see `choice_boxes`. Moving the cursor is
            // recomposing the window with the bar under another line.
            //
            // The destination is absolute within the page, like OP_IF's, and
            // each option's body ends in an OP_GOTO to the end of the choice.
            let frames = choice_boxes(options, ctx.indices, ctx.messages.as_deref_mut().unwrap())?;
            ctx.lose_dropped(cmd);
            choices.push(Choice {
                at: pieces.len(),
                n: options.len(),
                cancel,
                past,
                branch,
                frames,
                destinations: vec![None; options.len()],
                cancel_body: None,
                seen: 0,
                exits: vec![],
                question: asked.remove(&i),
            });
            // The table's room, filled in at the `ShowChoiceEnd`: three more
            // bytes for the question's box and lines.
            let asks = choices.last().unwrap().question.is_some();
            piece = vec![0; 3 + 3 * asks as usize + 4 * (options.len() + past as usize)];
        } else if cmd.code == SHOW_CHOICE_OPTION {
            let Some(current) = choices.last_mut() else {
                return cannot();
            };
            let n = cmd.p(0).unwrap_or(0);
            // The cancel branch: see `SHOW_CHOICE`. With another
            // `cancel_type` nothing reaches it, as in RM2k, and its body is
            // compiled all the same.
            let cancel_branch = n == CHOICE_MAX;
            if cancel_branch && current.cancel_body.is_some() {
                return cannot();
            }
            if !cancel_branch && !(0..current.n as i64).contains(&n) {
                return cannot();
            }
            // The previous option's body ends here: it is taken out of the
            // choice with a jump to the end, patched when closing it. Emitting
            // it here and not at the body's `END` is what keeps this from
            // depending on looking at the indentation.
            piece = if current.seen == 0 {
                vec![]
            } else {
                vec![OP_GOTO, 0, 0]
            };
            if !piece.is_empty() {
                current.exits.push(pieces.len());
            }
            current.seen += 1;
            if cancel_branch {
                current.cancel_body = Some(length + piece.len());
            } else {
                current.destinations[n as usize] = Some(length + piece.len());
            }
        } else if cmd.code == SHOW_CHOICE_END {
            let Some(current) = choices.pop() else {
                return cannot();
            };
            if current.destinations.iter().any(|d| d.is_none()) {
                return cannot();
            }
            let entries = current.n + current.past as usize;
            // OP_ASK is OP_CHOICE with the question in front: its box (word)
            // and how many lines it has (byte), under which the options go.
            let mut table = match current.question {
                None => vec![OP_CHOICE],
                Some((at, lines)) => {
                    let mut t = vec![OP_ASK];
                    t.extend(usize_word(at)?);
                    t.push(byte(lines as i64)?);
                    t
                }
            };
            table.extend([byte(entries as i64)?, byte(current.cancel)?]);
            for (frame, dest) in current.frames.iter().zip(&current.destinations) {
                table.extend(usize_word(*frame)?);
                table.extend(usize_word(dest.unwrap())?);
            }
            if current.past {
                // The box is the last option's, which is never drawn from
                // here: cancelling closes the window.
                table.extend(usize_word(*current.frames.last().unwrap())?);
                let to = match current.cancel_body {
                    Some(body) if current.branch => body,
                    _ => length,
                };
                table.extend(usize_word(to)?);
            }
            pieces[current.at] = table;
            for out in current.exits {
                pieces[out] = with_dest(&pieces[out], length)?;
            }
            piece = vec![];
        } else if cmd.code == COND_BRANCH && cmd.p(0) == Some(COND_DECISION_KEY) {
            // "Started by the decision key" is known when compiling for
            // most pages —see [`decision_key`]—, and then it costs the ROM
            // nothing: a yes runs the branch above and skips the `else`, a
            // no is a jump to the `else` or the `end`. Zounds' jail guards
            // ask it on their parallel pages, where it is always no. On a
            // touch or collision page the ROM answers: Alter Aila asks it
            // on hundreds of them.
            match ctx.decision_key {
                DecisionKey::Unknown => return cannot(),
                DecisionKey::Yes => {
                    stack.push(Open::Nowhere);
                    piece = vec![];
                }
                DecisionKey::No => {
                    stack.push(Open::End(pieces.len()));
                    piece = vec![OP_GOTO, 0, 0];
                }
                DecisionKey::Asked => {
                    stack.push(Open::End(pieces.len()));
                    piece = vec![OP_IF_DECISION_KEY, 0, 0];
                }
            }
        } else if cmd.code == COND_BRANCH {
            // OP_IF: kind (byte), operand (word), polarity (byte),
            // destination (word): `ConditionalBranch` with a switch
            // condition. If it is not met, the cursor jumps to the
            // destination, which is the `else` or the `end` of that same
            // branch. The polarity is RM2k's reversed and on purpose: there
            // `parameters[2] == 0` means "has to be on", so here 0 is "on"
            // and 1 is "off", same as the data.
            //
            // The destination is **absolute** within the page, not relative:
            // the ROM's cursor is a 16-bit index into the same array, so
            // assigning it is the whole jump.
            stack.push(Open::End(pieces.len()));
            piece = branch_bytes(ctx, cmd, map_events.as_ref())?;
        } else if cmd.code == COND_ELSE {
            let Some(open) = stack.pop() else {
                return cannot();
            };
            // OP_GOTO: destination (word): the unconditional jump emitted
            // where the `else` was, so the branch above skips the one below.
            piece = vec![OP_GOTO, 0, 0];
            // The `if`'s destination is **after** this jump, which is where
            // the branch below starts; the jump's is resolved at the `end`,
            // with the piece left open in its place.
            patch(&mut pieces, open, length + 3)?;
            stack.push(Open::End(pieces.len()));
        } else if cmd.code == COND_END {
            let Some(open) = stack.pop() else {
                return cannot();
            };
            patch(&mut pieces, open, length)?;
            piece = vec![];
        } else if cmd.code == LABEL {
            label_at.insert(i, length);
            piece = vec![];
        } else if cmd.code == LOOP {
            // `Loop` does nothing: it is where its `EndLoop` jumps back to.
            if !loop_waits(commands, i) && !loop_ends(commands, i) {
                return cannot();
            }
            label_at.insert(i, length);
            piece = vec![];
        } else if cmd.code == END_LOOP {
            let Some(start) = loop_start(commands, i) else {
                return cannot();
            };
            let mut p = vec![OP_GOTO];
            p.extend(usize_word(label_at[&start])?);
            piece = p;
        } else if cmd.code == BREAK_LOOP {
            let Some(t) = break_target(commands, i) else {
                return cannot();
            };
            forward.push((pieces.len(), t));
            piece = vec![OP_GOTO, 0, 0];
        } else if cmd.code == END_EVENT_PROCESSING {
            // RM2k's ends the frame it runs in and no other —easyrpg's
            // `Game_Interpreter::EndEventProcessing` moves that frame's index
            // past its last command—: a jump past this frame's last command,
            // where a page has its `OP_DONE` and a body pasted in place of a
            // `CallEvent` goes on with its caller. Not an `OP_DONE` here,
            // which in a pasted body would end the caller's page too.
            forward.push((pieces.len(), commands.len()));
            piece = vec![OP_GOTO, 0, 0];
        } else if cmd.code == JUMP_TO_LABEL {
            // OP_GOTO to where the label was emitted, or nothing if the page
            // has no label with that number.
            piece = match targets[&i] {
                None => vec![],
                Some(t) => match label_at.get(&t) {
                    Some(&dest) => {
                        let mut p = vec![OP_GOTO];
                        p.extend(usize_word(dest)?);
                        p
                    }
                    None => {
                        forward.push((pieces.len(), t));
                        vec![OP_GOTO, 0, 0]
                    }
                },
            };
        } else if cmd.code == SHOP_TRANSACTION {
            // An `OpenShop`'s branches, `Transaction`, `NoTransaction` and
            // `EndShop`: a branch with `else`, whose condition is whether the
            // shop that just closed had a deal. RPG_RT leaves that in the
            // sub-index of the shop's indentation —easyrpg's
            // `CommandOpenShop`, with `Scene_Shop`'s `did_transaction`— and
            // the two branches run or skip their body by it, as a choice's
            // options do. Here `Transaction` is an `OP_IF_TRADED` to the
            // `NoTransaction`'s body, and the `NoTransaction` an `OP_GOTO` to
            // the end, which the body above falls into.
            //
            // The block is opened by the `OpenShop` itself, when a branch
            // follows it: its `parameters[2]` says the same, and easyrpg
            // does not look at it either.
            let Some(current) = shops.last_mut() else {
                return cannot();
            };
            if current.transaction || current.no_transaction {
                return cannot();
            }
            current.transaction = true;
            current.open = Some(pieces.len());
            piece = vec![OP_IF_TRADED, 0, 0];
        } else if cmd.code == SHOP_NO_TRANSACTION {
            let Some(current) = shops.last_mut() else {
                return cannot();
            };
            if current.no_transaction {
                return cannot();
            }
            current.no_transaction = true;
            current.exits.push(pieces.len());
            piece = match current.open.take() {
                Some(open) => {
                    patch(&mut pieces, Open::End(open), length + 3)?;
                    vec![OP_GOTO, 0, 0]
                }
                // No `Transaction` above: a deal skips this body —the
                // `OP_GOTO` to the end— and no deal jumps over that jump.
                None => {
                    let mut p = vec![OP_IF_TRADED];
                    p.extend(usize_word(length + 6)?);
                    p.extend([OP_GOTO, 0, 0]);
                    p
                }
            };
        } else if cmd.code == SHOP_END {
            let Some(current) = shops.pop() else {
                return cannot();
            };
            if let Some(open) = current.open {
                patch(&mut pieces, Open::End(open), length)?;
            }
            for out in current.exits {
                pieces[out] = with_dest(&pieces[out], length)?;
            }
            piece = vec![];
        } else if cmd.code == SHOW_INN {
            piece = compile_inn(ctx, cmd, length)?;
        } else if cmd.code == CONTROL_SWITCHES
            && cmd.parameters.len() >= 4
            && cmd.p(3) == Some(SWITCH_TOGGLE)
        {
            piece = compile_toggle(ctx.indices, cmd, length)?;
        } else if matches!(cmd.code, INN_STAY | INN_NO_STAY | INN_END) {
            // The inn's three branches. None of the game's 18 pages uses them
            // —measured on 2026-09-20—, and doing them requires exactly what
            // `compile_inn` does not have: a place to put the body of
            // "stayed" inside a choice that is already built.
            return cannot();
        } else if cmd.code == CALL_EVENT {
            piece = compile_call(ctx, cmd, length, depth, map_events.as_ref())?;
            // One that was skipped leads nowhere, whatever it calls does.
            if piece.is_empty() && followed.places.taken(i).is_some() {
                skipped_calls.insert(i);
                followed = follow_page(ctx, commands, own_events.as_ref(), &skipped_calls);
            }
        } else if let Some(&j) = asks.get(&i) {
            // The question: its boxes but the last, as `OP_MESSAGE`s, and the
            // last one to the choice, if its options still fit under it.
            let mut frames = message_frames(ctx, cmd, &extra)?;
            let (at, lines) = *frames.last().unwrap();
            if lines + options_of[&j].len() <= CHOICE_MAX as usize {
                asked.insert(j, (at, lines));
                frames.pop();
            }
            let mut p = Vec::new();
            for (at, _) in frames {
                p.push(OP_MESSAGE);
                p.extend(usize_word(at)?);
            }
            piece = p;
        } else if let Some(&j) = input_after.get(&i) {
            piece = compile_number(ctx, Some(cmd), &extra, &commands[j])?;
        } else if cmd.code == INPUT_NUMBER {
            piece = compile_number(ctx, None, &[], cmd)?;
        } else {
            let p = compile_command(ctx, cmd, &extra, map_events.as_ref())?;
            if matches!(cmd.code, SHOW_PICTURE | MOVE_PICTURE) {
                let start = starts.get(&i);
                // What a move moves is what the page's show put up; if it
                // was not the page's, what the map has under that number.
                let plane = match start.and_then(|g| g.shown()) {
                    Some(at) => small_shows.get(&at).copied(),
                    None => Plane::of(cmd, ctx.pictures.as_deref()),
                }
                .filter(|_| crate::transparencies::small(&p));
                if let (SHOW_PICTURE, Some(plane)) = (cmd.code, plane) {
                    small_shows.insert(i, plane);
                }
                let lost = plane.map(|plane| crate::transparencies::lost(cmd, plane, start));
                for (kind, text, name) in lost.into_iter().flatten() {
                    match name {
                        Some(name) => ctx.losses.lose_about(Some(cmd.code), kind, text, &name),
                        None => ctx.lose(cmd, kind, text),
                    }
                }
            }
            if let Some(to) = followed.recalled[i] {
                note_recalled(ctx, to);
            }
            if cmd.code == OPEN_SHOP
                && commands.get(i + 1).is_some_and(|c| {
                    matches!(c.code, SHOP_TRANSACTION | SHOP_NO_TRANSACTION | SHOP_END)
                })
            {
                shops.push(Shop::default());
            }
            let mut p = p;
            // A fade's move that compiled to the big picture's: only then is
            // the layer taken down, after it or a few commands later.
            if fade_outs.values().any(|(m, _)| *m == i)
                && matches!(p.first(), Some(&(OP_BIG_MOVE | OP_BIG_ZOOM)))
            {
                faded_big.insert(i);
            }
            if let Some((_, numbers)) = fade_outs.get(&i).filter(|(m, _)| faded_big.contains(m)) {
                // Taken down as their `ErasePicture`s would: the game's
                // windows they covered come back too —see [`window_cover`]—.
                for &number in numbers {
                    let taken = [OP_PICTURE_ERASE, big_slot(number)];
                    let erase = Command::new(ERASE_PICTURE, cmd.indent, "", vec![number]);
                    p.extend(taken);
                    p.extend(window_cover(ctx, &erase, &taken)?);
                }
            }
            piece = p;
        }
        if ctx.songs.is_some() {
            let played = ctx.songs.as_ref().unwrap().requested != requested;
            follow_exit(ctx, cmd, &mut exit, played);
        }
        length += piece.len();
        pieces.push(piece);
    }
    *at = None;
    if !stack.is_empty() || !choices.is_empty() || !battles.is_empty() || !shops.is_empty() {
        return cannot();
    }
    // A `BreakLoop` with no `EndLoop` after it ends the frame: it lands past
    // the last command.
    label_at.entry(commands.len()).or_insert(length);
    for (at, t) in forward {
        patch(&mut pieces, Open::End(at), label_at[&t])?;
    }
    // What was noted from the `PlayBGM`s counts only if the page compiles:
    // one that does not, does not run, and says nothing about how the map is
    // left.
    if let Some(song) = exit.pending {
        exit.noted.push((song, false));
    }
    if let Some(songs) = ctx.songs.as_deref_mut() {
        for (song, is_exit) in exit.noted {
            songs.note_exit(song, is_exit);
        }
        for (dest, song) in exit.jumps {
            songs.jump(dest, song);
        }
    }
    let mut code: Vec<u8> = pieces.concat();
    // The `OP_DONE` belongs to the page and not to the piece: a body in place
    // carrying it would end the caller's page instead of returning control
    // to it. See `base`.
    if depth == 0 {
        code.push(ctx.end());
    }
    Ok(code)
}

// --- following an exit song ------------------------------------------------------

/// Follows, command by command, whether the page's last `PlayBGM` is an
/// exit one —see `exit_songs` in the converter's `Songs`—: it is if what
/// comes up to a `Teleport` to another map plays no effect (`played_sound`),
/// turns on no other song and does not branch. What was noted is passed to
/// the registry only if the page compiles.
///
/// A jump to the same map also cuts it: it reloads the package with the
/// song playing, which is the inheritance case and not the leaving one.
///
/// And it notes each jump to another map with the song it carries if it is
/// an exit one, or None: see `Songs::jump`.
fn follow_exit(ctx: &mut Ctx, cmd: &Command, exit: &mut Exit, played_sound: bool) {
    let songs = ctx.songs.as_deref_mut().unwrap();
    let current = songs.current;
    // A troop page leaves no map: it has no `Teleport`, and its `PlayBGM`
    // plays in the battle and not on the way out of a map.
    if current == Some(Package::Battle) {
        return;
    }
    let here = |dest: Option<usize>| match (current, dest) {
        (Some(Package::Map(c)), Some(d)) => c == d,
        (None, None) => true,
        _ => false,
    };
    if cmd.code == TELEPORT && current.is_some() {
        let dest = (ctx.map_index)(cmd.p(0).unwrap_or(0));
        if let Some(d) = dest {
            if !here(Some(d)) {
                exit.jumps.push((d, exit.pending));
            }
        }
    }
    if cmd.code == PLAY_BGM && !cmd.string.is_empty() {
        if let Some(p) = exit.pending {
            exit.noted.push((p, false));
        }
        exit.pending = songs.song(&cmd.string);
        return;
    }
    let Some(pending) = exit.pending else { return };
    if cmd.code == TELEPORT {
        // A teleport to a map not carried is a message box, not an exit.
        let dest = (ctx.map_index)(cmd.p(0).unwrap_or(0));
        let is_exit = dest.is_some() && !here(dest);
        exit.noted.push((pending, is_exit));
        exit.pending = None;
    } else if played_sound
        || CUT_THE_EXIT.contains(&cmd.code)
        || CUT_THE_EXIT_TOO.contains(&cmd.code)
    {
        exit.noted.push((pending, false));
        exit.pending = None;
    }
}

/// Where a page's commands run, started where `own` says: see [`Followed`].
fn follow_page(
    ctx: &Ctx,
    commands: &[Command],
    own: Option<&MapEvents>,
    skipped_calls: &BTreeSet<usize>,
) -> Followed {
    let start = Start {
        map: own.filter(|m| m.known()).map(|m| m.map_id),
        jumped: own.is_some_and(|m| m.jumped),
        sure: own.is_none_or(|m| !m.jumped || m.sure),
    };
    Followed::of(
        commands,
        start,
        &|n| Some(&ctx.game.common_events.get(&n)?.commands[..]),
        &|map, event, page| own?.page_of(map, event, page),
        &|map| (ctx.map_index)(map).is_some(),
        skipped_calls,
    )
}

/// A `RecallToLocation` to RM2k's map `to`, which the page put in its
/// variable itself —the breaking floors load 61 or 60 into it, and jump
/// right away; see [`Followed::recalled`]—: noted as the map's destination
/// in the song registry, same as a `Teleport`. It is where it comes from
/// which song may be playing on arrival. What is not known —the way back
/// from a tutorial, which jumps to whatever another page remembered— is not
/// noted, and it is the only thing the audio does not see: the song that
/// arrives that way has to be in the destination's package by another path.
/// In the game it is the droid tutorial going back to 48 with the song it
/// left there with.
fn note_recalled(ctx: &mut Ctx, to: i64) {
    let (Some(index), Some(songs)) = ((ctx.map_index)(to), ctx.songs.as_deref_mut()) else {
        return;
    };
    songs.dest(index);
    if songs.current != Some(Package::Map(index)) {
        songs.jump(index, None);
    }
}

/// Keeps the last constant the page put in each variable, and forgets the
/// variable if it wrote it some other way. It does not look at branches: it
/// is for [`Followed::recalled`], a `RecallToLocation`'s destination.
pub(crate) fn note_constant(cmd: &Command, constants: &mut HashMap<i64, i64>) {
    let p = &cmd.parameters;
    let v = |i: usize| p[i] as i64;
    if cmd.code == CONTROL_VARS && p.len() >= 6 && v(0) == VAR_POINTER {
        // Any of them may be the one written.
        constants.clear();
    } else if cmd.code == CONTROL_VARS && p.len() >= 6 {
        let (first, last) = if v(0) == 0 {
            (v(1), v(1))
        } else {
            (v(1), v(2))
        };
        for number in first..=last {
            constants.remove(&number);
        }
        if v(0) == 0 && v(3) == VAR_SET && v(4) == VAR_CONSTANT {
            constants.insert(v(1), v(5));
        }
    } else if matches!(
        cmd.code,
        MEMORIZE_LOCATION | KEY_INPUT_PROC | STORE_TERRAIN_ID | STORE_EVENT_ID
    ) && !p.is_empty()
    {
        let written: &[i32] = match cmd.code {
            MEMORIZE_LOCATION => &p[..p.len().min(3)],
            STORE_TERRAIN_ID | STORE_EVENT_ID => &p[p.len().min(3)..p.len().min(4)],
            _ => &p[..1],
        };
        for &number in written {
            constants.remove(&(number as i64));
        }
    }
}

// --- the commands that are built from several opcodes ----------------------------

/// `CallEvent`: a call into a body the cartridge has once, or the called
/// body pasted in the place of the call.
///
/// In RM2k this is `Push<ExecutionType::Call>`, a stack of frames. The
/// console has one, the foreground's —`call_push` in the runtime's
/// common_events.s—, and a call is a call when the frame has it and the
/// callee is somewhere the console can point at: a common event's shared
/// body (`OP_CALL`, when the body compiled with the map is the cartridge's:
/// see `shares`) or a page of this map (`OP_CALL_PAGE`, by its index in the
/// page table). The rest **pastes** the callee's body in the place of the
/// call: a parallel page's calls, a page called after a jump to another
/// map, a common event the map changes. Pasting gives the same result
/// because the callee runs whole before the caller goes on, and it was the
/// only way until 2026-10-02 for common events and until 2026-10-15 for
/// pages; what it costs is size, times the number of callers, which on
/// Frozen World's battle screen was the whole map.
///
/// **If the called one does not compile, the call is skipped**, which is
/// what the port has always done with this command. It is declared debt and
/// not equivalence, and requiring it to compile would cost 183 pages that
/// run today: measured, only 6 of the 189 pages that compile and call have
/// all their targets compilable.
fn compile_call(
    ctx: &mut Ctx,
    cmd: &Command,
    length: usize,
    depth: usize,
    map_events: Option<&MapEvents>,
) -> Step<Vec<u8>> {
    let p = &cmd.parameters;
    if p.len() < 2 {
        return Ok(vec![]);
    }
    if depth >= CALL_MAX {
        // Past it, a common event with a shared body is called all the same,
        // without what it would have of this map: two that call each other
        // and change with it are pasted CALL_MAX times, and go on as calls.
        if let Some(call) = ctx.shared_call(p) {
            return Ok(call);
        }
        ctx.lose(
            cmd,
            "call-skipped",
            format!("a call nested past {CALL_MAX} levels is skipped"),
        );
        return Ok(vec![]);
    }
    if p[0] == 0 && ctx.game.patches.counters.contains_key(&p[1]) {
        return compile_counter(ctx, p[1]);
    }
    if p[0] == 0 && ctx.game.patches.menus.replaced.contains_key(&p[1]) {
        return Ok(crate::commons::menu_open(ctx.game, p[1]));
    }
    if let (0, Some(commons)) = (p[0], ctx.commons) {
        // Inside a shared body, a call to another: `OP_CALL` to its body, or
        // nothing if it has none, which is the same skip as a pasted call
        // whose body does not compile. See [`crate::commons`].
        return Ok(match commons.get(&p[1]) {
            Some(&index) => vec![OP_CALL, index],
            None => {
                if ctx
                    .game
                    .common_events
                    .get(&p[1])
                    .is_some_and(|c| !c.commands.is_empty())
                {
                    ctx.lose(
                        cmd,
                        "call-skipped",
                        format!(
                            "common event {} does not compile, and the call is skipped",
                            p[1]
                        ),
                    );
                }
                vec![]
            }
        });
    }
    if let (0, Some(shared), Some(call)) = (p[0], ctx.shared, ctx.shared_call(p)) {
        if shares(ctx, p[1], shared, map_events)? {
            return Ok(call);
        }
    }
    if let (2, Some(me)) = (p[0], map_events) {
        return compile_call_by(ctx, cmd, me);
    }
    let (body, context) = if p[0] == 0 {
        // A common event, by number. The game's are cut almost all of them
        // at `ControlVars` and at the original's own menus.
        (
            ctx.game
                .common_events
                .get(&p[1])
                .map(|c| c.commands.clone()),
            map_events.map(MapEvents::in_a_common),
        )
    } else if p[0] == 1 && p.len() >= 3 && map_events.is_some() {
        // A map event, by id and **page number**, which in RM2k starts at
        // one: it is `CommandCallEvent`'s `page->ID`.
        //
        // "This event" inside the called one is **the called one**, not the
        // caller: `Push` passes it `event->GetId()`. Without this a
        // Hover-Tram route would move the Tram Officer.
        let me = map_events.unwrap();
        let Some(pages) = me.pages(p[1]) else {
            let absent = absence(p[1].into(), map_events);
            ctx.lose(
                cmd,
                "call-skipped",
                format!(
                    "event {} {absent}, and the call to its page is skipped",
                    p[1]
                ),
            );
            return Ok(vec![]);
        };
        if !(1 <= p[2] && p[2] as usize <= pages.len()) {
            return Ok(vec![]);
        }
        // **As a call**, `OP_CALL_PAGE` with the page's index in the map's
        // table, since 2026-10-15: the page is in the map already, compiled
        // as itself, and the console runs it from where the table points
        // and comes back at its `OP_DONE`. That is RM2k's own frame, and it
        // is what fits Frozen World's battle screen, whose pages call the
        // same pages dozens of times: pasted, four megabytes. Pasted still
        // from a parallel page —the stack is the foreground's; see
        // `MapEvents::stack`— and after a jump to another map, where the
        // table the console would index is the other map's. A page the map
        // leaves out whole has no index, and is pasted as before. Whether
        // the callee compiles is not known here: the console skips a call
        // to a page with no code, and `map_pages` notes it once it knows.
        if me.stack && !me.jumped {
            if let Some(index) = me.page_slot(p[1], p[2]) {
                me.page_calls.borrow_mut().push(crate::pages::PageCall {
                    path: ctx.losses.path(),
                    event: p[1],
                    page: p[2],
                });
                let mut out = vec![OP_CALL_PAGE];
                out.extend(index.to_le_bytes());
                return Ok(out);
            }
        }
        (
            Some(pages[p[2] as usize - 1].clone()),
            Some(me.for_event(p[1])),
        )
    } else {
        // A map event's page called from where there is no map, a common
        // event's shared body: by its number, or by a variable.
        if p[0] == 2 {
            ctx.lose(
                cmd,
                "call-skipped",
                "a call to an event's page by a variable from a common event's shared body is skipped",
            );
        } else {
            ctx.lose(
                cmd,
                "call-skipped",
                format!(
                    "a call to event {}'s page from a common event's shared body is skipped",
                    p[1]
                ),
            );
        }
        return Ok(vec![]);
    };
    let Some(body) = body else { return Ok(vec![]) };
    if body.is_empty() {
        return Ok(vec![]);
    }
    // What the pasted body loses is noted under it, with the call's command
    // in the frame above.
    ctx.losses.enter(if p[0] == 0 {
        Origin::Common(p[1])
    } else {
        Origin::Called {
            event: p[1],
            page: p[2],
        }
    });
    // A called frame carries no decision key: see [`decision_key`].
    let key = std::mem::replace(&mut ctx.decision_key, DecisionKey::No);
    let pasted = compile_page(ctx, &body, context, length, depth + 1);
    ctx.decision_key = key;
    ctx.losses.leave();
    let pasted = pasted?;
    if pasted.is_none() {
        // One that does not fit in the page pasted is still there to call.
        if let Some(call) = ctx.shared_call(p) {
            return Ok(call);
        }
        let what = if p[0] == 0 {
            format!("common event {}", p[1])
        } else {
            format!("event {}'s page {}", p[1], p[2])
        };
        ctx.lose(
            cmd,
            "call-skipped",
            format!("{what} does not compile here, and the call is skipped"),
        );
    }
    Ok(pasted.unwrap_or_default())
}

/// A `CallEvent` by two variables, `[2, event, page]`: the event's id in
/// one and the page's number in the other, so which page it is is known
/// only when it runs. `OP_CALL_BY` carries the two slots and the ids of the
/// map's events by their index, as runs, and the console finds the page in
/// the map's table and calls it as `OP_CALL_PAGE` does. Until 2026-12-18 it
/// was skipped: The Longing Ribbon's battle, whose fighters are events and
/// their moves their pages, is the only one in the ports.
///
/// Skipped still from a parallel page, which has no call stack to come back
/// from —and cannot paste what it does not know, as it does with a call by
/// number: see `MapEvents::stack`—, and where the compiler is not sure of
/// the map: after a jump to one it does not know, or that only a branch
/// took. After a jump to one it knows, the ids are that map's, and so is the
/// table the console looks at.
fn compile_call_by(ctx: &mut Ctx, cmd: &Command, me: &MapEvents) -> Step<Vec<u8>> {
    let p = &cmd.parameters;
    let mut skipped = |why: &str| {
        ctx.lose(
            cmd,
            "call-skipped",
            format!("a call to an event's page by a variable {why}, and is skipped"),
        );
        Ok(vec![])
    };
    if p.len() < 3 {
        return skipped("names no page");
    }
    if !me.stack {
        return skipped("is in a parallel page");
    }
    let sure = !me.jumped || me.sure;
    let Some(ids) = me.ids().filter(|_| sure) else {
        return skipped("is after a jump, on a map that is not known");
    };
    let mut runs: Vec<(i32, usize, usize)> = Vec::new();
    // The cartridge's own events, 0 in the list, are nobody a variable names.
    for (index, id) in ids.into_iter().enumerate().filter(|&(_, id)| id > 0) {
        match runs.last_mut() {
            // Ids one after the other whose indices are too: only the test
            // pages' event, first, and the copies', last, are left out.
            Some((first, _, n)) if *first + *n as i32 == id => *n += 1,
            _ => runs.push((id, index, 1)),
        }
    }
    let mut out = vec![OP_CALL_BY];
    out.extend(ctx.indices.variable_slot(p[1].into())?.to_le_bytes());
    out.extend(ctx.indices.variable_slot(p[2].into())?.to_le_bytes());
    out.push(byte(runs.len() as i64)?);
    for (id, index, n) in runs {
        out.extend(word(id.into())?);
        out.push(byte(index as i64)?);
        out.push(byte(n as i64)?);
    }
    Ok(out)
}

/// Whether a page of this map can call common event `number`'s shared body
/// instead of pasting it: [`same_without_the_map`], **and that no body it
/// reaches by calls shows a picture of this map**: see
/// [`shows_the_maps_pictures`]. A shared body calls the cartridge's, which
/// has none of the map's: until 2026-12-19 only the first was asked, and a
/// page that called a common event that called the one with the pictures
/// showed none. The page pastes the bodies on the way to that one, and goes
/// on calling the others, since each call in a pasted body asks this again.
fn shares<'a>(
    ctx: &mut Ctx<'a>,
    number: i32,
    shared: &'a BTreeMap<i32, u8>,
    map_events: Option<&MapEvents>,
) -> Step<bool> {
    if !same_without_the_map(ctx, number, shared, map_events)? {
        return Ok(false);
    }
    let game = ctx.game;
    let mut seen = BTreeSet::from([number]);
    let mut pending = vec![number];
    while let Some(n) = pending.pop() {
        // One a custom menu replaces is the menu's opcode, and calls nobody.
        if game.patches.menus.replaced.contains_key(&n) {
            continue;
        }
        if n != number && shows_the_maps_pictures(ctx, n, shared, map_events)? {
            return Ok(false);
        }
        let calls = crate::commons::callees(game, &game.common_events[&n].commands);
        pending.extend(calls.into_iter().filter(|&c| seen.insert(c)));
    }
    Ok(true)
}

/// Whether common event `number`'s body, its calls as calls, compiles on
/// this map to something else than without the map's pictures. One the map
/// does not carry changes nothing, and pasting the body for it would only
/// cost cartridge. Nor does one whose shared body shows its pictures itself,
/// from the cartridge's, because an automatic common event reaches it too:
/// see [`Pictures::in_bodies`].
///
/// **Only the pictures**, and not the rest a map changes in a body: an event
/// it moves, an effect's other sample. Those are still lost two calls deep.
/// All of it is only a question: it numbers and notes in copies.
fn shows_the_maps_pictures<'a>(
    ctx: &mut Ctx<'a>,
    number: i32,
    shared: &'a BTreeMap<i32, u8>,
    map_events: Option<&MapEvents>,
) -> Step<bool> {
    let commands = &ctx.game.common_events[&number].commands;
    let its_own = ctx
        .pictures
        .as_deref()
        .is_some_and(|p| p.in_bodies.contains(&number));
    if its_own
        || !commands
            .iter()
            .any(|c| matches!(c.code, SHOW_PICTURE | MOVE_PICTURE))
    {
        return Ok(false);
    }
    let compiled = |mut pictures: Option<Pictures>| {
        let mut messages = ctx
            .messages
            .as_deref()
            .map(|m| Messages::measuring(m.step, m.window));
        let mut songs = ctx.songs.as_deref().cloned();
        let mut graphics = ctx.graphics.as_deref().cloned();
        let mut troops = ctx.troops.as_deref().cloned();
        let mut asked = Ctx {
            game: ctx.game,
            indices: ctx.indices,
            sound: ctx.sound,
            map_index: ctx.map_index,
            messages: messages.as_mut(),
            songs: songs.as_mut(),
            graphics: graphics.as_mut(),
            pictures: pictures.as_mut(),
            troops: troops.as_mut(),
            commons: Some(shared),
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: ctx.landings,
            jump: None,
            decision_key: DecisionKey::No,
        };
        let here = map_events.map(MapEvents::in_a_common);
        compile_page(&mut asked, commands, here, 0, 0).map_err(Stop::Fatal)
    };
    let pictures = ctx.pictures.as_deref().cloned();
    Ok(compiled(pictures)? != compiled(None)?)
}

/// Whether common event `number`'s body compiled **with this map** is byte
/// for byte the body compiled **without a map**, which is the one in the
/// cartridge. Both are compiled here, as shared bodies, with the page's
/// registries, and the calls in it are calls: what they reach is asked
/// apart, in [`shares`].
///
/// What a map changes in a body is what it resolves against the map: a
/// map's event —a route, a flash, "this event"—, a graphic of its sprite
/// bank, a picture it carries, an effect that sounds with another sample
/// there, a `TileSubstitution`. Without a map those do not compile, or
/// compile to something else, so the two differ and the page pastes as
/// always.
///
/// **Except the refresh**: a write to a variable asks for the page refresh
/// only if a page condition of the map looks at it —see [`refresh`]—, and
/// without a map it always asks. So the body with the map is compiled as if
/// the map did not know who looks at what, which is what is left in the
/// cartridge: a call asks for more refreshes than the pasted body did. It
/// costs nothing that shows from a page that runs in the foreground: the
/// refresh is a flag, and it runs once when the interpreter lets go, not
/// once per write —see `events_tick`—. From a parallel one, which runs every
/// frame, it was the thirty frames per second of Lashe City: those do not
/// call.
///
/// And what compiling it here leaves in the registries is what the pasted
/// body would leave: its effects noted in this map's package, so they sound
/// here; its troops asked for. Its texts are taken back: the body's go into
/// the block when it is compiled for the cartridge.
fn same_without_the_map<'a>(
    ctx: &mut Ctx<'a>,
    number: i32,
    shared: &'a BTreeMap<i32, u8>,
    map_events: Option<&MapEvents>,
) -> Step<bool> {
    let Some(common) = ctx.game.common_events.get(&number) else {
        return Ok(false);
    };
    let commands = common.commands.clone();
    let mark = ctx.messages.as_ref().map(|m| m.mark());
    // Both compilations are only the question: what the body loses is noted
    // where it is compiled for the cartridge, or where it is pasted.
    let lost = ctx.losses.mark();
    let mut here = map_events.cloned();
    if let Some(m) = here.as_mut() {
        m.watched = None;
        m.in_common = true;
    }
    let (commons, shared_before) = (ctx.commons, ctx.shared);
    ctx.commons = Some(shared);
    ctx.shared = None;
    // A common event's body answers no to the decision key, called or not.
    let key = std::mem::replace(&mut ctx.decision_key, DecisionKey::No);
    let with_map = compile_page(ctx, &commands, here, 0, 0);
    // And as the cartridge's is compiled: no map's events, graphics or
    // pictures, and no package, which is where an effect's sample per map
    // comes from. Not even the big pictures the cartridge's body may carry
    // —`commons::Setting::pictures`—: a body that shows one then differs,
    // and the page pastes it, which shows the same picture.
    let (graphics, pictures) = (ctx.graphics.take(), ctx.pictures.take());
    let package = ctx.songs.as_mut().and_then(|s| s.current.take());
    let without = compile_page(ctx, &commands, None, 0, 0);
    if let Some(songs) = ctx.songs.as_mut() {
        songs.current = package;
    }
    ctx.graphics = graphics;
    ctx.pictures = pictures;
    ctx.commons = commons;
    ctx.shared = shared_before;
    ctx.decision_key = key;
    if let (Some(m), Some(mark)) = (ctx.messages.as_deref_mut(), mark) {
        m.rewind(mark);
    }
    ctx.losses.rewind(lost);
    let (with_map, without) = (
        with_map.map_err(Stop::Fatal)?,
        without.map_err(Stop::Fatal)?,
    );
    Ok(with_map.is_some() && with_map == without)
}

/// `ControlSwitches` that toggles: no opcode of its own, one branch per
/// switch with what the interpreter already does —like the inn, it is built
/// here because the destinations are absolute within the page and the one
/// that carries `length` is the page's loop—. For each switch, with the
/// offsets relative to its piece:
///
/// ```text
///  0  OP_IF       on, and if not, to 14
///  7  OP_SWITCH   turn it off
/// 11  OP_GOTO     to 18
/// 14  OP_SWITCH   turn it on
/// 18  the next one
/// ```
///
/// It is 18 bytes per switch against the 4 of an opcode that flipped the
/// bit, and the game toggles a single one, 286, twelve times in Eisen's
/// story (89 ev4 and 93 ev4 p2): it does not justify code in the ROM.
fn compile_toggle(indices: &Indices, cmd: &Command, length: usize) -> Step<Vec<u8>> {
    let p = |i: usize| cmd.parameters[i] as i64;
    if p(0) != SWITCH_SINGLE && p(0) != SWITCH_RANGE {
        return cannot();
    }
    let (first, last) = (p(1), p(2));
    if last < first || last - first >= MAX_RANGE {
        return cannot();
    }
    if !indices.holds_switch(first) || !indices.holds_switch(last) {
        return cannot();
    }
    let mut out = Vec::new();
    for number in first..=last {
        let here = length + out.len();
        let (turn_on, end) = (here + 14, here + 18);
        let n = word(number)?;
        out.push(OP_IF);
        out.push(COND_SWITCH as u8);
        out.extend(n);
        out.push(0);
        out.extend(usize_word(turn_on)?);
        out.extend([OP_SWITCH, n[0], n[1], 0]);
        out.push(OP_GOTO);
        out.extend(usize_word(end)?);
        out.extend([OP_SWITCH, n[0], n[1], 1]);
    }
    Ok(out)
}

/// `ShowInn`, expanded into commands the ROM already knows how to do. The
/// game has 18 pages with one and none uses the branches —measured on
/// 2026-09-20—, so the command is compiled alone.
///
/// The inn is the greeting with its choice, a branch on gold, the charge and
/// [`inn_staging`], which are things the interpreter already did plus the
/// three phases of `OP_INN`. It is built here and not in `compile_command`
/// because the destinations of the choice and of the branch are offsets
/// **absolute within the page**, and that is known by the page's loop, which
/// is the one that carries `length`.
///
/// What comes out, with the offsets relative to the start of the block:
///
/// ```text
///  0  OP_INN 3     the choice that follows is the inn's: the gold window
///                  opens with its boxes, and "Yes" is greyed
///  2  OP_IF        gold >= price, and if not, to 11
///  9  OP_INN 4     "Yes" is not greyed: the price is paid for
/// 11  OP_ASK       the greeting, two lines, and under it "Yes" and "No";
///                  cancel is "No"
/// 25  OP_IF        gold >= price, and if not, to the end
/// 32  OP_GOLD      it is charged
/// 37  the staging, with the heal
///     the end, which is where "No" and "cannot afford it" land
/// ```
///
/// The greeting is `CommandShowInn`'s (easyrpg
/// `game_interpreter_map.cpp:449-560`): `"{greeting_1} {price}{gold}
/// {greeting_2}"` on the first line —hence the two spaces, because the
/// game's `greeting_2` starts with one— and `greeting_3` on the second. The
/// terms are from the LDB: see `Game::inn_terms`.
///
/// **The gold window and the greyed "Yes"** are `SetShowGoldWindow(true)`
/// and `PushChoice(accept, can_afford)`, with `can_afford` decided when the
/// command runs, before the greeting: the two phases of `OP_INN` before it,
/// and the runtime's gold_window.s. A greyed "Yes" refuses A and the choice
/// stays open; cancel is "No", which is never greyed. The gold branch after
/// the choice stays: a parallel page that spends the gold while the choice
/// is open makes it "No", where RM2k would charge what there is.
///
/// Until 2026-11-17 the greeting was its own box and the choice another,
/// so the greeting waited for a key and the gold window closed between
/// them; since then they are one, `OP_ASK`.
///
/// Its three debts were paid on 2026-10-19: the staging —until then the
/// inn healed on the spot—, the gold window and the greyed "Yes".
///
/// **A free inn is just the staging**: with the price at zero
/// `CommandShowInn` shows nothing and goes straight to
/// `ContinuationShowInnStart(indent, 0, 0)`, which stays, charges zero and
/// rests. They are 6 of ABL's 18 pages, those of maps 39, 59, 77 and 111
/// —the rooms where the script lets you rest—, and in The Book of Three
/// the night passing in its scenes.
fn compile_inn(ctx: &mut Ctx, cmd: &Command, length: usize) -> Step<Vec<u8>> {
    if cmd.parameters.len() < 2 {
        return cannot();
    }
    let (kind, price) = (cmd.p(0).unwrap(), cmd.p(1).unwrap());
    if price == 0 {
        return inn_staging(ctx, cmd);
    }
    let Some(messages) = ctx.messages.as_deref_mut() else {
        return cannot();
    };
    if !(kind == 0 || kind == 1) {
        return cannot();
    }
    if price > 0xFFFF {
        // The cap is the gold branch's operand, which goes in a word; the
        // game's most expensive is 100.
        return cannot();
    }
    let t = &ctx.game.inn_terms[kind as usize];
    let greeting = format!("{} {}{} {}", t[0], price, ctx.game.gold_term, t[1]);
    let at = messages.add(&[greeting, t[2].clone()])?;
    let frames = choice_boxes(
        &[(0, t[3].clone()), (1, t[4].clone())],
        ctx.indices,
        messages,
    )?;
    ctx.lose_dropped(cmd);
    let staging = inn_staging(ctx, cmd)?;
    let end = length + 37 + staging.len();
    let mut out = vec![OP_INN, INN_GOLD_WINDOW, OP_IF, COND_GOLD as u8];
    out.extend(word(price)?);
    out.push(0);
    out.extend(usize_word(length + 11)?);
    // The greeting and its choice in one box, two lines and two options, as
    // RPG_RT's `PushChoice` after `PushLine`: see [`questions`].
    out.extend([OP_INN, INN_AFFORDED, OP_ASK]);
    out.extend(usize_word(at)?);
    // Cancel is the second option: there the default `choice_cancel_type` is
    // 5 and `inn_stay` is `choice_result == 0`, that is cancelling is not
    // staying.
    out.extend([2, 2, 2]);
    out.extend(usize_word(frames[0])?);
    out.extend(usize_word(length + 25)?);
    out.extend(usize_word(frames[1])?);
    out.extend(usize_word(end)?);
    out.extend([OP_IF, COND_GOLD as u8]);
    out.extend(word(price)?);
    out.push(0);
    out.extend(usize_word(end)?);
    out.extend([
        OP_GOLD,
        1,
        (price & 0xFF) as u8,
        ((price >> 8) & 0xFF) as u8,
        0,
    ]);
    out.extend(staging);
    Ok(out)
}

/// `OP_INN`'s phases: see inn.s in the runtime.
const INN_NOTE: u8 = 0;
const INN_WAIT: u8 = 1;
const INN_PUT_BACK: u8 = 2;
/// How long the song takes to fade out when the inn starts:
/// `Game_System::BgmFade(800)` in `Scene_Map::OnAsyncSuspend`'s `eCallInn`.
const INN_BGM_FADE_MS: i64 = 800;

/// The night at the inn once it has been decided to stay, which is
/// `Scene_Map::CallInn` (easyrpg `scene_map.cpp`, `eCallInn`, `StartInn`,
/// `UpdateInn` and `FinishInn`):
///
/// ```text
///  0  OP_INN 0        the song playing is noted, apart from MemorizeBGM's
///  2  OP_FADE_BGM     it fades out over 800 ms
///  5  OP_ERASE_SCREEN the screen to black, with the fade whatever the
///                     System's transitions say: `TransitionFadeOut`
///  7  OP_BGM          the System's inn music, at its level
/// 13  OP_INN 1        the world frozen until it has played once, or ten
///                     seconds, and then it stops
/// 15  OP_HEAL         the whole party
/// 19  OP_INN 2        the song noted, from the top
/// 21  OP_SHOW_SCREEN  and the screen back, with the fade
/// ```
///
/// With the inn music at `(OFF)` the two in the middle are left out:
/// `StartInn` goes straight to `FinishInn`, and the song comes back as soon
/// as the screen is black. It is ABL's.
fn inn_staging(ctx: &mut Ctx, cmd: &Command) -> Step<Vec<u8>> {
    let mut out = vec![OP_INN, INN_NOTE, OP_FADE_BGM];
    out.extend(word(bgm_fade_step(INN_BGM_FADE_MS))?);
    out.extend([OP_ERASE_SCREEN, TRANSITION_FADE]);
    let music = &ctx.game.inn_music;
    if !AUDIO_OFF.contains(&music.name.as_str()) {
        match ctx.songs.as_deref_mut() {
            Some(songs) => {
                let index = songs.index(&music.name);
                // With its own fade-in: `StartInn` plays it with
                // `Game_System::BgmPlay`, which honours it.
                out.extend(op_bgm(
                    index,
                    Level::new(
                        music.fadein as i64,
                        music.volume as i64,
                        music.tempo as i64,
                        music.balance as i64,
                    ),
                ));
                out.extend([OP_INN, INN_WAIT]);
            }
            None => {
                let name = music.name.clone();
                ctx.lose(
                    cmd,
                    "bgm-not-played",
                    format!("the inn's {name:?} does not play: no song registry here"),
                );
            }
        }
    }
    out.extend([OP_HEAL, 0, 0, 0]);
    out.extend([OP_INN, INN_PUT_BACK, OP_SHOW_SCREEN, TRANSITION_FADE]);
    Ok(out)
}

/// The options of the `ShowChoice` at `commands[i]`, as (index, text).
///
/// It is `Game_Interpreter::GetChoices`: it walks forward from the next
/// command, gathers the `ShowChoiceOption`s on its same indentation and
/// stops at the `ShowChoiceEnd`. The `10` that closes each option's body is
/// `END`, and there is no need to look at it: the jump to the end of the
/// choice is emitted in the next option, which is where it is known that
/// the previous one ended.
fn choice_options(commands: &[Command], i: usize) -> Vec<(i64, String)> {
    if i + 1 >= commands.len() {
        return vec![];
    }
    let level = commands[i + 1].indent;
    let mut out = Vec::new();
    for cmd in &commands[i + 1..] {
        if cmd.indent != level {
            continue;
        }
        if cmd.code == SHOW_CHOICE_END {
            break;
        }
        if cmd.code == SHOW_CHOICE_OPTION
            && !cmd.parameters.is_empty()
            && cmd.p(0).unwrap() < CHOICE_MAX
        {
            out.push((cmd.p(0).unwrap(), cmd.string.clone()));
        }
    }
    out
}

/// The box of a choice's options, once per option: the table of
/// `OP_CHOICE` carries one per option.
///
/// They are the same box. Until 2026-10-04 each one carried a ">" on its
/// option's line and moving the cursor was showing another; since then the
/// cursor is the System's bar, which the console composes under the
/// option `pick_sel` points at —see `prime_line` in the runtime—, and it
/// also puts the options' text further in. `Messages` deduplicates by
/// content, so the box is stored once. The table keeps its shape so the
/// opcode does not change.
fn choice_boxes(
    options: &[(i64, String)],
    indices: &Indices,
    messages: &mut Messages,
) -> Step<Vec<usize>> {
    // The options go through the same escapes as a `ShowMessage`'s lines: a
    // `\N[n]` and a `\V[n]` come off here. The ROM writes the variable's
    // digits when the box opens, in a choice's lines like in any other.
    let lines: Vec<String> = options.iter().map(|(_, t)| t.clone()).collect();
    let lines = with_variables(&with_names(&lines, indices), indices)?;
    let at = messages.add(&lines)?;
    Ok(vec![at; options.len()])
}

/// Where a `ShowMessage` is followed by an `InputNumber` that goes in its
/// window, as (the message's position, the `InputNumber`'s).
///
/// It is `CommandShowMessage`: after gathering the `ShowMessage_2`s it looks
/// at the next command, and an `InputNumber` there goes into the same
/// message if the box leaves it a line —`pm.NumLines() < 4`—. Otherwise
/// the `InputNumber` is one on its own, a window with no text and the
/// digits on its first line: `CommandInputNumber`, and
/// [`compile_number`] with no message.
/// Where the big picture is taken down after a fade to nothing, as (the
/// command after whose code the `ErasePicture` goes, the `MovePicture`):
/// each move that fades a big picture to transparency 100 and leaves no
/// other big one seen by the page; and that no later move of the page
/// brings back before a `ShowPicture` of its number.
///
/// In RM2k a picture at 100 % is not seen, and what is under it is: Desert
/// Nightmare's intro, map 6, shows a black picture and its title over it,
/// fades both out and talks over the gas station. The console's big
/// picture is drawn over black with the map hidden —see
/// [`compile_big_picture`]—, so faded out it stayed black, and the whole
/// scene was talked over a black screen. Taken down, the map comes back
/// —with the two black frames of `big_back_far`, at the end of a fade to
/// black—.
///
/// A move that waits for its fade is taken down right after it. **One that
/// does not wait** goes on fading while the page runs, and in RM2k the map
/// comes up through it: Desert Nightmare's motel at night, map 32, fades
/// its black picture out in two seconds and plays the whole scene of the
/// old man over the corridor —until 2026-11-22 it played on black here,
/// the task `desert-nightmare-the-scene-after-the-bar-is-black`—. That one
/// is taken down where the page has waited the fade's time, or earlier,
/// before the first command that is not one of [`passes_a_fade`]'s: a
/// message, a branch, a call, anything that may wait or jump. Taking it
/// down sooner costs little, since over the console's black a fading
/// picture only darkens; later would leave the map hidden. But not before
/// a picture's command, a teleport or an `EraseScreen` that comes before
/// the fade's time: see [`fade_waited`].
///
/// Which numbers are seen is followed down the page as written, without
/// its branches: what another page showed is not known.
///
/// **Every big number the page put up and did not erase goes down with
/// it**, the highest first: the console keeps the big picture under the
/// one shown —see `big_show` in the runtime—, so the intro's title, 2,
/// faded out over the black one, 1, stayed up, at 100 and black, once 1
/// was faded and taken down (2026-11-29). Until then the console's layer
/// was one, and the erase took down whichever was up.
fn big_fade_outs(
    commands: &[Command],
    pictures: Option<&Pictures>,
) -> BTreeMap<usize, (usize, Vec<i32>)> {
    let mut out = BTreeMap::new();
    let Some(pictures) = pictures else {
        return out;
    };
    // Not the ones that darken what is under them, which hide no map: at 100
    // they are not seen, as in RM2k.
    let big = |n: i32| pictures.numbered_big(n).any(|b| !b.dims);
    let mut seen: BTreeSet<i32> = BTreeSet::new();
    let mut up: BTreeSet<i32> = BTreeSet::new();
    for (i, c) in commands.iter().enumerate() {
        let p = &c.parameters;
        let Some(&n) = p.first() else { continue };
        match c.code {
            SHOW_PICTURE if p.len() > 6 && big(n) => {
                up.insert(n);
                if p[6] < 100 {
                    seen.insert(n);
                } else {
                    seen.remove(&n);
                }
            }
            MOVE_PICTURE if p.len() > 15 && big(n) => {
                if p[6] < 100 {
                    seen.insert(n);
                    continue;
                }
                seen.remove(&n);
                let back = commands[i + 1..]
                    .iter()
                    .take_while(|l| !(l.code == SHOW_PICTURE && l.parameters.first() == Some(&n)))
                    .any(|l| {
                        l.code == MOVE_PICTURE
                            && l.parameters.first() == Some(&n)
                            && l.parameters.get(6).is_some_and(|&t| t < 100)
                    });
                let after = if p[15] != 0 {
                    Some(i)
                } else {
                    fade_waited(commands, i, p[14])
                };
                if let Some(after) = after.filter(|_| seen.is_empty() && !back) {
                    up.insert(n);
                    out.insert(after, (i, up.iter().rev().copied().collect()));
                    up.clear();
                }
            }
            ERASE_PICTURE => {
                seen.remove(&n);
                up.remove(&n);
            }
            _ => {}
        }
    }
    out
}

/// The last command, from the non-waiting fade at `i` on, that the page
/// runs with the fade still going and no reason to stop at: it adds up the
/// `Wait`s down the page —and the `TintScreen`s that wait—, at the move's
/// indent, until they last the fade's `tenths`, and stops before anything
/// that is not [`passes_a_fade`]. See [`big_fade_outs`].
///
/// None, and the picture stays up as before, when what stops it before
/// the fade's time is a picture's command, a teleport or an
/// `EraseScreen`: another big picture takes the layer with the screen off,
/// so a take-down in between would flash the map for nothing —Sunset Over
/// Imdahl's intro, map 1, lays its title cards one over the fading
/// other—; a page that erases the picture itself is left to do it, as
/// Zounds' notes do; and a map change or an erased screen hide it anyway.
fn fade_waited(commands: &[Command], i: usize, tenths: i32) -> Option<usize> {
    let mut left = tenths;
    let mut last = i;
    for (j, c) in commands.iter().enumerate().skip(i + 1) {
        if left <= 0 {
            break;
        }
        if c.indent != commands[i].indent || !passes_a_fade(c) {
            let held = matches!(
                c.code,
                SHOW_PICTURE | MOVE_PICTURE | ERASE_PICTURE | TELEPORT | ERASE_SCREEN
            );
            return (!held).then_some(last);
        }
        last = j;
        if c.code == WAIT {
            left -= c.p(0).unwrap_or(0) as i32;
        } else if c.code == TINT_SCREEN && c.p(5).is_some_and(|w| w != 0) {
            left -= c.p(4).unwrap_or(0) as i32;
        }
    }
    Some(last)
}

/// The commands a fade that does not wait is not taken down in front of:
/// they take no time, or the time a `Wait` or a `TintScreen` that waits
/// says, and neither jump nor show anything over the picture —the music
/// and the weather are not drawn over it—. Each
/// compiles on its own, to a code that runs straight on, and the big
/// picture's `OP_PICTURE_ERASE` goes after it. A switch's toggle is left
/// out: it is compiled with its own jump.
fn passes_a_fade(c: &Command) -> bool {
    match c.code {
        WAIT | MOVE_EVENT | PLAY_SOUND | TINT_SCREEN | PLAY_BGM | FADE_OUT_BGM
        | WEATHER_EFFECTS => true,
        CONTROL_SWITCHES => c.p(3) != Some(SWITCH_TOGGLE),
        _ => false,
    }
}

/// What the scan writes down of a picture's command: see
/// [`Pictures::gathering`].
///
/// Its picture only if it is shown `here`; how it moves, always: that is
/// what says how a big one goes.
fn gather_picture(p: &mut Pictures, cmd: &Command, here: bool) {
    if let Some(key) = picture_key(cmd).filter(|_| here) {
        p.gather(key);
    }
    if cmd.code == MOVE_PICTURE && picture_shows(&cmd.parameters, 0) {
        p.gather_zoom(cmd.parameters[0], cmd.parameters[5]);
        if cmd.parameters[1] == 0 {
            p.gather_slide(cmd.parameters[0], cmd.parameters[2]);
            p.gather_rise(cmd.parameters[0], cmd.parameters[3]);
        }
    }
    // A tone other than the neutral, shown or moved to: the red, green, blue
    // and saturation, `p[8..12]`.
    let tone = cmd.parameters.get(8..12).unwrap_or(&[]);
    if cmd.code != ERASE_PICTURE && tone.iter().any(|&v| v != 100) {
        p.gather_tinted(cmd.parameters[0]);
    }
    // And a transparency the console draws half, `p[6]`.
    if cmd.code != ERASE_PICTURE
        && cmd
            .parameters
            .get(6)
            .is_some_and(|&t| t >= HALF_TRANSPARENT)
    {
        p.gather_translucent(cmd.parameters[0]);
    }
}

fn number_inputs(commands: &[Command]) -> Vec<(usize, usize)> {
    let groups = group_boxes(commands);
    groups
        .windows(2)
        .filter(|w| {
            let (i, extra) = &w[0];
            commands[*i].code == SHOW_MESSAGE
                && commands[w[1].0].code == INPUT_NUMBER
                && 1 + extra.len() < 4
        })
        .map(|w| (w[0].0, w[1].0))
        .collect()
}

/// Where a `ShowMessage` is followed by a `ShowChoice` whose options go in
/// its window, as (the message's position, the `ShowChoice`'s).
///
/// It is `CommandShowMessage` again, the case before the number's: a
/// `ShowChoice` right after the message's lines goes into the same box if
/// its options fit in the lines the message leaves —`s_choices.size() <=
/// 4 - pm.NumLines()`—, with no option in the editor: RPG_RT types the
/// options under the question and the player chooses at once, with no A
/// in between. One that does not fit is a box of its own, as it was here
/// for every choice until 2026-11-17.
///
/// The lines counted are the console's —the box as the project's table
/// rebuilt it—, which are RPG_RT's unless a translation made it longer:
/// then the choice may stay a box of its own where RPG_RT joins it. And a
/// face that narrows the box past the window is looked at when compiling,
/// in the frame that goes last: see `OP_ASK` in the page's loop.
fn questions(
    commands: &[Command],
    options_of: &HashMap<usize, Vec<(i64, String)>>,
) -> HashMap<usize, usize> {
    group_boxes(commands)
        .windows(2)
        .filter(|w| {
            let (i, extra) = &w[0];
            let j = w[1].0;
            commands[*i].code == SHOW_MESSAGE
                && commands[j].code == SHOW_CHOICE
                && options_of.get(&j).is_some_and(|o| {
                    !o.is_empty() && o.len() + 1 + extra.len() <= CHOICE_MAX as usize
                })
        })
        .map(|w| (w[0].0, w[1].0))
        .collect()
}

/// `ShowMessage` and the `InputNumber` that goes in its window, in one
/// opcode; or, with no `cmd`, an `InputNumber` on its own, whose window is
/// a box with no lines: RPG_RT's `CommandInputNumber` pushes a message with
/// only the number, and `Window_Message` puts the digits at `contents_y`,
/// the first line —Desert Nightmare's four locks, after a message that
/// closed or a face that changed—.
///
/// OP_NUMBER: the variable's slot (word), how many digits (byte), the slot
/// of its high word if it is wide or the same slot (word), and the
/// message's box (word). The box is the message's as it is, and the ROM
/// writes the digits' line below its lines, from RAM: what changes when the
/// player presses up or down is that line, and nothing of it is in the text
/// block. See `op_number` in runtime/number_input.s.
///
/// It is **one** opcode and not `OP_MESSAGE` and then another one because
/// in RM2k the message does not wait for A when a number follows it: the
/// digits appear when its text finishes, and A is what enters the number.
fn compile_number(
    ctx: &mut Ctx,
    cmd: Option<&Command>,
    extra: &[String],
    input: &Command,
) -> Step<Vec<u8>> {
    let (Some(digits), Some(variable)) = (input.p(0), input.p(1)) else {
        return cannot();
    };
    if !(1..=NUMBER_DIGITS_MAX).contains(&digits) {
        return cannot();
    }
    let slot = ctx.indices.variable_slot(variable)?;
    let high = match i32::try_from(variable)
        .ok()
        .and_then(|v| ctx.indices.wide.get(&v))
    {
        Some(&h) => u16::try_from(h).map_err(|_| Stop::Cannot)?,
        None => slot,
    };
    let Some(messages) = ctx.messages.as_deref_mut() else {
        return cannot();
    };
    let at = match cmd {
        Some(cmd) => {
            let mut lines = vec![cmd.string.clone()];
            lines.extend_from_slice(extra);
            // The same escapes as the `ShowMessage` it stands for, and typed
            // as one: `op_number` opens the box with `op_message`'s code, so
            // its waits, colours and speeds are done where they are. Until
            // 2026-12-23 they were dropped here, and Ib's password door,
            // `X x X + X = ?` with each X in the colour of the number it
            // stands for, asked for a number with nothing to work it out by.
            let lines = with_variables(&with_names(&lines, ctx.indices), ctx.indices)?;
            let at = messages.add_waiting(&lines)?;
            ctx.lose_dropped(cmd);
            at
        }
        None => messages.add(&[])?,
    };
    let mut out = vec![OP_NUMBER];
    out.extend(slot.to_le_bytes());
    out.push(digits as u8);
    out.extend(high.to_le_bytes());
    out.extend(usize_word(at)?);
    Ok(out)
}

// --- branches ----------------------------------------------------------------------

/// Whether a branch comparing a sixteen-bit variable with the constant `v`
/// means on the ROM what it means in RM2k.
///
/// **Equal and not equal take up to 65534**, as the sixteen bits of the
/// variable: the ROM compares the words, and there the sign does not
/// matter. It is Drust Camp's door (A Blurred Line's map 68, event 10),
/// which asks for 35421 after an `InputNumber`, and `OP_NUMBER` writes what
/// was entered that way —saturated at 65535, which is why that one is left
/// out: it would also be every number above it—. Any other comparison with
/// a constant like that would be signed, and it does not hold. A variable
/// that has to go further is a wide one: see `wide` in the indices.
pub fn sixteen_bits_hold(comparison: i64, v: i64) -> bool {
    let as_word = matches!(comparison, CMP_EQUAL | CMP_NOT_EQUAL) && (0x8000..=0xFFFE).contains(&v);
    (-0x8000..=0x7FFF).contains(&v) || as_word
}

/// A `ConditionalBranch` of the kinds this knows, with the destination
/// blank: switch, variable, gold, item, and the actor's seven questions. The polarity is RM2k's as is.
/// The long whys of these conditions are in `git show 1487129f^:tools/port/events.py`.
fn branch_bytes(ctx: &mut Ctx, cmd: &Command, map_events: Option<&MapEvents>) -> Step<Vec<u8>> {
    let p = |i: usize| cmd.p(i);
    if cmd.parameters.len() < 3 {
        return cannot();
    }
    let kind = p(0).unwrap();
    let number = p(1).unwrap();
    if kind == COND_FACING {
        // Which way a character faces, `CommandConditionalBranch` case 6:
        // the character is the hero, "this event" or an event of the map,
        // addressed as in a route. The direction is RM2k's facing —0 up, 1
        // right, 2 down, 3 left— and so is the ROM's. No polarity: the
        // branch below is the `else`.
        let direction = p(2).unwrap();
        if !(0..=3).contains(&direction) {
            return cannot();
        }
        // An event that is not there looks nowhere: the `else`.
        if let Some(whom) = not_there(ctx, number, map_events) {
            ctx.lose(
                cmd,
                "facing-of-nobody",
                format!(
                    "{whom} {}, and whether it faces a way is no",
                    absence(number, map_events)
                ),
            );
            return Ok(vec![OP_GOTO, 0, 0]);
        }
        let mut out = vec![
            OP_IF_FACING,
            target_of(number, map_events)?,
            direction as u8,
        ];
        out.extend([0, 0]);
        return Ok(out);
    }
    if kind == COND_BATTLE_TARGET || kind == COND_BATTLE_COMMAND {
        // RPG Maker 2003's: in a 2000 game the answer is always no, a jump
        // to the `else` or the `end`.
        if !ctx.game.is_2003 {
            return Ok(vec![OP_GOTO, 0, 0]);
        }
        // The enemy's place, or the actor in the low byte and the command's
        // id in the high one. No polarity: the branch below is the `else`.
        // A command's id starts at 1: the console's 0 is "none yet", as
        // easyrpg's -1 is.
        let operand = if kind == COND_BATTLE_TARGET {
            if !(0..BATTLE_ENEMIES_MAX).contains(&number) {
                return cannot();
            }
            number
        } else {
            let command = p(2).unwrap();
            if !(1..=0xFF).contains(&number) || !(1..=0xFF).contains(&command) {
                return cannot();
            }
            number | command << 8
        };
        let mut out = vec![OP_IF, kind as u8];
        out.extend(word(operand)?);
        out.extend([0, 0, 0]);
        return Ok(out);
    }
    if kind == COND_SWITCH {
        if !ctx.indices.holds_switch(number) {
            return cannot();
        }
    } else if kind == COND_GOLD || kind == COND_TIMER {
        // The timer is the gold's question with another value: the seconds
        // left —`GetTimerSeconds`— against the operand, `>=` with polarity 0
        // and `<=` with anything else. `CommandConditionalBranch` case 2.
        if !(0..=0xFFFF).contains(&number) {
            return cannot();
        }
    } else if kind == COND_ITEM {
        // The inventory **already exists** —`OP_ITEM` and `FAR_ITEMS`,
        // since 2026-09-10—: the item branch is `GetItemCount(id) > 0`,
        // exactly the same question as the page condition by item, which the
        // ROM already answers by reading `FAR_ITEMS`. Equipment does not
        // count, as in `conditions_ok`: `GetEquippedItemCount` asks for
        // equipment, which there is none.
        if !(0..ctx.game.items_n).contains(&number) {
            return cannot();
        }
    } else if kind == COND_ACTOR {
        if !(0..=0xFFFF).contains(&number) {
            return cannot();
        }
        let question = p(2).unwrap();
        if question == COND_ACTOR_IN_PARTY {
            // No polarity: the branch below is the `else`.
            let mut out = vec![OP_IF, COND_ACTOR as u8];
            out.extend(word(number)?);
            out.extend([0, 0, 0]);
            return Ok(out);
        }
        // The actor questions that do not fit in `OP_IF`, since
        // 2026-09-13: "does it have this item equipped?" and "does it know
        // this skill?", and since 2026-10-15 "has it at least this many
        // HP?". They do not fit because they carry **two** operands —the
        // actor and the item, the skill or the HP— and `OP_IF` has a single
        // one; the actor fits in a byte because the LDB has 60 and
        // `ACTORS_N` counts them, and the data does not, because the items go
        // up to 450.
        //
        // It carries no polarity: RM2k gives none to these three —the branch
        // below is the `else`— same as to "is in the party". The destination
        // goes last, as in all of them, because it is what `with_dest`
        // patches when closing the branch.
        //
        // OP_IF_ACTOR: sub (byte), actor (byte), data (word), destination
        // (word)
        //
        // The skill: `actor->IsSkillLearned(p[3])`. Since 2026-09-21 it is
        // state: the bit of the (actor, skill) pair in `FAR_SKILL`, which
        // starts with what `learned_skills` of `rm2k-rules` says from the
        // LDB and which `ChangeSkills` turns on and off. The operand that
        // travels is the pair's slot and not the skill; see `skills` in
        // [`crate::indices`].
        //
        // The equipment: easyrpg's five `Get*Id()`s compared against `p[3]`:
        // weapon, shield, armor, helmet and accessory. This **is** real state
        // —`FAR_EQUIPMENT`, which the equipment screen writes and which
        // travels in the save— and it starts from the LDB's
        // `initial_equipment`. Asking about item 0 says yes as soon as there
        // is an empty slot, which is what RM2k does; no page of the game
        // does it.
        //
        // The HP, since 2026-10-15: `actor->GetHp() >= p[3]`, which is
        // `FAR_HP` against the data —in a troop page too, which runs between
        // `ba_sync_out` and `ba_sync_in`—. It is The Book of Three's
        // `Reraise KO'd chars`, a parallel common event that gives 1 HP to
        // whoever ended a battle fallen. RM2k's HP go up to 999, so the word
        // holds them all.
        //
        // The condition, since 2026-11-01: `actor->HasState(p[3])`, which is
        // the actor's places —see `party_states.s` in the runtime—, and the
        // dead one is zero HP. Vampires Dawn asks for its Curse nine times,
        // Zounds for the dead one and its poison in its food's common event.
        //
        // The level, since 2026-12-13: `actor->GetLevel() >= p[3]`, the
        // fourth byte of the actor's `FAR_EXP` slot. An actor with no slot
        // —one no party has— keeps its starting level forever, so that one
        // travels too, in the operand's high byte, and the threshold in the
        // low one: RM2k's levels go up to 99. Vampires Dawn's morning scene
        // in Valnar's room asks whether he is at 30; without this the whole
        // page did not compile and the scene never started.
        if question == COND_ACTOR_NAME {
            return name_branch(ctx, number, &cmd.string);
        }
        if question == COND_ACTOR_LEVEL {
            if cmd.parameters.len() < 4 {
                return cannot();
            }
            if !(0..=0xFF).contains(&number) {
                return cannot();
            }
            let Some(&start) = ctx.game.actor_levels.get(&(number as i32)) else {
                return cannot();
            };
            let threshold = p(3).unwrap();
            if !(0..=0xFF).contains(&threshold) {
                return cannot();
            }
            let mut out = vec![OP_IF_ACTOR, question as u8, number as u8];
            out.extend([threshold as u8, start as u8]);
            out.extend([0, 0]);
            return Ok(out);
        }
        if question == COND_ACTOR_SKILL
            || question == COND_ACTOR_EQUIPMENT
            || question == COND_ACTOR_HP
            || question == COND_ACTOR_STATE
        {
            if cmd.parameters.len() < 4 {
                return cannot();
            }
            if !(0..=0xFF).contains(&number) {
                return cannot();
            }
            if !ctx.game.actors.contains_key(&(number as i32)) {
                return cannot();
            }
            let mut operand = p(3).unwrap();
            if question == COND_ACTOR_SKILL {
                // The skill travels as its pair's slot: the bit the ROM
                // looks at.
                operand = ctx.indices.skill_slot(number, operand)?;
            }
            if !(0..=0xFFFF).contains(&operand)
                || (question == COND_ACTOR_STATE && !(1..=0xFF).contains(&operand))
            {
                return cannot();
            }
            let mut out = vec![OP_IF_ACTOR, question as u8, number as u8];
            out.extend(word(operand)?);
            out.extend([0, 0]);
            return Ok(out);
        }
        return cannot();
    } else if kind == COND_VARIABLE {
        if cmd.parameters.len() < 5 {
            return cannot();
        }
        let slot = ctx.indices.variable_slot(number)?;
        let comparison = p(4).unwrap();
        if let Some(&high) = i32::try_from(number)
            .ok()
            .and_then(|n| ctx.indices.wide.get(&n))
        {
            // A wide variable: every branch on it is the wide one, whatever
            // the constant, because its value is in two slots. Only a
            // constant gets here —see `wide` in the indices—.
            let v = p(3).unwrap();
            if p(2).unwrap() != 0
                || !(0..=CMP_NOT_EQUAL).contains(&comparison)
                || !(-0x80_0000..=0x7F_FFFF).contains(&v)
            {
                return cannot();
            }
            let high = u16::try_from(high).map_err(|_| Stop::Cannot)?;
            let [slot_lo, slot_hi] = slot.to_le_bytes();
            let [high_lo, high_hi] = high.to_le_bytes();
            return Ok(vec![
                OP_IF_WIDE,
                slot_lo,
                slot_hi,
                high_lo,
                high_hi,
                comparison as u8,
                (v & 0xFF) as u8,
                ((v >> 8) & 0xFF) as u8,
                ((v >> 16) & 0xFF) as u8,
                0,
                0,
            ]);
        }
        let (operand_kind, value) = match p(2).unwrap() {
            0 => {
                let v = p(3).unwrap();
                if !sixteen_bits_hold(comparison, v) {
                    return cannot();
                }
                (VAR_CONSTANT, v)
            }
            1 => (
                VAR_VARIABLE,
                ctx.indices.variable_slot(p(3).unwrap())? as i64,
            ),
            _ => return cannot(),
        };
        if !(0..=CMP_NOT_EQUAL).contains(&comparison) {
            return cannot();
        }
        let [slot_lo, slot_hi] = slot.to_le_bytes();
        return Ok(vec![
            OP_IF_VAR,
            slot_lo,
            slot_hi,
            operand_kind as u8,
            comparison as u8,
            (value & 0xFF) as u8,
            ((value >> 8) & 0xFF) as u8,
            0,
            0,
        ]);
    } else {
        return cannot();
    }
    let mut out = vec![OP_IF, byte(kind)?];
    out.extend(word(number)?);
    out.extend([if p(2).unwrap() != 0 { 1 } else { 0 }, 0, 0]);
    Ok(out)
}

/// A `ConditionalBranch` on an actor's name, case 5 sub 1:
/// `actor->GetName() == com.string`, letter by letter and case included
/// —Ib's word panel on its map 139 asks for "Fish", "fish" and "FISH" one
/// after the other—. No polarity: the branch below is the `else`.
///
/// The ROM keeps no name, only which of the names known when building each
/// renamed actor carries —see [`Indices::renames`]—, so the names are
/// compared here and the ROM compares numbers: the data's two bytes are the
/// two that can be `name`, zero for the database's and a rename from one. It
/// is two because a `ChangeHeroName` can give an actor the database's name
/// back, and the same one twice when there is only one.
///
/// When no number can be that name, or the actor is never renamed, the
/// answer is known here. "No" is a jump to the `else`, as in
/// [`branch_bytes`]' `facing-of-nobody`; "yes" is the level's question with
/// a threshold of zero, which always holds: every opcode with a destination
/// jumps on "no", and there is none that never jumps.
///
/// **What the player types** is compared the same way: the name screen
/// leaves the actor with the number of the known name that is what was
/// typed, and every name a branch asks of an actor the player names is a
/// known one —see [`crate::indices::add_names`]—. One nobody wrote has a
/// number no branch asks for.
fn name_branch(ctx: &Ctx, actor: i64, name: &str) -> Step<Vec<u8>> {
    let id = i32::try_from(actor).map_err(|_| Stop::Cannot)?;
    let Some(own) = ctx.game.actor_names.get(&id) else {
        return cannot();
    };
    let renames = &ctx.indices.renames;
    let mut can_be = Vec::new();
    if own == name {
        can_be.push(0);
    }
    if let Some(k) = renames.iter().position(|(a, n)| *a == id && n == name) {
        can_be.push(byte(k as i64 + 1)?);
    }
    let (Some(&first), Some(&last)) = (can_be.first(), can_be.last()) else {
        return Ok(vec![OP_GOTO, 0, 0]);
    };
    let Some(place) = ctx.indices.renamed_actors().iter().position(|&a| a == id) else {
        return Ok(vec![
            OP_IF_ACTOR,
            COND_ACTOR_LEVEL as u8,
            byte(actor)?,
            0,
            0,
            0,
            0,
        ]);
    };
    Ok(vec![
        OP_IF_ACTOR,
        COND_ACTOR_NAME as u8,
        byte(place as i64)?,
        first,
        last,
        0,
        0,
    ])
}

/// A `ControlVars` that puts one coordinate of a character's cell in one
/// variable.
fn sets_a_cell(c: &Command) -> bool {
    let p = &c.parameters;
    c.code == CONTROL_VARS
        && p.len() >= 7
        && p[0] == 0
        && p[3] as i64 == VAR_SET
        && p[4] as i64 == VAR_CHARACTER
}

/// Where each "is it on the cell?" pattern starts: two `ControlVars` that
/// put the x and the y of the same character in two variables, and two
/// nested `ConditionalBranch`es —the second is the first thing inside the
/// first— that compare one variable with another for equality.
/// `OP_CELL_TEST` does the four in one turn of the interpreter.
///
/// It is the pattern of the parallel pages that check whether two
/// characters touch: the forty of each lap of the race, the lights of map 11
/// and some two hundred more in the game. Fused, it runs in a single turn of
/// the interpreter instead of four, and it is what keeps the race at 60
/// frames: see `cell_test` in runtime/interpreter_cells.s.
///
/// Only the shape is looked at here; whether the operands compile is said
/// by `cell_test_piece`, which is the one that emits.
fn fadable_cells(commands: &[Command]) -> Vec<usize> {
    let set_cell = sets_a_cell;
    let equal_to_variable = |c: &Command| {
        let p = &c.parameters;
        c.code == COND_BRANCH
            && p.len() >= 5
            && p[0] as i64 == COND_VARIABLE
            && p[2] == 1
            && p[4] as i64 == CMP_EQUAL
    };
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 < commands.len() {
        let (a, b, c, d) = (
            &commands[i],
            &commands[i + 1],
            &commands[i + 2],
            &commands[i + 3],
        );
        if set_cell(a)
            && set_cell(b)
            && a.parameters[5] == b.parameters[5]
            && equal_to_variable(c)
            && equal_to_variable(d)
            && a.indent == b.indent
            && b.indent == c.indent
            && d.indent == c.indent + 1
        {
            starts.push(i);
            i += 4;
        } else {
            i += 1;
        }
    }
    starts
}

/// Where two more `ControlVars` that copy one character's cell go right in
/// front of an "is it on the cell?" pattern, at its indent: the lights of the
/// Lazer Teeth's HQ —map 11— and some forty more parallel pages in A Blurred
/// Line write the page's own cell first, then the stone's, and compare. The
/// fused `OP_CELL_TEST` only takes the last four; these two would be loose
/// `OP_VAR`s in front, and a parallel page that does not **start** with
/// `OP_CELL_TEST` misses the shortcut of `parallel_cell` and pays the whole
/// interpreter every frame: on map 11 that was ~65 of the frame's 262 lines.
/// See [`cell_own_piece`].
fn cell_own_writes(commands: &[Command]) -> Vec<usize> {
    let starts = fadable_cells(commands);
    let taken: BTreeSet<usize> = starts.iter().flat_map(|&s| s..s + 4).collect();
    starts
        .iter()
        .filter(|&&s| s >= 2)
        .map(|&s| s - 2)
        .filter(|&i| {
            let (a, b, c) = (&commands[i], &commands[i + 1], &commands[i + 2]);
            !taken.contains(&i)
                && !taken.contains(&(i + 1))
                && sets_a_cell(a)
                && sets_a_cell(b)
                && a.parameters[5] == b.parameters[5]
                && a.indent == c.indent
                && b.indent == c.indent
        })
        .collect()
}

/// The two writes of [`cell_own_writes`] as an `OP_CELL_TEST` of their own
/// whose two comparisons hold by construction —each compares the first
/// variable written with itself—, so it writes and goes on to the next
/// instruction, which is the pattern's fused one; or None if they cannot be
/// fused. It is not a new opcode on purpose: `parallel_cell` runs a chain of
/// `OP_CELL_TEST` back to back, and the interpreter does the same thing it
/// would with the two `OP_VAR`. The destinations, which are never taken,
/// point at that next instruction. `at` is where the piece goes in the page.
fn cell_own_piece(writes: &[Vec<u8>; 2], at: usize) -> Step<Option<Vec<u8>>> {
    let (Some(&lo), Some(&hi)) = (writes[0].get(1), writes[0].get(2)) else {
        return Ok(None);
    };
    // The first variable written, against itself: what `cell_test_piece`
    // reads of a loose `OP_IF_VAR` —its slot, compared with a variable, for
    // equality, with the same slot on the right—.
    let itself = vec![
        OP_IF_VAR,
        lo,
        hi,
        VAR_VARIABLE as u8,
        CMP_EQUAL as u8,
        lo,
        hi,
    ];
    let Some(mut piece) = cell_test_piece(writes, &[itself.clone(), itself])? else {
        return Ok(None);
    };
    let next = usize_word(at + piece.len())?;
    for dest in [CELL_DEST_A, CELL_DEST_B] {
        piece[dest..dest + 2].copy_from_slice(&next);
    }
    Ok(Some(piece))
}

/// `OP_CELL_TEST` with both destinations blank, built from what the four
/// loose opcodes would be —so the checks and the refresh are the same—, or
/// None if they cannot be fused.
fn cell_test_piece(writes: &[Vec<u8>; 2], branches: &[Vec<u8>; 2]) -> Step<Option<Vec<u8>>> {
    // The loose opcodes, read back by OP_VAR's and OP_IF_VAR's layouts in
    // the declaration: `[op, slot (word), operation, kind, a (word), b
    // (word)]` and `[op, slot (word), kind, comparison, value (word), …]`.
    let at = |v: &Vec<u8>, i: usize| i64::from(u16::from_le_bytes([v[i], v[i + 1]]));
    for v in writes {
        if v.len() < 9
            || v[0] != OP_VAR
            || v[4] as i64 != VAR_CHARACTER
            || v[6] != 0
            || v[8] != 0
            || !(v[7] as i64 == CHARACTER_X || v[7] as i64 == CHARACTER_Y)
            || (v[3] as i64 & !VAR_REFRESH) != VAR_SET
        {
            return Ok(None);
        }
    }
    let (v1, v2) = (&writes[0], &writes[1]);
    if v1[5] != v2[5] {
        return Ok(None);
    }
    for r in branches {
        if r.len() < 7
            || r[0] != OP_IF_VAR
            || r[3] as i64 != VAR_VARIABLE
            || r[4] as i64 != CMP_EQUAL
        {
            return Ok(None);
        }
    }
    let (r1, r2) = (&branches[0], &branches[1]);
    let write = |v: &Vec<u8>| {
        (at(v, 1) * 2)
            | if v[7] as i64 == CHARACTER_Y {
                CELL_Y
            } else {
                0
            }
            | if v[3] as i64 & VAR_REFRESH != 0 {
                CELL_REFRESH
            } else {
                0
            }
    };
    let words = [
        write(v1),
        write(v2),
        at(r1, 1) * 2,
        at(r1, 5) * 2,
        0,
        at(r2, 1) * 2,
        at(r2, 5) * 2,
        0,
    ];
    let mut piece = vec![OP_CELL_TEST, v1[5]];
    for w in words {
        piece.extend(word(w)?);
    }
    debug_assert_eq!(piece.len(), size_of(OP_CELL_TEST));
    Ok(Some(piece))
}

// --- the battle ------------------------------------------------------------------

/// The troop number of an `EnemyEncounter`, or it does not compile.
///
/// The indices come from easyrpg-player's
/// `Game_Interpreter_Map::CommandEnemyEncounter`, **not from memory**: `[0]`
/// says whether the troop comes from a variable, `[1]` is the troop, `[2]`
/// where the backdrop comes from, `[3]` what happens on escape, `[4]` what
/// happens on defeat and `[5]` whether the party strikes first. This only
/// does the case the game's 51 battles use —troop by constant— and stops on
/// the others, as always: better to emit nothing than to emit something the
/// ROM does differently.
///
/// What this does, and why the rest cuts the page:
///
/// * **the troop by constant**: reading it from a variable would require
///   resolving in the ROM which troop it is, and none of the game's 51
///   battles uses it;
/// * **escape forbidden or with a handler**, but not `escape_mode` 1, which
///   in RM2k cuts the whole page on escaping —`abort_on_escape`— and would
///   be a path with nothing exercising it;
/// * **defeat**, with a handler or without: `defeat_mode` 0 is RM2k's Game
///   Over screen, and since 2026-09-13 it is emitted as `BATTLE_LOSE` in
///   the defeat's destination. The ROM notes it before fighting and, if it
///   loses, shows the Game Over screen and from there goes back to boot
///   —that is to the title screen, with the saved game waiting in SRAM—:
///   see runtime/game_over.s and what it still does not do in
///   `divergences/what-the-game-over-screen-does-not-model.md` in the book.
///   What is not done is what was done before 2026-09-13, which was not
///   compiling the page: it cost 15, among them the Rat Tracks boss.
///
/// The backdrop is not looked at here: `encounter_backdrop` gets it.
pub fn encounter_troop(cmd: &Command) -> Step<i64> {
    if cmd.parameters.len() < 6 {
        return cannot();
    }
    if cmd.p(0) != Some(0) {
        return cannot();
    }
    let troop = cmd.p(1).unwrap();
    if !(0 < troop && troop <= 0xFFFF) {
        return cannot();
    }
    Ok(troop)
}

/// The backdrop of an `EnemyEncounter`: the name it carries, the local one,
/// or none.
///
/// Parameter `[2]` of `CommandEnemyEncounter` says where the backdrop comes
/// from: 1 is "the one this command says", which is what 49 of the game's 51
/// battles do, with the name in the string —empty is no backdrop—; 0 is the
/// local one, `Game_Map::SetupBattle`, which is what the other two do (on
/// 105 and on 141), and the ROM resolves it when the battle starts: it is
/// not known when compiling, because it depends on where the hero is. 2 is
/// RM2k3's.
pub fn encounter_backdrop(cmd: &Command) -> Option<Backdrop> {
    match cmd.p(2) {
        Some(BATTLE_BACKDROP_OF_COMMAND) if !cmd.string.is_empty() => {
            Some(Backdrop::Named(cmd.string.clone()))
        }
        Some(BATTLE_BACKDROP_OF_PLACE) => Some(Backdrop::Place),
        _ => None,
    }
}

/// Notes what the battle plays —two songs and the system effects— in the
/// battle's package, and returns their indices: `$FF` or `$FFFF` the off
/// one.
///
/// It is called every time a page compiles an `EnemyEncounter`. What is
/// noted falls into the battle's package and not into that of the map that
/// has the battle, so the registry's current package has to be saved and
/// restored around it.
pub fn battle_audio(ctx: &mut Ctx) -> Option<crate::answer::BattleAudio> {
    let game = ctx.game;
    let songs = ctx.songs.as_deref_mut()?;
    let previous = songs.current;
    songs.current = Some(Package::Battle);
    let [battle_music, battle_end_music] =
        [&game.battle_music, &game.battle_end_music].map(|song| {
            if AUDIO_OFF.contains(&song.as_str()) {
                0xFF
            } else {
                songs.index(song)
            }
        });
    let [dodge_se, enemy_attack_se, enemy_damaged_se, actor_damaged_se, enemy_death_se, escape_se, item_se] =
        BATTLE_AUDIO_SE.map(|name| {
            let effect = game.system_se[name].clone();
            if AUDIO_OFF.contains(&effect.0.as_str()) {
                0xFFFF
            } else {
                songs.sound(effect, true)
            }
        });
    songs.current = previous;
    // And the songs' levels, the six bytes each that the ROM starts a game
    // with: see `bgm_level_reset` in runtime/bgm_level.s.
    let [battle_music_level, battle_end_music_level] = game.battle_levels.map(|l| l.bytes());
    Some(crate::answer::BattleAudio {
        battle_music,
        battle_end_music,
        battle_music_level,
        battle_end_music_level,
        dodge_se,
        enemy_attack_se,
        enemy_damaged_se,
        actor_damaged_se,
        enemy_death_se,
        escape_se,
        item_se,
    })
}

/// The actor operand of `OP_HEAL` and `OP_EQUIPMENT`, from RM2k's
/// `[type, id]`.
///
/// It is easyrpg's `GetActors` (`game_interpreter.cpp:1539`): 0 the party,
/// 1 a fixed actor, 2 the actor a variable says. The operand is the actor,
/// with 0 for "the whole party": the LDB has no actor 0, so it is not
/// mistaken for anyone.
///
/// Form 2 is not used by any `FullHeal` nor by any `ChangeHP` that adds
/// —measured on 2026-09-19 over the 328 maps and the common events—, nor by
/// any `ChangeEquipment` —on 2026-09-21—, so it does not compile instead of
/// being resolved in the ROM with nothing exercising it.
/// OP_ACTOR's `what`: the SP and not the HP, getting a fallen one up with 1,
/// the amount as a variable's slot, a loss that can kill, and subtracting.
/// The ROM reads them with the same numbers: `ACT_*` in
/// runtime/level.s.
// `OP_PARAMETERS`' `what`: which parameter in the low three bits, with
// `CommandChangeParameters`' numbers —0 maximum HP, 1 maximum SP, 2 attack,
// 3 defense, 4 spirit, 5 agility—, the amount as a variable's slot, and
// subtracting. The runtime's `param_change` reads them by these numbers.
const PARAM_MAX_HP: i64 = 0;
const PARAM_AGILITY: i64 = 5;
const PARAM_VARIABLE: u8 = 0x20;
const PARAM_SUBTRACTS: u8 = 0x80;
const ACT_SP: u8 = 0x01;
const ACT_REVIVE: u8 = 0x02;
const ACT_EQUIP: u8 = 0x04;
/// With `ACT_STATE`, OP_ACTOR's amount is a condition, given —or taken
/// away, with `ACT_TAKE`—: `ChangeCondition`. Not `ACT_SUBTRACT`, which
/// negates the amount before anyone reads it.
const ACT_STATE: u8 = 0x08;
const ACT_TAKE: u8 = 0x10;
/// With `ACT_EQUIP`, OP_ACTOR's amount is the item with its slot on top.
const EQUIP_SLOT_SHIFT: i64 = 13;
/// The item types that equip, which are their slot plus one: the weapon, the
/// shield, and armor to accessory, which have none of the weapon's business.
const EQUIP_WEAPON: i64 = 1;
const EQUIP_SHIELD: i64 = 2;
const EQUIP_ARMOR: i64 = 3;
const EQUIP_ACCESSORY: i64 = 5;
/// The shield's slot, the second, for OP_EQUIPMENT.
const EQUIP_SHIELD_SLOT: u8 = 1;
const ACT_VARIABLE: u8 = 0x20;
const ACT_LETHAL: u8 = 0x40;
const ACT_SUBTRACT: u8 = 0x80;

/// OP_GOLD's sign byte: subtracting, and the amount as a variable's slot.
/// `GOLD_*` in runtime/interpreter_gold_and_items.s.
const GOLD_SUBTRACTS: u8 = 0x01;
const GOLD_BY_VARIABLE: u8 = 0x02;

/// OP_EXP's `what`: levels and not experience, note the level-up message
/// for the OP_LEVEL_PAGE that follows, the amount as a variable's slot, and
/// subtracting. `EXP_*` in runtime/level.s.
const EXP_BY_LEVELS: u8 = 0x01;
const EXP_WITH_MESSAGE: u8 = 0x02;
const EXP_BY_VARIABLE: u8 = 0x20;
const EXP_SUBTRACTS: u8 = 0x80;

/// OP_ENEMY's `what`: the SP and not the HP, the amount as a variable's slot,
/// subtracting that variable, and that a loss of HP can kill. `ENEMY_*` in
/// runtime/battle_troop.s.
const ENEMY_SP: u8 = 0x01;
const ENEMY_BY_VARIABLE: u8 = 0x20;
const ENEMY_SUBTRACTS: u8 = 0x40;
const ENEMY_LETHAL: u8 = 0x80;

/// OP_ITEM_VAR's `how`: subtracting, the item as a variable's slot, and the
/// amount as a variable's slot. `ITEM_*` in runtime/items_by_variable.s.
const ITEM_SUBTRACTS: u8 = 0x01;
const ITEM_BY_VARIABLE: u8 = 0x02;
const AMOUNT_BY_VARIABLE: u8 = 0x04;

/// RM2k's death state, `State::kDeathID`.
const DEATH_STATE: i64 = 1;

/// OP_ACTOR for `ChangeHP` and `ChangeSP`, which share their first five
/// parameters: [type, id, subtracts, amount by variable, amount]. `what`
/// brings what the caller already knows —the SP, lethal—.
fn actor_change(ctx: &Ctx, p: &[i32], mut what: u8) -> Step<Vec<u8>> {
    let q = |i: usize| -> i64 { p[i] as i64 };
    if q(2) != 0 {
        what |= ACT_SUBTRACT;
    }
    let amount = if q(3) != 0 {
        what |= ACT_VARIABLE;
        ctx.indices.variable_slot(q(4))? as i64
    } else if (0..=0x7FFF).contains(&q(4)) {
        q(4)
    } else {
        return cannot();
    };
    let mut out = vec![OP_ACTOR, target_actor(p)?, what];
    out.extend(word(amount)?);
    Ok(out)
}

fn target_actor(p: &[i32]) -> Step<u8> {
    if p[0] == 0 {
        return Ok(0);
    }
    if p[0] == 1 && 0 < p[1] && p[1] <= 0xFF {
        return Ok(p[1] as u8);
    }
    cannot()
}

// --- sound ---------------------------------------------------------------------------

/// The index of an effect asked for on the map being compiled —a
/// `PlaySound`'s or, with `from_route`, that of move command 35— with the
/// project's decisions applied: another sample on some map, left out of a
/// map's package, or in the battle's.
///
/// The ones that on some map sound with another sample —map 1's whole
/// thunder— carry another name for the same WAV, so the other maps keep
/// theirs. And the route ones of the `route_left_out` maps do not go into
/// the package: see there.
pub fn sound_index(ctx: &mut Ctx, code: Option<i32>, sound: Sound, from_route: bool) -> usize {
    let (mut name, volume, tempo, balance) = sound;
    let asked = name.clone();
    let songs = ctx.songs.as_deref_mut().unwrap();
    let current = songs.current;
    let map_index = ctx.map_index;
    let is_it = |map: i64| matches!(current, Some(Package::Map(c)) if map_index(map) == Some(c));
    let mut in_package = true;
    if current.is_some() {
        for (base, map, alias) in &ctx.sound.per_map {
            if name == *base && is_it(*map) {
                name = alias.clone();
                break;
            }
        }
        if from_route {
            in_package =
                !ctx.sound.route_left_out.iter().any(|(m, which)| {
                    is_it(*m) && which.as_ref().is_none_or(|w| w.contains(&name))
                });
        }
    }
    if current == Some(Package::Battle) {
        // A troop page's: see `troop_in_package`.
        in_package = ctx.sound.troop_in_package.contains(&name);
    }
    let k = songs.sound((name.clone(), volume, tempo, balance), in_package);
    if name != asked {
        ctx.losses.lose(
            code,
            "sound-replaced",
            format!("{asked:?} plays as {name:?} on this map, by the project's choice"),
        );
    }
    if !in_package {
        ctx.losses.lose(
            code,
            "sound-not-played",
            format!("{name:?} is left out of the audio package by the project's choice, and does not sound"),
        );
    }
    k
}

// --- pictures --------------------------------------------------------------------------

/// `OP_PICTURE`'s `mode`: the position is two variable slots.
pub const PICTURE_BY_VARIABLE: u8 = 0x01;
/// And the picture goes with the map.
pub const PICTURE_MAP_FIXED: u8 = 0x02;
/// And, with `PICTURE_MAP_FIXED`, it goes with the map only because RM2k
/// shows it where its map is —see `Pictures::screen_on_map`—: its
/// `ShowPicture` says the screen, so a `MovePicture` takes it to its place,
/// and not by the rule of one that goes with the map: see
/// [`compile_picture`].
pub const PICTURE_SCREEN: u8 = 0x04;
/// `OP_PICTURE_MOVE`'s `mode`, from this bit up: how many frames its ramp
/// lets go by between two steps, 0 to 7, and then `frames` are the steps. See
/// [`PICTURE_FRAMES_MAX`].
pub const PICTURE_PACE: u8 = 0x08;

/// Whether the parameters of a `ShowPicture` or a `MovePicture` fall within
/// what the console's pictures know how to do: no rotation nor waves, the
/// saturation neutral, a zoom up to [`PICTURE_ZOOM_MAX`], and a tone the
/// tint's tables cover.
///
/// The indices come from easyrpg-player's `CommandShowPicture` and
/// `CommandMovePicture`, **not from memory**: the color and the saturation
/// go in 8..11 and the effect mode in 12, which is not what one would
/// guess. The position is by variable with `p[1]` at 1 —`ValueOrVariable`—
/// and goes with the map with `p[4]`.
fn picture_fits(p: &[i32]) -> bool {
    picture_shows(p, 1) && p[11] == 100 && p[12] == 0
}

/// RM2k's effect modes, `p[12]`, and the strongest a wave goes in the
/// editor.
const EFFECT_NONE: i32 = 0;
const EFFECT_WAVE: i32 = 2;
const WAVE_MAX: i32 = 10;

/// The highest zoom a picture is shown at: `ZOOM_MAX` in rm2k-snes-images'
/// `show_picture`, which draws it —over 100 enlarged, as RM2k enlarges
/// it—. Since 2026-12-11; until then the console only shrank pictures, and
/// one shown over 100 % was not shown.
pub const PICTURE_ZOOM_MAX: i32 = 2000;

/// What the console shows at all, in one plane or the other: [`picture_fits`]
/// and, for the big ones in the background layer, any saturation —the
/// tint's tables already do it— and the wave effect, which is a scroll per
/// line. Rotating stays out. `zoom_min` is 1 but for a big picture's
/// `MovePicture`, which can shrink it to nothing: see
/// [`compile_big_picture`].
fn picture_shows(p: &[i32], zoom_min: i32) -> bool {
    p.len() >= 14
        && (0..=1).contains(&p[1]) // position by constant or by variable
        && (zoom_min..=PICTURE_ZOOM_MAX).contains(&p[5]) // the zoom
        && (0..=100).contains(&p[6]) // the transparency
        && (0..=200).contains(&p[11]) // the saturation
        && (p[12] == EFFECT_NONE || (p[12] == EFFECT_WAVE && (0..=WAVE_MAX).contains(&p[13])))
        && p[8..11].iter().all(|&v| (0..=200).contains(&v))
}

/// What a `ShowPicture` shows, if the console can show it: see
/// [`PictureKey`]. It takes the saturation and the wave the background
/// layer does, so a big picture is gathered with them; a small one that
/// asks for them is gathered and then not done, which no picture of the
/// game is —the only ones with either are the big `GTest4` and
/// `ShipFlash`—.
pub fn picture_key(cmd: &Command) -> Option<PictureKey> {
    let p = &cmd.parameters;
    if cmd.code != SHOW_PICTURE || !picture_shows(p, 1) {
        return None;
    }
    let (by_variable, map_fixed) = (p[1] == 1, p[4] != 0);
    Some(PictureKey {
        number: p[0],
        name: cmd.string.clone(),
        zoom: p[5],
        transparent_color: p[7] != 0,
        map_fixed,
        by_variable,
        at: (!by_variable && !map_fixed).then_some((p[2], p[3])),
    })
}

/// The three `Picture` commands, or None if the map does not carry this
/// picture.
///
/// `ShowPicture` (11110), `MovePicture` (11120) and `ErasePicture` (11130):
/// an image on top of everything, moved and erased. Since 2026-09-12 one
/// was done, the "One year previously" picture; **since 2026-10-01, the
/// ones each map carries in its sprite bank** —see [`Pictures`]—, as many as
/// the console has slots for. What the caller did not put in is still
/// accepted without being done, and that is what the pictures too big for
/// the sprites are until they have a plane of their own.
///
/// ```text
/// OP_PICTURE        slot, image, mode, x, y, r, g, b, transparency: puts
///                   the image up in the slot, centred at (x, y) of RM2k's
///                   screen —or of two variables—, with that tone.
/// OP_PICTURE_MOVE   slot, the tone and transparency it goes to in how
///                   many frames (byte; the steps, with a PICTURE_PACE in
///                   the mode), the mode and where its centre goes, as
///                   OP_PICTURE's. It does not cut the frame: if the
///                   page waits, an OP_DELAY goes after it, as with
///                   `FlashScreen` and the shake.
/// OP_PICTURE_ERASE  slot: takes it down.
/// ```
///
/// **A `MovePicture` moves** since 2026-10-16: its tone, its transparency
/// and its centre, in a straight line, each slot with its ramp. Until then
/// the console kept the place a picture was put in, and a move elsewhere
/// was not done: Zounds' menus, which slide their bars in from off the
/// screen, never showed them. It does not zoom: the zoom has to be the one it
/// was shown with.
///
/// **One that goes with the map moves too**, since 2026-12-18, by a rule of
/// its own: the move's place less its `ShowPicture`'s, added to where it was
/// going, which the console works out —`pic_move_with_map` in the runtime—.
/// Until then its place was dropped, after EasyRPG's `ignore_position`, and
/// the games' own `RPG_RT.exe` do move it: Desert Nightmare's shadow walks
/// past the warehouse's window, on map 21, under the one it ships.
///
/// **The picture's fade is the tone and not the transparency**: the two
/// `MovePicture`s of the "1 year earlier" page leave `top_trans` at 0 and
/// move (r, g, b) between 0 and 100. The image appears **black**, goes up to
/// its color and back to black; on the console that is tinting its fifteen
/// CGRAM entries, the math the screen tint already did.
pub fn compile_picture(
    cmd: &Command,
    pictures: Option<&Pictures>,
    indices: &Indices,
) -> Step<Option<Vec<u8>>> {
    let p = &cmd.parameters;
    let Some(pictures) = pictures else {
        return Ok(None);
    };
    // The map's veil first: what else its number shows goes after it.
    if let Some(veil) = compile_veil(cmd, pictures)? {
        let rest = if cmd.code == SHOW_PICTURE {
            None
        } else {
            compile_picture(
                cmd,
                Some(&Pictures {
                    veil: None,
                    ..pictures.clone()
                }),
                indices,
            )?
        };
        let mut out = veil;
        out.extend(rest.into_iter().flatten());
        return Ok(Some(out));
    }
    // One of a common event drawn as a big picture with pieces over it.
    if cmd.code == SHOW_PICTURE {
        if let Some(out) = compile_piece(cmd, pictures)? {
            return Ok(Some(out));
        }
    }
    if cmd.code == ERASE_PICTURE {
        // The number can name a picture in the sprites and a big one; which
        // is up is not known until it runs, so both are taken down —the one
        // that is not up costs a byte to read—.
        let small = p
            .first()
            .and_then(|&n| pictures.numbered(n).next())
            .map(|(_, s)| s);
        let big = p
            .first()
            .filter(|&&n| (1..=BIG_NUMBER_MAX).contains(&n) && pictures.any_big(n));
        let mut out = Vec::new();
        if let Some(slot) = small {
            out.extend([OP_PICTURE_ERASE, slot]);
        }
        if let Some(&n) = big {
            out.extend([OP_PICTURE_ERASE, big_slot(n)]);
        }
        // And in a common event's body, the other sets' under that number,
        // each only if it is the one up: a body that shows nothing of a set
        // erases what that set showed —Zounds' notebook, whose 39 erases
        // the selector and the notes 41 and 42 show—. Until 2026-12-15 such
        // an erase was compiled to nothing.
        let mut others: Vec<(u8, usize)> = Vec::new();
        for c in &pictures.other_sets {
            if p.first() == Some(&c.key.number) && !others.contains(&(c.slot, c.set)) {
                others.push((c.slot, c.set));
            }
        }
        for (slot, set) in others {
            let set = u8::try_from(set)
                .map_err(|_| Stop::Fatal(Bad::new(format!("common picture set {set}"))))?;
            out.extend([OP_PICTURE_ERASE_SET, slot, set]);
        }
        return Ok((!out.is_empty()).then_some(out));
    }
    // A `MovePicture` of a number the body's set of common pictures shows
    // small moves that one, not a big one: the big ones a body can show are
    // every common event's —`commons::Setting::pictures`—, and another's
    // under the same number would take the move. Zounds' record player, 36,
    // moved the notebook's background, 29's, and never faded its record in.
    // Unless the body itself shows big ones under that number too: then both
    // go, as on a map, below. The Longing Ribbon's gallery shows one of 43
    // paintings under number 10, 42 big and one small, and then fades in
    // whichever it was: until 2026-12-17 only the small one, and the rest
    // stayed transparent, a black screen.
    let own_small = cmd.code == MOVE_PICTURE
        && p.first().is_some_and(|n| {
            pictures.common.iter().any(|c| c.key.number == *n) && !pictures.own_big.contains(n)
        });
    // And one of a number the map also shows small moves that one too:
    // which of them is up is known only when it runs, and each opcode does
    // nothing to a number that is not. Since 2026-12-07 a big picture takes
    // a move to any x —see [`big_moved`]—, and the tester's digit 1, small
    // on the meadow, stopped sliding to its corner: the meadow shows a big
    // picture under number 1 too.
    let small_too = cmd.code == MOVE_PICTURE
        && p.first()
            .is_some_and(|&n| pictures.numbered(n).next().is_some());
    if own_small {
        // The body's own small one moves, below.
    } else if small_too {
        let mut quiet = cmd.clone();
        if let Some(wait) = quiet.parameters.get_mut(15) {
            *wait = 0;
        }
        if let Some(mut out) = compile_big_picture(&quiet, pictures)? {
            let alone = Pictures {
                big: Vec::new(),
                ..pictures.clone()
            };
            match compile_picture(cmd, Some(&alone), indices)? {
                Some(small) => out.extend(small),
                None => out.extend(picture_wait(p)?),
            }
            return Ok(Some(out));
        }
    } else if let Some(out) = compile_big_picture(cmd, pictures)? {
        return Ok(Some(out));
    }
    if !picture_fits(p) {
        return Ok(None);
    }
    let tone = [p[8] as u8, p[9] as u8, p[10] as u8, p[6] as u8];
    if cmd.code == SHOW_PICTURE {
        let Some(key) = picture_key(cmd) else {
            return Ok(None);
        };
        let Some((image, slot)) = pictures.image(&key) else {
            return Ok(None);
        };
        let mut mode = 0;
        let (x, y) = if key.by_variable {
            mode |= PICTURE_BY_VARIABLE;
            // A variable without a slot is a picture this cartridge cannot
            // place: accepted without being done, like one it does not carry.
            match (
                indices.variable_slot(p[2] as i64),
                indices.variable_slot(p[3] as i64),
            ) {
                (Ok(sx), Ok(sy)) => (sx as i64, sy as i64),
                _ => return Ok(None),
            }
        } else {
            (p[2] as i64, p[3] as i64)
        };
        if key.map_fixed {
            mode |= PICTURE_MAP_FIXED;
        } else if pictures.with_map.contains(&image) || pictures.screen_on_map.contains(&image) {
            mode |= PICTURE_MAP_FIXED | PICTURE_SCREEN;
        }
        let (Ok(x), Ok(y)) = (i16::try_from(x), i16::try_from(y)) else {
            return Ok(None);
        };
        let mut out = vec![OP_PICTURE, slot, image, mode];
        out.extend(x.to_le_bytes());
        out.extend(y.to_le_bytes());
        out.extend(tone);
        return Ok(Some(out));
    }
    // MovePicture: the same pictures, at their size, with another tone,
    // transparency and place. The duration comes in **tenths** —`data.
    // time_left = duration * DEFAULT_FPS / 10`—, which is what had to be
    // looked up: the first one's 35 are three and a half seconds, not half a
    // second.
    // Which one it moves is not known until it runs —the number can show
    // another picture by then—, so it is enough that one of them is at the
    // move's zoom: the one this page showed, almost always. The console
    // computes the corner it goes to with the size of the one that is up.
    let Some((_, slot)) = pictures.numbered(p[0]).find(|(key, _)| key.zoom == p[5]) else {
        return Ok(None);
    };
    // Where it goes, always, its `ShowPicture`'s place too: an earlier move
    // may have taken it away, and RM2k takes it back. Until 2026-12-19 a move
    // to that place carried none, and a menu's bar slid in and never out.
    let (mode, x, y) = if p[1] == 1 {
        match (
            indices.variable_slot(p[2] as i64),
            indices.variable_slot(p[3] as i64),
        ) {
            (Ok(sx), Ok(sy)) => (PICTURE_BY_VARIABLE, sx as i64, sy as i64),
            _ => return Ok(None),
        }
    } else {
        (0, p[2] as i64, p[3] as i64)
    };
    let (Ok(x), Ok(y)) = (i16::try_from(x), i16::try_from(y)) else {
        return Ok(None);
    };
    let Some(&tenths) = p.get(14) else {
        return Err(Stop::Fatal(Bad::new("a MovePicture without its duration")));
    };
    let frames = tenths as i64 * FRAMES_PER_TENTH;
    if !(0..=PICTURE_FRAMES_MAX).contains(&frames) {
        return Ok(None);
    }
    let mut out = vec![OP_PICTURE_MOVE, slot];
    out.extend(tone);
    // A tenth is six frames, so a half and a third of them are exact, and
    // the rest arrives at most seven frames early.
    let pace = ((frames - 1) / PICTURE_STEPS_MAX).max(0);
    out.extend([
        (frames / (pace + 1)) as u8,
        mode | (pace as u8 * PICTURE_PACE),
    ]);
    out.extend(x.to_le_bytes());
    out.extend(y.to_le_bytes());
    // `options.wait`: the page waits as long as it lasts, like `FlashScreen`.
    out.extend(picture_wait(p)?);
    Ok(Some(out))
}

/// A `MovePicture`'s wait, `options.wait`: the page waits as long as the
/// move lasts, like `FlashScreen`; nothing if it does not ask to. A zero
/// still ends the frame, RM2k's "0.0 waits 1 frame" —`SetupWait`—, which
/// is what `OP_DELAY 0` does: `loop_waits` takes any of them as a wait,
/// and a loop whose only wait let no frame go by would hang the console.
/// The duration is the one easyrpg clamps to, ten thousand tenths.
fn picture_wait(p: &[i32]) -> Step<Vec<u8>> {
    if p.get(15).is_none_or(|&w| w == 0) {
        return Ok(Vec::new());
    }
    let Some(&tenths) = p.get(14) else {
        return Err(Stop::Fatal(Bad::new("a MovePicture without its duration")));
    };
    let frames = i64::from(tenths.clamp(0, 10000)) * FRAMES_PER_TENTH;
    let mut out = vec![OP_DELAY];
    out.extend(word(frames)?);
    Ok(out)
}

/// A command about the map's veil —see [`crate::registry::Veil`]—, or None
/// if it is not about it.
///
/// ```text
/// OP_VEIL  kind, x, y, frames: VEIL_SHOW puts the veil up with BG2's
///          scroll at (x, y); VEIL_MOVE moves it there in `frames`, in a
///          straight line, and does not wait —an OP_DELAY goes after, as
///          with OP_PICTURE_MOVE—; VEIL_ERASE takes it down. With
///          VEIL_UNSEEN, a show or a move at transparency over 75: up, and
///          not seen at its end.
/// ```
///
/// **The scroll is worked out here**: a veil is placed by constants, and its
/// corner on the console's screen is RM2k's centre scaled as every screen
/// picture is —four fifths across, fourteen fifteenths down, rounded down—
/// less half its size on the console; BG2 is scrolled by minus that corner.
/// Its show's tone and transparency are the conversion's, which drew them in
/// and picked the veil only if every show has the same: see `veil_for_map`
/// in rm2k-snes-convert. A move keeps them: the converter takes no veil
/// whose moves change them. Its transparency is seen —from 25 to 75, the
/// console's half— or not —100—, which is what the converter lets through,
/// so the line is drawn between them, at 75.
fn compile_veil(cmd: &Command, pictures: &Pictures) -> Step<Option<Vec<u8>>> {
    let Some(veil) = &pictures.veil else {
        return Ok(None);
    };
    let p = &cmd.parameters;
    if p.first() != Some(&veil.number) {
        return Ok(None);
    }
    let scroll = |x: i32, y: i32| -> (i16, i16) {
        let cx = (i64::from(x) * 4).div_euclid(5);
        let cy = (i64::from(y) * 14).div_euclid(15);
        (
            (i64::from(veil.half.0) - cx) as i16,
            (i64::from(veil.half.1) - cy) as i16,
        )
    };
    let unseen = |p: &[i32]| match p.get(6) {
        Some(&t) if t > VEIL_SEEN_MAX => VEIL_UNSEEN,
        _ => 0,
    };
    let op = |kind: u8, (x, y): (i16, i16), frames: u16| {
        let mut out = vec![OP_VEIL, kind];
        out.extend(x.to_le_bytes());
        out.extend(y.to_le_bytes());
        out.extend(frames.to_le_bytes());
        out
    };
    match cmd.code {
        SHOW_PICTURE => {
            if !cmd.string.eq_ignore_ascii_case(&veil.name) || p.len() < 5 || p[1] != 0 || p[4] != 0
            {
                return Ok(None);
            }
            Ok(Some(op(VEIL_SHOW | unseen(p), scroll(p[2], p[3]), 0)))
        }
        MOVE_PICTURE => {
            if p.len() < 15 || p[1] != 0 {
                return Ok(None);
            }
            let frames = i64::from(p[14].clamp(0, 10000)) * FRAMES_PER_TENTH;
            let mut out = op(VEIL_MOVE | unseen(p), scroll(p[2], p[3]), frames as u16);
            out.extend(picture_wait(p)?);
            Ok(Some(out))
        }
        ERASE_PICTURE => Ok(Some(op(VEIL_ERASE, (0, 0), 0))),
        _ => Ok(None),
    }
}

/// The most transparent a veil is seen at: the console's half goes from 25
/// to 75, see `VEIL_TRANSPARENCY` in rm2k-snes-convert.
const VEIL_SEEN_MAX: i32 = 75;

/// The largest size `OP_BIG_ZOOM` takes, in percent of the size shown: what
/// its byte holds.
const ZOOM_SIZE_MAX: i32 = 255;

/// The slot `OP_PICTURE_ERASE` names the big pictures with: they have one
/// place, the background layer, and no sprite slot. Bit 7, which no slot
/// reaches, and the picture's number in the seven below: the console keeps
/// the one under the one shown, and an erase of either says which it takes
/// down —see `big_erase` in the runtime—.
pub const PICTURE_BIG: u8 = 0x80;

/// The highest number a big picture can have: what the seven bits of
/// [`PICTURE_BIG`]'s slot hold. RM2k 2000 numbers its pictures 1 to 50.
const BIG_NUMBER_MAX: i32 = 0x7F;

/// `OP_PICTURE_ERASE`'s slot for big picture `number`: see [`PICTURE_BIG`].
/// Only called with a number [`compile_big_picture`] took.
fn big_slot(number: i32) -> u8 {
    PICTURE_BIG | (number & BIG_NUMBER_MAX) as u8
}

/// A `ShowPicture` of a common event whose pictures are one big one with
/// pieces over it —[`PieceSet`]—, or None if it is not one of those: the
/// backdrop goes up as any big picture, with what was drawn into it, whose
/// own `ShowPicture`s do nothing; and the rest are pieces.
///
/// ```text
/// OP_BIG_PIECE  piece (word): puts that entry of the cartridge's pieces
///               over the backdrop it is of, if it is the one up, where its
///               number's go and in place of the one there.
/// ```
///
/// An `ErasePicture` of the backdrop takes all of it down —as it does any
/// big picture—, and one of a piece does nothing: the caller takes only the
/// common events whose pieces go with their backdrop.
///
/// [`PieceSet`]: crate::request::PieceSet
fn compile_piece(cmd: &Command, pictures: &Pictures) -> Step<Option<Vec<u8>>> {
    let (Some(set), Some(key)) = (
        pictures.own_pieces.and_then(|k| pictures.pieces.get(k)),
        picture_key(cmd),
    ) else {
        return Ok(None);
    };
    if key == set.backdrop {
        let alone = Pictures {
            big: vec![BigPicture {
                key,
                image: set.image,
                center: set.backdrop.at.unwrap_or_default(),
                texture: false,
                dims: false,
            }],
            ..Default::default()
        };
        return compile_big_picture(cmd, &alone);
    }
    if set.drawn.contains(&key) {
        return Ok(Some(Vec::new()));
    }
    Ok(set.pieces.iter().find(|(k, _)| *k == key).map(|&(_, n)| {
        let mut out = vec![OP_BIG_PIECE];
        out.extend(n.to_le_bytes());
        out
    }))
}

/// A big picture's `ShowPicture` or `MovePicture`, or None if the command
/// is not about one the map carries as a background layer: see
/// [`BigPicture`].
///
/// ```text
/// OP_BIG_SHOW  number, image (word), r, g, b, transparency, saturation, wave,
///              x (word): puts the image up with that tone, its centre at
///              that x —or under the one up, if that one's number is
///              higher—.
/// OP_BIG_MOVE  number, r, g, b, transparency, frames (word), x (word),
///              y (word), wave, saturation: the tone, the transparency, the
///              centre's x and y and the wave it goes to in how many frames;
///              the saturation at once. Like OP_PICTURE_MOVE, it does not
///              wait: an OP_DELAY goes after.
/// ```
///
/// **The number goes with each**, since 2026-11-29: the console shows one
/// big picture and remembers the one under it —one level, its image and
/// tone—, and shows it again when the top one is erased, as RM2k shows
/// the lower number when the higher goes. Desert Nightmare's notes and
/// maps, 17, left its menu without its burning face, 6, until the menu was
/// opened again. See `big_show` in the runtime.
///
/// **The place is the conversion's**: the picture is drawn into the layer
/// where its `ShowPicture` puts it —or, if the screen's sides cut it there,
/// where a move of its number leaves it whole: `slid_center` in
/// rm2k-snes-convert—. What a show and a `MovePicture` do is **scroll the
/// layer**: up or down —the layer is taller than the screen when the
/// picture is—, which is what the instructions of map 285 do, and
/// sideways since 2026-12-07, which is what Vampires Dawn's portraits do
/// as they appear. `x` and `y` are RM2k's centre, and the console computes
/// the corner from them as RM2k does, with half the size of the picture
/// that is up —which one is, it only knows when it runs—. A layer that
/// cannot go sideways —taller than the screen, cut by its sides, with a
/// texture— stays where it was drawn, and the rest of the move is done.
///
/// **A zoom is done in mode 7, if the cartridge carries the picture with a
/// texture for it** —one that a `MovePicture` of its map zooms: see
/// [`Pictures::zooms`]—, which is what the photos of maps 212 to 216 do:
/// they shrink from 100 to 0 in two seconds on a black screen. Every move
/// of such a picture is an `OP_BIG_ZOOM`, with the size it goes to in
/// percent of the one it was shown at: the size it has when the move runs
/// is not known here.
///
/// ```text
/// OP_BIG_ZOOM  OP_BIG_MOVE's operands, and the size: see OP_BIG_MOVE.
/// ```
///
/// **Without a texture a zoom that shrinks is a fade**: the console does not
/// scale a background without mode 7, so the picture fades to black in that
/// time instead: the transparency it goes to is what is left of its area,
/// `100 - (100 - t) × zoom / shown`. See
/// `divergences/what-large-pictures-do-not-model.md` in the book.
///
/// **The transparency darkens**: under a big picture there is only the
/// screen's backdrop, which is black, so a picture half transparent is a
/// picture at half its colour. That is exact on a black screen, which is
/// where the big pictures of the game are shown.
fn compile_big_picture(cmd: &Command, pictures: &Pictures) -> Step<Option<Vec<u8>>> {
    let p = &cmd.parameters;
    if !picture_shows(p, 0) || !(1..=BIG_NUMBER_MAX).contains(&p[0]) {
        return Ok(None);
    }
    let number = p[0] as u8;
    let wave = |p: &[i32]| if p[12] == EFFECT_WAVE { p[13] as u8 } else { 0 };
    let tone = [p[8] as u8, p[9] as u8, p[10] as u8];
    if cmd.code == SHOW_PICTURE {
        let Some(big) = picture_key(cmd).and_then(|key| pictures.big_of(&key).cloned()) else {
            return Ok(None);
        };
        // Where it is shown sideways: the console scrolls the layer there
        // from where the conversion drew it. One placed by variables or that
        // goes with the map has no x of its own here, and is shown where it
        // was drawn.
        let x = big.key.at.map_or(big.center.0, |(x, _)| x);
        let Ok(x) = i16::try_from(x) else {
            return Ok(None);
        };
        let mut out = vec![OP_BIG_SHOW, number];
        out.extend(big.image.to_le_bytes());
        out.extend(tone);
        out.extend([p[6] as u8, p[11] as u8, wave(p)]);
        out.extend(x.to_le_bytes());
        return Ok(Some(out));
    }
    // MovePicture: one of the number's big pictures that does not grow.
    // Which one is up is not known until it runs, as with the small ones,
    // and a big one shown under the number is what the game's pages move.
    if p[1] != 0 {
        return Ok(None);
    }
    let Some(big) = big_moved(p, pictures) else {
        return Ok(None);
    };
    let Some(&tenths) = p.get(14) else {
        return Err(Stop::Fatal(Bad::new("a MovePicture without its duration")));
    };
    let frames = tenths as i64 * FRAMES_PER_TENTH;
    if frames < 0 {
        return Ok(None);
    }
    let frames = (frames.min(BIG_FRAMES_MAX) as u16).to_le_bytes();
    let (Ok(x), Ok(y)) = (i16::try_from(p[2]), i16::try_from(p[3])) else {
        return Ok(None);
    };
    let mut out = if big.texture {
        let mut out = vec![OP_BIG_ZOOM, number];
        out.extend(tone);
        out.push(p[6] as u8);
        out.extend(frames);
        out.extend(x.to_le_bytes());
        out.extend(y.to_le_bytes());
        out.extend([wave(p), p[11] as u8, big_size(p, big) as u8]);
        out
    } else {
        let transparency = 100 - (100 - p[6]) * p[5] / big.key.zoom;
        let mut out = vec![OP_BIG_MOVE, number];
        out.extend(tone);
        out.push(transparency as u8);
        out.extend(frames);
        out.extend(x.to_le_bytes());
        out.extend(y.to_le_bytes());
        out.extend([wave(p), p[11] as u8]);
        out
    };
    out.extend(picture_wait(p)?);
    Ok(Some(out))
}

/// The size a big picture's `MovePicture` takes `big` to, in percent of the
/// size it was shown at.
fn big_size(p: &[i32], big: &BigPicture) -> i32 {
    p[5] * 100 / big.key.zoom.max(1)
}

/// Which of the big pictures under a `MovePicture`'s number it compiles
/// for: the first that does not grow, or that has a texture and grows no
/// more than the size's byte holds —the matrix of mode 7 does both—.
///
/// **One with a texture has to stay where it is sideways**: mode 7 places
/// it with its own matrix, which BG1's horizontal scroll does not move.
/// The rest can go anywhere: the console scrolls the layer sideways from
/// where the conversion drew it, since 2026-12-07 —see `big_slide_to` in
/// `runtime/big_picture.s`—. Until then a move to another x was left out
/// whole, its fade with it, and Vampires Dawn's portraits, shown at
/// transparency 100 half off the screen to slide in as they appear, never
/// appeared.
fn big_moved<'a>(p: &[i32], pictures: &'a Pictures) -> Option<&'a BigPicture> {
    pictures.numbered_big(p[0]).find(|b| {
        if b.texture {
            b.center.0 == p[2] && (p[5] <= b.key.zoom || big_size(p, b) <= ZOOM_SIZE_MAX)
        } else {
            p[5] <= b.key.zoom
        }
    })
}

/// Whether a `MovePicture` that compiled is a big picture's zoom done as a
/// fade —one without a texture, see [`compile_big_picture`]—, and what it
/// says then. The same choice of picture that function makes.
fn big_zoom_as_fade(cmd: &Command, pictures: Option<&Pictures>) -> Option<String> {
    let p = &cmd.parameters;
    let pictures = pictures?;
    if !picture_shows(p, 0) || p[1] != 0 {
        return None;
    }
    let big = big_moved(p, pictures)?;
    (!big.texture && p[5] != big.key.zoom).then(|| {
        format!(
            "picture {} shrinks from {}% to {}% in RM2k and fades to black here instead",
            p[0], big.key.zoom, p[5]
        )
    })
}

// --- counters ----------------------------------------------------------------------------

/// RM2k's screen and the console's: a picture's position is given on the
/// first and drawn on the second.
const RM_SCREEN: (i64, i64) = (320, 240);
const CONSOLE_SCREEN: (i64, i64) = (256, 224);
/// What the ROM draws a counter's digits with: the timer's glyphs, eight by
/// sixteen, two side by side.
const COUNTER_GLYPH: (i64, i64) = (8, 16);

/// The digit a picture's image name is, if it is one: `"0"` to `"9"`.
fn digit_image(name: &str) -> Option<u8> {
    match name.as_bytes() {
        [d @ b'0'..=b'9'] => Some(d - b'0'),
        _ => None,
    }
}

/// Where a counter's number goes on the console's screen: the top-left
/// corner of its two glyphs.
///
/// It comes from the common event's own `ShowPicture`s of a digit, and the
/// declaration is checked against them: **two pictures**, the tens and the
/// ones, each always at the same place of the screen. The number is centered
/// on the midpoint of their two centers —RM2k's position is the center of
/// the image—, scaled from RM2k's screen to the console's like any picture.
/// It is not the images' own boxes: the glyphs are eight wide and the
/// images sixteen, and each glyph centered in its image would leave a gap
/// between the tens and the ones. The counter is a number, so it is drawn as
/// one.
fn counter_place(game: &Game, common: i32) -> Result<(u8, u8)> {
    let whose = format!("the counter of common event {common}");
    let Some(c) = game.common_events.get(&common) else {
        return Err(Bad::new(format!("{whose}: there is no such common event")));
    };
    let mut places: BTreeMap<i32, (i64, i64)> = BTreeMap::new();
    for cmd in &c.commands {
        let p = &cmd.parameters;
        if cmd.code != SHOW_PICTURE || digit_image(&cmd.string).is_none() {
            continue;
        }
        if p.len() < 4 || p[1] != 0 {
            return Err(Bad::new(format!(
                "{whose}: picture {} is placed by variable",
                p.first().copied().unwrap_or(0)
            )));
        }
        let here = (p[2] as i64, p[3] as i64);
        if *places.entry(p[0]).or_insert(here) != here {
            return Err(Bad::new(format!(
                "{whose}: picture {} is shown in two places",
                p[0]
            )));
        }
    }
    if places.len() != 2 {
        return Err(Bad::new(format!(
            "{whose}: it shows digits on {} pictures, and a counter is two, the tens and the ones",
            places.len()
        )));
    }
    let n = places.len() as i64;
    let cx = places.values().map(|p| p.0).sum::<i64>() / n;
    let cy = places.values().map(|p| p.1).sum::<i64>() / n;
    let x = cx * CONSOLE_SCREEN.0 / RM_SCREEN.0 - COUNTER_GLYPH.0;
    let y = cy * CONSOLE_SCREEN.1 / RM_SCREEN.1 - COUNTER_GLYPH.1 / 2;
    match (u8::try_from(x), u8::try_from(y)) {
        (Ok(x), Ok(y)) => Ok((x, y)),
        _ => Err(Bad::new(format!(
            "{whose}: it falls off the screen, at ({x}, {y})"
        ))),
    }
}

/// The counter a `ShowPicture` belongs to, if it shows a digit on one of
/// the pictures of a declared counter: the common event's number.
fn counter_of_picture(game: &Game, cmd: &Command) -> Option<i32> {
    if cmd.code != SHOW_PICTURE || digit_image(&cmd.string).is_none() {
        return None;
    }
    let number = *cmd.parameters.first()?;
    game.patches.counters.keys().copied().find(|common| {
        game.common_events.get(common).is_some_and(|c| {
            c.commands.iter().any(|d| {
                d.code == SHOW_PICTURE
                    && digit_image(&d.string).is_some()
                    && d.parameters.first() == Some(&number)
            })
        })
    })
}

/// A counter: a common event the project declares as the display of a
/// variable —`counters` in the request—, as `OP_COUNTER`.
///
/// What such a common event does in RM2k is draw the variable's value with
/// two pictures whose images are digits, and to choose which image it
/// branches on every value: ten `ConditionalBranch` for the tens and ten for
/// the ones, the ones usually in a second common event. Pasted in place,
/// like every `CallEvent`, that chain costs its whole size **at each call**,
/// and the game that brought this calls its counter after every jump: 31
/// calls on one map. So the project says what the chain means, and the ROM
/// does it in one opcode: the value clamped to 0..99, the tens erased under
/// ten. What the declaration takes on trust is that the chain means that;
/// what it checks is where it draws, in [`counter_place`].
///
/// It is also what a `ShowPicture` of a digit on one of its pictures
/// compiles to, outside the common event: a page that sets the counter up
/// by hand —the variable just set, and the two pictures shown with the
/// digits of that value— **shows the counter**, the variable's value and not
/// the image's. It is the same only as long as the page shows the digits of
/// the value it just set, and that is also taken on trust.
///
/// The rest of the pictures' life is the ROM's: they go away when the map
/// changes, like every RM2k 2000 picture —`erase_on_map_change`—.
fn compile_counter(ctx: &Ctx, common: i32) -> Step<Vec<u8>> {
    let variable = ctx.game.patches.counters[&common];
    let slot = ctx.indices.variable_slot(variable as i64)?;
    let (x, y) = counter_place(ctx.game, common)?;
    let mut out = vec![OP_COUNTER];
    out.extend(slot.to_le_bytes());
    out.extend([x, y]);
    Ok(out)
}

// --- one command -------------------------------------------------------------------------

/// The size of an opcode that has a fixed one.
pub fn size_of(op: u8) -> usize {
    BYTECODE.fixed_size(op).unwrap()
}

/// How many bytes the instruction at `code[at]` takes, the variable-size
/// ones included.
pub fn instruction_size(code: &[u8], at: usize) -> usize {
    BYTECODE.size_at(code, at).unwrap()
}

/// That walking `code` by the declared sizes lands exactly on its end.
///
/// What it catches is the emitter and the interpreter counting different
/// bytes for one opcode: each piece is written by hand, and the
/// interpreter advances by what `rm2k-snes-bytecode` declares. If they disagree
/// the ROM reads the bytecode shifted, and that is no error: it is a page
/// that does anything. So every page is checked as it comes out, the
/// game's included —until 2026-10-02 it was a test of the game's that
/// walked its 3000-odd pages—, and a mismatch stops the
/// conversion, because it is a bug of this compiler and not of the page.
fn whole_instructions(code: &[u8]) -> Result<()> {
    let mut at = 0;
    while at < code.len() {
        match BYTECODE.size_at(code, at) {
            Some(size) => at += size,
            None => break,
        }
    }
    if at == code.len() {
        Ok(())
    } else {
        Err(Bad::new(format!(
            "the compiler emitted a page that does not walk by the declared \
             sizes —it ends at {at} and is {} bytes long—; it starts {}",
            code.len(),
            code.iter()
                .take(32)
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" ")
        )))
    }
}

/// What a `Teleport`'s tail may hold: the opcodes that read nothing of the
/// page but their own operands and go on to the next instruction —no
/// destination, nothing that keeps a place in the page but its cursor and a
/// move route's own commands—. Those are what the load can carry alone,
/// copied where the whole bytecode would have been decompressed: the
/// runtime's `code_carry_before`. Anything else after a jump —a branch, a
/// choice, a battle with its handlers— leaves the tail at 0 and the whole
/// bytecode carried, as before. A list and not a rule over the operands'
/// names, so that a new opcode is carried whole until someone looks at it.
const TAIL_STRAIGHT: &[u8] = &[
    OP_SWITCH,
    OP_VAR,
    OP_DELAY,
    OP_TINT,
    OP_FLASH,
    OP_FLASH_SCREEN,
    OP_SHAKE,
    OP_ROUTE,
    OP_WAIT_ROUTES,
    OP_PLACE,
    OP_MESSAGE,
    OP_MESSAGE_OPTIONS,
    OP_FACE,
    OP_BGM,
    OP_FADE_BGM,
    OP_SOUND,
    OP_PICTURE,
    OP_PICTURE_MOVE,
    OP_PICTURE_ERASE,
    OP_TRANSITION,
    OP_ERASE_SCREEN,
    OP_SHOW_SCREEN,
    OP_PANORAMA,
    OP_WEATHER,
    OP_HERO_VISIBLE,
    OP_CALL,
];

/// Each `Teleport`'s `tail` in a finished page: how many bytes follow it up
/// to and with the page's `OP_DONE`, when they are only [`TAIL_STRAIGHT`]
/// instructions and no more than [`TAIL_MAX`]; 0 otherwise. Over the whole
/// page, once nothing in it moves any more: Desert Nightmare's doors are
/// `EraseScreen`, `Wait`, `Teleport`, `ShowScreen`, and the load carried the
/// whole bytecode of the map left for that `ShowScreen`.
fn teleport_tails(code: &mut [u8]) {
    let jumps: Vec<usize> = instructions(code)
        .filter(|&at| code[at] == OP_TELEPORT || code[at] == OP_TELEPORT_FACING)
        .collect();
    for at in jumps {
        let after = at + instruction_size(code, at);
        code[after - 1] = straight_tail(code, after);
    }
}

/// The tail that starts at `from`: see [`teleport_tails`].
fn straight_tail(code: &[u8], from: usize) -> u8 {
    let mut at = from;
    while at < code.len() && at - from < TAIL_MAX {
        if code[at] == OP_DONE {
            return (at + 1 - from) as u8;
        }
        if !TAIL_STRAIGHT.contains(&code[at]) {
            return 0;
        }
        at += instruction_size(code, at);
    }
    0
}

/// The offset of each instruction of already compiled code.
pub fn instructions(code: &[u8]) -> impl Iterator<Item = usize> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        (at < code.len()).then(|| {
            let here = at;
            at += instruction_size(code, here);
            here
        })
    })
}

/// The `VAR_REFRESH` bit for a write to variable `number`.
///
/// It is `SetNeedRefreshForVarChange` resolved at compile time: only the
/// variables some page condition of the map looks at ask for a refresh.
/// **Without the map** —a common event, a page after a jump to another map—
/// it is not known which map's pages look, so the question is the game's:
/// a variable some page condition of **any** map looks at asks for it, and
/// one no map looks at does not, which is never less than easyrpg refreshes
/// and only more on a map that does not look. Vampires Dawn's `Regen` writes
/// variable 7, which no page looks at, every frame, and each refresh cost
/// map 28 more than a frame. Without the game's answer either —the tests'
/// [`Indices::default`]— it is always asked for.
fn refresh(number: i64, map_events: Option<&MapEvents>, indices: &Indices) -> i64 {
    let looked = |n: i32| match map_events.and_then(|m| m.watched.as_ref()) {
        Some(w) => w.contains(&n),
        None => indices.watched.as_ref().is_none_or(|w| w.contains(&n)),
    };
    match i32::try_from(number) {
        Ok(n) if !looked(n) => 0,
        _ => VAR_REFRESH,
    }
}

/// [`refresh`] for a write whose variable is not known until it runs: one
/// into `V[V[n]]`. It asks if any variable is looked at.
fn refresh_any(map_events: Option<&MapEvents>, indices: &Indices) -> i64 {
    let none = match map_events.and_then(|m| m.watched.as_ref()) {
        Some(w) => w.is_empty(),
        None => indices.watched.as_ref().is_some_and(|w| w.is_empty()),
    };
    if none {
        0
    } else {
        VAR_REFRESH
    }
}

/// Who a command names, if the map does not have it: the event's name for
/// the log, "this event" or "event n". RM2k's `GetCharacter` gives null for
/// it, and the commands that ask go on without doing anything. The hero and
/// the vehicles are always somebody: a vehicle does not compile, since the
/// ROM has none, but RM2k has it. So is one the console's RAM left out of
/// the map —`Patches::dropped`—: RM2k has it too, and a page that names it
/// is left out, as `trim.rs` in the converter says. Without the map's
/// events nobody is known to be missing.
fn nobody(ctx: &Ctx, who: i64, map_events: Option<&MapEvents>) -> Option<String> {
    let vehicle = (ROUTE_HERO + 1..ROUTE_THIS_EVENT).contains(&who);
    let me = map_events?;
    if vehicle || who == ROUTE_HERO || me.route_target(who).is_some() {
        return None;
    }
    let dropped = ctx.game.patches.dropped.get(&me.map_id);
    if dropped.is_some_and(|d| i32::try_from(who).is_ok_and(|w| d.contains(&w))) {
        return None;
    }
    Some(if who == ROUTE_THIS_EVENT {
        "this event".to_string()
    } else {
        format!("event {who}")
    })
}

/// [`nobody`], but only where the compiler is sure, and where it is not the
/// command does not compile. It is not on a map it does not know —a page
/// that jumped where a variable says—, where an event's id may well be
/// somebody's, though "this event" is nobody there too. And it is not where
/// the page may have jumped or not: past the end of a branch that did, the
/// event may be the one of the map the page is still on. See
/// [`MapEvents::sure`].
fn not_there(ctx: &Ctx, who: i64, map_events: Option<&MapEvents>) -> Option<String> {
    map_events.filter(|m| (!m.jumped || m.sure) && (m.known() || who == ROUTE_THIS_EVENT))?;
    nobody(ctx, who, map_events)
}

/// What the log says of somebody [`nobody`] found missing, for the commands
/// that skip it there too: whether the map does not have it, which is RM2k's
/// own "nothing", or the page may be on another, having jumped or not.
fn absence(who: i64, map_events: Option<&MapEvents>) -> String {
    match map_events {
        Some(m) if m.jumped && !m.known() && who != ROUTE_THIS_EVENT => {
            "is on a map that is not known, after a jump".to_string()
        }
        Some(m) if m.stack && !m.sure => {
            let there = if who == ROUTE_THIS_EVENT {
                "is nobody".to_string()
            } else {
                format!("is not on map {}", m.map_id)
            };
            format!("{there}, and a jump may have taken the page to another")
        }
        _ => "is not on the map, as in RM2k".to_string(),
    }
}

/// The target byte of a route, a flash, a placement: 0 the hero, and an
/// event its index plus one. Without the map there is no way to translate
/// the id, and a vehicle does not compile; an event the map does not have
/// is the caller's to skip first, with [`nobody`].
fn target_of(who: i64, map_events: Option<&MapEvents>) -> Step<u8> {
    if who == ROUTE_HERO {
        return Ok(0);
    }
    let Some(me) = map_events else {
        return cannot();
    };
    match me.route_target(who) {
        Some(t) => byte(t as i64),
        None => cannot(),
    }
}

/// A text box's lines with each `\N[n]` —the name of actor `n`— written as
/// the actor's name in the database, when no `ChangeHeroName` in the game
/// changes it: see [`crate::indices::add_names`]. Both cases of the `N`.
///
/// `\N[0]`, the leader, and an actor some `ChangeHeroName` renames go as the
/// mark [`crate::messages::NAME`] writes, and the ROM writes the name when
/// the box opens, as easyrpg's `PendingMessage::DefaultCommandInserter` does
/// when the `ShowMessage` runs: the leader's, or nothing with an empty party.
/// The line is not wrapped again for the name's length, as RM2k does not:
/// what grows past the window's edge is cut there.
///
/// An actor past 255 and a malformed one are left as they are, so the escape
/// is dropped in `escape_tail`, and noted as a loss.
pub fn with_names(lines: &[String], indices: &Indices) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            let chars: Vec<char> = line.chars().collect();
            let mut text = String::new();
            let mut i = 0;
            while i < chars.len() {
                if chars[i] == '\\' && chars.get(i + 1) == Some(&'\\') {
                    // A literal backslash: the letter after it is not an escape.
                    text.push_str("\\\\");
                    i += 2;
                    continue;
                }
                if chars[i] == '\\'
                    && matches!(chars.get(i + 1), Some('N' | 'n'))
                    && chars.get(i + 2) == Some(&'[')
                {
                    let digits: String = chars[i + 3..]
                        .iter()
                        .take_while(|c| c.is_ascii_digit())
                        .collect();
                    let close = i + 3 + digits.len();
                    let actor = digits.parse::<i32>().ok();
                    if chars.get(close) == Some(&']') {
                        if let Some(name) = actor.and_then(|n| indices.hero_names.get(&n)) {
                            text.push_str(name);
                            i = close + 1;
                            continue;
                        }
                        if let Some(n) = actor
                            .filter(|&n| indices.name_at_run_time(n))
                            .and_then(|n| u8::try_from(n).ok())
                        {
                            text.push(crate::messages::name_mark(n));
                            i = close + 1;
                            continue;
                        }
                    }
                }
                text.push(chars[i]);
                i += 1;
            }
            text
        })
        .collect()
}

/// A text box's lines with each `\V[n]` —the value of variable `n`— as the
/// mark `Messages` writes as the variable's slot: see
/// [`crate::messages::VARIABLE`]. The ROM writes the digits when the box
/// opens, which is what easyrpg's `PendingMessage::DefaultCommandInserter`
/// does when the `ShowMessage` runs: the value in decimal, with a minus sign
/// if it is negative and no padding.
///
/// Only the plain form, `\V[` digits `]` with either case of the `V`, which
/// is the only one the game uses —three boxes, all of the portable
/// console—. The nested one, `\V[\V[n]]`, and one without brackets are left
/// as they are, so the escape is dropped in `escape_tail` and noted as a
/// loss. A variable without a slot does not compile.
pub fn with_variables(lines: &[String], indices: &Indices) -> Step<Vec<String>> {
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let chars: Vec<char> = line.chars().collect();
        let mut text = String::new();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '\\' && chars.get(i + 1) == Some(&'\\') {
                // A literal backslash: the letter after it is not an escape.
                text.push_str("\\\\");
                i += 2;
                continue;
            }
            if chars[i] == '\\'
                && matches!(chars.get(i + 1), Some('V' | 'v'))
                && chars.get(i + 2) == Some(&'[')
            {
                let digits: String = chars[i + 3..]
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                let close = i + 3 + digits.len();
                if !digits.is_empty() && chars.get(close) == Some(&']') {
                    let number: i64 = digits.parse().map_err(|_| Stop::Cannot)?;
                    text.push(crate::messages::variable_mark(
                        indices.variable_slot(number)?,
                    ));
                    i = close + 1;
                    continue;
                }
            }
            text.push(chars[i]);
            i += 1;
        }
        out.push(text);
    }
    Ok(out)
}

/// One command, as its opcodes. The ones built from several —branches,
/// choices, battles, the inn, calls— are the page's.
///
/// One opcode per command, with the operands already resolved: the ROM does
/// not look at the LCF again nor knows its numbers. **The numbers and
/// layouts are in `rm2k-snes-bytecode`**, not here: what each
/// arm says is what there is to know about each one that a declaration
/// cannot say.
/// `ChangeSystemGraphics` (10680): the message window from here on with the
/// System its text names, by its index among the cartridge's —the
/// converter carries one window per System a command names, see
/// [`crate::game::Patches::systems`]—. Its name is a file's, so it is found
/// without regard to case, like the project's `[windows.background]`.
///
/// What follows the change is the message window alone —its frame, its
/// background, its text, its arrow and a choice's bar—; the menus, the
/// battle and the title keep the System the cartridge starts with. Its
/// parameters —the stretch and the font— are the converter's: a window
/// is drawn once, with the first command's stretch, and the console has
/// one font.
///
/// **A frame's is not a change of System but a frame over it**: see
/// [`FRAME_PREFIX`]. Its operand has [`MESSAGE_FRAME`], the position of the
/// window it is at and its window's index in the same list; that bit alone
/// is none. The runtime keeps the two apart, as RM2k does its System and its
/// pictures.
fn change_system(ctx: &Ctx, cmd: &Command) -> Step<Vec<u8>> {
    let index = |wanted: &str| {
        let systems = &ctx.game.patches.systems;
        systems.iter().position(|s| s.to_lowercase() == wanted)
    };
    if cmd.string == FRAME_PREFIX {
        return Ok(vec![OP_CHANGE_SYSTEM, MESSAGE_FRAME]);
    }
    if let Some((window, position)) = frame_of(&cmd.string) {
        return match index(&window.to_lowercase()) {
            Some(k) if k < 1 << MESSAGE_FRAME_WHERE => Ok(vec![
                OP_CHANGE_SYSTEM,
                MESSAGE_FRAME | position << MESSAGE_FRAME_WHERE | k as u8,
            ]),
            // A common event no page of the cartridge calls, whose frame
            // it does not carry: see `frames_up` in the converter.
            None => Ok(vec![OP_CHANGE_SYSTEM, MESSAGE_FRAME]),
            _ => cannot(),
        };
    }
    match index(&cmd.string.to_lowercase()) {
        Some(k) => Ok(vec![OP_CHANGE_SYSTEM, byte(k as i64)?]),
        None => cannot(),
    }
}

/// The bit of `OP_CHANGE_SYSTEM`'s operand that says it is a message's
/// frame and not a System, and where the window's position is in it: the
/// five bits below are its window's. `MSG_FRAME` in the runtime's
/// `window_system.s`.
const MESSAGE_FRAME: u8 = 0x80;
const MESSAGE_FRAME_WHERE: u32 = 5;

/// RM2k's screen transitions by their index, for what is said when the
/// console does another one: `Transition::TransitionType`.
const RM2K_TRANSITIONS: [&str; 21] = [
    "fade",
    "random blocks",
    "random blocks down",
    "random blocks up",
    "blinds",
    "vertical stripes",
    "horizontal stripes",
    "border to center",
    "center to border",
    "scroll up",
    "scroll down",
    "scroll left",
    "scroll right",
    "vertical divide",
    "horizontal divide",
    "cross divide",
    "zoom",
    "mosaic",
    "wave",
    "instant",
    "none",
];

/// Notes a screen transition the console does as another: every one but
/// the fade, the mosaic and the cut is the fade, and erasing with "none" is
/// the cut —see `divergences/the-teleport-transitions.md` in the book—.
/// Showing with "none" is the cut too, but there the two cannot be told
/// apart. -1, the teleport's, is resolved when it runs.
fn transition_loss(ctx: &mut Ctx, cmd: &Command, rm2k: i64, erasing: bool) {
    let name = |k: i64| {
        RM2K_TRANSITIONS
            .get(k as usize)
            .copied()
            .unwrap_or("unknown")
    };
    let how = if erasing { "erasing" } else { "showing" };
    if rm2k == RM2K_CUT_TRANSITIONS[1] && erasing {
        ctx.lose(
            cmd,
            "transition-as-cut",
            "the screen erased with \"none\" goes to black for a frame instead",
        );
    } else if rm2k > 0 && rm2k != RM2K_TRANSITION_MOSAIC && !RM2K_CUT_TRANSITIONS.contains(&rm2k) {
        ctx.lose(
            cmd,
            "transition-as-fade",
            format!("the {} transition {how} the screen is a fade", name(rm2k)),
        );
    }
}

pub fn compile_command(
    ctx: &mut Ctx,
    cmd: &Command,
    extra: &[String],
    map_events: Option<&MapEvents>,
) -> Step<Vec<u8>> {
    // An `ErasePicture` of a picture a `ShowWindow` stands in for takes the
    // window down too —see [`crate::windows`]—; the scan that gathers the
    // pictures a map shows emits nothing, so it asks for nothing.
    if cmd.code == ERASE_PICTURE && !ctx.pictures.as_deref().is_some_and(|p| p.gathering) {
        if let Some(window) = ctx.messages.as_deref().map(|m| m.window) {
            if let Some(slot) = crate::windows::erased_window(cmd, ctx.game.windows(&window)?) {
                let mut out = command(ctx, cmd, extra, map_events)?;
                out.extend([OP_WINDOW_ERASE, slot]);
                return Ok(out);
            }
        }
    }
    let mut out = command(ctx, cmd, extra, map_events)?;
    out.extend(wide_sets(ctx, cmd)?);
    Ok(out)
}

/// The high words a `ControlVars` that sets a constant leaves on the wide
/// variables it sets, one `OP_VAR` each: the word the constant's sign
/// gives. The low word is the variable's own slot, which the command sets
/// as any other. It is what lets a wide variable be reset with the rest
/// —Ib's "Inherited Reset" sets variables 1 to 91 to 0, and 68 is its
/// clock lock—: see `wide` in the indices, which counts only a set to a
/// constant the word holds as one of these. Nothing for any other command.
fn wide_sets(ctx: &Ctx, cmd: &Command) -> Step<Vec<u8>> {
    let p = &cmd.parameters;
    let mut out = vec![];
    if cmd.code != CONTROL_VARS || p.len() < 7 || ctx.indices.wide.is_empty() {
        return Ok(out);
    }
    let (from, to) = match p[0] {
        0 => (p[1], p[1]),
        1 => (p[1], p[2]),
        _ => return Ok(out),
    };
    if p[3] as i64 != VAR_SET || p[4] as i64 != VAR_CONSTANT {
        return Ok(out);
    }
    let high: i16 = if p[5] < 0 { -1 } else { 0 };
    let [a_lo, a_hi] = high.to_le_bytes();
    for (_, &slot) in ctx.indices.wide.range(from.min(to)..=from.max(to)) {
        let [lo, hi] = usize_word(slot)?;
        out.extend([
            OP_VAR,
            lo,
            hi,
            VAR_SET as u8,
            VAR_CONSTANT as u8,
            a_lo,
            a_hi,
            0,
            0,
        ]);
    }
    Ok(out)
}

/// [`compile_command`], but for the window an `ErasePicture` takes down.
fn command(
    ctx: &mut Ctx,
    cmd: &Command,
    extra: &[String],
    map_events: Option<&MapEvents>,
) -> Step<Vec<u8>> {
    let p = &cmd.parameters;
    let n = p.len();
    let q = |i: usize| -> i64 { p[i] as i64 };
    if cmd.code == END || IGNORABLE.contains(&cmd.code) {
        return Ok(vec![]);
    }
    match cmd.code {
        MESSAGE_OPTIONS => {
            // `CommandMessageOptions`: without the frame, the position,
            // whether it moves out of the hero's way —easyrpg stores the
            // opposite, `SetMessagePositionFixed(p[2] == 0)`— and whether the
            // events go on moving. It is state of the game and not of the
            // page: it lasts until the next one, and travels in the save, as
            // `SaveSystem` does.
            if n < 4 || !(0..=2).contains(&q(1)) {
                return cannot();
            }
            let mut options = q(1) as u8;
            if q(0) != 0 {
                options |= MESSAGE_BARE;
            }
            if q(2) != 0 {
                options |= MESSAGE_DODGE;
            }
            if q(3) != 0 {
                options |= MESSAGE_CONTINUE;
            }
            Ok(vec![OP_MESSAGE_OPTIONS, options])
        }
        PLAY_SOUND => {
            // PlaySound plays an effect: a door, a hit, Talan's Insta-Shave.
            // It sounds since 2026-09-11 (see OP_SOUND, below); until then it
            // was accepted without playing it, and it was the cheapest debt of
            // all the ones accepted undone: **it does not show**. The screen
            // being compared is exactly the same with and without sound.
            //
            // What made it costly was ARAM. The effects go in each map's
            // audio package, together with its songs —`package_load`, in
            // runtime/audio_package.s—, with the same per-pack budget
            // as the music's samples:
            // `optimizations/lossless/audio/the-sample-bank.md` in the book. One that
            // does not fit in its pack does not sound.
            //
            // How much it unlocks, measured and not assumed: **+10
            // action-key pages and +6 automatic ones**. It is much less than
            // it seems: `PlaySound` is the command that cuts *first* in 349
            // pages, but almost all of them are also cut by something else:
            // the command that cuts first is not the only one that cuts, and
            // counting by it promises more than it unlocks.
            //
            // What it does unlock is concrete: the Insta-Shave on Talan's pad
            // plays four effects before its message, so without this that
            // branch does not run.
            //
            // **Since 2026-09-11 they sound**: `PlaySound` compiles to
            // OP_SOUND with the index of its entry in `Songs::sounds`, and the
            // ROM's table says with which sample, what pitch, what volume on
            // each side and how many frames. The samples go in ARAM next to
            // the music's bank, in what it leaves free: see `effects.rs` in
            // `rm2k-snes-audio`. They play on voice 7, which is stolen from
            // the music while they last. They cost no tick, as in RM2k.
            //
            // OP_SOUND: index (word)
            //
            // Without a song registry it is accepted and not done, as
            // before. An empty name is "(OFF)": it plays nothing.
            if cmd.string.is_empty() || n < 3 {
                return Ok(vec![]);
            }
            if ctx.songs.is_none() {
                ctx.lose(
                    cmd,
                    "sound-not-played",
                    format!("{:?} does not sound: no song registry here", cmd.string),
                );
                return Ok(vec![]);
            }
            let k = sound_index(
                ctx,
                Some(cmd.code),
                (cmd.string.clone(), p[0], p[1], p[2]),
                false,
            );
            let mut out = vec![OP_SOUND];
            out.extend(usize_word(k)?);
            Ok(out)
        }
        WEATHER_EFFECTS => {
            // WeatherEffects turns the rain on or off. It is accepted without
            // drawing it, and the debt is one of the big ones, so it is
            // spelled out.
            //
            // **In mode 3 there is no layer left to put it on.** BG1 is the
            // map's eight bits and BG2 the upper layer plus the message
            // window; there is no third. Not with objects either: RM2k's rain
            // is up to 100 streaks of 6x24 spread across the whole screen,
            // and the console draws 34 sprite tiles per line —a 32x32 object
            // takes four—, so a rain that covers the screen blows the budget
            // on almost every line.
            //
            // And even if it fit: each drop has its own transparency —`alpha
            // = min((5 + power) * t, 255)` in `Weather::DrawParticles`— and
            // the console has a single color operation for the whole screen,
            // not one per object. The positions also come from a random
            // number generator that would have to be reproduced.
            //
            // What is lost, measured on an EasyRPG capture of the opening:
            // thin diagonal streaks 24 pixels tall, which between two
            // consecutive frames move 3.9% of the screen. They show mostly in
            // the dark areas.
            //
            // It is accepted because **it is the only thing blocking the
            // opening cutscene**. Without this the ROM does not start the
            // story; with it, it starts, without rain.
            //
            // **Since 2026-09-11 the rain is drawn**: see OP_WEATHER, which
            // carries the type and the power, and the rain's model at the top
            // of the runtime's `rain.s`. Snow and fog are
            // still not drawn, and they turn the rain off.
            //
            // **And since 2026-11-02 the sandstorm**, type 4: an overlay in
            // the tint's tables and its grains as objects —see the runtime's
            // `sandstorm.s`—, in a cartridge where some page asks for it.
            // A map without room for the grains' colours says so when Wally
            // converts it.
            //
            // OP_WEATHER: type, power
            if n < 2 {
                return cannot();
            }
            if q(0) > WEATHER_RAIN_TYPE && q(0) != WEATHER_SAND_TYPE {
                let what = match q(0) {
                    2 => "snow",
                    3 => "fog",
                    _ => "weather",
                };
                ctx.lose(
                    cmd,
                    "weather-not-drawn",
                    format!("the {what} is not drawn, and it turns the rain off"),
                );
            }
            Ok(vec![
                OP_WEATHER,
                (q(0) & 0xFF) as u8,
                q(1).clamp(0, 2) as u8,
            ])
        }
        OPEN_SHOP => {
            // The shop: `OpenShop`. Forty-three in the game, none with the
            // "bought"/"did not buy" branches. From the night of 2026-09-10
            // to the 11th it was accepted without opening anything, so that
            // the Lashe City Interiors vendors —EV0021 and EV0023— would
            // answer; since the 11th it opens the real shop.
            //
            // It compiles to OP_SHOP with the type —0 buys and sells, 1 only
            // buys, 2 only sells—, the message set and the list of what it
            // sells, by item number. It is variable-length, like OP_CHOICE.
            // Like saving, the screen opens inside the interpreter and costs
            // no tick: the map does not run while it is shown. The "bought"
            // and "did not buy" branches —`parameters[2]`— are the
            // commands that follow it, and `compile_page` builds them: see
            // `SHOP_TRANSACTION` there. Since 2026-11-01, for Zounds'
            // cafeteria; until then they did not compile, and none of ABL's
            // 43 shops uses them.
            //
            // OP_SHOP: type, set, how many (bytes), and two bytes per item
            if n < 4 {
                return cannot();
            }
            let sells: Vec<i64> = p[4..]
                .iter()
                .map(|&i| i as i64)
                .filter(|&i| 0 < i && i < ctx.game.items_n)
                .collect();
            if sells.len() > 255 || !(0..=2).contains(&q(0)) || !(0..=2).contains(&q(1)) {
                return cannot();
            }
            if sells.len() != p.len() - 4 {
                ctx.lose(
                    cmd,
                    "shop-item-dropped",
                    "an item the inventory cannot hold is not sold",
                );
            }
            let mut out = vec![OP_SHOP, q(0) as u8, q(1) as u8, sells.len() as u8];
            for i in sells {
                out.extend(word(i)?);
            }
            Ok(out)
        }
        FULL_HEAL => {
            // HP, SP and states. Until 2026-09-12 outside battle they never
            // went down —measured over the 328 maps: the 11 `ChangeHP`s add,
            // the 16 `ChangeCondition`s remove a state and the 54 `FullHeal`s
            // fill up— so the three commands compiled to nothing and it was
            // exact. **It stopped being so the next day**, with the battle:
            // HP and SP became state, in `FAR_HP` and `FAR_SP`, and a
            // `FullHeal` that does not heal leaves the party down. That
            // blocked the demo until 2026-09-19, because the battle on map 9
            // is lost by script and its defeat handler is precisely a
            // `FullHeal`.
            //
            // Today `FullHeal` and the `ChangeHP` that adds are both OP_HEAL,
            // and the amount tells them apart: at 0 it is this one. The one
            // that subtracts still does not compile.
            //
            // OP_HEAL: actor (byte), amount (word). Actor 0 is the whole
            // party and amount 0 is `FullHeal`, that is HP and SP to the
            // maximum.
            if n < 2 {
                return cannot();
            }
            Ok(vec![OP_HEAL, target_actor(p)?, 0, 0])
        }
        CHANGE_HP => {
            // [type, id, subtracts, amount by variable, amount, lethal]. The
            // one that adds shares OP_HEAL with `FullHeal`, with the amount
            // set: it is `Game_Battler::ChangeHp` (`game_battler.cpp:480`),
            // which does not touch the downed and caps at the maximum
            // —`SetHp`—. It does not touch SP.
            //
            // An amount of zero does nothing in RM2k, and here it is not
            // emitted: in OP_HEAL zero means `FullHeal`.
            //
            // The 11 that add outside battle are constants —seven of 1 to the
            // party, four of 300 and 999 to one actor—.
            //
            // **The rest is OP_ACTOR**, since 2026-09-30: the one that
            // subtracts —`Sacrifice` and `LifeForStrength` take 999 from
            // Talan in battle, lethal— and the one by a variable
            // —`ResetAfterBattles` gives Talan back the HP he had—. Without
            // `lethal` a loss leaves the actor at 1. In battle it lands on
            // the battle's HP: see `ba_sync_out` in
            // runtime/battle_troop.s. What it does not do is
            // `CheckGameOver` on the map, which no page of the game needs.
            if n < 6 {
                return cannot();
            }
            if q(3) == 0 && q(2) == 0 {
                if !(0..=0xFFFF).contains(&q(4)) {
                    return cannot();
                }
                if q(4) == 0 {
                    return Ok(vec![]);
                }
                let mut out = vec![OP_HEAL, target_actor(p)?];
                out.extend(word(q(4))?);
                return Ok(out);
            }
            let mut what = 0;
            if q(5) != 0 {
                what |= ACT_LETHAL;
            }
            actor_change(ctx, p, what)
        }
        CHANGE_SP => {
            // `ChangeSP`: [type, id, subtracts, amount by variable, amount].
            // It is `SetSp(GetSp() + amount)`, between zero and the maximum.
            // The game's are `ResetAfterBattles`', which gives Talan back his
            // SP by a variable. OP_ACTOR with `ACT_SP`.
            if n < 5 {
                return cannot();
            }
            actor_change(ctx, p, ACT_SP)
        }
        CHANGE_EXP | CHANGE_LEVEL => {
            // [type, id, subtracts, amount by variable, amount, message]:
            // `CommandChangeExp` and `CommandChangeLevel`, which are
            // `ChangeExp(GetExp() + value)` and `ChangeLevel(GetLevel() +
            // value)` on each actor of the target. Both are OP_EXP, the
            // second with `EXP_BY_LEVELS`; the ROM's `exp_change` does both.
            //
            // The game uses neither —measured on 2026-10-04 over the maps,
            // the common events and the troops—: they came for the debug
            // map's doors, which leave each actor at the level of someone
            // who played up to there.
            //
            // With the message, OP_LEVEL_PAGE right behind: OP_EXP notes the
            // lines and that one shows them, a page at a time. Without
            // anyone going up there is no page, as in RM2k, where an empty
            // `PendingMessage` opens nothing.
            //
            // Like `ChangeHP`, the actor by a variable does not compile.
            if n < 6 {
                return cannot();
            }
            let mut what = 0;
            if cmd.code == CHANGE_LEVEL {
                what |= EXP_BY_LEVELS;
            }
            if q(2) != 0 {
                what |= EXP_SUBTRACTS;
            }
            let amount = if q(3) != 0 {
                what |= EXP_BY_VARIABLE;
                ctx.indices.variable_slot(q(4))? as i64
            } else if (0..=rm2k_rules::actor::EXP_MAX).contains(&q(4)) {
                q(4)
            } else {
                return cannot();
            };
            if q(5) != 0 {
                what |= EXP_WITH_MESSAGE;
            }
            let mut out = vec![OP_EXP, target_actor(p)?, what];
            out.extend([
                (amount & 0xFF) as u8,
                ((amount >> 8) & 0xFF) as u8,
                (amount >> 16) as u8,
            ]);
            if what & EXP_WITH_MESSAGE != 0 {
                out.push(OP_LEVEL_PAGE);
            }
            Ok(out)
        }
        CHANGE_PARAMETERS => {
            // [type, id, subtracts, which, amount by variable, amount]:
            // `CommandChangeParameters`, which adds `OperateValue`'s value
            // to one of an actor's six base parameters —maximum HP, maximum
            // SP, attack, defense, spirit, agility— on each actor of the
            // target. `SetBaseAgi(GetBaseAgi() + value)` and its siblings
            // are adding to the actor's modifier, clamped to the
            // parameter's maximum either way: the same `FAR_GROWTH` a
            // material adds to. See `param_change` in runtime/medicine.s.
            //
            // Vampires Dawn's common events 48 and 49 raise the party's
            // agility and strength by a random 30 to 60 for a while.
            //
            // OP_PARAMETERS: actor (byte, 0 the party), what (byte: the
            // parameter in the low three bits, PARAM_VARIABLE, and
            // PARAM_SUBTRACTS), amount (word, or a variable's slot).
            if n < 6 {
                return cannot();
            }
            if !(PARAM_MAX_HP..=PARAM_AGILITY).contains(&q(3)) {
                return cannot();
            }
            // One actor, one the database has: the ROM's `actor_exp_k` is
            // indexed by its number.
            if q(0) == 1 && !ctx.game.actors.contains_key(&p[1]) {
                return cannot();
            }
            let mut what = q(3) as u8;
            if q(2) != 0 {
                what |= PARAM_SUBTRACTS;
            }
            let amount = if q(4) != 0 {
                what |= PARAM_VARIABLE;
                i64::from(ctx.indices.variable_slot(q(5))?)
            } else if (0..=0x7FFF).contains(&q(5)) {
                q(5)
            } else {
                return cannot();
            };
            let mut out = vec![OP_PARAMETERS, target_actor(p)?, what];
            out.extend(word(amount)?);
            Ok(out)
        }
        CHANGE_SKILLS => {
            // [type, id, forgets, skill by variable, skill]. It is easyrpg's
            // `CommandChangeSkills`: `LearnSkill` or `UnlearnSkill` on each
            // actor of the target, without asking for the page refresh —it
            // does not ask for it there either— and without a message: the
            // "learned such a thing" is written by the page with a
            // `ShowMessage`.
            //
            // The game's 898 are all fixed actor and constant skill, so the
            // operand is directly the bit: see `skills` in
            // [`crate::indices`]. The party, the actor by variable and the
            // skill by variable do not compile.
            //
            // OP_SKILL: pair slot (word), learns (byte: 1 learns, 0 forgets)
            if n < 5 {
                return cannot();
            }
            if q(0) != 1 {
                return cannot();
            }
            if q(3) != 0 {
                return cannot();
            }
            let slot = ctx.indices.skill_slot(q(1), q(4))?;
            let mut out = vec![OP_SKILL];
            out.extend(word(slot)?);
            out.push(if q(2) != 0 { 0 } else { 1 });
            Ok(out)
        }
        CHANGE_EQUIPMENT => {
            // [type, id, operation, a, b]. Operation 1 is unequipping slot
            // `a` —0 to 4, weapon to accessory; 5 is everything— and it is
            // `Game_Actor::ChangeEquipment(slot, 0)`: the slot is left empty
            // and what it had goes back to the inventory, capped at
            // ITEM_MAX. It does not ask for the refresh either:
            // `CommandChangeEquipment` does not ask for it.
            //
            // ABL's 35 outside battle all unequip a slot; the 560 that equip
            // belong to the troops.
            //
            // **Slot 5 is everything**: `CommandChangeEquipment` makes it slot
            // 6 and calls `Game_Actor::RemoveWholeEquipment`, which is
            // `ChangeEquipment(i, 0)` for the five slots, one after another.
            // So it is the five OP_EQUIPMENT, fifteen bytes where it is used
            // and none in the runtime. Vampires Dawn's Grab needs it, map 61:
            // until 2026-12-13 it did not compile —ABL never asked for it—, so
            // the scene of the second visit had no code and the hero walked
            // free in a map with no way out.
            //
            // **Equipping**, operation 0 with the item in `b`, compiles since
            // 2026-09-30, for `Play Radio`: it puts one of four accessories on
            // Emily in battle. It is OP_ACTOR with `ACT_EQUIP`, and the item's
            // slot goes on top of its number, because the ROM does not carry
            // every item's type. Only on one actor and only a constant. One
            // the actor cannot use does nothing in RM2k —`IsItemUsable`— and
            // here it is not emitted.
            //
            // The weapon and the shield are where `CommandChangeEquipment`
            // and `Game_Actor::ChangeEquipment` do their two-handed business,
            // and it depends on what the actor has on, which only the ROM
            // knows. **The weapon on an actor without two weapons** compiles
            // since 2026-10-12, for The Book of Three's forge, which puts the
            // sword Taran forged in his hand: there the second slot can only
            // hold a shield, so the business is only "a two-handed weapon
            // takes the shield off", and whether the weapon is two-handed is
            // known here. That is a second command, OP_EQUIPMENT on the shield,
            // which is the `ChangeEquipment(Shield, 0)` RM2k does. **The
            // shield, and a weapon on an actor with two**, compile since
            // 2026-12-15 to OP_EQUIP_HANDS, which does that business in the
            // ROM —a weapon to the second hand when it fits there, and the
            // other hand emptied when a two-handed weapon is in either—; a
            // shield on an actor with two weapons is skipped, as
            // `CommandChangeEquipment` does.
            if n < 4 {
                return cannot();
            }
            if q(2) == 0 {
                if n < 5 || q(0) != 1 || q(3) != 0 {
                    return cannot();
                }
                let actor = target_actor(p)?;
                let Some((kind, users)) = ctx.game.items.get(&(q(4) as i32)) else {
                    return cannot();
                };
                let kind = *kind as i64;
                let two_weapons = ctx.game.two_weapons.contains(&(actor as i32));
                let weapon = kind == EQUIP_WEAPON && actor != 0 && !two_weapons;
                // The shield, and a weapon on an actor with two: the hands
                // are settled at run time, `OP_EQUIP_HANDS`.
                let hands =
                    actor != 0 && ((kind == EQUIP_WEAPON && two_weapons) || kind == EQUIP_SHIELD);
                if !(weapon || hands || (EQUIP_ARMOR..=EQUIP_ACCESSORY).contains(&kind))
                    || !(1..ctx.game.items_n).contains(&q(4))
                {
                    return cannot();
                }
                // A shield on an actor with two weapons: `CommandChangeEquipment`
                // skips it, `continue`.
                if kind == EQUIP_SHIELD && two_weapons {
                    return Ok(vec![]);
                }
                // An `actor_set` shorter than the actor's number says yes:
                // RPG_RT does not store the trailing ones, and `IsItemUsable`
                // reads a missing one as usable.
                if !users.get(actor as usize - 1).copied().unwrap_or(true) {
                    return Ok(vec![]);
                }
                let slot = kind - 1;
                if hands {
                    let mut out = vec![OP_EQUIP_HANDS, actor];
                    out.extend(word(q(4) | slot << EQUIP_SLOT_SHIFT)?);
                    return Ok(out);
                }
                let mut out = vec![OP_ACTOR, actor, ACT_EQUIP];
                out.extend(word(q(4) | slot << EQUIP_SLOT_SHIFT)?);
                if weapon && ctx.game.two_handed.contains(&(q(4) as i32)) {
                    out.extend([OP_EQUIPMENT, actor, EQUIP_SHIELD_SLOT]);
                }
                return Ok(out);
            }
            if q(2) != 1 {
                return cannot();
            }
            let slots = match q(3) {
                s if (0..EQUIPMENT_SLOTS).contains(&s) => s..s + 1,
                EQUIPMENT_SLOTS => 0..EQUIPMENT_SLOTS,
                _ => return cannot(),
            };
            let actor = target_actor(p)?;
            if actor != 0 && !ctx.game.actors.contains_key(&(actor as i32)) {
                return cannot();
            }
            Ok(slots
                .flat_map(|slot| [OP_EQUIPMENT, actor, slot as u8])
                .collect())
        }
        // `CommandGameOver`: the Game Over screen and, on pressing, the
        // title. It is the same as losing a battle without a handler —see
        // `BATTLE_LOSE`—: runtime/game_over.s.
        GAME_OVER => Ok(vec![OP_GAME_OVER]),
        // `ReturntoTitleScreen`: the same without the screen, that is going
        // back to boot, which in `release` is the title screen. The end of
        // the demo asked for it, in a fork of map 66 that ABL once had.
        // Until 2026-09-28 it shared the opcode with `GameOver`, when neither
        // of the two drew anything.
        RETURN_TO_TITLE => Ok(vec![OP_RETURN_TO_TITLE]),
        PLAYER_VISIBILITY => {
            // `CommandPlayerVisibility`: `hidden = p[0] == 0`. The ROM keeps
            // one byte of it, which the save carries.
            if n < 1 {
                return cannot();
            }
            Ok(vec![OP_HERO_VISIBLE, if q(0) != 0 { 1 } else { 0 }])
        }
        CHANGE_CONDITION => {
            // [type, id, removes, state]. The actors hold conditions since
            // 2026-11-01, as `Game_Actor`'s `states`: they cross maps and
            // the save, the battle takes them in and gives them back, and
            // the ones that hurt walking hurt —see `party_states.s` in the
            // runtime—. Until that day the one that removes compiled to
            // nothing, because outside battle there were none, and the one
            // that adds did not compile.
            //
            // **Removing death** gets the actor up with 1 HP —the `SetHp(1)`
            // of `RemoveStates`—: OP_ACTOR with `ACT_REVIVE`, since
            // 2026-09-30, because an actor with no HP is one with the death
            // state, inside battle and out. Adding it is OP_ACTOR with
            // `ACT_STATE` like any other, and the ROM drops the HP to zero.
            //
            // The rest, OP_ACTOR with `ACT_STATE`, `ACT_TAKE` to remove,
            // and the condition in the amount. `CommandChangeCondition` adds
            // even a `battle_only` one on the map —"RPG_RT always adds states
            // from event commands"—, so that is not looked at here.
            if n < 4 || !(1..256).contains(&q(3)) {
                return cannot();
            }
            let remove = q(2) != 0;
            if remove && q(3) == DEATH_STATE {
                return Ok(vec![OP_ACTOR, target_actor(p)?, ACT_REVIVE, 0, 0]);
            }
            let what = ACT_STATE | if remove { ACT_TAKE } else { 0 };
            Ok(vec![OP_ACTOR, target_actor(p)?, what, q(3) as u8, 0])
        }
        KEY_INPUT_PROC => {
            // `KeyInputProc`: variable slot (word) and which keys it looks at
            // (byte).
            //
            // In RM2k it is `CommandKeyInputProc` plus the piece of
            // `Game_Interpreter::Update` that handles it while it waits, and
            // the value it stores comes from `CheckInput`: 1 down, 2 left, 3
            // right, 4 up, 5 the action key, 6 cancel, 7 shift. They are checked from
            // highest to lowest, which is what the comment "RPG processes
            // keys from highest variable value to lowest" says.
            //
            // The two forms are different programs and that is why they carry
            // a flag:
            //
            //   no wait      reads what is pressed **now** —`Input::IsPressed`—
            //                and the page continues on the same frame. It is
            //                the car's steering wheel.
            //   with wait    the page stops here until there is an **edge**
            //                —`IsTriggered`— of any of the requested keys.
            //
            // The waiting one is emitted **twice**, the first with
            // `KEY_START`: that one sets the variable to zero, eats whatever
            // edge there was and returns control without looking at anything.
            // It is RPG_RT's `Input::ResetTriggerKeys()`, which exists so the
            // command does not eat the same key that just closed a message
            // —and in the game the 23 waits come right after a `ShowMessage`,
            // so without it the sign would skip past—. Two opcodes and not a
            // state byte because the interpreter has nowhere to keep it: the
            // one that waits **rewinds its own cursor** and runs again frame
            // after frame, so it cannot tell the first turn from the others.
            //
            // [variable, wait, the four directions, the action one, cancel]
            // is the short form, the only one until RM2k 1.50; the editors
            // after it write more, **and which key each extra parameter is
            // depends on the engine and on the count**, so the layout is
            // read by both and not assumed —easyrpg's `CommandKeyInputProc`,
            // which supports every editor's—:
            //
            //   2000, 10        [.., shift, down, left, right, up]: 1.50's,
            //                   and 2003 1.05+ reads a 10 the same way, as
            //                   a 2000 game imported into it. Parameter 2
            //                   is not read.
            //   2003, not 10    [.., numbers, operators, time variable,
            //                   timed, shift, down, left, right, up]: the
            //                   four directions as a block in parameter 2
            //                   with fewer than 10, and one by one from 10
            //                   on, where 2 is not read (1.05+).
            //
            // Shift is the pad's Select, since 2026-12-23 (taro's; until
            // then it was one more key the pad lacks): always in a clean
            // build, and in a debug build unless it is phasing —see
            // phasing.s in the runtime—.
            //
            // The pad has no number keys and no operators, so a
            // page asking for them waits for an edge that never comes
            // —which is also what RM2k does on a keyboard without them— and
            // they are noted as lost, not refused. Two things are another
            // program and do not compile: **some directions and not
            // others** —no game of the nine asks for it, measured
            // 2026-10-16— and the **timed** form, which also stores in the
            // time variable how long the player took.
            if n < 5 {
                return cannot();
            }
            let at = |i: usize| i < n && q(i) != 0;
            let (dirs, shift, numbers, operators, timed) = if n == 5 {
                ([at(2); 4], false, false, false, false)
            } else if n == 10 {
                ([at(6), at(7), at(8), at(9)], at(5), false, false, false)
            } else if ctx.game.is_2003 {
                let dirs = if n < 10 {
                    [at(2); 4]
                } else {
                    [at(10), at(11), at(12), at(13)]
                };
                (dirs, at(9) && n > 10, at(5), at(6), at(8))
            } else {
                // A 2000 game with six to nine or more than ten: 1.50's
                // layout, with what is missing as not asked for, which is
                // easyrpg's `check_key`.
                ([at(6), at(7), at(8), at(9)], at(5), false, false, false)
            };
            if timed {
                return cannot();
            }
            if dirs.iter().any(|&d| d) && !dirs.iter().all(|&d| d) {
                return cannot();
            }
            let flags = (if at(1) { KEY_WAIT } else { 0 })
                | (if dirs[0] { KEY_DIRS } else { 0 })
                | (if at(3) { KEY_DECISION } else { 0 })
                | (if at(4) { KEY_CANCEL } else { 0 })
                | (if shift { KEY_SHIFT } else { 0 });
            if flags & (KEY_DIRS | KEY_DECISION | KEY_CANCEL | KEY_SHIFT) == 0 {
                // With no key asked for, the waiting form never comes out;
                // and asking only for keys the pad does not have is the same
                // wait.
                return cannot();
            }
            for (asked, key) in [
                (numbers, "the number keys"),
                (operators, "the operator keys"),
            ] {
                if asked {
                    ctx.lose(
                        cmd,
                        "key-not-on-the-pad",
                        format!(
                            "variable {} never gets {key}: the pad does not have it",
                            q(0)
                        ),
                    );
                }
            }
            if q(1) == 0 {
                // The form that does not wait: it reads what is pressed and
                // the page continues on the same frame. In the game there are
                // four pages, the steering wheel of the car chase
                // —`RaceController2` on maps 49, 51, 52 and 54—, which also
                // forces the hero's route on every frame.
                //
                // It was not accepted until 2026-09-27. On accepting it two
                // things of the ROM that no compiled page exercised showed up:
                // that `op_key` looked at edges in this form too —see
                // `key_value` in ABL's test harness— and that a
                // `Teleport` from a parallel page was not handled with the
                // foreground idle —see the main loop—.
                // `test_playthrough_race_golden.py` enforces it.
                let [lo, hi] = ctx.indices.variable_slot(q(0))?.to_le_bytes();
                return Ok(vec![
                    OP_KEY,
                    lo,
                    hi,
                    (flags | refresh(q(0), map_events, ctx.indices)) as u8,
                ]);
            }
            // The one that waits goes twice: the first eats the edge that
            // closed the message before it.
            //
            // **The wait is done with all three: the D-pad, the action key
            // and cancel**, since 2026-09-13. Until that day only the action
            // one counted, and the written reason was the **harness**'s and
            // not the ROM's: the suite held a direction from boot and pressed
            // A on noted frames, so a D-pad edge in the middle of a scene
            // could not be produced by any case, and modeling it anyway would
            // have been writing a path nothing runs.
            //
            // That reason stopped holding with `abl/tests/harness/playthrough.py` in the-advocate-ports,
            // which plays the real game and can press any button on any
            // frame, and with `--tocar` of both halves of the suite, which
            // presses a direction on a noted frame the way A was already
            // pressed.
            //
            // What it unlocks, measured: the two pages of `(151, 1, 1, 1, 1)`
            // —the one that waits for all three— and, together with variable
            // 5's slot, the one of the stones minigame engine on map 11, which
            // is `(8, 1, 1, 0, 0)`: without this no stone can be thrown.
            let [lo, hi] = ctx.indices.variable_slot(q(0))?.to_le_bytes();
            let flags = flags | refresh(q(0), map_events, ctx.indices);
            Ok(vec![
                OP_KEY,
                lo,
                hi,
                (flags | KEY_START) as u8,
                OP_KEY,
                lo,
                hi,
                flags as u8,
            ])
        }
        CHANGE_SPRITE_ASSOCIATION => {
            // `ChangeSpriteAssociation`: changes the CharSet of an **actor**,
            // not an event. In RM2k it is `actor->SetSprite(...)` plus a
            // `ResetGraphic()` on `Game_Player`, so it shows right away if
            // that actor is leading and stays stored for when it leads.
            //
            // The parameters are [actor, index within the CharSet,
            // transparent] and the name goes in `string`. A fourth parameter
            // is the bitfield that says which of the three come from a
            // variable —`ValueOrVariableBitfield(com, 3, ...)`—: the game
            // does not use it in any of its 212 occurrences and it is
            // rejected here, as always.
            //
            // OP_ACTOR_SPRITE: actor (byte) and which graphic of the map's
            // table (byte). It is the same as move command 34 but on an
            // **actor**, and the two differences come from there:
            //
            // * **It survives the map change**, because in RM2k it belongs to
            //   the actor and not to `Game_Player`. That is why its index
            //   comes from the slots the graphics table of every map reserves
            //   for it —see `associations` in [`crate::indices`]— and not
            //   from the map's free numbering.
            // * **It is stored per actor and shows only if that actor
            //   leads.** The one that does not lead is not drawn, so the
            //   change stays waiting; the ROM resolves it in
            //   `pick_hero_graphic`, which is the only one that decides what
            //   the hero is drawn with.
            //
            // A graphic that draws nothing —an empty cell of its CharSet— has
            // no poses in the map's sprite bank, and the hero is not drawn,
            // as with command 34: it is how a game hides him. One that does
            // draw is always there: if it did not fit, the build stops.
            // Until 2026-12-17 the actor kept the LDB's graphic, for a map
            // where it did not fit, and The Longing Ribbon's hidden heroine
            // stood in the middle of its credits.
            if n != 3 {
                // With four it is the bitfield of "this comes from a
                // variable", which the game never uses.
                return cannot();
            }
            if q(2) != 0 {
                // Transparent: the console does not fade a sprite without
                // color math.
                return cannot();
            }
            if !(0 < q(0) && q(0) < 256) {
                return cannot();
            }
            // A common event's body has no map's table, and runs on any
            // map: it numbers the graphic among the associations, which
            // every map's table starts with —since 2026-12-07 the common
            // events' are gathered too: Vampires Dawn's wolf and bat—.
            let chosen = match (ctx.graphics.as_deref_mut(), ctx.landings) {
                (Some(graphics), _) => graphics.index_capped(&cmd.string, p[1]),
                (None, Some(l)) => l
                    .index_of_association(&cmd.string, p[1])
                    .filter(|&k| k < ROUTE_GFX_MAX),
                (None, None) => None,
            };
            let Some(chosen) = chosen else {
                return cannot();
            };
            Ok(vec![OP_ACTOR_SPRITE, q(0) as u8, chosen as u8])
        }
        CHANGE_SAVE_ACCESS | CHANGE_MENU_ACCESS | CHANGE_ESCAPE_ACCESS => {
            // `ChangeSaveAccess`, `ChangeMainMenuAccess` and
            // `ChangeEscapeAccess`, since there is a pause menu: **the bit**
            // of the permission —see `ACCESS_BIT`— and whether it stays
            // allowed. The ROM stores it in `FAR_ACCESS`. Saving from the save
            // point does not look at it, like `OpenSaveMenu` in RM2k.
            //
            // `ChangeEscapeAccess` is the permission to use the Escape skill
            // —not the battle's Escape command, which RM2k does not tie to
            // it: easyrpg's `IsSkillUsable` is the only reader of
            // `GetAllowEscape`—, and it is stored without being read until
            // that skill can be used from the menu. It is here anyway
            // because it is what unlocks the most for what a bit costs —**30
            // of the game's 39 pages with `EnemyEncounter` that do not compile
            // have it ahead**—, and because a command accepted without being
            // done would be a lie: RM2k stores it in `Game_System` and it
            // travels in the save, and here too.
            //
            // OP_ACCESS: the bit in FAR_ACCESS (byte), allowed (byte)
            if n == 0 {
                return cannot();
            }
            let which = match cmd.code {
                CHANGE_SAVE_ACCESS => 0,
                CHANGE_MENU_ACCESS => 1,
                _ => 2,
            };
            Ok(vec![
                OP_ACCESS,
                ACCESS_BIT[which],
                if q(0) != 0 { 1 } else { 0 },
            ])
        }
        CHANGE_SCREEN_TRANSITIONS => {
            // `ChangeScreenTransitions` (10690) changes the teleport's
            // transition from then on: `[which, transition]`, with which 0
            // the teleport's erase and 1 its show —2 to 5 are the battle's—
            // and the transition an index into `Game_System::GetTransition`'s
            // `fades` table. The game uses it in Boss Wick's hideout: zoom
            // (16) to go to the vidcasts, mosaic (17) inside, and fade (0) on
            // the way back. It is state that crosses the teleport, and in
            // RM2k it travels in the save; here it does not —see
            // `TRANSITION_ERASE` in runtime/far_ram.s—.
            //
            // The ROM does two: **the mosaic**, with the PPU's MOSAIC register
            // tied to the brightness ramp —like the battle's,
            // `battle_fade.s`, and for the same reason: the map load has to
            // fall inside the black—, and **the fade**, which is what goes
            // for the ones the console does not do (the zoom is mode 7, and
            // the map is in mode 3): taro decided it on 2026-09-26. See
            // divergences/the-teleport-transitions.md in the book.
            //
            // And **the cut** (19) for erasing: the screen to black in one
            // frame —`TransitionCutOut`, which `Transition::GetDefaultFrames`
            // makes last 1— and the new map loaded there; the way back is
            // whatever the show says. Eisen's story (95 ev55) asks for it and,
            // for "none" (20), 93 ev4: "none" compiles **to the cut**, and it
            // is a divergence. In RM2k erasing with "none" does not touch the
            // screen, so the fade back fades from the old map to the new one;
            // the console has nothing to blend two frames with, and loading
            // the map requires forced blanking: the closest thing is one
            // frame of black. See
            // divergences/the-teleport-transitions.md in the book.
            //
            // And the cut for **showing**: the new map at full brightness on
            // the tick after the load —`TransitionCutIn`, one frame in RM2k—,
            // with no ramp back up. Sunset Over Imdahl asks for it in the same
            // page that opens the game (map 22, ev1), and while it did not
            // compile the whole page was left out: the screen stayed in the
            // black tint map 11 leaves it in. "None" (20) for showing goes to
            // the cut too: in RM2k it is zero frames instead of one, and the
            // console cannot tell the two apart. The battle's do not compile:
            // the ROM always uses the database's.
            if n < 2 {
                return cannot();
            }
            let (which, rm2k) = (q(0), q(1));
            if which != TRANSITION_ERASE && which != TRANSITION_SHOW {
                // The battle's: the ROM always uses the database's.
                return cannot();
            }
            transition_loss(ctx, cmd, rm2k, which == TRANSITION_ERASE);
            if RM2K_CUT_TRANSITIONS.contains(&rm2k) {
                return Ok(vec![OP_TRANSITION, which as u8, TRANSITION_CUT]);
            }
            let kind = if rm2k == RM2K_TRANSITION_MOSAIC {
                TRANSITION_MOSAIC
            } else {
                TRANSITION_FADE
            };
            Ok(vec![OP_TRANSITION, which as u8, kind])
        }
        CHANGE_ITEMS => {
            // The inventory, since the night of 2026-09-10: one byte per LDB
            // item in far RAM —`FAR_ITEMS`, right after the variables—,
            // indexed by the RM2k number, and `ChangeItems` compiles to
            // OP_ITEM with the item and how much is added, signed. The count
            // stays in [0, ITEM_MAX], which is `Game_Party::AddItem` with
            // RM2k's cap. ABL uses it 509 times, always with constant
            // item and quantity; the variables go to OP_ITEM_VAR, below. With
            // this the page condition by item is evaluated for real
            // —`GetItemCount(id) > 0`, without equipment yet— and stops being
            // "never active". Changing an item asks for the page refresh.
            //
            // OP_ITEM: item (word), delta (signed byte)
            //
            // [add or remove, item by constant or variable, item, amount by
            // constant or variable, amount].
            if n < 5 {
                return cannot();
            }
            if q(1) != 0 || q(3) != 0 {
                // The item or the amount in a variable, since 2026-10-14:
                // OP_ITEM_VAR, which reads them at run time. Its item is the
                // RM2k number, or the variable's slot; its amount the
                // constant, or the slot. See `item_by_variable` in the
                // runtime's items_by_variable.s.
                //
                // OP_ITEM_VAR: how (byte: `ITEM_*`), item (word), amount (word)
                let mut how = if q(0) != 0 { ITEM_SUBTRACTS } else { 0 };
                let item = if q(1) != 0 {
                    how |= ITEM_BY_VARIABLE;
                    i64::from(ctx.indices.variable_slot(q(2))?)
                } else if (1..ctx.game.items_n).contains(&q(2)) {
                    q(2)
                } else {
                    return cannot();
                };
                let amount = if q(3) != 0 {
                    how |= AMOUNT_BY_VARIABLE;
                    i64::from(ctx.indices.variable_slot(q(4))?)
                } else if (0..=0x7FFF).contains(&q(4)) {
                    q(4)
                } else {
                    return cannot();
                };
                let mut out = vec![OP_ITEM_VAR, how];
                out.extend(word(item)?);
                out.extend(word(amount)?);
                return Ok(out);
            }
            if !(1..ctx.game.items_n).contains(&q(2)) {
                return cannot();
            }
            let delta = if q(0) != 0 { -q(4) } else { q(4) };
            if !(-128..=127).contains(&delta) {
                return cannot();
            }
            let mut out = vec![OP_ITEM];
            out.extend(word(q(2))?);
            out.push((delta & 0xFF) as u8);
            Ok(out)
        }
        CHANGE_GOLD => {
            // `OperateValue(operation, type, value)`: the operation is 0 add
            // and 1 subtract, and the type 0 constant and 1 "the value is in
            // a variable".
            //
            // OP_GOLD: sign (byte: GOLD_SUBTRACTS, GOLD_BY_VARIABLE) and a
            // 24-bit amount, or the variable's slot in its low word. It goes
            // in three bytes because RM2k's cap is 999999 and the game uses
            // the whole value: there is a command that gives exactly that.
            if n >= 3 && q(1) == 1 {
                let slot = ctx.indices.variable_slot(q(2))?;
                let sign = if q(0) != 0 { GOLD_SUBTRACTS } else { 0 };
                let [lo, hi] = slot.to_le_bytes();
                return Ok(vec![OP_GOLD, sign | GOLD_BY_VARIABLE, lo, hi, 0]);
            }
            //
            // RM2k's gold cap does not travel: the ROM clamps to [0,
            // GOLD_MAX] like `Game_Party::GainGold`, which clamps to
            // `MaxGoldValue()`. There is still nowhere to show it —the menu
            // does not exist— but there is who asks for it: the gold branch
            // of `ConditionalBranch`.
            if n < 3 {
                return cannot();
            }
            if q(1) != 0 {
                return cannot();
            }
            let amount = q(2);
            if !(0..=0xFFFFFF).contains(&amount) {
                return cannot();
            }
            Ok(vec![
                OP_GOLD,
                if q(0) != 0 { 1 } else { 0 },
                (amount & 0xFF) as u8,
                ((amount >> 8) & 0xFF) as u8,
                ((amount >> 16) & 0xFF) as u8,
            ])
        }
        PLAY_BGM => {
            // PlayBGM changes the song that plays, and it is no longer one of
            // the accepted undone: it is done. Each map uploads its audio
            // package to ARAM, with the songs its pages can turn on
            // —`package_load`, in runtime/audio_package.s—, and each
            // sample's budget is that of its worst pack: see
            // `optimizations/lossless/audio/the-sample-bank.md` in the book.
            //
            // OP_BGM: the song's index in `Songs` (byte). The ROM plays the
            // ones it carried —the first `SONG_TOTAL`— and with any other it
            // does nothing. See `Songs`. After it, the volume, the balance,
            // the tempo and the fade-in, in the console's units: see [`Level`].
            //
            // Without a song registry it is accepted and not done, which is
            // what this repo did with PlayBGM from the start. With a registry
            // the index is emitted and the ROM plays the song if it got to
            // carry it.
            //
            // A troop page's is done too, since the evening of 2026-09-30:
            // its song is noted in the battle's audio package, like the
            // battle theme, and also as a troop song, which the cartridge's
            // plan puts apart —see `troop_songs`—. It is `Play Radio`'s,
            // which puts on one of three songs.
            if ctx.songs.is_none() {
                if !cmd.string.is_empty() {
                    ctx.lose(
                        cmd,
                        "bgm-not-played",
                        format!("{:?} does not play: no song registry here", cmd.string),
                    );
                }
                return Ok(vec![]);
            }
            if cmd.string.is_empty() {
                return Ok(vec![]);
            }
            // `[fade-in in ms, volume, tempo, balance]`, which go after the
            // index as [`Level`] says: the fade-in since 2026-10-19, which until
            // then was dropped and the song started at once.
            let songs = ctx.songs.as_deref_mut().unwrap();
            let index = songs.index(&cmd.string);
            if songs.current == Some(Package::Battle) && !songs.troop_songs.contains(&index) {
                songs.troop_songs.push(index);
            }
            Ok(op_bgm(index, music_level(cmd)))
        }
        PAN_SCREEN => {
            // Moving the camera without the hero: `CommandPanScreen`, in its
            // four operations. Locking and unlocking only say whether the
            // camera follows the hero, and never wait —`LockPan`,
            // `UnlockPan`—: they carry the same operands as the other two,
            // at zero, so the opcode keeps one length. ABL used neither, and
            // until 2026-10-16 they did not compile; Sunset over Imdahl's
            // GateStreet locks the camera for its main scene, which was left
            // out.
            //
            // OP_PAN: operation (byte: RM2k's `p[0]`), how far the
            // destination moves in x and in y (a signed word each, in 1/16 of
            // a pixel), the step per frame (byte) and whether the page waits
            // (byte).
            //
            // The direction and the distance come resolved to a signed
            // offset, and the speed to its step: they are fixed computations
            // and the converter does them once. What **cannot** be resolved
            // here are the frames the page waits: they come from what the pan
            // has left when the command runs, and with one still in progress
            // that is not what this command asked for. See `GetPanWait` and
            // `CommandPanScreen`'s comment on the maximum.
            if n >= 1 && (q(0) == PAN_LOCK || q(0) == PAN_UNLOCK) {
                return Ok(vec![OP_PAN, q(0) as u8, 0, 0, 0, 0, 0, 0]);
            }
            if n < 5 || !(q(0) == PAN_SHIFT || q(0) == PAN_RETURN) {
                return cannot();
            }
            if q(0) == PAN_SHIFT && !(0..=3).contains(&q(1)) {
                return cannot();
            }
            if !(0..=255).contains(&q(2)) {
                return cannot();
            }
            let (mut dx, mut dy) = if q(0) == PAN_RETURN {
                (0, 0)
            } else {
                // Which way the camera moves for each direction —up, right,
                // down, left—, in (dx, dy) per unit.
                [(0, -1), (1, 0), (0, 1), (-1, 0)][q(1) as usize]
            };
            dx *= q(2) * PAN_UNIT;
            dy *= q(2) * PAN_UNIT;
            if !((-0x8000..0x8000).contains(&dx) && (-0x8000..0x8000).contains(&dy)) {
                return cannot();
            }
            // How far the camera moves per frame, in 1/16 of a pixel. It is
            // `data()->pan_speed = 2 << speed` from `Game_Player::StartPan`,
            // with the speed clamped between 1 and 6 as `CommandPanScreen`
            // does. The game uses 2 to 6: from half a pixel per frame to
            // eight.
            let step = 2i64 << q(3).clamp(1, 6);
            Ok(vec![
                OP_PAN,
                q(0) as u8,
                (dx & 0xFF) as u8,
                ((dx >> 8) & 0xFF) as u8,
                (dy & 0xFF) as u8,
                ((dy >> 8) & 0xFF) as u8,
                byte(step)?,
                if q(4) != 0 { 1 } else { 0 },
            ])
        }
        FADE_OUT_BGM => {
            // Fading out the song that is playing, over so many milliseconds.
            // `Game_Interpreter::CommandFadeOutBGM` calls `BgmFade` and
            // returns **true** on the same frame: it does not block the page,
            // so it costs no frame and moves nothing of what is compared.
            //
            // OP_FADE_BGM: step (word): how much the song's volume goes down
            // per frame, in 1/65536 of whatever was playing.
            //
            // The step goes and not the milliseconds RM2k brings because the
            // 65816 does not divide without hardware and the math is always
            // the same: `ceil(65536 / frames)`. It is the same kind of number
            // as a teleport's map index —resolved by the converter so the ROM
            // does not look at it again—. The hardware divider is eight bits
            // —the 5000 ms of map 3's door are 300 frames and do not fit—.
            //
            // The level starts at 65535 and goes down by the step; it is
            // rounded up so the fade ends **within** the frames it asks for
            // and not one after.
            if n == 0 || q(0) < 0 {
                return cannot();
            }
            let step = bgm_fade_step(q(0));
            let mut out = vec![OP_FADE_BGM];
            out.extend(word(step)?);
            Ok(out)
        }
        // Opening the save menu: the slot screen, which freezes the game while
        // it is shown and costs no tick.
        //
        // OP_SAVE: no operands: the save to the cartridge's SRAM. It is
        // `OpenSaveMenu`, but without a menu: there is a single slot and the
        // event overwrites it. What is saved is said by `save_table` in
        // runtime/bank1.s, which is the only place where it is written.
        // It costs no frame: in RM2k the menu blocks, and here there is
        // nothing to look at.
        OPEN_SAVE_MENU => Ok(vec![OP_SAVE]),
        SHOW_PICTURE | MOVE_PICTURE | ERASE_PICTURE => {
            if let Some(common) = counter_of_picture(ctx.game, cmd) {
                return compile_counter(ctx, common);
            }
            // The scan gathers what the page shows and emits nothing: its
            // bytecode is for knowing who walks, and a picture moves nobody.
            if let Some(p) = ctx.pictures.as_deref_mut().filter(|p| p.gathering) {
                // For the map the page is on, if it jumped to one: see
                // [`Pictures::land`].
                let jumped = map_events.filter(|m| m.jumped && m.sure && m.stack && m.known());
                if let Some(me) = jumped {
                    let there = p.landed.entry(me.map_id);
                    gather_picture(there.or_insert_with(Pictures::gathering), cmd, true);
                    p.away.extend(picture_key(cmd));
                }
                gather_picture(p, cmd, jumped.is_none());
                return Ok(Vec::new());
            }
            // None is "the map does not carry this picture": it is accepted
            // without being done, which is what the three did until
            // 2026-09-12. Cutting the page would take away from the game the
            // pages that compile today because of it.
            let done = compile_picture(cmd, ctx.pictures.as_deref(), ctx.indices)?;
            if done.is_none() {
                // An erase of one the map does not carry takes down nothing
                // that is up: what was lost is its `ShowPicture`'s.
                // The picture's name goes as the subject: a project that
                // draws some pictures into their map —`map_pictures` in the
                // converter— did those, and the converter takes them out.
                match cmd.code {
                    SHOW_PICTURE => ctx.losses.lose_about(
                        Some(cmd.code),
                        crate::losses::PICTURE_NOT_SHOWN,
                        format!(
                            "picture {} {:?} is not shown here",
                            p.first().unwrap_or(&0),
                            cmd.string
                        ),
                        &cmd.string,
                    ),
                    MOVE_PICTURE => ctx.lose(
                        cmd,
                        crate::losses::PICTURE_MOVE_NOT_DONE,
                        format!(
                            "the move of picture {} is not done",
                            p.first().unwrap_or(&0)
                        ),
                    ),
                    _ => {}
                }
            } else if cmd.code == MOVE_PICTURE {
                if let Some(how) = big_zoom_as_fade(cmd, ctx.pictures.as_deref()) {
                    ctx.lose(cmd, "picture-zoom-as-fade", how);
                }
            }
            // **A picture the map has drawn into it still takes its number**:
            // what was up under it goes, as in RM2k, where the number is one
            // picture: the test game's casement, map 451, shows a light the
            // map has under the number of a figure that was up.
            // Not one left out for lack of room: what is up under its number
            // is often another drawing of the same, a step of a walk, and
            // better than none.
            if done.is_none()
                && cmd.code == SHOW_PICTURE
                && ctx.pictures.as_deref().is_some_and(|pictures| {
                    pictures
                        .in_the_map
                        .contains(&(p.first().copied().unwrap_or(0), cmd.string.to_lowercase()))
                })
            {
                let erase = Command::new(ERASE_PICTURE, cmd.indent, "", vec![p[0]]);
                let gone = compile_picture(&erase, ctx.pictures.as_deref(), ctx.indices)?;
                return Ok(gone.unwrap_or_default());
            }
            // **And one left out takes down the big one of its number**, if it
            // is up: it hides the whole map, where RM2k shows the new picture
            // over it, and what the page does to the new one next —its
            // moves— would be done to the old. The small ones stay, for the
            // reason above.
            if done.is_none() && cmd.code == SHOW_PICTURE {
                let number = p.first().copied().unwrap_or(0);
                if (1..=BIG_NUMBER_MAX).contains(&number)
                    && ctx.pictures.as_deref().is_some_and(|p| p.any_big(number))
                {
                    let mut gone = vec![OP_PICTURE_ERASE, big_slot(number)];
                    let erase = Command::new(ERASE_PICTURE, cmd.indent, "", vec![number]);
                    gone.extend(window_cover(ctx, &erase, &gone)?);
                    return Ok(gone);
                }
            }
            // A move that is not done still waits, if it asks to: the wait is
            // not the move's —easyrpg's `CommandMovePicture` calls
            // `SetupWait` whatever happened to the picture— and `loop_waits`
            // counted it. Until 2026-10-20 it went with the move, and
            // Vampires Dawn's Tradan hung: a parallel page loops showing a
            // cloud and sliding it sideways for ten seconds, a move the
            // console does not do, and the loop was left with nothing that
            // ends a frame.
            match done {
                Some(mut code) => {
                    code.extend(window_cover(ctx, cmd, &code)?);
                    Ok(code)
                }
                None if cmd.code == MOVE_PICTURE => picture_wait(p),
                None => Ok(Vec::new()),
            }
        }
        // `ChangeSystemBGM` (10660): changes the song the system uses for
        // fighting, for winning, for the inn, the vehicles and Game Over.
        // Games use it almost only in pairs —0 and 1, `battle_music` and
        // `battle_end_music`—, before a story fight and to set it back after:
        // over the nine dumps, on 2026-10-19, 487 commands change the battle's
        // and 89 the victory's; one the Game Over's and one a vehicle's, and
        // none the inn's.
        //
        // OP_SYSTEM_BGM, for those two: the slot (byte), the song's index
        // (byte, $FF for "(OFF)", which is silence) and its level, as
        // OP_BGM's. The ROM keeps them in state that travels in the save, and
        // the battle plays them instead of the database's: see
        // runtime/bgm_level.s. The song goes into the battle's package as a
        // separate one, like a troop page's: it plays instead of the
        // database's, never next to it, so it does not have to fit beside it
        // —see `battle_songs` in rm2k-snes-audio's cartridge.rs—. The
        // database's own two stay in the package as they were.
        //
        // The Game Over's, slot 6, the same since 2026-12-15, as the ROM's
        // third slot: `game_over_audio` in runtime/bgm_level.s plays it, and
        // uploads it if it is not the database's. Dooms 2 gives it another
        // song once. The inn's and the vehicles' are still accepted without
        // being done: no game changes the inn's, and the ports have no
        // vehicles.
        //
        // `ChangeHeroTitle` (10620): an actor's "title", which in RM2k is the
        // text the status screen shows under the name. Eight occurrences in
        // the whole game and **all on Talan**: "Fugitive", "Limping",
        // "Defender".
        //
        // It is accepted without being done: only the status screen shows a
        // title, which a cartridge has since 2026-12-24 if its game asks for
        // it —`status.rs` in rm2k-snes-screens—, and it shows the database's.
        // No game with that screen changes one. The change would be a byte
        // per actor in the save, as `ChangeHeroName`'s: see the task
        // `the-status-screen-shows-the-database-s-title-after-changeherotitle`.
        //
        // What it unlocks: **+5 pages**, and among them map 19's
        // `RunDirectorScene`, which is automatic. With it not compiling, the
        // director's scene did not start: taro reached the office on
        // 2026-09-13, the speech ran whole, the teleport back worked, and then
        // nothing else happened.
        CHANGE_SYSTEM_BGM => {
            let slot = cmd.p(0);
            // The Game Over's, slot 6, is the ROM's third: its song goes in no
            // map's package but apart in the screen's, which uploads it.
            if let (Some(6), Some(songs)) = (slot, ctx.songs.as_deref_mut()) {
                let index = if AUDIO_OFF.contains(&cmd.string.as_str()) {
                    0xFF
                } else {
                    let previous = songs.current.take();
                    let i = songs.index(&cmd.string);
                    songs.current = previous;
                    if !songs.game_over_songs.contains(&i) {
                        songs.game_over_songs.push(i);
                    }
                    i
                };
                let mut out = vec![OP_SYSTEM_BGM, 2, (index & 0xFF) as u8];
                out.extend(music_level(cmd).bytes());
                return Ok(out);
            }
            if let (Some(k @ (0 | 1)), Some(songs)) = (slot, ctx.songs.as_deref_mut()) {
                let index = if AUDIO_OFF.contains(&cmd.string.as_str()) {
                    0xFF
                } else {
                    let previous = songs.current;
                    songs.current = Some(Package::Battle);
                    let i = songs.index(&cmd.string);
                    songs.current = previous;
                    let game = ctx.game;
                    let database = [&game.battle_music, &game.battle_end_music];
                    if !database.contains(&&cmd.string) && !songs.troop_songs.contains(&i) {
                        songs.troop_songs.push(i);
                    }
                    i
                };
                let mut out = vec![OP_SYSTEM_BGM, k as u8, (index & 0xFF) as u8];
                out.extend(music_level(cmd).bytes());
                return Ok(out);
            }
            let which = [
                "battle",
                "victory",
                "inn",
                "vehicle",
                "vehicle",
                "vehicle",
                "game over",
            ];
            let what = slot
                .and_then(|k| which.get(k as usize))
                .copied()
                .unwrap_or("system");
            ctx.lose(
                cmd,
                "system-bgm-not-changed",
                format!(
                    "the {what} song stays the database's instead of {:?}",
                    cmd.string
                ),
            );
            Ok(vec![])
        }
        CHANGE_HERO_NAME => {
            // OP_CHANGE_NAME: the actor's place among the renamed ones and
            // which of the game's renames it takes, from one —zero is the
            // database's name—. The name is a literal of the command, so the
            // indices already hold it: see [`crate::indices::add_names`]. Every
            // screen that draws the actor's name asks the ROM which one it
            // carries, and so does `\N[n]`.
            let actor = *p.first().ok_or(Stop::Cannot)?;
            let place = ctx
                .indices
                .renamed_actors()
                .iter()
                .position(|&a| a == actor)
                .ok_or(Stop::Cannot)?;
            let which = ctx
                .indices
                .renames
                .iter()
                .position(|(a, n)| *a == actor && *n == cmd.string)
                .ok_or(Stop::Cannot)?;
            Ok(vec![
                OP_CHANGE_NAME,
                byte(place as i64)?,
                byte(which as i64 + 1)?,
            ])
        }
        ENTER_HERO_NAME => {
            // OP_ENTER_NAME: the actor's place among the ones the player
            // names, and whether the name they have goes in already typed.
            // `[actor, page, default]`; the page is the keyboard it opens
            // on, and the ROM has only the letters.
            let actor = *p.first().ok_or(Stop::Cannot)?;
            let Some(place) = ctx.indices.typed.iter().position(|&a| a == actor) else {
                ctx.lose(
                    cmd,
                    "name-of-nobody",
                    format!("the player names actor {actor}, who does not exist: nothing opens"),
                );
                return Ok(vec![]);
            };
            if q(1) != 0 {
                ctx.lose(
                    cmd,
                    "name-symbols-missing",
                    "the name screen opens on its letters: it has no page of symbols",
                );
            }
            Ok(vec![
                OP_ENTER_NAME,
                byte(place as i64)?,
                u8::from(q(2) != 0),
            ])
        }
        // `ChangeMapTileset` (11710): the map drawn, from here on and until
        // the next teleport, with another ChipSet —its graphics, its
        // passability and its animated tiles—, the same cells. RPG_RT's
        // `Game_Map::SetChipset`; 0 is the map's own.
        //
        // The converter makes each ChipSet a map's own pages ask for into a
        // variant of the map over the same grid —`MapEvents::tilesets`, its
        // own first—, and this swaps one in by its place there. See
        // `tileset_change` in the runtime's `tileset.s`.
        //
        // Any other is dropped, and the page runs: one in a common event,
        // which knows no map; one after a `Teleport`, whose map is another;
        // and one on a map the converter could not make the variant of. Until
        // 2026-10-16 the page was left out whole, and on Frozen World's map 9
        // that page is the intro, so the game stopped there. taro's, from
        // 2026-10-15: a command not done yet degrades, noted, instead of
        // taking its page with it. What that loses: the map keeps the ChipSet
        // it was converted with, its graphics and its passability.
        //
        // OP_CHANGE_TILESET: the variant (byte, 0 the map's own).
        CHANGE_MAP_TILESET => {
            let asked = cmd.p(0).unwrap_or(0);
            let variant = map_events
                .filter(|m| !m.jumped)
                .and_then(|m| {
                    let own = *m.tilesets.first()?;
                    let asked = if asked == 0 { own } else { asked as i32 };
                    m.tilesets.iter().position(|&c| c == asked)
                })
                .and_then(|k| u8::try_from(k).ok());
            if let Some(variant) = variant {
                return Ok(vec![OP_CHANGE_TILESET, variant]);
            }
            ctx.lose(
                cmd,
                "tileset-not-changed",
                if asked == 0 {
                    "the map's own tileset is not put back: it keeps the one it was converted with".to_string()
                } else {
                    format!("the map keeps the tileset it was converted with instead of changing to tileset {asked}")
                },
            );
            Ok(vec![])
        }
        CHANGE_HERO_TITLE => {
            ctx.lose(
                cmd,
                "hero-title-not-changed",
                format!(
                    "actor {}'s title is not changed to {:?}",
                    p.first().unwrap_or(&0),
                    cmd.string
                ),
            );
            Ok(vec![])
        }
        // A movie the cartridge plays is `OP_MOVIE`, from the MSU-1: see
        // `movie.s` in the runtime. Its place and size on the screen, the
        // command's parameters, are not read: the picture goes in the
        // middle, at the size the project says. See
        // `divergences/a-movie-plays-in-the-middle-at-the-size-that-fits.md`
        // in the book.
        //
        // One it does not —the project asks for no movies, or the game does
        // not ship the file— is skipped: the page goes on as if it had ended
        // at once. Until 2026-12-21 its page was left out whole, and with it
        // whatever the page did after: a game's storybook was what opened its
        // room's door, and the player was shut in.
        PLAY_MOVIE => {
            let name = cmd.string.to_lowercase();
            if let Some(place) = ctx.indices.movies.iter().position(|m| *m == name) {
                return Ok(vec![OP_MOVIE, byte(place as i64)?]);
            }
            ctx.lose(
                cmd,
                "movie-not-played",
                format!("the movie {:?} is not played", cmd.string),
            );
            Ok(vec![])
        }
        // Only the message window changes: see
        // `divergences/what-changesystemgraphics-does-not-model.md` in the book.
        CHANGE_SYSTEM_GRAPHICS if cmd.string.starts_with(FRAME_PREFIX) => change_system(ctx, cmd),
        CHANGE_SYSTEM_GRAPHICS => {
            ctx.lose(
                cmd,
                "system-graphics-window-only",
                format!("only the message window takes System {:?}; the other screens keep the starting one", cmd.string),
            );
            change_system(ctx, cmd)
        }
        ERASE_SCREEN | SHOW_SCREEN => {
            // `EraseScreen` (11010) and `ShowScreen` (11020): the screen to
            // black and left there until the show, with the game frozen while
            // each transition lasts —EasyRPG's `AsyncOp::MakeEraseScreen`—.
            // `[transition]`: -1 the teleport's —which the ROM resolves when
            // it runs, because `ChangeScreenTransitions` changes it on the
            // fly—, and otherwise an index into the same table as
            // `ChangeScreenTransitions`, and it goes the same way: the
            // mosaic (17) is the mosaic, the cut (19) and anything past it
            // —"none" in EasyRPG, which RPG_RT does as a pause and black when
            // erasing and as nothing when showing— are the cut, and the rest
            // is the fade, which is what taro decided for the ones the
            // console does not do. Desert Nightmare asks for the fade, El
            // Dorado for the teleport's, and Vampires Dawn for the mosaic
            // too.
            //
            // What the ROM does with them is in `teleport_transition.s`:
            // the teleport's fade cut in half, and a teleport with the screen
            // erased loads in the black without showing it, as
            // `Scene_Map::FinishPendingTeleport2` does. A troop page never
            // gets here: `TROOP_COMMANDS` does not have them, and in battle
            // EasyRPG ignores them too.
            if n < 1 {
                return cannot();
            }
            let rm2k = q(0);
            // Here "none" erasing is RPG_RT's pause and black, which the cut
            // is: only the ones that become the fade are said.
            if rm2k > 0 && rm2k != RM2K_TRANSITION_MOSAIC && rm2k < RM2K_CUT_TRANSITIONS[0] {
                transition_loss(ctx, cmd, rm2k, cmd.code == ERASE_SCREEN);
            }
            let kind = if rm2k < 0 {
                TRANSITION_TELEPORTS
            } else if rm2k >= RM2K_CUT_TRANSITIONS[0] {
                TRANSITION_CUT
            } else if rm2k == RM2K_TRANSITION_MOSAIC {
                TRANSITION_MOSAIC
            } else {
                TRANSITION_FADE
            };
            let op = if cmd.code == ERASE_SCREEN {
                OP_ERASE_SCREEN
            } else {
                OP_SHOW_SCREEN
            };
            Ok(vec![op, kind])
        }
        // `ChangeFaceGraphic` (10130): [index, right, flipped] and the
        // FaceSet's name, empty to clear the face —`CommandChangeFaceGraphic`,
        // easyrpg—. OP_FACE: the face's place among the game's, which the
        // converter draws in that order, or $FFFF for none; and the side.
        // The flip is baked into the face the converter draws, so a flipped
        // face is another entry. Until 2026-10-15 it was a debt that
        // compiled to nothing: see `tasks/draw-the-faces.md` in
        // the-advocate-work.
        CHANGE_FACE_GRAPHIC => {
            if cmd.string.is_empty() {
                ctx.face = Some(false);
                return Ok(vec![OP_FACE, 0xFF, 0xFF, 0]);
            }
            let wanted = crate::indices::command_faces(std::slice::from_ref(cmd));
            let Some(face) = wanted.first() else {
                return cannot();
            };
            // Every face of the game is in the indices: one that is not is
            // a test page's that `prepare` did not see, and that is a bug
            // of ours and not of the game.
            let Some(at) = ctx.indices.faces.iter().position(|f| f == face) else {
                return Err(Stop::Fatal(Bad::new(format!(
                    "face {face:?} is not among the game's {} faces",
                    ctx.indices.faces.len()
                ))));
            };
            ctx.face = Some(true);
            let mut out = vec![OP_FACE];
            out.extend(usize_word(at)?);
            out.push(if n > 1 && q(1) != 0 { 1 } else { 0 });
            Ok(out)
        }
        // `ChangeActorFace` (10640): [actor, index] and the FaceSet's name,
        // the actor's face in the menu and the slot screen from here on
        // —`CommandChangeActorFace`, easyrpg, which sets the actor's
        // `face_name` and `face_id`—. OP_ACTOR_FACE: the actor's place among
        // the ones some `ChangeActorFace` changes and which of the game's
        // faces it takes, from one —zero is the database's—. The face is a
        // literal of the command, so the indices already hold it: see
        // [`crate::indices::actor_faces`]. Until 2026-12-14 it compiled to
        // nothing, a debt from when the menu baked each actor's face into
        // its bank: see `tasks/changeactorface-is-not-compiled.md` in
        // the-advocate-work.
        CHANGE_ACTOR_FACE => {
            let actor = *p.first().ok_or(Stop::Cannot)?;
            let index = if n > 1 { q(1) } else { 0 };
            let place = ctx
                .indices
                .refaced_actors()
                .iter()
                .position(|&a| a == actor)
                .ok_or(Stop::Cannot)?;
            let which = ctx
                .indices
                .actor_faces
                .iter()
                .position(|(a, f, i)| *a == actor && *f == cmd.string && i64::from(*i) == index)
                .ok_or(Stop::Cannot)?;
            Ok(vec![
                OP_ACTOR_FACE,
                byte(place as i64)?,
                byte(which as i64 + 1)?,
            ])
        }
        CHANGE_MONSTER_CONDITION => {
            // `ChangeMonsterCondition` (13130) —[place, remove, condition]—,
            // which only exists in battle: `Game_Interpreter_Battle` gives the
            // enemy at that place of the troop the condition, or takes it
            // away, with `AddState` and `RemoveState`. The battle keeps them
            // since 2026-10-12 —`tasks/battle-conditions-for-real.md`—: see
            // `battle_states.s` in the runtime, which says what of a
            // condition it does.
            //
            // OP_MONSTER_STATE: place (byte), remove (byte), condition
            // (byte, its LDB number). **Taking the dead one away does not
            // compile**: it revives the enemy with 1 HP, and the scene does
            // not draw again one it already erased. No game asks for it.
            if n < 3 || !(0..256).contains(&q(0)) || !(1..256).contains(&q(2)) {
                return cannot();
            }
            let remove = q(1) != 0;
            if remove && q(2) == DEATH_STATE {
                return cannot();
            }
            Ok(vec![
                OP_MONSTER_STATE,
                q(0) as u8,
                u8::from(remove),
                q(2) as u8,
            ])
        }
        // `TerminateBattle` (13410): the page and the battle end, with no
        // victory —EasyRPG's `AsyncOp::MakeTerminateBattle(Abort)`—. It only
        // arrives from a troop page —see `TROOP_COMMANDS`— and the ROM does
        // nothing with it outside a battle, as EasyRPG's map interpreter.
        TERMINATE_BATTLE => Ok(vec![OP_BATTLE_ABORT]),
        // RPG Maker 2003's `ForceFlee` (1006): the party escapes, and the
        // escape cannot fail —EasyRPG's `force_flee_enabled`—. Only the
        // party's, p[0] == 0: an enemy fleeing (1, 2) has no stand-in in the
        // 2000 battle, and `runs_in_battle` keeps those out. p[2] says to
        // check the battle's formation first (pincers); the formations do not
        // exist here, so the check always passes, as in a normal formation.
        // It only arrives from a troop page, like `TerminateBattle`.
        FORCE_FLEE => {
            if n < 1 || q(0) != 0 {
                return cannot();
            }
            Ok(vec![OP_BATTLE_FLEE])
        }
        CHANGE_ENCOUNTER_STEPS => {
            // `ChangeEncounterSteps` (11740): every how many steps there is a
            // random encounter. Nineteen occurrences on nine maps, and
            // thirteen of them set it to **zero**, which in RM2k is turning
            // them off. Until 2026-09-27 it was left out because "there are no
            // random encounters"; there are since 2026-09-13 —see
            // `runtime/encounters.s`— and Dalia's trip to Tasgarde asked
            // for it, the automatic `DaliaGoingToTasgarde` on map 66, which
            // turns them off before forcing the hero's route.
            //
            // The `1 / steps` and the rows' seven thresholds, from
            // `rm2k-snes-battle`, as for the map's registry, so a change of
            // steps changes the chance and the rows together. It lasts until
            // the next map load: the ROM sets the map's again, which is what
            // RM2k does.
            if n == 0 {
                return cannot();
            }
            let steps = q(0).max(0);
            if steps > encounters::STEPS_MAX {
                return cannot();
            }
            let mut out = vec![OP_ENCOUNTER_STEPS];
            out.extend(word(encounters::base(steps))?);
            for t in encounters::rate_thresholds(steps) {
                out.extend(word(t)?);
            }
            out.extend(word(0xFFFF)?);
            Ok(out)
        }
        // `Comment` and its extra lines: the author's notes in the editor,
        // which RM2k skips when running the page. EasyRPG's `CommandComment`
        // only does something with the DynRPG and Destiny patches —comments
        // starting with `@` or `$`—, and none of the game's 23 starts like
        // that. It is not debt: in RM2k it does nothing either. Map 64's
        // farewell asked for it, whose only command that did not compile was
        // the "LYS" note the author left after the `Teleport` to the world.
        //
        // Except RPG Maker 2000 PLUS's `ShowWindow`, a comment that starts
        // with `@window`: see [`crate::windows`] and [`compile_window`].
        COMMENT => compile_window(ctx, cmd, extra),
        COMMENT_2 => Ok(vec![]),
        // `EraseEvent` **after the page jumped to another map** does
        // nothing: the jump put 0 in the event id of every frame of the
        // interpreter's stack —`Game_Interpreter_Map::OnMapChange`— and
        // `CommandEraseEvent` with 0 returns without erasing anyone. It is the
        // one of map 311, the clearing in Tangle Forest, which teleports to
        // 312 and erases itself there. **And in a common event**, whose
        // frame has no event either —`GetThisEventId` is 0—: without a map
        // (a shared body) and pasted into a map's page alike.
        ERASE_EVENT if map_events.is_none_or(|m| m.jumped || m.in_common) => Ok(vec![]),
        // Before the jump, in the page of an event, it erases it until the
        // map is loaded again: see `op_erase_event` in the runtime. A jump to
        // **the same map** is not a jump here —map 150's, where Sern starts
        // the quarry's work— and the erase after it is the real one.
        ERASE_EVENT => {
            let target = map_events.and_then(|m| m.route_target(ROUTE_THIS_EVENT));
            match target {
                Some(t) => Ok(vec![OP_ERASE_EVENT, byte(t as i64)?]),
                None => cannot(),
            }
        }
        CONTROL_SWITCHES => {
            // OP_SWITCH: id (word), value (byte)
            if n < 4 || !(q(0) == SWITCH_SINGLE || q(0) == SWITCH_RANGE) {
                // By variable: it needs variables.
                return cannot();
            }
            if q(3) == SWITCH_TOGGLE {
                // `compile_toggle` builds it from the page's loop, which is
                // the one that knows `length`; here it would only arrive from
                // another path —the fused cells'—, which no toggle of the game
                // takes.
                return cannot();
            }
            // A range is one OP_SWITCH_RANGE however long, since
            // 2026-12-15: until then one OP_SWITCH per switch, up to
            // MAX_RANGE, and Ib's "Inherited Reset", which turns 1 to 465
            // off, was left out. A reversed one is nothing: RM2k's
            // `SetRange` loops over none.
            let (first, last) = if q(0) == SWITCH_SINGLE {
                (q(1), q(1))
            } else {
                (q(1), q(2))
            };
            if last < first {
                return Ok(vec![]);
            }
            // Until 2026-10-15 this was not checked, and a switch past the
            // ROM's 1024 wrote past the table: see `Indices::switch_top`.
            if !ctx.indices.holds_switch(first) || !ctx.indices.holds_switch(last) {
                return cannot();
            }
            let value = if q(3) == SWITCH_ON { 1 } else { 0 };
            Ok(if first == last {
                [vec![OP_SWITCH], word(first)?.to_vec(), vec![value]].concat()
            } else {
                [
                    vec![OP_SWITCH_RANGE],
                    word(first)?.to_vec(),
                    word(last)?.to_vec(),
                    vec![value],
                ]
                .concat()
            })
        }
        TELEPORT => {
            // OP_TELEPORT: map (word), x (word), y (word). The map used to go
            // in a byte and that put a ceiling of 256 maps **on the format**:
            // the game has 328. Today it does not matter —the demos carry
            // 29— but it was a written ceiling, and removing it while it is
            // still cheap is cheaper than removing it the day a demo goes
            // over.
            if n < 3 {
                return cannot();
            }
            let Some(dest) = (ctx.map_index)(q(0)) else {
                // The map did not get into the ROM: a box says so instead of
                // jumping anywhere, and the page goes on on this map. The
                // converter warns about it per map.
                let box_ = compile_missing_teleport(ctx, q(0))?;
                ctx.lose(
                    cmd,
                    "teleport-to-missing-map",
                    format!("map {} is not in the cartridge: a message box says so and the page goes on here", q(0)),
                );
                return Ok(box_);
            };
            if let Some(songs) = ctx.songs.as_deref_mut() {
                songs.dest(dest);
            }
            let mut out = match teleport_facing(&cmd.parameters) {
                Some(direction) => vec![OP_TELEPORT_FACING, direction],
                None => vec![OP_TELEPORT],
            };
            out.extend(usize_word(dest)?);
            out.extend(word(q(1))?);
            out.extend(word(q(2))?);
            // The tail, once the page is whole: see `teleport_tails`.
            out.push(0);
            Ok(out)
        }
        // The hero's location into three variables, and the jump to whatever
        // they say: the plant's breaking floors, and the way back from the
        // tutorials.
        //
        // OP_LOCATION: mode (byte), and the slots of the map, x and y (a word
        // each). `MemorizeLocation` and `RecallToLocation` are the same
        // opcode because they are the same location read or written: bit 0
        // of the mode says which —`PLACE_JUMP`—, and when memorizing, which
        // is what writes the three variables, bits 7, 6 and 5 are the
        // VAR_REFRESH of each of those writes. **The map
        // in the variable is the RM2k id**, which is what any other page
        // reads and writes; the ROM translates it with `map_rm2k`. They
        // unlock 55 pages of Lashe City's milestone 3 —the plant's floors, 28
        // on 60 and 26 on 62, and the droid tutorial— and they are what holds
        // back the most pages in the whole game.
        MEMORIZE_LOCATION => {
            if n < 3 {
                return cannot();
            }
            let mut mode = 0u8;
            for (bit, &number) in PLACE_REFRESHES.iter().zip(&p[..3]) {
                if refresh(number as i64, map_events, ctx.indices) != 0 {
                    mode |= bit;
                }
            }
            let mut out = vec![OP_LOCATION, mode];
            for &number in &p[..3] {
                out.extend(ctx.indices.variable_slot(number as i64)?.to_le_bytes());
            }
            Ok(out)
        }
        RECALL_TO_LOCATION => {
            if n < 3 {
                return cannot();
            }
            let mut out = vec![OP_LOCATION, PLACE_JUMP];
            for &number in &p[..3] {
                out.extend(ctx.indices.variable_slot(number as i64)?.to_le_bytes());
            }
            Ok(out)
        }
        MEMORIZE_BGM | PLAY_MEMORIZED_BGM => {
            // The song playing, noted down, and put back.
            //
            // OP_MEMORIZED_BGM: 0 remember the song that plays, 1 put it back.
            //
            // Without a song registry it is accepted and not done, like
            // `PlayBGM`.
            if ctx.songs.is_none() {
                ctx.lose(
                    cmd,
                    "bgm-not-played",
                    "the memorized song is not noted or put back: no song registry here",
                );
                return Ok(vec![]);
            }
            Ok(vec![
                OP_MEMORIZED_BGM,
                (cmd.code == PLAY_MEMORIZED_BGM) as u8,
            ])
        }
        CHANGE_PARTY_MEMBERS => {
            // OP_PARTY: operation (byte), actor (byte)
            if n < 3 || q(1) != PARTY_FIXED_ID {
                // The id comes from a variable.
                return cannot();
            }
            if !(q(0) == PARTY_ADD || q(0) == PARTY_REMOVE) || !(0..=255).contains(&q(2)) {
                return cannot();
            }
            Ok(vec![OP_PARTY, q(0) as u8, q(2) as u8])
        }
        // "Wait for the routes to finish". In RM2k it waits until **none** is
        // pending, neither the hero's nor any event's: it is
        // `Game_Map::IsAnyMovePending` in `Game_Interpreter::Update`, and not
        // a wait for the event that was just sent walking.
        //
        // OP_WAIT_ROUTES: no operands: the page does not continue until no
        // forced route is left running.
        PROCEED_WITH_MOVEMENT => Ok(vec![OP_WAIT_ROUTES]),
        // `HaltAllMovement`: all of the map's forced routes are abandoned at
        // once. It is `Game_Map::RemoveAllPendingMoves`, that is a
        // `CancelMoveRoute` on the hero and on each event, and what
        // cancelling means is written only once: it is **the same as what
        // happens when the route ends on its own** —whoever had a page route
        // of its own goes back to it, whoever did not stands still— and that
        // is why the ROM calls `resume_page`.
        //
        // What it **does not** touch, same as `CancelMoveRoute`: the step or
        // jump in progress are finished, and where each one faces stays where
        // the route left it.
        //
        // In the whole game there is **a single one** —map 11, the event that
        // rearranges the Lazer Teeth hideout when you are discovered— and
        // that is why it is worth it: without it that page does not compile
        // and the HQ cannot be played again after you get caught.
        //
        // OP_STOP_ROUTES: no operands
        HALT_ALL_MOVEMENT => Ok(vec![OP_STOP_ROUTES]),
        // `ChangePBG`, `Game_Map::Parallax::ChangeBG`: how the panorama
        // loops and scrolls on its own from now on, and which picture it
        // shows. Wally converts the map's panorama big enough for every way
        // the map's own pages make it loop, and, if it gives the panorama a
        // layer of its own or paints the map, the other pictures those pages
        // name too —
        // `MapEvents::panoramas`, in the order of the map's `pano_table`
        // records—: one of those is swapped in by its place there. Any other
        // —one the map could not fit, one in a common event, which knows no
        // map— keeps the picture there is, and only its scroll changes. In a
        // map that does not show its panorama the ROM does nothing. See
        // `pano_change` in `pano.s`.
        //
        // After a `Teleport` to another map the page goes on there, and the
        // panorama is that map's: it is numbered in its list, which carries
        // what the pages that jump to it name —see [`crate::landings`]—. Ib's
        // doors are that, 160 of them, and The Frozen World's encounters;
        // until 2026-12-18 they all kept the picture. Only where the page is
        // there for certain: see `MapEvents::sure`. Nor in a parallel page,
        // which does not go on there.
        //
        // OP_PANORAMA: loops (byte: bit 0 across, bit 1 down; and bit 2 in a
        // page that jumped there, see `pano_ask` in `pano.s`), what it
        // moves on its own each frame across and down (signed words, 1/32
        // px), which is RM2k's `scroll_amt` and 0 on an axis that does not
        // loop or scroll on its own, and the picture (byte: its record, $FF
        // the one there is).
        CHANGE_PBG => {
            if n < 6 {
                return cannot();
            }
            let step = |looped: bool, auto: bool, speed: i64| -> i16 {
                match (looped && auto, speed) {
                    (false, _) | (_, 0) => 0,
                    (_, s) if s < 0 => 1 << -s,
                    (_, s) => -(1i16 << s),
                }
            };
            let (lx, ly) = (q(0) != 0, q(1) != 0);
            if !(-8..=8).contains(&q(3)) || !(-8..=8).contains(&q(5)) {
                return cannot();
            }
            // The empty name keeps the picture: RM2k would take it away.
            let carried = map_events
                .filter(|m| (!m.jumped || m.sure) && !cmd.string.is_empty())
                .and_then(|m| {
                    // Its drawing with what the page left up, if the map
                    // carries one: without the pictures it erased and with
                    // the ones it put in another's place. The one that
                    // agrees in the most of them.
                    m.panoramas
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| {
                            !p.name.is_empty()
                                && p.name.eq_ignore_ascii_case(&cmd.string)
                                && p.without.iter().all(|&n| m.up.erased(n))
                                && p.instead.iter().all(|(&n, name)| m.up.shown(n, name))
                        })
                        .min_by_key(|(k, p)| {
                            (std::cmp::Reverse(p.without.len() + p.instead.len()), *k)
                        })
                        .map(|(k, _)| k)
                })
                .and_then(|k| u8::try_from(k).ok().filter(|&k| k != KEEP_PANORAMA));
            let theirs = map_events.and_then(|m| ctx.game.panorama(m.map_id));
            if carried.is_none()
                && !cmd.string.is_empty()
                && theirs.as_deref() != Some(cmd.string.as_str())
            {
                ctx.lose(
                    cmd,
                    crate::losses::PANORAMA_NOT_CHANGED,
                    format!(
                        "the panorama stays the map's instead of {:?}; its scroll does change",
                        cmd.string
                    ),
                );
            }
            let landed = carried.is_some() && map_events.is_some_and(|m| m.jumped);
            let loops = u8::from(lx) | (u8::from(ly) << 1) | (u8::from(landed) << 2);
            let mut out = vec![OP_PANORAMA, loops];
            out.extend(step(lx, q(2) != 0, q(3)).to_le_bytes());
            out.extend(step(ly, q(4) != 0, q(5)).to_le_bytes());
            out.push(carried.unwrap_or(KEEP_PANORAMA));
            Ok(out)
        }
        FLASH_SPRITE => {
            // A flash on a character: `Game_Character::Flash`. The parameters
            // are whom, r, g and b from 0 to 31, the power, how many **tenths
            // of a second** it lasts, and whether the page waits for it to
            // finish.
            //
            // The tenths are not a detail: `CommandFlashSprite` does
            // `event->Flash(r, g, b, p, tenths * DEFAULT_FPS / 10)` and, if it
            // waits, `SetupWait(tenths)`, which is the same wait as the Wait
            // command. So the time comes for free: it is an OP_DELAY after
            // it.
            //
            // OP_FLASH: target (byte), r, g, b, power (a byte each, 0 to 31)
            // and how many frames it lasts (byte)
            if n < 7 {
                return cannot();
            }
            // **A flash on an event that shares a palette is emitted
            // anyway.** On the console the flash is a CGRAM tint
            // —`paint_flash` uploads the whole row— so two events with the
            // same graphic flash together. Until 2026-09-13 that cut the
            // page, and the cut cost **51 pages**, measured, and one of them
            // is map 20's `EV0027`: the Bum cutscene that turns on the Rat
            // Tracks B2 event. Without it the player shows up invisible and
            // the game cannot continue.
            //
            // What is left is a declared divergence from RM2k, which flashes
            // the image of a single sprite, and it is in
            // `divergences/a-flash-on-someone-elses-palette.md` in the book.
            // An event the map does not have is nobody, and the flash is
            // skipped, its wait too: `CommandFlashSprite` flashes and waits
            // only `if (event != NULL)`. Vampires Dawn flashes "this event"
            // after a jump to another map —map 253's event 11 and its
            // copies—, which since 2026-12-15 is nobody there.
            if let Some(whom) = nobody(ctx, q(0), map_events) {
                ctx.lose(
                    cmd,
                    "flash-skipped",
                    format!(
                        "{whom} {}, and its flash is skipped",
                        absence(q(0), map_events)
                    ),
                );
                return Ok(vec![]);
            }
            let target = target_of(q(0), map_events)?;
            if p[1..5].iter().any(|&v| !(0..=31).contains(&v)) {
                return cannot();
            }
            let frames = q(5) * FRAMES_PER_TENTH;
            if frames <= 0 {
                return cannot();
            }
            // The console counts a flash's frames in a byte, and divides by
            // them with the hardware's eight-bit divisor: see `one_flash`.
            // A longer one fades out in 255 frames instead, which is the
            // same flash going out sooner; the page's wait, if it waits, is
            // still the whole time. Sunset over Imdahl flashes the hero for
            // six seconds —360 frames— on thirteen pages, the statue's
            // among them, and until 2026-10-16 that left them out and the
            // game stuck on its first square.
            let shown = if frames > 255 {
                ctx.lose(
                    cmd,
                    "flash-shortened",
                    format!("a flash of {frames} frames fades out in 255"),
                );
                255
            } else {
                frames
            };
            // The hero's is the converter's to look at: whom he shares a
            // palette with depends on the party.
            if let Some(me) = map_events.filter(|_| target != 0) {
                let who = if q(0) == ROUTE_THIS_EVENT {
                    me.owner
                } else {
                    Some(p[0])
                };
                if me.shares_graphic(who) {
                    ctx.lose(
                        cmd,
                        "flash-shared-palette",
                        "the events drawn with the same graphic flash with it: they share its palette",
                    );
                }
            }
            let mut out = vec![
                OP_FLASH,
                target,
                p[1] as u8,
                p[2] as u8,
                p[3] as u8,
                p[4] as u8,
                shown as u8,
            ];
            if q(6) != 0 {
                // Waiting is exactly the Wait command: `SetupWait(tenths)`,
                // that is the same tenths times FRAMES_PER_TENTH.
                out.push(OP_DELAY);
                out.extend(word(frames)?);
            }
            Ok(out)
        }
        CONTROL_VARS => {
            // RM2k's variables are **sixteen-bit signed** here: RM2k carries
            // them at 32 and caps them at ±999999, but none of the game's goes
            // past a few hundred —timer seconds, a random 0 to 100,
            // counters—. What does not fit in the word does not compile, which
            // is more honest than truncating. The bytecode talks in slots:
            // see `variables` in [`crate::indices`].
            //
            // OP_VAR: slot (word), operation (byte), kind (byte), a (word),
            // b (word)
            //
            // `[how it is chosen, from, to, operation, operand kind, a, b]`.
            // One variable, or a range of them, since 2026-12-15: Ib's
            // "Inherited Reset" puts 1 to 91 at zero. A range is
            // OP_VAR_RANGE: the last slot and then OP_VAR's operands with
            // the first one's, and the console works the operand out again
            // for each variable, as `Game_Variables::WriteRange` does —a
            // random number per variable, and a variable in the range read
            // anew past itself—. The range's slots are consecutive: every
            // variable in it has one, in order, see `variables` in
            // [`crate::indices`]. A reversed range is nothing, as RM2k's
            // loop runs over none.
            //
            // **Six parameters are enough for an operand that reads one**:
            // RM2k's editor writes seven always, but easyrpg's
            // `CommandControlVariables` reads `parameters[6]` only for the
            // operands that have a second number —random, item, actor,
            // character—, so a constant, a variable or "other" with six runs
            // there, and a dump written by hand or by another tool has them.
            // Until 2026-12-15 the page was left out for it.
            let reads_b = matches!(
                p.get(4).map(|&k| k as i64),
                Some(VAR_RANDOM | VAR_ITEM | VAR_ACTOR | VAR_CHARACTER)
            );
            if n < 6 || (n < 7 && reads_b) {
                return cannot();
            }
            let q = |i: usize| -> i64 { p.get(i).map_or(0, |&v| v as i64) };
            // `V[V[n]]`, `[2, n, ...]`: OP_VAR_AT with `n`'s slot, and the
            // console turns the number it holds into a slot —`var_slot_of`—,
            // since 2026-12-15. A number no page of the game names has no
            // slot, and the write is lost where RM2k would keep it: the
            // variables a game reaches so are almost always named somewhere
            // else too. The Longing Ribbon keeps its battles' bookkeeping in
            // blocks of variables with the pointer in variable 13.
            let pointed = q(0) == VAR_POINTER;
            let (first, last) = match q(0) {
                VAR_ONE | VAR_POINTER => (q(1), q(1)),
                VAR_RANGE => (q(1), q(2)),
                _ => return cannot(),
            };
            if last < first {
                return Ok(vec![]);
            }
            let slot = ctx.indices.variable_slot(first)?;
            let last_slot = ctx.indices.variable_slot(last)?;
            if usize::from(last_slot) - usize::from(slot) != (last - first) as usize {
                return Err(Stop::Fatal(Bad::new(format!(
                    "variables {first} to {last} are not in consecutive slots"
                ))));
            }
            let refresh = if pointed {
                refresh_any(map_events, ctx.indices)
            } else {
                (first..=last)
                    .map(|v| refresh(v, map_events, ctx.indices))
                    .max()
                    .unwrap_or(0)
            };
            // An OP_VAR's operands, as OP_VAR, OP_VAR_AT or a range's.
            let emit = |operands: Vec<u8>| -> Vec<u8> {
                if pointed {
                    [vec![OP_VAR_AT], operands].concat()
                } else if first == last {
                    [vec![OP_VAR], operands].concat()
                } else {
                    let [lo, hi] = last_slot.to_le_bytes();
                    [vec![OP_VAR_RANGE, lo, hi], operands].concat()
                }
            };
            if !(VAR_SET..=VAR_MODULO).contains(&q(3)) {
                return cannot();
            }
            let mut operation = q(3);
            let operand_kind = q(4);
            let (mut a, mut b) = (q(5), q(6));
            if operand_kind == VAR_CONSTANT
                && matches!(operation, VAR_DIVIDE | VAR_MODULO)
                && !(-0x8000..=0x7FFF).contains(&a)
            {
                // Dividing or taking the modulo by a constant past the word
                // is exact for a word: RPG_RT's `/` and `%` are C's —easyrpg's
                // `VarDiv` and `VarMod`—, which truncate toward zero and give
                // the remainder the dividend's sign, so past 32768 the
                // quotient is 0, a set, and the remainder the variable
                // itself, an add of 0 that still refreshes the pages like
                // the modulo did. 32768 itself is not past every word:
                // -32768 % 32768 is 0, which the modulo by -32768 gives
                // too, and -32768 / 32768 is -1, which no single operation
                // says, so that one does not compile. Zounds splits its
                // money in digits with `mod 100000` and `/ 100000`, which
                // in RM2k's 32 bits mean something and here, with the
                // variables saturated at the word, no longer do.
                if a.abs() > 0x8000 {
                    (operation, a) = if operation == VAR_DIVIDE {
                        (VAR_SET, 0)
                    } else {
                        (VAR_ADD, 0)
                    };
                } else if operation == VAR_MODULO {
                    a = -0x8000;
                }
            }
            if operand_kind == VAR_CONSTANT {
                // Setting one past the word saturates at its edge: what does
                // that, common event 45 of the game this was built for, sets
                // six variables to 999999 as "no cell", and they are only
                // compared for equality against cells, which never reach the
                // ceiling. Adding or subtracting past it still does not
                // compile, because the ROM's sum wraps around; nor does
                // multiplying, dividing or taking the modulo by one, which
                // only the edges of the word would tell apart. The divergence
                // is the book's `divergences/variables-saturate-at-16-bits.md`.
                if operation == VAR_SET {
                    a = a.clamp(-0x8000, 0x7FFF);
                    if a != q(5) && q(3) == VAR_SET {
                        ctx.lose(
                            cmd,
                            "variable-saturated",
                            format!(
                                "variable {} is set to {a} instead of {}: the word saturates",
                                q(1),
                                q(5)
                            ),
                        );
                    }
                }
                if !(-0x8000..=0x7FFF).contains(&a) {
                    return cannot();
                }
                b = 0;
            } else if operand_kind == VAR_VARIABLE || operand_kind == VAR_POINTED {
                // `V[a]`, or `V[V[a]]`: `a`'s slot either way, and the
                // console looks the second up —`var_slot_of`—, 0 if no page
                // names it.
                a = ctx.indices.variable_slot(a)? as i64;
                b = 0;
            } else if operand_kind == VAR_RANDOM {
                // Any range in the word, with its ends swapped if reversed:
                // `ControlVariables::Random` is `GetRandomNumber(min, max)`.
                // The ROM does the modulo in sixteen bits —see `var_random`—.
                if a > b {
                    (a, b) = (b, a);
                }
                if !(-0x8000 <= a && b <= 0x7FFF) {
                    return cannot();
                }
            } else if operand_kind == VAR_ITEM {
                // The party's count of an item, by its RM2k number, which is
                // what indexes `FAR_ITEMS`. The inventory only carries 1 to
                // the last item, as `ChangeItems` only compiles those; the
                // equipment is words, so any number fits, and 0 counts the
                // empty slots, an RPG_RT quirk easyrpg keeps
                // (`Game_Actor::GetItemCount`).
                let held = 1..ctx.game.items_n;
                let equipped = 0..=0x1FFF;
                if !(b == 0 && held.contains(&a)
                    || b == ITEM_COUNT_EQUIPPED && equipped.contains(&a))
                {
                    return cannot();
                }
            } else if operand_kind == VAR_OTHER {
                if !(OTHER_GOLD..=OTHER_ESCAPES).contains(&a) {
                    return cannot();
                }
                b = 0;
            } else if operand_kind == VAR_ACTOR {
                // An actor's data: `a` the actor and `b` which one, with the
                // numbers of `ControlVariables::Actor`. The HP, the SP and
                // their maximums are the saved game's —in battle, the
                // battle's, see `ba_sync_out`—; the level and the experience
                // are its `FAR_EXP` slot's, and an actor who never fights has
                // no slot and answers its database level and zero
                // experience; the four parameters are the level's plus the
                // equipment's, `GetAtk` and its siblings; the equipment is
                // `FAR_EQUIPMENT`. See `actor_stat` in runtime/level.s and
                // `actor_stat_other` in runtime/actor_stats.s.
                //
                // Until 2026-10-16 only 2 to 5 compiled, which is what A
                // Blurred Line asks for; Zounds reads the level and the
                // experience of its hero every frame, and Vampires Dawn the
                // level and the spirit.
                if !(ACTOR_STAT_LEVEL..=ACTOR_STAT_ACCESSORY).contains(&b)
                    || !(1..=0xFF).contains(&a)
                    || !ctx.game.actors.contains_key(&(a as i32))
                {
                    return cannot();
                }
                if b == ACTOR_STAT_EXP {
                    // RM2k's experience reaches 999999 and the variable is a
                    // word: the ROM saturates it at 32767, like a constant
                    // past the word. It is noted because it is silent at
                    // run time, and a game that compares the experience
                    // against the next level's would see it stuck there.
                    ctx.lose(
                        cmd,
                        "variable-saturated",
                        format!(
                            "variable {} takes actor {a}'s experience saturated at 32767: the word",
                            q(1)
                        ),
                    );
                }
            } else if operand_kind == VAR_ENEMY {
                if !(0..BATTLE_ENEMIES_MAX).contains(&a) || !(0..=ENEMY_STAT_AGILITY).contains(&b) {
                    return cannot();
                }
            } else if operand_kind == VAR_CHARACTER {
                // A character's cell. `a` becomes the same target byte
                // OP_ROUTE carries —0 the hero, the event's index plus one—
                // and not the RM2k id: the bytecode never sees an id again,
                // which is what `MapEvents` exists to guarantee. `b` is which
                // coordinate.
                if !matches!(
                    b,
                    CHARACTER_MAP
                        | CHARACTER_X
                        | CHARACTER_Y
                        | CHARACTER_SCREEN_X
                        | CHARACTER_SCREEN_Y
                ) {
                    return cannot();
                }
                // An event that is not there gives 0, whatever is asked of
                // it: `ControlVariables::Event` of nobody. The ROM is spared
                // the class here too.
                let absent = not_there(ctx, a, map_events);
                if let Some(whom) = &absent {
                    ctx.lose(
                        cmd,
                        "position-of-nobody",
                        format!("{whom} {}, and its place reads 0", absence(a, map_events)),
                    );
                }
                if (b == CHARACTER_MAP && a != ROUTE_HERO) || absent.is_some() {
                    // An event's map is RPG_RT 2000's 0, whichever event:
                    // see VAR_CHARACTER. The ROM is spared the class.
                    let [lo, hi] = slot.to_le_bytes();
                    return Ok(emit(vec![
                        lo,
                        hi,
                        byte(operation | refresh)?,
                        VAR_CONSTANT as u8,
                        0,
                        0,
                        0,
                        0,
                    ]));
                }
                // Not checked as a byte: it goes as a word.
                a = if a == ROUTE_HERO {
                    0
                } else {
                    let Some(me) = map_events else {
                        return cannot();
                    };
                    match me.route_target(a) {
                        Some(t) => t as i64,
                        None => return cannot(),
                    }
                };
            } else {
                return cannot();
            }
            let [lo, hi] = slot.to_le_bytes();
            Ok(emit(vec![
                lo,
                hi,
                byte(operation | refresh)?,
                byte(operand_kind)?,
                (a & 0xFF) as u8,
                ((a >> 8) & 0xFF) as u8,
                (b & 0xFF) as u8,
                // Masked, not checked: a random's `b` can be negative, and
                // every class has already bounded its own.
                ((b >> 8) & 0xFF) as u8,
            ]))
        }
        TIMER_OPERATION => {
            // The timer. The whole operation is done —set, start and stop— and
            // the seconds can come from a variable: it is the fourth
            // operation, `TIMER_SET_VAR`, with the slot in the operand.
            //
            // OP_TIMER: operation (byte), seconds (word), visible (byte). The
            // five bytes are fixed even though each operation uses two: that
            // way the interpreter skips it without looking at which one it is,
            // which is what the converter's `walk_code` does.
            if n < 5 {
                return cannot();
            }
            if q(0) == TIMER_SET {
                if q(1) != TIMER_FIXED_SECONDS {
                    let slot = ctx.indices.variable_slot(q(2))?;
                    let [lo, hi] = slot.to_le_bytes();
                    return Ok(vec![OP_TIMER, TIMER_SET_VAR as u8, lo, hi, 0]);
                }
                // The ROM counts the frames in sixteen bits, so the cap is not
                // the operand's but the count's. It is eighteen minutes, and
                // the game's longest timer is ten.
                if !(0..=0xFFFF).contains(&(q(2) * FRAMES_PER_SECOND + TIMER_EXTRA_FRAMES)) {
                    return cannot();
                }
                let mut out = vec![OP_TIMER, TIMER_SET as u8];
                out.extend(word(q(2))?);
                out.push(0);
                return Ok(out);
            }
            if q(0) == TIMER_START || q(0) == TIMER_STOP {
                // The fifth parameter is "also in battle", and here there are
                // no battles: it is compiled anyway and ignored, like the rest
                // of what belongs to combat.
                if q(0) == TIMER_START && q(4) != 0 {
                    ctx.lose(
                        cmd,
                        "timer-battle-flag-dropped",
                        "the timer's \"also in battle\" is dropped",
                    );
                }
                return Ok(vec![
                    OP_TIMER,
                    q(0) as u8,
                    0,
                    0,
                    if q(3) != 0 { 1 } else { 0 },
                ]);
            }
            cannot()
        }
        MOVE_EVENT => compile_route(ctx, cmd, map_events),
        CHANGE_EVENT_LOCATION => {
            // Placing an event on a cell. It is `CommandChangeEventLocation`:
            // `MoveTo`, which sets the cell and leaves the step at zero, and
            // nothing else but RM2k3's facing, below. ABL's opening cutscene
            // uses it six times to bring Core, Manta and the droid into the
            // scene.
            //
            // OP_PLACE: target (byte, as in OP_ROUTE: the event's index plus
            // one), x (word), y (word). Places the event on the cell and cuts
            // the step in progress; it does not touch its route nor where it
            // faces, which is what `MoveTo` does.
            if n < 4 || !(q(1) == PLACE_CONSTANT || q(1) == PLACE_BY_VARIABLE) {
                return cannot();
            }
            // Nobody moves the hero this way in the game —that is what
            // Teleport is for— and without the map there is no way to
            // translate the id.
            if q(0) == ROUTE_HERO {
                return cannot();
            }
            // Nor where the map is not known, after a `RecallToLocation`: the
            // placement is lost and the page is not, as `MoveEvent` and
            // `FlashSprite` do there. RM2k would place whoever has that id
            // on the map it lands on. Until 2026-12-22 the page was left
            // out whole, and in The Longing Ribbon it is the only way out
            // of its coffee dream, map 106.
            let unknown = map_events.filter(|m| m.jumped && !m.known());
            let whom =
                not_there(ctx, q(0), map_events).or_else(|| nobody(ctx, q(0), Some(unknown?)));
            if let Some(whom) = whom {
                ctx.lose(
                    cmd,
                    "placement-skipped",
                    format!("{whom} {}, and it is not placed", absence(q(0), map_events)),
                );
                return Ok(vec![]);
            }
            let target = target_of(q(0), map_events)?;
            if q(1) == PLACE_BY_VARIABLE {
                // `ChangeEventLocation` with the cell **in two variables**,
                // which is RM2k's other `PLACE_*`: same effects as `OP_PLACE`
                // —`MoveTo`, the cell changes right away and the step in
                // progress is cut— but the two numbers are read **when it
                // runs**: it is `CommandChangeEventLocation`'s
                // `Main_Data::game_variables->Get(x)`.
                //
                // It goes in its own opcode and not in a bit of `OP_PLACE`
                // because the operands are different: two slots to read
                // against a cell. When it was written they were also of
                // another size —a slot was a byte until 2026-12-07— and
                // `OPCODE_SIZE` is a table, so an opcode whose size depends
                // on a bit cannot be walked by either the converter or the
                // ROM.
                //
                // What it unlocks is **one page**, measured over the whole
                // game, and there are 129 occurrences in 32 pages: the other
                // 31 are held back by something else anyway. That page is the
                // one that matters: the engine of the stones minigame on map
                // 11, which without this cannot place the stone where the
                // player is standing and therefore none can be thrown.
                //
                // OP_PLACE_VAR: target (byte, as in OP_PLACE), slot of x
                // (word), slot of y (word)
                let mut out = vec![OP_PLACE_VAR, target];
                out.extend(ctx.indices.variable_slot(q(2))?.to_le_bytes());
                out.extend(ctx.indices.variable_slot(q(3))?.to_le_bytes());
                return Ok(out);
            }
            if !((0..=0xFFFF).contains(&q(2)) && (0..=0xFFFF).contains(&q(3))) {
                return cannot();
            }
            let mut out = vec![OP_PLACE, target];
            out.extend(word(q(2))?);
            out.extend(word(q(3))?);
            // RPG Maker 2003's fifth parameter, the facing: 0 keeps it, 1 to
            // 4 are up, right, down and left. `CommandChangeEventLocation`
            // applies it only with the cell constant, as here, after
            // `MoveTo`: `SetDirection` and `UpdateFacing`, which turn the
            // event as a route's `face_*` does —a spinning one and one whose
            // facing a route locked do not turn—. Until 2026-12-15 it was
            // dropped, as RM2k has no such parameter: Zounds places four
            // events facing a way, on its maps 13, 99, 144 and 160.
            //
            // It goes as a forced route of that one `face_*`, at frequency
            // 8, which turns the event with no wait: the route machine is
            // what turns an event, a still one too, and it costs the ROM
            // nothing new. What differs from RPG_RT: the turn shows when
            // the routes next run, the frame after, and the forced route
            // takes the event's place —it ends one the event was walking,
            // and its own route starts over after it, as after any
            // `MoveEvent`—. None of Zounds' four walks a route.
            let facing = p.get(4).copied().unwrap_or(0);
            if (1..=4).contains(&facing) {
                out.extend([
                    OP_ROUTE,
                    target,
                    route::FREQUENCY as u8,
                    1,
                    (ROUTE_FACE_UP - 1 + facing) as u8,
                ]);
            }
            Ok(out)
        }
        TILE_SUBSTITUTION => {
            // Changing one map tile for another, on every cell where it is:
            // `CommandTileSubstitution`. It is by **tile number** and not by
            // cell, and that is why in the ROM it is a small table that
            // translates blocks while drawing, and not a write to the grid
            // —which lives in ROM and cannot be written—. The converter
            // resolves which block goes to which: see `Substitutions`.
            //
            // `[upper layer?, old tile, new tile]`, with the tiles numbered
            // from the first of their layer, which is how `DoSubstitute`
            // numbers them; translated to the ROM's blocks by the caller, who
            // built them.
            if n < 3 {
                return cannot();
            }
            let Some(subs) = map_events.and_then(|m| m.substitutions.as_ref()) else {
                // Without the converter in between there are no blocks to
                // translate against. See `substitutions.rs` in
                // `wally`, which builds them.
                return cannot();
            };
            let Some(pairs) = subs.pairs(q(0) != 0, q(1), q(2))? else {
                return cannot();
            };
            if pairs.is_empty() {
                // No cell of the map draws the old tile, so there is nothing
                // to change. In RM2k the substitution is still recorded, but
                // nobody looks at what it records: there is no cell that can
                // use it.
                return Ok(vec![]);
            }
            let mut out = vec![OP_TILE_SUB, byte(pairs.len() as i64)?];
            for (old, new) in pairs {
                out.extend(word(old)?);
                out.extend(word(new)?);
            }
            Ok(out)
        }
        STORE_TERRAIN_ID => {
            // A cell's terrain into a variable: `CommandStoreTerrainID`. The
            // terrain comes from the tile of the **lower** layer —"RPG_RT
            // always uses the terrain of the first lower tile"— so the upper
            // layer does not change it.
            //
            // `[mode, x, y, variable]`, with `ValueOrVariable`: in mode 0 the
            // cell comes written and in mode 1 the two numbers are variable
            // ids. Both are resolved **when it runs**, so both go in the same
            // opcode with the mode set: reading them here in mode 1 would
            // answer with what the variables were worth at compile time.
            if n < 4 || !(q(0) == 0 || q(0) == 1) {
                return cannot();
            }
            let dest = ctx.indices.variable_slot(q(3))?;
            let (x, y) = if q(0) != 0 {
                (
                    ctx.indices.variable_slot(q(1))? as i64,
                    ctx.indices.variable_slot(q(2))? as i64,
                )
            } else {
                if !((0..=0xFFFF).contains(&q(1)) && (0..=0xFFFF).contains(&q(2))) {
                    return cannot();
                }
                (q(1), q(2))
            };
            let mode = q(0) | refresh(q(3), map_events, ctx.indices);
            let mut out = vec![OP_TERRAIN, byte(mode)?];
            out.extend(word(x)?);
            out.extend(word(y)?);
            out.extend(dest.to_le_bytes());
            Ok(out)
        }
        STORE_EVENT_ID => {
            // The id of the event at a cell into a variable:
            // `CommandStoreEventID`, `[mode, x, y, variable]` with the cell
            // as `StoreTerrainID`'s, by `ValueOrVariable`. `Game_Map::
            // GetEventAt` looks from the last event of the map to the first,
            // erased or not, and 0 is nobody. The ROM knows its events by
            // their index, so the map's ids go in the opcode, a word each by
            // index: the console walks `ev_pos_buf` the same way and puts the
            // id of the one it finds. Ib's pushed statues and dolls are
            // asked about so, and the doors of five puzzles open on the
            // answer. Until 2026-12-15 it did not compile.
            //
            // The events past the console's RAM —a map's twins, see
            // `twin_table`— are not looked at. Without a map, a common
            // event's shared body, or on one the compiler does not know, it
            // does not compile.
            if n < 4 || !(q(0) == 0 || q(0) == 1) {
                return cannot();
            }
            let Some(ids) = map_events.and_then(MapEvents::ids) else {
                return cannot();
            };
            let Ok(count) = u8::try_from(ids.len()) else {
                return cannot();
            };
            let dest = ctx.indices.variable_slot(q(3))?;
            let (x, y) = if q(0) != 0 {
                (
                    ctx.indices.variable_slot(q(1))? as i64,
                    ctx.indices.variable_slot(q(2))? as i64,
                )
            } else {
                if !((0..=0xFFFF).contains(&q(1)) && (0..=0xFFFF).contains(&q(2))) {
                    return cannot();
                }
                (q(1), q(2))
            };
            let mode = q(0) | refresh(q(3), map_events, ctx.indices);
            let mut out = vec![OP_EVENT_AT, byte(mode)?];
            out.extend(word(x)?);
            out.extend(word(y)?);
            out.extend(dest.to_le_bytes());
            out.push(count);
            for id in ids {
                out.extend(word(id as i64)?);
            }
            Ok(out)
        }
        SHOW_HIDDEN_MONSTER => {
            // `ShowHiddenMonster`, which only exists in battle: the troop
            // member in that place —from 0, in troop order— stops being
            // hidden. See `ba_show_hidden`.
            //
            // It only arrives from a troop page: see `TROOP_COMMANDS`. A place
            // the troop does not have does nothing in easyrpg —`GetEnemy`
            // gives null—, and the ROM checks it against `BA_KID`.
            if n < 1 || !(0..256).contains(&q(0)) {
                return cannot();
            }
            Ok(vec![OP_SHOW_ENEMY, q(0) as u8])
        }
        CHANGE_MONSTER_HP | CHANGE_MONSTER_MP => {
            // `ChangeMonsterHP` —[place, loses, from where, amount, lethal]—
            // and `ChangeMonsterMP` —the same without lethal—, which only
            // exist in battle: `Game_Interpreter_Battle`. The game's are all
            // a constant that is subtracted, on places 0 to 2; The Book of
            // Three's Last Stand subtracts a variable, since 2026-10-14. The
            // HP's percentage of the current HP, `[2]` at 2, does not
            // compile.
            //
            // OP_ENEMY: place (byte), what (byte: `ENEMY_SP` for the SP,
            // `ENEMY_LETHAL` on top), amount (signed word). With
            // `ENEMY_BY_VARIABLE` the amount is the variable's slot, and
            // `ENEMY_SUBTRACTS` turns its value around. See
            // `ba_enemy_change` in runtime/battle_troop.s.
            let hp = cmd.code == CHANGE_MONSTER_HP;
            if n < if hp { 5 } else { 4 } {
                return cannot();
            }
            if !(0..256).contains(&q(0)) {
                return cannot();
            }
            let mut what = if hp { 0 } else { ENEMY_SP };
            if hp && q(4) != 0 {
                what |= ENEMY_LETHAL;
            }
            let amount = match q(2) {
                0 if (0..=0x7FFF).contains(&q(3)) => {
                    if q(1) != 0 {
                        -q(3)
                    } else {
                        q(3)
                    }
                }
                1 => {
                    what |= ENEMY_BY_VARIABLE;
                    if q(1) != 0 {
                        what |= ENEMY_SUBTRACTS;
                    }
                    i64::from(ctx.indices.variable_slot(q(3))?)
                }
                _ => return cannot(),
            };
            let mut out = vec![OP_ENEMY, q(0) as u8, what];
            out.extend((amount as i16).to_le_bytes());
            Ok(out)
        }
        SHAKE_SCREEN => {
            // `CommandShakeScreen`, in its RM2k form: power, speed, tenths and
            // whether it waits. The game's 29 are of that form. With zero
            // tenths it is `ShakeEnd` and never waits.
            //
            // OP_SHAKE: power (byte), speed (byte), frames (word):
            // `ShakeOnce`. With zero frames it is `ShakeEnd`: the screen goes
            // back to its place. The math is `shake_tick` in
            // runtime/camera.s.
            if n < 4 || !(0..=9).contains(&q(0)) || !(0..=9).contains(&q(1)) {
                return cannot();
            }
            let frames = q(2) * FRAMES_PER_TENTH;
            if frames > 0xFFFF {
                return cannot();
            }
            let mut out = vec![OP_SHAKE, q(0) as u8, q(1) as u8];
            out.extend(word(frames)?);
            if frames != 0 && q(3) != 0 {
                out.push(OP_DELAY);
                out.extend(word(frames)?);
            }
            Ok(out)
        }
        SHOW_BATTLE_ANIMATION => compile_animation(ctx, cmd, map_events),
        SHOW_BATTLE_ANIMATION_B => {
            // A troop page's animation on the monsters, `[animation, target,
            // wait]`: a debt, see `TROOP_ACCEPTED_UNDONE` in troops.rs. The
            // battle scene plays no animation, so neither its frames, nor
            // its sounds, nor its flashes; what is kept is its length, as an
            // OP_DELAY when the page waits for it, so the lines around it
            // keep their pace. It only reaches here from a troop page: a map
            // has no such command.
            if n < 3 {
                return cannot();
            }
            let Some(anim) = ctx.game.animations.get(&p[0]) else {
                return Ok(vec![]);
            };
            ctx.lose(
                cmd,
                "battle-animation-not-played",
                format!("battle animation {} on the monsters is not drawn, heard or flashed; only its length is kept", p[0]),
            );
            let frames = 2 * anim.frames as i64;
            if q(2) == 0 || frames == 0 {
                return Ok(vec![]);
            }
            let mut out = vec![OP_DELAY];
            out.extend(word(frames)?);
            Ok(out)
        }
        FLASH_SCREEN => {
            // `CommandFlashScreen`, in its RM2k form: color, power, tenths and
            // whether it waits.
            //
            // OP_FLASH_SCREEN: r, g, b, power (a byte each, 0..31) and frames
            // (a word): `FlashOnce`, the whole-screen flash. The math is
            // `flash_tick` in runtime/screen_flash.s. Until 2026-12-23 the
            // frames were a byte, and a longer flash left its page out: on
            // Vampires Dawn's map 140, the scene its story goes on with.
            if n < 6 || p[..4].iter().any(|&v| !(0..=31).contains(&v)) {
                return cannot();
            }
            let frames = q(4) * FRAMES_PER_TENTH;
            let mut out = vec![
                OP_FLASH_SCREEN,
                p[0] as u8,
                p[1] as u8,
                p[2] as u8,
                p[3] as u8,
            ];
            out.extend(word(frames)?);
            if frames != 0 && q(5) != 0 {
                out.push(OP_DELAY);
                out.extend(word(frames)?);
            }
            Ok(out)
        }
        TRADE_EVENT_LOCATIONS => {
            // `CommandTradeEventLocations`: each one goes with `MoveTo` to the
            // other's cell. No page of the game uses it on the hero.
            //
            // OP_SWAP: two targets (a byte each, as in OP_PLACE): the two
            // events trade cells, each one with `MoveTo`.
            if n < 2 {
                return cannot();
            }
            let Some(me) = map_events else {
                return cannot();
            };
            // It trades only if both are there.
            if let Some(whom) = p[..2].iter().find_map(|&who| {
                let who = i64::from(who);
                let whom = not_there(ctx, who, map_events)?;
                Some(format!("{whom} {}", absence(who, map_events)))
            }) {
                ctx.lose(
                    cmd,
                    "trade-skipped",
                    format!("{whom}, and no places are traded"),
                );
                return Ok(vec![]);
            }
            let targets: Vec<Option<usize>> = p[..2]
                .iter()
                .map(|&who| me.route_target(who as i64))
                .collect();
            if targets.iter().any(|t| matches!(t, None | Some(0))) {
                // The hero, a vehicle or an event left out of the cartridge.
                return cannot();
            }
            let mut out = vec![OP_SWAP];
            for t in targets {
                out.push(byte(t.unwrap() as i64)?);
            }
            Ok(out)
        }
        WAIT => {
            // OP_DELAY: frames (word): the cutscene waits six seconds, that is
            // 360, and they do not fit in a byte.
            if n < 1 {
                return cannot();
            }
            let frames = q(0) * FRAMES_PER_TENTH;
            if frames > 0xFFFF {
                return cannot();
            }
            let mut out = vec![OP_DELAY];
            out.extend(word(frames)?);
            Ok(out)
        }
        TINT_SCREEN => {
            // OP_TINT: r, g, b, sat (a byte each) and the frames it takes to
            // get there (a word): `Game_Screen::TintScreen` with its `tenths
            // * DEFAULT_FPS / 10`, which the runtime walks one frame at a
            // time —see `tint_fade_tick`—. Zero is at once.
            //
            // Until 2026-12-04 the frames were not carried: the tint was set
            // at once, from the first interpreter (c64e4d96) on, because the
            // screen a test compares is the settled one. That made every
            // scene that fades to night or to black jump instead.
            //
            // **The wait is something else.** The parameters are (r, g, b,
            // sat, tenths, wait), and with the wait `CommandTintScreen` does
            // `SetupWait(tenths)`, the same wait as the Wait command: so it
            // is an OP_DELAY after it, as with `FlashSprite`. Until
            // 2026-10-05 it went with the gradient, and the page ran on in
            // the same frame. That is time a forced route of the hero walks:
            // Dr. Vago's `[28]` (map 81, event 6) runs during his fade to
            // black, and without it the next route replaced it unread. The
            // hero stayed at speed 3 for the rest of the game, and Dalia's
            // tank (map 66, event 14), whose route at 3 does not finish
            // before the page swaps the party, turned into Dalia on the
            // bridge. Measured in the RPG_RT, 2000 and 2015: at 4 it ends.
            if n < 4 {
                return cannot();
            }
            if p[..4].iter().any(|&v| !(0..=200).contains(&v)) {
                return cannot();
            }
            let frames = if n >= 5 {
                q(4).max(0) * FRAMES_PER_TENTH
            } else {
                0
            };
            // `tint_fade_tick` keeps each channel's remainder signed in
            // sixteen bits, under the frames: nine minutes are enough.
            if frames > 0x7FFF {
                return cannot();
            }
            let mut out = vec![OP_TINT, p[0] as u8, p[1] as u8, p[2] as u8, p[3] as u8];
            out.extend(word(frames)?);
            if n >= 6 && q(5) != 0 {
                out.push(OP_DELAY);
                out.extend(word(frames)?);
            }
            Ok(out)
        }
        SHOW_MESSAGE => {
            // OP_MESSAGE: offset (word) within the `messages` block: opens
            // that window and blocks the page until the player presses A.
            //
            // The operand is an offset and not a text, and that is what makes
            // it fit. An already composed message page is ~240 tiles at 4bpp,
            // that is 7.5 KB, and emitting one for every text box in the game
            // does not come close to fitting in a 256 KB cartridge: the 2895
            // boxes would be 21 MB. What is emitted is the text —one byte per
            // letter— and the 65816 composes it on the fly, with the font in
            // ROM, which is FF6's way out. The same 2895 boxes are 180 KB of
            // text, and a single map quite a lot less.
            //
            // Sixteen bits are enough because the block has to fit in a 32 KB
            // bank: `lda [msg_ptr], y` reads it with a pointer that increments
            // one byte at a time and does **not** carry into the bank byte, so
            // `bloque()` emits it with `.block`, which keeps it whole in one
            // bank. If some day it does not fit, what has to grow is the
            // pointer, not the operand.
            let mut out = Vec::new();
            for (at, _) in message_frames(ctx, cmd, extra)? {
                out.push(OP_MESSAGE);
                out.extend(usize_word(at)?);
            }
            Ok(out)
        }
        _ => cannot(),
    }
}

/// A `Comment`: nothing, unless it is a `ShowWindow` —see
/// [`crate::windows`]—, which is `OP_WINDOW` or `OP_WINDOW_ERASE`. Each line
/// of a window's text is a box of the text block of its own, so a window
/// has as many lines as its height holds and not a message's four, and a
/// line repeated across windows is stored once.
fn compile_window(ctx: &mut Ctx, cmd: &Command, extra: &[String]) -> Step<Vec<u8>> {
    use crate::windows::{of_command, Directive};
    let Some(directive) = of_command(cmd, extra)? else {
        return Ok(vec![]);
    };
    let Some(window) = ctx.messages.as_deref().map(|m| m.window) else {
        // This ROM carries no window: nowhere to draw it.
        return cannot();
    };
    let registry = ctx.game.windows(&window)?;
    match directive {
        Directive::Erase(id) => match registry.slot(id) {
            Some(slot) => Ok(vec![OP_WINDOW_ERASE, slot]),
            // No window of the game has that id: there is none to take down.
            None => Ok(vec![]),
        },
        Directive::Show(w) => {
            // A test page's window is not in the game's registry, which is
            // the game's pages': it borrows a window of the game, and its
            // lines fit that window's. One whose id the game does not have
            // does not compile, and its page with it: that is also what a
            // scan over the dump without the project's forked common
            // events —the harness's, for the variables' slots— finds.
            let (Some(slot), Some((first, tiles))) =
                (registry.slot(w.id), registry.windows.get(&w.id).cloned())
            else {
                return cannot();
            };
            // Each line with its own cells, which the runtime packs after the
            // lines before it in the id's tiles: see `windows::Registry`.
            let cells: Vec<usize> = w.lines.iter().map(|l| w.cells(l, &window)).collect();
            if w.tiles(&window) > tiles || cells.iter().any(|&c| (c * 8) as i64 > w.text_width()) {
                return Err(Stop::Fatal(Bad::new(format!(
                    "`@window {}`: its text is wider or longer than the game's window {} has room for",
                    w.id, w.id
                ))));
            }
            let lines = with_variables(&with_names(&w.lines, ctx.indices), ctx.indices)?;
            // A list's variable, as a slot: one only this window names has
            // one too, since `command_variables` reads the directive.
            let cursor = w.cursor.map(|v| ctx.indices.variable_slot(v)).transpose()?;
            let messages = ctx.messages.as_deref_mut().expect("asked above");
            let mut out = vec![
                OP_WINDOW,
                slot,
                (w.x / 8) as u8,
                (w.y / 8) as u8,
                (w.w / 8) as u8,
                (w.h / 8) as u8,
                w.style as u8,
            ];
            out.extend(cursor.unwrap_or(WINDOW_NO_CURSOR).to_le_bytes());
            out.extend([first as u8, lines.len() as u8]);
            for (k, line) in lines.iter().enumerate() {
                let at = messages.add_waiting(std::slice::from_ref(line))?;
                out.extend(usize_word(at)?);
                out.push(cells[k] as u8);
            }
            ctx.lose_dropped(cmd);
            Ok(out)
        }
    }
}

/// What a big picture's `ShowPicture` or `ErasePicture` does to the
/// game's windows, after `code`, what it compiled to: **a big one covers the
/// windows with a lower number**, as a picture covers the pictures under it
/// in RM2k, and taking it down uncovers them. The big ones are a layer
/// under the windows' —BG1, and the windows are BG2's—, so without this the
/// windows came out over the picture: Desert Nightmare's notes and maps,
/// picture 17, shown over its menu's windows, 7 to 16, came out under
/// them. The console carries one big picture at a time, so the last one
/// shown says which are covered. Nothing in a game without windows.
///
/// ```text
/// OP_WINDOW_COVER  slots: the windows of the slots under it are covered —
///                  up, but not drawn— until another OP_WINDOW_COVER.
/// ```
fn window_cover(ctx: &mut Ctx, cmd: &Command, code: &[u8]) -> Result<Vec<u8>> {
    let Some(window) = ctx.messages.as_deref().map(|m| m.window) else {
        return Ok(vec![]);
    };
    let registry = ctx.game.windows(&window)?;
    if registry.is_empty() {
        return Ok(vec![]);
    }
    let number = cmd.parameters.first().copied().unwrap_or(0) as i64;
    if cmd.code == SHOW_PICTURE && code.first() == Some(&OP_BIG_SHOW) {
        let under = registry.windows.keys().filter(|&&id| id < number).count();
        return Ok(vec![OP_WINDOW_COVER, under as u8]);
    }
    if cmd.code == ERASE_PICTURE
        && code
            .windows(2)
            .any(|w| w[0] == OP_PICTURE_ERASE && w[1] & PICTURE_BIG != 0)
    {
        return Ok(vec![OP_WINDOW_COVER, 0]);
    }
    Ok(vec![])
}

/// The boxes a `ShowMessage` and its `ShowMessage_2`s are stored as, in
/// order, each as (its offset in the text block, how many lines it has):
/// one, or more when a face narrows the window and the lines no longer
/// fit. `OP_MESSAGE` opens each; `OP_ASK` opens the last one with the
/// choice that follows under it —see [`questions`]—.
fn message_frames(ctx: &mut Ctx, cmd: &Command, extra: &[String]) -> Step<Vec<(usize, usize)>> {
    let faced = ctx.box_faced();
    let Some(messages) = ctx.messages.as_deref_mut() else {
        // This ROM carries no window: nowhere to put it.
        return cannot();
    };
    let mut lines = vec![cmd.string.clone()];
    lines.extend_from_slice(extra);
    // `Messages::add_waiting` removes the escape tail, since every
    // box goes through it, and keeps the waits in the middle, the
    // colours, the speeds and the instant text; any other escape it
    // drops, and the loss is noted right after —see
    // `escape_tail`—, except `\V[n]` and `\N[n]`, which come off here.
    let lines = with_variables(&with_names(&lines, ctx.indices), ctx.indices)?;
    // A box with a face has `FACE_TEXT_X` fewer pixels a line: it is
    // reflowed again for them, here and not in the project's boxes
    // table, which knows nothing of the page's face. A box that no
    // longer fits in one window is two: one `OP_MESSAGE` each, one
    // key press each, as a box the table splits. The marks of a
    // name or a variable measure as a space here, about a digit.
    let mut out = Vec::new();
    if faced {
        let window = messages.window;
        let narrow = window.beside_a_face().measure();
        for frame in refit_measured(&lines, &narrow, window.lines) {
            let at = messages.add_waiting(&frame)?;
            out.push((at, frame.len().min(window.lines)));
        }
    } else {
        let at = messages.add_waiting(&lines)?;
        out.push((at, lines.len().min(messages.window.lines)));
    }
    ctx.lose_dropped(cmd);
    Ok(out)
}

/// A `Teleport` to a map the cartridge does not carry, as a message box
/// `Teleport to missing map N` (N is RM2k's id) so a player sees where the
/// hole is. Without a text block it still leaves the page out.
///
/// The box goes after a `ShowScreen` with the cut, which does nothing unless
/// an event erased the screen: an erased screen is black over the windows
/// too, as in RPG_RT —easyrpg draws the transition above them—, and a game
/// erases it before a `Teleport` and leaves the showing to the destination,
/// which never comes. Without it the box waited for A in the black and the
/// screen stayed black after it: Zounds' bed, whose dream is a map left out
/// —`tasks/zounds-sleeping-in-unames-bed-leaves-the-screen-black.md` in
/// the-advocate-work—.
fn compile_missing_teleport(ctx: &mut Ctx, map: i64) -> Step<Vec<u8>> {
    let Some(messages) = ctx.messages.as_deref_mut() else {
        return cannot();
    };
    let at = messages.add_waiting(&[format!("Teleport to missing map {map}")])?;
    let mut out = vec![OP_SHOW_SCREEN, TRANSITION_CUT, OP_MESSAGE];
    out.extend(usize_word(at)?);
    Ok(out)
}

/// A forced `MoveEvent` route: whom, the frequency, and the commands the
/// ROM walks, with the ones that drag something along resolved.
///
/// The parameters are (whom, frequency, a repeat bitmask, whether it is
/// skippable) and from there on the route's commands, with the codes of
/// liblcf's `rpg::MoveCommand::Code`: which ones the ROM walks is
/// [`route::known`].
///
/// How a forced route consumes time is a modeling decision both sides have
/// to share: turning is instantaneous —it goes to the next command on the
/// same frame—, waiting consumes a frame, and moving starts a one-cell step,
/// which the ROM walks at WALK_SPEED = 2 pixels per frame like any other
/// step. A blocked move is skipped, which is our decision and not RM2k's
/// —RM2k would retry forever, and a hung test tells nobody anything—.
///
/// OP_ROUTE: target (byte), frequency (byte), how many bytes of commands
/// (byte), and the commands. The target is 0 for the hero, and otherwise the
/// event's index in the map's table plus one. Three commands carry operands
/// in the path: 34 one byte, the graphic, and 32, 33 and 35 two, the switch
/// and the sound, low byte first. Whoever walks a compiled path skips them,
/// and does it with `route::path_commands`, which knows those widths: if
/// this writes a new one, `route::operand_bytes` changes with it.
///
/// **The index is not the RM2k id.** 39 maps of the game have gaps in the
/// event numbering, so a route aimed at id 8 would move whichever is eighth
/// in the list, which can be any other. The converter translates it, being
/// the only one that sees the map.
fn compile_route(ctx: &mut Ctx, cmd: &Command, map_events: Option<&MapEvents>) -> Step<Vec<u8>> {
    let p = &cmd.parameters;
    if p.len() < 4 {
        return cannot();
    }
    // An event the map does not have is nobody, and the command is skipped:
    // `CommandMoveEvent` asks `GetCharacter`, which gives null and a
    // warning, and goes on. Vampires Dawn moves events 18 on map 58 and 26,
    // 43 and 44 on map 224, which those maps do not have, and until
    // 2026-12-15 the page was left out for it. "This event" after a jump to
    // another map is nobody too. A vehicle still does not compile: it is
    // somebody in RM2k, and the ROM has none.
    let who = p[0] as i64;
    if let Some(whom) = nobody(ctx, who, map_events) {
        ctx.lose(
            cmd,
            "move-skipped",
            format!(
                "{whom} {}, and its route is skipped",
                absence(who, map_events)
            ),
        );
        return Ok(vec![]);
    }
    let target = target_of(who, map_events)?;
    if !(route::FREQUENCY_MIN..=route::FREQUENCY).contains(&p[1]) {
        // 1 does not fit in the ROM's wait byte.
        return cannot();
    }
    let commands = route::decode(&p[4..])?;
    let codes: Vec<i32> = commands.iter().map(|(c, _)| *c).collect();
    if route::min_frequency(p[1], &codes, p[2] != 0) < route::FREQUENCY_MIN {
        // Commands 30 and 31 would take it down to 1.
        return cannot();
    }
    let mut path: Vec<i64> = Vec::new();
    // Whether the cursor is between a `begin_jump` and its `end_jump`. Inside
    // a jump the commands are not run: `BeginMoveRouteJump` only **adds up**
    // the `move_*`s and the turns. Which of them the ROM does not add is
    // `route::not_in_a_jump`, the same as in a page's own route.
    let mut in_jump = false;
    for (command, extras) in commands {
        // On the hero, the ones that look at the hero look at himself: see
        // `route::on_hero`.
        let command = if target == 0 {
            route::on_hero(command)
        } else {
            command
        };
        if command == ROUTE_JUMP_START {
            in_jump = true;
        } else if command == ROUTE_JUMP_END {
            in_jump = false;
        } else if route::not_in_a_jump(command) && in_jump {
            return cannot();
        }
        if command == ROUTE_SWITCH_ON || command == ROUTE_SWITCH_OFF {
            // Turning a switch on or off, since 2026-10-20: it goes with two
            // bytes after it, the switch's number, so a switch past 255 fits
            // and so does one past 1023 when the game's table holds it —see
            // `Indices::switch_top`—. The ROM sets it with `set_switch`, the
            // same as `ControlSwitches`, with the same refresh: see
            // `switch_ev` in runtime/event_routes.s for when it lands. It
            // costs no frame: in `UpdateMoveRoute` it does not touch the stop
            // counter.
            //
            // **Inside a jump it is not run**, as in RM2k: `BeginMoveRouteJump`
            // only adds up the moves and the turns up to the `end_jump`. It is
            // dropped here so the ROM's jump, which reads the commands as bare
            // codes, never meets the operand.
            //
            // Zounds' first dungeon hangs on it: map 103's chest falls with a
            // route that ends turning on switch 171, the only thing in the
            // game that does, and the Silver Key's page waits on it. See
            // `tasks/route-switch-commands-leave-the-page-out.md`.
            if in_jump {
                continue;
            }
            let number = extras.first().map_or(-1, route::Extra::int);
            if !ctx.indices.holds_switch(number) {
                return cannot();
            }
            path.extend([command as i64, number & 0xFF, number >> 8]);
            continue;
        }
        if command == ROUTE_SOUND {
            // The sound inside the route: it plays when the route reaches that
            // step, since 2026-09-27. In a MoveEvent it goes with two bytes
            // after it, the effect's index in `Songs::sounds` —the same one
            // OP_SOUND carries—, so the effect goes into the map's audio
            // package like that of a `PlaySound`. It costs no frame:
            // `UpdateMoveRoute` does not touch its stop counter.
            //
            // It is still dropped **inside a jump**, because
            // RM2k does not touch it there: `BeginMoveRouteJump` walks up to
            // the `end_jump` adding up the steps and runs nothing else.
            //
            // Without a song registry, or "(OFF)", it is dropped as before.
            if in_jump || AUDIO_OFF.contains(&extras[0].text()) {
                continue;
            }
            if ctx.songs.is_none() {
                ctx.lose(
                    cmd,
                    "sound-not-played",
                    format!(
                        "the route's {:?} does not sound: no song registry here",
                        extras[0].text()
                    ),
                );
                continue;
            }
            let sound = (
                extras[0].text().to_string(),
                extras[1].int() as i32,
                extras[2].int() as i32,
                extras[3].int() as i32,
            );
            let k = sound_index(ctx, Some(cmd.code), sound, true) as i64;
            path.extend([command as i64, k & 0xFF, k >> 8]);
            continue;
        }
        if ROUTE_TRANSPARENCY.contains(&command) {
            // Raising and lowering the transparency by an eighth, on an event
            // or on the hero. The ROM keeps the level, 0 to 7, as RM2k does,
            // and shows it all or nothing: the character is drawn while its
            // opacity is half or more —levels 0 to 3— and hidden from 4 on.
            // See `ev_transparency` in runtime/far_npcs.s. They cost no
            // frames: in `UpdateMoveRoute` they go through the branch that
            // does not touch the stop counter.
            //
            // From 2026-09-29 to 2026-11-16 they were dropped, and ABL's map 2
            // computer screen —four events that five 40s each fade into the
            // panorama when Core gets in— stayed dark. Inside a jump RM2k
            // does not run them, like the sound.
            if in_jump {
                continue;
            }
            ctx.lose(
                cmd,
                "route-transparency-all-or-nothing",
                "the route's steps of transparency show the character or hide it, with nothing in between",
            );
            path.push(command as i64);
            continue;
        }
        // Turning, waiting and moving. The `move_*`s came in on 2026-09-03,
        // and they are looked at *during* the walk and not only at the end:
        // `path` tests it, comparing four frames of a twelve-cell route with
        // waits in the middle. What goes in from `rpg::MoveCommand::Code` is
        // `route::known`: since 2026-10-14 every command, on events and on
        // the hero —the hero's diagonals, forward and the relative turns came
        // in that day—, and the switches, handled above, since 2026-10-20.
        if !route::known(command) {
            return cannot();
        }
        // Locking and unlocking the facing —26 and 27— go to the hero too since
        // 2026-09-30, and stay locked after the route like the speed does:
        // the race car of maps 49 to 54 is the hero with a CharSet whose rows
        // are other cars, locked with a 26 that only map 64 releases. Until
        // then they were dropped on the hero, and each arrow drew another car.
        if command == ROUTE_CHANGE_GRAPHIC {
            // Not inside a jump, as the switches: the console's jump would
            // read its index as one more move.
            if in_jump {
                continue;
            }
            // After 34 goes the graphic's index in `Graphics`, which the
            // converter resolves to the map's sprite bank. Whoever walks an
            // already compiled route has to skip that byte —see
            // `route::path_commands`—: read as a command, a 30 or a 31
            // change the route's frequency without anyone asking.
            //
            // **On the hero too**, since 2026-09-12. Its graphic comes from
            // the actor table, but the actor's twelve poses are written with
            // the same shape as an `npc_poses` entry, so the ROM changes the
            // pointer and that is it: see `graphic_hero` in
            // runtime/hero_route.s. They are +29 pages of the game, and
            // among them the three of map 8's `EV0047`, which could not be
            // interacted with.
            // In a shared body there is no map's table to resolve it in: the
            // graphic change is dropped and the rest of the route compiles,
            // instead of leaving the whole body out. taro's, on 2026-10-14:
            // ABL's common events 42 and 44 —Radin's and Sern's menus, the
            // only door to Mix Formula and Weapon Forging— were left out for
            // their hero's graphic change. See
            // `tasks/radin-s-and-sern-s-menus-do-not-compile.md`.
            let wanted = match extras.as_slice() {
                [name, index, ..] => format!("{}[{}]", name.text(), index.int()),
                _ => "a graphic".to_string(),
            };
            // After a jump to another map, a foreground page goes on there,
            // and so does the route: its graphic is numbered in that map's
            // table, where the cartridge's landings put it. Until 2026-10-19
            // it was numbered in this one's, and The Frozen World's battle
            // showed Borto for the plate picked. See `crate::landings`.
            // A parallel page does not go on there —see `crate::landings`—:
            // its graphics are its own map's.
            let parallel = map_events.is_some_and(|me| !me.stack);
            if let (Some(jumped), false) = (ctx.jump, parallel) {
                if extras.len() < 2 {
                    return cannot();
                }
                let found = jumped
                    .zip(ctx.landings)
                    .and_then(|(to, l)| l.index(to, extras[0].text(), extras[1].int() as i32))
                    .filter(|&k| k < ROUTE_GFX_MAX);
                let Some(chosen) = found else {
                    ctx.lose(
                        cmd,
                        "route-graphic-not-changed",
                        format!(
                            "the change to {wanted} is dropped: it comes after a jump, and {}",
                            match jumped {
                                Some(to) => format!("map {to}'s table does not have it"),
                                None => "the jump's map is not known".to_string(),
                            }
                        ),
                    );
                    continue;
                };
                path.push(command as i64);
                path.push(chosen as i64);
                continue;
            }
            // A common event's shared body, before any jump, runs on
            // whatever map calls it: its graphic has the same index in the
            // table of every map that may run it. See `crate::landings`.
            if let (None, Some(l), false) = (ctx.graphics.as_ref(), ctx.landings, parallel) {
                if extras.len() < 2 {
                    return cannot();
                }
                if let Some(chosen) = l
                    .index_in_bodies(extras[0].text(), extras[1].int() as i32)
                    .filter(|&k| k < ROUTE_GFX_MAX && target == 0)
                {
                    path.push(command as i64);
                    path.push(chosen as i64);
                    continue;
                }
            }
            let Some(graphics) = ctx.graphics.as_deref_mut() else {
                ctx.lose(
                    cmd,
                    "route-graphic-not-changed",
                    format!("the change to {wanted} is dropped: a common event's shared body has no map's table"),
                );
                continue;
            };
            if extras.len() < 2 {
                return cannot();
            }
            // One that does not fit in the map's table is ignored: the route
            // goes on with the graphic it had, and the converter warns.
            let Some(chosen) = graphics.index_capped(extras[0].text(), extras[1].int() as i32)
            else {
                ctx.lose(
                    cmd,
                    "route-graphic-not-changed",
                    format!("the change to {wanted} is dropped: the map's table of route graphics is full"),
                );
                continue;
            };
            if target != 0 {
                graphics
                    .on_events
                    .insert((extras[0].text().to_string(), extras[1].int() as i32));
            }
            path.push(command as i64);
            path.push(chosen as i64);
            continue;
        }
        path.push(command as i64);
    }
    if path.len() > 255 {
        return cannot();
    }
    if path.is_empty() {
        // A route without commands —written so, or left so when all it had
        // was a sound that does not play or what a jump drops— is emitted,
        // and without its repeat: **it stops the one its target walks**.
        // `ForceMoveRoute` replaces whatever there was and, with nothing to
        // walk, cancels: it costs no frame and leaves nothing to wait for in
        // `ProceedWithMovement`. It is how a page ends a route that
        // repeats. Until 2026-12-20 it was dropped, and The Longing
        // Ribbon's heroine, stopped so behind the camera of the gate's
        // scene, walked on to the edge of the map.
        return Ok(vec![OP_ROUTE, target, p[1] as u8, 0]);
    }
    // "Repeat" rides in the frequency's top bit: the ROM walks the route lap
    // after lap and `ProceedWithMovement` waits for the first, as RPG_RT's
    // `move_route_finished`. Until 2026-12-15 it was dropped and the route
    // ran once.
    let frequency = p[1] as u8 | if p[2] != 0 { ROUTE_REPEATS } else { 0 };
    let mut out = vec![OP_ROUTE, target, frequency, path.len() as u8];
    for v in path {
        out.push(byte(v)?);
    }
    Ok(out)
}

/// `ShowBattleAnimation` on the map: its sounds and flashes as a timeline,
/// and the number the ROM draws it with.
///
/// `CommandShowBattleAnimation`, 11210: the battle animation is drawn over
/// the character, with its own graphics and its own sound. In the opening it
/// is the explosion with which CORE breaks map 2's security door; the page
/// that asks for it continues with a `FlashScreen`, which does show, and
/// with the message "CORE performs FURY PUNCH!". With the command cutting,
/// that page did not run and the game was left without the corridor to the
/// elevator.
///
/// The battle animations on the map, since 2026-09-11: their sounds and
/// their flashes, **without the drawing**. `ShowBattleAnimation` compiles to
/// OP_ANIMATION with the whole timeline inside: how many entries and, for
/// each one, eight bytes —the tick it fires at, counted from the command's,
/// the type and six of data—. It is what `BattleAnimation::Update` does with
/// the animation's `timings`: on the even frame `2 * (frame - 1)` the effect
/// plays and the flash of the screen or of the target event starts. There
/// is a single one at a time —`Game_Screen::ShowBattleAnimation` replaces
/// the previous one— and it advances once per frame **before** the flashes,
/// which is where `Game_Screen::Update` puts it. With "wait", the page waits
/// for as long as it lasts: two frames per animation frame. See
/// `battle_anim_tick` in runtime/battle_animation.s.
///
/// The flash is not exactly RM2k's: there the power is `min((7 - (d + 1) /
/// 2) * power / 6, 31)` for ten frames, in steps; here it is a `FlashScreen`
/// or a `FlashSprite` that starts at the first and goes down linearly over
/// `ANIM_FLASH_FRAMES`. It is the same light and it lasts the same.
///
/// **And the last entry says when it is over**, two ticks a frame from its
/// start: until then the screen's flash is the animation's, whatever a
/// `FlashScreen` asked for. RM2k sets it on every update of the animation,
/// to no flash where the timeline has none —`UpdateScreenFlash`—. See
/// `anim_drawing_tick` in runtime/battle_animation.s.
///
/// The **drawing**, since 2026-09-12. The opcode carries two more bytes: the
/// RM2k animation number as is —180 at most, so it fits in one— and what it
/// is drawn over. The number goes raw and not as an index of ours on
/// purpose: the ROM looks it up in `anim_battle`, a table by number, so
/// neither end has to carry a counter the other one guesses. See
/// `animations.rs` in rm2k-snes-convert.
///
/// OP_ANIMATION: number, what it is drawn over, n, and n entries of eight
/// bytes. The parameters are (animation, target, wait, global).
fn compile_animation(
    ctx: &mut Ctx,
    cmd: &Command,
    map_events: Option<&MapEvents>,
) -> Step<Vec<u8>> {
    let p = &cmd.parameters;
    if p.len() < 3 {
        return cannot();
    }
    let anim = ctx.game.animations.get(&p[0]);
    let (target, who) = if p[1] as i64 == ROUTE_HERO {
        (Some(0usize), None)
    } else if let Some(me) = map_events {
        let who = if p[1] as i64 == ROUTE_THIS_EVENT {
            me.owner
        } else {
            Some(p[1])
        };
        (me.route_target(p[1] as i64), who)
    } else {
        (None, None)
    };
    let (Some(anim), Some(target)) = (anim, target) else {
        // Without an animation or a target RM2k does nothing.
        return Ok(vec![]);
    };
    // The target's flash is a tint of its palette on the console, and two
    // events with the same graphic share it: see `FlashSprite`. Here the page
    // is not cut for that: that flash is not done. **The hero is never
    // flashed**: whom he shares a palette with depends on the party, which
    // the compiler does not see —the converter looks at it for the
    // `FlashSprite`s and cuts the whole ROM—, and an animation is not worth
    // that.
    let flashes = target != 0 && !map_events.unwrap().shares_graphic(who);
    let mut entries: Vec<[u8; 8]> = Vec::new();
    // What is lost of the timeline, said once per command.
    let (mut late, mut unflashed, mut unheard) = (false, false, false);
    for t in &anim.timings {
        let tick = (t.frame as i64 - 1) * 2;
        if !(0..=255).contains(&tick) {
            late = true;
            continue;
        }
        unflashed |= t.flash_scope == 1 && !flashes;
        unheard |= ctx.songs.is_none() && !t.se.0.is_empty() && t.se.0 != "(OFF)";
        let tick = tick as u8;
        let (name, volume, tempo, balance) = &t.se;
        if !name.is_empty() && name != "(OFF)" {
            if let Some(songs) = ctx.songs.as_deref_mut() {
                let k = songs.sound((name.clone(), *volume, *tempo, *balance), true);
                entries.push([
                    tick,
                    ANIM_SOUND,
                    (k & 0xFF) as u8,
                    byte((k >> 8) as i64)?,
                    0,
                    0,
                    0,
                    0,
                ]);
            }
        }
        let c = |v: i32| v.clamp(0, 31) as u8;
        let (r, g, b) = (c(t.rgb.0), c(t.rgb.1), c(t.rgb.2));
        let strength = (7 * t.power.max(0) as i64 / 6).min(31) as u8;
        if t.flash_scope == 2 {
            entries.push([
                tick,
                ANIM_SCREEN_FLASH,
                r,
                g,
                b,
                strength,
                ANIM_FLASH_FRAMES,
                0,
            ]);
        } else if t.flash_scope == 1 && flashes {
            entries.push([
                tick,
                ANIM_FLASH,
                target as u8,
                r,
                g,
                b,
                strength,
                ANIM_FLASH_FRAMES,
            ]);
        }
    }
    // Stable: the LDB's order, and the end after everything else.
    let over = (2 * anim.frames as i64).min(255) as u8;
    entries.push([over, ANIM_OVER, 0, 0, 0, 0, 0, 0]);
    entries.sort_by_key(|e| e[0]);
    if entries.len() > 255 {
        return cannot();
    }
    // A `global` one is drawn at every point of a grid fixed to the map,
    // whatever its target and its scope: `BattleAnimationMap::DrawGlobal`.
    // Its byte is one no event's is, and an event that had it is not drawn
    // over: a map does not have 253 events with a row.
    let global = p.len() > 3 && p[3] != 0;
    let number = if p[0] <= 255 && (global || target != ANIM_TARGET_GLOBAL as usize) {
        p[0] as i64
    } else {
        ANIM_NO_DRAWING as i64
    };
    if number == ANIM_NO_DRAWING as i64 {
        let why = if p[0] > 255 {
            "its number does not fit the ROM's table"
        } else {
            "its target's number is the one that says global"
        };
        ctx.lose(
            cmd,
            "battle-animation-not-drawn",
            format!(
                "battle animation {} is heard and flashes but is not drawn: {why}",
                p[0]
            ),
        );
    }
    if late {
        ctx.lose(
            cmd,
            "battle-animation-cut",
            format!(
                "battle animation {}'s sounds and flashes past frame 128 are dropped",
                p[0]
            ),
        );
    }
    if unflashed {
        let whom = if target == 0 {
            "the hero"
        } else {
            "an event that shares its palette"
        };
        ctx.lose(
            cmd,
            "battle-animation-flash-dropped",
            format!("battle animation {}'s flash on {whom} is not done", p[0]),
        );
    }
    if unheard {
        ctx.lose(
            cmd,
            "sound-not-played",
            format!(
                "battle animation {}'s sounds do not play: no song registry here",
                p[0]
            ),
        );
    }
    // What it is drawn over: with "screen" scope —`Animation::Scope_screen`,
    // which is 1— RM2k draws it at the center and asks the target nothing;
    // with the other, over the target, which is the same byte the routes and
    // the flashes already use.
    let drawn_over = if global {
        ANIM_TARGET_GLOBAL
    } else if anim.scope == 1 {
        ANIM_TARGET_SCREEN
    } else {
        byte(target as i64)?
    };
    let mut out = vec![OP_ANIMATION, byte(number)?, drawn_over, entries.len() as u8];
    for e in entries {
        out.extend(e);
    }
    let frames = 2 * anim.frames as i64;
    if p[2] != 0 && frames != 0 {
        out.push(OP_DELAY);
        out.extend(word(frames)?);
    }
    Ok(out)
}

/// Which commands of this page are accepted without being done, so the
/// converter can warn instead of the debt going silent.
///
/// The three `Picture` ones are debt only **if the map does not carry the
/// picture**: warning anyway would be the warning nobody reads, which is how
/// a real debt gets lost among the ones that no longer are.
pub fn page_debts(
    game: &Game,
    indices: &Indices,
    commands: &[Command],
    pictures: Option<&Pictures>,
) -> Result<Vec<i32>> {
    let mut out = BTreeSet::new();
    for cmd in commands {
        if !ACCEPTED_UNDONE.contains(&cmd.code) {
            continue;
        }
        // A digit on a counter's picture is done: it shows the counter.
        if counter_of_picture(game, cmd).is_some() {
            continue;
        }
        // And so is a movie the cartridge plays.
        if cmd.code == PLAY_MOVIE && indices.movies.contains(&cmd.string.to_lowercase()) {
            continue;
        }
        if matches!(cmd.code, SHOW_PICTURE | MOVE_PICTURE | ERASE_PICTURE) {
            match compile_picture(cmd, pictures, indices) {
                Ok(Some(_)) => continue,
                Ok(None) => {}
                Err(Stop::Fatal(b)) => return Err(b),
                Err(Stop::Cannot) => {}
            }
        }
        out.insert(cmd.code);
    }
    Ok(out.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::CommonEvent;
    use crate::registry::BigPicture;
    use serde_json::json;

    fn cmd(code: i32, parameters: &[i32], string: &str) -> Command {
        Command::new(code, 0, string, parameters.to_vec())
    }

    /// A page compiled with nothing but songs, in package 0.
    fn with_songs(
        commands: &[Command],
        songs: &mut Songs,
        map_index: &dyn Fn(i64) -> Option<usize>,
    ) -> Option<Vec<u8>> {
        let game = Game::default();
        let indices = Indices::default();
        let sound = SoundSettings::default();
        songs.current = Some(Package::Map(0));
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index,
            messages: None,
            songs: Some(songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        compile_page(&mut ctx, commands, None, 0, 0).unwrap()
    }

    /// A game whose common event 9 shows variable 48 in two digit pictures,
    /// 2 and 3, the way the one this was built for does: the tens centered at
    /// (55, 30) and the ones at (70, 30).
    fn with_counter(declared: bool, pictures: &[(i32, i32, i32)]) -> Game {
        let mut game = Game::default();
        let mut commands = Vec::new();
        for &(number, x, y) in pictures {
            for d in ["0", "9"] {
                commands.push(cmd(
                    SHOW_PICTURE,
                    &[number, 0, x, y, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0],
                    d,
                ));
            }
        }
        game.common_events.insert(
            9,
            CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1,
                commands,
            },
        );
        if declared {
            game.patches.counters.insert(9, 48);
        }
        game
    }

    #[test]
    fn change_system_graphics_is_the_index_of_its_system() {
        let mut game = Game::default();
        game.patches.systems = vec!["Start".into(), "Blue".into()];
        let out = compile_with(&game, &[cmd(CHANGE_SYSTEM_GRAPHICS, &[0, 0], "blue")]);
        assert_eq!(out.unwrap().unwrap(), [OP_CHANGE_SYSTEM, 1, OP_DONE]);
        assert!(!ACCEPTED_UNDONE.contains(&CHANGE_SYSTEM_GRAPHICS));
    }

    /// A message's frame is not a System: its window's index with the top bit
    /// and the window's position, and that bit alone for none, or for one
    /// the cartridge does not carry. And nothing of it is a loss.
    #[test]
    fn a_message_s_frame_is_its_window_and_where_it_is() {
        let mut game = with_counter(false, &[]);
        game.patches.systems = vec!["Start".into(), "Blue".into(), "@frame-box".into()];
        let code = |name: &str| {
            let out = compile_with(&game, &[cmd(CHANGE_SYSTEM_GRAPHICS, &[], name)]);
            out.unwrap().unwrap()[..2].to_vec()
        };
        assert_eq!(code("@frame-2:box"), [OP_CHANGE_SYSTEM, 0x80 | 2 << 5 | 2]);
        assert_eq!(code("@frame-0:box"), [OP_CHANGE_SYSTEM, 0x80 | 2]);
        assert_eq!(code("@frame-"), [OP_CHANGE_SYSTEM, 0x80]);
        assert_eq!(code("@frame-1:other"), [OP_CHANGE_SYSTEM, 0x80]);
    }

    /// `PanScreen`'s lock and unlock compile as OP_PAN with their operation
    /// and the rest at zero, the length of the other two; on 2026-10-16 they
    /// left out Sunset over Imdahl's GateStreet scene.
    #[test]
    fn pan_screen_lock_and_unlock_compile_with_the_shift_and_the_return() {
        let game = Game::default();
        let one = |p: &[i32]| compile_with(&game, &[cmd(PAN_SCREEN, p, "")]).unwrap();
        assert_eq!(
            one(&[0, 0, 1, 4, 1]).unwrap(),
            [OP_PAN, 0, 0, 0, 0, 0, 0, 0, OP_DONE]
        );
        assert_eq!(
            one(&[1, 0, 10, 1, 1]).unwrap(),
            [OP_PAN, 1, 0, 0, 0, 0, 0, 0, OP_DONE]
        );
        // Up two cells at speed 4, waiting: -512 in y, a step of 32.
        assert_eq!(
            one(&[2, 0, 2, 4, 1]).unwrap(),
            [OP_PAN, 2, 0, 0, 0x00, 0xFE, 32, 1, OP_DONE]
        );
        assert_eq!(
            one(&[4, 0, 2, 4, 1]),
            None,
            "Maniac's pixel pans do not compile"
        );
    }

    /// A tint over a second carries its sixty frames for the runtime to fade
    /// over, and nothing is lost; with the wait, the page waits as long.
    #[test]
    fn a_tint_carries_its_frames_and_its_wait() {
        let game = Game::default();
        let (out, losses) =
            losses_on_a_map(&game, &[cmd(TINT_SCREEN, &[40, 60, 140, 40, 10, 1], "")]);
        assert_eq!(
            out.unwrap()[..10],
            [OP_TINT, 40, 60, 140, 40, 60, 0, OP_DELAY, 60, 0]
        );
        assert!(losses.is_empty(), "{losses:?}");
        let (out, _) = losses_on_a_map(&game, &[cmd(TINT_SCREEN, &[0, 0, 0, 0, 0, 0], "")]);
        assert_eq!(out.unwrap()[..8], [OP_TINT, 0, 0, 0, 0, 0, 0, OP_DONE]);
    }

    /// A flash longer than the byte the console counts it in fades out in
    /// 255 frames, noted as a loss; the page's wait keeps the whole time.
    /// How many saves, battles, victories, defeats and escapes there were. What
    /// follows them, the song's place and RM2k 2003's second timer, are not in
    /// the ROM.
    #[test]
    fn a_variable_takes_the_counts_of_battles_and_saves() {
        let game = Game::default();
        let other = |which| {
            let command = cmd(CONTROL_VARS, &[0, 48, 48, 0, 7, which, 0], "");
            compile_with(&game, &[command]).unwrap()
        };
        for which in 3..=7 {
            assert_eq!(
                other(which.into()),
                Some(vec![OP_VAR, 5, 0, 0x80, 7, which, 0, 0, 0, OP_DONE])
            );
        }
        assert_eq!((other(8), other(9)), (None, None));
    }

    /// The whole screen's: five seconds of yellow, after Aysha's spell on
    /// Vampires Dawn's map 140.
    #[test]
    fn a_screen_flash_may_last_more_than_255_frames() {
        let game = Game::default();
        let flash = cmd(FLASH_SCREEN, &[31, 31, 0, 31, 50, 1], "");
        let (out, losses) = losses_on_a_map(&game, &[flash]);
        let [low, high] = 300u16.to_le_bytes();
        assert_eq!(
            out.unwrap()[..10],
            [
                OP_FLASH_SCREEN,
                31,
                31,
                0,
                31,
                low,
                high,
                OP_DELAY,
                low,
                high
            ]
        );
        assert!(losses.is_empty());
    }

    #[test]
    fn a_flash_past_255_frames_is_shortened_and_its_wait_is_not() {
        let game = Game::default();
        let (out, losses) = losses_on_a_map(
            &game,
            &[cmd(FLASH_SPRITE, &[10001, 31, 31, 31, 31, 60, 1], "")],
        );
        let out = out.unwrap();
        assert_eq!(out[..7], [OP_FLASH, 0, 31, 31, 31, 31, 255]);
        assert_eq!(out[7..10], [OP_DELAY, (360 & 0xFF) as u8, (360 >> 8) as u8]);
        assert_eq!(
            losses.iter().map(|l| l.kind).collect::<Vec<_>>(),
            ["flash-shortened"]
        );
        let (short, losses) = losses_on_a_map(
            &game,
            &[cmd(FLASH_SPRITE, &[10001, 31, 31, 31, 31, 20, 0], "")],
        );
        assert_eq!(short.unwrap()[..7], [OP_FLASH, 0, 31, 31, 31, 31, 120]);
        assert!(losses.is_empty());
    }

    /// The long forms of `KeyInputProc` that ask for the same keys as the
    /// short one compile to the same bytes as it; the ones that ask for
    /// another program do not compile.
    #[test]
    fn key_input_proc_long_forms_that_are_the_short_form_compile_as_it() {
        let game_2000 = Game::default();
        let game_2003 = Game {
            is_2003: true,
            ..Game::default()
        };
        // Variable 48 is slot 5 in `compile_with`. The waiting form, every
        // key: KEY_START first, then the one that looks, both with the
        // refresh bit, since there is no map to say nobody reads it.
        let all =
            |game: &Game, p: &[i32]| compile_with(game, &[cmd(KEY_INPUT_PROC, p, "")]).unwrap();
        let short = all(&game_2000, &[48, 1, 1, 1, 1]).unwrap();
        assert_eq!(short, [OP_KEY, 5, 0, 0x9F, OP_KEY, 5, 0, 0x8F, OP_DONE]);
        // RM2k 1.50's ten, the four directions one by one and shift, which
        // is one more flag.
        let with_shift = [OP_KEY, 5, 0, 0xBF, OP_KEY, 5, 0, 0xAF, OP_DONE];
        assert_eq!(
            all(&game_2000, &[48, 1, 1, 1, 1, 1, 1, 1, 1, 1]).unwrap(),
            with_shift
        );
        assert_eq!(
            all(&game_2000, &[48, 1, 0, 1, 1, 0, 1, 1, 1, 1]).unwrap(),
            short
        );
        // 2003 1.05+'s fourteen, the way Zounds writes it: numbers,
        // operators, the time variable, not timed, shift and the four.
        assert_eq!(
            all(&game_2003, &[48, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1]).unwrap(),
            with_shift
        );
        assert_eq!(
            all(&game_2003, &[48, 1, 1, 1, 1, 0, 0, 1, 0, 1, 1, 1, 1, 1]).unwrap(),
            with_shift
        );
        // And 2003's nine, before 1.05: the directions as a block.
        assert_eq!(
            all(&game_2003, &[48, 1, 1, 1, 1, 0, 0, 1, 0]).unwrap(),
            short
        );
        // The decision key alone, long: the same as the short one's.
        assert_eq!(
            all(&game_2000, &[48, 1, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap(),
            all(&game_2000, &[48, 1, 0, 1, 0]).unwrap()
        );
        // A 2000 game's ten and a 2003 game's fourteen read parameter 2
        // for nothing: the directions come from their own parameters.
        assert_eq!(
            all(&game_2000, &[48, 1, 1, 1, 0, 0, 0, 0, 0, 0]).unwrap(),
            all(&game_2000, &[48, 1, 0, 1, 0]).unwrap()
        );
        assert_eq!(
            all(&game_2003, &[48, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap(),
            all(&game_2000, &[48, 1, 0, 1, 0]).unwrap()
        );
        // Another program: some directions and not others, in both engines;
        // the timed form; and only keys the pad does not have.
        assert!(all(&game_2000, &[48, 1, 0, 1, 1, 0, 1, 0, 0, 0]).is_none());
        assert!(all(&game_2003, &[48, 1, 0, 1, 1, 0, 0, 0, 0, 0, 1, 1, 0, 0]).is_none());
        assert!(all(&game_2003, &[48, 1, 1, 1, 1, 0, 0, 7, 1, 1, 1, 1, 1, 1]).is_none());
        assert!(all(&game_2003, &[48, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0]).is_none());
        // Shift alone, as Ib's and LISA's pages ask for it: both engines,
        // waiting and not; and with the numbers and the operators, which
        // are the ones noted as lost.
        let alone = [OP_KEY, 5, 0, 0xB0 | 1, OP_KEY, 5, 0, 0xA1, OP_DONE];
        assert_eq!(
            all(&game_2000, &[48, 1, 0, 0, 0, 1, 0, 0, 0, 0]).unwrap(),
            alone
        );
        assert_eq!(
            all(&game_2003, &[48, 1, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0]).unwrap(),
            alone
        );
        assert_eq!(
            all(&game_2000, &[48, 0, 0, 0, 0, 1, 0, 0, 0, 0]).unwrap(),
            [OP_KEY, 5, 0, 0xA0, OP_DONE]
        );
        let (out, losses) = losses_on_a_map(
            &game_2003,
            &[cmd(
                KEY_INPUT_PROC,
                &[7, 1, 0, 0, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0],
                "",
            )],
        );
        assert!(out.is_some());
        assert_eq!(
            losses.iter().map(|l| l.kind).collect::<Vec<_>>(),
            ["key-not-on-the-pad"; 2]
        );
    }

    /// `ControlVars` from an actor: every number of
    /// `ControlVariables::Actor`, and the experience noted as saturated.
    #[test]
    fn control_vars_from_an_actor_takes_every_stat() {
        let mut game = Game::default();
        game.actors.insert(14, vec![]);
        for b in 0..=14 {
            assert_eq!(
                compile_with(&game, &[cmd(CONTROL_VARS, &[0, 48, 48, 0, 5, 14, b], "")])
                    .unwrap()
                    .unwrap(),
                [OP_VAR, 5, 0, 0x80, 5, 14, 0, b as u8, 0, OP_DONE],
                "stat {b}"
            );
        }
        assert!(
            compile_with(&game, &[cmd(CONTROL_VARS, &[0, 48, 48, 0, 5, 14, 15], "")])
                .unwrap()
                .is_none()
        );
        // An actor the database lacks, no.
        assert!(
            compile_with(&game, &[cmd(CONTROL_VARS, &[0, 48, 48, 0, 5, 13, 0], "")])
                .unwrap()
                .is_none()
        );
    }

    /// `ControlVariables::Enemy`: the eight places of a battle and its
    /// eight data —HP, SP, their maximums, attack, defense, spirit,
    /// agility—; a ninth place, or the Maniac patch's id, no. Alter Aila
    /// reads every enemy's numbers into variables in its troop pages.
    #[test]
    fn control_vars_from_an_enemy_takes_every_stat() {
        let game = Game::default();
        for a in 0..8 {
            for b in 0..=7 {
                assert_eq!(
                    compile_with(&game, &[cmd(CONTROL_VARS, &[0, 48, 48, 0, 8, a, b], "")])
                        .unwrap()
                        .unwrap(),
                    [OP_VAR, 5, 0, 0x80, 8, a as u8, 0, b as u8, 0, OP_DONE],
                    "enemy {a}, stat {b}"
                );
            }
        }
        for (a, b) in [(8, 0), (0, 8), (-1, 0)] {
            assert!(
                compile_with(&game, &[cmd(CONTROL_VARS, &[0, 48, 48, 0, 8, a, b], "")])
                    .unwrap()
                    .is_none(),
                "enemy {a}, stat {b}"
            );
        }
    }

    /// A troop page's `ConditionalBranch_B` 4 and 5, through
    /// `as_map_command`: in a 2003 game an `OP_IF` of their own kinds, the
    /// enemy's place or the actor and the command; in a 2000 one, where
    /// easyrpg answers no, a jump to the `else`.
    #[test]
    fn the_battle_branches_on_the_action_compile() {
        let branch = |params: &[i32]| crate::troops::as_map_command(&cmd(13310, params, ""));
        let page = |params: &[i32]| vec![branch(params), cmd(COND_END, &[], "")];
        let mut game = Game {
            is_2003: true,
            ..Game::default()
        };
        assert_eq!(
            compile_with(&game, &page(&[4, 3, 0, 0, 0, 0]))
                .unwrap()
                .unwrap(),
            [OP_IF, COND_BATTLE_TARGET as u8, 3, 0, 0, 7, 0, OP_DONE]
        );
        assert_eq!(
            compile_with(&game, &page(&[5, 2, 7, 0, 0, 0]))
                .unwrap()
                .unwrap(),
            [OP_IF, COND_BATTLE_COMMAND as u8, 2, 7, 0, 7, 0, OP_DONE]
        );
        assert!(compile_with(&game, &page(&[4, 8, 0, 0, 0, 0]))
            .unwrap()
            .is_none());
        game.is_2003 = false;
        assert_eq!(
            compile_with(&game, &page(&[4, 3, 0, 0, 0, 0]))
                .unwrap()
                .unwrap(),
            [OP_GOTO, 3, 0, OP_DONE]
        );
    }

    #[test]
    fn a_system_the_cartridge_does_not_carry_leaves_the_page_out() {
        // Without a window for it there is nothing to draw with: the page
        // is left out, as with any command the ROM cannot carry.
        let mut game = Game::default();
        assert!(
            compile_with(&game, &[cmd(CHANGE_SYSTEM_GRAPHICS, &[], "Blue")])
                .unwrap()
                .is_none()
        );
        game.patches.systems = vec!["Start".into()];
        assert!(
            compile_with(&game, &[cmd(CHANGE_SYSTEM_GRAPHICS, &[], "Blue")])
                .unwrap()
                .is_none()
        );
    }

    /// A `ChangeFaceGraphic` is the face's place among the game's and its
    /// side, and a clear is $FFFF; the mirrored face is another place.
    #[test]
    fn change_face_graphic_is_its_face_and_side() {
        let game = Game::default();
        let indices = Indices {
            faces: vec![("Jack".into(), 2, false), ("Jack".into(), 2, true)],
            ..Default::default()
        };
        let compile = |commands: &[Command]| {
            let sound = SoundSettings::default();
            let mut ctx = Ctx {
                game: &game,
                indices: &indices,
                sound: &sound,
                map_index: &|_| None,
                messages: None,
                songs: None,
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            compile_page(&mut ctx, commands, None, 0, 0)
                .unwrap()
                .unwrap()
        };
        assert_eq!(
            compile(&[cmd(CHANGE_FACE_GRAPHIC, &[2, 0, 0], "Jack")]),
            [OP_FACE, 0, 0, 0, OP_DONE]
        );
        assert_eq!(
            compile(&[cmd(CHANGE_FACE_GRAPHIC, &[2, 1, 1], "Jack")]),
            [OP_FACE, 1, 0, 1, OP_DONE]
        );
        assert_eq!(
            compile(&[cmd(CHANGE_FACE_GRAPHIC, &[0, 0, 0], "")]),
            [OP_FACE, 0xFF, 0xFF, 0, OP_DONE]
        );
        assert!(!ACCEPTED_UNDONE.contains(&CHANGE_FACE_GRAPHIC));
    }

    /// A box after a face is set is laid out for the room the face takes,
    /// and so is one before any face command in a game that shows faces;
    /// one after a clear gets the whole line. The window is 39 letters of
    /// six pixels, 234; with a face, 162, that is 27 letters.
    #[test]
    fn a_box_with_a_face_makes_room_for_it() {
        use crate::messages::{Messages, Window};
        let game = Game::default();
        let faces = Indices {
            faces: vec![("Jack".into(), 0, false)],
            ..Default::default()
        };
        let none = Indices::default();
        let lines_of = |indices: &Indices, commands: &[Command], faceless: bool| -> Vec<u8> {
            let sound = SoundSettings::default();
            let mut messages = Messages::new(1, Window::columns(39, 4));
            let mut ctx = Ctx {
                game: &game,
                indices,
                sound: &sound,
                map_index: &|_| None,
                messages: Some(&mut messages),
                songs: None,
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            let map = crate::game::Map {
                id: 5,
                events: Vec::new(),
            };
            let me = faceless.then(|| MapEvents::new(&map, None).starting_faceless(true));
            let code = compile_page(&mut ctx, commands, me, 0, 0).unwrap().unwrap();
            // The lines of each box opened, from its header's low bits.
            let mut out = Vec::new();
            let mut i = 0;
            while i < code.len() {
                if code[i] == OP_MESSAGE {
                    let at = code[i + 1] as usize | (code[i + 2] as usize) << 8;
                    out.push(messages.data[at] & crate::messages::HEADER_LINES);
                    i += 3;
                } else if code[i] == OP_FACE {
                    i += 4;
                } else {
                    i += 1;
                }
            }
            out
        };
        let long = "a".repeat(30); // 180 px: one line whole, two with a face
        let box_ = cmd(SHOW_MESSAGE, &[], &long);
        assert_eq!(lines_of(&none, std::slice::from_ref(&box_), false), [1]);
        assert_eq!(
            lines_of(&faces, std::slice::from_ref(&box_), false),
            [2],
            "the page does not say, and the game shows faces"
        );
        // But a page the player or an autostart starts, which nothing calls,
        // starts with no face on the console: the whole line, as RPG_RT.
        assert_eq!(lines_of(&faces, std::slice::from_ref(&box_), true), [1]);
        assert_eq!(
            lines_of(
                &faces,
                &[cmd(CHANGE_FACE_GRAPHIC, &[0, 0, 0], "Jack"), box_.clone()],
                true
            ),
            [2]
        );
        assert_eq!(
            lines_of(
                &faces,
                &[cmd(CHANGE_FACE_GRAPHIC, &[0, 0, 0], "Jack"), box_.clone()],
                false
            ),
            [2]
        );
        assert_eq!(
            lines_of(
                &faces,
                &[cmd(CHANGE_FACE_GRAPHIC, &[0, 0, 0], ""), box_.clone()],
                false
            ),
            [1]
        );
    }

    /// `ChangeActorFace` is the actor's place among the ones whose face
    /// changes and which of the game's faces it takes, counted from one:
    /// zero is the database's. Not a debt since 2026-12-14.
    #[test]
    fn an_actor_face_is_the_actors_place_and_the_faces() {
        let indices = Indices {
            actor_faces: vec![
                (11, "Faces".to_string(), 3),
                (4, "Jack".to_string(), 0),
                (11, "Faces".to_string(), 5),
            ],
            ..Default::default()
        };
        assert_eq!(indices.refaced_actors(), [11, 4]);
        let command = cmd(CHANGE_ACTOR_FACE, &[11, 5], "Faces");
        let code = on_a_map_with(&indices, std::slice::from_ref(&command)).unwrap();
        assert_eq!(code, [OP_ACTOR_FACE, 0, 3, OP_DONE]);
        let code = on_a_map_with(&indices, &[cmd(CHANGE_ACTOR_FACE, &[4, 0], "Jack")]).unwrap();
        assert_eq!(code, [OP_ACTOR_FACE, 1, 2, OP_DONE]);
        assert!(page_debts(&Game::default(), &indices, &[command], None)
            .unwrap()
            .is_empty());
        // One the indices do not know —it cannot happen with the game's—
        // stops the page.
        assert!(on_a_map_with(&indices, &[cmd(CHANGE_ACTOR_FACE, &[4, 1], "Jack")]).is_none());
    }

    /// `PlayMovie` leaves its page in: what comes after it is what lets the
    /// player go on. What it does not do is a debt and a loss with its name.
    #[test]
    fn a_movie_is_not_played_and_its_page_goes_on() {
        let movie = cmd(PLAY_MOVIE, &[0, 0, 0, 320, 240], "opening");
        let page = [movie.clone(), cmd(CONTROL_SWITCHES, &[0, 1, 1, 0], "")];
        let without = compile_with(&Game::default(), &page[1..]).unwrap();
        assert!(without.is_some());
        assert_eq!(
            compile_with(&Game::default(), &page).unwrap(),
            without,
            "the page is not the same without the movie"
        );
        assert_eq!(
            page_debts(&Game::default(), &Indices::default(), &page, None).unwrap(),
            [PLAY_MOVIE]
        );
    }

    /// A movie the cartridge plays is its opcode, by its place among them and
    /// whatever the case of its name; one it does not is still skipped.
    #[test]
    fn a_movie_the_cartridge_plays_is_its_opcode() {
        let indices = Indices {
            movies: vec!["credits".into(), "opening".into()],
            ..Indices::default()
        };
        let movie = cmd(PLAY_MOVIE, &[0, 0, 0, 320, 240], "Opening");
        let code = on_a_map_with(&indices, std::slice::from_ref(&movie)).unwrap();
        assert_eq!(code, [OP_MOVIE, 1, OP_DONE]);
        assert!(page_debts(&Game::default(), &indices, &[movie], None)
            .unwrap()
            .is_empty());
        let other = cmd(PLAY_MOVIE, &[0, 0, 0, 320, 240], "ending");
        let code = on_a_map_with(&indices, std::slice::from_ref(&other)).unwrap();
        assert_eq!(code, [OP_DONE]);
        assert_eq!(
            page_debts(&Game::default(), &indices, &[other], None).unwrap(),
            [PLAY_MOVIE]
        );
    }

    #[test]
    fn a_monster_condition_is_its_opcode_and_no_longer_a_debt() {
        // Two ordinary ones, given and taken, and the dead one (1), which
        // kills.
        let game = Game::default();
        for (p, out) in [
            ([0, 0, 23], [OP_MONSTER_STATE, 0, 0, 23]),
            ([2, 1, 22], [OP_MONSTER_STATE, 2, 1, 22]),
            ([7, 0, 1], [OP_MONSTER_STATE, 7, 0, 1]),
        ] {
            let command = cmd(CHANGE_MONSTER_CONDITION, &p, "");
            let code = compile_with(&game, std::slice::from_ref(&command))
                .unwrap()
                .unwrap();
            assert_eq!(code, [&out[..], &[OP_DONE]].concat(), "{p:?}");
            assert!(page_debts(&game, &Indices::default(), &[command], None)
                .unwrap()
                .is_empty());
        }
        assert!(!ACCEPTED_UNDONE.contains(&CHANGE_MONSTER_CONDITION));
    }

    #[test]
    fn taking_the_dead_condition_from_a_monster_does_not_compile() {
        // It would revive it, and the scene does not draw it again.
        let game = Game::default();
        let command = cmd(CHANGE_MONSTER_CONDITION, &[0, 1, 1], "");
        assert!(compile_with(&game, &[command]).unwrap().is_none());
    }

    #[test]
    fn terminate_battle_ends_the_page_and_the_battle() {
        let game = Game::default();
        let code = compile_with(&game, &[cmd(TERMINATE_BATTLE, &[], "")])
            .unwrap()
            .unwrap();
        assert_eq!(code, [OP_BATTLE_ABORT, OP_DONE]);
    }

    #[test]
    fn an_aborted_battle_goes_past_its_handlers() {
        // With a victory handler, winning goes into it and the abort past
        // the block, as RM2k's `Abort`, which picks no handler.
        let game = Game::default();
        let page = [
            cmd(ENEMY_ENCOUNTER, &[0, 82, 1, 2, 1, 0], "bg"),
            Command::new(VICTORY_HANDLER, 0, "", vec![]),
            Command::new(CONTROL_SWITCHES, 1, "", vec![0, 7, 7, 0]),
            Command::new(END, 1, "", vec![]),
            Command::new(END_BATTLE, 0, "", vec![]),
            Command::new(CONTROL_SWITCHES, 0, "", vec![0, 8, 8, 0]),
        ];
        let code = compile_with(&game, &page).unwrap().unwrap();
        let [victory, _, _, abort] = battle_destinations(&code);
        assert_eq!(victory, 11, "the victory's body, right after the opcode");
        assert!(abort > victory);
        assert_eq!(
            code[abort..abort + 3],
            [OP_SWITCH, 8, 0],
            "the command after `EndBattle`"
        );
    }

    fn compile_with(game: &Game, commands: &[Command]) -> Result<Option<Vec<u8>>> {
        let indices = Indices {
            variables: BTreeMap::from([(48, 5)]),
            ..Default::default()
        };
        let sound = SoundSettings::default();
        let mut ctx = Ctx {
            game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: None,
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        compile_page(&mut ctx, commands, None, 0, 0)
    }

    const TWO_DIGITS: [(i32, i32, i32); 2] = [(2, 55, 30), (3, 70, 30)];

    #[test]
    fn a_declared_counter_is_one_opcode_and_not_its_body() {
        // The middle of the two centers is (62, 30), which on the console is
        // (49, 28): the two glyphs, sixteen by sixteen, start eight to the
        // left and eight up.
        let game = with_counter(true, &TWO_DIGITS);
        let code = compile_with(&game, &[cmd(CALL_EVENT, &[0, 9, 0], "")]);
        assert_eq!(code.unwrap().unwrap(), [OP_COUNTER, 5, 0, 41, 20, OP_DONE]);
    }

    #[test]
    fn a_digit_on_a_counters_picture_shows_the_counter() {
        let game = with_counter(true, &TWO_DIGITS);
        let show = |number: i32, name: &str| {
            cmd(
                SHOW_PICTURE,
                &[number, 0, 55, 30, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0],
                name,
            )
        };
        let code = compile_with(&game, &[show(2, "9")]);
        assert_eq!(code.unwrap().unwrap(), [OP_COUNTER, 5, 0, 41, 20, OP_DONE]);
        // Another image on it, or a digit on a picture that is not the
        // counter's, is still any picture: accepted without being done.
        for other in [show(2, "Gauge"), show(1, "9")] {
            let code = compile_with(&game, std::slice::from_ref(&other));
            assert_eq!(code.unwrap().unwrap(), [OP_DONE]);
            assert_eq!(
                page_debts(&game, &Indices::default(), &[other], None).unwrap(),
                [SHOW_PICTURE]
            );
        }
        assert!(
            page_debts(&game, &Indices::default(), &[show(3, "4")], None)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn an_undeclared_common_event_is_not_a_counter() {
        // Its body in place, and its pictures are any picture's.
        let game = with_counter(false, &TWO_DIGITS);
        let code = compile_with(&game, &[cmd(CALL_EVENT, &[0, 9, 0], "")]);
        assert_eq!(code.unwrap().unwrap(), [OP_DONE]);
    }

    #[test]
    fn a_counter_that_is_not_two_digits_in_fixed_places_stops() {
        let call = [cmd(CALL_EVENT, &[0, 9, 0], "")];
        for pictures in [
            vec![(2, 55, 30)],
            vec![(2, 55, 30), (3, 70, 30), (4, 85, 30)],
            vec![(2, 55, 30), (3, 70, 30), (3, 70, 40)],
        ] {
            let game = with_counter(true, &pictures);
            assert!(compile_with(&game, &call).is_err());
        }
    }

    /// A page compiled as map 5's, with a window, songs and the map
    /// table answering 1 for any other map.
    fn on_a_map(commands: &[Command]) -> Option<Vec<u8>> {
        on_a_map_with(&Indices::default(), commands)
    }

    /// The same, with these indices.
    fn on_a_map_with(indices: &Indices, commands: &[Command]) -> Option<Vec<u8>> {
        let map = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        on_this_map(&Game::default(), indices, &map, commands)
    }

    /// The same, on this map of this game.
    fn on_this_map(
        game: &Game,
        indices: &Indices,
        map: &crate::game::Map,
        commands: &[Command],
    ) -> Option<Vec<u8>> {
        use crate::messages::{Messages, Window};
        let sound = SoundSettings::default();
        let mut songs = Songs {
            current: Some(Package::Map(0)),
            ..Default::default()
        };
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let mut ctx = Ctx {
            game,
            indices,
            sound: &sound,
            map_index: &|_| Some(1),
            messages: Some(&mut messages),
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let me = MapEvents::new(map, None);
        compile_page(&mut ctx, commands, Some(me), 0, 0).unwrap()
    }

    /// What [`on_this_map`] notes as lost, as event 1's page 1 at (2, 3).
    fn losses_on_a_map(
        game: &Game,
        commands: &[Command],
    ) -> (Option<Vec<u8>>, Vec<crate::losses::Loss>) {
        losses_on_a_map_carrying(game, commands, &[])
    }

    /// [`losses_on_a_map`], on a map that carries `panoramas`: see
    /// `MapEvents::panoramas`.
    fn losses_on_a_map_carrying(
        game: &Game,
        commands: &[Command],
        panoramas: &[&str],
    ) -> (Option<Vec<u8>>, Vec<crate::losses::Loss>) {
        losses_on_a_map_drawn(game, commands, panoramas, &[])
    }

    /// [`losses_on_a_map_carrying`], on a map that can be drawn with
    /// `tilesets` too: see `MapEvents::tilesets`.
    fn losses_on_a_map_drawn(
        game: &Game,
        commands: &[Command],
        panoramas: &[&str],
        tilesets: &[i32],
    ) -> (Option<Vec<u8>>, Vec<crate::losses::Loss>) {
        use crate::messages::{Messages, Window};
        let sound = SoundSettings::default();
        // One variable, 7, for a page that needs one.
        let indices = Indices {
            variables: BTreeMap::from([(7, 1)]),
            ..Default::default()
        };
        let mut songs = Songs {
            current: Some(Package::Map(0)),
            ..Default::default()
        };
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let mut ctx = Ctx {
            game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| Some(1),
            messages: Some(&mut messages),
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let map = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        ctx.losses.enter(Origin::Page {
            map: 5,
            event: 1,
            page: Some(1),
            x: 2,
            y: 3,
        });
        // The map a page can jump to, 8, with two panoramas of its own.
        let there = crate::game::Map {
            id: 8,
            events: Vec::new(),
        };
        let theirs = ["There", "ThereByNight"].map(|n| crate::request::Carried {
            name: n.to_string(),
            without: Vec::new(),
            instead: BTreeMap::new(),
        });
        let atlas = crate::pages::Atlas::new([&there]).with_panoramas([(&8, &theirs.to_vec())]);
        let me = MapEvents::new(&map, None)
            .with_atlas(std::rc::Rc::new(atlas))
            .with_panoramas(std::rc::Rc::new(
                panoramas
                    .iter()
                    .map(|n| {
                        // "name -2 3=Lamp": without picture 2, and with
                        // Lamp for picture 3.
                        let mut words = n.split(' ');
                        let mut carried = crate::request::Carried {
                            name: words.next().unwrap_or_default().to_string(),
                            ..Default::default()
                        };
                        for w in words {
                            match w.split_once('=') {
                                Some((n, name)) => {
                                    let n = n.parse().unwrap();
                                    carried.instead.insert(n, name.to_string());
                                }
                                None => carried.without.push(-w.parse::<i32>().unwrap()),
                            }
                        }
                        carried
                    })
                    .collect(),
            ))
            .with_tilesets(std::rc::Rc::new(tilesets.to_vec()));
        let code = compile_page(&mut ctx, commands, Some(me), 0, 0).unwrap();
        ctx.losses.leave();
        (code, ctx.losses.take())
    }

    /// A `ChangePBG` to a picture the map carries swaps it in by its place
    /// among the map's records, whatever the case of its name; one to a
    /// picture it does not carry keeps the one there is, and says so; the
    /// empty name keeps it and says nothing.
    #[test]
    fn change_pbg_swaps_in_a_picture_the_map_carries() {
        let game = Game::default();
        let carried = ["", "Zounds_DesertPan", "Zounds_ScreenShot_01"];
        // Across and down, scrolling on its own across at speed 4.
        let pbg = |name: &str| cmd(CHANGE_PBG, &[1, 1, 1, 4, 0, 0], name);
        let (code, losses) =
            losses_on_a_map_carrying(&game, &[pbg("zounds_screenshot_01")], &carried);
        assert_eq!(
            code.unwrap(),
            [OP_PANORAMA, 3, 0xF0, 0xFF, 0, 0, 2, OP_DONE]
        );
        assert!(losses.is_empty(), "{losses:?}");
        // The same one without the pictures the page erased, if it is carried
        // so: picture 2 off, and then 2 and 3.
        let drawings = ["Own", "Green", "Green -2", "Green -2 -3"];
        let erase = |n: i32| cmd(ERASE_PICTURE, &[n], "");
        for (erased, record) in [
            (&[][..], 1),
            (&[2][..], 2),
            (&[4, 2][..], 2),
            (&[2, 3][..], 3),
        ] {
            let mut page: Vec<Command> = erased.iter().map(|&n| erase(n)).collect();
            page.push(pbg("Green"));
            let (code, losses) = losses_on_a_map_carrying(&game, &page, &drawings);
            let code = code.unwrap();
            assert_eq!(code[code.len() - 2], record, "{erased:?}: {code:?}");
            assert!(losses
                .iter()
                .all(|l| l.kind != crate::losses::PANORAMA_NOT_CHANGED));
        }
        // And with the one the page put in another's place: the dream of
        // Desert Nightmare's map 34, whose light changes under one number
        // and the panorama asked for is twice the same.
        let drawings = ["Own", "Green", "Green 1=Door", "Green 1=Room"];
        let show = |indent: i32, name: &str| Command {
            indent,
            ..cmd(
                SHOW_PICTURE,
                &[1, 0, 160, 120, 0, 100, 30, 1, 100, 100, 100, 100, 0, 0],
                name,
            )
        };
        let records = |page: &[Command]| -> Vec<u8> {
            let code = losses_on_a_map_carrying(&game, page, &drawings).0.unwrap();
            code.chunks(7)
                .filter(|c| c[0] == OP_PANORAMA)
                .map(|c| c[6])
                .collect()
        };
        assert_eq!(
            records(&[show(0, "door"), pbg("Green"), show(0, "Room"), pbg("Green")]),
            [2, 3]
        );
        assert_eq!(records(&[show(0, "Dark"), pbg("Green")]), [1]);
        assert_eq!(records(&[show(1, "Door"), pbg("Green")]), [1]);
        let (code, losses) = losses_on_a_map_carrying(&game, &[pbg("Elsewhere")], &carried);
        assert_eq!(
            code.unwrap(),
            [OP_PANORAMA, 3, 0xF0, 0xFF, 0, 0, KEEP_PANORAMA, OP_DONE]
        );
        assert_eq!(
            losses.iter().map(|l| l.kind).collect::<Vec<_>>(),
            ["panorama-not-changed"]
        );
        let (code, losses) = losses_on_a_map_carrying(&game, &[pbg("")], &carried);
        assert_eq!(code.unwrap()[6], KEEP_PANORAMA);
        assert!(losses.is_empty());
        // A map that carries only its own keeps it, as before.
        let (code, losses) = losses_on_a_map(&game, &[pbg("Zounds_DesertPan")]);
        assert_eq!(code.unwrap()[6], KEEP_PANORAMA);
        assert_eq!(losses.len(), 1);
    }

    /// After a `Teleport` to another map the picture is that map's, by its
    /// place there: Ib's doors. Only where the page is there for certain, and
    /// not in a parallel page, which does not go on on the other side.
    #[test]
    fn change_pbg_after_a_jump_numbers_the_destination_s_pictures() {
        let game = Game::default();
        let at = |indent: i32, c: Command| Command { indent, ..c };
        let jump = cmd(TELEPORT, &[8, 1, 2], "");
        let night = cmd(CHANGE_PBG, &[0; 6], "ThereByNight");
        let own = cmd(CHANGE_PBG, &[0; 6], "Mine");
        let carried = ["Own", "Mine"];
        // The loops' bit 2, as `records` puts it.
        const THERE: u8 = 0x40;
        // The record each `OP_PANORAMA` carries, less one that keeps it; none
        // loops, and the ones after the jump say they are.
        let records = |commands: &[Command]| {
            let (code, losses) = losses_on_a_map_carrying(&game, commands, &carried);
            let code = code.unwrap();
            let found: Vec<u8> = code
                .windows(7)
                .filter(|w| w[0] == OP_PANORAMA && w[1] & !4 == 0 && w[2..6] == [0; 4])
                .map(|w| w[6] | (w[1] << 4))
                .collect();
            (found, losses.iter().map(|l| l.kind).collect::<Vec<_>>())
        };
        assert_eq!(
            records(&[own.clone(), jump.clone(), night.clone()]),
            (vec![1, THERE | 1], vec![])
        );
        // This map's picture is not one of the other's.
        assert_eq!(
            records(&[jump.clone(), own.clone()]),
            (vec![KEEP_PANORAMA], vec!["panorama-not-changed"])
        );
        // In the branch that jumps, and past its end, where a page that did
        // not jump comes too.
        let branch = cmd(COND_BRANCH, &[2, 30, 1, 0, 0, 0], "");
        assert_eq!(
            records(&[
                branch.clone(),
                at(1, jump.clone()),
                at(1, night.clone()),
                cmd(COND_END, &[], ""),
                night.clone(),
            ]),
            (vec![THERE | 1, KEEP_PANORAMA], vec!["panorama-not-changed"])
        );
        // And in an else that jumps there too.
        assert_eq!(
            records(&[
                branch,
                at(1, jump.clone()),
                at(1, night.clone()),
                cmd(COND_ELSE, &[], ""),
                at(1, jump),
                at(1, night),
                cmd(COND_END, &[], ""),
            ]),
            (vec![THERE | 1, THERE | 1], vec![])
        );
    }

    /// A command compiled with less, whose loss the tests below place: the
    /// inn's song, which `ChangeSystemBGM` does not change.
    /// A game whose items go up to 500, Frozen World's: `Game::default()`
    /// has none, and so no inventory.
    fn with_items() -> Game {
        Game {
            items_n: 501,
            ..Game::default()
        }
    }

    fn inn_song() -> Command {
        cmd(CHANGE_SYSTEM_BGM, &[2, 0, 100, 100, 50], "Inn")
    }

    #[test]
    fn a_repeating_route_says_so_in_its_frequency() {
        let route = |repeat: i32| {
            losses_on_a_map(
                &Game::default(),
                &[cmd(MOVE_EVENT, &[ROUTE_HERO as i32, 6, repeat, 0, 1], "")],
            )
        };
        let (once, losses) = route(0);
        assert_eq!(once.unwrap()[..4], [OP_ROUTE, 0, 6, 1]);
        assert!(losses.is_empty());
        let (repeats, losses) = route(1);
        assert_eq!(repeats.unwrap()[..4], [OP_ROUTE, 0, 6 | ROUTE_REPEATS, 1]);
        assert!(losses.is_empty(), "{losses:?}");
    }

    #[test]
    fn what_is_compiled_with_less_is_noted_where_it_is() {
        let route = cmd(
            MOVE_EVENT,
            &[ROUTE_HERO as i32, route::FREQUENCY, 0, 0, 40],
            "",
        );
        let (code, losses) = losses_on_a_map(&Game::default(), &[inn_song(), route]);
        assert!(code.is_some());
        let kinds: Vec<(&str, Option<usize>)> =
            losses.iter().map(|l| (l.kind, l.path[0].1)).collect();
        assert_eq!(
            kinds,
            [
                ("system-bgm-not-changed", Some(0)),
                ("route-transparency-all-or-nothing", Some(1))
            ]
        );
        let json = losses[0].to_json();
        assert_eq!(
            (
                &json["map"],
                &json["event"],
                &json["page"],
                &json["x"],
                &json["y"],
                &json["name"]
            ),
            (
                &json!(5),
                &json!(1),
                &json!(1),
                &json!(2),
                &json!(3),
                &json!("ChangeSystemBGM")
            )
        );
    }

    #[test]
    fn a_page_that_does_not_compile_loses_nothing() {
        // It does not run: its losses go with it, as its texts do.
        let (code, losses) = losses_on_a_map(&Game::default(), &[inn_song(), cmd(99999, &[], "")]);
        assert!(code.is_none());
        assert!(losses.is_empty(), "{losses:?}");
    }

    #[test]
    fn a_pasted_common_event_says_its_losses_under_the_call() {
        let mut game = Game::default();
        game.common_events.insert(
            4,
            CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1,
                commands: vec![inn_song()],
            },
        );
        let page = [cmd(WAIT, &[1], ""), cmd(CALL_EVENT, &[0, 4, 0], "")];
        let (_, losses) = losses_on_a_map(&game, &page);
        assert_eq!(losses.len(), 1);
        let json = losses[0].to_json();
        assert_eq!((&json["map"], &json["command"]), (&json!(5), &json!(1)));
        assert_eq!(json["via"], json!([{"common": 4, "command": 0}]));
        assert_eq!(json["kind"], "system-bgm-not-changed");
    }

    #[test]
    fn a_box_past_the_operand_still_compiles_while_measuring() {
        // `compile`'s first pass gathers the boxes without pairs and without
        // the operand's cap, and the bytecode it writes is thrown away; with
        // ABL's whole game the block passed 256 KB there and common event 12
        // stopped the cartridge. The box's offset still has to fit the word.
        use crate::messages::{Messages, Window};
        let game = Game::default();
        let indices = Indices::default();
        let sound = SoundSettings::default();
        let mut songs = Songs {
            current: Some(Package::Map(0)),
            ..Default::default()
        };
        let mut messages = Messages::measuring(1, Window::columns(39, 4));
        for k in 0..2000 {
            let line = format!("{k:>39}");
            assert!(messages.add(&[line.clone(), line]).is_ok());
        }
        assert!(messages.mark() > 0x10000);
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| Some(1),
            messages: Some(&mut messages),
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let map = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        let me = MapEvents::new(&map, None);
        let page = [cmd(SHOW_MESSAGE, &[], "one more box")];
        let code = compile_page(&mut ctx, &page, Some(me), 0, 0).unwrap();
        assert!(code.is_some());
    }

    /// The same page, on a map 5 whose only event is 1, **as that event's**:
    /// "this event" is somebody.
    fn as_the_only_event(commands: &[Command]) -> Option<Vec<u8>> {
        use crate::messages::{Messages, Window};
        let game = Game::default();
        let indices = Indices::default();
        let sound = SoundSettings::default();
        let mut songs = Songs {
            current: Some(Package::Map(0)),
            ..Default::default()
        };
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| Some(1),
            messages: Some(&mut messages),
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let map = watching(5, 123);
        let me = MapEvents::new(&map, None).for_event(1);
        compile_page(&mut ctx, commands, Some(me), 0, 0).unwrap()
    }

    #[test]
    fn a_jump_s_tail_is_the_straight_run_that_ends_its_page() {
        // Desert Nightmare's door: what follows the jump is a `ShowScreen`
        // and the page's end, three bytes the load carries alone.
        let jump = cmd(TELEPORT, &[7, 1, 2], "");
        let door = [
            cmd(ERASE_SCREEN, &[0], ""),
            cmd(WAIT, &[2], ""),
            jump.clone(),
            cmd(SHOW_SCREEN, &[0], ""),
        ];
        let code = on_a_map(&door).unwrap();
        let at = instructions(&code)
            .find(|&i| code[i] == OP_TELEPORT)
            .unwrap();
        assert_eq!(code[at + 7], 3);
        assert_eq!(&code[at + 8..], [OP_SHOW_SCREEN, TRANSITION_FADE, OP_DONE]);
        // Something that is not on the list after it —here another jump—:
        // 0, and the whole bytecode is carried; the second has its own.
        let code = on_a_map(&[jump.clone(), jump.clone()]).unwrap();
        assert_eq!((code[7], code[15]), (0, 1));
        // And a run longer than the buffer: 0 too. Thirteen switches are
        // 52 bytes.
        let on = cmd(CONTROL_SWITCHES, &[0, 11, 11, 0], "");
        let mut long = vec![jump.clone()];
        long.extend(std::iter::repeat_n(on.clone(), 13));
        assert_eq!(on_a_map(&long).unwrap()[7], 0);
        long.truncate(12);
        assert_eq!(on_a_map(&long).unwrap()[7], 45);
    }

    #[test]
    fn erasing_the_event_after_a_jump_is_nothing() {
        // After the jump "this event" is 0 —`OnMapChange`— and
        // `CommandEraseEvent` does nothing; before it, it would erase, which
        // the ROM does not do.
        let erase = cmd(ERASE_EVENT, &[], "");
        let jump = cmd(TELEPORT, &[7, 1, 2], "");
        assert_eq!(
            on_a_map(&[jump.clone(), erase.clone()]).unwrap(),
            [OP_TELEPORT, 1, 0, 1, 0, 2, 0, 1, OP_DONE]
        );
        // Before it, and as an event's own, it is no longer nothing: see the
        // next test.
        assert_ne!(as_the_only_event(&[erase, jump]), None);
    }

    #[test]
    fn a_teleport_s_facing_goes_in_its_own_opcode_and_keeping_it_in_the_old_one() {
        // RPG Maker 2003's fourth parameter, 1 to 4 up, right, down, left:
        // the runtime's 0 to 3, before the map. Zounds' debug door to Delmar
        // asks for up.
        for (rm2k, direction) in [(1, 0), (2, 1), (3, 2), (4, 3)] {
            let jump = cmd(TELEPORT, &[183, 4, 37, rm2k], "");
            assert_eq!(
                on_a_map(&[jump]).unwrap(),
                [OP_TELEPORT_FACING, direction, 1, 0, 4, 0, 37, 0, 1, OP_DONE],
                "facing {rm2k}"
            );
        }
        // 0 keeps it, and so does an RM2k `Teleport`, which has no fourth: the
        // same bytes as before there was a facing, so an RM2k game's
        // cartridge does not change. A number the editor does not write is
        // taken as keeping it, as in `teleport_facing`.
        for parameters in [&[183, 4, 37, 0][..], &[183, 4, 37], &[183, 4, 37, 5]] {
            assert_eq!(
                on_a_map(&[cmd(TELEPORT, parameters, "")]).unwrap(),
                [OP_TELEPORT, 1, 0, 4, 0, 37, 0, 1, OP_DONE],
                "{parameters:?}"
            );
        }
    }

    #[test]
    fn change_event_location_s_facing_turns_the_event_with_a_route() {
        // RPG Maker 2003's fifth parameter, 1 to 4 up, right, down, left:
        // after the place, a forced route of the one `face_*` at frequency
        // 8, on the same event. Zounds' map 13 places its event 20 facing
        // left.
        for (rm2k, face) in [(1, 12), (2, 13), (3, 14), (4, 15)] {
            let place = cmd(CHANGE_EVENT_LOCATION, &[10005, 0, 3, 4, rm2k], "");
            assert_eq!(
                as_the_only_event(&[place]).unwrap(),
                [OP_PLACE, 1, 3, 0, 4, 0, OP_ROUTE, 1, 8, 1, face, OP_DONE],
                "facing {rm2k}"
            );
        }
        // 0 keeps it, and so does an RM2k one, which has no fifth: the bytes
        // they always were.
        for parameters in [&[10005, 0, 3, 4][..], &[10005, 0, 3, 4, 0]] {
            assert_eq!(
                as_the_only_event(&[cmd(CHANGE_EVENT_LOCATION, parameters, "")]).unwrap(),
                [OP_PLACE, 1, 3, 0, 4, 0, OP_DONE],
                "{parameters:?}"
            );
        }
    }

    #[test]
    fn erasing_and_showing_the_screen_carry_what_the_rom_does() {
        // -1 is the teleport's, resolved by the ROM when it runs; 17 the
        // mosaic; 19 and past it the cut; the rest, the fade. The same
        // table as `ChangeScreenTransitions`.
        for (rm2k, kind) in [
            (-1, 0xFF),
            (0, 0),
            (5, 0),
            (16, 0),
            (17, 1),
            (19, 2),
            (20, 2),
        ] {
            assert_eq!(
                on_a_map(&[cmd(ERASE_SCREEN, &[rm2k], "")]).unwrap(),
                [OP_ERASE_SCREEN, kind, OP_DONE],
                "EraseScreen {rm2k}"
            );
            assert_eq!(
                on_a_map(&[cmd(SHOW_SCREEN, &[rm2k], "")]).unwrap(),
                [OP_SHOW_SCREEN, kind, OP_DONE],
                "ShowScreen {rm2k}"
            );
        }
        // They are no longer a debt: nothing to warn about.
        assert!(!ACCEPTED_UNDONE.contains(&ERASE_SCREEN));
        assert!(!ACCEPTED_UNDONE.contains(&SHOW_SCREEN));
    }

    #[test]
    fn erasing_the_event_is_erasing_this_events_row() {
        // `CommandEraseEvent` with 0 erases "this event" until the map is
        // loaded again. The target is the index plus one, as in `OP_ROUTE`:
        // event 1 is the first of the map's table.
        let erase = cmd(ERASE_EVENT, &[], "");
        assert_eq!(
            as_the_only_event(std::slice::from_ref(&erase)).unwrap(),
            [OP_ERASE_EVENT, 1, OP_DONE]
        );
        // A page that is nobody's has no event to erase, and is cut.
        assert_eq!(on_a_map(&[erase]), None);
    }

    #[test]
    fn erasing_the_event_in_a_common_event_is_nothing() {
        // `GetThisEventId` is 0 in a common event and the command returns
        // without erasing anyone: the quarry's timer, which is a common
        // event with the command in it.
        let mut game = Game::default();
        let on = cmd(CONTROL_SWITCHES, &[0, 11, 11, 0], "");
        game.common_events
            .insert(2, common(5, None, vec![cmd(ERASE_EVENT, &[], ""), on]));
        game.common_events
            .insert(4, common(3, Some(30), vec![call(2)]));
        let s = shared(&game);
        assert_eq!(s.bodies[0].1, [OP_SWITCH, 11, 0, 1, OP_RETURN]);
    }

    #[test]
    fn the_timer_branch_is_the_golds_question_with_its_own_kind() {
        let code = on_a_map(&[
            cmd(COND_BRANCH, &[2, 30, 1, 0, 0, 0], ""),
            cmd(COND_END, &[], ""),
        ]);
        assert_eq!(
            code.unwrap(),
            [OP_IF, COND_TIMER as u8, 30, 0, 1, 7, 0, OP_DONE]
        );
    }

    #[test]
    fn a_route_walks_every_move_on_events_and_on_the_hero() {
        // MoveEvent: (target, frequency, repeat, skippable, commands...). The
        // map's only event is 1, and its route target is 1: index plus one.
        let map = watching(5, 1);
        let route = |who: i32, commands: &[i32]| {
            let mut p = vec![who, 8, 0, 1];
            p.extend(commands);
            on_this_map(
                &Game::default(),
                &Indices::default(),
                &map,
                &[cmd(MOVE_EVENT, &p, "")],
            )
        };
        // 8 walks at random, 10 away from the hero and 22 turns away; 11
        // goes forward and 16 to 20 turn relative to the facing.
        let all = [8, 10, 22, 11, 16, 17, 18, 19, 20];
        let mut expected = vec![OP_ROUTE, 1, 8, all.len() as u8];
        expected.extend(all.map(|c| c as u8));
        expected.push(OP_DONE);
        assert_eq!(route(1, &all).unwrap(), expected);
        // On the hero the same, and the diagonals: The Book of Three's map
        // 22 walks Taran up and to the right four times.
        let hero = [4, 5, 6, 7, 8, 11, 16, 17, 18, 19, 20];
        let mut expected = vec![OP_ROUTE, 0, 8, hero.len() as u8];
        expected.extend(hero.map(|c| c as u8));
        expected.push(OP_DONE);
        assert_eq!(route(10001, &hero).unwrap(), expected);
        // What looks at the hero, on the hero, looks at himself: toward is
        // down and away is up. Hen Wen's second page turns him with a 22.
        assert_eq!(
            route(10001, &[9, 10, 21, 22]).unwrap(),
            [OP_ROUTE, 0, 8, 4, 2, 0, 14, 12, OP_DONE]
        );
        // Inside a jump too, where the commands only add up, but for forward:
        // see `route::not_in_a_jump`.
        for command in [8, 9, 10] {
            assert_eq!(
                route(1, &[24, command, 25]).unwrap(),
                [OP_ROUTE, 1, 8, 3, 24, command as u8, 25, OP_DONE]
            );
        }
        assert_eq!(
            route(10001, &[24, 8, 25]).unwrap(),
            [OP_ROUTE, 0, 8, 3, 24, 8, 25, OP_DONE]
        );
        for who in [1, 10001] {
            assert_eq!(route(who, &[24, 11, 25]), None, "forward in a jump");
        }
        // A graphic there is not changed, as RM2k's jump runs none: its
        // index would be one more move of the sum.
        assert_eq!(
            route(1, &[24, 34, 1, 65, 0, 2, 25]).unwrap(),
            [OP_ROUTE, 1, 8, 3, 24, 2, 25, OP_DONE]
        );
        assert_eq!(
            route(10001, &[24, 9, 4, 25]).unwrap(),
            [OP_ROUTE, 0, 8, 4, 24, 2, 4, 25, OP_DONE]
        );
    }

    #[test]
    fn a_route_turns_switches_with_their_number_after_the_code() {
        // Zounds' map 103: the falling chest's route ends with switch 171 on,
        // which RM2k's seven-bit integers write as 129, 43.
        let map = watching(5, 1);
        let indices = Indices {
            switch_top: 1100,
            ..Indices::default()
        };
        let route = |who: i32, commands: &[i32]| {
            let mut p = vec![who, 8, 0, 1];
            p.extend(commands);
            on_this_map(&Game::default(), &indices, &map, &[cmd(MOVE_EVENT, &p, "")])
        };
        assert_eq!(
            route(1, &[2, 32, 129, 43]).unwrap(),
            [OP_ROUTE, 1, 8, 4, 2, 32, 171, 0, OP_DONE]
        );
        // Off, past 255, on the hero too.
        assert_eq!(
            route(10001, &[33, 136, 4]).unwrap(),
            [OP_ROUTE, 0, 8, 3, 33, 4, 4, OP_DONE]
        );
        // Inside a jump RM2k does not run it: dropped, and its number with it.
        assert_eq!(
            route(1, &[24, 32, 5, 2, 25]).unwrap(),
            [OP_ROUTE, 1, 8, 3, 24, 2, 25, OP_DONE]
        );
        // A switch past the game's table leaves the page out, as
        // `ControlSwitches` does.
        assert_eq!(route(1, &[32, 136, 77]), None);
    }

    #[test]
    fn a_compiled_route_walks_with_its_operands() {
        // What `compile_route` writes and what `route::path_commands` reads
        // agree on the operand widths: switch 34 on, a sound, switch 290
        // off —both low bytes 34— and a step down.
        let map = watching(5, 1);
        let indices = Indices {
            switch_top: 1100,
            ..Indices::default()
        };
        let mut p = vec![ROUTE_HERO as i32, 8, 0, 1, 32, 34, 35, 1, 120, 100, 100, 50];
        p.extend([33, 130, 34, 2]);
        let code =
            on_this_map(&Game::default(), &indices, &map, &[cmd(MOVE_EVENT, &p, "")]).unwrap();
        let paths = hero_paths(&code);
        assert_eq!(paths.len(), 1);
        let walked: Vec<(i32, Vec<u8>)> = route::path_commands(&paths[0])
            .map(|(c, operands)| (c, operands.to_vec()))
            .collect();
        assert_eq!(walked.len(), 4, "{:?}", paths[0]);
        assert_eq!(walked[0], (32, vec![34, 0]));
        assert_eq!(walked[1].0, 35);
        assert_eq!(walked[1].1.len(), 2);
        assert_eq!(walked[2], (33, vec![34, 1]));
        assert_eq!(walked[3], (2, vec![]));
    }

    #[test]
    fn a_route_raises_and_lowers_the_transparency() {
        // ABL's map 2: five 40s fade each screen into the panorama, and five
        // 41s bring it back. On the hero too. Inside a jump RM2k does not
        // run them, so they are dropped there.
        let map = watching(5, 1);
        let route = |who: i32, commands: &[i32]| {
            let mut p = vec![who, 8, 0, 0];
            p.extend(commands);
            on_this_map(
                &Game::default(),
                &Indices::default(),
                &map,
                &[cmd(MOVE_EVENT, &p, "")],
            )
        };
        assert_eq!(
            route(1, &[40, 40, 40, 40, 40]).unwrap(),
            [OP_ROUTE, 1, 8, 5, 40, 40, 40, 40, 40, OP_DONE]
        );
        assert_eq!(
            route(10001, &[41, 2]).unwrap(),
            [OP_ROUTE, 0, 8, 2, 41, 2, OP_DONE]
        );
        assert_eq!(
            route(1, &[24, 40, 2, 25]).unwrap(),
            [OP_ROUTE, 1, 8, 3, 24, 2, 25, OP_DONE]
        );
    }

    #[test]
    fn hiding_and_showing_the_hero_is_one_opcode() {
        // `PlayerVisibility`: parameter 0 is 0 to hide him —RM2k's
        // "transparent"— and 1 to show him.
        for (parameter, visible) in [(0, 0), (1, 1)] {
            let code = on_a_map(&[cmd(PLAYER_VISIBILITY, &[parameter], "")]);
            assert_eq!(code.unwrap(), [OP_HERO_VISIBLE, visible, OP_DONE]);
        }
    }

    #[test]
    fn the_direction_branch_asks_the_hero_or_an_event() {
        // `ConditionalBranch` case 6: (6, character, direction, ...). The
        // hero is target 0 and an event its index plus one, as in a route.
        let map = watching(5, 1);
        let ask = |who: i32| {
            on_this_map(
                &Game::default(),
                &Indices::default(),
                &map,
                &[
                    cmd(COND_BRANCH, &[6, who, 2, 0, 0, 0], ""),
                    cmd(COND_END, &[], ""),
                ],
            )
        };
        assert_eq!(ask(10001).unwrap(), [OP_IF_FACING, 0, 2, 5, 0, OP_DONE]);
        assert_eq!(ask(1).unwrap(), [OP_IF_FACING, 1, 2, 5, 0, OP_DONE]);
        // An event the map does not have faces nowhere, as in RM2k: to the
        // `else`, or the end.
        assert_eq!(ask(77).unwrap(), [OP_GOTO, 3, 0, OP_DONE]);
    }

    /// A box of these lines and then a choice of `options` options.
    fn question_of(lines: &[&str], options: usize) -> Vec<Command> {
        let mut out = Vec::new();
        for (k, text) in lines.iter().enumerate() {
            let code = if k == 0 { SHOW_MESSAGE } else { SHOW_MESSAGE_2 };
            out.push(cmd(code, &[], text));
        }
        out.push(cmd(SHOW_CHOICE, &[0], "options"));
        for n in 0..options {
            out.push(Command::new(
                SHOW_CHOICE_OPTION,
                0,
                &format!("Option {n}"),
                vec![n as i32],
            ));
            out.push(Command::new(END, 1, "", vec![]));
        }
        out.push(cmd(SHOW_CHOICE_END, &[], ""));
        out
    }

    fn question(lines: usize, options: usize) -> Vec<Command> {
        let texts: Vec<String> = (0..lines).map(|k| format!("Line {k}")).collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        question_of(&texts, options)
    }

    #[test]
    fn a_choice_that_fits_goes_under_its_message() {
        // RPG_RT's `4 - pm.NumLines()`: up to four lines in all, one box.
        for (lines, options) in [(1, 3), (2, 2), (3, 1), (1, 2)] {
            let code = on_a_map(&question(lines, options)).unwrap();
            assert_eq!(code[0], OP_ASK, "{lines} lines and {options} options");
            assert_eq!(&code[3..6], [lines as u8, options as u8, 0]);
            assert_eq!(instruction_size(&code, 0), 6 + 4 * options);
            assert!(!instructions(&code).any(|k| code[k] == OP_MESSAGE));
        }
        // One that does not fit is a box of its own, after the message's.
        for (lines, options) in [(2, 3), (3, 2), (4, 1), (1, 4)] {
            let code = on_a_map(&question(lines, options)).unwrap();
            assert_eq!(code[0], OP_MESSAGE, "{lines} lines and {options} options");
            assert_eq!(&code[3..6], [OP_CHOICE, options as u8, 0]);
        }
        // And a choice with something between it and the message is too.
        let mut apart = question(1, 2);
        apart.insert(1, cmd(WAIT, &[1], ""));
        let code = on_a_map(&apart).unwrap();
        assert_eq!(code[0], OP_MESSAGE);
        assert!(!instructions(&code).any(|k| code[k] == OP_ASK));
    }

    #[test]
    fn a_question_a_face_makes_too_long_is_its_own_box() {
        use crate::messages::{Messages, Window};
        let game = Game::default();
        let faces = Indices {
            faces: vec![("Jack".into(), 0, false)],
            ..Default::default()
        };
        let compiled = |commands: &[Command]| -> Vec<u8> {
            let sound = SoundSettings::default();
            let mut messages = Messages::new(1, Window::columns(39, 4));
            let mut ctx = Ctx {
                game: &game,
                indices: &faces,
                sound: &sound,
                map_index: &|_| None,
                messages: Some(&mut messages),
                songs: None,
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            compile_page(&mut ctx, commands, None, 0, 0)
                .unwrap()
                .unwrap()
        };
        let long = "a".repeat(30); // one line whole, two with a face
                                   // One line, two with the face, and two options: four, one box.
        let code = compiled(&question_of(&[&long], 2));
        assert_eq!(code[0], OP_ASK);
        assert_eq!(code[3], 2, "the options go under the face's two lines");
        // Two lines, four with the face: RPG_RT joins them, the console's
        // box has no room left, and the choice is a box of its own.
        let code = compiled(&question_of(&[&long, &long], 2));
        assert_eq!(code[0], OP_MESSAGE);
        assert!(instructions(&code).any(|k| code[k] == OP_CHOICE));
        assert!(!instructions(&code).any(|k| code[k] == OP_ASK));
        // Three lines, two boxes with the face —four and two—: the second
        // has room for one option.
        let code = compiled(&question_of(&[&long, &long, &long], 1));
        let ops: Vec<u8> = instructions(&code).map(|k| code[k]).collect();
        assert_eq!(&ops[..2], [OP_MESSAGE, OP_ASK]);
    }

    #[test]
    fn cancelling_past_the_options_runs_none() {
        // Two options and `cancel_type` 4: three entries, the cancel byte
        // says the third is cancel's, and it jumps to the end of the choice.
        let mut choice = vec![cmd(SHOW_CHOICE, &[4], "A/B")];
        for (n, text) in ["A", "B"].iter().enumerate() {
            choice.push(Command::new(SHOW_CHOICE_OPTION, 0, text, vec![n as i32]));
            choice.push(Command::new(END, 1, "", vec![]));
        }
        choice.push(cmd(SHOW_CHOICE_END, &[], ""));
        let code = on_a_map(&choice).unwrap();
        assert_eq!(&code[..3], [OP_CHOICE, 3, 0xFF]);
        assert_eq!(instruction_size(&code, 0), 3 + 4 * 3);
        let entry =
            |k: usize| u16::from_le_bytes([code[3 + 4 * k + 2], code[3 + 4 * k + 3]]) as usize;
        let end = code.len() - 1;
        assert_eq!(entry(2), end, "cancel lands after the choice");
        assert!(entry(0) < entry(1) && entry(1) <= end);
    }

    #[test]
    fn cancelling_runs_the_cancel_branch() {
        // `cancel_type` 5 and a `ShowChoiceOption` with index 4: the cursor
        // walks the options, and the entry past them, cancel's, lands on the
        // branch's body. It is The Book of Three's "All Five Dreams", with
        // four options; Sunset and Vampires Dawn have it with two and three.
        for texts in [&["A", "B"][..], &["A", "B", "C", "D"][..]] {
            let mut choice = vec![cmd(SHOW_CHOICE, &[5], &texts.join("/"))];
            for (n, text) in texts.iter().chain(&[""]).enumerate() {
                let n = if n == texts.len() { 4 } else { n };
                choice.push(Command::new(SHOW_CHOICE_OPTION, 0, text, vec![n as i32]));
                choice.push(Command::new(
                    CONTROL_SWITCHES,
                    1,
                    "",
                    vec![0, n as i32 + 1, n as i32 + 1, 0],
                ));
                choice.push(Command::new(END, 1, "", vec![]));
            }
            choice.push(cmd(SHOW_CHOICE_END, &[], ""));
            let code = on_a_map(&choice).unwrap();
            let entries = texts.len() + 1;
            assert_eq!(&code[..3], [OP_CHOICE, entries as u8, 0xFF]);
            assert_eq!(instruction_size(&code, 0), 3 + 4 * entries);
            let entry =
                |k: usize| u16::from_le_bytes([code[3 + 4 * k + 2], code[3 + 4 * k + 3]]) as usize;
            for k in 1..entries {
                assert!(entry(k - 1) < entry(k), "the bodies go in order");
            }
            let end = code.len() - 1;
            assert!(
                entry(entries - 1) < end,
                "cancel lands on its branch, not on the end"
            );
            // The last body is the cancel branch's: it reaches the end of
            // the choice without a jump, and the one before ends in a jump
            // to the end.
            let before = entry(entries - 1) - 3;
            assert_eq!(code[before], OP_GOTO);
            assert_eq!(
                u16::from_le_bytes([code[before + 1], code[before + 2]]) as usize,
                end
            );
        }
        // Two cancel branches do not compile.
        let mut twice = vec![cmd(SHOW_CHOICE, &[5], "A")];
        for n in [0, 4, 4] {
            twice.push(Command::new(SHOW_CHOICE_OPTION, 0, "", vec![n]));
            twice.push(Command::new(END, 1, "", vec![]));
        }
        twice.push(cmd(SHOW_CHOICE_END, &[], ""));
        assert_eq!(on_a_map(&twice), None);
    }

    fn label(n: i32, indent: i32) -> Command {
        Command::new(LABEL, indent, "", vec![n])
    }

    fn jump(n: i32, indent: i32) -> Command {
        Command::new(JUMP_TO_LABEL, indent, "", vec![n])
    }

    /// Switch 1 on, at this indentation: two bytes of something that is
    /// not a jump.
    fn switch_on(indent: i32) -> Command {
        Command::new(CONTROL_SWITCHES, indent, "", vec![0, 1, 1, 0])
    }

    fn branch(code: i32, indent: i32) -> Command {
        let parameters = if code == COND_BRANCH {
            vec![0, 1, 0, 0, 0, 0]
        } else {
            vec![]
        };
        Command::new(code, indent, "", parameters)
    }

    /// Where each `OP_GOTO` of the code goes, in order.
    fn gotos(code: &[u8]) -> Vec<usize> {
        let mut out = vec![];
        let mut at = 0;
        while at < code.len() {
            if code[at] == OP_GOTO {
                out.push(u16::from_le_bytes([code[at + 1], code[at + 2]]) as usize);
            }
            at += instruction_size(code, at);
        }
        out
    }

    #[test]
    fn a_jump_forward_lands_on_its_label() {
        let code = on_a_map(&[jump(1, 0), switch_on(0), label(1, 0), switch_on(0)]).unwrap();
        let on = on_a_map(&[switch_on(0)]).unwrap().len() - 1;
        assert_eq!(code[0], OP_GOTO);
        assert_eq!(gotos(&code), [3 + on]);
        assert_eq!(code.len(), 3 + 2 * on + 1);
    }

    #[test]
    fn a_jump_back_lands_on_its_label() {
        let code = on_a_map(&[switch_on(0), label(1, 0), switch_on(0), jump(1, 0)]).unwrap();
        let on = on_a_map(&[switch_on(0)]).unwrap().len() - 1;
        assert_eq!(gotos(&code), [on]);
    }

    #[test]
    fn a_jump_out_of_a_branch_lands_past_its_end() {
        // From inside two branches to after them.
        let code = on_a_map(&[
            branch(COND_BRANCH, 0),
            branch(COND_BRANCH, 1),
            jump(1, 2),
            branch(COND_END, 1),
            branch(COND_END, 0),
            label(1, 0),
            switch_on(0),
        ])
        .unwrap();
        let end = code.len() - 1 - (on_a_map(&[switch_on(0)]).unwrap().len() - 1);
        assert_eq!(gotos(&code), [end]);
    }

    #[test]
    fn the_first_label_with_the_number_wins_wherever_it_is() {
        // Two labels 1, one before the jump and one after it, and one deeper:
        // RM2k searches from the top and looks only at the number.
        let code = on_a_map(&[
            switch_on(0),
            label(1, 0),
            jump(1, 0),
            label(1, 0),
            switch_on(0),
        ])
        .unwrap();
        let on = on_a_map(&[switch_on(0)]).unwrap().len() - 1;
        assert_eq!(gotos(&code), [on]);
    }

    #[test]
    fn a_jump_to_a_label_the_page_does_not_have_does_nothing() {
        let code = on_a_map(&[jump(7, 0), switch_on(0)]).unwrap();
        assert_eq!(code, on_a_map(&[switch_on(0)]).unwrap());
    }

    #[test]
    fn a_jump_into_the_last_body_of_a_block_compiles() {
        // Into the `else`: after the body comes the
        // `EndBranch`, which does nothing in RM2k either.
        let page = [
            jump(1, 0),
            branch(COND_BRANCH, 0),
            switch_on(1),
            branch(COND_ELSE, 0),
            label(1, 1),
            switch_on(1),
            branch(COND_END, 0),
        ];
        let code = on_a_map(&page).unwrap();
        // The jump, the branch, its body and the `else`'s jump: the label
        // is after them.
        let goto = gotos(&code);
        assert_eq!(goto.len(), 2);
        assert_eq!(
            goto[0],
            goto[1] - (on_a_map(&[switch_on(0)]).unwrap().len() - 1)
        );
        // And into a branch without `else`.
        let code = on_a_map(&[
            jump(1, 0),
            branch(COND_BRANCH, 0),
            label(1, 1),
            switch_on(1),
            branch(COND_END, 0),
        ]);
        assert!(code.is_some());
    }

    /// A branch with label 1 in its true body, and an `else`.
    fn jumped_into() -> Vec<Command> {
        vec![
            branch(COND_BRANCH, 0),
            label(1, 1),
            switch_on(1),
            branch(COND_ELSE, 0),
            switch_on(1),
            branch(COND_END, 0),
        ]
    }

    #[test]
    fn a_jump_into_a_body_that_is_not_the_last_compiles_if_the_rest_is_skipped() {
        // From another block's body, which cleared the sub-index: The
        // Longing Ribbon's and The Way's.
        let code = on_a_map(
            &[
                vec![branch(COND_BRANCH, 0), jump(1, 1), branch(COND_END, 0)],
                jumped_into(),
            ]
            .concat(),
        )
        .unwrap();
        // The jump lands on the true body, whose end jumps past the `else`.
        let on = on_a_map(&[switch_on(0)]).unwrap().len() - 1;
        let end = code.len() - 1;
        assert_eq!(gotos(&code), [end - 2 * on - 3, end]);
        // From nothing, or past a false branch without `else`, whose number
        // is the `else`'s.
        let from_nothing = [vec![jump(1, 0)], jumped_into()].concat();
        assert_eq!(on_a_map(&from_nothing), None);
        let past_a_branch = [
            vec![
                branch(COND_BRANCH, 0),
                switch_on(1),
                branch(COND_END, 0),
                jump(1, 0),
            ],
            jumped_into(),
        ]
        .concat();
        assert_eq!(on_a_map(&past_a_branch), None);
    }

    #[test]
    fn a_jump_between_two_bodies_of_a_block_compiles() {
        // From the `else` to the true body: Ib's panel, map 139.
        let between = [
            branch(COND_BRANCH, 0),
            label(1, 1),
            switch_on(1),
            branch(COND_ELSE, 0),
            label(2, 1),
            jump(1, 1),
            branch(COND_END, 0),
        ];
        let code = on_a_map(&between).unwrap();
        // The true body's end jumps past the `else`, and the `else` back to
        // the true body: before it, its own jump and that end's.
        let on = on_a_map(&[switch_on(0)]).unwrap().len() - 1;
        let end = code.len() - 1;
        assert_eq!(gotos(&code), [end, end - 2 * 3 - on]);
        // Jumped into past a false branch, the `else` runs again in RM2k.
        let dirty = [
            &[
                branch(COND_BRANCH, 0),
                switch_on(1),
                branch(COND_END, 0),
                jump(2, 0),
            ],
            &between[..],
        ]
        .concat();
        assert_eq!(on_a_map(&dirty), None);
        // Jumped into from nothing, its sub-index is taken to be clear for
        // the jump between the two; the one that comes in lands in the last.
        assert!(on_a_map(&[&[jump(2, 0)], &between[..]].concat()).is_some());
    }

    #[test]
    fn a_jump_into_a_choices_option_compiles_by_where_it_comes_from() {
        let choice = |at: usize, what: Command| {
            let mut out = vec![cmd(SHOW_CHOICE, &[0], "A/B")];
            for (n, text) in ["A", "B"].iter().enumerate() {
                out.push(Command::new(SHOW_CHOICE_OPTION, 0, text, vec![n as i32]));
                if n == at {
                    out.push(what.clone());
                }
                out.push(Command::new(END, 1, "", vec![]));
            }
            out.push(cmd(SHOW_CHOICE_END, &[], ""));
            out
        };
        // From before the choice, into the last one only.
        let from_nothing = |at| [vec![jump(1, 0)], choice(at, label(1, 1))].concat();
        assert_eq!(on_a_map(&from_nothing(0)), None);
        assert!(on_a_map(&from_nothing(1)).is_some());
        // From the second option into the first: Ib's flower, map 33.
        let mut both = choice(0, label(1, 1));
        let second = both
            .iter()
            .rposition(|c| c.code == SHOW_CHOICE_OPTION)
            .unwrap();
        both.insert(second + 1, jump(1, 1));
        assert!(on_a_map(&both).is_some());
    }

    #[test]
    fn a_jump_inside_the_same_body_needs_nothing_else() {
        // Both inside the true body of a branch with `else`: the label is in
        // a body that is not the last, but the jump is in it too.
        let code = on_a_map(&[
            branch(COND_BRANCH, 0),
            label(1, 1),
            switch_on(1),
            jump(1, 1),
            branch(COND_ELSE, 0),
            branch(COND_END, 0),
        ])
        .unwrap();
        assert_eq!(gotos(&code)[0], 7);
    }

    /// Variable 143 in slot 3, as a door that asks for a number needs it.
    fn with_the_password() -> Indices {
        Indices {
            variables: BTreeMap::from([(143, 3)]),
            ..Default::default()
        }
    }

    #[test]
    fn a_number_goes_in_the_window_of_the_message_before_it() {
        // Two lines, and six digits into variable 143.
        let page = [
            cmd(SHOW_MESSAGE, &[], "VOICE"),
            cmd(SHOW_MESSAGE_2, &[], "What is the secret number?"),
            cmd(INPUT_NUMBER, &[6, 143], ""),
        ];
        let code = on_a_map_with(&with_the_password(), &page).unwrap();
        // The high word's slot is the variable's own: it is not wide.
        assert_eq!(code, [OP_NUMBER, 3, 0, 6, 3, 0, 0, 0, OP_DONE]);
        assert_eq!(instruction_size(&code, 0), 8);
    }

    /// The box of a number's message types its colours, waits and speeds as
    /// a `ShowMessage` does: Ib's password door says with them which number
    /// goes where.
    #[test]
    fn a_number_s_message_keeps_its_colours_and_waits() {
        let number = |text: &str| {
            losses_on_a_map(
                &Game::default(),
                &[cmd(SHOW_MESSAGE, &[], text), cmd(INPUT_NUMBER, &[3, 7], "")],
            )
        };
        let (code, losses) = number("\\c[18]X\\c[0] x \\.\\s[3]X = ?");
        assert_eq!(code.unwrap()[0], OP_NUMBER);
        let dropped: Vec<&str> = losses.iter().map(|l| l.text.as_str()).collect();
        assert!(dropped.is_empty(), "{dropped:?}");
        // The gold window is still no message's here.
        let (_, losses) = number("\\$How much?");
        assert_eq!(losses.len(), 1);
    }

    #[test]
    fn a_number_on_its_own_goes_in_a_box_with_no_lines() {
        // Desert Nightmare's safe (map 28, event 12, page 3): the message
        // closes, the face changes, and only then the `InputNumber`, which
        // in RPG_RT is a window with the digits on its first line.
        let page = [
            cmd(SHOW_MESSAGE, &[], "( A safe... )"),
            cmd(CHANGE_FACE_GRAPHIC, &[0, 0, 0], ""),
            cmd(INPUT_NUMBER, &[5, 143], ""),
        ];
        let code = on_a_map_with(&with_the_password(), &page).unwrap();
        let at = code.iter().position(|&b| b == OP_NUMBER).unwrap();
        assert_eq!(code[at..at + 6], [OP_NUMBER, 3, 0, 5, 3, 0]);
        // Its box is another one than the message's, and has no lines.
        assert_eq!(code[0], OP_MESSAGE);
        assert_ne!(code[1..3], code[at + 6..at + 8]);
        let alone =
            on_a_map_with(&with_the_password(), &[cmd(INPUT_NUMBER, &[5, 143], "")]).unwrap();
        assert_eq!(alone[..6], [OP_NUMBER, 3, 0, 5, 3, 0]);
    }

    #[test]
    fn a_number_the_rom_cannot_show_does_not_compile() {
        let indices = with_the_password();
        let message = |lines: usize| -> Vec<Command> {
            (0..lines)
                .map(|k| {
                    cmd(
                        if k == 0 { SHOW_MESSAGE } else { SHOW_MESSAGE_2 },
                        &[],
                        "line",
                    )
                })
                .collect()
        };
        let input = |digits: i32| cmd(INPUT_NUMBER, &[digits, 143], "");
        // After four lines it does not fit in the message's window, so it
        // is one on its own: the message, and then a box with no lines.
        let mut four = message(4);
        four.push(input(4));
        let code = on_a_map_with(&indices, &four).unwrap();
        assert_eq!(code[0], OP_MESSAGE);
        assert_eq!(code[3], OP_NUMBER);
        let mut three = message(3);
        three.push(input(4));
        assert_eq!(on_a_map_with(&indices, &three).unwrap()[0], OP_NUMBER);
        // Seven digits are RPG_RT's most, and the ROM's line takes them;
        // eight, no, and nor does zero.
        let mut seven = message(1);
        seven.push(input(7));
        assert!(on_a_map_with(&indices, &seven).is_some());
        let mut eight = message(1);
        eight.push(input(8));
        assert_eq!(on_a_map_with(&indices, &eight), None);
        assert_eq!(on_a_map_with(&indices, &[input(0)]), None);
    }

    fn with_a_wide_safe() -> Indices {
        Indices {
            variables: BTreeMap::from([(207, 3)]),
            wide: BTreeMap::from([(207, 9)]),
            ..Default::default()
        }
    }

    #[test]
    fn a_set_to_a_constant_writes_a_wide_variables_high_word() {
        // Ib's "Inherited Reset" sets a range with the wide one in it to 0:
        // the low word is the variable's own `OP_VAR`, and after it the
        // high word to the constant's sign. Here one variable, -5.
        let code = on_a_map_with(
            &with_a_wide_safe(),
            &[cmd(CONTROL_VARS, &[0, 207, 207, 0, 0, -5, 0], "")],
        )
        .unwrap();
        let high = [
            OP_VAR,
            9,
            0,
            VAR_SET as u8,
            VAR_CONSTANT as u8,
            0xFF,
            0xFF,
            0,
            0,
        ];
        assert_eq!(code[code.len() - 1 - high.len()..code.len() - 1], high);
        assert_eq!(code[..3], [OP_VAR, 3, 0]);
        // An add leaves the high word alone: such a variable is never wide.
        let add = on_a_map_with(
            &with_a_wide_safe(),
            &[cmd(CONTROL_VARS, &[0, 207, 207, 1, 0, 1, 0], "")],
        )
        .unwrap();
        assert_eq!(add.len(), high.len() + 1);
    }

    #[test]
    fn a_wide_variable_takes_the_number_whole_and_compares_it_wide() {
        // Desert Nightmare's safe again: five digits into 207, and the
        // branch asks for 71456, which sixteen bits do not hold.
        let page = [
            cmd(INPUT_NUMBER, &[5, 207], ""),
            cmd(COND_BRANCH, &[1, 207, 0, 71456, CMP_EQUAL as i32, 1], ""),
            cmd(COND_END, &[], ""),
        ];
        let code = on_a_map_with(&with_a_wide_safe(), &page).unwrap();
        // The number goes to slot 3 and its high word to 9.
        assert_eq!(code[..6], [OP_NUMBER, 3, 0, 5, 9, 0]);
        // 71456 is $011720, and the destination is the end of the branch,
        // right after it.
        let end = (8 + 11) as u8;
        assert_eq!(
            code[8..],
            [
                OP_IF_WIDE,
                3,
                0,
                9,
                0,
                CMP_EQUAL as u8,
                0x20,
                0x17,
                0x01,
                end,
                0,
                OP_DONE
            ]
        );
        assert_eq!(instruction_size(&code, 8), 11);
        // A small constant goes wide too —the value is in two slots—, and
        // a negative one sign-extended; one past 24 bits does not compile.
        let branch = |value: i32| {
            on_a_map_with(
                &with_a_wide_safe(),
                &[
                    cmd(COND_BRANCH, &[1, 207, 0, value, 4, 1], ""),
                    cmd(COND_END, &[], ""),
                ],
            )
        };
        assert_eq!(
            branch(12).unwrap()[..9],
            [OP_IF_WIDE, 3, 0, 9, 0, 4, 12, 0, 0]
        );
        assert_eq!(
            branch(-2).unwrap()[..9],
            [OP_IF_WIDE, 3, 0, 9, 0, 4, 0xFE, 0xFF, 0xFF]
        );
        assert_eq!(branch(9_999_999), None);
    }

    #[test]
    fn equal_takes_a_constant_as_the_variables_sixteen_bits() {
        let indices = with_the_password();
        let branch = |comparison: i32, value: i32| {
            on_a_map_with(
                &indices,
                &[
                    cmd(COND_BRANCH, &[1, 143, 0, value, comparison, 1], ""),
                    cmd(COND_END, &[], ""),
                ],
            )
        };
        let code = branch(CMP_EQUAL as i32, 35421).unwrap();
        assert_eq!(
            &code[..7],
            [OP_IF_VAR, 3, 0, VAR_CONSTANT as u8, 0, 0x5D, 0x8A]
        );
        assert!(branch(CMP_NOT_EQUAL as i32, 35421).is_some());
        // Ordered, it would be signed; and 65535 is also everything an
        // `InputNumber` saturates to.
        assert_eq!(branch(1, 35421), None);
        assert_eq!(branch(CMP_EQUAL as i32, 65535), None);
        assert_eq!(branch(CMP_EQUAL as i32, 65536), None);
    }

    /// The four destinations of an `OP_BATTLE` at the start of `code`.
    fn battle_destinations(code: &[u8]) -> [usize; 4] {
        assert_eq!(code[0], OP_BATTLE);
        let at = |k: usize| u16::from_le_bytes([code[3 + 2 * k], code[4 + 2 * k]]) as usize;
        [at(0), at(1), at(2), at(3)]
    }

    #[test]
    fn escaping_with_escape_mode_1_ends_the_page() {
        // No handlers: escaping goes to the `OP_DONE` right after the
        // opcode, and winning to the command that follows it.
        let switch_on = cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], "");
        let game = Game::default();
        let code = compile_with(
            &game,
            &[
                cmd(ENEMY_ENCOUNTER, &[0, 82, 1, 1, 0, 0], "bg"),
                switch_on.clone(),
            ],
        )
        .unwrap()
        .unwrap();
        assert_eq!(code[11], OP_DONE);
        let [victory, escape, defeat, abort] = battle_destinations(&code);
        assert_eq!((victory, escape, defeat, abort), (12, 11, BATTLE_LOSE, 12));
        // `escape_mode` 0 keeps its shape —eleven bytes, and winning goes
        // on— and its escape says it cannot be taken.
        let code = compile_with(
            &game,
            &[cmd(ENEMY_ENCOUNTER, &[0, 82, 1, 0, 0, 0], "bg"), switch_on],
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            battle_destinations(&code),
            [11, BATTLE_NO_ESCAPE, BATTLE_LOSE, 11]
        );
    }

    #[test]
    fn escaping_with_escape_mode_1_ends_the_page_also_with_handlers() {
        // `defeat_mode` 1 brings the victory and defeat handlers. The block
        // ends in a jump over an `OP_DONE`, which is where escaping goes;
        // the bodies leave past it.
        let game = Game::default();
        let page = [
            cmd(ENEMY_ENCOUNTER, &[0, 82, 1, 1, 1, 0], "bg"),
            Command::new(VICTORY_HANDLER, 0, "", vec![]),
            Command::new(CONTROL_SWITCHES, 1, "", vec![0, 7, 7, 0]),
            Command::new(END, 1, "", vec![]),
            Command::new(DEFEAT_HANDLER, 0, "", vec![]),
            Command::new(CONTROL_SWITCHES, 1, "", vec![0, 8, 8, 0]),
            Command::new(END, 1, "", vec![]),
            Command::new(END_BATTLE, 0, "", vec![]),
        ];
        let code = compile_with(&game, &page).unwrap().unwrap();
        let [victory, escape, defeat, abort] = battle_destinations(&code);
        assert_eq!(code[escape], OP_DONE);
        assert_eq!(code[escape - 3], OP_GOTO);
        let past = escape + 1;
        assert_eq!(
            u16::from_le_bytes([code[escape - 2], code[escape - 1]]) as usize,
            past
        );
        assert_eq!(code[past], OP_DONE, "the page's own end");
        assert!(victory < defeat && defeat < escape);
        // A `TerminateBattle` picks no handler and does not end the page.
        assert_eq!(abort, past);
    }

    /// The bytes of a switch on, as `compile_with` compiles it alone.
    fn switch_on_bytes(switch: i32) -> Vec<u8> {
        let game = Game::default();
        let mut code = compile_with(&game, &[cmd(CONTROL_SWITCHES, &[0, switch, switch, 0], "")])
            .unwrap()
            .unwrap();
        assert_eq!(code.pop(), Some(OP_DONE));
        code
    }

    /// Zounds' cafeteria, map 21 event 7: a shop that buys, with a
    /// `Transaction` body, an empty `NoTransaction` and a command after the
    /// block, here with two items.
    fn shop_page(transaction: bool, no_transaction: bool) -> Vec<Command> {
        let mut page = vec![cmd(OPEN_SHOP, &[1, 0, 1, 0, 14, 16], "")];
        if transaction {
            page.push(Command::new(SHOP_TRANSACTION, 0, "", vec![]));
            page.push(Command::new(CONTROL_SWITCHES, 1, "", vec![0, 7, 7, 0]));
            page.push(Command::new(END, 1, "", vec![]));
        }
        if no_transaction {
            page.push(Command::new(SHOP_NO_TRANSACTION, 0, "", vec![]));
            page.push(Command::new(CONTROL_SWITCHES, 1, "", vec![0, 8, 8, 0]));
            page.push(Command::new(END, 1, "", vec![]));
        }
        page.push(Command::new(SHOP_END, 0, "", vec![]));
        page.push(cmd(CONTROL_SWITCHES, &[0, 9, 9, 0], ""));
        page
    }

    const SHOP_BYTES: [u8; 8] = [OP_SHOP, 1, 0, 2, 14, 0, 16, 0];

    fn w(at: usize) -> [u8; 2] {
        (at as u16).to_le_bytes()
    }

    #[test]
    fn a_shop_with_both_branches_goes_on_by_whether_it_had_a_deal() {
        // `OP_IF_TRADED` to the `NoTransaction`'s body, the `Transaction`'s
        // body, its jump to the end, the other body, and the end.
        let game = with_items();
        let code = compile_with(&game, &shop_page(true, true))
            .unwrap()
            .unwrap();
        let (on7, on8, on9) = (switch_on_bytes(7), switch_on_bytes(8), switch_on_bytes(9));
        let no_deal = 8 + 3 + on7.len() + 3;
        let end = no_deal + on8.len();
        let mut expected = SHOP_BYTES.to_vec();
        expected.push(OP_IF_TRADED);
        expected.extend(w(no_deal));
        expected.extend(&on7);
        expected.push(OP_GOTO);
        expected.extend(w(end));
        expected.extend(&on8);
        expected.extend(&on9);
        expected.push(OP_DONE);
        assert_eq!(code, expected);
    }

    #[test]
    fn a_shop_with_only_the_bought_branch_skips_it_with_no_deal() {
        let game = with_items();
        let code = compile_with(&game, &shop_page(true, false))
            .unwrap()
            .unwrap();
        let (on7, on9) = (switch_on_bytes(7), switch_on_bytes(9));
        let end = 8 + 3 + on7.len();
        let mut expected = SHOP_BYTES.to_vec();
        expected.push(OP_IF_TRADED);
        expected.extend(w(end));
        expected.extend(&on7);
        expected.extend(&on9);
        expected.push(OP_DONE);
        assert_eq!(code, expected);
    }

    #[test]
    fn a_shop_with_only_the_did_not_buy_branch_skips_it_with_a_deal() {
        // A deal falls into the jump to the end; no deal jumps over it.
        let game = with_items();
        let code = compile_with(&game, &shop_page(false, true))
            .unwrap()
            .unwrap();
        let (on8, on9) = (switch_on_bytes(8), switch_on_bytes(9));
        let body = 8 + 6;
        let end = body + on8.len();
        let mut expected = SHOP_BYTES.to_vec();
        expected.push(OP_IF_TRADED);
        expected.extend(w(body));
        expected.push(OP_GOTO);
        expected.extend(w(end));
        expected.extend(&on8);
        expected.extend(&on9);
        expected.push(OP_DONE);
        assert_eq!(code, expected);
    }

    #[test]
    fn a_shop_with_empty_branches_is_the_shop_alone() {
        // What Zounds' cafeteria has below `NoTransaction`: nothing. The
        // empty `Transaction` still jumps, to where the end already is.
        let game = with_items();
        let page = [
            cmd(OPEN_SHOP, &[1, 0, 1, 0, 14, 16], ""),
            Command::new(SHOP_TRANSACTION, 0, "", vec![]),
            Command::new(END, 1, "", vec![]),
            Command::new(SHOP_NO_TRANSACTION, 0, "", vec![]),
            Command::new(END, 1, "", vec![]),
            Command::new(SHOP_END, 0, "", vec![]),
        ];
        let code = compile_with(&game, &page).unwrap().unwrap();
        let mut expected = SHOP_BYTES.to_vec();
        expected.push(OP_IF_TRADED);
        expected.extend(w(14));
        expected.push(OP_GOTO);
        expected.extend(w(14));
        expected.push(OP_DONE);
        assert_eq!(code, expected);
    }

    #[test]
    fn a_shop_without_branches_is_unchanged_and_stray_branches_do_not_compile() {
        let game = with_items();
        let code = compile_with(&game, &[cmd(OPEN_SHOP, &[0, 2, 0, 0, 14], "")])
            .unwrap()
            .unwrap();
        assert_eq!(code, [OP_SHOP, 0, 2, 1, 14, 0, OP_DONE]);
        // A branch with no shop above, and a shop whose block never closes.
        let stray = [
            Command::new(SHOP_TRANSACTION, 0, "", vec![]),
            Command::new(SHOP_END, 0, "", vec![]),
        ];
        assert_eq!(compile_with(&game, &stray).unwrap(), None);
        let open = [
            cmd(OPEN_SHOP, &[1, 0, 1, 0, 14], ""),
            Command::new(SHOP_TRANSACTION, 0, "", vec![]),
        ];
        assert_eq!(compile_with(&game, &open).unwrap(), None);
        // Two `Transaction`s in the same block.
        let twice = [
            cmd(OPEN_SHOP, &[1, 0, 1, 0, 14], ""),
            Command::new(SHOP_TRANSACTION, 0, "", vec![]),
            Command::new(SHOP_TRANSACTION, 0, "", vec![]),
            Command::new(SHOP_END, 0, "", vec![]),
        ];
        assert_eq!(compile_with(&game, &twice).unwrap(), None);
    }

    #[test]
    fn a_shop_inside_a_shops_branch_closes_its_own_block() {
        // The inner `EndShop` closes the inner shop; the outer
        // `NoTransaction` is the outer one's.
        let game = with_items();
        let page = [
            cmd(OPEN_SHOP, &[1, 0, 1, 0, 14], ""),
            Command::new(SHOP_TRANSACTION, 0, "", vec![]),
            Command::new(OPEN_SHOP, 1, "", vec![1, 0, 1, 0, 16]),
            Command::new(SHOP_NO_TRANSACTION, 1, "", vec![]),
            Command::new(END, 2, "", vec![]),
            Command::new(SHOP_END, 1, "", vec![]),
            Command::new(END, 1, "", vec![]),
            Command::new(SHOP_NO_TRANSACTION, 0, "", vec![]),
            Command::new(END, 1, "", vec![]),
            Command::new(SHOP_END, 0, "", vec![]),
        ];
        let code = compile_with(&game, &page).unwrap().unwrap();
        // Outer shop (6), its `OP_IF_TRADED` (3), the inner shop (6), the
        // inner `NoTransaction` (6), the outer jump to the end (3).
        let mut expected = vec![OP_SHOP, 1, 0, 1, 14, 0, OP_IF_TRADED];
        expected.extend(w(24));
        expected.extend([OP_SHOP, 1, 0, 1, 16, 0, OP_IF_TRADED]);
        expected.extend(w(21));
        expected.push(OP_GOTO);
        expected.extend(w(21));
        expected.push(OP_GOTO);
        expected.extend(w(24));
        expected.push(OP_DONE);
        assert_eq!(code, expected);
    }

    #[test]
    fn a_teleport_to_a_map_not_carried_is_a_message_box() {
        use crate::messages::{Messages, Window};
        let game = Game::default();
        let indices = Indices::default();
        let sound = SoundSettings::default();
        let mut songs = Songs::default();
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let map = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        let page = [
            cmd(TELEPORT, &[999, 1, 2], ""),
            cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], ""),
        ];
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: Some(&mut messages),
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let me = MapEvents::new(&map, None);
        let code = compile_page(&mut ctx, &page, Some(me), 0, 0)
            .unwrap()
            .unwrap();
        // The screen shown with the cut, in case an event erased it before
        // the jump; the box, then the rest of the page: it is not left out.
        // Opcode by opcode, and not `contains(&OP_TELEPORT)`: the cut's
        // operand is the same byte.
        assert_eq!(
            code[..5],
            [OP_SHOW_SCREEN, TRANSITION_CUT, OP_MESSAGE, 0, 0]
        );
        assert_eq!(code[5], OP_SWITCH, "the page goes on");
        assert_eq!(messages.count(), 1, "one box, which is a single line");
    }

    #[test]
    fn a_destination_that_does_not_fit_a_byte_is_not_truncated() {
        // The game has 328 maps: 300 is one the old one-byte operand could
        // not name, and 300 & 0xFF is 44.
        let code = with_songs(
            &[cmd(TELEPORT, &[7, 12, 34], "")],
            &mut Songs::default(),
            &|_| Some(300),
        );
        assert_eq!(
            code.unwrap(),
            [OP_TELEPORT, 44, 1, 12, 0, 34, 0, 1, OP_DONE]
        );
    }

    #[test]
    fn one_encounter_step_saturates_instead_of_not_compiling() {
        // `$10000 / 1` does not fit in the operand's word: it saturates, and
        // each threshold is the row itself, `row * 1`, in words.
        let code = with_songs(
            &[cmd(CHANGE_ENCOUNTER_STEPS, &[1], "")],
            &mut Songs::default(),
            &|_| None,
        );
        assert_eq!(
            code.unwrap(),
            [
                OP_ENCOUNTER_STEPS,
                0xFF,
                0xFF,
                20,
                0,
                40,
                0,
                60,
                0,
                100,
                0,
                140,
                0,
                160,
                0,
                180,
                0,
                0xFF,
                0xFF,
                OP_DONE
            ]
        );
    }

    #[test]
    fn more_steps_than_a_word_counts_do_not_compile() {
        // The last row's threshold is `180 * steps`, a word up to 364.
        let code = with_songs(
            &[cmd(CHANGE_ENCOUNTER_STEPS, &[365], "")],
            &mut Songs::default(),
            &|_| None,
        );
        assert!(code.is_none());
        let code = with_songs(
            &[cmd(CHANGE_ENCOUNTER_STEPS, &[364], "")],
            &mut Songs::default(),
            &|_| None,
        );
        assert!(code.is_some());
    }

    #[test]
    fn a_teleport_notes_the_song_it_carries() {
        // The jump right after a `PlayBGM` takes that song along, and the one
        // that is not, whatever is playing.
        let mut songs = Songs::default();
        let map_index = |m: i64| match m {
            20 => Some(1),
            30 => Some(2),
            _ => None,
        };
        let page = [
            cmd(TELEPORT, &[20, 1, 1], ""),
            cmd(PLAY_BGM, &[0, 100, 100, 50], "K"),
            cmd(TELEPORT, &[30, 1, 1], ""),
        ];
        assert!(with_songs(&page, &mut songs, &map_index).is_some());
        assert_eq!(
            songs.jumps,
            [(Package::Map(0), vec![(1, vec![None]), (2, vec![Some(0)])])]
        );
    }

    /// The volume, the balance, the tempo and the fade-in of a `PlayBGM`, in
    /// the units `OP_BGM` carries: the defaults leave the song as written, a
    /// volume of 50 is a quarter of the amplitude —the stream's CC7 is
    /// squared—, the tempo is clamped to the editor's 50 to 150, and the
    /// fade-in is the step its level goes up by each frame.
    #[test]
    fn a_play_bgms_level_in_the_consoles_units() {
        let level = |v, t, b| {
            let l = Level::new(0, v, t, b);
            (l.volume, l.balance, l.step)
        };
        assert_eq!(level(100, 100, 50), (128, 50, 256));
        assert_eq!(level(50, 150, 50), (32, 50, 384));
        assert_eq!(level(40, 80, 50), (20, 50, 205));
        assert_eq!(level(0, 50, 50), (0, 50, 128));
        assert_eq!(level(100, 300, 50), (128, 50, 384));
        assert_eq!(level(100, 100, 100), (128, 100, 256));
        assert_eq!(level(100, 100, 40), (128, 40, 256));
        let page = [cmd(PLAY_BGM, &[0, 50, 150, 50], "K")];
        let mut songs = Songs::default();
        assert_eq!(
            with_songs(&page, &mut songs, &|_| None),
            Some(vec![OP_BGM, 0, 32, 50, 0x80, 1, 0, 0, OP_DONE])
        );
    }

    /// The fade-in goes in the bytecode and is not a loss: a second is 60
    /// frames, a step of 1093 —`ceil(65536 / 60)`—. Until 2026-10-19 it was
    /// dropped, and the song started at once.
    #[test]
    fn a_play_bgms_fade_in_is_carried() {
        let page = [cmd(PLAY_BGM, &[1000, 100, 100, 50], "Theme")];
        let mut songs = Songs::default();
        assert_eq!(
            with_songs(&page, &mut songs, &|_| None),
            Some(vec![OP_BGM, 0, 128, 50, 0, 1, 0x45, 0x04, OP_DONE])
        );
        let (_, losses) = losses_on_a_map(&Game::default(), &page);
        assert!(losses.is_empty(), "{losses:?}");
    }

    /// A `ChangeSystemBGM` of the battle or the victory is `OP_SYSTEM_BGM`
    /// with the slot, the song and its level; its song goes into the battle's
    /// package, apart unless it is one of the database's two, and the
    /// package being compiled is left as it was. "(OFF)" is $FF, and the
    /// other slots are still a loss.
    #[test]
    fn a_change_system_bgm_of_the_battle_is_carried() {
        let game = Game {
            battle_music: "fight".into(),
            ..Default::default()
        };
        let indices = Indices::default();
        let sound = SoundSettings::default();
        let mut songs = Songs {
            current: Some(Package::Map(0)),
            ..Default::default()
        };
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let page = [
            cmd(CHANGE_SYSTEM_BGM, &[0, 0, 70, 100, 50], "talisn"),
            cmd(CHANGE_SYSTEM_BGM, &[1, 1000, 100, 100, 50], "fight"),
            cmd(CHANGE_SYSTEM_BGM, &[1, 0, 100, 100, 50], "(OFF)"),
        ];
        let code = compile_page(&mut ctx, &page, None, 0, 0).unwrap();
        let mut expected = vec![OP_SYSTEM_BGM, 0, 0, 63, 50, 0, 1, 0, 0];
        expected.extend([OP_SYSTEM_BGM, 1, 1, 128, 50, 0, 1, 0x45, 0x04]);
        expected.extend([OP_SYSTEM_BGM, 1, 0xFF, 128, 50, 0, 1, 0, 0, OP_DONE]);
        assert_eq!(code, Some(expected));
        assert!(ctx.losses.take().is_empty());
        assert_eq!(songs.current, Some(Package::Map(0)));
        assert_eq!(songs.troop_songs, [0]);
        assert_eq!(songs.per_package.len(), 1);
        assert_eq!(songs.per_package[0].0, Package::Battle);
        assert_eq!(songs.per_package[0].1.songs, [0, 1]);
        let inn = [cmd(CHANGE_SYSTEM_BGM, &[2, 0, 100, 100, 50], "Inn")];
        let (code, losses) = losses_on_a_map(&game, &inn);
        assert_eq!(code, Some(vec![OP_DONE]));
        assert_eq!(losses[0].kind, "system-bgm-not-changed");
    }

    /// The Game Over's, slot 6, is the ROM's slot 2, and its song goes in
    /// no package but in `game_over_songs`: Dooms 2's "Everlasting battle
    /// with Jack".
    #[test]
    fn change_system_bgm_of_the_game_over_is_the_third_slot() {
        let mut songs = Songs {
            current: Some(Package::Map(0)),
            ..Songs::default()
        };
        let page = [
            cmd(CHANGE_SYSTEM_BGM, &[6, 0, 100, 100, 50], "Jack"),
            cmd(CHANGE_SYSTEM_BGM, &[6, 0, 100, 100, 50], "(OFF)"),
        ];
        let code = with_songs(&page, &mut songs, &|_| None);
        let mut expected = vec![OP_SYSTEM_BGM, 2, 0, 128, 50, 0, 1, 0, 0];
        expected.extend([OP_SYSTEM_BGM, 2, 0xFF, 128, 50, 0, 1, 0, 0, OP_DONE]);
        assert_eq!(code, Some(expected));
        assert_eq!(songs.game_over_songs, [0]);
        assert_eq!(songs.current, Some(Package::Map(0)));
        assert!(songs.per_package.iter().all(|(_, w)| w.songs.is_empty()));
    }

    /// A troop page's `PlayBGM` plays its song, which goes into the battle's
    /// package and also into `troop_songs`, for the plan to put apart; a
    /// map's goes only into its map's package.
    #[test]
    fn a_troop_pages_song_is_played_and_noted_as_a_troop_song() {
        let mut songs = Songs::default();
        let map_page = [cmd(PLAY_BGM, &[0, 100, 100, 50], "map")];
        assert_eq!(
            with_songs(&map_page, &mut songs, &|_| None),
            Some(vec![OP_BGM, 0, 128, 50, 0, 1, 0, 0, OP_DONE])
        );
        let game = Game::default();
        let indices = Indices::default();
        let sound = SoundSettings::default();
        songs.current = Some(Package::Battle);
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let troop_page = [cmd(PLAY_BGM, &[0, 100, 100, 50], "radio")];
        let code = compile_page(&mut ctx, &troop_page, None, 0, 0).unwrap();
        assert_eq!(code, Some(vec![OP_BGM, 1, 128, 50, 0, 1, 0, 0, OP_DONE]));
        assert_eq!(songs.troop_songs, [1]);
        assert_eq!(songs.per_package[1].0, Package::Battle);
        assert_eq!(songs.per_package[1].1.songs, [1]);
    }

    #[test]
    fn a_song_is_an_exit_one_only_if_every_playbgm_of_it_is() {
        // Only the first: an effect in the middle, a jump to the same map, no
        // jump, and a song that leaves in one page and not in another.
        let map_index = |m: i64| match m {
            3 => Some(0),
            4 => Some(1),
            _ => None,
        };
        let bgm = |name: &str| cmd(PLAY_BGM, &[0, 100, 100, 50], name);
        let wait = cmd(WAIT, &[10], "");
        let to_4 = cmd(TELEPORT, &[4, 9, 9], "");
        let to_3 = cmd(TELEPORT, &[3, 9, 9], "");
        let mut songs = Songs::default();
        for page in [
            vec![
                bgm("leaves"),
                wait.clone(),
                cmd(CONTROL_SWITCHES, &[0, 15, 15, 0], ""),
                to_4.clone(),
            ],
            vec![
                bgm("sounds"),
                cmd(PLAY_SOUND, &[100, 100, 50], "Thunder9"),
                to_4.clone(),
            ],
            vec![bgm("back"), wait.clone(), to_3],
            vec![bgm("stays"), wait.clone()],
            vec![bgm("twice"), to_4],
            vec![bgm("twice"), wait],
        ] {
            assert!(with_songs(&page, &mut songs, &map_index).is_some());
        }
        let exits: Vec<&str> = songs.exits[0]
            .1
            .iter()
            .filter(|(_, is_exit)| *is_exit)
            .map(|(s, _)| songs.names[*s].as_str())
            .collect();
        assert_eq!(exits, ["leaves"]);
    }

    /// The staging with the inn music at `(OFF)`, which is ABL's: the fade
    /// and the heal, and no song in between. 1366 is 800 ms, 48 frames, in
    /// `OP_FADE_BGM`'s steps.
    #[rustfmt::skip]
    const STAGING_WITHOUT_MUSIC: [u8; 15] = [
        OP_INN, 0, OP_FADE_BGM, 0x56, 0x05, OP_ERASE_SCREEN, 0,
        OP_HEAL, 0, 0, 0, OP_INN, 2, OP_SHOW_SCREEN, 0,
    ];

    #[test]
    fn a_free_inn_is_only_the_staging() {
        // With the price at zero `CommandShowInn` shows nothing and rests.
        let code = with_songs(
            &[cmd(SHOW_INN, &[0, 0, 0], "")],
            &mut Songs::default(),
            &|_| None,
        );
        let mut expected = STAGING_WITHOUT_MUSIC.to_vec();
        expected.push(OP_DONE);
        assert_eq!(code.unwrap(), expected);
    }

    #[test]
    fn the_inns_music_plays_between_the_fades_and_is_waited_for() {
        // The System's inn music, at its level, noted in the map's package
        // like any `PlayBGM`'s song, and `OP_INN 1` after it.
        let mut game = Game::default();
        game.inn_music.name = "Inn1".into();
        game.inn_music.volume = 50;
        let indices = Indices::default();
        let sound = SoundSettings::default();
        let mut songs = Songs {
            current: Some(Package::Map(0)),
            ..Default::default()
        };
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let code = compile_page(&mut ctx, &[cmd(SHOW_INN, &[0, 0, 0], "")], None, 0, 0)
            .unwrap()
            .unwrap();
        let index = songs.song("Inn1").expect("the inn's song is registered") as u8;
        let mut expected = STAGING_WITHOUT_MUSIC[..7].to_vec();
        expected.extend([OP_BGM, index]);
        // The level with no fade-in: 50% volume, which is a quarter.
        expected.extend(Level::new(0, 50, 100, 50).bytes());
        expected.extend([OP_INN, 1]);
        expected.extend(&STAGING_WITHOUT_MUSIC[7..]);
        expected.push(OP_DONE);
        assert_eq!(code, expected);
    }

    #[test]
    fn a_page_that_does_not_walk_by_the_declared_sizes_stops_the_conversion() {
        assert!(whole_instructions(&[OP_SWITCH, 1, 0, 1, OP_DONE]).is_ok());
        // A byte short, one too many that is not an opcode, and a choice
        // whose options run past the end.
        assert!(whole_instructions(&[OP_SWITCH, 1, 0]).is_err());
        assert!(whole_instructions(&[OP_DONE, 0xFF]).is_err());
        assert!(whole_instructions(&[OP_CHOICE, 2, 2, 0, 0, 0, 0, OP_DONE]).is_err());
    }

    fn word_at(code: &[u8], at: usize) -> usize {
        u16::from_le_bytes([code[at], code[at + 1]]) as usize
    }

    #[test]
    fn an_inn_with_a_price_is_its_greeting_a_choice_and_a_gold_branch() {
        // The whole block, byte by byte, which is the only thing that says
        // whether the choice's and the branch's destinations land where they
        // should. They are absolute within the page, so the block cannot be
        // read on its own: the message in front shifts it three bytes, and
        // those are the three an implementation that counted from zero would
        // get wrong. It is the shape of the inn that brought `ShowInn`, a
        // message and then the inn at 5.
        let mut game = Game {
            gold_term: "G".into(),
            ..Default::default()
        };
        for terms in game.inn_terms.iter_mut() {
            *terms = [
                "Stay for".into(),
                "?".into(),
                "Rested.".into(),
                "Yes".into(),
                "No".into(),
            ];
        }
        let map = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        let code = on_this_map(
            &game,
            &Indices::default(),
            &map,
            &[cmd(SHOW_MESSAGE, &[], "Hi"), cmd(SHOW_INN, &[0, 5, 0], "")],
        )
        .unwrap();
        let (greeting, yes, no) = (word_at(&code, 15), word_at(&code, 20), word_at(&code, 24));
        // The two options are one box: the bar under the highlighted one is
        // the console's, see `choice_boxes`.
        assert!(
            0 < greeting && greeting < yes && yes == no,
            "{greeting} {yes} {no}"
        );
        let w = |v: usize| [(v & 0xFF) as u8, (v >> 8) as u8];
        let mut expected = vec![OP_MESSAGE, 0, 0];
        // The gold window and "Yes" greyed, and not greyed if the price is
        // paid for: past the `OP_INN 4` when it is not.
        expected.extend([OP_INN, 3, OP_IF, COND_GOLD as u8, 5, 0, 0, 14, 0]);
        expected.extend([OP_INN, 4, OP_ASK]);
        expected.extend(w(greeting));
        expected.extend([2, 2, 2]); // two lines; cancelling is "No"
        expected.extend(w(yes));
        expected.extend([28, 0]); // "Yes" goes to the branch
        expected.extend(w(no));
        expected.extend([55, 0]); // "No" to the end
        expected.extend([OP_IF, COND_GOLD as u8, 5, 0, 0, 55, 0]);
        expected.extend([OP_GOLD, 1, 5, 0, 0]);
        expected.extend(STAGING_WITHOUT_MUSIC);
        expected.push(OP_DONE);
        assert_eq!(code, expected);
    }

    /// A map whose only event has a page that asks for variable `watched`.
    fn watching(id: i32, watched: i32) -> crate::game::Map {
        use crate::game::{Condition, Event, Page};
        let page = Page {
            trigger: 0,
            layer: 1,
            move_type: 0,
            move_frequency: 3,
            move_speed: 3,
            animation_type: 0,
            character_name: String::new(),
            character_index: 0,
            character_pattern: 1,
            commands: Vec::new(),
            route: Vec::new(),
            route_operands: Vec::new(),
            route_repeat: false,
            route_skippable: false,
            condition: Condition {
                variable: Some((watched, crate::game::CONDITION_OPERATOR, 8)),
                ..Default::default()
            },
            id: 1,
            translucent: false,
            overlap_forbidden: false,
        };
        crate::game::Map {
            id,
            events: vec![Event {
                id: 1,
                x: 0,
                y: 0,
                pages: vec![page],
                starting: None,
            }],
        }
    }

    /// The operation byte of the one `ControlVars` write to variable 123 in
    /// the page, compiled on `map`: the one that carries the refresh bit.
    fn writing_123(map: &crate::game::Map, before: &[Command]) -> i64 {
        writing_123_in(map, before, None)
    }

    /// The same, in a game whose maps' pages look at `watched`.
    fn writing_123_in(
        map: &crate::game::Map,
        before: &[Command],
        watched: Option<BTreeSet<i32>>,
    ) -> i64 {
        let indices = Indices {
            variables: BTreeMap::from([(123, 7)]),
            watched,
            ..Default::default()
        };
        let mut commands = before.to_vec();
        commands.push(cmd(CONTROL_VARS, &[0, 123, 123, 0, 0, 8, 0], ""));
        let code = on_this_map(&Game::default(), &indices, map, &commands).unwrap();
        let writes: Vec<i64> = instructions(&code)
            .filter(|&at| code[at] == OP_VAR)
            .map(|at| code[at + 3] as i64)
            .collect();
        assert_eq!(writes.len(), 1, "{code:?}");
        writes[0]
    }

    #[test]
    fn a_write_after_jumping_to_another_map_asks_for_the_refresh() {
        // A page that jumps to another map keeps running there, so what it
        // writes afterwards is looked at by the pages **of the destination**:
        // the write has to ask for the refresh, which is what is done when
        // it is not known who looks. It is the chest that did not show up
        // after a `Teleport` although its variable was already 8: the map
        // the page was on did not look at it.
        let quiet = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        let jump = cmd(TELEPORT, &[7, 4, 7], "");
        assert_ne!(writing_123(&quiet, &[jump]) & VAR_REFRESH, 0);
    }

    #[test]
    fn a_write_without_its_map_asks_only_for_what_some_map_looks_at() {
        // After the jump the map is not known, so the game is asked: a
        // variable no page of any map looks at asks for nothing —Vampires
        // Dawn's `Regen` writing variable 7 every frame—, and one some map
        // looks at still asks, on whichever map the write lands.
        let quiet = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        let jump = || cmd(TELEPORT, &[7, 4, 7], "");
        let nobody = Some(BTreeSet::from([5]));
        assert_eq!(writing_123_in(&quiet, &[jump()], nobody) & VAR_REFRESH, 0);
        let some_map = Some(BTreeSet::from([123]));
        assert_ne!(
            writing_123_in(&quiet, &[jump()], some_map.clone()) & VAR_REFRESH,
            0
        );
        // Its own map's answer still comes first while the map is known.
        assert_eq!(writing_123_in(&quiet, &[], some_map) & VAR_REFRESH, 0);
    }

    #[test]
    fn the_game_s_answer_is_every_map_s_pages() {
        let maps = [watching(1, 123), watching(2, 9)];
        assert_eq!(crate::indices::watched(&maps), BTreeSet::from([9, 123]));
    }

    /// The bytes of each `OP_ROUTE`'s path on the hero in `code`.
    fn hero_paths(code: &[u8]) -> Vec<Vec<u8>> {
        instructions(code)
            .filter(|&at| code[at] == OP_ROUTE && code[at + 1] == 0)
            .map(|at| code[at + 4..at + 4 + code[at + 3] as usize].to_vec())
            .collect()
    }

    #[test]
    fn a_route_graphic_after_a_jump_is_numbered_in_the_destination() {
        // The Frozen World's command grid, map 3: a plate's page jumps to
        // the battle, map 1, and gives the hero the plate there. The console
        // reads the index in map 1's table, so that is where it is numbered,
        // where the landings put it; the graphic given before the jump is
        // map 3's own. Until 2026-10-19 both were map 3's, and the battle
        // drew Borto for the Fight plate.
        let graphic = |name: &str, index: i32| {
            let mut p = vec![
                ROUTE_HERO as i32,
                8,
                0,
                0,
                ROUTE_CHANGE_GRAPHIC,
                name.len() as i32,
            ];
            p.extend(name.bytes().map(i32::from));
            p.push(index);
            cmd(MOVE_EVENT, &p, "")
        };
        let commands = vec![
            graphic("Own", 0),
            // Given by the jump, which would catch it: see `landings.rs`.
            cmd(WAIT, &[1], ""),
            cmd(TELEPORT, &[1, 10, 6], ""),
            graphic("Plates1", 6),
        ];
        let grid = crate::game::Map {
            id: 3,
            events: vec![crate::game::Event {
                id: 1,
                x: 0,
                y: 0,
                pages: vec![crate::game::Page {
                    trigger: 0,
                    layer: 1,
                    move_type: 0,
                    move_frequency: 3,
                    move_speed: 3,
                    animation_type: 0,
                    character_name: String::new(),
                    character_index: 0,
                    character_pattern: 1,
                    commands: commands.clone(),
                    route: vec![],
                    route_operands: Vec::new(),
                    route_repeat: false,
                    route_skippable: false,
                    condition: Default::default(),
                    id: 1,
                    translucent: false,
                    overlap_forbidden: false,
                }],
                starting: None,
            }],
        };
        let battle = crate::game::Map {
            id: 1,
            events: Vec::new(),
        };
        let associations = vec![("Car".to_string(), 0)];
        let landings = crate::landings::Landings::gather(
            &[battle, grid.clone()],
            &BTreeMap::new(),
            &associations,
            &BTreeSet::new(),
            |m| m == 1 || m == 3,
        );
        let mut graphics = landings.graphics(3);
        let sound = SoundSettings::default();
        let indices = Indices::default();
        let game = Game::default();
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|m| [1, 3].iter().position(|&id| id == m),
            messages: None,
            songs: None,
            graphics: Some(&mut graphics),
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: Some(&landings),
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let me = MapEvents::new(&grid, None);
        let code = compile_page(&mut ctx, &commands, Some(me.for_event(1)), 0, 0)
            .unwrap()
            .unwrap();
        let change = ROUTE_CHANGE_GRAPHIC as u8;
        assert_eq!(
            hero_paths(&code),
            vec![vec![change, 1], vec![change, 1]],
            "`Own` is index 1 of map 3, after the association; `Plates1 6`, index 1 of map 1"
        );
        assert_eq!(landings.index(1, "Plates1", 6), Some(1));
        assert_eq!(
            graphics.pairs,
            vec![("Car".to_string(), 0), ("Own".to_string(), 0)]
        );
    }

    #[test]
    fn without_jumping_a_write_asks_for_the_refresh_if_the_map_looks() {
        // The control of the one above: on a map that does not look at 123,
        // writing it asks for nothing; on one that does, it asks. And a
        // jump **to the same** map does not change who looks.
        let quiet = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        assert_eq!(writing_123(&quiet, &[]) & VAR_REFRESH, 0);
        assert_ne!(writing_123(&watching(5, 123), &[]) & VAR_REFRESH, 0);
        let same = cmd(TELEPORT, &[5, 22, 12], "");
        assert_eq!(writing_123(&quiet, &[same]) & VAR_REFRESH, 0);
    }

    // "Is the hero on the cell of variables 34 and 35?", as RM2k's parallel
    // pages write it: the hero's y and x into 36 and 37, and two nested
    // branches comparing them with 34 and 35. It is the shape of the forty
    // cars of each lap of a race, aiming at the hero.
    fn on_the_cell(body: &[(i32, i32, &[i32])]) -> Vec<Command> {
        let at = |code: i32, indent: i32, p: &[i64]| {
            Command::new(code, indent, "", p.iter().map(|&v| v as i32).collect())
        };
        let mut commands = vec![
            at(
                CONTROL_VARS,
                0,
                &[0, 36, 36, VAR_SET, VAR_CHARACTER, ROUTE_HERO, CHARACTER_Y],
            ),
            at(
                CONTROL_VARS,
                0,
                &[0, 37, 37, VAR_SET, VAR_CHARACTER, ROUTE_HERO, CHARACTER_X],
            ),
            at(COND_BRANCH, 0, &[COND_VARIABLE, 36, 1, 34, CMP_EQUAL, 1]),
            at(COND_BRANCH, 1, &[COND_VARIABLE, 37, 1, 35, CMP_EQUAL, 1]),
        ];
        commands.extend(
            body.iter()
                .map(|&(code, indent, p)| Command::new(code, indent, "", p.to_vec())),
        );
        commands
    }

    const SWITCH_172: (i32, i32, &[i32]) = (CONTROL_SWITCHES, 2, &[0, 172, 172, 0]);

    /// Each variable's slot: (34, 3), (35, 4), (36, 5), (37, 6).
    fn on_the_cell_compiled(commands: &[Command]) -> Vec<u8> {
        let indices = Indices {
            variables: BTreeMap::from([(34, 3), (35, 4), (36, 5), (37, 6)]),
            ..Default::default()
        };
        on_a_map_with(&indices, commands).expect("the page does not compile")
    }

    fn opcodes_of(code: &[u8]) -> Vec<u8> {
        instructions(code).map(|at| code[at]).collect()
    }

    #[test]
    fn the_four_of_the_cell_go_in_one_opcode() {
        // The two writes and the two branches come out as a single
        // `OP_CELL_TEST`, with what they would carry loose: the target, the
        // four variables as offsets —the slot times two—, which coordinate
        // goes to each, and the two destinations, which without an `else`
        // are both the end of their branch.
        let code = on_the_cell_compiled(&on_the_cell(&[
            SWITCH_172,
            (COND_END, 1, &[]),
            (COND_END, 0, &[]),
        ]));
        assert_eq!(opcodes_of(&code), [OP_CELL_TEST, OP_SWITCH, OP_DONE]);
        let refresh = CELL_REFRESH as usize;
        assert_eq!(code[1], 0, "the target is the hero");
        assert_eq!(word_at(&code, 2) & !refresh, (5 * 2) | CELL_Y as usize);
        assert_eq!(word_at(&code, 4) & !refresh, 6 * 2);
        assert_eq!((word_at(&code, 6), word_at(&code, 8)), (5 * 2, 3 * 2));
        assert_eq!((word_at(&code, 12), word_at(&code, 14)), (6 * 2, 4 * 2));
        let end = code.len() - 1; // the OP_DONE
        assert_eq!(word_at(&code, CELL_DEST_A), end);
        assert_eq!(word_at(&code, CELL_DEST_B), end);
    }

    #[test]
    fn the_else_of_the_inner_branch_comes_from_its_destination() {
        // With an `else` in the inner branch, its destination is the body of
        // the `else` —after the `OP_GOTO` that takes the outer one out—, and
        // the outer one's is still its end. It is the same patch as a loose
        // branch's, on the opcode's second destination.
        let code = on_the_cell_compiled(&on_the_cell(&[
            SWITCH_172,
            (COND_ELSE, 1, &[]),
            (CONTROL_SWITCHES, 2, &[0, 173, 173, 0]),
            (COND_END, 1, &[]),
            (COND_END, 0, &[]),
        ]));
        let at: Vec<usize> = instructions(&code).collect();
        assert_eq!(
            opcodes_of(&code),
            [OP_CELL_TEST, OP_SWITCH, OP_GOTO, OP_SWITCH, OP_DONE]
        );
        let (goto, otherwise, end) = (at[2], at[3], at[4]);
        assert_eq!(word_at(&code, CELL_DEST_B), otherwise);
        assert_eq!(word_at(&code, goto + 1), end);
        assert_eq!(word_at(&code, CELL_DEST_A), end);
    }

    #[test]
    fn the_own_cell_in_front_goes_in_a_cell_test_of_its_own() {
        // The lights of map 11: the page's own cell into two variables, then
        // the four of the cell. The two in front come out as an
        // `OP_CELL_TEST` whose comparisons are its first variable against
        // itself, with both destinations on the next instruction, so the
        // page starts with the chain `parallel_cell` runs whole.
        let at =
            |code: i32, p: &[i64]| Command::new(code, 0, "", p.iter().map(|&v| v as i32).collect());
        let mut commands = vec![
            at(
                CONTROL_VARS,
                &[0, 34, 34, VAR_SET, VAR_CHARACTER, ROUTE_HERO, CHARACTER_X],
            ),
            at(
                CONTROL_VARS,
                &[0, 35, 35, VAR_SET, VAR_CHARACTER, ROUTE_HERO, CHARACTER_Y],
            ),
        ];
        commands.extend(on_the_cell(&[
            SWITCH_172,
            (COND_END, 1, &[]),
            (COND_END, 0, &[]),
        ]));
        let code = on_the_cell_compiled(&commands);
        assert_eq!(
            opcodes_of(&code),
            [OP_CELL_TEST, OP_CELL_TEST, OP_SWITCH, OP_DONE]
        );
        let refresh = CELL_REFRESH as usize;
        let next = size_of(OP_CELL_TEST);
        assert_eq!(word_at(&code, 2) & !refresh, 3 * 2);
        assert_eq!(word_at(&code, 4) & !refresh, (4 * 2) | CELL_Y as usize);
        assert_eq!((word_at(&code, 6), word_at(&code, 8)), (3 * 2, 3 * 2));
        assert_eq!((word_at(&code, 12), word_at(&code, 14)), (3 * 2, 3 * 2));
        assert_eq!(
            (word_at(&code, CELL_DEST_A), word_at(&code, CELL_DEST_B)),
            (next, next)
        );
        // And the second is the same as without the two in front.
        let end = code.len() - 1;
        assert_eq!(word_at(&code, next + CELL_DEST_A), end);
        assert_eq!(word_at(&code, next + CELL_DEST_B), end);
    }

    #[test]
    fn without_the_exact_shape_it_is_not_fused() {
        // A comparison that is not equality, or a branch that is not the
        // first thing inside the other, goes as before: four loose opcodes.
        let body: [(i32, i32, &[i32]); 3] = [SWITCH_172, (COND_END, 1, &[]), (COND_END, 0, &[])];
        let mut other = on_the_cell(&body);
        other[3].parameters[4] = 1; // >=
        let ops = opcodes_of(&on_the_cell_compiled(&other));
        assert_eq!(ops[..4], [OP_VAR, OP_VAR, OP_IF_VAR, OP_IF_VAR]);

        let mut beside = on_the_cell(&body);
        beside[3].indent = 0; // the second one, next to the other
        assert!(!opcodes_of(&on_the_cell_compiled(&beside)).contains(&OP_CELL_TEST));
    }

    #[test]
    fn change_parameters_is_op_parameters() {
        // Vampires Dawn's common event 48: the party's agility up by a
        // variable, and down by it. See `param_change` in
        // runtime/medicine.s.
        let mut game = Game::default();
        game.actors.insert(14, vec![]);
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CHANGE_PARAMETERS, &[0, 0, 0, 5, 1, 48], "")),
            Some(vec![OP_PARAMETERS, 0, 5 | PARAM_VARIABLE, 5, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CHANGE_PARAMETERS, &[0, 0, 1, 5, 1, 48], "")),
            Some(vec![
                OP_PARAMETERS,
                0,
                5 | PARAM_VARIABLE | PARAM_SUBTRACTS,
                5,
                0,
                OP_DONE
            ])
        );
        // Actor 14's maximum HP up by 300, a constant.
        assert_eq!(
            one(cmd(CHANGE_PARAMETERS, &[1, 14, 0, 0, 0, 300], "")),
            Some(vec![OP_PARAMETERS, 14, 0, 0x2C, 0x01, OP_DONE])
        );
        // An actor the database lacks, a parameter past agility and the
        // actor by a variable do not compile.
        assert_eq!(one(cmd(CHANGE_PARAMETERS, &[1, 15, 0, 0, 0, 1], "")), None);
        assert_eq!(one(cmd(CHANGE_PARAMETERS, &[0, 0, 0, 6, 0, 1], "")), None);
        assert_eq!(one(cmd(CHANGE_PARAMETERS, &[2, 48, 0, 0, 0, 1], "")), None);
    }

    #[test]
    fn control_vars_from_the_partys_size() {
        // "Other" 2, `GetActors().size()`: Vampires Dawn's summons ask it
        // before calling one.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 7, 2, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 7, 2, 0, 0, 0, OP_DONE])
        );
    }

    #[test]
    fn a_move_event_on_an_event_the_map_does_not_have_is_skipped() {
        // Vampires Dawn's map 58, event 17: a `MoveEvent` on event 18, which
        // the map does not have. RM2k's `GetCharacter` gives null and the
        // command does nothing; the rest of the page goes on. A vehicle is
        // somebody, and still does not compile.
        let game = Game::default();
        let route = |who: i32| cmd(MOVE_EVENT, &[who, 8, 0, 0, 2], "");
        let on = cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], "");
        let (code, losses) = losses_on_a_map(&game, &[route(18), on.clone()]);
        assert_eq!(code, Some(vec![OP_SWITCH, 7, 0, 1, OP_DONE]));
        assert!(
            losses.iter().any(|l| l.kind == "move-skipped"),
            "{losses:?}"
        );
        let (code, _) = losses_on_a_map(&game, &[route(10002), on]);
        assert_eq!(code, None, "a vehicle");
    }

    #[test]
    fn a_flash_on_an_event_the_map_does_not_have_is_skipped() {
        // Vampires Dawn's map 253, event 11: a `FlashSprite` that waits, on
        // "this event" after a jump to another map. `CommandFlashSprite`
        // flashes and waits only if `GetCharacter` finds somebody, so
        // neither the flash nor its delay is left.
        let game = Game::default();
        let flash = |who: i32| cmd(FLASH_SPRITE, &[who, 31, 0, 0, 31, 10, 1], "");
        let on = cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], "");
        let (code, losses) = losses_on_a_map(&game, &[flash(18), on.clone()]);
        assert_eq!(code, Some(vec![OP_SWITCH, 7, 0, 1, OP_DONE]));
        assert!(
            losses.iter().any(|l| l.kind == "flash-skipped"),
            "{losses:?}"
        );
        let (code, _) = losses_on_a_map(&game, &[flash(10002), on]);
        assert_eq!(code, None, "a vehicle");
    }

    /// The other commands that name one, in RM2k: `ChangeEventLocation`,
    /// with the cell constant or in variables, and `TradeEventLocations` do
    /// nothing, a branch on where it faces takes the `else`, and a
    /// `ControlVars` of its cell reads 0. The Longing Ribbon's battle,
    /// common event 6, places the piano's two buddies, 22 and 23, which
    /// only one map has, and until 2026-12-18 it was left out everywhere
    /// else.
    #[test]
    fn what_names_an_event_the_map_does_not_have_does_nothing() {
        let game = Game::default();
        let on = cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], "");
        for (named, kind) in [
            (
                cmd(CHANGE_EVENT_LOCATION, &[22, 0, 15, 5], ""),
                "placement-skipped",
            ),
            (
                cmd(CHANGE_EVENT_LOCATION, &[22, 1, 3, 4], ""),
                "placement-skipped",
            ),
            (cmd(TRADE_EVENT_LOCATIONS, &[22, 23], ""), "trade-skipped"),
        ] {
            let (code, losses) = losses_on_a_map(&game, &[named, on.clone()]);
            assert_eq!(code, Some(vec![OP_SWITCH, 7, 0, 1, OP_DONE]), "{kind}");
            assert!(losses.iter().any(|l| l.kind == kind), "{losses:?}");
        }
        let faces = |who: i32| {
            [
                cmd(COND_BRANCH, &[COND_FACING as i32, who, 2, 0, 0, 1], ""),
                on.clone(),
                cmd(COND_ELSE, &[], ""),
                cmd(CONTROL_SWITCHES, &[0, 8, 8, 0], ""),
                cmd(COND_END, &[], ""),
            ]
        };
        let (code, losses) = losses_on_a_map(&game, &faces(22));
        let code = code.unwrap();
        assert_eq!(
            code[..3],
            [OP_GOTO, 10, 0],
            "straight to the else: {code:?}"
        );
        assert_eq!(code[10..], [OP_SWITCH, 8, 0, 1, OP_DONE]);
        assert!(losses.iter().any(|l| l.kind == "facing-of-nobody"));
        // The vehicles are somebody.
        for named in [
            cmd(CHANGE_EVENT_LOCATION, &[10002, 0, 15, 5], ""),
            cmd(TRADE_EVENT_LOCATIONS, &[10002, 10003], ""),
        ] {
            let (code, _) = losses_on_a_map(&game, &[named, on.clone()]);
            assert_eq!(code, None, "a vehicle");
        }
        let (code, _) = losses_on_a_map(&game, &faces(10002));
        assert_eq!(code, None, "a vehicle");
    }

    /// An event the console's RAM left out of the map is one RM2k has: the
    /// page that names it would run without it, and is left out as `trim.rs`
    /// in the converter says. Until 2026-12-18 a `MoveEvent` of one was
    /// skipped as if RM2k did not have it either.
    #[test]
    fn an_event_the_ram_left_out_is_not_nobody() {
        let mut game = Game::default();
        game.patches
            .dropped
            .insert(5, std::collections::BTreeSet::from([22]));
        for named in [
            cmd(CHANGE_EVENT_LOCATION, &[22, 0, 15, 5], ""),
            cmd(MOVE_EVENT, &[22, 8, 0, 0, 2], ""),
        ] {
            let (code, _) = losses_on_a_map(&game, std::slice::from_ref(&named));
            assert_eq!(code, None, "{named:?}");
        }
    }

    /// `CallEvent` by two variables, as The Longing Ribbon's battle calls
    /// its fighters' moves: `OP_CALL_BY` with the two slots and the map's
    /// ids as runs, here 3, 4 and then 9. A parallel page has no call stack,
    /// a map nobody knows has no ids, and a common event's shared body no
    /// map: those are still skipped, and said.
    #[test]
    fn a_call_by_two_variables_carries_the_map_s_ids() {
        let game = Game::default();
        let indices = Indices {
            variables: BTreeMap::from([(15, 300), (16, 2)]),
            ..Default::default()
        };
        let event = |id: i32| crate::game::Event {
            id,
            starting: None,
            pages: vec![],
            x: 0,
            y: 0,
        };
        let map = crate::game::Map {
            id: 5,
            events: vec![event(3), event(4), event(9)],
        };
        let me = MapEvents::new(&map, None).for_event(3);
        let code = |me: Option<MapEvents>| {
            let sound = SoundSettings::default();
            let mut ctx = Ctx {
                game: &game,
                indices: &indices,
                sound: &sound,
                map_index: &|_| Some(1),
                messages: None,
                songs: None,
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            let call = cmd(CALL_EVENT, &[2, 16, 15], "");
            let code = compile_page(&mut ctx, &[call], me, 0, 0).unwrap().unwrap();
            (code, ctx.losses.take().len())
        };
        let [lo, hi] = 300u16.to_le_bytes();
        #[rustfmt::skip]
        let called = vec![
            OP_CALL_BY, 2, 0, lo, hi, 2,
            3, 0, 0, 2,
            9, 0, 2, 1,
            OP_DONE,
        ];
        assert!(whole_instructions(&called).is_ok());
        assert_eq!(code(Some(me.clone())), (called, 0));
        for nowhere in [Some(me.pasting()), Some(me.after_jump(None)), None] {
            assert_eq!(code(nowhere), (vec![OP_DONE], 1));
        }
    }

    /// The event with the copies of the common events is nobody a command
    /// names: on a map with it, whatever names an event of the map by number
    /// compiles, and loses, what it does on the map without it. Frozen
    /// World's map 76 calls event 15 and has fourteen, and until 2026-12-21
    /// the copy took the id after the highest, so the call ran it. By a
    /// variable it cannot be reached either: `OP_CALL_BY` does not carry it,
    /// nor the test pages' event, 0, and `StoreEventID` stores 0 for it.
    #[test]
    fn a_copy_of_the_common_events_answers_to_no_number() {
        let page = |trigger: i32, commands: Vec<Command>| crate::game::Page {
            trigger,
            commands,
            ..page_with(0, vec![])
        };
        let mut game = Game::default();
        game.common_events.insert(
            15,
            crate::game::CommonEvent {
                trigger: TRIGGER_AUTOSTART,
                switch_flag: true,
                switch_id: 220,
                commands: vec![cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], "")],
            },
        );
        game.animations.insert(
            1,
            crate::game::Animation {
                timings: vec![],
                frames: 2,
                scope: 0,
            },
        );
        let indices = Indices {
            variables: BTreeMap::from([(1, 0), (2, 1)]),
            ..Default::default()
        };
        let own = map_of(
            5,
            vec![
                (1, vec![page(TRIGGER_ACTION, vec![])]),
                (3, vec![page(TRIGGER_ACTION, vec![])]),
            ],
        );
        let with = |tested: bool| {
            let request = crate::Request {
                common_pages: vec![15],
                common_page_maps: [5].into_iter().collect(),
                test_event_map: tested.then_some(5),
                ..Default::default()
            };
            crate::with_test_event(own.clone(), &request, &game)
        };
        let copied = with(false);
        assert_eq!(copied.events.len(), 3);
        assert_eq!(copied.events[2].pages.len(), 1);

        let code = |map: &crate::game::Map, named: &[Command]| {
            let sound = SoundSettings::default();
            let mut ctx = Ctx {
                game: &game,
                indices: &indices,
                sound: &sound,
                map_index: &|_| Some(1),
                messages: None,
                songs: None,
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            let me = MapEvents::new(map, None).for_event(1);
            let code = compile_page(&mut ctx, named, Some(me), 0, 0).unwrap();
            let losses: Vec<_> = ctx
                .losses
                .take()
                .into_iter()
                .map(|l| (l.kind, l.text))
                .collect();
            (code, losses)
        };
        for who in 0..=300 {
            let facing = COND_FACING as i32;
            for named in [
                vec![cmd(CALL_EVENT, &[1, who, 1], "")],
                vec![cmd(MOVE_EVENT, &[who, 8, 0, 0, 2], "")],
                vec![cmd(CHANGE_EVENT_LOCATION, &[who, 0, 15, 5], "")],
                vec![cmd(CHANGE_EVENT_LOCATION, &[who, 1, 1, 2], "")],
                vec![cmd(TRADE_EVENT_LOCATIONS, &[1, who], "")],
                vec![cmd(TRADE_EVENT_LOCATIONS, &[who, 1], "")],
                vec![cmd(FLASH_SPRITE, &[who, 31, 0, 0, 31, 10, 1], "")],
                vec![cmd(SHOW_BATTLE_ANIMATION, &[1, who, 0, 0], "")],
                vec![cmd(CONTROL_VARS, &[0, 1, 1, 0, 6, who, 1], "")],
                vec![
                    cmd(COND_BRANCH, &[facing, who, 2, 0, 0, 0], ""),
                    cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], ""),
                    cmd(COND_END, &[], ""),
                ],
            ] {
                assert_eq!(code(&copied, &named), code(&own, &named), "{named:?}");
            }
        }

        // By a variable: the two events the game has and no more, at their
        // indices, which the test pages' event puts off by one.
        let by = [cmd(CALL_EVENT, &[2, 1, 2], "")];
        assert_eq!(code(&copied, &by), code(&own, &by));
        #[rustfmt::skip]
        let called = vec![
            OP_CALL_BY, 0, 0, 1, 0, 2,
            1, 0, 1, 1,
            3, 0, 2, 1,
            OP_DONE,
        ];
        assert_eq!(code(&with(true), &by), (Some(called), vec![]));
        // And whose cell it is: one word per event of the map, 0 for ours.
        let at = [cmd(STORE_EVENT_ID, &[0, 0, 0, 1], "")];
        #[rustfmt::skip]
        let stored = vec![
            OP_EVENT_AT, 0, 0, 0, 0, 0, 0, 0,
            4, 0, 0, 1, 0, 3, 0, 0, 0,
            OP_DONE,
        ];
        assert_eq!(code(&with(true), &at), (Some(stored), vec![]));
    }

    /// In a copy of a common event, "this event" is nobody, as in RM2k's
    /// frame of an automatic common event: its cell is 0, wherever the copy
    /// stands, and moving, flashing or erasing it does nothing. Until
    /// 2026-12-21 it was the copy, and `EraseEvent` took it off the map.
    #[test]
    fn this_event_is_nobody_in_a_copy_of_the_common_events() {
        let mut game = Game::default();
        game.common_events.insert(
            15,
            crate::game::CommonEvent {
                trigger: TRIGGER_AUTOSTART,
                switch_flag: true,
                switch_id: 220,
                commands: vec![cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], "")],
            },
        );
        let request = crate::Request {
            common_pages: vec![15],
            common_page_maps: [5].into_iter().collect(),
            ..Default::default()
        };
        let map = crate::with_test_event(map_of(5, vec![(1, vec![])]), &request, &game);
        let indices = Indices {
            variables: BTreeMap::from([(1, 0)]),
            ..Default::default()
        };
        let sound = SoundSettings::default();
        let code = |c: Command| {
            let mut ctx = Ctx {
                game: &game,
                indices: &indices,
                sound: &sound,
                map_index: &|_| Some(1),
                messages: None,
                songs: None,
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            let me = MapEvents::new(&map, None).for_event(crate::COPY_EVENT);
            compile_page(&mut ctx, &[c], Some(me), 0, 0).unwrap()
        };
        const ME: i32 = ROUTE_THIS_EVENT as i32;
        let nothing = Some(vec![OP_DONE]);
        for c in [
            cmd(MOVE_EVENT, &[ME, 8, 0, 0, 2], ""),
            cmd(CHANGE_EVENT_LOCATION, &[ME, 0, 15, 5], ""),
            cmd(FLASH_SPRITE, &[ME, 31, 0, 0, 31, 10, 0], ""),
            cmd(ERASE_EVENT, &[], ""),
        ] {
            assert_eq!(code(c.clone()), nothing, "{c:?}");
        }
        // The two halves of its cell, and its map: the same constant, 0.
        let zero = code(cmd(CONTROL_VARS, &[0, 1, 1, 0, 6, ME, 0], ""));
        assert!(zero.is_some());
        for half in [1, 2] {
            let cell = cmd(CONTROL_VARS, &[0, 1, 1, 0, 6, ME, half], "");
            assert_eq!(code(cell), zero, "{half}");
        }
    }

    /// Compiles a page of event 1 of map 20 and gives the target of each
    /// `ChangeEventLocation` to (7, 8) it was left with, or none if it does
    /// not compile, and what the log says. Map 20 has events 1, 33 and 2,
    /// whose page jumps to map 64; and 64, 3, whose page jumps to 20, and 4.
    fn placed_between_two(commands: &[Command]) -> (Option<Vec<u8>>, Vec<String>) {
        let event = |id: i32, commands: Vec<Command>| crate::game::Event {
            id,
            starting: None,
            pages: vec![crate::game::Page {
                commands,
                ..page_with(0, vec![])
            }],
            x: 0,
            y: 0,
        };
        let jump = |to: i32| cmd(TELEPORT, &[to, 1, 2], "");
        let home = crate::game::Map {
            id: 20,
            events: vec![
                event(1, vec![]),
                event(33, vec![]),
                event(2, vec![jump(64)]),
            ],
        };
        let arena = crate::game::Map {
            id: 64,
            events: vec![event(3, vec![jump(20)]), event(4, vec![])],
        };
        let atlas = std::rc::Rc::new(crate::pages::Atlas::new([&home, &arena]));
        let me = MapEvents::new(&home, None).with_atlas(atlas).for_event(1);
        let (game, indices, sound) = (
            Game::default(),
            Indices {
                variables: BTreeMap::from([(1, 1), (2, 2), (3, 3)]),
                ..Default::default()
            },
            SoundSettings::default(),
        );
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| Some(1),
            messages: None,
            songs: None,
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let code = compile_page(&mut ctx, commands, Some(me), 0, 0).unwrap();
        let placed = code.map(|code| {
            code.windows(6)
                .filter(|w| w[0] == OP_PLACE && w[2..] == [7, 0, 8, 0])
                .map(|w| w[1])
                .collect()
        });
        let said = ctx.losses.take().into_iter().map(|l| l.text).collect();
        (placed, said)
    }

    /// The Longing Ribbon's map 20, event 13: it jumps to map 64, calls the
    /// page that fights there, which jumps back, and moves map 20's events.
    /// They are map 20's again, by its ids, and not nobody on 64.
    #[test]
    fn after_a_call_that_jumps_the_events_are_where_it_led() {
        let placed = |commands: &[Command]| placed_between_two(commands).0;
        let jump = |to: i32| cmd(TELEPORT, &[to, 1, 2], "");
        let place = cmd(CHANGE_EVENT_LOCATION, &[33, 0, 7, 8], "");
        let fight = |event: i32| cmd(CALL_EVENT, &[1, event, 1], "");
        assert_eq!(placed(&[jump(64), fight(3), place.clone()]), Some(vec![2]));
        // In a branch, only to the branch's end: past it the page is where
        // it was, on 64 —whose 33 is nobody— or at home.
        let branch = |call: Command| {
            [
                cmd(COND_BRANCH, &[0, 1, 0, 0, 0, 0], ""),
                Command { indent: 1, ..call },
                Command {
                    indent: 1,
                    ..place.clone()
                },
                cmd(COND_END, &[], ""),
                place.clone(),
            ]
        };
        let away: Vec<Command> = [jump(64)].into_iter().chain(branch(fight(3))).collect();
        assert_eq!(placed(&away), Some(vec![2]));
        assert_eq!(placed(&branch(fight(2))), Some(vec![2]));
        // One that does not jump leaves it there, where 33 is nobody.
        assert_eq!(placed(&[jump(64), fight(4), place]), Some(vec![]));
    }

    /// El Dorado's river bank, map 5, event 9: one branch jumps, and what
    /// the `else` moves is the page's own map's. Until 2026-12-18 it was
    /// looked for on the other: another event with that number, or nobody.
    #[test]
    fn where_the_page_did_not_jump_the_events_are_its_own_map_s() {
        let at = |indent: i32, c: &Command| Command {
            indent,
            ..c.clone()
        };
        let place = |event: i32| cmd(CHANGE_EVENT_LOCATION, &[event, 0, 7, 8], "");
        let code = |code: i32| cmd(code, &[0; 6], "");
        let jump = cmd(TELEPORT, &[64, 1, 2], "");
        // On 20, 33 is target 2 and "this event", 1; on 64, 4 is target 2.
        let in_the_else = [
            code(COND_BRANCH),
            at(1, &jump),
            at(1, &place(4)),
            code(COND_ELSE),
            at(1, &place(33)),
            at(1, &place(10005)),
            code(COND_END),
        ];
        assert_eq!(placed_between_two(&in_the_else).0, Some(vec![2, 2, 1]));
        // After an arm that ends the page, too.
        let ended = [
            code(COND_BRANCH),
            at(1, &jump),
            at(1, &code(END_EVENT_PROCESSING)),
            code(COND_END),
            place(33),
        ];
        assert_eq!(placed_between_two(&ended).0, Some(vec![2]));
        // Where it comes back by the location it memorized there, on its own.
        let back = [
            cmd(MEMORIZE_LOCATION, &[1, 2, 3], ""),
            jump.clone(),
            cmd(RECALL_TO_LOCATION, &[1, 2, 3], ""),
            place(33),
        ];
        assert_eq!(placed_between_two(&back).0, Some(vec![2]));
        // Past the branch it may be on either, and is taken for its own:
        // one branch after another, each with its case, as The Frozen
        // World's monsters.
        let cases = [
            code(COND_BRANCH),
            at(1, &jump),
            at(1, &place(4)),
            code(COND_END),
            code(COND_BRANCH),
            at(1, &place(33)),
            at(1, &place(10005)),
            code(COND_END),
        ];
        assert_eq!(placed_between_two(&cases).0, Some(vec![2, 2, 1]));
        // Who is not there is skipped saying so, a called page too; on 64
        // for certain, saying that.
        let mv = cmd(MOVE_EVENT, &[4, 8, 0, 0, 12], "");
        let call = cmd(CALL_EVENT, &[1, 4, 1], "");
        let past = |c: &Command| [code(COND_BRANCH), at(1, &jump), code(COND_END), c.clone()];
        let says = |commands: &[Command], what: &str| {
            let (_, said) = placed_between_two(commands);
            assert!(said.len() == 1 && said[0].contains(what), "{said:?}");
        };
        let either = "event 4 is not on map 20, and a jump may have taken the page to another";
        says(&past(&mv), either);
        says(&past(&call), either);
        let mv = cmd(MOVE_EVENT, &[33, 8, 0, 0, 12], "");
        says(&[jump.clone(), mv], "is not on the map, as in RM2k");
    }

    /// `shares` compiles the common event as a page of its own, from the top:
    /// the page that asks goes on after its jump. Until 2026-12-18 it forgot
    /// it, and a graphic given after such a call was numbered in the table of
    /// the map the page had left.
    #[test]
    fn a_page_compiled_within_another_gives_its_jump_back() {
        let (game, indices, sound) = (
            Game::default(),
            Indices::default(),
            SoundSettings::default(),
        );
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| Some(1),
            messages: None,
            songs: None,
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: Some(Some(7)),
            decision_key: DecisionKey::Unknown,
        };
        compile_page(&mut ctx, &[cmd(WAIT, &[1], "")], None, 0, 0).unwrap();
        assert_eq!(ctx.jump, Some(Some(7)));
    }

    /// Its cell reads 0, with the operation kept: `V[48] += 0`.
    #[test]
    fn the_cell_of_an_event_the_map_does_not_have_reads_zero() {
        let game = Game::default();
        let indices = Indices {
            variables: BTreeMap::from([(48, 5)]),
            ..Default::default()
        };
        let map = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        let me = MapEvents::new(&map, None);
        let code = |me: &MapEvents, who: i32| {
            let sound = SoundSettings::default();
            let mut ctx = Ctx {
                game: &game,
                indices: &indices,
                sound: &sound,
                map_index: &|_| Some(1),
                messages: None,
                songs: None,
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            let set = cmd(CONTROL_VARS, &[0, 48, 48, 1, 6, who, 1], "");
            compile_page(&mut ctx, &[set], Some(me.clone()), 0, 0).unwrap()
        };
        let zero = Some(vec![
            OP_VAR,
            5,
            0,
            VAR_ADD as u8,
            VAR_CONSTANT as u8,
            0,
            0,
            0,
            0,
            OP_DONE,
        ]);
        assert_eq!(code(&me, 22), zero);
        assert_eq!(code(&me, 10002), None, "a vehicle");
        // After a jump nobody knows where, an id may be somebody's: the
        // page is left out, and only "this event" is nobody.
        let away = me.after_jump(None);
        assert_eq!(code(&away, 22), None);
        assert!(code(&away, 10005).is_some());
        // And past a branch that jumped to a map that is known, where the
        // page may still be on its own: in a body called there, all of it is
        // on that map, its labels too.
        let there = crate::game::Map {
            id: 8,
            events: Vec::new(),
        };
        let atlas = std::rc::Rc::new(crate::pages::Atlas::new([&there]));
        let mut landed = me.clone().with_atlas(atlas).after_jump(Some(8));
        assert!(code(&landed.in_a_common(), 22).is_some());
        assert!(code(&landed.for_event(3), 22).is_some());
        landed.sure = false;
        assert_eq!(code(&landed, 22), None);
        assert_eq!(code(&landed.in_a_common(), 22), None);
    }

    #[test]
    fn a_placement_after_a_recall_is_skipped_and_its_page_is_not() {
        // The Longing Ribbon's map 106, event 6: back to wherever the menu
        // was opened, and the kitchen's barrel, event 1 there, put where it
        // was pushed to.
        let map = map_of(106, vec![(1, vec![]), (6, vec![])]);
        let indices = Indices {
            variables: BTreeMap::from([(1, 4), (2, 5), (3, 6)]),
            ..Default::default()
        };
        let recall = cmd(RECALL_TO_LOCATION, &[1, 2, 3], "");
        let place = cmd(CHANGE_EVENT_LOCATION, &[1, 0, 18, 8], "");
        let switch = cmd(CONTROL_SWITCHES, &[0, 4, 4, 0], "");
        let code = |commands: &[Command]| on_this_map(&Game::default(), &indices, &map, commands);
        let without = code(&[recall.clone(), switch.clone()]);
        assert!(without.is_some());
        assert_eq!(code(&[recall, place, switch]), without);
    }

    #[test]
    fn store_event_id_carries_the_map_s_ids_by_index() {
        // Ib's map 20, event 11: the id of the event at (12, 8) into
        // variable 36. The console knows its events by index, so the map's
        // ids come along, 3 and 9 here. By variables, the slots; without a
        // map, nothing to name.
        let map = map_of(5, vec![(3, vec![]), (9, vec![])]);
        let indices = Indices {
            variables: BTreeMap::from([(36, 4), (40, 6), (41, 7)]),
            ..Default::default()
        };
        let here = MapEvents::new(&map, None);
        let game = Game::default();
        let code = on_this_map(
            &game,
            &indices,
            &map,
            &[cmd(STORE_EVENT_ID, &[0, 12, 8, 36], "")],
        );
        assert_eq!(
            code,
            Some(vec![
                OP_EVENT_AT,
                0,
                12,
                0,
                8,
                0,
                4,
                0,
                2,
                3,
                0,
                9,
                0,
                OP_DONE
            ])
        );
        let code = on_this_map(
            &game,
            &indices,
            &map,
            &[cmd(STORE_EVENT_ID, &[1, 40, 41, 36], "")],
        );
        assert_eq!(
            code,
            Some(vec![
                OP_EVENT_AT,
                1,
                6,
                0,
                7,
                0,
                4,
                0,
                2,
                3,
                0,
                9,
                0,
                OP_DONE
            ])
        );
        assert!(here.ids().is_some());
        assert_eq!(
            here.after_jump(Some(8)).ids(),
            None,
            "a map the compiler does not know"
        );
        assert_eq!(
            compile_with(&game, &[cmd(STORE_EVENT_ID, &[0, 12, 8, 48], "")]).unwrap(),
            None,
            "without a map"
        );
    }

    #[test]
    fn a_variable_another_one_points_to_is_written_and_read() {
        // The Longing Ribbon's monsters: `V[V[13]] = this event's X`, and
        // its battle's `V[n] = V[V[13]]`. Variable 48 is slot 5 and 13 slot
        // 2. The write into `V[V[n]]` is OP_VAR_AT with `n`'s slot; the read
        // is class 2 with `a`'s, as a variable's. Until 2026-12-15 neither
        // compiled.
        let indices = Indices {
            variables: BTreeMap::from([(13, 2), (48, 5)]),
            ..Default::default()
        };
        let one = |c: Command| on_a_map_with(&indices, &[c]);
        assert_eq!(
            one(cmd(CONTROL_VARS, &[2, 13, 0, 0, 0, 7, 0], "")),
            Some(vec![OP_VAR_AT, 2, 0, 0, 0, 7, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 1, 2, 13, 0], "")),
            Some(vec![OP_VAR, 5, 0, 1, 2, 2, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[2, 13, 0, 0, 6, 10001, 1], "")),
            Some(vec![OP_VAR_AT, 2, 0, 0, 6, 0, 0, 1, 0, OP_DONE]),
            "the hero's x into it"
        );
        // A pointer with no slot does not compile, and the sweep gives both
        // numbers of either form one.
        assert_eq!(one(cmd(CONTROL_VARS, &[2, 14, 0, 0, 0, 7, 0], "")), None);
        assert_eq!(
            crate::indices::command_variables(&[
                cmd(CONTROL_VARS, &[2, 13, 0, 0, 0, 7, 0], ""),
                cmd(CONTROL_VARS, &[0, 48, 48, 1, 2, 14, 0], ""),
            ]),
            BTreeSet::from([13, 14, 48])
        );
    }

    #[test]
    fn a_range_is_one_opcode_however_long() {
        // Ib's "Inherited Reset": switches 1 to 465 off, variables 1 to 91
        // to zero. A range of switches past 64 and any range of variables
        // did not compile until 2026-12-15.
        let indices = Indices {
            variables: (1..=100).map(|v| (v, v as usize + 9)).collect(),
            ..Default::default()
        };
        let one = |c: Command| on_a_map_with(&indices, &[c]);
        assert_eq!(
            one(cmd(CONTROL_SWITCHES, &[1, 1, 465, 1], "")),
            Some(vec![OP_SWITCH_RANGE, 1, 0, 0xD1, 1, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_SWITCHES, &[1, 7, 7, 0], "")),
            Some(vec![OP_SWITCH, 7, 0, 1, OP_DONE]),
            "a range of one is one switch"
        );
        assert_eq!(
            one(cmd(CONTROL_SWITCHES, &[0, 7, 9, 0], "")),
            Some(vec![OP_SWITCH, 7, 0, 1, OP_DONE]),
            "a single one is its first number, as easyrpg reads it"
        );
        assert_eq!(
            one(cmd(CONTROL_SWITCHES, &[1, 9, 7, 0], "")),
            Some(vec![OP_DONE]),
            "a reversed range is nothing"
        );
        // Variables 1 to 91, slots 10 to 100: the last slot, then OP_VAR's
        // operands with the first's. The refresh is asked for if any of
        // them is looked at, and on a map that looks at none, not.
        assert_eq!(
            one(cmd(CONTROL_VARS, &[1, 1, 91, 0, 0, 0, 0], "")),
            Some(vec![OP_VAR_RANGE, 100, 0, 10, 0, 0, 0, 0, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[1, 93, 93, 0, 0, 0, 0], "")),
            one(cmd(CONTROL_VARS, &[0, 93, 93, 0, 0, 0, 0], "")),
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[1, 9, 7, 0, 0, 0, 0], "")),
            Some(vec![OP_DONE])
        );
        // A variable past the ones with a slot does not compile.
        assert_eq!(one(cmd(CONTROL_VARS, &[1, 90, 101, 0, 0, 0, 0], "")), None);
    }

    #[test]
    fn a_control_vars_with_six_parameters_compiles_if_its_operand_reads_one() {
        // easyrpg's `CommandControlVariables` reads `parameters[6]` only for
        // a random number, an item, an actor and a character: a constant, a
        // variable or "other" with six runs as with seven. The test game's
        // troop 11 had two, and both pages were left out.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        for operand in [[0, 3], [1, 48], [7, 2]] {
            let six = [0, 48, 48, 0, operand[0], operand[1]];
            let seven = [0, 48, 48, 0, operand[0], operand[1], 0];
            assert!(one(cmd(CONTROL_VARS, &seven, "")).is_some());
            assert_eq!(
                one(cmd(CONTROL_VARS, &six, "")),
                one(cmd(CONTROL_VARS, &seven, "")),
                "{six:?}"
            );
        }
        for operand in [[3, 1], [4, 1], [5, 1], [6, 10001]] {
            let six = [0, 48, 48, 0, operand[0], operand[1]];
            assert_eq!(one(cmd(CONTROL_VARS, &six, "")), None, "{six:?}");
        }
        assert_eq!(one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 0], "")), None);
        // And the sweep gives its variable a slot.
        let six = cmd(CONTROL_VARS, &[0, 48, 48, 0, 1, 49], "");
        assert_eq!(
            crate::indices::command_variables(&[six]),
            BTreeSet::from([48, 49])
        );
    }

    #[test]
    fn a_slot_past_a_byte_is_a_word_everywhere() {
        // Vampires Dawn's 461st variable, slot 460: what its summons write
        // the party's size into and branch on. Until 2026-12-07 the slot
        // was a byte, and neither compiled.
        let indices = Indices {
            variables: BTreeMap::from([(461, 460), (24, 23)]),
            ..Default::default()
        };
        let code = on_a_map_with(
            &indices,
            &[
                cmd(CONTROL_VARS, &[0, 461, 461, 0, 7, 2, 0], ""),
                cmd(COND_BRANCH, &[1, 461, 0, 4, 4, 1], ""),
                cmd(COND_END, &[], ""),
            ],
        )
        .unwrap();
        assert_eq!(code[..9], [OP_VAR, 0xCC, 0x01, 0, 7, 2, 0, 0, 0]);
        assert_eq!(code[9..16], [OP_IF_VAR, 0xCC, 0x01, 0, 4, 4, 0]);
        // And in a box's text: the slot's two bytes after the mark.
        let lines = with_variables(&["\\v[461]".to_string()], &indices).unwrap();
        let mut messages =
            crate::messages::Messages::new(1, crate::messages::Window::columns(39, 4));
        let at = messages.add(&lines).ok().unwrap();
        assert_eq!(
            messages.data[at..],
            [1, 1, crate::messages::VARIABLE, 0xCC, 0x01]
        );
    }

    #[test]
    fn change_exp_and_change_level_are_op_exp() {
        // See `exp_change` in runtime/level.s for what the ROM does
        // with each bit.
        let mut game = Game::default();
        game.actors.insert(14, vec![]);
        let one = |c: Command| compile_with(&game, &[c]).unwrap().unwrap();
        // 999999 experience to actor 14, in three bytes, without a message.
        assert_eq!(
            one(cmd(CHANGE_EXP, &[1, 14, 0, 0, 999_999, 0], "")),
            [OP_EXP, 14, 0, 0x3F, 0x42, 0x0F, OP_DONE]
        );
        // Two levels off the party, with the message: its pages right after.
        assert_eq!(
            one(cmd(CHANGE_LEVEL, &[0, 0, 1, 0, 2, 1], "")),
            [
                OP_EXP,
                0,
                EXP_BY_LEVELS | EXP_SUBTRACTS | EXP_WITH_MESSAGE,
                2,
                0,
                0,
                OP_LEVEL_PAGE,
                OP_DONE
            ]
        );
        // By a variable: its slot, and 48 is the fifth.
        assert_eq!(
            one(cmd(CHANGE_LEVEL, &[1, 14, 0, 1, 48, 0], "")),
            [
                OP_EXP,
                14,
                EXP_BY_LEVELS | EXP_BY_VARIABLE,
                5,
                0,
                0,
                OP_DONE
            ]
        );
        // The actor by a variable, and more than RM2k's cap, do not compile.
        assert_eq!(
            compile_with(&game, &[cmd(CHANGE_EXP, &[2, 3, 0, 0, 5, 0], "")]).unwrap(),
            None
        );
        assert_eq!(
            compile_with(&game, &[cmd(CHANGE_EXP, &[1, 14, 0, 0, 1_000_000, 0], "")]).unwrap(),
            None
        );
    }

    #[test]
    fn the_condition_branch_asks_an_actor_for_a_condition() {
        // `ConditionalBranch` case 5, sub 6: `HasState(p[3])`. Vampires
        // Dawn's Curse, `[5, 1, 6, 2, 0, 0]`.
        let mut game = Game::default();
        game.actors.insert(1, vec![]);
        let branch = |p: &[i32]| {
            compile_with(&game, &[cmd(COND_BRANCH, p, ""), cmd(COND_END, &[], "")]).unwrap()
        };
        assert_eq!(
            branch(&[5, 1, 6, 2, 0, 0]).unwrap(),
            [OP_IF_ACTOR, COND_ACTOR_STATE as u8, 1, 2, 0, 7, 0, OP_DONE]
        );
    }

    #[test]
    fn the_level_branch_asks_an_actor_for_at_least_that_level() {
        // `ConditionalBranch` case 5, sub 2: `GetLevel() >= p[3]`. It is
        // Vampires Dawn's map 87, event 27: `[5, 1, 2, 30, 0, 0]`. The
        // threshold in the low byte, the actor's starting level in the high
        // one, for an actor with no experience slot.
        let mut game = Game::default();
        game.actors.insert(1, vec![]);
        game.actor_levels.insert(1, 4);
        let branch = |p: &[i32]| {
            compile_with(&game, &[cmd(COND_BRANCH, p, ""), cmd(COND_END, &[], "")]).unwrap()
        };
        assert_eq!(
            branch(&[5, 1, 2, 30, 0, 0]).unwrap(),
            [OP_IF_ACTOR, COND_ACTOR_LEVEL as u8, 1, 30, 4, 7, 0, OP_DONE]
        );
        // An actor the database does not have, and a level past a byte, do
        // not compile.
        assert_eq!(branch(&[5, 2, 2, 30, 0, 0]), None);
        assert_eq!(branch(&[5, 1, 2, 256, 0, 0]), None);
    }

    #[test]
    fn the_hp_branch_asks_an_actor_for_at_least_that_many() {
        // `ConditionalBranch` case 5, sub 3: `GetHp() >= p[3]`. It is The
        // Book of Three's `Reraise KO'd chars`, one per actor from 10 to 15:
        // `[5, 10, 3, 1, 0, 1]`, and in its `else` a `ChangeHP` of 1.
        let mut game = Game::default();
        game.actors.insert(10, vec![]);
        let branch = |p: &[i32]| {
            compile_with(&game, &[cmd(COND_BRANCH, p, ""), cmd(COND_END, &[], "")]).unwrap()
        };
        assert_eq!(
            branch(&[5, 10, 3, 1, 0, 1]).unwrap(),
            [OP_IF_ACTOR, COND_ACTOR_HP as u8, 10, 1, 0, 7, 0, OP_DONE]
        );
        // RM2k's 999, in the word.
        assert_eq!(
            branch(&[5, 10, 3, 999, 0, 1]).unwrap(),
            [
                OP_IF_ACTOR,
                COND_ACTOR_HP as u8,
                10,
                0xE7,
                0x03,
                7,
                0,
                OP_DONE
            ]
        );
        // An actor the database does not have does not compile.
        assert_eq!(branch(&[5, 11, 3, 1, 0, 1]), None);
        // The whole common event's stretch: the `else` is the `ChangeHP`,
        // after the jump that skips it.
        let body = [
            cmd(COND_BRANCH, &[5, 10, 3, 1, 0, 1], ""),
            Command::new(END, 1, "", vec![]),
            cmd(COND_ELSE, &[], ""),
            Command::new(CHANGE_HP, 1, "", vec![1, 10, 0, 0, 1, 0]),
            Command::new(END, 1, "", vec![]),
            cmd(COND_END, &[], ""),
        ];
        assert_eq!(
            compile_with(&game, &body).unwrap().unwrap(),
            [
                OP_IF_ACTOR,
                COND_ACTOR_HP as u8,
                10,
                1,
                0,
                10,
                0,
                OP_GOTO,
                14,
                0,
                OP_HEAL,
                10,
                1,
                0,
                OP_DONE,
            ]
        );
    }

    #[test]
    fn what_the_characters_systems_do_to_the_party() {
        // The forms the troop pages use, each as the ROM reads it: see
        // `actor_change`, `actor_stat` and `ba_enemy_change`.
        let mut game = with_items();
        game.actors.insert(14, vec![]);
        let one = |c: Command| compile_with(&game, &[c]).unwrap().unwrap();
        // 999 off actor 14, lethal.
        assert_eq!(
            one(cmd(CHANGE_HP, &[1, 14, 1, 0, 999, 1], "")),
            [OP_ACTOR, 14, ACT_SUBTRACT | ACT_LETHAL, 0xE7, 0x03, OP_DONE]
        );
        // The one that adds a constant is still OP_HEAL.
        assert_eq!(
            one(cmd(CHANGE_HP, &[0, 0, 0, 0, 50, 0], "")),
            [OP_HEAL, 0, 50, 0, OP_DONE]
        );
        // By a variable: its slot, and 48 is the fifth.
        assert_eq!(
            one(cmd(CHANGE_SP, &[1, 14, 1, 1, 48], "")),
            [
                OP_ACTOR,
                14,
                ACT_SP | ACT_SUBTRACT | ACT_VARIABLE,
                5,
                0,
                OP_DONE
            ]
        );
        // Removing death gets the party up; another condition is taken away,
        // and adding one gives it —death too—.
        assert_eq!(
            one(cmd(CHANGE_CONDITION, &[0, 0, 1, 1], "")),
            [OP_ACTOR, 0, ACT_REVIVE, 0, 0, OP_DONE]
        );
        assert_eq!(
            one(cmd(CHANGE_CONDITION, &[0, 0, 1, 5], "")),
            [OP_ACTOR, 0, ACT_STATE | ACT_TAKE, 5, 0, OP_DONE]
        );
        assert_eq!(
            one(cmd(CHANGE_CONDITION, &[1, 14, 0, 2], "")),
            [OP_ACTOR, 14, ACT_STATE, 2, 0, OP_DONE]
        );
        assert_eq!(
            one(cmd(CHANGE_CONDITION, &[0, 0, 0, 1], "")),
            [OP_ACTOR, 0, ACT_STATE, 1, 0, OP_DONE]
        );
        // Actor 14's HP into variable 48, asking for the refresh: without a map
        // there is no knowing that no page looks at it.
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 5, 14, 2], "")),
            [OP_VAR, 5, 0, 0x80, 5, 14, 0, 2, 0, OP_DONE]
        );
        // Equipping an accessory: its slot, 4, on top of its number.
        let mut game = game.clone();
        let mut users = vec![false; 25];
        users[13] = true;
        game.items.insert(386, (5, users));
        game.items.insert(200, (1, vec![true; 25]));
        let equip = |game: &Game, item: i32| {
            compile_with(game, &[cmd(CHANGE_EQUIPMENT, &[1, 14, 0, 0, item], "")]).unwrap()
        };
        assert_eq!(
            equip(&game, 386).unwrap(),
            [OP_ACTOR, 14, ACT_EQUIP, 0x82, 0x81, OP_DONE]
        );
        // A weapon goes in slot 0; a two-handed one also takes the shield
        // off, and on an actor with two weapons it does not compile.
        assert_eq!(
            equip(&game, 200).unwrap(),
            [OP_ACTOR, 14, ACT_EQUIP, 200, 0, OP_DONE]
        );
        game.two_handed.insert(200);
        assert_eq!(
            equip(&game, 200).unwrap(),
            [
                OP_ACTOR,
                14,
                ACT_EQUIP,
                200,
                0,
                OP_EQUIPMENT,
                14,
                1,
                OP_DONE
            ]
        );
        // On an actor with two weapons the hands are the ROM's,
        // OP_EQUIP_HANDS; a shield there is skipped, as
        // `CommandChangeEquipment` does.
        game.items.insert(201, (2, vec![true; 25]));
        game.two_weapons.insert(14);
        assert_eq!(
            equip(&game, 200).unwrap(),
            [OP_EQUIP_HANDS, 14, 200, 0, OP_DONE]
        );
        assert_eq!(equip(&game, 201).unwrap(), [OP_DONE]);
        game.two_weapons.clear();
        // A shield goes to the second hand, and the ROM takes a two-handed
        // weapon off; one the actor cannot use does nothing.
        assert_eq!(
            equip(&game, 201).unwrap(),
            [OP_EQUIP_HANDS, 14, 201, 0x20, OP_DONE]
        );
        game.items.insert(386, (5, vec![false; 25]));
        assert_eq!(equip(&game, 386).unwrap(), [OP_DONE]);
        // Past the end of its `actor_set`, the actor can use it.
        game.items.insert(386, (5, vec![false; 13]));
        assert_eq!(
            equip(&game, 386).unwrap(),
            [OP_ACTOR, 14, ACT_EQUIP, 0x82, 0x81, OP_DONE]
        );
        // Unequipping a slot is one OP_EQUIPMENT; slot 5, everything, is the
        // five —`RemoveWholeEquipment`—, on an actor or on the party. That is
        // Vampires Dawn's Grab, map 61, and its map 63. Past it, nothing.
        let unequip =
            |game: &Game, p: &[i32]| compile_with(game, &[cmd(CHANGE_EQUIPMENT, p, "")]).unwrap();
        assert_eq!(
            unequip(&game, &[1, 14, 1, 2, 0]).unwrap(),
            [OP_EQUIPMENT, 14, 2, OP_DONE]
        );
        assert_eq!(
            unequip(&game, &[1, 14, 1, 5, 0]).unwrap(),
            [
                OP_EQUIPMENT,
                14,
                0,
                OP_EQUIPMENT,
                14,
                1,
                OP_EQUIPMENT,
                14,
                2,
                OP_EQUIPMENT,
                14,
                3,
                OP_EQUIPMENT,
                14,
                4,
                OP_DONE
            ]
        );
        assert_eq!(
            unequip(&game, &[0, 0, 1, 5, 0]).unwrap()[..3],
            [OP_EQUIPMENT, 0, 0]
        );
        assert!(unequip(&game, &[1, 14, 1, 6, 0]).is_none());
        // An enemy: 70 off the first, lethal; 40 SP off the second.
        assert_eq!(
            one(cmd(CHANGE_MONSTER_HP, &[0, 1, 0, 70, 1], "")),
            [OP_ENEMY, 0, ENEMY_LETHAL, 0xBA, 0xFF, OP_DONE]
        );
        assert_eq!(
            one(cmd(CHANGE_MONSTER_MP, &[1, 1, 0, 40], "")),
            [OP_ENEMY, 1, ENEMY_SP, 0xD8, 0xFF, OP_DONE]
        );
    }

    /// A `ShowPicture` of `name` on `number`: centred at (cx, cy), with
    /// `mode` —RM2k's p[1], 1 by variables—, with the map if `map`, at
    /// `zoom`, transparency `trans`.
    fn picture(
        number: i32,
        name: &str,
        mode: i32,
        at: (i32, i32),
        map: bool,
        zoom: i32,
        trans: i32,
    ) -> Command {
        cmd(
            SHOW_PICTURE,
            &[
                number,
                mode,
                at.0,
                at.1,
                i32::from(map),
                zoom,
                trans,
                1,
                100,
                90,
                80,
                100,
                0,
                0,
            ],
            name,
        )
    }

    fn moving(
        number: i32,
        at: (i32, i32),
        zoom: i32,
        trans: i32,
        tenths: i32,
        wait: bool,
    ) -> Command {
        cmd(
            MOVE_PICTURE,
            &[
                number,
                0,
                at.0,
                at.1,
                0,
                zoom,
                trans,
                0,
                0,
                0,
                0,
                100,
                0,
                0,
                tenths,
                i32::from(wait),
            ],
            "",
        )
    }

    fn moving_by_variables(number: i32, vars: (i32, i32), tenths: i32) -> Command {
        let mut c = moving(number, vars, 100, 0, tenths, false);
        c.parameters[1] = 1;
        c
    }

    /// `commands` compiled for a map that carries `table`.
    fn with_pictures(
        table: &[(PictureKey, u8)],
        indices: &Indices,
        commands: &[Command],
    ) -> Vec<u8> {
        with_pictures_on(table, &[], &[], indices, commands)
    }

    /// The same, with the pictures of `with_map` and of `screen_on_map`
    /// going with the map: see `Pictures::with_map` and
    /// `Pictures::screen_on_map`.
    fn with_pictures_on(
        table: &[(PictureKey, u8)],
        with_map: &[u8],
        screen_on_map: &[u8],
        indices: &Indices,
        commands: &[Command],
    ) -> Vec<u8> {
        with_pictures_veiled(table, with_map, screen_on_map, None, indices, commands)
    }

    /// The same, on a map with a veil: see `Pictures::veil`.
    fn with_pictures_veiled(
        table: &[(PictureKey, u8)],
        with_map: &[u8],
        screen_on_map: &[u8],
        veil: Option<crate::registry::Veil>,
        indices: &Indices,
        commands: &[Command],
    ) -> Vec<u8> {
        let game = Game::default();
        let sound = SoundSettings::default();
        let mut pictures = Pictures {
            table: table.to_vec(),
            big: Vec::new(),
            gathering: false,
            zooms: Vec::new(),
            slides: Vec::new(),
            rises: Vec::new(),
            tinted: Vec::new(),
            translucent: Vec::new(),
            common: Vec::new(),
            in_bodies: BTreeSet::new(),
            other_sets: Vec::new(),
            own_big: BTreeSet::new(),
            with_map: with_map.to_vec(),
            screen_on_map: screen_on_map.to_vec(),
            bands: Vec::new(),
            in_the_map: BTreeSet::new(),
            veil,
            pieces: Vec::new(),
            own_pieces: None,
            ..Pictures::default()
        };
        let mut ctx = Ctx {
            game: &game,
            indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: None,
            graphics: None,
            pictures: Some(&mut pictures),
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        compile_page(&mut ctx, commands, None, 0, 0)
            .unwrap()
            .unwrap()
    }

    /// Where `judged_page` says a page stopped, compiled with nothing.
    fn stopped_at(commands: &[Command]) -> Option<Culprit> {
        let game = Game::default();
        let sound = SoundSettings::default();
        let indices = Indices::default();
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: None,
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        match judged_page(&mut ctx, commands, None, 0, 0) {
            Ok(_) => None,
            Err((Stop::Cannot, at)) => Some(at),
            Err((Stop::Fatal(bad), _)) => panic!("{bad}"),
        }
    }

    #[test]
    fn a_page_that_does_not_compile_names_the_command_it_stopped_at() {
        let wait = cmd(WAIT, &[1], "");
        // The inn's "stayed" does not compile, two commands in.
        assert_eq!(
            stopped_at(&[
                wait.clone(),
                wait.clone(),
                cmd(INN_STAY, &[], ""),
                wait.clone()
            ]),
            Some(Some(2))
        );
        // Inside a branch, it is the command and not the branch.
        let branch = Command::new(COND_BRANCH, 0, "", vec![0, 1, 0, 0, 0, 0]);
        let inside = Command::new(INN_STAY, 1, "", vec![]);
        let end = Command::new(COND_END, 0, "", vec![]);
        assert_eq!(stopped_at(&[branch.clone(), inside, end]), Some(Some(1)));
        // A branch left open stops at the page as a whole.
        assert_eq!(stopped_at(&[branch, wait.clone()]), Some(None));
        assert_eq!(stopped_at(&[wait]), None);
    }

    /// `commands` alone, with nothing around them: the bytes or None.
    fn bare(commands: &[Command]) -> Option<Vec<u8>> {
        keyed(DecisionKey::Unknown, commands)
    }

    /// [`bare`], with what `ConditionalBranch` 8 answers: see
    /// [`Ctx::decision_key`].
    fn keyed(decision_key: DecisionKey, commands: &[Command]) -> Option<Vec<u8>> {
        let game = Game::default();
        let sound = SoundSettings::default();
        let indices = Indices::default();
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: None,
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key,
        };
        compile_page(&mut ctx, commands, None, 0, 0).unwrap()
    }

    #[test]
    fn end_loop_jumps_back_to_after_its_loop() {
        // Wait, Loop, Wait, EndLoop: the jump goes to the second wait, which
        // starts where the first one ends.
        let wait = |indent| Command::new(WAIT, indent, "", vec![1]);
        let first = bare(&[wait(0)]).unwrap();
        let w = first.len() - 1; // without the OP_DONE
        let code = bare(&[
            wait(0),
            Command::new(LOOP, 0, "", vec![]),
            wait(1),
            Command::new(END_LOOP, 0, "", vec![]),
        ])
        .unwrap();
        let mut expected = first[..w].to_vec();
        expected.extend(&first[..w]);
        expected.extend([OP_GOTO, w as u8, 0, OP_DONE]);
        assert_eq!(code, expected);
    }

    #[test]
    fn break_loop_lands_past_the_first_end_loop_after_it() {
        // Loop { if s1 { BreakLoop } Wait } then a switch: the break lands on
        // the switch, past the EndLoop, and the EndLoop goes back to 0.
        let on = |s: i32, indent| Command::new(CONTROL_SWITCHES, indent, "", vec![0, s, s, 0]);
        let code = bare(&[
            Command::new(LOOP, 0, "", vec![]),
            Command::new(COND_BRANCH, 1, "", vec![0, 1, 0, 0, 0, 0]),
            Command::new(BREAK_LOOP, 2, "", vec![]),
            Command::new(COND_END, 1, "", vec![]),
            Command::new(WAIT, 1, "", vec![1]),
            Command::new(END_LOOP, 0, "", vec![]),
            on(7, 0),
        ])
        .unwrap();
        let switch = bare(&[on(7, 0)]).unwrap();
        let switch = &switch[..switch.len() - 1];
        let at = code.len() - 1 - switch.len();
        assert_eq!(&code[at..code.len() - 1], switch);
        assert_eq!(&code[at - 3..at], &[OP_GOTO, 0, 0]);
        let goto = code
            .windows(3)
            .position(|x| x[0] == OP_GOTO && x[1] as usize == at && x[2] == 0);
        assert!(goto.is_some(), "no jump lands past the EndLoop: {code:?}");
    }

    /// Loop { if s1 { BreakLoop } Loop { break } s7 } : the first break lands
    /// past the **inner** `EndLoop`, RPG_RT's bug, on s7 and still in the
    /// outer loop. In an `if`'s own loop, it would land inside the block.
    #[test]
    fn break_loop_before_another_loop_lands_past_that_one() {
        let on = |s: i32, indent| Command::new(CONTROL_SWITCHES, indent, "", vec![0, s, s, 0]);
        let branch = |indent| Command::new(COND_BRANCH, indent, "", vec![0, 1, 0, 0, 0, 0]);
        let code = |code, indent| Command::new(code, indent, "", vec![]);
        let inner = [code(LOOP, 1), code(BREAK_LOOP, 2), code(END_LOOP, 1)];
        let mut page = vec![
            code(LOOP, 0),
            branch(1),
            code(BREAK_LOOP, 2),
            code(COND_END, 1),
        ];
        page.extend(inner.clone());
        page.extend([
            on(7, 1),
            Command::new(WAIT, 1, "", vec![1]),
            code(END_LOOP, 0),
        ]);
        let compiled = bare(&page).unwrap();
        let switch = bare(&[on(7, 0)]).unwrap();
        let switch = &switch[..switch.len() - 1];
        let at = compiled
            .windows(switch.len())
            .position(|w| w == switch)
            .unwrap();
        // Both breaks, the first one's and the inner loop's own.
        let jumps = compiled
            .windows(3)
            .filter(|w| w[0] == OP_GOTO && w[1] as usize == at && w[2] == 0)
            .count();
        assert_eq!(jumps, 2, "{compiled:?}");
        let mut into = vec![code(LOOP, 0), code(BREAK_LOOP, 1), branch(1)];
        into.extend(inner.map(|c| Command {
            indent: c.indent + 1,
            ..c
        }));
        into.extend([code(COND_END, 1), code(END_LOOP, 0)]);
        assert_eq!(bare(&into), None);
    }

    #[test]
    fn end_event_processing_lands_past_the_last_command() {
        // Ib's dolls, map 67: a parallel page whose only command is
        // `EndEventProcessing`, which stands over the pages below it doing
        // nothing. And common event 5, Ib's rose: `if ... {
        // EndEventProcessing }` and the rest of the page, which it skips.
        let on = |s: i32, indent| Command::new(CONTROL_SWITCHES, indent, "", vec![0, s, s, 0]);
        let alone = bare(&[Command::new(END_EVENT_PROCESSING, 0, "", vec![])]).unwrap();
        assert_eq!(alone, [OP_GOTO, 3, 0, OP_DONE]);
        let code = bare(&[
            Command::new(COND_BRANCH, 0, "", vec![0, 1, 0, 0, 0, 0]),
            Command::new(END_EVENT_PROCESSING, 1, "", vec![]),
            Command::new(COND_END, 0, "", vec![]),
            on(7, 0),
        ])
        .unwrap();
        assert_eq!(code.last(), Some(&OP_DONE));
        let end = code.len() - 1;
        let goto = code
            .windows(3)
            .position(|x| x[0] == OP_GOTO && x[1] as usize == end && x[2] == 0);
        assert!(goto.is_some(), "no jump lands on the OP_DONE: {code:?}");
        // A loop it can leave by is a loop that ends.
        assert!(bare(&[
            Command::new(LOOP, 0, "", vec![]),
            on(1, 1),
            Command::new(COND_BRANCH, 1, "", vec![0, 1, 0, 0, 0, 0]),
            Command::new(END_EVENT_PROCESSING, 2, "", vec![]),
            Command::new(COND_END, 1, "", vec![]),
            Command::new(END_LOOP, 0, "", vec![]),
        ])
        .is_some());
    }

    #[test]
    fn end_event_processing_in_a_called_common_event_ends_only_its_frame() {
        // RM2k's `EndEventProcessing` ends the frame it runs in —easyrpg's
        // `Game_Interpreter::EndEventProcessing` moves that frame's index
        // past its last command—, so the caller goes on after the call.
        let mut game = Game::default();
        let on = |s: i32| Command::new(CONTROL_SWITCHES, 0, "", vec![0, s, s, 0]);
        game.common_events.insert(
            9,
            CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1,
                commands: vec![Command::new(END_EVENT_PROCESSING, 0, "", vec![]), on(2)],
            },
        );
        let code = compile_with(&game, &[cmd(CALL_EVENT, &[0, 9, 0], ""), on(7)])
            .unwrap()
            .unwrap();
        let seven = bare(&[on(7)]).unwrap();
        let seven = &seven[..seven.len() - 1];
        let two = bare(&[on(2)]).unwrap();
        let two = &two[..two.len() - 1];
        // The jump, the callee's switch it skips, the caller's switch it
        // lands on, and the page's end.
        let mut expected = vec![OP_GOTO, (3 + two.len()) as u8, 0];
        expected.extend(two);
        expected.extend(seven);
        expected.push(OP_DONE);
        assert_eq!(code, expected);
    }

    #[test]
    fn a_loop_that_never_waits_does_not_compile() {
        let on = |indent| Command::new(CONTROL_SWITCHES, indent, "", vec![0, 1, 1, 0]);
        assert_eq!(
            bare(&[
                Command::new(LOOP, 0, "", vec![]),
                on(1),
                Command::new(END_LOOP, 0, "", vec![])
            ]),
            None
        );
        // An EndLoop without its Loop: RPG_RT stays on it.
        assert_eq!(bare(&[Command::new(END_LOOP, 0, "", vec![])]), None);
    }

    #[test]
    fn a_loop_that_can_break_compiles_without_waiting() {
        // Zounds' mining level, common event 51: a loop that counts and
        // breaks when the count reaches 20, with no wait. It ends, so it
        // compiles; the break lands past the EndLoop.
        let on = |indent| Command::new(CONTROL_SWITCHES, indent, "", vec![0, 1, 1, 0]);
        let breaking = [
            Command::new(LOOP, 0, "", vec![]),
            on(1),
            Command::new(COND_BRANCH, 1, "", vec![0, 1, 0, 0, 0, 0]),
            Command::new(BREAK_LOOP, 2, "", vec![]),
            Command::new(COND_END, 1, "", vec![]),
            Command::new(END_LOOP, 0, "", vec![]),
        ];
        assert!(bare(&breaking).is_some());
        // A jump to a label past the loop ends it too.
        let jumping = [
            Command::new(LOOP, 0, "", vec![]),
            on(1),
            Command::new(JUMP_TO_LABEL, 1, "", vec![3]),
            Command::new(END_LOOP, 0, "", vec![]),
            Command::new(LABEL, 0, "", vec![3]),
        ];
        assert!(bare(&jumping).is_some());
        // A label inside the loop is not a way out, and a break that belongs
        // to an inner loop does not end the outer one.
        let staying = [
            Command::new(LOOP, 0, "", vec![]),
            Command::new(LABEL, 1, "", vec![3]),
            on(1),
            Command::new(JUMP_TO_LABEL, 1, "", vec![3]),
            Command::new(END_LOOP, 0, "", vec![]),
        ];
        assert_eq!(bare(&staying), None);
        let inner = [
            Command::new(LOOP, 0, "", vec![]),
            Command::new(LOOP, 1, "", vec![]),
            Command::new(BREAK_LOOP, 2, "", vec![]),
            Command::new(END_LOOP, 1, "", vec![]),
            on(1),
            Command::new(END_LOOP, 0, "", vec![]),
        ];
        assert_eq!(bare(&inner), None);
    }

    #[test]
    fn started_by_the_decision_key_is_answered_when_compiling_or_asked() {
        // Zounds' jail guards, a parallel page: `if started by the key
        // { switch } else { switch }`. A no jumps to the else; a yes emits
        // nothing and skips it; not knowing does not compile.
        let on = |s: i32, indent| Command::new(CONTROL_SWITCHES, indent, "", vec![0, s, s, 0]);
        let page = [
            Command::new(COND_BRANCH, 0, "", vec![8, 0, 0, 0, 0, 1]),
            on(1, 1),
            Command::new(COND_ELSE, 0, "", vec![]),
            on(2, 1),
            Command::new(COND_END, 0, "", vec![]),
        ];
        let switch = |s| {
            let code = bare(&[on(s, 0)]).unwrap();
            code[..code.len() - 1].to_vec()
        };
        let (one, two) = (switch(1), switch(2));
        let mut yes = one.clone();
        yes.extend([OP_GOTO, (one.len() + 3 + two.len()) as u8, 0]);
        yes.extend(&two);
        yes.push(OP_DONE);
        assert_eq!(keyed(DecisionKey::Yes, &page), Some(yes));
        let mut no = vec![OP_GOTO, (3 + one.len() + 3) as u8, 0];
        no.extend(&one);
        no.extend([OP_GOTO, (3 + one.len() + 3 + two.len()) as u8, 0]);
        no.extend(&two);
        no.push(OP_DONE);
        assert_eq!(keyed(DecisionKey::No, &page), Some(no));
        assert_eq!(keyed(DecisionKey::Unknown, &page), None);
        // A touch page asks the ROM: the same as a no, with the question
        // where the jump was.
        let mut asked = vec![OP_IF_DECISION_KEY, (3 + one.len() + 3) as u8, 0];
        asked.extend(&one);
        asked.extend([OP_GOTO, (3 + one.len() + 3 + two.len()) as u8, 0]);
        asked.extend(&two);
        asked.push(OP_DONE);
        assert_eq!(keyed(DecisionKey::Asked, &page), Some(asked));
        // The triggers: action yes, automatic and parallel no, touch and
        // collision asked.
        assert_eq!(decision_key(TRIGGER_ACTION), DecisionKey::Yes);
        assert_eq!(decision_key(TRIGGER_PARALLEL), DecisionKey::No);
        assert_eq!(decision_key(TRIGGER_AUTOSTART), DecisionKey::No);
        assert_eq!(decision_key(TRIGGER_TOUCH_HERO), DecisionKey::Asked);
        assert_eq!(decision_key(TRIGGER_COLLISION), DecisionKey::Asked);
    }

    /// `commands` compiled for a map that carries `big` as a background
    /// layer, and nothing in its sprites.
    fn with_big(big: &[BigPicture], commands: &[Command]) -> Vec<u8> {
        with_big_and_small(big, &[], commands)
    }

    /// A common event drawn as one big picture with pieces over it: the
    /// backdrop goes up as a big one, what is drawn into it compiles to
    /// nothing, each other is its piece, and an erase takes down the
    /// backdrop's number alone, from any body; another common event's
    /// `ShowPicture` of the same pictures is not drawn.
    #[test]
    fn a_screen_of_pieces_is_its_backdrop_and_the_pieces() {
        use crate::request::PieceSet;
        let show = |n: i32, name: &str| {
            let p = [n, 0, 160, 120, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0];
            cmd(SHOW_PICTURE, &p, name)
        };
        let key = |c: &Command| picture_key(c).unwrap();
        let (back, portrait) = (show(12, "back"), show(13, "portrait"));
        let (lamp, rose) = (show(14, "lamp"), show(18, "rose"));
        let all = Pictures {
            pieces: vec![PieceSet {
                common: 8,
                backdrop: key(&back),
                image: 5,
                drawn: vec![key(&portrait)],
                pieces: vec![(key(&lamp), 2), (key(&rose), 300)],
            }],
            ..Default::default()
        };
        let indices = Indices::default();
        let of = |number: i32, c: &Command| {
            let pictures = all.clone().of_common(number);
            compile_picture(c, Some(&pictures), &indices).unwrap()
        };
        let up = vec![OP_BIG_SHOW, 12, 5, 0, 100, 100, 100, 0, 100, 0, 160, 0];
        assert_eq!(of(8, &back), Some(up));
        assert_eq!(of(8, &portrait), Some(vec![]));
        assert_eq!(of(8, &lamp), Some(vec![OP_BIG_PIECE, 2, 0]));
        assert_eq!(of(8, &rose), Some(vec![OP_BIG_PIECE, 44, 1]));
        for common in [8, 9] {
            let erase = |n: i32| of(common, &cmd(ERASE_PICTURE, &[n], ""));
            let down = vec![OP_PICTURE_ERASE, PICTURE_BIG | 12];
            assert_eq!(erase(12), Some(down));
            assert_eq!(erase(13), None);
            assert_eq!(erase(14), None);
        }
        assert_eq!(of(9, &back), None);
        assert_eq!(of(9, &lamp), None);
    }

    /// A picture the console does not show still takes its number from a
    /// big one, which hides the map; from a small one it does not, nor from
    /// a number no big picture has.
    #[test]
    fn a_picture_left_out_takes_down_the_big_one_of_its_number() {
        let show = |n: i32, name: &str| {
            let p = [n, 0, 160, 120, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0];
            cmd(SHOW_PICTURE, &p, name)
        };
        let big = BigPicture {
            key: picture_key(&show(2, "card")).unwrap(),
            image: 0,
            center: (160, 120),
            texture: false,
            dims: false,
        };
        let digit = (picture_key(&show(3, "digit")).unwrap(), 0);
        let of = |c: Command| {
            with_big_and_small(
                std::slice::from_ref(&big),
                std::slice::from_ref(&digit),
                &[c],
            )
        };
        assert_eq!(
            of(show(2, "left out")),
            [OP_PICTURE_ERASE, PICTURE_BIG | 2, OP_DONE]
        );
        assert_eq!(of(show(3, "left out")), [OP_DONE]);
        assert_eq!(of(show(4, "left out")), [OP_DONE]);
    }

    /// The same, on a map whose sprites carry `table` too.
    fn with_big_and_small(
        big: &[BigPicture],
        table: &[(PictureKey, u8)],
        commands: &[Command],
    ) -> Vec<u8> {
        let game = Game::default();
        let sound = SoundSettings::default();
        let indices = Indices::default();
        let mut pictures = Pictures {
            table: table.to_vec(),
            big: big.to_vec(),
            gathering: false,
            zooms: Vec::new(),
            slides: Vec::new(),
            rises: Vec::new(),
            tinted: Vec::new(),
            translucent: Vec::new(),
            common: Vec::new(),
            in_bodies: BTreeSet::new(),
            other_sets: Vec::new(),
            own_big: BTreeSet::new(),
            with_map: Vec::new(),
            screen_on_map: Vec::new(),
            bands: Vec::new(),
            in_the_map: BTreeSet::new(),
            veil: None,
            pieces: Vec::new(),
            own_pieces: None,
            ..Pictures::default()
        };
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: None,
            graphics: None,
            pictures: Some(&mut pictures),
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        compile_page(&mut ctx, commands, None, 0, 0)
            .unwrap()
            .unwrap()
    }

    /// Desert Nightmare's intro, map 6, shrunk: a black picture and the
    /// title over it, the title faded in and out, then the black one out
    /// —and the map is seen—. Only the last fade takes the layer down: after
    /// the title's the black one is still seen in RM2k. And not one that a
    /// later move of the page brings back.
    #[test]
    fn a_big_picture_faded_to_nothing_is_taken_down() {
        let black = cmd(
            SHOW_PICTURE,
            &[1, 0, 160, 120, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0],
            "Schwarz",
        );
        let title = cmd(
            SHOW_PICTURE,
            &[2, 0, 160, 120, 0, 100, 100, 1, 100, 100, 100, 100, 0, 0],
            "Introtext",
        );
        let fade = |n: i32, to: i32| {
            cmd(
                MOVE_PICTURE,
                &[
                    n, 0, 160, 120, 0, 100, to, 0, 100, 100, 100, 100, 0, 0, 30, 1,
                ],
                "",
            )
        };
        let bigs = [
            BigPicture {
                key: picture_key(&black).unwrap(),
                image: 0,
                center: (160, 120),
                // As in the game, whose other pages zoom it: its moves are
                // `OP_BIG_ZOOM`s.
                texture: true,
                dims: false,
            },
            BigPicture {
                key: picture_key(&title).unwrap(),
                image: 1,
                center: (160, 120),
                texture: false,
                dims: false,
            },
        ];
        let erases = |code: &[u8]| {
            code.windows(2)
                .filter(|w| w[0] == OP_PICTURE_ERASE && w[1] & PICTURE_BIG != 0)
                .count()
        };
        let intro = with_big(
            &bigs,
            &[
                black.clone(),
                title.clone(),
                fade(2, 0),
                fade(2, 100),
                fade(1, 100),
            ],
        );
        // Both go down, the title first: faded over the black one, it is
        // the big picture up, which the console keeps over the one under.
        assert_eq!(erases(&intro), 2);
        assert_eq!(
            &intro[intro.len() - 5..],
            [
                OP_PICTURE_ERASE,
                PICTURE_BIG | 2,
                OP_PICTURE_ERASE,
                PICTURE_BIG | 1,
                OP_DONE
            ]
        );
        let and_back = with_big(&bigs, &[black.clone(), fade(1, 100), fade(1, 0)]);
        assert_eq!(erases(&and_back), 0);

        // Desert Nightmare's motel at night, map 32: the black one fades out
        // in two seconds without waiting, and the page goes on. It is taken
        // down where the page has waited those two seconds —after the
        // second `Wait`, not the third—, or before something else comes.
        let fade_on = cmd(
            MOVE_PICTURE,
            &[
                1, 0, 160, 120, 0, 100, 100, 0, 100, 100, 100, 100, 0, 0, 20, 0,
            ],
            "",
        );
        let wait = |tenths: i32| cmd(WAIT, &[tenths], "");
        let delay = |tenths: i32| {
            let frames = (tenths as i64 * FRAMES_PER_TENTH) as u16;
            let [low, high] = frames.to_le_bytes();
            [OP_DELAY, low, high]
        };
        let scene = with_big(
            &bigs,
            &[black.clone(), fade_on.clone(), wait(15), wait(5), wait(10)],
        );
        assert_eq!(erases(&scene), 1);
        let mut tail = delay(15).to_vec();
        tail.extend(delay(5));
        tail.extend([OP_PICTURE_ERASE, PICTURE_BIG | 1]);
        tail.extend(delay(10));
        tail.push(OP_DONE);
        assert_eq!(&scene[scene.len() - tail.len()..], tail);
        // Another big one shown before the fade's time takes the layer
        // itself, and a take-down in between would flash the map: the
        // black one stays up until then, as before.
        let before_the_title = with_big(&bigs, &[black, fade_on, wait(5), title]);
        assert_eq!(erases(&before_the_title), 0);
    }

    /// One that is black over the screen hides no map, so nothing takes it
    /// down as it fades out; the title over it goes down on its own fade,
    /// with the black still up.
    #[test]
    fn a_black_over_the_screen_is_not_taken_down() {
        let show = |n: i32, name: &str| {
            cmd(
                SHOW_PICTURE,
                &[n, 0, 160, 120, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0],
                name,
            )
        };
        let fade = |n: i32| {
            cmd(
                MOVE_PICTURE,
                &[
                    n, 0, 160, 120, 0, 100, 100, 0, 100, 100, 100, 100, 0, 0, 30, 1,
                ],
                "",
            )
        };
        let (black, title) = (show(1, "Schwarz"), show(2, "Introtext"));
        let big = |c: &Command, image: u16, dims: bool| BigPicture {
            key: picture_key(c).unwrap(),
            image,
            center: (160, 120),
            texture: false,
            dims,
        };
        let bigs = [big(&black, 0, true), big(&title, 1, false)];
        let erased = |code: &[u8]| -> Vec<u8> {
            code.windows(2)
                .filter(|w| w[0] == OP_PICTURE_ERASE && w[1] & PICTURE_BIG != 0)
                .map(|w| w[1] & !PICTURE_BIG)
                .collect()
        };
        assert!(erased(&with_big(&bigs, &[black.clone(), fade(1)])).is_empty());
        let both = [black.clone(), title, fade(2), fade(1)];
        assert_eq!(erased(&with_big(&bigs, &both)), [2]);
    }

    #[test]
    fn a_big_picture_s_move_lasts_as_long_as_it_says() {
        // Credits taller than four screens, shown below the screen and
        // taken up for 56 seconds: 3360 frames, whole in the move's word
        // —until 2026-12-23, 510 of them—, to a y above the screen.
        let show = cmd(
            SHOW_PICTURE,
            &[1, 0, 160, 720, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0],
            "Credits",
        );
        let big = BigPicture {
            key: picture_key(&show).unwrap(),
            image: 0,
            center: (160, 720),
            texture: false,
            dims: false,
        };
        let up = cmd(
            MOVE_PICTURE,
            &[
                1, 0, 160, -343, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0, 560, 1,
            ],
            "",
        );
        let out = with_big(std::slice::from_ref(&big), &[show.clone(), up.clone()]);
        let at = out.iter().position(|&b| b == OP_BIG_MOVE).unwrap();
        let word = |k: usize| i16::from_le_bytes([out[at + k], out[at + k + 1]]);
        assert_eq!((word(6), word(8), word(10)), (3360, 160, -343));
        // A longer one than the console divides stops at what it does.
        let forever = cmd(
            MOVE_PICTURE,
            &[
                1, 0, 160, -343, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0, 20000, 0,
            ],
            "",
        );
        let out = with_big(std::slice::from_ref(&big), &[show, forever]);
        let at = out.iter().position(|&b| b == OP_BIG_MOVE).unwrap();
        assert_eq!(&out[at + 6..at + 8], &[0xFF, 0xFE]);
    }

    #[test]
    fn a_big_picture_goes_up_scrolls_fades_and_comes_down() {
        // A sheet of instructions: 300x299 centred at (160, 150), that
        // go up to 50 in four seconds; the console computes the corner.
        let show = cmd(
            SHOW_PICTURE,
            &[6, 0, 160, 150, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0],
            "Billboard",
        );
        let big = BigPicture {
            key: picture_key(&show).unwrap(),
            image: 2,
            center: (160, 150),
            texture: false,
            dims: false,
        };
        let up = cmd(
            MOVE_PICTURE,
            &[6, 0, 160, 50, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0, 40, 1],
            "",
        );
        assert_eq!(
            with_big(
                std::slice::from_ref(&big),
                &[show, up, cmd(ERASE_PICTURE, &[6], "")]
            ),
            [
                OP_BIG_SHOW,
                6,
                2,
                0,
                100,
                100,
                100,
                0,
                100,
                0,
                160,
                0,
                OP_BIG_MOVE,
                6,
                100,
                100,
                100,
                0,
                240,
                0,
                160,
                0,
                50,
                0,
                0,
                100,
                OP_DELAY,
                240,
                0,
                OP_PICTURE_ERASE,
                PICTURE_BIG | 6,
                OP_DONE
            ]
        );
        // A photo: with the map, shrinking to nothing in two seconds, which
        // is fading to black; and a wave and a saturation.
        let photo = cmd(
            SHOW_PICTURE,
            &[20, 0, 160, 120, 1, 100, 0, 1, 100, 100, 100, 200, 2, 8],
            "Photo",
        );
        let big = BigPicture {
            key: picture_key(&photo).unwrap(),
            image: 0,
            center: (160, 120),
            texture: false,
            dims: false,
        };
        let shrink = cmd(
            MOVE_PICTURE,
            &[20, 0, 160, 120, 0, 0, 0, 0, 100, 100, 100, 100, 2, 4, 20, 0],
            "",
        );
        assert_eq!(
            with_big(&[big], &[photo, shrink]),
            [
                OP_BIG_SHOW,
                20,
                0,
                0,
                100,
                100,
                100,
                0,
                200,
                8,
                160,
                0,
                OP_BIG_MOVE,
                20,
                100,
                100,
                100,
                100,
                120,
                0,
                160,
                0,
                120,
                0,
                4,
                100,
                OP_DONE
            ]
        );
    }

    #[test]
    fn a_big_picture_with_a_texture_zooms_instead_of_fading() {
        // The photo of map 212: shown at 100, shrinking to nothing in two
        // seconds with the page waiting; then back to half, and past the
        // size it was shown at, which only the texture can do.
        let photo = cmd(
            SHOW_PICTURE,
            &[20, 0, 160, 120, 1, 100, 0, 1, 100, 100, 100, 100, 0, 60],
            "Photo",
        );
        let big = BigPicture {
            key: picture_key(&photo).unwrap(),
            image: 3,
            center: (160, 120),
            texture: true,
            dims: false,
        };
        let shrink = cmd(
            MOVE_PICTURE,
            &[
                20, 0, 160, 120, 0, 0, 0, 0, 100, 100, 100, 100, 0, 5497976, 20, 1,
            ],
            "",
        );
        let half = moving(20, (160, 120), 50, 0, 0, false);
        assert_eq!(
            with_big(
                std::slice::from_ref(&big),
                &[photo.clone(), shrink.clone(), half]
            ),
            [
                OP_BIG_SHOW,
                20,
                3,
                0,
                100,
                100,
                100,
                0,
                100,
                0,
                160,
                0,
                OP_BIG_ZOOM,
                20,
                100,
                100,
                100,
                0,
                120,
                0,
                160,
                0,
                120,
                0,
                0,
                100,
                0,
                OP_DELAY,
                120,
                0,
                OP_BIG_ZOOM,
                20,
                0,
                0,
                0,
                0,
                0,
                0,
                160,
                0,
                120,
                0,
                0,
                100,
                50,
                OP_DONE
            ]
        );
        // Shown at half, a move to 100 is twice its size; without a
        // texture it is not done.
        let small = cmd(
            SHOW_PICTURE,
            &[20, 0, 160, 120, 1, 50, 0, 1, 100, 100, 100, 100, 0, 0],
            "Photo",
        );
        let grown = moving(20, (160, 120), 100, 0, 10, false);
        let mut big = BigPicture {
            key: picture_key(&small).unwrap(),
            ..big
        };
        assert_eq!(
            with_big(std::slice::from_ref(&big), std::slice::from_ref(&grown)),
            [
                OP_BIG_ZOOM,
                20,
                0,
                0,
                0,
                0,
                60,
                0,
                160,
                0,
                120,
                0,
                0,
                100,
                200,
                OP_DONE
            ]
        );
        big.texture = false;
        assert_eq!(with_big(&[big], &[grown]), [OP_DONE]);
    }

    #[test]
    fn the_scan_writes_down_what_each_move_zooms_to() {
        let game = Game::default();
        let sound = SoundSettings::default();
        let indices = Indices::default();
        let mut pictures = Pictures::gathering();
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: None,
            songs: None,
            graphics: None,
            pictures: Some(&mut pictures),
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let commands = [
            moving(20, (160, 120), 0, 0, 20, true),
            moving(20, (160, 120), 0, 50, 20, true),
            moving(3, (10, 10), 100, 0, 5, false),
        ];
        compile_page(&mut ctx, &commands, None, 0, 0).unwrap();
        assert_eq!(pictures.zooms, [(20, 0), (3, 100)]);
        assert_eq!(
            pictures.slides,
            [(20, 160), (3, 10)],
            "and where each goes sideways, once"
        );
        assert_eq!(
            pictures.rises,
            [(20, 120), (3, 10)],
            "and up or down, which keeps a tall one whole"
        );
        assert_eq!(
            pictures.tinted,
            [20, 3],
            "and their tone, black, is not the neutral"
        );
    }

    #[test]
    fn a_big_picture_slides_in_as_it_fades_in() {
        // Vampires Dawn's portrait on map 17: shown half off the left edge
        // at transparency 100, slid to the middle as it appears, waiting,
        // and out to the right as it goes. The conversion drew it where the
        // first move leaves it, (160, 80); the show and each move say the
        // centre's x, and the console scrolls the layer from there.
        let show = cmd(
            SHOW_PICTURE,
            &[1, 0, 0, 80, 0, 100, 100, 0, 100, 100, 100, 100, 0, 0],
            "alaine",
        );
        let big = BigPicture {
            key: picture_key(&show).unwrap(),
            image: 5,
            center: (160, 80),
            texture: false,
            dims: false,
        };
        let code = with_big(
            std::slice::from_ref(&big),
            &[show, moving(1, (160, 80), 100, 0, 50, true)],
        );
        assert_eq!(
            code,
            [
                OP_BIG_SHOW,
                1,
                5,
                0,
                100,
                100,
                100,
                100,
                100,
                0,
                0,
                0,
                OP_BIG_MOVE,
                1,
                0,
                0,
                0,
                0,
                44,
                1,
                160,
                0,
                80,
                0,
                0,
                100,
                OP_DELAY,
                44,
                1,
                OP_DONE
            ]
        );
        // Out past the left edge, a negative x.
        let out = with_big(
            std::slice::from_ref(&big),
            &[moving(1, (-40, 80), 100, 100, 0, false)],
        );
        assert_eq!((out[0], &out[8..10]), (OP_BIG_MOVE, &[0xD8, 0xFF][..]));
        // On a map that also shows a small picture under the number, the
        // move goes to both, and the wait after them: which is up is only
        // known when it runs. The test game's meadow slides its digit 1
        // and shows a big one under 1 too.
        let digit = picture(1, "Digit1", 0, (40, 40), false, 100, 0);
        let both = with_big_and_small(
            std::slice::from_ref(&big),
            &[(picture_key(&digit).unwrap(), 5)],
            &[moving(1, (280, 200), 100, 0, 10, true)],
        );
        assert_eq!(both[0], OP_BIG_MOVE);
        let small = size_of(OP_BIG_MOVE);
        assert_eq!(&both[small..small + 2], [OP_PICTURE_MOVE, 5]);
        assert_eq!(
            &both[both.len() - 4..],
            [OP_DELAY, 60, 0, OP_DONE],
            "one wait, after both"
        );
        // One with a texture stays where it is sideways: mode 7 places it.
        let textured = BigPicture {
            texture: true,
            dims: false,
            ..big
        };
        assert_eq!(
            with_big(&[textured], &[moving(1, (0, 80), 100, 0, 5, false)]),
            [OP_DONE]
        );
    }

    #[test]
    fn two_pictures_take_their_slots() {
        let a = picture(3, "Sign", 0, (100, 175), false, 100, 0);
        let b = picture(1, "Rec", 0, (250, 200), false, 50, 0);
        let table = [(picture_key(&a).unwrap(), 0), (picture_key(&b).unwrap(), 1)];
        let code = with_pictures(
            &table,
            &Indices::default(),
            &[a, b, cmd(ERASE_PICTURE, &[3], "")],
        );
        assert_eq!(
            code,
            [
                OP_PICTURE,
                0,
                0,
                0,
                100,
                0,
                175,
                0,
                100,
                90,
                80,
                0,
                OP_PICTURE,
                1,
                1,
                0,
                250,
                0,
                200,
                0,
                100,
                90,
                80,
                0,
                OP_PICTURE_ERASE,
                0,
                OP_DONE
            ]
        );
    }

    /// Desert Nightmare's start menu: each option's lit box is the part of
    /// a drawing whose rest is in the map, so it goes with the map though
    /// its `ShowPicture` says the screen —see `map_pictures` in
    /// rm2k-snes-convert—.
    #[test]
    fn a_part_of_a_drawing_in_the_map_goes_with_the_map() {
        let lit = picture(1, "Introauswahl_2", 0, (160, 120), false, 100, 0);
        let table = [(picture_key(&lit).unwrap(), 0)];
        let alone = with_pictures(&table, &Indices::default(), std::slice::from_ref(&lit));
        let part = with_pictures_on(&table, &[0], &[], &Indices::default(), &[lit]);
        assert_eq!(alone[3], 0);
        assert_eq!(part[3], PICTURE_MAP_FIXED | PICTURE_SCREEN);
        assert_eq!((&alone[..3], &alone[4..]), (&part[..3], &part[4..]));
    }

    /// Desert Nightmare's hit dog, on map 11: shown by the running dog's
    /// variables with the screen, where RM2k shows its map —see
    /// `Pictures::screen_on_map`—, so it goes with the map; and moved, which
    /// the runtime does to it, unlike to one whose `ShowPicture` says the
    /// map, because of `PICTURE_SCREEN`.
    #[test]
    fn a_screen_picture_where_rm2k_shows_its_map_goes_with_it_and_moves() {
        let hit = picture(1, "Hund_Animation4", 1, (14, 15), false, 100, 0);
        let slide = moving_by_variables(1, (14, 15), 0);
        let table = [(picture_key(&hit).unwrap(), 2)];
        let mut indices = Indices::default();
        indices.variables.insert(14, 3);
        indices.variables.insert(15, 4);
        let commands = [hit, slide];
        let alone = with_pictures(&table, &indices, &commands);
        let on_map = with_pictures_on(&table, &[], &[0], &indices, &commands);
        assert_eq!(alone[3], PICTURE_BY_VARIABLE);
        assert_eq!(
            on_map[3],
            PICTURE_BY_VARIABLE | PICTURE_MAP_FIXED | PICTURE_SCREEN
        );
        // The rest is the same, the move's mode too.
        assert_eq!((&alone[..3], &alone[4..]), (&on_map[..3], &on_map[4..]));
        assert_eq!(alone[12], OP_PICTURE_MOVE);
        assert_eq!(alone[12 + 7], PICTURE_BY_VARIABLE);
    }

    #[test]
    fn a_picture_the_map_does_not_carry_is_accepted_undone() {
        let a = picture(3, "Sign", 0, (100, 175), false, 100, 0);
        let elsewhere = picture(3, "Sign", 0, (101, 175), false, 100, 0);
        let table = [(picture_key(&a).unwrap(), 0)];
        // The same file somewhere else is another picture: its pixels round
        // differently.
        let code = with_pictures(
            &table,
            &Indices::default(),
            &[elsewhere, cmd(ERASE_PICTURE, &[4], "")],
        );
        assert_eq!(code, [OP_DONE]);
    }

    #[test]
    fn a_move_not_done_still_waits() {
        // Vampires Dawn's Tradan, EV0029: a parallel loop that shows a cloud
        // and slides it sideways for ten seconds, waiting. The map does not
        // carry the picture —or the console cannot move it like that—, so
        // the move is not done; its wait is, or the loop never ends a frame.
        let slide = moving(19, (320, 120), 100, 40, 100, true);
        let code = with_pictures(
            &[],
            &Indices::default(),
            &[
                Command::new(LOOP, 0, "", vec![]),
                Command {
                    indent: 1,
                    ..slide.clone()
                },
                Command::new(END_LOOP, 0, "", vec![]),
            ],
        );
        assert_eq!(code, [OP_DELAY, 0x58, 0x02, OP_GOTO, 0, 0, OP_DONE]);
        // Without the wait, nothing; with a zero, the frame still ends.
        let still = moving(19, (320, 120), 100, 40, 100, false);
        assert_eq!(with_pictures(&[], &Indices::default(), &[still]), [OP_DONE]);
        let at_once = moving(19, (320, 120), 100, 40, 0, true);
        assert_eq!(
            with_pictures(&[], &Indices::default(), &[at_once]),
            [OP_DELAY, 0, 0, OP_DONE]
        );
    }

    #[test]
    fn a_veil_is_shown_moved_and_erased_by_its_scroll() {
        // Tradan's clouds: 640x242 on RM2k's screen, 512x226 on the
        // console's, so half is (256, 113). Shown at (0, 120): the corner
        // is (0 - 256, 112 - 113), and BG2 scrolls by minus that. Moved to
        // (320, 120) in ten seconds, waiting: the corner goes 256 to the
        // right, the scroll to (0, 1), in 600 frames.
        let veil = crate::registry::Veil {
            number: 19,
            name: "cloudsky".to_string(),
            half: (256, 113),
        };
        let mut show = picture(19, "CloudSky", 0, (0, 120), false, 100, 40);
        show.string = "CloudSky".to_string();
        let code = with_pictures_veiled(
            &[],
            &[],
            &[],
            Some(veil.clone()),
            &Indices::default(),
            &[
                show,
                moving(19, (320, 120), 100, 40, 100, true),
                cmd(ERASE_PICTURE, &[19], ""),
            ],
        );
        assert_eq!(
            code,
            [
                OP_VEIL, VEIL_SHOW, 0, 1, 1, 0, 0, 0, OP_VEIL, VEIL_MOVE, 0, 0, 1, 0, 0x58, 0x02,
                OP_DELAY, 0x58, 0x02, OP_VEIL, VEIL_ERASE, 0, 0, 0, 0, 0, 0, OP_DONE
            ]
        );
        // Another number, or another picture under its number, is not it.
        let other = picture(18, "CloudSky", 0, (0, 120), false, 100, 40);
        let named = picture(19, "Sun", 0, (0, 120), false, 100, 40);
        let code = with_pictures_veiled(
            &[],
            &[],
            &[],
            Some(veil),
            &Indices::default(),
            &[other, named],
        );
        assert_eq!(code, [OP_DONE]);
    }

    /// Vampires Dawn's world, map 1: `Night1` shown at 100, faded to 60,
    /// and back to 100: up and not seen, then seen, then not.
    #[test]
    fn a_veil_fades_in_and_out() {
        let veil = crate::registry::Veil {
            number: 19,
            name: "night1".to_string(),
            half: (256, 224),
        };
        let mut show = picture(19, "Night1", 0, (0, 120), false, 100, 100);
        show.string = "Night1".to_string();
        let code = with_pictures_veiled(
            &[],
            &[],
            &[],
            Some(veil),
            &Indices::default(),
            &[
                show,
                moving(19, (20, 120), 100, 60, 2, true),
                moving(19, (40, 120), 100, 100, 2, true),
            ],
        );
        // At (0, 120) the corner is (-256, 112 - 224), and BG2 scrolls by
        // (256, 112); 20 across is 16 on the console. Two tenths are 12
        // frames.
        assert_eq!(
            code,
            [
                OP_VEIL,
                VEIL_SHOW | VEIL_UNSEEN,
                0,
                1,
                112,
                0,
                0,
                0,
                OP_VEIL,
                VEIL_MOVE,
                240,
                0,
                112,
                0,
                12,
                0,
                OP_DELAY,
                12,
                0,
                OP_VEIL,
                VEIL_MOVE | VEIL_UNSEEN,
                224,
                0,
                112,
                0,
                12,
                0,
                OP_DELAY,
                12,
                0,
                OP_DONE
            ]
        );
    }

    #[test]
    fn by_variables_and_with_the_map() {
        let smoke = picture(8, "Smoke", 1, (153, 154), true, 35, 40);
        let key = picture_key(&smoke).unwrap();
        assert!(key.by_variable && key.map_fixed && key.at.is_none());
        let mut indices = Indices::default();
        indices.variables.insert(153, 7);
        indices.variables.insert(154, 9);
        let code = with_pictures(&[(key, 1)], &indices, std::slice::from_ref(&smoke));
        let mode = PICTURE_BY_VARIABLE | PICTURE_MAP_FIXED;
        assert_eq!(
            code,
            [OP_PICTURE, 1, 0, mode, 7, 0, 9, 0, 100, 90, 80, 40, OP_DONE]
        );
        // Without a slot for its variables it cannot be placed.
        let code = with_pictures(
            &[(picture_key(&smoke).unwrap(), 1)],
            &Indices::default(),
            &[smoke],
        );
        assert_eq!(code, [OP_DONE]);
    }

    #[test]
    fn a_move_changes_tone_and_transparency_and_waits() {
        let sign = picture(3, "Sign", 0, (100, 175), false, 100, 0);
        let table = [(picture_key(&sign).unwrap(), 0)];
        let code = with_pictures(
            &table,
            &Indices::default(),
            &[moving(3, (100, 175), 100, 50, 35, true)],
        );
        assert_eq!(
            code,
            [
                OP_PICTURE_MOVE,
                0,
                0,
                0,
                0,
                50,
                210,
                0,
                100,
                0,
                175,
                0,
                OP_DELAY,
                210,
                0,
                OP_DONE
            ]
        );
        // Past a byte of frames it steps every second one: half the steps.
        let long = |tenths| {
            with_pictures(
                &table,
                &Indices::default(),
                &[moving(3, (100, 175), 100, 50, tenths, false)],
            )
        };
        assert_eq!(long(42)[6..8], [252, 0]);
        assert_eq!(long(43)[6..8], [129, PICTURE_PACE]);
        assert_eq!(long(50)[6..8], [150, PICTURE_PACE]);
        assert_eq!(long(85)[6..8], [255, PICTURE_PACE]);
        // And past 510 every third, up to every eighth: Desert Nightmare's
        // card goes up for 1200, 240 steps of five.
        assert_eq!(long(86)[6..8], [172, 2 * PICTURE_PACE]);
        assert_eq!(long(200)[6..8], [240, 4 * PICTURE_PACE]);
        assert_eq!(long(340)[6..8], [255, 7 * PICTURE_PACE]);
        assert_eq!(long(341), [OP_DONE]);
        // At another zoom it does not: the console does not zoom small
        // pictures.
        let zooms = moving(3, (100, 175), 50, 0, 10, false);
        assert_eq!(
            with_pictures(&table, &Indices::default(), &[zooms]),
            [OP_DONE]
        );
        // Two pictures under one number, one placed elsewhere: it goes to
        // the move's place, whichever is up.
        let other = picture(3, "Other", 0, (10, 10), false, 100, 0);
        let both = [table[0].clone(), (picture_key(&other).unwrap(), 0)];
        let code = with_pictures(
            &both,
            &Indices::default(),
            &[moving(3, (10, 10), 100, 0, 1, false)],
        );
        assert_eq!(
            code,
            [OP_PICTURE_MOVE, 0, 0, 0, 0, 0, 6, 0, 10, 0, 10, 0, OP_DONE]
        );
        // With the map, the place goes as it is: what it adds to where the
        // picture was going is the console's to work out.
        let shadow = picture(17, "shadow", 0, (100, 115), true, 55, 100);
        let table = [(picture_key(&shadow).unwrap(), 1)];
        let code = with_pictures(
            &table,
            &Indices::default(),
            &[moving(17, (0, 0), 55, 50, 10, true)],
        );
        assert_eq!(
            code,
            [
                OP_PICTURE_MOVE,
                1,
                0,
                0,
                0,
                50,
                60,
                0,
                0,
                0,
                0,
                0,
                OP_DELAY,
                60,
                0,
                OP_DONE
            ]
        );
    }

    #[test]
    fn a_move_elsewhere_slides_the_picture() {
        // Zounds' menu bar: shown above the screen, it slides down in eight
        // frames —a tenth and a third, rounded by the tenths to six—.
        let bar = picture(5, "Bar", 0, (160, 0), false, 100, 100);
        let table = [(picture_key(&bar).unwrap(), 2)];
        let code = with_pictures(
            &table,
            &Indices::default(),
            &[moving(5, (160, 8), 100, 0, 1, false)],
        );
        assert_eq!(
            code,
            [OP_PICTURE_MOVE, 2, 0, 0, 0, 0, 6, 0, 160, 0, 8, 0, OP_DONE]
        );
        // Off the left of the screen is a negative centre.
        let code = with_pictures(
            &table,
            &Indices::default(),
            &[moving(5, (-60, 8), 100, 0, 1, false)],
        );
        assert_eq!(&code[7..12], &[0, 0xC4, 0xFF, 8, 0]);
        // By variables, their slots; without slots it is not done.
        let mut indices = Indices::default();
        indices.variables.insert(162, 3);
        indices.variables.insert(163, 4);
        let code = with_pictures(&table, &indices, &[moving_by_variables(5, (162, 163), 1)]);
        assert_eq!(&code[7..12], &[PICTURE_BY_VARIABLE, 3, 0, 4, 0]);
        let code = with_pictures(
            &table,
            &Indices::default(),
            &[moving_by_variables(5, (162, 163), 1)],
        );
        assert_eq!(code, [OP_DONE]);
    }

    #[test]
    fn rotating_is_not_a_picture_and_enlarging_is() {
        let mut spin = picture(1, "x", 0, (0, 0), false, 100, 0);
        spin.parameters[12] = 1;
        let mut big = picture(1, "x", 0, (0, 0), false, 150, 0);
        big.parameters[12] = 0;
        assert!(picture_key(&spin).is_none());
        assert_eq!(picture_key(&big).map(|k| k.zoom), Some(150));
        let mut past = big.clone();
        past.parameters[5] = PICTURE_ZOOM_MAX + 1;
        assert!(picture_key(&past).is_none());
    }

    #[test]
    fn change_gold_by_a_variable_is_its_slot() {
        // Sern's forge and the bets: the amount is in a variable, and 48 is
        // the fifth slot. The same five bytes as a constant.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CHANGE_GOLD, &[0, 1, 48], "")),
            Some(vec![OP_GOLD, GOLD_BY_VARIABLE, 5, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CHANGE_GOLD, &[1, 1, 48], "")),
            Some(vec![
                OP_GOLD,
                GOLD_SUBTRACTS | GOLD_BY_VARIABLE,
                5,
                0,
                0,
                OP_DONE
            ])
        );
    }

    #[test]
    fn change_items_by_a_variable_is_op_item_var() {
        // The Book of Three's essences: item 130, as many as variable 48
        // says —slot 5—. Vampires Dawn's: the item in the variable too.
        let game = with_items();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CHANGE_ITEMS, &[0, 0, 130, 1, 48], "")),
            Some(vec![OP_ITEM_VAR, AMOUNT_BY_VARIABLE, 130, 0, 5, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CHANGE_ITEMS, &[1, 1, 48, 0, 3], "")),
            Some(vec![
                OP_ITEM_VAR,
                ITEM_SUBTRACTS | ITEM_BY_VARIABLE,
                5,
                0,
                3,
                0,
                OP_DONE
            ])
        );
        assert_eq!(
            one(cmd(CHANGE_ITEMS, &[0, 1, 48, 1, 48], "")),
            Some(vec![
                OP_ITEM_VAR,
                ITEM_BY_VARIABLE | AMOUNT_BY_VARIABLE,
                5,
                0,
                5,
                0,
                OP_DONE
            ])
        );
        // A variable with no slot, or a constant item out of the inventory,
        // does not compile.
        assert_eq!(one(cmd(CHANGE_ITEMS, &[0, 1, 49, 0, 1], "")), None);
        assert_eq!(
            one(cmd(CHANGE_ITEMS, &[0, 0, game.items_n as i32, 1, 48], "")),
            None
        );
        // The constant one is still OP_ITEM.
        assert_eq!(
            one(cmd(CHANGE_ITEMS, &[1, 0, 130, 0, 2], "")),
            Some(vec![OP_ITEM, 130, 0, 0xFE, OP_DONE])
        );
    }

    #[test]
    fn change_monster_hp_by_a_variable_is_its_slot() {
        // Taran's Last Stand: variable 6 —slot 5 here— off the first enemy,
        // not lethal. The MP's too, which no game uses.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CHANGE_MONSTER_HP, &[0, 1, 1, 48, 0], "")),
            Some(vec![
                OP_ENEMY,
                0,
                ENEMY_BY_VARIABLE | ENEMY_SUBTRACTS,
                5,
                0,
                OP_DONE
            ])
        );
        assert_eq!(
            one(cmd(CHANGE_MONSTER_HP, &[2, 0, 1, 48, 1], "")),
            Some(vec![
                OP_ENEMY,
                2,
                ENEMY_BY_VARIABLE | ENEMY_LETHAL,
                5,
                0,
                OP_DONE
            ])
        );
        assert_eq!(
            one(cmd(CHANGE_MONSTER_MP, &[1, 1, 1, 48], "")),
            Some(vec![
                OP_ENEMY,
                1,
                ENEMY_SP | ENEMY_BY_VARIABLE | ENEMY_SUBTRACTS,
                5,
                0,
                OP_DONE
            ])
        );
        // The percentage, and a variable with no slot, do not.
        assert_eq!(one(cmd(CHANGE_MONSTER_HP, &[0, 1, 2, 50, 0], "")), None);
        assert_eq!(one(cmd(CHANGE_MONSTER_HP, &[0, 1, 1, 49, 0], "")), None);
    }

    #[test]
    fn a_characters_screen_position_is_class_six() {
        // Map 207's smoke: the screen x and y, 4 and 5, of RM2k's screen.
        // The ROM works them out: see `character_screen`.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 6, 10001, 4], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 6, 0, 0, 4, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 6, 10001, 5], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 6, 0, 0, 5, 0, OP_DONE])
        );
        // The facing still does not compile.
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 6, 10001, 3], "")),
            None
        );
    }

    #[test]
    fn the_heros_map_is_class_six_and_an_events_is_zero() {
        // Desert Nightmare's common event 20, the use of any item, starts
        // with `[0, 19, 19, 0, 6, 10001, 0]`: the hero's map id, which the
        // ROM reads from `map_rm2k`. An event's, this one's or any other,
        // is RPG_RT 2000's 0, a constant: see VAR_CHARACTER.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 6, 10001, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 6, 0, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 6, 10005, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 0, 0, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 1, 6, 3, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x81, 0, 0, 0, 0, 0, OP_DONE])
        );
        // The Maniac patch's event id is not RM2k's.
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 6, 10001, 6], "")),
            None
        );
    }

    #[test]
    fn setting_a_variable_past_the_word_saturates() {
        // Common event 45 of the game this was built for sets six variables
        // to 999999 as "no cell": they land at the word's ceiling, and the
        // floor's mirror image too. Adding past the word still does not
        // compile: the ROM's sum wraps around.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 0, 999_999, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 0, 0xFF, 0x7F, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 0, -999_999, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 0, 0x00, 0x80, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 1, 0, 999_999, 0], "")),
            None
        );
    }

    #[test]
    fn a_random_operand_takes_any_range_in_the_word() {
        // The Book of Three's common event 19, "Random Chest List", draws
        // 100 to 500 and 1000 to 2500; until 2026-10-14 a range wider than
        // 255 did not compile. Reversed ends are swapped, as
        // `ControlVariables::Random` does, and an end outside the word still
        // does not compile.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 3, 1000, 2500], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 3, 0xE8, 0x03, 0xC4, 0x09, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 3, 500, 100], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 3, 100, 0, 0xF4, 0x01, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 1, 3, -0x8000, 0x7FFF], "")),
            Some(vec![OP_VAR, 5, 0, 0x81, 3, 0x00, 0x80, 0xFF, 0x7F, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 3, -10, -5], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 3, 0xF6, 0xFF, 0xFB, 0xFF, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 3, 0, 0x8000], "")),
            None
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 3, -0x8001, 0], "")),
            None
        );
    }

    #[test]
    fn multiply_divide_and_modulo_compile() {
        // The Book of Three's Cash Reward, `var 8 *= var 9`, and The Frozen
        // World's HP percentages, `*= 100` and `/= var`. Until 2026-10-14
        // only set, add and subtract compiled. A constant outside the word
        // still does not, as with adding.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 3, 1, 48, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x83, 1, 5, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 4, 0, -100, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x84, 0, 0x9C, 0xFF, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 5, 3, 1, 6], "")),
            Some(vec![OP_VAR, 5, 0, 0x85, 3, 1, 0, 6, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 3, 0, 0x8000, 0], "")),
            None
        );
        // Bitwise or and the rest are Maniacs', not RM2k's.
        assert_eq!(one(cmd(CONTROL_VARS, &[0, 48, 48, 6, 0, 1, 0], "")), None);
    }

    #[test]
    fn dividing_by_a_constant_past_the_word_is_exact() {
        // Zounds' common events 26, 62 and 63 split money into digits with
        // `mod 100000`, `mod 1000000` and `/ 100000`. For a word, a modulo
        // by a constant past it is the identity —an add of 0— and a
        // quotient is 0 —a set—, whatever the signs: C's `%` and `/`, which
        // RPG_RT and easyrpg's `VarMod` and `VarDiv` use.
        let game = Game::default();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 5, 0, 100_000, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x81, 0, 0, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 5, 0, -1_000_000, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x81, 0, 0, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 4, 0, 100_000, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 0, 0, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 4, 0, -0x8001, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 0, 0, 0, 0, 0, OP_DONE])
        );
        // 32768 itself: -32768 % 32768 is 0, so the modulo is by -32768,
        // which gives the same remainder for every word; and -32768 / 32768
        // is -1, which no single operation says, so it does not compile.
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 5, 0, 0x8000, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x85, 0, 0x00, 0x80, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 4, 0, 0x8000, 0], "")),
            None
        );
    }

    #[test]
    fn an_item_count_compiles() {
        // The Book of Three's Denner's Tails, item 126, and Eilonwy's
        // Essences; and the equipped count, which counts empty slots for 0.
        let game = with_items();
        let one = |c: Command| compile_with(&game, &[c]).unwrap();
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 4, 126, 0], "")),
            Some(vec![OP_VAR, 5, 0, 0x80, 4, 126, 0, 0, 0, OP_DONE])
        );
        assert_eq!(
            one(cmd(CONTROL_VARS, &[0, 48, 48, 1, 4, 0, 1], "")),
            Some(vec![OP_VAR, 5, 0, 0x81, 4, 0, 0, 1, 0, OP_DONE])
        );
        // Held: only what the inventory carries; and no third count.
        assert_eq!(one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 4, 0, 0], "")), None);
        assert_eq!(
            one(cmd(
                CONTROL_VARS,
                &[0, 48, 48, 0, 4, game.items_n as i32, 0],
                ""
            )),
            None
        );
        assert_eq!(one(cmd(CONTROL_VARS, &[0, 48, 48, 0, 4, 1, 2], "")), None);
    }

    #[test]
    fn what_the_rom_cannot_do_to_the_party_does_not_compile() {
        let mut game = Game::default();
        game.actors.insert(14, vec![]);
        let fails = |c: Command| compile_with(&game, &[c]).unwrap().is_none();
        // A number `ControlVariables::Actor` does not have —the level, 0, is
        // one it does since 2026-10-16— and an actor the database does not.
        assert!(fails(cmd(CONTROL_VARS, &[0, 48, 48, 0, 5, 14, 15], "")));
        assert!(fails(cmd(CONTROL_VARS, &[0, 48, 48, 0, 5, 15, 2], "")));
        // An enemy's HP by a percentage, and a condition past the byte.
        assert!(fails(cmd(CHANGE_MONSTER_HP, &[0, 1, 2, 50, 1], "")));
        assert!(fails(cmd(CHANGE_CONDITION, &[0, 0, 0, 256], "")));
    }

    // --- `\V[n]` ---------------------------------------------------------------

    #[test]
    fn a_variables_value_goes_in_the_text_as_its_slot() {
        // A line like "The hero has \V[0173] coins to spend".
        // The value counts as one letter of the line, and its slot follows
        // the escape byte.
        let indices = Indices {
            variables: BTreeMap::from([(173, 7)]),
            ..Default::default()
        };
        let code =
            on_a_map_with(&indices, &[cmd(SHOW_MESSAGE, &[], "has \\V[0173] souls")]).unwrap();
        assert_eq!(code, [OP_MESSAGE, 0, 0, OP_DONE]);
        let mut messages =
            crate::messages::Messages::new(1, crate::messages::Window::columns(39, 4));
        let lines = with_variables(&["a\\v[173]b".to_string()], &indices).unwrap();
        let at = messages.add(&lines).ok().unwrap();
        // One line of three units: a, the value, b.
        assert_eq!(
            messages.data[at..],
            [1, 3, 65, crate::messages::VARIABLE, 7, 0, 66]
        );
    }

    #[test]
    fn a_choices_options_and_the_box_before_a_number_take_the_variables_too() {
        // Frozen World's merchants: "[Keep Lutine's \V[0126] gold]" as an
        // option, and the use menu's "(have \V[0103])" in the box in front
        // of an `InputNumber`. Both went raw to `escape_tail`, which refuses
        // the backslash.
        let indices = Indices {
            variables: BTreeMap::from([(126, 4), (103, 5), (143, 3)]),
            ..Default::default()
        };
        let mut choice = vec![cmd(SHOW_CHOICE, &[1], "Buy/[Keep \\V[0126] gold]")];
        for (n, text) in ["Buy", "[Keep \\V[0126] gold]"].iter().enumerate() {
            choice.push(Command::new(SHOW_CHOICE_OPTION, 0, text, vec![n as i32]));
            choice.push(Command::new(END, 1, "", vec![]));
        }
        choice.push(cmd(SHOW_CHOICE_END, &[], ""));
        assert!(on_a_map_with(&indices, &choice).is_some());
        let page = [
            cmd(SHOW_MESSAGE, &[], "[1] Health Candy (have \\V[0103])"),
            cmd(INPUT_NUMBER, &[2, 143], ""),
        ];
        assert!(on_a_map_with(&indices, &page).is_some());
    }

    #[test]
    fn a_double_backslash_is_a_literal_one_and_hides_the_escape_after_it() {
        // "HP: \V[0031] \\ \V[0032]": current over maximum.
        let indices = Indices {
            variables: BTreeMap::from([(31, 1), (32, 2)]),
            ..Default::default()
        };
        let lines =
            with_variables(&["HP: \\V[0031] \\\\ \\V[0032]".to_string()], &indices).unwrap();
        let mut messages =
            crate::messages::Messages::new(1, crate::messages::Window::columns(39, 4));
        let at = messages.add(&lines).ok().unwrap();
        // 'H' 'P' ':' ' ' value ' ' '\' ' ' value, as font indices (ASCII - 32).
        assert_eq!(
            messages.data[at..],
            [
                1,
                9,
                40,
                48,
                26,
                0,
                crate::messages::VARIABLE,
                1,
                0,
                0,
                60,
                0,
                crate::messages::VARIABLE,
                2,
                0
            ]
        );
        // A `\\V[1]` is a backslash and the letters "V[1]", not a variable.
        let lines = with_variables(&["\\\\V[1]".to_string()], &indices).unwrap();
        let at = messages.add(&lines).ok().unwrap();
        assert_eq!(messages.data[at..], [1, 5, 60, 54, 59, 17, 61]);
    }

    #[test]
    fn an_actors_name_is_baked_into_the_text_unless_it_can_change() {
        let indices = Indices {
            hero_names: BTreeMap::from([(2, "Kai".to_string())]),
            renames: vec![(3, "Lu".to_string())],
            ..Default::default()
        };
        // The leader and the renamed actor 3 go as marks, for the ROM to
        // write; actor 4, who is in no database, stays as it was.
        let out = with_names(
            &["Hi \\N[2]! \\n[2] \\N[0] \\N[03] \\N[4]".to_string()],
            &indices,
        );
        let (leader, three) = (crate::messages::name_mark(0), crate::messages::name_mark(3));
        assert_eq!(out, [format!("Hi Kai! Kai {leader} {three} \\N[4]")]);
        // The box takes them whole; without them the escape is dropped, and
        // the box compiles without the name and says so.
        let mut messages =
            crate::messages::Messages::new(1, crate::messages::Window::columns(39, 4));
        assert!(messages
            .add(&with_names(&["\\N[2] \\N[0] \\N[3]".to_string()], &indices))
            .is_ok());
        assert!(messages.take_dropped().is_empty());
        assert!(messages.add(&["\\N[2]".to_string()]).is_ok());
        assert!(messages
            .add(&with_names(&["\\N[4]".to_string()], &indices))
            .is_ok());
        assert_eq!(messages.take_dropped(), ["\\N[2]", "\\N[4]"]);
    }

    /// An escape the console cannot show is dropped, the box compiles, and
    /// each one is a loss of its command, once per command: a
    /// `ShowMessage`'s and a choice's options'.
    #[test]
    fn an_escape_the_console_cannot_show_is_dropped_and_noted() {
        let mut page = vec![
            cmd(SHOW_MESSAGE, &[], "\\$\\c[2]Gold\\c[0] on \\c[2]hand\\q"),
            cmd(SHOW_MESSAGE, &[], "plain"),
            cmd(SHOW_CHOICE, &[1], "\\>Yes/No"),
        ];
        for (n, text) in ["\\>Yes", "No\\_"].iter().enumerate() {
            page.push(Command::new(SHOW_CHOICE_OPTION, 0, text, vec![n as i32]));
            page.push(Command::new(END, 1, "", vec![]));
        }
        page.push(cmd(SHOW_CHOICE_END, &[], ""));
        let (code, losses) = losses_on_a_map(&Game::default(), &page);
        assert!(code.is_some(), "the page compiles");
        let dropped: Vec<(Option<usize>, String)> = losses
            .iter()
            .filter(|l| l.kind == "message-escape-dropped")
            .map(|l| (l.path[0].1, l.text.split(' ').next().unwrap().to_string()))
            .collect();
        // The `ShowMessage` types its colours; the options do not, and drop
        // the instant text after what the escapes drop.
        let want = [(0, "\\$"), (0, "\\q"), (2, "\\_"), (2, "\\>")];
        let want: Vec<(Option<usize>, String)> = want
            .iter()
            .map(|(i, e)| (Some(*i), e.to_string()))
            .collect();
        assert_eq!(dropped, want);
        assert!(losses[0].text.contains("gold window"), "{}", losses[0].text);
    }

    /// `ChangeMapTileset` is dropped and the page runs: Frozen World's
    /// intro on map 9 is the page that asks for one. Until 2026-10-16 the
    /// page was left out whole.
    #[test]
    fn a_tileset_change_is_dropped_and_the_page_runs() {
        let page = [
            cmd(CHANGE_MAP_TILESET, &[11], ""),
            cmd(WAIT, &[1], ""),
            cmd(CHANGE_MAP_TILESET, &[0], ""),
        ];
        let (code, losses) = losses_on_a_map(&Game::default(), &page);
        assert!(code.is_some(), "the page compiles");
        let kinds: Vec<(&str, Option<usize>)> =
            losses.iter().map(|l| (l.kind, l.path[0].1)).collect();
        assert_eq!(
            kinds,
            [
                ("tileset-not-changed", Some(0)),
                ("tileset-not-changed", Some(2))
            ]
        );
        assert!(losses[0].text.contains("tileset 11"), "{}", losses[0].text);
        assert_eq!(losses[0].to_json()["name"], "ChangeMapTileset");
    }

    /// On a map the converter made variants of —its own ChipSet 8, then 11
    /// and 14—, `ChangeMapTileset` swaps one in by its place: 11 is the
    /// first variant, 8 and 0 are the map's own, and a ChipSet the map was
    /// not made with is dropped, as on any map. Frozen World's bazaar, map
    /// 9, is drawn with 8 and its intro asks for 11.
    #[test]
    fn a_tileset_change_swaps_in_a_variant_of_the_map() {
        let page = [
            cmd(CHANGE_MAP_TILESET, &[11], ""),
            cmd(CHANGE_MAP_TILESET, &[14], ""),
            cmd(CHANGE_MAP_TILESET, &[8], ""),
            cmd(CHANGE_MAP_TILESET, &[0], ""),
            cmd(CHANGE_MAP_TILESET, &[13], ""),
        ];
        let (code, losses) = losses_on_a_map_drawn(&Game::default(), &page, &[], &[8, 11, 14]);
        assert_eq!(
            code.unwrap(),
            [
                OP_CHANGE_TILESET,
                1,
                OP_CHANGE_TILESET,
                2,
                OP_CHANGE_TILESET,
                0,
                OP_CHANGE_TILESET,
                0,
                OP_DONE
            ]
        );
        let kinds: Vec<(&str, Option<usize>)> =
            losses.iter().map(|l| (l.kind, l.path[0].1)).collect();
        assert_eq!(kinds, [("tileset-not-changed", Some(4))]);
        // Not a debt: where it is not done, it is a loss of its own.
        let debts = page_debts(&Game::default(), &Indices::default(), &page, None).unwrap();
        assert!(debts.is_empty(), "{debts:?}");
    }

    /// `ChangeHeroName` is the actor's place among the renamed ones and
    /// which of the game's names it takes, counted from one: zero is the
    /// database's.
    #[test]
    fn a_rename_is_the_actors_place_and_the_names() {
        let indices = Indices {
            renames: vec![
                (5, "Ann".to_string()),
                (2, "Bo".to_string()),
                (5, "Cid".to_string()),
            ],
            ..Default::default()
        };
        assert_eq!(indices.renamed_actors(), [5, 2]);
        let code = on_a_map_with(&indices, &[cmd(CHANGE_HERO_NAME, &[5], "Cid")]).unwrap();
        assert_eq!(code, [OP_CHANGE_NAME, 0, 3, OP_DONE]);
        let code = on_a_map_with(&indices, &[cmd(CHANGE_HERO_NAME, &[2], "Bo")]).unwrap();
        assert_eq!(code, [OP_CHANGE_NAME, 1, 2, OP_DONE]);
        // One the indices do not know —it cannot happen with the game's—
        // stops the page.
        assert!(on_a_map_with(&indices, &[cmd(CHANGE_HERO_NAME, &[2], "Zed")]).is_none());
    }

    /// `ConditionalBranch` case 5, sub 1: `GetName() == com.string`, which
    /// the ROM asks as which of the known names the actor carries.
    #[test]
    fn the_name_branch_asks_which_of_the_known_names() {
        let mut game = Game::default();
        for (id, name) in [(2, "Bo"), (5, "Ann"), (7, "Ed"), (9, "Flo")] {
            game.actor_names.insert(id, name.to_string());
        }
        let indices = Indices {
            renames: vec![
                (5, "Cid".to_string()),
                (2, "Al".to_string()),
                (5, "Ann".to_string()),
                (9, "Fish".to_string()),
            ],
            typed: vec![9],
            ..Default::default()
        };
        let map = crate::game::Map {
            id: 5,
            events: Vec::new(),
        };
        let branch = |actor: i32, name: &str| {
            let commands = [
                cmd(COND_BRANCH, &[5, actor, 1, 0, 0, 1], name),
                cmd(COND_END, &[], ""),
            ];
            on_this_map(&game, &indices, &map, &commands)
        };
        let asks = |place: u8, first: u8, last: u8| {
            let name = COND_ACTOR_NAME as u8;
            Some(vec![OP_IF_ACTOR, name, place, first, last, 7, 0, OP_DONE])
        };
        // A rename, the database's, and one that is both.
        // The one the player names goes first.
        assert_eq!(branch(2, "Al"), asks(2, 2, 2));
        assert_eq!(branch(2, "Bo"), asks(2, 0, 0));
        assert_eq!(branch(5, "Ann"), asks(1, 0, 3));
        assert_eq!(branch(9, "Fish"), asks(0, 4, 4));
        assert_eq!(branch(9, "Flo"), asks(0, 0, 0));
        // Never: another actor's rename, and the same letters in another
        // case.
        let never = Some(vec![OP_GOTO, 3, 0, OP_DONE]);
        assert_eq!(branch(2, "Cid"), never);
        assert_eq!(branch(2, "al"), never);
        // An actor nobody renames: always, or never.
        let always = [OP_IF_ACTOR, COND_ACTOR_LEVEL as u8, 7, 0, 0, 7, 0, OP_DONE];
        assert_eq!(branch(7, "Ed"), Some(always.to_vec()));
        assert_eq!(branch(7, "ED"), never);
        // One who does not exist stops the page.
        assert_eq!(branch(3, "Bo"), None);
    }

    /// `EnterHeroName`: the actor's place among the ones the player names,
    /// and whether the present name goes in typed. The symbols page is a
    /// loss and the screen opens; nobody's name opens nothing.
    #[test]
    fn the_name_screen_opens_on_the_actors_place() {
        let indices = Indices {
            typed: vec![4, 8],
            ..Default::default()
        };
        let open = |p: &[i32]| on_a_map_with(&indices, &[cmd(ENTER_HERO_NAME, p, "")]).unwrap();
        assert_eq!(open(&[4, 0, 0]), [OP_ENTER_NAME, 0, 0, OP_DONE]);
        assert_eq!(open(&[8, 0, 1]), [OP_ENTER_NAME, 1, 1, OP_DONE]);
        assert_eq!(open(&[8, 1, 0]), [OP_ENTER_NAME, 1, 0, OP_DONE]);
        assert_eq!(open(&[99, 0, 0]), [OP_DONE]);
        assert!(indices.name_at_run_time(8));
    }

    #[test]
    fn a_variable_the_rom_cannot_show_does_not_compile() {
        let indices = Indices {
            variables: BTreeMap::from([(173, 7)]),
            ..Default::default()
        };
        let fails = |text: &str| on_a_map_with(&indices, &[cmd(SHOW_MESSAGE, &[], text)]).is_none();
        // One without a slot stops the page; the nested one and one without
        // brackets are escapes the console cannot show, and are dropped.
        assert!(fails("\\V[0174]"));
        assert!(!fails("\\V[\\V[0173]]"));
        assert!(!fails("\\V173"));
        assert!(!fails("\\V[173]"));
    }

    // --- the shared common event bodies -----------------------------------------

    fn common(trigger: i32, switch: Option<i32>, commands: Vec<Command>) -> CommonEvent {
        CommonEvent {
            trigger,
            switch_flag: switch.is_some(),
            switch_id: switch.unwrap_or(1),
            commands,
        }
    }

    #[test]
    fn a_common_event_on_a_switch_past_the_bitmap_never_starts() {
        // Switch 2000 is past the table, which here ends at 1023: reading it
        // would go past `switches`.
        let mut game = Game::default();
        let on = cmd(CONTROL_SWITCHES, &[0, 1, 1, 0], "");
        game.common_events
            .insert(4, common(3, Some(2000), vec![on.clone()]));
        game.common_events.insert(5, common(3, Some(20), vec![on]));
        let indices = Indices {
            switch_top: 1023,
            ..Default::default()
        };
        assert_eq!(crate::commons::automatic(&game, &indices), [(5, 20)]);
    }

    // --- switches past 1023 ------------------------------------------------------

    /// The Frozen World's table: it names up to 1077.
    fn frozen_world() -> Indices {
        Indices {
            switch_top: 1077,
            ..Default::default()
        }
    }

    /// Map 19's event 12 starts by turning on switch 1051, past the 1024 the
    /// ROM held for every game until 2026-10-15: with a table to 1077 it
    /// compiles, with the switch as a word.
    #[test]
    fn a_switch_past_1023_is_turned_on_when_the_table_holds_it() {
        let code = on_a_map_with(
            &frozen_world(),
            &[cmd(CONTROL_SWITCHES, &[0, 1051, 1051, 0], "")],
        )
        .expect("the page does not compile");
        assert_eq!(code[..4], [OP_SWITCH, 0x1B, 0x04, 1]);
        // And a range that ends at the table's last one, and a toggle.
        assert!(on_a_map_with(
            &frozen_world(),
            &[cmd(CONTROL_SWITCHES, &[1, 1070, 1077, 1], "")]
        )
        .is_some());
        assert!(on_a_map_with(
            &frozen_world(),
            &[cmd(CONTROL_SWITCHES, &[0, 1077, 1077, 2], "")]
        )
        .is_some());
    }

    /// Until 2026-10-15 a `ControlSwitches` was not checked at all, and one
    /// past the table wrote into whatever RAM followed it. Now it does not
    /// compile, and neither does a range or a toggle that reaches past.
    #[test]
    fn a_switch_past_the_table_is_not_written() {
        let past =
            |p: &[i32]| on_a_map_with(&frozen_world(), &[cmd(CONTROL_SWITCHES, p, "")]).is_none();
        assert!(past(&[0, 1078, 1078, 0]));
        assert!(past(&[1, 1070, 1080, 1]));
        assert!(past(&[0, 1078, 1078, 2]));
    }

    /// And the branch, which until 2026-10-15 was refused past 1023 in any
    /// game: Frozen World's map 14 page 15 asks about one.
    #[test]
    fn a_branch_on_a_switch_past_1023_compiles_when_the_table_holds_it() {
        let branch = |s: i32| {
            on_a_map_with(
                &frozen_world(),
                &[
                    cmd(COND_BRANCH, &[0, s, 0, 0, 0, 0], ""),
                    cmd(COND_END, &[], ""),
                ],
            )
        };
        let code = branch(1060).expect("the branch does not compile");
        assert_eq!(code[..5], [OP_IF, COND_SWITCH as u8, 0x24, 0x04, 0]);
        assert!(branch(1078).is_none());
    }

    fn call(number: i32) -> Command {
        cmd(CALL_EVENT, &[0, number, 0], "")
    }

    fn shared(game: &Game) -> crate::commons::Shared {
        shared_with(game, &Pictures::default())
    }

    fn shared_with(game: &Game, pictures: &Pictures) -> crate::commons::Shared {
        shared_with_sets(game, pictures, &BTreeMap::new())
    }

    /// [`shared_with`], each body compiled with the common pictures of its
    /// set in `sets`.
    fn shared_with_sets(
        game: &Game,
        pictures: &Pictures,
        sets: &BTreeMap<(bool, i32), usize>,
    ) -> crate::commons::Shared {
        use crate::messages::{Messages, Window};
        let indices = Indices::default();
        let sound = SoundSettings::default();
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let mut songs = Songs::default();
        let mut troops = Troops::default();
        let setting = crate::commons::Setting {
            game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            pictures,
            sets,
            landings: None,
        };
        let plan = crate::commons::plan(&setting, BTreeSet::new(), &messages, &songs).unwrap();
        crate::commons::compile(
            &setting,
            &plan,
            &mut messages,
            &mut songs,
            &mut troops,
            &mut Losses::default(),
        )
        .unwrap()
    }

    #[test]
    fn an_automatic_common_event_calls_the_others_by_index() {
        // 4 is automatic on switch 30 and calls 2 twice and 3, which does not
        // compile: 2 is compiled once, and the call to 3 is skipped, as a
        // pasted call whose body does not compile is. 5 is automatic without
        // a switch, which is not taken; 6 is called by nobody.
        let mut game = Game::default();
        let on = |s: i32| cmd(CONTROL_SWITCHES, &[0, s, s, 0], "");
        game.common_events.insert(2, common(5, None, vec![on(11)]));
        game.common_events
            .insert(3, common(5, None, vec![cmd(LOOP, &[], "")]));
        game.common_events
            .insert(4, common(3, Some(30), vec![call(2), call(3), call(2)]));
        game.common_events.insert(5, common(3, None, vec![on(12)]));
        game.common_events.insert(6, common(5, None, vec![on(13)]));
        let s = shared(&game);
        let numbers: Vec<i32> = s.bodies.iter().map(|(n, _)| *n).collect();
        assert_eq!(numbers, [2, 4]);
        assert_eq!(s.bodies[0].1, [OP_SWITCH, 11, 0, 1, OP_RETURN]);
        assert_eq!(s.bodies[1].1, [OP_CALL, 0, OP_CALL, 0, OP_RETURN]);
        assert_eq!(s.autostart, [(30, 1)]);
        assert_eq!(s.depth, Some(2));
    }

    /// The Book of Three's map item, common event 23: automatic on switch
    /// 38, which the item turns on from the menu on any map, it shows the
    /// 640x480 `bo3map` at half its size —the whole screen— until a key, and
    /// erases it. The body, compiled without a map, shows it if the
    /// cartridge carries it as a big picture: those are the cartridge's,
    /// not a map's. Until 2026-10-19 it was accepted without being done, and
    /// the item waited for a key over the map.
    #[test]
    fn a_common_event_without_a_map_shows_a_big_picture() {
        let show = cmd(
            SHOW_PICTURE,
            &[2, 0, 160, 120, 0, 50, 0, 1, 100, 100, 100, 100, 0, 60],
            "bo3map",
        );
        let mut game = Game::default();
        game.common_events.insert(
            23,
            common(
                3,
                Some(38),
                vec![
                    show.clone(),
                    cmd(ERASE_PICTURE, &[2], ""),
                    cmd(CONTROL_SWITCHES, &[0, 38, 38, 1], ""),
                ],
            ),
        );
        let off = [OP_SWITCH, 38, 0, 0];
        let blind = shared(&game);
        assert_eq!(blind.bodies[0].1, [&off[..], &[OP_RETURN]].concat());
        let pictures = Pictures {
            big: vec![BigPicture {
                key: picture_key(&show).unwrap(),
                image: 3,
                center: (160, 120),
                texture: false,
                dims: false,
            }],
            ..Pictures::default()
        };
        let seen = shared_with(&game, &pictures);
        assert_eq!(
            seen.bodies[0].1,
            [
                &[OP_BIG_SHOW, 2, 3, 0, 100, 100, 100, 0, 100, 0, 160, 0][..],
                &[OP_PICTURE_ERASE, PICTURE_BIG | 2],
                &off,
                &[OP_RETURN],
            ]
            .concat()
        );
    }

    /// Zounds' record player, common event 36: automatic on switch 95,
    /// which the item turns on from the menu on any map, it slides its bar
    /// —number 1— down onto the screen and fades a disc in —number 2—. The
    /// body, compiled without a map, names both by the cartridge's common
    /// table, image bit 7 set, in its set's slots from the top; and the
    /// fade moves the disc, not the big picture another common event shows
    /// under number 2 —the notebook's background, 29's—, which every body
    /// can show. Until 2026-10-20 neither was shown, and from that day to
    /// this test the fade was the big one's.
    #[test]
    fn a_common_event_without_a_map_shows_its_small_pictures() {
        let bar = cmd(
            SHOW_PICTURE,
            &[1, 0, 160, -15, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0, 0, 0],
            "Zounds_Barra_Tocadiscos",
        );
        let disc = cmd(
            SHOW_PICTURE,
            &[
                2, 0, 160, 30, 0, 100, 100, 1, 100, 100, 100, 100, 0, 0, 100, 0,
            ],
            "Discos Test",
        );
        let notebook = cmd(
            SHOW_PICTURE,
            &[
                2, 0, 160, 120, 0, 100, 100, 0, 100, 100, 100, 100, 0, 0, 100, 0,
            ],
            "Zounds_Notas_Fondo",
        );
        let mut game = Game::default();
        game.common_events.insert(
            36,
            common(
                3,
                Some(95),
                vec![
                    bar.clone(),
                    disc.clone(),
                    cmd(
                        MOVE_PICTURE,
                        &[2, 0, 160, 30, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0, 8, 0],
                        "",
                    ),
                    cmd(CONTROL_SWITCHES, &[0, 95, 95, 1], ""),
                ],
            ),
        );
        let entry = |c: &Command, image: u8, slot: u8| crate::registry::CommonPicture {
            key: picture_key(c).unwrap(),
            image,
            slot,
            set: 0,
        };
        let pictures = Pictures {
            big: vec![BigPicture {
                key: picture_key(&notebook).unwrap(),
                image: 0,
                center: (160, 120),
                texture: false,
                dims: false,
            }],
            common: vec![entry(&bar, 0x80, 15), entry(&disc, 0x81, 14)],
            ..Pictures::default()
        };
        let off = [OP_SWITCH, 95, 0, 0];
        let sets = BTreeMap::from([((false, 36), 0)]);
        let seen = shared_with_sets(&game, &pictures, &sets);
        assert_eq!(
            seen.bodies[0].1,
            [
                &[OP_PICTURE, 15, 0x80, 0, 160, 0, 241, 255, 100, 100, 100, 0][..],
                &[OP_PICTURE, 14, 0x81, 0, 160, 0, 30, 0, 100, 100, 100, 100],
                &[OP_PICTURE_MOVE, 14, 100, 100, 100, 0, 48, 0, 160, 0, 30, 0],
                &off,
                &[OP_RETURN],
            ]
            .concat()
        );
        // Without a set, as every body was until then: not shown.
        let blind = shared_with(&game, &pictures);
        assert!(!blind.bodies[0].1.contains(&OP_PICTURE));
    }

    /// The Longing Ribbon's common event 15, cut down: one of several
    /// paintings under number 10, one of them small enough for the sprites
    /// and the rest big, and a single `MovePicture` that fades in whichever
    /// is up. It moves both, and each opcode does nothing to the one that
    /// is not; the wait is asked for once.
    #[test]
    fn a_body_that_shows_a_number_small_and_big_moves_both() {
        let painting = |name: &str| {
            cmd(
                SHOW_PICTURE,
                &[
                    10, 0, 160, 120, 0, 100, 100, 0, 100, 100, 100, 100, 0, 0, 100, 0,
                ],
                name,
            )
        };
        let (big, small) = (painting("p001"), painting("p043"));
        let mut game = Game::default();
        game.common_events.insert(
            15,
            common(
                3,
                Some(95),
                vec![
                    big.clone(),
                    small.clone(),
                    cmd(
                        MOVE_PICTURE,
                        &[
                            10, 0, 160, 120, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0, 5, 1,
                        ],
                        "",
                    ),
                ],
            ),
        );
        let pictures = Pictures {
            big: vec![BigPicture {
                key: picture_key(&big).unwrap(),
                image: 0,
                center: (160, 120),
                texture: false,
                dims: false,
            }],
            common: vec![crate::registry::CommonPicture {
                key: picture_key(&small).unwrap(),
                image: 0x80,
                slot: 15,
                set: 0,
            }],
            ..Pictures::default()
        };
        let seen = shared_with_sets(&game, &pictures, &BTreeMap::from([((false, 15), 0)]));
        let body = &seen.bodies[0].1;
        let mut moves = vec![
            OP_BIG_MOVE,
            10,
            100,
            100,
            100,
            0,
            30,
            0,
            160,
            0,
            120,
            0,
            0,
            100,
        ];
        moves.extend([OP_PICTURE_MOVE, 15, 100, 100, 100, 0, 30, 0, 160, 0, 120, 0]);
        assert!(
            body.windows(moves.len()).any(|w| w == moves),
            "{body:?} does not move both"
        );
    }

    /// Zounds' notebook, cut down: 29, automatic on switch 78, calls 41,
    /// which shows the notes —number 31— and the selector —15—; 40,
    /// automatic on switch 101, calls 42, which shows the selector again
    /// where the cursor goes, and on B calls 39, which erases 15 and 31 and
    /// shows nothing. 29's and 40's bodies are two sets, and 39 is in none.
    /// Its erases take down the selector and the notes whichever set showed
    /// them, each only if that set's is the one up. Until 2026-12-15 they
    /// were compiled to nothing, and the selector stayed on the map after
    /// the notebook closed —taro's report,
    /// `zounds-the-notebook-window-flickers-clashes-with-messages-and-leaves-its-cursor`—.
    #[test]
    fn a_body_that_shows_nothing_erases_the_numbers_every_set_shows() {
        let picture = |n: i32, name: &str| {
            cmd(
                SHOW_PICTURE,
                &[n, 0, 160, 70, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0, 0, 0],
                name,
            )
        };
        let (notes, selector) = (
            picture(31, "Zounds_Notes_Rocas"),
            picture(15, "Zounds_Notes_Selector"),
        );
        let again = cmd(
            SHOW_PICTURE,
            &[15, 0, 160, 92, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0, 0, 0],
            "Zounds_Notes_Selector",
        );
        let mut game = Game::default();
        game.common_events
            .insert(29, common(3, Some(78), vec![call(41)]));
        game.common_events
            .insert(41, common(5, None, vec![notes.clone(), selector.clone()]));
        game.common_events
            .insert(40, common(3, Some(101), vec![call(42), call(39)]));
        game.common_events
            .insert(42, common(5, None, vec![again.clone()]));
        game.common_events.insert(
            39,
            common(
                5,
                None,
                vec![cmd(ERASE_PICTURE, &[15], ""), cmd(ERASE_PICTURE, &[31], "")],
            ),
        );
        let entry = |c: &Command, image: u8, slot: u8, set: usize| crate::registry::CommonPicture {
            key: picture_key(c).unwrap(),
            image,
            slot,
            set,
        };
        let pictures = Pictures {
            common: vec![
                entry(&notes, 0x80, 15, 0),
                entry(&selector, 0x81, 14, 0),
                entry(&again, 0x82, 15, 1),
            ],
            ..Pictures::default()
        };
        let sets = BTreeMap::from([
            ((false, 29), 0),
            ((false, 41), 0),
            ((false, 40), 1),
            ((false, 42), 1),
        ]);
        let s = shared_with_sets(&game, &pictures, &sets);
        let erases = &s.bodies.iter().find(|(n, _)| *n == 39).unwrap().1;
        assert_eq!(
            erases,
            &[
                &[OP_PICTURE_ERASE_SET, 14, 0, OP_PICTURE_ERASE_SET, 15, 1][..],
                &[OP_PICTURE_ERASE_SET, 15, 0],
                &[OP_RETURN],
            ]
            .concat()
        );
        // And 42, in a set, erases its own as before and the other set's
        // under the same number by its set.
        let mut own = game.clone();
        own.common_events
            .get_mut(&42)
            .unwrap()
            .commands
            .push(cmd(ERASE_PICTURE, &[15], ""));
        let s = shared_with_sets(&own, &pictures, &sets);
        let body = &s.bodies.iter().find(|(n, _)| *n == 42).unwrap().1;
        assert!(body.ends_with(&[OP_PICTURE_ERASE, 15, OP_PICTURE_ERASE_SET, 14, 0, OP_RETURN]));
    }

    #[test]
    fn a_common_event_a_custom_menu_replaces_opens_it_and_turns_off() {
        // 4, automatic on switch 30, is replaced by menu 1: its body is the
        // menu and its switch off, and 2, which it called, is not reached.
        // 6 runs before a page: its message goes, its variable stays, after
        // the other bodies.
        let mut game = Game::default();
        let on = |s: i32| cmd(CONTROL_SWITCHES, &[0, s, s, 0], "");
        game.common_events.insert(2, common(5, None, vec![on(11)]));
        game.common_events
            .insert(4, common(3, Some(30), vec![call(2)]));
        game.common_events.insert(
            6,
            common(5, None, vec![on(12), cmd(SHOW_MESSAGE, &[], "Counted.")]),
        );
        game.patches.menus.replaced.insert(4, 1);
        game.patches.menus.before.insert(6);
        let s = shared(&game);
        let numbers: Vec<i32> = s.bodies.iter().map(|(n, _)| *n).collect();
        assert_eq!(numbers, [4, 6]);
        assert_eq!(
            s.bodies[0].1,
            [OP_MENU_OPEN, 1, OP_SWITCH, 30, 0, 0, OP_RETURN]
        );
        assert_eq!(s.bodies[1].1, [OP_SWITCH, 12, 0, 1, OP_RETURN]);
        assert_eq!(s.menu_before, [(6, 1)]);
        assert_eq!(s.autostart, [(30, 0)]);
    }

    #[test]
    fn a_body_a_menu_runs_before_a_page_cannot_wait() {
        let mut game = Game::default();
        game.common_events
            .insert(6, common(5, None, vec![cmd(WAIT, &[10], "")]));
        game.patches.menus.before.insert(6);
        assert!(crate::commons::before_commands(&game, 6).is_err());
    }

    #[test]
    fn an_automatic_common_event_that_does_not_compile_has_no_body() {
        let mut game = Game::default();
        game.common_events.insert(2, common(5, None, vec![]));
        game.common_events
            .insert(4, common(3, Some(30), vec![call(2), cmd(LOOP, &[], "")]));
        let s = shared(&game);
        assert!(s.bodies.is_empty());
        assert!(s.autostart.is_empty());
    }

    #[test]
    fn escaping_a_battle_in_a_shared_body_ends_only_its_frame() {
        // `EndEventProcessing` ends the frame it runs in, not the caller's:
        // in a shared body the escape goes to an `OP_RETURN`.
        let mut game = Game::default();
        for name in BATTLE_AUDIO_SE {
            game.system_se
                .insert(name, ("(OFF)".to_string(), 100, 100, 50));
        }
        game.common_events.insert(
            4,
            common(
                3,
                Some(30),
                vec![cmd(ENEMY_ENCOUNTER, &[0, 7, 0, 1, 1, 0, 0], "")],
            ),
        );
        let s = shared(&game);
        let body = &s.bodies[0].1;
        assert_eq!(body[0], OP_BATTLE);
        assert_eq!(body[11], OP_RETURN);
        assert_eq!(*body.last().unwrap(), OP_RETURN);
    }

    /// A page of map 5 that calls common events 2 and 3, compiled the way
    /// the cartridge's are: it may call the shared bodies of `shared`.
    fn calling(game: &Game, sound: &SoundSettings, shared: &BTreeMap<i32, u8>) -> Vec<u8> {
        calling_with(game, sound, shared, None, &[call(2), call(3)])
    }

    /// [`calling`], with the map's pictures and the page `page`.
    fn calling_with(
        game: &Game,
        sound: &SoundSettings,
        shared: &BTreeMap<i32, u8>,
        pictures: Option<&mut Pictures>,
        page: &[Command],
    ) -> Vec<u8> {
        use crate::game::Map;
        use crate::messages::{Messages, Window};
        let indices = Indices {
            variables: BTreeMap::from([(40, 0)]),
            ..Default::default()
        };
        let mut songs = Songs {
            current: Some(Package::Map(0)),
            ..Default::default()
        };
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let mut ctx = Ctx {
            game,
            indices: &indices,
            sound,
            map_index: &|m| (m == 5).then_some(0),
            messages: Some(&mut messages),
            songs: Some(&mut songs),
            graphics: None,
            pictures,
            troops: None,
            commons: None,
            shared: Some(shared),
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let map = Map {
            id: 5,
            events: Vec::new(),
        };
        let me = MapEvents::new(&map, None);
        compile_page(&mut ctx, page, Some(me), 0, 0)
            .unwrap()
            .unwrap()
    }

    /// The map's picture `Rec`, big, and a page that calls common event 2,
    /// which calls 3 and 4: 3 shows it and 4 turns a switch on. 2 compiles
    /// the same with the map and without it, and is pasted all the same,
    /// with 3 in it; 4 stays a call. Until 2026-12-19 2 was a call, and the
    /// shared 3 showed nothing. A picture the map does not carry pastes
    /// nobody.
    #[test]
    fn a_body_that_calls_one_that_shows_a_picture_of_the_map_is_pasted() {
        let show = cmd(
            SHOW_PICTURE,
            &[1, 0, 160, 120, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0],
            "Rec",
        );
        let on = cmd(CONTROL_SWITCHES, &[0, 9, 9, 0], "");
        let mut game = Game::default();
        game.common_events
            .insert(2, common(5, None, vec![call(3), call(4)]));
        game.common_events
            .insert(3, common(5, None, vec![show.clone()]));
        game.common_events.insert(4, common(5, None, vec![on]));
        let shared = BTreeMap::from([(2, 0), (3, 1), (4, 2)]);
        let carried = Pictures {
            big: vec![BigPicture {
                key: picture_key(&show).unwrap(),
                image: 3,
                center: (160, 120),
                texture: false,
                dims: false,
            }],
            ..Pictures::default()
        };
        let compiled = |mut pictures: Pictures| {
            let sound = SoundSettings::default();
            calling_with(&game, &sound, &shared, Some(&mut pictures), &[call(2)])
        };
        let code = compiled(carried);
        assert_eq!(code[0], OP_BIG_SHOW);
        assert_eq!(code[code.len() - 3..], [OP_CALL, 2, OP_DONE]);
        assert_eq!(compiled(Pictures::default()), [OP_CALL, 0, OP_DONE]);
    }

    /// A map's small picture, `Rec`, number 1, and its big one, `Sunset`,
    /// number 2, shown at 30 and faded out, 2 after 1: the report says the
    /// small one's two commands. Number 1 is also a
    /// big picture's, `Night`, shown last: its fade compiles for `Rec` too,
    /// and is not listed. The bytecode is the same either way: the report
    /// only reads it.
    #[test]
    fn a_small_picture_s_transparencies_are_reported_and_a_big_one_s_are_not() {
        use crate::messages::{Messages, Window};
        use crate::transparencies::{FADE, ROUNDED};
        let show = |n: i32, name: &str| {
            let p = [n, 0, 160, 120, 0, 100, 30, 0, 100, 100, 100, 100, 0, 0];
            cmd(SHOW_PICTURE, &p, name)
        };
        let fade = |n: i32| {
            let p = [
                n, 0, 160, 120, 0, 100, 100, 0, 100, 100, 100, 100, 0, 0, 10, 1,
            ];
            cmd(MOVE_PICTURE, &p, "")
        };
        let big = |c: &Command, image| BigPicture {
            key: picture_key(c).unwrap(),
            image,
            center: (160, 120),
            texture: false,
            dims: false,
        };
        let (rec, sunset, night) = (show(1, "Rec"), show(2, "Sunset"), show(1, "Night"));
        let mut pictures = Pictures {
            table: vec![(picture_key(&rec).unwrap(), 0)],
            big: vec![big(&sunset, 0), big(&night, 1)],
            ..Pictures::default()
        };
        let (game, indices) = (Game::default(), Indices::default());
        let sound = SoundSettings::default();
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: Some(&mut messages),
            songs: None,
            graphics: None,
            pictures: Some(&mut pictures),
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        ctx.losses.enter(Origin::Common(1));
        let page = [rec, fade(1), sunset, fade(2), night, fade(1)];
        let code = compile_page(&mut ctx, &page, None, 0, 0).unwrap().unwrap();
        let moved = |op| instructions(&code).filter(|&at| code[at] == op).count();
        assert_eq!((moved(OP_PICTURE_MOVE), moved(OP_BIG_MOVE)), (2, 3));
        let found: Vec<_> = ctx
            .losses
            .found
            .iter()
            .map(|l| (l.path[0].1, l.kind, l.subject.as_deref()))
            .collect();
        assert_eq!(
            found,
            [
                (Some(0), ROUNDED, Some("Rec")),
                (Some(1), FADE, Some("Rec")),
            ]
        );
    }

    /// Two common events that call each other, and one shows a picture of
    /// the map: pasted `CALL_MAX` levels, and from there a call to the
    /// shared body, which goes on as deep as the console's stack. Until
    /// 2026-12-19 a call past `CALL_MAX` was skipped, shared body or not.
    #[test]
    fn calls_that_loop_and_show_a_picture_go_on_as_calls() {
        let show = cmd(
            SHOW_PICTURE,
            &[1, 0, 160, 120, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0],
            "Rec",
        );
        let mut game = Game::default();
        game.common_events.insert(2, common(5, None, vec![call(3)]));
        game.common_events
            .insert(3, common(5, None, vec![show.clone(), call(2)]));
        let shared = BTreeMap::from([(2, 0), (3, 1)]);
        let mut pictures = Pictures {
            big: vec![BigPicture {
                key: picture_key(&show).unwrap(),
                image: 3,
                center: (160, 120),
                texture: false,
                dims: false,
            }],
            ..Pictures::default()
        };
        let sound = SoundSettings::default();
        let code = calling_with(&game, &sound, &shared, Some(&mut pictures), &[call(2)]);
        let shown = code.iter().filter(|&&b| b == OP_BIG_SHOW).count();
        assert_eq!(shown, CALL_MAX / 2);
        assert_eq!(code[code.len() - 3..], [OP_CALL, 0, OP_DONE]);
    }

    #[test]
    fn a_page_calls_a_body_only_if_the_map_changes_nothing_in_it() {
        // 2 is the same with and without the map: it is called. 3 plays
        // an effect that on map 5 sounds with another sample, so compiled
        // with the map it is not the cartridge's body: it is pasted, with
        // the map's sample. A variable's refresh does not count: see `shares`.
        let mut game = Game::default();
        game.common_events.insert(
            2,
            common(
                5,
                None,
                vec![cmd(CONTROL_VARS, &[0, 40, 40, 0, 0, 1, 0], "")],
            ),
        );
        game.common_events.insert(
            3,
            common(5, None, vec![cmd(PLAY_SOUND, &[100, 100, 50], "Thunder")]),
        );
        let sound = SoundSettings {
            per_map: vec![("Thunder".into(), 5, "Thunder-5".into())],
            ..Default::default()
        };
        let shared = BTreeMap::from([(2, 0), (3, 1)]);
        let code = calling(&game, &sound, &shared);
        assert_eq!(&code[..2], [OP_CALL, 0]);
        assert_eq!(code[2], OP_SOUND);
        assert_eq!(*code.last().unwrap(), OP_DONE);
        // Without the per-map sample, 3 is the same everywhere too.
        let code = calling(&game, &SoundSettings::default(), &shared);
        assert_eq!(code, [OP_CALL, 0, OP_CALL, 1, OP_DONE]);
    }

    /// A page of a map's event, with `trigger`, for the maps below.
    fn page_with(trigger: i32, commands: Vec<Command>) -> crate::game::Page {
        crate::game::Page {
            trigger,
            layer: 1,
            move_type: 0,
            move_frequency: 3,
            move_speed: 3,
            animation_type: 0,
            character_name: String::new(),
            character_index: 0,
            character_pattern: 1,
            commands,
            route: Vec::new(),
            route_operands: Vec::new(),
            route_repeat: false,
            route_skippable: false,
            condition: crate::game::Condition::default(),
            id: 1,
            translucent: false,
            overlap_forbidden: false,
        }
    }

    /// A map whose events are `events`: each one's id and its pages.
    fn map_of(id: i32, events: Vec<(i32, Vec<crate::game::Page>)>) -> crate::game::Map {
        crate::game::Map {
            id,
            events: events
                .into_iter()
                .map(|(id, pages)| crate::game::Event {
                    id,
                    x: 0,
                    y: 0,
                    pages,
                    starting: None,
                })
                .collect(),
        }
    }

    /// `CallEvent` to page `page` of map event `event`.
    fn call_page(event: i32, page: i32) -> Command {
        cmd(CALL_EVENT, &[1, event, page], "")
    }

    #[test]
    fn a_call_to_a_map_event_s_page_is_a_call_by_its_index_in_the_table() {
        // Event 1 has two pages and event 2 one: the table's indices are 0,
        // 1 and 2. Called from a page that runs in the foreground, each is
        // `OP_CALL_PAGE` with its index; from a parallel page, which has no
        // stack, the callee is pasted; and after a jump to another map too,
        // since the table the console would index is the other map's.
        let map = map_of(
            5,
            vec![
                (
                    1,
                    vec![
                        page_with(0, vec![]),
                        page_with(0, vec![cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], "")]),
                    ],
                ),
                (
                    2,
                    vec![page_with(0, vec![cmd(CONTROL_SWITCHES, &[0, 9, 9, 0], "")])],
                ),
            ],
        );
        let game = Game::default();
        let indices = Indices::default();
        let me = MapEvents::new(&map, None).for_event(1);
        let compile = |me: MapEvents, commands: &[Command]| {
            use crate::messages::{Messages, Window};
            let (sound, mut songs) = (SoundSettings::default(), Songs::default());
            songs.current = Some(Package::Map(0));
            let mut messages = Messages::new(1, Window::columns(39, 4));
            let mut ctx = Ctx {
                game: &game,
                indices: &indices,
                sound: &sound,
                map_index: &|m| (m == 7).then_some(1),
                messages: Some(&mut messages),
                songs: Some(&mut songs),
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            compile_page(&mut ctx, commands, Some(me), 0, 0)
                .unwrap()
                .unwrap()
        };
        assert_eq!(
            compile(me.clone(), &[call_page(2, 1), call_page(1, 2)]),
            [OP_CALL_PAGE, 2, 0, OP_CALL_PAGE, 1, 0, OP_DONE]
        );
        let pasted = [OP_SWITCH, 9, 0, 1, OP_DONE];
        assert_eq!(compile(me.pasting(), &[call_page(2, 1)]), pasted);
        // After the jump the callee is the destination's event 2, which RM2k
        // looks up on the map it is on: map 7's, pasted.
        let there = map_of(
            7,
            vec![(
                2,
                vec![page_with(
                    0,
                    vec![cmd(CONTROL_SWITCHES, &[0, 11, 11, 0], "")],
                )],
            )],
        );
        let atlas = std::rc::Rc::new(crate::pages::Atlas::new([&map, &there]));
        let me = me.with_atlas(atlas);
        assert_eq!(
            compile(
                me.clone(),
                &[cmd(TELEPORT, &[7, 1, 2], ""), call_page(2, 1)]
            ),
            [
                OP_TELEPORT,
                1,
                0,
                1,
                0,
                2,
                0,
                5,
                OP_SWITCH,
                11,
                0,
                1,
                OP_DONE
            ]
        );
        // A page the map does not have, or an event left out of the table:
        // as before, nothing and pasted.
        assert_eq!(compile(me.clone(), &[call_page(2, 2)]), [OP_DONE]);
        let left_out = me.without(&map, &std::collections::HashSet::from([2]));
        assert_eq!(compile(left_out, &[call_page(2, 1)]), pasted);
        // The calls made are noted, for `map_pages` to say which were to a
        // page with no code: the two of the first compilation, and none of
        // the pasted ones.
        assert_eq!(me.page_calls.borrow().len(), 2);
    }

    #[test]
    fn an_event_named_after_a_jump_is_the_destination_s() {
        // RM2k looks an event up by id on the map it is on
        // —`Game_Interpreter::GetCharacter`—, so after the `Teleport` to map
        // 7 the route goes to map 7's event 9, its second: target 2. Map 5
        // has no event 9, and until 2026-12-15 the page did not compile; with
        // an event 9 of its own, first in its table, it moved that one. A
        // parallel page goes on on its own map until the load ends it, so
        // there event 9 is still map 5's. "This event" is nobody after the
        // jump, and a map the compiler does not know has nobody either.
        let here = map_of(5, vec![(9, vec![page_with(0, vec![])])]);
        let there = map_of(
            7,
            vec![
                (3, vec![page_with(0, vec![])]),
                (9, vec![page_with(0, vec![])]),
            ],
        );
        let game = Game::default();
        let indices = Indices::default();
        let atlas = std::rc::Rc::new(crate::pages::Atlas::new([&here, &there]));
        let me = MapEvents::new(&here, None).with_atlas(atlas).for_event(9);
        let compile = |me: MapEvents, commands: &[Command]| {
            use crate::messages::{Messages, Window};
            let (sound, mut songs) = (SoundSettings::default(), Songs::default());
            songs.current = Some(Package::Map(0));
            let mut messages = Messages::new(1, Window::columns(39, 4));
            let mut ctx = Ctx {
                game: &game,
                indices: &indices,
                sound: &sound,
                map_index: &|m| [5, 7, 8].contains(&m).then_some(1),
                messages: Some(&mut messages),
                songs: Some(&mut songs),
                graphics: None,
                pictures: None,
                troops: None,
                commons: None,
                shared: None,
                losses: Losses::default(),
                face: None,
                landings: None,
                jump: None,
                decision_key: DecisionKey::Unknown,
            };
            compile_page(&mut ctx, commands, Some(me), 0, 0).unwrap()
        };
        let targets = |code: Option<Vec<u8>>| -> Option<Vec<u8>> {
            let code = code?;
            Some(
                instructions(&code)
                    .filter(|&at| code[at] == OP_ROUTE)
                    .map(|at| code[at + 1])
                    .collect(),
            )
        };
        let route = |who: i32| cmd(MOVE_EVENT, &[who, 8, 0, 0, 2], "");
        let jump = |to: i32| cmd(TELEPORT, &[to, 1, 2], "");
        assert_eq!(targets(compile(me.clone(), &[route(9)])), Some(vec![1]));
        assert_eq!(
            targets(compile(me.clone(), &[jump(7), route(9)])),
            Some(vec![2])
        );
        assert_eq!(
            targets(compile(me.pasting(), &[jump(7), route(9)])),
            Some(vec![1]),
            "a parallel page's goes on here"
        );
        assert_eq!(
            targets(compile(me.clone(), &[jump(7), route(9), jump(5), route(9)])),
            Some(vec![2, 1]),
            "and back"
        );
        assert_eq!(
            targets(compile(
                me.clone(),
                &[jump(7), route(ROUTE_THIS_EVENT as i32)]
            )),
            Some(vec![]),
            "this event is nobody there, and its route is skipped"
        );
        assert_eq!(
            targets(compile(me.clone(), &[jump(8), route(9)])),
            Some(vec![]),
            "map 8 is not known"
        );
    }

    /// The pages of `map` as `map_pages` emits them, and what it noted lost.
    fn pages_and_losses(
        game: &Game,
        map: &crate::game::Map,
    ) -> (Vec<crate::answer::Page>, Vec<crate::losses::Loss>) {
        use crate::messages::{Messages, Window};
        let (indices, sound, mut songs) = (
            Indices::default(),
            SoundSettings::default(),
            Songs::default(),
        );
        songs.current = Some(Package::Map(0));
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let shared = BTreeMap::from([(2, 0)]);
        let mut ctx = Ctx {
            game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| Some(1),
            messages: Some(&mut messages),
            songs: Some(&mut songs),
            graphics: None,
            pictures: None,
            troops: None,
            commons: None,
            shared: Some(&shared),
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let me = MapEvents::new(map, None);
        let pages = crate::pages::map_pages(&mut ctx, map, &me).unwrap();
        (pages, ctx.losses.take())
    }

    #[test]
    fn a_call_to_a_page_with_no_code_is_noted_as_skipped_where_the_call_is() {
        // Event 2's page leaves a branch open and does not compile: the
        // console finds a zero pointer in the table and skips the call, and
        // the loss is on event 1's page, at the call.
        let map = map_of(
            5,
            vec![
                (
                    1,
                    vec![page_with(
                        0,
                        vec![cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], ""), call_page(2, 1)],
                    )],
                ),
                (
                    2,
                    vec![page_with(
                        0,
                        vec![cmd(COND_BRANCH, &[0, 1, 0, 0, 0, 0], "")],
                    )],
                ),
            ],
        );
        let (pages, losses) = pages_and_losses(&Game::default(), &map);
        assert_eq!(
            pages[0].code.as_ref().unwrap().0,
            [OP_SWITCH, 7, 0, 1, OP_CALL_PAGE, 1, 0, OP_DONE]
        );
        assert!(pages[1].code.is_none());
        let skipped: Vec<serde_json::Value> = losses
            .iter()
            .filter(|l| l.kind == "call-skipped")
            .map(|l| l.to_json())
            .collect();
        assert_eq!(skipped.len(), 1, "{losses:?}");
        assert_eq!(
            (&skipped[0]["event"], &skipped[0]["command"]),
            (&json!(1), &json!(1))
        );
        assert_eq!(
            skipped[0]["text"],
            "event 2's page 1 does not compile here, and the call is skipped"
        );
        assert!(skipped[0].get("via").is_none());
    }

    #[test]
    fn a_chain_of_calls_deeper_than_the_stack_is_a_degradation_of_its_first_page() {
        // Ten events each calling the common event in the plan and the next
        // one: from event 1 the chain pushes ten frames —the last page's
        // call to the common event is the tenth—, past `CALL_LEVELS`; from
        // event 3, eight, which fit. And a loop apart —11 calls 12, which
        // calls 11— has no depth at all, so both are noted. Every page
        // compiles: the console is the one that skips the calls past the
        // stack.
        let mut game = Game::default();
        game.common_events.insert(
            2,
            common(5, None, vec![cmd(CONTROL_SWITCHES, &[0, 7, 7, 0], "")]),
        );
        let mut events = Vec::new();
        for e in 1..=10 {
            let mut commands = vec![call(2)];
            if e < 10 {
                commands.push(call_page(e + 1, 1));
            }
            events.push((e, vec![page_with(0, commands)]));
        }
        events.push((11, vec![page_with(0, vec![call_page(12, 1)])]));
        events.push((12, vec![page_with(0, vec![call_page(11, 1)])]));
        let map = map_of(5, events);
        let (pages, losses) = pages_and_losses(&game, &map);
        assert!(pages.iter().all(|p| p.code.is_some()));
        let deep: Vec<(i64, String)> = losses
            .iter()
            .filter(|l| l.kind == "call-stack-exceeded")
            .map(|l| (l.to_json()["event"].as_i64().unwrap(), l.text.clone()))
            .collect();
        assert_eq!(deep.len(), 4, "{deep:?}");
        assert_eq!(deep[0].0, 1);
        assert_eq!(
            deep[0].1,
            format!("a chain of 10 calls starts here, and the console's stack holds {CALL_LEVELS}: the ones past it are skipped")
        );
        assert_eq!(deep[1].0, 2);
        assert!(deep[1].1.starts_with("a chain of 9 calls"));
        assert_eq!(deep[2].0, 11);
        assert!(deep[2].1.starts_with("the calls from here loop"));
        assert_eq!(deep[3].0, 12);
    }

    #[test]
    fn calls_that_loop_have_no_depth() {
        let mut game = Game::default();
        game.common_events.insert(2, common(5, None, vec![call(4)]));
        game.common_events
            .insert(4, common(3, Some(30), vec![call(2)]));
        let s = shared(&game);
        assert_eq!(s.bodies.len(), 2);
        assert_eq!(s.depth, None);
    }

    /// A game whose common event 1 shows window 7 standing in for
    /// picture 7, and window 3 alone.
    fn with_windows() -> (Game, Vec<Command>) {
        let page = vec![
            cmd(COMMENT, &[], "@window 7 8 8 72 48"),
            cmd(COMMENT_2, &[], "\\c[1]Keys"),
            cmd(COMMENT_2, &[], "Maps"),
            cmd(
                SHOW_PICTURE,
                &[7, 0, 160, 120, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0],
                "Optionen2",
            ),
            cmd(COMMENT, &[], "@window 3 0 0 64 32 plain"),
            cmd(COMMENT_2, &[], "abc"),
            cmd(COMMENT, &[], "@window_erase 3"),
            cmd(ERASE_PICTURE, &[7], ""),
        ];
        let mut game = Game::default();
        game.common_events.insert(
            1,
            CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1,
                commands: page.clone(),
            },
        );
        (game, page)
    }

    #[test]
    fn a_window_stands_in_for_the_picture_after_it() {
        let (game, page) = with_windows();
        let (code, losses) = losses_on_a_map(&game, &page);
        let code = code.unwrap();
        // Window 3 is slot 0 —its "abc" is 18 pixels and two, three cells,
        // tiles 0 to 5— and 7 is slot 1, from tile 6: "Keys" and "Maps"
        // four cells each. Each line is a box of its own, in a block that
        // counts by one byte: the header, the length and the letters, with
        // the colour's two bytes in the first. Neither is a list: no
        // cursor's variable, $FFFF.
        assert_eq!(
            code,
            [
                OP_WINDOW,
                1,
                1,
                1,
                9,
                6,
                0,
                0xFF,
                0xFF,
                6,
                2,
                0,
                0,
                4,
                8,
                0,
                4,
                OP_WINDOW,
                0,
                0,
                0,
                8,
                4,
                1,
                0xFF,
                0xFF,
                0,
                1,
                14,
                0,
                3,
                OP_WINDOW_ERASE,
                0,
                OP_WINDOW_ERASE,
                1,
                OP_DONE
            ]
        );
        // The picture is not shown, and nothing says it is lost: the
        // window is it.
        assert!(
            losses.iter().all(|l| l.kind != "picture-not-shown"),
            "{losses:?}"
        );
    }

    #[test]
    fn a_big_picture_covers_the_windows_under_its_number() {
        // Desert Nightmare's notes: picture 17, big, over the menu's
        // windows; here windows 3 and 7, and a big picture under them, 5.
        use crate::messages::{Messages, Window};
        let (game, _) = with_windows();
        let show = |n: i32, name: &str| {
            cmd(
                SHOW_PICTURE,
                &[n, 0, 160, 120, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0],
                name,
            )
        };
        let note = show(17, "Notiz_Bild1");
        let face = show(5, "Introauswahl");
        let big = |c: &Command, image| BigPicture {
            key: picture_key(c).unwrap(),
            image,
            center: (160, 120),
            texture: false,
            dims: false,
        };
        let mut pictures = Pictures {
            table: Vec::new(),
            big: vec![big(&note, 0), big(&face, 1)],
            gathering: false,
            zooms: Vec::new(),
            slides: Vec::new(),
            rises: Vec::new(),
            tinted: Vec::new(),
            translucent: Vec::new(),
            common: Vec::new(),
            in_bodies: BTreeSet::new(),
            other_sets: Vec::new(),
            own_big: BTreeSet::new(),
            with_map: Vec::new(),
            screen_on_map: Vec::new(),
            bands: Vec::new(),
            in_the_map: BTreeSet::new(),
            veil: None,
            pieces: Vec::new(),
            own_pieces: None,
            ..Pictures::default()
        };
        let (indices, sound) = (Indices::default(), SoundSettings::default());
        let mut messages = Messages::new(1, Window::columns(39, 4));
        let mut other_messages = Messages::new(1, Window::columns(39, 4));
        let bare = Game::default();
        let mut ctx = Ctx {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            messages: Some(&mut messages),
            songs: None,
            graphics: None,
            pictures: Some(&mut pictures),
            troops: None,
            commons: None,
            shared: None,
            losses: Losses::default(),
            face: None,
            landings: None,
            jump: None,
            decision_key: DecisionKey::Unknown,
        };
        let page = [note, cmd(ERASE_PICTURE, &[17], ""), face];
        let code = compile_page(&mut ctx, &page, None, 0, 0).unwrap().unwrap();
        assert_eq!(
            code,
            [
                OP_BIG_SHOW,
                17,
                0,
                0,
                100,
                100,
                100,
                0,
                100,
                0,
                160,
                0,
                OP_WINDOW_COVER,
                2,
                OP_PICTURE_ERASE,
                PICTURE_BIG | 17,
                OP_WINDOW_COVER,
                0,
                OP_BIG_SHOW,
                5,
                1,
                0,
                100,
                100,
                100,
                0,
                100,
                0,
                160,
                0,
                OP_WINDOW_COVER,
                1,
                OP_DONE
            ]
        );
        // Faded to nothing and taken down —see `big_fade_outs`—, it
        // uncovers them as its `ErasePicture` would.
        let fade = cmd(
            MOVE_PICTURE,
            &[
                17, 0, 160, 120, 0, 100, 100, 0, 100, 100, 100, 100, 0, 0, 30, 1,
            ],
            "",
        );
        let code = compile_page(&mut ctx, &[page[0].clone(), fade], None, 0, 0)
            .unwrap()
            .unwrap();
        assert_eq!(
            &code[code.len() - 5..],
            [
                OP_PICTURE_ERASE,
                PICTURE_BIG | 17,
                OP_WINDOW_COVER,
                0,
                OP_DONE
            ]
        );
        // A game without windows gets none: in its ROM the opcode ends the
        // page.
        ctx.game = &bare;
        ctx.messages = Some(&mut other_messages);
        let code = compile_page(&mut ctx, &page[..1], None, 0, 0)
            .unwrap()
            .unwrap();
        assert!(!code.contains(&OP_WINDOW_COVER), "{code:?}");
    }

    #[test]
    fn an_erase_of_a_picture_no_window_stands_in_for_is_only_the_pictures() {
        let (game, _) = with_windows();
        let (code, _) = losses_on_a_map(&game, &[cmd(ERASE_PICTURE, &[8], "")]);
        assert!(!code.unwrap().contains(&OP_WINDOW_ERASE));
    }
}
