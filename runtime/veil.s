; --- the veil: a translucent picture over the map -----------------------------
;
; RM2k shows a picture over the whole screen half see-through —clouds that
; drift over a town, a fog, smoke— and the town stays visible under it. As a
; big picture the console would take the map off the screen —see
; big_picture.s—, so the converter makes such a picture the map's **veil**
; instead: `veil_for_map` in rm2k-snes/convert/src/pictures.rs says which,
; and Wally draws it as the map's panorama in mode 3, flattened —BG2 at
; 4 bits, where the layer above would go, and what the map draws above the
; hero raised to BG1's priority 1—, over a map drawn on black, so that BG1
; is opaque and the veil behind it is not seen while it is not up. Its
; record in `pano_table` says so with bit 3 of its flags: see `panorama.rs`
; in rm2k-snes-mapdata. Its tiles, colours, tilemap ring and loading are
; the panorama's, in pano.s; what is the veil's is here:
;
; * **where it is**: BG2's scroll, which `OP_VEIL` sets and moves —the
;   compiler works it out from RM2k's centre, see `compile_veil` in
;   rm2k-snes-events—, in 16.16 so that a `MovePicture` of ten seconds
;   moves it smoothly; `pano_where` answers it instead of the parallax;
; * **how it is drawn while it is up**: BG2 alone on the main screen, the
;   map and the characters on the subscreen, and the colour math adding the
;   two and halving, on BG2 —`veil_blend`, every vblank—. RM2k's
;   transparency is any percentage and the console's is half: the converter
;   takes a veil from 25 to 75;
; * **a veil with holes** —its colour key: Vampires Dawn's night clouds over
;   the world— the other way round: the map and the characters on the main
;   screen, BG2 alone on the subscreen, and the math on the map's side.
;   Where the veil has a hole the subscreen has nothing, and the hardware
;   adds the black fixed colour **without halving**: the map comes out as it
;   is. Its record says so with bit 4 of its flags. The characters are
;   blended only in the sprite palettes 4 to 7, the ones the colour math
;   reaches;
; * **seen or not**: RM2k fades a picture in from transparency 100 and out
;   to it, and the console has no step between nothing and half. So a show
;   or a move says whether the veil is seen at its end —`VEIL_UNSEEN` in its
;   kind, over 75—, and a move from one to the other changes it halfway
;   through. A veil up and not seen is drawn as one down;
; * **the message window's lines**: there BG2 is the window, by HDMA —see
;   `build_hdma`—, so channel 4 puts the main screen back and empties the
;   subscreen on them —`VEIL_TABLE`, from `hdma_sc`—. With nothing on the
;   subscreen the colour math adds the fixed colour, black, **and does not
;   halve** (bsnes' `Screen::above`, "blendMode && transparent"): the
;   window comes out as it is. Channel 4 is the big picture's wave, which a
;   map with its veil up does not show: a big picture puts the veil down
;   while it lasts.
;
; What it loses, and the divergence in the book says: the objects are on the
; subscreen, so every one of them —the small pictures, the rain, the timer—
; is under the veil, where RM2k draws a picture above it if its number is
; higher; the translucent pictures and the hero's feet in a bush are opaque
; while it is up, since the colour math is the veil's; and the map's tint
; goes over its colours, which are BG2's. The hero hides under roofs and
; trees by whole 8x8 cells, which is flattening's.
;
; **A veil over a panorama of the map's own**, since 2026-12-01: the
; panorama takes BG2, so the converter puts the map in mode 1 —the map
; flattened at 4 bits in BG1, the panorama at 4 bits in BG2 as in mode 3,
; and the veil at 2 bits in BG3, whole— —`Way::Veiled` in Wally,
; `WINDOW_PANORAMA_VEIL` in `vram.rs`—. Its panorama record says so with bit
; 5 of its flags, and `veil3_table` has its tiles and tilemap, which
; `veil3_load` uploads with the panorama's. All of the above holds with BG3
; for BG2 —the main screen BG3 alone while it is up, the rest on the
; subscreen—, and where it is goes to BG3's scroll in `pano_vblank`, BG2's
; being the panorama's. It needs no priority bit: up, it is alone on the
; main screen; down, BG3 is off it. Its colours are entries 16 to 31,
; BG3's palettes 4 to 7, which go with the background's and stay out of
; the tint: see `veil3_raw` in tint.s. Only in a cartridge with such a
; map: `veil_bg3_maps`, from the converter.
;
; Only assembled in a cartridge with a veil: `veil_maps` comes in the
; `.inc`, from rm2k-snes-mapdata. In the rest `op_veil` skips its operands.
.ifdef veil_maps
.pushseg
.segment "LOOSE_veil"
.a8
.i16

; `OP_VEIL`'s kinds: `VEIL_SHOW`, `VEIL_MOVE` and `VEIL_ERASE` in
; rm2k-snes/bytecode/src/events.rs.
VEIL_SHOW  = 0
VEIL_MOVE  = 1
VEIL_ERASE = 2
VEIL_UNSEEN = $80               ; or'ed into a show or a move: not seen at its end
; The record's flags: see `panorama.rs` in rm2k-snes-mapdata.
VEIL_FLAG  = $08
VEIL_HOLES = $10

.pushseg
.segment "FARBSS"
VEIL_ON:    .res 1              ; 1 on a map with a veil: from `pano_find`
VEIL_UP:    .res 1              ; 1 while it is shown
VEIL_SEEN:  .res 1              ; not 0 while it is seen: shown under 76
VEIL_NEXT:  .res 1              ; what VEIL_SEEN becomes halfway through the move
VEIL_FLIP:  .res 2              ; the frames left when it does
VEIL_HOLED: .res 1              ; not 0 on a map whose veil has holes
VEIL_HDMA:  .res 1              ; channel 4's bit while it is up and no big picture is
VEIL_X:     .res 4              ; BG2's scroll across, 16.16: the fraction, then the pixels
VEIL_Y:     .res 4              ; and down
VEIL_DX:    .res 4              ; what a move adds each frame, 16.16, signed
VEIL_DY:    .res 4
VEIL_TX:    .res 2              ; where it ends
VEIL_TY:    .res 2
VEIL_LEFT:  .res 2              ; the frames the move has left, 0 none
VEIL_T:     .res 4              ; scratch: a dividend, then the quotient
VEIL_N:     .res 2              ; and its divisor
VEIL_NEG:   .res 1
; Channel 4's table: `hdma_sc`'s stretches, each with TM and TS.
VEIL_TABLE: .res HDMA_ENTRIES * 3 + 1
.ifdef veil_bg3_maps
VEIL_BG3:   .res 1              ; not 0 on a map whose veil is BG3's
VEIL3_ENT:  .res 2              ; its record in `veil3_table`
.endif
.ifdef shade_maps
VEIL_SHADE: .res 1              ; not 0 on a map with shades: see shade.s
.endif
.popseg

.ifdef veil_bg3_maps
; The record's flag, and the screens while it is up: BG3 alone on the main
; screen, the map, the panorama and the objects on the subscreen, and the
; math on BG3.
VEIL_BG3_FLAG = $20
BG3_TM      = $04
BG3_TS      = $13
.ifdef veil_over_mode1_maps
; A veil over mode 1 —`UnderTheVeil::Mode1` in Wally—: the veil is the map's
; mode-1 panorama itself, in BG3, with the layer above in BG2. No
; `veil3_table` record: its tiles and tilemap are the panorama's, which
; `pano.s` loads and scrolls. Everything else of BG3's veil holds.
VEIL_SELF_FLAG = $40
; CGADSUB: add, halved, on BG3 and on the backdrop. A mode-1 panorama
; leaves its most drawn colour to the backdrop —`background::panorama` in
; Wally—, so a veil that is one shows that colour through BG3's holes, and
; with the math off there it came out raw: an opaque grey along the fog's
; bands (taro saw it, 2026-12-05). The veil of the veiled way has no holes,
; so on it the backdrop never reaches the main screen and the bit changes
; nothing; it is set only on a cartridge with such a veil so that the
; others are the ROM they were.
BG3_MATH    = $64
.else
BG3_MATH    = $44               ; CGADSUB: add, halved, on BG3
.endif
; A `veil3_table` record's fields: see `panorama.rs` in rm2k-snes-mapdata.
V3_TILES    = 2
V3_BYTES    = 5
V3_MAP      = 7
V3_VRAM     = 10
.endif

; Its HDMA channel, 4: the big picture's wave's, which a map with its veil
; up does not show.
HDMA_VEIL   = $10

; The main screen and the subscreen while the veil is up, and on the
; window's lines: as `ppu_init` leaves them.
VEIL_TM     = $02               ; BG2 alone
VEIL_TS     = $11               ; the map and the objects
VEIL_MATH   = $42               ; CGADSUB: add, halved, on BG2
; With holes, the other way round.
HOLED_TM    = $11               ; the map and the objects
HOLED_TS    = $02               ; BG2 alone
HOLED_MATH  = $51               ; CGADSUB: add, halved, on BG1 and the objects
PLAIN_TM    = $13
PLAIN_TS    = $00
.ifdef shade_maps
; A map's shades: the map and the characters on the main screen, BG3 alone
; on the subscreen, and the math on BG1, BG2 and the backdrop —not the
; objects: no character is darkened—. See shade.s.
SHADE_TM    = $13
SHADE_TS    = $04
SHADE_MATH  = $63               ; CGADSUB: add, halved, on BG1, BG2 and the backdrop
.endif

; Nothing up, nothing moving: on reset and on every map change, from
; `pic_clear`. RM2k erases the pictures there.
.proc veil_clear
.a8
.i16
    php
    ; A veil that was up left its main screen —the veil alone, or the map
    ; with it on the subscreen— in TM, which only `veil_blend` puts back,
    ; and only on a map with a veil: on the next map without one, in the
    ; same mode, nothing else writes it, and Vampires Dawn's Gebirge, after
    ; Schauerwald's clouds, showed nothing but its panorama (2026-12-01,
    ; `vampires-dawn-gebirge-shows-only-its-panorama` in the tasks). The
    ; next map's `pano_ppu` writes its own over this if its mode is another.
    lda f:VEIL_UP
    beq not_up
    lda #PLAIN_TM
    sta f:TM
