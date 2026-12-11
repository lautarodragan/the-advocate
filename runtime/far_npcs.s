.segment "FAR"
.a8
.i16

; ===========================================================================
; The NPCs, their move route slots and the OAM, from bank 1
; ===========================================================================
;
; What runs for each event that moves, or for each NPC row, on every frame or
; on every step that starts. In the race —forty cars, five of them moving—
; this took almost a hundred lines of the frame's 262, and bank 0 had no room
; to make it faster: it lives here, in the fast mirror, and the callers over
; there come in with `jsl f:... + FAST`. See
; tasks/race-2-at-60-frames.md.

; --- an NPC row that changed, into its place --------------------------------
;
; Leaves row `npc_row` where it now belongs, with the table already sorted,
; and `npc_row` at its new place. The order is RM2k's: greater Y —which goes
; inside the key, together with the layer—, then greater X, and then greater
; id. The three tie-breakers are needed because an event that walks changes
; row all the time and ties with anyone; with still NPCs it was hardly ever
; noticeable.
;
; Only the one that changed is moved: Y changes by two pixels per frame, and
; sorting the whole table every frame would cost the same even if nobody
; moved. Until 2026-09-27 it moved one place at a time, swapping the two whole
; rows at each one; in the race a car that changes lane goes past the seven or
; eight on the lane next to it at once, and five cars starting their step on
; the same frame added up to thirty lines. Now it first searches how far it
; goes, comparing with its key, and the rows in between are shifted all
; together with an `mvn`/`mvp`: the same order in the end, which is the one
; the one-by-one swaps left.
;
; Clobbers `temp` and `cmp_a`, and X and Y.
.proc fit_far
.a8
.i16
    rep #$20
.a16
    ldx npc_row
    lda npc_buf + 4, x
    sta temp                    ; its key: the layer and the Y
    lda npc_buf + 0, x
    sta temp + 2                ; its X
    lda npc_buf + 8, x
    and #$00FF
    sta cmp_a                   ; its event
    ; Does it go up? As long as it goes before the one above.
    txy
upload:
    cpy #$0000
    beq cap_up
    lda temp
    cmp npc_buf + 4 - NPC_STRIDE, y
    bne s_per_key
    lda temp + 2
    cmp npc_buf + 0 - NPC_STRIDE, y
    bne s_per_key
    lda npc_buf + 8 - NPC_STRIDE, y
    and #$00FF
    cmp cmp_a
    bcs cap_up                  ; the one above has the greater or equal id
    bra s_pass
s_per_key:
    bcc cap_up                  ; the one above goes first
s_pass:
    tya
    sec
    sbc #NPC_STRIDE
    tay
    bra upload
cap_up:
    cpy npc_row
    beq no_uploads
    ; It goes up to Y: the row, set aside; the ones from Y to its own, one
    ; place down; and the row at Y.
    sty cmp_a                   ; where it goes (its event is no longer needed)
    jsr set_aside
    phb
    lda npc_row
    sec
    sbc cmp_a                   ; how many bytes are shifted
    dec a
    pha
    lda npc_row
    clc
    adc #.loword(npc_buf) - 1
    tax                         ; the last of the ones shifted
    adc #NPC_STRIDE             ; carry was left at zero
    tay                         ; and where it goes
    pla
    mvp #^FAR_LENGTH, #^FAR_LENGTH
    plb
    ldx cmp_a
    jsr go_back
    sep #$20
.a8
    rtl
.a16
no_uploads:
    ; Does it go down? As long as the one below goes before it.
lower:
    tya
    clc
    adc #NPC_STRIDE
    cmp npc_total
    bcs cap_down
    tax
    lda npc_buf + 4, x
    cmp temp
    bne b_per_key
    lda npc_buf + 0, x
    cmp temp + 2
    bne b_per_key
    lda npc_buf + 8, x
    and #$00FF
    cmp cmp_a
    beq cap_down                ; the same id: it does not pass
    bcc cap_down                ; the one below has the smaller id
    bra b_pass
b_per_key:
    bcc cap_down                ; the one below goes after
b_pass:
    txy
    bra lower
cap_down:
    cpy npc_row
    beq ready
    sty cmp_a
    jsr set_aside
    phb
    tya
    sec
    sbc npc_row                 ; how many bytes are shifted
    dec a
    pha
    lda npc_row
    clc
    adc #.loword(npc_buf)
    tay                         ; where they go: where it was
    adc #NPC_STRIDE
    tax                         ; and from where: the one after it
    pla
    mvn #^FAR_LENGTH, #^FAR_LENGTH
    plb
    ldx cmp_a
    jsr go_back
