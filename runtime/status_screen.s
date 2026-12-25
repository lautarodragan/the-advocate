; --- the status screen --------------------------------------------------------
;
; `Scene_Status`, RPG Maker 2003's, from the pause menu's Status: the
; command, then whose, on the menu itself. The face, the level, the gold,
; the name, the class, the title and the condition; the HP, the SP and the
; experience; the four parameters with the equipment on, and the five pieces
; of it. Left and right go to the next member, round, and B back to the menu.
; Where each thing goes is `status.rs` in `rm2k-snes-screens`, and what
; differs from RPG_RT's, the divergence
; `the-status-and-the-order-screens` in the book.
;
; **Only a cartridge whose menu has the command carries it**: a 2003 game
; that asks for it, or a 2000 one whose project does. The same goes for the
; order screen, order_screen.s, which shares this segment and the `ms_`
; routines, at the end.
;
; **It is the custom menus' full screen**, as the skills screen —see
; skills_screen.s, which says what of the VRAM is what and how the map comes
; back—, and its scratch, the custom menus' too: `sk_actor`, whose status it
; is; `CM_SUBJ`, which member; `CM_TAB`, nonzero while the face on screen is
; another member's. The face is in objects, over the window: its palette and
; tiles go up in the vblank the text of the new member does.
.pushseg
.if ::STATUS_SCREEN || ::ORDER_SCREEN
.segment "LOOSE_status_screen"
.a8
.i16
.endif

.if ::STATUS_SCREEN
ST_LOW = 5                      ; BG2's palettes: an HP or an SP running low,
ST_FALLEN = 6                   ; and the HP of one who fell
.assert SK_STATE_PALETTE < ST_LOW && ST_FALLEN < 8, error, "the status screen's inks step on another's"
ST_FACE_PALETTE = 7             ; the objects': entries 240 to 255
ST_FACE_SIDE = 6                ; 8x8 objects a side
ST_FACE_OBJECTS = ST_FACE_SIDE * ST_FACE_SIDE
.assert ST_FACE_OBJECTS = FACE_TILES && ST_FACE_OBJECTS .mod 4 = 0, error, "the status screen's face is an object per tile, and whole bytes of the high table"
.assert ITEM_WHITE = 0, error, "the status screen writes its values with an stz"
.assert MENU_ROWS_PARTY >= PARTY_MAX, error, "the status screen goes round members the menu does not show"

; The member `title_sel` is on, as `menu_choose` left it. Called with `jsl`
; and the data bank at 0; returns with the screen off.
.proc status_screen
.a8
.i16
    lda title_sel
    sta f:CM_SUBJ
    lda #1
    sta f:CM_DIRTY              ; the map comes back whole when the menu closes
    stz comp_col + 1            ; what is on, for `eq_parameter`
    lda #^st_record
    ldx #.loword(st_record)
    jsr ms_open
    jsr st_inks
    jsr st_objects
    jsr st_whose
    jsr st_face
    jsr ms_show
wait:
    jsl f:ba_t_vblank
    jsl f:ba_t_pad
    ; The new member's face, once the text of the one before is about to go:
    ; the same question and the same order as the equipment screen's bar.
    lda f:CM_TAB
    beq same_face
    jsl f:tl_settled + FAST
    bcc same_face
    jsr st_face
    lda f:CM_TM
    sta TM
same_face:
    jsr ms_text
    lda pad
    eor pad_prev
    and pad
    sta title_edges
    and #PAD_B
    beq stays
    jmp ms_close
stays:
    lda title_edges
    and #(PAD_LEFT | PAD_RIGHT)
    beq wait
    and #PAD_RIGHT
    beq left
    lda f:CM_SUBJ
    inc a
    cmp party_n
    bcc to
    lda #0
    bra to
left:
    lda f:CM_SUBJ
    bne before
    lda party_n
before:
    dec a
to:
    cmp f:CM_SUBJ
    beq wait                    ; alone
    sta f:CM_SUBJ
    jsr st_whose
    bra wait
.endproc

; Member `CM_SUBJ`: whose status it is, and its text.
.proc st_whose
.a8
.i16
    rep #$20
.a16
    lda f:CM_SUBJ
    and #$00FF
    tax
    sep #$20
.a8
    lda party, x
    sta f:sk_actor
    sta comp_char               ; the equipment screen's actor
    lda #1
    sta f:CM_TAB
.endproc

