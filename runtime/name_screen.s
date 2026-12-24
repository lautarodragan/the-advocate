.if ::NAME_SCREEN > 0
.pushseg

; --- the name screen: `EnterHeroName` -----------------------------------------
;
; `Scene_Name`: the face's window, empty, the name's and the keyboard's. It
; is opened by `OP_ENTER_NAME` from the interpreter, like the shop: the screen
; blocks inside the page, it costs no tick, and on leaving the map comes back
; and the page goes on. It is a text screen —see text_screens.s—: the letters
; go on BG2, composed by the text layer, and the windows and the two cursors
; on BG1, with the shop's base. What it draws, and where, is the converter's:
; `name_screen.rs` in rm2k-snes-screens. Why it has no face and no symbols,
; there too.
;
; **The keys are RPG_RT's**, 2015's where its versions part: the arrows wrap
; around within the row and the column and stop on the blank places too; A
; types, a blank place types a space, and past twelve letters nothing; B
; takes one letter and never leaves; and the button ends with what is typed,
; or, with nothing, puts the actor's present name back and stays.
;
; **What is typed** is looked up among the names the cartridge knows for that
; actor —the `ChangeHeroName`s', the ones a branch asks for, the database's—
; and, if it is one, the actor carries its number, as after a
; `ChangeHeroName`: that is what a `ConditionalBranch` compares. Only a name
; nobody wrote keeps its letters: see actor_names.s.
;
; Everything here goes in a loose segment, with the data bank at 0, and only in a
; cartridge whose game opens it.

.segment "FARBSS"
NM_PLACE:   .res 1              ; the actor's place in `name_actor`
NM_ROW:     .res 1              ; where the keyboard's cursor is
NM_COL:     .res 1
NM_N:       .res 1              ; how many letters are typed
NM_TEXT:    .res NM_LETTERS     ; and which, as the screens' texts
NM_WHOLE:   .res 1              ; nonzero: they are the actor's present name,
                                ; untouched since it was put there
NM_KEY_AT:  .res 1              ; the cursor painted on the keyboard
NM_NAME_AT: .res 1              ; and on the name; $FF none

.segment "LOOSE_name_screen"
NM_NO_CURSOR = $FF
NM_PLACES = NM_ROWS * NM_COLUMNS
NM_MARK = '_'                   ; a place of the name with no letter yet

; The screen, with Y on the opcode's operands —the actor's place, and whether
; the name they have goes in already typed—. It returns when the player
; leaves, with Y past them.
.proc name_screen
.a8
.i16
    lda [code_ptr], y
    sta f:NM_PLACE
    iny
    phy
    lda #0
    sta f:NM_ROW
    sta f:NM_COL
    sta f:NM_N
    sta f:NM_WHOLE
    lda [code_ptr], y
    beq empty
    jsr nm_present
empty:
    lda #$80
    sta INIDISP
    stz HDMAEN
    stz TM
    jsl f:items_bank_upload
    jsr nm_upload
    jsr nm_keyboard
    jsr nm_name
    CALL0 scr_upload
    lda #NM_NO_CURSOR
    sta f:NM_KEY_AT
    sta f:NM_NAME_AT
    jsr nm_key_cursor
    jsr nm_name_cursor
    lda #(SLOT_VRAM / 4096 * 16 + NM_VRAM / 4096)
    jsl f:screen_ppu_on         ; BG2 and BG1, the windows with their base
    lda #1
    sta menu_open
wait:
    CALL0 wait_vblank
    CALL0 read_pad              ; the pad before the DMA: see the equipment screen
    ; The keyboard's cursor is on no text that changes: it moves in the
    ; vblank after the key. The name's goes with its letters, which arrive
    ; some frames after it: see `tl_settled`.
    jsr nm_key_cursor
    jsl f:tl_settled + FAST
    bcc name_waits
    jsr nm_name_cursor
name_waits:
    CALL0 scr_upload
    lda pad
    eor pad_prev
    and pad
    sta title_edges
    and #(PAD_UP | PAD_DOWN | PAD_LEFT | PAD_RIGHT)
    beq no_arrow
    jsr nm_move
    bra wait
no_arrow:
    lda title_edges
    and #PAD_B
    beq no_b
    lda f:NM_N
    beq wait                    ; nothing to take: it does not leave
    dec a
    sta f:NM_N
    bra changed
no_b:
    lda pad_a
    beq wait
    lda pad_a_prev
    bne wait                    ; it was already held: not an edge
    jsr nm_key
    cmp #0
    beq done
    pha
    lda f:NM_N
    cmp #NM_LETTERS
    bcs full
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    inc a
    sta f:NM_N
    pla
    sta f:NM_TEXT, x
