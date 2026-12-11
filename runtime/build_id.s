; --- which build the ROM is ---------------------------------------------------
;
; The ROM carries the build it is —the tools' commit and the game's, each
; with a `+` if its tree had uncommitted changes—, which the converter
; writes in `BUILD_ID`: see `build_id` in rm2k-snes-mapdata, which says
; who fills each half. taro's, 2026-12-11: testing several builds of a game
; they were never sure which one the emulator had open, and the commits
; were only in the README beside the build.
;
; So it is in four places, each for a file a report travels with:
;
;   the ROM      `build_rom`, after `BUILD_MAGIC`: the `.sfc`
;   the WRAM     `build_ram`, the same copied at boot, and after it the id of
;                the build that wrote the save that was loaded —zeros
;                if none—: every emulator's savestate
;   the SRAM     each slot's header, `SRAM_BUILD` in save_game.s: the `.srm`
;   the screen   the debug screen's state's page —`dbg_build_rows` in
;                debug_switches.s—
;
; `advocate build-id` reads it back from any of the three files. It is to
; read, not to refuse: a save from another build still loads if its format
; is this one's —see `slot_of_this_format`—.

BUILD_MAGIC_BYTES = .strlen(BUILD_MAGIC)
.assert .strlen(BUILD_ID) = BUILD_ID_BYTES, error, "the build's id is not as long as the converter says"

.pushseg
.segment "FARBSS"
build_ram: .res BUILD_MAGIC_BYTES + 2 * BUILD_ID_BYTES
.popseg
BUILD_RAM_ID   = build_ram + BUILD_MAGIC_BYTES
BUILD_RAM_SAVE = BUILD_RAM_ID + BUILD_ID_BYTES

.pushseg
.segment "FAR4"
build_rom: .byte BUILD_MAGIC, BUILD_ID
BUILD_ROM_ID = build_rom + BUILD_MAGIC_BYTES

; From `boot_init`: the ROM's magic and id into the WRAM, and no save's
; —the WRAM starts with garbage—. `load_game` writes the save's. A8, I16;
; clobbers A and X.
.proc build_boot
.a8
.i16
    ldx #0
rom:
    lda f:build_rom, x
    sta f:build_ram, x
    inx
    cpx #BUILD_MAGIC_BYTES + BUILD_ID_BYTES
    bne rom
    lda #0
save:
    sta f:build_ram, x
    inx
    cpx #BUILD_MAGIC_BYTES + 2 * BUILD_ID_BYTES
    bne save
    rtl
.endproc
.popseg