not_up:
    lda #0
    sta f:VEIL_UP
    sta f:VEIL_SEEN
    sta f:VEIL_HDMA
    rep #$20
.a16
    lda #0
    sta f:VEIL_LEFT
    sta f:VEIL_X
    sta f:VEIL_X + 2
    sta f:VEIL_Y
    sta f:VEIL_Y + 2
    plp
    rtl
.endproc

; Whether the map being entered has a veil: from `pano_find`, with X on its
; first record, or with the carry set when it has no record. Keeps X.
.proc veil_find
.a8
.i16
    lda #0
    sta f:VEIL_HOLED
.ifdef veil_bg3_maps
    sta f:VEIL_BG3
.endif
.ifdef shade_maps
    ; A map with shades has no panorama record, and its veil is its shades,
    ; up and seen while it lasts: see shade.s.
    jsl f:shade_find            ; keeps the carry; Z if none
    sta f:VEIL_SHADE
    beq no_shade
    sta f:VEIL_UP
    sta f:VEIL_SEEN
    bra none                    ; with A at 1: VEIL_ON
no_shade:
.endif
    bcs none
    lda f:pano_table + PT_FLAGS, x
    and #VEIL_HOLES
    sta f:VEIL_HOLED
.ifdef veil_bg3_maps
    ; A veil in BG3, over the map's own panorama: see the top.
    lda f:pano_table + PT_FLAGS, x
    and #VEIL_BG3_FLAG
    beq not_bg3
    sta f:VEIL_BG3
    jsr veil3_find
    bra on
