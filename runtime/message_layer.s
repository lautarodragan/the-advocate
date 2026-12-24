; --- the layer above, under a message without its background -----------------
;
; A window without its background takes BG2 on the bands of its lines of
; text —see `msg_hdma_build`—, and BG2 is the map's layer above too: on
; those lines the roofs and the treetops went away across the whole screen.
; Here the window's own plane carries the layer on those lines, so what is
; seen is the layer with the letters over it, as RM2k draws it:
;
; * **The cells without letters take the layer's tilemap entries**: the
;   map's BG2 tilemap read out of VRAM in a vblank, for the screen cells the
;   line's two cell rows cover. Both tilemaps name tiles from BG2's base,
;   so an entry is valid in either as it is.
; * **The cells with letters are composed from the layer's pixels**: the
;   layer's tile is read out of VRAM into the composer's buffer where the
;   line is primed, and the glyph is composed over it as over the window's
;   transparent. The cell takes the **text's palette** for the layer's: a
;   copy of it, a few palettes down, with the text's colours at the
;   window's indices —the composer's tables carry indices—. Which colours
;   of the layer sat there, and where the copies go, the converter decided:
;   `layer_text` in rm2k-snes-mapdata. A cell with letters over nothing
;   keeps the window's palette, as always.
; * **The copies are built after every tint** from the layer's tinted
;   colours and the window's untinted ones —`layer_text_tint`—: RM2k tones
;   the map and not the window, and so the letters stay white over a tinted
;   tree.
;
; **Only with the camera on the 8-pixel grid**, which is where it always is
; at rest —`follow_camera` puts the hero's cell centre, 8 mod 16, at half
; the screen, and the clamps are multiples of 8 too—: then the screen's
; cells are the map's, and the window's cells land on them without moving
; the text a pixel from where RM2k draws it. A window that opens with the
; camera moving keeps the old look, and one under which the camera moves
; keeps what it copied: taro left that case out of this first phase
; (2026-10-19).
;
; **And a panorama in mode 3 is BG2 as the layer is**, since 2026-12-22, in
; the cells without letters alone —`LAYER_TILES_ONLY`—: `bg2_place`, in
; message_beside.s, says where it is, and when it cannot be carried —one
; that scrolls on its own, or stopped between two cells—. A Blurred Line's
; farewell to Lashe City was a black band across the sky.
;
; Nor with a face, a choice, the digits of a number, a big picture —which
; moves the window's tilemap—: their cells are the window's, as before. Nor
; in a cartridge whose boxes type colours, unless its project asks for it
; —`[graphics] layer_under_coloured_text`—: then this file is not assembled.
;
; A line, from its start to its letters, in `LAYER_STEP`:
;
;   1  the vblank reads the line's two rows of the layer's tilemap
;   2  the main loop puts the window's cells where the layer has none, and
;      marks which cells have a tile to read
;   3  the vblank uploads the rows to the window's plane and reads those
;      tiles into the buffer, as many as fit in each vblank
;   4  ready: the composer types, and each cell a letter inks takes its
;      composed tile in the vblank its tile goes up —`msg_layer_ink`—
;   5  the vblank puts back the window's own rows of a line that carried
;      the layer for another box and does not now
;
; **And the window's bottom row**, the band of the arrow of a message
; waiting for a key in a map that keeps it in the window's cells —see
; `msg_bands`—: it takes the layer's entries with the line's, and the
; arrow's two cells give them back when it blinks off —`msg_layer_arrow`—.
;
; Step 1 is done ahead when it can be: in the vblank the line before goes
; up —`msg_layer_ahead`—, so a line past the box's first starts at step 2
; and waits one frame, not two. Meanwhile the composer waits —`msg_layer_wait`— and the HDMA
; keeps the line's band the map's —`msg_layer_vblank`—, so the band never
; shows the window's plane before it carries the layer. **And the frames it
; waits are owed to the box** —`LAYER_OWED`—: the waits of RPG_RT's pace
; after them pay them back, a frame's letters at a time, so the box ends on
; the frame it would have without the layer. The scenes press A on that
; pace: on A Blurred Line's memory, 34 boxes over maps 5 and 6, every box is
; up on the same tick as without the layer (measured, 2026-11-14).
;
; The cost, measured on A Blurred Line's maps 5 and 6 when it was written
; (2026-11-14): see the task `a-transparent-message-keeps-the-layer-above`
; in the-advocate-work.

.ifdef layer_text_on

; Bit 6 of a map's `layer_texts`: its layer is carried in the cells without
; letters alone. `TILES_ONLY` in rm2k-snes-mapdata's `layer_text.rs`.
LAYER_TILES_ONLY = $40

.pushseg
.segment "FARBSS"
LAYER_ON:     .res 1            ; 1 while the line being composed carries it
LAYER_STEP:   .res 1            ; see above
LAYER_K:      .res 2            ; how many palettes down the text's copies are
LAYER_ONLY:   .res 1            ; `LAYER_TILES_ONLY` if its letters go over nothing
LAYER_DIRTY:  .res 1            ; 1: `LAYER_ROWS` changed since they went up
LAYER_USED:   .res 1            ; the lines whose rows carry the layer, as `line_band`
LAYER_NEXT:   .res 1            ; the line the next step is for
LAYER_FETCH:  .res 1            ; the next cell whose tile is read, 0 to 59
LAYER_BITS:   .res 2            ; `msg_layer_ink`'s scratch
LAYER_ROW:    .res 1            ; and `entry`'s
LAYER_COL:    .res 2
LAYER_VADDR:  .res 2            ; the VRAM word of the rows in `LAYER_ROWS`
LAYER_MAPROW: .res 2            ; the layer's tilemap row of the line's first
LAYER_MAPCOL: .res 2            ; and its first column
LAYER_TILE0:  .res 2            ; the window's entry for the line's first text cell
LAYER_BG2:    .res 2            ; BG2's tile base, in words
LAYER_T:      .res 2            ; scratch
LAYER_OWED:   .res 1            ; frames the box was held, to pay back
LAYER_PRE:    .res 1            ; the line whose rows were read ahead, plus one
LAYER_PRECAM: .res 2            ; and the camera they were read under
LAYER_INK:    .res WINDOW_TEXT_COLS ; per text column: bits 0 and 1 inked, top
                                ; and bottom; 2 and 3 its tile was read
