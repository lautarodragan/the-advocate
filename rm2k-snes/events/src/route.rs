//! Move routes: the forced one a `MoveEvent` carries inside its integers,
//! and the one a page walks on its own.

use crate::answer::OwnRoute;
use crate::codes::*;
use crate::compile::Indices;
use crate::fail::{Step, Stop};
use crate::game::{Map, Page};
use crate::windows::SCREEN;
use std::collections::{BTreeMap, BTreeSet};

/// The frequency a route is walked at. It governs two things: how long it
/// waits between one command and the next —`1 << (9 - frequency)` frames,
/// and zero with 8— and how long a `wait` lasts. Only 8 is accepted, which
/// is the one 3463 of the game's 3509 routes use and **all** of those of the
/// pages that compile; with any other the wait between
/// commands has to be modeled, and since 2026-09-04 it is: it is RM2k's stop
/// counter. After each command the character stays still `max_stop_count`
/// frames —`SetMaxStopCountForStep` after a step, `ForTurn` after a turn,
/// `ForWait` on a `wait`— and with 8 the first two give zero, which is why
/// the model of "turning is free and steps go back to back" was exact
/// without knowing it. The game uses 2, 3, 4, 7 and 8; 1 would give 256
/// frames after each step, which do not fit in the ROM's wait byte: a
/// MoveEvent that goes down to it is rejected, and a page's own route waits
/// 255, see [`own`].
pub const FREQUENCY: i32 = 8;
pub const FREQUENCY_MIN: i32 = 2;

/// An operand a route command drags along: a number or a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extra {
    Int(i64),
    Text(String),
}

impl Extra {
    pub fn int(&self) -> i64 {
        match self {
            Extra::Int(v) => *v,
            Extra::Text(_) => 0,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Extra::Text(t) => t,
            Extra::Int(_) => "",
        }
    }
}

/// The commands of a forced route, with whatever each one drags along.
///
/// It is needed because **the route is not a list of codes**: three
/// commands carry operands inside the same stream of integers, and two of
/// them a text —the CharSet's name, the sound's— with one integer per
/// letter. Walking it flat worked while the first unknown command cut
/// everything; as soon as one of those is accepted, the letters of the text
/// would be read as commands.
///
/// The integers come in RM2k's format: seven bits per integer and bit 7
/// says another follows. It is `Game_Interpreter_Shared::DecodeMove` and
/// `DecodeInt`.
///
/// Running out of data in the middle of an operand is a broken route and
/// does not compile; running out of data between one command and the next
/// is the normal end. The difference matters: mixing them up left out 258
/// pages that are perfectly fine.
pub fn decode(params: &[i32]) -> Step<Vec<(i32, Vec<Extra>)>> {
    let n = params.len();
    let mut i = 0;
    let integer = |i: &mut usize| -> Step<i64> {
        let mut value: i64 = 0;
        loop {
            if *i >= n {
                return Err(Stop::Cannot);
            }
            let x = params[*i] as i64;
            *i += 1;
            value = value.wrapping_shl(7) | (x & 0x7F);
            if x & 0x80 == 0 {
                return Ok(value);
            }
        }
    };
    let text = |i: &mut usize| -> Step<String> {
        let length = integer(i)?;
        if length < 0 || *i as i64 + length > n as i64 {
            return Err(Stop::Cannot);
        }
        let end = *i + length as usize;
        // One letter per integer, its low byte: Latin-1, as the format
        // stores it.
        let letters = params[*i..end]
            .iter()
            .map(|&c| ((c & 0xFF) as u8) as char)
            .collect();
        *i = end;
        Ok(letters)
    };
    let mut commands = Vec::new();
    while i < n {
        let code = params[i];
        i += 1;
        let extras = match code {
            ROUTE_SWITCH_ON | ROUTE_SWITCH_OFF => vec![Extra::Int(integer(&mut i)?)],
            ROUTE_CHANGE_GRAPHIC => {
                let t = text(&mut i)?;
                vec![Extra::Text(t), Extra::Int(integer(&mut i)?)]
            }
            ROUTE_SOUND => {
                let t = text(&mut i)?;
                vec![
                    Extra::Text(t),
                    Extra::Int(integer(&mut i)?),
                    Extra::Int(integer(&mut i)?),
                    Extra::Int(integer(&mut i)?),
                ]
            }
            _ => vec![],
        };
        commands.push((code, extras));
    }
    Ok(commands)
}

/// The lowest frequency a route with commands 30 and 31 goes through.
///
/// It is what decides whether the route can be compiled: with frequency 1
/// the wait after a step is 256 frames and the `route_after_step` byte
/// cannot hold it, so a route that goes down that far is rejected whole.
///
/// It is a MoveEvent's; a page's own route may go down to 1, see [`own`].
///
/// `commands` are bare codes, without operands: the caller passes what
/// [`decode`] returned, which already separated them. It is not the same as
/// a compiled route, where 34 drags a byte along that has to be skipped.
///
/// With `repeats` the commands are walked nine times and not once. It is
/// not just in case: the frequency is clamped at 8 and at 1, so a repeating
/// route that goes down more than it goes up ends at 1 no matter what, and
/// nine passes are enough for it to get there from any starting point.
pub fn min_frequency(frequency: i32, commands: &[i32], repeats: bool) -> i32 {
    let mut current = frequency;
    let mut lowest = frequency;
    for _ in 0..if repeats { 9 } else { 1 } {
        for &command in commands {
            if command == ROUTE_FREQ_UP {
                current = FREQUENCY.min(current + 1);
            } else if command == ROUTE_FREQ_DOWN {
                current = 1.max(current - 1);
            }
            lowest = lowest.min(current);
        }
    }
    lowest
}

