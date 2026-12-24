; --- the face of a troop page's message --------------------------------------
;
; `ChangeFaceGraphic` in a troop's page: RM2k's battle has the map's message
; window, `Window_Message`, with the face at (16, 16) of it, and the state is
; the map's, `Game_System`'s —`MSG_FACE`, which `OP_FACE` writes and
; `face_forget` clears as the battle starts—. It stays from a page to the
; next, and past the battle on the map's page that started it. The lines
; RM2k's fight writes, an attack's and the rest, are another window's and
; show none.
;
; The map draws it in the window's own text cells —message_face.s—; here the
; text is the text layer's, whose tiles come and go by the pair, so the face
; is **objects**, which the battle has no other: thirty-six of 8x8, over the
; window, with the tiles the map's faces have.
;
; * **Its tiles** go in the VRAM the windows leave before the scene's
;   tilemap, `BA_FACE_VRAM`: room for two faces, so that the next box's goes
;   up while the one on the screen still shows, and both change in one
;   vblank. The windows have 192 tiles of 8bpp and the two faces are 36. In
;   the thirteen games ported by 2026-12-18 the windows take 125 at most; a
;   System they take more for, like Unterwegs in Düsterburg's, 173, has the
;   faces off the end of the text's pairs: see `TL_POOL_BATTLE`.
; * **Its colours** go in object palette 0, which is the first battler's,
;   **on the band's lines only**, as the map's: an HDMA channel writes the
;   fifteen, one a line, on the first fifteen of the band —under the scene's
;   last line, before the face's first, with nothing of BG1 nor of the text
;   in that palette on any of them—, and the battler's back on the fifteen
;   after the face, from `ba_face_back`, which `ba_tone_upload` keeps as the
;   scene's palette is on the screen, tinted and flashed. No colour of the
;   scene is lost. **Not in the vblank**, which would be cheaper: a flash over
;   seven battlers takes the battle's loop more than a frame, and the frame
;   it skips would show the first battler in the face's colours.
; * **It changes with the text**, as the windows do: `ba_face_flip` waits for
;   the text layer to have nothing left to put up.
;
; What it costs in the vblank: 144 bytes of OAM in the one it changes in; 384
; of tiles in each of three when a box names a face neither place holds,
; which wait for a vblank with room; and the fifteen colours copied in those
; that upload the scene's palette while one is up.
;
; In a loose segment, entered with `jsl` from `FAR2` with the battle's data bank, $7E.

; The palette, the first of the objects', and where each entry is.
BA_FACE_CGADD = 128 + 1
; The objects of a side: its left edge, and its top on the window.
BA_FACE_Y = SCENE_HEIGHT + WINDOW_BORDER + MSG_FACE_ROW * 8
BA_FACE_LEFT_X = WINDOW_BORDER + MSG_FACE_COL_LEFT * 8
BA_FACE_RIGHT_X = WINDOW_BORDER + MSG_FACE_COL_RIGHT * 8
BA_FACE_TILES = 6 * 6
BA_FACE_WORDS = BA_FACE_TILES * 16
BA_FACE_OAM_BYTES = BA_FACE_TILES * 4
; How many tiles go up in a vblank, and the last line one may start on: two
; rows are 384 bytes, some three lines with the registers, of the 261.
BA_FACE_STEP = 12
BA_FACE_LAST_LINE = 250
.assert BA_FACE_TILES .mod BA_FACE_STEP = 0, error, "a face is not a whole number of steps"
; The two places: after the windows' tiles, or the text's last pairs. See
; `TL_POOL_BATTLE` in screen_bank.s, which leaves `BA_FACE_PAIRS` out.
BA_FACE_ROOM = 2 * BA_FACE_TILES / 2    ; in the windows' tiles, 8bpp
.if ::MESSAGE_FACES = 0
BA_FACE_PAIRS = 0
BA_FACE_VRAM = $2000
.elseif BA_WIN_FIRST + BA_WIN_TILES + BA_FACE_ROOM <= 1024 - ($4000 - SCENE_MAP) / 32
BA_FACE_PAIRS = 0
BA_FACE_VRAM = $2000 + (BA_WIN_FIRST - 768 + BA_WIN_TILES) * 32
.else
BA_FACE_PAIRS = 2 * BA_FACE_WORDS / TL_PAIR_WORDS
BA_FACE_VRAM = $2000 - 2 * BA_FACE_WORDS
.endif
.assert BA_WIN_VRAM = $2000 + (BA_WIN_FIRST - 768) * 32, error, "the battle's windows' tiles are not where the faces count from"
BA_FACE_NAMES = BA_FACE_VRAM & $E000    ; the objects' base
BA_FACE_FIRST = (BA_FACE_VRAM - BA_FACE_NAMES) / 16
.assert MESSAGE_FACES = 0 || BA_FACE_VRAM + 2 * BA_FACE_WORDS <= SCENE_MAP, error, "the battle's faces reach the scene's tilemap"
.assert SCENE_BAT_PALETTE = 8, error, "the battlers' first palette is not the objects' first"
.assert SCENE_HEIGHT > 127 && SCENE_HEIGHT < 127 + 128, error, "the scene's lines are not two entries of the face's HDMA"

