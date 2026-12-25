; --- the face of a message box: `ChangeFaceGraphic` --------------------------
;
; RM2k keeps one face for the message window —`Game_System`'s, set by
; `ChangeFaceGraphic`, cleared by one with no name and by the foreground
; interpreter at each event's start and end (see `face_forget`)— and draws it
; on every box until then: 48x48 at (16, 16) of the window, or at the right edge,
; with the text starting 72 pixels in when it is on the left. Here it is the
; same three things, each where it costs nothing new:
;
; * **Its tiles go in the window's text cells.** The face is six cells by
;   six, cells 1 to 6 of text rows 1 to 6 —`MSG_FACE_ROW`, `MSG_FACE_COL_*`
;   from the converter—, and the text does not use them: it starts past the
;   face. So the composer copies the face's tiles into `text_buf` after
;   priming each line's background, as it composes a letter, and the line
;   goes up as always. The cartridge carries each face the game names once,
;   36 tiles of 4bpp and fifteen colours —`message_face_N`, drawn by
;   `rm2k_snes_screens::stage::faces`—, and `OP_FACE` names one by its place in
;   `message_face_ptr`. No VRAM beyond the window's.
; * **Its colours go in BG palette 1, on the window's lines only.** The text
;   is palette 0 and the map owns every other entry, so the face's fifteen
;   are written by HDMA —channel 5, which the map leaves free— on the
;   window's first fifteen lines, one a line, before the face starts on line
;   16, and the map's own come back from `cgram_shadow` on lines 64 to 78,
;   after the face ends on 63. Over a window with its background nothing of
;   the map shows on those lines, so nothing shows the swap; see "What faces
;   do not model" in the book for the bare window. No CGRAM beyond the
;   window's. **A cartridge with frames drawn by the game's own pictures
;   borrows another palette on each map**, the one fewest of its pixels are
;   drawn with, because beside such a frame the map does show: `face_palettes`,
;   from `face_palette.rs` in rm2k-snes-mapdata. "Palette 1" is that one
;   below.
; * **The face's cells say palette 1 in the tilemap** while a face is up:
;   `msg_face_vblank` flips the palette bits of the 36 cells, in both planes,
;   when the side changes, over the vblanks of the box's first lines, and
;   `stamp_window_at` —which writes the ROM's cells, palette 0— forgets
;   them.
;
; Everything here is cold —a box opening— and lives in `FAR3`; bank 0 has
; the hooks: `op_face`, and a `jsl` in `msg_start`, `message_tick`,
; `prime_line`, `upload_line`, `flush_video` —`msg_face_put`—,
; `stamp_window_at`, the reset, and
; `face_forget`'s in `start_waiting` and `events_tick`; `FAR` has the one in
; `common_start`, and `FAR2` the one in `battle_run`. A cartridge
; whose game names no face carries `MESSAGE_FACES = 0` and an empty pointer
; table: the code assembles the same, and `MSG_FACE` stays at none.

; Whether a face may travel in the `.msu`: see `face_from_msu`.
.ifdef MSU_REQUIRED
.if ::MESSAGE_FACES > 0
FACES_IN_MSU = 1
.endif
.endif

; A side's cells in the tilemap, both planes: see `face_cells_fill`.
FACE_CELLS_BYTES = 2 * 6 * 6 * 2

.pushseg
.segment "FARBSS"
; The face RM2k's `Game_System` would hold: its place in `message_face_ptr`,
; $FFFF for none, and whether it goes on the right. Reset clears them, and
; `face_forget` the face; they
; travel in the save only with the page an `OpenSaveMenu` saved in
; —`save_menu`—, and otherwise not (the divergence says so).
MSG_FACE:       .res 2
MSG_FACE_RIGHT: .res 1
; What the HDMA writes, four bytes a line —CGADD twice, then the colour—:
; the face's fifteen colours, then the map's fifteen back. The tables that
; point here are in ROM, one per window position: see `face_table`.
MSG_FACE_DATA: .res 2 * 15 * 4
; The cells `face_cells` writes in the vblank, composed before it by
; `face_cells_fill`: the side that was, back to palette 0, and the side
; that is, in palette 1. Six rows of six words per plane, both planes.
FACE_CLEAR_BUF: .res FACE_CELLS_BYTES
FACE_SET_BUF:   .res FACE_CELLS_BYTES
.popseg
.assert FACE_SET_BUF = FACE_CLEAR_BUF + FACE_CELLS_BYTES, lderror, "the face's two cell buffers go one after the other"
.assert ^FACE_CLEAR_BUF = ^(FACE_SET_BUF + FACE_CELLS_BYTES - 1), lderror, "the face's cell buffers do not cross a bank: one DMA bank byte"

.pushseg
.segment "BSS"
; What the box being composed draws, decided when it opens: 0 none, 1 a face
; on the left, 2 on the right. `MSG_FACE_SHOWN` is what the tilemap's cells
; say now, the same three values, so the cells are rewritten only when the
; side changes; `MSG_FACE_PENDING` asks the vblank for that and for the HDMA
; data, counting down. In bank 0, which is what `message_tick` and the
; vblank read; what has to outlive a battle is above, in far RAM.
MSG_FACE_DRAW:    .res 1
MSG_FACE_SHOWN:   .res 1
MSG_FACE_PENDING: .res 1
; The bit `flush_video` adds to HDMAEN while a face is up: channel 5's, or 0.
MSG_FACE_HDMA: .res 1
; Where a letter may paint up to, in pixels inside the window: the text
; area's edge, or the face's left edge with a face on the right. Set at
; every line's start by `msg_face_line`; `message_tick` compares against it.
MSG_EDGE: .res 2
; The window's cells in ROM, the plane `stamp_window_at` chose —see there—:
; what the face's cells are rewritten from.
MSG_CELLS_PTR: .res 3
.if ::MESSAGE_FRAMES > 0 && ::MESSAGE_FACES > 0
; The side the text makes room on: `MSG_FACE_DRAW`'s, and a blank face's
; too, whose FaceSet draws nothing there. Nothing is all it draws, then: no
; tiles, no palette and no background forced, as `MSG_FACE_DRAW` at 0 says.
; A game that draws the portrait as a picture beside its frame moves the
; text out of its way like that, Ib. Only where there are frames: over a
; System's window the blank square is the window's own background.
MSG_FACE_SIDE:    .res 1
.else
MSG_FACE_SIDE = MSG_FACE_DRAW
.endif
; Scratch: the palette bits being written, the cell being written, the face
; row being copied or the colour entry being written.
MSG_FACE_BITS: .res 2
MSG_FACE_CELL: .res 2
MSG_FACE_DST:  .res 2           ; where in the cells' buffer
MSG_FACE_STEP: .res 1
.popseg

