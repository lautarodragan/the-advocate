.segment "LOOSE_kept_effects"

; --- the sound effects a package leaves behind -------------------------------
;
; **An effect that went up stays in ARAM until something takes its room**,
; whether the package of the map that is entered wants it or not: the room it
; has is noted down as kept, and a package that wants it again takes it as it
; is, without uploading a byte. The case is A Blurred Line's race: its map 49
; asks for nine effects and the crash's, 50, for four of the same; every crash
; went to 50 and back, and 49's explosion, thunder and fire went up again on
; the way back —with MSU-1, 48 KB—. The race's ticks leave no room for them,
; so each waited for its `PlaySound` and stopped the picture for some twenty
; frames, three times in the crash's fire (taro, 2026-12-24).
;
; **Which version of the effect it is, its length says.** With the `.msu`'s
; effects each package has its own, at the rate its room allows, so the one
; that is there may not be the one that is wanted; two versions of an effect
; with the same length are the same rate, or so near that nobody tells them
; apart. Until 2026-12-24 nothing told the versions apart and every package
; load with MSU-1 forgot them all.
;
; `package_load_done` calls these, in this order: what is there is set aside
; —`kept_aside`—; each effect the package wants takes its own back, or lets it
; go if it is another version —`kept_take`—; what is still kept is room that is
; taken —`kept_intervals`—; and if something of the package did not fit around
; it, it all goes and the package is placed again —`kept_go`—.
.pushseg
.segment "FARBSS"
SE_KEPT:    .res 2 * SE_PLACES  ; per place, where its kept effect is, or 0
SE_LENGTH:  .res 2 * SE_PLACES  ; and how long is the one that is there, kept
                                ; or not: its version
KEPT_FIT:   .res 1              ; `PKG_COMPACT` before the first try
.popseg

; None kept: at reset, with the SPC700 empty.
.proc kept_clear_l
.a8
.i16
    ldx #0
    lda #0
other:
    sta f:SE_KEPT, x
    inx
    cpx #(2 * SE_PLACES)
    bcc other
    rtl
.endproc

; What the previous package has in ARAM, aside.
.proc kept_aside_l
.a8
.i16
    ldx #0
    rep #$20
.a16
other:
    lda f:FAR_ARAM_OF + 2 * SE_FIRST, x
    beq next
    sta f:SE_KEPT, x
    lda #0
    sta f:FAR_ARAM_OF + 2 * SE_FIRST, x
next:
    inx
    inx
    cpx #(2 * SE_PLACES)
    bcc other
    sep #$20
.a8
    rtl
.endproc

; Entry A, an effect's place already noted down for the package: if what is
; kept there is the version it wants, it is there; and if not, it is let go.
; Keeps A.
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
    bne gone
    lda f:SE_KEPT - 2 * SE_FIRST, x
    beq gone                    ; none kept
    sta f:FAR_ARAM_OF, x
gone:
    lda #0
    sta f:SE_KEPT - 2 * SE_FIRST, x
    sep #$20
.a8
    pla
    rtl
.endproc

; The room of what is kept, taken.
.proc kept_intervals_l
.a8
.i16
    ldx #0
    rep #$20
.a16
other:
    lda f:SE_KEPT, x
    beq next
    sta f:PKG_A
    lda f:SE_LENGTH, x
    sta f:PKG_LENGTH
    phx
    jsl f:sorted_interval_l
    plx
next:
    inx
    inx
    cpx #(2 * SE_PLACES)
    bcc other
    sep #$20
.a8
    rtl
.endproc

; C at 0 if nothing was kept. At 1 if something was: it goes, and what the
; package placed around it is to be placed again.
.proc kept_go_l
.a8
.i16
    ldx #0
    ldy #0
    rep #$20
.a16
other:
    lda f:SE_KEPT, x
    beq next
    lda #0
    sta f:SE_KEPT, x
    iny
next:
    inx
    inx
    cpx #(2 * SE_PLACES)
    bcc other
    sep #$20
.a8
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