; The HDMA's lines: each writes four bytes, mode 3 —CGADD twice, CGDATA
; twice—, which is a colour. The face's go from the last of the scene's to
; before the face's first, and the battler's back from under its last.
BA_FACE_LINES = 15
BA_FACE_HOLD = BA_FACE_Y + 48 + 1 - SCENE_HEIGHT - BA_FACE_LINES
.assert SCENE_HEIGHT + BA_FACE_LINES <= BA_FACE_Y, error, "fifteen lines before the face are needed for its palette"
.assert BA_FACE_Y + 48 + 1 + BA_FACE_LINES <= 224, error, "fifteen lines after the face are needed for the battler's"

.pushseg
.segment "BATTLETOP"
; What the box being composed asks for, and what the screen shows: 0 no face,
; or 1 + the place times two + the side. `battle_run` clears them with the
; rest of the segment.
ba_face_goal:  .res 1
ba_face_shown: .res 1
; The face each place holds, `MSG_FACE` plus one; 0 none.
ba_face_held:  .res 2 * 2
; Which place is being filled, how many tiles it lacks and where the next is.
ba_face_place: .res 1
ba_face_left:  .res 1
ba_face_src:   .res 3
ba_face_dst:   .res 2
; For `ba_page_message`: what is added to the cell a line starts on, and the
; first pixel past the room a line has.
ba_face_dx:    .res 2
ba_face_edge:  .res 2
; What the HDMA writes: each place's colours, and the battler's.
ba_face_colors: .res 2 * BA_FACE_LINES * 4
ba_face_back:   .res BA_FACE_LINES * 4
.popseg

.pushseg
.segment "LOOSE_battle_face"
.a8
.i16

; Something else than a page's message is being composed, or it has not got
; to its message yet: no face. From `ba_compose`.
.proc ba_face_none
.a8
.i16
    lda #0
    sta .loword(ba_face_goal)
    rtl
.endproc

; A page's message: which face it has, now, as `Window_Message` reads
; `Game_System`'s when the page opens; its tiles asked for, if neither place
; has them; and the room it leaves the text. From `ba_page_message`; keeps
; nothing.
.proc ba_face_box
.a8
.i16
    rep #$20
.a16
    stz .loword(ba_face_dx)
    lda #(BA_PAGE_MSG_WIDTH * 8 + 1)
    sta .loword(ba_face_edge)
.if ::MESSAGE_FACES > 0
    lda f:MSG_FACE
    cmp #MESSAGE_FACES
    bcc has
.endif
    sep #$20
.a8
    rtl
.if ::MESSAGE_FACES > 0
has:
.a16
    inc a
    ; In a place already: this box's was the one before's, or the one before
    ; that.
    ldx #0
    cmp .loword(ba_face_held)
    beq placed
    inx
    cmp .loword(ba_face_held) + 2
    beq placed
    ; No: in the one the screen does not show.
    pha
    sep #$20
.a8
    ldx #0
    lda .loword(ba_face_shown)
    dec a
    cmp #2                      ; 0 and 1 are place 0; none shown is $FF
    bcs free
    inx
free:
    jsr abandon
    rep #$20
