; --- A shadow: a picture the console darkens with, and does not draw ----------
;
; RM2k draws a picture over every event, and one of black at 50 % darkens
; what is under it, the characters too: A Blurred Line's hover tram's shadow
; on map 311, which the agents walk into (the task
; `abl-the-tram-s-shadow-hides-the-agents-under-it`; measured under Wine,
; RPG_RT leaves each pixel under it at 0.44 to 0.49 of its colour). The
; console mixes an object with the background layers and never with another
; object, so drawn as objects the shadow either covered the agents or, after
; them in OAM, left them whole.
;
; So a picture the game declares a shadow —`[graphics] shadow_pictures` of
; the project— is not drawn: the converter turns it into one stretch a line,
; its first and its last drawn column —`shadow_spans` in the converter's
; pictures.rs—, and here **the PPU's window 2 takes that shape line by
; line**, by HDMA on channel 7, and the colour math works only inside it:
; the fixed colour, black, added and halved, which is the screen under it
; at half, exactly what 50 % of black is. On the map's two layers, the
; backdrop and the objects of sprite palettes 4 to 7, which is where the
; converter puts a shadow's map's characters —`deal_high` in Wally's
; split—. Whatever is in 0 to 3 —the timer, the battle animation's box— is
; not darkened.
;
; **Window 2, because window 1 is the message window's**: its mask of the
; objects on the window's lines, edge to edge, and ShowWindow's. And the
; math window is chosen in WOBJSEL, which the window's channel 3 writes on
; every stretch: while a message is up the channel reads a copy of its mask
; with window 2's bit in, `SHADOW_MASK`; with none, the vblank writes the
; bit itself. A framed window's lines are left out of the shadow: the window
; is BG2, and in RM2k it goes over the pictures.
;
; **The table is built when something moves**, in the main loop, into one
; of two buffers while the HDMA reads the other, and the vblank swaps them:
; the shadow's place, the camera, the window. A frame where nothing moved
; costs the search for the slot. They are in `GOLD_BUF`, the inn's gold
; window's rows and those of what is beside a message's frame,
; message_beside.s, and no map with a shadow has either —the converter
; refuses them on one map—: a tenant of `GRID_TOP` lives less than a map and a
; battle overwrites it, so coming back from one builds it again.
;
; **The transparency is a cut**, as the objects': from `PIC_HIDDEN` up it
; is not there, and under it it is half. The fade of 311, from 100 to 50 in
; ten frames, shows it at once on its seventh. What is lost:
;
; * One stretch a line: a row with gaps is darkened from its first drawn
;   pixel to its last; the converter's log warns.
; * While a band of BG2 or a ShowWindow is up, they own the window's HDMA,
;   and the shadow is not there.
; * A message without its frame: its letters are BG2, and darkened.
; * One shadow at a time: the lowest slot's, which is the highest number.

.ifdef SHADOW_PICTURES

; The entry's palette byte: a shadow. `PICTURE_SHADOW` in rm2k-snes-mapdata.
PIC_SHADOW = $80

; The most lines it takes, `SHADOW_ROWS_MAX` in the converter; and what a
; table of them takes at most: two entries of the lines above it, a header
; per 127 lines of it and two bytes each, the line that empties the window
; and the end.
SHADOW_ROWS = 160
SHADOW_TABLE = 2 * 3 + 2 + 2 * SHADOW_ROWS + 3 + 1
SHADOW_HALF = GOLD_ROW_BYTES
.assert SHADOW_TABLE <= SHADOW_HALF && 2 * SHADOW_HALF <= GRID_TOP_GOLD, error, "a shadow's two tables do not fit in the gold window's rows"

; The longest of the ROM's masks, three stretches and the end, and a byte.
SHADOW_MASK_SIZE = 8

; What a line of the table writes, window 2's left edge and its right one:
; an empty window, whose left edge is past its right one.
SHADOW_EMPTY = $00FF

.pushseg
.segment "FARBSS"
SHADOW_ON:    .res 1            ; a shadow is up: for the vblank
SHADOW_FRONT: .res 1            ; which buffer the HDMA reads, 0 or 1
SHADOW_SWAP:  .res 1            ; the other one is new: the vblank swaps
SHADOW_VALID: .res 1            ; `SHADOW_KEY` is what the other one holds
SHADOW_KEY:   .res 10           ; x, y, rows and spans, the window's top
SHADOW_NOW:   .res 10           ; this frame's, to compare
SHADOW_MASK:  .res SHADOW_MASK_SIZE ; channel 3's mask, with window 2's bit
.popseg

