.segment "FAR"
.a8
.i16

; --- the events that walk by a movement type ---------------------------------
;
; A page whose movement type is random, vertical, horizontal, toward the hero
; or away from him —`MoveType_random` to `MoveType_away`, 1 to 5— walks with
; no route of its own: each time it has stood still long enough, RM2k decides
; one step, `Game_Event::UpdateSelfMovement`. The converter gives that page an
; own route of a single command, `ROUTE_BY_TYPE` plus its type —49 to 53, not
; RM2k's—, which repeats; `ev_route_frame` sends it here. That way the type
; rides on everything a route already has: its slot, the step, the walk cycle,
; the wait after each step, the bump into the hero that fires an event's
; touch, and the stop while the interpreter runs a page. See `route::own` in
; rm2k-snes-events.
;
; What each decision is, from easyrpg-player's `game_event.cpp`:
;
; * random, `MoveTypeRandom`: of ten draws, three go straight on, two turn
;   left, two right, one turns back, and two stand still a random part of the
;   wait. The wait after a step is the step's times three to six fifths,
;   `SetMaxStopCountForRandom`.
; * vertical and horizontal, `MoveTypeCycle`: down —right— until something
;   is in the way, and after twenty frames of trying it turns back; up —left—
;   the same, and back down.
; * toward and away, `MoveTypeTowardsOrAwayPlayer`: off screen, a random
;   direction; on screen, of ten draws one goes on the way it was going, one
;   at random, and eight toward the hero —or away from him—.
;
; And what all of them do when the step is refused, which is not a route's
; "retry the command": the event does not turn —`SetFacing(prev_dir)`— and
; tries again on the next frame, a new decision each time; after sixty frames
; in vain, or if the bump fired a page, it turns where it tried and starts
; the whole wait over, `SetStopCount(0)`.
;
; The slot's +14 is this file's while the type walks: the frames it has been
; trying in vain, in bits 0 to 5, and in bit 6 whether +30, the direction of
; its last step, is worth reading. It is a jump's dx, which no type walks: a
; route forced on the event can jump, and `resume_page` clears it when the
; type comes back, as `load_page_into_slot` does when the page arrives.
;
; The draws come from a xorshift of their own, `walk_rng`, seeded at reset:
; the map's one is `ControlVars`'s, and walkers drawing from it every few
; frames would change every random number a page asks for. Not RM2k's
; generator either, so a random walk is random but not the same walk.

.pushseg
.segment "FARBSS"
walk_rng:    .res 2         ; the walkers' xorshift
; The command being decided —`ROUTE_BY_TYPE` plus the type— while its step is
; tried, so that `ev_route_frame` sends the refusal and the success here; 0
; when there is none. Bit 7: a cycle already tried the way back this frame.
walk_kind:   .res 1
walk_face:   .res 1         ; where the slot faced before trying
walk_cur:    .res 1         ; the direction it was going
walk_toward: .res 1         ; and the one toward the hero
walk_tries:  .res 1         ; the frames it had tried in vain before this one
.popseg

; Not RM2k's command codes: theirs end at 41. See `route::ROUTE_BY_TYPE`.
ROUTE_BY_TYPE = 48
WALK_RANDOM     = ROUTE_BY_TYPE + 1
WALK_VERTICAL   = ROUTE_BY_TYPE + 2
WALK_HORIZONTAL = ROUTE_BY_TYPE + 3
WALK_AWAY       = ROUTE_BY_TYPE + 5
WALK_TRYING = $3F           ; in +14: the frames trying in vain
WALK_KNOWN  = $40           ; in +14: +30 is its last step's direction
; Any value but zero, which a xorshift never leaves.
WALK_SEED   = $2B1D
; RM2k's margin around the screen for toward and away, two cells.
WALK_MARGIN = 32
; How many route slots a walker by type leaves free for the forced routes:
; the page that sends the most events walking at once in ABL moves four.
WALK_RESERVE = 4
; In a page's speed byte: its slot can be lent. It walks by a type, or repeats
; a route that stays on its cell: see `route::lends` in rm2k-snes-events and
; `page_table` in rm2k-snes-mapdata.
PAGE_LENDS = $08

.proc walk_boot
.a8
.i16
    rep #$20
.a16
    lda #WALK_SEED
    sta walk_rng
    sep #$20
.a8
    lda #0
    sta walk_kind
    rtl
.endproc

; The next draw, its high byte in A. The same xorshift as `random_next`, on
; its own state. Clobbers `temp`; keeps X and Y.
.proc walk_random
.a8
.i16
    rep #$20
