.segment "FAR4"

; --- the Game Over screen ----------------------------------------------------
;
; It is RM2k's `Scene_Gameover`: the image named by the LDB's `System`, the
; system's Game Over song, a fade in, and on pressing A —or START, as on the
; title— a fade out and the title screen. It is reached by three paths:
;
;   losing a battle with no defeat handler: `op_battle` records the defeat
;                destination with `game_over_record`, and `battle_start`
;                asks `game_over_if_lost` as soon as the battle finishes
;                fading to black. The map is not loaded again: in RM2k the
;                battle is erased and the image appears, without going
;                through the map
;   losing a random encounter, which is always Game Over: `game_over_always`
;   the `GameOver` command: `op_game_over` jumps to `game_over_from_map`,
;                which fades the map to black like `Scene_Map::TransitionOut`
;
; **It does not return**: it ends in `reset`, which is the title screen if
; the cartridge has one, with the saved game waiting in SRAM. That is also why
; it does not look after the stack, VRAM, the WRAM at $7F, or the audio
; package: the boot restores everything. And that is why it is entered with
; `jml`.
;
; It lives in `FAR4`, bank $FF —in bank 1 until 2026-12-19, which had no room
; left in the games that need their `.msu`—: in bank 0 there are only the entry
; points —three `jsl` and the `jml` of `op_game_over`— and the audio bridge,
; `ba_t_audio`. What it needs from bank 0 it asks for through the battle's
; bridges, which restore the data bank. **That one is 0 here, and not the
; program's**, as it was in bank 1: $FF is ROM whole, with no registers nor
; low RAM.

; How many frames each of the sixteen brightness levels lasts. They are
; easyrpg-player's: `Scene_Gameover` fades in and out in 80 frames, and the
; map is cleared with the usual fade, which is 35 —here 32, two per level—.
GO_FRAMES_SCREEN = 5
GO_FRAMES_MAP       = 2

; The PPU registers that only this screen sets to zero: the rest are named by
; registers.s. The map can come with the message window, a tint or a mosaic,
; and the battle with its own: without this they would show on top.
GO_W12SEL = $2123
GO_W34SEL = $2124
GO_TS     = $212D
GO_TSW    = $212F
GO_SETINI = $2133

; Where `screen_upload` decompresses to: the WRAM at $7F from the start. It
; is valid only during the upload —the battle and the ChipSet animation use
; that bank, and both are rebuilt afterwards—, just like `LZ2_BUFFER`. The
; 64 KB an LZ2 stream can produce fit, and it overwrites the upper half of the
; grid: Game Over is followed by the boot, and the title screen by
; `enter_map`, and both decompress it again. `test_wram_reservations.py`
; lets it through.
SCREEN_BUFFER = LZ2_BUFFER
.assert LZ2_BUFFER + $8000 = GRID_HIGH && .loword(LZ2_BUFFER) = 0, error, "a full screen's 64 KB are not the whole of $7F"
; The screen's tilemap, in VRAM words. The tiles go from $0000 and the
; heaviest image is 896 8bpp tiles, that is, up to $7000: they never get above
; that. The title puts its menu in the middle: see the `.assert` in
; `title_upload`.
SCREEN_MAP = $7C00

; `op_battle` before fighting: the defeat destination, which is six bytes
; after the troop —victory, escape, defeat, one word each—. Enters with Y on
; the troop and leaves it as it was.
.proc game_over_record
.a8
.i16
    rep #$20
.a16
    phy
    iny
    iny
    iny
    iny
    iny
    iny
    lda [code_ptr], y
    sta f:GO_LOSES
    ply
    sep #$20
.a8
    rtl
.endproc

; A random encounter: losing it is always Game Over, because there is no page
; that carries a handler.
.proc game_over_always
.a8
.i16
    lda #$FF
    sta f:GO_LOSES
    sta f:GO_LOSES + 1
    rtl
.endproc

; `ControlVars` with a count, A from `OTHER_SAVES` up: the operand, in
; `temp + 2`. Clobbers X.
.proc var_count
.a8
.i16
    sec
    sbc #OTHER_SAVES
    bne battles
    lda #OTHER_SAVES_AT
battles:
    dec a
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:FAR_LENGTH + .loword(far_battles), x
    sta temp + 2
    sep #$20
.a8
    rtl
.endproc
; `far_saves` as if it were one more, after the escapes.
OTHER_SAVES_AT = (far_saves - far_battles) / 2 + 1

; One battle more, and one more that ended as it did, as `Scene_Battle::
; EndBattle` counts them: a `TerminateBattle` is no victory, defeat nor escape.
; Clobbers A and X.
.proc battle_count
.a8
.i16
    phb
    lda #^FAR_LENGTH
    pha
    plb
    rep #$20
