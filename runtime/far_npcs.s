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
; Unrolled whole, a store for each object, because the one-object-at-a-time loop
; that was in bank 0 took fifteen lines of every frame, on every map: a quarter
; of what the race had to spare —see tasks/race-2-at-60-frames.md—. By sixteens
; and in bank 1, until 2026-12-26, it was four and a half; so it is about three,
; for some three hundred bytes more, wherever there is room for them.
;
; And object 0 is in front again: who hides them all starts from it.
.pushseg
.segment "LOOSE_oam_hide"
.proc oam_hide
.a8
.i16
    stz OAM_FIRST
    lda #248
    .repeat 128, k
    sta oam + 1 + k * 4         ; each object's Y
    .endrepeat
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
.popseg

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
    sep #$20
.a8
    stz route_ev + 19, x        ; and its row is not known: `slot_rests` trusts
    rep #$20                    ; the $FF of an owner with none
.a16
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

; ===========================================================================
; Rows planted out of their place, sorted at once
; ===========================================================================
;
; `ChangeEventLocation` on an event with a graphic and no move route slot
; moves its row by hand —`plant_event`— and used to put it in its place at
; once with `fit_far`, which shifts every row in between. A page that sends
; many events away paid that once per event: on ABL's map 11 the page of
; `Light4` that a stone breaks sends its cone's ten events and itself to
; (54,82) with eleven `ChangeEventLocation`s, each past thirty or forty rows,
; and the tick took 708 of the frame's 262 lines, 432 of them in `fit_far`.
; See tasks/change-event-location-shifts-the-npc-table-per-event.md.
;
; So the planted row only waits —`npc_late_mark`—, and they are all put in
; place together —`npc_settle`— before anyone looks at the order: the OAM,
; at the start of `build_oam`, and the next `fit_npc`, which assumes every
; other row is in its place. The position goes to the row at once, as
; before: whoever reads where a row is —a picture or a battle animation on
; an event— reads the same. The order is RM2k's, the one `fit_far` keeps:
; greater key, then greater X, then greater id, and since ids are unique
; there is a single sorted table, so the rows end exactly where one
; `fit_far` per event left them.
;
; Settling moves each row once at most, and only the rows that end
; somewhere else: the waiting ones are copied out, sorted, and each one's
; place among the rest is found in one pass down the table; then the runs
; of rows between those places slide, each run with one `mvn` or `mvp`, and
; the waiting ones are copied into the gaps. In the cones' case that is the
; twenty-odd rows between (54,82) and the cones, once.
;
; **It lives in `npc_buf` itself**, behind the map's rows: the table has
; room for `NPC_MAX` rows and no map fills it, and far RAM has no room for
; this in Vampires Dawn. Its last `LATE_WORK` bytes hold the lists below,
; and the waiting rows are copied right behind the map's last one. A map
; whose rows leave no room for both fits each row at once, as before.
LATE_MAX  = 16                  ; past that many waiting, they are settled
LATE_CAP  = NPC_MAX * NPC_STRIDE
LATE_WORK = 4 * LATE_MAX * 2    ; the four lists, a word per waiting row
late_w    = npc_buf + LATE_CAP - LATE_WORK  ; each one's offset, ascending
late_ord  = late_w + LATE_MAX * 2   ; while settling: its copy, in table order
late_q    = late_ord + LATE_MAX * 2 ; the row it goes before, or the end
late_f    = late_q + LATE_MAX * 2   ; and where it ends up
; A table up to here can still have every waiting row behind it, and one
; more —`npc_settle_row`'s—.
LATE_ROOM = LATE_CAP - LATE_WORK - (LATE_MAX + 1) * NPC_STRIDE

.pushseg
.segment "FARBSS"
npc_late_n:    .res 1           ; how many rows wait, times two
; While settling: the order's fields of the copy being placed,
npc_late_key:  .res 2
npc_late_px:   .res 2
npc_late_id:   .res 2
; and the pass that finds each copy's place: the row it is at, the next
; waiting row and the bytes of rows that stay passed.
npc_late_x:    .res 2
npc_late_wi:   .res 2
npc_late_c:    .res 2
.popseg

.pushseg
.segment "FAR4"