LAYER_ROWS:   .res TEXT_WINDOW_COLS * 2 * 2 ; the line's two rows of the plane
LAYER_BOTTOM: .res TEXT_WINDOW_COLS * 2     ; and the window's bottom row
LAYER_MAPBOT: .res 2            ; the layer's tilemap row under that one
LAYER_LATE:   .res 1            ; vblanks in a row a step held the box and
                                ; went nowhere: see `msg_layer_steps`
LAYER_WAS:    .res 2            ; `LAYER_STEP` and `LAYER_FETCH` before them
.popseg
.assert LAYER_BOTTOM = LAYER_ROWS + TEXT_WINDOW_COLS * 2 * 2, error, "the bottom row is read as a third row of `LAYER_ROWS`"

.pushseg
.segment "FAR4"                 ; Zounds' FAR3 had no room for it, asked to
.a8
.i16

; The last line on which a tile is read: a DMA of 32 bytes and its setup
; take less than a line, before `VBLANK_WRITES_END`.
LAYER_LATEST = VBLANK_WRITES_END - 1

; The start of each line, from `msg_line_rows` with its length read: whether
; it carries the layer, and the first step if so. Keeps X and Y.
.proc msg_layer_line
.a8
.i16
    php
    phx
    phy
    sep #$20
.a8
    lda #0
    sta f:LAYER_ON
    sta f:LAYER_LATE
    lda f:msg_line
    sta f:LAYER_NEXT
    bne owing
    lda #0
    sta f:LAYER_OWED            ; a box's first line: the last box owes nothing
owing:
    ; A box typed, or a choice's options drawn again with their window up.
    lda pick_active
    cmp #PICK_NUMBER
    beq off
    lda f:MSG_TYPE
    cmp #TYPE_TYPING
    beq bare
    cmp #TYPE_BLANK
    beq off
    lda pick_active
    cmp #PICK_CHOICE
    bne off
bare:
    lda f:MSG_PLACE
    and #MSG_BARE
    beq off
    jsr line_draws
    beq off
    lda f:MSG_FACE_DRAW
    bne off
    jsl f:bg2_place             ; `BESIDE_NOW`: the layer's place, if the
    bcs off                     ; window's cells can carry it
    rep #$20
.a16
    lda map_current
    tax
    sep #$20
.a8
    lda f:layer_texts, x
    beq off
    pha
    and #LAYER_TILES_ONLY
    sta f:LAYER_ONLY
    lda pick_active
    cmp #PICK_CHOICE
    bne k
    lda #LAYER_TILES_ONLY       ; see the top: an option's letters go over
    sta f:LAYER_ONLY            ; nothing
k:
    pla
    and #$3F                    ; bit 7: the layer's own palettes keep it;
    sta f:LAYER_K               ; bit 6: no palette for its letters
    lda #0
    sta f:LAYER_K + 1
    jsr setup
    bra done
off:
    ; The line's rows carry a copy of another box's: they go back to the
    ; window's own.
    jsr this_line
    lda f:line_band, x
    cpx #0                      ; line 0: the box's bottom row too
    bne one_line
    ora #WINDOW_BAND_ARROW
one_line:
    and f:LAYER_USED
    beq done
    lda #5
    sta f:LAYER_STEP
done:
    ply
    plx
    plp
    rtl

; `msg_line` in X. A8.
this_line:
    lda f:msg_line
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    rts

; Whether the window draws on this line, in Z: `msg_line_rows` just said it.
; Not its length: an option with no text draws the bar.
line_draws:
    jsr this_line
    lda f:MSG_ROWS
    and f:line_band, x
    rts

; What the steps need, from the camera and the window as they are now. A
; line whose rows the vblank read ahead, under this same camera —see
; `msg_layer_ahead`—, starts at step 2.
setup:
    lda #1
    sta f:LAYER_ON
    sta f:LAYER_STEP
    ldx #WINDOW_TEXT_COLS - 1
    lda #0
clear:
    sta f:LAYER_INK, x
    dex
    bpl clear
    jsl f:layer_place
    lda f:LAYER_NEXT
    inc a
    cmp f:LAYER_PRE
    bne not_ahead
    jsr layer_camera
.a16
    cmp f:LAYER_PRECAM
    bne not_ahead_16
    sep #$20
.a8
    lda #2
    sta f:LAYER_STEP
not_ahead:
.a8
    lda #0
    sta f:LAYER_PRE
    rts
not_ahead_16:
    sep #$20
.a8
    bra not_ahead
.endproc

; The place `bg2_place` found as one word, to tell whether it moved. A16
; out.
layer_camera:
.a8
    rep #$20
.a16
    lda f:BESIDE_NOW + 2
    xba
    eor f:BESIDE_NOW
    rts

; The places of line `LAYER_NEXT`: its first text cell's entry, the layer's
; tilemap rows under its two rows and under the window's bottom row, and the
; column under the screen's left edge, from `BESIDE_NOW`. A8; keeps nothing.
.proc layer_place
.a8
.i16
    ; The window's entry for the line's first text cell: its tile —the
    ; window's base, the text's, the line's sixty— with the layer above's
    ; priority, which is what the converter's cells carry.
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_BG12NBA_VALUE, x
    and #$00F0
    xba                         ; BG2's base, in words
    sta f:LAYER_BG2
    lda f:map_table + M_VRAM_WINDOW, x
    sec
    sbc f:LAYER_BG2
    lsr a
    lsr a
    lsr a
    lsr a                       ; the window's first tile in BG2
    clc
    adc #WINDOW_TEXT_BASE
    sta f:LAYER_T
    lda f:LAYER_NEXT
    and #$00FF
    sta f:LAYER_TILE0
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    sec
    sbc f:LAYER_TILE0
    sbc f:LAYER_TILE0
    sbc f:LAYER_TILE0
    sbc f:LAYER_TILE0           ; line * 60
    clc
    adc f:LAYER_T
    ora #$2000                  ; `PRIORITY_ABOVE`
    sta f:LAYER_TILE0
    ; The screen's cell row of the line's top row, and the layer's tilemap
    ; row and column under the screen's first cell.
    lda f:MSG_PLACE
    and #MSG_WHERE
    asl a
    asl a
    tax
    lda f:place_rows, x
    and #$00FF
    lsr a
    lsr a
    lsr a
    clc
    adc #WINDOW_TEXT_ROW
    sta f:LAYER_T
    lda f:LAYER_NEXT
    and #$00FF
    asl a
    clc
    adc f:LAYER_T
    sta f:LAYER_T
    lda f:BESIDE_NOW + 2
    lsr a
    lsr a
    lsr a
    clc
    adc f:LAYER_T
    and #31
    sta f:LAYER_MAPROW
    ; And the window's bottom row's.
    lda f:MSG_PLACE
    and #MSG_WHERE
    asl a
    asl a
    tax
    lda f:place_rows, x
    and #$00FF
    lsr a
    lsr a
    lsr a
    clc
    adc #WINDOW_ARROW_ROW
    sta f:LAYER_T
    lda f:BESIDE_NOW + 2
    lsr a
    lsr a
    lsr a
    clc
    adc f:LAYER_T
    and #31
    sta f:LAYER_MAPBOT
    lda f:BESIDE_NOW
    lsr a
    lsr a
    lsr a
    and #63
    sta f:LAYER_MAPCOL
    sep #$20
