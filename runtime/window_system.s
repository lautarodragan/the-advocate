; --- the System of the message window ------------------------------------------
; `ChangeSystemGraphics`: the message window from then on with another
; System. The converter carries one window per System the cartridge's pages
; switch to —`WINDOW_SYSTEMS`, the starting one first— and `window_systems`
; points at each one's pieces: its tiles, its palette, its two planes of
; cells, its arrow's cells, the text area's background, the bar over it and
; its arrow's tiles as objects.
; What does **not** change is the font's composed tables: the converter
; gives the text the same palette entries in every System —see `text_rows`
; in rm2k-snes-screens' `message_window.rs`—, so a System is a palette and a
; few tiles,
; and the eight tables, some 116 KB, are carried once.
;
; **Only the message window follows the change.** The menus, the slot
; screen, the battle and the title keep the System the cartridge starts
; with: their windows are drawn into their banks once, by the converter.
;
; The code that reads a piece does it through `WINDOW_NOW`, a copy of the
; current System's entry that `window_select` makes, with the macros below;
; a cartridge with one System —`WINDOW_SYSTEMS` 1— assembles them as the
; plain labels it always read, and none of this costs it a byte.
;
; --- a message's frame --------------------------------------------------------
; A game that draws a window of its own around its messages —a transparent
; `MessageOptions`, and a picture of a frame where the window would be— gets
; that frame as one more of these windows: the converter finds them and draws
; them —`message_frames.rs` in rm2k-snes-convert—, after the Systems in
; `window_systems`, `MESSAGE_FRAMES` of them, and the `ShowPicture` and the
; `ErasePicture` come as `OP_CHANGE_SYSTEM` with its top bit set.
;
; **Two states and not one, as in RM2k**: the command only says which frame
; is up and at which of the window's positions, `MSG_FRAME`, as a picture
; would be, and the System stays the one it was. Which window a box shows is
; decided when it opens, from `msg_place`: with its background, the System's;
; without it, the frame's if one is up where the box goes, and otherwise
; bare, as always. So the order of the two commands does not matter, and
; erasing the frame uploads nothing: the window goes back with the next box
; that is not in it. What is not done is the frame with no box in it, which
; RM2k shows between two messages and here closes with them.
;
; A frame does not cover the whole window, and what it leaves —the place of
; a portrait, beside it— shows the map and who is on it: `frame_mask`, and
; message_beside.s for what BG2 draws of it.

; The offset of each piece's 24-bit pointer in an entry of `window_systems`:
; the order of `window_systems_table` in rm2k-snes-mapdata's emission.
WS_TILES     = 0
WS_CGRAM     = 3
WS_CELLS     = 6
WS_CELLS_256 = 9
WS_ARROW     = 12
WS_BACKDROP  = 15
WS_BAR       = 18
WS_BAR_BARE  = 21
WS_ARROW_OBJ = 24
WS_GOLD      = 27
WS_SHOW      = 30               ; only with `ShowWindow`s: show_window.s

; What a mask of the message window writes to WOBJSEL, and to W12SEL, by
; HDMA: on its lines, window 1 for the objects, and for BG1; and on the
; map's, nothing. **Where the game has a hole in the black** —screen_hole.s—
; also which windows are the math's: window 2, the hole's, on every line, and
; on the window's window 1 too, so that nothing of it is black. Those are
; BG2's bits in W12SEL, which `TMW` never masks, and with no hole up nothing
; asks for the math window.
.ifdef SCREEN_HOLES
MASK_WINDOW = $A2
MASK_MAP    = $80
.else
MASK_WINDOW = $02
MASK_MAP    = $00
.endif

.if ::WINDOW_SYSTEMS > 1
.ifdef SHOW_WINDOW_SLOTS
.assert WINDOW_SYSTEM_BYTES = WS_SHOW + 3, error, "window_systems has another number of pieces than WS_ says"
.else
.assert WINDOW_SYSTEM_BYTES = WS_GOLD + 3, error, "window_systems has another number of pieces than WS_ says"
.endif
.endif

; What the System adds to a saved game: `WINDOW_SYSTEM`'s byte, in a
; cartridge that switches. `SAVE_BYTES` adds it.
WINDOW_SAVE_BYTES = WINDOW_SYSTEMS > 1

MSG_FRAME_WINDOW = $1F          ; `MSG_FRAME`'s window
; Two entries above the frame, one for it, two below it, and the end.
FRAME_MASK_BYTES = 5 * 2 + 1