.a16
    inc .loword(far_battles)
    lda BA_RESULT
    and #$00FF
    asl a
    tax
    sep #$20
.a8
    jmp (by_result, x)
by_result:
    .word .loword(won), .loword(escaped), .loword(lost), .loword(ready)
won:
    ldx #far_wins - far_battles
    bra add
escaped:
    ldx #far_escapes - far_battles
    bra add
lost:
    ldx #far_defeats - far_battles
add:
    rep #$20
.a16
    inc .loword(far_battles), x
    sep #$20
.a8
ready:
    plb
    rtl
.endproc

; `battle_start`, with the battle already faded to black: if it was lost and
; the defeat destination is `BATTLE_LOSE`, it does not return. Otherwise it
; carries on as usual.
.proc game_over_if_lost
.a8
.i16
    lda f:BAT_LENGTH + BA_RESULT
    cmp #BA_DEFEAT
    bne continues
    rep #$20
.a16
    lda f:GO_LOSES
    inc a                       ; $FFFF gives zero, and `sep` does not touch Z
    sep #$20
.a8
    bne continues
    jmp game_over_black
continues:
    rtl
.endproc

; `GameOver`: the map fades to black from whatever brightness it has —it can
; be halfway through a fade— and from there, the screen.
.proc game_over_from_map
.a8
.i16
.if ::GAME_OVER_TILES = 0     ; `::`: inside a `.proc`, without it it is not constant
    jml f:reset                 ; a ROM with no image goes straight back to the title
.else
    lda #$00                    ; not `phk`: $FF has no registers
    pha
    plb
    lda #GO_FRAMES_MAP
    sta f:GO_FRAMES
    lda brightness
    sta f:GO_LEVEL
low:
    jsr go_wait
    lda f:GO_LEVEL
    beq black
    dec a
    sta f:GO_LEVEL
    sta INIDISP
    bra low
black:
    jmp game_over_black
.endif
.endproc

; The screen, with the previous one already black.
.proc game_over_black
.a8
.i16
.if ::GAME_OVER_TILES = 0     ; `::`: inside a `.proc`, without it it is not constant
    jml f:reset
.else
    lda #$00                    ; not `phk`: $FF has no registers
    pha
    plb
    lda #$80
    sta INIDISP                 ; forced blanking: VRAM is only touched this way
    stz HDMAEN                  ; without the message window
    lda #0
    sta f:GO_WAIT
    ; The song, first: its package —the song alone, see PACKAGE_GAME_OVER in
    ; rm2k-snes-audio— is uploaded with the screen black, and so it plays from
    ; the first frame of the fade, as in RM2k. With an MSU-1 track the package
    ; uploads nothing and the track plays. Which song, `ChangeSystemBGM` may
    ; have changed: see `game_over_audio` in bgm_level.s.
    jsl f:game_over_audio
    ldx #(SCREEN_GAME_OVER * SCREEN_ROW)
    jsl f:screen_decompress
    jsl f:screen_upload         ; the same row: `screen_decompress` does
                                ; not touch X

    ; The fade in.
    lda #GO_FRAMES_SCREEN
    sta f:GO_FRAMES
    lda #0
    sta f:GO_LEVEL
uploads:
    lda f:GO_LEVEL
    sta INIDISP
    jsr go_wait
    lda f:GO_LEVEL
    cmp #$0F
    beq up
    inc a
    sta f:GO_LEVEL
    bra uploads
up:
    ; And the button, which in RM2k is `Input::DECISION`: A, on the edge.
    ; START too, as on the title screen: see `title_loop`. What was pressed
    ; during the fade does not count, because `go_wait` read the
    ; controller on every frame and the edge has already passed.
    lda #1
    sta f:GO_WAIT
wait:
    jsl f:ba_t_vblank
    jsl f:ba_t_pad
    lda pad_a
    beq check_start
    lda pad_a_prev
    beq closes
check_start:
    lda pad
    eor pad_prev
    and pad
    and #PAD_START
    beq wait
closes:
    lda #0
    sta f:GO_WAIT
    ; The fade out, with the song still playing: in RM2k only the title
    ; changes it.
low:
    jsr go_wait
    lda f:GO_LEVEL
    beq black
    dec a
    sta f:GO_LEVEL
    sta INIDISP
    bra low
black:
    lda #$80
    sta INIDISP
    ; The music, silenced before the boot: the reset uploads the driver to the
    ; SPC700 again, but an MSU-1 track would keep playing during the whole
    ; boot, until the title asks for its own.
    lda #0
    sta f:MSU_PLAYING
    sta MSU_CONTROL
    lda #$FF
    jsl f:ba_t_bgm
    jml f:reset
.endif
.endproc

; The GO_FRAMES frames, reading the controller on each one. Clobbers A.
.proc go_wait
.a8
.i16
    lda f:GO_FRAMES
