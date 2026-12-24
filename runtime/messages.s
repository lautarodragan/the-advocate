.segment "CODE"

; --- the message window ----------------------------------------------------
; Its tiles and palette are uploaded only once, with the screen off, like
; those of the layer above. They live behind the ones of the layer above, and
; BG2 reaches them with the same base: depending on the layout, the layer
; above has 128 or 256 tiles and the window starts at that index. That is why
; the converter emits two planes of cells, one with each offset added, and
; `stamp_window` picks one.
;
; Its palette is palette **0**, that is the entries below the background, and
; `enter_map_no_events` uploads it together with the screen's backdrop
; color.
.proc load_window
.a8
.i16
    ldx map_ofs
    lda #$80
    sta VMAIN
    rep #$20
.a16
    lda f:map_table + M_VRAM_WINDOW, x
    sta VMADDL
    win_lo window_tiles, WS_TILES
    sta A1T0L
    lda #(WINDOW_TILES * 32)
    sta DAS0L
    sep #$20
.a8
    win_bank window_tiles, WS_TILES
    sta A1B0
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
.if ::MESSAGE_FRAMES > 0
    lda #0
    sta f:WINDOW_SWAP           ; what `window_at_load` asked for goes here
.endif

    ; The window's palette is not uploaded here: it is palette **0**, that is
    ; the entries `enter_map_no_events` already uploaded together with the
    ; backdrop color. It used to float below the lowest layer above in the
    ; ROM and got uploaded on its own; with that, every map's background was
    ; squeezed below it —47 colors— even when they had half of CGRAM free
    ; above.

    ; The window's own tilemap and the HDMA tables, which belong to this map:
    ; the window lives at a VRAM location that depends on the layout.
    jsr stamp_window
    jsr build_hdma
    rts
.endproc

; Writes the window's own tilemap: 320 contiguous cells, a single DMA.
;
; **And 320 more below them**, the same DMA: the window without its frame, for
; `MessageOptions` without the background. The text cells are the same and
; every other one is cell 0, which is BG2's tile 0 —the layer above's, blank
; in every map—. Which of the two shows is only BG2's scroll on the window's
; lines, `MSG_VOFS`: the tilemap is 32x32 and the frame's ten rows left
; twenty-two unused, so taking the background off costs no VRAM write.
;
; Here is the whole difference with what there was before. The window is no
; longer stamped onto the map's tilemap —which scrolls— but onto one of its
; own, 32x32, that it shares with no one. Since it is its own, its ten rows
; of 32 cells are 320 contiguous words: there are no stretches, no wrapping,
; no column 32 to dodge. And since nobody else touches it, this runs **only
; once per map**, from `load_window` and with the screen already off.
;
; Who shows it and where is decided by HDMA; see `build_hdma`.
.proc stamp_window
.a8
.i16
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_VRAM_WINDOW_MAP, x
    ; and on into `stamp_window_at`
.endproc
; The same at VRAM word A16 and not at the map's: a big picture moves the
; window's tilemap out of its layer's way —see big_picture.s—.
.proc stamp_window_at
.a16
.i16
    sta VMADDL
    sep #$20
.a8
    lda #$80
    sta VMAIN
    ldx map_ofs
    ; Which plane: the one that has baked in the index where the window
    ; starts, which is the distance between it and BG2's base —the high
    ; nibble of BG12NBA—. The layouts put it 128 tiles behind or, the one with
    ; a 256-tile layer above, 256: 256 tiles of 4bpp are $1000 words, $10 in
    ; the high byte. See `WINDOW_BASES` in the converter.
    lda f:map_table + M_BG12NBA_VALUE, x
    and #$F0
    sta temp
    lda f:map_table + M_VRAM_WINDOW + 1, x
    sec
    sbc temp
    cmp #$10                    ; the carry survives the `rep` and the `lda`
    rep #$20
.a16
    lda #(TEXT_WINDOW_ROWS * TEXT_WINDOW_COLS * 2 * 2)
    sta DAS0L                   ; both planes: with the frame and without it
    bcs plane_256
    win_lo window_cells, WS_CELLS
    sta A1T0L
    sep #$20
.a8
    win_bank window_cells, WS_CELLS
    bra with_plane
plane_256:
.a16
    win_lo window_cells_256, WS_CELLS_256
    sta A1T0L
    sep #$20
.a8
    win_bank window_cells_256, WS_CELLS_256
with_plane:
    sta A1B0
    ; The plane chosen, for the face's cells, which are rewritten from it
    ; with palette 1 while a face is up: these are the ROM's, palette 0, so
    ; no face is on them now. See message_face.s.
    sta f:MSG_CELLS_PTR + 2
    rep #$20
