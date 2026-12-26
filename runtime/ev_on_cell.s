.pushseg
.segment "LOOSE_ev_on_cell"

; The next event on a cell, from the end of `ev_pos_buf` back: `cell_blocked`
; and `action_in_cell`, which a step and a bump against anything ask, walk every
; event of the map for it.
;
; A the cell's x and `cmp_b` its y; Y past the first one to look at —`ev_total`
; times EV_STRIDE to start, and what the last call left in it to go on—. The
; carry is set if there is one, with Y on it; clear if there is none left. In
; sixteen bits; clobbers A, X and `cmp_a`.
;
; **Eight compares a turn**, with the x held in A: nine cycles an event against
; the nineteen and twenty-three of the loops the two had until 2026-12-25, on a
; map that may have a hundred and twenty. The turns start at a multiple of
; eight and the first one is entered in the middle, at the event asked for, so
; nothing is read past it.
.proc ev_on_cell
.a16
.i16
    sta cmp_a
    tya
    beq none
    dec a                       ; into the last one's bytes
    and #$001C                  ; which of the eight it is, times EV_STRIDE
    lsr a
    tax
    tya
    dec a
    and #$FFE0                  ; and where its eight start
    tay
    lda cmp_a
    jmp (entries, x)
none:
    clc
    rtl
    ; The four last ones' second compare here and the others' at the end, for the
    ; branches' reach.
    .repeat 4, i
.ident(.sprintf("same%d", i + 4)):
    ldx ev_pos_buf + (i + 4) * EV_STRIDE + 2, y
    cpx cmp_b
    bne .ident(.sprintf("on%d", i + 4))
    tya
    ora #(i + 4) * EV_STRIDE    ; Y is a multiple of thirty-two
    bra found
    .endrepeat
found:
    tay
    sec
    rtl
turn:
    tay
    lda cmp_a
    .repeat 8, i
.ident(.sprintf("at%d", 7 - i)):
    cmp ev_pos_buf + (7 - i) * EV_STRIDE, y
    beq .ident(.sprintf("same%d", 7 - i))
.ident(.sprintf("on%d", 7 - i)):
    .endrepeat
    tya
    sec
    sbc #8 * EV_STRIDE
    bcs turn
    rtl                         ; with the carry clear: none
    .repeat 4, i
.ident(.sprintf("same%d", i)):
    ldx ev_pos_buf + i * EV_STRIDE + 2, y
    cpx cmp_b
    bne .ident(.sprintf("on%d", i))
    tya
    ora #i * EV_STRIDE    ; Y is a multiple of thirty-two
    bra found
    .endrepeat
entries:
    .word .loword(at0), .loword(at1), .loword(at2), .loword(at3)
    .word .loword(at4), .loword(at5), .loword(at6), .loword(at7)
.endproc
.assert EV_STRIDE = 4, error, "ev_on_cell masks and halves by EV_STRIDE by hand"

.popseg