.a16
    lda walk_rng
    sta temp
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    eor temp
    sta temp                    ; x ^= x << 7
    xba
    and #$00FF
    lsr a
    eor temp
    sta temp                    ; x ^= x >> 9
    xba
    and #$FF00
    eor temp                    ; x ^= x << 8
    sta walk_rng
    sep #$20
.a8
    xba                         ; the high byte, which mixes better
    rts
.endproc

; A draw from 0 to A - 1, with A from 1 to 255: the high byte of the draw
; times A, by the hardware multiplier. Clobbers `temp`; keeps X and Y.
.proc walk_below
.a8
.i16
    pha
    jsr walk_random
    sta WRMPYA
    pla
    sta WRMPYB                  ; eight cycles until the product is there
    nop
    nop
    nop
    nop
    lda RDMPYL + 1
    rts
.endproc

; The frames a random walker waits after a step, into A: the step's times
; three to six, over five. It is `SetMaxStopCountForRandom`; the pause that
; stands still a part of it draws a new one rather than remembering the last,
; which is the same distribution and saves the byte. With frequency 1 the
; step's is already held at 255, and six fifths of it do not fit a byte:
; it is held at 255 too.
.proc random_wait
.a8
.i16
    jsr step_wait
    sta WRMPYA
    lda #4
    jsr walk_below_keeping_a    ; 0 to 3
    clc
    adc #3
    sta WRMPYB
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
    lda #5
    sta WRDIVB                  ; sixteen cycles until the quotient is there
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda RDDIVL + 1
    beq fits
    lda #255
    rts
fits:
    lda RDDIVL
    rts
.endproc

; `walk_below` for `random_wait`, which has WRMPYA loaded: the multiplier's
; two inputs are only read when WRMPYB is written, so it is enough to keep
; the draw's product from being started. A draw from 0 to 3, by its two high
; bits.
.proc walk_below_keeping_a
.a8
.i16
    jsr walk_random
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    rts
.endproc

; The frames any character waits after a step, by slot X's frequency:
; `route_after_step`. Keeps X.
.proc step_wait
.a8
.i16
    phx
    lda route_ev + 16, x
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:route_after_step, x
    plx
    rts
.endproc

; The wait after a step that just ended in slot X, into A: a random walker's
; is its own, the rest's `route_after_step`. It is what `ev_route_frame`
; asks when a step ends. Its route says what it is: only a page's that walks
; by a type has one command from `ROUTE_BY_TYPE` on. Keeps X.
.proc walk_after_step
.a8
.i16
    lda route_ev + 18, x
    and #$01
    beq any
    rep #$20
.a16
    lda route_ev + 1, x
    sta route_ptr
    sep #$20
.a8
    lda route_ev + 3, x
    sta route_ptr + 2
    lda [route_ptr]
    cmp #WALK_RANDOM
    bne any
    jsr random_wait
    bra waits
any:
    jsr step_wait
waits:
    jml f:walk_gives            ; in `FAR4`, and it returns from there
.endproc

; The decision of slot X, whose command `walk_kind` already has, with the
; event's cell in `cell_x`/`cell_y` and the direction toward the hero in A.
; Returns the direction to try, or $FF if it stands still: then its wait is
; already set. Keeps X.
.proc walk_choose
.a8
.i16
    sta walk_toward
    lda route_ev + 8, x
    sta walk_face
    jsr walk_direction
    sta walk_cur
    lda walk_kind
    cmp #WALK_RANDOM
    beq random
    cmp #WALK_HORIZONTAL + 1
    bcc cycle
    jmp toward_or_away

random:
    lda #10
    jsr walk_below
    cmp #8
    bcs pause
    cmp #3
    bcc straight
    ; Two left, two right and one back: a quarter turn is adding three or one,
    ; half a turn two, with the directions in RM2k's order.
    cmp #5
    bcc left
    cmp #7
    bcc right
    lda #2
    bra turn
left:
    lda #3
    bra turn
right:
    lda #1
turn:
    clc
    adc walk_cur
    and #$03
    rtl
straight:
    lda walk_cur
    rtl
pause:
    ; `SetStopCount(Rand(0, max))`: what is left to wait is as random.
    jsr random_wait
    cmp #255
    beq whole                   ; 0 to 254 then, which `walk_below` takes
    inc a
whole:
    jsr walk_below
    sta route_ev + 9, x
    lda route_ev + 14, x
    and #<~WALK_TRYING
    sta route_ev + 14, x
    lda #0
    sta walk_kind
    lda #$FF
    rtl