not_bg3:
.ifdef veil_over_mode1_maps
    lda f:pano_table + PT_FLAGS, x
    and #VEIL_SELF_FLAG
    beq not_self
    sta f:VEIL_BG3
    bra on
not_self:
.endif
.endif
    lda f:pano_table + PT_FLAGS, x
    and #VEIL_FLAG
    beq none
on:
    lda #1
none:
    sta f:VEIL_ON
    rtl
.endproc

.ifdef veil_bg3_maps
; Its record in `veil3_table`, by the map of the panorama record at X, into
; `VEIL3_ENT`. The converter writes one for every panorama record with
; `VEIL_BG3_FLAG`. Keeps X.
.proc veil3_find
.a8
.i16
    php
    phx
    rep #$20
.a16
    lda f:pano_table + PT_MAP, x
    sta f:VEIL3_ENT             ; the map, for the comparison
    ldx #0
other:
    lda f:veil3_table, x
    cmp #$FFFF
    beq found                   ; none: the end's, which nothing reads
    cmp f:VEIL3_ENT
    beq found
    txa
    clc
    adc #VEIL3_STRIDE
    tax
    bra other
found:
    txa
    sta f:VEIL3_ENT
    plx
    plp
    rts
.endproc

; Its tiles and its tilemap to VRAM, with the screen off: from `load_above`,
; after the panorama's, which is what every load and every return from a
; screen goes through. The tiles are an LZ2 stream, into `LZ2_BUFFER` as the
; panorama's —which went up already—; the tilemap goes from the cartridge.
; The tiles go where the record says, right after the map's own in the
; region BG1 and BG3 share, which is each map's: so they go after BG1's,
; which `load_map` uploaded already.
.proc veil3_load
.a8
.i16
    lda f:VEIL_BG3