.if ::WINDOW_SYSTEMS > 1
.pushseg
.segment "FARBSS"
; Which System, 0 the starting one. It travels in the save: see `save_table`.
WINDOW_SYSTEM: .res 1
; Set by `op_change_system`: the window's tiles, palette and tilemap go up in
; the next vblank —see `flush_video`—.
WINDOW_SWAP:   .res 1
; The current System's entry of `window_systems`.
WINDOW_NOW:    .res WINDOW_SYSTEM_BYTES
.if ::MESSAGE_FRAMES > 0
; The frame up, as `OP_CHANGE_SYSTEM` brings it: its window in the five bits
; at the bottom, 0 for none —the starting System's—, and above them its
; position, as `MSG_WHERE`. It goes with the pictures: see `pic_clear`.
MSG_FRAME:     .res 1
; Which window `WINDOW_NOW` is, a System's or a frame's.
WINDOW_SHOWN:  .res 1
; The objects' mask under a frame, by HDMA: see `frame_mask`.
FRAME_MASK:    .res FRAME_MASK_BYTES
; And its lines, from the window's first, which are the ones the window
; takes BG2 on: see `msg_hdma_build`.
FRAME_TOP:     .res 1
FRAME_LINES:   .res 1
.endif
.popseg
.endif

; A16: A to the low word of the current System's `piece`, or of `label`.
.macro win_lo label, piece
.if ::WINDOW_SYSTEMS > 1
    lda f:WINDOW_NOW + piece
.else
    lda #.loword(label)
.endif
.endmacro

; A8: A to its bank.
.macro win_bank label, piece
.if ::WINDOW_SYSTEMS > 1
    lda f:WINDOW_NOW + piece + 2
.else
    lda #^label
.endif
.endmacro

; A16: its low word added to A.
.macro win_adc label, piece
.if ::WINDOW_SYSTEMS > 1
    adc f:WINDOW_NOW + piece
.else
    adc #.loword(label)
.endif
.endmacro

.if ::WINDOW_SYSTEMS > 1
.pushseg
.segment "FAR2"

; The current System's entry to `WINDOW_NOW`: at every map's load, which is
; also how a loaded save gets its own, and when the command runs. Keeps X
; and Y.
.proc window_select
.a8
.i16
    phx
    phy
    phb
    php
    rep #$30
.a16
.if ::MESSAGE_FRAMES > 0
    lda f:WINDOW_SHOWN
.else
    lda f:WINDOW_SYSTEM
.endif
    and #$00FF
    cmp #WINDOW_SYSTEMS         ; a save of another build: the starting one
    bcc known
    lda #0
known:
    pha
.ifdef SHOW_WINDOW_SLOTS
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times 32
    clc
    adc 1, s                    ; times 33, WINDOW_SYSTEM_BYTES: see below
.else
    asl a                       ; times 2
    clc
    adc 1, s                    ; times 3
    asl a                       ; times 6
    sta 1, s
    asl a
    asl a                       ; times 24
    clc
    adc 1, s                    ; times 30, WINDOW_SYSTEM_BYTES: see below
.endif
    clc
    adc #.loword(window_systems)
    tax
    pla
    ldy #.loword(WINDOW_NOW)
    lda #WINDOW_SYSTEM_BYTES - 1
    mvn #^window_systems, #^WINDOW_NOW
    plp
    plb
    ply
    plx
    rtl
.endproc
; The multiplication above is by hand: it was 27 until the gold window's
; piece came, and the window of another System came out of the next one's
; pieces.
.ifdef SHOW_WINDOW_SLOTS
.assert WINDOW_SYSTEM_BYTES = 33, error, "window_select multiplies by 33"
.else
.assert WINDOW_SYSTEM_BYTES = 30, error, "window_select multiplies by 30"
.endif

; In the vblank after a `ChangeSystemGraphics`: the window's tiles and its
; palette from the new System. Its tilemap is `stamp_window`'s, which the
; caller runs after this. The palette goes from entry 1: 0 is the screen's
; backdrop, which a panorama's tint may have changed. Some 550 bytes; with
; the tilemap's 1280, about one line of the window, and `flush_video`
; budgets it like one.
.proc window_swap_upload
.a8
.i16
    lda #0
    sta f:WINDOW_SWAP
    ldx map_ofs
    lda #$80
    sta VMAIN
    rep #$20
.a16
    lda f:map_table + M_VRAM_WINDOW, x
    sta VMADDL
    lda f:WINDOW_NOW + WS_TILES
    sta A1T0L
    lda #(WINDOW_TILES * 32)
    sta DAS0L
    sep #$20
.a8
    lda f:WINDOW_NOW + WS_TILES + 2
    sta A1B0
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    lda #1
    sta CGADD
    rep #$20
.a16
    lda f:WINDOW_NOW + WS_CGRAM
    inc a
    inc a
    sta A1T0L
    lda #((CGRAM_BASE - 1) * 2)
    sta DAS0L
    sep #$20
