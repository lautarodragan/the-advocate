.segment "FAR"
.a8
.i16

; --- `InputNumber`: the digits under a message ----------------------------------
;
; `op_number` opens the message's window, and when its lines are up the digits
; go on the line below them: it is `Window_Message::StartNumberInputProcessing`,
; which puts the number input at `y + contents_y` once the page's text is
; finished. The line is composed **by the same composer as the text**, from
; `NUMBER_LINE` in far RAM instead of from the text block: pointing `msg_ptr`
; there and asking for that single line is all it takes, and the lines below
; it come out blank, which is what the composer does with the lines a box does
; not have.
;
; The cursor is the choice's: a ">" in the column before the digit it is on,
; and a blank before the others, so the digits do not move when it moves.
; RM2k draws a frame around the digit; this way there is no sprite, no
; palette and no drawing, same as `ShowChoice`.
;
; The keys are `Window_NumberInput::Update`: up and down change the digit under
; the cursor and wrap from 9 to 0 and back, right and left move the cursor and
; wrap around, and A enters the number. B does nothing: an `InputNumber` cannot
; be cancelled. Each one counts on its **edge**, as in `choice_tick`; easyrpg
; repeats them while held (`IsRepeated`), and that is not done here.
;
; The number starts at zero with the cursor on the last digit, which is
; `SetNumber(0)` after each input and `ResetIndex` with no operator.
;
; Everything here goes with `f:` or through the direct page: it is reached
; with `jsl`, from bank 0, and the data bank is whatever the caller had.

NUMBER_ZERO   = '0' - 32            ; the font's letters are the ASCII minus 32
NUMBER_CURSOR = '>' - 32
; Not a space: the glyph after the tilde, a blank as wide as the cursor
; —`CURSOR_BLANK` in `rm2k-snes-text`—. With a variable-width font a space is
; narrower than a ">", and the digits would move with the cursor.
NUMBER_BLANK  = 127 - 32

; `op_number`, opening: Y on its operands —the variable's slot, how many
; digits and its high word's slot— and it comes back with Y on the box, which
; `op_message` takes from there. Leaves `NUMBER_LINE` with all the digits at
; zero and the cursor on the last one, and `pick_cancel` at zero: the line is
; not drawn until the message's lines are. An `InputNumber` on its own has a
; box with no lines, and its digits go on the first. Carry clear; or set if
; a parallel has to wait: see `pick_claim`.
.proc number_open
.a8
.i16
    jsl f:pick_claim
    bcc mine
    rtl
mine:
    lda #PICK_NUMBER
    sta pick_active
    sty pick_table              ; where the slot is: A reads it from here
    iny                         ; past the slot, a word
    iny
    lda [code_ptr], y           ; how many digits
    iny
    iny                         ; past the high word's slot, a word
    iny
    sta pick_n
    dec a
    sta pick_sel                ; `ResetIndex`: the last digit
    stz pick_cancel
    lda pick_n
    asl a                       ; two letters per digit
    sta f:NUMBER_LINE
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
zeros:
    dex
    dex
    lda #NUMBER_ZERO
    sta f:NUMBER_LINE + 2, x
    cpx #0
    bne zeros
    jsr number_cursor
    clc
    rtl
.endproc

; Writes the cursor's column: the ">" before the digit at `pick_sel`, and a
; blank before the others. Keeps Y.
.proc number_cursor
.a8
.i16
    phy
    rep #$20
.a16
    lda pick_n                  ; and `pick_sel` in B, which the `and` drops
    and #$00FF
    tay                         ; the digit, counting down
    asl a
    tax                         ; and its two letters
    sep #$20
.a8
other:
    dex
    dex
    dey
    tya                         ; the digit, which is below 256
    cmp pick_sel
    beq here
    lda #NUMBER_BLANK
    bra put
here:
    lda #NUMBER_CURSOR
put:
    sta f:NUMBER_LINE + 1, x
    cpy #0
    bne other
    ply
    rts
.endproc

; Asks the composer for the digits' line alone: `pick_cancel` is how many
; lines the window has with it, and it is the last one. The lines below are
; composed blank, and the message's above it are left as they are.
;
; `msg_lines` takes that count and nothing more: the rest of the header —the
; auto-close and the pauses— was already read by `msg_start`.
.proc number_compose
.a8
.i16
    lda pick_cancel
    sta f:msg_lines
    dec a
    sta f:msg_line
    rep #$20
.a16
    lda #.loword(NUMBER_LINE)
    sta msg_ptr
    sep #$20
