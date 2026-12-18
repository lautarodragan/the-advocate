; --- an actor's name, which `ChangeHeroName` changes ------------------------
;
; The names an actor can have are all known when building: the database's
; and the literals of the game's `ChangeHeroName`s, which the event compiler
; numbers from one —`renames` in its indices— and the converter writes as
; texts of the cartridge's text table, `name_txt`, and as rows of
; `slot_actor_text`, from `SLOT_TEXT_ROWS` on. So what changes at run time is
; one byte per actor that some `ChangeHeroName` renames —`name_actor` says
; which, in order—: which of those names it carries, 0 the database's.
;
; Everything that draws a name asks here: the battle, the equipment and
; skills screens and the level up through `actor_name_txt`, the menu and the
; slot screen through `actor_name_row`, and the `\N[n]` of a message through
; `msg_name_mark`. A cartridge whose game renames no one carries no byte and
; no table, and each of these answers the database's name.
;
; **A name the player typed**, with the name screen, is the one that may not
; be among those: then its byte is `NAME_TYPED` and its letters are in
; `TYPED_NAMES`. Whoever asks for a text number gets one past the
; cartridge's, of the ones the converter writes over those letters, one per
; length —`typed_texts` in rm2k-snes-mapdata—, and writes it as any other;
; the menu and the slot screen, whose rows are in ROM, are handed a strip:
; `typed_strip`.

NAME_TYPED = $FF                ; `ACTOR_NAME`, with a name nobody wrote
NAME_STRIP_LETTERS = 16

.if ::NAME_SLOTS > 0
.pushseg
.segment "FARBSS"
; Which rename each renamed actor carries, by its place in `name_actor`: 0
; the database's name, k the k-th of `name_txt`. It travels in the save,
; before the experience —see `save_table`—, and reset clears it.
ACTOR_NAME: .res NAME_SLOTS
.if ::NAME_SCREEN > 0
; And the names the player typed, for the first `NAME_SCREEN` places, which
; are the actors they can name: the length and the letters, as the screens'
; texts. It travels in the save, and reset clears it, only so that a save does
; not carry what the RAM had.
TYPED_NAMES: .res NAME_SCREEN * TYPED_BYTES
; The strip of the last name `actor_name_row_*` was asked for, padded, if it
; was a typed one, which the byte says: see `typed_strip`.
NAME_STRIP:    .res NAME_STRIP_LETTERS
NAME_STRIP_ON: .res 1
.endif
.popseg
.endif
.assert MENU_NAME_COLS <= NAME_STRIP_LETTERS && SLOT_NAME_COLS <= NAME_STRIP_LETTERS, error, "a typed name's strip is shorter than the screens read"

; Where the names are in a saved game, for the slot screen, which shows the
; saved leader's: `NAME_SLOTS` bytes —`SAVE_BYTES` adds them— right before
; the experience, which goes last.
SAVE_NAMES = SAVE_BYTES - EXP_K * 4 - NAME_SLOTS
; And the typed ones' letters, before the faces: `SAVE_FACES`.
SAVE_TYPED = SAVE_NAMES - FACE_ACTORS_N - NAME_SCREEN * TYPED_BYTES

; How many letters of a name a message writes at most: past the window's
; width it is cut anyway, and this keeps the line's length in its byte.
NAME_LETTERS_MAX = 32

.pushseg
; In `FAR3`, the fourth code bank: every door in is a `jsl` or a `jml`, and
; it calls nothing in bank 1. It was in bank 1, which had more room than
; `FAR2` —Sunset over Imdahl, which renames its hero, overflowed `FAR2` by
; fourteen bytes with it there—, until it and the shop's party together
; overflowed bank 1 in A Blurred Line's MSU test cartridge (2026-10-15).
.segment "FAR3"