; The text of `sk_actor`'s status, whole, into the text layer's records.
.proc st_compose
.a8
.i16
    jsl f:tl_clear + FAST
    ; --- what does not depend on whose it is, in red ---
    ldx #0
label:
    phx
    rep #$20
.a16
    lda f:st_labels, x
    sta pick_table
    sep #$20
.a8
    lda f:st_labels + 2, x
    sta comp_dup + 3
    lda #ITEM_RED
    sta temp + 1
    lda #1
    sta f:$7E0000 + TL_BY_REF
    rep #$20
.a16
    lda f:st_labels + 3, x
    tax
    sep #$20
.a8
    jsl f:tl_text + FAST
    rep #$20
.a16
    pla
    clc
    adc #5
    tax
    sep #$20
.a8
    cpx #(5 * ST_LABELS_N)
    bcc label

    ; --- the names ---
    jsr actor2
.a16
    jsl f:actor_name_txt        ; renames included: actor_names.s
    tax
    lda #ST_NAME_POS
    ldy #ST_NAME_CELLS
    jsr ms_words
.a8
.if ::ST_HAS_CLASS
    jsr actor2
.a16
    lda f:st_class_txt, x
    tax
    lda #ST_CLASS_POS
    ldy #ST_CLASS_CELLS
    jsr ms_words
.a8
.endif
    jsr actor2
.a16
    lda f:st_title_txt, x
    tax
    lda #ST_TITLE_POS
    ldy #ST_TITLE_CELLS
    jsr ms_words
.a8
    rep #$20
.a16
    lda #ST_STATE_POS
    sta pick_table
    sep #$20
.a8
    lda #ST_STATE_CELLS
    sta comp_dup + 3
    stz temp + 1
    lda #1
    sta f:$7E0000 + TL_BY_REF
    lda f:sk_actor
    jsl f:menu_state_write

    ; --- the gold, the points and the experience ---
    stz temp + 1
    rep #$20
.a16
    lda gold
    sta f:CM_T0
    lda #ST_GOLD_POS
    sta pick_table
    sep #$20
.a8
    lda gold + 2
    sta f:CM_T0 + 2
    jsr st_right
    lda #0
    jsr st_points
    lda #1
    jsr st_points
    jsr st_experience

    ; --- the parameters, with what is on ---
    lda #0
param:
    pha
    sta comp_or01 + 2
    jsl f:eq_parameter
    rep #$20
.a16
    lda 1, s
    and #$00FF
    xba
    lsr a                       ; two rows each
    clc
    adc #ST_PARAM_POS
    sta pick_table
    lda comp_dup
    jsr st_word_right
.a8
    pla
    inc a
    cmp #4
    bcc param

    ; --- and what is on ---
    lda #0
slot:
    pha
    rep #$20
.a16
    and #$00FF
    xba
    lsr a
    clc
    adc #ST_EQUIP_POS
    sta pick_table
    sep #$20
.a8
    lda 1, s
    jsl f:eq_name_in
    pla
    inc a
    cmp #SLOTS_EQUIPMENT
    bcc slot
    rts

; X at the actor's word of a table by actor. Returns in A16.
actor2:
    rep #$20
.a16
    lda f:sk_actor
    and #$00FF
    asl a
    tax
    rts
.endproc

; The HP —A = 0— or the SP —A = 1—: the current one, the slash and the
; maximum for its level, `Window_ActorStatus`'s, the current one in the
; colour RM2k warns with. Capped at 999, as every screen's.
.proc st_points
.a8
.i16
    sta f:CM_PUP                ; which: also `level_param`'s parameter
    rep #$20
.a16
    and #$00FF
    tay
    beq hp
    lda f:sk_actor
    and #$00FF
    asl a
    tax
    lda f:FAR_LENGTH + FAR_SP, x
    bra current
hp:
    lda f:sk_actor
    and #$00FF
    asl a
    tax
    lda f:FAR_LENGTH + FAR_HP, x
current:
    sta f:CM_MREC
    sep #$20
.a8
    lda f:sk_actor
    jsl f:level_param           ; into X; clobbers A and Y
    rep #$20
.a16
    txa
    sta f:CM_SREC
    ; `Window_ActorStatus::DrawStatus`: fallen with no HP, and low with a
    ; quarter of the maximum or less.
    ldy #ITEM_WHITE
    lda f:CM_MREC
    bne low
    lda f:CM_PUP
    and #$00FF
    bne low
    ldy #ST_FALLEN
    bra coloured
low:
    lda f:CM_SREC
    beq coloured
    lsr a
    lsr a
    cmp f:CM_MREC
    bcc coloured
    ldy #ST_LOW