.a16
    lda A1T0L
    sta f:MSG_CELLS_PTR
    sep #$20
.a8
    lda #0
    sta f:MSG_FACE_SHOWN
    sta f:CHOICE_DRAWN          ; nor an option's line: see message_arrow.s
.if ::MESSAGE_FRAMES > 0
    jsl f:beside_none           ; nor the map's beside a frame: message_beside.s
    lda #0
.endif
.ifdef layer_text_on
    sta f:LAYER_USED            ; nor the layer above: see message_layer.s
    sta f:LAYER_STEP            ; and no line waits for it: the WRAM does not
    sta f:LAYER_ON              ; boot at zero
    sta f:LAYER_OWED
    sta f:LAYER_PRE
    sta f:LAYER_DIRTY
.endif
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
.ifdef SHOW_WINDOW_SLOTS
    jsl f:sw_lost               ; and the windows up, drawn again over it: a
                                ; map, a big picture, a System. show_window.s
.endif
.ifdef BAND_PICTURES
    jsl f:band_lost             ; and the band's rows, made again: band.s
.endif
    rts
.endproc

; Sets up the window's three HDMA tables and programs their channels. Runs
; once per map, together with the rest of the load.
;
; What HDMA achieves, and no amount of stamping achieved: BG2 changes tilemap
; and scroll **mid-frame**. On the window's 80 lines it is the window's own
; tilemap, with the scroll pinned; on the others it is still the map's layer
; above, with the camera. That is why the window does not move even though
; the camera does, and why there is not a single VRAM write while a message is
; on screen.
;
; **Which lines are the window's is not decided here**: it is the position
; `MessageOptions` asked for, and it is decided each time a window opens.
; The tables are written by `msg_hdma_build`, in message_place.s; this only
; says where the window's tilemap is and points the channels at them.
.proc build_hdma
.a8
.i16
    ldx map_ofs
    lda f:map_table + M_VRAM_WINDOW_MAP + 1, x
    sta f:MSG_SC                ; BG2SC carries the address in its high byte

    lda #$00                    ; one register, one write per stretch
    sta DMAP1
    lda #<BG2SC
    sta BBAD1
    ldx #hdma_sc
    stx A1T1L
    stz A1B1                    ; the tables live in bank 0

    lda #$43                    ; two registers, two writes each, which
    sta DMAP2                   ; is what BG2HOFS and BG2VOFS ask for; and
    lda #<BG2HOFS               ; indirect: the table says where the four
    sta BBAD2                   ; bytes are, the camera's or the window's
    ldx #hdma_ofs
    stx A1T2L
    stz A1B2
    stz DASB2                   ; and those live in bank 0 too

    ; And the third channel hides the objects under the window. In RM2k the
    ; message window covers everything —`Priority_Window` is 130 and the
    ; characters go below it—, but here it is BG2 with priority 1, and an
    ; event marked "above" goes in objects with priority 2, which in mode 3
    ; sits *in front* of BG2: it showed through the window. The suite caught
    ; it with the door on map 7 as soon as events drawn with a tile moved to
    ; sprites. The mask is the PPU's window 1, edge to edge, enabled for
    ; objects only on the lines of the message window: one of the `mask_*`
    ; in message_place.s, which `msg_hdma_build` points the channel at,
    ; because it moves with the window.
    lda #$00
    sta DMAP3
    lda #<WOBJSEL
    sta BBAD3
    ; And the same mask for BG1, on channel 6, which only a flattened map
    ; turns on: see `pano_ppu`.
    stz DMAP6
    lda #<W12SEL
    sta BBAD6
    ; The tables last, which may point channels 2, 3 and 6 elsewhere: see
    ; `msg_swap_build`.
    jsl msg_hdma_build
    rts
.endproc

; --- the text composer -----------------------------------------------------
;
; What makes this fit in a 65816. RM2k draws each glyph using its pixels as a
; **mask** over a 16x16 block of the System, and read that way it asks for
; sampling the block pixel by pixel. Measured, that is not needed: each row of
; the glyph takes a single color —the gradient is vertical— and the shadow is
; a flat color. So all the color comes down to twelve bytes, `font_color`,
; plus `FONT_SHADOW`. That is the measurement that made this cheap.
;
; The text area is 30 cells wide by 8 tall and its 240 tiles **are not
; deduplicated**: each cell has its own, fixed, so composing is writing a
; buffer and uploading it. It is done one line at a time —two cell rows, 60
; tiles, 1920 bytes— and uploaded in the next vblank.
;
; A line is primed with the window's background before the text is written
; on it, because glyphs are not drawn on black but on the skin's gradient.
; That is a DMA from ROM to RAM, which normal DMA cannot do: it goes through
; the window WRAM has on bus B, that is WMADD plus $2180.

