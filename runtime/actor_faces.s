; --- an actor's face, which `ChangeActorFace` changes -----------------------
;
; The faces an actor can have are all known when building: the database's
; and the literals of the game's `ChangeActorFace`s, which the event compiler
; numbers from one —`actor_faces` in its indices— and the converter puts in
; ROM with the database's, each different face once in `face_art`. So what
; changes at run time is one byte per actor some `ChangeActorFace` changes
; —`face_actor` says which, in order—: which of those faces it carries, 0 the
; database's. `actor_face_art` says where each one is in `face_art`.
;
; The menu and the actor choice show the face an actor carries now, through
; `face_show`; the slot screen, the one in the saved game, through
; `actor_face_saved`: RM2k's save screen draws each member's face as it was
; saved. Nothing else draws an actor's face: a message's is
; `ChangeFaceGraphic`'s, and the battle draws none. A cartridge whose game
; changes no face carries no byte and no table, and both answer the
; database's.
;
; Like `actor_names.s`, in `FAR3`, which is where `face_show` is, the one
; that calls it.

.if ::FACE_ACTORS_N > 0
.pushseg
.segment "FARBSS"
; Which face each actor some `ChangeActorFace` changes carries, by its place
; in `face_actor`: 0 the database's, k the k-th of `actor_face_art`. It
; travels in the save, right before the names —see `save_table`—, and reset
; clears it.
ACTOR_FACE: .res FACE_ACTORS_N
.popseg
.endif

; Where the faces are in a saved game, for the slot screen: `FACE_ACTORS_N`
; bytes —`SAVE_BYTES` adds them— right before the names.
SAVE_FACES = SAVE_NAMES - FACE_ACTORS_N

.pushseg
.segment "FAR3"

; A8: an actor. Returns in A8 the place in `face_art` of the face it carries
; now, or $FF if it has none —this ROM does not know it, it is DummyHero, or
; a `ChangeActorFace` took its face away—. `_saved` is the one it carries in
; the saved game of slot `slot`. Both clobber X; any data bank.
.proc actor_face_now
.a8
.i16
    pha                         ; 1, s: the actor
.if ::FACE_ACTORS_N > 0
    jsr face_place
    bcs database
    lda f:ACTOR_FACE, x
carried:
    ; A: the face the actor carries, 0 the database's, with its flags.
    beq database
    dec a                       ; they count from one
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    pla
    lda f:actor_face_art, x
    rts
.endif
database:
    pla
    cmp #SLOT_ACTORS_N
    bcs none
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:actor_face, x
    rts
none:
    lda #$FF
    rts
.endproc

.if ::STATUS_SCREEN
; For the status screen, in another bank.
actor_face_far:
    jsr actor_face_now
    rtl
.endif

.proc actor_face_saved
.a8
.i16
.if ::FACE_ACTORS_N > 0
    pha                         ; 1, s: the actor, as `actor_face_now` keeps it
    jsr face_place
    bcs database
    phb
    lda slot
    clc
    adc #SRAM_BANK
    pha
    plb
    lda SRAM_DATA + SAVE_FACES, x ; the data bank is the slot's: absolute
    plb
    cmp #0                      ; `plb` left the flags of the bank
    jmp actor_face_now::carried
database:
    lda #0
    jmp actor_face_now::carried
.else
    jmp actor_face_now
.endif
.endproc

.if ::FACE_ACTORS_N > 0
; A8: an actor. Returns its place in `face_actor` in X, with C clear, or C set
; if no `ChangeActorFace` changes it. Keeps A.
.proc face_place
.a8
.i16
    pha
    rep #$20
.a16
    and #$00FF
    ldx #0
other:
    cpx #FACE_ACTORS_N * 2
    bcs none
    cmp f:face_actor, x
    beq found
    inx
    inx
    bra other
found:
    txa
    lsr a                       ; an even number: C clear
    tax
none:
    sep #$20
.a8
    pla                         ; `pla` keeps C
    rts
.endproc
.endif

; `ChangeActorFace`: OP_ACTOR_FACE's two operands —the actor's place in
; `face_actor` and the face, from one—, read with Y at them, and Y past them
; on return. A cartridge where no `ChangeActorFace` changes a face never
; emits it.
.proc change_face
.a8
.i16
.if ::FACE_ACTORS_N > 0
    lda [code_ptr], y           ; the place
    iny
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda [code_ptr], y           ; the face
    sta f:ACTOR_FACE, x
.endif
    iny
    rtl
.endproc

; No face changed: at reset, before loading the save, which overwrites it.
; `actor_names_clear` ends here.
.proc actor_faces_clear
.a8
.i16
.if ::FACE_ACTORS_N > 0
    ldx #FACE_ACTORS_N - 1
    lda #0
other:
    sta f:ACTOR_FACE, x
    dex
    bpl other
.endif
    rtl
.endproc

.popseg
