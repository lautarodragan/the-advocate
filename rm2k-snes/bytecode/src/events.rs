//! The event bytecode: one entry per opcode, its number and its layout.
//!
//! This file is the source of truth for both ends of the contract —the
//! compiler that emits the bytes, `rm2k-snes-events`, and the interpreter
//! that reads them, the runtime's `run_code`— and it is owned by neither.
//! The grammar is `bytecode!`'s, in `lib.rs`.
//!
//! The runtime also gets the dispatch table from here, so the numbers run
//! from 0 with no gaps, and this does not compile otherwise: a new opcode is
//! its entry here and its `.proc op_x` in the runtime, and the dispatch is
//! not touched. If one is taken out, the gap is closed —renumbering, or
//! giving its number to the next one added—.
//!
//! Adding a feature RM2k does not have is adding opcodes here, not declaring
//! another bytecode: this is the runtime's format, not RM2k's.

bytecode! {
    "event";
    OP_DONE = 0x00 ();

    OP_SWITCH = 0x01 (id: word, value: byte);

    /// `tail` is how many bytes the page has after the jump when they are
    /// a short straight run that ends it —a `ShowScreen` and the page's
    /// end are three—, or 0: the load copies those few bytes alone instead
    /// of decompressing the whole bytecode of the map being left to go on
    /// with them. The compiler works it out over the finished page: see
    /// `teleport_tails` in rm2k-snes-events, and `code_carry_before` in the
    /// runtime's `decompress.s`.
    OP_TELEPORT = 0x02 (map: word, x: word, y: word, tail: byte);

    OP_DELAY = 0x03 (frames: word);

    OP_TINT = 0x04 (red: byte, green: byte, blue: byte, saturation: byte, frames: word);

    OP_PARTY = 0x05 (operation: byte, actor: byte);

    /// A forced `MoveEvent`: whom, the frequency —with [`ROUTE_REPEATS`] in
    /// its top bit when the route repeats— and the commands. See
    /// `compile_route` in the event compiler and `op_route` in the
    /// runtime's `interpreter_movement.s`.
    OP_ROUTE = 0x06 (target: byte, frequency: byte, length: count byte)
        repeated commands (order: byte);

    OP_MESSAGE = 0x07 (offset: word);

    OP_WAIT_ROUTES = 0x08 ();

    OP_FLASH = 0x09 (
        target: byte, red: byte, green: byte, blue: byte, power: byte,
        frames: byte,
    );

    OP_TIMER = 0x0A (operation: byte, seconds: word, visible: byte);

    /// `PlayBGM`: the song, and how loud and how fast, already in the console's
    /// units. `volume` is RM2k's as a gain, in 128ths —128 is the song as
    /// written—, and `balance` RM2k's as it comes, 0 to 100; `step` is
    /// how much of a music frame each video frame advances, in 256ths —256 is
    /// RM2k's tempo 100—. `fade` is the fade-in: how much the song's level goes
    /// up per frame, in 65536ths, as `OP_FADE_BGM`'s step goes down; zero starts
    /// it at its level.
    OP_BGM = 0x0B (track: byte, volume: byte, balance: byte, step: word, fade: word);

    OP_PLACE = 0x0C (target: byte, x: word, y: word);

    OP_SWAP = 0x0D (first: byte, second: byte);

    OP_SHAKE = 0x0E (power: byte, speed: byte, frames: word);

    OP_FLASH_SCREEN = 0x0F (
        red: byte, green: byte, blue: byte, power: byte, frames: word,
    );

    OP_FADE_BGM = 0x10 (step: word);

    OP_PAN = 0x11 (
        operation: byte, dx: signed word, dy: signed word, step: byte,
        wait: byte,
    );

    OP_IF = 0x12 (kind: byte, operand: word, polarity: byte, destination: word);

    OP_GOTO = 0x13 (destination: word);

    OP_CHOICE = 0x14 (length: count byte, on_cancel: byte)
        repeated options (window: word, destination: word);

    OP_GOLD = 0x15 (sign: byte, amount: long);

    OP_SAVE = 0x16 ();

    /// A variable's slot is a **word** wherever an opcode carries one: a game
    /// names as many variables as it likes —Vampires Dawn six hundred—, and
    /// until 2026-12-07 the byte left every page that named one past the
    /// 256th out. See `variables` in the event compiler's indices.
    OP_VAR = 0x17 (slot: word, operation: byte, kind: byte, a: word, b: word);

    OP_IF_VAR = 0x18 (
        slot: word, kind: byte, comparison: byte, value: word,
        destination: word,
    );

    OP_ITEM = 0x19 (item: word, delta: signed byte);

    OP_ACCESS = 0x1A (bit: byte, allowed: byte);

    OP_SHOP = 0x1B (kind: byte, layout: byte, length: count byte)
        repeated goods (item: word);

    OP_WEATHER = 0x1C (kind: byte, power: byte);

    OP_SOUND = 0x1D (index: word);

    OP_ANIMATION = 0x1E (animation: byte, target: byte, length: count byte)
        repeated frames (
            cell: byte, x: byte, y: byte, palette: byte, tiles: byte, flip: byte,
            sound: byte, spare: byte,
        );

    /// The three picture ones act on a `slot` the interpreter keeps a picture in.
    /// `OP_PICTURE` puts up `image` —an entry of the loaded map's picture table—
    /// centred at (`x`, `y`): RM2k's screen pixels, or, with bit 0 of `mode`,
    /// two variable slots. Bit 1 of `mode` is "it goes with the
    /// map". The tone is RM2k's, 100 neutral, and `transparency` its percentage.
    OP_PICTURE = 0x1F (
        slot: byte, image: byte, mode: byte, x: signed word, y: signed word,
        red: byte, green: byte, blue: byte, transparency: byte,
    );

    /// `OP_PICTURE_MOVE` goes to that tone and transparency in `frames`, and
    /// its centre to (`x`, `y`) —variable slots with bit 0 of `mode`, as
    /// `OP_PICTURE`'s—. Bits 3 to 5 of `mode` are how many frames it lets go
    /// by between two steps, and then `frames` are the steps.
    OP_PICTURE_MOVE = 0x20 (
        slot: byte, red: byte, green: byte, blue: byte, transparency: byte,
        frames: byte, mode: byte, x: signed word, y: signed word,
    );

    OP_PICTURE_ERASE = 0x21 (slot: byte);

    /// `on_abort` is where a battle a troop page ended with `TerminateBattle`
    /// goes on: past the handlers, as EasyRPG's `BattleResult::Abort`. The
    /// four go in the order of `BA_RESULT`'s values, which index them.
    OP_BATTLE = 0x22 (
        troop: word, on_win: word, on_escape: word, on_lose: word,
        on_abort: word,
    );

    OP_STOP_ROUTES = 0x23 ();

    /// `ConditionalBranch` on an actor with two operands: `subkind` is
    /// RM2k's —1 the name, 2 the level, 3 the HP, 4 a skill, 5 an equipped
    /// item, 6 a condition—, and `data` the HP, the skill's slot, the item or
    /// the condition; for the level, the threshold and the actor's starting
    /// level, a byte each. For the name, `actor` is the place among the
    /// renamed ones and `data` the two names it can be, as `OP_CHANGE_NAME`
    /// numbers them: see `name_branch` in the compiler.
    OP_IF_ACTOR = 0x24 (
        subkind: byte, actor: byte, data: word, destination: word,
    );

    OP_ACTOR_SPRITE = 0x25 (actor: byte, graphic: byte);

    OP_KEY = 0x26 (slot: word, flags: byte);

    OP_PLACE_VAR = 0x27 (target: byte, x_slot: word, y_slot: word);

    OP_HEAL = 0x28 (actor: byte, amount: word);

    OP_TILE_SUB = 0x29 (pairs: count byte)
        repeated substitutions (old_cell: word, new_cell: word);

    OP_TERRAIN = 0x2A (mode: byte, x: word, y: word, slot: word);

    OP_EQUIPMENT = 0x2B (actor: byte, slot: byte);

    OP_SKILL = 0x2C (pair: word, learn: byte);

    OP_GAME_OVER = 0x2D ();

    OP_TRANSITION = 0x2E (which: byte, kind: byte);

    OP_LOCATION = 0x2F (mode: byte, map_slot: word, x_slot: word, y_slot: word);

    OP_MEMORIZED_BGM = 0x30 (play: byte);

    /// Two `OP_VAR` that copy a character's cell into two variables, followed by
    /// two nested `OP_IF_VAR` that compare two variables for equality: the same
    /// four instructions, in one. Variables go as their byte offset (slot times
    /// two), so the interpreter indexes with them as they come; the two writes
    /// also carry which coordinate and the refresh bit in their top bits.
    /// `else_a` and `else_b` are where each condition goes when it fails.
    OP_CELL_TEST = 0x31 (
        target: byte, first: word, second: word, left_a: word, right_a: word,
        else_a: word, left_b: word, right_b: word, else_b: word,
    );

    /// `ChangeEncounterSteps`: the new `1 / steps` in 1/65536 (0 turns random
    /// encounters off) and the accumulated rate at which each row of the
    /// encounter table is crossed, rows 1 to 7, computed from the same steps.
    /// `pad` fills the eight words of a threshold record, so the interpreter
    /// copies it whole.
    OP_ENCOUNTER_STEPS = 0x32 (
        base: word, row_1: word, row_2: word, row_3: word, row_4: word,
        row_5: word, row_6: word, row_7: word, pad: word,
    );

    /// `ShowHiddenMonster`, the battle-only command: the troop member at that
    /// index (0-based, in the order of the troop) stops being hidden. It only runs
    /// in a troop page, inside a battle.
    OP_SHOW_ENEMY = 0x33 (member: byte);

    /// `ReturntoTitleScreen`: back to the title, with no Game Over screen. Like
    /// `OP_GAME_OVER`, it waits while a message is open.
    OP_RETURN_TO_TITLE = 0x34 ();

    /// A counter: a common event the project declares as the display of a
    /// variable, in two digit pictures, called with `CallEvent`. Instead of its
    /// body, this: show the variable's value **now**, clamped to 0..99 and with no
    /// leading zero, in the timer's glyphs, with the tens' top-left corner at
    /// (`x`, `y`) of the console's screen and the ones eight pixels to its right.
    /// It stays until the map changes. `slot` is the variable's.
    OP_COUNTER = 0x35 (slot: word, x: byte, y: byte);

    /// What `OP_HEAL` does not do to an actor —0 the whole party—: the `ChangeHP`
    /// that subtracts or reads a variable, `ChangeSP`, and the `ChangeCondition`
    /// that removes the death state. `what` carries bits: the SP and not the HP
    /// ($01), getting a fallen one up with 1 HP and nothing else ($02), `amount`
    /// as a variable's slot ($20), a loss of HP that can kill ($40), and
    /// subtracting ($80).
    OP_ACTOR = 0x36 (actor: byte, what: byte, amount: word);

    /// `ChangeMonsterHP` and `ChangeMonsterMP`: the enemy at `member` of the troop
    /// —from 0, in troop order— gains or loses `amount`. `what` is 0 for the HP and
    /// 1 for the SP, and bit 7 on top lets a loss of HP kill. It only runs in a
    /// troop page, inside a battle.
    OP_ENEMY = 0x37 (member: byte, what: byte, amount: signed word);

    /// `InputNumber`, together with the `ShowMessage` right before it: the box
    /// `window` opens with its lines and, on the line below them, `digits` digits
    /// the player changes one at a time. A writes the number to the variable at
    /// `slot`, and the page goes on. An `InputNumber` on its own is the same with
    /// a box of no lines: the digits go on the first.
    ///
    /// `high` is the slot of the variable's high word when it is a wide one
    /// —see `OP_IF_WIDE`—, and the number goes whole into the two; otherwise it
    /// is `slot` again, and the number goes saturated at 65535, as the
    /// variables are sixteen bits.
    OP_NUMBER = 0x38 (slot: word, digits: byte, high: word, window: word);

    /// `ChangeSystemBGM` for the battle (`slot` 0) and the victory (1): the song
    /// the next battle plays instead of the database's, with its level, in
    /// `OP_BGM`'s units.
    OP_SYSTEM_BGM = 0x39 (
        slot: byte, track: byte, left: byte, right: byte, step: word, fade: word,
    );

    /// Numbers held for opcodes that other branches are adding at the same time:
    /// the dispatch table cannot have gaps, so until those land each one is here
    /// and ends the page like an unknown number would. Whoever brings the real
    /// opcode replaces its entry.
    OP_RESERVED_3A = 0x3A ();

    /// `ShowInn`'s staging, RM2k's `Scene_Map::CallInn`, in three phases the
    /// page puts around the fade and the heal: 0 notes the song playing and
    /// its level, apart from `MemorizeBGM`'s; 1 freezes the world until the
    /// song playing —the System's inn music— has come round once, or ten
    /// seconds, and stops it; 2 puts the noted song back from the top. And
    /// two more the page puts before the greeting of an inn with a price: 3
    /// opens the gold window with the boxes that follow and greys the
    /// choice's "Yes", and 4, which a gold branch reaches only with the price
    /// paid for, takes the grey off. See `compile_inn` in rm2k-snes-events,
    /// `inn_tick` in the runtime's `inn.s` and its gold_window.s.
    OP_INN = 0x3B (phase: byte);

    OP_RESERVED_3C = 0x3C ();

    /// The big pictures, the ones the cartridge carries as a background layer
    /// instead of in the sprites: `image` is an entry of `big_table`, which is the
    /// cartridge's and not a map's. Showing one takes the screen off a moment to
    /// put BG1 in mode 1 with the picture; its place is in the layer, so it has no
    /// position. The tone is RM2k's, 100 neutral; `transparency` darkens it, since
    /// there is only black under it; `saturation` is RM2k's, 100 neutral; `wave`
    /// is the strength of RM2k's wave effect, 0 for none. `number` is the
    /// picture's number in RM2k, 1 to 127: the console remembers the one
    /// under the one shown —one level— and shows it again when the top one
    /// goes. `OP_PICTURE_ERASE` with slot $80 plus the number takes it down.
    /// `x` is the centre's on RM2k's screen, where it is shown: the console
    /// scrolls the layer sideways from where the conversion drew it.
    OP_BIG_SHOW = 0x3D (
        number: byte, image: word, red: byte, green: byte, blue: byte,
        transparency: byte, saturation: byte, wave: byte, x: signed word,
    );

    /// And its `MovePicture`: the tone, the transparency, the centre's `x` and
    /// `y` on RM2k's screen —they scroll the layer, sideways and up or down—
    /// and the wave's strength it goes to in `frames`, and the saturation it
    /// takes at once. Of picture `number`: one under the one shown takes that
    /// tone at once, unseen. `frames` is a word: past 255 the ramp steps
    /// every second frame, up to 510.
    OP_BIG_MOVE = 0x3E (
        number: byte, red: byte, green: byte, blue: byte, transparency: byte, frames: word,
        x: signed word, y: signed word, wave: byte, saturation: byte,
    );

    /// `CallEvent` inside a shared common event body: the body `body` —its index
    /// among the cartridge's shared bodies— runs, and when it ends the page goes
    /// on after this. The interpreter keeps where it was on a short stack; a call
    /// with the stack full is skipped.
    OP_CALL = 0x3F (body: byte);

    /// The end of a shared body: back to whoever called it or, if nobody did
    /// —an automatic common event—, the end of the page. Since 2026-10-15
    /// `OP_DONE` does the same, because a called page ends in it: the two are
    /// one handler in the runtime, and this one stays for the bodies that
    /// end in it.
    OP_RETURN = 0x40 ();

    /// `MessageOptions`: how and where the message window is drawn from now
    /// on, in one byte the console keeps in the save —`FAR_MSG_OPTIONS`—. The
    /// position in bits 0 and 1 (0 top, 1 middle, 2 bottom); bit 2 without
    /// the frame and the background; bit 3 that the window moves out of the
    /// hero's way; bit 4 that the events go on moving while a page runs.
    OP_MESSAGE_OPTIONS = 0x41 (options: byte);

    /// `ChangeExp` and `ChangeLevel`: actor `actor` —0 the whole party—
    /// gains or loses `amount` of experience or of levels, as
    /// `Game_Actor::ChangeExp` and `ChangeLevel` do it, with the skills the
    /// levels it goes through teach. `what` carries bits: levels and not
    /// experience ($01), note the level-up message for `OP_LEVEL_PAGE`
    /// ($02), `amount`'s low word as a variable's slot ($20), and
    /// subtracting ($80). See `exp_change` in the runtime's `level.s`.
    OP_EXP = 0x42 (actor: byte, what: byte, amount: long);

    /// A big picture's `MovePicture` that zooms: `OP_BIG_MOVE`'s operands and
    /// the size it goes to in the same `frames`, in percent of the size it was
    /// shown at —0 is gone—. It is only emitted for a picture the cartridge
    /// carries with a mode 7 texture: the console shows it still in mode 1 and
    /// zooms it in mode 7. See `big_picture.s` in the runtime.
    OP_BIG_ZOOM = 0x43 (
        number: byte, red: byte, green: byte, blue: byte, transparency: byte, frames: word,
        x: signed word, y: signed word, wave: byte, saturation: byte, size: byte,
    );

    /// The level-up message of the `OP_EXP` right before it, one page at a
    /// time: "<name> <level> <n><level_up>" for each actor that went up and
    /// a line for each skill it did not know, four lines a page and a new
    /// page for each actor, which is RM2k's `PendingMessage`. It opens each
    /// page in the map's window and stays on itself until none is left;
    /// with none, the page goes on. See `level_page` in `level.s`.
    OP_LEVEL_PAGE = 0x44 ();

    /// A custom menu, `menu` by its order in the project's `[menus]`: the
    /// engine's screen, which blocks inside the page like the save screen
    /// and costs no tick, and the map back when it closes. It is what the
    /// common event the menu replaces compiles to —`replaces_common`—, so an
    /// item or a page that turned that common event on opens the menu. See
    /// `custom_menu.s` in the runtime.
    OP_MENU_OPEN = 0x45 (menu: byte);

    /// `ChangePBG`: how the map's panorama loops —bit 0 across, bit 1
    /// down— and how far it moves on its own each frame on each axis, in
    /// 1/32 px; and `image`, the picture it swaps in, by its place in the
    /// map's `pano_table` records, or $FF to keep the one there is. Bit 2 of
    /// `loops` says the page jumped to the map it asks this of. See
    /// `op_panorama` in `interpreter_map.s` and `pano_change` in `pano.s`.
    OP_PANORAMA = 0x46 (loops: byte, across: word, down: word, image: byte);

    /// `ConditionalBranch` by a character's direction (case 6): `target` is
    /// 0 for the hero and an event's index plus one —as in `OP_ROUTE`—, and
    /// `direction` is RM2k's facing, 0 up, 1 right, 2 down, 3 left. Like
    /// `OP_IF_ACTOR` it has no polarity: the branch below is the `else`.
    OP_IF_FACING = 0x47 (target: byte, direction: byte, destination: word);

    /// `PlayerVisibility`: whether the hero's sprite is drawn. He stays where he
    /// is, and keeps blocking and triggering: only the drawing goes. The state
    /// outlives the map and travels in the save, as RM2k's does.
    OP_HERO_VISIBLE = 0x48 (visible: byte);

    /// `EraseEvent`: event `target` —its index plus one, as in `OP_ROUTE`—
    /// is out until the map is loaded again: it is not drawn, it does not
    /// block and nothing fires it. A parallel page that runs it ends there;
    /// a foreground one goes on, as in RM2k. See `op_erase_event` in the
    /// runtime's `interpreter_movement.s`.
    OP_ERASE_EVENT = 0x49 (target: byte);

    /// `EraseScreen`: the screen down to black and left there, with the game
    /// frozen while it goes, as RM2k does. `transition` is what the ROM does
    /// —the fade, the mosaic or the cut, `ChangeScreenTransitions`' values—
    /// or $FF for the teleport's erase. Over a screen already erased it does
    /// nothing. See `screen_erase` in the runtime's `teleport_transition.s`.
    OP_ERASE_SCREEN = 0x4A (transition: byte);

    /// `ShowScreen`: the screen an `OP_ERASE_SCREEN` left black, back up;
    /// $FF for the teleport's show. Over a screen that is not erased it does
    /// nothing. See `screen_show` in `teleport_transition.s`.
    OP_SHOW_SCREEN = 0x4B (transition: byte);

    /// `TerminateBattle`, from a troop page: the page ends and so does the
    /// battle, with no victory —no experience, no gold, no screen— and
    /// `BA_ABORT` as its result, which `OP_BATTLE` sends to `on_abort`. On a
    /// map it does nothing, as in RM2k. See `op_battle_abort` in the
    /// runtime's `battle_troop.s`.
    OP_BATTLE_ABORT = 0x4C ();

    /// `ChangeSystemGraphics`: the message window is drawn with System
    /// `system` from here on, an index into the cartridge's Systems —0 the
    /// one it starts with—. It lasts, and travels in the save. See
    /// `op_change_system` in the runtime's `window_system.s`.
    /// With its top bit it is no System but the frame a game draws around
    /// its messages with pictures, or none: see `change_system` in the
    /// event compiler.
    OP_CHANGE_SYSTEM = 0x4D (system: byte);

    /// `ChangeMonsterCondition`, from a troop page: the enemy at `place` of
    /// the troop gets —`remove` at 0— or loses condition `state`, by its
    /// LDB number, as `Game_Battler::AddState` and `RemoveState` do in
    /// battle. Adding the dead one (1) kills it. See `ba_st_change` in the
    /// runtime's `battle_states.s`.
    OP_MONSTER_STATE = 0x4E (place: byte, remove: byte, state: byte);

    /// `ChangeItems` with the item or the amount in a variable: what `OP_ITEM`
    /// does, read at run time. `how` carries bits: subtracting ($01), `item`
    /// as a variable's slot ($02) and `amount` as a variable's slot ($04);
    /// without them each is the constant, the item by its LDB number. As
    /// `CommandChangeItems`, a value below zero does nothing, and an item out
    /// of the inventory neither. See `item_by_variable` in the runtime's
    /// `items_by_variable.s`.
    OP_ITEM_VAR = 0x4F (how: byte, item: word, amount: word);

    /// `CallEvent` to a page of a map event: the page whose index in the
    /// loaded map's page table is `page` runs —its own bytes, the ones the
    /// table points at for the page itself—, and when its `OP_DONE` comes the
    /// caller goes on after this. The interpreter keeps where it was on the
    /// same stack as `OP_CALL`'s, `CALL_LEVELS` deep; a call with the stack
    /// full, or to a page with no code, is skipped. Until 2026-10-15 the
    /// called page was pasted into the caller, and Frozen World's battle
    /// screen, a chain of such calls, came to four megabytes of bytecode.
    OP_CALL_PAGE = 0x50 (page: word);

    /// RPG Maker 2003's `ForceFlee` for the party, from a troop page: the
    /// page ends here and the battle with it, as an escape that cannot fail
    /// —EasyRPG's `force_flee_enabled`, which `Scene_Battle::TryEscape`
    /// honours before the dice—: the fled message, the escape sound, and the
    /// encounter's escape handler. `ba_page_step` sees it when the stretch
    /// comes back, like `OP_BATTLE_ABORT`; on a map it does nothing. See
    /// `op_battle_flee` in the runtime's `interpreter_shop_and_battle.s`.
    OP_BATTLE_FLEE = 0x51 ();

    /// Held for opcodes other branches are adding: they end the page until
    /// they land.
    OP_RESERVED_52 = 0x52 ();

    /// `Transaction` and `NoTransaction`, an `OpenShop`'s branches: the page
    /// goes to `destination` if the last shop closed with nothing bought or
    /// sold, and on with the next opcode if something was —easyrpg's
    /// `did_transaction`, which picks the sub-index the two branches look
    /// at—. The compiler emits it where the `Transaction` is, with the
    /// destination at the `NoTransaction`'s body. See `if_traded` in the
    /// runtime's `shop.s`.
    OP_IF_TRADED = 0x53 (destination: word);

    /// `ChangeHeroName`: the actor at `place` among the ones some
    /// `ChangeHeroName` of the game renames carries rename `name` of the
    /// game's from here on, counted from one; zero would be the database's
    /// name. It lasts, and travels in the save. Every screen that draws an
    /// actor's name, and the `\N[n]` of a message, asks `actor_name_txt`. See
    /// `op_change_name` in the runtime's `actor_names.s`.
    OP_CHANGE_NAME = 0x54 (place: byte, name: byte);

    /// `ChangeFaceGraphic`: from the next box on, the message window draws
    /// face `face` of the cartridge's —its place in `message_face_ptr`,
    /// $FFFF for none— on the left or, with `right` at 1, on the right. It
    /// lasts, as `Game_System`'s face does, until the next one. A mirrored
    /// face is a face of its own: the converter emits it flipped. See
    /// `face_change` in the runtime's `message_face.s`.
    OP_FACE = 0x55 (face: word, right: byte);

    /// RPG Maker 2003's `Teleport` with a facing, its fourth parameter: the
    /// same jump as `OP_TELEPORT`, and the hero faces `direction` —0 up, 1
    /// right, 2 down, 3 left— from the black frame the map changes in, as
    /// `Game_Player::PerformTeleport` does after the erase. A `Teleport` that
    /// keeps the facing is `OP_TELEPORT`: an RM2k game never asks for this,
    /// and a cartridge where no `Teleport` does assembles none of it —the
    /// opcode ends the page there, and only its entry in the dispatch is
    /// left—. See `op_teleport_facing` in the runtime's
    /// `interpreter_teleport.s`.
    OP_TELEPORT_FACING = 0x56 (direction: byte, map: word, x: word, y: word, tail: byte);

    /// A `ShowMessage` and the `ShowChoice` after it in one box, as RPG_RT
    /// does when the options fit under the message's lines: the question's
    /// box is typed, and when it is done the options go on the lines below
    /// its `lines`, the cursor on them at once, with no A in between. The
    /// rest is `OP_CHOICE`'s as is. See `op_ask` in the runtime's
    /// `interpreter_message.s`.
    OP_ASK = 0x57 (
        question: word, lines: byte, length: count byte, on_cancel: byte,
    )
        repeated options (window: word, destination: word);

    /// `ConditionalBranch` on a **wide** variable against a constant: its low
    /// word in `low` and its high word in `high`, two slots, compared as a
    /// signed 32-bit number with `value`, which is 24 and goes sign-extended
    /// —RM2k's constants reach 9,999,999, and a game that compares with one
    /// past 8,388,607 does not compile—; `comparison` is RM2k's —`==` `>=`
    /// `<=` `>` `<` `!=`— and the cursor goes to `destination` when it does
    /// not hold, as `OP_IF_VAR`. A variable is wide when the game compares
    /// it with a number sixteen bits do not hold and does nothing with it
    /// but an `InputNumber` and branches like this: Desert Nightmare's
    /// safes. See `wide` in the event compiler's indices, and `op_if_wide`
    /// in the runtime's `interpreter_conditions.s`.
    OP_IF_WIDE = 0x58 (
        low: word, high: word, comparison: byte, value: signed long,
        destination: word,
    );

    /// RPG Maker 2000 PLUS's `ShowWindow`, a `Comment` that starts with
    /// `@window`: window `slot` up —its place among the game's window ids,
    /// lowest first, which is also the order they are drawn in—, at cell
    /// `x`, `y` of the console's screen and `w` by `h` cells, framed from
    /// the System or, with `style` 1, only its background. Each line of text
    /// is a box of the `messages` block, `box`, and takes `cells` cells of
    /// the window's text tiles, two rows of them, after the lines before it
    /// from `tiles` on: an id's tiles are the most one window of that id
    /// takes, so a window shown again
    /// with other text lands on the same tiles. A window up again replaces
    /// what it showed. `cursor` is the slot of the variable whose value is
    /// the line the System's cursor is on, counting from 1, in a list, and
    /// `WINDOW_NO_CURSOR` in a window that is not one. See `op_window` in
    /// the runtime's `show_window.s`.
    OP_WINDOW = 0x59 (
        slot: byte, x: byte, y: byte, w: byte, h: byte, style: byte,
        cursor: word, tiles: byte, length: count byte,
    )
        repeated lines (box: word, cells: byte);

    /// Window `slot` down, and the layer above back where it was.
    OP_WINDOW_ERASE = 0x5A (slot: byte);

    /// The windows of the slots under `slots` are covered by a big picture
    /// —up, but not drawn— until the next `OP_WINDOW_COVER`; 0 uncovers
    /// them. After a big picture's show or erase: see `window_cover` in the
    /// events compiler.
    OP_WINDOW_COVER = 0x5B (slots: byte);

    /// `ChangeMapTileset`: the map is drawn and walked with its own ChipSet
    /// —variant 0— or with the variant numbered here, one of those the
    /// converter made of the map over the same grid. Asking for the one it
    /// already has does nothing. See `tileset_change` in the runtime's
    /// `tileset.s`.
    OP_CHANGE_TILESET = 0x5C (variant: byte);

    /// A veil: a translucent picture over the whole screen, drawn as BG2 and
    /// blended with the map by the console's colour math —see
    /// `runtime/veil.s`—. `kind` is `VEIL_SHOW`, `VEIL_MOVE` or `VEIL_ERASE`;
    /// `x` and `y` are BG2's scroll the veil is at, or goes to in `frames`;
    /// an erase ignores them. With [`VEIL_UNSEEN`] in the kind, a show or a
    /// move leaves it up and not seen —RM2k's transparency 100—, and without
    /// it seen, at half; a move from one to the other changes halfway. The
    /// converter decides which picture is a map's veil: see `veil_for_map`
    /// in rm2k-snes-convert.
    OP_VEIL = 0x5D (kind: byte, x: signed word, y: signed word, frames: word);

    /// `ChangeParameters`: one of the six base parameters of `actor` —0 the
    /// whole party— goes up or down by `amount`, or by the variable whose
    /// slot it is. `what` is the parameter in its low three bits, with
    /// `CommandChangeParameters`' numbers —0 maximum HP to 5 agility—, $20
    /// for the variable and $80 for subtracting. See `param_change` in the
    /// runtime's `medicine.s`.
    OP_PARAMETERS = 0x5E (actor: byte, what: byte, amount: word);

    /// `ChangeActorFace`: the actor at `place` among the ones some
    /// `ChangeActorFace` of the game changes carries face `face` of the
    /// game's from here on, counted from one; zero would be the database's.
    /// It lasts, and travels in the save. The menu and the slot screen ask
    /// `actor_face_now` and `actor_face_saved` which face to show; a
    /// cartridge where no `ChangeActorFace` does assembles none of it. See
    /// `change_face` in the runtime's `actor_faces.s`.
    OP_ACTOR_FACE = 0x5F (place: byte, face: byte);

    /// `ErasePicture` of a common event's small picture: `slot` taken down
    /// if what it shows is a picture of common set `set`, and left alone if
    /// it is the map's own or another set's. A number is the whole game's
    /// in RM2k, and each set counts its slots of its own, so a body names a
    /// number once for each set that shows it. See `picc_erase_set` in the
    /// runtime's `picture_common.s`.
    OP_PICTURE_ERASE_SET = 0x60 (slot: byte, set: byte);

    /// `ChangeEquipment` that puts a shield on an actor with one weapon, or
    /// a weapon on an actor with two: `item` is `ACT_EQUIP`'s, the item with
    /// its slot on top, and what RM2k's two-handed business does with it
    /// depends on what the actor holds, which only the ROM knows. See
    /// `equipment_hands` in the runtime's `equipment_from_events.s`.
    OP_EQUIP_HANDS = 0x61 (actor: byte, item: word);

    /// `ControlSwitches` over a range, `first` to `last`, on (1) or off (0):
    /// one opcode however many, where there was an `OP_SWITCH` per switch.
    /// See `op_switch_range` in the runtime.
    OP_SWITCH_RANGE = 0x62 (first: word, last: word, value: byte);

    /// `ControlVars` over a range: the last slot, and then an `OP_VAR`'s
    /// operands with the first one's. The range's slots are consecutive.
    /// See `op_var_range` in the runtime.
    OP_VAR_RANGE = 0x63 (last: word, slot: word, operation: byte, kind: byte, a: word, b: word);

    /// `ControlVars` into `V[V[n]]`: `pointer` the slot of the variable that
    /// holds the target's number, and then the rest of an `OP_VAR`'s
    /// operands. See `op_var_at` in the runtime.
    OP_VAR_AT = 0x64 (pointer: word, operation: byte, kind: byte, a: word, b: word);

    /// `StoreEventID`: the RM2k id of the event at a cell into `slot`, with
    /// `mode` and the cell as `OP_TERRAIN`'s, and the map's events' ids by
    /// index. See `op_event_at` in the runtime.
    OP_EVENT_AT = 0x65 (mode: byte, x: word, y: word, slot: word, length: count byte)
        repeated ids (id: word);

    /// `ConditionalBranch` 8, "started by the decision key", on a page that
    /// can start either way —a touch or a collision page—: the cursor goes
    /// to `destination` unless the event was queued by the action button.
    /// Only the bottom frame answers yes: a called one is pushed with no key
    /// in RPG_RT. The other triggers are answered when compiling. See
    /// `op_if_decision_key` in the runtime's `interpreter_conditions.s`.
    OP_IF_DECISION_KEY = 0x66 (destination: word);

    /// Held for opcodes other branches are adding: they end the page until
    /// they land.
    OP_RESERVED_67 = 0x67 ();
    OP_RESERVED_68 = 0x68 ();
    OP_RESERVED_69 = 0x69 ();

    /// `CallEvent` to a map event's page named by two variables: `event`
    /// and `page` are the slots of the one that holds the event's RM2k id
    /// and the one that holds the page's number, from 1. The console knows
    /// its events by index, so the map's ids come along as runs: `count`
    /// events whose ids go up one by one from `id`, the first of them at
    /// `index`. A map without gaps in its numbering is one run. The page
    /// found runs as `OP_CALL_PAGE`'s; nobody, or a page it does not have,
    /// is nothing. See `page_by_number` in the runtime's `common_events.s`.
    OP_CALL_BY = 0x6A (event: word, page: word, length: count byte)
        repeated runs (id: word, index: byte, count: byte);

    /// A piece over the big picture that is up: the entry `piece` of
    /// `big_pieces`, whose tiles, colours and cells go into the background
    /// layer, over its backdrop's, with the screen off. A number's pieces
    /// cover the same cells, so one takes the place of the one before. If
    /// its backdrop is not the one up, nothing. Taking the backdrop down
    /// takes them all. See `big_piece` in the runtime's `big_picture.s`.
    OP_BIG_PIECE = 0x6B (piece: word);

    /// `EnterHeroName`: the name screen opens inside the page, which goes on
    /// when the player leaves it with a name. `place` is the actor's among
    /// the ones whose name changes, which come first the ones the player
    /// types —`Indices::renamed_actors` in the event compiler—; `filled` at
    /// 1 opens it with the name the actor has now already typed. See
    /// `name_screen` in the runtime's `name_screen.s`.
    OP_ENTER_NAME = 0x6C (place: byte, filled: byte);

    /// `PlayMovie`: the movie plays inside the page, from the MSU-1 —its
    /// pictures from the `.msu`, its sound as a track—, and the page goes on
    /// when it ends; without the MSU-1 or with another build's `.msu`, at
    /// once. `movie` is its place among the ones the cartridge plays,
    /// `Indices::movies` in the event compiler, which is its row of
    /// `movie_table`. See `movie_play` in the runtime's `movie.s`.
    OP_MOVIE = 0x6D (movie: byte);
}

