; --- A black over the whole screen: what is under it, darker -------------------
;
; A picture of the whole screen, all black, at transparency `t` is what is
; under it at `t` per cent of its colours. Ib asks "Return to title?" over the
; map at 20, and Desert Nightmare's scenes come and go through one that a
; `MovePicture` takes from 100 to 0. As a big picture it took the map off the
; screen, so all of it was black at once (the task
; `ib-a-dimmed-map-is-a-black-one`). So it is not drawn: the converter says
; which pictures are one —`blacks_over_the_screen` in its pictures.rs—, and
; here **the palettes are scaled**, as the screen's tint scales them: the
; tint's three tables go through one more, `i * t / 100`, and what is built
; with them —the map, the panorama, the characters— comes out dark, exact on
; the console's fifteen bits. The message window is outside the tint, and so
; it is outside this: its letters stay as they are, as RM2k draws them over
; the pictures; and so do the timer's.
;
; It is a big picture for the event compiler, with its number and an entry in
; `big_table`, and `big_show`, `big_move` and `big_erase` hand it over here.
; It takes no layer, so the map goes on under it, and a big picture may be up
; with it, over it or under it.
;
; **What it darkens is what is under its number**, as in RM2k: the map always;
; a big picture of a lower number, `big_palette_build`; and a small one of a
; lower number, `pic_palette`. One of a higher number is as it was. At 0
; nothing under it is drawn: `pic_covered`.
;
; **Two at once**, and what is under both goes through both: Desert Nightmare
; puts one under a scene's pictures and another over them. A third takes the
; place of the one of the lowest number.
;
; **A fade goes with the tint's**: a step of it is a step of a `TintScreen`,
; `apply_tint` in two halves on two frames —see tint_fade.s—, so the
; darkness moves every other frame, two of its steps at a time; and both at
; once cost what one does. Each starts a step ahead, so that what the two
; frames build is what RM2k shows on the second.
;
; What is lost:
;
; * Where it is and how big: a move that shrinks it or takes it off the
;   screen is only its fade.
; * A veil is darkened by any of them, whatever its number: veil.s.
; * The colours of a picture that borrows a character's palette, and of the
;   rain, the sandstorm's grains and a title's band, are not darkened: they
;   are out of the tint too.
; * A big picture's pieces, `big_piece`, neither.

.ifdef SCREEN_DIMS

.pushseg
.segment "FARBSS"
; The two, two bytes apart so that one X walks the words too.
DIM_NUM:   .res 4               ; +0 its picture number, 0 for none
DIM_T      = DIM_NUM + 1        ; +1 its transparency, 0 to 100
DIM_TO:    .res 4               ; +0 the one it goes to
DIM_BY     = DIM_TO + 1         ; +1 and how far that is, without its sign
DIM_LEFT:  .res 4               ; the frames its fade has left, 0 none
DIM_TOTAL: .res 4               ; all of them
DIM_ACC:   .res 4               ; what a step left over: under DIM_TOTAL
DIM_MOVED: .res 1               ; the number of one that changed and is not
                                ; built yet, the highest; 0 none
DIM_STALE: .res 1               ; the same, for the pictures under it: `dim_repaint`
DIM_BLACK: .res 1               ; the highest number at transparency 0
DIM_FOR:   .res 1               ; whose colours are built: a picture's number,
                                ; or 0 for the map's
DIM_FLASH: .res 3               ; `flash_rgb`, while its tables are built
.popseg
DIM_ENTRIES = 2                 ; bytes from one to the next

; `i * t / 100` for i from 0 to 31, while the tables go through it. In the
; tail of `pal_buf`, below `SAT_NEAR` and for its reasons.
DIM_TAB = pal_buf + 416
.assert DIM_TAB + 32 <= SAT_NEAR, error, "DIM_TAB is on SAT_NEAR"
.assert DIM_TAB >= pal_buf + BIG_PALETTES * 32, error, "a big picture's palette is built over DIM_TAB"

.pushseg
.segment "LOOSE_screen_dim"
.a8
.i16