/// How many bytes of operand command `command` carries after it in a
/// compiled path —the one `OP_ROUTE` carries, which `compile_route` writes,
/// and a page's own route, whose switches [`own`] writes the same way— and
/// the ROM reads in `change_graphic`, `sound_ev` and `switch_ev`, in
/// runtime/event_routes.s, and their `_hero` twins in runtime/hero_route.s—:
/// 34 one, the graphic's index, and 32, 33 and 35 two, the switch's number
/// and the sound's index, low byte first. The rest, none.
///
/// It is the one place that knows it on this side: until 2026-11-22 each
/// walk of a compiled path carried its own copy, and the converter's, which
/// works out the hero's graphic at a flash, skipped 34's byte and not 35's
/// two until 2026-10-20, so a sound whose index's low byte was 34 read as a
/// graphic change. See
/// `tasks/the-flash-check-reads-a-route-sound-as-a-graphic-change.md`.
pub fn operand_bytes(command: i32) -> usize {
    match command {
        ROUTE_CHANGE_GRAPHIC => 1,
        ROUTE_SWITCH_ON | ROUTE_SWITCH_OFF | ROUTE_SOUND => 2,
        _ => 0,
    }
}

/// The commands of a compiled path, in order, each with its operand bytes
/// —see [`operand_bytes`]—, so that whoever walks one never reads an operand
/// as a command. A path cut in the middle of an operand, which the compiler
/// never writes, gives the bytes that are there.
pub fn path_commands(path: &[u8]) -> impl Iterator<Item = (i32, &[u8])> + '_ {
    let mut k = 0;
    std::iter::from_fn(move || {
        let command = *path.get(k)? as i32;
        let start = k + 1;
        let end = (start + operand_bytes(command)).min(path.len());
        k = end;
        Some((command, &path[start..end]))
    })
}

/// The four turns, the eight moves and the rest the ROM knows how to walk,
/// in a single place.
///
/// The four turns, the four moves and the wait were the first. The moves
/// came in last because in RM2k the character walks cell by cell over
/// several frames, and that has to be compared *while* it walks: comparing
/// only where it ends lets the whole animation cycle slip through. The
/// `move_*` codes **are** the direction, and 4 to 7 are the diagonals, each
/// with its two components, vertical first —4 up and right, 5 down and
/// right, 6 down and left, 7 up and left—. Until 2026-10-14 only events
/// walked them: ABL has none on the hero, and the hero's step was one per
/// axis. Sunset over Imdahl and Vampires Dawn walk the hero diagonally in
/// hundreds of pages, and The Book of Three in one; the hero's is
/// `try_diagonal` in runtime/hero.s, with the same two L-shaped legs as an
/// event's.
///
/// * Facing the hero, 21: `GetDirectionToCharacter`. The axis with more
///   distance wins, and on a tie the vertical one; on the same cell it looks
///   down. Only on events: no page uses the hero facing itself.
/// * Moving toward the hero, 9: `move_towards_hero`. It is not a new command
///   but two that already exist stuck together —in `UpdateMoveRoute` it is
///   `TurnTowardCharacter(hero)` and then `Move(GetDirection())`—, that is
///   21 and a `move_*` on the same frame, with the same step cost as any
///   other.
///
///   It is the command that unlocks the most of the ones that were missing,
///   by far: measured over the whole game, **+31 pages**, against +1 for the
///   other nine together —random, fleeing the hero, forward and the five
///   in-place turns—. It is used 267 times in forced routes on four maps, 9,
///   11, 38 and 166; map 9 is the Lazer Teeth battle.
///
///   Only on events, like 21: no route in the game asks for the hero moving
///   toward itself —measured, zero— and it would mean nothing.
/// * The random step, 8, and moving away from the hero, 10, and facing away
///   from him, 22: **events only**, like 9 and 21. The random one turns to a
///   direction drawn from the map's generator and moves; away is toward
///   turned half a circle. They were not worth it in ABL —+1 page— and are
///   in since 2026-10-06, when other games' pages turned out to wait on
///   them. A page's own route still refuses them, as it does 21; 9 it
///   takes since 2026-10-14 —see [`own`]—.
/// * Moving forward, 11, and the relative turns —90 degrees right and left,
///   16 and 17, 180, 18, 90 at random, 19, and a random facing, 20—, since
///   2026-10-14, on events and on the hero. They were out because RM2k
///   turns relative to where the character already faces, and for an event
///   that has not turned yet that is its page's: the ROM reads it from the
///   NPC's row, as `face_diagonal` already did. Forward goes where the
///   character faces and leaves the facing as it was; see `forward` in
///   runtime/event_routes.s for where an event's parts from RM2k.
/// * On the hero, 9, 10, 21 and 22 are toward or away from **himself**:
///   RM2k's `GetDirectionToCharacter` on the same cell answers down and its
///   opposite up, so they are a move or a face down or up and the compiler
///   writes them so —see [`on_hero`]—.
/// * The jump, 24 and 25: what lies between the two is added up as an offset
///   and the character does it in one go, in an arc.
/// * Walking through walls, 36 and 37, and stopping or resuming the walking
///   animation, 38 and 39.
/// * Locking and unlocking the facing —`lock_facing`, 26 and 27—, and
///   raising and lowering the speed by one, between 1 and 6, 28 and 29. They
///   came in on 2026-09-05 with the pages' own routes: map 2's droids use
///   them. On the hero see `compile_route`.
/// * Raising and lowering the frequency in the middle of a route, 30 and 31:
///   `increase/decrease_movement_frequence`, which RM2k clamps at 8 and 1. **A
///   single route in the whole game** uses them —the one that shakes Manta
///   in the Emitter Room scene, which goes down twice from 8 to 6— and
///   without them that page does not compile.
/// * Changing the graphic in the middle of a route, 34: the bytecode
///   carries after it the CharSet's index in `Graphics`.
/// * Turning a switch on or off, 32 and 33, since 2026-10-20: the bytecode
///   carries after it the switch's number in two bytes. They are not here
///   because both callers handle them before asking, with the game's switch
///   table at hand —see `compile_route` and [`own`]—.
pub fn known(command: i32) -> bool {
    // Every command but the switches, 32 and 33, which have their own arm in
    // both callers; the sound and the transparency are handled before asking.
    (0..=ROUTE_FREQ_DOWN).contains(&command)
        || (ROUTE_CHANGE_GRAPHIC..=ROUTE_ANIM_RESUME).contains(&command)
}

