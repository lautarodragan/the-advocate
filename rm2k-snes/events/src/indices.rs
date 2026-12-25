//! The indices of the whole game, built before compiling anything: which
//! slot each variable gets, which bit each (actor, skill) pair gets, which
//! graphics an actor can be given, and which common events are the
//! equipment ones.
//!
//! The slots come from sweeping **every map of the game**, its troops' pages
//! and its common events, whether they compile or not: a cheap superset, and a page that starts compiling later shifts
//! nobody's slot, so a game saved with one cartridge loads in another.

use crate::codes::*;
use crate::compile::{
    sixteen_bits_hold, Indices, COND_ACTOR, COND_ACTOR_SKILL, COND_SWITCH, COND_VARIABLE,
    SWITCH_TABLE_MAX, VAR_CONSTANT, VAR_SET, VAR_SLOT_MAX, VAR_VARIABLE,
};
use crate::fail::{Bad, Result};
use crate::game::{Command, CommonEvent, Game, Map};
use std::collections::{BTreeMap, BTreeSet};

/// The bits live in `FAR_SKILL`, which has 256 bytes in the far RAM map.
/// Today the game uses far fewer; if some day they are not enough, the
/// converter stops instead of overwriting the neighbor.
const SKILL_SLOTS_MAX: usize = 256 * 8;

/// The battle's branch commands, as the map's: the two kinds the game uses
/// have their operands in the same place.
///
/// Of the six questions of `CommandConditionalBranchBattle` the game uses
/// **only two** —the switch and the variable, in 1108 branches of 295
/// distinct bodies, measured on 2026-09-21— and those have the operands in
/// the same place as the map's: `[kind, number, polarity or value kind,
/// value, comparison, else]`. So they are translated to the map's code and
/// compile to OP_IF and OP_IF_VAR without a new opcode. Since 2026-12-15
/// so do RPG Maker 2003's two about the action being done —whom it targets
/// alone and which command the actor chose—, with kinds of their own: see
/// `as_map_command` in [`crate::troops`]. Whether an actor or an enemy can
/// act does not compile.
pub fn battle_branch(code: i32) -> i32 {
    match code {
        BATTLE_COND_BRANCH => COND_BRANCH,
        BATTLE_COND_ELSE => COND_ELSE,
        BATTLE_COND_END => COND_END,
        c => c,
    }
}

/// The variables these commands name: the `variables` sweep, which is also
/// that of the test pages.
///
/// `ChangeEventLocation` with the cell in two variables came in on
/// 2026-09-18, when the test page started using it. In the game they are
/// 129 and add none: measured, all their variables are already named by
/// another command.
pub fn command_variables(commands: &[Command]) -> BTreeSet<i32> {
    let mut ids = BTreeSet::new();
    // Whether the comment lines that follow are a `@window`'s text.
    let mut window_text = false;
    for cmd in commands {
        let p = &cmd.parameters;
        let code = cmd.code;
        if code == COMMENT {
            // A `ShowWindow`'s list variable and its text's `\V[n]`, since
            // 2026-12-14: until then a variable only a window named had no
            // slot, and its window did not compile.
            window_text = false;
            if let Ok(Some(crate::windows::Directive::Show(w))) =
                crate::windows::directive(&cmd.string, &[])
            {
                window_text = true;
                ids.extend(w.cursor.and_then(|v| i32::try_from(v).ok()));
            }
            continue;
        }
        if code == COMMENT_2 {
            if window_text {
                ids.extend(text_variables(&cmd.string));
            }
            continue;
        }
        window_text = false;
        if code == CONTROL_VARS && p.len() >= 6 {
            // One, or the one that holds the number of `V[V[n]]`.
            if p[0] == 0 || p[0] == 2 {
                ids.insert(p[1]);
            } else if p[0] == 1 {
                ids.extend(p[1]..=p[2]);
            }
            // `V[a]` and the `a` of `V[V[a]]`.
            if p[4] as i64 == VAR_VARIABLE || p[4] == 2 {
                ids.insert(p[5]);
            }
        } else if code == COND_BRANCH && p.len() >= 5 && p[0] as i64 == COND_VARIABLE {
            ids.insert(p[1]);
            if p[2] == 1 {
                ids.insert(p[3]);
            }
        } else if code == KEY_INPUT_PROC && !p.is_empty() {
            ids.insert(p[0]);
        } else if code == INPUT_NUMBER && p.len() >= 2 {
            ids.insert(p[1]);
        } else if code == TIMER_OPERATION && p.len() >= 3 && p[0] == 0 && p[1] != 0 {
            ids.insert(p[2]);
        } else if code == CHANGE_EVENT_LOCATION && p.len() >= 4 && p[1] == 1 {
            ids.extend([p[2], p[3]]);
        } else if matches!(code, STORE_TERRAIN_ID | STORE_EVENT_ID) && p.len() >= 4 {
            if p[0] == 1 {
                ids.extend([p[1], p[2]]);
            }
            ids.insert(p[3]);
        } else if code == CALL_EVENT && p.len() >= 3 && p[0] == 2 {
            // The event and the page by variable, as OP_CALL_BY reads them.
            ids.extend([p[1], p[2]]);
        } else if matches!(code, MEMORIZE_LOCATION | RECALL_TO_LOCATION) && p.len() >= 3 {
            ids.extend(&p[..3]);
        } else if matches!(code, CHANGE_HP | CHANGE_SP) && p.len() >= 5 && p[3] == 1 {
            ids.insert(p[4]);
        } else if matches!(code, CHANGE_EXP | CHANGE_LEVEL) && p.len() >= 5 && p[3] != 0 {
            // The amount by a variable, since 2026-11-22, as OP_EXP reads it
            // with `EXP_BY_VARIABLE`.
            ids.insert(p[4]);
        } else if code == CHANGE_PARAMETERS && p.len() >= 6 && p[4] != 0 {
            // The amount by a variable, since 2026-12-07, as OP_PARAMETERS
            // reads it with `PARAM_VARIABLE`.
            ids.insert(p[5]);
        } else if code == CHANGE_ITEMS && p.len() >= 5 {
            // The item and the amount by a variable, since 2026-10-14: The
            // Book of Three's essences and Vampires Dawn's.
            if p[1] != 0 {
                ids.insert(p[2]);
            }
            if p[3] != 0 {
                ids.insert(p[4]);
            }
        } else if code == CHANGE_GOLD && p.len() >= 3 && p[1] == 1 {
            // The amount by a variable, since 2026-11-22: OP_GOLD compiles
            // it with `GOLD_BY_VARIABLE`, and until then a variable only
            // this command named had no slot and its page was skipped.
            ids.insert(p[2]);
        } else if matches!(code, CHANGE_MONSTER_HP | CHANGE_MONSTER_MP) && p.len() >= 4 && p[2] == 1
        {
            ids.insert(p[3]);
        } else if matches!(code, SHOW_PICTURE | MOVE_PICTURE) && p.len() >= 4 && p[1] == 1 {
            // A picture placed by two variables, since 2026-10-01. In the
            // game they are the smoke's and the aura numbers', and they add
            // none: a `ControlVars` names all four. `MovePicture`, with the
            // same layout, since 2026-11-22: without the slots its move was
            // accepted and not done.
            ids.extend([p[2], p[3]]);
        } else if matches!(code, SHOW_MESSAGE | SHOW_MESSAGE_2 | SHOW_CHOICE_OPTION) {
            // A variable's value in the text, `\V[n]`, since 2026-10-02. In
            // the game they are three of the portable console and add none:
            // its `ControlVars` and the troops' name them. A choice's
            // options since 2026-11-22: `choice_boxes` writes them the same.
            ids.extend(text_variables(&cmd.string));
        }
    }
    ids
}

