; --- the shades: translucent decorations above the hero, in BG3 --------------
;
; RM2k draws a translucent event over the map at 62 % —opacity 159 of
; 255—: Vampires Dawn's shadows over its floors, a beam of light through a
; window, `chara_01`'s greys. The converter takes the ones that never move,
; animate nor change above the hero as the map's **shades** —`shade` in
; `decor.rs` of Wally— and draws them alone, at 2 bits, into BG3: the map
; goes in mode 1 —the ground at 4 bits in BG1, the layer above at 4 bits
; in BG2 as in mode 3— and the colour math blends BG3 over it, as a veil
; with holes (veil.s): the map, the layer above and the characters on the
; main screen, BG3 alone on the subscreen, and the math —add and halve— on
; BG1, BG2 and the backdrop. Where a shade is drawn, the map comes out at
; half under it; where BG3 has nothing, the hardware adds the black fixed
; colour **without halving**, and the map comes out as it is. The objects
; are off the math: no character is darkened, the hero (taro's, 2026-12-04)
; nor the others. RM2k darkens them all.
;
; **What is veil.s's**: the blend is the veil's, always up and seen on a
; map with shades —`VEIL_SHADE`, from `veil_find`—, so `veil_blend` writes
; the screens every vblank and `veil_hdma_build` puts the plain ones back
; on the message window's lines, where with BG3 off the subscreen the
; window comes out whole. And what that loses is the veil's too: the one
; colour math is the shades', so the translucent pictures and the hero's
; feet in a bush are opaque on such a map.
;
; **BG3's tilemap is the map's moving window** —map_window.s—: a map is
; bigger than 64x32 cells, so BG3 streams with the ground. Each block
; carries its four BG3 cells in WRAM, behind the block table and its
; passability (`map_ram` in rm2k-snes-mapdata), and `build_column` and
; `build_row` walk the grid again for them once they built the ground's
; —`shade_column`, `shade_row`, in bank 0 with them—, into strips of their
; own here, which `push_strips` uploads before the ground's: `shade_push`.
; The spare strips of a tick that built two are copied as the ground's
; are: `shade_save_column`, `shade_save_row`.
;
; What it does not do, and the converter does not ask for: a map that
; loops (wrap.s builds its strips elsewhere), one whose pages swap
; ChipSets, one whose grid stays in the cartridge. And a
; `TileSubstitution`'s redraw of the screen (`sub_bulk`) builds the ground
; and the layer above, not BG3: a substituted cell's shade is the old one
; until `sub_refresh` builds its column again.
;
; Only assembled in a cartridge with a map with shades: `shade_maps`, from
; the `.inc`. Everything here is reached with `jsl` and goes back with
; `rtl`.
.ifdef shade_maps
.pushseg
.segment "FAR4"
.a8
.i16

.pushseg
.segment "FARBSS"
SHADE_ON:     .res 2            ; 1 on a map with shades: from `shade_find`
SHADE_ENT:    .res 2            ; its record in `shade_table`
SHADE_BEHIND: .res 2            ; where its blocks' BG3 cells start, from `blocks_ptr`
SHADE_BLANK:  .res 2            ; the tilemap word of a cell with none
SHADE_MAP:    .res 2            ; BG3's tilemap in VRAM
; Where the strip being built started, for the walk over its BG3 cells:
; see `shade_mark` in map_window.s.
SHADE_P:      .res 4            ; `cells_ptr`, and a byte nobody reads
SHADE_OFS:    .res 2            ; `strip_ofs`
SHADE_SLOT:   .res 2            ; the first slot, in bytes
SHADE_LEFT:   .res 2            ; the cells inside the map
; The strips, as the ground's: this pass's and the spare ones.
SHADE_COL:    .res WINDOW_ROWS * 2
SHADE_COL_B:  .res WINDOW_ROWS * 2
SHADE_ROW:    .res WINDOW_COLS * 2
SHADE_ROW_B:  .res WINDOW_COLS * 2
.popseg

; A `shade_table` record's fields: see `panorama.rs` in rm2k-snes-mapdata.
SH_TILES   = 2
SH_BYTES   = 5
SH_VRAM    = 7
SH_BEHIND  = 9
SH_BG3SC   = 11
SH_BG34NBA = 12
SH_BLANK   = 13
SH_MAP     = 15

; Whether the map being entered has shades, with `map_current` set: from
; `veil_find`. Returns A8 at 1 if it has and 0 if not, with Z by it, and
; keeps X and the carry, which `veil_find` reads after.
.proc shade_find
.a8
.i16
    php
    phx
    rep #$20
.a16
    ldx #0
other:
    lda f:shade_table, x
    cmp #$FFFF
    beq none
    cmp map_current
    beq found
    txa
    clc
    adc #SHADE_STRIDE
    tax
    bra other
none:
    lda #0
    sta f:SHADE_ON
    bra done
found:
    txa
    sta f:SHADE_ENT
    lda f:shade_table + SH_BEHIND, x
    sta f:SHADE_BEHIND
    lda f:shade_table + SH_BLANK, x
    sta f:SHADE_BLANK
    lda f:shade_table + SH_MAP, x
    sta f:SHADE_MAP
    lda #1
    sta f:SHADE_ON
done:
    plx
    plp
.a8
    lda f:SHADE_ON
    rtl
.endproc

; The PPU for a map with shades: mode 1, BG3 its tilemap and tiles, and
; the map and the characters on the main screen. From `pano_ppu`, with
; the carry set if the map has them; X is spent.
.proc shade_ppu
.a8
.i16
    lda f:SHADE_ON
    bne on
    clc
    rtl
on:
    lda #$01
    sta BGMODE
    lda #$13                    ; BG1, BG2 and the sprites
    sta TM
    rep #$20
.a16
    lda f:SHADE_ENT
    tax
    sep #$20
.a8
    lda f:shade_table + SH_BG3SC, x
    sta BG3SC
    lda f:shade_table + SH_BG34NBA, x
    sta BG34NBA
    sec
    rtl
.endproc

; Its tiles to VRAM, with the screen off: from `load_above`, which every
; load and every return from a screen or a battle goes through —a battle
; overwrites them—. An LZ2 stream, into `LZ2_BUFFER`, as a veil's in BG3.
.proc shade_load
.a8
.i16
    lda f:SHADE_ON
    bne on
    rtl
on:
    php
    phb
    pea $0000
    plb
    plb
    rep #$20
.a16
    lda f:SHADE_ENT
    tax
    lda f:shade_table + SH_TILES, x
    pha
    sep #$20
.a8
    lda #^LZ2_BUFFER
    sta f:LZ2_BANK
    lda f:shade_table + SH_TILES + 2, x
    plx
    ldy #.loword(LZ2_BUFFER)
    jsl f:lz2_decompress + FAST
    rep #$20
.a16
    lda f:SHADE_ENT
    tax
    sep #$20
.a8
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0                   ; two registers, word by word
    lda #$18
    sta BBAD0
    lda #^LZ2_BUFFER
    sta A1B0
    rep #$20
.a16
    lda f:shade_table + SH_VRAM, x
    sta VMADDL
    lda #.loword(LZ2_BUFFER)
    sta A1T0L
    lda f:shade_table + SH_BYTES, x
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    plb
    plp
    rtl
.endproc

; BG3's tilemap at the blank cell's word, with the screen off: what the
; strips do not reach —past the map's edges, under a map smaller than the
; screen— shows nothing. From `clear_tilemaps` and `fill_columns`. The word
; is not two equal bytes, so it goes in two DMAs, the low bytes and the
; high ones, from the record's word, as `paint_clear` does.
.proc shade_clear
.a8
.i16
    lda f:SHADE_ON
    bne on
    rtl
on:
    php
    phb
    pea $0000
    plb
    plb
    rep #$20
.a16
    lda f:SHADE_MAP
    sta VMADDL
    lda f:SHADE_ENT
    clc
    adc #.loword(shade_table + SH_BLANK)
    sta A1T0L
    lda #(WINDOW_COLS * WINDOW_ROWS)
    sta DAS0L
    sep #$20
.a8
    lda #^shade_table
    sta A1B0
    stz VMAIN                   ; the address moves after the low byte
    lda #$08                    ; one register, fixed source
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda f:SHADE_MAP
    sta VMADDL
    inc A1T0L                   ; the high byte
    lda #(WINDOW_COLS * WINDOW_ROWS)
    sta DAS0L
    sep #$20
.a8
    lda #$80                    ; and after the high one
    sta VMAIN
    lda #$19
    sta BBAD0
    lda #$01
    sta MDMAEN
    plb
    plp
    rtl
.endproc

; The strips `stream_map` left built, and BG3's scroll, which is the map's:
; from `push_strips`, before it uploads the ground's and lets the
; addresses go. A strip's slot in BG3's tilemap is the ground's —both are
; the window, at multiples of 2048 words—, so it comes from `col_addr` and
; `row_addr` by a mask. A8 in and out.
.proc shade_push
.a8
.i16
    lda f:SHADE_ON
    bne on
    rtl
on:
    lda screen_x                ; the camera plus the shake, as BG1's
    sta BG3HOFS
    lda screen_x + 1
    sta BG3HOFS
    lda scroll_y
    sta BG3VOFS
    lda scroll_y + 1
    sta BG3VOFS
    lda #$01
    sta DMAP0                   ; two registers, word by word
    lda #$18
    sta BBAD0                   ; destination: VMDATAL
    lda #^SHADE_COL
    sta A1B0
    ldx col_addr_b
    beq no_column_b
    ldy #.loword(SHADE_COL_B)
    jsr column
no_column_b:
    ldx col_addr
    beq no_column
    ldy #.loword(SHADE_COL)
    jsr column
no_column:
    ldx row_addr_b
    beq no_row_b
    ldy #.loword(SHADE_ROW_B)
    jsr row
no_row_b:
    ldx row_addr
    beq no_row
    ldy #.loword(SHADE_ROW)
    jsr row
no_row:
    rtl

; X the ground's VRAM word, Y the strip.
column:
    lda #$81                    ; advance 32 words: down the column
    sta VMAIN
    rep #$20
.a16
    txa
    and #(WINDOW_COLS * WINDOW_ROWS - 1)
    ora f:SHADE_MAP
    sta VMADDL
    sty A1T0L
    lda #(WINDOW_ROWS * 2)
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rts

; A row is two runs: the right screen lives 1024 words on.
row:
    lda #$80                    ; advance one word: the row is contiguous
    sta VMAIN
    rep #$20
.a16
    txa
    and #(WINDOW_COLS * WINDOW_ROWS - 1)
    ora f:SHADE_MAP
    sta VMADDL
    tax
    sty A1T0L
    lda #WINDOW_COLS            ; slots 0 to 31, in bytes
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    txa
    clc
    adc #1024
    sta VMADDL
    lda #WINDOW_COLS            ; and 32 to 63: the channel's address
    sta DAS0L                   ; went on by itself
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rts
.endproc

; The column strip `build_column` left, to the spare, as `save_column`
; does with the ground's. A16, from it, only when there is one.
.proc shade_save_column
.a16
.i16
    lda f:SHADE_ON
    beq off
    phb
    ldx #.loword(SHADE_COL)
    ldy #.loword(SHADE_COL_B)
    lda #(WINDOW_ROWS * 2 - 1)
    mvn #^SHADE_COL, #^SHADE_COL_B
    plb
off:
    rtl
.endproc

; And the row's.
.proc shade_save_row
.a16
.i16
    lda f:SHADE_ON
    beq off
    phb
    ldx #.loword(SHADE_ROW)
    ldy #.loword(SHADE_ROW_B)
    lda #(WINDOW_COLS * 2 - 1)
    mvn #^SHADE_ROW, #^SHADE_ROW_B
    plb
off:
    rtl
.endproc

.popseg
.endif
