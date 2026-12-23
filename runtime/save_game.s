.segment "FAR3"

; --- saving and loading the game -------------------------------------------
;
; The cartridge carries battery-backed SRAM, with `SRAM_SLOTS` slots.
;
; What gets saved is said by `save_table` and nothing else: pairs of
; (address in bank 0 WRAM, how many bytes), terminated by a zero length.
; Having it in a table and not in code is what keeps saving and loading from
; drifting apart —both walk it— and makes adding a field one line.
;
; The copy goes by DMA in both directions, and the WRAM window is what makes it
; possible: the B bus does not reach SRAM, but it does reach `WMDATA`, so the
; SRAM goes on the A-bus side and the WRAM on the other. Saving is a DMA from B
; to A —bit 7 of DMAP— and loading the same one reversed.
;
; In ExHiROM the SRAM shows at $6000-$7FFF of banks $20-$3F and $A0-$BF, 8 KB
; in each, and **each bank shows the next 8 KB**: `$21:6000` is byte $2000 of
; the SRAM. Every constant below is the address the CPU uses, from
; `SRAM_WINDOW`; the test harness subtracts it to get the offset in the save
; file. Until 2026-10-01 it was LoROM, with the SRAM at $70:0000 and the saved
; game from $0100: at $0000 an `lda SRAM_MAGIC, x` would have been assembled
; as direct page.
SRAM_BANK = $20
SRAM_WINDOW = $6000
SRAM_SIZE = $8000

; **Four slots**, which is what taro asked for: RM2k opens a menu of fifteen
; and for this game that makes no sense. So the number does not come from the
; SRAM but from how many can be shown and picked without the screen turning
; into a list.
SRAM_SLOTS = 4

; **Each slot is a whole bank of the window**, 8 KB: slot N is bank
; `SRAM_BANK + N`, from `$6000`. See `slot_bank`.
;
; It is the fifth stride. It was 256 until the game's 81 variables went into
; the saved game, 512 until the inventory, 1024 until the equipment and 2048
; —four slots in one bank, 8 KB of SRAM— until 2026-10-04, when what the
; items that raise a parameter add to each actor did not fit: the saved game
; of the game this was written for was at 1983 of the 2038 bytes a slot of
; 2048 leaves.
; With a bank per slot, a slot's offset inside it is zero and nothing has to
; multiply; the price is 32 KB of SRAM instead of 8, which any cartridge and
; flash cart has.
;
; A saved game that went past the window would run into the ROM of the same
; bank, and saving would write nowhere: the `.assert` under `SRAM_DATA` stops
; the build, and the tests' `test_the_four_slots_fit_in_the_sram`
; checks the same from outside.
SRAM_WINDOW_SIZE = $2000
SRAM_STRIDE = SRAM_WINDOW_SIZE

; And inside each slot, counting from its base, which is slot 0's. None of
; them fits in a byte, so the assembler cannot take one for direct page: in
; LoROM, with the SRAM from $0000, that bug cost the saved game not loading in
; mednafen, in Mesen or on the console.
SRAM_MAGIC = SRAM_WINDOW    ; four bytes: the game's signature,
                            ; `SRAM_MAGIC_TEXT`
SRAM_CHECKSUM = SRAM_WINDOW + 4 ; the CRC-16 of the saved game's bytes:
                                ; see `save_checksum`