; X16: an actor times two, as `actor_txt` is indexed. Returns in A16 the
; text number of the name it carries now, or $FFFF if the cartridge has no
; text for it. It is `lda f:actor_txt, x` with the renames, and it keeps X
; and Y. Any data bank.
.proc actor_name_txt
.a16
.i16
.if ::NAME_SLOTS > 0
    phx
    txa
    lsr a                       ; the actor
    jsr name_place
    bcs own
    lda f:ACTOR_NAME, x
    and #$00FF
    beq own                     ; the database's
.if ::NAME_SCREEN > 0
    cmp #NAME_TYPED
    beq typed
.endif
    asl a
    tax
    lda f:name_txt - 2, x       ; renames count from one
    plx
    rtl
.if ::NAME_SCREEN > 0
typed:
    txa
    asl a
    asl a
    asl a
    asl a                       ; `TYPED_BYTES` each, and as many texts
    tax
    lda f:TYPED_NAMES, x
    and #$00FF                  ; its length
    phx
    clc
    adc 1, s
    plx
    plx
    clc
    adc #TYPED_TXT
    rtl
.endif
own:
    plx
.endif
    lda f:actor_txt, x
    rtl
.endproc

; A8: an actor below `SLOT_ACTORS_N`. Returns in A8 the row of
; `slot_actor_text` its name is in: its own, or a rename's. `_now` is the
; name it carries, which the menu shows; `_saved`, the one in the saved game
; of slot `slot`, which the slot screen shows —RM2k's save screen shows the
; leader's name as it was saved—. Both keep X and Y. Any data bank.
.proc actor_name_row_saved
.a8
.i16
.if ::NAME_SLOTS > 0
    phx
    pha
    jsr name_place_a8
    bcs own
    phb
    lda slot
    clc
    adc #SRAM_BANK
    pha
    plb
    lda SRAM_DATA + SAVE_NAMES, x ; the data bank is the slot's: absolute
.if ::NAME_SCREEN > 0
    cmp #NAME_TYPED
    bne known
    rep #$20
.a16
    lda #(SRAM_DATA + SAVE_TYPED)
    jsr name_strip
.a8
    lda #0                      ; the row is the actor's own
known:
.endif
    plb
    cmp #0                      ; `plb` left the flags of the bank
    bra row
own:
    lda #0
row:
    ; A: the rename, 0 none.
    beq database
    clc
    adc #SLOT_TEXT_ROWS - 1
    sta 1, s                    ; over the actor
database:
    pla                         ; the actor's own row, or the rename's
    plx
.endif
    rtl
.endproc

.proc actor_name_row_now
.a8
.i16
.if ::NAME_SLOTS > 0
    phx
    pha
    jsr name_place_a8
    bcs own
    lda f:ACTOR_NAME, x
.if ::NAME_SCREEN > 0
    cmp #NAME_TYPED
    bne which
    phb
    lda #^TYPED_NAMES
    pha
    plb
    rep #$20
.a16
    lda #.loword(TYPED_NAMES)
    jsr name_strip
.a8
    plb
    lda #0                      ; the row is the actor's own
.endif
    bra which
own:
    lda #0
which:
.if ::NAME_SCREEN > 0
    cmp #0                      ; the question above left its own flags
.endif
    jmp actor_name_row_saved::row
.else
    rtl
.endif
.endproc

.if ::NAME_SLOTS > 0
; A8: an actor. Returns its place in `name_actor` in X, with C clear, or C set
; if no `ChangeHeroName` renames it. Keeps A.
.proc name_place_a8
.a8
.i16
    pha
    rep #$20
.a16
    and #$00FF
    jsr name_place
    sep #$20
.a8
    pla                         ; `pla` keeps C
    rts
.endproc

; A16: an actor. Returns its place in `name_actor` in X, with C clear, or C
; set. Clobbers A.
.proc name_place
.a16
.i16
    ldx #0
other:
    cpx #NAME_SLOTS * 2
    bcs none
    cmp f:name_actor, x
    beq found
    inx
    inx
    bra other
found:
    txa
    lsr a                       ; an even number: C clear
    tax
none:
    rts
