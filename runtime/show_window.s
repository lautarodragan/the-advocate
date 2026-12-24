; --- ShowWindow: a window of the game's own, from the System -----------------
;
; RPG Maker 2000 PLUS's `ShowWindow` —`OP_WINDOW` and `OP_WINDOW_ERASE`—: a
; window like a picture, numbered, put up and taken down by the events, but
; its pixels are not a file: its frame and background are the message
; window's, from the System in use, and its text is composed here with the
; message window's font. A game writes it as a comment, and where the comment
; stands in front of a `ShowPicture` the window takes the picture's place:
; see `windows.rs` in rm2k-snes-events, which also numbers each window's
; tiles, and the decision in the book, among RPG Maker 2000 PLUS's.
;
; **Stage one: in the message window's bank, with no message open.** A
; window takes the message window's 32x32 tilemap and its text tiles, as a
; `ShowChoice` does: it fits on every map, as the message window does, and
; costs no sprite tile. It cannot be on screen with a message, as none of
; RM2k's own menus can: when a box opens the windows are taken off the
; screen —`SW_HIDE`—, and when it closes they are drawn again, text and all,
; since the box wrote over their tiles. The game's windows are kept up all
; the same, in `SW_REC`: what is up is the events' state, what is drawn is
; this file's.
;
; **The layer above stays beside a narrow window**, as it stays beside a
; picture —taro's requirement, 2026-10-19—. On the lines a window covers,
; BG2 shows the window's tilemap and not the map's layer above, which is the
; same layer, so the window's tilemap carries the layer on those lines: the
; cells no window covers take the layer above's tilemap entries, read out of
; VRAM in a vblank, as `message_layer.s` does for a message without its
; background. Both tilemaps name tiles from BG2's base, so an entry is the
; same in either. It holds with the camera on the 8-pixel grid, which is
; where it always is at rest —see `message_layer.s`—: the screen's cells are
; then the map's, and the window's cells land on them. A window that comes up
; with the camera off the grid has nothing beside it on its lines until the
; camera stops on the grid again, and one under which the camera moves keeps
; what it copied until then; nor on a map whose BG2 is its panorama
; —`PANO_ON` 3—, where the layer above is not BG2.
;
; **The screen is composed whole**: `SW_MAP` is the screen's 28 rows of 32
; cells, and from the first row a window covers to the last, every cell is
; the layer above's or the last window's that covers it —the slots in order,
; so a higher picture number goes on top, as in RM2k—. That sw_span goes to the
; window's tilemap from its row 20 on, wrapping, so a sw_span of twelve rows or
; fewer leaves the message's two planes, rows 0 to 19, as they are; a taller
; one writes over them and they are put back when the windows go —`SW_PLANES`—.
; HDMA points BG2 at it on the sw_span's lines and hides the objects on them
; between the windows' left and right edges: PPU window 1, as the message's
; mask, from `WH0` to `WH1`.
;
; **Each window's text tiles are a run of the 239 text tiles**, each line
; after the ones before it, by the cells `OP_WINDOW` gives it. Which run is
; chosen when its text is composed —`sw_place`—: one the screen does not
; show and no other window up takes, so the old text stays on the screen
; until the new one is whole. The converter numbers each id's tiles of its
; own —`OP_WINDOW`'s `tiles`, the most any one window of that id takes—,
; so that windows up together always fit; they are where a window goes when
; no run is free. The last text tile, 239, is the windows' background, the
; first cell of the message window's: a System whose background is a
; stretched gradient gets it flat. A cartridge with a System that tiles a
; pattern under its windows keeps the last sixteen for it —`SW_BACKGROUND`—.
;
; **A list** —`@window … cursor <variable>`— draws the System's cursor
; under the line the variable says, and follows it: `sw_cursor_moved`
; looks at the variable every frame, and a change composes the window's text
; again, the lit line over the cursor's pieces —`sw_cursor`—, and puts it
; up as any change of text, on one frame; or, with its text on the screen,
; only the lit line and the one it left, each straight to its tiles.
;
; **A line is composed as a message's**: the background into `text_buf`, the
; letters through `msg_letter` —pairs, `\c[n]`, `\V[n]`— with
; `compose_char` and `msg_ink_char`, and the line's two rows of cells up in
; the next vblank. A colour other than 0 takes the boxes' ink, the same for
; every window up: a second colour goes with the window's nearest, as in a
; box. One line a frame.
;
; **A big picture covers the windows under its number**, as a picture covers
; the lower ones in RM2k: its layer is BG1, under the windows', so the slots
; under `SW_COVER` are left out of the screen —up, and drawn again when it
; goes— —`OP_WINDOW_COVER`, after every big picture's show and erase: see
; `window_cover` in the events compiler—.
;
; Everything is reached with `jsl`; the hooks are `op_window`,
; `op_window_erase` and `op_window_cover` in interpreter_message.s,
; `sw_tick` in the main loop,
; `sw_vblank` in `flush_video` when no message is up, `sw_lost` in
; `stamp_window_at` —a map's load, a big picture, a System— and `sw_clear`
; in `pic_clear`.
;
; **`SW_MAP` is the text layer's tilemap**, `TL_MAP`, the screen's 28 rows
; of 32 entries as the windows' is, since 2026-12-14: on its own it was
; most of this file's far RAM, and Zounds' first window did not fit
; (taro's choice, `zounds-has-no-far-ram-for-show-window` in the tasks).
; Only a screen's text uses the layer, and the windows are composed only
; on the map, from `sw_tick` and `sw_vblank` in the main loop, which no
; screen runs. So the two never hold it at once, and each takes it back
; whole: a screen clears `TL_MAP` in `tl_reset`, which tells the windows
; their screen is lost —`sw_layer_taken`—, and they compose it again from
; their records when the map runs; the windows stop the layer's
; typesetting, `tl_on`, before they write it. What the screens a window
; can be under do to it is `tests/test_show_window_screens.py`, in the
; test game. A span is never wider than the screen, so it could hold
; only the span's rows, if a game needs more room.

.ifdef SHOW_WINDOW_SLOTS

; A slot's record: whether it is up and its text still has to be composed,
; then `OP_WINDOW`'s operands, with each line's box as a long pointer.
R_UP    = 0
R_DIRTY = 1
R_X     = 2                     ; cells
R_Y     = 3
R_W     = 4
R_H     = 5
R_STYLE = 6                     ; 0 framed, 1 only its background
R_CURV  = 7                     ; a list's variable's slot, a word;
                                ; `SW_NO_CURSOR` in a window that is not one
R_TILES = 9                     ; its first text tile
R_N     = 10                    ; lines
R_LINES = 11                    ; four bytes each: the box, and its cells
SW_LINES_MAX = 13               ; `LINES_MAX` in windows.rs
R_USED  = R_LINES + SW_LINES_MAX * 4 ; the tiles its lines take
R_BASE  = R_USED + 1            ; where they are: its text's first tile
R_SBASE = R_USED + 2            ; and where the ones on the screen are,
R_SUSED = R_USED + 3            ; and how many; 0 none
R_LIT   = R_USED + 4            ; the line the cursor is on, from 1; 0 none
SW_REC = R_USED + 5
SW_NO_CURSOR = $FFFF            ; `WINDOW_NO_CURSOR` in rm2k-snes-bytecode
; The last text tiles are the windows' background: one, the first cell of
; the message window's text area, or the sixteen cells of a 32x32 pattern
; when a System of the cartridge tiles one —`SW_PATTERN_TILES`, from the
; converter; `background_tiles` in windows.rs—. **A pattern goes from the
; screen's corner, not each window's**: a narrow `plain` window laid over a
; big one —a row of a list, say— then shows the same paper under it, with
; no seam. RPG_RT never draws these windows, so there is no RM2k anchor
; to keep.
SW_BACKGROUND = 240 - SW_PATTERN_TILES
; A list's cursor, in `window_show` after the pattern: its eight pieces
; —the left end, the two cells its middle repeats, the right end; the top
; row's and then the bottom row's— and what each keeps of what is under it.
SW_CURSOR_AT = SW_PATTERN_TILES * 32
SW_CURSOR_KEEP = SW_CURSOR_AT + 8 * 32
; A list's text starts a cell in, past the cursor's left end: `CURSOR_MARGIN`
; in windows.rs, whose cells the converter counts in each line's.
SW_MARGIN = 8
SW_ROWS = LINES / 8             ; the screen's cell rows
SW_PLANE_ROW = 20               ; the first row of the window's tilemap past
                                ; the message's two planes
SW_STYLE_PLAIN = 1
; `SW_RDIRTY`'s bits: a row a change touched, and a row the screen being
; composed takes —read, composed and put up—.
RD_CHANGED = 1
RD_NOW     = 2

; The screen, composed: the text layer's tilemap —see the top—.
SW_MAP = far_text_layer
; And a list's line composed and held for the vblank of its cursor's other
; one —`sw_line_done`—, its two rows as in `text_buf`: in the text layer's
; RAM past its tilemap, which only a screen uses, as `SW_MAP`. A screen
; that takes the layer stops what was going up, `sw_layer_taken`, and the
; windows are composed again from scratch, which drops what was held. Its
; own `.res` did not fit in Zounds' far RAM (2026-12-15).
SW_HOLD = $7E0000 | TL_CUR
.assert .loword(SW_MAP) = TL_MAP && SW_ROWS * 32 * 2 <= 32 * 28 * 2, error, "the windows' screen is not inside the text layer's tilemap"
.assert TL_CUR + TEXT_BUF_BYTES <= FAR_TEXT_LAYER_END && ^far_text_layer = $7E, error, "the held line is not inside the text layer's RAM"

.pushseg
.segment "FARBSS"
SW_RECS:     .res SHOW_WINDOW_SLOTS * SW_REC
SW_MASK:     .res 9             ; the objects' mask, as `hdma_sc`
SW_FRAME:    .res 18            ; the frame's eight entries and the text's first
SW_MAPDIRTY: .res 1             ; 1: the screen has to be composed again
SW_SHOWN:    .res 1             ; 1 while the HDMA shows it
SW_HIDE:     .res 1             ; 1: off the screen in the next vblank
SW_COVER:    .res 1             ; the slots under it are under a big picture
SW_PLANES:   .res 1             ; 1: the message's planes were written over
SW_CUR:      .res 1             ; the slot being composed, $FF none
SW_LINE:     .res 1             ; and its line
SW_PRIMED:   .res 1             ; 1: the line has its background and length
SW_FAST:     .res 1             ; 1: `SW_CUR` composes only `SW_ONLY`'s lines
SW_ONLY:     .res 2             ; a bit a line, from line 0 in bit 0
SW_FIRST:    .res 1             ; the one before them, the lit; $FF none
SW_TARGET:   .res 1             ; the line the cursor goes to, from 1; 0 none
SW_SCRLIT:   .res 1             ; and the one the screen shows it on
SW_HELD:     .res 1             ; 1: `SW_HOLD` waits for the next line's vblank
SW_HWAIT:    .res 1             ; the vblanks it waited for room for both
SW_HTILE:    .res 2             ; its first tile, and its cells
SW_HCELLS:   .res 2
SW_UPLOAD:   .res 1             ; 1: the line goes up in the next vblank
SW_UPTILE:   .res 2             ; its first tile, and its cells
SW_UPCELLS:  .res 2
SW_BGUP:     .res 1             ; 1: the background tile goes up
SW_READ:     .res 1             ; 1: the layer's rows are being read
SW_RROW:     .res 1             ; the next row the vblank reads
SW_PUT:      .res 1             ; 1: `SW_MAP` is going up
SW_PROW:     .res 1             ; the next row the vblank puts up
SW_TOP:      .res 1             ; the sw_span, in cell rows: its first
SW_BOT:      .res 1             ; and one past its last
SW_OFF:      .res 1             ; the window tilemap's row for the screen's 0
SW_X0:       .res 1             ; the objects' mask, in pixels
SW_X1:       .res 1
SW_CAM:      .res 2             ; the camera the layer was copied under
SW_COPY:     .res 1             ; 1: the layer is copied, 0: nothing beside
SW_T:        .res 2             ; scratch
SW_U:        .res 2
SW_V:        .res 2
SW_SLOT:     .res 1             ; `sw_overlay`'s slot
SW_CHG:      .res 1             ; `sw_show`'s: whether anything changed
SW_ROOM:     .res 1             ; `sw_one_window`'s: cells a line has room for
SW_C:        .res 1             ; and the line's own
SW_RDIRTY:   .res SW_ROWS       ; each row's `RD_` bits
SW_COST:     .res 1             ; the screen's lines of vblank, about
SW_PEND:     .res 1             ; one past the last row it puts up
SW_HOMED:    .res 1             ; 1: every window's text in its own tiles
SW_WAITED:   .res 1             ; vblanks it waited for them; $FF going up
SW_VT:       .res 2             ; the vblank's scratch: it may come in the
SW_VU:       .res 2             ; middle of the main loop's
SW_VV:       .res 2
SW_SC:       .res 2             ; the window's tilemap, a VRAM word: `MSG_SC`'s,
                                ; which a big picture moves
SW_PX:       .res 1             ; `sw_prime`'s: the line's first cell's column
SW_PY:       .res 1             ; and row in the pattern,
SW_PN:       .res 1             ; its cells,
SW_PR:       .res 1             ; the row being filled's first cell or piece,
SW_PC:       .res 1             ; the cell, and
SW_PK:       .res 1             ; how many are left
SW_PW:       .res 2             ; and a word
.popseg

.pushseg
.segment "FAR3"
.a8
.i16

; The last line a vblank step may start on: a row of 64 bytes, its setup and
; the clock read take well under two lines; the text line's two DMAs of up
; to 28 tiles, under seven. Before `VBLANK_WRITES_END`.
SW_ROW_LATEST  = VBLANK_WRITES_END - 2
SW_LINE_LATEST = VBLANK_WRITES_END - 7
SW_TABLES_LATEST = VBLANK_WRITES_END - 3
; The background's tiles: one is half a row's bytes; the sixteen of a
; pattern, 512 bytes, some three lines of DMA more.
SW_BG_LATEST = SW_ROW_LATEST - SW_PATTERN_TILES / 4

; X to slot A's record. A8 in and out.
.proc sw_rec_of
.a8
.i16
    sta f:WRMPYA
    lda #SW_REC
    sta f:WRMPYB                ; starts: eight cycles
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda f:RDMPYL
    tax
    sep #$20
.a8
    rts
.endproc

; What runs in the vblank, and the doors from elsewhere, go in FAR4, bank
; $FF —in FAR2 until 2026-12-19, when Zounds had it full—; the composer and
; the screen's composition in FAR3, bank $C1: with Desert Nightmare's painted
; maps in FAR3 the whole file did not fit one bank (2026-11-20, 1,043 bytes
; over). Each half calls the other with `jsl`.
.segment "FAR4"

; On reset and every map change, from `pic_clear`: no window, as RM2k erases
; the pictures there. Keeps X and Y.
.proc sw_clear
.a8
.i16
    php
    phx
    sep #$20
.a8
    ldx #SHOW_WINDOW_SLOTS * SW_REC - 1
each:
    lda #0
    sta f:SW_RECS, x
    dex
    bpl each
    sta f:SW_SHOWN
    sta f:SW_MAPDIRTY
    sta f:SW_PLANES
    sta f:SW_PRIMED
    sta f:SW_UPLOAD
    sta f:SW_BGUP
    sta f:SW_READ
    sta f:SW_PUT
    sta f:SW_HIDE
    sta f:SW_COVER              ; and no big picture
    sta f:SW_HOMED
    ldx #SW_ROWS - 1
rows:
    sta f:SW_RDIRTY, x
    dex
    bpl rows
    lda #$FF
    sta f:SW_CUR
    plx
    plp
    rtl
.endproc

; From `load_window`: the window's tiles and tilemap are the ROM's again
; —a map's load, a battle, a big picture—, so what is up is drawn again,
; text and all. Keeps X and Y.
.proc sw_lost
.a8
.i16
    php
    phx
    sep #$20
.a8
    lda #0
    sta f:SW_SHOWN              ; the load turned the HDMA off
    sta f:SW_PLANES             ; and stamped the planes
    sta f:SW_UPLOAD
    sta f:SW_READ
    sta f:SW_PUT
    jsl f:sw_none_shown
    jsl f:sw_all_dirty_l
    plx
    plp
    rtl
.endproc

; From `tl_reset`: a screen took the text layer's tilemap, which is
; `SW_MAP`, so every window is composed again when the map runs, and what
; was being read into it or put up from it starts over. What is on the
; screen stays: a screen that wrote over the windows' tiles brings the map
; back through `load_window`, and `sw_lost`. Keeps nothing.
.proc sw_layer_taken
.a8
.i16
    php
    sep #$20
.a8
    lda #0
    sta f:SW_UPLOAD
    sta f:SW_READ
    sta f:SW_PUT
    jsl f:sw_all_dirty_l
    plp
    rtl
.endproc

.segment "FAR3"

; Every window up, to be composed again, and the screen, every row; and the
; ink and the background tile, which a box or a load wrote over. A8; keeps
; nothing.
.proc sw_all_dirty
.a8
.i16
    jsr sw_rows_changed
    ldx #0
    ldy #SHOW_WINDOW_SLOTS
each:
    lda f:SW_RECS + R_UP, x
    sta f:SW_RECS + R_DIRTY, x
    rep #$20
.a16
    txa
    clc
    adc #SW_REC
    tax
    sep #$20
.a8
    dey
    bne each
    lda #1
    sta f:SW_MAPDIRTY
    sta f:SW_BGUP
    lda #$FF
    sta f:SW_CUR
.repeat ::INKS_KEPT, K
    sta f:MSG_INK + K           ; the first colour takes the ink again
.endrepeat
    lda #0
    sta f:SW_PRIMED
    rts
.endproc

; `sw_all_dirty`, from FAR4.
sw_all_dirty_l:
    jsr sw_all_dirty
    rtl

; Every row of the screen changed. A8; keeps Y.
sw_rows_changed:
.a8
    ldx #SW_ROWS - 1
each_row:
    lda f:SW_RDIRTY, x
    ora #RD_CHANGED
    sta f:SW_RDIRTY, x
    dex
    bpl each_row
    rts

; `sw_rows_changed`, from FAR4.
sw_rows_changed_l:
    jsr sw_rows_changed
    rtl

; No window's tiles on the screen: the HDMA is off, or a box or a load
; writes over them. A8; keeps Y.
.proc sw_none_shown
.a8
.i16
    ldx #R_SUSED
    lda #SHOW_WINDOW_SLOTS
    sta f:SW_T
each:
    lda #0
    sta f:SW_RECS, x
    rep #$20
.a16
    txa
    clc
    adc #SW_REC
    tax
    sep #$20
.a8
    lda f:SW_T
    dec a
    sta f:SW_T
    bne each
    rtl
.endproc

.segment "FAR4"

; `sw_rec_of`, for FAR4's: X to slot A's record. A8 in and out.
sw_rec_of2:
.a8
    sta f:WRMPYA
    lda #SW_REC
    sta f:WRMPYB                ; starts: eight cycles
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda f:RDMPYL
    tax
    sep #$20
.a8
    rts

; `OP_WINDOW`, from `op_window`: the operands at `[code_ptr], y`, Y past
; them. The window's record, and its text and the screen to be drawn —unless
; it is up already as it asks: Desert Nightmare's menu shows its options
; twice in a row, and a window drawn again for nothing is a dozen frames of
; the vblank's time—.
.proc sw_show
.a8
.i16
.if ::MESSAGE_FRAMES > 0
    jsl f:window_system_back    ; its frame is the System's: window_system.s
.endif
    lda [code_ptr], y           ; the slot
    iny
    phy
    jsr sw_rec_of2
    ply
    ; Where it was, for the rows to compose again if it moves.
    lda f:SW_RECS + R_Y, x
    sta f:SW_V
    lda f:SW_RECS + R_H, x
    sta f:SW_V + 1
    lda f:SW_RECS + R_UP, x
    sta f:SW_C
    eor #1
    sta f:SW_CHG                ; 1: something changed
    ; x, y, w, h, the style, the first tile and the lines, as they come.
    phx
    lda #R_N - R_X + 1
    sta f:SW_T
fields:
    lda [code_ptr], y
    iny
    cmp f:SW_RECS + R_X, x
    beq field_same
    sta f:SW_RECS + R_X, x
    lda #1
    sta f:SW_CHG
field_same:
    inx
    lda f:SW_T
    dec a
    sta f:SW_T
    bne fields
    plx
    phx
    ; The lines: each box's offset made a long pointer into `messages`, as
    ; `msg_start` makes it, and its cells, which it counts. Three shifts, as
    ; many as `MESSAGES_STEP` asks: until 2026-11-28 it was four bytes and two
    ; shifts, and this copy was the one missed when it changed.
.assert MESSAGES_CAP = 8 * $10000, error, "show_window multiplies the offset by eight, as msg_start: it is MESSAGES_STEP in engine.rs of rm2k-snes/mapdata"
    lda #0
    sta f:SW_ROOM
    lda f:SW_RECS + R_N, x
    sta f:SW_T                  ; lines left
    beq lines_done
    rep #$20
.a16
    txa
    clc
    adc #R_LINES
    tax                         ; X on the first line's four bytes
    sep #$20
.a8
line:
    rep #$20
.a16
    lda [code_ptr], y           ; the box's offset, in steps of eight
    iny
    iny
    stz temp
    asl a
    rol temp
    asl a
    rol temp
    asl a
    rol temp
    clc
    adc #.loword(messages)
    pha                         ; the low word
    lda temp                    ; one bank per 64 KB
    adc #^messages              ; with the carry of the sum
    sta f:SW_U
    pla
    cmp f:SW_RECS, x
    beq low_same
    sta f:SW_RECS, x
    sep #$20
.a8
    lda #1
    sta f:SW_CHG
low_same:
    sep #$20
.a8
    lda f:SW_U
    cmp f:SW_RECS + 2, x
    beq bank_same
    sta f:SW_RECS + 2, x
    lda #1
    sta f:SW_CHG
bank_same:
    lda [code_ptr], y           ; its cells
    iny
    sta f:SW_RECS + 3, x
    clc
    adc f:SW_ROOM
    sta f:SW_ROOM
    inx
    inx
    inx
    inx
    lda f:SW_T
    dec a
    sta f:SW_T
    bne line
lines_done:
    plx
    lda f:SW_ROOM
    asl a                       ; two rows of tiles a cell
    sta f:SW_RECS + R_USED, x
    lda f:SW_CHG
    beq done                    ; up already, as it is
    ; The rows it covered, if it was up, and the ones it covers.
    lda f:SW_C
    beq was_down
    lda f:SW_V + 1
    sta f:SW_ROOM
    lda f:SW_V
    jsr sw_mark
was_down:
    jsr sw_mark_x
    lda #0
    sta f:SW_RECS + R_LIT, x    ; a list's cursor, from its variable again
    lda #1
    sta f:SW_RECS + R_UP, x
    sta f:SW_RECS + R_DIRTY, x
    sta f:SW_MAPDIRTY
    ; Being composed: it starts over.
    lda #$FF
    sta f:SW_CUR
    lda #0
    sta f:SW_PRIMED
done:
    rtl
.endproc

; `OP_WINDOW_ERASE`, from `op_window_erase`: the slot at `[code_ptr], y`, Y
; past it.
.proc sw_erase
.a8
.i16
    lda [code_ptr], y
    iny
    phy
    jsr sw_rec_of2
    ply
    lda f:SW_RECS + R_UP, x
    beq done
    lda #0
    sta f:SW_RECS + R_UP, x
    sta f:SW_RECS + R_DIRTY, x
    jsr sw_mark_x               ; the rows it covered
    lda #1
    sta f:SW_MAPDIRTY
done:
    rtl
.endproc

; The rows the window at record X covers, changed. A8; keeps X.
sw_mark_x:
.a8
    lda f:SW_RECS + R_H, x
    sta f:SW_ROOM
    lda f:SW_RECS + R_Y, x
    ; and on into `sw_mark`

; Rows A to A + `SW_ROOM` - 1 of the screen, changed. A8; keeps X.
sw_mark:
.a8
    phx
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
mark_more:
    lda f:SW_ROOM
    beq marked
    dec a
    sta f:SW_ROOM
    cpx #SW_ROWS
    bcs marked                  ; past the screen's last
    lda f:SW_RDIRTY, x
    ora #RD_CHANGED
    sta f:SW_RDIRTY, x
    inx
    bra mark_more
marked:
    plx
    rts

; `sw_mark`, from FAR3.
sw_mark_l:
    jsr sw_mark
    rtl

; `OP_WINDOW_COVER`, from `op_window_cover`: the slots under the one at
; `[code_ptr], y` covered by a big picture, Y past it. The screen again if
; that changed; their text stays composed.
.proc sw_cover
.a8
.i16
    lda [code_ptr], y
    iny
; And from `small_takes`, in big_picture.s: the slots under A.
to:
    cmp f:SW_COVER
    beq done
    sta f:SW_COVER
    jsl f:sw_rows_changed_l
    lda #1
    sta f:SW_MAPDIRTY
done:
    rtl
.endproc
sw_cover_to = sw_cover::to

.segment "FAR3"

; One frame of the windows, from the main loop after the message's: a box
; opening takes them off the screen; with none, a few letters of a window
; still to be composed, or the screen composed again, or the layer beside
; them copied again under a camera that moved. A8; keeps nothing.
;
; **What changes goes up on one frame** —taro's report, 2026-11-21: the
; menu's boxes showed for a dozen frames after each press half the old text
; and half the new—. A window's text is composed into tiles the screen does
; not show —`sw_place`—, a line a vblank, and the screen is composed again
; only on the rows something changed on; then those rows and the HDMA's
; tables go up in one vblank, the old windows on the screen until then. A
; stage in RAM for the new text, put up with the rows, was tried first: a
; description box's 36 cells are 2,304 bytes, and with the rows that is
; more than the vblank's twenty lines left on the menu —some 120 bytes a
; line, measured—.
.proc sw_tick
.a8
.i16
    lda msg_state
    ora msg_open
    ora pick_active
    beq no_box
    ; A box: off the screen —and the message's planes back, if the windows
    ; wrote over them—, and drawn again when it closes; and whatever was
    ; under way, from the start then, since the box writes over `text_buf`
    ; and the windows' tiles.
    lda f:SW_CUR
    inc a                       ; $FF: none being composed
    ora f:SW_SHOWN
    ora f:SW_PLANES
    ora f:SW_PUT
    ora f:SW_READ
    ora f:SW_UPLOAD
    beq quiet
    lda f:SW_SHOWN
    ora f:SW_PLANES
    beq not_shown
    lda #1
    sta f:SW_HIDE
not_shown:
    jsl f:sw_none_shown
    jsr sw_all_dirty
quiet:
    lda #0
    sta f:SW_UPLOAD             ; the box's line owns `text_buf` now
    sta f:SW_READ
    sta f:SW_PUT
busy:
    rtl
no_box:
    lda f:SW_HIDE
    bne busy                    ; the planes are going back
    lda f:SW_UPLOAD
    bne busy                    ; a line waits for its vblank
    lda f:SW_PUT
    bne busy                    ; the screen is going up
    lda f:SW_READ
    beq not_reading
    lda f:SW_MAPDIRTY
    beq reading
    ; Something changed while the layer's rows were read: its text first,
    ; and the rows again with the ones it touched.
    lda #0
    sta f:SW_READ
    bra not_reading
reading:
    lda f:SW_READ
    cmp #2
    bne wait                    ; the layer is being read
    ; Read: the windows over it, and the screen up.
    lda #0
    sta f:SW_READ
    jmp sw_overlay_and_put
not_reading:
.if ::SW_LISTS
    jsr sw_cursor_moved
.endif
    jsr sw_compose
    bcs wait                    ; a window's text is still being composed
    lda f:SW_MAPDIRTY
    bne screen
    ; The camera moved under the windows: the layer beside them again, once
    ; it is on the grid.
    lda f:SW_SHOWN
    beq wait
    jsr sw_on_grid
    bcc wait
    lda f:SW_COPY
    beq moved                   ; nothing was copied beside them
    jsr sw_camera_word
.a16
    cmp f:SW_CAM
    sep #$20
.a8
    beq wait
moved:
    jsr sw_rows_changed
screen:
    lda #0
    sta f:SW_MAPDIRTY
    ; `SW_MAP` is the text layer's tilemap: what a screen left to typeset
    ; stops here, or `tl_idle` would put it up over the windows' rows.
    sta f:tl_on
    lda f:SW_TOP                ; the span on the screen, to tell whether
    sta f:SW_U                  ; it moves
    lda f:SW_BOT
    sta f:SW_U + 1
    jsr sw_span
    bcc none_up
    jsr sw_rows_now
    ; The layer's rows first: the vblank reads them into `SW_MAP`, and the
    ; windows go over them when it is done.
    jsr sw_camera_word
.a16
    sta f:SW_CAM
    sep #$20
.a8
    jsr sw_on_grid
    lda #0
    rol a
    sta f:SW_COPY
    beq blank_rows
    lda f:SW_TOP
    sta f:SW_RROW
    lda #1
    sta f:SW_READ
wait:
    rtl
blank_rows:
    jsr sw_clear_span
    jmp sw_overlay_and_put
none_up:
    ; Nothing up: off the screen.
    lda f:SW_SHOWN
    ora f:SW_PLANES
    beq wait
    lda #1
    sta f:SW_HIDE
    rtl
.endproc

.if ::SW_LISTS
; Each list up whose variable says another line than the one its cursor is
; on: the new one noted, and its text composed again and its rows put up,
; as a window shown with other text —fifteen frames from the variable to
; the screen for the test game's study, four lines, on both cores,
; measured on 2026-12-14—; or, when the screen already shows its text,
; only its two lines, in place: `sw_cursor_fast`. A variable out of the
; list's lines puts the cursor on none. A8; keeps nothing.
.proc sw_cursor_moved
.a8
.i16
    lda #0
    sta f:SW_SLOT
each:
    lda f:SW_SLOT
    jsr sw_rec_of
    lda f:SW_RECS + R_UP, x
    beq next
    rep #$20
.a16
    lda f:SW_RECS + R_CURV, x
    cmp #SW_NO_CURSOR
    beq next_16
    asl a                       ; two bytes a variable: `var_read`
    phx
    tax
    lda f:FAR_LENGTH + FAR_VARIABLES, x
    plx
    sta f:SW_PW
    lda f:SW_RECS + R_N, x
    and #$00FF
    cmp f:SW_PW
    bcc none                    ; past the last line, or negative
    lda f:SW_PW                 ; 0 to the last: 0 is none
    bra lit
none:
    lda #0
lit:
    sep #$20
.a8
    cmp f:SW_RECS + R_LIT, x
    beq next
    jsl f:sw_cursor_fast        ; its two lines, in place?
    bcs next
    sta f:SW_RECS + R_LIT, x
    lda #1
    sta f:SW_RECS + R_DIRTY, x
    sta f:SW_MAPDIRTY
    lda f:SW_RECS + R_H, x      ; its rows, changed
    sta f:SW_ROOM
    lda f:SW_RECS + R_Y, x
    jsl f:sw_mark_l
    lda f:SW_CUR                ; being composed: from its first line again
    cmp f:SW_SLOT
    bne next
    lda #$FF
    sta f:SW_CUR
    lda #0
    sta f:SW_PRIMED
    bra next
next_16:
    sep #$20
.a8
next:
    lda f:SW_SLOT
    inc a
    sta f:SW_SLOT
    cmp #SHOW_WINDOW_SLOTS
    beq done
    jmp each                    ; too far back for a branch
done:
    rts
.endproc
.endif

.if ::SW_LISTS
.pushseg
.segment "FAR4"                 ; FAR3 is nearly full on Zounds'
; A list's cursor moved, and the screen shows its text in the tiles it was
; composed to, with nothing else under way: only the line the cursor goes
; to and the one it left, composed again straight into those tiles. The
; rows on the screen do not change, so nothing is read or put up. The whole
; text, as before, took the notebook of Zounds' common event 41 thirteen
; frames from the press to the cursor on its new line, six of them with the
; cursor on none: its five lines went up one by one in place —it has no
; free run of tiles, `sw_place`—, and the read and put after them
; (2026-12-15, taro's report in the task
; zounds-the-notebook-window-flickers-clashes-with-messages-and-leaves-its-cursor).
;
; **The two lines go up in the same vblank**: the first composed waits in
; `SW_HOLD` for the second —`sw_line_done`—, so no frame shows the cursor
; on both or on none. Each in a vblank of its own, the new one first, the
; cursor was on both for the frames the old one took, which taro saw.
;
; It moved again before they went up: the two again, from the line the
; screen shows it on, `SW_SCRLIT`, to the new one; what was composed or
; held is dropped. Back to the screen's own line, nothing is composed.
;
; The cursor's new line, from 1, in A; the slot `SW_SLOT`, its record at
; X. The carry set if it took it, and noted it in `R_LIT`; clear, and A and
; X as they came, for the whole text. A8.
.proc sw_cursor_fast
.a8
.i16
    pha
    lda f:SW_CUR
    cmp f:SW_SLOT
    bne idle
    lda f:SW_FAST
    beq whole                   ; its whole text under way
    bra lines                   ; its two lines under way: again
idle:
    cmp #$FF
    bne whole                   ; another window's text under way
    lda f:SW_MAPDIRTY
    bne whole                   ; a screen to put up
    lda f:SW_RECS + R_DIRTY, x
    bne whole
    lda f:SW_RECS + R_SUSED, x
    beq whole                   ; none of its text on the screen
    lda f:SW_RECS + R_BASE, x
    cmp f:SW_RECS + R_SBASE, x
    bne whole                   ; not the screen's tiles
    lda f:SW_RECS + R_LIT, x
    sta f:SW_SCRLIT
    lda f:SW_SLOT
    sta f:SW_CUR
    lda #1
    sta f:SW_FAST
lines:
    lda #0
    sta f:SW_PRIMED
    sta f:SW_HELD
    sta f:SW_ONLY
    sta f:SW_ONLY + 1
    pla
    sta f:SW_RECS + R_LIT, x
    sta f:SW_TARGET
    cmp f:SW_SCRLIT
    beq back                    ; the screen's own: nothing to compose
    dec a                       ; 0, none, is $FF: no first
    sta f:SW_FIRST
    lda f:SW_SCRLIT             ; the one it leaves, without the cursor
    beq done
    dec a
    jsr mark
done:
    sec
    rtl
back:
    lda #$FF
    sta f:SW_FIRST
    sec
    rtl
whole:
    pla
    clc
    rtl

; Line A in `SW_ONLY`. A8; keeps X.
mark:
    phx
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:line_bits, x
    ora f:SW_ONLY
    sta f:SW_ONLY
    sep #$20
.a8
    plx
    rts
.endproc

; `sw_compose`'s, with `SW_CUR` on: 0 if it composes its whole text; 1 and
; the line in `SW_LINE` if `sw_cursor_fast` left lines to do, the lit one
; first; 2 when they are done, and `SW_CUR` none. A8; keeps nothing.
.proc sw_only_line
.a8
.i16
    lda f:SW_FAST
    beq whole
    lda f:SW_PRIMED
    bne one                     ; a line under way
    lda f:SW_FIRST
    cmp #$FF
    beq lowest
    pha
    lda #$FF
    sta f:SW_FIRST
    pla
    bra take
lowest:
    rep #$20
.a16
    lda f:SW_ONLY
    beq done
    ldx #0
find:
    lsr a
    bcs found
    inx
    bra find
found:
    txa
    sep #$20
.a8
take:
    sta f:SW_LINE
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:line_bits, x
    eor #$FFFF
    and f:SW_ONLY
    sta f:SW_ONLY
    sep #$20
.a8
one:
    lda #1
    rtl
done:
    sep #$20
.a8
    lda #0
    sta f:SW_FAST
    lda #$FF
    sta f:SW_CUR
    lda #2
    rtl
whole:
    lda #0
    rtl
.endproc

; A line composed into `text_buf`, its tile and cells in `SW_UPTILE` and
; `SW_UPCELLS`, from `sw_compose`: up in the next vblank, as every line of a
; whole text; but of a cursor's two lines the first waits in `SW_HOLD` and
; goes up with the second —`sw_line_up`—, and the second notes the line the
; screen will show the cursor on. A8; keeps X and Y.
.proc sw_line_done
.a8
.i16
    lda f:SW_FAST
    beq up
    rep #$20
.a16
    lda f:SW_ONLY
    sep #$20
.a8
    bne hold                    ; the other line still to do
    lda f:SW_TARGET
    sta f:SW_SCRLIT
    lda f:SW_UPCELLS
    ora f:SW_HELD
    beq none                    ; an empty line, and none held
up:
    lda #1
    sta f:SW_UPLOAD
none:
    rtl
hold:
    lda f:SW_UPCELLS
    beq none                    ; nothing of it to show
    phx
    phy
    phb
    rep #$20
.a16
    lda f:SW_UPTILE
    sta f:SW_HTILE
    lda f:SW_UPCELLS
    sta f:SW_HCELLS
    xba
    lsr a
    lsr a
    lsr a                       ; times 32 bytes, a row
    pha
    dec a                       ; `mvn` copies A + 1
    ldx #.loword(text_buf)
    ldy #.loword(SW_HOLD)
    mvn #^TEXT_BUF_FAR, #^SW_HOLD
    pla
    dec a
    ldx #.loword(text_buf) + WINDOW_TEXT_COLS * 32
    ldy #.loword(SW_HOLD) + WINDOW_TEXT_COLS * 32
    mvn #^TEXT_BUF_FAR, #^SW_HOLD
    sep #$20
.a8
    plb
    ply
    plx
    lda #1
    sta f:SW_HELD
    lda #0
    sta f:SW_HWAIT
    rtl
.endproc
; `text_buf` is in bank 0's low RAM, which is $7E's first 8 KB.
TEXT_BUF_FAR = $7E0000 | .loword(text_buf)

line_bits:
    .repeat SW_LINES_MAX, i
    .word 1 << i
    .endrepeat
.assert SW_LINES_MAX <= 16, error, "a list's lines do not fit in `SW_ONLY`"
.popseg
.endif

; The rows this screen takes, `RD_NOW`: the ones a change touched inside the
; span, or all of it if the span moved or was not on the screen —its rows
; land elsewhere in the window's tilemap then—. Outside the span a row is
; not seen, and when the span grows over it, it moved. The old span in
; `SW_U` and `SW_U + 1`. A8; keeps nothing.
.proc sw_rows_now
.a8
.i16
    lda f:SW_SHOWN
    beq all
    lda f:SW_U
    cmp f:SW_TOP
    bne all
    lda f:SW_U + 1
    cmp f:SW_BOT
    beq each_start
    ; Only its bottom moved: the rows on the screen stay where they were in
    ; the window's tilemap, and the ones past the shorter span are new.
    bcc shorter
    lda f:SW_BOT
shorter:
    pha                         ; the shorter span's end
    sta f:SW_ROOM
    lda #SW_ROWS
    sec
    sbc f:SW_ROOM
    sta f:SW_ROOM
    pla
    jsl f:sw_mark_l
    bra each_start
all:
    jsr sw_rows_changed
each_start:
    ldx #SW_ROWS - 1
each:
    txa                         ; X's low byte: below 28
    cmp f:SW_TOP
    bcc out
    cmp f:SW_BOT
    bcs out
    lda f:SW_RDIRTY, x
    lsr a                       ; RD_CHANGED to the carry
    bcc next
    lda #RD_NOW
    bra put
out:
    lda #0
put:
    sta f:SW_RDIRTY, x
next:
    dex
    bpl each
    rts
.endproc

; The rows are in `SW_MAP`: the windows over them, and the screen up in the
; vblank that has room for those rows and the tables: how many lines that
; is, about; and which tiles will be on the screen then. From `sw_tick`. A8.
.proc sw_overlay_and_put
.a8
.i16
    jsr sw_overlay
    ; The rows it puts up: from the first this screen takes to the last,
    ; and the ones between as they are —see `sw_commit`—; and theirs taken
    ; now, so that only a change since keeps a row.
    lda #$FF
    sta f:SW_PROW
    lda #0
    sta f:SW_PEND
    ldx #0
range:
    lda f:SW_RDIRTY, x
    and #RD_NOW
    beq range_next
    lda f:SW_PROW
    cmp #$FF
    bne first_kept
    txa                         ; X's low byte: below 28
    sta f:SW_PROW
first_kept:
    txa
    inc a
    sta f:SW_PEND
    lda #RD_CHANGED
    and f:SW_RDIRTY, x
    sta f:SW_RDIRTY, x
range_next:
    inx
    cpx #SW_ROWS
    bne range
    lda f:SW_PROW
    cmp #$FF
    bne some_rows
    lda #0                      ; none: the tables only
    sta f:SW_PROW
    sta f:SW_PEND
some_rows:
    ; A row is 64 bytes, and a line of the vblank moves some 120 by DMA
    ; —measured in snes9x on Desert Nightmare's menu, 2026-11-21: 2,316
    ; bytes from line 234 to 252—: half a line a row and six lines for
    ; the setups, the clock and the tables —measured the same day: the
    ; tables alone, three—.
    lda f:SW_PEND
    sec
    sbc f:SW_PROW
    lsr a
    clc
    adc #6
    sta f:SW_COST
    ; The tiles on the screen once it is up: each window's that is up and
    ; not under a big picture. No window is composed into them until another
    ; screen goes up: see `sw_place`.
    lda #0
    sta f:SW_V
shown:
    lda f:SW_V
    jsr sw_rec_of
    lda f:SW_RECS + R_BASE, x
    sta f:SW_RECS + R_SBASE, x
    lda f:SW_V
    cmp f:SW_COVER
    lda #0
    bcc covered
    lda f:SW_RECS + R_UP, x
    beq covered
    lda f:SW_RECS + R_USED, x
covered:
    sta f:SW_RECS + R_SUSED, x
    lda f:SW_V
    inc a
    sta f:SW_V
    cmp #SHOW_WINDOW_SLOTS
    bne shown
    lda #0
    sta f:SW_WAITED
    sta f:SW_HOMED
    lda #1
    sta f:SW_PUT
    rtl
.endproc

.segment "FAR4"

; `SW_SC` from `MSG_SC`, BG2SC's byte: the window's tilemap where the map
; has it, or where a big picture moved it —over one, the windows go over the
; picture, and the layer above they copy is the one it emptied—. A8.
sw_tilemap:
.a8
    rep #$20
.a16
    lda f:MSG_SC
    and #$00FC
    xba
    sta f:SW_SC
    sep #$20
.a8
    rts

.segment "FAR3"

; The camera as one word, to tell whether it moved: `message_layer.s`'s. A16
; out.
sw_camera_word:
.a8
    rep #$20
.a16
    lda scroll_y
    inc a
    xba
    eor f:screen_x
    rts

; The carry set if the screen's cells are the layer's: the camera on the
; 8-pixel grid, and BG2 the layer above —not a panorama's—. A8.
sw_on_grid:
.a8
    lda f:PANO_ON
    cmp #3
    beq off
    lda f:screen_x
    and #7
    bne off
    lda scroll_y
    inc a
    and #7
    bne off
    sec
    rts
off:
    clc
    rts

; The sw_span of the windows up, in `SW_TOP` and `SW_BOT`, and their left and
; right edges in `SW_X0` and `SW_X1`; the carry clear if none is up. A8;
; keeps nothing.
.proc sw_span
.a8
.i16
    lda #$FF
    sta f:SW_TOP
    sta f:SW_X0
    lda #0
    sta f:SW_BOT
    sta f:SW_X1
    sta f:SW_V                  ; none up so far
    ; From the first slot a big picture does not cover.
    lda f:SW_COVER
    cmp #SHOW_WINDOW_SLOTS
    bcs done                    ; all of them: none up
    jsr sw_rec_of
    lda #SHOW_WINDOW_SLOTS
    sec
    sbc f:SW_COVER
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
each:
    lda f:SW_RECS + R_UP, x
    beq next
    sta f:SW_V
    lda f:SW_RECS + R_Y, x
    cmp f:SW_TOP
    bcs top_kept
    sta f:SW_TOP
top_kept:
    clc
    adc f:SW_RECS + R_H, x
    cmp f:SW_BOT
    bcc bot_kept
    sta f:SW_BOT
bot_kept:
    lda f:SW_RECS + R_X, x
    asl a
    asl a
    asl a
    cmp f:SW_X0
    bcs x0_kept
    sta f:SW_X0
x0_kept:
    lda f:SW_RECS + R_X, x
    clc
    adc f:SW_RECS + R_W, x
    asl a
    asl a
    asl a                       ; one past the right edge: 256 is 0
    dec a                       ; the last pixel
    cmp f:SW_X1
    bcc x1_kept
    sta f:SW_X1
x1_kept:
next:
    rep #$20
.a16
    txa
    clc
    adc #SW_REC
    tax
    sep #$20
.a8
    dey
    bne each
done:
    lda f:SW_V
    cmp #1                      ; the carry set if one was up
    rts
.endproc

; Zero entries on the sw_span's rows of `SW_MAP` this screen takes: the
; window's tile 0 is BG2's first, blank on every map. A8; keeps nothing.
.proc sw_clear_span
.a8
.i16
    jsr sw_row_x_top
    lda f:SW_BOT
    sec
    sbc f:SW_TOP
    sta f:SW_T                  ; rows
    rep #$20
.a16
row:
    txa
    jsr sw_row_now
    rep #$20
.a16
    bne clear
    txa
    clc
    adc #64
    tax
    bra row_done
clear:
    ldy #32
cell:
    lda #0
    sta f:SW_MAP, x
    inx
    inx
    dey
    bne cell
row_done:
    sep #$20
.a8
    lda f:SW_T
    dec a
    sta f:SW_T
    rep #$20
.a16
    bne row
    sep #$20
.a8
    rts
.endproc

; Whether the row of `SW_MAP`'s byte A is one this screen takes: Z clear if
; it is. A16 in, A8 out; keeps X and Y.
sw_row_now:
.a16
    phx
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a                       ; 64 bytes a row
    tax
    sep #$20
.a8
    lda f:SW_RDIRTY, x
    and #RD_NOW
    plx
    cmp #0                      ; `plx` left Z from X
    rts

; X to the byte of `SW_MAP` where row `SW_TOP` starts. A8 in and out.
sw_row_x_top:
.a8
    lda f:SW_TOP
    rep #$20
.a16
    and #$00FF
    xba
    lsr a
    lsr a                       ; times 64 bytes a row
    tax
    sep #$20
.a8
    rts

; The windows up over `SW_MAP`, the lowest slot first, from the first a big
; picture does not cover: `sw_span` found one. A8; keeps nothing.
.proc sw_overlay
.a8
.i16
    jsr sw_frame_entries
    lda f:SW_COVER
    sta f:SW_SLOT                  ; the slot
each:
    lda f:SW_SLOT
    jsr sw_rec_of
    lda f:SW_RECS + R_UP, x
    beq next
    jsr sw_one_window
next:
    lda f:SW_SLOT
    inc a
    sta f:SW_SLOT
    cmp #SHOW_WINDOW_SLOTS
    bne each
    rts
.endproc

; The message window's frame, its eight pieces, and its first text cell, out
; of the plane `stamp_window` chose —`MSG_CELLS_PTR`, rows 0 to 9 the framed
; window, 32 cells a row—, to `SW_FRAME`: top left, top, top right, left,
; right, bottom left, bottom, bottom right, and the text's first. A8.
.proc sw_frame_entries
.a8
.i16
    lda f:MSG_CELLS_PTR + 2
    sta comp_glyph + 2
    rep #$20
.a16
    lda f:MSG_CELLS_PTR
    sta comp_glyph
    ldx #0
each:
    phx
    lda f:sw_frame_at, x
    tay
    lda [comp_glyph], y
    sta f:SW_FRAME, x
    plx
    inx
    inx
    cpx #18
    bne each
    sep #$20
.a8
    rts
.endproc

; Where each of `SW_FRAME`'s nine is in the plane, in bytes.
sw_frame_at:
    .word 0, 2, 31 * 2, 32 * 2, 63 * 2, 288 * 2, 289 * 2, 319 * 2, 33 * 2
F_TL = 0
F_T  = 2
F_TR = 4
F_L  = 6
F_R  = 8
F_BL = 10
F_B  = 12
F_BR = 14
F_TEXT = 16

; The window at record X over `SW_MAP`: its frame or its background, and its
; text's cells. A8; keeps nothing.
.proc sw_one_window
.a8
.i16
    rep #$20
.a16
    txa
    sta f:SW_U                  ; the record, for what follows
    sep #$20
.a8
    ; Its first cell's byte in `SW_MAP`, in SW_T.
    lda f:SW_RECS + R_Y, x
    jsr sw_row_bytes
.a16
    sta f:SW_T
    lda f:SW_RECS + R_X, x
    and #$00FF
    asl a
    clc
    adc f:SW_T
    sta f:SW_T
    sep #$20
.a8
    ; Row by row: `temp` the row, `temp + 1` the column.
    lda #0
    sta temp
row:
    lda #0
    sta temp + 1
    rep #$20
.a16
    lda f:SW_T
    tay                         ; Y on the cell
    jsr sw_row_now
.a8
    beq row_done                ; a row this screen does not take
cell:
    jsr record_x
    jsr sw_piece                   ; A16: the cell's entry
.a16
    tyx
    sta f:SW_MAP, x
    iny
    iny
    sep #$20
.a8
    jsr record_x
    inc temp + 1
    lda temp + 1
    cmp f:SW_RECS + R_W, x
    bne cell
row_done:
    rep #$20
.a16
    lda f:SW_T
    clc
    adc #64
    sta f:SW_T
    sep #$20
.a8
    inc temp
    lda temp
    cmp f:SW_RECS + R_H, x
    bne row

    ; The text's cells, line by line: two rows of `cells`, the top one's
    ; tiles first and then the bottom one's.
    lda f:SW_RECS + R_N, x
    bne some
    rts
some:
    sta temp + 2                ; lines left
    ; The first line's first cell: one in from the frame, or at the corner.
    lda f:SW_RECS + R_STYLE, x
    eor #SW_STYLE_PLAIN
    and #1                      ; 1 framed, 0 plain
    sta temp + 3
    ; The cells a line has room for: past them it would ink its neighbour.
    ; The compiler gives no line more since 2026-11-20 —each line has its
    ; own cells, not the widest of its id's—: kept as a guard.
    asl a
    eor #$FF
    sec
    adc f:SW_RECS + R_W, x      ; w minus the frame's two
    sta f:SW_ROOM
    lda temp + 3
    clc
    adc f:SW_RECS + R_Y, x
    jsr sw_row_bytes
.a16
    sta f:SW_T
    lda f:SW_RECS + R_X, x
    clc
    adc temp + 3
    and #$00FF
    asl a
    clc
    adc f:SW_T
    sta f:SW_T                  ; the line's top left cell, in `SW_MAP`
    ; The text's first entry, plus the window's first tile.
    lda f:SW_RECS + R_BASE, x
    and #$00FF
    clc
    adc f:SW_FRAME + F_TEXT
    sta f:SW_V                  ; the next tile's entry
    lda f:SW_U
    clc
    adc #R_LINES + 3
    sta f:SW_U                  ; on the first line's cells
    sep #$20
.a8
line:
    jsr record_x
    lda f:SW_RECS, x            ; this line's cells
    beq line_done
    sta f:SW_C
    cmp f:SW_ROOM
    bcc fits
    lda f:SW_ROOM
fits:
    sta temp + 1                ; the ones drawn
    ; The top row, and the bottom one.
    rep #$20
.a16
    lda f:SW_T
    tax
    jsr cells_run
    lda f:SW_T
    clc
    adc #64
    tax
    jsr cells_run
    sep #$20
.a8
line_done:
    rep #$20
.a16
    lda f:SW_T
    clc
    adc #128                    ; two rows down
    sta f:SW_T
    lda f:SW_U
    clc
    adc #4
    sta f:SW_U
    sep #$20
.a8
    dec temp + 2
    bne line
    rts

; `temp + 1` cells from X on, each the next tile's entry from `SW_V`; and
; `SW_V` past the row's `SW_C` tiles, the line's whole run. A16.
cells_run:
.a16
    txa
    jsr sw_row_now
    rep #$20
.a16
    beq run_done                ; a row this screen does not take
    lda temp + 1
    and #$00FF
    tay
    lda f:SW_V
run:
    sta f:SW_MAP, x
    inc a
    inx
    inx
    dey
    bne run
run_done:
    lda f:SW_C
    and #$00FF
    clc
    adc f:SW_V
    sta f:SW_V
    rts

; X to `SW_U`. A8 in and out.
record_x:
.a8
    rep #$20
.a16
    lda f:SW_U
    tax
    sep #$20
.a8
    rts
.endproc

; Cell row A's first byte in `SW_MAP`. A8 in, A16 out.
sw_row_bytes:
.a8
    rep #$20
.a16
    and #$00FF
    xba
    lsr a
    lsr a                       ; times 64 bytes a row
    rts

; The entry of cell (`temp + 1`, `temp`) of the window at record X: its
; frame's sw_piece, or its background. A8 in, A16 out; keeps Y.
.proc sw_piece
.a8
.i16
    lda f:SW_RECS + R_STYLE, x
    cmp #SW_STYLE_PLAIN
    beq background
    ; The row's kind —0 the top, 2 the bottom, 1 between— times three, plus
    ; the column's: the place in `piece_of`.
    lda f:SW_RECS + R_H, x
    dec a
    sta f:SW_V
    lda temp
    jsr kind
    sta f:SW_V + 1
    asl a
    clc
    adc f:SW_V + 1
    sta f:SW_V + 1
    lda f:SW_RECS + R_W, x
    dec a
    sta f:SW_V
    lda temp + 1
    jsr kind
    clc
    adc f:SW_V + 1
    rep #$20
.a16
    and #$00FF
    phx
    tax
    lda f:sw_piece_of, x
    plx
    and #$00FF
    cmp #$00FF
    beq background_16
    phx
    tax
    lda f:SW_FRAME, x
    plx
    rts
background_16:
    sep #$20
background:
.a8
.if ::SW_PATTERN_TILES > 1
    ; The pattern's cell under the screen's cell: its row's four, then its
    ; column, from the screen's corner —see `SW_BACKGROUND`—.
    lda f:SW_RECS + R_Y, x
    clc
    adc temp
    and #3
    asl a
    asl a
    sta f:SW_V
    lda f:SW_RECS + R_X, x
    clc
    adc temp + 1
    and #3
    ora f:SW_V
.else
    lda #0
.endif
    rep #$20
.a16
    and #$00FF
    clc
    adc f:SW_FRAME + F_TEXT
    adc #SW_BACKGROUND
    rts

; A against the last, `SW_V`: 0 the first, 2 the last, 1 between. A8.
kind:
.a8
    cmp #0
    beq first
    cmp f:SW_V
    beq last
    lda #1
    rts
first:
    lda #0
    rts
last:
    lda #2
    rts
.endproc

; Which of `SW_FRAME` each place takes, by row kind and column kind; $FF the
; background.
sw_piece_of:
    .byte F_TL, F_T, F_TR
    .byte F_L, $FF, F_R
    .byte F_BL, F_B, F_BR

; A few letters of the lowest window still to be composed; the carry set
; while one is. A8; keeps nothing.
.proc sw_compose
.a8
.i16
top:
    lda f:SW_CUR
    cmp #$FF
    bne going
    ; The next: the lowest slot up whose text is dirty.
    lda #0
    sta f:SW_V
find:
    lda f:SW_V
    jsr sw_rec_of
    lda f:SW_RECS + R_DIRTY, x
    bne found
    lda f:SW_V
    inc a
    sta f:SW_V
    cmp #SHOW_WINDOW_SLOTS
    bne find
    clc                         ; none
    rts
found:
    lda #0
    sta f:SW_RECS + R_DIRTY, x
    sta f:SW_LINE
    sta f:SW_PRIMED
.if ::SW_LISTS
    sta f:SW_FAST               ; whole
    sta f:SW_HELD
.endif
    lda f:SW_V
    sta f:SW_CUR
    jsr sw_place
going:
.if ::SW_LISTS
    jsl f:sw_only_line          ; a list's cursor moved: its two lines
    beq whole
    dec a
    beq a_line
    jmp top                     ; done
whole:
.endif
    lda f:SW_CUR
    jsr sw_rec_of
    lda f:SW_LINE
    cmp f:SW_RECS + R_N, x
    bcc a_line
    lda #$FF                    ; its lines are done
    sta f:SW_CUR
    bra top
a_line:
    jsr line_x
    lda f:SW_RECS + 3, x
    bne has_cells
.if ::SW_LISTS
    lda f:SW_FAST
    beq empty
    jmp line_end                ; the pass's held line may wait for it
empty:
.endif
    jmp next_line               ; an empty line: nothing to sw_compose
has_cells:
    lda f:SW_PRIMED
    bne letters
    ; The line starts: the background into `text_buf`, the pointer on its
    ; box past the header, its length, colour 0, and its edge.
    jsr sw_prime
    jsr line_x
    lda f:SW_RECS + 2, x
    sta msg_ptr + 2
    rep #$20
.a16
    lda f:SW_RECS, x
    sta msg_ptr
    sep #$20
.a8
    ldy #1
    lda [msg_ptr], y            ; the length: the header says one line
    sta msg_length
    rep #$20
.a16
    inc msg_ptr                 ; past the header and the length: a box
    inc msg_ptr                 ; starts at a multiple of four, so these
                                ; two never cross a bank's edge
    lda #WINDOW_BORDER          ; `compose_char`'s x counts from the frame
    sta msg_x
    lda f:SW_RECS + 3, x        ; and the edge, the line's cells
    and #$00FF
    asl a
    asl a
    asl a
    clc
    adc #WINDOW_BORDER
    sta f:MSG_EDGE
    sep #$20
.a8
.if ::SW_LISTS
    ; A list's text a cell in, and its edge a cell short: the cursor's ends.
    jsr list_x
    bcc not_list
    rep #$20
.a16
    lda #WINDOW_BORDER + SW_MARGIN
    sta msg_x
    lda f:MSG_EDGE
    sec
    sbc #SW_MARGIN
    sta f:MSG_EDGE
    sep #$20
.a8
not_list:
.endif
    stz msg_col
    lda #0
    sta f:FAR_MSG_SECOND        ; no half of a pair, no digit waiting
    sta f:MSG_DIGITS_N
.if ::NAME_ESCAPES
    sta f:MSG_ESCAPE            ; nor an escape a name left open
.endif
    jsr sw_colour_zero
    lda #1
    sta f:SW_PRIMED
letters:
    lda #MSG_CHARS * 3          ; a frame's letters: no box is being typed
    sta f:SW_V + 1
other:
    lda msg_col
    cmp msg_length
    bcs line_end
    lda f:SW_V + 1
    beq paused
    dec a
    sta f:SW_V + 1
    jsl f:msg_letter_escaped    ; `msg_letter`, and the escapes in a name
    cmp #MSG_CONTROLLED
    beq other                   ; a colour: the length went down by one
    inc msg_col
    rep #$20
.a16
    and #$00FF
    sta comp_char
    lda msg_x
    sta comp_col
    ; Past the edge it is not drawn: `compose_char` would write past the
    ; line's cells —see `message_tick`—.
    ldx comp_char
    lda f:msg_font_reach, x
    and #$00FF
    clc
    adc comp_col
    cmp f:MSG_EDGE
    sep #$20
.a8
    bcs no_draw
    jsl f:compose_char_far      ; the message window's letter: messages.s
    jsl f:msg_ink_char
no_draw:
    rep #$20
.a16
    ldx comp_char
    lda f:msg_font_advance, x
    and #$00FF
    clc
    adc msg_x
    sta msg_x
    sep #$20
.a8
    bra other
paused:
    sec
    rts
line_end:
    ; The line goes up in the next vblank: its first tile —the window's,
    ; plus two rows of each line before it— and its cells.
    lda f:SW_CUR
    jsr sw_rec_of
    lda f:SW_RECS + R_BASE, x
    sta f:SW_UPTILE
    lda #0
    sta f:SW_UPTILE + 1
    sta f:SW_UPCELLS + 1
    lda f:SW_LINE
    sta f:SW_T                  ; lines before it
    rep #$20
.a16
    txa
    clc
    adc #R_LINES + 3
    tax                         ; on the first line's cells
    sep #$20
.a8
before:
    lda f:SW_T
    beq this_one
    dec a
    sta f:SW_T
    lda f:SW_RECS, x
    rep #$20
.a16
    and #$00FF
    asl a
    clc
    adc f:SW_UPTILE
    sta f:SW_UPTILE
    inx
    inx
    inx
    inx
    sep #$20
.a8
    bra before
this_one:
    lda f:SW_RECS, x
    sta f:SW_UPCELLS
.if ::SW_LISTS
    jsl f:sw_line_done          ; up, or held for the cursor's other line
.else
    lda #1
    sta f:SW_UPLOAD
.endif
next_line:
    lda #0
    sta f:SW_PRIMED
    lda f:SW_LINE
    inc a
    sta f:SW_LINE
    sec                         ; still composing
    rts
.if ::SW_LISTS
; The carry set if slot `SW_CUR` is a list. A8; X on its record.
list_x:
.a8
    lda f:SW_CUR
    jsr sw_rec_of
    rep #$20
.a16
    lda f:SW_RECS + R_CURV, x
    cmp #SW_NO_CURSOR           ; the carry clear below it: a list
    sep #$20
.a8
    rol a
    eor #1
    ror a
    rts
.endif

; X on line `SW_LINE`'s four bytes of slot `SW_CUR`. A8 in and out.
line_x:
.a8
    lda f:SW_CUR
    jsr sw_rec_of
    lda f:SW_LINE
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    sta f:SW_U
    txa
    clc
    adc f:SW_U
    adc #R_LINES
    tax
    sep #$20
.a8
    rts
.endproc

; Which tiles the text of slot `SW_CUR`, about to be composed, goes to:
; `R_BASE`, the first of a run of `R_USED` that are not on the screen and
; that no other window up takes. So the screen keeps showing the window's
; old text while the new one is composed, a line a vblank, and the new one
; shows when the screen goes up with the rows that point at it —one vblank,
; and a few rows: see `sw_commit`—. The converter gives each window id
; tiles of its own, `R_TILES`, the most any window of that id takes, so
; that windows up together never meet (`windows.rs` in rm2k-snes-events):
; with every id's in use a window has no room for a second copy of itself,
; but the ids not up leave theirs, and on Desert Nightmare's menu the
; description box finds room for its new text in all the screens the tests
; walk —not, perhaps, in a full grid with a long description—.
;
; When no run is free of the screen's tiles, one that may take the window's
; own: its text changes on the screen a line at a time, as all of them did
; before 2026-11-21. When not even that, every window goes back to its own
; tiles and is composed again —`SW_HOMED`, until that screen goes up—. A8;
; keeps nothing.
.proc sw_place
.a8
.i16
    lda f:SW_CUR
    jsr sw_rec_of
    lda f:SW_HOMED
    beq free
    lda f:SW_RECS + R_TILES, x
    jmp placed
free:
    lda f:SW_RECS + R_USED, x
    sta f:SW_C                  ; the run's length
    beq placed                  ; no text: anywhere
    lda #0
    sta f:SW_ROOM               ; 0: not on the screen's tiles; 1: but its own
round:
    lda #0
    sta f:SW_T                  ; the run's first
again:
    lda f:SW_T
    clc
    adc f:SW_C
    bcs full
    cmp #SW_BACKGROUND + 1
    bcs full                    ; past the last text tile
    lda #0
    sta f:SW_SLOT
each:
    lda f:SW_SLOT
    jsr sw_rec_of
    lda f:SW_SLOT
    cmp f:SW_CUR
    bne other
    lda f:SW_ROOM
    bne next                    ; its own, which it may take now
    jsr on_screen
    bcs again
    bra next
other:
    jsr on_screen
    bcs again
    lda f:SW_RECS + R_UP, x
    beq next
    lda f:SW_RECS + R_BASE, x   ; what another window up has composed
    sta f:SW_V
    lda f:SW_RECS + R_USED, x
    sta f:SW_V + 1
    jsr clash
    bcs again
next:
    lda f:SW_SLOT
    inc a
    sta f:SW_SLOT
    cmp #SHOW_WINDOW_SLOTS
    bne each
    lda f:SW_CUR
    jsr sw_rec_of
    lda f:SW_T
placed:
    sta f:SW_RECS + R_BASE, x
    rts
full:
    lda f:SW_ROOM
    bne home
    inc a
    sta f:SW_ROOM
    jmp round
home:
    ; No room even so: everything to its own tiles.
    lda #1
    sta f:SW_HOMED
    lda f:SW_CUR
    sta f:SW_SLOT
    jsr sw_all_dirty
    lda f:SW_SLOT               ; `sw_all_dirty` let go of it: this one is
    sta f:SW_CUR                ; being composed, from its first line
    jsr sw_rec_of
    lda #0
    sta f:SW_RECS + R_DIRTY, x
    lda f:SW_RECS + R_TILES, x
    bra placed

; The tiles of the window at record X that are on the screen, against the
; run: `clash`.
on_screen:
    lda f:SW_RECS + R_SBASE, x
    sta f:SW_V
    lda f:SW_RECS + R_SUSED, x
    sta f:SW_V + 1
    ; and on into `clash`

; The carry set if the run, `SW_C` tiles from `SW_T`, meets the `SW_V + 1`
; from `SW_V`, and then the run moved past them. Neither goes past tile
; 239. A8; keeps X.
clash:
    lda f:SW_V + 1
    beq apart                   ; none
    lda f:SW_V
    clc
    adc f:SW_V + 1
    sta temp                    ; one past them
    lda f:SW_T
    cmp temp
    bcs apart                   ; the run starts after them
    lda f:SW_T
    clc
    adc f:SW_C
    cmp f:SW_V
    beq apart
    bcc apart                   ; and ends before them
    lda temp
    sta f:SW_T
    sec
    rts
apart:
    clc
    rts
.endproc

; `text_buf` with the window's background under every cell of line
; `SW_LINE` of slot `SW_CUR`: the pattern's cells where the line falls on
; the screen, or the first line of the text area's, `prime_line`'s; and a
; list's cursor over it on its lit line. A8; keeps nothing.
.proc sw_prime
.a8
.i16
    lda f:SW_CUR
    jsr sw_rec_of
    ; The line's cells, and its first one's place in the pattern: the
    ; window's corner, one in from a frame, two cell rows a line.
    rep #$20
.a16
    lda f:SW_LINE
    and #$00FF
    asl a
    asl a
    sta f:SW_PW
    txa
    clc
    adc f:SW_PW
    tay
    sep #$20
.a8
    tyx
    lda f:SW_RECS + R_LINES + 3, x
    sta f:SW_PN
    lda f:SW_CUR
    jsr sw_rec_of
.if ::SW_PATTERN_TILES > 1
    lda f:SW_RECS + R_STYLE, x
    eor #SW_STYLE_PLAIN
    and #1                      ; 1 framed, 0 plain
    pha
    clc
    adc f:SW_RECS + R_X, x
    and #3
    sta f:SW_PX
    pla
    clc
    adc f:SW_RECS + R_Y, x
    clc
    adc f:SW_LINE
    clc
    adc f:SW_LINE
    and #3
    sta f:SW_PY
    ; The pattern, from the System's `window_show`.
    rep #$20
.a16
    win_lo window_show, WS_SHOW
    sta comp_glyph
    sep #$20
.a8
    win_bank window_show, WS_SHOW
    sta comp_glyph + 2
    ldx #0                      ; the top row's cells
    lda f:SW_PY
    jsr pattern_row
    ldx #WINDOW_TEXT_COLS * 32  ; and the bottom row's
    lda f:SW_PY
    inc a
    and #3
    jsr pattern_row
.else
    jsr backdrop
.endif
.if ::SW_LISTS
    ; The cursor, on the lit line of a list.
    lda f:SW_CUR
    jsr sw_rec_of
    rep #$20
.a16
    lda f:SW_RECS + R_CURV, x
    cmp #SW_NO_CURSOR
    sep #$20
.a8
    beq no_cursor
    lda f:SW_RECS + R_LIT, x
    dec a                       ; 0, none, never matches
    cmp f:SW_LINE
    bne no_cursor
    jsr sw_cursor
no_cursor:
.endif
    rts

.if ::SW_PATTERN_TILES > 1
; Pattern row A under `SW_PN` cells of `text_buf` from byte X on, the first
; at column `SW_PX`. A8.
pattern_row:
.a8
    asl a
    asl a
    sta f:SW_PR                 ; the row's first cell
    lda f:SW_PX
    sta f:SW_PC
    lda f:SW_PN
    sta f:SW_PK
cell:
    lda f:SW_PC
    ora f:SW_PR
    rep #$20
.a16
    and #$00FF
    xba
    lsr a
    lsr a
    lsr a                       ; 32 bytes a cell
    tay
    lda #16
    sta f:SW_PW
copy:
    lda [comp_glyph], y
    sta f:text_buf, x
    iny
    iny
    inx
    inx
    lda f:SW_PW
    dec a
    sta f:SW_PW
    bne copy
    sep #$20
.a8
    lda f:SW_PC
    inc a
    and #3
    sta f:SW_PC
    lda f:SW_PK
    dec a
    sta f:SW_PK
    bne cell
    rts
.endif

.if ::SW_LISTS
; The System's cursor over the line in `text_buf`, `SW_PN` cells: its left
; end on the first, its right end on the last, its middle's two cells
; between; each through what it keeps of what is under it. A8.
sw_cursor:
.a8
    rep #$20
.a16
    win_lo window_show, WS_SHOW
    clc
    adc #SW_CURSOR_AT
    sta comp_glyph
    adc #SW_CURSOR_KEEP - SW_CURSOR_AT
    sta msg_ptr                 ; free: the line's box is pointed at after this
    sep #$20
.a8
    win_bank window_show, WS_SHOW
    sta comp_glyph + 2
    sta msg_ptr + 2
    ldx #0
    lda #0                      ; the top row's pieces
    jsr cursor_row
    ldx #WINDOW_TEXT_COLS * 32
    lda #4                      ; and the bottom row's
cursor_row:
    sta f:SW_PR
    lda #0
    sta f:SW_PC
piece:
    lda f:SW_PC
    beq left
    inc a
    cmp f:SW_PN
    beq right
    lda f:SW_PC
    dec a
    and #1
    inc a                       ; the middle's first or second
    bra chosen
left:
    lda #0
    bra chosen
right:
    lda #3
chosen:
    ora f:SW_PR
    rep #$20
.a16
    and #$00FF
    xba
    lsr a
    lsr a
    lsr a
    tay
    lda #16
    sta f:SW_PW
over:
    lda f:text_buf, x
    and [msg_ptr], y
    ora [comp_glyph], y
    sta f:text_buf, x
    iny
    iny
    inx
    inx
    lda f:SW_PW
    dec a
    sta f:SW_PW
    bne over
    sep #$20
.a8
    lda f:SW_PC
    inc a
    sta f:SW_PC
    cmp f:SW_PN
    bne piece
    rts
.endif

; The text area's first line under the whole buffer. A8.
backdrop:
.a8
    rep #$20
.a16
    lda #.loword(text_buf)
    sta f:WMADDL
    win_lo window_backdrop, WS_BACKDROP
    sta f:A1T0L
    lda #TEXT_BUF_BYTES
    sta f:DAS0L
    sep #$20
.a8
    lda #0
    sta f:WMADDH                ; the buffer lives in WRAM bank 0
    win_bank window_backdrop, WS_BACKDROP
    sta f:A1B0
    lda #$00                    ; one register, one byte at a time
    sta f:DMAP0
    lda #<WMDATA
    sta f:BBAD0
    lda #$01
    sta f:MDMAEN
    rts
.endproc

; Colour 0 and its rows, as a box starts: `colour` with 0. A8.
sw_colour_zero:
.a8
    lda #0
    jmp colour

.segment "FAR4"

; In the vblank, from `flush_video` when no message is up: what the windows
; left to go up, if it fits, and their HDMA. The carry set when they are on
; the screen: `flush_video` has nothing more to do for the window. Keeps X
; and Y.
.proc sw_vblank
.a8
.i16
    phx
    phy
    ; A box being composed owns the window's tiles: only taking the windows
    ; off the screen, and the planes back.
    lda msg_state
    ora pick_active
    beq free
    jmp no_put
free:
    lda f:SW_UPLOAD
    beq no_line
.if ::SW_LISTS
    lda f:SW_HELD
    beq one_line
    jsl f:sw_pair_fits
    bcs line_up
    lda f:SW_HWAIT
    cmp #SW_PAIR_TRIES
    bcc no_line
    ; No room for both in so many vblanks: the held one alone, and the
    ; other in a vblank of its own after it.
    jsl f:vblank_line
.a16
    cmp #SW_LINE_LATEST + 1
    sep #$20
.a8
    bcs no_line
    jsl f:sw_held_up
    VBLANK_WROTE 8
    bra no_line
one_line:
.endif
    jsl f:vblank_line
.a16
    cmp #SW_LINE_LATEST + 1
    sep #$20
.a8
    bcs no_line
line_up:
    jsl f:sw_line_up
    VBLANK_WROTE 8
no_line:
.if ::TEXT_INK_ENTRY > 0
    lda f:MSG_INK_SET
    beq no_ink
    jsl f:vblank_line
.a16
    cmp #SW_ROW_LATEST + 1
    sep #$20
.a8
    bcs no_ink
    lda #0
    sta f:MSG_INK_SET
    lda #INKS_FIRST_ENTRY
    sta f:CGADD
.repeat 2 * ::INKS_KEPT, K
    lda f:MSG_INK_WORD + K
    sta f:CGDATA
.endrepeat
no_ink:
.endif
    lda f:SW_BGUP
    beq no_bg
    jsl f:vblank_line
.a16
    cmp #SW_BG_LATEST + 1
    sep #$20
.a8
    bcs no_bg
    jsr sw_background_up
    lda #0
    sta f:SW_BGUP
no_bg:
    lda f:SW_READ
    beq no_read
    jsr sw_read_rows
no_read:
    lda f:SW_PUT
    beq no_put
    jsr sw_commit
no_put:
    lda f:SW_HIDE
    beq no_hide
    jsr sw_hide
no_hide:
    lda f:SW_SHOWN
    beq off
    ; On the screen: the camera for the map's stretches, as `flush_video`
    ; does for a message's, and the channels on.
    rep #$20
.a16
    lda f:screen_x
    sta hdma_ofs_map
    lda scroll_y
    sta hdma_ofs_map + 2
    sep #$20
.a8
    jsl f:pano_hdma
    lda f:BIG_FLAGS
    and #BIG_WAVE_ON
    ora #HDMA_WINDOW
    ora f:PANO_HDMA             ; and BG1's mask, in a flattened map
    jsl f:hdma_on               ; if the vblank has room left for it: vblank.s
    ply
    plx
    sec
    rtl
off:
    ply
    plx
    clc
    rtl
.endproc

; The composed line's two rows of cells to their tiles: the top row's
; `SW_UPCELLS` tiles from `SW_UPTILE`, and the bottom row's right after;
; and the line held for it before it, if one is. From the vblank. A8.
.proc sw_line_up
.a8
.i16
    lda #0
    sta f:SW_UPLOAD
.if ::SW_LISTS
    lda f:SW_HELD
    beq not_held
    jsr held                    ; the cursor's other line, first
    lda f:SW_UPCELLS
    beq done                    ; an empty line: only the held one
not_held:
.endif
    jsr setup
    stz A1B0                    ; `text_buf` lives in bank 0
    rep #$20
.a16
    lda f:SW_UPCELLS
    sta f:SW_VU
    lda #.loword(text_buf)
    sta f:SW_VV
    lda f:SW_UPTILE
    jsr rows_up
    sep #$20
.a8
done:
    rtl

.if ::SW_LISTS
; The line held in `SW_HOLD` alone: `sw_vblank`, when both never fit.
held_alone:
    jsr held
    rtl

; The line held in `SW_HOLD`: `sw_line_done`. A8.
held:
.a8
    lda #0
    sta f:SW_HELD
    jsr setup
    lda #^SW_HOLD
    sta A1B0
    rep #$20
.a16
    lda f:SW_HCELLS
    sta f:SW_VU
    lda #.loword(SW_HOLD)
    sta f:SW_VV
    lda f:SW_HTILE
    jsr rows_up
    sep #$20
.a8
    rts
.endif

setup:
.a8
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    rts

; A line's two rows to their tiles: its first tile in A, its cells in
; `SW_VU`, the top row's bytes from `SW_VV` in A1B0's bank and the bottom's
; a text row further. A16 in and out.
rows_up:
.a16
    ldx map_ofs
    clc
    adc #WINDOW_TEXT_BASE
    asl a
    asl a
    asl a
    asl a                       ; sixteen words a tile
    clc
    adc f:map_table + M_VRAM_WINDOW, x
    sta f:SW_VT
    sta VMADDL
    lda f:SW_VV
    sta A1T0L
    lda f:SW_VU
    xba
    lsr a
    lsr a
    lsr a                       ; times 32 bytes
    sta f:SW_VU
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda f:SW_VU                  ; the bottom row, past the top's tiles
    lsr a
    clc
    adc f:SW_VT
    sta VMADDL
    lda f:SW_VV
    clc
    adc #WINDOW_TEXT_COLS * 32
    sta A1T0L
    lda f:SW_VU
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    rts
.endproc

.if ::SW_LISTS
sw_held_up = sw_line_up::held_alone

; The carry set if the held line and the one in `text_buf` fit in what is
; left of this vblank: 64 bytes a cell at eight cycles a byte is 3/8 of a
; line, and two lines more for the four DMAs' setup —two lines of 28 cells,
; 23—. Each vblank without room counts in `SW_HWAIT`: after
; `SW_PAIR_TRIES`, the held one goes alone, and the cursor shows on both
; lines for a frame rather than stay where it was. A8; keeps nothing.
SW_PAIR_TRIES = 4
.proc sw_pair_fits
.a8
.i16
    rep #$20
.a16
    lda f:SW_HCELLS
    clc
    adc f:SW_UPCELLS
    sta f:SW_VT
    asl a
    adc f:SW_VT                 ; times 3
    lsr a
    lsr a
    lsr a                       ; over 8
    eor #$FFFF
    sec
    adc #VBLANK_WRITES_END - 2  ; the last line both may start on
    sta f:SW_VT
    sep #$20
.a8
    jsl f:vblank_line
.a16
    cmp f:SW_VT
    beq fits
    bcc fits
    sep #$20
.a8
    lda f:SW_HWAIT
    inc a
    sta f:SW_HWAIT
    clc
    rtl
fits:
    sep #$20
.a8
    sec
    rtl
.endproc
.endif

; The windows' background tiles from `SW_BACKGROUND` on: the text area's
; first cell of its background, or the sixteen of a pattern, as the
; System's `window_show` carries them. A8.
.proc sw_background_up
.a8
.i16
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    win_bank window_show, WS_SHOW
    sta A1B0
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_VRAM_WINDOW, x
    clc
    adc #(WINDOW_TEXT_BASE + SW_BACKGROUND) * 16
    sta VMADDL
    win_lo window_show, WS_SHOW
    sta A1T0L
    lda #SW_PATTERN_TILES * 32
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rts
.endproc

; The layer's tilemap rows under the sw_span that this screen takes, one at a
; time while they fit, to `SW_MAP`; the windows over them and the screen up
; when the last is in. A8.
.proc sw_read_rows
.a8
.i16
row:
    lda f:SW_RROW
    cmp f:SW_BOT
    bne a_row
    jmp all_rows
a_row:
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:SW_RDIRTY, x
    and #RD_NOW
    bne take
    lda f:SW_RROW               ; one it does not take
    inc a
    sta f:SW_RROW
    bra row
take:
    jsl f:vblank_line
.a16
    cmp #SW_ROW_LATEST + 1
    sep #$20
.a8
    bcc fits
    jmp later
fits:
    lda #$80
    sta VMAIN
    lda #$81                    ; from the PPU to the RAM, two registers
    sta DMAP0
    lda #<VMDATALREAD
    sta BBAD0
    lda #^SW_MAP
    sta A1B0
    ; The screen's row R: the layer's row under it, and its column under
    ; the screen's left edge.
    lda f:SW_RROW
    rep #$20
.a16
    and #$00FF
    pha
    xba
    lsr a
    lsr a
    clc
    adc #.loword(SW_MAP)
    sta A1T0L
    lda scroll_y
    inc a
    lsr a
    lsr a
    lsr a
    clc
    adc 1, s
    and #31
    asl a
    asl a
    asl a
    asl a
    asl a
    sta 1, s                    ; the row's first word in a screen
    lda f:screen_x
    lsr a
    lsr a
    lsr a
    and #63
    sta f:SW_VT                  ; the column
    and #31
    sta f:SW_VU                  ; inside its screen
    lda f:SW_VT
    and #32
    asl a
    asl a
    asl a
    asl a
    asl a                       ; the screen: $400 words each
    sta f:SW_VV
    clc
    adc 1, s
    adc f:SW_VU
    adc #VRAM_ABOVE_MAP
    sta VMADDL
    jsr prefetched
    lda #32
    sec
    sbc f:SW_VU
    asl a
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda f:SW_VV
    eor #$0400                  ; the other screen, from its left edge
    clc
    adc 1, s
    adc #VRAM_ABOVE_MAP
    sta VMADDL
    jsr prefetched
    pla
    lda f:SW_VU
    asl a
    beq one_piece               ; zero bytes would be 64 KB
    sta DAS0L                   ; `A1T0L` went on past the first sw_piece
    sep #$20
.a8
    lda #$01
    sta MDMAEN
one_piece:
    sep #$20
.a8
    lda f:SW_RROW
    inc a
    sta f:SW_RROW
    jmp row
all_rows:
    lda #2                      ; read: `sw_tick` puts the windows over
    sta f:SW_READ               ; them, outside the vblank
later:
    rts

; After writing VMADD for a read, the word read and thrown away: see
; `prefetched` in message_layer.s. A16, which it keeps.
prefetched:
.a16
    sep #$20
.a8
    lda VMDATALREAD
    lda VMDATALREAD + 1
    rep #$20
.a16
    rts
.endproc

; The screen up: the rows of `SW_MAP` this screen takes to the window's
; tilemap —from its row `SW_PLANE_ROW` on,
; wrapping—, and the HDMA's tables. All in one vblank, so that the screen
; goes from the old windows to the new ones between two frames: it starts
; only on a vblank with `SW_COST` lines left, and waits for one —the old
; windows stay meanwhile—. After `SW_WAIT_MAX` vblanks without room it goes
; up a piece at a time as they fit, as everything went before 2026-11-21:
; the frames in between show part of the change. A8.
SW_WAIT_MAX = 2
.proc sw_commit
.a8
.i16
    jsr sw_tilemap
    lda #SW_PLANE_ROW
    sec
    sbc f:SW_TOP
    and #31
    sta f:SW_OFF
    lda f:SW_WAITED
    cmp #SW_WAIT_MAX
    bcs go                      ; going up, or waited enough
    ; The last line it may start on. Off the vblank, `vblank_line` is $FFFF.
    rep #$20
.a16
    lda f:SW_COST
    and #$00FF
    eor #$FFFF
    sec
    adc #VBLANK_WRITES_END      ; the end, less the cost
    sta f:SW_VT
    sep #$20
.a8
    jsl f:vblank_line
.a16
    cmp f:SW_VT
    sep #$20
.a8
    bcc go
    beq go
    lda f:SW_WAITED
    inc a
    sta f:SW_WAITED
    rts
go:
    lda #$FF
    sta f:SW_WAITED
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #^SW_MAP
    sta A1B0
row:
    ; From `SW_PROW` to `SW_PEND`: one DMA, or two where the rows wrap past
    ; the window tilemap's last. The rows between the ones this screen takes
    ; go up too, as they are: a row has to go up for less than a DMA's setup
    ; costs to skip it —a scanline is some forty instructions—.
    lda f:SW_PROW
    cmp f:SW_PEND
    bcc a_run
    jmp all_rows
a_run:
    clc
    adc f:SW_OFF
    and #31
    sta f:SW_VU                 ; where the first lands
    lda f:SW_PEND
    sec
    sbc f:SW_PROW
    sta f:SW_VT                 ; how many
    lda #32
    sec
    sbc f:SW_VU
    cmp f:SW_VT
    bcs whole
    sta f:SW_VT                 ; up to the tilemap's last row
whole:
    lda f:SW_VT
    lsr a
    eor #$FF
    sec
    adc #VBLANK_WRITES_END - 2  ; the last line it may start on: half a
    sta f:SW_VV                 ; line a row, and its setup
    lda #0
    sta f:SW_VV + 1
    jsl f:vblank_line
.a16
    cmp f:SW_VV
    sep #$20
.a8
    bcc fits
    beq fits
    jmp later
fits:
    lda f:SW_VU
    cmp #SW_PLANE_ROW
    bcs past_planes
    lda #1
    sta f:SW_PLANES             ; a message's plane, written over
past_planes:
    rep #$20
.a16
    lda f:SW_VU
    and #$00FF
    xba
    lsr a
    lsr a
    lsr a                       ; 32 words a row
    clc
    adc f:SW_SC
    sta VMADDL
    lda f:SW_PROW
    and #$00FF
    xba
    lsr a
    lsr a
    clc
    adc #.loword(SW_MAP)
    sta A1T0L
    lda f:SW_VT
    and #$00FF
    xba
    lsr a
    lsr a                       ; 64 bytes a row
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    lda f:SW_PROW
    clc
    adc f:SW_VT
    sta f:SW_PROW
    jmp row
all_rows:
    ; Every row is up: the sw_tables, if they still fit.
    jsl f:vblank_line
.a16
    cmp #SW_TABLES_LATEST + 1
    sep #$20
.a8
    bcs later
    lda #0
    sta f:SW_PUT
    jsr sw_tables
    lda #1
    sta f:SW_SHOWN
    rts
later:
    sep #$20
.a8
    rts
.endproc

; The HDMA's three sw_tables for the sw_span —BG2's tilemap and scroll, and the
; objects' mask—, the channels pointed at them and PPU window 1 at the
; windows' edges. In the vblank. A8.
.proc sw_tables
.a8
.i16
    ; The window's scroll: no horizontal one, and the screen's line L shows
    ; the tilemap's line `vofs + 1 + L`, which has to be `L + 8 * SW_OFF`.
    rep #$20
.a16
    lda #0
    sta hdma_ofs_window
    lda f:SW_OFF
    and #$00FF
    asl a
    asl a
    asl a
    dec a
    and #$00FF
    sta hdma_ofs_window + 2
    sep #$20
.a8
    ldx #0                      ; into `hdma_sc` and `SW_MASK`
    ldy #0                      ; into `hdma_ofs`
    lda f:SW_TOP
    asl a
    asl a
    asl a
    sta f:SW_VT                  ; the sw_span's first line
    lda #0
    jsr stretch                 ; the map above
    lda f:SW_BOT
    sec
    sbc f:SW_TOP
    asl a
    asl a
    asl a
    sta f:SW_VT
    lda #1
    jsr stretch                 ; the windows'
    lda f:SW_BOT
    asl a
    asl a
    asl a
    sta f:SW_VT
    lda #<LINES
    sec
    sbc f:SW_VT
    sta f:SW_VT
    lda #0
    jsr stretch                 ; the map below
    lda #0
    sta hdma_sc, x              ; the ends
    sta f:SW_MASK, x
    sta hdma_ofs, y
    ; The channels: 1 and 2 at their sw_tables, as `build_hdma` left them, and
    ; 3 and 6 at this mask; window 1 at the windows' edges.
    lda #<BG2HOFS
    sta BBAD2
    lda #<WOBJSEL
    sta BBAD3
    lda #<W12SEL
    sta BBAD6
    ldx #.loword(SW_MASK)
    stx A1T3L
    stx A1T6L
    lda #^SW_MASK
    sta A1B3
    sta A1B6
    lda f:SW_X0
    sta WH0
    lda f:SW_X1
    sta WH1
    rts

; `SW_VT` lines of kind A —0 the map's, 1 the windows'—, in entries of at
; most 127. A8.
stretch:
    pha
more:
    lda f:SW_VT
    beq done
    cmp #128
    bcc last
    lda #127
last:
    sta hdma_sc, x
    sta f:SW_MASK, x
    sta hdma_ofs, y
    lda f:SW_VT
    sec
    sbc hdma_sc, x
    sta f:SW_VT
    lda 1, s
    beq map_kind
    lda f:MSG_SC
    sta hdma_sc + 1, x
    lda #$02                    ; window 1 on, for what is inside it
    sta f:SW_MASK + 1, x
    rep #$20
.a16
    lda #.loword(hdma_ofs_window)
    bra kind_done
map_kind:
.a8
    lda #>VRAM_ABOVE_MAP | MAP_LAYOUT
    sta hdma_sc + 1, x
    lda #$00
    sta f:SW_MASK + 1, x
    rep #$20
.a16
    lda #.loword(hdma_ofs_map)
kind_done:
    sta hdma_ofs + 1, y
    sep #$20
.a8
    inx
    inx
    iny
    iny
    iny
    bra more
done:
    pla
    rts
.endproc

; Off the screen: the channels off from the next frame, PPU window 1 edge to
; edge again, and the message's planes back if the windows wrote over them.
; In the vblank; until the planes fit, it waits. A8.
.proc sw_hide
.a8
.i16
    lda #0
    sta f:SW_SHOWN              ; `flush_video` turns the HDMA off
    lda #0
    sta WH0
    lda #$FF
    sta WH1
    lda f:SW_PLANES
    beq done
    jsl f:vblank_line
.a16
    cmp #SW_LINE_LATEST + 1
    sep #$20
.a8
    bcs later
    ; The two planes, 640 words, as `stamp_window_at` writes them.
    jsr sw_tilemap
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda f:MSG_CELLS_PTR + 2
    sta A1B0
    ldx map_ofs
    rep #$20
.a16
    lda f:SW_SC
    sta VMADDL
    lda f:MSG_CELLS_PTR
    sta A1T0L
    lda #TEXT_WINDOW_ROWS * TEXT_WINDOW_COLS * 2 * 2
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    lda #0
    sta f:SW_PLANES
.if ::MESSAGE_FRAMES > 0
    jsl f:beside_none
.endif
done:
    lda #0
    sta f:SW_HIDE
later:
    rts
.endproc

.popseg

.endif