.pushseg
.segment "FAR4"

; From `pic_oam`, every frame, with `jsl`: the slot of the shadow up, if
; any, and its table if something moved. A8, I16.
.proc shadow_frame
.a8
.i16
    ldx #$0000
    bra test
each:
    lda f:PIC_IMG, x
    cmp #$80                    ; a common event's: never a shadow
    bcs next
    lda f:PIC_PAL, x
    bpl next                    ; PIC_SHADOW
    lda f:PIC_TRANS, x
    cmp #PIC_HIDDEN
    bcc found
next:
    inx
test:
    cpx pic_last
    bne each
off:
    lda #0
    sta f:SHADOW_ON
    rtl
found:
    ; Its entry, as `pic_entry` finds it: the map's block, past its base and
    ; its count, sixteen bytes a picture.
    phx
    lda f:PIC_IMG, x
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    clc
    adc #3
    pha
    lda map_current
    asl a
    tax
    lda f:picture_maps, x
    clc
    adc 1, s
    tay                         ; the entry
    pla
    plx                         ; the slot
    ; The corner on the screen: the map's pixels less the camera, if it
    ; goes with the map, as `pic_draw` does.
    txa
    asl a
    tax
    lda f:PIC_X, x
    sta f:SHADOW_NOW + 0
    lda f:PIC_Y, x
    sta f:SHADOW_NOW + 2
    txa
    lsr a
    tax
    sep #$20
.a8
    lda f:PIC_FLAGS, x
    and #PIC_MAP_FIXED
    beq still
    rep #$20
.a16
    lda f:SHADOW_NOW + 0
    sec
    sbc screen_x
    sta f:SHADOW_NOW + 0
    lda f:SHADOW_NOW + 2
    sec
    sbc camera_y
    sta f:SHADOW_NOW + 2
still:
    rep #$20
.a16
    tyx
    lda f:picture_data + 12, x  ; its rows, and a byte of nothing
    and #$00FF
    sta f:SHADOW_NOW + 4
    lda f:picture_data + 6, x   ; and its spans
    sta f:SHADOW_NOW + 6
    ; The window's lines, if one with its frame is up: its first one, or
    ; past the screen.
    lda #LINES
    sta f:SHADOW_NOW + 8
    sep #$20
.a8
    lda msg_open
    beq keyed
    lda f:MSG_PLACE
    bit #MSG_BARE
    bne keyed
    and #MSG_WHERE
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; four bytes a position: `place_rows`
    tax
    lda f:place_rows, x
    and #$00FF
    sta f:SHADOW_NOW + 8
keyed:
    ; The same as the table the other buffer holds: nothing to build.
    rep #$20
.a16
    ldx #8
same:
    lda f:SHADOW_NOW, x
    cmp f:SHADOW_KEY, x
    bne build
    dex
    dex
    bpl same
    sep #$20
.a8
    lda f:SHADOW_VALID
    beq build_a8
    lda #1
    sta f:SHADOW_ON
    rtl
build_a8:
    rep #$20
.a16
build:
    ldx #8
keep:
    lda f:SHADOW_NOW, x
    sta f:SHADOW_KEY, x
    dex
    dex
    bpl keep
    sep #$20
.a8
    jsr shadow_build
    lda #0
    rol a                       ; the carry: something to show
    sta f:SHADOW_ON
    sta f:SHADOW_VALID
    sta f:SHADOW_SWAP
    rtl
.endproc

; The table of `SHADOW_KEY` into the buffer the HDMA does not read. A8;
; the carry set if any of it is on the screen, and clear with nothing
; built.
;
; The stack while it builds, words: 1 scratch, 3 how many lines are left in
; this entry, 5 the corner's x, 7 its y, 9 the line, 11 the line past the
; last, 13 the window's first line, 15 past its last, 17 where the spans
; start in `picture_data`.
.proc shadow_build
.a8
.i16
    phb
    rep #$20