.a8
    lda #^NUMBER_LINE
    sta msg_ptr + 2
    lda #0
    sta f:msg_primed
    sta f:msg_upload
    lda #1
    sta f:msg_state
    rts
.endproc

; The number on the line, whole, in the four bytes of `NUMBER_VALUE`: seven
; digits are at most 9999999, which is 24 bits. Each step is times ten —times
; eight plus times two, each long shifted a word at a time, the carry going
; from the low word into the high one— plus the digit.
;
; What goes into a sixteen-bit variable is saturated, by `number_tick`.
.proc number_value
.a8
.i16
    rep #$20
.a16
    lda #0
    sta f:NUMBER_VALUE
    sta f:NUMBER_VALUE + 2
    ldx #0
other:
    lda f:NUMBER_VALUE          ; `lda` and `sta` leave the carry as it is
    asl a
    sta f:NUMBER_TWICE
    lda f:NUMBER_VALUE + 2
    rol a
    sta f:NUMBER_TWICE + 2      ; times two
    lda f:NUMBER_TWICE
    asl a
    sta f:NUMBER_VALUE
    lda f:NUMBER_TWICE + 2
    rol a
    sta f:NUMBER_VALUE + 2      ; times four
    lda f:NUMBER_VALUE
    asl a
    sta f:NUMBER_VALUE
    lda f:NUMBER_VALUE + 2
    rol a
    sta f:NUMBER_VALUE + 2      ; times eight
    lda f:NUMBER_VALUE
    clc
    adc f:NUMBER_TWICE
    sta f:NUMBER_VALUE
    lda f:NUMBER_VALUE + 2
    adc f:NUMBER_TWICE + 2
    sta f:NUMBER_VALUE + 2      ; times ten
    lda f:NUMBER_LINE + 2, x    ; the digit, and the next cursor in B
    and #$00FF
    sec
    sbc #NUMBER_ZERO
    clc
    adc f:NUMBER_VALUE
    sta f:NUMBER_VALUE
    lda f:NUMBER_VALUE + 2
    adc #0
    sta f:NUMBER_VALUE + 2
    inx
    inx
    sep #$20
.a8
    txa                         ; two letters per digit, below 256
    cmp f:NUMBER_LINE
    rep #$20
.a16
    bne other                   ; `rep` does not touch Z
    sep #$20
.a8
    rts
.endproc

; One frame of an open number input, from `choice_tick`. Returns A nonzero
; when the player pressed A: the variable is already written and the page
; carries on in this same frame, from the command after the `InputNumber`,
; which is where `op_number` left `ev_cur`.
;
; It does not use `temp`, which `events_tick` has busy; the edges go in
; `pick_edges`, as the choice's.
.proc number_tick
.a8
.i16
    lda f:msg_state
    beq composed
    lda #0                      ; a line is being composed: no keys
    rtl
composed:
    lda pick_cancel
    bne drawn
    ; The message's lines are up, and the digits go below them.
    lda f:msg_lines
    and #HEADER_LINES
    inc a
    sta pick_cancel
    bra compose
drawn:
    lda pad
    eor pad_prev
    and pad                     ; what was pressed **on this frame**
    sta pick_edges
    and #(PAD_UP | PAD_DOWN)
    beq no_digit
    rep #$20
.a16
    lda pick_sel
    and #$00FF
    asl a
    tax                         ; the digit under the cursor
    sep #$20
.a8
    lda pick_edges
    and #PAD_UP
    beq down
    lda f:NUMBER_LINE + 2, x
    inc a
    cmp #NUMBER_ZERO + 10
    bcc put_digit
    lda #NUMBER_ZERO            ; from 9 up is 0
    bra put_digit
down:
    lda f:NUMBER_LINE + 2, x
    dec a
    cmp #NUMBER_ZERO
    bcs put_digit
    lda #NUMBER_ZERO + 9        ; and from 0 down is 9
put_digit:
    sta f:NUMBER_LINE + 2, x
    bra compose
no_digit:
    lda pick_edges
    and #PAD_RIGHT
    beq no_right
    lda pick_sel
    inc a
    cmp pick_n
    bcc moved
    lda #0                      ; from the last one, right wraps around
    bra moved
no_right:
    lda pick_edges
    and #PAD_LEFT
    beq no_left
    lda pick_sel
    bne one_left
    lda pick_n                  ; and from the first one, left does too
one_left:
    dec a
moved:
    sta pick_sel
    jsr number_cursor