.a8
    rtl
.endproc

; From `upload_line`, right before its line goes up: a choice's rows, so that
; the bar comes and goes whole. The rows and the tiles in two vblanks showed a
; frame of the line with neither the bar nor the map. A8; keeps X and Y.
.proc msg_layer_with_line
.a8
.i16
    lda pick_active
    cmp #PICK_CHOICE
    bne done
    lda f:LAYER_DIRTY
    beq done
    jsl f:layer_rows_up
    lda #0
    sta f:LAYER_DIRTY
done:
    rtl
.endproc

; From `upload_line`, in the vblank its line went up: the next line's rows
; of the layer read now, ahead of it, so that it does not wait for a vblank
; of its own when it starts —`setup`—. Only in a window that would carry
; the layer and with nothing of the previous line left to go up; the line
; checks the rest when it starts. Keeps X and Y.
.proc msg_layer_ahead
.a8
.i16
    php
    phx
    phy
    sep #$20
.a8
    ; Not after the box's last line: the next one is the first of a box that
    ; may open elsewhere on the screen, or over cells changed meanwhile, and
    ; it reads its rows itself. Until 2026-12-21 they were read here too, and
    ; a box at the top after one at the bottom carried the bottom's.
    lda f:msg_line
    cmp #WINDOW_TEXT_LINES
    bcs done
    lda f:LAYER_STEP
    beq free
    cmp #4
    bne done
free:
    lda f:MSG_PLACE
    and #MSG_BARE
    beq done
    rep #$20
.a16
    lda map_current
    tax
    sep #$20
.a8
    lda f:layer_texts, x
    beq done
    jsl f:bg2_place
    bcs done
    ; Only if it fits after the line's 1920 bytes: late, the line reads its
    ; rows in a vblank of its own, step 1. A VRAM read with the PPU
    ; drawing gives the console's garbage —tiles of the map where letters
    ; go—, which no emulator here gives.
    jsl f:vblank_line
.a16
    cmp #LAYER_ROWS_LATEST + 1
    sep #$20
.a8
    bcs done
    ; The rows the last line's letters changed go up first: its tiles just
    ; did.
    lda f:LAYER_DIRTY
    beq clean
    jsl f:layer_rows_up
    lda #0
    sta f:LAYER_DIRTY
clean:
    lda f:msg_line
    sta f:LAYER_NEXT
    inc a
    sta f:LAYER_PRE
    jsl f:layer_place
    jsl f:layer_read
    rep #$20
.a16
    lda f:BESIDE_NOW + 2
    xba
    eor f:BESIDE_NOW
    sta f:LAYER_PRECAM
    VBLANK_WROTE 16
done:
    ply
    plx
    plp
    rtl
.endproc

; From `msg_pace_vblank`, in the vblank: the layer's steps if they still
; fit —`LAYER_ROWS_LATEST`—, with the carry as `msg_layer_vblank` leaves
; it, and set when late. **And the vblanks a step of the vblank's held the
; box and went nowhere**, in a row —`LAYER_LATE`—: steps 1, 3 and 5 hold
; the composer —`msg_layer_wait`— until they are done, and a vblank whose
; work before them always ends past their last line would hold it
; forever, as a line of the box would (`upload_line`). From `WAIT_CEILING`
; on, `flush_video` puts the screen in forced blank for the window's
; writes, and the clocks say they fit. Keeps X and Y.
.proc msg_layer_steps
.a8
.i16
    lda f:LAYER_STEP
    sta f:LAYER_WAS
    lda f:LAYER_FETCH
    sta f:LAYER_WAS + 1
    jsl f:vblank_line
.a16
    cmp #LAYER_ROWS_LATEST + 1
    sep #$20
.a8
    bcs late
    jsl f:msg_layer_vblank
    VBLANK_WROTE 8              ; keeps the carry
    php
    bra count
late:
    php                         ; the carry set: what follows waits too
count:
    lda f:LAYER_STEP
    cmp f:LAYER_WAS
    bne moved
    lda f:LAYER_FETCH
    cmp f:LAYER_WAS + 1
    bne moved
    lda f:LAYER_STEP
    cmp #1
    beq held
    cmp #3
    beq held
    cmp #5
    bne moved
held:
    lda f:LAYER_LATE
    inc a
    beq counted                 ; it does not wrap
    sta f:LAYER_LATE
    bra counted
moved:
    lda #0
    sta f:LAYER_LATE
counted:
    plp
    rtl
.endproc

; From `msg_next`, before each letter: the carry set while the line's layer
; is not ready, and the composer types nothing. Step 2 is done here.
.proc msg_layer_wait
.a8
.i16
    lda f:MSG_TYPE
    beq ready                   ; options drawn again: `msg_layer_line_end`
    lda f:LAYER_STEP
    beq ready
    cmp #4
    beq ready
    cmp #2
    beq cells
held:
    ; A frame that would have typed —its budget whole, no wait— is owed.
    lda f:MSG_TYPE
    cmp #TYPE_TYPING
    bne not_owed
    lda f:MSG_BUDGET
    cmp #MSG_CHARS
    bne not_owed
    lda f:LAYER_OWED
    inc a
    beq not_owed                ; it does not wrap
    sta f:LAYER_OWED