/// The last opcodes, the ones only a cartridge with something carries, each
/// with the symbol that is not zero there: anywhere else the dispatch table
/// ends before them, so a game that does not ask for one pays nothing for
/// it, not even its entry in bank 0. From the lowest number to the highest,
/// and up to the last one declared: the table cannot have a gap.
pub const ONLY_WITH: [(u8, &str); 2] = [(OP_ENTER_NAME, "NAME_SCREEN"), (OP_MOVIE, "MOVIES")];

/// Or'ed into `OP_ROUTE`'s frequency: the route repeats, lap after lap,
/// until another one or a `HaltAllMovement` replaces it. The runtime's
/// `ROUTE_OP_REPEATS`. The frequency goes up to 8, so the bit is free.
pub const ROUTE_REPEATS: u8 = 0x80;

/// `OP_VEIL`'s kinds: the veil up at its place, moving to it, or down.
pub const VEIL_SHOW: u8 = 0;
pub const VEIL_MOVE: u8 = 1;
pub const VEIL_ERASE: u8 = 2;
/// Or'ed into a show's or a move's kind: the veil not seen at its end.
pub const VEIL_UNSEEN: u8 = 0x80;

/// How deep the interpreter's call stack is: how many `OP_CALL` and
/// `OP_CALL_PAGE` can be waiting for an `OP_DONE` at once. A call past it is
/// skipped. It is the runtime's `CALL_LEVELS` in `common_events.s`, where
/// the stack is declared and the number is explained, and a test in
/// `rm2k-snes-convert` keeps the two the same; the compiler reports, in the
/// degradations, every chain of calls it can see is deeper.
pub const CALL_LEVELS: usize = 8;

/// The longest `tail` an `OP_TELEPORT` may give: how many bytes after a
/// jump the load carries alone, in a buffer of far RAM. It is the runtime's
/// `TAIL_MAX` in `decompress.s`, where the buffer is declared, and a test in
/// `rm2k-snes-convert` keeps the two the same. A longer tail is 0, and the
/// load decompresses the whole bytecode of the map left, as before.
pub const TAIL_MAX: usize = 48;

/// `OP_INN`'s two phases before an inn's greeting: the gold window with the
/// boxes that follow and the choice's "Yes" greyed, and the grey taken off.
/// The compiler writes them and the converter looks for the first, to say
/// which maps have no room for the window; the runtime's gold_window.s reads
/// them.
pub const INN_GOLD_WINDOW: u8 = 3;
pub const INN_AFFORDED: u8 = 4;

/// `OP_WINDOW`'s `cursor` in a window that is not a list: no variable's
/// slot. The runtime's `SW_NO_CURSOR`, in `show_window.s`.
pub const WINDOW_NO_CURSOR: u16 = 0xFFFF;

// `run_code` jumps through a table indexed by the opcode.
const _: () = BYTECODE.check_dispatch();
const _: () = BYTECODE.check_tail(&ONLY_WITH);