; How many characters per pass of the loop. The number is **measured**, not
; chosen: composing the `anchored` case's message (`snes-anclada` then) over
; A Blurred Line's map 6, with 5 no frame is lost, with 6 neither, and with 8
; one is lost. It is 5 and not 7 for margin, because a pass costs differently
; on each map —the background streaming, the NPCs, the music— and losing
; frames does not show by looking: what happens is that the hero walks slower
; than in RM2k.
;
; Measured again on 2026-10-03, when the font got variable width and the
; tables went to eight phases, over the same map with the camera scrolling,
; with that message and with one of four full lines —194 letters—: no frame
; is lost up to 18 per pass, and from 20 on they are. The margin is wider
; than it was; the number is left at 5 so that a message appears as fast as
; it always did.
;
; What it costs: the three-line, 51-character message of the `window` case
; (`snes-ventana` then) takes about 15 frames to appear, and one with four
; full lines would take about 36. That is a quarter of a second, which does
; not stand out in RM2k either: there the window opens with an animation.
MSG_CHARS = 5

; Where the text starts inside the window, in pixels. It is `Window`'s
; border, the same `BORDER` as in rm2k-snes/screens/src/layout.rs.
WINDOW_BORDER = 8

; The glyph's row falls two pixels below the cell's edge, and that does not
; depend on the line: all four start at 10, 26, 42 and 58, which modulo 8 are
; all 2. That is why a twelve-row glyph always fits in the same two cell rows
; and the buffer can be two rows tall.
TEXT_OFS_Y = 2

; One byte further in the text block, crossing the bank window.
;
; `msg_ptr` is a long pointer but the composer advanced it with a 16-bit
; `inc`, so on going past $FFFF it went back to $0000 of the **same** bank.
; What follows $FFFF is $0000 of the next one —the packing only lets the text
; block cross between two banks that continue each other—, which is what
; `msg_start` also knows. In LoROM it was $8000.
;
; It is not theoretical and fixing `msg_start` was not enough: `abl`'s text
; block is 56 KB, so it crosses, and **a box whose bytes fall across the
; edge** starts fine and goes on reading garbage. It is the Neon Vipers
; cutscene on map 14: out of the garbage came a line length of 76 characters
; and with it the whole screen turned to garbage, along the path that the cap
; in `message_tick` now cuts off.
.proc msg_ptr_next
.a16
.i16
    inc msg_ptr
    bne ready
    sep #$20
.a8
    inc msg_ptr + 2
    rep #$20
.a16
ready:
    rts
.endproc

; Starts a message: leaves the pointer on its first line and the composer
; running. The window does not appear until it finishes.
;
; **A carries the box's offset within `messages`, in 16 bits**, and it has to
; be added to a long pointer crossing banks: see the loop below and
; `msg_ptr_next`, which is the same arithmetic for advancing one byte at a
; time.
.assert MESSAGES_CAP = 8 * $10000, error, "msg_start multiplies the offset by eight: it is MESSAGES_STEP in engine.rs of rm2k-snes/mapdata"
.proc msg_start
.a16
.i16
    ; The offset is sixteen bits and the text block can be **larger than a
    ; bank**, so the sum can go past $FFFF: the carry goes into the bank.
    ; When it was added sixteen bits at a time and the carry was lost, **every
    ; text box past the first bank read from somewhere else**: the header and
    ; the line lengths came out of anything.
    ;
    ; And the offset counts in steps of eight bytes —`MESSAGES_STEP` in
    ; engine.rs—, so the block reaches 512 KB: the three bits that fall out of
    ; the `asl`s go to `temp`, and each unit of what it gathers is 64 KB, that
    ; is one bank. With `rol` and not with a branch per bit on purpose:
    ; that way the top bit —more than 256 KB, which ABL does not reach and
    ; Vampires Dawn does— runs the same instructions as the bottom one.
    phx
    stz temp
    asl a
    rol temp
    asl a
    rol temp
    asl a
    rol temp
    pha
    lda temp                    ; one bank per 64 KB
    clc
    adc #^messages
    tax
    pla
    clc
    adc #.loword(messages)
    bcc in_bank
    inx                         ; the carry, into the next bank
in_bank:
    sta msg_ptr
    sep #$20