; The bytes one face takes in ROM —its tiles, then its palette— and a row
; of six tiles: `MESSAGE_FACE_BYTES` in `rm2k-snes-mapdata`, which emits
; them, says the same.
FACE_TILES_BYTES = 6 * 6 * 32
FACE_ROW_BYTES = 6 * 32
.assert MESSAGE_FACE_BYTES = FACE_TILES_BYTES + 15 * 2, error, "a face is not 36 tiles and fifteen colours"
; The face's lines in the window: the first, past the frame and the text
; area's first row, and the one after its last. The palette has to be in
; before the first and restored from the last on: fifteen lines each way,
; one colour a line. The entry that holds between them is the lines from
; the fifteenth to the face's end.
FACE_FIRST_LINE = WINDOW_BORDER + MSG_FACE_ROW * 8
FACE_END_LINE = FACE_FIRST_LINE + 48
FACE_HOLD_LINES = FACE_END_LINE - 15
.assert FACE_FIRST_LINE >= 15, error, "fifteen lines before the face are needed for its palette"
.assert FACE_END_LINE + 15 <= TEXT_WINDOW_ROWS * 8, error, "fifteen lines after the face are needed to restore the map's"
; Palette 1's first colour, its place in `cgram_shadow`, and the palette
; bits of a tilemap word.
FACE_CGADD = 16 + 1
FACE_SHADOW = FACE_CGADD * 2
FACE_PALETTE_BIT = $0400
; The vblanks a box asks for before it shows, and the step between the last
; two that waits for the main loop to compose the channel's colours: see
; `msg_face_vblank`.
FACE_STEPS = 3
FACE_FILL = $81
; And the steps of a box that takes the window the one before it left up
; with another face, another side or none —`msg_keep`, in
; message_place.s—: in each of its four lines' vblanks the rows of the old
; side that line carries go back to palette 0 (`FACE_SWAP`); after the
; last, the main loop composes the new face's colours (`FACE_SWAP_FILL`),
; a vblank points the channel at them (`FACE_SWAP_CHANNEL`), and another
; puts the face's tiles and its side's cells up at once (`FACE_SWAP_PUT`).
; See `face_swap_begin`.
FACE_SWAP = $40
FACE_SWAP_PUT = $41
FACE_SWAP_CHANNEL = $42
FACE_SWAP_FILL = $C2
.assert FACE_FILL - $80 = 1 && FACE_SWAP_FILL - $80 = FACE_SWAP_CHANNEL, error, "`msg_face_fill` takes $80 off the step it composed for"
.assert FACE_STEPS < FACE_SWAP, error, "a box's steps and a swap's are told apart by `FACE_SWAP`"
; A row of cells of a line in `text_buf`, in bytes: thirty tiles; and the
; first cell of the face in the window's tilemap, before its column; and
; what is left from the face's last row of the first plane to its first row
; of the second, past the 32 words every row moves.
TEXT_BUF_ROW = WINDOW_TEXT_COLS * 32
FACE_CELL0 = (WINDOW_TEXT_ROW + MSG_FACE_ROW) * 32 + WINDOW_TEXT_COL
FACE_PLANE_STEP = TEXT_WINDOW_ROWS * 32 - 6 * 32

.pushseg
.segment "FAR3"
.a8
.i16

; `OP_FACE`, from `op_face`: the face, a word, and the side, a byte, at
; `[code_ptr], y`; Y past them.
.proc face_change
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y
    sta f:MSG_FACE
    iny
    iny
    sep #$20
.a8
    lda [code_ptr], y
    sta f:MSG_FACE_RIGHT
    iny
    rtl
.endproc

; At reset: no face, none shown, no HDMA. A loaded save does not bring one.
.proc msg_face_clear
.a8
.i16
    jsr gold_clear              ; and no inn's gold window: gold_window.s
    jsr msg_pace_clear          ; nor a box being typed: message_pace.s
    lda #$FF
    sta f:MSG_FACE
    sta f:MSG_FACE + 1
.ifdef FACES_IN_MSU
    sta f:FACE_HELD             ; nor one read from the `.msu`
    sta f:FACE_HELD + 1
.endif
    lda #0
    sta f:MSG_FACE_RIGHT
    sta f:MSG_FACE_DRAW
    sta f:MSG_FACE_SHOWN
    sta f:MSG_FACE_PENDING
    sta f:MSG_FACE_HDMA
    rtl
.endproc

; No face from here on, the box up keeping the one it opened with:
; `Game_System::ClearMessageFace`. RM2k calls it when the foreground
; interpreter starts an event and when it finishes one —`Push` and
; `OnFinishStackFrame` in easyrpg's `game_interpreter.cpp`, both only with
; `main_flag`, at the bottom of the stack and outside a battle—, and when a
; battle starts —`Scene_Battle`'s constructor—. So a face lasts the event
; that set it and no longer: a page that names none shows none, whatever
; another page left. A parallel page's start and end do not clear it. From
; `start_waiting`, `common_start`, the foreground loop in `events_tick` and
; `battle_run`. Until 2026-10-19 only the reset and a `ChangeFaceGraphic`
; with no name cleared it, and Zounds' save point and chests drew the face
; of whichever page had last set one: see
; `tasks/zounds-a-message-shows-a-face-it-should-not.md` in
; the-advocate-work. A8; keeps X and Y.
.proc face_forget
.a8
.i16
    lda #$FF
    sta f:MSG_FACE
    sta f:MSG_FACE + 1
    rtl
.endproc

; A box opens with no window up, from `msg_start`: what it draws is the face
; held now, as `Window_Message::InsertNewPage` reads `Game_System`'s then.
; Keeps X and Y.
.proc msg_face_begin
.a8
.i16
    jsr msg_pace_begin          ; it is typed, its lines blanked first: message_pace.s
    jsr gold_begin              ; and the inn's gold window: gold_window.s
    lda #FACE_STEPS
    sta f:MSG_FACE_PENDING
.if ::MESSAGE_FACES > 0
    rep #$20
.a16
    lda f:MSG_FACE
    cmp #MESSAGE_FACES
    sep #$20
.a8
    bcs none                    ; $FFFF, or a place the cartridge has not
    ; A face draws the window's background even if `MessageOptions` asked
    ; for none: its colours are palette 1 on the window's lines, and with
    ; no background there the map under the window takes them across the
    ; whole screen —Zounds' ship, map 21, came out in bands—. `msg_place`
    ; has just left the bit; the composer and `msg_hdma_build` read it
    ; after this. See "What faces do not model" in the book.
    ; Where frames are, `face_decide` does it, which knows a blank one.
.if ::MESSAGE_FRAMES = 0
    lda f:MSG_PLACE
    and #<~MSG_BARE
    sta f:MSG_PLACE
.endif
    lda f:MSG_FACE_RIGHT
    and #$01
    inc a                       ; 1 left, 2 right
    bra store
none:
.endif
    lda #0
store:
.if ::MESSAGE_FRAMES > 0 && ::MESSAGE_FACES > 0
    jsl f:face_decide           ; `MSG_FACE_DRAW`, and a blank one's side
.else
    sta f:MSG_FACE_DRAW
.endif
.if ::MESSAGE_FACES > 0
    ; The cells the vblank will write, composed now, out of it: see
    ; `face_cells`. Keeps X and Y.
    phx
    phy
    ; The side that was, if another or none is coming...
    lda f:MSG_FACE_SHOWN
    beq no_clear
    cmp f:MSG_FACE_DRAW
    beq no_clear
    rep #$20
.a16
    lda #0
    sta f:MSG_FACE_BITS
    sep #$20
.a8
    ldy #0                      ; FACE_CLEAR_BUF
    lda f:MSG_FACE_SHOWN
    jsr face_cells_fill
.if ::MESSAGE_FRAMES > 0
    jsl f:beside_under_face
.endif
no_clear:
    ; ...and the side that is, always: a map's window stamped again between
    ; now and the vblank says no face is up, and the cells are written then.
    lda f:MSG_FACE_DRAW
    beq no_set
    rep #$20
