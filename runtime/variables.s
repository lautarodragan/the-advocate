.segment "CODE"

; --- the variables ---------------------------------------------------------
;
; They live in far RAM, and are read and written with long indexed addressing
; —`lda f:FAR_LENGTH + FAR_VARIABLES, x`—, which does not depend on the data
; bank. `var_read` returns in a 16-bit A **and leaves M at sixteen**;
; `var_write` takes the value from `temp + 2`. Neither of them touches X, Y
; or `temp`: callers count on that —see `op_place_var`—, and that is why the
; `phx`/`plx`.
;
; Until 2026-09-27 they were reached through the WMADD window, pointing and
; reading one byte at a time through the port: that cost twice as much, and
; each parallel page of the race does four of these per frame. See
; tasks/race-2-at-60-frames.md.

; A16: the slot, a word —since 2026-12-07; it was a byte, and a game's 257th
; variable had no slot—. Returns its value in a 16-bit A, and M at sixteen.
;
; It is entered with M at sixteen or at eight, and the `rep` makes them the
; same: with M at eight, **B has to be the slot's high byte**, which is what a
; 16-bit `lda` of the operand followed by a `sep` leaves. No mask: until the
; slot was a word B carried whatever the caller had, and `and #VAR_SLOT`
; dropped it; now every caller hands the whole word.
.proc var_read
.a8
.i16
    phx
    rep #$20
.a16
    asl a                       ; two bytes per variable
    tax
    lda f:FAR_LENGTH + FAR_VARIABLES, x
    plx
    rts
.endproc

; A16: the slot, a word; the carry: whether this write asks for a page
; refresh —`VAR_REFRESH`, the top bit of the opcode's flags byte, which an
; `asl` of it leaves there—; `temp + 2`: the value. Returns with M at eight.
;
; The refresh is flagged **here and not in each opcode** because every write
; goes through here —`op_var`, both branches of `op_key`, `op_terrain` and
; `op_location`— and that way the bit is checked only once. It is
; `Game_Map::SetNeedRefreshForVarChange`, which does not flag on just any
; write either: it asks `map_cache` whether any page condition on the map
; looks at that variable. Here that question was answered by the converter;
; see `VAR_REFRESH` in rm2k-snes-events' `compile.rs`.
;
; And it is not flagged on the spot: the write is noted —`var_note`— and the
; refresh is decided where it is looked at, by `var_settle`.
;
; Until 2026-09-27 the bit came in the slot, and that capped the variables at
; 128: see `VAR_REFRESH` in rm2k-snes-events' `compile.rs`, and its
; `VAR_SLOT_MAX` for the slot's size today. Until 2026-12-07 it came in B, with
; the slot a byte in A; a word slot leaves B no room, so it is the carry.
.proc var_write
.a16
.i16
    phx
    bcs noted                   ; before the `asl`, which takes the carry
    asl a                       ; two bytes per variable
    tax
    lda temp + 2
    bra put
noted:
    asl a
    tax
    lda temp + 2
    jsl f:var_note              ; the refresh, if it changes
put:
    sta f:FAR_LENGTH + FAR_VARIABLES, x
    sep #$20
.a8
    plx
    rts
.endproc

.assert VAR_REFRESH = $80, error, "var_write's callers take VAR_REFRESH into the carry with an `asl`"

; Turns the switch in temp on or off according to A.
;
; **Clobbers X and Y**, and a caller from the interpreter has to save Y, which
; is the bytecode cursor: that is why the `phy`/`ply` in `op_switch`. Without
; it the `run_code` loop keeps reading from the byte left in Y —an offset
; into the switch table— so the page is cut off at its first command and the
; event does nothing. The two pages in the game that do something start by
; turning switches on, so the symptom is "no page runs" and not "this page
; fails".
.proc set_switch
.a8
.i16
    pha
    rep #$20
.a16
    lda temp
    and #$0007
    tax
    lda temp
    lsr a
    lsr a
    lsr a
    tay
    sep #$20
.a8
    ; The table is in far RAM and a long index can only be X, so the two
    ; trade places: the bit's mask goes to Y —its low byte, which is what
    ; `tya` gives back with A at eight bits— and the byte to X.
    lda f:mask, x
    tyx
    tay
    pla
    beq off                     ; goombario: pull-branch: the value, 0 is off
    tya
    and f:switches, x
    bne same                    ; already on
    tya
    ora f:switches, x
    sta f:switches, x
    bra wrote
off:
    tya
    and f:switches, x
    beq same                    ; already off
    tya
    eor #$FF
    and f:switches, x
    sta f:switches, x