/// The variables a text names with `\V[n]`, in its plain form: see
/// `with_variables` in [`crate::compile`].
fn text_variables(text: &str) -> Vec<i32> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['\\']) {
        rest = &rest[at + 1..];
        let Some(tail) = rest
            .strip_prefix(['V', 'v'])
            .and_then(|r| r.strip_prefix('['))
        else {
            continue;
        };
        let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() && tail[digits.len()..].starts_with(']') {
            if let Ok(n) = digits.parse() {
                out.push(n);
            }
        }
    }
    out
}

/// The (actor, skill) pairs these commands name, in the forms that
/// compile: fixed actor and constant skill. A pair that comes in a variable
/// cannot be indexed, and those commands do not compile. None in the game
/// does it.
pub fn command_skill_pairs(commands: &[Command]) -> BTreeSet<(i32, i32)> {
    let mut pairs = BTreeSet::new();
    for cmd in commands {
        let p = &cmd.parameters;
        if cmd.code == CHANGE_SKILLS && p.len() >= 5 && p[0] == 1 && p[3] == 0 {
            pairs.insert((p[1], p[4]));
        } else if cmd.code == COND_BRANCH
            && p.len() >= 4
            && p[0] as i64 == COND_ACTOR
            && p[2] as i64 == COND_ACTOR_SKILL
        {
            pairs.insert((p[1], p[3]));
        }
    }
    pairs
}

/// Every map of the game, read once.
pub fn every_map(game: &Game) -> Result<Vec<Map>> {
    game.map_ids.iter().map(|&m| game.map(m)).collect()
}

/// The troop pages' commands, with the battle's branches as the map's, for
/// the sweeps that look for variables and skill pairs. **It does not
/// filter**: the sweep is a superset, like the maps', whether the page
/// compiles or not.
fn troop_page_commands(game: &Game) -> Vec<Vec<Command>> {
    game.troops
        .values()
        .flat_map(|pages| pages.iter())
        .map(|page| {
            page.commands
                .iter()
                .map(crate::troops::as_map_command)
                .collect()
        })
        .collect()
}

/// Each variable some page of the game names —its maps', its troops' and
/// its common events'—, plus `extra`, with its slot.
///
/// The game declares five thousand and uses **81**, the highest being 201.
/// The ROM does not carry the five thousand: this looks at which variables
/// the pages **of every map in the game** name and gives each one a
/// **slot**, from zero up, and the bytecode talks in slots. That way the RAM
/// it costs is 162 bytes, they live in bank 1's RAM (`FAR_VARIABLES`) and
/// travel in the saved game. Until the night of 2026-09-10 the index was of
/// each ROM's maps —six variables on maps 1 to 10— and with that a game
/// saved with one ROM was not valid for another with more maps: the slots
/// shifted. With the whole game's index a variable's slot is the same in any
/// ROM, and the save went from 256 to 512 bytes of SRAM.
///
/// All the commands and conditions of all the pages are looked at, whether
/// they compile or not: it is a cheap superset —two bytes per variable— and
/// that way a page that compiles later does not change the others' slots.
/// `extra` are those of the test pages, which do not come from any map.
///
/// **`KeyInputProc` also names a variable, and until 2026-09-13 it was not
/// in this list.** It is the only command in the game that writes to a
/// variable without being a `ControlVars`, so a variable only it touched
/// was left without a slot and the page did not compile for a reason that
/// had nothing to do with the command. **Two** get through: 5, from the
/// stones minigame engine on map 11, and 151, from two other pages; all
/// three are written by this command and read by nobody else. It was not
/// circular —it did not depend on the page compiling—: this sweep looks at
/// all the commands whether they compile or not, and it did not look at
/// this one.
pub fn variables(game: &Game, maps: &[Map], extra: &BTreeSet<i32>) -> BTreeMap<i32, usize> {
    let mut ids = extra.clone();
    for map in maps {
        for event in &map.events {
            for page in &event.pages {
                if let Some((v, _, _)) = page.condition.variable {
                    ids.insert(v);
                }
                ids.extend(command_variables(&page.commands));
            }
        }
    }
    // And those of the troops' pages, which belong to the whole game and not
    // to a map. They add up to **forty**, measured on 2026-09-21: the
    // characters' systems each carry their counters —Talan's 81 and 106
    // count how many times he absorbed each technique—, and no map names
    // them.
    for pages in game.troops.values() {
        for page in pages {
            if page.condition.flags.variable {
                ids.insert(page.condition.variable_id);
            }
        }
    }
    for commands in troop_page_commands(game) {
        ids.extend(command_variables(&commands));
    }
    // And the common events', which a `CallEvent` compiles in place: a
    // variable only a common event names —the fifty-three of common 35,
    // `ResetAfterBattles`, which count each summon's uses and put back
    // Talan's HP— had no slot until 2026-09-30, and the whole common event
    // was skipped for it. Adding them shifted the other slots, so a game
    // saved with an older cartridge does not load in a newer one: that was
    // a deliberate choice, not an oversight.
    for c in game.common_events.values() {
        ids.extend(command_variables(&c.commands));
    }
    ids.into_iter()
        .enumerate()
        .map(|(slot, v)| (v, slot))
        .collect()
}