; And which format it is: the magic and the sum say the slot is intact, not
; that it is from this build. Since the test cases travel in the ROM that gets
; played, the saved game changes shape every time a case names a variable or
; brings a troop, and one from another build **loaded corrupted** —with zeros
; behind it the sum still added up— or did not load, depending on what was in
; the SRAM. One that does not match is "no saved game": see
; `slot_of_this_format`.
;
; They are two words and neither is written by hand: the length comes from the
; same constants as `save_table`, and the signature is computed by the
; converter from which variable, actor and skill goes in each slot
; —`save_signature`—, which is what the length does not see.
SRAM_BYTES = SRAM_WINDOW + 6     ; SAVE_BYTES
SRAM_SIGNATURE = SRAM_WINDOW + 8 ; GAME_SIGNATURE
; And which build wrote it, `BUILD_ID_BYTES`: the ROM's id, to read and not to
; refuse —see build_id.s—, so an `.srm` says which build it comes from.
SRAM_BUILD = SRAM_WINDOW + $0A
SRAM_DATA = SRAM_BUILD + BUILD_ID_BYTES
; Where `advocate build-id` reads a slot: `build_id` in rm2k-snes-mapdata.
.assert SRAM_BUILD - SRAM_WINDOW = BUILD_SAVE_AT && SRAM_CHECKSUM - SRAM_WINDOW = BUILD_SAVE_CRC_AT && SRAM_BYTES - SRAM_WINDOW = BUILD_SAVE_LENGTH_AT && SRAM_DATA - SRAM_WINDOW = BUILD_SAVE_DATA_AT, error, "a save's header is not where build_id.rs reads it"
.assert SRAM_STRIDE = BUILD_SAVE_STRIDE && SRAM_SLOTS = BUILD_SAVE_SLOTS, error, "the slots are not where build_id.rs reads them"
.assert SRAM_SLOTS * SRAM_STRIDE = SRAM_SIZE, error, "the slots are not the SRAM"
.assert SRAM_DATA + SAVE_BYTES <= SRAM_WINDOW + SRAM_WINDOW_SIZE, error, "a saved game does not fit in its slot"

; `save_table` lives in RODATA —see "what does not need to live in bank 0"
; in `bank1.s`— and is read with `lda f:save_table, x`.
; The same lengths, added up, so the saved game in the SRAM can be walked
; without looking at the table again. It is duplicated on purpose and **the
; ROM checks it**: `save_game` compares against what `save_copy`
; ended with and panics if they differ. Duplicating a number nobody verifies
; is the kind of bug this repo has already paid for three times.
; Where the HP land, `FAR_HP`, which the slot screen reads for the leader's:
; the sum cut at that line, and the whole one goes on from it, so the two
; cannot disagree.
SAVE_HP = 2 + 2 + 1 + 2 + 2 + 2 + 6 + 3 + 1 + TINT_FADE_BYTES + 5 + 3 + SWITCH_BYTES + FG_SAVED_BYTES + 3 * SYS_SONG_BYTES + 4 + 1 + 4 + 2 + 1 + 1 + 1 + 1 + VARIABLES_N * 2 + 1 + ITEMS_N + ITEMS_N + 1 + 1 + ACTORS_N * 10
SAVE_BYTES = SAVE_HP + ACTORS_N * 2 + ACTORS_N * 2 + ACTORS_N + ACTORS_N * 8 + 4 + FAR_COUNTS_BYTES + SKILL_BYTES + EXP_K * GROWTH_BYTES + 4 + 6 + WEATHER_SAVED + WINDOW_SAVE_BYTES + NAME_SCREEN * TYPED_BYTES + FACE_ACTORS_N + NAME_SLOTS + EXP_K * 4
; Where the party lands inside the saved game: after the position, the
; direction, the cell and the map. The slot screen reads it from the SRAM to
; show the leader's name and the faces. It is the same sum as above, cut at the
; table's sixth line; if `save_table` changes order, this changes with it.
SAVE_PARTY      = 2 + 2 + 1 + 2 + 2 + 2   ; the map takes two since its
                                          ; index is sixteen bits
SAVE_PARTY_N = SAVE_PARTY + 4

; The slot's bank of the SRAM window in A8, and in X its offset inside that
; bank, which is zero: see `SRAM_STRIDE`. The callers index with X as they
; did when four slots shared a bank, so a slot's fields are still
; `SRAM_MAGIC, x` and the like. `slot` is on the direct page, so any data
; bank will do.
.proc slot_bank
.a8
.i16
    ldx #$0000
    lda slot
    clc
    adc #SRAM_BANK
    rts
.endproc

