.segment "CODE"

; --- the events drawn with a ChipSet tile ----------------------------------
;
; An event whose graphic is one of the ChipSet's tiles is a 16x16 picture on
; its cell. As a character it was a 32x32 object, three quarters of it
; transparent: four slivers of the 34 a line holds where two would do, and a
; slot of the sprite bank. The Longing Ribbon's gates, on map 7, are
; twenty-four of them: a line of the open gate asked for 56 slivers, and the
; heroine walking through lost her head.
;
; So it is drawn as **up to four 8x8 objects**, one per quarter of its tile
; that draws something, and takes no slot: each tile some of them show —a
; look— has its four tiles once in the sprite bank, past the extras. Its row
; is a still one's —it walks, jumps, flashes, changes look with its page—,
; and says it is one with **bit 7 of its attributes**, the vertical flip no
; character's object uses; its tile byte is its look. Which events, and where
; the looks go, Wally decides: `tiled.rs` there, and `tiled.rs` in
; rm2k-snes-mapdata for the table:
;
;   tiled_maps  a word per map: where its looks start in `tiled_data`, or 0
;   tiled_data  three bytes per look: its first tile —nine bits; the others
;               are +1, +16 and +17— and which quarters draw, one bit each:
;               top left, top right, bottom left, bottom right
;
; Nothing here assembles in a cartridge without them.
.ifdef tiled_rows

.pushseg
.segment "FARBSS"
TILED_REC: .res 2               ; where the map's looks start in `tiled_data`
.popseg

; One quarter of `some`: if its bit, the next of `temp + 2`, is on, an object at
; X with the tile `piece` past `temp` and the corner in `obj_x` moved by `by`.
; Neither sum carries: the tile stays in its nine bits and the corner on screen.
.macro some_quarter piece, by
.local none
    lsr temp + 2
    bcc none
    lda temp
.if piece
    adc #piece - 1              ; the carry is set
.endif
    sta oam + 2, x
    lda obj_x
.if by
    clc
    adc #by
.endif
    sta oam, x
    inx
    inx
    inx
    inx
none:
.endmacro

; From `place_npc`, with the row in X and `obj_x`/`obj_y` the corner its
; 32x32 object would have, both already discarded if it is not on screen:
; its quarters, as 8x8 objects. The tile stands on its cell, which is 8
; pixels into that object across and 16 down —`SPRITE_OFF_X` and
; `SPRITE_OFF_Y`—. `temp` holds the tile with the attributes, as `obj_tile`
; takes them, and `temp + 2` the quarters left to look at.
.proc tiled_npc
.a8
.i16
    lda npc_buf + 7, x
    and #$7E                    ; vhoopppN without the mark and bit 8, which
    sta temp + 1                ; is the look's
    stz temp
    rep #$20
.a16
    lda npc_buf + 6, x          ; its look, and its attributes above it
    and #$00FF
    sta temp + 2
    asl a                       ; below 512: the carry is clear
    adc temp + 2                ; three bytes a look
    clc
    adc f:TILED_REC
    tax
    lda f:tiled_data, x         ; its first tile, with bit 8
    ora temp
    sta temp
    lda obj_x
    clc
    adc #SPRITE_OFF_X
    sta obj_x
    lda obj_y
    clc
    adc #SPRITE_OFF_Y
    sta obj_y
    ; The usual case, written straight to OAM: all four quarters draw, the
    ; whole tile is on screen and there is room for four objects. Each
    ; `emit_object` checks and packs one by one, and four of them a tile
    ; took Zounds' map 96, ten such events beside its switches, past a tick
    ; per frame.
    lda obj_x
    cmp #(256 - 16 + 1)
    bcs one_by_one
    lda oam_slot
    cmp #(128 - 3)
    bcs one_by_one
    lda obj_y
    cmp #(224 - 16 + 1)
    bcs edge
    sep #$20
.a8
    lda f:tiled_data + 2, x
    cmp #$0F
    beq :+
    jmp some
:   jmp whole
one_by_one:
    sep #$20
.a8
    lda f:tiled_data + 2, x
quarters:
    sta temp + 2
    stz obj_big                 ; 8x8
    lsr temp + 2                ; top left: +0
    bcc top_right
    jsr quarter
top_right:
    rep #$20
.a16
    lda obj_x
    clc
    adc #8
    sta obj_x
    inc temp                    ; +1
    sep #$20
.a8
    lsr temp + 2
    bcc bottom_left
    jsr quarter
bottom_left:
    rep #$20
.a16
    lda obj_x
    sec
    sbc #8
    sta obj_x
    lda obj_y
    clc
    adc #8
    sta obj_y
    lda temp
    clc
    adc #15                     ; +16
    sta temp
    sep #$20
.a8
    lsr temp + 2
    bcc bottom_right
    jsr quarter
bottom_right:
    rep #$20
.a16
    lda obj_x
    clc
    adc #8
    sta obj_x
    inc temp                    ; +17
    sep #$20
.a8
    lsr temp + 2
    bcc done
    jsr quarter