changed:
    lda #0
    sta f:NM_WHOLE
    jsr nm_name
    jmp wait
full:
    pla
    jmp wait
done:
    lda f:NM_N
    bne leaves
    jsr nm_present              ; with nothing typed, the name they have
    jsr nm_name
    jmp wait
leaves:
    lda f:NM_WHOLE
    bne same                    ; what they were called already
    jsr nm_keep
same:
    ; A row still being typeset would go on on the map, over the battle
    ; animation's buffer, which is the stage: here the player can leave right
    ; after a letter.
    stz tl_on
    ply
    iny
    rtl
.endproc

; The arrows of `title_edges`, one: the cursor moves a place and wraps
; around. The button is one place wide for the arrows, though it is on two of
; the keyboard's.
.proc nm_move
.a8
.i16
    lda title_edges
    and #PAD_UP
    beq no_up
    lda f:NM_ROW
    bne one_up
    lda #NM_ROWS
one_up:
    dec a
    bra row
no_up:
    lda title_edges
    and #PAD_DOWN
    beq no_down
    lda f:NM_ROW
    inc a
    cmp #NM_ROWS
    bcc row
    lda #0
row:
    sta f:NM_ROW
    rts
no_down:
    jsr nm_key
    cmp #0                      ; on the button: from its near edge
    bne letter
    lda title_edges
    and #PAD_LEFT
    bne button_left
    lda #0
    bra column
button_left:
    lda #(NM_COLUMNS - NM_DONE_PLACES - 1)
    bra column
letter:
    lda title_edges
    and #PAD_LEFT
    beq right
    lda f:NM_COL
    bne one_left
    lda #NM_COLUMNS
one_left:
    dec a
    bra column
right:
    lda f:NM_COL
    inc a
    cmp #NM_COLUMNS
    bcc column
    lda #0
column:
    sta f:NM_COL
    rts
.endproc

; The place the cursor is on, in A8 and in X, counted row by row.
.proc nm_at
.a8
.i16
    lda f:NM_ROW
    rep #$20
.a16
    and #$00FF
    sta temp
    asl a
    asl a
    adc temp
    asl a                       ; ten a row
    sta temp
    lda f:NM_COL
    and #$00FF
    clc
    adc temp
    tax
    sep #$20
.a8
    rts
.endproc
.assert NM_COLUMNS = 10, error, "nm_at counts ten places a row"

; What that place types, in A8: zero, the button.
.proc nm_key
.a8
.i16
    jsr nm_at
    lda f:nm_keys, x
    rts
.endproc

; --- the name -----------------------------------------------------------------

; The text number of the name the actor has now, in X.
.proc nm_present_text
.a8
.i16
    jsr nm_actor
    jsl f:actor_name_txt
    tax
    sep #$20
.a8
    rts
.endproc

; The actor, times two in X, as `actor_txt` is indexed. Returns in A16.
.proc nm_actor
.a8
.i16
    lda f:NM_PLACE
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:name_actor, x
    asl a
    tax
    rts
.endproc

; The name the actor has now, typed: its first twelve letters, if it is
; longer. Leaving without touching it keeps it whole: `NM_WHOLE`.
.proc nm_present
.a8
.i16
    jsr nm_present_text
    jsr nm_point
    lda f:item_txt_n, x
    cmp #NM_LETTERS + 1
    bcc fits
    lda #NM_LETTERS
fits:
    sta f:NM_N
    ldy #NM_LETTERS - 1
    ldx #NM_LETTERS - 1
letter:
    lda [msg_ptr], y            ; past its end, letters nobody reads
    sta f:NM_TEXT, x
    dey
    dex
    bpl letter
    lda #1
    sta f:NM_WHOLE
    rts
.endproc

; `msg_ptr` at text X. Keeps X.
.proc nm_point
.a8
.i16
    lda f:item_txt_lo, x
    sta msg_ptr
    lda f:item_txt_hi, x
    sta msg_ptr + 1
    lda f:item_txt_bk, x
    sta msg_ptr + 2
    rts
.endproc

; What is typed is the actor's name from here on. The `ChangeHeroName`s' and
; the ones a branch asks for go before the database's: the converter writes
; a name without what the screens do not draw, and if two are the same as
; written, the one a branch asks for is the one the player means.
.proc nm_keep
.a8
.i16
    ldx #0