; Row `npc_row`, just planted, waits to be put in its place; with
; `LATE_MAX` waiting they are settled now. Keeps nothing but `npc_row`.
.proc npc_late_mark
.a8
.i16
    rep #$20
.a16
    lda npc_total
    cmp #(LATE_ROOM + 1)
    bcc room
    sep #$20                    ; no room behind the table: into its place
.a8                             ; now, as before
    jml f:fit_far + FAST
.a16
room:
    lda f:npc_late_n
    and #$00FF
    tax
seen:
    dex
    dex
    bmi add
    lda late_w, x
    cmp npc_row
    bne seen
    sep #$20                    ; it was already waiting: once is enough
.a8
    rtl
.a16
add:
    lda f:npc_late_n
    and #$00FF
    tax
    lda npc_row
    sta late_w, x
    sep #$20
.a8
    inx
    inx
    txa
    sta f:npc_late_n
    ; At `LATE_MAX` they are settled; `npc_settle_row` may add one more.
    cmp #(LATE_MAX * 2)
    bcs settle
    rtl
settle:
    jmp npc_settle
.endproc

; For `fit_npc` with rows waiting: row `npc_row` was just rewritten and is
; out of its place too, so it is settled with them, and `npc_row` is left
; where it ended up —`fit_far` then finds it already there—. There is room
; for it: `npc_late_mark` never leaves `LATE_MAX` waiting.
.proc npc_settle_row
.a8
.i16
    ldx npc_row
    lda npc_buf + 8, x
    pha
    jsl f:npc_late_mark
    jsl f:npc_settle
    pla
    jsl f:event_npc_far
    sty npc_row
    rtl
.endproc

; Every waiting row, into its place. Clobbers A, X, Y, `temp` and `cmp_a`.
;
; Its own variables are the scratch of the rows' sort, `fit_far`'s and
; `refresh_npc`'s, which never run inside it: `npc_px` is how many wait, in
; bytes; `npc_py` the displacement of the run being moved, and the order's
; id in `cmp_a`.
.proc npc_settle
.a8
.i16
    lda f:npc_late_n
    bne some
    rtl
some:
    rep #$20
.a16
    and #$00FF
    sta npc_px
    ; The waiting offsets, smallest first: an insertion sort of sixteen at
    ; most. They are distinct, `npc_late_mark` sees to that.
    ldy #2
by_offset:
    cpy npc_px
    bcs copied_out
    tyx
    lda late_w, x
    sta temp
shift:
    cpx #0
    beq put
    lda late_w - 2, x
    cmp temp
    bcc put
    sta late_w, x
    dex
    dex
    bra shift
put:
    lda temp
    sta late_w, x
    iny
    iny
    bra by_offset
copied_out:
    ; Each waiting row copied behind the table, its copy's offset into
    ; `late_ord`.
    ldx #0
copy_out:
    txa
    asl a
    asl a
    asl a                       ; two bytes per entry, sixteen per row
    clc
    adc npc_total
    sta late_ord, x
    tay
    phx
    lda late_w, x
    tax
    .repeat ::NPC_STRIDE / 2, k
    lda npc_buf + k * 2, x
    sta npc_buf + k * 2, y
    .endrepeat
    plx
    inx
    inx
    cpx npc_px
    bcc copy_out
    ; The copies in table order: an insertion sort of `late_ord`, the first
    ; one the first drawn.
    ldy #2
by_order:
    cpy npc_px
    bcs ordered
    lda late_ord, y
    pha                         ; the one being placed
    tax
    jsr late_as_v               ; its fields, to compare
    tyx
shift_order:
    cpx #0
    beq put_order
    phy
    ldy late_ord - 2, x
    jsr v_before_row            ; C: it goes before the one ahead of it
    ply                         ; `ply` leaves C alone
    bcc put_order
    lda late_ord - 2, x
    sta late_ord, x
    dex
    dex
    bra shift_order
put_order:
    pla
    sta late_ord, x
    iny
    iny
    bra by_order
ordered:
    ; Where each one goes: one pass down the table, skipping the waiting
    ; rows, until the row the copy goes before —`late_q`, or the end—. The
    ; next copy goes after this one, so it starts looking there. `late_f` is
    ; where it ends up: the rows that stay above it, and the copies before
    ; it. Y is the copy.
    lda #0
    sta f:npc_late_x            ; the table
    sta f:npc_late_wi           ; the next waiting one
    sta f:npc_late_c            ; the rows that stay, passed
    ldy #0