.a16
.ifdef face_palettes_on
    phx
    lda map_current
    tax
    lda f:face_palettes, x
    and #7
    xba
    asl a
    asl a                       ; the palette's bits of a tilemap entry
    plx
.else
    lda #FACE_PALETTE_BIT
.endif
    sta f:MSG_FACE_BITS
    sep #$20
.a8
    ldy #FACE_CELLS_BYTES       ; FACE_SET_BUF
    lda f:MSG_FACE_DRAW
    jsr face_cells_fill
no_set:
    ply
    plx
.endif
    jml f:msg_keep              ; and whether the window stays up: message_place.s
.endproc

; A line starts, from `message_tick`: where its first letter goes and where
; the last may reach. The text of a box with a face on the left starts
; `MSG_FACE_TEXT_X` in —`LeftMargin + FaceSize + RightFaceMargin`—; with
; one on the right it starts at the border and stops where the face starts.
; A choice's options go `CHOICE_INDENT` further in either way, as
; `InsertNewLine` adds 12 to `contents_x` after the face's offset.
.proc msg_face_line
.a8
.i16
    rep #$20
.a16
    lda #WINDOW_BORDER + MESSAGE_WIDTH + 1
    sta f:MSG_EDGE
    lda #WINDOW_BORDER
    sta msg_x
    sep #$20
.a8
    lda f:MSG_FACE_SIDE
    cmp #1
    bne not_left
    rep #$20
.a16
    lda #WINDOW_BORDER + MSG_FACE_TEXT_X
    sta msg_x
    sep #$20
.a8
    bra indent
not_left:
    cmp #2
    bne indent
    rep #$20
.a16
    lda #WINDOW_BORDER + MSG_FACE_RIGHT_X + 1
    sta f:MSG_EDGE
    sep #$20
.a8
indent:
    lda pick_active
    cmp #PICK_CHOICE
    bne done
    rep #$20
.a16
    lda msg_x
    clc
    adc #CHOICE_INDENT
    sta msg_x
    sep #$20
.a8
done:
    rtl
.endproc

; --- a face that travels in the `.msu` ----------------------------------------
;
; In a cartridge that needs the MSU-1 the packing may send a face there, and
; then its pointer is `MSU_SPILL_BANK` and its unit: see decompress.s. It is
; read whole, **once a box changes face**, into WRAM, and everything here takes
; it from there; a seek a line would cost Mednafen a frame or two each. The
; ones a battle may show are never sent: `message_faces` in rm2k-snes-mapdata.
;
; **It is kept in the text layer's RAM**, over what each cell's pair is: only a
; screen uses it, past `SW_HOLD`, what the `ShowWindow` windows keep there, and
; a box is only composed on the map. A `.res` of its own did not fit in Vampires
; Dawn's far RAM (2026-12-24). Which face it is goes there too, in the word
; every screen writes as it opens, `tl_reset`: where its tilemap goes, which is
; no face's place. **What a screen left to typeset stops** when a face is read,
; as when the `ShowWindow` windows take the layer: `wait_vblank` goes on with it
; on the map, and would write its pairs over the face.
.ifdef FACES_IN_MSU
FACE_HOLD = $7E0000 | TL_PAIR
.assert MESSAGE_FACE_BYTES <= TL_ROWS * TL_COLS * 2, error, "a face does not fit in the text layer's pairs"
.assert TL_PAIR >= TL_CUR + TEXT_BUF_BYTES, error, "the face held is over the windows' held line"
FACE_HELD = $7E0000 | TL_MAP_VRAM ; which face is in `FACE_HOLD`; past the last, none
.assert MESSAGE_FACES <= SLOT_MAP && MESSAGE_FACES <= TL_HI_MAP, error, "the place of a screen's tilemap would be a face's"
.pushseg
.segment "LOOSE_message_face_msu"
; `temp`, the pointer of `MSG_FACE` in the `.msu`, turned into where the face
; is in WRAM, read there if it is not the one held. A8 in and out; keeps X
; and Y.
.proc face_from_msu
.a8
.i16
    rep #$20
.a16
    lda f:MSG_FACE
    cmp f:FACE_HELD
    beq held
    sta f:FACE_HELD
    lda temp
    sta f:A1T0L
    lda #MESSAGE_FACE_BYTES
    sta f:DAS0L
    lda #.loword(FACE_HOLD)
    sta f:WMADDL
    sep #$20
.a8
    lda #0
    sta f:tl_on                 ; what a screen left to typeset
    sta f:WMADDH                ; $7E
    sta f:DMAP0                 ; one register, one byte at a time
    lda temp + 2
    sta f:A1B0
    lda #<WMDATA
    sta f:BBAD0
    jsl f:msu_dma0_far          ; seeks, and points the channel at the port
    lda #$01
    sta f:MDMAEN
    rep #$20
.a16
held:
    lda #.loword(FACE_HOLD)
    sta temp
    sep #$20
.a8
    lda #^FACE_HOLD
    sta temp + 2
    rtl
.endproc
.popseg
.endif

; The face's long pointer into `temp`, from `MSG_FACE`: in ROM, or in WRAM if
; it travels in the `.msu`. A8 in and out; X is used.
.proc face_pointer
.a8
.i16
    rep #$20
.a16
    lda f:MSG_FACE
    sta temp
    asl a
    clc
    adc temp                    ; times three: a long pointer each
    tax
    lda f:message_face_ptr, x
    sta temp
    sep #$20
.a8
    lda f:message_face_ptr + 2, x
    sta temp + 2
.ifdef FACES_IN_MSU
    cmp #MSU_SPILL_BANK
    bne in_rom
    jsl f:face_from_msu
in_rom:
.endif
    rts
.endproc

; The face's first column in the text area for side A —1 left, 2 right—,
; in A8.
.proc face_column
.a8
.i16
    cmp #2
    beq right
    lda #MSG_FACE_COL_LEFT
    rts
right:
    lda #MSG_FACE_COL_RIGHT
    rts
.endproc

; After `prime_line`, from it: the face's tiles of the two cell rows of the
; line being composed, into `text_buf` over the background, by the same DMA
; from ROM through WRAM's port —or an `mvn` for one read from the `.msu`—. Line L is text rows 2L and 2L + 1; the face
; takes rows `MSG_FACE_ROW` to `MSG_FACE_ROW + 5`, so a line carries none,
; one or two of its six rows, each `FACE_ROW_BYTES` contiguous in ROM.
.proc msg_face_prime
.a8
.i16
.if ::MESSAGE_FACES > 0
    lda f:MSG_FACE_SIDE
    bne has
    rtl
has:
    ; The choice's highlighted line first: the face goes over the bar, as
    ; RM2k's `Window::Draw` puts the contents over the cursor.
    lda pick_active
    cmp #PICK_CHOICE
    bne no_bar
    lda pick_sel
    clc
    adc f:pick_first            ; under a question, past its lines
    cmp msg_line
    bne no_bar
    jsr bar_compose
no_bar:
.if ::MESSAGE_FRAMES > 0 && ::MESSAGE_FACES > 0
    lda f:MSG_FACE_DRAW
    beq done                    ; a blank one: the bar alone