.a8
    txa
    sta msg_ptr + 2
    rep #$20
.a16
    plx
; And from here when `msg_ptr` already points at the box: the level-up
; message's, which `OP_LEVEL_PAGE` composes in RAM. Entered with A16.
at_pointer:
    ; The escape queue starts clean before reading the header: a garbage pause
    ; there would leave the page stuck forever.
    lda #0
    sta f:FAR_MSG_PAUSE         ; `stz` has no long mode
    sep #$20
.a8
    sta f:FAR_MSG_AUTO
    ldy #0
    lda [msg_ptr], y            ; the header: the lines in the bottom three
    sta msg_lines               ; bits, the auto-close in bit 3 and the pauses
                                ; in the top nibble. It is stored whole and
                                ; whoever reads it masks it; one more byte in
                                ; bank 0 is exactly what there is not.
    and #HEADER_AUTOCLOSE
    sta f:FAR_MSG_AUTO
    lda msg_lines
    lsr
    lsr
    lsr
    lsr                         ; how many pauses it carries
    beq no_pause
    ; And how long they last: `PAUSE_FRAMES` each, which is 61 and not 60.
    ; The product is 16 bits because fifteen pauses are 915 frames, so the
    ; hardware does it, as with the tint.
    sta WRMPYA
    lda #PAUSE_FRAMES
    sta WRMPYB                  ; starts: the product takes eight cycles
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    sta f:FAR_MSG_PAUSE
    sep #$20
.a8
no_pause:
    rep #$20
.a16
    jsr msg_ptr_next
    sep #$20
.a8
    stz msg_line
    stz msg_primed
    stz msg_upload
    ; Where the window goes and whether it has a background, **only if none
    ; is open**: a choice whose cursor moves calls here again with the window
    ; on screen, and RM2k does not move a window that is already up.
    lda msg_open
    bne placed
    jsl msg_place
    jsl f:msg_face_begin        ; and which face it draws: see message_face.s
placed:
    lda #1
    sta msg_state
    rts
.endproc
; Its name from outside: `op_level_page` is assembled before this, and ca65
; does not resolve a scope's label ahead of the scope.
msg_start_at = msg_start::at_pointer

; One frame of the composer, from the main loop.
.proc message_tick
.a8
.i16
.if ::MESSAGE_FRAMES > 0
    jsl f:beside_tick           ; the cells beside a frame: message_beside.s
.endif
    jsl f:msg_pace_tick         ; the box's pace: see message_pace.s
    lda msg_state
    cmp #1
    beq working
    rts
working:
    lda msg_upload
    beq no_upload
.ifdef layer_text_on
    jsl f:msg_layer_upload_held ; owed, without the window's background
.endif
    rts                         ; the previous line has not been uploaded yet
no_upload:
    lda msg_primed
    bne composing
    jsl f:choice_skip           ; a choice's lines already up: message_arrow.s
    bcc compose_line
    jmp lines_over
compose_line:

    ; New line: the background is copied into it and its length is read. The
    ; lines the message does not carry are primed and uploaded anyway: VRAM
    ; holds the previous message's text and it has to be covered.
    jsr prime_line
    stz msg_length
    ; No half of a pair waiting: this is the only place it is cleared, and
    ; every line —the first of a box too— comes through here before its
    ; first letter. A pair never crosses the end of a line in a box the
    ; converter wrote, but a broken length —the column cap, below— could
    ; leave one, and the WRAM does not boot at zero. And no digit of a
    ; variable's value either; and the line before ends for the box's pace:
    ; see `msg_line_start`.
    jsl f:msg_line_start
    lda msg_lines
    and #HEADER_LINES           ; the header also carries the escape queue
    sta temp
    lda msg_line
    cmp temp
    bcs void
    ldy #0
    lda [msg_ptr], y
    sta msg_length
    rep #$20
.a16
    jsr msg_ptr_next
    sep #$20
.a8
void:
    stz msg_col
    ; Where the line starts and where it may reach, `msg_x` and `MSG_EDGE`:
    ; the border, or past a face on the left; further in on a choice, as
    ; `Window_Message::InsertNewLine` adds 12 on each option's line, which
    ; leaves room for the bar's edge; and up to the text area's edge, or to
    ; a face on the right. See message_face.s.
    jsl f:msg_face_line
    jsl f:msg_line_rows         ; and whether its band is the window's
    lda #1
    sta msg_primed

composing:
    ; One more than `MSG_CHARS`: the budget is `msg_next`'s, which stops the
    ; loop at the one past it and asks for what was typed then.
    ldx #MSG_CHARS + 1