.endproc
.endif

.if ::NAME_SCREEN > 0
; The strip of a typed name, in `NAME_STRIP`: A16 the typed names' address in
; the data bank —the RAM's, or a saved game's—, X the place. Returns in A8.
; Keeps Y.
.proc name_strip
.a16
.i16
    phy
    pha
    txa
    asl a
    asl a
    asl a
    asl a                       ; `TYPED_BYTES` each
    clc
    adc 1, s
    ply
    tay
    sep #$20
.a8
    ldx #NAME_STRIP_LETTERS
    lda #' '
pad:
    sta f:NAME_STRIP - 1, x
    dex
    bne pad
    lda a:0, y                  ; how many letters
    beq done
    cmp #NAME_STRIP_LETTERS     ; a save's: it is never more, and the strip
    bcs done                    ; has no room for it
    sta f:NAME_STRIP_ON         ; counted there, and then left at one
letter:
    iny
    lda a:0, y
    sta f:NAME_STRIP, x
    inx
    lda f:NAME_STRIP_ON
    dec a
    sta f:NAME_STRIP_ON
    bne letter
done:
    lda #1
    sta f:NAME_STRIP_ON
    ply
    rts
.endproc
.assert TYPED_BYTES = 16, error, "name_strip takes four shifts per typed name"

; After `actor_name_row_*` and the row it answered: `msg_ptr` at the name the
; player typed, if it was one. Once: the next name has to ask again. Keeps X
; and Y.
.proc typed_strip
.a8
.i16
    lda f:NAME_STRIP_ON
    beq known
    lda #0
    sta f:NAME_STRIP_ON
    rep #$20
.a16
    lda #.loword(NAME_STRIP)
    sta msg_ptr
    sep #$20
.a8
    lda #^NAME_STRIP
    sta msg_ptr + 2
known:
    rtl
.endproc
.endif

; `ChangeHeroName`: OP_CHANGE_NAME's two operands —the actor's place in
; `name_actor` and the rename, from one—, read with Y at them, and Y past
; them on return. A cartridge with no renames never emits it.
.proc change_name
.a8
.i16
.if ::NAME_SLOTS > 0
    lda [code_ptr], y           ; the place
    iny
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda [code_ptr], y           ; the rename
    sta f:ACTOR_NAME, x
.endif
    iny
    rtl
.endproc

; No one renamed: at reset, before loading the save, which overwrites it.
; And no face changed: it ends in `actor_faces_clear`, which reset would
; otherwise call on its own from bank 0.
.proc actor_names_clear
.a8
.i16
.if ::NAME_SLOTS > 0
    ldx #NAME_SLOTS - 1
other:
    lda #0
    sta f:ACTOR_NAME, x
    dex
    bpl other
.endif
.if ::NAME_SCREEN > 0
    ldx #(NAME_SCREEN * TYPED_BYTES - 1)
letter:
    lda #0
    sta f:TYPED_NAMES, x
    dex
    bpl letter
    sta f:NAME_STRIP_ON
.endif
    jmp actor_faces_clear
.endproc

; --- a name in a message -------------------------------------------------------
;
; `MESSAGE_NAME`, from `msg_letter`, which jumps here with `msg_ptr` on the
; actor that follows it: 0 the leader. Answers like `msg_letter` —the next
; letter in A, with an `rtl`— and keeps X, which is the composer's count.
;
; The name's letters are handed out by pointing `msg_ptr` at its text, in the
; cartridge's text table, and coming back to the line after the last one:
; where the line goes on waits in `MSG_DIGITS`, which a name does not need,
; and `MSG_DIGITS_N` counts the letters left with bit 7 set, so that
; `msg_letter` tells them from digits. `message_tick` clears it at each
; line's start, like the digits.
;
; The converter counted the name as **one** letter of the line, so the line
; grows here by the rest, as with a variable's digits, and the composer cuts
; at the window's edge what passes it: RM2k does not wrap a line a name makes
; too long either. An empty name —the leader of an empty party, which
; easyrpg writes as nothing— is not a letter, as a wait is not: the line
; loses the one counted and the next letter goes.
.proc msg_name_mark
.a8
.i16
    ldy #0
    lda [msg_ptr], y            ; the actor
    rep #$20