.ifdef veil_over_mode1_maps
    and #VEIL_BG3_FLAG          ; not a veil that is the panorama itself
.endif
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
    lda f:VEIL3_ENT
    tax
    lda f:veil3_table + V3_TILES, x
    pha
    sep #$20
.a8
    lda #^LZ2_BUFFER
    sta f:LZ2_BANK
    lda f:veil3_table + V3_TILES + 2, x
    plx
    ldy #.loword(LZ2_BUFFER)
    jsl f:lz2_decompress + FAST
    rep #$20
.a16
    lda f:VEIL3_ENT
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
    lda f:veil3_table + V3_VRAM, x
    sta VMADDL
    lda #.loword(LZ2_BUFFER)
    sta A1T0L
    lda f:veil3_table + V3_BYTES, x
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    ; And its 64x32 tilemap, whole.
    rep #$20
.a16
    lda #VEIL3_VRAM_MAP
    sta VMADDL
    lda f:veil3_table + V3_MAP, x
    sta A1T0L
    lda #64 * 32 * 2
    sta DAS0L
    sep #$20
.a8
    lda f:veil3_table + V3_MAP + 2, x
    sta A1B0
    lda #$01
    sta MDMAEN
    plb
    plp
    rtl
.endproc
.endif

; `OP_VEIL`: kind, x, y, frames. Enters with Y on the operands and leaves it
; past them. On a map without a veil —a common event's body, which runs on
; any— it does nothing.
.proc veil_op
.a8
.i16
    lda f:VEIL_ON
    bne on
    rep #$20
.a16
    tya
    clc
    adc #7
    tay
    sep #$20
.a8
    rtl
on:
    lda [code_ptr], y           ; the kind
    iny
    pha
    and #VEIL_UNSEEN
    eor #VEIL_UNSEEN            ; not 0: seen at its end
    sta f:VEIL_NEXT
    pla
    and #<~VEIL_UNSEEN          ; the kind alone, and its flags
    cmp #VEIL_ERASE
    bne placed
    lda #0
    sta f:VEIL_UP
    rep #$20
.a16
    lda #0
    sta f:VEIL_LEFT
    tya
    clc
    adc #6
    tay
    sep #$20
.a8
    rtl
placed:
    pha
    rep #$20
.a16
    lda [code_ptr], y           ; x
    sta f:VEIL_TX
    iny
    iny
    lda [code_ptr], y           ; y
    sta f:VEIL_TY
    iny
    iny
    lda [code_ptr], y           ; frames
    sta f:VEIL_LEFT
    iny
    iny
    sep #$20
.a8
    pla
    cmp #VEIL_SHOW
    bne moving
    lda #1
    sta f:VEIL_UP
    rep #$20
.a16
    lda #0
    sta f:VEIL_LEFT
    sep #$20
.a8
moving:
    phy
    rep #$20
.a16
    lda f:VEIL_LEFT
    bne steps
    jsr veil_arrive             ; no frames: it is there already
    bra done
steps:
    ; Seen or not from halfway through.
    lsr a
    sta f:VEIL_FLIP
    ; Each axis: what it moves every frame, (target - now) / frames.
    lda f:VEIL_TX
    ldx #0
    jsr veil_step
    sta f:VEIL_DX
    lda f:VEIL_T + 2
    sta f:VEIL_DX + 2
    lda f:VEIL_TY
    ldx #4
    jsr veil_step
    sta f:VEIL_DY
    lda f:VEIL_T + 2
    sta f:VEIL_DY + 2
done:
    sep #$20
.a8
    ply
    rtl
.endproc

; There: the target as the position, seen or not as it ends, and no move.
; A16.
.proc veil_arrive
.a16
.i16
    lda #0
    sta f:VEIL_LEFT
    sta f:VEIL_X
    sta f:VEIL_Y
    lda f:VEIL_TX
    sta f:VEIL_X + 2
    lda f:VEIL_TY
    sta f:VEIL_Y + 2
    jsr veil_flip
    rts