/// What a command that looks at the hero means **on the hero**: himself.
/// `GetDirectionToCharacter` with both on the same cell gives down, and
/// `GetDirectionAwayCharacter` up, so moving toward him is moving down and
/// facing away from him is facing up —Hen Wen's second page, on The Book of
/// Three's map 4, turns the hero with a 22—. Any other command is itself.
pub fn on_hero(command: i32) -> i32 {
    match command {
        ROUTE_TOWARD_HERO => DIR_DOWN,
        ROUTE_AWAY_HERO => DIR_UP,
        ROUTE_FACE_HERO => ROUTE_FACE_DOWN,
        ROUTE_FACE_AWAY => ROUTE_FACE_UP,
        other => other,
    }
}

/// Whether a route command leaves an event on its cell and drawn with the
/// same character: the faces and the turns, which change only its pose,
/// and what changes no drawing —a wait, the facing lock, the speed and the
/// frequency, a switch, a sound—. Liblcf's codes: 12 to 22 face and turn,
/// 23 waits and 26 to 33 lock, speed, frequency and switch.
pub fn in_place(command: i32) -> bool {
    (ROUTE_FACE_UP..=ROUTE_WAIT).contains(&command)
        || (ROUTE_LOCK_DIR..=ROUTE_SWITCH_OFF).contains(&command)
        || command == ROUTE_SOUND
}

/// The commands that never cost a frame, whatever the frequency: from the
/// facing's lock on. A turn costs none at frequency 8 and some below it.
pub fn instant(command: i32) -> bool {
    command >= ROUTE_LOCK_DIR
}

/// The one move a jump does not take: forward. Inside a jump RM2k only adds
/// up the steps —`BeginMoveRouteJump`—, and forward adds one to the side the
/// last move or turn of the jump left it looking, which the console's sum
/// does not keep. No route of the ports asks for it. The ones at random and
/// toward or away from the hero go in since 2026-12-25: The Longing Ribbon's
/// chair, map 33, hops to a side drawn each time. The sum asks the generator
/// or the hero's cell when it gets to them, as `TurnRandom` and
/// `TurnTowardCharacter` do: see `accumulate_jump` and `build_ev_jump` in
/// runtime/oam.s.
pub fn not_in_a_jump(command: i32) -> bool {
    command == ROUTE_FORWARD
}

/// The two move commands that are a direction on their own.
const DIR_UP: i32 = 0;
const DIR_DOWN: i32 = 2;

/// The command a page that walks by a movement type gets as its whole own
/// route: this plus its `move_type`, 49 to 53. It is not RM2k's —its route
/// commands end at 41— but the ROM's:
/// `walk_by_type` in `event_routes.s` does there what
/// `Game_Event::UpdateSelfMovement` does for that type —`MoveTypeRandom`,
/// `MoveTypeCycle`, `MoveTypeTowardsOrAwayPlayer`—, one decision each time
/// the event stands still long enough. Riding a route that repeats is what
/// gives it, for free, the route slot, the step, the walk cycle, the wait
/// after each step and the stop while the interpreter runs a page.
pub const ROUTE_BY_TYPE: i32 = 48;