; Walks `save_table` copying each stretch. A brings the DMAP: $80 saves
; —from the WRAM window to the SRAM— and $00 loads. Leaves in `temp` where the
; saved game ended inside the SRAM.
.proc save_copy
.a8
.i16
    sta DMAP0
    lda #$80
    sta BBAD0                   ; the other side is always WMDATA
    jsr slot_bank
    sta A1B0
    rep #$20
.a16
    lda #SRAM_DATA
    sta temp                    ; where the SRAM is at, inside its slot
    sep #$20
.a8
    ldx #$0000                  ; where the table is at
other:
    rep #$20
.a16
    lda f:save_table + 2, x
    beq ready                   ; zero length: the table is over
    sta DAS0L
    lda temp
    sta A1T0L
    clc
    adc DAS0L
    sta temp
    lda f:save_table, x
    sta WMADDL                  ; the WRAM, which is always in bank 0
    sep #$20
.a8
    stz WMADDH
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    txa
    clc
    adc #4
    tax
    sep #$20
.a8
    bra other
ready:
.a16
    sep #$20
.a8
    rts
.endproc

; The CRC-16 of the saved game's bytes in the SRAM, in `temp + 2`: the
; CCITT one —polynomial $1021, from $FFFF, the bits from the top—, a byte at
; a time with `crc16_table`. It needs the data bank already set to the SRAM,
; and clobbers X and Y.
;
; **A CRC and not a sum** since 2026-11-29: `save_game` writes the data
; first and the header after it, so a slot cut in the middle of the copy
; —the power gone, or the FX Pak taking its image while the ROM writes— keeps
; the old header over data that is half new, and it is the checksum that has
; to see it. An additive sum does not see two bytes swapped, nor a run that
; adds the same as the one it replaced; a CRC-16 sees any burst of up to
; sixteen bits and all but one in 65,536 of the rest. The slot screen
; computes it for every slot it opens with —see `slot_state`—, so its
; speed counts: a table of 512 bytes and some forty cycles a byte, where
; the bit by bit loop takes three times as many.
;
; **It walks the slot from its base with Y**, not from X: the slot's offset
; is zero, since each slot has its bank —see `slot_bank`—, and X is the
; table's index.
;
; **The index goes from zero and the base supplies the address.** Written the
; other way round —`ldy #SRAM_DATA` and then `lda $0000, y`— it looks the
; same and it is not: the operand `$0000` fits in a byte, so the assembler
; picks direct page, and the loop ended up adding **low WRAM** instead of the
; SRAM. What kept it hidden is that the bug is **symmetric**: saving and
; loading both added up the same garbage, so as long as the WRAM did not
; change between one and the other the numbers matched, as at snes9x's
; startup. Three reports from taro and an `xfail` were all this bug.
.proc save_checksum
.a8
.i16
    rep #$20
.a16
    lda #$FFFF
    sta temp + 2
    ldy #$0000
byte:
    ; The table's entry is the CRC's high byte with the data's: a sixteen-bit
    ; `eor` against the SRAM takes the next byte too, in the high half, and
    ; the `and` drops it. On the last byte that is the one after the saved
    ; game, which is the slot's or the ROM's, and is read and not used.
    lda temp + 2
    xba                         ; the high byte, low
    eor SRAM_DATA, y            ; the base does not fit in a byte: absolute,
                                ; and the data bank is the SRAM
    and #$00FF
    asl a                       ; two bytes per entry
    tax
    lda temp + 2
    xba
    and #$FF00                  ; the CRC shifted a byte up
    eor f:crc16_table, x
    sta temp + 2
    iny
    cpy #SAVE_BYTES
    bne byte
    sep #$20
.a8
    rts
.endproc

; The CRC-16 of each byte value, as `save_checksum` takes it: computed by
; the assembler, so there is no generated file nor a second place to write
; the polynomial. In FAR4, which has the room FAR3 does not.
.pushseg
.segment "FAR4"
crc16_table:
.repeat 256, I
    .scope
    c .set I << 8
    .repeat 8
        c .set ((c << 1) & $FFFF) ^ ((c >> 15) * $1021)
    .endrepeat
    .word c
    .endscope
.endrepeat
.popseg