; None: on reset and on every map change, from `big_clear`.
.proc dim_clear
    ldx #DIM_FLASH - DIM_NUM - 1
    lda #0
each:
    sta f:DIM_NUM, x
    dex
    bpl each
    rtl
.endproc

; From `big_show`, with Y on its operands: if the picture is one, it is up,
; Y goes past them and the carry is set, with its number in A. If not, the
; carry is clear, Y as it was, and the one of that number is gone: the picture
; takes its place. Clobbers X.
.proc dim_show
    iny
    rep #$20
.a16
    lda [code_ptr], y           ; the image
    asl a
    asl a
    asl a
    asl a
    asl a                       ; BIG_ENTRY bytes each, as `big_entry`
    tax
    dey
    lda f:big_table + BE_M7_BYTES, x
    cmp #BIG_DIM
    sep #$20
.a8
    beq dims                    ; `sep` does not touch Z
    lda [code_ptr], y
    jsl dim_erase
    clc
    rtl
dims:
    ; Its place: the one of its number, a free one, or the lowest's.
    lda [code_ptr], y
    ldx #0
    cmp f:DIM_NUM
    beq same
    ldx #DIM_ENTRIES
    cmp f:DIM_NUM + DIM_ENTRIES
    beq same
    lda f:DIM_NUM
    cmp f:DIM_NUM + DIM_ENTRIES
    bcs taken                   ; X is on the second, the lower or a free one
    ldx #0
taken:
    ; Whoever was there goes, and this one is up from nothing.
    lda f:DIM_NUM, x
    beq free
    jsr dim_changed
free:
    lda [code_ptr], y
    sta f:DIM_NUM, x
    lda #100
    sta f:DIM_T, x
    lda #0
    sta f:DIM_LEFT, x
    sta f:DIM_LEFT + 1, x
same:
    rep #$20
.a16
    tya
    clc
    adc #6                      ; past its number, its image and its tone
    tay
    lda #0                      ; its fade is over
    sta f:DIM_LEFT, x
    sep #$20
.a8
    ; The same one again changes nothing: a parallel page may show it on
    ; every frame. What a fade left to be built, `dim_tick` asks for.
    lda [code_ptr], y
    cmp f:DIM_T, x
    beq shown
    sta f:DIM_T, x
    jsr dim_changed
    jsr dim_at_once
shown:
    rep #$20
.a16
    tya
    clc
    adc #5                      ; its transparency, its saturation, its wave
    tay                         ; and its x
    sep #$20
.a8
    lda f:DIM_NUM, x
    sec
    rtl
.endproc

; From `big_erase`: number A goes, if it is one of them. Keeps everything.
.proc dim_erase
    phx
    ldx #0
    cmp f:DIM_NUM
    beq this
    ldx #DIM_ENTRIES
    cmp f:DIM_NUM + DIM_ENTRIES
    bne other
this:
    pha
    lda #0
    sta f:DIM_LEFT, x
    sta f:DIM_LEFT + 1, x
    lda f:DIM_T, x
    cmp #100                    ; faded out, nothing changes with it
    beq unseen
    jsr dim_changed             ; before its number goes
unseen:
    lda #0
    sta f:DIM_NUM, x
    lda f:DIM_T, x
    cmp #100
    beq gone
    jsr dim_at_once
gone:
    pla
other:
    plx
    rtl
.endproc

; From `big_move`, with Y on its operands: if the number is one of them, it
; goes to the transparency they say in their frames, Y goes past them and the
; carry is set; if not, the carry is clear and Y as it was. Clobbers A and X.
.proc dim_move
    lda [code_ptr], y
    ldx #0
    cmp f:DIM_NUM
    beq this
    ldx #DIM_ENTRIES
    cmp f:DIM_NUM + DIM_ENTRIES
    beq this
    clc
    rtl
this:
    iny
    iny
    iny
    iny                         ; past its number and its tone, black's
    lda [code_ptr], y
    iny
    sta f:DIM_TO, x
    sec
    sbc f:DIM_T, x
    bcs away
    eor #$FF
    inc a
away:
    sta f:DIM_BY, x
    rep #$20