/// A page's own route —`move_type` 6, the route it walks on its own—, or
/// None if it has none or it cannot be done.
///
/// The same commands as in a MoveEvent go. The diagonals
/// go in: an own route is always an event's, which is what the ROM walks
/// them on. The other movement types —random, vertical,
/// horizontal, toward the hero— go in another way, since 2026-10-14: see
/// [`ROUTE_BY_TYPE`].
///
/// **Turning in place goes in since 2026-10-04**, with `"spin"` on: the
/// console turns it a quarter every few frames, by its speed, its steps do
/// not turn it —`UpdateAnimation` and `UpdateFacing`— and it always shows
/// the column of its page, `"pattern"`. It was left out while the game's
/// pages that use it were not in the cartridge; now two of them dance in
/// ABL's farm (127), walking a square, and they stood still. The page that
/// spins **without** a route —`MoveType_stationary`— gets one with no
/// commands that repeats: the console only animates an event with a route
/// slot, and an empty one that repeats does nothing else. Those are the
/// other two of the game's four, a robot on maps 64 and 227.
///
/// **Moving toward the hero goes in since 2026-10-14**: the ROM walks it
/// in a forced route since 2026-09-12, and an own route is walked by the
/// same machine —`event_routes.s`—. They are two pages of map 105, the
/// Agency guard that runs at Talan and is a battle when he touches him
/// —measured, the only ones of the game's 37 own routes that use it—; it
/// was left out while no test got there, and the guard stood still at his
/// cell. ABL's `test_paradise.py` walks it now.
///
/// **And the rest since 2026-10-14**: 21 and the other three that ask about
/// the hero or the generator —8, 10 and 22—, forward and the relative
/// turns. They were out for the reason 9 was, that no test got to an own
/// route that used them; the machine is the forced routes', which walks
/// them, and other games wait on them: Desert Nightmare's 34 pages that face
/// the hero, the random steps of 21 pages of Sunset over Imdahl and 29 of
/// Vampires Dawn. Inside a jump all but forward: see [`not_in_a_jump`].
///
/// **And the switches since 2026-10-20**, with their number in two bytes
/// after the code, as in a forced route —see `compile_route`—: the ROM's
/// machine is the same. Their numbers come in [`Page::route_operands`],
/// since the route is a bare list of codes. Four pages of the eight games
/// asked for it: Sunset over Imdahl's map 56, event 5, whose long walk ends
/// turning on switch 64, and Vampires Dawn's map 163, event 30, which
/// flicks four switches on and off as it walks round.
///
/// **And the graphic since 2026-12-24**, with its index in the map's table
/// in a byte after the code, as in a forced route: the bytes go in the
/// map's code, so a route without one costs nothing. `number` gives the
/// index, or `None` for one the map's table has no room for, and the route
/// goes on with the graphic it had. Until then a page with one stood still:
/// the dancers of The Longing Ribbon's map 103 and the animals of The Way's
/// roads among them.
///
/// **And the sound and the transparency since that day**, which were
/// dropped and the rest walked: the sound with its index in two bytes, by
/// `number` too, which answers `None` for one that does not sound. The
/// console's place in the route is a byte, so one too long with its sounds
/// is walked without them: see [`sounds_fit`].
pub fn own(
    page: &Page,
    indices: &Indices,
    mut number: impl FnMut(i32, &[Extra]) -> Option<usize>,
) -> Option<OwnRoute> {
    let spin = page.animation_type == ANIM_SPIN;
    let still_spinning = spin && page.move_type == MOVE_STATIONARY;
    let by_type = (MOVE_RANDOM..=MOVE_AWAY).contains(&page.move_type);
    if !still_spinning && !by_type && (page.move_type != MOVE_CUSTOM || page.route.is_empty()) {
        return None;
    }
    // Frequency 1 waits 256 frames after each step, which the ROM's wait
    // byte does not hold: here it waits 255 —see `route_after_step` in
    // rm2k-snes-mapdata—, a frame short, rather than stand still. Sunset
    // over Imdahl's ravens walk by a type at 1, and Ib's Mary, map 63,
    // comes down to it to look at a wall for four seconds; until 2026-12-23
    // hers was left out whole, as `min_frequency` still leaves a MoveEvent.
    if !(1..=FREQUENCY).contains(&page.move_frequency) {
        return None;
    }
    if !(1..=6).contains(&page.move_speed) || !(0..=2).contains(&page.character_pattern) {
        return None;
    }
    // A page that walks by a type gets a single command, which the ROM
    // repeats; the route it may carry from another time is not its own: RM2k
    // only walks it with `MoveType_custom`.
    let typed = [ROUTE_BY_TYPE + page.move_type];
    let route: &[i32] = if by_type {
        &typed
    } else if still_spinning {
        &[]
    } else {
        &page.route
    };
    // The bytes, with the operands.
    let mut commands = Vec::new();
    let mut operands = page.route_operands.iter();
    let sounds = sounds_fit(&page.route);
    // Whether the cursor is between a `begin_jump` and its `end_jump`: there
    // a forward is refused, as `compile_route` does in a forced route.
    let mut in_jump = false;
    for &command in route {
        if command == ROUTE_JUMP_START {
            in_jump = true;
        } else if command == ROUTE_JUMP_END {
            in_jump = false;
        }
        if by_type {
            commands.push(command);
            continue;
        }
        if command == ROUTE_SWITCH_ON || command == ROUTE_SWITCH_OFF {
            let number = operands.next()?.first()?.int();
            // Inside a jump RM2k does not run it, as in a forced route.
            if in_jump {
                continue;
            }
            if !indices.holds_switch(number) {
                return None;
            }
            commands.extend([command, (number & 0xFF) as i32, (number >> 8) as i32]);
            continue;
        }
        if command == ROUTE_CHANGE_GRAPHIC || command == ROUTE_SOUND {
            let extras = operands.next()?;
            // Not inside a jump either, as the switches.
            if in_jump || (command == ROUTE_SOUND && !sounds) {
                continue;
            }
            if let Some(k) = number(command, extras) {
                commands.extend([command, (k & 0xFF) as i32]);
                if operand_bytes(command) == 2 {
                    commands.push((k >> 8) as i32);
                }
            }
            continue;
        }
        if ROUTE_TRANSPARENCY.contains(&command) {
            if !in_jump {
                commands.push(command);
            }
            continue;
        }
        if !known(command) || (in_jump && not_in_a_jump(command)) {
            return None;
        }
        commands.push(command);
    }
    // Empty is fine for one that spins: the route is only its slot.
    if (commands.is_empty() && !spin) || commands.len() > 255 {
        return None;
    }
    Some(OwnRoute {
        commands,
        frequency: page.move_frequency,
        speed: page.move_speed,
        repeats: page.route_repeat || still_spinning || by_type,
        skippable: page.route_skippable,
        fixed_direction: matches!(
            page.animation_type,
            ANIM_FIXED_NOT_CONTINUOUS | ANIM_FIXED_CONTINUOUS | ANIM_FIXED_GRAPHIC
        ),
        animation_continues: matches!(page.animation_type, ANIM_CONTINUOUS | ANIM_FIXED_CONTINUOUS),
        // Only on the one that spins.
        spin,
        pattern: spin.then_some(page.character_pattern),
        lends: by_type || (page.route_repeat && !spin && lends(&page.route)),
        // Its event's pages are what says it: see [`families`].
        family: 0,
    })
}

/// Whether an own route is walked with its sounds: with every operand, what
/// is in a jump too, its bytes stay in the ones the console counts.
pub fn sounds_fit(route: &[i32]) -> bool {
    route.iter().map(|&c| 1 + operand_bytes(c)).sum::<usize>() <= 255
}

/// What a route's commands can make its event show, in bits, each group with
/// one per facing —up, right, down, left, RM2k's order—:
///
/// * 0 to 3, the directions it walks. `UpdateFacing` faces them, unless the
///   facing is locked or the page fixes it.
/// * 4 to 7, the ones commands 12 to 22 turn it to, which are `SetFacing`
///   and reach a fixed page too: A Blurred Line's missile silos open so.
/// * 8 to 11, the same after a 34: what is turned is the drawing it gives,
///   and not the page's.
/// * 12, whether it walks, jumps or touches the walking animation, which can
///   show any column.
///
/// The facings the event had before are not here: a route that never turns
/// gives 0. It counts too much rather than too little. What depends on where
/// the event faces, on the hero or on chance is the four directions; a 26 is
/// not followed; and a jump counts the directions of its moves, one of which
/// is the one it lands facing. A diagonal faces one of its two:
/// `UpdateFacing` reverses a facing that is neither.
pub fn poses(commands: impl Iterator<Item = i32>) -> u16 {
    const ALL: u16 = 0x0F;
    let mut turned = 4;
    commands.fold(0, |shown, command| {
        shown
            | match command {
                0..=3 => 1 << command | POSES_STEPS,
                // Up right, down right, down left, up left.
                4..=7 => [0b0011, 0b0110, 0b1100, 0b1001][command as usize - 4] | POSES_STEPS,
                ROUTE_RANDOM..=ROUTE_FORWARD => ALL | POSES_STEPS,
                ROUTE_FACE_UP..=15 => 1 << (command - ROUTE_FACE_UP) << turned,
                ROUTE_TURN_RIGHT..=ROUTE_FACE_AWAY => ALL << turned,
                ROUTE_JUMP_START | ROUTE_JUMP_END | ROUTE_ANIM_STOP | ROUTE_ANIM_RESUME => {
                    POSES_STEPS
                }
                ROUTE_CHANGE_GRAPHIC => {
                    turned = 8;
                    0
                }
                // A page that walks by a type: up and down, left and right,
                // and the ones that look at the hero or at chance.
                WALKS_UP_AND_DOWN => 0b0101 | POSES_STEPS,
                WALKS_ACROSS => 0b1010 | POSES_STEPS,
                ROUTE_BY_TYPE.. => ALL | POSES_STEPS,
                _ => 0,
            }
    })
}