.a16
    inc msg_ptr
    bne same_bank
    sep #$20
.a8
    inc msg_ptr + 2
same_bank:
    sep #$20
.a8
    phx
    cmp #0                      ; the `sep` left its own flags
    bne by_number
    lda party_n
    beq nothing                 ; no one leads
    lda party
by_number:
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    jsl f:actor_name_txt
    cmp #$FFFF
    sep #$20
.a8
    beq nothing                 ; no text for it
    tax
    lda f:item_txt_n, x
    beq nothing
    cmp #NAME_LETTERS_MAX + 1
    bcc fits
    lda #NAME_LETTERS_MAX
fits:
    pha
    dec a                       ; the one the converter already counted
    clc
    adc f:msg_length
    bcc in_byte
    lda #$FF                    ; past the edge long before this
in_byte:
    sta f:msg_length
    pla
    ora #$80                    ; letters of a name, and not digits
    sta f:MSG_DIGITS_N
    ; Where the line goes on, and the name's text in its place.
    rep #$20
.a16
    lda msg_ptr
    sta f:MSG_DIGITS
    sep #$20
.a8
    lda msg_ptr + 2
    sta f:MSG_DIGITS + 2
    lda f:item_txt_lo, x
    sta msg_ptr
    lda f:item_txt_hi, x
    sta msg_ptr + 1
    lda f:item_txt_bk, x
    sta msg_ptr + 2
    plx
    jml f:msg_letter            ; its first letter
nothing:
    plx
    lda f:msg_length            ; it is not a letter
    dec a
    sta f:msg_length
    lda f:msg_col
    cmp f:msg_length
    bcs blank
    jml f:msg_letter
blank:
    lda #0                      ; a space, which draws nothing: the line is over
    rtl
.endproc

; A name's next letter, from `msg_letter`, with `MSG_DIGITS_N` in A: see
; `msg_name_mark`. After the last one `msg_ptr` goes back to the line.
; Clobbers Y.
.proc msg_name_letter
.a8
.i16
    dec a                       ; one fewer to hand out
    cmp #$80
    bne more
    lda #0                      ; this is the last
more:
    sta f:MSG_DIGITS_N
    ldy #0
    lda [msg_ptr], y
    sec
    sbc #' '                    ; the font is the ASCII minus 32
.if .defined(::FONT_SCREEN_LETTERS)
    ; The name is the text screens' text, and a Latin-1 letter there is its
    ; glyph, `FONT_LETTERS_AT` + k; the composer takes the window's letter
    ; k as 96 + k and moves it there itself —`compose_char`—. Without this
    ; a name's letter lands that many glyphs further on: Unamë's `ë` drew
    ; another letter, and nothing failed. A name carries no icon, the
    ; glyphs between. A cartridge whose screens carry no letter has no
    ; `FONT_SCREEN_LETTERS`: its names have none past the icons, and it is
    ; what it was before the screens drew letters.
    cmp #FONT_LETTERS_AT
    bcc not_a_letter
    sbc #(FONT_LETTERS_AT - FONT_CONSOLE_GLYPHS) ; the carry is set
not_a_letter:
.endif
    pha
    rep #$20
.a16
    inc msg_ptr
    bne same_bank
    sep #$20
.a8
    inc msg_ptr + 2
same_bank:
    sep #$20
.a8
    lda f:MSG_DIGITS_N
    bne still
    rep #$20
.a16
    lda f:MSG_DIGITS
    sta msg_ptr
    sep #$20
.a8
    lda f:MSG_DIGITS + 2
    sta msg_ptr + 2
still:
    pla                         ; the letter: the flags are not looked at
    rtl
.endproc

.popseg