cycle:
    ; Down —right— unless it already goes up —left—.
    ldy #DIR_DOWN
    cmp #WALK_VERTICAL
    beq default
    ldy #DIR_RIGHT
default:
    tya
    eor #$02                    ; the way back
    cmp walk_cur
    beq back
    tya
    rtl
back:
    rtl
.endproc

; The two that look at the hero, for `walk_choose`.
.proc toward_or_away
.a8
.i16
    jsr in_sight
    bcs seen
    lda #4
    jmp walk_below_rtl
seen:
    lda #10
    jsr walk_below
    cmp #0
    bne not_on
    lda walk_cur
    rtl
not_on:
    cmp #1
    bne at_hero
    lda #4
    jmp walk_below_rtl
at_hero:
    lda walk_kind
    cmp #WALK_AWAY
    beq away
    lda walk_toward
    rtl
away:
    lda walk_toward
    eor #$02                    ; `GetDirectionAwayCharacter`: half a turn
    rtl
.endproc

.proc walk_below_rtl
.a8
.i16
    jsr walk_below
    rtl
.endproc

; Whether slot X's event, at `cell_x`/`cell_y`, is on screen or within two
; cells of it: the carry. The screen is the console's, 256 by 224, and not
; RM2k's 320 by 240, so the same walker gives up on the hero a little closer.
; The point is RM2k's, `GetScreenX` and `GetScreenY`: the middle of the cell
; across, its foot down. Keeps X.
.proc in_sight
.a8
.i16
    rep #$20
.a16
    lda cell_x
    asl a
    asl a
    asl a
    asl a
    clc
    adc #8 + WALK_MARGIN
    sec
    sbc camera_x
.ifdef wrap_maps
    jsl f:wrap_fold_x           ; on the lap the screen is on: see wrap.s
.endif
    cmp #256 + 2 * WALK_MARGIN + 1
    bcs out
    lda cell_y
    asl a
    asl a
    asl a
    asl a
    clc
    adc #16 + WALK_MARGIN
    sec
    sbc camera_y
.ifdef wrap_maps
    jsl f:wrap_fold_y
.endif
    cmp #224 + 2 * WALK_MARGIN + 1
    bcs out
    sep #$20
.a8
    sec
    rts
out:
.a16
    sep #$20
.a8
    clc
    rts
.endproc

; Which way slot X was going: its last step's, if it took one; if not, where
; it faces, and if the slot has not turned it, where its row does —its
; page's—. Keeps X.
.proc walk_direction
.a8
.i16
    lda route_ev + 14, x
    and #WALK_KNOWN
    beq unknown
    lda route_ev + 30, x
    and #$03
    rts
unknown:
    lda route_ev + 8, x
    cmp #ROUTE_EV_NO_FACE
    bne ready
    jsl f:slot_npc + FAST       ; Y: its row, or $FFFF
    cpy #$FFFF
    beq none
    lda npc_buf + 10, y
    and #$03
    rts
none:
    lda #DIR_DOWN
ready:
    rts
.endproc

; Slot X's step toward `route_dir` was refused. Returns another direction to
; try on the same frame —the cycle's way back, after twenty frames—, or $FF.
; Keeps X.
.proc walk_blocked
.a8
.i16
    ; RM2k compares the stop counter before adding this frame to it: the
    ; first refusal finds it at the wait, plus nothing.
    lda route_ev + 14, x
    and #WALK_TRYING
    sta walk_tries
    cmp #WALK_TRYING
    beq counted
    inc route_ev + 14, x
counted:
    lda walk_kind
    bmi failed                  ; the way back was refused too
    cmp #WALK_VERTICAL
    beq cycle
    cmp #WALK_HORIZONTAL
    bne failed
cycle:
    lda walk_tries
    cmp #20
    bcc failed
    lda walk_kind
    ora #$80
    sta walk_kind
    lda route_dir
    eor #$02
    rtl
failed:
    lda waiting_n
    bne over                    ; the bump fired a page
    lda walk_tries
    cmp #60
    bcs over
    lda walk_face
    sta route_ev + 8, x         ; it does not turn
    bra done
over:
    ; The whole wait again, facing where it tried.
    lda route_ev + 14, x
    and #<~WALK_TRYING
    sta route_ev + 14, x
    lda walk_kind
    and #$7F
    cmp #WALK_RANDOM
    bne whole_step
    jsr random_wait
    bra wait
