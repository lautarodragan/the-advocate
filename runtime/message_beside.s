; --- what is beside a message's frame --------------------------------------------
;
; On the window's lines BG2 is the window's tilemap from edge to edge, and
; BG2 is the map's too: its layer above, or its panorama in mode 3. A window
; as wide as the screen covers all of it; **a frame drawn by the game's own
; pictures does not** —see window_system.s—, and beside it the ground and
; the characters showed, which are BG1 and objects, and what BG2 draws did
; not: no roofs, and over a panorama black (Ib's crayon maps, 2026-12-22).
;
; So the window's cells that the frame does not cover carry the map's
; entries. Both tilemaps name tiles from BG2's base, so an entry is valid in
; either as it is, and no tile nor colour is spent. As message_layer.s does
; on the lines of a window without its background, whose reasons hold here:
; **only with BG2 on the 8-pixel grid**, which the camera at rest always is,
; and a panorama too when it goes with the camera pixel by pixel or at half
; its step. One that scrolls on its own, or goes at another proportion and
; stops between two cells, keeps the old look: black.
;
; A cell the frame covers in part is the frame's, and what is left of it
; shows no BG2. Above and below that is not seen, since the window takes only
; the frame's own lines —`frame_mask`—; at its sides it is, up to seven
; columns.
;
; The steps, in `BESIDE_STEP`, while the box's lines are blanked with no
; window up yet —four vblanks—, so that the box opens when it did:
;
;   1, 2  the vblank reads five rows each of the map's tilemap under the
;         window into `BESIDE_ROWS`, out of VRAM
;   3     the main loop puts the frame's own cells over them, and the face's
;   4     the vblank writes the plane: one DMA
;
; What the plane carries is told by `BESIDE_KEY` —where BG2 is and which
; face—, and any other starts them again: also with the box up, when a
; camera that moved under it stops on the grid.

; Where BG2 shows the map now —its layer above, or the panorama in mode 3—:
; the pixel of its tilemap at the screen's top left corner, across in
; `BESIDE_NOW` and down in `BESIDE_NOW + 2`. The carry set if the window's
; cells cannot carry it: off the 8-pixel grid, a panorama that scrolls on its
; own, a veil —which is seen through, and a window's line is not blended—,
; or a big picture up, which has the window's tilemap elsewhere. A8; keeps X
; and Y.
.if ::MESSAGE_FRAMES > 0 || .defined(::layer_text_on)
.pushseg
.segment "FARBSS"
BESIDE_NOW:   .res 5            ; and `MSG_FACE_DRAW`, compared with `BESIDE_KEY`
.popseg
.pushseg
.segment "FAR4"
.a8
.i16
.proc bg2_place
.a8
.i16
    phx
    ldx map_ofs
    lda f:map_table + M_VRAM_WINDOW_MAP + 1, x
    cmp f:MSG_SC
    bne cannot
    lda f:PANO_ON
    cmp #3
    beq panorama
    rep #$20
.a16
    lda screen_x
    sta f:BESIDE_NOW
    lda scroll_y
    inc a                       ; the PPU shows line vofs + 1
    bra placed
panorama:
.a8
    rep #$20
.a16
    lda f:PANO_ENT
    tax
    lda f:PANO_AUTO
    ora f:PANO_AUTO + 2
    bne cannot
.ifdef veil_maps
    lda f:pano_table + PT_FLAGS, x
    and #VEIL_FLAG
    bne cannot
.endif
    lda f:PANO_UX
    sta f:BESIDE_NOW
    lda f:PANO_UX + 2
placed:
    sta f:BESIDE_NOW + 2
    ora f:BESIDE_NOW
    and #7
    bne cannot
    sep #$20
.a8
    plx
    clc
    rtl
cannot:
    sep #$20
.a8
    plx
    sec
    rtl
.endproc
.popseg
.endif

.if ::MESSAGE_FRAMES > 0
.pushseg
.segment "FARBSS"
BESIDE_STEP:  .res 1            ; see above; 0, nothing to do
BESIDE_HAS:   .res 1            ; 1: the plane is not the ROM's cells
BESIDE_OWN:   .res 1            ; 1: the steps put the ROM's cells back
BESIDE_LATE:  .res 1            ; vblanks the box waited for them to open
BESIDE_KEY:   .res 5            ; what the plane carries: see `BESIDE_NOW`
BESIDE_ROW:   .res 2            ; the next row to read, in words of a screen
BESIDE_WORD:  .res 4            ; the first VRAM word of each of its two pieces
BESIDE_BYTES: .res 4            ; and their bytes, the second's 0 if one is all
BESIDE_AT:    .res 2            ; where in `BESIDE_ROWS`
BESIDE_COUNT: .res 2
.if ::MESSAGE_FACES > 0
BESIDE_FACE:  .res 6 * 6 * 2    ; what is under the face, for when it goes
.endif
.popseg

BESIDE_BYTES_ROW = TEXT_WINDOW_COLS * 2
BESIDE_PLANE = TEXT_WINDOW_ROWS * BESIDE_BYTES_ROW
; The window's ten rows as they go up. **The gold window's buffer**, which a
; box over an inn fills when it opens: such a box carries nothing, and
; `gold_begin` ends the steps of the one before. And a shadow's, shadow.s,
; which the converter keeps off a map with a frame.
BESIDE_ROWS = GOLD_BUF
.assert BESIDE_PLANE <= GOLD_ROW_BYTES * 2, error, "the window's plane does not fit in the gold window's buffer"
; Five rows a vblank, and the lines a reading of them and the writing take
; with the code around, measured on Ib's map 90 in snes9x and bsnes
; (2026-12-23).
BESIDE_HALF = TEXT_WINDOW_ROWS / 2
BESIDE_READ_LINES = 6
BESIDE_WRITE_LINES = 5
; The vblanks a box that is ready may wait for them before it opens without:
; they go on with it up.
BESIDE_CEILING = 3

.pushseg
.segment "FAR3"
.a8
.i16

; From `stamp_window_at` and `sw_hide`, which write the ROM's cells: nothing
; is carried. A8; keeps X and Y.
.proc beside_none
.a8
.i16
    lda #0
    sta f:BESIDE_HAS
    sta f:BESIDE_STEP
    sta f:BESIDE_LATE
    rtl
.endproc

; The map's tilemap changed under the same camera —a load, tiles
; substituted, another panorama—: what the plane carries is not it. A8;
; keeps A, X and Y.
.proc beside_stale
.a8
.i16
    pha
    lda #$FF
    sta f:BESIDE_KEY + 4        ; no face is that one
    pla
    rtl
.endproc

; Every vblank with a frame placed —`MSG_FRAMED`—, from `flush_video`, after
; a box's line went up. A8; X and Y are used.
.proc beside_vblank
.a8
.i16
    lda f:msg_open
    ora f:msg_state
    bne up
done:
    rtl
up:
    lda f:WINDOW_SWAP
    bne done                    ; its stamp comes first
    lda f:BESIDE_STEP
    cmp #3
    beq done                    ; the main loop's
    jsl f:bg2_place
    bcs cannot
    lda f:GOLD_ON
    beq can
cannot:
    lda f:BESIDE_STEP
    beq idle
    cmp #4
    bne give_up
    lda f:BESIDE_OWN
    bne write
give_up:
    lda #0
    sta f:BESIDE_STEP
idle:
    ; A box that opens over what an earlier one carried has it taken off;
    ; one that is up already keeps it, as the camera leaves.
    lda f:BESIDE_HAS
    beq done
    lda f:msg_open
    ora f:GOLD_ON
    bne done
    lda #1
    sta f:BESIDE_OWN
    lda #3
    sta f:BESIDE_STEP
    rtl
can:
    lda f:MSG_FACE_DRAW
    sta f:BESIDE_NOW + 4
    lda f:BESIDE_STEP
    bne going
    lda f:BESIDE_HAS
    beq start
    jsr same
    beq done
start:
    lda f:BESIDE_NOW + 4
    sta f:BESIDE_KEY + 4
    rep #$20
.a16
    lda f:BESIDE_NOW
    sta f:BESIDE_KEY
    lda f:BESIDE_NOW + 2
    sta f:BESIDE_KEY + 2
    sep #$20
.a8
    lda #0
    sta f:BESIDE_OWN
    inc a
    sta f:BESIDE_STEP
    jml f:beside_read
going:
    jsr same
    bne start
    lda f:BESIDE_OWN
    bne start
    lda f:BESIDE_STEP
    cmp #4
    beq write
    jml f:beside_read
write:
    ; Not while the face's cells are still to go back to the window's: they
    ; would go over these. Setting them writes what is written here.
.if ::MESSAGE_FACES > 0
    lda f:MSG_FACE_PENDING
    beq faced
    cmp #2
    beq faced
    cmp #1
    beq faced
    cmp #FACE_FILL
    bne later
faced:
.endif
    ldx #BESIDE_WRITE_LINES
    jsr beside_room
    bcs later
    jsl f:beside_put
    VBLANK_WROTE 8
later:
    rtl

; Z if the plane's key is the one of now. A8.
same:
    lda f:BESIDE_NOW + 4
    cmp f:BESIDE_KEY + 4
    bne differs
    rep #$20
.a16
    lda f:BESIDE_NOW
    cmp f:BESIDE_KEY
    bne differs_16
    lda f:BESIDE_NOW + 2
    cmp f:BESIDE_KEY + 2
differs_16:
    sep #$20                    ; keeps Z
.a8
differs:
    rts
.endproc

; The carry set if X lines more do not fit in this vblank. **While a box's
; lines are blanked with no window up nothing of the window comes after
; this**, and what is left is the vblank's to its end, less three lines of
; margin: a line's upload ends around 250, and from there to
; `VBLANK_WRITES_END` there was room for none of the steps, which then held
; the box three frames. In the vblank the window opens in, and with one up,
; the tables come after. A8.
.proc beside_room
.a8
.i16
    rep #$20
.a16
    txa
    sta f:BESIDE_COUNT
    sep #$20
.a8
    lda f:msg_open
    bne shared
    lda f:msg_state
    cmp #1
    bne shared
    jsl f:vblank_line
.a16
    cmp #$FFFF                  ; the vblank is over; the carry, set
    beq out
    adc f:BESIDE_COUNT          ; the carry is clear
    cmp #261 - 3 + 1
    bra out
shared:
.a8
    jsl f:vblank_line
.a16
    cmp #$FFFF
    beq out
    adc f:BESIDE_COUNT
    cmp #VBLANK_WRITES_END + 1
out:
    sep #$20                    ; keeps the carry
.a8
    rts
.endproc

; `BESIDE_ROWS` to the window's plane with its frame. With the screen not
; drawing. A8; X and Y are kept.
.proc beside_put
.a8
.i16
    lda #$80
    sta f:VMAIN
    lda #$01
    sta f:DMAP0
    lda #$18
    sta f:BBAD0
    lda #^BESIDE_ROWS
    sta f:A1B0
    rep #$20
.a16
    lda f:MSG_SC
    and #$00FC
    xba
    sta f:VMADDL
    lda #.loword(BESIDE_ROWS)
    sta f:A1T0L
    lda #BESIDE_PLANE
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    ; The arrow's two cells among them: written again if it is up.
    lda #$FF
    sta f:MSG_ARROW_UP
    lda f:BESIDE_OWN
    eor #1
    sta f:BESIDE_HAS
    lda #0
    sta f:BESIDE_STEP
    rtl
.endproc

; Steps 1 and 2: five rows of the map's tilemap under the window. A row is
; one piece of a 32x32 screen, or two, the second from the other screen's
; left edge, and the pieces go one after the other in the buffer, so the
; channel's address is written once. A8; X and Y are used.
.proc beside_read
.a8
.i16
    ldx #BESIDE_READ_LINES
    jsr beside_room
    bcc fits
    rtl
fits:
    lda f:BESIDE_STEP
    cmp #1
    bne placed
    ; The row under the window's first one, and the two pieces.
    lda f:MSG_PLACE
    rep #$20
.a16
    and #MSG_WHERE
    asl a
    asl a                       ; four bytes per position
    tax
    lda f:place_rows, x
    and #$00FF
    clc
    adc f:BESIDE_KEY + 2
    asl a
    asl a                       ; over 8 and by 32 words a row
    and #$03E0
    sta f:BESIDE_ROW
    lda #0
    sta f:BESIDE_AT
    lda f:BESIDE_KEY
    lsr a
    lsr a
    lsr a
    pha
    and #31
    asl a
    sta f:BESIDE_BYTES + 2      ; the columns past the screen's edge
    eor #$FFFF
    sec
    adc #BESIDE_BYTES_ROW
    sta f:BESIDE_BYTES
    pla
    pha
    and #32
    xba
    lsr a
    lsr a
    lsr a                       ; the screen: $400 words each
    clc
    adc #VRAM_ABOVE_MAP
    sta f:BESIDE_WORD
    eor #$0400
    sta f:BESIDE_WORD + 2
    pla
    and #31
    clc
    adc f:BESIDE_WORD
    sta f:BESIDE_WORD
    sep #$20
.a8
placed:
    lda #$80
    sta f:VMAIN
    lda #$81                    ; from the PPU to the RAM, two registers
    sta f:DMAP0
    lda #<VMDATALREAD
    sta f:BBAD0
    lda #^BESIDE_ROWS
    sta f:A1B0
    rep #$20
.a16
    lda f:BESIDE_AT
    clc
    adc #.loword(BESIDE_ROWS)
    sta f:A1T0L
    ldy #BESIDE_HALF
row:
    lda f:BESIDE_WORD
    ora f:BESIDE_ROW
    sta f:VMADDL
    lda f:VMDATALREAD           ; the prefetch: see `prefetched`
    lda f:BESIDE_BYTES
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    rep #$20
.a16
    lda f:BESIDE_BYTES + 2
    beq one_piece               ; zero bytes would be 64 KB
    sta f:DAS0L
    lda f:BESIDE_WORD + 2
    ora f:BESIDE_ROW
    sta f:VMADDL
    lda f:VMDATALREAD
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    rep #$20
.a16
one_piece:
    lda f:BESIDE_ROW
    clc
    adc #32
    and #$03E0
    sta f:BESIDE_ROW
    dey
    bne row
    lda f:BESIDE_AT
    clc
    adc #BESIDE_HALF * BESIDE_BYTES_ROW
    sta f:BESIDE_AT
    sep #$20
.a8
    lda f:BESIDE_STEP
    inc a
    sta f:BESIDE_STEP
    VBLANK_WROTE 8
    rtl
.endproc
.assert (VRAM_ABOVE_MAP & $07FF) = 0, error, "beside_read adds a row and a column to the tilemap's address with ora"

.popseg
.pushseg
.segment "FAR4"                 ; where `frame_row` is, which it calls
.a8
.i16
; Step 3, from `message_tick`, out of the vblank: the frame's own cells over
; the map's. A8; X, Y and `temp` are used.
.proc beside_tick
.a8
.i16
    lda f:BESIDE_STEP
    cmp #3
    beq compose
    rtl
compose:
    lda #4
    sta f:BESIDE_STEP
    ; and on into `beside_compose`
.endproc
.proc beside_compose
.a8
.i16
    lda f:MSG_CELLS_PTR + 2
    sta temp + 2
    lda f:BESIDE_OWN
    beq frame
    rep #$20
.a16
    lda f:MSG_CELLS_PTR
    sta temp
    ldx #0
    txy
    lda #BESIDE_PLANE
    jsr copy
    jmp face
frame:
.a8
    ; The rows and the columns it covers, in part too.
    jsr frame_row
    rep #$20
.a16
    lda f:message_frames + 0, x
    and #$00F8
    lsr a
    lsr a                       ; its first column, in bytes
    pha
    lda f:message_frames + 1, x
    and #$00F8
    lsr a
    lsr a
    inc a
    inc a
    sec
    sbc 1, s
    sta f:BESIDE_COUNT          ; the bytes of a row
    lda f:message_frames + 2, x
    and #$00F8
    asl a
    asl a
    asl a                       ; its first row, 64 bytes each
    clc
    adc 1, s
    sta 1, s                    ; its first cell's byte, in both
    lda f:message_frames + 2, x
    and #$00FF
    pha
    lda f:message_frames + 3, x
    and #$00FF
    clc
    adc 1, s
    dec a
    and #$00F8
    asl a
    asl a
    asl a
    sta f:BESIDE_AT             ; its last row's first byte
    pla
    lda f:MSG_CELLS_PTR
    sta temp
    plx
row:
    txy
    phx
    lda f:BESIDE_COUNT
    jsr copy
    pla
    clc
    adc #BESIDE_BYTES_ROW
    tax
    and #$FFC0
    cmp f:BESIDE_AT
    bcc row
    beq row
face:
.a16
    sep #$20
.a8
.if ::MESSAGE_FACES > 0
    ; And the face's, in its palette, with what was there kept.
    lda f:MSG_FACE_DRAW
    beq no_face
    dec a
    beq left
    ldx #(FACE_CELL0 + MSG_FACE_COL_RIGHT) * 2
    bra side
left:
    ldx #(FACE_CELL0 + MSG_FACE_COL_LEFT) * 2
side:
    rep #$20
.a16
    ldy #0
face_row:
    lda #6
    sta f:BESIDE_COUNT
cell:
    phx
    lda f:BESIDE_ROWS, x
    tyx
    sta f:BESIDE_FACE, x
    lda f:FACE_SET_BUF, x
    plx
    sta f:BESIDE_ROWS, x
    inx
    inx
    iny
    iny
    lda f:BESIDE_COUNT
    dec a
    sta f:BESIDE_COUNT
    bne cell
    txa
    clc
    adc #BESIDE_BYTES_ROW - 6 * 2
    tax
    cpy #6 * 6 * 2
    bne face_row
    sep #$20
.a8
no_face:
.endif
    rtl

; A bytes from the window's cells at Y to the buffer at X. A16.
copy:
.a16
    lsr a
    sta f:BESIDE_BYTES
word:
    lda [temp], y
    sta f:BESIDE_ROWS, x
    inx
    inx
    iny
    iny
    lda f:BESIDE_BYTES
    dec a
    sta f:BESIDE_BYTES
    bne word
    rts
.endproc

.popseg
.pushseg
.segment "FAR3"
.a8
.i16
; From `flush_video`, with a framed box's lines up and the window about to
; turn on: the carry set while it waits for what is beside it, `BESIDE_CEILING`
; vblanks at most. One kept up from the box before does not wait. A8; keeps
; X and Y.
.proc beside_wait
.a8
.i16
    lda f:msg_open
    bne opens
    lda f:BESIDE_STEP
    beq opens
    lda f:BESIDE_LATE
    cmp #BESIDE_CEILING
    bcs opens
    inc a
    sta f:BESIDE_LATE
    sec
    rtl
opens:
    lda #0
    sta f:BESIDE_LATE
    clc
    rtl
.endproc

; Another panorama's tiles are over the ones the plane names: the window's
; own cells back, before the layer is seen again. From `pano_image`, with
; the screen black, and from `pano_live`, which says whether there is
; something to write —the carry— and writes it in a vblank, `beside_put`.
; A8; X, Y and `temp` are used.
.proc beside_drop
.a8
.i16
    lda f:BESIDE_HAS
    beq nothing
    lda #1
    sta f:BESIDE_OWN
    jsl f:beside_compose
    sec
    rtl
nothing:
    sta f:BESIDE_STEP           ; and nothing half read of the one before
    clc
    rtl
.endproc

.if ::MESSAGE_FACES > 0
; After `face_cells_fill` composed the cells of the face that goes, with the
; window's own: with the map's carried beside the frame, the ones that were
; under it. Both only on the plane with the frame, the buffer's first half.
; A8; X and Y are used.
.proc beside_under_face
.a8
.i16
    lda f:BESIDE_HAS
    beq done
    lda f:MSG_FACE_SHOWN
    beq done
    cmp f:BESIDE_KEY + 4
    bne done
    rep #$20
.a16
    ldx #6 * 6 * 2 - 2
cell:
    lda f:BESIDE_FACE, x
    sta f:FACE_CLEAR_BUF, x
    dex
    dex
    bpl cell
    sep #$20
.a8
done:
    rtl
.endproc
.endif

.popseg
.endif