done:
    lda #$02                    ; 32x32 again, the characters'
    sta obj_big
    rts

    ; Across the top or the bottom edge: the half with no line on screen does not
    ; draw, by `quarter`'s rule. A row of tiles there asked it twenty times a
    ; tick on Unterwegs in Düsterburg's map 2.
.a16
edge:
    clc
    adc #7
    cmp #(224 + 7)
    sep #$20
.a8
    lda f:tiled_data + 2, x
    bcc top_seen                ; neither `sep` nor `lda` touch the carry
    and #$0C
top_seen:
    sta temp + 2
    rep #$20
.a16
    lda obj_y
    clc
    adc #(8 + 7)
    cmp #(224 + 7)
    sep #$20
.a8
    lda temp + 2
    bcc some
    and #$03

    ; The ones in A, with the tile between the sides of the screen and room for
    ; four: the same objects, in the same order, that the quarters one by one
    ; would write, without asking each one where it is.
some:
    sta temp + 2
    stz temp + 3                ; `lsr` below takes both
    lda f:oam_step              ; as in `whole`
    beq some_stepped
    lda temp + 1
    clc
    adc #$10
    sta temp + 1
some_stepped:
    rep #$20
.a16
    lda oam_slot
    asl a
    asl a
    tax
    lda obj_y
    xba
    and #$FF00                  ; above the screen the Y is negative
    ora obj_x                   ; the corner, Y over X, as in `whole`
    sta obj_x
    some_quarter 0, 0
    some_quarter 1, 8
    some_quarter 16, $0800
    some_quarter 17, $0808
    ; Their pairs in the small table are zeros, as `whole`'s, but they do not
    ; always close the byte: a pair at a time.
    txa
    lsr a
    lsr a
    sta temp                    ; the slot after the last one
    sep #$20
.a8
    lda oam_slot
some_pair:
    cmp temp
    beq some_done
    lsr high_acc
    lsr high_acc
    inc a
    sta oam_slot
    bit #$03
    bne some_pair
    jsr store_high
    lda oam_slot
    bra some_pair
some_done:
    rts

    ; The four at once: the same objects, in the same order, that the
    ; quarters one by one would write.
whole:
    ; In mode 1 the objects go a step up: see `oam_step_of_frame`. A tile's
    ; priority is 1 or 2, never 3.
    lda f:oam_step
    beq stepped
    lda temp + 1
    clc
    adc #$10
    sta temp + 1
stepped:
    rep #$20
.a16
    lda oam_slot
    asl a
    asl a
    tax
    lda temp                    ; +0, +1, +16 and +17, with the attributes
    sta oam + 2, x
    inc a
    sta oam + 6, x
    clc
    adc #15
    sta oam + 10, x
    inc a
    sta oam + 14, x
    ; Each corner's X and Y as one word, both below 256: the check above.
    lda obj_y
    xba
    ora obj_x                   ; Y's high byte, X's low one: zero
    sta oam, x                  ; top left
    clc
    adc #8
    sta oam + 4, x              ; top right
    adc #$0800                  ; the carry is clear: X is at most 248
    sta oam + 12, x             ; bottom right
    sbc #8 - 1                  ; and clear again: minus eight
    sta oam + 8, x              ; bottom left
    sep #$20
.a8
    ; Their two bits in the small table, each: X below 256 and small, so
    ; zeros. Four pairs always close the byte being gathered, which has
    ; `oam_slot & 3` pairs in it, and leave the next one with as many
    ; zeros: that one is `high_acc` at zero, its pairs coming in from the
    ; top as `emit_object` rolls them. So the byte goes down by the pairs
    ; it lacks, and is stored.
    rep #$20
.a16
    lda oam_slot
    and #$0003
    eor #$0003                  ; the pairs it lacks, less one
    tay                         ; at sixteen bits: no stale high byte in Y
    sep #$20
.a8
    lda high_acc
shift:
    lsr a
    lsr a
    dey
    bpl shift
    sta high_acc
    jsr store_high              ; and leaves `high_acc` at zero
    lda oam_slot
    clc
    adc #4
    sta oam_slot
    rts
.endproc

; One quarter, at (`obj_x`, `obj_y`) with `temp`'s tile, unless no pixel of
; it is on screen: an 8x8 object from 7 pixels off an edge on. The bottom is
; 224 and not 256, as in `emit_object`.
.proc quarter
.a8
.i16
    rep #$20
.a16
    lda obj_x
    clc
    adc #7
    cmp #(256 + 7)
    bcs outside
    lda obj_y
    clc
    adc #7
    cmp #(224 + 7)
    bcs outside
    lda temp
    sta obj_tile                ; and `obj_attr`, the byte after
    sep #$20
.a8
    jmp emit_object_checked
.a16
outside:
    sep #$20
.a8
    rts
.endproc

.pushseg
.segment "FAR4"
; From `load_sprite`: where the loaded map's looks are, for `tiled_npc`.
.proc tiled_load
.a8
.i16
    rep #$20
.a16
    lda map_current
    asl a
    tax
    lda f:tiled_maps, x
    sta f:TILED_REC
    sep #$20
.a8
    rtl
.endproc
.popseg

.endif