/// The variables that have to hold more than sixteen bits, each with a
/// second slot for its high word: `OP_NUMBER` writes the number whole into
/// the two, and `OP_IF_WIDE` compares them as one signed 32-bit number.
///
/// RPG_RT's variables go to 9,999,999 and the ROM's are sixteen bits, which
/// is enough for every game but in a few places: Desert Nightmare's safes
/// ask for 71456 and 136264 after an `InputNumber` (maps 28 and 156). Making
/// every variable 32 bits would double their RAM and the save and touch
/// every opcode that reads or writes one, for two of them; so a variable is
/// wide only when
///
/// * a `ConditionalBranch` compares it with a constant sixteen bits do not
///   hold —see [`sixteen_bits_hold`]—, and
/// * nothing in the game does anything with it but `InputNumber`,
///   `ConditionalBranch`es against a constant and `ControlVars` that set it
///   to a constant the word holds, alone or in a range —the compiler sets
///   the high word with it, see `wide_sets`—: no other `ControlVars`, no
///   text, no page condition, no troop page, nothing `extra` names.
///
/// One that fails the second stays sixteen bits, and its branch past them
/// does not compile, as before: the other opcodes would read only its low
/// word. A Blurred Line's common 45 sets six variables to 999999 and
/// compares them with others, and they stay so.
///
/// The high words' slots go **after every other slot**, so a variable's
/// slot is the same as without them.
pub fn wide(
    game: &Game,
    maps: &[Map],
    test_commands: &[Command],
    extra: &BTreeSet<i32>,
    slots: &BTreeMap<i32, usize>,
) -> BTreeMap<i32, usize> {
    let mut wanted = BTreeSet::new();
    let mut other: BTreeSet<i32> = extra.clone();
    let mut look = |commands: &[Command]| {
        for cmd in commands {
            let p = &cmd.parameters;
            let against_constant = cmd.code == COND_BRANCH
                && p.len() >= 5
                && p[0] as i64 == COND_VARIABLE
                && p[2] == 0;
            if against_constant && !sixteen_bits_hold(p[4] as i64, p[3] as i64) {
                wanted.insert(p[1]);
            }
            if against_constant || (cmd.code == INPUT_NUMBER && p.len() >= 2) {
                continue;
            }
            // A set to a constant the word holds, one variable or a range:
            // the compiler writes the high word too —`wide_sets`—.
            let small_set = cmd.code == CONTROL_VARS
                && p.len() >= 7
                && matches!(p[0], 0 | 1)
                && p[3] as i64 == VAR_SET
                && p[4] as i64 == VAR_CONSTANT
                && (-0x8000..=0x7FFF).contains(&p[5]);
            if small_set {
                continue;
            }
            other.extend(command_variables(std::slice::from_ref(cmd)));
        }
    };
    for map in maps {
        for event in &map.events {
            for page in &event.pages {
                look(&page.commands);
            }
        }
    }
    for c in game.common_events.values() {
        look(&c.commands);
    }
    look(test_commands);
    for map in maps {
        for event in &map.events {
            for page in &event.pages {
                if let Some((v, _, _)) = page.condition.variable {
                    other.insert(v);
                }
            }
        }
    }
    // The battle does not know `OP_IF_WIDE`: a variable a troop page names
    // stays narrow.
    for pages in game.troops.values() {
        for page in pages {
            if page.condition.flags.variable {
                other.insert(page.condition.variable_id);
            }
        }
    }
    for commands in troop_page_commands(game) {
        other.extend(command_variables(&commands));
    }
    let mut next = slots.values().map(|s| s + 1).max().unwrap_or(0);
    let mut out = BTreeMap::new();
    for v in wanted {
        if other.contains(&v) || !slots.contains_key(&v) || next > VAR_SLOT_MAX {
            continue;
        }
        out.insert(v, next);
        next += 1;
    }
    out
}

/// Each (actor, skill) pair the game can look at, with its bit: the ones
/// the actors learn by level, the ones some `ChangeSkills` or some "knows
/// the skill" branch names —in the maps, the common events and the
/// troops—, and `extra`. A pair naming an actor or a skill the database
/// does not have is left out: RM2k ignores them with a warning, and here
/// they do not compile.
///
/// `ChangeSkills` teaches an actor skills and makes it forget them, and that
/// is world state: it travels in the save, like the equipment. What the ROM
/// stores is **one bit per (actor, skill) pair**, and not a list per actor,
/// because the game teaches many at a time —actor 14 gets seventy set and
/// removed in the common events— and a variable-length list in far RAM
/// would require searching, sorted insertion and capping.
///
/// The pairs are the ones the whole game may end up looking at, and no more:
/// those of the LDB's learning table **at every level** —the day there is
/// leveling up, `LearnLevelSkills` turns on the ones that apply—, the ones
/// some `ChangeSkills` names and the ones some "knows the skill" branch
/// asks about. A pair nobody names can neither change nor be asked about,
/// so its bit is not needed. All of the game's maps and all common events
/// are swept, whether they compile or not, for the same reason as the
/// variables: that way a page that compiles later does not shift anyone
/// else's slot, and a game saved with one ROM works with another.
///
/// The order is by actor and then by skill, and it is not cosmetic: it
/// leaves each actor's pairs together and sorted by number, which is the
/// order `LearnSkill` leaves them in and the one the battle menu shows them
/// in. That way the ROM builds the list by walking a stretch, without
/// sorting anything.
pub fn skills(
    game: &Game,
    maps: &[Map],
    extra: &BTreeSet<(i32, i32)>,
) -> Result<BTreeMap<(i32, i32), usize>> {
    let mut pairs = extra.clone();
    for (&number, learning) in &game.actors {
        pairs.extend(
            learning
                .iter()
                .filter(|(_, s)| *s != 0)
                .map(|&(_, s)| (number, s)),
        );
    }
    for map in maps {
        for event in &map.events {
            for page in &event.pages {
                pairs.extend(command_skill_pairs(&page.commands));
            }
        }
    }
    for c in game.common_events.values() {
        pairs.extend(command_skill_pairs(&c.commands));
    }
    // And the troops' pages, which since 2026-09-21 run in the battle. Today
    // they add no pair —the ones the systems teach are already named by some
    // map—, but without this the first one that is not would not compile.
    for commands in troop_page_commands(game) {
        pairs.extend(command_skill_pairs(&commands));
    }
    let slots: BTreeMap<(i32, i32), usize> = pairs
        .into_iter()
        .filter(|(a, s)| game.actors.contains_key(a) && game.skills.contains(s))
        .enumerate()
        .map(|(slot, pair)| (pair, slot))
        .collect();
    if slots.len() > SKILL_SLOTS_MAX {
        return Err(Bad::new(format!(
            "there are {} skill pairs and `FAR_SKILL` holds {SKILL_SLOTS_MAX}",
            slots.len()
        )));
    }
    Ok(slots)
}