.a8
    lda f:WINDOW_NOW + WS_CGRAM + 2
    sta A1B0
    stz DMAP0                   ; one register, byte by byte
    lda #$22
    sta BBAD0                   ; CGDATA
    lda #$01
    sta MDMAEN
    jml f:arrow_obj_load_l      ; and the arrow's objects, if it has them up
.endproc

.popseg

.if ::MESSAGE_FRAMES > 0
.pushseg
.segment "FAR4"                 ; Zounds' $C0 and $C1 had no room for a frame's
; `OP_CHANGE_SYSTEM`'s operand, in A: a frame or none, with the top bit, and
; a System without it, whose window goes up at once as `op_change_system`
; says —unless a frame's box is up, which keeps it until it closes—. A8;
; keeps X and Y.
.proc window_change
.a8
.i16
    cmp #$80
    bcc system
    sta f:MSG_FRAME
    rtl
system:
    sta f:WINDOW_SYSTEM
    lda f:msg_open
    beq now
    lda f:MSG_PLACE
    bmi done                    ; MSG_FRAMED
now:
    lda f:WINDOW_SYSTEM
    sta f:WINDOW_SHOWN
    jsl f:window_select
    lda #1
    sta f:WINDOW_SWAP
done:
    rtl
.endproc

; Before `window_select` in `load_map`: the System's, unless a box is up.
; `load_map` brings its palette, and its tiles and cells come with
; `load_window` on a map's load, which takes the swap back; but coming back
; from a menu nothing sends them, and after a big picture or a battle
; `load_window` has already run, with the frame's. So they go up in the next
; vblank. Until 2026-12-23 they did not, and the next box without a frame was
; typed in what the last frame left: Ib's hanged man, map 41, looked at
; twice. A8; keeps X and Y.
.proc window_at_load
.a8
.i16
    lda f:msg_open
    bne up
    lda f:WINDOW_SYSTEM
    cmp f:WINDOW_SHOWN
    beq up
    sta f:WINDOW_SHOWN
    lda #1
    sta f:WINDOW_SWAP
up:
    rtl
.endproc

; From `sw_show`, whose windows are drawn with the message window's tiles:
; the System's, if what the last box left is a frame's. A8; keeps X and Y.
.proc window_system_back
.a8
.i16
    lda f:msg_open
    bne done
    lda f:WINDOW_SYSTEM
    cmp f:WINDOW_SHOWN
    beq done
    jsl f:window_change
done:
    rtl
.endproc

; From `msg_place`, with `MSG_PLACE` decided: which window this box shows. A
; box without its background where a frame is up has the frame's, and is not
; bare any more: `MSG_FRAMED`. **Where it is asked to go and not where it
; goes**: one that moves out of the hero's way takes its frame with it. If
; it is another than the one in VRAM, it goes up before the box's first
; line: see `flush_video`. A8; X and Y are used.
.proc frame_place
.a8
.i16
    lda f:MSG_PLACE
    and #MSG_BARE
    beq own
    lda f:MSG_FRAME
    and #MSG_FRAME_WINDOW
    beq own                     ; none up
    lda f:MSG_FRAME
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    eor f:FAR_LENGTH + FAR_MSG_OPTIONS
    and #MSG_WHERE
    bne own                     ; it is somewhere else
    lda f:MSG_PLACE
    and #<~MSG_BARE
    ora #MSG_FRAMED
    sta f:MSG_PLACE
    lda f:MSG_FRAME
    and #MSG_FRAME_WINDOW
    bra want
own:
    lda f:WINDOW_SYSTEM
want:
    cmp f:WINDOW_SHOWN
    beq same
    sta f:WINDOW_SHOWN
    jsl f:window_select
    lda #1
    sta f:WINDOW_SWAP
    dec a
    dec a
    sta f:MSG_PLACE_WAS         ; no place: `msg_keep` closes the one before
same:
    rtl
.endproc

; X to the row of `message_frames` of the window shown. A8 in and out.
.proc frame_row
.a8
.i16
    lda f:WINDOW_SHOWN
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; times 4, MESSAGE_FRAME_BYTES
    tax
    sep #$20
.a8
    rts
.endproc
.assert MESSAGE_FRAME_BYTES = 4, error, "frame_row multiplies by 4"

; Where the face is on the screen's columns, first or last, and on the
; window's lines: its cells, whose text area starts at the ninth pixel.
FACE_MASK_LEFT = 8 + MSG_FACE_COL_LEFT * 8
FACE_MASK_RIGHT = 8 + MSG_FACE_COL_RIGHT * 8 + 47
FACE_MASK_TOP = 8 + MSG_FACE_ROW * 8