.a16
    lda [code_ptr], y           ; the frames
    sta f:DIM_TOTAL, x
    sta f:DIM_LEFT, x
    lda #0
    sta f:DIM_ACC, x
    tya
    clc
    adc #8                      ; the frames, its x, its y, its wave and its
    tay                         ; saturation
    lda f:DIM_LEFT, x
    sep #$20
.a8
    beq at_once
    jsr dim_step                ; a step ahead: see the top
    sec
    rtl
at_once:
    lda f:DIM_TO, x
    cmp f:DIM_T, x
    beq there
    sta f:DIM_T, x
    jsr dim_changed
    jsr dim_at_once
there:
    sec
    rtl
.endproc

; The one at X changed: what is under its number has to be built again.
; Keeps X and Y.
.proc dim_changed
    lda f:DIM_NUM, x
    cmp f:DIM_MOVED
    bcc lower
    sta f:DIM_MOVED
lower:
    rts
.endproc

; And now, whole: a show, an erase or a move without frames. `event_tint`
; does the map, and `dim_repaint` the pictures. Keeps X and Y.
.proc dim_at_once
    lda #1
    sta tint_pending
    ; fall through
.endproc
; What changed is asked for. Keeps X and Y.
.proc dim_asked
    lda f:DIM_MOVED
    cmp f:DIM_STALE
    bcc lower
    sta f:DIM_STALE
lower:
    lda #0
    sta f:DIM_MOVED
    ; And the highest that hides what is under it.
    phx
    pha                         ; 0, none
    ldx #DIM_ENTRIES
each:
    lda f:DIM_T, x
    bne next
    lda f:DIM_NUM, x            ; 0 for a free one
    cmp 1, s
    bcc next
    sta 1, s
next:
    dex
    dex
    bpl each
    pla
    sta f:DIM_BLACK
    plx
    rts
.endproc

; A frame of the fade at X: `DIM_BY` more over `DIM_TOTAL`, as the tint's
; walks its own. Keeps X and Y.
.proc dim_step
    rep #$20
.a16
    lda f:DIM_LEFT, x
    dec a
    sta f:DIM_LEFT, x
    lda f:DIM_BY, x
    and #$00FF
    clc
    adc f:DIM_ACC, x            ; under 100 and a fade's frames: no carry
walk:
    cmp f:DIM_TOTAL, x
    bcc store
    sbc f:DIM_TOTAL, x          ; the carry is set
    pha
    sep #$20
.a8
    lda f:DIM_T, x
    cmp f:DIM_TO, x
    bcs down
    inc a
    bra moved
down:
    dec a
moved:
    sta f:DIM_T, x
    jsr dim_changed
    rep #$20
.a16
    pla
    bra walk
store:
    sta f:DIM_ACC, x
    sep #$20
.a8
    rts
.endproc

; Every frame, from the main loop, next to the tint's fade: theirs. What
; changed is asked for as a step of the tint's is, but not while the second
; half of one is due, which would be built with the first of another.
.proc dim_tick
    ldx #DIM_ENTRIES
each:
    rep #$20
.a16
    lda f:DIM_LEFT, x
    sep #$20
.a8
    beq next
    jsr dim_step
next:
    dex
    dex
    bpl each
    lda f:DIM_MOVED
    beq done
    lda tint_half
    cmp #2
    beq done
    lda #1
    sta tint_half
    jsr dim_asked
done:
    rtl
.endproc

; What of its colours is left to what has number `DIM_FOR`, in A, from 0 to
; 100: the product of the ones over it. Z set if it is all of them. Clobbers
; X.
.proc dim_left
    lda #100
    pha
    ldx #DIM_ENTRIES
each:
    lda f:DIM_FOR
    cmp f:DIM_NUM, x
    bcs next                    ; not under it, or there is none
    lda f:DIM_T, x
    sta WRMPYA
    lda 1, s
    sta WRMPYB                  ; starts: the product takes eight cycles
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    sta WRDIVL
    sep #$20
.a8
    lda #100
    sta WRDIVB                  ; starts: the quotient takes sixteen cycles
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda RDDIVL
    sta 1, s