/// The (CharSet, index) pairs some `ChangeSpriteAssociation` of these maps
/// —or of `extra`— names, in the order they appear: each one gets the same
/// slot in every map's graphics table, because the graphic an actor is
/// given crosses the teleport. All the pages are looked at, whether they
/// compile or not, so the list does not depend on what compiles.
///
/// It is `Graphics`' prior pass: it reserves for each one the same slot in
/// the graphics table of every ROM map, because the graphic the command
/// gives an actor **crosses the teleport** and its index has to mean the
/// same on both sides of the jump.
///
/// **All** the pages are looked at and not only the ones that compile, on
/// purpose: if it depended on what compiles, the list would depend on
/// whether the ROM carries a message window —same as `possible_leaders`—
/// and the converter's two passes would number differently. Reserving one
/// slot too many costs the twelve poses of a CharSet in the sprite bank and
/// nothing else.
///
/// In the game they are two pairs —`Future3:0` and `BLVehicles:2`— and only
/// if the ROM carries any of maps 49, 50, 52 or 54, which are the car chase.
///
/// The common events' bodies go after the maps', every one of them,
/// whether it runs in this cartridge or not, for the same reason: a body
/// is compiled once, without a map, and runs on whatever map is on, so
/// the graphic it gives can only be one every map's table has at the same
/// index. In Vampires Dawn they are the wolf and the bat, the parallel
/// common events 10, 11 and 18, which give `rs3monst` 3 and `F04` 1 —no
/// page names the first— and give the hero back `modified8` 1 and
/// `modified2` 2; until 2026-12-07 they were not gathered, the bodies did
/// not compile, and a wolf had no way back.
///
/// `extra` are the commands of the test pages, which go after.
pub fn associations(
    maps: &[Map],
    commons: &BTreeMap<i32, CommonEvent>,
    extra: &[Command],
) -> Vec<(String, i32)> {
    let mut pairs: Vec<(String, i32)> = Vec::new();
    let commands = maps
        .iter()
        .flat_map(|m| m.events.iter())
        .flat_map(|e| e.pages.iter())
        .flat_map(|p| p.commands.iter())
        .chain(commons.values().flat_map(|c| c.commands.iter()))
        .chain(extra.iter());
    for cmd in commands {
        if cmd.code != CHANGE_SPRITE_ASSOCIATION {
            continue;
        }
        let p = &cmd.parameters;
        if p.len() != 3 || p[2] != 0 {
            // The ones `compile_command` is going to reject.
            continue;
        }
        let pair = (cmd.string.clone(), p[1]);
        if !pairs.contains(&pair) {
            pairs.push(pair);
        }
    }
    pairs
}

/// The name each actor keeps for the whole game, for `\N[n]` to be baked
/// into the text: the ones in the database whose name **no**
/// `ChangeHeroName` nor `EnterHeroName` in any page of the game changes. A
/// renamed actor is not here —[`add_names`] takes it out—, and neither is
/// `\N[0]`, the leader, whose name depends on who is in the party: the ROM
/// writes those when the box opens —see [`crate::messages::NAME`]—.
fn hero_names(game: &Game) -> BTreeMap<i32, String> {
    game.actor_names
        .iter()
        .map(|(&id, name)| (id, name.clone()))
        .collect()
}

/// Every command of the game: the maps' pages, the troops' and the common
/// events', in the order they are found.
pub fn every_command(game: &Game, maps: &[Map]) -> Vec<Command> {
    let pages = maps.iter().flat_map(|m| &m.events).flat_map(|e| &e.pages);
    let troops = troop_page_commands(game);
    pages
        .map(|p| &p.commands)
        .chain(&troops)
        .chain(game.common_events.values().map(|c| &c.commands))
        .flatten()
        .cloned()
        .collect()
}

/// The actors an `EnterHeroName` among these commands lets the player name,
/// each once, in the order they are first found. Only the ones the database
/// has: easyrpg's `CommandEnterHeroName` does nothing for another.
pub fn command_typed(game: &Game, commands: &[Command]) -> Vec<i32> {
    let mut out = Vec::new();
    for c in commands.iter().filter(|c| c.code == ENTER_HERO_NAME) {
        if let Some(&actor) = c.parameters.first() {
            if game.actor_names.contains_key(&actor) && !out.contains(&actor) {
                out.push(actor);
            }
        }
    }
    out
}

/// The movies of `available` —names in lowercase— a `PlayMovie` among these
/// commands plays, in `available`'s order: a movie's name is its file's,
/// whatever its case, as RPG_RT finds it.
pub fn command_movies(commands: &[Command], available: &[String]) -> Vec<String> {
    let named: BTreeSet<String> = commands
        .iter()
        .filter(|c| c.code == PLAY_MOVIE)
        .map(|c| c.string.to_lowercase())
        .collect();
    available
        .iter()
        .filter(|m| named.contains(*m))
        .cloned()
        .collect()
}

/// The (actor, name) of each `ConditionalBranch` on an actor's name among
/// these commands, in their order.
pub fn command_asked_names(commands: &[Command]) -> Vec<(i32, String)> {
    commands
        .iter()
        .filter(|c| c.code == COND_BRANCH)
        .filter_map(|c| match c.parameters[..] {
            [kind, actor, question, ..]
                if i64::from(kind) == crate::compile::COND_ACTOR
                    && i64::from(question) == crate::compile::COND_ACTOR_NAME =>
            {
                Some((actor, c.string.clone()))
            }
            _ => None,
        })
        .collect()
}

/// What `commands` add to the names an actor can have that the cartridge
/// numbers: the ones their `ChangeHeroName`s give; and, for an actor the
/// player names, the ones some `ConditionalBranch` asks for, because the
/// name screen leaves an actor whose typed name is one the cartridge knows
/// with that one's number, and the branch compares numbers —see
/// `name_branch` in the compiler—. Not the database's, which is number zero.
pub fn add_names(game: &Game, commands: &[Command], indices: &mut Indices) {
    for actor in command_typed(game, commands) {
        if !indices.typed.contains(&actor) {
            indices.typed.push(actor);
        }
    }
    let mut pairs = command_renames(commands);
    pairs.extend(command_asked_names(commands).into_iter().filter(|(a, n)| {
        indices.typed.contains(a) && game.actor_names.get(a).is_some_and(|own| own != n)
    }));
    for pair in pairs {
        if !indices.renames.contains(&pair) {
            indices.renames.push(pair);
        }
    }
    for actor in indices.renamed_actors() {
        indices.hero_names.remove(&actor);
    }
}

/// The (actor, name) of each `ChangeHeroName` among these commands, in
/// their order.
pub fn command_renames(commands: &[Command]) -> Vec<(i32, String)> {
    commands
        .iter()
        .filter(|c| c.code == CHANGE_HERO_NAME)
        .filter_map(|c| Some((*c.parameters.first()?, c.string.clone())))
        .collect()
}