ready:
    sep #$20
.a8
    rtl

; Row `npc_row`, set aside in `NPC_ROW_SEPARATE`; and back at X.
.a16
set_aside:
    ldx npc_row
    .repeat ::NPC_STRIDE / 2, k
    lda npc_buf + k * 2, x
    sta f:NPC_ROW_SEPARATE + k * 2
    .endrepeat
    rts
go_back:
    .repeat ::NPC_STRIDE / 2, k
    lda f:NPC_ROW_SEPARATE + k * 2
    sta npc_buf + k * 2, x
    .endrepeat
    stx npc_row
    rts
.endproc
.assert .bankbyte(npc_buf) = 0 && .loword(npc_buf) < $2000, error, "fit_far shifts the rows in bank $7E: npc_buf has to be in low RAM"

; --- the objects, hidden -----------------------------------------------------
;
; All objects start hidden, and `build_oam` does it at the start of every
; frame: **small, at Y 248**. The map's small size is 8x8 —`OBSEL_VALUE` in
; rm2k-snes-mapdata—, so it covers 248 to 255: off every line an emulator
; evaluates, and without wrapping to the top. Not at 224, where they were
; until 2026-12-10: Mesen2 and bsnes's accurate PPU evaluate line 224 too
; —for line 225, which is not shown—, and the hundred hidden objects there
; raised `STAT77`'s range over every frame of every map, which the debug
; screen counts; see "The PPU's flags" in debug_switches.s. And not at
; 240: bsnes's accurate PPU goes on evaluating the vblank's lines up to
; 240, after the NMI read the flags and before line 0 clears them —which
; the NMI does not see, but a later read would—. And all small, object 0
; too —it was large since the hero was written there by hand—: a large one
; is 32 tall, and from 248 it would wrap into lines 0 to 23.
;
; Unrolled and in bank 1 —in the fast mirror—, because the one-object-at-a-time
; loop that was in bank 0 took fifteen lines of every frame, on every map: a
; quarter of what the race had to spare. This way it is about four. See
; tasks/race-2-at-60-frames.md.
.proc oam_hide
.a8
.i16
    ldx #$0000
big:
    lda #248
    .repeat 16, k
    sta oam + 1 + k * 4, x      ; each object's Y
    .endrepeat
    rep #$21                    ; M at sixteen and carry at zero
.a16
    txa
    adc #16 * 4
    tax
    sep #$20
.a8
    cpx #512
    bne big
    ; The small table: two bits per object, the high one says whether it is
    ; large. None is.
    rep #$20
.a16
    .repeat 16, k
    stz oam_high + k * 2
    .endrepeat
    sep #$20
.a8
    rtl
.endproc

; --- the move route slots -----------------------------------------------------

; Move route slot X —in bytes, times ROUTE_EV_STRIDE— has just become event
; A's: it is noted in its parallel state, `PAIR_SLOT`, so that `one_parallel`
; does not have to search for it. It belongs to the two places that hand out
; a slot —`route_for_event` and `apply_pages`—, and lives here because
; of bank 0. Does not touch A, X or Y.
.proc slot_record
    php
    rep #$30
.a16
.i16
    pha
    phx
    phy
    and #$00FF
    asl a
    asl a
    asl a                       ; times PAIR_BYTES
    tay
    txa
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a                       ; from bytes to slot number
    inc a
    tyx
    sep #$20
.a8
    sta f:FAR_LENGTH + FAR_PAIR_STATE + PAIR_SLOT, x
    rep #$20
.a16
    ply
    plx
    pla
    plp
    rtl
.endproc
.assert ROUTE_EV_STRIDE = 32, error, "slot_record divides by ROUTE_EV_STRIDE with five lsr"

; The `npc_buf` row of the event of move route slot X, in Y, or $FFFF if it
; has none. It is `event_npc` for `refresh_npc`, which asks for it for
; every event that moves and on every frame: the search walks the rows from
; the first one, and on a map with forty events it was four lines for each.
;
; The row is remembered in the slot's +19, plus one, and is trusted only if
; it still belongs to that event: the rows are reordered when two events
; cross in Y (`fit_npc`), and a slot just taken carries whatever was left
; in it. Otherwise, it is searched for and noted. Does not touch X; A is lost.
.proc slot_npc
.a8
.i16
    lda route_ev + 19, x
    beq seek
    dec a
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a                       ; times NPC_STRIDE
    tay
    sep #$20
.a8
    cpy npc_total
    bcs seek                    ; outside the table: a leftover
    lda npc_buf + 8, y
    cmp route_ev + 0, x
    beq ready