.endif
    ; A box that changes the face of a window kept up blanks its lines with
    ; no face: the new one goes up whole once they are, see
    ; `face_swap_begin`. The bar, which does not reach the face's cells,
    ; goes in as always.
    lda f:MSG_FACE_PENDING
    cmp #FACE_SWAP
    beq done
    jsr face_pointer            ; `temp` is the face
    ; The face row of the line's first cell row, 2L - MSG_FACE_ROW, signed:
    ; below zero the first row is above the face, and only the second may
    ; be its.
    lda msg_line
    asl a
    sec
    sbc #MSG_FACE_ROW
    sta f:MSG_FACE_STEP
    ldx #0                      ; which of the line's two rows
each:
    lda f:MSG_FACE_STEP
    bmi next
    cmp #6
    bcs done
    jsr face_row_dma
next:
    lda f:MSG_FACE_STEP
    inc a
    sta f:MSG_FACE_STEP
    inx
    cpx #2
    bcc each
done:
.endif
    rtl
.endproc

; --- the choice's bar with a face ---------------------------------------------
;
; `Window_Message::UpdateCursorRect` takes the face's 72 pixels
; —`MSG_FACE_TEXT_X`— off the bar, and with the face on the left starts it
; that much further in, where the options' text starts. Until 2026-11-02
; the bar was the one without a face and ran behind it: see
; `tasks/a-choices-cursor-runs-behind-the-face.md` in the-advocate-work.
;
; The converter draws only the bar without a face, and the fullest
; cartridges have no room for two more of each System's, 19 KB each: on
; 2026-11-02 A Blurred Line's release and Vampires Dawn had no free bank
; left —`just space`—. So the bar
; with a face is **cut out of `window_bar_bare`**, the bar without a face
; over nothing, and laid over the line's background through its own
; transparency, which is what the converter's drawing over the window
; does. The recipe, which `the_bar_with_a_face_is_the_bar_without_one_recut`
; in rm2k-snes-screens checks against the bar drawn whole, over a System
; of noise:
;
; * with the face on the right the bar is the same from x 2, and 72
;   shorter, so its cells 0 to 18 are the whole bar's, its last, 20, is
;   the whole bar's last, 29 —the right edge, at the same place in the
;   cell—, and cell 19 is six pixels of the middle and two of the edge:
;   the middle repeats every 16 pixels from the bar's start and 72 is four
;   and a half of those, so the six are cell 27's and the two cell 28's;
; * with it on the left the bar is the one on the right moved nine cells.
BAR_FACE_SHIFT = MSG_FACE_TEXT_X / 8
BAR_FACE_CELLS = WINDOW_TEXT_COLS - BAR_FACE_SHIFT
.assert MSG_FACE_TEXT_X = 72 && WINDOW_TEXT_COLS = 30, error, "the bar with a face is cut for a face 72 wide and a text area of 30 cells"

; A cartridge whose game names no face never draws one, and carries none
; of this.
.if ::MESSAGE_FACES > 0

; From `msg_face_prime`, with the line primed with its background —
; `msg_bar_source` asked for it—: the bar, into `text_buf`. It is some
; 33,000 cycles by the count of its loops, about half a frame, and it runs
; once a line is highlighted: when the choice opens and when the cursor
; moves. A8 in and out; X and Y are used.
.proc bar_compose
.a8
.i16
    phb
    win_bank window_bar_bare, WS_BAR_BARE
    pha
    plb                         ; reads go to the bar's bank: `a:`, below
    rep #$20
.a16
    win_lo window_bar_bare, WS_BAR_BARE
    pha                         ; the bar's first byte
    lda #0
    pha                         ; the first cell, 0 or `BAR_FACE_SHIFT`, in bytes
    lda f:MSG_FACE_SIDE
    and #$00FF
    cmp #1
    bne right
    lda #(BAR_FACE_SHIFT * 32)
    sta 1, s
right:
    ldx #0                      ; which of the line's two cell rows
row:
    phx                         ; the row, in bytes: 1,s; the first cell 3,s; the bar 5,s
    ; Cells 0 to 18, the whole bar's.
    lda 1, s
    clc
    adc 5, s
    tay
    lda 1, s
    clc
    adc 3, s
    tax                         ; the row's first destination cell
    lda #(BAR_FACE_CELLS - 2)
    jsr bar_cells
    ; Cell 19: cell 27's six pixels and cell 28's two.
    lda 1, s
    clc
    adc 5, s
    clc
    adc #((BAR_FACE_CELLS - 2 + BAR_FACE_SHIFT - 1) * 32)
    tay
    jsr bar_mixed
    ; Cell 20: the whole bar's last.
    lda 1, s
    clc
    adc 5, s
    clc
    adc #((WINDOW_TEXT_COLS - 1) * 32)
    tay
    lda #1
    jsr bar_cells
    plx
    txa
    clc
    adc #TEXT_BUF_ROW
    tax
    cpx #(TEXT_BUF_ROW * 2)
    bcc row
    pla
    pla
    sep #$20
.a8
    plb
    rts
.endproc

; A cells of the bar, from Y in the data bank, laid over `text_buf` from X
; through their transparency: where none of a pixel's four bits is set the
; background stays. A16; X and Y come back past the cells.
.proc bar_cells
.a16
.i16
    pha                         ; cells left: 5,s
    pha                         ; rows left: 3,s
    pha                         ; the mask: 1,s
cell:
    lda #8
    sta 3, s
pixels:
    ; The mask: a pixel is the bar's where any of its four bits is.
    lda a:0, y
    ora a:16, y
    sta 1, s
    xba
    ora 1, s
    eor #$FFFF
    sta 1, s
    lda f:text_buf, x
    and 1, s
    ora a:0, y
    sta f:text_buf, x
    lda f:text_buf + 16, x
    and 1, s
    ora a:16, y
    sta f:text_buf + 16, x
    iny
    iny
    inx
    inx
    lda 3, s
    dec a
    sta 3, s
    bne pixels
    tya
    clc
    adc #16
    tay
    txa
    clc
    adc #16
    tax
    lda 5, s
    dec a
    sta 5, s
    bne cell
    pla
    pla
    pla
    rts
.endproc

; `bar_cells` for the one cell made of two: the six left pixels of the
; cell at Y and the two right ones of the next. A16; X comes back past the
; cell, Y is used.
.proc bar_mixed
.a16
.i16
    lda #8
    pha                         ; rows left: 7,s
    pha                         ; planes 0 and 1: 5,s
    pha                         ; planes 2 and 3: 3,s
    pha                         ; the mask: 1,s
pixels:
    lda a:0, y
    and #$FCFC                  ; pixel 0 is a byte's top bit
    sta 5, s
    lda a:32, y
    and #$0303
    ora 5, s
    sta 5, s
    lda a:16, y
    and #$FCFC
    sta 3, s
    lda a:48, y
    and #$0303
    ora 3, s
    sta 3, s
    ora 5, s
    sta 1, s
    xba
    ora 1, s
    eor #$FFFF
    sta 1, s
    lda f:text_buf, x
    and 1, s
    ora 5, s
    sta f:text_buf, x
    lda f:text_buf + 16, x
    and 1, s
    ora 3, s
    sta f:text_buf + 16, x
    iny
    iny
    inx
    inx
    lda 7, s
    dec a
    sta 7, s
    bne pixels
    txa
    clc
    adc #16
    tax
    pla
    pla
    pla
    pla
    rts
.endproc
.endif