each_copy:
    phy
    lda late_ord, y
    tax
    jsr late_as_v
    ply
seek:
    lda f:npc_late_x
    cmp npc_total
    bcs here                    ; the end
    tax
    phx
    lda f:npc_late_wi
    tax
    cmp npc_px
    lda late_w, x               ; `lda` leaves C alone
    plx
    bcs no_waiting              ; no waiting one left
    cmp f:npc_late_x
    bne no_waiting
    lda f:npc_late_wi           ; a waiting row: it is not one that stays
    inc a
    inc a
    sta f:npc_late_wi
    bra next_row
no_waiting:
    phy
    txy
    jsr v_before_row
    ply
    bcs here
    lda f:npc_late_c
    clc
    adc #NPC_STRIDE
    sta f:npc_late_c
next_row:
    lda f:npc_late_x
    clc
    adc #NPC_STRIDE
    sta f:npc_late_x
    bra seek
here:
    lda f:npc_late_x
    sta late_q, y
    tya
    asl a
    asl a
    asl a                       ; the copies before it, sixteen bytes each
    clc
    adc f:npc_late_c
    sta late_f, y
    iny
    iny
    cpy npc_px
    bcc each_copy
    ; The runs that go up, top first: the displacement of a row is sixteen
    ; bytes for each copy that goes before it, less sixteen for each waiting
    ; row that was above it. `npc_py` is it, `temp` where the run starts,
    ; X walks the waiting rows and Y the copies.
    stz npc_py
    stz temp
    ldx #0
    ldy #0
up_event:
    jsr late_next_up            ; C: the next is a copy's place, A where
    bcs up_copy
    cpx npc_px
    bcs up_done                 ; neither is left
    lda late_w, x
    jsr slide_up                ; the run before the waiting row
    lda late_w, x
    clc
    adc #NPC_STRIDE
    sta temp                    ; the next run starts after it
    lda npc_py
    sec
    sbc #NPC_STRIDE
    sta npc_py
    inx
    inx
    bra up_event
up_copy:
    jsr slide_up                ; the run before the row it goes before
    lda late_q, y
    sta temp
    lda npc_py
    clc
    adc #NPC_STRIDE
    sta npc_py
    iny
    iny
    bra up_event
up_done:
    ; And the runs that go down, bottom first, the same way backwards.
    stz npc_py
    lda npc_total
    sta temp                    ; where the run ends
    ldx npc_px
    txy
down_event:
    jsr late_next_down          ; C: the next is a copy's place
    bcs down_copy
    cpx #0
    beq down_done
    dex
    dex
    lda late_w, x
    clc
    adc #NPC_STRIDE
    jsr slide_down              ; the run after the waiting row
    lda late_w, x
    sta temp
    lda npc_py
    clc
    adc #NPC_STRIDE
    sta npc_py
    bra down_event
down_copy:
    dey
    dey
    lda late_q, y
    jsr slide_down              ; the run from the row it goes before
    lda late_q, y
    sta temp
    lda npc_py
    sec
    sbc #NPC_STRIDE
    sta npc_py
    bra down_event
down_done:
    ; The copies, into the gaps.
    ldy #0
copy_in:
    phy
    lda late_ord, y
    tax
    lda late_f, y
    tay
    .repeat ::NPC_STRIDE / 2, k
    lda npc_buf + k * 2, x
    sta npc_buf + k * 2, y
    .endrepeat
    ply
    iny
    iny
    cpy npc_px
    bcc copy_in
    sep #$20
.a8
    lda #0
    sta f:npc_late_n
    rtl

; Which comes first going down the table, the next waiting row —X— or the
; next copy's place —Y—: C set if the copy's, with its place in A. A copy
; goes before the row at its place, so on the same offset it is first; a
; waiting row and a place are never the same row.
.a16
late_next_up:
    cpy npc_px
    bcs no_copy_up
    lda late_q, y
    cpx npc_px
    bcs copy_first              ; no waiting one left: the copy's
    cmp late_w, x
    bcc copy_first
    beq copy_first
    clc
    rts
no_copy_up:
    clc
    rts
copy_first:
    sec
    rts

