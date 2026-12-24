.segment "LOOSE_kept_effects"

; --- the sound effects a package leaves behind -------------------------------
;
; **An effect that went up stays in ARAM until something takes its room**,
; whether the package of the map that is entered wants it or not: it is kept,
; and a package that wants it again finds it there. The case is A Blurred
; Line's race: its map 49 asks for nine effects and the crash's, 50, for four
; of the same; every crash went to 50 and back, and 49's explosion, thunder
; and fire went up again on the way back —with MSU-1, 48 KB—. The race's ticks
; leave no room for them, so each waited for its `PlaySound` and stopped the
; picture for some twenty frames, three times in the crash's fire (taro,
; 2026-12-24).
;
; An effect is kept if `FAR_ARAM_OF` says where it is and `FAR_WANTS` is 0: no
; package asks for it. It does not play —`effect_now_l`—, as one that is not
; there: with the `.msu`'s effects its pitch is in its own package's list.
;
; **Which version of the effect it is, its length says.** With the `.msu`'s
; effects each package has its own, at the rate its room allows, so the one
; that is there may not be the one that is wanted; two versions of an effect
; with the same length are the same rate, or so near that nobody tells them
; apart. Until 2026-12-24 nothing told the versions apart and every package
; load with MSU-1 forgot them all.
;
; `package_load_done` calls these: each effect the package wants that is there
; in another version goes —`kept_take_l`—; and if something of the package did
; not fit around what is kept, all of that goes and the package is placed
; again —`kept_go_l`—.
.pushseg
.segment "FARBSS"
SE_LENGTH:  .res 2 * SE_PLACES  ; per place, how long is the effect that is
                                ; there: its version
KEPT_FIT:   .res 1              ; `PKG_COMPACT` before the first try
.popseg

; Entry A, an effect's place already noted down for the package: what is there
; goes if it is not the version the package wants. Keeps A.
.proc kept_take_l
.a8
.i16
    pha
    sta f:PKG_S
    jsl f:sample_row_l
    rep #$20
.a16
    lda f:sample_table + 3, x
    sta f:PKG_LENGTH
    jsl se_msu_length           ; or what the one in the `.msu` measures
.a16
    lda 1, s
    and #$00FF
    asl a
    tax
    lda f:SE_LENGTH - 2 * SE_FIRST, x
    cmp f:PKG_LENGTH
    beq same
    lda #0
    sta f:FAR_ARAM_OF, x
same:
    sep #$20
.a8
    pla
    rtl
.endproc

; C at 0 if nothing was kept. At 1 if something was: it goes, and what the
; package placed around it is to be placed again.
.proc kept_go_l
.a8
.i16
    ldy #0
    ldx #SE_FIRST
other:
    cpx #SAMPLES_N
    bcs looked
    lda f:FAR_WANTS, x
    bne next
    jsr there
    beq next
    jsr out
    iny
next:
    inx
    bra other
looked:
    cpy #0
    bne went
    clc
    rtl
went:
    ldx #0
entry:
    lda f:FAR_WANTS, x
    cmp #3
    bne settled
    lda #1
    sta f:FAR_WANTS, x
    jsr out
settled:
    inx
    cpx #SAMPLES_N
    bcc entry
    lda #0
    sta f:PKG_PARTIAL
    lda f:KEPT_FIT
    sta f:PKG_COMPACT
    sec
    rtl
.endproc

; Z at 0 if entry X has a place in ARAM. Keeps X.
.proc there
.a8
.i16
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:FAR_ARAM_OF, x
    plx
    cmp #0                      ; `plx` left Z from X
    sep #$20
.a8
    rts
.endproc

; Entry X, out of ARAM. Keeps X.
.proc out
.a8
.i16
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda #0
    sta f:FAR_ARAM_OF, x
    sep #$20
.a8
    plx
    rts
.endproc
