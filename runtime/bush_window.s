; --- The hero's feet in a bush, by their place on the screen ------------------
;
; The colour math mixes the objects by palette, every one in 4 to 7 at once,
; so on a map whose characters take more than four `bush_oam` cannot mix the
; hero's feet alone. Here **the PPU's window 2 is the rectangle his feet
; take**, and inside it:
;
; * the objects are off the main screen —`TMW`, which always masks them by
;   what WOBJSEL says—, so it shows the map's layers;
; * the subscreen has the same layers and the objects, sorted as always; and
; * the colour math, only inside it, adds both and halves.
;
; Where the hero is on top that is him at half over the map, whatever his
; palette. Where a layer covers him, or nobody is, both screens show the same
; pixel, and its half added to itself is that pixel. The rows are RM2k's
; exactly, 10 of 32 with depth 1, and it costs no object and no palette.
;
; **By place it mixes whoever is there**, not only him: so the rectangle
; gives up the columns another object draws on, and the bush is off while
; one takes them all —someone right under him, whose head covers his feet—.
; See `bush_window_trim`.
;
; The rectangle's columns are HDMA's, channel 7 to window 2's edges, empty
; on the other lines: shadow.s and screen_hole.s share the channel and the
; window, and with either up the feet are opaque. So they are with a picture
; or a battle animation, as in `bush_oam`; with a band or a ShowWindow, which
; have the masks; and on the lines of a message window, which hides him.
;
; Only the maps in `bush_window_maps`, the converter's: a bush, characters
; past palette 3, and nobody else with the colour math for good —shades, or
; translucent events of the map's—. A panorama is one more layer. And **only
; in a vblank whose colour math got to it**, `BUSH_WIN_LIT`: whoever comes
; first in `pic_blend` —a veil that is up, a hole, a shadow, a translucent
; picture— keeps it, and the feet are opaque meanwhile.

.ifdef bush_window_maps

.pushseg
.segment "BSS"                  ; low RAM: the far one is the tighter
BUSH_WIN:    .res 1             ; this frame's: its rows, or 0 for none
BUSH_WIN_Y:  .res 1             ; its first line
BUSH_WIN_X0: .res 1             ; its columns, first and last
BUSH_WIN_X1: .res 1
BUSH_WIN_LIT: .res 1            ; this vblank gave it the colour math
BUSH_WIN_N = BUSH_WIN_LIT       ; and until `bush_window_trim` is done with
                                ; it, the objects built before the weather's
; What channel 7 reads: two entries to the first line, the rows, the line
; that empties it and the end. Built in the vblank, so one is enough.
BUSH_WIN_HDMA: .res 4 * 3 + 1
.popseg

.pushseg
.segment "LOOSE_bush_window"

; WOBJSEL's bits for it: window 2 for the objects, and for the math.
BUSH_WIN_MASK = $88
; The columns of a 32x32 object a CharSet frame draws on: 24, centred.
FRAME_LEFT  = 4
FRAME_RIGHT = 27

; From `bush_oam`, on a map past palette 3, with nothing else against it: the
; rectangle of the hero's feet, if he stands in a bush. `obj_x` and `obj_y`
; are his. A8, I16; clobbers X, Y and `cells_ptr`.
.proc bush_window_hero
.a8
.i16
    ldx map_current
    lda f:bush_window_maps, x
    beq no_bush
.ifdef SCREEN_HOLES
    lda HOLE_NUM                ; the window and the channel are the hole's
    bne no_bush
.endif
    bra asks
no_bush:
    rtl
asks:
    jsl f:hero_terrain
    cmp #TERRAINS_N
    bcs none
    rep #$20
.a16
    and #$00FF
    tax
    lda f:terrain_bush, x
    and #$00FF
    beq none_16
    tax
    lda f:rows, x
    and #$00FF
    tay                         ; how many rows
    eor #$FFFF                  ; from the bottom of the object's 32:
    sec                         ; 32 - rows
    adc #32
    clc
    adc obj_y
    tax                         ; the first line
    bpl from_the_top
    ; Its first rows are past the top edge: only the ones left.
    sty temp
    clc
    adc temp
    beq none_16
    bmi none_16
    tay
    ldx #0
from_the_top:
    cpx #LINES
    bcs none_16
    lda obj_x
    clc
    adc #FRAME_RIGHT
    bmi none_16                 ; past the left edge
    cmp #256
    bcc right
    lda #255
right:
    sta temp + 2
    lda obj_x
    clc
    adc #FRAME_LEFT
    bpl left
    lda #0
left:
    cmp #256
    bcs none_16                 ; past the right one
    sep #$20