coloured:
    sep #$20
.a8
    tya
    sta temp + 1
    rep #$20
.a16
    lda f:CM_PUP
    and #$00FF
    xba
    lsr a                       ; the SP two rows below the HP
    clc
    adc #ST_HP_POS
    .assert ST_SP_POS = ST_HP_POS + 128, error, "the SP is not on the line under the HP"
    sta pick_table
    sta f:CM_T4
    lda f:CM_MREC
    jsr st_word_right
.a8
    jsr st_to_max
    rep #$20
.a16
    lda f:CM_SREC
    ; And on, with the maximum.
.endproc

; A16, at most 999, right-aligned to end with the cell at `pick_table`.
; Returns with A8.
.proc st_word_right
.a16
.i16
    cmp #1000
    bcc fits
    lda #999
fits:
    sta f:CM_T0
    sep #$20
.a8
    lda #0
    sta f:CM_T0 + 2
.endproc

; The 24 bits at `CM_T0`, less than a million, right-aligned to end with the
; cell at `pick_table`, in `temp + 1`.
.proc st_right
.a8
.i16
    ldx #0                      ; the power
    ldy #0                      ; how many digits
power:
    lda #('0' - ' ')
    sta f:CM_T3
again:
    rep #$20
.a16
    lda f:CM_T0
    sec
    sbc f:st_powers, x
    sta f:CM_T2
    sep #$20                    ; `sep` does not touch the carry
.a8
    lda f:CM_T0 + 2
    sbc f:st_powers + 2, x
    bcc less
    sta f:CM_T0 + 2
    rep #$20
.a16
    lda f:CM_T2
    sta f:CM_T0
    sep #$20
.a8
    lda f:CM_T3
    inc a
    sta f:CM_T3
    bra again
less:
    lda f:CM_T3
    cpy #0
    bne put
    cmp #('0' - ' ')
    bne put
    cpx #(5 * 3)                ; the units always go
    bne next
put:
    phx
    tyx
    sta f:$7E0000 + TL_DIG, x
    plx
    iny
next:
    inx
    inx
    inx
    cpx #(6 * 3)
    bcc power
    tya
    sta f:$7E0000 + TL_DIG_N
    jsl f:tl_right + FAST
    rts
.endproc
st_powers:
    .faraddr 100000, 10000, 1000, 100, 10, 1

; The slash after the current value at `CM_T4`, in white, and `pick_table`
; where its maximum ends.
.proc st_to_max
.a8
.i16
    stz temp + 1
    rep #$20
.a16
    lda f:CM_T4
    inc a
    inc a
    sta pick_table
    sep #$20
.a8
    lda #'/'
    jsl f:tl_letter + FAST
    rep #$20
.a16
    lda f:CM_T4
    clc
    adc #ST_TO_MAX
    sta pick_table
    sep #$20
.a8
    rts
.endproc

; The level beside the face, and the experience with what the next level
; asks for: dashes at the last one, as RPG_RT. One who never joins has
; neither, as on the menu.
.proc st_experience
.a8
.i16
    rep #$20
.a16
    lda f:sk_actor
    and #$00FF
    tax
    sep #$20
.a8
    lda f:actor_exp_k, x
    cmp #$FF
    bne has
    rts
has:
    stz temp + 1
    rep #$20
.a16
    and #$00FF
    sta f:CM_MREC               ; k
    asl a
    asl a
    tax                         ; its slot in `FAR_EXP`
    lda #ST_LEVEL_POS
    sta pick_table
    lda f:FAR_LENGTH + FAR_EXP + EXP_LEVEL, x
    and #$00FF
    sta f:CM_SREC
    phx
    jsr st_word_right
.a8
    plx
    rep #$20
.a16
    lda #ST_EXP_POS
    sta pick_table
    sta f:CM_T4
    ; At the last level? Dashes.
    phx
    lda f:CM_MREC
    tax
    sep #$20
.a8
    lda f:exp_level_max, x
    plx
    cmp f:CM_SREC
    beq last
    bcc last
    ; The current one.
    rep #$20
.a16
    lda f:FAR_LENGTH + FAR_EXP, x
    sta f:CM_T0
    sep #$20
.a8
    lda f:FAR_LENGTH + FAR_EXP + 2, x
    sta f:CM_T0 + 2
    jsr st_right
    jsr st_to_max
    ; And the next level's: its curve's row in `exp_table`, as
    ; `menu_exp_build` finds it.
    rep #$20