not_owed:
    sec
    rtl
ready:
    clc
    rtl
cells:
    phx
    phy
    jsr layer_cells
    lda #0
    sta f:LAYER_FETCH
    lda #3
    sta f:LAYER_STEP
    ply
    plx
    ; and held: the tiles are read in the next vblank. Letters could go
    ; into the cells with no tile to read meanwhile, but a frame cut in the
    ; middle is not one the pace can pay back whole.
    bra held
.endproc

; Step 2, the cells of both rows from the layer's entries read into
; `LAYER_ROWS`. A8; keeps nothing.
.proc layer_cells
.a8
.i16
    ; Each text cell of both rows: the window's own entry where the layer
    ; has no tile, and where it has one, the mark that its tile is read.
    ; A flipped one is not: the composer cannot flip it, so a letter there
    ; goes over nothing, in the window's palette.
    ldy #0                      ; the column
column:
    rep #$20
.a16
    tya
    inc a
    asl a
    tax                         ; the top row's word of this column
    lda #0
    jsr one
    txa
    clc
    adc #TEXT_WINDOW_COLS * 2
    tax                         ; and the bottom's
    lda #1
    jsr one
    sep #$20
.a8
    iny
    cpy #WINDOW_TEXT_COLS
    bne column
    rts

; Row A (0 or 1) of column Y, whose word in `LAYER_ROWS` is at X. A16.
one:
.a16
    sta f:LAYER_T
    ; One a letter is on already, in options drawn again, is the window's.
    phx
    tyx
    tay
    lda f:LAYER_INK, x
    cpy #0
    beq top_ink
    lsr a
top_ink:
    txy
    plx
    lsr a
    bcs windows
    lda f:LAYER_ROWS, x
    and #$03FF
    bne has_tile
windows:
    ; The window's: the line's first entry, the row's thirty and the
    ; column.
    lda f:LAYER_T
    beq top
    lda #WINDOW_TEXT_COLS
top:
    sta f:LAYER_T
    tya
    clc
    adc f:LAYER_T
    adc f:LAYER_TILE0
    sta f:LAYER_ROWS, x
    rts
has_tile:
    ; A map whose palettes have no room for the text's colours carries the
    ; layer in the cells without letters alone: none is read, as a flipped
    ; one, and a letter goes over nothing, in the window's palette.
    lda f:LAYER_ONLY
    and #$00FF
    bne flipped
    lda f:LAYER_ROWS, x
    and #$C000
    bne flipped
    phx
    tyx
    sep #$20
.a8
    lda f:LAYER_T
    beq top_read
    lda #8
    bra mark
top_read:
    lda #4
mark:
    ora f:LAYER_INK, x
    sta f:LAYER_INK, x
    rep #$20
.a16
    plx
flipped:
    rts
.endproc


; From `message_tick`, on a frame the composer waits for its last line to
; go up: in a window without its background that line waits for an
; earlier line of the vblank than a framed one's —`LINE_LATEST_BARE`—, so
; the frame it costs is owed as the layer's are, and the pace pays it
; back. A framed window keeps its pace as it was. Keeps X and Y.
.proc msg_layer_upload_held
.a8
.i16
    lda f:MSG_PLACE
    and #MSG_BARE
    beq done
    lda f:MSG_TYPE
    cmp #TYPE_TYPING
    bne done
    lda f:MSG_BUDGET
    cmp #MSG_CHARS
    bne done
    lda f:LAYER_OWED
    inc a
    beq done                    ; it does not wrap
    sta f:LAYER_OWED
done:
    rtl
.endproc

; From the box's pace —`msg_pace_tick` and `msg_next`—, on a frame its
; wait would pass with nothing typed: the carry set if that frame is one
; the layer held the box —`LAYER_OWED`— and is paid back instead, with the
; wait one frame shorter and a frame's letters more in this one's budget. So the frames a line waits for its layer come out
; of the waits after it, and the box ends on the frame it would have: the
; pace is RPG_RT's, and the scenes press A on it. Keeps X and Y.
.proc msg_layer_owed
.a8
.i16
    lda f:LAYER_OWED
    beq none
    dec a
    sta f:LAYER_OWED
    lda f:MSG_WAIT
    dec a
    sta f:MSG_WAIT
    ; And the letters that frame would have typed: a frame's budget more.
    lda f:MSG_BUDGET
    clc
    adc #MSG_CHARS
    sta f:MSG_BUDGET
    sec
    rtl
none:
    clc
    rtl
.endproc

; The cells the letter just composed inked, from `ink_dirty` with
; `comp_glyph` and `comp_base` as `compose_char` left them: each one newly
; inked takes its composed tile, in the text's copy of the layer's palette
; if the layer's tile was read into it. A16 in and out; keeps X and Y.
.proc msg_layer_ink
.a16
.i16
    php
    phx
    phy
    sep #$20
.a8
    lda f:LAYER_ON
    beq done
    lda f:MSG_TYPE
    beq marks                   ; drawn again: marked for `layer_cells`
    lda f:LAYER_STEP
    cmp #4
    bne done
marks:
    ; Which of its two cells and two rows the glyph inks: the font says
    ; per row what each cell inks, 0 where nothing is drawn —see
    ; font_ink.s—. Bits 0 and 1 its cell's top and bottom, 2 and 3 the
    ; next one's.
    rep #$20
.a16
    lda #0
    sta f:LAYER_BITS
    ldy #0
    ldx #0                      ; the glyph's row
row:
    lda [comp_glyph], y
    beq no_first
    jsr bit_of_row
    ora f:LAYER_BITS
    sta f:LAYER_BITS
no_first:
    iny
    iny
    iny
    iny
    lda [comp_glyph], y
    beq no_second
    jsr bit_of_row
    asl a
    asl a
    ora f:LAYER_BITS
    sta f:LAYER_BITS
no_second:
    iny
    iny
    iny
    iny
    inx
    cpx #FONT_PRE_ROWS
    bne row
    ; Its cell, from the text area's left, and the next one.
    lda comp_base
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    tay
    sep #$20
.a8
    lda f:LAYER_BITS
    and #3
    jsr cell
    iny
    cpy #WINDOW_TEXT_COLS
    bcs done
    lda f:LAYER_BITS
    lsr a
    lsr a
    jsr cell
