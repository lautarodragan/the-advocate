.segment "LOOSE_big_picture_rows"
.a8
.i16

; --- the rows a big picture scrolls over ---------------------------------------
;
; The layer's tilemap goes round: 32 rows of cells, 256 lines, or 64 for a
; picture taller than that —BG1SC's size bits—. **What the scroll up and down
; brings past either end of it is nothing**, as in RM2k, since 2026-12-26:
; its rows in VRAM are those of the **canvas** —what the converter drew, the
; screen and the picture— from BIG_TOP on, and as the scroll reaches one, it
; goes up where the one that left on the other side was: the canvas's own, or
; a blank one past its ends. Row `r` of the canvas goes in row `r` modulo 32,
; or 64, so the scroll is the canvas's line whatever is up. Until then a
; picture as tall as the screen that slid down out of it came in again at the
; top past 32 lines, and went round.
;
; **The canvas's rows come from BIG_MAP**, the tilemap `big_load` left there:
; 64 bytes a row, and 64 more of the second screen, what a wave brings in
; past the sides. It is all a row takes, its tiles being in VRAM, so
; everything else of the layer —the small pictures over it, the slide, the
; waves— goes on as it was. The pieces of `big_piece` are not in it: they
; are over a backdrop no move scrolls.
;
; **BIG_ROWS_RATE rows a vblank at most**, 32 lines of scroll a frame. A move
; that outruns that —a jump, mostly— takes the screen off and brings all of
; them again, `big_rows_reach`: a black frame, as showing it is. Not past
; where nothing is left of the canvas on the screen: every row is blank there,
; however far it goes, and `big_rows_seen` stops.
;
; One with a texture has a screen of its own, in VRAM's upper half, and its
; rows go in it until the zoom starts: mode 7's plane does not go round. See
; big_picture_zoom.s.
BIG_ROWS_RATE = 4
BIG_ROWS_SEEN = 29              ; the rows the screen shows, mid-scroll
.assert BIG_WIDE_TALL = 3, error, "big_rows_entry reads BG1SC's size bits"
.assert BIG_MAP_BYTES = 2 * 32 * 64, error, "BIG_MAP is not two screens of 32 rows"
.assert ^BIG_MAP = $7F, error, "BIG_MAP is not in bank $7F"

; Of the picture that is up: X = its entry; temp, how many rows are in VRAM;
; temp + 2, the last row of the canvas worth having at the screen's top; and
; Y, how many go up in a vblank. The carry set if its rows are nobody's: mode
; 7 is on screen, or the window has them. Enters with A at eight bits and
; leaves it at sixteen.
.proc big_rows_entry
.a8
.i16
    lda f:BIG_FLAGS
    and #BIG_TEXTURE
    beq mode_1
    lda f:BIG_M7_SHOW
    beq mode_1                  ; BIG_M7_STILL, and not BIG_M7_SPENT
    rep #$20
.a16
    sec
    rts
mode_1:
    rep #$20
.a16
    lda f:BIG_IMG
    asl a
    asl a
    asl a
    asl a
    asl a                       ; BIG_ENTRY bytes each, as `big_entry`
    tax
    lda #32
    sta temp
.ifdef BIG_FED_LAYERS
    lda f:big_table + BE_SIZE, x
    and #BIG_FED
    beq plain
    lda f:big_table + BE_FED_ROWS, x
    ldy #BIG_FED_RATE
    bra last
plain:
.endif
    lda f:big_table + BE_SIZE, x
    and #$0002                  ; two screens, one under the other
    beq one
    asl temp
one:
    lda temp
    ldy #BIG_ROWS_RATE
last:
    ; Past its rows, and past those of the last ones that would still be
    ; in VRAM: with that one at the top, none is.
    clc
    adc temp
    sec
    sbc #BIG_ROWS_SEEN
    sta temp + 2
    clc
    rts
.endproc
.assert BIG_M7_STILL = 0, error, "big_rows_entry asks for BIG_M7_STILL with a `beq`"

; A16 = the row of the canvas the screen's first line is in, as
; `big_rows_entry` left X and temp: the scroll the vblank writes —BE_VOFS plus
; BIG_Y— is the line before it, which the PPU skips. No further than where
; every row in VRAM is past an end of the canvas.
.proc big_rows_seen
.a16
.i16
    lda f:big_table + BE_VOFS, x
    sec
    adc f:BIG_Y
    bmi above
    lsr a
    lsr a
    lsr a
    cmp temp + 2
    bcc done
    lda temp + 2
done:
    rts
above:
    sec                         ; its sign, for the shift
    ror a
    sec
    ror a
    sec
    ror a
    clc
    adc temp
    bcs near                    ; not past the rows above the canvas
    lda #0
near:
    sec
    sbc temp
    rts
.endproc

