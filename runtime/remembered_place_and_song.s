.segment "FAR"
.a8
.i16

; --- the memorized location and song ---------------------------------------------
;
; The bodies of `op_location` and `op_memorized_bgm`, which in bank 0 are only
; the entry: both arrive with `jsl`, with Y on their first operand, and return
; with `rtl` and the cursor advanced. They live here for space —bank 0 had
; about three hundred bytes left and the two together asked for almost two
; hundred—.
;
; Variables are read and written **directly in far RAM**, with
; `f:FAR_LENGTH + FAR_VARIABLES`, and not with `var_read` and `var_write`:
; those are called with `jsr` and do not cross banks. Writing this way is the
; same as through the window —it is the same RAM— and the refresh is flagged
; the same way as in `var_write`.

; `MemorizeLocation` and `RecallToLocation`: the hero's location in three
; variables —the map, x and y—, and the jump to whatever they say. The
; operands are the mode and the three slots. In the mode, bit 0 says which of
; the two: 0 memorize, 1 jump (`PLACE_JUMP` in the compiler); when memorizing,
; bits 7, 6 and 5 are the VAR_REFRESH of the writes of the map, x and y, in
; that order, so it is enough to shift it once per write.
;
; **In the variables the map is the RM2k id**, not the cartridge's index: any
; other page reads and writes them —the breaking floors of the recycling plant
; load 61 with a ControlVars—, so both directions go through `map_rm2k`, the
; table of ids the converter emits.
;
; Jumping returns with carry set and `jump_map`, `jump_x` and `jump_y`
; set, and `op_location` ends like a `Teleport`: it ends the frame and the
; page continues on the new map. It is `CommandRecallToLocation`, which sets
; up the same `ReserveTeleport`. To a map the cartridge does not carry **it
; does not jump, and the page continues**: jumping anywhere would be worse,
; and ending the page would leave the player not knowing why.
.proc remembered_place
.a8
.i16
    lda [code_ptr], y           ; the mode
    iny
    sta temp + 1
    lsr a
    bcs jump
    ; Memorize: the map, from the table of ids, and the hero's live cell, like
    ; class 6 of ControlVars.
    rep #$20
.a16
    lda map_current
    asl a
    tax
    lda f:map_rm2k, x
    jsr write
    lda tile_x
    jsr write
    lda tile_y
    jsr write
    sep #$20
.a8
    clc
    rtl

.a16
; A: the value, in sixteen bits. Writes it to the operand's slot and flags the
; refresh if the top bit of `temp + 1` asks for it, then shifts it.
write:
    pha
    lda [code_ptr], y           ; the slot, a word
    iny
    iny
    asl a                       ; two bytes per variable
    tax
    pla
    sta f:FAR_LENGTH + FAR_VARIABLES, x
    sep #$20
.a8
    lda temp + 1
    asl temp + 1                ; the next write's bit moves to the top
    and #VAR_REFRESH
    beq no_refresh
    lda #1
    sta refresh
    sta f:PAGE_LOOK
no_refresh:
    rep #$20
.a16
    rts

.a8
jump:
    rep #$20
.a16
    jsr read                    ; the RM2k id of the map
    ldx #0
seek:
    cmp f:map_rm2k, x
    beq found
    inx
    inx
    cpx #MAP_COUNT * 2
    bcc seek
    iny                         ; not in the cartridge: the other two
    iny                         ; slots, a word each, and carry on
    iny
    iny
    sep #$20
.a8
    clc
    rtl
.a16
found:
    txa
    lsr a
    sta jump_map
    jsr read
    sta jump_x
    jsr read
    sta jump_y
    sep #$20
.a8
.ifdef TELEPORT_FACING
    stz jump_facing             ; it keeps the facing: `ReserveTeleport`'s -1
.endif
    sec
    rtl

.a16
; The variable in the operand's slot, in a 16-bit A.
read:
    lda [code_ptr], y           ; the slot, a word
    iny
    iny
    asl a
    tax
    lda f:FAR_LENGTH + FAR_VARIABLES, x
    rts

.endproc

; `MemorizeBGM` (operand 0) and `PlayMemorizedBGM` (operand 1): note down
; which song is playing in `REMEMBERED_SONG`, and put it back on. Putting it on
; returns with carry set and the song in A, and `op_memorized_bgm` plays it
; like a `PlayBGM`.
;
; Putting back the one already playing **does not restart it**, but that is
; no longer decided here: it is `music_play`, the same as any `PlayBGM`. It
; is exactly the game's case: the droid tutorial memorizes the song it
; arrived with and puts it on when leaving, and in between it does not
; change. With `(OFF)` memorized, or nothing yet —both are $FF—, it silences
; the music, as RPG_RT does: until 2026-12-19 it did nothing, and what was on
; went on. A song a `FadeOutBGM` cut is memorized: see `song_named`.
.proc remembered_song
.a8
.i16
    lda [code_ptr], y
    iny
    cmp #0                      ; explicit: so it is written down what is being tested
    bne put
    jsl f:song_named
    sta f:REMEMBERED_SONG
    rep #$20                    ; and its level, which RM2k memorizes with it
.a16
    lda f:BGM_NOW
    sta f:BGM_REMEMBERED
    lda f:BGM_NOW + 2
    sta f:BGM_REMEMBERED + 2
    sep #$20
.a8
    clc
    rtl
put:
    rep #$20
.a16
    lda f:BGM_REMEMBERED
    sta f:BGM_ASK
    lda f:BGM_REMEMBERED + 2
    sta f:BGM_ASK + 2
    sep #$20
.a8
    lda f:REMEMBERED_SONG
    cmp #SONG_TOTAL
    bcs off                     ; `(OFF)`
    sec                         ; put it on: `music_play` decides if it goes on
    rtl
off:
    phy                         ; where the bytecode goes on
    lda #$FF
    jsl f:ba_t_play             ; `battle_bgm`: the silence of `BgmStop`
    ply
    clc
    rtl

.endproc
