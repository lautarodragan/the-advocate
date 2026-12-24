//! The header of constants that opens the `.inc`: [`header`] writes it.
//! Each `{NAME}` in it is the crate's constant of that name, and each
//! `{name}` a value worked out from the request in a `let` above the text.
//! A function and not a macro, which it was until 2026-12-04: `format!`
//! captures a name only from a literal, not from a string a macro made, and
//! the macro took its 220 values as named arguments, 105 of them a constant
//! handed under its own name.

use super::*;

/// The header, for the request `r` with its first message window,
/// `window`; the title menu's tiles and texts, and how many variables the
/// cartridge keeps.
pub(super) fn header(
    r: &Emit,
    window: &SystemWindow,
    menu_counts: (usize, usize),
    variables_n: usize,
    items_n: usize,
) -> Result<String> {
    let t = Geometry(&r.screens.layout);
    let slots = &r.screens.slots;
    let title = r.title.as_ref();
    let slot_names = slots.slot_names;
    // The RAM table of route graphics, as big as the map that asks for most:
    // see `route_gfx_buf` in runtime/far_ram.s. At least one entry, so the
    // `.res` is never empty.
    let route_gfx_max = r
        .maps
        .iter()
        .filter_map(|m| m.sprite.as_ref().map(|s| s.route_gfx.len()))
        .max()
        .unwrap_or(0)
        .max(1);
    let slot_text_max = SLOT_TEXT_LEVEL as i64 + t.n("LEVEL_DIGITS");
    let light_tables = crate::light::emit();
    let maps = r
        .maps
        .iter()
        .map(|m| format!("{} {}", m.id, m.name))
        .collect::<Vec<_>>()
        .join(", ");
    let map_count = r.maps.len();
    let map_initial = r.start;
    let key_value_up = KEY_VALUE_DIR[0];
    let key_value_right = KEY_VALUE_DIR[1];
    let key_value_left = KEY_VALUE_DIR[3];
    let key_value_down = KEY_VALUE_DIR[2];
    let picture_row_stride = 4 * GRID;
    let rain_drops_max = RAIN_DROPS.iter().copied().max().unwrap_or(0);
    let rain_drops_0 = RAIN_DROPS[0];
    let rain_drops_1 = RAIN_DROPS[1];
    let rain_drops_2 = RAIN_DROPS[2];
    let timer_two_points = TIMER_GLYPHS - 1;
    let switch_bytes = switch_bytes(r.switch_top)?;
    let party_initial_n = r.party.len();
    let cgram_base = cgram_reserved(r.window_colors);
    let window_cgadd = WINDOW_PALETTE as usize * COLORS_PER_PALETTE;
    let window_tiles = window.tiles.len() / 32;
    let window_rows_ = t.n("WINDOW_ROWS_INC");
    let text_window_cols = t.n("WINDOW_COLS_INC");
    let window_text_base = window.base;
    let window_text_row = t.n("WINDOW_TEXT_ROW");
    let window_text_rows = t.n("WINDOW_TEXT_ROWS");
    let window_text_col = t.n("WINDOW_TEXT_COL");
    let window_text_cols = t.n("WINDOW_TEXT_COLS");
    let message_width = t.n("MESSAGE_WIDTH");
    let font_height = t.n("FONT_HEIGHT");
    let font_width = t.n("FONT_WIDTH");
    let font_shadow = window.shadow;
    let font_pre_rows = t.n("FONT_PRE_ROWS");
    let font_pre_char = t.n("FONT_PRE_CHAR");
    let choice_indent = t.n("CHOICE_INDENT");
    let msg_face_row = t.n("MSG_FACE_ROW");
    let msg_face_col_left = t.n("MSG_FACE_COL_LEFT");
    let msg_face_col_right = t.n("MSG_FACE_COL_RIGHT");
    let msg_face_text_x = t.n("MSG_FACE_TEXT_X");
    let msg_face_right_x = t.n("MSG_FACE_RIGHT_X");
    let window_arrow_row = t.n("WINDOW_ARROW_ROW");
    let window_arrow_col = t.n("WINDOW_ARROW_COL");
    let window_arrow_cells = t.n("WINDOW_ARROW_CELLS");
    let anim_families = FAMILIES.len();
    let water_drawings = FAMILIES[0].1;
    let title_tiles = title.map_or(0, |full| full.tiles);
    let title_bpp = title.map_or(8, |full| full.bpp);
    let title_menu_tiles = menu_counts.0;
    let title_menu_n = menu_counts.1;
    let sram_slots_n = slots.rows.len();
    let slot_tiles = slots.tiles.len();
    let slot_menu_tiles = slots.menu_tiles;
    let slot_names_first = slot_names.0;
    let slot_names_end = slot_names.1;
    let slot_hdr_row = t.n("HEADER_Y").div_euclid(CELL);
    let slot_hdr_rows = t.n("HEADER_ROWS");
    let slot_hdr_cells = t.n("HEADER_ROWS") * COLS;
    let slot_row0 = t.n("SLOT_Y").div_euclid(CELL);
    let slot_jump = t.n("SLOT_STEP").div_euclid(CELL);
    let slot_rows = t.n("SLOT_ROWS");
    let slot_cells = t.n("SLOT_ROWS") * COLS;
    let slot_hdr_vram = t.n("HEADER_Y").div_euclid(CELL) * 32;
    let slot_faces_max = t.n("FACES_MAX");
    let slot_face_cols = t.n("FACE_CELLS");
    let slot_face_rows = t.n("FACE_CELLS");
    let slot_name_cols = t.n("NAME_COLS");
    let slot_level_digits = t.n("LEVEL_DIGITS");
    let slot_level_ofs =
        (t.n("LEVEL_ROW") - t.n("NAME_ROW")) * 32 + t.n("LEVEL_COL") - t.n("NAME_COL");
    let slot_hp_digits = t.n("HP_DIGITS");
    let slot_hp_ofs = t.n("HP_COL") - t.n("LEVEL_COL");
    let glyph_digit_0 = (i64::from(b'0') - t.n("ITEM_FIRST_CHAR")) * 4;
    let slot_actors_n = slots
        .faces
        .keys()
        .map(|&k| i64::from(k))
        .chain(r.actors.iter().copied())
        .max()
        .unwrap_or(-1)
        .max(-1)
        + 1;
    let slot_cgram_n = slots.palettes.len() * MENU_CGRAM;
    let face_tiles = t.n("FACE_TILES");
    let menu_face_slots = t.n("MENU_FACE_SLOTS");
    let face_slots_max = t.n("FACE_SLOTS_MAX");
    let menu_faces_floor = t.n("MENU_FACES_FLOOR");
    let slot_face_slots = slots.slot_faces;
    Ok(format!(
        "\
; Generated by rm2k-snes-mapdata. Do not edit.
; Maps: {maps}

MAP_COUNT    = {map_count}
MAP_STRIDE   = {MAP_STRIDE}
MAP_INITIAL = {map_initial}
; What doesn't depend on the map: the upper layer's tilemap always
; lives in the same place in VRAM —the background's is chosen by the
; layout, M_VRAM_MAP—, and the NPC table's stride doesn't change.
VRAM_ABOVE_MAP = ${VRAM_ABOVE_MAP:04X}
MAP_LAYOUT  = {MAP_LAYOUT}
NPC_STRIDE  = {NPC_STRIDE}
NPC_MAX     = {NPC_MAX}
NPC_STILL   = ${NPC_STILL:02X}
; The event position table, and how many forced routes can be
; running on them at once.
EV_STRIDE   = {EV_STRIDE}
EV_MAX      = {EV_MAX}
; The twins behind the positions: see `ev_pos_bytes`.
TWIN_STRIDE = {TWIN_STRIDE}
ROUTE_EV_MAX = {ROUTE_EV_MAX}
PAGE_BYTES = {PAGE_BYTES}
TURN_NONE = ${TURN_NONE:04X}
; And how many distinct graphics command 34 asks for in the map of
; this cartridge that asks for most: each map's table is copied to
; far RAM, which is sized by it.
ROUTE_GFX_MAX = {route_gfx_max}
; The header of a text box, which is the first byte of the one
; `OP_MESSAGE` names: the lines in the low three bits, the
; auto-close of `\\^` in bit 3 and how many `\\|` pauses it carries in
; the high nibble. And how long each pause lasts, which is 61 frames
; and not 60: see PAUSE_FRAMES in rm2k-snes-mapdata's engine.rs.
HEADER_LINES        = ${HEADER_LINES:02X}
HEADER_AUTOCLOSE = ${HEADER_AUTO_CLOSE:02X}
PAUSE_FRAMES        = {PAUSE_FRAMES}
; The top bit of the flags byte of the opcodes that write a
; variable: whether the write asks for the page refresh. The
; converter resolves it by looking at which variables this map's
; page conditions look at; VAR_SLOT is the highest slot. See
; VAR_REFRESH in rm2k-snes-events' compile.rs: without this half of
; Lashe City ran at 30 frames.
VAR_REFRESH = ${VAR_REFRESH:02X}
VAR_SLOT     = ${VAR_SLOT_MAX:04X}
ANIM_ENTRY = {ANIM_ENTRY_BYTES}
ANIM_SOUND   = {ANIM_SOUND}
ANIM_FLASH = {ANIM_SCREEN_FLASH}
ANIM_OVER = {ANIM_OVER}
; The flags of `KeyInputProc`, which go in the flags byte of
; OP_KEY. See `op_key` in runtime/interpreter_keys_and_waits.s.
KEY_WAIT       = ${KEY_WAIT:02X}
KEY_DIRS       = ${KEY_DIRS:02X}
KEY_DECISION = ${KEY_DECISION:02X}
KEY_CANCEL = ${KEY_CANCEL:02X}
KEY_STARTS     = ${KEY_START:02X}
KEY_SHIFT      = ${KEY_SHIFT:02X}
KEY_VALUE_DECISION = {KEY_VALUE_DECISION}
KEY_VALUE_CANCEL = {KEY_VALUE_CANCEL}
KEY_VALUE_SHIFT = {KEY_VALUE_SHIFT}
; And the four directions, with the same number `CheckInput` gives
; them. The order they are checked in comes from here: from highest
; to lowest, which is what \"RPG processes keys from highest
; variable value to lowest\" says.
KEY_VALUE_UP         = {key_value_up}
KEY_VALUE_RIGHT      = {key_value_right}
KEY_VALUE_LEFT = {key_value_left}
KEY_VALUE_DOWN       = {key_value_down}
; The ShowPicture pictures' objects: how many tiles of the name grid
; have to be skipped to go from one object to the next, and from a
; row of four to the following one. Each map's pictures are in
; `picture_maps`.
PICTURE_OBJ_STRIDE = {OBJ_SIDE}
PICTURE_ROW_STRIDE = {picture_row_stride}
; The rain: see runtime/rain.s, which has the why.
RAIN_DROPS_MAX = {rain_drops_max}
RAIN_DROPS_0 = {rain_drops_0}
RAIN_DROPS_1 = {rain_drops_1}
RAIN_DROPS_2 = {rain_drops_2}
RAIN_LIFE     = {RAIN_LIFE}
RAIN_BORN     = {RAIN_SPAWN}
RAIN_SEED = ${RAIN_SEED:04X}
WEATHER_RAIN  = {WEATHER_RAIN}
; And the sandstorm's type: see sandstorm.s.
WEATHER_SAND  = {WEATHER_SAND}
; The inventory: one byte per item of the database, 0 to the last. See
; `inventory_len` in rm2k-snes-battle's db.rs.
ITEMS_N       = {items_n}
ITEM_MAX      = {ITEM_MAX}
; The variables: how many slots this ROM carries —at least one,
; because a zero length would close the save table—, the ControlVars
; operand classes the ROM distinguishes, the sum, and the random
; seed. See `variables` in rm2k-snes-events' indices.rs, and the
; `ControlVars` arm of its compile.rs.
VARIABLES_N   = {variables_n}
VAR_ADD       = {VAR_ADD}
VAR_VARIABLE  = {VAR_VARIABLE}
VAR_RANDOM    = {VAR_RANDOM}
VAR_OTHER     = {VAR_OTHER}
; Class 6, a character's coordinates: the target goes like that of
; OP_ROUTE —0 the hero, the event's index plus one— and the other
; operand says which coordinate. See VAR_CHARACTER in
; rm2k-snes-events' compile.rs.
VAR_CHARACTER = {VAR_CHARACTER}
CHARACTER_X   = {CHARACTER_X}
CHARACTER_Y   = {CHARACTER_Y}
; Class 5, an actor's HP, SP or their maximums: `a` is the actor and
; `b` which. See VAR_ACTOR in rm2k-snes-events' compile.rs.
VAR_ACTOR     = {VAR_ACTOR}
; Class 8, an enemy's: `a` its place in the troop and `b` which. See
; VAR_ENEMY in rm2k-snes-events' compile.rs.
VAR_ENEMY     = {VAR_ENEMY}
; The high bits of each OP_CELL_TEST write: y instead of x, and
; the refresh. See `op_cell_test` in runtime/interpreter_cells.s.
CELL_Y        = ${CELL_Y:04X}
CELL_REFRESH = ${CELL_REFRESH:04X}
RANDOM_SEED   = ${RANDOM_SEED:04X}
; And the one for the encounters' randomness, which is a different
; one on purpose: walking doesn't advance the map's randomness.
ENC_SEED      = ${ENC_SEED:04X}
TIMER_SET_VAR = {TIMER_SET_VAR}
TIMER_SLOT    = ${TIMER_SLOT:04X}
; A page record's variable condition: the slot in these bits of
; its word, the comparison above them, or all set for none. See
; PAGE_VAR_SLOT in rm2k-snes-mapdata's engine.
PAGE_VAR_SLOT = ${PAGE_VAR_SLOT:04X}
PAGE_VAR_NONE = ${PAGE_VAR_NONE:04X}
; The ConditionalBranch condition classes we know, with the RM2k
; number as is.
COND_TIMER  = {COND_TIMER}
COND_GOLD   = {COND_GOLD}
COND_ITEM   = {COND_ITEM}
COND_ACTOR  = {COND_ACTOR}
; And a troop page's two about the action being done: see
; COND_BATTLE_TARGET in rm2k-snes-events' compile.rs.
COND_BATTLE_TARGET  = ${COND_BATTLE_TARGET:02X}
COND_BATTLE_COMMAND = ${COND_BATTLE_COMMAND:02X}
; And the actor questions that carry two operands, with their
; own opcode: see OP_IF_ACTOR in the events compiler.
COND_ACTOR_NAME = {COND_ACTOR_NAME}
COND_ACTOR_LEVEL = {COND_ACTOR_LEVEL}
COND_ACTOR_SKILL = {COND_ACTOR_SKILL}
COND_ACTOR_EQUIPMENT = {COND_ACTOR_EQUIPMENT}
COND_ACTOR_HP = {COND_ACTOR_HP}
COND_ACTOR_STATE = {COND_ACTOR_STATE}
GOLD_MAX    = {GOLD_MAX}
; PanScreen's four operations.
PAN_LOCK    = {PAN_LOCK}
PAN_UNLOCK  = {PAN_UNLOCK}
PAN_RUN     = {PAN_SHIFT}
PAN_RETURN  = {PAN_RETURN}
; The three timer operations.
TIMER_SET      = {TIMER_SET}
TIMER_START = {TIMER_START}
; And its five glyphs on screen: where the first goes and how wide
; each one is. The colon's is number 10.
TIMER_X        = {TIMER_X}
TIMER_Y        = {TIMER_Y}
TIMER_GLYPH_W  = {TIMER_GLYPH_W}
TIMER_TWO_POINTS = {timer_two_points}
; How many frames fit in a second, and the extra ones `SetTimer`
; adds so that the first second shows whole.
TIMER_FRAMES   = {FRAMES_PER_SECOND}
MORE_TIMER     = {TIMER_EXTRA_FRAMES}
; How many flashes can be running at once.
FLASH_MAX   = {FLASH_MAX}
; How many events with a parallel page there can be in a map.
PARALLEL_MAX = {PARALLEL_MAX}
TRIGGER_AUTO = {TRIGGER_AUTOSTART}
TRIGGER_ACTION     = {TRIGGER_ACTION}
TRIGGER_TOUCHES_HERO = {TRIGGER_TOUCH_HERO}
; The event's touch: the hero touching it, or it walking into him.
TRIGGER_COLLISION  = {TRIGGER_COLLISION}
TRIGGER_PARALLEL   = {TRIGGER_PARALLEL}
; How many frames a one-cell step lasts, sixteen pixels at two a
; frame: FRAMES_PER_CELL in rm2k-snes-mapdata's engine.rs, and
; not a computation in the ROM.
FRAMES_PER_CELL = {FRAMES_PER_CELL}
; A route's highest frequency, which is where commands 30 and 31
; cap. The lowest is capped by the ROM at 1, like RM2k; what
; guarantees it isn't reached is the converter, which rejects the
; route.
ROUTE_FREQUENCY = {ROUTE_FREQUENCY}
; And how much a `wait` inside a forced route costs. **It isn't one
; frame**: in RM2k it is `SetMaxStopCountForWait`, that is
; `20 + (1 << (8 - frecuencia))`, and with frequency 8 —the only
; one the converter lets through— it is twenty.
ROUTE_WAIT = {ROUTE_WAIT_FRAMES}
; And the jump: how much is left when it starts. How much it drops
; per frame depends on the speed —`jump_per_speed`— and not on the
; distance.
JUMP_STEP = {JUMP_STEP}
TINT_NEUTRAL = {NEUTRAL_TINT}
; The teleport fade: the ticks from the jump's, which already
; darkens, to the first live one, and of those the ramp is 24 going
; down and 24 going up. The map is loaded on tick {FADE_RAMP}, in the black.
; These numbers and the table below are the fade's in
; rm2k-snes-mapdata's engine.rs: `FADE_TOTAL` says why 68.
FADE_TOTAL      = {FADE_TOTAL}
FADE_RAMP       = {FADE_RAMP}
FADE_LOAD       = {FADE_RAMP}
BRIGHTNESS_MAX  = {BRIGHTNESS_MAX}
; The teleport transitions the ROM does with the mosaic and with
; the cut; any other is the fade. See the `ChangeScreenTransitions`
; arm of rm2k-snes-events' compile.rs.
TRANSITION_MOSAIC = {TRANSITION_MOSAIC}
TRANSITION_CUTOFF  = {TRANSITION_CUT}
; The Y'CbCr luminance weights, which are the ones RM2k saturates
; with. They add up to exactly 65536, so over five-bit channels they
; give a five-bit luminance without rescaling anything.
LIGHT_R = {LUMA_R}
LIGHT_G = {LUMA_G}
LIGHT_B = {LUMA_B}
; And what a tint's saturation reads the luminance from: light.rs in
; rm2k-snes-mapdata.
{light_tables}; One bit per switch, up to the highest the game names.
SWITCH_BYTES = {switch_bytes}
; The party the game starts with, and its cap. In RM2k the hero's
; graphic is the first one's, so this decides which sprite is
; drawn; `ChangePartyMembers` moves it on the fly.
PARTY_MAX      = {PARTY_MAX}
PARTY_INITIAL_N = {party_initial_n}
ACTOR_BYTES    = {ACTOR_BYTES}
; How many bytes of that entry are the actor's fifteen colors: the
; ROM uploads them to the slot the leaders share. See
; `pick_hero_graphic`.
ACTOR_COLORS   = {ACTOR_COLORS}
OBJ_COLORS     = {OBJ_COLORS}
; The hero's layer, to sort it against the NPCs.
HERO_LAYER  = {LAYER_SAME}
; Its object priority. $10 —below the upper layer— in every ROM. An
; event above the hero exercises priority 2: see the test game's
; `test_above_the_hero_by_its_page.py`.
HERO_PRIORITY = ${OBJ_PRIORITY:02X}
; An event's object priority by its page's layer —above the hero, or
; any other—, which an NPC row's attributes already carry: the page
; of a walking row sets it from these. See `page_graphic`.
LAYER_ABOVE = {LAYER_ABOVE}
NPC_PRIORITY = ${OBJ_PRIORITY:02X}
NPC_PRIORITY_ABOVE = ${OBJ_PRIORITY_ABOVE:02X}
; The message window: its tiles live in the second half of the BG2
; bank, that is from index 256, and its cells already come built
; with that shift and with the upper layer's priority.
; And where the background starts in CGRAM: below it live the
; screen's backdrop color and the message window's palette, which
; belong to the whole ROM. The background goes at 8 bits and
; addresses CGRAM directly, so it is enough for it to start shifted.
CGRAM_BASE     = {cgram_base}
WINDOW_CGADD   = {window_cgadd}
WINDOW_TILES   = {window_tiles}
WINDOW_ROWS_ = {window_rows_}
TEXT_WINDOW_COLS = {text_window_cols}
; The text area: where it starts in the window's tile bank and
; which cells it takes. Its tiles aren't deduplicated —the ROM
; rewrites them— and that is where the width of a line, in
; pixels, comes from.
WINDOW_TEXT_BASE = {window_text_base}
WINDOW_TEXT_ROW = {window_text_row}
WINDOW_TEXT_ROWS = {window_text_rows}
WINDOW_TEXT_COL    = {window_text_col}
WINDOW_TEXT_COLS = {window_text_cols}
MESSAGE_WIDTH  = {message_width}
; The font: 96 glyphs of eight bits by twelve rows —ASCII and the
; cursor's blank—, each with its advance, and the
; shadow's palette index. That of each row of the glyph is in
; font_color.
FONT_HEIGHT    = {font_height}
FONT_WIDTH     = {font_width}
FONT_SHADOW    = {font_shadow}
FONT_PRE_ROWS = {font_pre_rows}
FONT_PRE_CHAR    = {font_pre_char}
; A `ShowChoice`'s options go this many pixels further in than the
; text, and the highlighted one is composed over `window_bar`.
CHOICE_INDENT  = {choice_indent}
; A box's face, `ChangeFaceGraphic`'s: the text-area cells it takes
; —six by six from this row, and from this column on the left or on
; the right—, where the text starts with a face on the left, and where
; it stops with one on the right. See the screens' `layout.rs` and the
; runtime's message_face.s.
MSG_FACE_ROW = {msg_face_row}
MSG_FACE_COL_LEFT = {msg_face_col_left}
MSG_FACE_COL_RIGHT = {msg_face_col_right}
MSG_FACE_TEXT_X = {msg_face_text_x}
MSG_FACE_RIGHT_X = {msg_face_right_x}
; The arrow of a message waiting for a key: the cells of the
; window's tilemap it takes, and `window_arrow_cells` what goes
; there.
WINDOW_ARROW_ROW = {window_arrow_row}
WINDOW_ARROW_COL = {window_arrow_col}
WINDOW_ARROW_CELLS = {window_arrow_cells}
; The ChipSet animation. Each map has an entry in `anim_table` with
; its two runs and a block with the drawings; see `anim_table` in
; rm2k-snes-mapdata's record.rs. The cadences and the water cycle are
; its engine.rs's.
ANIM_FAMILIES  = {anim_families}
ANIM_STRIDE    = {ANIM_STRIDE}
ANIM_FAM_STRIDE = {ANIM_FAM_STRIDE}
WATER_FRAMES   = {WATER_FRAMES_SLOW}
WATER_DRAWINGS = {water_drawings}
WATER_CYCLE_N  = {WATER_CYCLE}
ANIMATED_FRAMES = {ANIMATED_FRAMES}
ANIMATED_STEPS = {ANIMATED_STEPS}
BYTES_PER_TILE = {BYTES_PER_TILE}
; The title screen. TITLE_TILES at 0 means this ROM doesn't carry
; it and the blocks below are one byte of padding; the code in
; rom/src/ turns itself off with that. It lives alone in VRAM —it
; shares with no map, because while it is shown there is no map
; loaded— so its addresses are fixed and don't come from the
; `vram_layout` layout. The image is uploaded by `screen_upload`,
; from its row in `screens_table`: the tiles from $0000 and the
; tilemap at SCREEN_MAP.
TITLE_TILES    = {title_tiles}
; Its bits per pixel: 8, on BG1 in mode 3 with all of CGRAM; or 4,
; on BG1 in mode 1 with palettes 1 to 7, when its tiles at 8 don't
; fit below the menu's tilemap. Then they take half: 897 at most,
; every cell of the screen distinct and the blank one, $3810 words.
TITLE_BPP      = {title_bpp}
; The menu, on BG2 at four bits per pixel: its tile bank and how many
; options it has. The cursor isn't drawn separately: there is one
; tilemap per option, TITLE_MENU_N without a save and as many with
; one after them, and moving it is uploading the other.
;
; The VRAM layout on this screen, in words, and why each one is
; where it is: the image tiles start at 0 and end below $4400, so
; everything else goes **above** that. A BG's tile base goes in
; steps of 4096 words, which is what fixes $5000 for the menu; the
; tilemaps go in steps of 1024 and fit in the gap next to it.
;
;   $0000 .. $4400   the image's tiles: 544 at 8bpp, or 897 at 4bpp
;   $4400 .. $4800   the menu's tilemap
;   $5000 ..         the menu's tiles, at 4bpp
;   $7C00 .. $8000   the image's, SCREEN_MAP of game_over.s
TITLE_MENU_CGRAM = {MENU_CGRAM}
TITLE_MENU_TILES = {title_menu_tiles}
TITLE_MENU_VRAM   = $5000
TITLE_MENU_MAP    = $4400
TITLE_MENU_N      = {title_menu_n}
; The slots screen, which both ends use: 'Resume the Story' and the
; save point. It is a screen of its own —not a layer over the
; title— so it is uploaded whole on entering. **It goes in every
; ROM**, with a title or without: the save point opens it from
; inside the game, and that is why its VRAM addresses are its own
; and not the menu's: they fall in the BG1 tile bank of every
; layout, which is what `back_to_map` restores with `load_map`.
; See SLOT_MAP in the converter.
SLOT_VRAM         = ${SLOT_VRAM:04X}
SLOT_MAP          = ${SLOT_MAP:04X}
;
; The cell blocks: the header has two variants —load and save— and
; each slot four —empty or full, with cursor or without—. Moving the
; cursor is rewriting two rows and not a whole tilemap.
SRAM_SLOTS_N      = {sram_slots_n}
SLOT_TILES        = {slot_tiles}
; How many of them, from the first, the menu and the actor choice
; show: their composed names start after these. All of them unless
; the bank had to put the slot screen's text last to make room.
SLOT_MENU_TILES   = {slot_menu_tiles}
; And where the slot screen composes its leaders' names: from the
; first even tile at or after the first, and short of the end. After
; the whole bank, unless each screen's text went apart: then over
; the menu's text, which the slot screen does not show.
SLOT_NAMES_FIRST  = {slot_names_first}
SLOT_NAMES_END    = {slot_names_end}
SLOT_HDR_ROW      = {slot_hdr_row}
SLOT_HDR_ROWS     = {slot_hdr_rows}
SLOT_HDR_CELLS = {slot_hdr_cells}
SLOT_ROW0         = {slot_row0}
SLOT_JUMP         = {slot_jump}
SLOT_ROWS         = {slot_rows}
SLOT_CELLS        = {slot_cells}
; And where each row goes in the tilemap, in words. It also comes
; from a table: the computation is SLOT_ROW0 + n * SLOT_JUMP,
; times 32, and writing it in the 65816 would be the fourth place to
; get it wrong.
SLOT_HDR_VRAM     = {slot_hdr_vram}
; How many blocks there are before the first of the rows: they are
; the two headers, load and save.
SLOT_BLOCK_ROWS = 2
; The saved game's party, above the row: the faces of up to
; SLOT_FACES_MAX, of SLOT_FACE_COLS by SLOT_FACE_ROWS cells,
; and the first one's name and level. Which face each actor has is
; said by `actor_face`, by actor id up to SLOT_ACTORS_N, with $FF
; for 'has none'; and where they go, `slot_face_vram` —four per
; slot— and `slot_name_vram`.
;
; The faces are not in the bank: each screen uploads the ones it
; shows to a face slot, FACE_TILES tiles and a palette —see
; `face_show` in slots.s—. The menu and the actor choice have
; MENU_FACE_SLOTS, the slot screen SLOT_FACE_SLOTS, of at most
; FACE_SLOTS_MAX; the menu's names stop at MENU_FACES_FLOOR, under
; its lowest.
FACE_TILES        = {face_tiles}
MENU_FACE_SLOTS   = {menu_face_slots}
SLOT_FACE_SLOTS   = {slot_face_slots}
FACE_SLOTS_MAX    = {face_slots_max}
MENU_FACES_FLOOR  = {menu_faces_floor}
;
; The name and the level aren't blocks: they are composed one letter
; per cell with `slot_glyph_cells`, and each actor's text comes
; from its row of `slot_actor_text` —the name, the two digits of
; the level and max HP, one after the other—. See 'what depends on
; the actor' in rm2k-snes-screens: it is what keeps the tile bank
; from growing with the number of actors.
SLOT_FACES_MAX    = {slot_faces_max}
SLOT_FACE_COLS    = {slot_face_cols}
SLOT_FACE_ROWS = {slot_face_rows}
SLOT_NAME_COLS      = {slot_name_cols}
; How long an actor's row is in `slot_actor_text` and where each
; strip starts inside it. The width is a power of two even if bytes
; are left over: that way the index comes from shifts and not from a
; multiplication.
SLOT_TEXT_WIDTH     = {SLOT_TEXT_WIDTH}
SLOT_TEXT_NAME = 0
SLOT_TEXT_LEVEL     = {SLOT_TEXT_LEVEL}
SLOT_TEXT_MAX       = {slot_text_max}
SLOT_LEVEL_DIGITS = {slot_level_digits}
; How many cells from the name the first digit of the level falls.
SLOT_LEVEL_OFS      = {slot_level_ofs}
; And the leader's HP, on the level's line: how many cells after the
; level's first digit its first one falls, and how many.
SLOT_HP_OFS         = {slot_hp_ofs}
SLOT_HP_DIGITS      = {slot_hp_digits}
; And where digit 0 starts inside `slot_glyph_cells`, which is
; indexed by character: it is where the gold and the HP get their
; digits from.
GLYPH_DIGIT_0     = {glyph_digit_0}
SLOT_ACTORS_N     = {slot_actors_n}
; How many CGRAM entries the slots screen uploads: palette 0 for
; the text and 1 for the disabled commands, of sixteen each. The
; faces' go with them, when shown.
SLOT_CGRAM_N      = {slot_cgram_n}
; How many CGRAM entries the title menu uses: one palette of
; sixteen, number 0. It is already defined above, with the title
; screen; this confirms both computations give the same.
.assert TITLE_MENU_CGRAM = {MENU_CGRAM}, error, \"two computations of the menu's CGRAM\"

"
    ))
}