other:
    lda msg_col
    cmp msg_length
    bcs end_line
    ; The letter, which may be half of a pair: see `msg_letter`, which
    ; `msg_next` asks at the box's pace —see message_pace.s—, stopping the
    ; frame with the carry, or ending the line with V when the last thing
    ; in it was not a letter.
    ; **`MSG_CHARS` counts letters, not bytes**, and so does `msg_length`: a
    ; pair is two passes of this loop, so the text comes out at the same
    ; pace and drawn the same as when each letter was its byte.
    jsl f:msg_next
    bcs paced
    bvs other
    rep #$20
.a16
    and #$00FF
    sta comp_char
    lda msg_x
    sta comp_col                ; where it starts, in pixels inside the window
    sep #$20
.a8
    inc msg_col
    phx
    ; The edge. The byte is consumed anyway —otherwise the pointer would be
    ; out of step and the next line would read from the middle of this one—
    ; but a letter that would paint past the text area is not drawn:
    ; `compose_char` writes into `text_buf` with an offset that comes from
    ; x, and past the edge that lands **outside** the buffer, on top of the
    ; window's HDMA, the OAM image and `vq_n`. See the comment on
    ; `compose_char`, further down. `msg_font_reach` is how far each letter
    ; paints, its shadow included; a space paints nothing and always goes.
    ;
    ; And the check goes here even though the converter never emits a
    ; longer line —it measures them with the same advances—, because a
    ; variable's digits grow on the console, and because **the symptom does
    ; not point at the text**: with `vq_n` overwritten, `vram_drain` uploads
    ; 128-byte blocks to arbitrary VRAM addresses, so a bad line shows up as
    ; the whole screen turned to garbage a few frames later and on another
    ; map. It was a column cap, 39, until the font had variable width.
    rep #$20
.a16
    ldx comp_char
    lda f:msg_font_reach, x
    and #$00FF
    clc
    adc comp_col
    cmp f:MSG_EDGE              ; the text area's edge, or a face's on the right
    sep #$20
.a8
    bcs no_draw
    jsr compose_char
    jsl f:msg_ink_char          ; its colour, or a greyed option's: gold_window.s
no_draw:
    ; And the next one starts where this one's advance says: x is
    ; sixteen bits, so a line that grows past the edge does not wrap around
    ; to the left.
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
    plx
    dex
    bne other
paced:
    rts

end_line:
    ; The line is ready: it goes up in the next vblank and we move on to the
    ; next one. The next one's background is not primed in this same frame on
    ; purpose: the buffer still holds what has to be uploaded.
    jsl f:choice_line_end       ; an option's, kept: message_arrow.s
    bcs more
    lda #1
    sta msg_upload
    stz msg_waited              ; a new line: it has not waited yet
    stz msg_primed
    inc msg_line
    lda msg_line
    cmp #WINDOW_TEXT_LINES
    bcc more
lines_over:
    lda #2
    sta msg_state               ; done: `flush_video` turns on the HDMA
more:
    rts
.endproc

; Copies into the buffer the background of the two cell rows of the current
; line. It is the only way for the glyphs to sit on the skin's gradient and
; not on black, and it goes by DMA from ROM to RAM.
;
; Without a background it is zeros, which is BG2's transparent colour: the
; glyphs and their shadow land on the map.
;
; And a choice's highlighted option is primed with the System's cursor
; under it, which is how RM2k draws it: the cursor first and the text over
; it. See `msg_bar_source`.
.proc prime_line
.a8
.i16
    rep #$20
.a16
    ; The destination: always the start of the buffer.
    lda #.loword(text_buf)
    sta WMADDL
    sep #$20
.a8
    stz WMADDH                  ; the buffer lives in WRAM bank 0
    lda pick_active
    cmp #PICK_CHOICE
    bne no_bar
    lda pick_sel
    clc
    adc pick_first              ; under a question, past its lines
    cmp msg_line
    bne no_bar
    jsl msg_bar_source          ; the source and the size, and A for DMAP0
    bcs no_bar                  ; a face: the background, and the bar after
    bra go
no_bar:
    lda f:MSG_PLACE
    and #MSG_BARE
    beq with_background
    ldx #.loword(zero)
    stx A1T0L
    lda #^zero
    sta A1B0
    ldx #TEXT_BUF_BYTES
    stx DAS0L
    lda #$08                    ; one register, the source fixed
    bra go
with_background:
.if ::WINDOW_BACKDROP_LINES = 1   ; `::`: inside a `.proc`, without it it is not constant
    ; Every line has the same background —a window over one colour, the
    ; project's `[windows.background]`—, so the converter wrote only one
    ; and it goes under all of them.