rename:
    cpx #NAMES_N
    bcs database
    lda f:name_whose, x
    cmp f:NM_PLACE
    bne next
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:name_txt, x
    tax
    sep #$20
.a8
    jsr nm_same
    plx                         ; keeps C
    bcc next
    txa
    inc a                       ; they count from one
    bra number
next:
    inx
    bra rename
database:
    jsr nm_actor
.a16
    lda f:actor_txt, x
    tax
    sep #$20
.a8
    jsr nm_same
    lda #0
    bcs number
    ; Nobody's: its letters, in the actor's place.
    lda f:NM_PLACE
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    tax
    sep #$20
.a8
    lda f:NM_N
    sta f:TYPED_NAMES, x
    ldy #NM_LETTERS
    phx
    ldx #0
letter:
    lda f:NM_TEXT, x
    inx
    phx
    pha
    rep #$20
.a16
    txa
    clc
    adc 4, s                    ; the place's
    tax
    sep #$20
.a8
    pla
    sta f:TYPED_NAMES, x
    plx
    dey
    bne letter
    plx
    lda #NAME_TYPED
number:
    pha
    lda f:NM_PLACE
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    pla
    sta f:ACTOR_NAME, x
    rts
.endproc
.assert TYPED_BYTES = 16 && NM_LETTERS < TYPED_BYTES, error, "nm_keep takes four shifts per typed name"

; Carry set if text X is what is typed, letter by letter and case included.
; Something is. Clobbers X and Y.
.proc nm_same
.a8
.i16
    lda f:item_txt_n, x
    cmp f:NM_N
    bne no
    jsr nm_point
    ldy #0
    ldx #0
letter:
    lda [msg_ptr], y
    cmp f:NM_TEXT, x
    bne no
    iny
    inx
    txa
    cmp f:NM_N
    bne letter
    sec
    rts
no:
    clc
    rts
.endproc

; --- what it draws --------------------------------------------------------------

; The windows, with the screen off and after the screen's bank: their
; colours after the text's, their tiles with their own base, like the shop's,
; and their tilemap.
.proc nm_upload
.a8
.i16
    lda #ITEM_BORDER_CGRAM
    sta CGADD
    rep #$20
.a16
    lda #.loword(nm_cgram)
    sta A1T0L
    lda #(NM_COLORS * 2)
    sta DAS0L
    sep #$20
.a8
    lda #^nm_cgram
    sta A1B0
    stz DMAP0
    lda #$22
    sta BBAD0
    lda #$01
    sta MDMAEN
    jsr nm_to_vram
    rep #$20
.a16
    lda #NM_VRAM
    sta VMADDL
    lda #.loword(nm_tiles)
    sta A1T0L
    lda #(NM_TILES * 64)
    sta DAS0L
    sep #$20
.a8
    lda #^nm_tiles
    sta A1B0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda #NM_MAP
    sta VMADDL
    lda #.loword(nm_map)
    sta A1T0L
    lda #NM_PATCHES_OFS
    sta DAS0L
    sep #$20
.a8
    lda #^nm_map
    sta A1B0
    lda #$01
    sta MDMAEN
    rts
.endproc
.assert NM_MAP = ITEM_BORDER_MAP, error, "screen_ppu_on points BG1 at the items' tilemap"

; Channel 0 from a block to the VRAM, word by word.
.proc nm_to_vram
.a8
.i16
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    rts
.endproc

; The keyboard's letters, each in its cell, and the button. Once: they do
; not change.
.proc nm_keyboard
.a8
.i16
    stz temp + 1                ; in white
    ldx #0
key:
    lda f:nm_keys, x
    beq button
    cmp #' '
    beq blank
    phx
    pha
    jsr nm_cell
    pla
    jsl f:tl_letter + FAST
    plx
blank:
    inx
    bra key
button:
    rep #$20
.a16
    lda #((NM_KEYS_ROW + 2 * (NM_ROWS - 1)) * 64 + NM_DONE_COL * 2)
    sta pick_table
    lda #.loword(nm_done)
    sta msg_ptr
    sep #$20
.a8
    lda #^nm_done
    sta msg_ptr + 2
    lda #NM_DONE_N
    sta temp
    lda #255
    sta comp_dup + 3            ; without a cap
    jsl f:tl_text_at + FAST
    rts
.endproc

; `pick_table` at place X's cell. Clobbers A and X.
.proc nm_cell
.a8
.i16
    rep #$20
.a16
    lda #(NM_KEYS_ROW * 64)
    sta pick_table
    txa