.endproc

; Seen or not, as the move ends. A16.
.proc veil_flip
.a16
.i16
    sep #$20
.a8
    lda f:VEIL_NEXT
    sta f:VEIL_SEEN
    rep #$20
.a16
    rts
.endproc

; A16 the target on the axis whose position is at VEIL_X + X (0 across, 4
; down): what it moves each frame to get there in VEIL_LEFT frames, 16.16
; signed, the fraction in A and the pixels in VEIL_T + 2. Once per move.
;
; The hardware divides sixteen bits by eight, and a move lasts up to ten
; thousand tenths, so this is the long way, a bit at a time: the distance
; in 16.16, without its sign, by the frames.
.proc veil_step
.a16
.i16
    ; target << 16 - now: the fraction's word is 0 - now's.
    sec
    sbc f:VEIL_X + 2, x
    sta f:VEIL_T + 2
    lda #0
    sec
    sbc f:VEIL_X, x
    sta f:VEIL_T
    bcs no_borrow
    lda f:VEIL_T + 2
    dec a
    sta f:VEIL_T + 2
no_borrow:
    sep #$20
.a8
    lda #0
    sta f:VEIL_NEG
    rep #$20
.a16
    lda f:VEIL_T + 2
    bpl positive
    ; Negated: 0 - T, in two words.
    lda #0
    sec
    sbc f:VEIL_T
    sta f:VEIL_T
    lda #0
    sbc f:VEIL_T + 2
    sta f:VEIL_T + 2
    sep #$20
.a8
    lda #1
    sta f:VEIL_NEG
    rep #$20
.a16
positive:
    lda f:VEIL_LEFT
    sta f:VEIL_N
    ; The long division: T / N, T the quotient, A the remainder.
    phx
    lda #0
    ldx #32
each_bit:
    pha
    lda f:VEIL_T
    asl a
    sta f:VEIL_T
    lda f:VEIL_T + 2
    rol a
    sta f:VEIL_T + 2
    pla
    rol a
    bcs take                    ; past sixteen bits: over N whatever it is
    cmp f:VEIL_N
    bcc next
take:
    sec
    sbc f:VEIL_N
    pha
    lda f:VEIL_T
    ora #1
    sta f:VEIL_T
    pla
next:
    dex
    bne each_bit
    plx
    sep #$20
.a8
    lda f:VEIL_NEG
    rep #$20
.a16
    beq plus
    lda #0
    sec
    sbc f:VEIL_T
    sta f:VEIL_T
    lda #0
    sbc f:VEIL_T + 2
    sta f:VEIL_T + 2
plus:
    lda f:VEIL_T
    rts
.endproc

; One frame of the move, from `pic_tick`: before `pano_tick`, which reads
; where it is.
.proc veil_tick
.a8
.i16
    lda f:VEIL_ON
    bne on
    rtl
on:
    php
    rep #$20
.a16
    lda f:VEIL_LEFT
    beq done
    dec a
    sta f:VEIL_LEFT
    beq there
    cmp f:VEIL_FLIP
    bne slide
    jsr veil_flip               ; halfway
slide:
    lda f:VEIL_X
    clc
    adc f:VEIL_DX
    sta f:VEIL_X
    lda f:VEIL_X + 2
    adc f:VEIL_DX + 2
    sta f:VEIL_X + 2
    lda f:VEIL_Y
    clc
    adc f:VEIL_DY
    sta f:VEIL_Y
    lda f:VEIL_Y + 2
    adc f:VEIL_DY + 2
    sta f:VEIL_Y + 2
    bra done
there:
    jsr veil_arrive             ; the last frame lands on it exactly
done:
    plp
    rtl
.endproc

; Where in the veil the screen starts on axis Y —0 across, 2 down— into
; `PANO_T`, as `pano_where` answers it for a panorama: BG2's scroll, inside
; the picture. X is the record's offset plus Y. A16, I16; the data bank
; does not matter. Keeps X and Y.
.proc veil_where
.a16
.i16
    cpy #0
    bne down
    lda f:VEIL_X + 2
    bra wrap
down:
    lda f:VEIL_Y + 2
wrap:
    ; Inside [0, size): a scroll is a few widths off at most.
    bpl not_under
under:
    clc
    adc f:pano_table + PT_SIZE, x
    bmi under