; Saves the game. It is what `OP_SAVE` does, that is, the `OpenSaveMenu` of
; the Lashe City save point.
.proc save_game
.a8
.i16
    ; **What gets saved of the music is `song_current`, and not what sounds**:
    ; it says neither `music_off`, which is 1 with an MSU-1 track playing, nor
    ; where it was playing from, so on loading `music_start` picks the track or
    ; the SPC700 depending on whether there is an MSU-1. It is caught by
    ; `test_the_saved_game_comes_back_with_its_song`.
.if ::DEBUG_SCREEN
    jsl f:dbg_unforce          ; the game's tint, timer and weather, not
.endif                          ; the debug screen's: see debug_switches.s
    ; One save more, and this one carries it: `IncSaveCount` before writing, as
    ; `Scene_Save` does.
    rep #$20
.a16
    lda f:FAR_LENGTH + .loword(far_saves)
    inc a
    sta f:FAR_LENGTH + .loword(far_saves)
    sep #$20
.a8
    lda #$80                    ; from the WRAM window to the SRAM
    jsr save_copy
.if ::DEBUG_SCREEN
    jsl f:dbg_force
.endif
    ; What was copied has to be what `SAVE_BYTES` says. Otherwise the sum
    ; would look at another stretch and the slot would stay invalid forever
    ; without saying why.
    rep #$20
.a16
    lda #(SRAM_DATA + SAVE_BYTES)
    cmp temp                    ; where the copy should have ended
    sep #$20
.a8
    beq square
    jml enter_panic + FAST
square:
    ; The magic and the sum are what say the slot is valid. The data bank moves
    ; to the SRAM: it is the only way to address it without a pointer on the
    ; direct page, which is full.
    ;
    ; The slot's offset travels in X: in LoROM, with the bank at $70, an `lda`
    ; of the slot's offset read the SRAM. In ExHiROM the SRAM's banks also
    ; have the low WRAM, and the offset is zero since each slot has its bank.
    jsr slot_bank
    phb
    pha
    plb
    phx
    jsr save_checksum           ; clobbers X and Y
    plx
    rep #$20
.a16
    lda temp + 2
    sta SRAM_CHECKSUM, x
    lda #SAVE_BYTES
    sta SRAM_BYTES, x
    lda #GAME_SIGNATURE
    sta SRAM_SIGNATURE, x
    sep #$20
.a8
    lda #.strat(SRAM_MAGIC_TEXT, 0)
    sta SRAM_MAGIC, x
    lda #.strat(SRAM_MAGIC_TEXT, 1)
    sta SRAM_MAGIC + 1, x
    lda #.strat(SRAM_MAGIC_TEXT, 2)
    sta SRAM_MAGIC + 2, x
    lda #.strat(SRAM_MAGIC_TEXT, 3)
    sta SRAM_MAGIC + 3, x
    ; And which build wrote it: see build_id.s. From the slot's offset,
    ; which is zero —see `slot_bank`—, so the ROM's id is read with the
    ; same X.
    phx
id:
    lda f:BUILD_ROM_ID, x
    sta SRAM_BUILD, x
    inx
    cpx #BUILD_ID_BYTES
    bne id
    plx
    plb
    ; With a `.msu` the FX Pak writes the SRAM to its card only while no
    ; track plays: without this, a game saved with its song on a track was
    ; lost when the console was turned off. See `msu_save_flush`.
    jsl f:msu_save_flush
    rtl
.endproc

; If the SRAM has a saved game, loads it and returns A nonzero. It runs at
; startup, before loading the map: the switches decide which page is active in
; each event, so they have to be set before.
.proc load_game
.a8
.i16
    jsr slot_bank
    phb
    pha
    plb
    jsr slot_of_this_format
    beq none
    phx
    jsr save_checksum           ; clobbers X and Y
    plx
    rep #$20
.a16
    lda temp + 2
    cmp SRAM_CHECKSUM, x
    sep #$20