.a16
    lda f:SHADOW_KEY + 6
    pha                         ; the spans
    lda f:SHADOW_KEY + 8
    clc
    adc #TEXT_WINDOW_ROWS * 8
    pha                         ; past the window
    lda f:SHADOW_KEY + 8
    pha                         ; the window
    ; The lines it is on: from its corner, or the screen's first, to its
    ; last, or the screen's.
    lda f:SHADOW_KEY + 2
    clc
    adc f:SHADOW_KEY + 4
    bpl below_top
    lda #0                      ; above the screen
below_top:
    cmp #LINES
    bcc last_in
    lda #LINES
last_in:
    pha                         ; past the last
    lda f:SHADOW_KEY + 2
    bpl first_in
    lda #0
first_in:
    pha                         ; the first
    lda f:SHADOW_KEY + 2
    pha                         ; y
    lda f:SHADOW_KEY + 0
    pha                         ; x
    lda 5, s
    cmp 7, s
    bcc seen
    ; Below the screen, above it, or nothing: the seven words off.
    tsc
    clc
    adc #14
    tcs
    sep #$20
.a8
    plb
    clc
    rts
.a16
seen:
    lda 5, s
    pha                         ; the lines above it, first
    pha                         ; scratch
    ; The buffer: `GOLD_BUF`'s first half or its second, the one the HDMA
    ; does not read, in its bank with the data bank there.
    sep #$20
.a8
    lda #^GOLD_BUF
    pha
    plb
    lda f:SHADOW_FRONT
    rep #$20
.a16
    and #$0001
    bne first_half              ; the HDMA reads the second
    lda #.loword(GOLD_BUF) + SHADOW_HALF
    bra half
first_half:
    lda #.loword(GOLD_BUF)
half:
    tay
    ; The lines above it, at most 127 an entry, with the window empty.
above:
    lda 3, s
    beq entry
    cmp #128
    bcc short
    lda #127
short:
    sta 1, s
    sep #$20
.a8
    sta a:$0000, y
    rep #$20
.a16
    lda #SHADOW_EMPTY
    sta a:$0001, y
    iny
    iny
    iny
    lda 3, s
    sec
    sbc 1, s
    sta 3, s
    bra above
    ; From the first line to the last, a repeated entry per 127 of them.
entry:
    lda 11, s
    sec
    sbc 9, s
    beq ended
    cmp #128
    bcc fits
    lda #127
fits:
    sta 3, s                    ; this entry's lines
    ora #$0080
    sep #$20
.a8
    sta a:$0000, y
    rep #$20
.a16
    iny
line:
    ; On the window's lines, nothing.
    lda 9, s
    cmp 13, s
    bcc open
    cmp 15, s
    bcc empty
open:
    ; Its row's span, from the corner: x + left, x + right, cut to the
    ; screen; empty if it has none or it falls off the screen.
    sec
    sbc 7, s                    ; the row
    asl a
    clc
    adc 17, s
    tax
    lda f:picture_data, x
    sta 1, s                    ; left, and right above it
    and #$00FF
    cmp #$00FF
    beq empty
    clc
    adc 5, s                    ; the left edge, on the screen
    bpl left_in
    lda #0
left_in:
    cmp #256
    bcs empty
    pha                         ; it, over the scratch: all two further
    lda 3, s
    xba
    and #$00FF
    clc
    adc 7, s                    ; the right edge
    bmi popped
    cmp #256
    bcc right_in
    lda #255
right_in:
    xba                         ; to the high byte, the low one zero
    ora 1, s
    plx                         ; the left edge, off
    bra put
popped:
    plx
empty:
    lda #SHADOW_EMPTY
put:
    sta a:$0000, y
    iny
    iny
    lda 9, s
    inc a
    sta 9, s
    lda 3, s
    dec a
    sta 3, s
    bne line
    bra entry
ended:
    ; And one line that empties the window, which stays so to the bottom:
    ; $01, $FF, $00, and the end, a zero.
    lda #$0001
    sta a:$0000, y
    lda #SHADOW_EMPTY
    sta a:$0001, y
    lda #$0000
    sta a:$0003, y
    ; The nine words off.
    tsc
    clc
    adc #18
    tcs
    sep #$20
.a8
    plb
    sec
    rts
.endproc