/// A face an actor can be given: (actor, FaceSet, index in it, 0 to 15).
pub type ActorFace = (i32, String, i32);

/// Every (actor, face) a `ChangeActorFace` of the game gives, each once, in
/// the order they are first found, like [`renames`]. A face is a literal in
/// the command, so the faces an actor can have are all known when building:
/// the database's and these, which the converter puts in ROM with the
/// database's. The ROM keeps, per actor some `ChangeActorFace` changes,
/// which of these it carries —`OP_ACTOR_FACE`—.
pub fn actor_faces(game: &Game, maps: &[Map]) -> Vec<ActorFace> {
    let mut out: Vec<ActorFace> = Vec::new();
    let mut sweep = |commands: &[Command]| {
        for face in command_actor_faces(commands) {
            if !out.contains(&face) {
                out.push(face);
            }
        }
    };
    for map in maps {
        for event in &map.events {
            for page in &event.pages {
                sweep(&page.commands);
            }
        }
    }
    for commands in troop_page_commands(game) {
        sweep(&commands);
    }
    for c in game.common_events.values() {
        sweep(&c.commands);
    }
    out
}

/// The (actor, FaceSet, index) of each `ChangeActorFace` among these
/// commands, in their order. The parameters are `[actor, index]` and the
/// FaceSet is the string: `CommandChangeActorFace`, easyrpg.
pub fn command_actor_faces(commands: &[Command]) -> Vec<ActorFace> {
    commands
        .iter()
        .filter(|c| c.code == CHANGE_ACTOR_FACE)
        .filter_map(|c| {
            let p = &c.parameters;
            Some((
                *p.first()?,
                c.string.clone(),
                p.get(1).copied().unwrap_or(0),
            ))
        })
        .collect()
}

/// A face the message window can show: its FaceSet, its index in it, 0 to
/// 15, and whether it is drawn mirrored.
pub type Face = (String, i32, bool);

/// Every face a `ChangeFaceGraphic` of the game names, each once, in the
/// order they are first found —the maps' pages, the troops' and the common
/// events'—, like [`renames`]. A face is a literal in the command, so the
/// faces the window can show are all known when building, and the converter
/// draws each one once: `OP_FACE` names one by its place here. A mirrored
/// face is another face, since it is the converter that flips it.
pub fn faces(game: &Game, maps: &[Map]) -> Vec<Face> {
    let mut out: Vec<Face> = Vec::new();
    let mut sweep = |commands: &[Command]| {
        for face in command_faces(commands) {
            if !out.contains(&face) {
                out.push(face);
            }
        }
    };
    for map in maps {
        for event in &map.events {
            for page in &event.pages {
                sweep(&page.commands);
            }
        }
    }
    for commands in troop_page_commands(game) {
        sweep(&commands);
    }
    for c in game.common_events.values() {
        sweep(&c.commands);
    }
    out
}

/// Which of `faces`, by place, a battle may show: the ones a troop's page
/// names, or a common event, which a troop's page may call. A cartridge that
/// needs the MSU-1 keeps these in the ROM whatever room it has: a battle
/// reads them a piece a vblank —`battle_face.s` in the runtime—, and not from
/// the port.
pub fn battle_faces(game: &Game, faces: &[Face]) -> Vec<usize> {
    let mut named: BTreeSet<Face> = BTreeSet::new();
    for commands in troop_page_commands(game) {
        named.extend(command_faces(&commands));
    }
    for c in game.common_events.values() {
        named.extend(command_faces(&c.commands));
    }
    (0..faces.len())
        .filter(|&k| named.contains(&faces[k]))
        .collect()
}

/// The face of each `ChangeFaceGraphic` among these commands that sets one
/// —an empty name clears the face—, in their order. The parameters are
/// `[index, right, flipped]`: `CommandChangeFaceGraphic`, easyrpg.
pub fn command_faces(commands: &[Command]) -> Vec<Face> {
    commands
        .iter()
        .filter(|c| c.code == CHANGE_FACE_GRAPHIC && !c.string.is_empty())
        .map(|c| {
            let p = |i: usize| c.parameters.get(i).copied().unwrap_or(0);
            (c.string.clone(), p(0), p(2) != 0)
        })
        .collect()
}

/// The switches these commands name: a `ControlSwitches` on one or on a
/// range —all of it—, and a branch on one. The one by variable names a variable, and
/// does not compile.
pub fn command_switches(commands: &[Command]) -> BTreeSet<i32> {
    let mut ids = BTreeSet::new();
    for cmd in commands {
        let p = &cmd.parameters;
        if cmd.code == CONTROL_SWITCHES && p.len() >= 3 && (p[0] == 0 || p[0] == 1) {
            // A range names every switch in it, not only its ends: the
            // test pages' switch has to be one nobody touches.
            ids.extend(p[1].min(p[2])..=p[1].max(p[2]));
        } else if cmd.code == COND_BRANCH && p.len() >= 2 && p[0] as i64 == COND_SWITCH {
            ids.insert(p[1]);
        }
    }
    ids
}

/// The highest switch the game names, which is what the ROM's table holds:
/// the cartridge's `SWITCH_BYTES` is this over eight plus one.
///
/// Until 2026-10-15 the table was 128 bytes for every game —1024 switches,
/// the most ABL names being 1008—, and nothing stopped a `ControlSwitches`
/// past it: Vampires Dawn has a thousand such commands, up to 1643, and The
/// Frozen World seventy-eight, up to 1077, and they wrote into whatever RAM
/// followed the table, while their page conditions read it. Now the table is
/// the game's, and a game that names none past 127 pays 16 bytes.
///
/// Like the variables, **every** page of every map, troop and common event
/// is swept, whether it compiles or not —its conditions, its triggers and its
/// commands—, plus the database's switch items and skills and `extra`, the
/// test pages' and the harness's. That way the table does not depend on
/// what compiles, and a game saved with one cartridge loads in another.
pub fn switch_top(game: &Game, maps: &[Map], extra: &BTreeSet<i32>) -> Result<i32> {
    let ids = named_switches(game, maps, extra);
    let top = ids.last().copied().unwrap_or(0).max(0);
    if top >= SWITCH_TABLE_MAX {
        return Err(Bad::new(format!(
            "the game names switch {top} and the ROM's table holds {SWITCH_TABLE_MAX}: see SWITCHRAM in rm2k-snes/cartridge"
        )));
    }
    Ok(top)
}