.a8
    bne none
    ; Which build wrote it, beside the ROM's in the WRAM, for the debug
    ; screen and the savestates: see build_id.s. From the slot's offset,
    ; zero, as `save_game` writes it.
    phx
id:
    lda SRAM_BUILD, x
    sta f:BUILD_RAM_SAVE, x
    inx
    cpx #BUILD_ID_BYTES
    bne id
    plx
    plb
    lda #$00                    ; from the SRAM to the WRAM window
    jsr save_copy
    ; The weather's type and strength came with it, over the RAM: they are
    ; asked for as a `WeatherEffects` would, with no such weather before, so
    ; `weather_set` starts the drops, or the sandstorm.
    lda f:WEATHER_L
    sta temp
    lda f:WEATHER_L + 1
    sta temp + 1
    lda #$FF
    sta f:WEATHER_L
    CALL0 weather_set
    ; The panorama's state came with it, and the map's load would put the
    ; map's back: see `pano_find`.
    lda #$01
    sta f:PANO_KEEP
    rtl
none:
    plb
    lda #$FF
    sta slot                    ; the sentinel: no saved game loaded
    lda #$00
    rtl
.endproc

; Whether the slot holds a saved game **of this format**: the magic, the length
; and the signature. Returns A = 1 if so and 0 if not, with Z according to A
; —the final `lda #` leaves it—. It needs the data bank at the SRAM and X with
; the slot's offset, and does not touch X.
;
; It is used by the slot screen and by `load_game`, and it is a single
; routine so both answer the same: a saved game from another build looks empty
; and does not load. If only the load rejected it, the screen would show the
; name and level read from a format that is not its own —garbage— and picking
; it would start from scratch without saying why. The checksum is looked at
; after it, by both too: see `slot_state`.
;
; The magic is compared against immediates and not against a ROM table
; because with the data bank at the SRAM there is no way to read the ROM: the
; assembler has no long addressing and the direct page is full.
.proc slot_of_this_format
.a8
.i16
    lda SRAM_MAGIC, x
    cmp #.strat(SRAM_MAGIC_TEXT, 0)
    bne no
    lda SRAM_MAGIC + 1, x
    cmp #.strat(SRAM_MAGIC_TEXT, 1)
    bne no
    lda SRAM_MAGIC + 2, x
    cmp #.strat(SRAM_MAGIC_TEXT, 2)
    bne no
    lda SRAM_MAGIC + 3, x
    cmp #.strat(SRAM_MAGIC_TEXT, 3)
    bne no
    rep #$20
.a16
    lda SRAM_BYTES, x
    cmp #SAVE_BYTES
    bne no_16
    lda SRAM_SIGNATURE, x
    cmp #GAME_SIGNATURE
    bne no_16
    sep #$20
.a8
    lda #$01
    rts
no_16:
.a16
    sep #$20
.a8
no:
    lda #$00
    rts
.endproc

; The cell where the saved game was left, set as the map's entry: it is how a
; door tells `enter_map` where to place the hero. It is used by startup
; —when the ROM carries no title and the saved game loads by itself— and by
; the title menu when the player chooses to continue. It used to be written
; only in startup, and copying it to the menu would have been the second place
; to get it wrong.
.proc save_entry
.a8
.i16
    rep #$20
.a16
    lda tile_x
    sta entry_x
    lda tile_y
    sta entry_y
    sep #$20
.a8
    rtl
.endproc