.if ::WINDOW_SYSTEMS > 1
    rep #$20
.a16
    win_lo window_backdrop, WS_BACKDROP
    sta A1T0L
    sep #$20
.a8
.else
    ldx #.loword(window_backdrop)
    stx A1T0L
.endif
    ldx #TEXT_BUF_BYTES
    stx DAS0L
.else
    rep #$20
.a16
    ; The source: two cell rows per line, 60 tiles of 32 bytes.
    lda msg_line
    and #$00FF
    sta temp
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a                       ; line * 64
    sec
    sbc temp
    sbc temp
    sbc temp
    sbc temp                    ; line * 60, that is the tiles already past
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times 32 bytes each
    clc
    win_adc window_backdrop, WS_BACKDROP
    sta A1T0L
    lda #TEXT_BUF_BYTES
    sta DAS0L
    sep #$20
.a8
.endif
    win_bank window_backdrop, WS_BACKDROP
    sta A1B0
    lda #$00                    ; one register, one byte at a time
go:
    sta DMAP0
    lda #<WMDATA
    sta BBAD0
    lda #$01
    sta MDMAEN
    ; And the face's tiles over it, on the rows it crosses: see message_face.s.
    jsl f:msg_face_prime
    rts
.endproc

; Uploads the composed line to the window's tile bank, and the face's step
; that goes with it. It goes in the vblank, from `flush_video`, and it is
; 1920 bytes in a single DMA.
;
; **Only if it still fits.** A DMA to VRAM that runs past the vblank writes
; nothing from there on, and what the line did not write stays: a hole of
; colour 0 in the window, which shows BG1 through it until the next box
; covers it. The budget in `flush_video` keeps the poses down while a line
; waits, but a step of the ChipSet's animation goes up whatever it says, up
; to 1664 bytes, and the line goes after it: on The Book of Three's lava
; tunnels, map 46, both families stepped in the vblank Fflewddur's box
; opened, and the line ended on line 1 of the next frame —a black block,
; four and a half cells of the window's second line— (2026-10-20). So the
; line looks at the clock, and from `LINE_LATEST` on it waits for the next
; vblank with `msg_upload` still set: `message_tick` does not touch the
; buffer meanwhile, and `flush_video` does not show a box whose last line
; is not up.
;
; Outside bank 0, the tightest: it is reached with `jsl`. What it
; reads with `lda` alone is low RAM, which `flush_video`'s bank sees the
; same.
.pushseg
.segment "FAR3"

; The last line on which the DMA may start: it takes some twelve —1920
; bytes at eight master cycles, 1364 to a line—, the face's step up to
; one more when it writes no side of its cells —one that does has
; `LINE_LATEST_FACE`, below—, and the vblank's last line is 261. Two of margin for what goes
; after it in the same vblank: `msg_arrow`'s cells.
LINE_LATEST = 261 - 12 - 1 - 2
; And in a window without its background, which does more after it in the
; same vblank —the layer above's question and its rows read ahead, the
; tables with the arrow's colours—: fifteen lines with the code around the
; DMA (measured on A Blurred Line's memory in snes9x, 2026-11-15), before
; `VBLANK_WRITES_END`. A framed window keeps the line it always had, and
; its pace.
;
; **Only on its first try.** A line that missed a vblank —`msg_waited`—
; takes the framed window's `LINE_LATEST` on the next, and that vblank
; uploads no pose nor ChipSet step before it (see `flush_video`): what it
; writes after the 1920 bytes asks the clock and waits on its own, so the
; earlier line only kept the box's pace. Without this second chance, on
; The Frozen World's map 6 a pose a frame kept every vblank past line 238
; and the box never opened (2026-11-16); with it, the lines that waited
; went up on the next vblank between lines 237 and 242.
;
; **And not forever**: from `WAIT_CEILING` vblanks missed on, `flush_video`
; puts the screen in forced blank for the window's writes, `vblank_line`
; answers the vblank's first line, and the line goes up wherever the beam
; is. See vblank.s.
LINE_LATEST_BARE = VBLANK_WRITES_END - 15
; And a line whose vblank also writes a side of a face's cells, 72 words in
; twelve DMAs —`face_cells`, after the line, from `msg_face_vblank`—:
; measured on the test game's `face-sides` in snes9x and bsnes
; (2026-12-08), from the line `vblank_line` answers to the line's end
; fourteen lines, and the side four more in snes9x and five in bsnes; and
; the same three of margin as
; the test game's vblank tests, `MARGIN`. A side used to be counted in
; `LINE_LATEST`'s one line, when it was a handful of words; at twelve DMAs
; it was nine, and on Vampires Dawn's map 57 the clearing of a left face
; lost its last seven rows past the vblank: six black tiles on the next
; box (task `vampires-dawn-the-execution-s-message-has-black-letters` in
; the-advocate-work). On a box whose face does not change side nothing
; changes.
LINE_LATEST_FACE = 261 - 3 - 14 - 5
.assert LINE_LATEST_FACE < LINE_LATEST, error, "a face's side has to start its line earlier"

.proc upload_line
.a8
.i16
.ifdef SHOW_WINDOW_SLOTS
    ; **Not while the game's windows are on the screen or on the window's
    ; planes.** A screen of windows taller than twelve rows is written over
    ; the planes, and only `sw_hide` puts them back, from `sw_vblank`, which
    ; `flush_video` calls only while no box is open. A box whose lines went
    ; up first opened on the windows' screen: Desert Nightmare's "You have
    ; no notes." came out in a window's text cells, a few letters a row,
    ; inside the windows' frame (2026-11-21, task
    ; `desert-nightmare-the-menu-s-empty-text-breaks-sometimes`). So the box
    ; waits for that vblank, with nothing of it written yet —the face's
    ; cells go on the planes with its lines—, counted as a line that missed
    ; one: from `WAIT_CEILING` on the forced blank gives `sw_hide` its room.
    lda f:SW_SHOWN
    ora f:SW_PLANES
    bne late