; One row of the face —`MSG_FACE_STEP`, 0 to 5— into row X (0 or 1) of
; `text_buf`, from the face at `temp`. Keeps X.
.proc face_row_dma
.a8
.i16
    ; The destination: the buffer's row, thirty tiles each, plus the face's
    ; first column, 32 bytes a tile.
    lda f:MSG_FACE_DRAW
    jsr face_column
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times 32
    clc
    adc #.loword(text_buf)
    cpx #0
    beq first_row
    clc
    adc #TEXT_BUF_ROW
first_row:
.ifdef FACES_IN_MSU
    tay                         ; for a face in WRAM, below
.endif
    sta WMADDL
    sep #$20
.a8
    stz WMADDH                  ; the buffer lives in WRAM bank 0
    ; The source: the face's tiles plus the row's bytes. A face is one
    ; block, whole in its bank, so the sum does not leave it.
    lda f:MSG_FACE_STEP
    sta WRMPYA
    lda #FACE_ROW_BYTES
    sta WRMPYB                  ; starts: the product takes eight cycles
    lda temp + 2
.ifdef FACES_IN_MSU
    cmp #^FACE_HOLD
    beq from_wram
.endif
    sta A1B0
    lda #$00                    ; one register, one byte at a time
    sta DMAP0
    lda #<WMDATA
    sta BBAD0
    rep #$20
.a16
    lda RDMPYL
    clc
    adc temp
    sta A1T0L
    lda #FACE_ROW_BYTES
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rts
.ifdef FACES_IN_MSU
    ; One read from the `.msu`: no DMA goes from WRAM to WRAM.
from_wram:
    rep #$20
.a16
    lda RDMPYL
    clc
    adc temp
    phx
    tax
    lda #FACE_ROW_BYTES - 1
    phb
    mvn #^FACE_HOLD, #$7E       ; `text_buf`, in the first 8 KB
    plb
    plx
    sep #$20
.a8
    rts
.endif
.endproc

; In the vblank, from `flush_video`, once per line uploaded, when a box
; asked for it on opening: the side that was back to palette 0, the side
; that is to palette 1, and the palette's HDMA channel —one of the three per
; vblank, `MSG_FACE_PENDING` counting down from `FACE_STEPS`—. A box
; uploads its four lines in four vblanks, with the window hidden, so the
; three are done before it shows. **One side per vblank on purpose**: the
; line's 1920-byte DMA is already in it, and the 72 words of both sides on
; top of it ran past the vblank's end on the meadow, where the second side
; was lost and the face came out in the text's colours (2026-10-15). A side
; is some five lines —see `face_cells`—, and `upload_line` starts a line
; whose vblank writes one only while both fit, `LINE_LATEST_FACE`.
;
; **The table's colours are not composed here**: that was some ten lines,
; after the line's 1920 bytes, and they ran past the vblank. They are
; WRAM, which the CPU may write while the screen is drawn, but not while
; the HDMA reads them: so between the vblank that sets the side and the
; one that turns the channel's table on, `FACE_FILL` asks `msg_face_fill`
; for them, on the main loop's next tick. No frame between those two
; vblanks has a window up —`msg_open` is 0 while a box's lines go up—, so
; channel 5 is off then; or, if the box took the window its previous one
; left up —`msg_keep`, in message_place.s—, it draws the same face on the
; same side, and the table is written with the colours it already holds;
; another face there takes the steps of `face_swap_begin` instead.
; Not at the box's opening, `msg_face_begin`: a page
; opens its next box on the tick its previous one closed, and that frame
; is still drawn with the previous box and its face's colours.
.proc msg_face_vblank
.a8
.i16
    ; A line that went up whole takes the cells typed in it: see `typed_up`
    ; in message_pace.s.
    lda #0
    sta f:MSG_TYPED
    jsr gold_vblank             ; a row of the inn's gold window: gold_window.s
    lda f:MSG_FACE_PENDING
    beq done
    cmp #3
    beq clear_old
    cmp #2
    beq set_new
    cmp #FACE_FILL
    beq done                    ; the colours are not composed yet: the next line
    cmp #FACE_SWAP
    beq swap_line
    bcs done                    ; a swap's later steps are `msg_face_put`'s
    ; The last step: the channel, if there is a face, and its bit.
    lda f:MSG_FACE_DRAW
    beq off
    jsr face_channel
    lda #$20                    ; channel 5
    sta f:MSG_FACE_HDMA
    bra last
off:
    lda #0
    sta f:MSG_FACE_HDMA
last:
    lda #0
    sta f:MSG_FACE_PENDING
done:
    rtl
clear_old:
    ; The side that was, if another or none is coming: back to palette 0.
    jsr face_clears
    bcc cleared
    ldy #0                      ; FACE_CLEAR_BUF
    jsr face_cells
    lda #0
    sta f:MSG_FACE_SHOWN
cleared:
    lda #2
    sta f:MSG_FACE_PENDING
    rtl
set_new:
    ; The side that is, if the cells do not say it yet: palette 1.
    jsr face_sets
    bcc set
    ldy #FACE_CELLS_BYTES       ; FACE_SET_BUF
    jsr face_cells
    lda f:MSG_FACE_DRAW
    sta f:MSG_FACE_SHOWN
set:
    ; And the colours, out of the vblank, if there is a face.
    lda f:MSG_FACE_DRAW
    beq no_face
    lda #FACE_FILL
    bra pending
no_face:
    lda #1
pending:
    sta f:MSG_FACE_PENDING
    rtl
swap_line:
    ; A face that changes in a window kept up: the old side's rows of the
    ; line just blanked, back to palette 0, in the same vblank as the line,
    ; so the frame after shows that line blank and the others as they were.
    lda f:MSG_FACE_SHOWN
    beq swap_cleared
    jsr face_rows_clear
swap_cleared:
    lda msg_line                ; `message_tick` has moved past the line up
    cmp #WINDOW_TEXT_LINES
    bcc swap_more
    ; The four are blank, and no cell says palette 1: the channel's colours
    ; can be composed for the new face with the old one's still on, which
    ; nothing on the window's lines shows now.
    lda #0
    sta f:MSG_FACE_SHOWN
    lda f:MSG_FACE_DRAW
    beq swap_none
    lda #FACE_SWAP_FILL
    sta f:MSG_FACE_PENDING
    rtl
swap_none:
    sta f:MSG_FACE_HDMA         ; no face: the channel goes off with the window's
    sta f:MSG_FACE_PENDING
swap_more:
    rtl
.endproc

; The face's rows of the line just uploaded —`msg_line` less one—, of the
; side `MSG_FACE_SHOWN`, from the clearing buffer: both planes, a DMA of six
; words each. A line carries one or two of the face's six rows, so this is
; two to four DMAs, fewer than a side's twelve: `LINE_LATEST_FACE` covers
; it. In the vblank. Uses `temp`; X and Y are used.
.proc face_rows_clear
.a8
.i16
    ; The face's row of the line's first cell row, signed, as
    ; `msg_face_prime` counts it.
    lda msg_line
    dec a
    asl a
    sec
    sbc #MSG_FACE_ROW
    sta f:MSG_FACE_STEP
    lda f:MSG_FACE_SHOWN
    jsr face_column
    rep #$20
.a16
    and #$00FF
    clc
    adc #FACE_CELL0
    sta temp
    lda f:MSG_SC
    and #$00FF
    xba
    clc
    adc temp
    sta temp                    ; the side's first cell in VRAM, first plane
    sep #$20
.a8
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #^FACE_CLEAR_BUF
    sta A1B0
    ldx #2                      ; the line's two cell rows