.a8
    sta a:BUSH_WIN_X0
    lda temp + 2
    sta a:BUSH_WIN_X1
    txa
    sta a:BUSH_WIN_Y
    tya
    sta a:BUSH_WIN
none:
    rtl
none_16:
    sep #$20
.a8
    rtl
; RM2k's rows from the feet at each depth, `GetHeight() / (4 - depth)`.
rows:
    .byte 0, 10, 16, 32
.endproc

; From `build_oam`, once every object is in the OAM, with a rectangle up: it
; gives up the columns the others draw on, from the side they come. The
; objects are 32x32 with a frame of a CharSet or 8x8, and a frame is taken
; whole, drawn or not. The hero is the one with the bank's tile 0. A8, I16;
; clobbers A, X, Y and `temp`.
.proc bush_window_trim
.a8
.i16
bottom = temp                   ; its last line
reach = temp + 1                ; how far under an object's top that may be
    lda a:BUSH_WIN
    clc
    adc #32 - 1
    sta reach
    lda a:BUSH_WIN_Y
    clc
    adc a:BUSH_WIN
    dec a
    sta bottom
    lda a:BUSH_WIN_N
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    tax
    sep #$20
.a8
    bra next
each:
    ; Modulo 256, as the PPU reads the Y: one that peeks in from the top is
    ; right too.
    lda bottom
    sec
    sbc oam + 1, x
    cmp reach
    bcc near_it
next:
    dex
    dex
    dex
    dex
    bpl each
    lda #0
    sta a:BUSH_WIN_LIT          ; it was the count: no vblank lit it yet
    rtl
near_it:
    sta temp + 2                ; the last line, from this one's top
    ; Its size and its X's ninth bit, two bits in the small table.
    phx
    rep #$20
.a16
    txa
    lsr a
    lsr a
    pha
    lsr a
    lsr a
    tax
    pla
    and #$0003
    tay
    sep #$20
.a8
    lda oam_high, x
shifts:
    dey
    bmi shifted
    lsr a
    lsr a
    bra shifts
shifted:
    plx
    and #$03
    lsr a                       ; the ninth bit to the carry, the size in A
    beq small
    ; 32x32: the hero's own is no other.
    lda oam + 3, x
    and #$01
    ora oam + 2, x
    beq next
    lda #0
    rol a
    xba
    lda oam, x
    rep #$20
.a16
    clc
    adc #FRAME_LEFT
    ldy #FRAME_RIGHT - FRAME_LEFT
    bra columns
small:
.a8
    lda #0
    rol a                       ; before anything touches the carry
    xba
    lda a:BUSH_WIN
    clc
    adc #8 - 1
    dec a
    cmp temp + 2
    bcc next                    ; its eight rows end above it
    lda oam, x
    rep #$20
.a16
    ldy #8 - 1
columns:
.a16
    ; A is its first column, from 0 to 511, and Y how many more it has: past
    ; 256 it is one that peeks in from the left.
    cmp #256
    bcc on_screen
    sbc #512
on_screen:
    sta temp + 2                ; signed
    sty temp
    clc
    adc temp                    ; its last one
    bmi restore
    cmp #256
    bcc last
    lda #255
last:
    ldy temp + 2
    bpl first
    ldy #0
first:
    sep #$20
.a8
    cmp a:BUSH_WIN_X0
    bcc restore                 ; it ends before the rectangle
    sta temp                    ; its last column
    tya
    cmp a:BUSH_WIN_X1
    beq :+
    bcs restore                 ; it starts after
:   cmp a:BUSH_WIN_X0
    beq :+
    bcs from_the_right
:
    ; It covers the first column: what is left is after its last one.
    lda temp
    inc a
    beq gone
    sta a:BUSH_WIN_X0
    lda a:BUSH_WIN_X1
    cmp a:BUSH_WIN_X0
    bcs restore
gone:
    lda #0
    sta a:BUSH_WIN              ; and nobody looks at `BUSH_WIN_LIT`
    rtl
from_the_right:
    dec a                       ; up to its first one
    sta a:BUSH_WIN_X1
restore:
    sep #$20
.a8
    lda a:BUSH_WIN_Y
    clc
    adc a:BUSH_WIN
    dec a
    sta bottom
    lda a:BUSH_WIN
    clc
    adc #32 - 1
    sta reach
    jmp next
.endproc

; From `flush_video`, before HDMAEN is written, with its channels in A: with
; a rectangle up, channel 7 to window 2's edges, its table, and its bit in A;
; and the message window's mask, whose map's lines say nothing of window 2,
; for the one that does. A8, keeps X and Y.
.proc bush_window_hdma
.a8
.i16
    pha
    lda a:BUSH_WIN
    beq off
    lda a:BUSH_WIN_LIT
    bne on
    sta a:BUSH_WIN              ; not its math: for `bush_window_wobjsel` too