row:
    cmp #NM_COLUMNS
    bcc column
    sbc #NM_COLUMNS
    tax
    lda pick_table
    clc
    adc #128                    ; two cell rows
    sta pick_table
    txa
    bra row
column:
    tax
    lda f:nm_key_cols, x
    and #$00FF
    asl a
    adc pick_table
    sta pick_table
    sep #$20
.a8
    rts
.endproc

; The name: its letters, each in its place, and a mark on the ones left. A
; letter written takes out the one its place had: see `tl_drop_at`.
.proc nm_name
.a8
.i16
    ldx #0
place:
    txa
    cmp f:NM_N
    bcs mark
    lda f:NM_TEXT, x
    bra letter
mark:
    lda #NM_MARK
letter:
    phx
    jsl f:nm_letter
    plx
    inx
    cpx #NM_LETTERS
    bcc place
    rts
.endproc

; Letter A8 in place X of the name, which is twelve pixels wide and not whole
; cells: a run of its own at that pixel, by the text layer's way of writing a
; number from the right, `tl_right`, whose return is this one's.
.proc nm_letter
.a8
.i16
    sec
    sbc #' '
    sta f:$7E0000 + TL_DIG
    tl_enter
    rep #$20
.a16
    stz TL_IDLE_DONE
    stz TL_T1                   ; in white
    lda #1
    sta TL_DIG_N
    txa
    asl a
    asl a
    sta TL_T0
    asl a
    adc TL_T0                   ; twelve pixels each
    adc #NM_NAME_X
    sta TL_T0
    lda #(NM_NAME_ROW * 64)
    sta pick_table
    jml f:tl_right::at_x + FAST
.endproc
.assert NM_NAME_DX = 12, error, "nm_letter's places are twelve pixels"

; --- the cursors ----------------------------------------------------------------

; In the vblank, or with the screen off: each cursor where it has to be, if
; it is not.
.proc nm_key_cursor
.a8
.i16
    jsr nm_at
    txa
    cmp f:NM_KEY_AT
    beq there
    pha
    lda f:NM_KEY_AT
    jsr nm_erase
    pla
    sta f:NM_KEY_AT
    jmp nm_paint
there:
    rts
.endproc

; The name's, on the next letter's place: none when it is full.
.proc nm_name_cursor
.a8
.i16
    lda f:NM_N
    cmp #NM_LETTERS
    bcs full
    adc #NM_PLACES              ; C is clear
    bra where
full:
    lda #NM_NO_CURSOR
where:
    cmp f:NM_NAME_AT
    beq there
    pha
    lda f:NM_NAME_AT
    jsr nm_erase
    pla
    sta f:NM_NAME_AT
    jmp nm_paint
there:
    rts
.endproc

; Cursor A8's cells as the windows have them, and with it on. `NM_NO_CURSOR`
; is none.
.proc nm_erase
.a8
.i16
    cmp #NM_NO_CURSOR
    beq none
    jsr nm_record
.a16
    lda f:nm_bars, x
    asl a
    sta temp
    lda #64                     ; the map's own rows
    sta temp + 2
    jmp nm_cells
.a8
none:
    rts
.endproc

.proc nm_paint
.a8
.i16
    cmp #NM_NO_CURSOR
    beq none
    jsr nm_record
.a16
    lda f:nm_bars + 4, x
    clc
    adc #NM_PATCHES_OFS
    sta temp
    lda f:nm_bars + 2, x        ; one row right after the other
    sta temp + 2
    jmp nm_cells
.a8
none:
    rts
.endproc

; Cursor A8's record in `nm_bars`, in X. Returns in A16.
.proc nm_record
.a8
.i16
    rep #$20
.a16
    and #$00FF
    asl a
    sta temp
    asl a
    adc temp                    ; six bytes each
    tax
    rts
.endproc

; The two rows of cells of the cursor whose record is X, from `temp` into
; `nm_map`'s block, the second one `temp + 2` bytes after. Returns in A8.
.proc nm_cells
.a16
.i16
    sep #$20
.a8
    jsr nm_to_vram
    lda #^nm_map
    sta A1B0
    rep #$20
.a16
    lda #NM_MAP
    jsr row
    lda temp
    clc
    adc temp + 2
    sta temp
    lda #(NM_MAP + 32)
    jsr row
    sep #$20
.a8
    rts
row:
.a16
    clc
    adc f:nm_bars, x
    sta VMADDL
    lda temp
    clc
    adc #.loword(nm_map)
    sta A1T0L
    lda f:nm_bars + 2, x
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    rts
.endproc
.popseg
.endif