/// The switch the harness's test pages turn on to stop repeating: `wanted`,
/// or the first above it that neither the game nor `extra` names.
///
/// Each test page turns it on first, and the last page, which asks for it,
/// ends them; the release carries them too, with its empty case. Until
/// 2026-10-19 it was the converter's `TEST_SWITCH`, 1023, whatever the game
/// did with it, and The Frozen World names 1023: its battle's Monster A
/// shows the wizard on it, so the game's first battle, which finds every
/// switch off in RM2k, showed the wizard instead of the plant —see
/// tasks/frozen-world-the-first-battle-shows-the-wrong-enemy.md—. A game
/// that does not name `wanted` keeps it, so its cartridge does not move.
pub fn test_switch(game: &Game, maps: &[Map], extra: &BTreeSet<i32>, wanted: i32) -> Result<i32> {
    let ids = named_switches(game, maps, extra);
    let free = (wanted..).find(|n| !ids.contains(n)).unwrap_or(wanted);
    if free >= SWITCH_TABLE_MAX {
        return Err(Bad::new(format!(
            "the test pages' switch would be {free} and the ROM's table holds {SWITCH_TABLE_MAX}: see SWITCHRAM in rm2k-snes/cartridge"
        )));
    }
    Ok(free)
}

/// Every switch the game names, and `extra`: see [`switch_top`].
fn named_switches(game: &Game, maps: &[Map], extra: &BTreeSet<i32>) -> BTreeSet<i32> {
    let mut ids = extra.clone();
    ids.extend(&game.database_switches);
    for map in maps {
        for event in &map.events {
            for page in &event.pages {
                ids.extend(
                    [page.condition.switch_a, page.condition.switch_b]
                        .into_iter()
                        .flatten(),
                );
                ids.extend(command_switches(&page.commands));
            }
        }
    }
    for pages in game.troops.values() {
        for page in pages {
            let c = &page.condition;
            if c.flags.switch_a {
                ids.insert(c.switch_a_id);
            }
            if c.flags.switch_b {
                ids.insert(c.switch_b_id);
            }
        }
    }
    for commands in troop_page_commands(game) {
        ids.extend(command_switches(&commands));
    }
    for c in game.common_events.values() {
        if c.switch_flag {
            ids.insert(c.switch_id);
        }
        ids.extend(command_switches(&c.commands));
    }
    ids
}

/// All of them.
pub fn build(
    game: &Game,
    maps: &[Map],
    extra_variables: &BTreeSet<i32>,
    extra_pairs: &BTreeSet<(i32, i32)>,
    extra_switches: &BTreeSet<i32>,
) -> Result<Indices> {
    Ok(Indices {
        variables: variables(game, maps, extra_variables),
        wide: BTreeMap::new(),
        skills: skills(game, maps, extra_pairs)?,
        hero_names: hero_names(game),
        // And which names change, `add_names`: with the test pages, below.
        renames: Vec::new(),
        typed: Vec::new(),
        // With the cartridge's maps, in `prepare`.
        movies: Vec::new(),
        faces: faces(game, maps),
        actor_faces: actor_faces(game, maps),
        switch_top: switch_top(game, maps, extra_switches)?,
        test_switch: None,
        watched: Some(watched(maps)),
    })
}