wrote:
    ; **Only when the switch changes.** RM2k flags the refresh on every
    ; write, but a refresh with nothing changed picks the same pages, so
    ; it is skipped: a parallel page that turns the same switch off every
    ; frame —map 2 of The Frozen World, switch 186— asked for a refresh of
    ; its 425 pages every frame, and the map ran at six frames per tick.
    ; See tasks/frozen-world-the-battle-maps-lag.md.
    lda #1
    sta refresh                 ; the pages that ask for it may change
    sta f:PAGE_LOOK             ; the one that is running too
    jsl f:compar_owe + FAST     ; and the pure parallel common events
same:
    rts
.endproc

; All at zero, the random seed set, the hero's speed at 4, the inventory empty,
; the menu and saving allowed and the message window as RM2k starts it. Runs at
; reset, before loading the saved game. They live back to back in far RAM, so
; it is a single pass through the port.
.proc clear_variables
.a8
.i16
    rep #$20
.a16
    lda #FAR_MSG_OPTIONS
    sta WMADDL
    ; Up to the end of the inventory's uses, with whatever gap there is
    ; between the variables and it: it is one pass at reset and it does not
    ; matter.
    ldx #(FAR_ITEM_USAGE + ITEMS_N - FAR_MSG_OPTIONS - 5)
    sep #$20
.a8
    stz WMADDH
    lda #MSG_DEFAULT
    sta WMDATA
    stz WMDATA                  ; saving and the menu, allowed
    lda #4                      ; the hero's normal speed
    sta WMDATA
    lda #<RANDOM_SEED
    sta WMDATA
    lda #>RANDOM_SEED
    sta WMDATA
other:
    stz WMDATA
    dex
    bne other
    rts
.endproc

; Every actor's initial equipment into `FAR_EQUIPMENT`: a DMA from the
; converter's table to the WRAM window. Runs at reset, before loading the
; saved game, which overwrites it.
.proc initial_equipment_set
.a8
.i16
    rep #$20
.a16
    lda #FAR_EQUIPMENT
    sta WMADDL
    lda #<(equipment_initial)
    ora #(>(equipment_initial) * 256)
    sta A1T0L
    lda #(ACTORS_N * 10)
    sta DAS0L
    sep #$20
.a8
    stz WMADDH
    lda #^(equipment_initial)
    sta A1B0
    stz DMAP0                   ; A to B, one byte at a time
    lda #$80                    ; WMDATA
    sta BBAD0
    lda #$01
    sta MDMAEN
    rts
.endproc


; The hero's speed, in A. Only A: whoever asks for it is in the middle of a
; step with X and Y in use.
.proc hero_speed_read
.a8
.i16
    rep #$20
.a16
    lda #FAR_HERO_SPEED
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    lda WMDATA
    rts
.endproc

; A: the new speed.
.proc hero_speed_write
.a8
.i16
    pha
    rep #$20
.a16
    lda #FAR_HERO_SPEED
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    pla
    sta WMDATA
    rts
.endproc

; How many frames each frame of the walk animation lasts at the hero's speed:
; `anim_per_speed`, which is `GetStationaryAnimFrames`. At speed 4 it is the
; usual six.
.proc hero_anim_frames
.a8
.i16
    jsl f:hero_speed_now        ; the game's speed, or with L and R's bonus
    rep #$20
.a16
    and #$00FF
    dec a
    tax
    sep #$20
.a8
    lda anim_per_speed, x
    rts
.endproc

; The signed comparison of `ConditionalBranch` and of the page condition by
; variable —RM2k uses `CheckOperator` for both—. A carries the variable's
; value in sixteen bits, `temp + 2` what it is compared against and `temp + 1`
; the code: ==, >=, <=, >, <, != in that order. Returns in eight bits with
; A = 1 and Z=0 if it holds, A = 0 and Z=1 if not. Clobbers `temp + 1` to
; `temp + 3`.
.proc compare_var
.a16
.i16
    sec
    sbc temp + 2                ; N, V and Z of the signed subtraction
    sep #$20
.a8
    php
    pla                         ; A = the flags: N $80, V $40, Z $02
    pha
    and #$C0
    beq no_less                 ; N and V clear: not less
    cmp #$C0
    beq no_less                 ; both set: not either
    lda #1
    bra less_ready
no_less:
    lda #0
less_ready:
    sta temp + 2                ; less
    pla
    and #$02
    beq no_equal
    lda #1