row:
    lda f:MSG_FACE_STEP
    bmi next                    ; above the face
    cmp #6
    bcs done                    ; below it
    jsr face_row_cells
next:
    lda f:MSG_FACE_STEP
    inc a
    sta f:MSG_FACE_STEP
    dex
    bne row
done:
    rts
.endproc

; Row A of the face, 0 to 5, from the clearing buffer to the side at `temp`,
; in both planes. A8 in and out; keeps X and Y.
.proc face_row_cells
.a8
.i16
    rep #$20
.a16
    and #$00FF
    pha
    asl a
    adc 1, s
    asl a
    asl a                       ; twelve bytes a row in the buffer
    adc #.loword(FACE_CLEAR_BUF)
    sta f:MSG_FACE_DST
    pla
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 words a row in the tilemap
    adc temp
    sta f:MSG_FACE_CELL
    jsr one
    lda f:MSG_FACE_DST
    clc
    adc #6 * 12                 ; the second plane's rows, after the first's
    sta f:MSG_FACE_DST
    lda f:MSG_FACE_CELL
    clc
    adc #TEXT_WINDOW_ROWS * 32
    sta f:MSG_FACE_CELL
    jsr one
    sep #$20
.a8
    rts
.a16
one:
    lda f:MSG_FACE_DST
    sta A1T0L
    lda f:MSG_FACE_CELL
    sta VMADDL
    lda #12
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    rts
.endproc

; Whether the clearing step writes the side that was —another side or none
; is coming—: carry set if so. A8; keeps X and Y.
.proc face_clears
.a8
.i16
    lda f:MSG_FACE_SHOWN
    beq no
    cmp f:MSG_FACE_DRAW
    beq no
    sec
    rts
no:
    clc
    rts
.endproc

; Whether the setting step writes the side that is —there is a face and the
; cells do not say it yet—: carry set if so. A8; keeps X and Y.
.proc face_sets
.a8
.i16
    lda f:MSG_FACE_DRAW
    beq no
    cmp f:MSG_FACE_SHOWN
    beq no
    sec
    rts
no:
    clc
    rts
.endproc

; From `upload_line`, before it starts a line: whether the face's step in
; this line's vblank writes a side's cells, some five lines after the
; line's 1920 bytes —carry set— and so needs `LINE_LATEST_FACE`. A16 in
; and out; keeps X and Y.
.proc msg_face_writes
.a16
.i16
    sep #$20
.a8
    lda f:MSG_FACE_PENDING
    cmp #3
    beq clearing
    cmp #2
    beq setting
    cmp #FACE_SWAP
    beq swapping
    clc
    bra out
swapping:
    lda f:MSG_FACE_SHOWN
    cmp #1                      ; a side to clear rows of
    bra out
clearing:
    jsr face_clears
    bra out
setting:
    jsr face_sets
out:
    rep #$20                    ; keeps the carry
.a16
    rtl
.endproc

; Every tick, from `msg_pace_tick`, out of the vblank: the colours of the
; face's channel, when the vblank that set the side asked for them
; —`FACE_FILL`, see `msg_face_vblank`—. A8; keeps X and Y.
.proc msg_face_fill
.a8
.i16
    lda f:MSG_FACE_PENDING
    cmp #FACE_FILL
    beq fill
    cmp #FACE_SWAP_FILL
    bne done
fill:
    phx
    phy
    jsr face_table
    ply
    plx
    lda f:MSG_FACE_PENDING
    sec
    sbc #$80                    ; the channel, on the next line's vblank, or
    sta f:MSG_FACE_PENDING      ; on a swap's next: `msg_face_put`
done:
    rts
.endproc

.if ::MESSAGE_FACES > 0
; A box takes the window the one before it left up, and draws another face,
; the same on the other side, or none, or one after none: from `msg_keep`,
; in message_place.s, at the end of `msg_face_begin`. RM2k's
; `InsertNewPage` clears the window and draws the new face at once; here
; the window's lines go up one a vblank, the face's colours are channel
; 5's, written on the window's lines from a table the HDMA reads while it
; draws, and the face's side is palette 1 in 36 cells of the tilemap, so
; drawn as a box that opens draws it —its rows with each line, its cells and
; colours a step a vblank— the old face showed for three or four frames in
; the new one's colours and the new in the old's. So, in this order, none
; of it seen half done:
;
; * the four lines are blanked **with no face**, and in each one's vblank
;   the rows of the old side that line carries go back to palette 0: the
;   old face goes with the text, a line at a time, as the text of a box
;   kept with the same face goes, and never shows in other colours;
; * with no cell left in palette 1, the main loop composes the new face's
;   colours in the channel's table, which the old one's still in use reads
;   on lines where nothing shows them;
; * a vblank points the channel at them, if there was none;
; * and the next puts up at once its 36 tiles, straight from the ROM into
;   the text area's, and its side's cells in palette 1: `msg_face_put`.
;
; And then it is typed, as any box. Without a new face the old one's lines
; go and the channel goes off with the last. A8; keeps X and Y.
.proc face_swap_begin
.a8
.i16
    lda #FACE_SWAP
    sta f:MSG_FACE_PENDING
    ; The clearing buffer, which `msg_face_begin` composes only for another
    ; side or none: the same side with another face clears it too.
    lda f:MSG_FACE_SHOWN
    beq done
    cmp f:MSG_FACE_DRAW
    bne done
    phx
    phy
    rep #$20
.a16
    lda #0
    sta f:MSG_FACE_BITS
    sep #$20
.a8
    ldy #0                      ; FACE_CLEAR_BUF
    lda f:MSG_FACE_SHOWN
    jsr face_cells_fill
.if ::MESSAGE_FRAMES > 0
    jsl f:beside_under_face
.endif
    ply
    plx
done:
    rts
.endproc
.endif

; From `flush_video`, in the vblank in which a box whose lines are all up
; would open: the steps of a face that changes in a window kept up that go
; after its lines —see `face_swap_begin`—, the carry set while the box has
; to wait for them, and on the vblank of the last, so the window's tables
; are built on the next. A8.
.proc msg_face_put
.a8
.i16
.if ::MESSAGE_FACES > 0
    lda f:MSG_FACE_PENDING
    cmp #FACE_SWAP_FILL
    beq wait                    ; the main loop has not composed the colours
    cmp #FACE_SWAP_CHANNEL
    beq channel
    cmp #FACE_SWAP_PUT
    beq put
.endif
    clc
    rtl
.if ::MESSAGE_FACES > 0
wait:
    sec
    rtl
channel:
    ; Only in the vblank: the band's channel 5, if it shares it, is set
    ; after this one in the same vblank —`band_with_window`—, and only there.
    bit HVBJOY
    bpl wait
    jsr face_channel
    lda #$20                    ; channel 5
    sta f:MSG_FACE_HDMA
    lda #FACE_SWAP_PUT
    sta f:MSG_FACE_PENDING
    sec
    rtl
put:
    ; Some fourteen lines: 1152 bytes of tiles and the side's twelve DMAs.
    ; Late, it waits for the next vblank, and from `WAIT_CEILING` of them
    ; on it goes in forced blank, as a line does: see `flush_video`.
    jsl f:vblank_line
.a16
    cmp #FACE_PUT_LATEST + 1
    sep #$20
.a8
    bcc fits
    inc msg_waited
    bne counted
    dec msg_waited              ; it does not wrap