; The same going up the table: the previous waiting row —X less two— or the
; previous copy's place —Y less two—. Of a place and a waiting row on the way
; up, the greater offset comes first; places past the last row are the end.
late_next_down:
    cpy #0
    beq no_copy_down
    lda late_q - 2, y
    cpx #0
    beq copy_first
    cmp late_w - 2, x
    bcs copy_first
    clc
    rts
no_copy_down:
    clc
    rts

; The run from `temp` to A, up by `npc_py` if that is negative. Keeps X and
; Y.
slide_up:
    sta cmp_a                   ; where it ends
    lda npc_py
    bpl slid_up                 ; it does not go up
    lda cmp_a
    sec
    sbc temp
    beq slid_up                 ; empty
    phx
    phy
    phb
    dec a
    pha
    lda temp
    clc
    adc #.loword(npc_buf)
    tax                         ; from
    clc
    adc npc_py
    tay                         ; to
    pla
    mvn #^FAR_LENGTH, #^FAR_LENGTH
    plb
    ply
    plx
slid_up:
    rts

; The run from A to `temp`, down by `npc_py` if that is positive. Keeps X
; and Y.
slide_down:
    sta cmp_a                   ; where it starts
    lda npc_py
    beq slid_down
    bmi slid_down               ; it does not go down
    lda temp
    sec
    sbc cmp_a
    beq slid_down               ; empty
    phx
    phy
    phb
    dec a
    pha
    lda temp
    clc
    adc #.loword(npc_buf) - 1
    tax                         ; the last byte
    clc
    adc npc_py
    tay                         ; and where it goes
    pla
    mvp #^FAR_LENGTH, #^FAR_LENGTH
    plb
    ply
    plx
slid_down:
    rts

; The fields the order looks at, of the row at X, to `npc_late_key`,
; `npc_late_px` and `npc_late_id`. Keeps X and Y.
late_as_v:
    lda npc_buf + 4, x
    sta f:npc_late_key
    lda npc_buf + 0, x
    sta f:npc_late_px
    lda npc_buf + 8, x
    and #$00FF
    sta f:npc_late_id
    rts

; C=1 if the row `late_as_v` took goes before the row at Y: a greater key,
; or the same and a greater X, or both the same and a greater id
; —`fit_far`'s order—. Keeps X and Y.
v_before_row:
    lda f:npc_late_key
    cmp npc_buf + 4, y
    bne decided
    lda f:npc_late_px
    cmp npc_buf + 0, y
    bne decided
    lda npc_buf + 8, y
    and #$00FF
    eor #$FFFF
    sec
    adc f:npc_late_id           ; its id less the row's, never zero: C
decided:
    rts
.endproc

; The row of the event in A, at eight bits, in Y, or $FFFF if it has none:
; `event_npc`, which every `ChangeEventLocation` of an event with no slot
; asks. It compares eight rows a pass, against one and a sixteen-bit step
; each: on ABL's map 11 the eleven events the broken `Light4` sends away
; took 160 lines to find. A pass may read past the table's end —its rows
; are stale, or another variable— and a match there is no row. Keeps X;
; leaves the event in `temp`, as `event_npc` always did.
.proc event_npc_far
.a8
.i16
    sta temp
    ldy #$0000
group:
    cpy npc_total
    bcs none
    .repeat 8, k
    cmp npc_buf + 8 + k * NPC_STRIDE, y
    beq .ident(.sprintf("at%d", k))
    .endrepeat
    rep #$21
.a16
    tya
    adc #(8 * NPC_STRIDE)
    tay
    sep #$20
.a8
    lda temp
    bra group
at0:
    rtl                         ; below `npc_total`: the pass started there
    .repeat 7, k
.ident(.sprintf("at%d", k + 1)):
    rep #$21
.a16
    tya
    adc #((k + 1) * NPC_STRIDE)
    bra found
.a8
    .endrepeat
.a16
found:
    tay
    sep #$20
.a8
    cpy npc_total
    bcs none
    rtl
none:
    ldy #$FFFF
    rtl
.endproc
.assert .loword(npc_buf) + (NPC_MAX + 8) * NPC_STRIDE < $2100, error, "event_npc_far reads up to eight rows past the table: they must not reach the PPU's registers"
.popseg

; --- the slot at rest --------------------------------------------------------