/// The bit of [`poses`] for the columns.
pub const POSES_STEPS: u16 = 1 << 12;

/// `MoveType_vertical` and `MoveType_horizontal` as [`ROUTE_BY_TYPE`]
/// writes them.
const WALKS_UP_AND_DOWN: i32 = ROUTE_BY_TYPE + 2;
const WALKS_ACROSS: i32 = ROUTE_BY_TYPE + 3;

/// Whether an event that repeats this route can lose its slot and start it
/// over in another: nobody misses more than the turns it did not take. It
/// stays on its cell, turning and changing graphic —a lamp, a flower, a
/// dancer—, and does nothing the rest of the game hears of: no switch, no
/// sound. Nor a step of transparency, which is counted from the one before.
///
/// The console has twelve slots, and a route of the page's own keeps its own
/// for good: one that walks would go on from another cell. The Way's roads
/// have up to thirty-nine flowers that open and close with a 34, which without
/// this would leave none for a scene's `MoveEvent`. See `walk_may_take` in the
/// runtime's `walk_by_type.s`, which has lent the ones of the walkers by a type
/// since 2026-12-05.
pub fn lends(route: &[i32]) -> bool {
    let stands = |&command: &i32| {
        (ROUTE_FACE_UP..=ROUTE_WAIT).contains(&command)
            || (ROUTE_LOCK_DIR..=ROUTE_FREQ_DOWN).contains(&command)
            || command == ROUTE_CHANGE_GRAPHIC
    };
    // One of a single command is what the console takes for a walker by a type,
    // and it does nothing worth a slot.
    route.len() > 1 && route.iter().all(stands)
}

/// How many events' routes the console walks at once: `ROUTE_EV_MAX` in
/// rm2k-snes-mapdata, which this crate cannot see and rm2k-snes-convert holds
/// them to.
pub const ROUTE_SLOTS: usize = 12;

/// The pages of `map` whose routes go in step and are too many for the
/// console, as `(event's id, page's id)`.
///
/// In step are the ones that [lend](lends) with the same commands at the same
/// frequency: RM2k walks them all from the map's first frame, so they turn and
/// change graphic on the same one. The Longing Ribbon's map 103 draws a dancer
/// with forty of them, the size of the screen. With more on one screen than
/// slots, some would go on and the others stay: a figure half in one pose and
/// half in another. So none does. Any others, like The Way's flowers, each at
/// its own time, are as good some as all.
pub fn out_of_step(map: &Map) -> BTreeSet<(i32, i32)> {
    type Member = (i32, i32, i32, i32);
    let mut groups: BTreeMap<(&[i32], i32), Vec<Member>> = BTreeMap::new();
    for event in &map.events {
        for page in &event.pages {
            if page.move_type == MOVE_CUSTOM && page.route_repeat && lends(&page.route) {
                groups
                    .entry((&page.route, page.move_frequency))
                    .or_default()
                    .push((event.x, event.y, event.id, page.id));
            }
        }
    }
    let (w, h) = (SCREEN.0 as i32 / 16, SCREEN.1 as i32 / 16);
    let too_many = |group: &Vec<Member>| {
        group.iter().any(|&(left, ..)| {
            group.iter().any(|&(_, top, ..)| {
                let seen = group
                    .iter()
                    .filter(|&&(x, y, ..)| {
                        (left..left + w).contains(&x) && (top..top + h).contains(&y)
                    })
                    .map(|&(_, _, event, _)| event);
                seen.collect::<BTreeSet<i32>>().len() > ROUTE_SLOTS
            })
        })
    };
    groups
        .into_values()
        .filter(too_many)
        .flatten()
        .map(|(_, _, event, page)| (event, page))
        .collect()
}

/// Whether what a route's command carries is a sound that plays nothing.
pub fn silent(extras: &[Extra]) -> bool {
    extras.len() == 4 && crate::compile::AUDIO_OFF.contains(&extras[0].text())
}