counted:
    lda msg_waited
    cmp #WAIT_CEILING
    bcc wait
    lda #$80
    sta INIDISP
    sta vb_forced               ; `ceiling_off` takes it back, past the window's
.ifdef VBLANK_PROBE
    jsl f:vblank_forced_from
.endif
fits:
    stz msg_waited
    jsr face_tiles_up
    ldy #FACE_CELLS_BYTES       ; FACE_SET_BUF
    lda f:MSG_FACE_DRAW
    sta f:MSG_FACE_SHOWN
    jsr face_cells
    lda #0
    sta f:MSG_FACE_PENDING
    VBLANK_WROTE 8
    sec                         ; the window's tables on the next vblank
    rtl
.endif
.endproc

.if ::MESSAGE_FACES > 0
; The last line `msg_face_put` may start the face on: its 1152 bytes, at
; eight master cycles a byte, are some seven lines, and the side's cells
; five in bsnes —`LINE_LATEST_FACE`—. Measured on the test game's
; `face-sides`, whose boxes come in a row, with `test_face_sides.py`'s
; stalls: started on line 244, the side ended on 259 in snes9x and bsnes
; (2026-12-10), so fifteen lines and one of margin; and `MARGIN`'s three of
; the test game's vblank tests.
FACE_PUT_LATEST = 261 - 3 - 15 - 1

; In the vblank: the face's 36 tiles, straight from the ROM into the text
; area's, at its side's columns. Text row R starts at tile `30 * R` of the
; text area —a line is two rows of thirty—, and the face's six rows are
; one after the other in the ROM, so six DMAs of a row each, the source
; advancing on its own. Uses `temp`; X and Y are used.
.proc face_tiles_up
.a8
.i16
    jsr face_pointer            ; `temp` is the face; X is used
    lda temp + 2
    sta A1B0
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda f:MSG_FACE_DRAW
    jsr face_column
    rep #$20
.a16
    and #$00FF
    clc
    adc #WINDOW_TEXT_BASE + MSG_FACE_ROW * WINDOW_TEXT_COLS
    asl a
    asl a
    asl a
    asl a                       ; sixteen words a tile
    ldx map_ofs
    clc
    adc f:map_table + M_VRAM_WINDOW, x
    sta f:MSG_FACE_CELL         ; the face's first row in VRAM
    lda temp
    sta A1T0L
    ldy #6
row:
    lda f:MSG_FACE_CELL
    sta VMADDL
    clc
    adc #WINDOW_TEXT_COLS * 16
    sta f:MSG_FACE_CELL
    lda #FACE_ROW_BYTES
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    dey
    bne row
    sep #$20
.a8
    rts
.endproc
.endif

; The 36 cells of side A —1 left, 2 right— of the window's tilemap, both
; planes, from the ROM's cells with `MSG_FACE_BITS` in, into the buffers
; at Y —0 the clearing one, `FACE_CELLS_BYTES` the setting one—: six rows
; of six words each, the second plane's after the first's. Out of the
; vblank, when a box opens —`msg_face_begin`—: it is some twenty lines of
; CPU, which in the vblank, after a line's 1920-byte DMA, ran past its end. snes9x takes a write that late and Mesen and the
; console do not: the last cells of a face's side kept palette 1, a brown
; L at the window's lower right on Zounds' ship (2026-11-17, see
; `tasks/a-message-and-the-choice-after-it-share-a-box-in-rm2k.md` in the
; tasks repository).
.proc face_cells_fill
.a8
.i16
    pha                         ; the side
    rep #$20
.a16
    tya
    sta f:MSG_FACE_DST
    sep #$20
.a8
    pla
    jsr face_column
    rep #$20
.a16
    and #$00FF
    clc
    adc #FACE_CELL0
    sta f:MSG_FACE_CELL         ; the cell, in words from the tilemap's start
    lda f:MSG_CELLS_PTR
    sta temp
    sep #$20
.a8
    lda f:MSG_CELLS_PTR + 2
    sta temp + 2
    ldx #0                      ; the row, 0 to 11 across both planes
row:
    rep #$20
.a16
    lda f:MSG_FACE_CELL
    asl a
    tay                         ; the cell's bytes in the ROM's cells
    sep #$20
.a8
    lda #6
    sta f:MSG_FACE_STEP
cell:
    rep #$20
.a16
    lda [temp], y
    and #.loword(~(FACE_PALETTE_BIT * 7))
    ora f:MSG_FACE_BITS
    phx
    pha
    lda f:MSG_FACE_DST
    tax
    pla
    sta f:FACE_CLEAR_BUF, x
    inx
    inx
    txa
    sta f:MSG_FACE_DST
    plx
    iny
    iny
    sep #$20
.a8
    lda f:MSG_FACE_STEP
    dec a
    sta f:MSG_FACE_STEP
    bne cell
    jsr face_next_row
    inx
    cpx #12
    bcc row
    rts
.endproc

; The face's cell `MSG_FACE_CELL` to the next row's: 32 words on, or over to
; the second plane after the sixth, with X the row just done.
.proc face_next_row
.a8
.i16
    rep #$20
.a16
    lda f:MSG_FACE_CELL
    clc
    adc #32
    cpx #5
    bne same_plane
    adc #FACE_PLANE_STEP - 1    ; `cpx` left the carry set on the match: it adds the one
same_plane:
    sta f:MSG_FACE_CELL
    sep #$20
.a8
    rts
.endproc

; In the vblank: the 36 cells of side A, both planes, from the buffer at Y
; —as `face_cells_fill`'s— where it left them. Twelve DMAs of six words,
; set up once: the source advances on its own past each row's twelve bytes,
; so a row only names its VRAM address and its size again, from the direct
; page. Four lines in snes9x, five in bsnes; until 2026-12-08 each row
; recomputed both from far RAM, nine lines in Mesen2, and a
; line that went up late lost the side's last rows past the vblank: see
; `LINE_LATEST_FACE` in messages.s. Uses `temp`; X and Y are used.
.proc face_cells
.a8
.i16
    pha                         ; the side
    rep #$20
.a16
    tya
    clc
    adc #.loword(FACE_CLEAR_BUF)
    sta A1T0L
    sep #$20
.a8
    pla
    jsr face_column
    rep #$20
.a16
    and #$00FF
    clc
    adc #FACE_CELL0
    sta temp                    ; the cell, in words from the tilemap's start
    lda f:MSG_SC
    and #$00FF
    xba                         ; the tilemap's word address: its high byte
    clc
    adc temp
    sta temp                    ; and in VRAM
    sep #$20
.a8
    lda #$80
    sta VMAIN                   ; a word at a time
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #^FACE_CLEAR_BUF
    sta A1B0
    ldx #12                     ; a row's bytes: each DMA leaves DAS0 at 0
    jsr face_cells_plane
    rep #$20
.a16
    lda temp
    clc
    adc #FACE_PLANE_STEP        ; past the first plane's six rows already
    sta temp
    sep #$20
.a8
    ; and on into the second plane
.endproc
; Six rows of a plane from `temp`, the VRAM word of the first, which it
; leaves past the sixth. A8 in and out; X the row's bytes; Y is used.
.proc face_cells_plane
.a8
.i16
    ldy #6
    rep #$20
.a16
row:
    lda temp
    sta VMADDL
    stx DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda temp
    clc
    adc #32
    sta temp
    dey
    bne row
    sep #$20
.a8
    rts
.endproc