.a16
    pla
    jsr ask
placed:
    sep #$20
.a8
    txa
    cmp .loword(ba_face_place)
    beq same
    jsr abandon                 ; the other place, half filled, will not be
    txa
    sta .loword(ba_face_place)
same:
    asl a
    sta .loword(ba_face_goal)
    lda f:MSG_FACE_RIGHT
    and #$01
    clc
    adc .loword(ba_face_goal)
    inc a
    sta .loword(ba_face_goal)
    ; The room: on the left the text starts past the face, on the right it
    ; stops before it, as `msg_face_line` does on the map.
    lda f:MSG_FACE_RIGHT
    and #$01
    rep #$20
.a16
    bne right                   ; `rep` does not touch Z
    lda #(MSG_FACE_TEXT_X / 8 * 2)
    sta .loword(ba_face_dx)
    lda #(BA_PAGE_MSG_WIDTH * 8 + 1 - MSG_FACE_TEXT_X)
    bra edge
right:
    lda #MSG_FACE_RIGHT_X
edge:
    sta .loword(ba_face_edge)
    sep #$20
.a8
    rtl

; What was being filled and is not whole holds no face. A8; keeps X.
abandon:
    lda .loword(ba_face_left)
    beq whole
    stz .loword(ba_face_left)
    phx
    lda .loword(ba_face_place)
    asl a
    rep #$20
.a16
    and #$00FF
    tax
    stz .loword(ba_face_held), x
    sep #$20
.a8
    plx
whole:
    rts

; Face A16 —plus one— to place X: its tiles asked for, and its colours in
; the place's of `ba_face_colors`, which the screen is not reading. Keeps X.
.a16
ask:
    phx
    pha
    txa
    sep #$20
.a8
    sta .loword(ba_face_place)
    rep #$20
.a16
    asl a
    tax
    lda 1, s
    sta .loword(ba_face_held), x
    lda f:vram, x
    sta .loword(ba_face_dst)
    lda f:colors, x
    tay
    pla
    dec a
    sta temp
    asl a
    adc temp                    ; times three: a long pointer each
    tax
    lda f:message_face_ptr, x
    sta .loword(ba_face_src)
    clc
    adc #(BA_FACE_TILES * 32)
    sta temp
    sep #$20
.a8
    lda f:message_face_ptr + 2, x
    sta .loword(ba_face_src) + 2
    sta temp + 2
    lda #BA_FACE_TILES
    sta .loword(ba_face_left)
    tyx
    ldy #0
    lda #BA_FACE_CGADD
color:
    sta a:0, x
    sta a:1, x
    pha
    lda [temp], y
    sta a:2, x
    iny
    lda [temp], y
    sta a:3, x
    iny
    inx
    inx
    inx
    inx
    pla
    inc a
    cmp #(BA_FACE_CGADD + 15)
    bcc color
    rep #$20
.a16
    plx
    rts
.a8
vram:
    .word BA_FACE_VRAM, BA_FACE_VRAM + BA_FACE_WORDS
colors:
    .word .loword(ba_face_colors), .loword(ba_face_colors) + BA_FACE_LINES * 4
.endif
.endproc

; With the screen off, the battle's first box composed: the objects' tiles'
; base, none of them on the screen, and the whole face if a turn 0 page opens
; the battle with one. **It shows once the battle is up**, with the loop's
; first vblank, and not while it comes out of its mosaic, which does not
; reach the objects: RM2k's pages start after the transition.
.proc ba_face_start
.a8
.i16
    lda #(BA_FACE_NAMES >> 13)
    sta f:OBSEL                 ; small, 8x8
    lda #0
    ; Nor the map's mask of the objects under a message's window, which the
    ; HDMA leaves at whatever it wrote last if a battle starts off a box:
    ; with it the face showed in bsnes and not in snes9x (2026-12-18).
    sta f:WOBJSEL
    sta f:OAMADDL
    sta f:OAMADDL + 1
    ldx #128
object:
    lda #0
    sta f:OAMDATA
    lda #240                    ; under the screen
    sta f:OAMDATA
    lda #0
    sta f:OAMDATA
    sta f:OAMDATA
    dex
    bne object
    ldx #32