.endif
    ; The line the PPU is on, $FFFF on the screen's —the vblank is over—,
    ; and the vblank's first in forced blank: see `WAIT_CEILING`.
    jsl f:vblank_line
.a16
.ifdef VBLANK_PROBE
    sta f:VBLANK_UPLOAD_LINE
.endif
    cmp #LINE_LATEST + 1
    bcs late
    pha
    jsl f:msg_face_writes       ; and a face's side after it, in this vblank?
    bcc no_side
    pla
    cmp #LINE_LATEST_FACE + 1
    bcs late
    pha
no_side:
    lda f:MSG_PLACE
    and #MSG_BARE
    beq framed
    lda msg_waited
    and #$00FF
    bne framed                  ; it already waited: a framed window's line
    pla
    cmp #LINE_LATEST_BARE + 1
    bcs late
    pha
framed:
    pla
    bra fits
late:
    sep #$20
.a8
    inc msg_waited              ; the next vblank makes room: see `flush_video`
    bne counted
    dec msg_waited              ; it does not wrap
counted:
    rtl
.a16
fits:
    sep #$20
.a8
    stz msg_upload
    stz msg_waited
.ifdef layer_text_on
    jsl f:msg_layer_with_line   ; a choice's cells of the layer above with it
.endif
    lda #$80
    sta VMAIN
    ldx map_ofs
    rep #$20
.a16
    ; The tile where this line starts, in VRAM words. The line to upload is
    ; the previous one: `message_tick` already moved on to the next.
    lda msg_line
    and #$00FF
    dec a
    sta temp
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    sec
    sbc temp
    sbc temp
    sbc temp
    sbc temp                    ; line * 60 tiles
    clc
    adc #WINDOW_TEXT_BASE
    asl a
    asl a
    asl a
    asl a                       ; times 16 words per tile
    clc
    adc f:map_table + M_VRAM_WINDOW, x
    sta VMADDL
    lda #.loword(text_buf)
    sta A1T0L
    lda #TEXT_BUF_BYTES
    sta DAS0L
    sep #$20
.a8
    stz A1B0                    ; the buffer lives in bank 0
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    ; And, while a box asks for it, one step per line's vblank: the face's
    ; cells in the window's tilemap and the HDMA table of its palette, if it
    ; has one. See message_face.s.
    jsl f:msg_face_vblank
.ifdef layer_text_on
    jsl f:msg_layer_ahead       ; and the next line's layer above, ahead
.endif
    rtl
.endproc
.popseg

