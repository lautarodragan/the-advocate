.segment "CODE"

; --- the timer -------------------------------------------------------------
; One frame of the countdown. It is `Game_Party::UpdateTimers`, and what
; matters is the end: on reaching zero seconds RM2k calls `StopTimer`, which
; stops the count **and hides it**. So the last value shown is 00:01 and after
; that nothing is left drawn, not a frozen 00:00.
.proc timer_tick
.a8
.i16
    lda timer_active
    bne runs
    rts
runs:
    lda timer_sub
    beq other_second
    dec timer_sub
    rts
other_second:
    lda #(TIMER_FRAMES - 1)
    sta timer_sub
    rep #$20
.a16
    lda timer_sec
    beq off_16                  ; it was already at zero: nothing to decrement
    dec a
    sta timer_sec
    sep #$20
.a8
    ; The second changed, and in RM2k that is `SetNeedRefresh`: a page that
    ; asks for the timer can become the active one. Only on a map where one
    ; asks —`timer_watch`—: refreshing every second on the others costs frames
    ; and changes nothing.
    lda timer_watch
    tsb refresh
    jsr timer_digits
    lda timer_sec
    ora timer_sec + 1
    beq off
    rts
.a16
off_16:
    sep #$20
.a8
off:
    stz timer_active
    lda timer_visible
    stz timer_visible           ; `stz` does not touch Z: the branch looks at the `lda`
    beq already_hidden
    jsr timer_repaint           ; its entries get tinted again
already_hidden:
    rts
.endproc

; The four digits of `timer_sec`, from minutes to seconds. It is called when
; the second changes and not every frame: it is two divisions by repeated
; subtraction, and at 60 hertz that would be the same result sixty times.
;
; The minutes fit in two digits because the converter does not let through a
; timer of more than 1092 seconds: the cap comes from the frame count in
; sixteen bits, not from the screen.
.proc timer_digits
.a8
.i16
    rep #$20
.a16
    lda timer_sec
    ldx #0
minus_60:
    cmp #60
    bcc ready_60
    sec
    sbc #60
    inx
    bra minus_60
ready_60:
    sta temp                    ; the leftover seconds
    txa
    sta temp + 2                ; and the minutes
    sep #$20
.a8

    lda temp + 2                ; the minutes, in two digits
    ldx #0
minus_10a:
    cmp #10
    bcc ready_10a
    sec
    sbc #10
    inx
    bra minus_10a
ready_10a:
    sta timer_dig + 1
    txa                         ; with 8-bit A it is the low byte of X
    sta timer_dig + 0

    lda temp                    ; and the seconds
    ldx #0
minus_10b:
    cmp #10
    bcc ready_10b
    sec
    sbc #10
    inx
    bra minus_10b
ready_10b:
    sta timer_dig + 3
    txa
    sta timer_dig + 2
    rts
.endproc

; The timer's five glyphs in OAM, each one as two stacked 8x8 objects. They go
; **first**, that is, in the lowest-index objects, which are the ones the
; console puts in front: in RM2k the timer is `Priority_Timer`, which sits
; above everything else, message window included. Here that comes from object
; priority 3, which wins over both layers.
;
; The colon blinks: it is drawn only in the upper half of the second, which is
; the `frames % 60 < 30 -> continue` of `Sprite_Timer::Draw`.
;
; **It writes OAM directly and not through `emit_object`**, as the raindrops
; do: through it, the ten objects took some eighteen lines of every frame the
; timer was up. What `emit_object` would decide is known here beforehand:
; every glyph is on screen, at an X under 256 and a Y above the bottom; they
; are 8x8, so their two bits in the small table are zero; and priority 3
; takes no step up in mode 1 (see `emit_object`). It relies on running
; **first in `build_oam`**, with `oam_slot`, `high_ptr` and `high_acc` at
; zero, and leaves them as `emit_object` would have.
.proc timer_oam
.a8
.i16
    lda timer_visible
    bne has
    rts
has:
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_TIMER_BASE, x
    bne draw
    sep #$20
.a8
    rts                         ; this ROM does not carry the glyphs
.a16
draw:
    sta temp                    ; the first glyph's tile
    sep #$20
.a8
    ; vhoopppN: priority 3 —in front of both layers— and the timer's
    ; palette; each glyph adds the ninth bit of its tile.
    lda f:map_table + M_TIMER_PAL, x
    and #$07
    asl a
    ora #$30
    sta temp + 2
    ; At the top, unless the last message window was at the top: then at the
    ; bottom, and it stays there while that is the last one, open or not. It
    ; is `Sprite_Timer::Draw`, which looks at the window's `GetY()` and not
    ; at whether it is on screen. RM2k draws the timer over the window, and
    ; here the window's mask would hide it.
    lda f:MSG_PLACE
    and #MSG_WHERE
    beq at_bottom
    lda #TIMER_Y
    bra with_y