next:
    dex
    dex
    bpl each
    pla
    cmp #100
    rts
.endproc

; `DIM_TAB` for the A per cent, as `channel_table` walks a tint's. Clobbers
; `temp`, X and Y, and leaves B at 0.
.proc dim_table
    sta temp
    stz temp + 1                ; the remainder
    lda #0
    xba
    ldx #0                      ; the quotient, the entry
    ldy #0
each:
    txa
    sta DIM_TAB, y
    lda temp + 1
    clc
    adc temp
    cmp #100
    bcc same
    sbc #100                    ; the carry is set
    inx
same:
    sta temp + 1
    iny
    cpy #32
    bne each
    rts
.endproc

; The tint's tables through the darkness over the map, and `pure` with them,
; which is where a character's flash and whoever borrows the tables find the
; tint. From `apply_tint_a`, over the sandstorm: RM2k draws the weather under
; the pictures. Clobbers A, X, Y and `temp`.
.proc dim_map_tables
    lda #0
    sta f:DIM_FOR
    jsr dim_left
    beq whole
    jsr dim_table
    ldy #95
each:
    lda pure, y
    tax                         ; B is 0
    lda DIM_TAB, x
    sta pure, y
    lda table_r, y
    tax
    lda DIM_TAB, x
    sta table_r, y
    dey
    bpl each
whole:
    rtl
.endproc

; The working tables alone, a picture's: the big one's, from
; `big_palette_build`, or the one `DIM_FOR` has, from `pic_palette`.
.proc dim_big_tables
    lda f:BIG_NUM
    sta f:DIM_FOR
    ; fall through
.endproc
.proc dim_tables
    jsr dim_left
    beq whole
    jsr dim_table
    ldy #95
each:
    lda table_r, y
    tax                         ; B is 0
    lda DIM_TAB, x
    sta table_r, y
    dey
    bpl each
whole:
    rtl
.endproc

; The screen's flash is over the map and under the pictures: a colour of the
; map goes to the flash's and then is darkened, which is the darkened one
; going to the flash's darkened. So its tables are built with that:
; `flash_tick` calls this before, and `dim_flash_back` after.
.proc dim_flash
    ldx #2
keep:
    lda flash_rgb, x
    sta f:DIM_FLASH, x
    dex
    bpl keep
    lda #0
    sta f:DIM_FOR
    jsr dim_left
    beq whole
    jsr dim_table
    ldy #2
each:
    lda flash_rgb, y
    tax                         ; B is 0
    lda DIM_TAB, x
    sta flash_rgb, y
    dey
    bpl each
whole:
    rtl
.endproc
.proc dim_flash_back
    ldx #2
each:
    lda f:DIM_FLASH, x
    sta flash_rgb, x
    dex
    bpl each
    rtl
.endproc

.ifdef veil_maps
; The colours a veil's map leaves out of the tint, which `copy_to_shadow` just
; put there: `tint_end` bytes from entry `tint_cgadd`, darkened in place.
.proc dim_raw
    lda #0
    sta f:DIM_FOR
    jsr dim_left
    beq none
    ldx tint_end
    beq none                    ; no colours
    jsr dim_table
    rep #$20
.a16
    lda tint_cgadd
    and #$00FF
    asl a                       ; two bytes per colour
    tax
    clc
    adc tint_end
    sta tint_end
each:
    lda cgram_shadow, x
    sta temp
    and #$001F                  ; the red
    tay
    lda DIM_TAB, y
    and #$001F
    sta temp + 2
    lda temp
    and #$03E0
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    tay                         ; the green
    lda DIM_TAB, y
    and #$001F
    asl a
    asl a
    asl a
    asl a
    asl a
    ora temp + 2
    sta temp + 2
    lda temp + 1
    and #$007C
    lsr a
    lsr a
    tay                         ; the blue
    lda DIM_TAB, y
    and #$001F
    xba
    asl a
    asl a
    ora temp + 2
    sta cgram_shadow, x
    inx
    inx
    cpx tint_end
    bne each
    sep #$20
.a8
none:
    rtl
.endproc
.endif

.popseg
.endif
