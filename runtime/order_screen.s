; --- the order screen ---------------------------------------------------------
;
; `Scene_Order`, RPG Maker 2003's, from the pause menu's Order: the party on
; the left, and on the right the order it is chosen in, one member at a time.
; A takes the member under the cursor to the right, B gives the last one back
; and, with none taken, leaves everything as it was. With all of them taken
; the question comes up under the two lists: the first answer is the party in
; that order, the second one and B start over.
;
; With the status screen's `ms_` routines, in its segment: see
; status_screen.s. The scratch is the custom menus': `CM_SUBJ`, the cursor;
; `CM_TAB`, how many are taken; `CM_LEVEL`, whether the question is up;
; `or_taken`, who was, by their place in the party.
.pushseg
.if ::ORDER_SCREEN
.segment "LOOSE_status_screen"
.a8
.i16

or_taken = CM_MREC              ; and `CM_SREC` after it: a byte each
.assert CM_SREC = CM_MREC + 2 && PARTY_MAX <= 4, error, "who is taken does not fit in the four bytes"

.proc order_screen
.a8
.i16
    lda #1
    sta f:CM_DIRTY              ; the map comes back whole when the menu closes
    lda #^or_record
    ldx #.loword(or_record)
    jsr ms_open
    lda #$FF
    sta f:CM_BAR_ON
    lda #$03
    sta f:CM_TM
    jsr start_over
    jsr or_bar
    jsr ms_show
wait:
    jsl f:ba_t_vblank
    jsl f:ba_t_pad
    ; The cursor and the question's window go with their text, as the
    ; equipment screen's bar: see `equipment_screen`.
    jsl f:tl_settled + FAST
    bcc bar_stays
    jsr or_bar
bar_stays:
    jsr ms_text
    lda pad
    eor pad_prev
    and pad
    sta title_edges
    lda f:CM_LEVEL
    beq lists
    jmp question

    ; --- the lists ---
lists:
    lda title_edges
    and #PAD_UP
    beq no_up
    lda f:CM_SUBJ
    bne up
    lda party_n
up:
    dec a
    bra moved
no_up:
    lda title_edges
    and #PAD_DOWN
    beq no_down
    lda f:CM_SUBJ
    inc a
    cmp party_n
    bcc moved
    lda #0
moved:
    sta f:CM_SUBJ
    bra wait
no_down:
    lda title_edges
    and #PAD_B
    beq no_b
    lda f:CM_TAB
    beq leaves
    dec a                       ; the last one taken, back
    sta f:CM_TAB
    jsr or_compose
    jmp wait
leaves:
    jmp ms_close
no_b:
    jsr pressed_a
    beq to_wait
    lda f:CM_SUBJ
    jsr or_is_taken
    bcs to_wait                    ; taken already: RM2k plays a sound
    rep #$20
.a16
    lda f:CM_TAB
    and #$00FF
    tax
    sep #$20
.a8
    lda f:CM_SUBJ
    sta f:or_taken, x
    lda f:CM_TAB
    inc a
    sta f:CM_TAB
    cmp party_n
    bcc not_all
    lda #1
    sta f:CM_LEVEL
    lda #0
    sta f:CM_SUBJ
not_all:
    jsr or_compose
to_wait:
    jmp wait

    ; --- the question ---
question:
    lda title_edges
    and #(PAD_UP | PAD_DOWN)
    beq no_arrow
    lda f:CM_SUBJ
    eor #1
    bra moved
no_arrow:
    lda title_edges
    and #PAD_B
    bne redo
    jsr pressed_a
    beq to_wait
    lda f:CM_SUBJ
    bne redo
    jsr or_apply
    jmp ms_close
redo:
    jsr start_over
    bra to_wait

start_over:
    lda #0
    sta f:CM_SUBJ
    sta f:CM_TAB
    sta f:CM_LEVEL
    jmp or_compose

; Whether A was just pressed, in A with Z.
pressed_a:
    lda pad_a_prev
    eor #$FF
    and pad_a
    rts
.endproc

; Whether the member in place A of the party is taken: carry set if so.
.proc or_is_taken
.a8
.i16
    pha
    ldx #0
other:
    txa
    cmp f:CM_TAB
    bcs no
    lda f:or_taken, x
    cmp 1, s
    beq yes                     ; with the carry set
    inx
    bra other
no:
    pla
    clc
    rts