; One character, from its already shifted data: `font_pre0` to `font_pre7`,
; one table per phase, built by `font_prerender` in the converter and
; shared with the text screens —see font_ink.s—. For each of the
; FONT_PRE_ROWS rows and each of the two cells it can touch come two words
; —what it inks, and of that the glyph's—, and the window's colours go in
; here, as immediates: `ink_row_cell` with the "MSG" constants. A cell that
; touches nothing comes with its ink at 0 and is skipped.
;
; **The edge is checked by `message_tick`**, not by this: here `comp_col`
; —x, in pixels— has already arrived as good and the offset that comes from
; it is used without checking. The check is there because the byte has to be
; consumed anyway even if it is not drawn.
;
; Until 2026-09-11 this painted each row twice —the shadow and then the
; glyph, with a `pintar` routine that built the masks on each call— and
; shifted the row one bit at a time up to its phase: about 25 lines per
; character, and with MSG_CHARS at 5 it was the most expensive thing in the
; frame while a message was being built. taro noticed it in the opening, with
; rain. The order of `Font::Render` —the shadow of a row is overwritten by
; the glyph of the next— already comes resolved in the tables.
;
; **The tables are a decision with a number, taken three times.** With the
; variable-width font, on 2026-10-03, a letter lands on any of the eight
; columns of a cell, so the tables went from four phases to eight. The
; other way was the font itself, one bit per pixel —1.1 KB, plus 4.5 KB of
; a table with each row shifted to each phase—, and the colour and the
; shift done here, letter by letter: measured as `MSG_CHARS` is, over map 6
; with the camera scrolling, it lost frames from 11 letters per pass
; —once already with 6— and the coloured tables from 20, so 117 KB of them
; went in. On 2026-11-20 the cartridge had no room left in Desert
; Nightmare, and the window's table was one of three copies of the same
; letters: the shift stayed precomposed, the colour came here, and the
; rows were unrolled, which takes back more than what the colour costs. What
; it costs per letter now is in the task
; `the-font-is-precomposed-three-times`. Unrolled it does not fit in bank 0
; with room to spare, so it lives in `FAR4` and this is its door: the
; callers keep their `jsr`.
.proc compose_char
    jsl f:compose_char_far
    rts
.endproc
;
; Where buffer row R starts, as `row_buf_table` says: the top cell row's
; eight, then the bottom's, a row of the area's tiles further.
.define MSG_ROW_AT(R) (((R) < 8) * 2 * (R) + ((R) >= 8) * (::WINDOW_TEXT_COLS * 32 + 2 * ((R) - 8)))
; Row K of the letter, its two cells: X on its cell column in `text_buf`,
; and `comp_and` and `comp_phase` —read above, free from there— as the
; scratch `ink_cell` asks for.
; The row's place goes through a symbol: a `.define`'s call followed by more
; of an operand, passed down to another macro, takes the rest of the operand
; as its argument.
.macro msg_ink_row K
    msg_at .set MSG_ROW_AT(::TEXT_OFS_Y + K)
    ink_row_cell "MSG", K, 0, text_buf + msg_at, text_buf + msg_at + 16, comp_and, comp_phase, comp_and + 2
    ink_row_cell "MSG", K, 1, text_buf + msg_at + 32, text_buf + msg_at + 48, comp_and, comp_phase, comp_and + 2
.endmacro
.pushseg
.segment "FAR4"
.proc compose_char_far
.a8
.i16
    lda comp_char
.if ::FONT_LETTERS_AT <> ::FONT_CONSOLE_GLYPHS
    ; A box's letters, past the console's glyphs, are further in the one
    ; font: the screens' glyphs go before them.
    cmp #FONT_CONSOLE_GLYPHS
    bcc console
    adc #(FONT_LETTERS_AT - FONT_CONSOLE_GLYPHS - 1) ; the carry is set
console:
.endif
    sta WRMPYA
    lda #FONT_PRE_CHAR
    sta WRMPYB                  ; starts: what follows gives it the eight cycles

    ; Where it lands: `comp_col` is x inside the window, in pixels, and from
    ; it come the cell and the phase. Until the font had variable width x
    ; was the border plus six per column, and the phase only 0, 2, 4 or 6.
    rep #$20
.a16
    lda comp_col
    and #$0007
    asl a
    sta comp_phase              ; twice the phase: 0 to 14
    lda comp_col
    lsr a
    lsr a
    lsr a
    sec
    sbc #WINDOW_TEXT_COL        ; the cell column, counted from the text
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times 32 bytes per tile
    sta comp_base

    ; Its data: its phase's table, plus the character times FONT_PRE_CHAR.
    ldx comp_phase
    lda f:font_pre_lo, x
    clc
    adc RDMPYL
    sta comp_glyph
    sep #$20
.a8
    lda f:font_pre_bk, x
    sta comp_glyph + 2
    rep #$20
.a16
    ldx comp_base
    .repeat ::FONT_PRE_ROWS, K
        msg_ink_row K
    .endrepeat
    sep #$20
.a8
    rtl
.endproc
.popseg

