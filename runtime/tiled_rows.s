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
    sep #$20
.a8
    lda f:tiled_data + 2, x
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