yes:
    pla
    sec
    rts
.endproc

; The two lists, and the question's answers when it is up.
.proc or_compose
.a8
.i16
    jsl f:tl_clear + FAST
    lda #0
left:
    pha
    jsr or_is_taken
    bcs no_name
    lda 1, s
    ldy #OR_LEFT_POS
    jsr name
no_name:
    pla
    inc a
    cmp party_n
    bcc left
    lda #0
right:
    cmp f:CM_TAB
    bcs listed
    pha
    ldy #OR_RIGHT_POS
    jsr name_taken
    pla
    inc a
    bra right
listed:
    lda f:CM_LEVEL
    beq ready
    rep #$20
.a16
    lda #OR_QUESTION_POS
    ldx #OR_TXT_CONFIRM
    ldy #OR_WORD_CELLS
    jsr ms_words
.a8
    rep #$20
.a16
    lda #(OR_QUESTION_POS + 128)
    ldx #OR_TXT_REDO
    ldy #OR_WORD_CELLS
    jsr ms_words
.a8
ready:
    rts

; The name of the member taken in place A, on line A of the list at Y.
name_taken:
    jsr line
    lda f:or_taken, x
    bra of_member
; The name of member A of the party, on its line of the list at Y.
name:
    jsr line
    txa
of_member:
    rep #$20
.a16
    and #$00FF
    tax
    lda party, x
    and #$00FF
    asl a
    tax
    jsl f:actor_name_txt        ; renames included: actor_names.s
    tax
    lda f:CM_T0
    ldy #OR_NAME_CELLS
    jmp ms_words
.a8

; `CM_T0`, where line A of the list at Y starts, and X, the line.
line:
    rep #$20
.a16
    and #$00FF
    tax
    xba
    lsr a                       ; two rows each
    sta f:CM_T0
    tya
    clc
    adc f:CM_T0
    sta f:CM_T0
    sep #$20
.a8
    rts
.endproc

; The cursor where it goes, off where it was: each is the rows of BG1's
; tilemap it changes, the question's with its window. In the vblank, or with
; the screen off.
.proc or_bar
.a8
.i16
    lda f:CM_LEVEL
    beq in_lists
    lda #PARTY_MAX              ; the question's two go after the members'
    .assert PARTY_MAX = MENU_ROWS_PARTY, error, "the order screen has another cursor per member"
in_lists:
    clc
    adc f:CM_SUBJ
    sta f:CM_BAR_WANT
    cmp f:CM_BAR_ON
    beq ready
    lda f:CM_BAR_ON
    cmp #$FF
    beq paint
    jsr at
.a16
    ; Off: the same rows of the arrangement, whose bytes are twice its
    ; words.
    lda f:or_bars, x
    asl a
    jsr rows
.a8
paint:
    lda f:CM_BAR_WANT
    sta f:CM_BAR_ON
    jsr at
.a16
    lda f:or_bars + 4, x
    jsr rows
.a8
ready:
    rts

; X at cursor A's record, six bytes. Returns in A16.
at:
    rep #$20
.a16
    and #$00FF
    asl a
    sta f:CM_T0
    asl a
    adc f:CM_T0
    tax
    rts

; The rows of the cursor at X, from A16 bytes into the arrangement. Returns
; in A8.
rows:
    clc
    adc #.loword(or_layout)
    sta A1T0L
    lda f:or_bars + 2, x
    sta DAS0L
    lda f:or_bars, x
    clc
    adc #CM_BG1_MAP
    tay
    sep #$20
.a8
    lda #^or_layout
    sta A1B0
    jmp ms_to_vram
.endproc

; The party in the order taken —`Scene_Order::Confirm`, which takes everyone
; out and puts them in again—, and the hero drawn as who leads it now, as
; `change_party` does: both write RAM, which the map comes back with.
.proc or_apply
.a8
.i16
    ldx #0
who:
    phx
    rep #$20
.a16
    lda f:or_taken, x
    and #$00FF
    tax
    sep #$20
.a8
    lda party, x
    plx
    sta f:CM_T0, x
    inx
    cpx party_n
    bcc who
    dex
put:
    lda f:CM_T0, x
    sta party, x
    dex
    bpl put
    CALL0 pick_hero_graphic
    CALL0 apply_tint
    rts
.endproc
.endif ; ORDER_SCREEN
.popseg