compose:
    jsr number_compose
    lda #0
    rtl
no_left:
    lda pad_a
    beq nothing
    lda pad_a_prev
    bne nothing                 ; it was already held: not an edge
    jsr number_value
    ldy pick_table
    rep #$20
.a16
    lda [code_ptr], y           ; the variable's slot, a word
    iny
    iny
    iny                         ; past the digits
    cmp [code_ptr], y           ; and its high word's
    beq narrow
    ; A wide variable —see `OP_IF_WIDE`—: the high word to its own slot, and
    ; the number goes whole.
    lda [code_ptr], y
    asl a
    tax
    lda f:NUMBER_VALUE + 2
    sta f:FAR_LENGTH + FAR_VARIABLES, x
    bra low
narrow:
.a16
    ; **Saturated at 65535**, because the variable is sixteen bits: seven
    ; digits go up to 9999999, and saturating is what keeps a number that
    ; does not fit from being equal to one that does —wrapping around, 100957
    ; would be 35421, Drust Camp's password—. That is why the compiler does
    ; not take 65535 for an "equal": it would also be every number above it.
    rep #$20
.a16
    lda f:NUMBER_VALUE + 2
    beq low
    lda #$FFFF
    sta f:NUMBER_VALUE
low:
    sep #$20
.a8
    ldy pick_table
    rep #$20
.a16
    lda [code_ptr], y           ; the variable's slot, a word
    asl a                       ; two bytes per variable, as `var_write`
    tax
    lda f:NUMBER_VALUE
    sta f:FAR_LENGTH + FAR_VARIABLES, x
    sep #$20
.a8
    ; The refresh **always**, as `Window_Message::InputNumber`, which calls
    ; `Game_Map::SetNeedRefresh(true)` and not the variable's
    ; `SetNeedRefreshForVarChange`.
    lda #1
    sta f:refresh
    stz pick_active
    lda #0
    sta f:msg_open              ; and with that `flush_video` turns HDMA off
    ; The A is consumed, as the message's: the page goes on in this frame and
    ; the hero must not see it as the action key.
    lda pad_a
    sta pad_a_prev
    lda #1
    sta f:msg_held              ; the page's next box may keep the window
    rtl
nothing:
    lda #0
    rtl
.endproc

; --- `OP_ASK`: a choice's options under a message ---------------------------
;
; RPG_RT types a `ShowChoice` into the message before it when its options fit
; under the message's lines —`CommandShowMessage`, `4 - pm.NumLines()`—: the
; options are lines of the same box, typed after the question's, and the
; cursor goes on them when the whole box is typed, with no A in between. Here
; the question's box is typed as any message, with `pick_active` at
; `PICK_ASKING`, which keeps the arrow down and the page held; when it is done
; the options are composed under it as a choice's box is, from line
; `pick_first` on: the same trick as the digits of an `InputNumber` above,
; which the composer takes as a box whose first lines are already up.
;
; What the question's own escapes do at its end is RPG_RT's too: a `\|` waits
; before the options go up —their text comes after it—, a `\!` waits for its
; key, and a `\^` does nothing, as `OnFinishPage` starts the choice before it
; looks at `kill_page`.

; --- whose the choice is -------------------------------------------------------
;
; What a choice and an `InputNumber` keep is an offset into the page that
; asked, `pick_table`, and what they do when answered is move that page's
; cursor. With the foreground's that is `code_ptr` and `ev_cur` as they are;
; a parallel's is answered from `events_tick`, where those two are the
; foreground's. So the opening notes the code pointer, and `choice_tick` runs
; with it in place and the foreground's put away: `pick_enter` and
; `pick_leave`. Until 2026-12-17 it ran with the foreground's, and a
; parallel's options were read from whatever the foreground's page has at that
; offset: LISA: The First's "Exit Game?" showed pieces of other texts, and its
; answer moved the foreground's cursor.

.pushseg
.segment "FARBSS"
PICK_CODE: .res 3               ; the code pointer of the page that asked
PICK_FG:   .res 5               ; the foreground's, and its cursor, meanwhile
.popseg

; In `FAR4`, and not in bank 1 with the rest of this file, which has no room
; in the test game's `lint` nor in Vampires Dawn.
.pushseg
.segment "FAR4"

; What a cursor is not: `choice_pick` did not write one.
PICK_NO_CURSOR = $FFFF