done:
    ply
    plx
    plp
    rtl

; The bit of glyph row X: 1 if it falls in the top cell row, 2 in the
; bottom one. A16.
bit_of_row:
.a16
    txa
    cmp #8 - TEXT_OFS_Y
    lda #1
    bcc in_top
    lda #2
in_top:
    rts

; Column Y, inked in the rows of A's bits 0 and 1: the rows newly inked
; take their composed entry. A8; keeps Y.
cell:
.a8
    phy
    tyx
    sta f:LAYER_T
    lda f:LAYER_INK, x
    and #3
    eor #$FF
    and f:LAYER_T
    beq unchanged
    sta f:LAYER_T
    ora f:LAYER_INK, x
    sta f:LAYER_INK, x
    lda f:MSG_TYPE
    beq unchanged
    lda f:LAYER_T
    lsr a
    bcc no_top
    pha
    lda #0
    jsr entry
    pla
no_top:
    lsr a
    bcc unchanged
    lda #1
    jsr entry
unchanged:
    ply
    rts

; The composed entry of column Y, row A: the window's tile for that cell,
; in the text's copy of the layer's palette if the layer's tile was read
; into it, and in the window's if not. A8; keeps X and Y.
entry:
.a8
    phx
    phy
    sta f:LAYER_ROW
    rep #$20
.a16
    tya
    sta f:LAYER_COL
    lda f:LAYER_ROW
    and #$00FF
    beq tile_top
    lda #WINDOW_TEXT_COLS       ; the bottom row's tiles are thirty further
tile_top:
    clc
    adc f:LAYER_COL
    adc f:LAYER_TILE0
    sta f:LAYER_T               ; the window's entry, palette 0
    lda f:LAYER_ROW
    and #$00FF
    beq word_top
    lda #TEXT_WINDOW_COLS       ; and the bottom row's words, a row further
word_top:
    sec                         ; past the column left of the text
    adc f:LAYER_COL
    asl a
    tax                         ; the cell's word in `LAYER_ROWS`
    phx
    lda f:LAYER_COL
    tax
    sep #$20
.a8
    lda f:LAYER_ROW
    beq read_top
    lda #8
    bra read
read_top:
    lda #4
read:
    and f:LAYER_INK, x
    plx
    cmp #0                      ; `plx` left Z from X
    rep #$20
.a16
    beq window
    ; The text's copy of the layer's palette: the layer's, K palettes down.
    lda f:LAYER_ROWS, x
    xba
    lsr a
    lsr a
    and #$0007
    sec
    sbc f:LAYER_K
    asl a
    asl a
    xba                         ; the palette, in bits 10 to 12
    ora f:LAYER_T
    sta f:LAYER_T
window:
    lda f:LAYER_T
    sta f:LAYER_ROWS, x
    sep #$20
.a8
    lda #1
    sta f:LAYER_DIRTY
    ply
    plx
    rts
.endproc
.assert TYPE_NONE = 0, error, "the layer's steps take MSG_TYPE's Z for a box drawn again"

; From `choice_line_end`, with an option's line composed whole and about to
; go up: its rows go up with it. Under the bar, which is the System's cursor
; and covers the line, every cell is the window's; the bar is only on the
; screen from here on, so until then the line typed is as any other.
;
; Drawn again, the rows are made here: the letters were composed while the
; vblank read them, so a line that takes the composer more than a frame waits
; for nothing. The carry set if they are not read yet. A8; keeps nothing.
.proc msg_layer_line_end
.a8
.i16
    lda f:LAYER_ON
    beq done
    lda pick_sel
    clc
    adc f:pick_first
    cmp f:LAYER_NEXT
    beq bar
    lda f:MSG_TYPE
    bne done                    ; typed: they went up as it was
    lda f:LAYER_STEP
    cmp #1
    beq waits                   ; the carry is set
    jsr layer_cells
    bra up
bar:
    ldy #0                      ; the column
    rep #$20
.a16
column:
    tya
    inc a
    asl a
    tax
    tya
    clc
    adc f:LAYER_TILE0
    sta f:LAYER_ROWS, x
    adc #WINDOW_TEXT_COLS       ; the bottom row's
    sta f:LAYER_ROWS + TEXT_WINDOW_COLS * 2, x
    iny
    cpy #WINDOW_TEXT_COLS
    bne column
    sep #$20
.a8
    jsr layer_vaddr             ; which step 1 may not have reached
up:
    lda #4
    sta f:LAYER_STEP
    lda #1
    sta f:LAYER_DIRTY
done:
    clc
waits:
    rtl
.endproc

; From `msg_pace_vblank`, after the cells typed went up: the steps that
; touch VRAM. The carry set while the HDMA tables have to wait, so that the
; line's band does not turn on before the plane carries the layer.
.proc msg_layer_vblank
.a8
.i16
    ; The rows letters changed, with their tiles: not if those did not go
    ; up this vblank, which would show a cell pointing at a tile that is
    ; not there yet.
    lda f:LAYER_DIRTY
    beq no_dirty
    lda f:MSG_TYPED
    bne no_dirty
    lda f:msg_upload
    bne no_dirty
    jsr rows_up
    lda #0
    sta f:LAYER_DIRTY
no_dirty:
    lda f:LAYER_STEP
    cmp #1
    beq read
    cmp #2
    beq hold
    cmp #3
    beq fetch
    cmp #5
    bne free
    jmp restore
free:
    clc
    rtl
hold:
    sec
    rtl

read:
    jsl f:layer_read
    lda #0
    sta f:LAYER_PRE             ; `LAYER_ROWS` is this line's now
    lda #2
    sta f:LAYER_STEP
    sec
    rtl

; Step 1's reading, also `msg_layer_ahead`'s. A8.
read_rows:
    jsr vaddr_next
    lda #$80
    sta f:VMAIN
    lda #$81                    ; from the PPU to the RAM, two registers
    sta f:DMAP0
    lda #<VMDATALREAD
    sta f:BBAD0
    lda #^LAYER_ROWS
    sta f:A1B0
    rep #$20
.a16
    lda f:LAYER_MAPROW
    ldx #0
    jsr read_row
    lda f:LAYER_MAPROW
    inc a
    and #31
    ldx #TEXT_WINDOW_COLS * 2
    jsr read_row
    lda f:LAYER_MAPBOT
    ldx #TEXT_WINDOW_COLS * 2 * 2
    jsr read_row
    sep #$20