; From `big_load`, with its tilemap and its tiles up and the screen off: the
; rows around the screen, if they are not the tilemap's —it was scrolled
; when a battle took the screen— or if it is fed.
.proc big_rows_load
.a8
.i16
    jsr big_rows_entry
.a16
    bcs done
    lda #0
    sta f:BIG_TOP
.ifdef BIG_FED_LAYERS
    lda f:big_table + BE_SIZE, x
    and #BIG_FED
    bne bring
.endif
    jsr big_rows_seen
    pha
    lda temp
    sec
    sbc #BIG_ROWS_SEEN
    cmp 1, s                    ; a row above the canvas is past it too
    pla                         ; which keeps the carry
    bcs done
bring:
    jsr big_rows_all
done:
    sep #$20
.a8
    rtl
.endproc

; Every row, from one above the screen's first, with the screen off and VMAIN
; at $80. Enters as `big_rows_entry` leaves, and leaves with A at sixteen bits.
.proc big_rows_all
.a16
.i16
    jsr big_rows_seen
    dec a
    sta f:BIG_TOP
    ldy temp
each:
    pha
    phy
    jsr big_row
    ply
    pla
    inc a
    dey
    bne each
    rts
.endproc

; After the scroll moved, outside the vblank: if what the next vblank can
; bring does not reach the screen, the screen goes off and all the rows go up
; again around it. It comes back on in the next vblank, as after `big_load`.
.proc big_rows_reach
.a8
.i16
    jsr big_rows_entry
.a16
    bcs in_reach
    jsr big_rows_seen
    sec
    sbc f:BIG_TOP               ; the rows in VRAM above the screen's first
    pha
    tya
    clc
    adc 1, s
    sta 1, s                    ; with as many more as go up
    tya
    asl a
    adc temp                    ; the carry is clear: a few rows
    sec
    sbc #BIG_ROWS_SEEN
    cmp 1, s
    pla                         ; which keeps the carry
    bcs in_reach
    sep #$20
.a8
    jsl f:big_dark
    lda #$80
    sta VMAIN
    rep #$20
.a16
    jsr big_rows_all
in_reach:
    sep #$20
.a8
    rtl
.endproc

; In the vblank, from `big_hofs`: the rows the scroll brought to the screen's
; edge, as many as `big_rows_entry` says at most.
.proc big_rows_vblank
.a8
.i16
    lda #$80
    sta VMAIN
    jsr big_rows_entry
.a16
    bcs done
each:
    jsr big_rows_seen
    sec
    sbc f:BIG_TOP
    bmi above                   ; the screen's first row is above them
    clc
    adc #BIG_ROWS_SEEN - 1
    cmp temp
    bcc done                    ; and its last one within them
    lda f:BIG_TOP               ; the row below them, where the top one was
    inc a
    sta f:BIG_TOP
    clc
    adc temp
    dec a
    bra row
above:
    lda f:BIG_TOP
    dec a
    sta f:BIG_TOP
row:
    phy
    jsr big_row
    ply
    dey
    bne each
done:
    sep #$20
.a8
    rtl
.endproc

; Row A16 of the canvas of the entry at X, into the row of VRAM it goes in: in
; a vblank or with the screen off, VMAIN at $80 and temp as `big_rows_entry`
; left it. Enters and leaves with A at sixteen bits; keeps X and temp.
.proc big_row
.a16
.i16
.ifdef BIG_FED_LAYERS
    pha
    lda f:big_table + BE_SIZE, x
    and #BIG_FED
    beq plain
    pla
    jmp big_fed_row
plain:
    pla
.endif
    pha                         ; 1, s: the row
    cmp temp
    bcs blank                   ; above the canvas —negative— or below it
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 entries
    adc #.loword(BIG_MAP)       ; the carry is clear
    sta A1T0L
    lda #$1801                  ; to VMDATA, a word at a time
    sta DMAP0
    sep #$20
.a8
    lda #^BIG_MAP
    bra bank
blank:
.a16
    lda #.loword(big_zero)
    sta A1T0L
    lda #$1809                  ; the same, from a word that stays
    sta DMAP0
    sep #$20
.a8
    lda #^big_zero
bank:
    sta A1B0
    lda f:BIG_FLAGS
    and #BIG_TEXTURE
    rep #$20                    ; which keeps Z
.a16
    bne hybrid
    jsr place
    ora #BIG_VRAM_MAP
    pha
    jsr send
    pla
    tay
    lda f:big_table + BE_SIZE, x
    lsr a
    bcc done                    ; a second screen beside it?
    lda DMAP0
    and #$0008
    bne same                    ; blank: the word stays
    lda A1T0L                   ; past the row: to the one of the second
    clc
    adc #$0800 - 64
    sta A1T0L
same:
    tya
    ora #$0400
    bra last
hybrid:
    jsr place
    ora #BIG_HYBRID_MAP         ; one screen
last:
    jsr send
done:
    pla
    rts