off:
    pla
    rtl
on:
    lda #0
    sta a:BUSH_WIN_LIT
    phx
    lda msg_open
    beq masked
    ; Only while channel 3 is on WOBJSEL with one of the three stretches'
    ; masks, or a frame's: a window over a painting has it elsewhere, and a
    ; ShowWindow's is its own.
    lda f:BBAD3
    cmp #<WOBJSEL
    bne masked
    lda f:A1B3
.if ::MESSAGE_FRAMES > 0
    cmp #^FRAME_MASK
    beq a_frame
.endif
    cmp #^mask_top
    bne masked
    rep #$20
.a16
    lda f:A1T3L
    cmp #.loword(mask_top)
    bcc not_these
    cmp #.loword(masks_end)
    bcs not_these
    adc #(bush_masks - mask_top)
    sta f:A1T3L
not_these:
    sep #$20
.a8
.if ::MESSAGE_FRAMES > 0
    bra masked
a_frame:
    ; A frame's mask is its own, in RAM: its map's lines get the bits, once.
    ; Not where channel 6 gives the same one to BG1, whose window 2 they
    ; would be: there the feet are opaque while the frame is up.
    rep #$20
.a16
    lda f:A1T3L
    cmp #.loword(FRAME_MASK)
    sep #$20
.a8
    bne masked                  ; a shadow's or a ShowWindow's, in that bank
    lda f:PANO_HDMA
    bne masked
    ldx #0
each:
    lda f:FRAME_MASK, x
    beq masked
    inx
    lda f:FRAME_MASK, x
    cmp #MASK_MAP
    bne kept
    lda #MASK_MAP | BUSH_WIN_MASK
    sta f:FRAME_MASK, x
kept:
    inx
    bra each
.endif
masked:
    ; The table: the lines above it, in entries of at most 127.
    ldx #0
    lda a:BUSH_WIN_Y
    beq rows
    cmp #128
    bcc above
    sbc #127
    pha
    lda #127
    jsr empty
    pla
above:
    jsr empty
rows:
    lda a:BUSH_WIN
    sta a:BUSH_WIN_HDMA, x
    lda a:BUSH_WIN_X0
    sta a:BUSH_WIN_HDMA + 1, x
    lda a:BUSH_WIN_X1
    sta a:BUSH_WIN_HDMA + 2, x
    inx
    inx
    inx
    lda #1
    jsr empty
    lda #0
    sta a:BUSH_WIN_HDMA, x
    lda #$01                    ; two registers, one write each
    sta f:DMAP7
    lda #<WH2
    sta f:BBAD7
    lda #0                      ; low RAM
    sta f:A1B7
    rep #$20
.a16
    lda #.loword(BUSH_WIN_HDMA)
    sta f:A1T7L
    sep #$20
.a8
    plx
    pla
    ora #$80                    ; channel 7
    rtl
; A lines of an empty window, whose left edge is past its right one.
empty:
    sta a:BUSH_WIN_HDMA, x
    lda #$FF
    sta a:BUSH_WIN_HDMA + 1, x
    lda #0
    sta a:BUSH_WIN_HDMA + 2, x
    inx
    inx
    inx
    rts
.endproc

; From `flush_video` with no message window, after WOBJSEL is written: with a
; rectangle up, window 2 masks the objects and is the math's. A8.
.proc bush_window_wobjsel
.a8
    lda a:BUSH_WIN
    beq done
    lda #BUSH_WIN_MASK
    sta f:WOBJSEL
done:
    rtl
.endproc

; From `bush_blend`, with one up: the math inside window 2, of the map's
; layers and the backdrop with the subscreen, which has the objects too: BG1
; and BG2, and BG3 where the panorama is there, which `pano_ppu` shows. A
; map with a veil that is down shows the first two alone, `veil_blend`'s
; `PLAIN_TM`. A8.
.proc bush_window_blend
.a8
    lda #$12                    ; CGWSEL: inside the math window, with the
    sta f:CGWSEL                ; subscreen
    sta a:BUSH_WIN_LIT
.ifdef veil_maps
    lda f:VEIL_ON
    bne two_layers
.endif
    lda f:PANO_ON
    cmp #1
    beq with_bg3
two_layers:
    lda #$63                    ; CGADSUB: add, halved, on BG1, BG2 and the
    sta f:CGADSUB               ; backdrop
    lda #$13                    ; TS: what the map has on the main screen
    sta f:TS
    rtl
with_bg3:
    lda #$67
    sta f:CGADSUB
    lda #$17
    sta f:TS
    rtl
.endproc

.popseg
.endif