at_bottom:
    lda #(LINES - 20)
with_y:
    sta temp + 3
    ; Each glyph in its column, eight apart. The X does not carry the
    ; characters' offset: the digits are 8x8 and their corner is their
    ; corner.
    ldy #0                      ; where in OAM, four bytes per object
    ldx #TIMER_X
    lda timer_dig + 0
    jsr timer_glyph_oam
    ldx #(TIMER_X + 8)
    lda timer_dig + 1
    jsr timer_glyph_oam
    ; The colon, and only when it is due; its column is kept all the same.
    lda timer_sub
    cmp #(TIMER_FRAMES / 2)
    bcc no_colon
    ldx #(TIMER_X + 16)
    lda #TIMER_TWO_POINTS
    jsr timer_glyph_oam
no_colon:
    ldx #(TIMER_X + 24)
    lda timer_dig + 2
    jsr timer_glyph_oam
    ldx #(TIMER_X + 32)
    lda timer_dig + 3
    jsr timer_glyph_oam
    ; Where `emit_object` would have left the count: eight or ten objects,
    ; and the small table's first two bytes closed at zero —its X below 256
    ; and small, which is what `oam_hide` left there anyway—. With the colon, the last two
    ; objects' bits are pending in `high_acc`, and they are zero, as it is.
    rep #$20
.a16
    tya
    lsr a
    lsr a
    sta oam_slot
    stz oam_high                ; both bytes
    lda #2
    sta high_ptr
    sep #$20
.a8
    rts
.endproc
.assert TIMER_X + 40 <= 256, error, "the timer's ninth X bit is written as zero"

; One of the timer's glyphs, `A`, at column `X` and row `temp + 3`, as two
; stacked objects at OAM offset `Y`, which it leaves on the next free one.
.proc timer_glyph_oam
.a8
.i16
    ; Which tile: the eleven glyphs fit in a row of sixteen, so the lower half
    ; is exactly sixteen further on. In sixteen bits for the ninth bit, whose
    ; byte lands on the attributes and is put right below.
    rep #$21                    ; M at sixteen and carry at zero
.a16
    and #$00FF
    adc temp
    sta oam + 2, y
    clc
    adc #16
    sta oam + 6, y
    sep #$20
.a8
    lda oam + 3, y
    and #$01
    ora temp + 2
    sta oam + 3, y
    lda oam + 7, y
    and #$01
    ora temp + 2
    sta oam + 7, y
    txa                         ; with 8-bit A it is the low byte of X
    sta oam, y
    sta oam + 4, y
    lda temp + 3
    sta oam + 1, y
    clc
    adc #8                      ; the lower half, eight further down
    sta oam + 5, y
    rep #$21
.a16
    tya
    adc #8
    tay
    sep #$20
.a8
    rts
.endproc

; One glyph of the timer's, as two stacked 8x8 objects: `timer_glyph` says
; which, and its top-left corner is (`obj_x`, `obj_y`). It leaves `obj_y`
; sixteen lower. The counter draws its two with this; the timer, which goes
; first and always on screen, writes its own straight to OAM.
.proc glyph_oam
.a8
.i16
    stz timer_half
each_half:
    ; Which tile: the eleven glyphs fit in a row of sixteen, so the lower half
    ; is exactly sixteen further on.
    rep #$20
.a16
    lda timer_half
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    clc
    adc timer_glyph             ; in sixteen bits it carries into the next
    and #$00FF                  ; byte, and hence the `and`
    ldx map_ofs
    clc
    adc f:map_table + M_TIMER_BASE, x
    sta temp
    sep #$20
.a8
    lda temp
    sta obj_tile
    ; vhoopppN: priority 3 —in front of both layers—, the timer's palette,
    ; and the ninth bit of the tile.
    lda temp + 1
    and #$01
    sta temp + 2
    lda f:map_table + M_TIMER_PAL, x
    and #$07
    asl a
    ora #$30
    ora temp + 2
    sta obj_attr
    jsr emit_object
    rep #$20
.a16
    lda obj_y                   ; the lower half, eight further down
    clc
    adc #8
    sta obj_y
    sep #$20
.a8
    inc timer_half
    lda timer_half
    cmp #2
    bcc each_half
    rts
.endproc

; `glyph_oam` for bank 1, where `counter_oam` lives: a `jsl` cannot come back
; with `rts`.
.proc glyph_oam_far
    jsr glyph_oam
    rtl
.endproc