no_equal:
    sta temp + 3                ; equal
    lda temp + 1                ; the comparison
    beq equal
    cmp #1
    beq greater_equal
    cmp #2
    beq less_equal
    cmp #3
    beq greater
    cmp #4
    beq less
    lda temp + 3                ; !=
    eor #1
    rts
equal:
    lda temp + 3
    rts
greater_equal:
    lda temp + 2
    eor #1
    rts
less_equal:
    lda temp + 2
    ora temp + 3
    rts
greater:
    lda temp + 2
    ora temp + 3
    eor #1
    rts
less:
    lda temp + 2
    rts
.endproc

; The xorshift step: x ^= x << 7; x ^= x >> 9; x ^= x << 8. Returns with the
; new value in a 16-bit A, and M at sixteen. The battle draws from the same
; step, with its own seed, `BATTLE_SEED`. Uses `temp + 2` as scratch: its
; caller —`op_var`— has not loaded it yet.
.proc random_next
.a8
.i16
    rep #$20
.a16
    lda #FAR_RANDOM
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    lda WMDATA
    pha
    lda WMDATA
    xba
    pla                         ; C = x
    rep #$20
.a16
    sta temp + 2
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    eor temp + 2
    sta temp + 2
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    eor temp + 2
    sta temp + 2
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    eor temp + 2
    sta temp + 2
    lda #FAR_RANDOM
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    lda temp + 2
    sta WMDATA
    lda temp + 3
    sta WMDATA
    rep #$20
.a16
    lda temp + 2
    rts
.endproc
.a8
.i16



.pushseg
.segment "BSS"
; The window's line the options start on: 0 for a choice in a box of its
; own, the question's lines for `OP_ASK`'s. The bar goes under line
; `pick_first + pick_sel`, and a greyed option is line minus it.
pick_first: .res 1
.popseg

; Composes the window for the highlighted option. The box comes from the
; table, at `pick_table + pick_sel * 4`; the destination is two bytes further
; on and `choice_tick` reads it.
;
; Calling `msg_start` again with the window already open is what moves the
; cursor: `msg_open` is not cleared, so the window does not flicker, and the
; composer overwrites what was there line by line, priming the line at
; `pick_sel` with the System's bar —see `prime_line`—. All the options' boxes
; are the same one since 2026-10-04; before, each carried a ">" on its line.
; One option's line is five or six characters, that is, a couple of frames:
; it looks like a cursor moving, not like a window being rebuilt.
.proc pick_open
.a8
.i16
    lda pick_sel
    asl
    asl                         ; four bytes per option
    rep #$20
.a16
    and #$00FF
    clc
    adc pick_table
    tay
    lda [code_ptr], y           ; the box's offset, 16 bits
    jsr msg_start               ; which expects it in A and in 16-bit mode
    sep #$20
.a8
    jsl f:ask_lines             ; under a question, below its lines
    rts
.endproc

; One frame of an open choice. Returns A nonzero when the player chose, and
; at that point the page already has the cursor set on the option's body and
; carries on in this same frame.
;
; The cursor movement is `Window_Selectable::Update` with `column_max` at one:
; up and down wrap around, and they count on the **edge** and not the state,
; which is the `Input::IsTriggered` over there. Holding down does not move down
; one line per frame.
;
; Covered by `abl/tests/rpgmaker/test_choose.py` in the-advocate-ports, which can press any
; button.
;
; Whoever asked: with a parallel's, its code in place of the foreground's
; while it runs. See `pick_enter`, in number_input.s.
.proc choice_tick
.a8
.i16
    jsl f:pick_enter
    jsr choice_step
    jsl f:pick_leave            ; keeps A, and Z is its own
    rts
.endproc

.proc choice_step
.a8
.i16
    lda MSG_TYPE                ; being typed, its window up: see message_pace.s
    bne composing
    lda msg_open
    bne open
composing:
    lda #0                      ; still being composed: nobody chooses
    rts
open:
    lda pick_active
    cmp #PICK_NUMBER
    bne a_choice
    jsl number_tick             ; an `InputNumber`: see number_input.s
    cmp #0                      ; its answer, and not whatever `rtl` left
    rts
a_choice:
    cmp #PICK_ASKING
    bne choosing
    jsl f:ask_tick              ; C set: the question is done, the options go up
    bcc nothing
    jsr pick_open
    bra nothing
choosing:
    lda pad
    eor pad_prev
    and pad                     ; what was pressed **on this frame**
    sta pick_edges
    and #PAD_UP
    beq no_up
    lda pick_sel
    bne uploads_one
    lda pick_n                  ; from the first one, up wraps around