; The HDMA of the face's palette: channel 5 in indirect mode, the table in
; ROM —one per window position, below— and the colours it points at in
; `MSG_FACE_DATA`, filled here for the face and the map as they are now,
; out of the vblank (see `msg_face_vblank`); `face_channel` points the
; channel at them, in it.
; Each line writes four bytes, mode 3 —CGADD twice, CGDATA twice—: one
; colour. The lines before the window write the map's own entry 31, which
; changes nothing; the window's first fifteen write the face's fifteen, one
; a line; one entry holds through the face writing its last colour again;
; the fifteen after the face put the map's back, from `cgram_shadow`,
; tinted as they are on screen, or the big picture's if one is up; and then
; nothing. The table is in ROM and
; not built in RAM because the RAM is what there was not: A Blurred Line's
; release cartridge had 12 bytes of far RAM to spare, and a table with its
; colours inline is 166.
.proc face_table
.a8
.i16
    jsr face_pointer
    rep #$20
.a16
    lda temp
    clc
    adc #FACE_TILES_BYTES
    sta temp                    ; the face's palette
    sep #$20
.a8
.ifdef face_palettes_on
    rep #$20
.a16
    lda map_current
    tax
    lda f:face_palettes, x
    and #7
    asl a
    asl a
    asl a
    asl a
    inc a                       ; the palette's first colour
    ldx #0                      ; the data, in bytes
    ldy #0                      ; the face's colours, two bytes each
    sep #$20
.a8
.else
    ldx #0                      ; the data, in bytes
    ldy #0                      ; the face's colours, two bytes each
    lda #FACE_CGADD
.endif
    sta f:MSG_FACE_STEP
face_each:
    lda f:MSG_FACE_STEP
    sta f:MSG_FACE_DATA, x
    inx
    sta f:MSG_FACE_DATA, x
    inx
    lda [temp], y
    sta f:MSG_FACE_DATA, x
    inx
    iny
    lda [temp], y
    sta f:MSG_FACE_DATA, x
    inx
    iny
    lda f:MSG_FACE_STEP
    inc a
    sta f:MSG_FACE_STEP
    cpy #30
    bcc face_each
    ; The map's back, from the shadow; or, under a big picture, the
    ; picture's as they are on screen, which are where `big_vblank` takes
    ; them. Until 2026-12-23 they were the map's then too, and stayed on
    ; every line but the box's own: Ib's toy box, map 92, with Garry
    ; talking over it.
    lda #<cgram_shadow
    sta temp
    lda #>cgram_shadow
    sta temp + 1
    lda #^cgram_shadow
    sta temp + 2
    .assert .loword(BIG_PAL) >= BIG_CGRAM * 2, error, "the big picture's palette, seen from entry 0, starts in another bank"
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcc from_here
    lda #<(BIG_PAL - BIG_CGRAM * 2)
    sta temp
    lda #>(BIG_PAL - BIG_CGRAM * 2)
    sta temp + 1
    lda #^BIG_PAL
    sta temp + 2
from_here:
.ifdef face_palettes_on
    rep #$20
.a16
    lda f:MSG_FACE_STEP
    and #$00FF
    sec
    sbc #15
    pha
    asl a
    tay                         ; its place in the shadow
    pla
    sep #$20
.a8
.else
    ldy #FACE_SHADOW
    lda #FACE_CGADD
.endif
    sta f:MSG_FACE_STEP
map_each:
    lda f:MSG_FACE_STEP
    sta f:MSG_FACE_DATA, x
    inx
    sta f:MSG_FACE_DATA, x
    inx
    lda [temp], y
    sta f:MSG_FACE_DATA, x
    inx
    iny
    lda [temp], y
    sta f:MSG_FACE_DATA, x
    inx
    iny
    lda f:MSG_FACE_STEP
    inc a
    sta f:MSG_FACE_STEP
.ifdef face_palettes_on
    and #15                     ; past the palette's last
    bne map_each
.else
    cpy #FACE_SHADOW + 30
    bcc map_each
.endif
    rts
.endproc

; In the vblank: channel 5 at the window position's table, over the
; colours `face_table` composed. Some twenty register writes.
.proc face_channel
.a8
.i16
    ; Channel 5 at the position's table. The HDMA reads its address at the
    ; top of each frame; `flush_video` turns the channel on with the
    ; window's.
.ifdef BAND_PICTURES
    ; Not while a band in palette 0 has it: `share_vblank` points it at
    ; `SHARE_TABLE`, which carries the face's lines too —`SHARE_KEY`—, and
    ; gives it back through `share_off`. Pointed at the face's table from a
    ; vblank that ran into the screen —`WAIT_CEILING`'s forced blank—,
    ; `share_vblank` had to point it back in the next one, and a late one
    ; changed `A1T5` and `A1B5` across the line-0 read of the HDMA: on bsnes
    ; channel 5 then read its table from a mix of both addresses, WRAM
    ; nobody wrote, and the band's colours went wrong for a frame (the
    ; storm's stall of 258 lines in the test game's `test_storm.py`).
    lda f:SHARE_CH5
    bne done
.endif
    rep #$20
.a16
    lda f:MSG_PLACE
    and #MSG_WHERE
    asl a
    tax
    lda f:face_tables, x
    sta A1T5L
    sep #$20
.a8
    lda #^face_tables
    sta A1B5
    lda #^MSG_FACE_DATA
    sta DASB5
    lda #$43                    ; indirect; two registers, two writes each
    sta DMAP5
    lda #<CGADD
    sta BBAD5
done:
    rts
.endproc

.ifdef BAND_PICTURES
; `face_channel` from band.s, when a band in palette 0 gives channel 5 back.
.proc face_channel_far
.a8
.i16
    jsr face_channel
    rtl
.endproc
.endif

; The tables, one per window position —top, middle, bottom, as `MSG_WHERE`
; counts them—: a line count, with the repeat bit for the entries that
; write a colour on every line, and where in `MSG_FACE_DATA` the four bytes
; of a line are. An entry's count is seven bits, so the 144 lines above
; the bottom window are two entries, as in `hdma_sc`.
; An entry: its lines, and the four bytes of `MSG_FACE_DATA` it writes
; from, as the line of the face's palette (0 to 14) or of the map's (15 to
; 29). The places are spelled out as the label plus its offset and not as
; constants, because a constant that falls in the pool's area is what
; ABL's `test_wram_reservations.py` forbids.
.macro face_entry count, line
    .byte count
    .word .loword(MSG_FACE_DATA) + (line) * 4
.endmacro
face_table_top:
    face_entry $80 | 15, 0
    face_entry FACE_HOLD_LINES, 14
    face_entry $80 | 15, 15
    .byte 0
face_table_middle:
    face_entry PLACE_MIDDLE, 29
    face_entry $80 | 15, 0
    face_entry FACE_HOLD_LINES, 14
    face_entry $80 | 15, 15
    .byte 0
face_table_bottom:
    face_entry 127, 29
    face_entry PLACE_BOTTOM - 127, 29
    face_entry $80 | 15, 0
    face_entry FACE_HOLD_LINES, 14
    face_entry $80 | 15, 15
    .byte 0
face_tables:
    .word .loword(face_table_top), .loword(face_table_middle), .loword(face_table_bottom)
.assert PLACE_TOP = 0 && PLACE_MIDDLE < 128 && PLACE_BOTTOM - 127 > 0 && PLACE_BOTTOM - 127 < 128, error, "the face's tables do not match the window's positions"
.popseg