; --- the page that was running when the game was saved ----------------------
;
; RM2k's saved game carries the foreground interpreter: `SaveEventExecState`,
; the stack of frames with each one's commands, the index of the next one
; and its event —`foreground_event_execstate` in easyrpg's `game_map.cpp`—.
; Loading it, the page that ran the `OpenSaveMenu` goes on with the command
; after it: Vampires Dawn saves in the middle of its intro with the screen
; tinted black, and what brings it back is the rest of that page.
;
; Here that is `FG_ACTIVE` to `FG_FACE`, in common_events.s right before
; the call stack, and copied by `save_table` with it as one line: whether
; there is a page, its `code_ptr` and cursor, whose page it is, which map's
; bytecode `CODE_CARRY` holds —the page may have come from another map with
; a `Teleport`: see `code_carry_before`—, and the face the page holds until
; it ends —see `face_forget`—. They are copies and not the variables
; themselves because loading writes the save before the map is loaded, and
; `enter_map` has to load it with no page running: with one,
; `code_carry_before` would read its bytecode from a WRAM that does not hold
; it yet, and `clear_waits` puts `ev_running` at none. The call stack does
; go as it is: nothing reads it with no page running.
;
; A code pointer into WRAM or the cartridge is safe to save: a saved game
; from another build does not load —`slot_of_this_format`—, and in this one
; a map's bytecode lands at the same address every time it is loaded.
;
; Only the foreground's, and only from `OpenSaveMenu`: a save from the pause
; menu has no page running. RM2k also saves each map event's parallel page;
; here those start over with the map, as after any teleport.
;
; `FG_ACTIVE` is 1 only while the slot screen is up and between a load and
; `fg_resume`: boot clears it, and so do `save_menu` and `fg_resume` after
; it, so a save from the menu says "none" and a new game finds none.
.pushseg
.segment "FAR4"

; `OpenSaveMenu`, for `op_save` in bank 0, with Y on the command after it:
; the page into the `FG_` copies, the slot screen in save mode and, if a
; slot is picked, the save to it. Then the cursor's colours and an erased
; map come back; `op_save` puts the map back. A parallel page's or a troop
; page's —`pair_ev` not `$FF`— is not the foreground's, and saves none, as
; their state is not saved either.
.proc save_menu
.a8
.i16
    lda pair_ev
    cmp #$FF
    bne the_screen
    rep #$20
.a16
    tya
    sta f:FG_CUR
    lda code_ptr
    sta f:FG_CODE
    lda f:ev_running
    sta f:FG_RUNNING
    lda f:CARRY_MAP
    sta f:FG_CARRY
    lda f:MSG_FACE
    sta f:FG_FACE
    sep #$20
.a8
    lda code_ptr + 2
    sta f:FG_CODE + 2
    lda f:MSG_FACE_RIGHT
    sta f:FG_FACE + 2
    lda #1
    sta f:FG_ACTIVE
the_screen:
    lda #1                      ; save mode
    jsl f:slots_screen
    cmp #$FF
    beq cancelled
    sta slot
    jsl f:save_game
cancelled:
    lda #0
    sta f:FG_ACTIVE             ; it was the save's: see above
    ; The cursor's colours went in the sprites' palette 0, as on the pause
    ; menu, which puts them back the same way: see `slot_bar_upload`.
    jsl f:menu_exp_close
    jsl f:screen_unerase        ; the map comes back even if an event erased it
    rtl
.endproc
.assert MSG_FACE_RIGHT = MSG_FACE + 2, lderror, "the face is copied as three bytes"

; At the end of boot, with the map loaded —the saved game's, or a new
; game's—: the page the loaded game carries goes on, on the loop's first
; frame, as `Scene_Map` does with `foreground_event_execstate`. The map's
; autostart pages were marked by `enter_map` and wait for it to end, as in
; RM2k.
.proc fg_resume
.a8
.i16
    lda f:FG_ACTIVE
    bne has
    rtl
has:
    lda #0
    sta f:FG_ACTIVE
    rep #$20
.a16
    lda f:FG_CODE
    sta code_ptr
    lda f:FG_CUR
    sta ev_cur
    stz ev_waiting
    lda f:FG_RUNNING
    sta f:ev_running
    lda f:FG_CARRY
    sta f:CARRY_MAP
    lda f:FG_FACE
    sta f:MSG_FACE
    sep #$20
.a8
    lda f:FG_CODE + 2
    sta code_ptr + 2
    lda f:FG_FACE + 2
    sta f:MSG_FACE_RIGHT
    lda #1
    sta ev_active
    ; And the bytecode of a page that came from another map, which loading
    ; the saved one did not bring: nothing if `CARRY_MAP` is none.
    jsl f:code_carry_after + FAST
    rtl
.endproc
.popseg