.a16
    lda f:CM_MREC
    asl a
    tax
    lda f:CM_SREC
    asl a
    asl a
    clc
    adc f:exp_curve, x
    tax
    lda f:exp_table, x
    sta f:CM_T0
    sep #$20
.a8
    lda f:exp_table + 2, x
    sta f:CM_T0 + 2
    jmp st_right
last:
    jsr dashes
    jsr st_to_max
; Where a number of `MENU_EXP_DIGITS` digits would go, as many dashes as fit
; in its width, and spaces after them: `tl_right` measures digits, and a
; dash may be wider than one.
dashes:
    ldx #(MENU_EXP_DIGITS - 1)
dash:
    lda #0
    cpx #ST_DASHES
    bcs blank
    lda #('-' - ' ')
blank:
    sta f:$7E0000 + TL_DIG, x
    dex
    bpl dash
    lda #MENU_EXP_DIGITS
    sta f:$7E0000 + TL_DIG_N
    jsl f:tl_right + FAST
    rts
.endproc

; `sk_actor`'s face, its palette and its tiles, and its condition's colour;
; and in `CM_TM` the layers the screen shows, without the objects for one
; with no face. In the vblank, or with the screen off.
.proc st_face
.a8
.i16
    lda #0
    sta f:CM_TAB
    lda f:sk_actor
    jsl f:menu_state_ink
    lda f:sk_actor
    jsl f:actor_face_far        ; actor_faces.s
    cmp #$FF
    bne has
    lda #$03
    sta f:CM_TM
    rts
has:
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:face_art_lo, x
    sta A1T0L
    lda f:face_art_hi, x
    sta A1T0L + 1
    lda f:face_art_bk, x
    sta A1B0
    ldx #(16 * 2)
    stx DAS0L
    lda #(128 + 16 * ST_FACE_PALETTE)
    jsr ms_to_cgram
    ; And the tiles, from where the palette left the source.
    ldx #(FACE_TILES * 32)
    stx DAS0L
    ldy #CM_OBJ_VRAM
    jsr ms_to_vram
    lda #$13
    sta f:CM_TM
    rts
.endproc

; The face's objects, over the ones `ms_open` hid: one per tile, by rows.
; With the screen off.
.proc st_objects
.a8
.i16
    stz OAMADDL
    stz OAMADDL + 1
    lda #0                      ; the tile
    ldy #(ST_FACE_Y - 1)        ; an object shows one line below its y
row:
    ldx #ST_FACE_X
object:
    pha
    txa
    sta OAMDATA
    tya
    sta OAMDATA
    pla
    sta OAMDATA
    pha
    lda #($30 | ST_FACE_PALETTE << 1) ; priority 3
    sta OAMDATA
    rep #$20
.a16
    txa
    clc
    adc #8
    tax
    sep #$20
.a8
    pla
    inc a
    cpx #(ST_FACE_X + 8 * ST_FACE_SIDE)
    bcc object
    pha
    rep #$20
.a16
    tya
    clc
    adc #8
    tay
    sep #$20
.a8
    pla
    cmp #ST_FACE_OBJECTS
    bcc row
    ; The high table: their x below 256, and the small size.
    stz OAMADDL
    lda #1
    sta OAMADDL + 1
    ldx #(ST_FACE_OBJECTS / 4)
high:
    stz OAMDATA
    dex
    bne high
    rts
.endproc

; The two inks of its own, as `menu_state_ink` writes one. With the screen
; off.
.proc st_inks
.a8
.i16
    ldx #0
    lda #(16 * ST_LOW + 1)
ink:
    sta CGADD
    pha
    ldy #(2 * (STATE_INK_BYTES - 1))
word:
    lda f:st_inks_cgram, x
    sta CGDATA
    inx
    dey
    bne word
    lda 1, s
    clc
    adc #(SCR_INK_SHADOW - 1)
    sta CGADD
    lda f:st_inks_cgram, x
    sta CGDATA
    lda f:st_inks_cgram + 1, x
    sta CGDATA
    inx
    inx
    pla
    clc
    adc #16
    cmp #(16 * ST_FALLEN + 2)
    bcc ink
    rts
.endproc
.endif ; STATUS_SCREEN

.if ::STATUS_SCREEN || ::ORDER_SCREEN
; --- what the two screens share -----------------------------------------------