whole_step:
    jsr step_wait
wait:
    sta route_ev + 9, x
done:
    lda #0
    sta walk_kind
    lda #$FF
    rtl
.endproc

; Slot X's step went through: from now on its direction is the step's, and
; it has not been trying in vain. Keeps X.
.proc walk_stepped
.a8
.i16
    lda route_ev + 14, x
    and #<~WALK_TRYING
    ora #WALK_KNOWN
    sta route_ev + 14, x
    lda #0
    sta walk_kind
    rtl
.endproc

; Whether the page just read, which has an own route and no slot yet, may
; take one: the carry. One that walks by a type takes it only while
; WALK_RESERVE others stay free, so that a map full of walkers —Vampires
; Dawn's towns, with up to fifty-six— still has room for `MoveEvent`; the
; rest stand at their cell until they come into sight, where `walk_rotate`
; finds them a slot. One that repeats a route on its cell —it has more than
; one command, and a walker by a type a single one— takes any that is free,
; since a forced route can take it back, `walk_yields`; but not another's,
; which `free_slot` would give it: The Way's thirty-nine flowers would pass
; the twelve around on every refresh. The other own routes take it as before. Keeps
; A; X and Y are free, the caller asks for the slot afterwards.
;
; How many are free is not counted: `free_slot` hands out the lowest free
; slot and raises `route_ev_cap` past it, and a slot is only freed when a map
; loads, which puts the cap back at zero —`reclaim_slot` hands a slot to
; another event, it does not free it—, so the slots below the cap are the
; taken ones and the rest are free. Until 2026-12-06 it walked the whole
; table, and the walkers left without a slot ask again on every refresh:
; Vampires Dawn's towns have dozens.
.proc walk_may_take
.a8
.i16
    pha
    lda pg_speed
    and #PAGE_LENDS
    beq yes
    lda pg_route_n
    dec a
    bne on_its_cell
    lda route_ev_cap
    cmp #ROUTE_EV_MAX - WALK_RESERVE
    bra enough                  ; C=0: more than WALK_RESERVE free
on_its_cell:
    lda route_ev_cap
    cmp #ROUTE_EV_MAX           ; C=0: any free
enough:
    bcc yes
    pla
    clc
    rtl
yes:
    pla
    sec
    rtl
.endproc

; --- the walkers in sight take the slots of the ones out of it ---------------
;
; `walk_may_take` leaves eight slots to the walkers, and they go to the first
; eight in the map's order when it loads, wherever they are. On a map with
; more —fifteen in Vampires Dawn, up to fifty-five on Limm— the ones left
; out stood at their cell for the whole visit, the ones in sight too: on
; Shannar Hinrichtung (57) eighteen vampires and four animals far from the
; square took the eight, and the nine villagers that flee from Asgar once he
; is found out —their page 2, on switch 56— stood still. See
; tasks/vampires-dawn-shannar-s-villagers-do-not-flee-from-asgar.md.
;
; So while the walkers' share is full, a few events a frame are looked at,
; in turns, and one whose page walks by a type, with no slot and in sight
; —`in_sight`, RM2k's two cells around the screen— is handed one: first a
; slot whose route ended, as `reclaim_slot` does for a forced route —a
; villager bitten, whose dead page does not walk—, and if there is none, the
; slot of a walker out of sight that stands between two steps. That one
; stays where it is, facing where it faced, until it comes into sight and
; takes one back. If they are all in the middle of a step, the one in sight
; goes on asking on the next frames, and the first of them stands for one when
; its step ends: at frequency 8 there is no wait between steps, and until
; 2026-12-19 one like that kept its slot as long as it had room to walk, ten
; cells out of sight and for some 650 frames on the test game's flight. RM2k
; walks them all; out of sight what changes is only
; where one is found again. See "What walking by a movement type does not
; model" in the book.

.pushseg
.segment "FARBSS"
walk_scan:   .res 2         ; the last event looked at
walk_left:   .res 1         ; how many are left this frame
; The walker out of sight whose slot is asked for and that is in the middle of
; a step, or $FF: it stands for a frame when the step ends.
walk_giver:  .res 1
; `walk_yields`'s: how much the best slot so far would be missed, and which.
walk_best:      .res 1
walk_best_slot: .res 2
.popseg

; `in_sight` for the code below, which is in another bank.
.proc in_sight_far
.a8
.i16
    jsr in_sight
    rtl
.endproc

; In `FAR4`: Vampires Dawn's `FAR` had a hundred bytes left.
.pushseg
.segment "FAR4"