uploads_one:
    dec a
    sta pick_sel
    jsr pick_open
    lda #0
    rts
no_up:
    lda pick_edges
    and #PAD_DOWN
    beq no_down
    lda pick_sel
    inc a
    cmp pick_n
    bcc low_one
    lda #0                      ; and from the last one, down does too
low_one:
    sta pick_sel
    jsr pick_open
    lda #0
    rts
no_down:
    lda pick_edges
    and #PAD_B
    beq check_a
    lda pick_cancel
    beq check_a                 ; this choice cannot be cancelled
    dec a                       ; `choice_result = cancel_type - 1`
    sta pick_sel
    ; And the B is consumed here: in RM2k the window processes the button
    ; **after** the hero, who saw it with the message open and did not ask for
    ; the menu. Here the choice runs before `request_menu`, so its edge is
    ; cleared.
    lda pad_prev
    ora #PAD_B
    sta pad_prev
    bra picks
check_a:
    lda pad_a
    beq nothing
    lda pad_a_prev
    bne nothing                 ; it was already held: not an edge
picks:
    ; The page to the option's body and the window closed, or nothing if A
    ; fell on an option nobody can pick —an inn's "Yes" without the gold—:
    ; `choice_pick`, in gold_window.s, answers in A and Z.
    jsl f:choice_pick
    rts
nothing:
    lda #0
    rts
.endproc

; --- the refresh a variable asks for ------------------------------------------
;
; A write that asks for a refresh does not flag it: it notes which variable
; changed and the value it had, and `var_settle` flags the refresh only if
; one of them ends up different from the value it had at the previous
; settle. Where the refresh is looked at —the start of the frame,
; `map_events`, and the end of the foreground interpreter, `events_tick`— it
; settles first.
;
; RM2k flags the refresh on every write, but a refresh with no condition
; changed picks the same pages and does nothing, so skipping it changes
; nothing seen —it only spares the frame—. What that pays is the variable that
; goes through other values and comes back within the frame: The Frozen
; World's common event 38 computes each HP percentage in place —`v = HP;
; v *= 100; v /= max`— from a parallel page, every frame, and the
; meters' pages look at them. Its maps 1 and 14 refreshed every frame, and
; map 1 ran at four frames per tick; see
; tasks/frozen-world-the-battle-maps-lag.md.
VR_MAX = 8                      ; past that many variables, refresh anyway

.pushseg
.segment "FARBSS"
vr_n:    .res 2                 ; the noted ones, times two
vr_slot: .res VR_MAX * 2        ; each one's offset in the variables
vr_old:  .res VR_MAX * 2        ; and the value it had
.popseg

.pushseg
.segment "FAR3"
; A write of A (16 bits) to the variable at offset X, before storing it.
; Keeps A, X and Y.
.proc var_note
.a16
.i16
    cmp f:FAR_LENGTH + FAR_VARIABLES, x
    bne differs
    rtl                         ; the same value: nothing changes
differs:
    pha
    phx
    phy
    lda #1
    sta f:PAGE_LOOK             ; the running page's event may change page
    txy                         ; Y: the offset
    lda f:vr_n
    tax
scan:
    dex
    dex
    bmi add                     ; not noted yet
    tya
    cmp f:vr_slot, x
    bne scan
    bra done                    ; noted: its old value is the one that counts
add:
    lda f:vr_n
    cmp #VR_MAX * 2
    bcs full
    tax
    tya
    sta f:vr_slot, x
    phx
    tyx
    lda f:FAR_LENGTH + FAR_VARIABLES, x
    plx
    sta f:vr_old, x
    inx
    inx
    txa
    sta f:vr_n
    bra done
full:
    sep #$20
.a8
    lda #1
    sta f:refresh               ; too many to remember: refresh anyway
    rep #$20
.a16
done:
    ply
    plx
    pla
    rtl
.endproc

; Flags the refresh if a noted variable is not what it was, and forgets
; them. A at eight bits; clobbers A and X.
.proc var_settle
.a8
.i16
    rep #$20
.a16
    lda f:vr_n
    beq none
    tax
each:
    dex
    dex
    bmi forget
    phx
    lda f:vr_slot, x
    tax
    lda f:FAR_LENGTH + FAR_VARIABLES, x
    plx
    cmp f:vr_old, x
    beq each
    sep #$20
.a8
    lda #1
    sta f:refresh
    rep #$20
.a16
forget:
    lda #0
    sta f:vr_n
none:
    sep #$20
.a8
    rtl
.endproc
.popseg
