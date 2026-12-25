; --- far RAM sized by the game ----------------------------------------------
; The regions of far RAM whose size the cartridge's `.inc` says: they are
; named, with their why, in far_ram.s, which comes before the `.inc` and so
; cannot size them; here they get their `.res`, after it. Until 2026-10-16
; each one had a size chosen for any game, written by hand, and what a game
; did not use of it nobody else could.
.pushseg
.segment "FARBSS"
far_pair_state: .res EV_MAX * PAIR_BYTES
far_pair_list:  .res PARALLEL_MAX * PAIR_LIST_BYTES
; One block, in this order: see `clear_variables`.
far_msg_options: .res 1
far_access:      .res 1
far_hero_speed:  .res 1
far_random:      .res 2
far_variables:   .res VARIABLES_N * 2
far_items:       .res ITEMS_N
far_item_usage:  .res ITEMS_N
; By LDB actor number. **ACTORS_N is the highest number plus one**, and an
; actor number is a byte everywhere —the party, `BA_NUMBER`—, so the
; converter has to keep it under 256 for these tables to be indexed whole.
far_equipment:   .res ACTORS_N * 10
far_hp:          .res ACTORS_N * 2
far_sp:          .res ACTORS_N * 2
far_actor_gfx:   .res ACTORS_N
; Each actor's conditions, four places of a word: see party_states.s.
far_act_states:  .res ACTORS_N * 8
; And the party's steps, easyrpg's `steps`: see `state_step`.
far_party_steps: .res 4
; And how many battles there were, and how they ended: a word each, in the
; order of `ControlVariables::Other`, from the 4. After the steps because they
; are cleared and saved with them.
far_battles:     .res 2
far_wins:        .res 2
far_defeats:     .res 2
far_escapes:     .res 2
; And of saves, its 3.
far_saves:       .res 2
FAR_COUNTS_BYTES = * - far_battles
far_skill:       .res SKILL_BYTES
far_exp:         .res EXP_K * 4
far_page:        .res 16 + TROOP_PAGE_MAX
MSU_MISSING_BYTES = SONG_TOTAL / 8 + 1
MSU_MISSING:     .res MSU_MISSING_BYTES
CACHE_N:         .res $80 + EV_MAX
FAR_EFFECT_IN:   .res SE_PLACES
NPC_ROW_SEPARATE: .res NPC_STRIDE
route_gfx_buf:    .res ROUTE_GFX_MAX * 2
route_gfx_colors: .res ROUTE_GFX_MAX
.popseg
.assert far_variables = far_msg_options + 5, error, "clear_variables walks a block that is not contiguous"
.assert far_item_usage = far_items + ITEMS_N, error, "clear_variables clears the uses with the inventory"
.assert ACTORS_N <= 256, error, "an actor number is a byte: the actors' tables are indexed by it"

; --- the grid, where the converter put it ---------------------------------------
; The converter writes the grid's addresses as numbers into what it
; compresses —the drawn-in events' cells, the page tables' code pointers—,
; before the link: `GRID_AT` and `GRID_HIGH_AT` are those numbers, and the
; linker's `GRIDLO` and `GRIDHI` areas have to be them. See far_ram.s.
.pushseg
.segment "GRIDHI"
    .res $8000 - GRID_TOP_BYTES
.popseg
.assert GRID_TOP = GRID_HIGH + $8000 - GRID_TOP_BYTES, error, "GRID_TOP is not the top of $7F's half: its tenants do not add up to GRID_TOP_BYTES"
.assert (far_variables & $FF0000) = FAR_LENGTH, error, "far RAM is not in the bank FAR_LENGTH says: the code that runs with the data bank at $7E counts on it"
.assert GRID = GRID_AT && GRID_HIGH = GRID_HIGH_AT, error, "the converter wrote the grid's addresses and the linker placed it elsewhere: GRID_AT in rm2k-snes-mapdata's materials.rs, GRID_START in rm2k-snes-cartridge's banks.rs"