seek:
    lda route_ev + 0, x
    sta temp
    ldy #$0000
other:
    cpy npc_total
    beq none
    lda npc_buf + 8, y
    cmp temp
    beq found
    rep #$20
.a16
    tya
    clc
    adc #NPC_STRIDE
    tay
    sep #$20
.a8
    bra other
found:
    rep #$20
.a16
    tya
    lsr a
    lsr a
    lsr a
    lsr a
    inc a
    sep #$20
.a8
    sta route_ev + 19, x
ready:
    rtl
none:
    ldy #$FFFF
    rtl
.endproc
.assert NPC_STRIDE = 16, error, "slot_npc multiplies by NPC_STRIDE with four asl"

; One frame of the turn in place of slot X, whose page spins —`AnimType_spin`,
; bit 7 of +18—: it is the start of `Game_Character::UpdateAnimation`. The
; count at +11 goes up every frame, walking or not, and on reaching the
; speed's limit it faces a quarter further clockwise —up, right, down, left—.
; The column, +10, is left as the page put it: nothing animates it, not even
; a step, and command 38 does not stop it. That its steps do not turn it is
; `move` in `ev_route_frame`. Keeps X; A, Y and `temp` are lost.
.proc spin_step
.a8
.i16
    inc route_ev + 11, x
    lda route_ev + 17, x        ; the speed, 1 to 6
    phx
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:spin_frames - 1, x
    plx
    sta temp
    lda route_ev + 11, x
    cmp temp
    bcc ready
    stz route_ev + 11, x
    lda route_ev + 8, x
    cmp #ROUTE_EV_NO_FACE
    bne turn
    jsl f:slot_npc + FAST       ; it has not turned yet: from where its page faces
    cpy #$FFFF
    beq ready                   ; without a row there is nothing to turn
    lda npc_buf + 10, y
turn:
    inc a
    and #$03
    sta route_ev + 8, x
ready:
    rtl
.endproc

; Every how many frames it turns, by speed: `GetSpinAnimFrames`.
spin_frames:
    .byte 24, 16, 12, 8, 6, 4
.assert NPC_MAX < 255, error, "slot_npc stores the row plus one in a byte"

; --- the transparency a route raises and lowers -----------------------------
;
; A route's 40 raises its character's transparency by one and 41 lowers it,
; from 0 to 7: `Game_Character::UpdateMoveRoute`, which clamps it and does not
; touch the stop counter, so the next command runs on this same frame. What
; the console draws of it is all or nothing —see `TRANSP_HIDDEN`—. ABL's map
; 2 screen is four events that five 40s each fade into the panorama when Core
; gets in, and five 41s bring them back.
;
; An event keeps its level in its row's +14, which is 0 when its page draws
; nothing and otherwise one plus twice the level: whoever only asks whether
; the row draws —the hero's passability, `posed_row`, the battle animation—
; still reads nonzero, and `build_oam` tells the level apart with a `dec` and
; a `cmp`. A row that draws nothing has no level to keep: in RM2k it would
; outlive a route's change of graphic, and here it starts at 0 again. A new
; page sets it to the page's —3 if it is translucent, else 0—: that is
; `page_graphic`, for the events whose graphic follows the page; one whose
; graphic does not keeps its level across pages, where RM2k sets it again.
;
; Slot X's event, A the command, 40 or 41. Keeps X; A and Y are lost.
.proc ev_transparency
.a8
.i16
    pha
    jsl f:slot_npc + FAST
    pla
    cpy #$FFFF
    beq ready                   ; an event without a graphic has no row
    lsr a                       ; C: 41, it lowers
    lda npc_buf + 14, y         ; `lda` leaves C alone
    beq ready                   ; its page draws nothing: no level to keep
    bcs lower
    cmp #(1 + 2 * 7)
    bcs ready                   ; 7 is the most
    adc #2                      ; C is clear
    bra store
lower:
    cmp #(1 + 2 * 1)
    bcc ready                   ; 0 is the least
    sbc #2                      ; C is set
store:
    sta npc_buf + 14, y
ready:
    rtl
.endproc

; The same on the hero, whose level is `hero_transp` as it is. A the command,
; 40 or 41.
.proc hero_transparency
.a8
.i16
    lsr a                       ; C: 41, it lowers
    lda hero_transp
    bcs lower
    cmp #7
    bcs ready                   ; 7 is the most
    inc a
    bra store
lower:
    cmp #1
    bcc ready                   ; 0 is the least
    dec a
store:
    sta hero_transp
ready:
    rtl
.endproc