; From `pic_blend`, in the vblank, before anything else mixes: the math of a
; shadow up, inside window 2, and the carry set; or the carry clear. Swaps
; the buffers if the main loop built the other one. A8.
.proc shadow_blend
.a8
.i16
    lda f:SHADOW_SWAP
    beq swapped
    lda #0
    sta f:SHADOW_SWAP
    lda f:SHADOW_FRONT
    eor #1
    sta f:SHADOW_FRONT
swapped:
    lda f:SHADOW_ON
    beq none
    lda #$10                    ; CGWSEL: inside the math window, with the
    sta f:CGWSEL                ; fixed colour —black, `ppu_reset`'s—
    lda #$73                    ; CGADSUB: added and halved, on BG1, BG2,
    sta f:CGADSUB               ; the objects of 4 to 7 and the backdrop
    sec
    rtl
none:
    clc
    rtl
.endproc

; From `flush_video`, after `vram_drain` —which takes channel 7 for its
; zeros— and before HDMAEN is written: channel 7 to window 2's edges, from
; the buffer the HDMA reads, and its bit added to A if a shadow is up; and
; channel 3's mask with window 2's bit, while a message window has it. A8,
; keeps X and Y.
.proc shadow_hdma
.a8
.i16
    pha
    lda f:SHADOW_ON
    bne on
    pla
    rtl
on:
    phx
    lda #$01                    ; two registers, one write each
    sta f:DMAP7
    lda #<WH2
    sta f:BBAD7
    lda #^GOLD_BUF
    sta f:A1B7
    lda f:SHADOW_FRONT
    rep #$20
.a16
    and #$0001
    beq first_half
    lda #.loword(GOLD_BUF) + SHADOW_HALF
    bra half
first_half:
    lda #.loword(GOLD_BUF)
half:
    sta f:A1T7L
    sep #$20
.a8
    ; Channel 3: only while it writes WOBJSEL —a window over a painting
    ; takes it for BG12NBA, `msg_swap_build`—, and only if it does not read
    ; the copy already. The ROM's masks are a count and a value per stretch,
    ; and a zero.
    lda msg_open
    beq masked
    lda f:BBAD3
    cmp #<WOBJSEL
    bne masked
    lda f:A1B3
    cmp #^SHADOW_MASK
    bne copy
    rep #$20
.a16
    lda f:A1T3L
    cmp #.loword(SHADOW_MASK)
    sep #$20
.a8
    beq masked
copy:
    phb
    phy
    rep #$20
.a16
    lda f:A1T3L
    tay
    sep #$20
.a8
    lda f:A1B3
    pha
    plb                         ; the ROM's mask, in its bank
    ldx #$0000
pair:
    lda a:$0000, y
    sta f:SHADOW_MASK, x
    beq copied
    lda a:$0001, y
.ifdef SCREEN_HOLES
    and #$0F                    ; without a hole's: MASK_WINDOW
.endif
.ifdef bush_window_maps
    and #$F7                    ; nor the hero's bush's: bush_window.s
.endif
    ora #$80                    ; WOBJSEL: the math window is window 2
    sta f:SHADOW_MASK + 1, x
    iny
    iny
    inx
    inx
    cpx #SHADOW_MASK_SIZE - 2
    bcc pair
    lda #0                      ; a mask longer than the copy: cut
    sta f:SHADOW_MASK, x
copied:
    ply
    plb
    rep #$20
.a16
    lda #.loword(SHADOW_MASK)
    sta f:A1T3L
    sep #$20
.a8
    lda #^SHADOW_MASK
    sta f:A1B3
masked:
    plx
    pla
    ora #$80                    ; channel 7
    rtl
.endproc

; From `flush_video` with no message window: WOBJSEL, which nobody writes
; by HDMA then, with the math window a shadow's, or zero as it was. A8.
.proc shadow_wobjsel
.a8
    lda f:SHADOW_ON
    beq off
    lda #$80
off:
    sta f:WOBJSEL
    rtl
.endproc

; From `back_to_map`: a battle composed its scene over `GRID_TOP`, and the
; tables are not there any more. A8.
.proc shadow_lost
.a8
    lda #0
    sta f:SHADOW_VALID
    sta f:SHADOW_ON
    rtl
.endproc

.popseg
.endif