/// Which variables some page condition of any map looks at: each map's
/// `MapEvents::watched`, for the whole game. A write that does not know its
/// map asks for the refresh only for one of these; see `refresh` in the
/// compiler.
pub fn watched(maps: &[Map]) -> BTreeSet<i32> {
    maps.iter()
        .flat_map(|m| m.events.iter())
        .flat_map(|e| e.pages.iter())
        .filter_map(|p| p.condition.variable.map(|(v, _, _)| v))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::CommonEvent;

    fn control_var(variable: i32) -> Command {
        Command::new(CONTROL_VARS, 0, "", vec![0, variable, variable, 0, 0, 1, 0])
    }

    /// A variable that only a common event names gets a slot, in order with
    /// the others: a `CallEvent` compiles the common event in place, and one
    /// naming a variable without a slot does not compile.
    #[test]
    fn a_variable_only_a_common_event_names_has_a_slot() {
        let mut game = Game::default();
        game.common_events.insert(
            35,
            CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1,
                commands: vec![control_var(70), control_var(134)],
            },
        );
        let slots = variables(&game, &[], &BTreeSet::from([100]));
        assert_eq!(slots, BTreeMap::from([(70, 0), (100, 1), (134, 2)]));
    }

    /// The names the cartridge numbers: the `ChangeHeroName`s', and, for an
    /// actor an `EnterHeroName` names —here in a common event, which no page
    /// has to call—, the ones a branch asks for, wherever it is and even
    /// before the screen. Not the database's, nor the ones asked of an actor
    /// nobody types. The typed ones' places come first.
    #[test]
    fn a_typed_actors_names_are_the_ones_some_branch_asks_for() {
        let mut game = Game::default();
        for (id, name) in [(6, "Wren"), (7, "Bo"), (8, "Ed")] {
            game.actor_names.insert(id, name.to_string());
        }
        let asks = |actor: i32, name: &str| Command::new(COND_BRANCH, 0, name, vec![5, actor, 1]);
        game.common_events.insert(
            35,
            CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1,
                commands: vec![
                    Command::new(CHANGE_HERO_NAME, 0, "Ann", vec![7]),
                    asks(6, "Abyss"),
                    asks(6, "Wren"),
                    asks(8, "Nobody"),
                    Command::new(ENTER_HERO_NAME, 0, "", vec![6, 0, 0]),
                    // One the database does not have.
                    Command::new(ENTER_HERO_NAME, 0, "", vec![99, 0, 0]),
                    asks(6, "abyss"),
                    asks(6, "Abyss"),
                ],
            },
        );
        let mut indices = build(
            &game,
            &[],
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        add_names(&game, &every_command(&game, &[]), &mut indices);
        assert_eq!(indices.typed, [6]);
        let name = |a: i32, n: &str| (a, n.to_string());
        assert_eq!(
            indices.renames,
            [name(7, "Ann"), name(6, "Abyss"), name(6, "abyss")]
        );
        assert_eq!(indices.renamed_actors(), [6, 7]);
        assert_eq!(indices.hero_names, BTreeMap::from([(8, "Ed".to_string())]));
    }

    /// A face a battle may show is one a common event names, which a troop's
    /// page may call; one only the maps name is not, nor the same one of the
    /// FaceSet mirrored.
    #[test]
    fn a_battle_may_show_the_faces_a_common_event_names() {
        let face = |name: &str, index: i32, mirrored: bool| (name.to_string(), index, mirrored);
        let mut game = Game::default();
        game.common_events.insert(
            35,
            CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1,
                commands: vec![Command::new(
                    CHANGE_FACE_GRAPHIC,
                    0,
                    "Actor1",
                    vec![2, 0, 0],
                )],
            },
        );
        let all = [
            face("Actor1", 1, false),
            face("Actor1", 2, false),
            face("Actor1", 2, true),
        ];
        assert_eq!(battle_faces(&game, &all), [1]);
    }

    /// The two variables of a `CallEvent` that names its event and its page
    /// by them have a slot; a call by number names none.
    #[test]
    fn the_variables_of_a_call_have_slots() {
        let call = |p: &[i32]| Command::new(CALL_EVENT, 0, "", p.to_vec());
        assert_eq!(
            command_variables(&[call(&[2, 16, 15]), call(&[1, 4, 2]), call(&[0, 7, 0])]),
            BTreeSet::from([15, 16])
        );
    }

    /// Vampires Dawn's wolf, common event 18: a parallel common event gives
    /// Asgar `rs3monst` 3, which no map's page names, and gives him back
    /// `modified2` 2. Both get a slot, before the test pages': the body runs
    /// on whatever map, so its graphics are numbered alike in all of them.
    #[test]
    fn a_common_event_s_association_gets_a_slot() {
        let give = |charset: &str, index: i32| {
            Command::new(CHANGE_SPRITE_ASSOCIATION, 0, charset, vec![2, index, 0])
        };
        let mut game = Game::default();
        game.common_events.insert(
            18,
            CommonEvent {
                trigger: 4,
                switch_flag: true,
                switch_id: 43,
                commands: vec![give("rs3monst", 3), give("modified2", 2)],
            },
        );
        let extra = [give("modified2", 2), give("People1", 0)];
        let pairs = associations(&[], &game.common_events, &extra);
        assert_eq!(
            pairs,
            [
                ("rs3monst".to_string(), 3),
                ("modified2".to_string(), 2),
                ("People1".to_string(), 0)
            ]
        );
    }

    /// Desert Nightmare's two safes: a number into a variable and a branch
    /// that asks for more than sixteen bits. The variable is wide, and its
    /// high word takes the slot after every other; one that something
    /// else touches —a `ControlVars` that adds, a `\V`, a page condition,
    /// `extra`— stays narrow, and so does one whose constants all fit.
    /// Ib's clock lock: variable 68 takes a five-digit number and is
    /// compared with 72391, and the only other thing that names it is
    /// "Inherited Reset", which sets variables 1 to 91 to 0. A set to a
    /// constant the word holds writes both words —see `wide_sets` in the
    /// compiler—, so it does not make the variable narrow; an add, or a set
    /// past the word, still does.
    #[test]
    fn a_set_to_a_small_constant_leaves_a_variable_wide() {
        let number = |v: i32| Command::new(INPUT_NUMBER, 0, "", vec![5, v]);
        let asks = |v: i32| {
            Command::new(
                COND_BRANCH,
                0,
                "",
                vec![COND_VARIABLE as i32, v, 0, 72391, 0, 1],
            )
        };
        let set = |from: i32, to: i32, op: i32, value: i32| {
            Command::new(CONTROL_VARS, 0, "", vec![1, from, to, op, 0, value, 0])
        };
        let page = vec![
            number(68),
            asks(68),
            set(1, 91, 0, 0),
            number(120),
            asks(120),
            Command::new(CONTROL_VARS, 0, "", vec![0, 120, 120, 0, 0, -5, 0]),
            number(121),
            asks(121),
            set(121, 121, 1, 1),
            number(122),
            asks(122),
            set(122, 122, 0, 70000),
        ];
        let map = on_a_map(vec![switches_page(None, page)]);
        let game = Game::default();
        let maps = [map];
        let slots = variables(&game, &maps, &BTreeSet::new());
        let next = slots.values().max().unwrap() + 1;
        let wide = wide(&game, &maps, &[], &BTreeSet::new(), &slots);
        assert_eq!(wide, BTreeMap::from([(68, next), (120, next + 1)]));
    }

    #[test]
    fn a_variable_is_wide_when_only_a_number_and_branches_touch_it() {
        let number = |v: i32| Command::new(INPUT_NUMBER, 0, "", vec![5, v]);
        let asks = |v: i32, value: i32| {
            Command::new(
                COND_BRANCH,
                0,
                "",
                vec![COND_VARIABLE as i32, v, 0, value, 0, 1],
            )
        };
        let page = vec![
            number(207),
            asks(207, 71456),
            number(274),
            asks(274, 136264),
            // A small constant on a wide one does not make it narrow.
            Command::new(
                COND_BRANCH,
                0,
                "",
                vec![COND_VARIABLE as i32, 274, 0, 3, 2, 1],
            ),
            number(143),
            asks(143, 35421),
            number(5),
            asks(5, 99999),
            Command::new(CONTROL_VARS, 0, "", vec![0, 5, 5, 1, 0, 1, 0]),
            number(6),
            asks(6, 99999),
            Command::new(SHOW_MESSAGE, 0, "\\V[6]", vec![]),
            number(7),
            asks(7, 99999),
            number(8),
            asks(8, 99999),
        ];
        let mut map = on_a_map(vec![switches_page(None, page)]);
        map.events[0].pages[0].condition.variable = Some((7, 1, 0));
        let game = Game::default();
        let maps = [map];
        let slots = variables(&game, &maps, &BTreeSet::new());
        assert_eq!(slots.len(), 7);
        let wide = wide(&game, &maps, &[], &BTreeSet::from([8]), &slots);
        assert_eq!(wide, BTreeMap::from([(207, 7), (274, 8)]));
    }

    fn switches_page(switch_a: Option<i32>, commands: Vec<Command>) -> crate::game::Page {
        crate::game::Page {
            trigger: 0,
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
            condition: crate::game::Condition {
                switch_a,
                ..Default::default()
            },
            id: 1,
            translucent: false,
            overlap_forbidden: false,
        }
    }

    fn on_a_map(pages: Vec<crate::game::Page>) -> Map {
        Map {
            id: 1,
            events: vec![crate::game::Event {
                id: 1,
                x: 0,
                y: 0,
                pages,
                starting: None,
            }],
        }
    }

    /// The test pages' switch is the one asked for unless the game names
    /// it, and then the first above it nobody names: The Frozen World's
    /// Monster A asks for 1023 on its page 28, and the test pages turned it
    /// on at boot. A range names all of it.
    #[test]
    fn the_test_switch_is_one_the_game_does_not_name() {
        let free = |maps: &[Map], extra: &[i32]| {
            test_switch(
                &Game::default(),
                maps,
                &extra.iter().copied().collect(),
                1023,
            )
            .unwrap()
        };
        let control = |p: &[i32]| Command::new(CONTROL_SWITCHES, 0, "", p.to_vec());
        assert_eq!(free(&[], &[]), 1023);
        assert_eq!(
            free(&[on_a_map(vec![switches_page(Some(1022), vec![])])], &[]),
            1023
        );
        assert_eq!(
            free(&[on_a_map(vec![switches_page(Some(1023), vec![])])], &[]),
            1024
        );
        assert_eq!(
            free(
                &[on_a_map(vec![switches_page(Some(1023), vec![])])],
                &[1024]
            ),
            1025
        );
        assert_eq!(
            free(
                &[on_a_map(vec![switches_page(
                    None,
                    vec![control(&[1, 1000, 1030, 0])]
                )])],
                &[]
            ),
            1031
        );
    }

    /// Each place a switch can be named raises the table: a page's
    /// condition, a `ControlSwitches` on one or on a range —not by
    /// variable—, a branch, a common event's trigger, a troop page's
    /// condition and its commands, the database's switch skills and items,
    /// and `extra`.
    #[test]
    fn the_table_holds_the_highest_switch_named_anywhere() {
        let top = |game: &Game, maps: &[Map], extra: &[i32]| {
            switch_top(game, maps, &extra.iter().copied().collect()).unwrap()
        };
        let control = |p: &[i32]| Command::new(CONTROL_SWITCHES, 0, "", p.to_vec());
        let game = Game::default();
        assert_eq!(top(&game, &[], &[]), 0);
        assert_eq!(
            top(
                &game,
                &[on_a_map(vec![switches_page(Some(1521), vec![])])],
                &[]
            ),
            1521
        );
        assert_eq!(
            top(
                &game,
                &[on_a_map(vec![switches_page(
                    None,
                    vec![control(&[1, 1070, 1077, 0])]
                )])],
                &[]
            ),
            1077
        );
        // By variable, 1500 is the variable.
        assert_eq!(
            top(
                &game,
                &[on_a_map(vec![switches_page(
                    None,
                    vec![control(&[2, 1500, 1500, 0])]
                )])],
                &[]
            ),
            0
        );
        let branch = Command::new(COND_BRANCH, 0, "", vec![0, 1060, 0, 0, 0, 0]);
        assert_eq!(
            top(
                &game,
                &[on_a_map(vec![switches_page(None, vec![branch])])],
                &[]
            ),
            1060
        );
        assert_eq!(top(&game, &[], &[1023]), 1023);

        let mut game = Game::default();
        game.common_events.insert(
            1,
            CommonEvent {
                trigger: 3,
                switch_flag: true,
                switch_id: 1600,
                commands: vec![],
            },
        );
        assert_eq!(top(&game, &[], &[]), 1600);
        game.common_events.insert(
            2,
            CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1700,
                commands: vec![control(&[0, 1643, 1643, 0])],
            },
        );
        assert_eq!(
            top(&game, &[], &[]),
            1643,
            "a trigger without its flag names nothing"
        );

        let mut game = Game::default();
        let mut condition = ditto::schema::TroopPageCondition::default();
        condition.flags.switch_b = true;
        condition.switch_b_id = 1400;
        game.troops.insert(
            1,
            vec![crate::game::TroopPage {
                condition,
                commands: vec![],
            }],
        );
        assert_eq!(top(&game, &[], &[]), 1400);
        game.database_switches.insert(1450);
        assert_eq!(top(&game, &[], &[]), 1450);
    }

    /// Every switch RM2k's editor makes fits, up to 5000; past it the
    /// converter stops, instead of reading and writing whatever RAM follows
    /// the table.
    #[test]
    fn a_game_past_the_table_is_refused() {
        let mut game = Game::default();
        game.database_switches.insert(4002);
        assert_eq!(switch_top(&game, &[], &BTreeSet::new()).unwrap(), 4002);
        game.database_switches.insert(SWITCH_TABLE_MAX - 1);
        assert_eq!(switch_top(&game, &[], &BTreeSet::new()).unwrap(), 5000);
        game.database_switches.insert(SWITCH_TABLE_MAX);
        assert!(switch_top(&game, &[], &BTreeSet::new()).is_err());
    }

    /// `ChangeGold` by a variable —`[1]` at 1, the variable in `[2]`— names
    /// it, like `ChangeItems`: it compiles as OP_GOLD with
    /// `GOLD_BY_VARIABLE`, and a variable no other command names had no
    /// slot, so the page was skipped whole. A constant names nothing.
    #[test]
    fn change_gold_by_a_variable_names_its_variable() {
        let gold = |by: i32, value: i32| Command::new(CHANGE_GOLD, 0, "", vec![0, by, value]);
        assert_eq!(command_variables(&[gold(1, 999)]), BTreeSet::from([999]));
        assert_eq!(command_variables(&[gold(0, 999)]), BTreeSet::new());
    }

    /// `ChangeEXP` and `ChangeLevel` by a variable —`[3]` set, the variable
    /// in `[4]`—, which compile as OP_EXP with `EXP_BY_VARIABLE`.
    #[test]
    fn change_exp_and_level_by_a_variable_name_their_variable() {
        for code in [CHANGE_EXP, CHANGE_LEVEL] {
            let cmd = |by: i32| Command::new(code, 0, "", vec![0, 1, 0, by, 77, 0]);
            assert_eq!(command_variables(&[cmd(1)]), BTreeSet::from([77]));
            assert_eq!(command_variables(&[cmd(0)]), BTreeSet::new());
        }
    }

    /// `MovePicture` to a place in two variables —`[1]` at 1, as
    /// `ShowPicture`—, which compiles with `PICTURE_BY_VARIABLE`; without
    /// their slots the move is accepted and not done.
    #[test]
    fn move_picture_by_variables_names_both() {
        let mut p = vec![0; 16];
        p[0] = 1;
        p[1] = 1;
        p[2] = 40;
        p[3] = 41;
        let by_variables = Command::new(MOVE_PICTURE, 0, "", p.clone());
        assert_eq!(command_variables(&[by_variables]), BTreeSet::from([40, 41]));
        p[1] = 0;
        let constant = Command::new(MOVE_PICTURE, 0, "", p);
        assert_eq!(command_variables(&[constant]), BTreeSet::new());
    }

    /// A choice's option with `\V[n]`, which `choice_boxes` writes like a
    /// message's line.
    #[test]
    fn a_choice_option_names_its_text_variables() {
        let option = Command::new(SHOW_CHOICE_OPTION, 1, "Pay \\V[12]", vec![0]);
        assert_eq!(command_variables(&[option]), BTreeSet::from([12]));
    }
}
