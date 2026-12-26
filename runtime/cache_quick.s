.pushseg
.segment "LOOSE_cache_quick"

; `cache_want` for the row whose slot still holds what it asks for, which on
; almost every frame is every row on screen: the same answer without noting the
; row, its event and its key in far RAM for whoever has to look for a slot. Any
; other —the one facing the hero, who may be in the turn slot; one with no slot, or
; whose slot holds another key by now; one whose slot is reserved— goes to
; `cache_want`, which asks everything again. And so does every row in a pass that
; measures how far the ones drawn are, since that is noted there: see "who
; waits" in cache_slots.s.
;
; Row X, as there, and what it leaves is the same: the carry clear, `obj_tile`
; and `obj_attr` set, the slot's age at 0, X kept. Clobbers `temp`. Until
; 2026-12-26 every row took the long way, over a line each: on Unterwegs in
; Düsterburg's map 348, fifty characters on one screen, 0.41 of the frame.
.proc cache_quick
.a8
.i16
    lda f:CACHE_MEASURE
    bne long
    lda npc_buf + 8, x
    cmp f:TURN_EV
    beq long
    lda npc_buf + 9, x          ; its key, as `cache_want`'s `asks`
    cmp #NPC_STILL
    beq still
    lda npc_buf + 6, x
    bmi keyed
    lda npc_buf + 8, x
    ora #$80
    bra keyed
still:
    lda npc_buf + 6, x
keyed:
    sta temp
    phx
    rep #$20
.a16
    lda npc_buf + 8, x
    and #$00FF
    tax
    lda f:CACHE_EV, x           ; its slot
    and #$00FF
    cmp #$00FF
    beq none
    tax
    sep #$20
.a8
    lda f:CACHE_KEY, x
    cmp temp
    bne other
    txa
    cmp f:CACHE_RES_SLOT
    beq other
    lda #0
    sta f:CACHE_AGE, x
    rep #$20
.a16
    txa                         ; `cache_tile`
    asl a
    clc
    adc f:CACHE_REC
    tax
    lda f:cache_data + 3, x
    and #$01FF
    sta temp
    plx
    lda npc_buf + 6, x          ; the row's attributes, on top, but for the tile's
    and #$FE00                  ; ninth bit
    ora temp
    sta obj_tile                ; and `obj_attr`, the byte after
    sep #$20
.a8
    clc
    rtl
none:
    sep #$20
other:
.a8
    plx
long:
    jml f:cache_want + FAST
.endproc
.assert obj_attr = obj_tile + 1, error, "cache_quick writes obj_tile and obj_attr as one word"

.popseg