high:
    lda #0
    sta f:OAMDATA
    dex
    bne high
    ; Which entry each of the battler's lines writes; `ba_face_keep` puts the
    ; colours.
    ldx #0
    lda #BA_FACE_CGADD
entry:
    sta .loword(ba_face_back), x
    sta .loword(ba_face_back) + 1, x
    inx
    inx
    inx
    inx
    inc a
    cmp #(BA_FACE_CGADD + BA_FACE_LINES)
    bcc entry
tiles:
    lda .loword(ba_face_left)
    beq done
    jsr ba_face_tiles
    bra tiles
done:
    rtl
.endproc

; In the vblank: the colours the HDMA puts back, as the screen has them from
; here on. From `ba_tone_upload` when it uploads the scene's palette with a
; face up, and from `ba_face_flip` when one comes up.
.proc ba_face_keep
.a8
.i16
.if ::MESSAGE_FACES > 0
    rep #$20
.a16
    ldx #0
    ldy #0
color:
    lda pal_buf + BA_FACE_CGADD * 2, x  ; low RAM: in bank $7E it is the same
    sta .loword(ba_face_back) + 2, y
    inx
    inx
    iny
    iny
    iny
    iny
    cpx #(BA_FACE_LINES * 2)
    bcc color
    sep #$20
.a8
.endif
    rtl
.endproc

; In the vblank, after the text's and the windows': the face of the box the
; text layer has just put up, or none.
.proc ba_face_flip
.a8
.i16
    lda .loword(ba_face_goal)
    cmp .loword(ba_face_shown)
    bne changes
    rtl
changes:
    lda TL_IDLE_DONE
    beq out                     ; the layer still has text to typeset
    lda TL_MAP_DIRTY
    bne out                     ; or a tilemap to put up
    jsr ba_face_room
    bcc out
    lda .loword(ba_face_goal)
    beq off
    lda .loword(ba_face_left)
    beq ready
    ; Its tiles are not all up, and the text is: without the one before.
off:
    lda .loword(ba_face_shown)
    beq out
    lda #HDMA_BATTLE
    sta f:HDMAEN
    jmp ba_face_off_screen
out:
    rtl
ready:
.if ::MESSAGE_FACES > 0
    lda .loword(ba_face_shown)
    bne kept
    jsl f:ba_face_keep          ; nobody kept them while there was none
kept:
    lda .loword(ba_face_goal)
    sta .loword(ba_face_shown)
    dec a
    pha
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:objects, x
    sta f:A1T0L
    lda #0
    sta f:OAMADDL
    lda #BA_FACE_OAM_BYTES
    sta f:DAS0L
    sep #$20
.a8
    lda #^ba_face_objects
    sta f:A1B0
    lda #$00
    sta f:DMAP0
    lda #<OAMDATA
    sta f:BBAD0
    lda #$01
    sta f:MDMAEN
    pla
    lsr a                       ; the place
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:hdma, x
    sta f:A1T7L
    sep #$20
.a8
    lda #^ba_face_hdma
    sta f:A1B7
    lda #$7E                    ; the colours' bank
    sta f:DASB7
    lda #$43                    ; indirect; two registers, two writes each
    sta f:DMAP7
    lda #<CGADD
    sta f:BBAD7
    lda #(HDMA_BATTLE | HDMA_BATTLE_FACE)
    sta f:HDMAEN
    lda #$13
    sta f:TM                    ; and the objects, which are only the face's
    rtl
objects:
    .repeat 4, K
    .word .loword(ba_face_objects) + K * BA_FACE_OAM_BYTES
    .endrepeat
hdma:
    .word .loword(ba_face_hdma), .loword(ba_face_hdma) + BA_FACE_HDMA_BYTES
.else
    rtl                         ; not reached: no box has a goal
.endif
.endproc

.proc ba_face_off_screen
.a8
.i16
    lda #$03
    sta f:TM                    ; BG1 and BG2
    lda #0
    sta .loword(ba_face_shown)
    rtl
.endproc