.pushseg
.segment "FAR3"                 ; FAR4 is full on the test game's `lint`

; Whether slot X has nothing to do on this tick: the carry. Its route ended,
; no step, jump or wait is left, its walk cycle has settled, and its row
; already shows the pose `refresh_npc` would write. `slot_frame` skips it then.
;
; **It is asked on every tick and remembered nowhere.** A mark on the slot
; would have to be taken off by everyone who touches a character at rest —a
; new route, a page, the turn toward the hero, the poses a battle took—, and
; the one forgotten would leave it drawn as it was. Comparing, what any of
; them wrote differs, and the slot does its work until it does not. Where it
; stands is the exception, and is not compared: only `plant_event` moves
; someone at rest, and it says so in +6, which the next frame's work clears.
;
; Nor is the slot freed: it is where the speed, the frequency and the flags
; the route left live, which RM2k keeps, and `reclaim_slot` already gives it
; to who asks when none is left. Until 2026-12-23 it did all the work of one
; that moves for as long as the map lasted: The Longing Ribbon's map 7 closes
; its gates with eleven routes, and they were a fifth of the frame.
;
; Keeps X; A, Y and `temp` are lost.
.proc slot_rests
.a8
.i16
    lda route_ev + 5, x
    cmp route_ev + 4, x
    bcc works                   ; commands left
    lda route_ev + 6, x         ; the step's last frame, for the walk cycle
    ora route_ev + 7, x
    ora route_ev + 9, x
    ora route_ev + 13, x
    bne works
    lda route_ev + 18, x
    bit #$B0                    ; it turns or steps in place, or was reloaded
    bne works                   ; this frame
    lsr a
    bcc forced
    lsr a
    bcs works                   ; its page's, which repeats
    bra cycle
forced:
    lda route_ev + 27, x
    bne works                   ; its page's to go back to
    lda route_ev + 12, x
    and #ROUTE_EV_REPEATS
    bne works
cycle:
    ; What `animate_ev_route` leaves when it has nothing more to change.
    lda route_ev + 12, x
    bit #ROUTE_FIXED_GRAPHIC
    bne settled
    and #$02
    beq by_count
    lda route_ev + 10, x        ; stopped: the middle column, from its start
    dec a
    ora route_ev + 11, x
    beq settled
works:
    clc
    rtl
by_count:
    lda route_ev + 10, x
    lsr a
    bcc works                   ; on its way to the middle column
    lda route_ev + 17, x
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
    lda route_ev + 11, x
    inc a
    cmp anim_idle - 1, y
    bcc works                   ; and the count, to its limit: the next step's
    lda route_ev + 11, x        ; first change of column hangs from it
    cmp anim_continues - 1, y
    bcs works
settled:
    lda route_ev + 0, x
    cmp f:TURN_EV
    beq works                   ; it faces the hero
    ; Its row, as `slot_npc` remembers it: here and not there because twelve
    ; of these are asked on every tick.
    lda route_ev + 19, x
    beq seek
    cmp #$FF
    beq rests                   ; no graphic: looked for once, and not there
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
    lda npc_buf + 8, y          ; it is in the table: `slot_npc` left it there,
    cmp route_ev + 0, x         ; and the table does not shrink on a map
    beq has_row
seek:
    jsl f:slot_npc + FAST
    cpy #$FFFF
    bne has_row
    lda #$FF                    ; the rows are the map's: it will not have one
    sta route_ev + 19, x
    bra rests
has_row:
    ; The pose, as `refresh_npc` works it out. A still row outside a cache
    ; does not follow the route at all: see `still_turn`.
    lda npc_buf + 9, y
    cmp #NPC_STILL
    bne pose
    lda f:SHARE_N
    bpl rests
pose:
    lda route_ev + 8, x
    cmp #ROUTE_EV_NO_FACE
    bne has_dir
    lda npc_buf + 10, y
has_dir:
    sta temp
    asl a
    adc temp                    ; the carry is clear: a direction is 0 to 3
    sta temp
    lda route_ev + 10, x
    cmp #$03
    bne column
    lda #$01
column:
    clc
    adc temp
    cmp npc_buf + 12, y
    beq rests
    clc                         ; another, or owed: `POSE_OWED`, a full queue
    rtl
rests:
    sec
    rtl
.endproc
.popseg