.a8
    rts

fetch:
    lda f:LAYER_FETCH
    bne fetching
    jsr rows_up                 ; the rows first, with the layer's entries
    jsr bottom_up               ; and the bottom row
    jsr line_bit
    ora #WINDOW_BAND_ARROW
    ora f:LAYER_USED
    sta f:LAYER_USED
fetching:
    lda #$80
    sta f:VMAIN
    lda #$81
    sta f:DMAP0
    lda #<VMDATALREAD
    sta f:BBAD0
    lda #0
    sta f:A1B0                  ; `text_buf` lives in bank 0
cell:
    lda f:LAYER_FETCH
    cmp #2 * WINDOW_TEXT_COLS
    bcc more
    jmp all
more:
    ; The clock every eight cells, not only before a tile: walking the
    ; sixty cells without one takes some ten lines on its own, and that
    ; ran `flush_video` past the vblank's end (measured on the memory,
    ; 2026-11-15). Eight cells are about a line.
    bit #7
    bne walk
    jsr clock
    bcc walk_on
    jmp later
walk_on:
    lda f:LAYER_FETCH
walk:
    ; Its column and row.
    ldy #0
    cmp #WINDOW_TEXT_COLS
    bcc top
    sbc #WINDOW_TEXT_COLS       ; the carry is set
    iny
top:
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:LAYER_INK, x
    cpy #0
    beq top_bit
    lsr a
top_bit:
    and #4
    beq next
    jsr clock
    bcs later
    ; The layer's tile, from VRAM, to the cell's place in the buffer.
    rep #$20
.a16
    txa
    sta f:LAYER_COL
    cpy #0
    beq word_top
    clc
    adc #TEXT_WINDOW_COLS
word_top:
    inc a
    asl a
    tax
    lda f:LAYER_ROWS, x
    and #$03FF
    asl a
    asl a
    asl a
    asl a
    clc
    adc f:LAYER_BG2
    sta f:VMADDL
    jsr prefetched
    lda f:LAYER_COL
    asl a
    asl a
    asl a
    asl a
    asl a
    cpy #0
    beq buffer_top
    clc
    adc #WINDOW_TEXT_COLS * 32  ; the bottom row's tiles, past the top's
buffer_top:
    clc
    adc #.loword(text_buf)
    sta f:A1T0L
    lda #32
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
next:
    lda f:LAYER_FETCH
    inc a
    sta f:LAYER_FETCH
    jmp cell
all:
    lda #4
    sta f:LAYER_STEP
later:
    clc
    rtl

restore:
    jsr line_bit
    and f:LAYER_USED
    beq restore_bottom
    jsr vaddr_next
    lda #$80
    sta f:VMAIN
    lda #$01
    sta f:DMAP0
    lda #$18
    sta f:BBAD0
    lda f:MSG_CELLS_PTR + 2
    sta f:A1B0
    rep #$20
.a16
    lda f:LAYER_NEXT
    and #$00FF
    asl a
    clc
    adc #TEXT_WINDOW_ROWS + WINDOW_TEXT_ROW
    xba
    lsr a
    lsr a                       ; times 64 bytes a row
    clc
    adc f:MSG_CELLS_PTR
    sta f:A1T0L
    lda f:LAYER_VADDR
    sta f:VMADDL
    lda #TEXT_WINDOW_COLS * 2 * 2
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    jsr line_bit
    eor #$FF
    and f:LAYER_USED
    sta f:LAYER_USED
restore_bottom:
    ; The bottom row, with the box's first line.
    lda f:LAYER_NEXT
    bne restored
    lda f:LAYER_USED
    and #WINDOW_BAND_ARROW
    beq restored
    lda f:MSG_CELLS_PTR + 2
    sta f:A1B0
    rep #$20
.a16
    lda f:MSG_CELLS_PTR
    clc
    adc #(TEXT_WINDOW_ROWS + WINDOW_ARROW_ROW) * TEXT_WINDOW_COLS * 2
    sta f:A1T0L
    jsr bottom_word
    sta f:VMADDL
    lda #TEXT_WINDOW_COLS * 2
    sta f:DAS0L
    sep #$20
.a8
    lda #$80
    sta f:VMAIN
    lda #$01
    sta f:DMAP0
    lda #$18
    sta f:BBAD0
    lda #$01
    sta f:MDMAEN
    lda f:LAYER_USED
    and #$FF ^ WINDOW_BAND_ARROW
    sta f:LAYER_USED
restored:
    lda #0
    sta f:LAYER_STEP
    clc
    rtl

; The VRAM word of the window's bottom row in the plane without the frame.
; A16.
bottom_word:
.a16
    lda f:MSG_SC
    and #$00FC
    xba
    clc
    adc #(TEXT_WINDOW_ROWS + WINDOW_ARROW_ROW) * TEXT_WINDOW_COLS
    rts

; `LAYER_BOTTOM` to the window's bottom row. A8.
bottom_up:
.a8
    lda #$80
    sta f:VMAIN
    lda #$01
    sta f:DMAP0
    lda #$18
    sta f:BBAD0
    lda #^LAYER_BOTTOM
    sta f:A1B0
    rep #$20
.a16
    jsr bottom_word
    sta f:VMADDL
    lda #.loword(LAYER_BOTTOM)
    sta f:A1T0L
    lda #TEXT_WINDOW_COLS * 2
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    rts

; `LAYER_VADDR` for line `LAYER_NEXT`: its two rows of the window's plane
; without the frame, ten rows below the framed one.
vaddr_next:
.a8
    rep #$20
.a16
    lda f:LAYER_NEXT
    and #$00FF
    asl a
    clc
    adc #TEXT_WINDOW_ROWS + WINDOW_TEXT_ROW
    asl a
    asl a
    asl a
    asl a
    asl a                       ; thirty-two words a row
    sta f:LAYER_VADDR
    lda f:MSG_SC
    and #$00FC
    xba
    clc
    adc f:LAYER_VADDR
    sta f:LAYER_VADDR
    sep #$20
.a8
    rts

; Line `LAYER_NEXT`'s bit, as `line_band`'s. A8.
line_bit:
.a8
    lda f:LAYER_NEXT
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:line_band, x
    rts