; How many events are looked at per frame: Vampires Dawn's fullest maps go
; round in half a second.
WALK_SCAN = 4

; From `move_events`, before the routes walk. C=1: the event in `rp_ev`,
; whose page —at `page_ofs`— walks by a type, is in sight and has no slot,
; and X is the slot of a walker out of sight that can give its own, or
; $FFFF: `walk_handover` decides. C=0: nothing to do. Clobbers `temp`,
; `cell_x`, `cell_y` and `page_ptr`, which it points at the map's pages.
.proc walk_rotate
.a8
.i16
    lda #$FF
    sta f:walk_giver
    lda route_ev_cap
    cmp #ROUTE_EV_MAX - WALK_RESERVE
    bcs full
    clc                         ; room left: whoever asks gets one
    rtl
full:
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_PTR_PAGES, x
    sta page_ptr
    sep #$20
.a8
    lda f:map_table + M_PTR_PAGES + 2, x
    sta page_ptr + 2
    lda #WALK_SCAN
    sta f:walk_left
each:
    rep #$20
.a16
    lda f:walk_scan
    inc a
    cmp ev_total
    bcc :+
    lda #0
:   sta f:walk_scan
    sta rp_ev
    tax
    sep #$20
.a8
    lda ev_flags, x
    and #FLAG_ERASED
    bne next
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:applied_page, x       ; the page its row was set up from, or a
    cmp #APPLIED_HIDDEN         ; sentinel: none
    bcs next16
    sta page_ofs
    clc
    adc #15
    tay
    sep #$20
.a8
    lda [page_ptr], y           ; +15, its speed byte
    and #PAGE_LENDS
    beq next
    jsr walk_has_slot
    bcs next
    rep #$20
.a16
    lda rp_ev
    asl a
    asl a                       ; EV_STRIDE bytes per event
    tax
    lda ev_pos_buf, x
    sta cell_x
    lda ev_pos_buf + 2, x
    sta cell_y
    sep #$20
.a8
    jsl f:in_sight_far + FAST
    bcc next
    jsr walk_ended              ; a slot for it: X
    cpx #$FFFF
    bne found
    jsr walk_victim
    cpx #$FFFF
    beq asks
found:
    sec
    rtl
.a16
next16:
    sep #$20
.a8
next:
    lda f:walk_left
    dec a
    sta f:walk_left
    bne each
none:
    clc
    rtl
asks:
    ; Every walker is in sight, and it waits its turn again; or one that is not
    ; is in the middle of a step, and it is the first one looked at next frame.
    lda f:walk_giver
    cmp #$FF
    beq none
    rep #$20
.a16
    lda rp_ev
    dec a
    sta f:walk_scan
    sep #$20
.a8
    clc
    rtl
.endproc
.assert EV_STRIDE = 4, error, "walk_rotate multiplies by EV_STRIDE with two asl"

; The wait in A after slot X's step, from `walk_after_step`. With none it would
; start the next step now: if its slot is asked for, it stands for a frame
; first, and `walk_rotate` finds it. See `walk_giver`. Keeps X.
.proc walk_gives
.a8
.i16
    cmp #0
    bne ready
    lda route_ev + 0, x
    cmp f:walk_giver
    beq gives
    lda #0
ready:
    rtl
gives:
    lda #1
    rtl
.endproc

; Whether the event in `rp_ev` has a slot: the carry. Clobbers X and `temp`.
.proc walk_has_slot
.a8
.i16
    lda route_ev_cap
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times ROUTE_EV_STRIDE
    sta temp
    ldx #$0000
seek:
    cpx temp
    bcs none
    sep #$20
.a8
    lda route_ev, x
    cmp rp_ev
    beq found
    rep #$20
.a16
    txa
    clc
    adc #ROUTE_EV_STRIDE
    tax
    bra seek
none:
    sep #$20
.a8
    clc
    rts
found:
    sec
    rts
.endproc

; A taken slot whose route ended —no page route, no commands left, no
; step, wait or jump: `route_busy`, which is in bank 0—: X, or $FFFF. Only
; below `route_ev_cap`: the free ones above it are the forced routes'.
.proc walk_ended
.a8
.i16
    ldx #$0000
seek:
    lda route_ev, x
    cmp #ROUTE_EV_FREE
    beq next
    lda route_ev + 18, x
    and #$01
    bne next
    lda route_ev + 5, x
    cmp route_ev + 4, x
    bcc next
    lda route_ev + 7, x
    ora route_ev + 9, x
    ora route_ev + 13, x
    beq found