; The battle is over and leaves from the screen it was showing, with no HDMA:
; without the face, whose box RM2k closed already. In a vblank, so that the
; channel stops with the battler's colours back; nothing without a face.
.proc ba_face_end
.a8
.i16
    lda .loword(ba_face_shown)
    beq none
    jsl f:ba_t_vblank
    lda #HDMA_BATTLE
    sta f:HDMAEN
    jmp ba_face_off_screen
none:
    rtl
.endproc

; At the end of the vblank, if it has room left: two rows of the tiles a
; place lacks.
.proc ba_face_load
.a8
.i16
    lda .loword(ba_face_left)
    beq none
    jsr ba_face_room
    bcc none
    jsr ba_face_tiles
none:
    rtl
.endproc

; Carry set if the screen is in a vblank's first lines, up to
; `BA_FACE_LAST_LINE`: what comes before —an enemy erased, the windows— may
; have taken it all.
.proc ba_face_room
.a8
.i16
    lda f:STAT78                ; resets the counters' flip-flop
    lda f:SLHV
    lda f:OPVCT
    xba
    lda f:OPVCT
    and #$01
    xba
    rep #$20
.a16
    cmp #225
    bcc no
    cmp #(BA_FACE_LAST_LINE + 1)
    bcs no
    sep #$21                    ; and the carry set
.a8
    rts
no:
    clc
    sep #$20
.a8
    rts
.endproc

; `BA_FACE_STEP` tiles of the place being filled, in the vblank or with the
; screen off. A face is one block, whole in its bank.
.proc ba_face_tiles
.a8
.i16
    lda #$80
    sta f:VMAIN
    lda #$01
    sta f:DMAP0
    lda #<VMDATAL
    sta f:BBAD0
    lda .loword(ba_face_src) + 2
    sta f:A1B0
    rep #$20
.a16
    lda .loword(ba_face_dst)
    sta f:VMADDL
    clc
    adc #(BA_FACE_STEP * 16)
    sta .loword(ba_face_dst)
    lda .loword(ba_face_src)
    sta f:A1T0L
    clc
    adc #(BA_FACE_STEP * 32)
    sta .loword(ba_face_src)
    lda #(BA_FACE_STEP * 32)
    sta f:DAS0L
    sep #$20
.a8
    lda #$01
    sta f:MDMAEN
    lda .loword(ba_face_left)
    sec
    sbc #BA_FACE_STEP
    sta .loword(ba_face_left)
    rts
.endproc

.if ::MESSAGE_FACES > 0
; The HDMA's table of each place: how many lines, with the repeat bit for the
; ones that write a colour each, and where their four bytes are. The scene's
; lines write the battler's last colour over itself, and the face's, its own.
.macro ba_face_table colors
    .byte 127
    .word .loword(ba_face_back) + (BA_FACE_LINES - 1) * 4
    .byte SCENE_HEIGHT - 127
    .word .loword(ba_face_back) + (BA_FACE_LINES - 1) * 4
    .byte $80 | BA_FACE_LINES
    .word colors
    .byte BA_FACE_HOLD
    .word colors + (BA_FACE_LINES - 1) * 4
    .byte $80 | BA_FACE_LINES
    .word .loword(ba_face_back)
    .byte 0
.endmacro
ba_face_hdma:
    ba_face_table .loword(ba_face_colors)
BA_FACE_HDMA_BYTES = * - ba_face_hdma
    ba_face_table .loword(ba_face_colors) + BA_FACE_LINES * 4
; The objects of each `ba_face_goal`, less one: the first place on the left
; and on the right, and the second. Priority 3, palette 0.
.macro ba_face_side left, first
    .repeat BA_FACE_TILES, I
    .byte left + (I .mod 6) * 8, BA_FACE_Y + (I / 6) * 8
    .byte <(first + I), $30 | >(first + I)
    .endrepeat
.endmacro
ba_face_objects:
    ba_face_side BA_FACE_LEFT_X, BA_FACE_FIRST
    ba_face_side BA_FACE_RIGHT_X, BA_FACE_FIRST
    ba_face_side BA_FACE_LEFT_X, BA_FACE_FIRST + BA_FACE_TILES
    ba_face_side BA_FACE_RIGHT_X, BA_FACE_FIRST + BA_FACE_TILES
.endif
.popseg