not_under:
    cmp f:pano_table + PT_SIZE, x
    bcc inside
    sbc f:pano_table + PT_SIZE, x
    bra not_under
inside:
    sta f:PANO_T
    rts
.endproc
; From `pano_where`, in another bank.
.proc veil_where_far
    jsr veil_where
    rtl
.endproc

; The colour math and the screens, every vblank of the map, from
; `pic_blend`: the carry set if the veil wrote them —it is up—, and then
; nothing else mixes. A map with a veil that is not up gets its main screen
; back, which the veil's leaves otherwise; and so does one whose big
; picture is up, whose own `big_load` wrote it.
.proc veil_blend
.a8
.i16
    lda f:VEIL_ON
    beq none
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcs none
    lda f:VEIL_UP
    beq down
    lda f:VEIL_SEEN
    beq down
.ifdef shade_maps
    lda f:VEIL_SHADE
    bne shade
.endif
    lda f:VEIL_HOLED
    bne holed
.ifdef veil_bg3_maps
    lda f:VEIL_BG3
    beq in_bg2
    lda #BG3_TM
    sta TM
    lda #BG3_TS
    sta TS
    lda #BG3_MATH
    bra math
in_bg2:
.endif
    lda #VEIL_TM
    sta TM
    lda #VEIL_TS
    sta TS
    lda #VEIL_MATH
    bra math
holed:
    lda #HOLED_TM
    sta TM
    lda #HOLED_TS
    sta TS
    lda #HOLED_MATH
.ifdef shade_maps
    bra math
shade:
    lda #SHADE_TM
    sta TM
    lda #SHADE_TS
    sta TS
    lda #SHADE_MATH
.endif
math:
    sta CGADSUB
    lda #$02                    ; CGWSEL: add the subscreen, always
    sta CGWSEL
    lda #HDMA_VEIL
    sta f:VEIL_HDMA
    sec
    rtl
down:
    lda #PLAIN_TM
    sta TM
none:
    lda #0
    sta f:VEIL_HDMA
    clc
    rtl
.endproc

; Channel 4's table for the window that is opening, from `msg_hdma_build`,
; once `hdma_sc` is built: each of its stretches with the veil's screens,
; but the window's, which get the plain ones. And the channel, on TM and
; TS, two registers a line. The vblank turns it on with the window's,
; while the veil is up: `VEIL_HDMA`.
.proc veil_hdma_build
.a8
.i16
    lda f:VEIL_ON
    beq off
    ; Nor while a big picture is up: the channel is its wave's then.
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcc on
off:
    rtl
on:
    phx
    phy
    ldx #0                      ; in VEIL_TABLE
    ldy #0                      ; in hdma_sc
stretch:
    lda hdma_sc, y
    sta f:VEIL_TABLE, x
    beq done                    ; the end's zero
    inx
    lda hdma_sc + 1, y
    cmp f:MSG_SC
    beq window
.ifdef shade_maps
    lda f:VEIL_SHADE
    bne shade
.endif
    lda f:VEIL_HOLED
    bne holed
.ifdef veil_bg3_maps
    lda f:VEIL_BG3
    beq in_bg2
    lda #BG3_TM
    sta f:VEIL_TABLE, x
    inx
    lda #BG3_TS
    bra next
in_bg2:
.endif
    lda #VEIL_TM
    sta f:VEIL_TABLE, x
    inx
    lda #VEIL_TS
    bra next
holed:
    lda #HOLED_TM
    sta f:VEIL_TABLE, x
    inx
    lda #HOLED_TS
    bra next
.ifdef shade_maps
shade:
    lda #SHADE_TM
    sta f:VEIL_TABLE, x
    inx
    lda #SHADE_TS
    bra next
.endif
window:
    lda #PLAIN_TM
    sta f:VEIL_TABLE, x
    inx
    lda #PLAIN_TS
next:
    sta f:VEIL_TABLE, x
    inx
    iny
    iny
    bra stretch
done:
    lda #$01                    ; two registers, one write each
    sta DMAP4
    lda #<TM
    sta BBAD4
    ldx #.loword(VEIL_TABLE)
    stx A1T4L
    lda #^VEIL_TABLE
    sta A1B4
    ply
    plx
    rtl
.endproc
.assert HDMA_VEIL = BIG_WAVE_ON, error, "the veil's channel is the big picture's wave's"

.popseg
.endif
