; --- pictures that take turns in the same tiles -------------------------------
;
; A map whose `ShowPicture` pictures do not all fit in its sprite bank can
; still show them **one after another in the same tiles**: the converter gives
; each a place among the pictures' tiles, two that are never up at once can
; have the same, and the tiles go up to VRAM **when the picture is shown**, a
; few blocks per vblank through `vram_drain`'s budget, as the common events'
; sets do —picture_common.s—. Until they are all up the picture is not drawn.
; The bank only reserves the room. Which ones are never up at once is the
; converter's to say, from the commands: `together.rs` in rm2k-snes-convert,
; and `in_turns` in its pictures.rs. The Longing Ribbon's credits, four cards
; over a road that leaves room for one, are the first that went so.
;
; **What is not drawn has no tiles.** A picture shown at `PIC_HIDDEN` or more
; goes up when a move brings it back, not before, and one that is up loses
; its tiles when another that has any of them goes up: `PICT_AWAY`. The game
; may leave it so for as long as it likes: The Longing Ribbon's title stays
; at transparency 100 under all its cards. An away one is not drawn whatever
; its transparency, so if the converter were ever wrong a picture would be
; missing and never drawn with another's tiles. Nor does it write its palette,
; which takes turns too: the one that is drawn may have the same number.
;
; After what reloads the sprite bank —a battle, the menu, a big picture— the
; ones that are up go up again at once, with the screen off: `pict_reload`,
; from `load_sprite`.
;
; In `FAR3`, entered with `jsl`, and only in a cartridge with such pictures:
; the converter defines `PICTURE_TURNS`, how many. The data bank is the
; caller's, so what is in RAM goes with `f:`.

.ifdef PICTURE_TURNS

; An entry of `picture_turns`, `TURN_ENTRY` in rm2k-snes-mapdata: where the
; tiles are, their bytes and the VRAM word they go to.
PICT_ENTRY  = 8
PICT_SOURCE = 0
PICT_BYTES  = 3
PICT_DEST   = 5
; In a picture's entry, which of them it is, and the byte that says it is
; one: `PICTURE_TURN`.
PICT_ENTRY_WHICH = 12
PICT_ENTRY_TURN  = 15
; `PICT_LEFT` of one without its tiles, and `PICT_AT` of one that has them in
; the bank as ever.
PICT_AWAY = $FFFF
PICT_NONE = $FFFF

.pushseg
.segment "FARBSS"
PICT_AT:    .res 2 * PIC_SLOTS  ; each slot's entry in `picture_turns`, or PICT_NONE
PICT_LEFT:  .res 2 * PIC_SLOTS  ; its bytes still to go up, or PICT_AWAY
PICT_BUSY:  .res 1              ; whether some slot may have any
PICT_ANY:   .res 1              ; whether any slot took turns since the map was entered
PICT_WHICH: .res 2              ; scratch: the one that goes up, and its words
PICT_FROM:  .res 2
PICT_TO:    .res 2
.popseg

.pushseg
.segment "FAR3"                 ; FAR4 is full on the test game's `lint`

; No picture: from `pic_clear`. A8.
.proc pict_clear
.a8
.i16
    rep #$20
.a16
    ldx #2 * (PIC_SLOTS - 1)
each:
    lda #PICT_NONE
    sta f:PICT_AT, x
    lda #0
    sta f:PICT_LEFT, x
    dex
    dex
    bpl each
    sep #$20
.a8
    sta f:PICT_BUSY
    sta f:PICT_ANY
    rtl
.endproc

; From `pic_show`: A8 a slot, X the entry of the picture it shows. One that
; takes turns starts without its tiles. Keeps X.
.proc pict_take
.a8
.i16
    phx
    rep #$20
.a16
    and #$00FF
    asl a
    pha                         ; the slot, a word each
    lda f:picture_data + PICT_ENTRY_TURN, x
    and #$00FF
    beq bank
    lda f:picture_data + PICT_ENTRY_WHICH, x
    asl a
    asl a
    asl a                       ; PICT_ENTRY bytes each
    plx
    sta f:PICT_AT, x
    lda #PICT_AWAY
    sta f:PICT_LEFT, x
    sep #$20
.a8
    lda #1
    sta f:PICT_ANY
    plx
    rtl
.a16
bank:
    plx
    lda #PICT_NONE
    sta f:PICT_AT, x
    lda #0
    sta f:PICT_LEFT, x
    sep #$20
.a8
    plx
    rtl
.endproc

; From `pic_move`: slot X's picture is on its way to its ramp's end. The carry
; set if that brings its tiles, and its palette is to be written. Keeps X.
.proc pict_move
.a8
.i16
    phx
    rep #$20
.a16
    txa
    asl a
    asl a
    tax                         ; four bytes of ramp per slot
    sep #$20
.a8
    lda f:PIC_R_TO + 3, x
    plx
    ; fall through to `pict_bring`
.endproc

; Slot X's picture is drawn at transparency A8, or going there: its tiles go
; up if it has none, and whoever had any of them is without. The carry set if
; they do. Keeps X.
.proc pict_bring
.a8
.i16
    cmp #PIC_HIDDEN
    bcc drawn
    clc
    rtl