frame:
    pha
    jsl f:ba_t_vblank
    jsl f:ba_t_pad
    pla
    dec a
    bne frame
    rts
.endproc

; A full screen from `screens_table` —X is its row, in bytes—, in two steps:
; `screen_decompress` leaves it in `SCREEN_BUFFER`, and
; `screen_upload` takes it from there to VRAM and CGRAM.
;
; The row is: the LZ2 stream (three bytes), how many bytes of tiles and how
; many of colors (one word each) and starting at which CGRAM color (one byte).
; The stream carries the three parts back to back: the tiles, the 32x32
; tilemap and the colors. See rm2k-snes/convert/src/fullscreen.rs.
;
; Both the Game Over screen and the title use it: that is why it does not know
; which one it is uploading. It is two steps because of the title, which is
; decompressed during boot, while the BOOT_FRAMES are waited out, and only
; uploaded when shown: see `title_upload`.
;
; Decompressing does not touch VRAM, so it can be done with the screen on.
; Leaves X as it was.
.proc screen_decompress
.a8
.i16
.ifdef ::SCREEN_ROW
    phb
    lda #$00                    ; not `phk`: $FF has no registers
    pha
    plb
    phx                         ; the row
    lda #^SCREEN_BUFFER
    sta f:LZ2_BANK
    lda f:screens_table + 2, x
    pha                         ; the stream's bank
    rep #$20
.a16
    lda f:screens_table, x
    tax
    sep #$20
.a8
    pla
    ldy #.loword(SCREEN_BUFFER)
    jsl f:lz2_decompress + FAST
    plx
    plb
.endif
    rtl
.endproc

; The screen that `screen_decompress` left in `SCREEN_BUFFER`, with X on
; the same row, to VRAM and CGRAM, and the PPU set to show it on BG1 in mode
; 3, alone. Leaves the screen off: brightness is the caller's business.
.proc screen_upload
.a8
.i16
.ifdef ::SCREEN_ROW
    phb
    lda #$00                    ; not `phk`: $FF has no registers
    pha
    plb
    lda #$80
    sta INIDISP

    ; --- the tiles ---
    lda #$80
    sta VMAIN
    rep #$20
.a16
    lda #$0000
    sta VMADDL
    lda f:screens_table + 3, x
    sta DAS0L
    lda #.loword(SCREEN_BUFFER)
    sta A1T0L
    sep #$20
.a8
    lda #^SCREEN_BUFFER
    sta A1B0
    lda #$01
    sta DMAP0                   ; two registers, in words
    lda #$18
    sta BBAD0                   ; destination: VMDATAL
    lda #$01
    sta MDMAEN

    ; --- the tilemap, after the tiles ---
    rep #$20
.a16
    lda #SCREEN_MAP
    sta VMADDL
    lda #(32 * 32 * 2)
    sta DAS0L
    lda f:screens_table + 3, x
    clc
    adc #.loword(SCREEN_BUFFER)
    sta A1T0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN                  ; the bank and destination, the ones above

    ; --- the colors, after the tilemap ---
    lda f:screens_table + 7, x
    sta CGADD
    rep #$20
.a16
    lda f:screens_table + 5, x
    sta DAS0L
    lda f:screens_table + 3, x
    clc
    adc #(.loword(SCREEN_BUFFER) + 32 * 32 * 2)
    sta A1T0L
    sep #$20
.a8
    stz DMAP0                   ; one register, in bytes
    lda #$22
    sta BBAD0                   ; destination: CGDATA
    lda #$01
    sta MDMAEN

    ; --- and the PPU, with everything the map or the battle may have left ---
    lda #$03
    sta BGMODE
    lda #(SCREEN_MAP / 1024 * 4)
    sta BG1SC                   ; 32x32 tilemap
    stz BG12NBA                 ; BG1's tiles from $0000
    stz BG1HOFS
    stz BG1HOFS
    lda #$FF                    ; line vofs+1 on the first scanline: see
    sta BG1VOFS                 ; `ppu_init`
    sta BG1VOFS
    lda #$01
    sta TM                      ; the image alone: no sprites, no other layer
    ; Everything as `ppu_reset` leaves it —see `ppu_high` in bank1.s—, and
    ; not zero: TMW and CGWSEL are set only by the reset, and the map expects
    ; them that way. Game Over is followed by the reset, but the title is
    ; followed by the map: with TMW at zero the message window stopped
    ; covering the objects.
    stz GO_TS
    lda #$10
    sta TMW                     ; the mask, only for the objects, which are
                                ; not visible here
    stz GO_TSW
    stz GO_W12SEL
    stz GO_W34SEL
    stz WOBJSEL
    lda #$30
    sta CGWSEL                  ; no color math: no tint, no flash
    stz CGADSUB
    stz MOSAIC
    stz GO_SETINI
    plb
.endif
    rtl
.endproc