/// Which pages of an event walk the same route by RPG_RT's measure: for
/// each page, a number its own route shares with the other pages of the
/// event whose routes have the same commands, from 1, or 0 for one no
/// other page shares —or no route of its own—.
///
/// It is `Game_Event::RefreshPage`'s `CompareMoveRouteCommandCodes` in
/// easyrpg-player: on a page change the route's place goes back to the
/// first command **unless** the old page's route and the new one's have
/// the same length and the same command codes, the parameters not
/// compared —a switch's number, a sound—, and then the event goes on
/// from where it was. The comment there says RPG_RT does it. Only the
/// pages that walk a route of their own, `MoveType_custom`, are numbered:
/// the others' commands are not walked, and the console gives them none.
/// The same codes compile to the same bytes but for the operands, since
/// [`own`] drops or keeps each command by its code, so the place in one
/// is the place in the other. The one it drops by its operand is a sound
/// that is `(OFF)`, so two routes that differ in which ones are do not
/// share. See `route_keep_note` in the runtime's
/// `event_pages.s`.
pub fn families(pages: &[Page]) -> Vec<u8> {
    let walks = |p: &Page| p.move_type == MOVE_CUSTOM && !p.route.is_empty();
    let silent = |p: &Page| -> Vec<bool> { p.route_operands.iter().map(|e| silent(e)).collect() };
    let same = |p: &Page, q: &Page| p.route == q.route && silent(p) == silent(q);
    let mut shared: Vec<&Page> = Vec::new();
    for (k, page) in pages.iter().enumerate() {
        if !walks(page) || shared.iter().any(|q| same(q, page)) {
            continue;
        }
        if pages[k + 1..].iter().any(|q| walks(q) && same(q, page)) {
            shared.push(page);
        }
    }
    pages
        .iter()
        .map(|p| {
            match shared.iter().position(|q| walks(p) && same(q, p)) {
                // A byte of the page table: past 255 families the rest start
                // over, as before.
                Some(k) if k < 255 => k as u8 + 1,
                _ => 0,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Event;

    /// [`own`] of a page whose route names no graphic.
    fn bare(page: &Page, indices: &Indices) -> Option<OwnRoute> {
        own(page, indices, |_, _| None)
    }

    #[test]
    fn what_a_route_can_make_its_event_show() {
        let of = |commands: &[i32]| poses(commands.iter().copied());
        const STEPS: u16 = POSES_STEPS;
        assert_eq!(of(&[]), 0);
        // A wait, the lock, the speed, the frequency, a switch, a sound and
        // walking through walls turn nobody.
        assert_eq!(of(&[23, 26, 27, 28, 29, 30, 31, 32, 33, 35, 36, 37]), 0);
        assert_eq!(of(&[1, 1]), 0b0010 | STEPS);
        assert_eq!(of(&[4]), 0b0011 | STEPS);
        assert_eq!(of(&[6]), 0b1100 | STEPS);
        // Turning is apart from walking, and after a 34 from before it.
        assert_eq!(of(&[12, 15]), 0b1001 << 4);
        assert_eq!(
            of(&[13, 34, 14, 1]),
            0b0010 << 4 | 0b0100 << 8 | 0b0010 | STEPS
        );
        // Where it faces, the hero and chance decide these.
        for command in 8..=11 {
            assert_eq!(of(&[command]), 0x0F | STEPS, "{command}");
        }
        for command in 16..=22 {
            assert_eq!(of(&[command]), 0xF0, "{command}");
        }
        // A jump on the spot only steps.
        assert_eq!(of(&[24, 25]), STEPS);
        // The pages that walk by a type.
        let by_type = |kind: i32| of(&[ROUTE_BY_TYPE + kind]);
        assert_eq!(by_type(2), 0b0101 | STEPS, "up and down");
        assert_eq!(by_type(3), 0b1010 | STEPS, "left and right");
        for kind in [1, 4, 5] {
            assert_eq!(by_type(kind), 0x0F | STEPS, "{kind}");
        }
    }

    #[test]
    fn a_route_carries_its_texts_inside_the_integers() {
        // 34 "Ab" 3, then a move up, and 35 "x" 100 128+1 0 with a
        // two-integer tempo.
        let params = [34, 2, 65, 98, 3, 0, 35, 1, 120, 100, 129, 0, 50];
        let out = decode(&params).ok().unwrap();
        assert_eq!(out[0], (34, vec![Extra::Text("Ab".into()), Extra::Int(3)]));
        assert_eq!(out[1], (0, vec![]));
        assert_eq!(
            out[2],
            (
                35,
                vec![
                    Extra::Text("x".into()),
                    Extra::Int(100),
                    Extra::Int(128),
                    Extra::Int(50)
                ]
            )
        );
        assert!(decode(&[34, 5, 65]).is_err());
    }

    /// ABL's map 37, event 18: two pages that walk ten steps left and back
    /// with the same codes are one family, whatever their parameters; a
    /// third with a step more is another, and one that walks by a type,
    /// whose commands are not walked, none.
    #[test]
    fn pages_with_the_same_route_codes_are_one_family() {
        let walk = vec![3, 3, 3, 1, 1, 1];
        let mut switched = spinning(MOVE_CUSTOM, vec![3, 32, 1]);
        switched.route_operands = vec![vec![Extra::Int(161)]];
        let mut other_switch = spinning(MOVE_CUSTOM, vec![3, 32, 1]);
        other_switch.route_operands = vec![vec![Extra::Int(225)]];
        let pages = [
            spinning(MOVE_CUSTOM, walk.clone()),
            spinning(MOVE_CUSTOM, walk.clone()),
            spinning(MOVE_CUSTOM, [walk.clone(), vec![3]].concat()),
            spinning(MOVE_RANDOM, walk.clone()),
            switched,
            other_switch,
        ];
        assert_eq!(families(&pages), [1, 1, 0, 0, 2, 2]);
        // Two sounds are one, whichever they are, but not one and none: that
        // one is not in the bytes, and the place in one is not the other's.
        let sound = |name: &str| {
            let mut page = spinning(MOVE_CUSTOM, vec![3, 35, 1]);
            page.route_operands = vec![knock(name)];
            page
        };
        assert_eq!(
            families(&[sound("Knock"), sound("Creak"), sound("(OFF)")]),
            [1, 1, 0]
        );
    }

    fn spinning(move_type: i32, route: Vec<i32>) -> Page {
        Page {
            trigger: 0,
            layer: 1,
            move_type,
            move_frequency: 3,
            move_speed: 3,
            animation_type: ANIM_SPIN,
            character_name: "Dancer".into(),
            character_index: 1,
            character_pattern: 2,
            commands: Vec::new(),
            route,
            route_operands: Vec::new(),
            route_repeat: true,
            route_skippable: false,
            condition: Default::default(),
            id: 1,
            translucent: false,
            overlap_forbidden: false,
        }
    }

    #[test]
    fn a_page_that_spins_walks_its_route_spinning() {
        // ABL's dancers, on map 127: a square, turning in place.
        let r = bare(
            &spinning(MOVE_CUSTOM, vec![3, 2, 1, 0]),
            &Indices::default(),
        )
        .unwrap();
        assert_eq!(r.commands, [3, 2, 1, 0]);
        assert!(r.spin);
        assert_eq!(r.pattern, Some(2));
        assert!(!r.fixed_direction);
    }

    #[test]
    fn a_still_page_that_spins_gets_an_empty_route_that_repeats() {
        // The console only animates an event with a route slot.
        let r = bare(&spinning(MOVE_STATIONARY, Vec::new()), &Indices::default()).unwrap();
        assert_eq!(r.commands, Vec::<i32>::new());
        assert!(r.repeats);
        assert!(r.spin);
    }

    #[test]
    fn a_page_that_walks_by_a_type_gets_its_one_command() {
        // ABL's Marcy, on map 70: horizontal, at frequency 8. The route it
        // carries is not walked: RM2k walks it only with the custom type.
        let mut marcy = spinning(3, vec![0, 1]);
        marcy.animation_type = 0;
        marcy.move_frequency = 8;
        let r = bare(&marcy, &Indices::default()).unwrap();
        assert_eq!(r.commands, [ROUTE_BY_TYPE + 3]);
        assert!(r.repeats);
        assert_eq!(r.frequency, 8);
        assert!(r.lends);
        assert!(!r.spin);
        for move_type in MOVE_RANDOM..=MOVE_AWAY {
            marcy.move_type = move_type;
            assert_eq!(
                bare(&marcy, &Indices::default()).unwrap().commands,
                [ROUTE_BY_TYPE + move_type]
            );
        }
        // Frequency 1 goes in, as Sunset over Imdahl's ravens: the ROM waits
        // 255 frames after each step and not 256. A route that low does not.
        marcy.move_frequency = 1;
        assert_eq!(bare(&marcy, &Indices::default()).unwrap().frequency, 1);
        marcy.move_frequency = 0;
        assert!(bare(&marcy, &Indices::default()).is_none());
    }

    #[test]
    fn an_own_route_looks_at_the_hero_and_does_not_go_forward_inside_a_jump() {
        // ABL's Agency guard, on map 105: toward, down, toward, up, toward,
        // repeating, at frequency 8 and speed 5.
        let mut guard = spinning(MOVE_CUSTOM, vec![9, 2, 9, 0, 9]);
        guard.animation_type = 0;
        guard.move_frequency = 8;
        guard.move_speed = 5;
        let r = bare(&guard, &Indices::default()).unwrap();
        assert_eq!(r.commands, [9, 2, 9, 0, 9]);
        assert_eq!(r.speed, 5);
        // The others that look at the hero, at the generator or at where it
        // faces walk too, and inside a jump all but forward.
        for command in [
            ROUTE_FACE_HERO,
            ROUTE_FACE_AWAY,
            ROUTE_TURN_RIGHT,
            ROUTE_FACE_RANDOM,
        ] {
            guard.route = vec![9, command];
            assert_eq!(
                bare(&guard, &Indices::default()).unwrap().commands,
                [9, command],
                "{command}"
            );
            guard.route = vec![ROUTE_JUMP_START, command, ROUTE_JUMP_END];
            assert!(
                bare(&guard, &Indices::default()).is_some(),
                "{command} in a jump"
            );
        }
        for command in [
            ROUTE_RANDOM,
            ROUTE_TOWARD_HERO,
            ROUTE_AWAY_HERO,
            ROUTE_FORWARD,
        ] {
            guard.route = vec![9, command];
            assert_eq!(
                bare(&guard, &Indices::default()).unwrap().commands,
                [9, command],
                "{command}"
            );
            guard.route = vec![ROUTE_JUMP_START, command, ROUTE_JUMP_END];
            let jumped = bare(&guard, &Indices::default()).map(|r| r.commands);
            let whole = (command != ROUTE_FORWARD).then(|| guard.route.clone());
            assert_eq!(jumped, whole, "{command} in a jump");
        }
    }

    #[test]
    fn an_own_route_turns_switches_with_their_number_after_the_code() {
        // Vampires Dawn's map 163, event 30, shortened: a switch past 255 on,
        // a step, and off again.
        let mut walker = spinning(MOVE_CUSTOM, vec![ROUTE_SWITCH_ON, 0, ROUTE_SWITCH_OFF]);
        walker.animation_type = 0;
        walker.route_operands = vec![vec![Extra::Int(806)]; 2];
        let indices = Indices::default();
        let r = bare(&walker, &indices).unwrap();
        assert_eq!(
            r.commands,
            [
                ROUTE_SWITCH_ON,
                806 & 0xFF,
                806 >> 8,
                0,
                ROUTE_SWITCH_OFF,
                806 & 0xFF,
                806 >> 8
            ]
        );
        // Inside a jump it is not run, as in RM2k, and its number is skipped.
        walker.route = vec![
            ROUTE_JUMP_START,
            ROUTE_SWITCH_ON,
            ROUTE_JUMP_END,
            ROUTE_SWITCH_OFF,
        ];
        walker.route_operands = vec![vec![Extra::Int(5)], vec![Extra::Int(6)]];
        assert_eq!(
            bare(&walker, &indices).unwrap().commands,
            [ROUTE_JUMP_START, ROUTE_JUMP_END, ROUTE_SWITCH_OFF, 6, 0]
        );
        // A switch past the game's table, or one without its number, leaves
        // the route out.
        walker.route = vec![ROUTE_SWITCH_ON];
        walker.route_operands = vec![vec![Extra::Int(indices.switch_top as i64 + 1)]];
        assert!(bare(&walker, &indices).is_none());
        walker.route_operands = vec![];
        assert!(bare(&walker, &indices).is_none());
    }

    #[test]
    fn an_own_route_changes_graphic_with_its_index_after_the_code() {
        // Sunset over Imdahl's map 56, event 5, shortened: a graphic, two
        // steps, a switch and another graphic.
        let graphic = |name: &str, k| vec![Extra::Text(name.into()), Extra::Int(k)];
        let mut walker = spinning(
            MOVE_CUSTOM,
            vec![
                ROUTE_CHANGE_GRAPHIC,
                1,
                1,
                ROUTE_SWITCH_ON,
                ROUTE_CHANGE_GRAPHIC,
            ],
        );
        walker.animation_type = 0;
        walker.route_operands = vec![graphic("ct", 0), vec![Extra::Int(64)], graphic("Crowd", 5)];
        let table = |_: i32, extras: &[Extra]| match (extras[0].text(), extras[1].int()) {
            ("ct", 0) => Some(3),
            ("Crowd", 5) => Some(34),
            _ => None,
        };
        let indices = Indices::default();
        let path = own(&walker, &indices, table).unwrap().commands;
        assert_eq!(path, [34, 3, 1, 1, 32, 64, 0, 34, 34]);
        // One the table has no room for is dropped, and the route walks on.
        walker.route_operands[2] = graphic("Crowd", 6);
        let path = own(&walker, &indices, table).unwrap().commands;
        assert_eq!(path, [34, 3, 1, 1, 32, 64, 0]);
        // Inside a jump RM2k runs none, and its operand is skipped.
        walker.route = vec![
            ROUTE_JUMP_START,
            ROUTE_CHANGE_GRAPHIC,
            ROUTE_JUMP_END,
            ROUTE_CHANGE_GRAPHIC,
        ];
        walker.route_operands = vec![graphic("ct", 0), graphic("Crowd", 5)];
        let path = own(&walker, &indices, table).unwrap().commands;
        assert_eq!(path, [ROUTE_JUMP_START, ROUTE_JUMP_END, 34, 34]);
    }

    /// What a 35 carries.
    fn knock(name: &str) -> Vec<Extra> {
        vec![
            Extra::Text(name.into()),
            Extra::Int(100),
            Extra::Int(100),
            Extra::Int(50),
        ]
    }

    #[test]
    fn a_route_that_stays_on_its_cell_lends_its_slot() {
        // The Way's map 3, event 3: a flower, repeating.
        let mut flower = spinning(MOVE_CUSTOM, vec![ROUTE_CHANGE_GRAPHIC, 23, 23, 12]);
        flower.animation_type = 0;
        flower.route_operands = vec![vec![Extra::Text("Flower".into()), Extra::Int(7)]];
        let lent = |page: &Page| {
            own(page, &Indices::default(), |_, _| Some(0))
                .unwrap()
                .lends
        };
        assert!(lent(&flower));
        flower.route_repeat = false;
        assert!(!lent(&flower), "it would start over");
        flower.route_repeat = true;
        for command in [0, ROUTE_FORWARD, 40, 36, 38] {
            flower.route = vec![ROUTE_CHANGE_GRAPHIC, 23, command];
            assert!(!lent(&flower), "{command}");
        }
        assert!(!lends(&[23, ROUTE_SWITCH_ON]) && !lends(&[23, ROUTE_SOUND]));
        assert!(!lends(&[ROUTE_CHANGE_GRAPHIC]));
    }

    #[test]
    fn routes_in_step_go_all_or_none() {
        let dancer = |k: i32, x: i32, route: &[i32]| Event {
            id: k,
            x,
            y: 3 + k % 5,
            pages: vec![Page {
                move_type: MOVE_CUSTOM,
                ..spinning(MOVE_CUSTOM, route.to_vec())
            }],
            starting: Some(0),
        };
        let dance: &[i32] = &[ROUTE_FACE_UP, 23, ROUTE_FACE_DOWN, 23];
        let of = |events: Vec<Event>| out_of_step(&Map { id: 1, events });
        let twelve = |x: i32| (0..12).map(move |k| dancer(k, x + k, dance));
        assert!(of(twelve(0).collect()).is_empty());
        // One more on the same screen, and none of the thirteen dances.
        let mut floor: Vec<Event> = twelve(0).collect();
        floor.push(dancer(12, 5, dance));
        assert_eq!(of(floor.clone()).len(), 13);
        // Out of their screen, or at another time, it is not with them.
        floor[12] = dancer(12, 60, dance);
        assert!(of(floor.clone()).is_empty());
        floor[12] = dancer(12, 5, &[ROUTE_FACE_UP, 23, 23]);
        assert!(of(floor).is_empty());
    }

    #[test]
    fn an_own_route_sounds_and_fades() {
        // The Longing Ribbon's map 33, event 1: a sound, a jump on the spot.
        let mut walker = spinning(
            MOVE_CUSTOM,
            vec![
                ROUTE_SOUND,
                40,
                ROUTE_JUMP_START,
                ROUTE_SOUND,
                40,
                ROUTE_JUMP_END,
                41,
            ],
        );
        walker.animation_type = 0;
        walker.route_operands = vec![knock("Jump"), knock("Jump")];
        let indices = Indices::default();
        let path = |page: &Page, k: Option<usize>| {
            let route = own(page, &indices, |command, extras| {
                assert_eq!((command, extras), (ROUTE_SOUND, knock("Jump").as_slice()));
                k
            });
            route.unwrap().commands
        };
        assert_eq!(path(&walker, Some(300)), [35, 44, 1, 40, 24, 25, 41]);
        // One that does not sound is left out, and the rest walked.
        assert_eq!(path(&walker, None), [40, 24, 25, 41]);
        // And so are all of them where the route would be past a byte.
        walker.route = [vec![1; 253], vec![ROUTE_SOUND]].concat();
        walker.route_operands = vec![knock("Jump")];
        assert_eq!(path(&walker, Some(0)), [1; 253]);
        walker.route = [vec![1; 252], vec![ROUTE_SOUND]].concat();
        assert_eq!(path(&walker, Some(0)).len(), 255);
    }

    #[test]
    fn an_own_route_goes_down_to_the_lowest_frequency() {
        // Ib's map 63, event 63, Mary looking for a way out, shortened: from
        // 8 down to 1, a turn that keeps her looking at the wall, and back
        // up.
        let mut route = vec![0];
        route.extend([ROUTE_FREQ_DOWN; 7]);
        route.push(ROUTE_FACE_UP);
        route.extend([ROUTE_FREQ_UP; 7]);
        let mut walker = spinning(MOVE_CUSTOM, route.clone());
        walker.animation_type = 0;
        walker.route_repeat = true;
        assert_eq!(bare(&walker, &Indices::default()).unwrap().commands, route);
        walker.move_frequency = 1;
        assert!(bare(&walker, &Indices::default()).is_some());
    }

    #[test]
    fn a_repeating_route_goes_all_the_way_down() {
        assert_eq!(min_frequency(8, &[31, 31], false), 6);
        assert_eq!(min_frequency(8, &[31, 31, 30], true), 1);
    }

    #[test]
    fn a_compiled_path_s_operands_are_not_commands() {
        // A sound whose index's low byte is 34, switch 34 on and off, a
        // step up, graphic 34, and a graphic cut short at the end.
        let path = [35, 34, 1, 32, 34, 0, 33, 34, 4, 0, 34, 34, 34];
        let commands: Vec<(i32, &[u8])> = path_commands(&path).collect();
        let expected: Vec<(i32, &[u8])> = vec![
            (35, &[34, 1]),
            (32, &[34, 0]),
            (33, &[34, 4]),
            (0, &[]),
            (34, &[34]),
            (34, &[]),
        ];
        assert_eq!(commands, expected);
    }
}