; The window for the page that runs, with Y on its operands, which it keeps:
; carry clear, and whose it is noted. Or carry set if it is a parallel's and
; there is a box already: it waits, with the cursor back on this opcode, as
; `op_message` does. That cursor stays too if the window is taken: a choice
; moves it only with its answer, and if the map changes before —`pick_drop`—
; a common event asks again.
.proc pick_claim
.a8
.i16
    dey
    sty ev_cur
    iny
    lda pair_ev
    cmp #$FF
    beq open                    ; foreground: nothing is open
    lda f:msg_open
    ora f:msg_state
    ora pick_active
    beq open
    sec
    rtl
open:
    lda pair_ev
    sta f:msg_owner             ; $FF if the foreground opens it
    lda #0
    sta f:msg_open
    lda code_ptr + 2
    sta f:PICK_CODE + 2
    rep #$21                    ; and the carry clear
.a16
    lda code_ptr
    sta f:PICK_CODE
    sep #$20
.a8
    rtl
.endproc

; Before a frame of the choice, from `choice_tick`: if a parallel asked, its
; code pointer in place of the foreground's.
.proc pick_enter
.a8
.i16
    lda f:msg_owner
    cmp #$FF
    beq ready
    lda code_ptr + 2
    sta f:PICK_FG + 2
    lda f:PICK_CODE + 2
    sta code_ptr + 2
    rep #$20
.a16
    lda code_ptr
    sta f:PICK_FG
    lda f:PICK_CODE
    sta code_ptr
    lda ev_cur
    sta f:PICK_FG + 3
    lda #PICK_NO_CURSOR
    sta ev_cur
    sep #$20
.a8
ready:
    rtl
.endproc

; And after it: the foreground's back, and if a parallel's was answered its
; own cursor moved to the option's body —an `InputNumber`'s is already on the
; next command—. It goes on from there on the next frame. Keeps A, the answer
; of `choice_tick`, and leaves Z from it.
.proc pick_leave
.a8
.i16
    pha
    beq open                    ; Z is A's: `pha` does not touch it
    ; Answered: the A is consumed, as the message's in `events_tick`. A
    ; parallel's choice leaves the foreground with no page to go on, and on
    ; this same frame the hero would talk to whoever is in front. Here and not
    ; in `choice_pick`, whose bank, `FAR3`, is full in one port.
    lda pad_a
    sta pad_a_prev
open:
    lda f:msg_owner
    cmp #$FF
    beq ready
    lda 1, s
    beq back                    ; not answered yet
    jsr pick_answered
back:
    lda f:PICK_FG + 2
    sta code_ptr + 2
    rep #$20
.a16
    lda f:PICK_FG
    sta code_ptr
    lda f:PICK_FG + 3
    sta ev_cur
    sep #$20
.a8
ready:
    pla
    cmp #0
    rtl
.endproc

; `ev_cur` into the state of the parallel in `msg_owner`, unless it is none.
.proc pick_answered
.a8
.i16
    lda f:msg_owner
.if ::COMPAR_N > 0
    bpl of_the_map
    ; A common event's, with its switch on or off: off it does not run, and
    ; goes on from here when it is back, as `Game_CommonEvent::Update`.
    rep #$20
.a16
    and #$007F                  ; `PAIR_COMMON` plus its index
    sta pick_table              ; nobody reads it any more
    asl a
    asl a
    asl a
    sec
    sbc pick_table              ; times COMPAR_ENTRY
    tax
    lda ev_cur
    cmp #PICK_NO_CURSOR
    beq kept
    sta f:compar_state + 0, x
kept:
    sep #$20
.a8
    rts
of_the_map:
.endif
    ; A map event's, if the page that asked is still the one it runs. With
    ; another, or none, the answer is nobody's: RM2k clears the interpreter
    ; when the page goes, or when it comes back —`Game_Event::RefreshPage`—,
    ; and the page starts over.
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a                       ; times PAIR_BYTES
    tay
    lda pair_n
    and #$00FF
    beq gone
    dec a
    asl a
    asl a
    asl a                       ; times PAIR_LIST_BYTES: the last entry
    tax
other:
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 0, x
    eor f:msg_owner
    and #$00FF
    beq found
    txa
    sec
    sbc #PAIR_LIST_BYTES
    tax
    bcs other
gone:
    tyx
over:
    sep #$20
.a8
    lda #0
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 4, x    ; not running
    rts
found:
.a16
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 4, x
    tyx
    cmp f:FAR_LENGTH + FAR_PAIR_STATE + 5, x
    bne over                    ; it runs another page
    lda ev_cur
    cmp #PICK_NO_CURSOR
    beq same
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 0, x
same:
    sep #$20