; The screen from nothing and left off: the text layer, its inks, the
; windows of the record at A:X —the address and the bytes of the colours,
; the tiles and the tilemap: see `status_screen.rs` in rm2k-snes-mapdata—,
; every object out of it, and the registers. It is `sk_upload` and the start
; of `sk_view`, in skills_screen.s, which reads its windows by name.
.proc ms_open
.a8
.i16
    pha
    phx
    lda #$80
    sta INIDISP
    stz HDMAEN
    stz TM
    jsl f:battle_bank_upload + FAST
    plx
    stx msg_ptr
    pla
    sta msg_ptr + 2
    ldx #.loword(item_cgram_uploads)
    stx A1T0L
    lda #^item_cgram_uploads
    sta A1B0
    ldx #(2 * 16 * 2)
    stx DAS0L
    lda #ITEMS_CGRAM_N
    jsr ms_to_cgram
    ldy #0
    jsr source
    lda #CM_BORDER_CGRAM
    jsr ms_to_cgram
    ldy #5
    jsr source
    ldy #CM_BG1_VRAM
    jsr ms_to_vram
    ldy #10
    jsr source
    ldy #CM_BG1_MAP
    jsr ms_to_vram
    ; Every object off the screen's left edge: see `sk_upload`.
    stz OAMADDL
    stz OAMADDL + 1
    ldx #128
    lda #$80
hidden:
    sta OAMDATA                 ; X, and Y, which does not matter
    sta OAMDATA
    stz OAMDATA
    stz OAMDATA
    dex
    bne hidden
    lda #$55
    ldx #32
high:
    sta OAMDATA
    dex
    bne high
    lda #(CM_OBJ_VRAM / $2000)  ; 8x8 objects
    sta OBSEL
    jsl f:pano_mode3            ; the pause menu is in mode 2: menu_lines.s
    lda #(CM_BG1_VRAM / $1000)  ; BG2 from word 0, BG1 from its tiles
    sta BG12NBA
    lda #(CM_BG1_MAP / 1024 * 4)
    sta BG1SC
    lda #(SLOT_MAP / 1024 * 4)
    sta BG2SC
    stz BG1HOFS
    stz BG1HOFS
    stz BG2HOFS
    stz BG2HOFS
    lda #$FF
    sta BG1VOFS
    sta BG1VOFS
    sta BG2VOFS
    sta BG2VOFS
    rep #$20
.a16
    lda #CM_TEXT_POOL
    jsl f:tl_reset + FAST
    sep #$20
.a8
    jsl f:tl_low + FAST
    rts

; The part of the record at Y, as channel 0's source and size.
source:
    rep #$20
.a16
    lda [msg_ptr], y
    sta A1T0L
    iny
    iny
    iny
    lda [msg_ptr], y
    sta DAS0L
    dey
    sep #$20
.a8
    lda [msg_ptr], y
    sta A1B0
    rts
.endproc

; Channel 0, with its source and its size, to colour memory from entry A, or
; to VRAM word Y.
.proc ms_to_cgram
.a8
.i16
    sta CGADD
    stz DMAP0
    lda #$22
    bra go
::ms_to_vram:
    sty VMADDL
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
go:
    sta BBAD0
    lda #$01
    sta MDMAEN
    rts
.endproc

; The text up, which with the screen off right after `tl_reset` is all of it
; —`scr_upload`—, and the screen on with the layers in `CM_TM`.
.proc ms_show
.a8
.i16
    jsr ms_text
    lda f:CM_TM
    sta TM
    jsl f:ba_t_vblank
    lda #$0F
    sta INIDISP
    rts
.endproc

.proc ms_text
.a8
.i16
    jsl f:tl_map + FAST
    jsl f:tl_vblank + FAST
    jsl f:tl_work + FAST
    rts
.endproc

; Text X at A16, in at most Y cells, white and by reference; nothing for
; $FFFF. Returns with A8.
.proc ms_words
.a16
.i16
    sta pick_table
    sep #$20
.a8
    cpx #$FFFF
    beq none
    tya
    sta comp_dup + 3
    stz temp + 1
    lda #1
    sta f:$7E0000 + TL_BY_REF
    jsl f:tl_text + FAST
none:
    rts
.endproc

; Out, to the pause menu, which draws itself again: the button that closes
; is consumed, and the objects are the map's again. Its `rtl` is the
; screen's, with A at 0: the menu stays.
.proc ms_close
.a8
.i16
    lda pad
    sta pad_prev
    lda pad_a
    sta pad_a_prev
    jsl f:cm_objects_back_far
    lda #0
    rtl
.endproc
.endif
.popseg