drawn:
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:PICT_LEFT, x
    cmp #PICT_AWAY
    beq away
    sep #$20
.a8
    plx
    clc                         ; it has them, or they are on their way
    rtl
.a16
away:
    phx
    lda f:PICT_AT, x
    sta f:PICT_WHICH
    tax
    lda f:picture_turns + PICT_DEST, x
    sta f:PICT_FROM
    lda f:picture_turns + PICT_BYTES, x
    pha
    lsr a                       ; in VRAM words
    clc
    adc f:PICT_FROM
    sta f:PICT_TO
    ldx #2 * (PIC_SLOTS - 1)
each:
    lda f:PICT_LEFT, x
    cmp #PICT_AWAY
    beq next
    lda f:PICT_AT, x
    cmp #PICT_NONE
    beq next
    cmp f:PICT_WHICH            ; the same drawing under two numbers
    beq next
    phx
    tax
    lda f:picture_turns + PICT_BYTES, x
    lsr a
    clc
    adc f:picture_turns + PICT_DEST, x
    dec a                       ; its last word
    cmp f:PICT_FROM
    bcc apart
    lda f:picture_turns + PICT_DEST, x
    cmp f:PICT_TO
    bcs apart
    plx
    lda #PICT_AWAY
    sta f:PICT_LEFT, x
    bra next
apart:
    plx
next:
    dex
    dex
    bpl each
    pla
    plx
    sta f:PICT_LEFT, x
    sep #$20
.a8
    lda #1
    sta f:PICT_BUSY
    plx
    sec
    rtl
.endproc

; Whether slot X's picture is without its tiles: the carry set. Keeps X.
.proc pict_away
.a8
.i16
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:PICT_LEFT, x
    cmp #PICT_AWAY
    sep #$20                    ; which keeps the carry
.a8
    plx
    rtl
.endproc

; Or without some of them: not to be drawn. Keeps X.
.proc pict_waits
.a8
.i16
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:PICT_LEFT, x
    cmp #1
    sep #$20
.a8
    plx
    rtl
.endproc

; From `vram_drain`, inside the vblank: a piece of the first picture going up,
; out of the poses' budget as `picc_drain`'s, if `PICT_BUSY`. A8.
.proc pict_drain
.a8
.i16
    lda f:vq_cap
    cmp #2
    bcs some
    rtl
some:
    rep #$20
.a16
    ldx #2 * (PIC_SLOTS - 1)
each:
    lda f:PICT_LEFT, x
    beq next
    cmp #PICT_AWAY
    bne going
next:
    dex
    dex
    bpl each
    lda #0
    sep #$20
.a8
    sta f:PICT_BUSY
    rtl
.a16
going:
    ; What fits, a pose's bytes for each pose of the budget but the hero's.
    lda f:vq_cap
    and #$00FF
    dec a
    xba
    asl a                       ; times PICC_POSE_BYTES
    cmp f:PICT_LEFT, x
    bcc fits
    lda f:PICT_LEFT, x
fits:
    pha
    jsr pict_upload
    lda f:PICT_LEFT, x
    sec
    sbc 1, s
    sta f:PICT_LEFT, x
    pla
    sep #$20
.a8
    lda #1
    sta f:vq_cap
    rtl
.endproc

; A16 bytes of slot X / 2's picture to VRAM, from where it was left:
; `PICT_LEFT` before its end. Keeps X; A stays at sixteen bits.
.proc pict_upload
.a16
.i16
    phb
    pea $0000
    plb
    plb                         ; the registers
    sta DAS0L
    phx
    lda f:PICT_LEFT, x
    pha
    lda f:PICT_AT, x
    tax
    lda f:picture_turns + PICT_BYTES, x
    sec
    sbc 1, s                    ; what is up already
    sta 1, s
    clc
    adc f:picture_turns + PICT_SOURCE, x
    sta A1T0L
    pla
    lsr a
    clc
    adc f:picture_turns + PICT_DEST, x
    sta VMADDL
    sep #$20
.a8
    lda f:picture_turns + PICT_SOURCE + 2, x
    sta A1B0
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    plx
    plb
    rts
.endproc

; After the map's bank went up over them, with the screen off: every picture
; that had its tiles, or some, has them all again. Keeps X and Y.
; `load_sprite` asks `PICT_ANY` first: on a map where none took turns the way
; back from a screen, which is close to a frame, is as long as it was.
.proc pict_reload
.a8
.i16
    phx
    rep #$20
.a16
    ldx #2 * (PIC_SLOTS - 1)
each:
    lda f:PICT_LEFT, x
    cmp #PICT_AWAY
    beq next
    lda f:PICT_AT, x
    cmp #PICT_NONE
    beq next
    phx
    tax
    lda f:picture_turns + PICT_BYTES, x
    plx
    sta f:PICT_LEFT, x
    jsr pict_upload
    lda #0
    sta f:PICT_LEFT, x
next:
    dex
    dex
    bpl each
    sep #$20
.a8
    plx
    rtl
.endproc

.popseg
.endif