.a8
    rts
.endproc
.assert COMPAR_ENTRY = 7 && PAIR_BYTES = 8 && PAIR_LIST_BYTES = 8 && PAIR_COMMON = $80, error, "pick_answered finds the parallel's state with shifts"

; The map changes: a parallel's box closes, a message, a choice or a number, as
; in RM2k —`Game_Interpreter_Map::OnMapChange`—. From `clear_parallel`: a map
; event's page is gone, and its code with it. A common event's stays, and goes
; on past its message; past a choice RM2k goes on too, with no option run, and
; here it asks again, on the new map: where the choice ends is not in its table.
; Until 2026-12-19 the message stayed up over the new map.
.proc pick_drop
.a8
    lda f:msg_open
    ora f:msg_state
    ora pick_active
    beq none
    lda f:msg_owner
    cmp #$FF
    beq none                    ; the foreground's goes on
    lda #0
    sta pick_active
    sta f:msg_open
    sta f:msg_state
    sta f:msg_upload
    sta f:GOLD_ON               ; and an inn's gold window and grey
    sta f:CHOICE_OFF
    sta f:GOLD_SHOWN
none:
    rtl
.endproc

; `op_choice`, opening: the options go from the window's first line, with no
; question. Carry set if a parallel has to wait. Keeps Y.
;
; Until 2026-12-17 it asked nothing and recorded nobody: a parallel's took
; whatever box was up, and since it was not known to be its own the parallel
; went on running and asked again on every frame.
.proc choice_open
.a8
.i16
    jsl f:pick_claim
    bcs waits
    lda #0
    sta f:pick_first
waits:
    rtl
.endproc

.popseg

.pushseg
.segment "FARBSS"
ASK_BOX: .res 2                 ; the question's box, for `op_choice`
.popseg

; `op_ask`, opening: Y on its operands. Carry set if a parallel has to wait
; —see `pick_claim`—; otherwise the question's box and lines are taken and Y
; is left on the choice's table, carry clear.
.proc ask_open
.a8
.i16
    jsl f:pick_claim
    bcc mine
    rtl
mine:
    rep #$20
.a16
    lda [code_ptr], y
    sta f:ASK_BOX
    sep #$20
.a8
    iny
    iny
    lda [code_ptr], y
    sta f:pick_first
    iny
    clc
    rtl
.endproc

; `op_choice`'s table, from bank 0 with Y on it: how many options and what
; cancel picks, and the entries' start. With `pick_first` at zero it is a
; choice in a box of its own, `PICK_CHOICE`, and the caller opens its box
; —carry clear—; under a question it is `PICK_ASKING`, and the caller opens
; the question's box, which comes back in A16 with the carry set.
.proc choice_table
.a8
.i16
    lda [code_ptr], y           ; how many options
    sta pick_n
    iny
    lda [code_ptr], y           ; which option cancel picks, plus one
    ; Or $FF: cancel picks past the options, which in RM2k runs none
    ; —`CANCEL_PAST` in the event compiler—. The table carries one more entry,
    ; the last, that jumps to the end of the choice: the cursor does not
    ; reach it, and cancel picks it.
    cmp #$FF
    bne cancel_ready
    dec pick_n
    lda pick_n
    inc a
cancel_ready:
    sta pick_cancel
    iny
    sty pick_table
    stz pick_sel                ; `Window_Selectable` starts with the index at
                                ; zero, and the first option is highlighted
    lda f:pick_first
    bne asks
    lda #PICK_CHOICE
    sta pick_active
    jsl f:choice_opens          ; none of its lines is up yet
    clc
    rtl
asks:
    ; The question first; the options go under it when it is done: see
    ; `ask_tick`.
    lda #PICK_ASKING
    sta pick_active
    rep #$20
.a16
    lda f:ASK_BOX
    sec
    rtl
.endproc
.a8

; One frame of a question being typed, from `choice_tick` once its box is
; up and typed: carry set when the options go up now —`pick_active` is
; already `PICK_CHOICE`, and the caller composes them—. While a line is
; still being composed, or a `\|` at the box's end is still waiting, carry
; clear.
.proc ask_tick
.a8
.i16
    lda f:msg_state
    bne waits
    rep #$20
.a16
    lda f:FAR_MSG_PAUSE
    beq ready
    dec a
    sta f:FAR_MSG_PAUSE
    sep #$20
.a8
waits:
    clc
    rtl
ready:
.a16
    sep #$20