; Long doors to the two above.
read_rows_l:
    jsr read_rows
    rtl
rows_up_l:
    jsr rows_up
    rtl

; `LAYER_ROWS` to the window's plane at `LAYER_VADDR`. A8.
rows_up:
.a8
    lda #$80
    sta f:VMAIN
    lda #$01
    sta f:DMAP0
    lda #$18
    sta f:BBAD0
    lda #^LAYER_ROWS
    sta f:A1B0
    rep #$20
.a16
    lda f:LAYER_VADDR
    sta f:VMADDL
    lda #.loword(LAYER_ROWS)
    sta f:A1T0L
    lda #TEXT_WINDOW_COLS * 2 * 2
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    rts

; Row A of the layer's tilemap, from column `LAYER_MAPCOL` on for
; thirty-two, to `LAYER_ROWS` at byte X: the tilemap is two 32x32 screens
; side by side, so it is two pieces, the second from the other screen's
; left edge. A16, with the DMA's channel set up.
read_row:
.a16
    asl a
    asl a
    asl a
    asl a
    asl a
    sta f:LAYER_T               ; the row's first word in a screen
    txa
    clc
    adc #.loword(LAYER_ROWS)
    sta f:A1T0L
    lda f:LAYER_MAPCOL
    and #31
    sta f:LAYER_COL             ; the column inside its screen
    lda f:LAYER_MAPCOL
    and #32
    asl a
    asl a
    asl a
    asl a
    asl a                       ; the screen: $400 words each
    pha
    clc
    adc f:LAYER_T
    adc f:LAYER_COL
    adc #VRAM_ABOVE_MAP
    sta f:VMADDL
    jsr prefetched
    lda #32
    sec
    sbc f:LAYER_COL
    asl a
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    rep #$20
.a16
    pla
    eor #$0400                  ; the other screen, from its left edge
    clc
    adc f:LAYER_T
    adc #VRAM_ABOVE_MAP
    sta f:VMADDL
    jsr prefetched
    lda f:LAYER_COL
    asl a
    beq one_piece               ; zero bytes would be 64 KB
    sta f:DAS0L                 ; `A1T0L` went on past the first piece
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    rep #$20
.a16
one_piece:
    rts

; After writing VMADD for a read, the word that comes twice, read and
; thrown away: the first read loads the prefetch again from the same
; address before moving on —see `keep` in menu_list.s—, and without it the
; row lands one cell to the right. A16, which it keeps.
prefetched:
.a16
    sep #$20
.a8
    lda f:VMDATALREAD
    lda f:VMDATALREAD + 1
    rep #$20
.a16
    rts

; The carry set if the vblank is too far along for one more tile: as
; `upload_line`'s, with its own last line; clear in forced blank, see
; `WAIT_CEILING`. A8.
clock:
.a8
    lda f:vb_forced
    bne fits
    lda f:STAT78                ; resets the counters' flip-flop
    lda f:SLHV                  ; latches them
    lda f:OPVCT
    xba
    lda f:OPVCT
    and #$01                    ; the ninth bit; the rest is open bus
    xba
    rep #$20
.a16
    cmp #LAYER_LATEST + 1
    bcs late
    cmp #LINES + 1              ; on the screen's lines: the vblank is over
    bcc late
fits:
    sep #$20
.a8
    clc
    rts
late:
    sep #$20
.a8
    sec
    rts
.endproc

; From `msg_arrow`, which just wrote the arrow's cells, with VMAIN at
; $80: off, in a window without its background whose bottom row carries the
; layer, they are the layer's and not the window's blank ones. Keeps X and Y.
.proc msg_layer_arrow
.a8
.i16
    lda f:MSG_ARROW_UP
    bne done
    lda f:MSG_PLACE
    and #MSG_BARE
    beq done
    lda f:LAYER_USED
    and #WINDOW_BAND_ARROW
    beq done
    phx
    rep #$20
.a16
    lda f:MSG_SC
    and #$00FC
    xba
    clc
    adc #(TEXT_WINDOW_ROWS + WINDOW_ARROW_ROW) * TEXT_WINDOW_COLS + WINDOW_ARROW_COL
    sta f:VMADDL
    ldx #0
cell:
    lda f:LAYER_BOTTOM + WINDOW_ARROW_COL * 2, x
    sta f:VMDATAL
    inx
    inx
    cpx #WINDOW_ARROW_CELLS * 2
    bne cell
    sep #$20
.a8
    plx
done:
    rtl
.endproc

; Another panorama's tiles are over the ones the window's lines name: the
; window's own cells of the plane without the frame, whole, before the layer
; is seen again. From `pano_live`, in a vblank, if `LAYER_USED` says any
; line has them. A8; keeps X and Y.
.proc msg_layer_drop
.a8
.i16
    lda #0
    sta f:LAYER_USED
    lda #$80
    sta f:VMAIN
    lda #$01
    sta f:DMAP0
    lda #$18
    sta f:BBAD0
    lda f:MSG_CELLS_PTR + 2
    sta f:A1B0
    rep #$20
.a16
    lda f:MSG_CELLS_PTR
    clc
    adc #TEXT_WINDOW_ROWS * TEXT_WINDOW_COLS * 2
    sta f:A1T0L
    lda f:MSG_SC
    and #$00FC
    xba
    adc #TEXT_WINDOW_ROWS * TEXT_WINDOW_COLS ; the carry is clear
    sta f:VMADDL
    lda #TEXT_WINDOW_ROWS * TEXT_WINDOW_COLS * 2
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    rtl
.endproc

; `msg_layer_vblank`'s reading of the rows of `LAYER_NEXT` and its upload of
; `LAYER_ROWS`, for `msg_layer_ahead`. A8.
layer_read = msg_layer_vblank::read_rows_l
layer_rows_up = msg_layer_vblank::rows_up_l
; And where they go, for `msg_layer_line_end`. A8, by `jsr`.
layer_vaddr = msg_layer_vblank::vaddr_next