next:
    rep #$20
.a16
    txa
    clc
    adc #ROUTE_EV_STRIDE
    tax
    cmp #ROUTE_EV_MAX * ROUTE_EV_STRIDE
    sep #$20
.a8
    bcc seek
    ldx #$FFFF
found:
    rts
.endproc

; A slot whose page can lend it, standing between two steps —no step,
; no jump— with its event out of sight: X, or $FFFF, and then `walk_giver` is
; the first that is in the middle of a step, if there is one. One with a
; forced route on it is not its page's, and is left alone.
.proc walk_victim
.a8
.i16
    ldx #$0000
seek:
    lda route_ev, x
    cmp #ROUTE_EV_FREE
    beq next
    lda route_ev + 18, x
    and #$01                    ; its page's own route
    beq next
    rep #$20
.a16
    lda route_ev + 20, x
    clc
    adc #15
    tay
    sep #$20
.a8
    lda [page_ptr], y           ; its page's speed byte
    and #PAGE_LENDS
    beq next
    lda route_ev + 0, x
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; EV_STRIDE bytes per event
    tay
    lda ev_pos_buf, y
    sta cell_x
    lda ev_pos_buf + 2, y
    sta cell_y
    sep #$20
.a8
    jsl f:in_sight_far + FAST   ; keeps X
    bcs next
    lda route_ev + 7, x
    ora route_ev + 13, x
    beq found
    lda f:walk_giver            ; mid-step
    cmp #$FF
    bne next
    lda route_ev + 0, x
    sta f:walk_giver
next:
    rep #$20
.a16
    txa
    clc
    adc #ROUTE_EV_STRIDE
    tax
    cmp #ROUTE_EV_MAX * ROUTE_EV_STRIDE
    sep #$20
.a8
    bcc seek
    ldx #$FFFF
found:
    rts
.endproc

.pushseg
.segment "FAR3"                 ; as `slot_rests`: FAR4 is full

; The slot a forced route takes when all of them are moving: X, or $FFFF. One
; whose page can lend it and is walking it, the least missed: out of sight
; before in sight, and between two steps before in the middle of one. Keeps Y
; and `temp`.
.proc walk_yields
.a8
.i16
    phy
    rep #$20
.a16
    lda temp
    pha
    lda cell_x
    pha
    lda cell_y
    pha
    lda page_ptr
    pha
    sep #$20
.a8
    lda page_ptr + 2
    pha
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_PTR_PAGES, x
    sta page_ptr
    lda #$FFFF
    sta f:walk_best_slot
    sep #$20
.a8
    lda f:map_table + M_PTR_PAGES + 2, x
    sta page_ptr + 2
    lda #$FF
    sta f:walk_best
    ldx #$0000
seek:
    lda route_ev, x
    cmp #ROUTE_EV_FREE
    beq next
    lda route_ev + 18, x
    and #$01                    ; its page's own route, and no forced one on it
    beq next
    rep #$20
.a16
    lda route_ev + 20, x
    clc
    adc #15
    tay
    sep #$20
.a8
    lda [page_ptr], y           ; its page's speed byte
    and #PAGE_LENDS
    beq next
    lda route_ev + 0, x
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; EV_STRIDE bytes per event
    tay
    lda ev_pos_buf, y
    sta cell_x
    lda ev_pos_buf + 2, y
    sta cell_y
    sep #$20
.a8
    jsl f:in_sight_far + FAST   ; keeps X
    lda #0
    rol a
    asl a
    sta temp                    ; 2 in sight
    lda route_ev + 7, x
    ora route_ev + 13, x
    beq weighed
    inc temp                    ; and 1 in the middle of a step
weighed:
    lda temp
    cmp f:walk_best
    bcs next
    sta f:walk_best
    rep #$20
.a16
    txa
    sta f:walk_best_slot
    sep #$20
.a8
next:
    rep #$20
.a16
    txa
    clc
    adc #ROUTE_EV_STRIDE
    tax
    cmp #ROUTE_EV_MAX * ROUTE_EV_STRIDE
    sep #$20
.a8
    bcc seek
    pla
    sta page_ptr + 2
    rep #$20
.a16
    pla
    sta page_ptr
    pla
    sta cell_y
    pla
    sta cell_x
    pla
    sta temp
    lda f:walk_best_slot
    tax
    sep #$20
.a8
    ply
    rtl
.endproc
.popseg
.popseg