.a8
    lda #PICK_CHOICE
    sta pick_active
    jsl f:choice_opens          ; none of its lines is up yet
    sec
    rtl
.endproc

; After `pick_open` asked the composer for the options' box: under a
; question, its lines go from `pick_first` on, and the question's above are
; left as they are. A choice in a box of its own has `pick_first` at zero, and
; nothing changes.
.proc ask_lines
.a8
.i16
    lda f:pick_first
    beq alone
    sta f:msg_line
    clc
    adc f:msg_lines
    sta f:msg_lines
alone:
    rtl
.endproc

; --- `OP_IF_WIDE`: a wide variable against a constant ---------------------------
;
; A wide variable is one the game compares with a number sixteen bits do not
; hold, and does nothing else with but `InputNumber`: Desert Nightmare's safes,
; 71456 and 136264. It lives in two slots, its low word in its own and its high
; word in one the converter puts after every other, and `number_tick` writes
; the two —see `wide` in the event compiler's indices—. Here it is compared as
; a signed 32-bit number with the constant, which comes in 24 bits and is
; sign-extended.
;
; The comparison is RM2k's, `==` `>=` `<=` `>` `<` `!=`, and `WIDE_HOLDS` says
; for each which outcomes make it hold.
;
; In `FAR3`, and not in bank 1 with the rest of this file: it calls nothing
; here, and Desert Nightmare's bank 1 has no room. Only in a cartridge with a
; wide variable —`WIDE_VARIABLES`, from the converter—: Zounds' `FAR3` has
; no room either, and no wide variable.

.if ::WIDE_VARIABLES > 0
.pushseg
.segment "FARBSS"
WIDE_DIFFERENCE: .res 4         ; the variable, and then it minus the constant
WIDE_HIGH:       .res 2         ; the constant's high word, sign-extended
.popseg

.pushseg
.segment "FAR3"

WIDE_GREATER = 1
WIDE_LESS    = 2
WIDE_EQUAL   = 4
WIDE_HOLDS:
    .byte WIDE_EQUAL                    ; ==
    .byte WIDE_GREATER | WIDE_EQUAL     ; >=
    .byte WIDE_LESS | WIDE_EQUAL        ; <=
    .byte WIDE_GREATER                  ; >
    .byte WIDE_LESS                     ; <
    .byte WIDE_GREATER | WIDE_LESS      ; !=

; Y on the operands —the two slots, the comparison and the value— and it
; comes back with Y on the destination and the carry set when the condition
; holds. Called from `op_if_wide`, in bank 0.
.proc wide_compare
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the low word's slot, a word
    iny
    iny
    asl a
    tax
    lda f:FAR_LENGTH + FAR_VARIABLES, x
    sta f:WIDE_DIFFERENCE
    lda [code_ptr], y           ; the high word's
    iny
    iny
    asl a
    tax
    lda f:FAR_LENGTH + FAR_VARIABLES, x
    sta f:WIDE_DIFFERENCE + 2
    lda [code_ptr], y           ; the comparison, and the value's low byte in B
    and #$00FF
    tax
    iny                         ; Y on the value
    iny
    iny
    lda [code_ptr], y           ; its top byte, and the destination's in B
    and #$00FF
    cmp #$0080
    bcc positive
    ora #$FF00
positive:
    sta f:WIDE_HIGH
    dey
    dey                         ; back on the value's low word
    lda f:WIDE_DIFFERENCE
    sec
    sbc [code_ptr], y
    sta f:WIDE_DIFFERENCE
    lda f:WIDE_DIFFERENCE + 2
    sbc f:WIDE_HIGH
    sta f:WIDE_DIFFERENCE + 2
    ; Less is the sign of the difference, unless it overflowed: N xor V.
    bvc signed
    eor #$8000
signed:
    sep #$20
.a8
    iny
    iny
    iny                         ; Y on the destination
    lda #WIDE_LESS
    xba                         ; the sign's byte in A, and "less" in B
    bmi outcome
    rep #$20
.a16
    lda f:WIDE_DIFFERENCE
    ora f:WIDE_DIFFERENCE + 2
    sep #$20
.a8
    bne greater                 ; `sep` does not touch Z
    lda #WIDE_EQUAL
    bra put
greater:
    lda #WIDE_GREATER
    bra put
outcome:
    xba                         ; "less"
put:
    and f:WIDE_HOLDS, x
    beq no
    sec
    rtl
no:
    clc
    rtl
.endproc
.popseg
.endif