; The text's copies of the layer's palettes, in `cgram_shadow`, from what
; `apply_tint` just left there: the layer's colours tinted, and at the
; text's entries —`LAYER_TEXT_ENTRIES`— the window's, untinted, from its
; palette in the ROM. In a map whose layer keeps the text in its own
; palettes —bit 7 of its `layer_texts`, no copies— the same over those:
; no pixel of the layer uses the text's entries there. From the end of `apply_tint`, so that every tint and
; every load builds them. Keeps nothing.
.proc layer_text_tint
.a8
.i16
    rep #$20
.a16
    lda map_current
    tax
    sep #$20
.a8
    lda f:layer_texts, x
    beq none
    cmp #LAYER_TILES_ONLY
    bne some
none:
    rtl
some:
    rep #$20
.a16
    and #$007F
    asl a
    asl a
    asl a
    asl a
    asl a
    sta f:LAYER_BITS            ; how far down the copies are, in bytes: 0
                                ; when the layer's own palettes keep the text
    ldx map_ofs
    lda f:map_table + M_ABOVE_FIRST, x
    and #$00FF
    asl a
    sta f:LAYER_T               ; the layer's first byte in the shadow
    lda #2 * 128
    sec
    sbc f:LAYER_T
    sta f:LAYER_COL             ; and its palettes' bytes, up to the sprites'
    win_lo window_cgram, WS_CGRAM
    sta tint_ptr
    sep #$20
.a8
    win_bank window_cgram, WS_CGRAM
    sta tint_ptr + 2
    rep #$20
.a16
    ldx #0                      ; the byte, in the layer's and in the copies'
each:
    txa
    and #$001F
    tay                         ; inside its palette
    phx
    tyx
    lda f:entry_bits, x
    plx
    and #LAYER_TEXT_ENTRIES
    beq layer
.if ::TEXT_INK_ENTRY > 0
.if ::TEXT_INKS > 1
    ; The inks' entries, the last of the text's, take the box's. No pixel of
    ; the layer is on them, so one that no colour has may hold anything.
    cpy #2 * INKS_FIRST_ENTRY
    bcc window
    phx
    tyx
    lda f:MSG_INK_WORD - 2 * INKS_FIRST_ENTRY, x
    plx
    bra put
window:
.else
    ; The ink's entry takes the box's ink while a colour has it.
    cpy #2 * TEXT_INK_ENTRY
    bne window
    lda f:MSG_INK
    and #$0080
    bne window
    lda f:MSG_INK_WORD
    bra put
window:
.endif
.endif
    lda [tint_ptr], y           ; the window's, untinted
    bra put
layer:
    phx
    txa
    clc
    adc f:LAYER_T
    tax
    lda f:cgram_shadow, x       ; the layer's, tinted
    plx
put:
    phx
    pha
    txa
    clc
    adc f:LAYER_T
    sec
    sbc f:LAYER_BITS            ; the copies, K palettes down
    tax
    pla
    sta f:cgram_shadow, x
    plx
    inx
    inx
    txa
    cmp f:LAYER_COL
    bne each
    sep #$20
.a8
    rtl
.endproc

.if ::TEXT_INK_ENTRY > 0
; The box's ink, `MSG_INK_WORD`, into the text's copies of the layer's
; palettes —or into the layer's own, when they keep the text—, in CGRAM and
; in `cgram_shadow`: a coloured letter over the layer takes it there as it
; does in the window's palette. From the vblank that writes it into the
; window's, `msg_pace_vblank`. Only into the copies when there are some: the
; layer's own palettes, right over them, draw the whole map with a colour of
; the layer's in that entry. Keeps nothing; A8 in and out.
.proc layer_ink
.a8
.i16
    rep #$20
.a16
    lda map_current
    tax
    sep #$20
.a8
    lda f:layer_texts, x
    beq none
    cmp #LAYER_TILES_ONLY
    bne some
none:
    rtl
some:
    and #$3F
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    sta f:LAYER_T               ; how far down the copies are, in entries
    ldx map_ofs
    lda f:map_table + M_ABOVE_FIRST, x
    and #$00FF
    sta f:LAYER_COL             ; the copies end where the layer's own start
    sec
    sbc f:LAYER_T
    cmp f:LAYER_COL
    bne copies
    pha
    lda #128                    ; and those, up to the sprites'
    sta f:LAYER_COL
    pla
copies:
    clc
    adc #INKS_FIRST_ENTRY
    tax                         ; the first one's ink entry
each:
    txa
    sep #$20
.a8
    sta f:CGADD
.repeat 2 * ::INKS_KEPT, K
    lda f:MSG_INK_WORD + K
    sta f:CGDATA
.endrepeat
    rep #$20
.a16
    phx
    txa
    asl a
    tax
.repeat ::INKS_KEPT, K
    lda f:MSG_INK_WORD + 2 * K
    sta f:cgram_shadow + 2 * K, x
.endrepeat
    plx
    txa
    clc
    adc #16                     ; a palette's entries
    tax
    cmp f:LAYER_COL
    bcc each
    sep #$20
.a8
    rtl
.endproc
.endif

; Each entry of a palette's bit, by its byte.
entry_bits:
    .word $0001, $0002, $0004, $0008, $0010, $0020, $0040, $0080
    .word $0100, $0200, $0400, $0800, $1000, $2000, $4000, $8000

; The copies to CGRAM, from `cgram_shadow` and never from the flash's
; `pal_buf`: the letters do not flash —RM2k's window does not—, and
; `pal_buf` has nothing there. From `upload_palettes`. Keeps nothing.
.proc layer_text_upload
.a8
.i16
    rep #$20
.a16
    lda map_current
    tax
    sep #$20
.a8
    lda f:layer_texts, x
    and #$3F                    ; no copies: the layer's own went up already,
    beq done                    ; or no palette is the text's
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a
    sta f:DAS0L
    sta f:LAYER_T
    ldx map_ofs
    lda f:map_table + M_ABOVE_FIRST, x
    and #$00FF
    asl a
    sec
    sbc f:LAYER_T               ; the copies' first byte
    pha
    clc
    adc #.loword(cgram_shadow)
    sta f:A1T0L
    pla
    lsr a
    sep #$20
.a8
    sta f:CGADD
    lda #0
    sta f:A1B0                  ; the shadow lives in bank 0
    sta f:DMAP0                 ; one register, byte by byte
    lda #$22
    sta f:BBAD0                 ; CGDATA
    lda #$01
    sta f:MDMAEN
done:
    rtl
.endproc

.popseg
.endif