; A16 = the first word of the tilemap's row of the row under the return
; address, from the tilemap's first.
place:
    lda temp
    dec a
    and 3, s
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 entries a row
    rts

; A row's 64 bytes, to VRAM word A16.
send:
    sta VMADDL
    lda #64
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    rts
.endproc

.ifdef BIG_FED_LAYERS
; --- the layer fed row by row ---------------------------------------------------
;
; **A picture a move scrolls up or down is kept whole however tall**, since
; 2026-12-23: where its canvas does not fit the layer —64 rows of cells,
; 1024 tiles— the cartridge carries it row by row, and the console keeps
; in VRAM the 32 rows around the screen, bringing one in as the scroll
; reaches it, as above, with its tiles. The Longing Ribbon's credits are a
; picture of 939 lines that
; goes up from below the screen for 56 seconds, 139 rows of cells with the
; screen it starts under; until then it was cut to the screen where it is
; shown, which is nothing of it, and the credits were a black screen.
;
; **The layer's 1024 tiles are 32 rows of 32, and its tilemap 32 rows**:
; row `r` of the canvas owns the tiles and the tilemap row of `r` modulo
; 32, as does every row 32 above or below it, which is never on the screen
; with it —the screen is 28 rows, 29 mid-scroll—. So a row is fed the same
; way wherever the layer was and whichever way it goes: its tiles, the
; distinct ones of its 32 cells, to the 32 it owns, and its 32 entries,
; which already name them, to its row of the tilemap. Two uploads from the
; cartridge, 1088 bytes at most. The
; rows are `big_fed_section`'s in rm2k-snes-mapdata, and which pictures are
; fed is `rises`' in rm2k-snes/convert/src/pictures.rs.
;
; **A row that draws nothing has no record**, and neither do the rows above
; and below the canvas: the console blanks the
; row's first tile and names it in its 32 entries.
;
; **Up to BIG_FED_RATE rows a vblank**, sixteen lines of scroll a frame, and
; a move that outruns that is a black frame.
;
; Such a layer is alone: every tile is its own, so no small picture stays
; over it, and it neither slides nor zooms. Messages go over it as over any
; other, in BG2.
BIG_FED      = $10              ; in the entry's BE_SIZE
BE_FED_ROWS  = 18               ; word: the rows of its canvas
BIG_FED_ROWS = 32
BIG_FED_RATE = 2
.assert BE_FED_ROWS = BE_M7_TILES, error, "a fed layer's rows are where a texture's tiles would be"
.assert BIG_FED & (BIG_KEEPS | BIG_LOW | BIG_LOWER_SEEN | BIG_WIDE_TALL) = 0, error, "BIG_FED is a bit of its own"

; Row A16 of the canvas of the fed entry at X, into the tiles and the tilemap
; row it owns: as `big_row`.
.proc big_fed_row
.a16
.i16
    pha                         ; 1, s: the row
    and #BIG_FED_ROWS - 1
    xba
    asl a                       ; 512 words of tiles a row
    sta VMADDL
    lda #$1801                  ; to VMDATA, a word at a time
    sta DMAP0
    lda 1, s
    cmp f:big_table + BE_FED_ROWS, x
    bcs outside                 ; above the canvas —negative— or below it
    asl a
    adc 1, s                    ; three bytes a row: the carry is clear
    tay
    lda f:big_table + BE_MAP, x
    sta source
    sep #$20
.a8
    lda f:big_table + BE_MAP + 2, x
    sta source + 2
    rep #$20
.a16
    lda [source], y             ; its record
    pha
    iny
    iny
    sep #$20
.a8
    lda [source], y
    rep #$20
.a16
    bne drawn                   ; `rep` keeps Z: no bank is no record
    pla
outside:
    ; Nothing to draw: its first tile blank, and its entries naming it.
    lda #.loword(big_fed_blank)
    sta A1T0L
    lda #32
    sta DAS0L
    sep #$20
.a8
    lda #^big_fed_blank
    sta A1B0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    jsr map_row
    ldy #32
blank:
    sta VMDATAL
    dey
    bne blank
    pla
    rts
drawn:
    sep #$20
.a8
    sta source + 2
    sta A1B0
    rep #$20
.a16
    pla
    sta source
    clc
    adc #1 + 64                 ; its tiles, past their count and the entries
    sta A1T0L
    lda [source]
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 bytes each
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    jsr map_row
    lda source
    inc a
    sta A1T0L
    lda #64
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    pla
    rts

; VMADD at the tilemap row of the row under the return address, and A16 the
; first tile it owns.
map_row:
    lda 3, s
    and #BIG_FED_ROWS - 1
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 entries a row, and 32 tiles
    pha
    ora #BIG_VRAM_MAP
    sta VMADDL
    pla
    rts
.endproc
.assert BIG_FED_ROWS * 32 = $400, error, "a fed layer's 32 rows are BG1's one screen"
.endif