; From `msg_hdma_build`, with the window's mask set: a frame hides the
; objects —and BG1 on a flattened map— only where it is, its lines and its
; columns, and not edge to edge. With a face drawn, the rectangle of both,
; since it may be beside the frame: a character that stands further out is
; seen, as it is beside the portrait of Ib's that is a picture. Until
; 2026-12-22 a face hid them edge to edge, and a door of Ib's map 60 was
; cut at the window's first line. A8; keeps X and Y.
.proc frame_mask
.a8
.i16
    lda f:MSG_PLACE
    bmi narrow
    rtl
narrow:
    phx
    jsr frame_row
    lda f:message_frames + 0, x
    sta WH0
    lda f:message_frames + 1, x
    sta WH1
    lda f:MSG_FACE_DRAW
    beq columns
    dec a
    bne right
    lda #FACE_MASK_LEFT
    cmp f:message_frames + 0, x
    bcs columns
    sta WH0
    bra columns
right:
    lda #FACE_MASK_RIGHT
    cmp f:message_frames + 1, x
    bcc columns
    sta WH1
columns:
    ; Its lines: the window's first, plus its own.
    phx
    lda f:MSG_PLACE
    rep #$20
.a16
    and #MSG_WHERE
    asl a
    asl a                       ; four bytes per position
    tax
    sep #$20
.a8
    lda f:place_rows, x
    plx
    pha                         ; the window's first line
    lda f:MSG_FACE_DRAW
    beq alone
    lda f:message_frames + 2, x ; whichever starts first
    cmp #FACE_MASK_TOP
    bcc starts
    lda #FACE_MASK_TOP
starts:
    pha
    lda f:message_frames + 2, x ; to whichever ends last
    clc
    adc f:message_frames + 3, x
    cmp #FACE_MASK_TOP + 48
    bcs ends
    lda #FACE_MASK_TOP + 48
ends:
    sec
    sbc 1, s
    bra both
alone:
    lda f:message_frames + 2, x
    pha
    lda f:message_frames + 3, x
both:
    sta f:FRAME_LINES
    pha                         ; how many: 1,s; from which: 2,s; the window's: 3,s
    lda 2, s
    sta f:FRAME_TOP
    clc
    adc 3, s
    sta 3, s
    pla
    sta 1, s                    ; its own: at 1,s, and the ones above at 2,s
    ldx #0
    lda 2, s
    jsr clear_lines
    lda 1, s
    sta f:FRAME_MASK, x
    inx
    lda #MASK_WINDOW            ; window 1 for the objects, or for BG1
    sta f:FRAME_MASK, x
    inx
    lda #<LINES
    sec
    sbc 1, s
    sec
    sbc 2, s
    jsr clear_lines
    lda #0
    sta f:FRAME_MASK, x
    pla
    pla
    ldx #.loword(FRAME_MASK)
    stx A1T3L
    stx A1T6L
    lda #^FRAME_MASK
    sta A1B3
    sta A1B6
    plx
    rtl

; A lines without the mask, at X.
clear_lines:
    beq none
    cmp #128
    bcc entry                   ; an entry's count is seven bits
    sbc #127                    ; the carry is set
    pha
    lda #127
    jsr entry
    pla
entry:
    sta f:FRAME_MASK, x
    inx
    lda #MASK_MAP
    sta f:FRAME_MASK, x
    inx
none:
    rts
.endproc

.if ::MESSAGE_FACES > 0
; From `msg_face_begin`, with the face's side in A —0 none, 1 left, 2
; right—: `MSG_FACE_DRAW`, and `MSG_FACE_SIDE`, where the text makes room. A
; blank face —all of it transparent, or its FaceSet nowhere— makes room and
; draws nothing: no tiles, no palette, and no background forced, as
; `msg_face_begin` says a face does. **What `msg_place` left stays**, which
; may be a background `MessageOptions` did not ask for: `bare_boxed`. A8;
; keeps X and Y.
.proc face_decide
.a8
.i16
    sta f:MSG_FACE_SIDE
    sta f:MSG_FACE_DRAW
    cmp #0
    beq done
    phx
    rep #$20
.a16
    lda f:MSG_FACE
    tax
    sep #$20
.a8
    lda f:message_face_blank, x
    plx
    cmp #0                      ; the flags were `plx`'s
    beq draws
    lda #0
    sta f:MSG_FACE_DRAW
    rtl
draws:
    lda f:MSG_PLACE
    and #<~MSG_BARE
    sta f:MSG_PLACE
done:
    rtl
.endproc
.endif

.popseg
.endif
.endif

; The rest of the file assembles nothing; the widths go back to how the
; assembler starts, which is what the next file found before this one.
.a8
.i8
