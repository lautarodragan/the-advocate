.segment "CODE"

; --- building the OAM ------------------------------------------------------
; One object per NPC plus one for the hero, in the order RM2k draws them:
; first by layer and only then by Y. On the console the object with the
; lowest OAM index is the one shown on top, so the walk goes from front to
; back — which is how the converter left the table sorted.
;
; The hero is slotted in where its key puts it, it does not always go first
; nor always last: a "below" event has to stay under it even if it is further
; forward on screen, and an "above" one always covers it.
.proc build_oam
.a8
.i16
    ; The rows planted out of their place, into it: see `npc_settle`.
    lda f:npc_late_n
    beq settled
    jsl f:npc_settle
settled:
    ; Everything hidden before starting. Hiding only the tail at the end
    ; leaves the objects this frame did not use with the previous one's data,
    ; and all it takes is the camera moving for the count to change and one of
    ; them to reappear where it does not belong. It is 128 writes and it gets
    ; rid of that whole class of bug.
    jsr clear_oam
    ; In a map with a cache of slots, a frame older: see cache_slots.s.
    lda f:SHARE_N
    bpl no_cache
    jsl f:cache_age + FAST
no_cache:
    stz high_acc
    stz hero_drawn
    lda #0
    sta f:BUSH_SLOT             ; no bush unless `place_hero` draws one
.ifdef bush_window_maps
    sta a:BUSH_WIN
.endif
    jsr oam_step_of_frame       ; whether every object goes a step up
    rep #$20
.a16
    stz high_ptr
    stz oam_slot
    stz npc_ofs
    ; The hero's key: its layer on top and its Y below, same as in the table.
    lda hero_y
    and #$0FFF
    ora #(HERO_LAYER * 4096)
    sta hero_key
    sep #$20
.a8
    ; The timer goes before anyone: its objects are the lowest-indexed and
    ; therefore the ones shown in front. It writes them straight to OAM, and
    ; counts on being first: see `timer_oam`.
    lda #$02
    sta obj_big
    jsr timer_oam
    lda msg_open                ; the message arrow under it, as objects in a
    beq no_arrow                ; window without its background: `arrow_oam`
    jsl f:arrow_oam
no_arrow:
    jsl f:counter_oam + FAST    ; the counter under it: see `counter_oam`
    jsl f:pic_oam + FAST        ; and the pictures behind it: see `pic_oam`
    jsl f:anim_drawing_oam      ; and the battle animation behind the picture:
                                ; `Priority_BattleAnimation` is 110 against
                                ; `Priority_PictureOld`'s 120
    lda oam_slot                ; whether anything stays in front of the rain:
    sta OAM_FRONT               ; see `rain_oam`

walk:
    ; Each row, with X on it. `place_hero`, `place_npc` and `posed_row`
    ; clobber X, so it is left in `npc_ofs` before them and reloaded from
    ; there; a row that is not drawn steps X on its own.
    ldx npc_ofs
    rep #$20
.a16
walk_x:
    ; At sixteen bits and with the questions that leave most rows out first,
    ; whether it draws anything and the X: on a map with sixty rows and twenty on
    ; screen, the forty outside pay for this and the step to the next one. The
    ; order of the questions does not change which rows are drawn.
    cpx npc_total
    beq last16

    ; Does the hero go before this NPC? Yes if its key is greater or equal,
    ; because the table goes from greater to smaller. Once he is drawn his key
    ; is 0, so only a row whose own is 0 asks again.
    lda hero_key
    cmp npc_buf + 4, x
    bcs the_hero
touches_npc:
.ifdef posed_stills
    ; Drawn into the background, not as an object: its cell follows the row,
    ; on screen or not. See posed.s.
    lda npc_buf + 6, x
    and #$3000
    cmp #$3000
    beq posed
.endif
    ; One whose active page draws nothing goes first: some maps have dozens,
    ; standing where they would be seen.
    lda npc_buf + 14, x
    and #$00FF
    beq hidden
    ; What `emit_object` was going to discard is discarded **here**, with the
    ; same comparison and before building the rest of the row. It discards the
    ; same as before, object by object, so the OAM comes out identical; what
    ; changes is how much an NPC that is not visible costs. The X goes here, in
    ; the loop, and not in `place_npc`: half of them go out through it, and
    ; that way they do not even pay for the `jsr`. In the race there are forty
    ; cars and ten are visible.
    lda npc_buf + 0, x          ; its position on the map
    sec
    sbc screen_x
.ifdef wrap_maps
    ldy wrap_axes               ; only on a map that loops: Y is free here,
    beq :+                      ; and the `clc` below sets the carry again
    jsl f:wrap_fold_x           ; on the lap the screen is on: see wrap.s
:
.endif
    clc
    adc #(32 - SPRITE_OFF_X)
    cmp #(256 + 32)
    bcs next16
    ; Carry clear: thirty-two off, and one more the carry takes.
    sbc #31
    sta obj_x
    ; +14 is, if not 0, one plus twice its transparency: 1, 3, 5 and 7 are
    ; drawn, and from 9 on —level 4, a route faded it past half— it is
    ; hidden. See `ev_transparency`.
    lda npc_buf + 14, x
    and #$00FF
    cmp #(TRANSP_HIDDEN * 2 + 1)
    bcs next16
    stx npc_ofs
    jsr place_npc               ; with A at sixteen bits and X on its row
.a8
    ldx npc_ofs
    rep #$20
.a16
hidden:
    sec
next16:                         ; with the carry set: the `adc` adds one more
    txa
    adc #(NPC_STRIDE - 1)
    tax
    bra walk_x

the_hero:
    lda hero_drawn - 1          ; its byte, on top
    and #$FF00
    bne touches_npc
    stx npc_ofs
    sep #$20
.a8
    jsr place_hero
    ldx #0
    stx hero_key
    bra walk
.ifdef posed_stills
posed:
.a16
    stx npc_ofs
    sep #$20
.a8
    jsl f:posed_row
    ldx npc_ofs
    rep #$20
.a16
    bra hidden
.endif

last16:
    sep #$20
.a8
last:
    lda hero_drawn
    bne close
    jsr place_hero
close:
    jsl f:pic_oam_late + FAST   ; the translucent ones with the map, behind
                                ; the characters: see `pic_pass`
    lda f:SHARE_N
    bpl no_claim
    jsl f:cache_claim           ; who waits next pass: see cache_slots.s
no_claim:
.ifdef bush_window_maps
    lda oam_slot                ; the weather after them takes nothing from
    sta a:BUSH_WIN_N            ; the hero's bush: see bush_window.s
.endif
    jsr rain_oam                ; the drops, in what is left of the OAM, and
                                ; in front: see there
.ifdef sand_table
    jsl f:sand_oam              ; and the sandstorm's grains after them
.endif
    jsr flush_high
.ifdef bush_window_maps
    lda a:BUSH_WIN
    beq no_bush
    jsl f:bush_window_trim      ; what others draw on is not the bush's
no_bush:
.endif
    lda f:OLD_LOOKS_N           ; whose pose may not go up with these
    beq :+                      ; objects: see old_looks.s
    jsl f:old_looks_place
:
    rts
.endproc

; `build_oam` for a map's first frame, with the screen off: the frame of
; entering it, of coming back from a battle, of a teleport within it and of
; loading a game. In a map with shared slots —see shared_poses.s— or a cache
; of them —cache_slots.s, bit 7 of `SHARE_N`— the rows whose pose is not up
; are left out of the OAM, so the queue is uploaded now and the OAM built
; again until nobody is missing. Every other map builds it once, as always.
;
; And after a battle or a big picture, the poses it took go first: see
; `poses_back`.
;
; Not under another big picture, whose the sprites' VRAM is: nobody is drawn, and
; the one that takes it down brings the poses.
.proc build_oam_settled
.a8
.i16
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcc the_map
    jmp build_oam
the_map:
    lda f:rows_owed
    beq settle
    jsr poses_back
    lda f:SHARE_N
    bpl again
    jsl f:cache_kept            ; the slots are whose they were
    bra again
settle:
    lda f:SHARE_N
    bpl again
    jsl f:cache_settle + FAST   ; every slot can be taken: see there
again:
    jsr build_oam
    lda f:SHARE_N
    beq ready
    bpl queued
    ; A cache: again if the pass reserved a slot for someone nearer to the
    ; hero, so that the screen opens on them. See "who waits" there.
    jsl f:cache_settled
    bcs drain
queued:
    lda vq_n
    beq ready
drain:
    jsr drain_dark
    bra again
ready:
    rts
.endproc

; The main loop's OAM: `build_oam`, unless a big picture went in this tick, or a
; menu that overwrote the sprites. Then it is a map's first frame: with the
; poses they took, before the vblank that turns the screen back on.
.proc build_oam_of_tick
.a8
.i16
    lda f:rows_owed
    bne build_oam_settled
    jmp build_oam
.endproc

; The poses a battle or a big picture took from the sprites' VRAM, all of them,
; with the screen off: what a cache of slots held —`cache_back`—, each row's
; —`row_owed`—, and the column of each still one that animates. The bank that came
; back has the converter's, and until 2026-12-19 the rows asked for theirs
; through the queue, with the screen already on: five a frame, or fewer, so the
; map came back with its characters as somebody else, or not there, for as long
; as that took, and after a battle for the whole way up from black too, where
; nothing asks.
;
; In the tick that brought the map back, at its end: nothing the rest of the tick
; does to a row is lost, and the screen is still off, because only
; `flush_video` turns it on. So it waits for nothing that was not waited for
; already: what it costs is the uploads, two to seven lines each.
;
; One at a time: the queue is empty at every step, so none is refused.
.proc poses_back
.a8
.i16
    lda #$80
    sta INIDISP                 ; off already: whoever marked the rows did it
    jsr drain_dark              ; what the tick queued before
    lda f:SHARE_N
    bpl rows
    ; A cache of slots: what each one held. Those a title borrows are past the
    ; count, and it uploads its own: `lend_reload`.
    lda f:CACHE_N
slots:
    dec a
    bmi rows
    pha
    jsl f:cache_back
    bcc held_none
    jsr vram_queue
    jsr drain_dark
held_none:
    pla
    bra slots
rows:
    jsl f:row_owed
    bcc stills
    bmi turned
    jsr upload_npc_pose
    bra up
turned:
    jsr turn_apply
up:
    jsr drain_dark
    bra rows
stills:
    ; `still_dirty` says the queue refused one, and `npc_poses_forget` sets it.
    jsr animate_still
    jsr drain_dark
    lda still_dirty
    bne stills
    rts
.endproc

; The upload queue, whole, with the screen off; and what is left of a common
; events' set of pictures, which goes up a piece a vblank and is not drawn until
; it is all there: see picture_common.s.
.proc drain_dark
.a8
.i16
    inc vb_forced               ; every pose fits wherever the beam is: without
                                ; this `vram_drain` would ask the clock, find it
                                ; on the screen's lines, upload nothing, and this
                                ; would loop for ever
other:
    lda vq_n
    ora f:PICC_LEFT
    ora f:PICC_LEFT + 1
    beq ready
    lda #VQ_PER_FRAME
    sta vq_cap
    jsl f:vram_drain + FAST
    bra other
ready:
    stz vb_forced
    lda #VQ_PER_FRAME
    sta vq_cap                  ; and the vblank to come starts with everything
    rts
.endproc

; The hero's jump: consumes the move commands up to `end_jump`, adds up what
; they contribute and puts it on the other side at once. How long it lasts
; does not depend on the distance: `remaining_step` goes down from 256 to 0 by
; `hero_jump` per frame, whether it jumps one cell or five; at speed 4
; it is eleven frames.
.proc build_hero_jump
.a8
.i16
    stz jump_dx
    stz jump_dy
seek:
    lda route_i
    cmp route_n
    bcs no_end
    jsr hero_command
    cmp #25
    beq with_end
    jsr accumulate_jump
    bra seek
no_end:
    ; Without `end_jump` the jump is skipped and whatever was left of the move
    ; route is lost, which is what RM2k does on reaching the end.
    stz route_jump
    rts

with_end:
    jsr jump_to_cells           ; the offset, signed and in sixteen bits
    ; Which way it ends up facing, and it goes **before** asking whether it
    ; can land: `Game_Character::Jump` turns and only then calls `MakeWay`,
    ; so a jump that cannot land still leaves the hero facing where it
    ; wanted to go. RM2k then retries the jump, which here is skipped —see
    ; `step_route`—; the turn is the part of it that shows. RM2k only sets
    ; the facing when the jump moves, and not over a `lock_facing`, which on
    ; the hero is `hero_lock`; its `SetDirection`, which is `hero_heading`,
    ; it does over the lock too. See `test_blocked_jump.py`.
    lda jump_dx
    ora jump_dy
    bne moves
    ; **In place it does not ask whether it can land**: `Jump` calls
    ; `MakeWay` only `if (dx != 0 || dy != 0)`, so a hop on the spot happens
    ; on any cell, and `can_fall` wants the cell passable from some side.
    ; Until 2026-11-18 it asked anyway, and whoever stood on a cell
    ; with no passage —the Hover-Tram's robbed passengers, map 13— hopped in
    ; RM2k and not here. The direction is still set, from `dy >= 0`: down.
    ; See `test_jump_in_place.py`.
    lda #DIR_DOWN
    sta hero_heading
    bra in_place
moves:
    jsr jump_direction
    sta hero_heading
    lda hero_lock
    bne no_turn
    lda hero_heading
    sta hero_dir
no_turn:
    rep #$20
.a16
    lda tile_x
    clc
    adc jump_dx16
    sta cell_x
    lda tile_y
    clc
    adc jump_dy16
    sta cell_y
    sep #$20
.a8
    ; Walking through walls it lands on any cell: it is the same
    ; `if (self.GetThrough()) return true;` that a step looks at, and
    ; `can_fall` reads it from `crossing`, which nobody was setting here.
    ; The move route of EV0041 on map 8 —`through`, a one-cell jump over the
    ; fence, four steps— jumps in RM2k and walked in the ROM: the jump was
    ; skipped because of the fence and the steps after it did go through.
    ; Measured on 2026-09-10, 40840 pixels on frame 60.
    lda route_crosses
    beq no_cross
    lda #1
no_cross:
    sta crossing
    stz crossing + 1
    jsr can_fall
    php
    stz crossing
    stz crossing + 1
    plp
    ; goombario: pull-branch: the `php`/`plp` keeps `can_fall`'s Z over the
    ; two `stz`, on purpose: the branch looks at `can_fall`'s answer
    bne se_can
    stz route_jump              ; it cannot land there: the jump is skipped
    rts
se_can:
    rep #$20
.a16
    lda cell_x
    sta tile_x
    lda cell_y
    sta tile_y
    sep #$20
.a8
    jsr init_hero_ptr
in_place:
    ; The first decrement goes in the same frame that builds the jump, as in
    ; `Game_Character::Update`, which after `UpdateNextMovementAction` already
    ; sees it jumping and calls `UpdateMovement`. JUMP_STEP is 256 and does
    ; not fit in a byte: `256 - s` in eight bits is the two's complement of
    ; `s`, which is never zero.
    jsr hero_jump
    eor #$FF
    inc a
    sta route_jump
    ; The cell is already the target one and the pixels trail behind, same as
    ; in a step: that way the camera follows the arc instead of jumping at
    ; once.
    jsr jump_hero_position
    rts
.endproc

; One frame of a hero jump that is in the air: lowers the arc it has left and
; redraws it where it belongs. The cell already moved at the start, so the
; only thing that happens here is the pixels.
;
; It lives outside `step_route` —and `move_hero` calls it— because in RM2k
; the one that lowers the jump is `Game_Character::Update`, which checks
; `IsJumping()` **before** asking whether move commands are left, and the one
; that turns it off is `UpdateMovement`. While it was inside `step_route`,
; a jump that was the last move command of the move route was lowered by
; nobody: `move_hero` only went in there with `route_i < route_n`, and with the
; jump at the end the counter was already at its limit on the next frame. The
; hero stayed floating mid-arc forever, and 196 of the game's 410 move routes
; with a jump end on the jump. See `test_stuck_jump.py`.
;
; The decrement is read from the speed every frame, like RM2k's `Update`,
; which calls `GetMoveSpeed()` every time. Until 2026-09-26 it was the
; constant for speed 4 and an `increase_movement_speed` on the hero changed
; its step and not its jump. See `test_jump_speed.py`.
.proc jump_advance_hero
.a8
.i16
    ; `route_jump - s` without storing `s` anywhere: `~s + 1` with the carry
    ; set is the subtraction, and the carry comes out clear if there was a
    ; borrow.
    jsr hero_jump
    eor #$FF
    sec
    adc route_jump
    bcs save
    lda #0
save:
    sta route_jump
    jmp jump_hero_position
.endproc

; `hero_x` and `hero_y` from the target cell and what is left of the jump. It
; is RM2k's `GetSpriteX`: `x * 256 - dx * remaining` and **then** the division
; by sixteen, which is what avoids the pixel too many or too few every time
; the decrement is not a multiple of sixteen.
.proc jump_hero_position
.a8
.i16
    jsr jump_to_cells
    lda route_jump
    sta jump_remain
    rep #$20
.a16
    lda jump_dx16
    sta jump_val
    sep #$20
.a8
    jsr jump_product
    rep #$20
.a16
    lda tile_x
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a                       ; the cell in RM2k units: times 256
    sec
    sbc jump_prod
    lsr a
    lsr a
    lsr a
    lsr a
    sta hero_x
    lda jump_dy16
    sta jump_val
    sep #$20
.a8
    jsr jump_product
    rep #$20
.a16
    lda tile_y
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    sec
    sbc jump_prod
    lsr a
    lsr a
    lsr a
    lsr a
    sta hero_y
    sep #$20
.a8
    rts
.endproc

; `jump_dx` and `jump_dy` sign-extended to sixteen bits.
.proc jump_to_cells
.a8
.i16
    rep #$20
.a16
    lda jump_dx
    and #$00FF
    cmp #$0080
    bcc dx_positive
    ora #$FF00
dx_positive:
    sta jump_dx16
    lda jump_dy
    and #$00FF
    cmp #$0080
    bcc dy_positive
    ora #$FF00
dy_positive:
    sta jump_dy16
    sep #$20
.a8
    rts
.endproc

; Which way the jumper ends up facing: the axis with the longer travel wins,
; and on a tie the vertical. It is the `if (abs(dy) >= abs(dx))` of
; `Game_Character::Jump`.
.proc jump_direction
.a8
.i16
    rep #$20
.a16
    lda jump_dx16
    bpl dx_pos
    eor #$FFFF
    inc a
dx_pos:
    sta facing_abs
    lda jump_dy16
    bpl dy_pos
    eor #$FFFF
    inc a
dy_pos:
    cmp facing_abs
    bcc horizontal
    lda jump_dy16
    sep #$20
.a8
    bmi up
    lda #DIR_DOWN
    rts
up:
    lda #DIR_UP
    rts
.a16
horizontal:
    lda jump_dx16
    sep #$20
.a8
    bmi left
    lda #DIR_RIGHT
    rts
left:
    lda #DIR_LEFT
    rts
.endproc

; Moves `jump_px`/`jump_py` back by what the jump has left and leaves in
; `jump_height` how much the drawing has to be raised.
;
; The height is `GetJumpHeight`: it goes up and down with what is left, and
; the curve is not linear but RM2k's table. It only moves the **drawing**:
; the order against the others comes from `GetScreenY(false)`, that is,
; without the jump, so whoever is in the air does not move ahead.
.proc jump_height_of
.a8
.i16
    stz jump_height
    stz jump_height + 1
    lda jump_remain
    bne has
    rts
has:
    ; What is left or what was traveled, the smaller of the two, over eight;
    ; and then RM2k's table, which is not linear. It is `GetJumpHeight`, and it
    ; only moves the **drawing**: the order against the others comes from
    ; `GetScreenY(false)`, that is, without the jump, so whoever is in the air
    ; does not move ahead.
    cmp #(JUMP_STEP / 2)
    bcc from_down
    eor #$FF                    ; 256 - remaining, with a one-byte remaining
    inc a
from_down:
    lsr a
    lsr a
    lsr a
    cmp #5
    bcs medium
    asl a                       ; less than five: double
    bra save
medium:
    cmp #13
    bcs cap
    clc
    adc #4                      ; five to twelve: plus four
    bra save
cap:
    lda #16
save:
    sta jump_height
    rts
.endproc

; `jump_val` times `jump_remain`, signed, into `jump_prod`. The console's
; unit multiplies unsigned and eight bits at a time, so it is done on the
; absolute value and the sign is given back at the end.
.proc jump_product
.a8
.i16
    rep #$20
.a16
    lda jump_val
    sta jump_sign
    bpl positive
    eor #$FFFF
    inc a
    sta jump_val
positive:
    sep #$20
.a8
    lda jump_val
    sta WRMPYA
    lda jump_remain
    sta WRMPYB                  ; starts it: the product takes eight cycles
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    sta jump_prod
    lda jump_sign
    bpl ready
    lda #0
    sec
    sbc jump_prod
    sta jump_prod
ready:
    sep #$20
.a8
    rts
.endproc

; An event's jump. Same as the hero's, but reading the move route from the
; cartridge and keeping the state in the slot. X is the slot and it has to be
; returned intact.
.proc build_ev_jump
.a8
.i16
    stz jump_dx
    stz jump_dy
    stz jump_stuck
seek:
    lda route_ev + 5, x
    cmp route_ev + 4, x
    bcs no_end
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
    lda [route_ptr], y
    inc route_ev + 5, x
    cmp #25
    beq with_end
    cmp #9
    bcc adds
    beq toward                  ; `move_towards_hero`
    cmp #10
    bne adds
    ; `move_away_from_hero`: half a circle around, as in `ev_route_frame`.
    jsr event_cell
    jsr toward_hero
    clc
    adc #2
    and #$03
    bra adds
toward:
    ; From the cell it jumps from, whatever the jump has added so far:
    ; `TurnTowardCharacter` asks the character's, which has not moved yet.
    jsr event_cell
    jsr toward_hero
adds:
    phx
    jsr accumulate_jump
    plx
    bra seek
no_end:
    ; Without `end_jump` the jump is skipped and whatever was left of the move
    ; route is lost.
    stz route_ev + 13, x
    rts

with_end:
    ; `walk_everywhere`: `CheckOrMakeWayEx` returns early with
    ; `if (self.GetThrough()) return true;` right after the bounds check, so
    ; one walking through walls lands anywhere. Without this, the stone in
    ; Core's memory is a closed cell and the jump is skipped; taro saw it as
    ; Core moving on top of his little island and never jumping, and the move
    ; route that moves him starts precisely with an `atravesar_on`.
    jsr jump_to_cells
    ; Which way it ends up facing, before asking whether it can land, as on
    ; the hero: `Game_Character::Jump` turns and only then calls `MakeWay`.
    ; A jump that cannot land leaves it facing where it wanted to go, and with
    ; the move route not skippable RM2k retries it from there —see
    ; `ev_route_frame`—. With it skippable RM2k puts the facing back, and the
    ; ROM does not: forced move routes are all skippable here and it cannot
    ; tell them apart, and only 6 of the game's 410 forced routes with a jump
    ; are skippable in RM2k —none of them the hero's—.
    ; `Jump` does not touch a locked facing —`lock_facing` or the page's
    ; animation type—, and until 2026-09-30 the ROM turned it anyway, also on
    ; the jumps that land. See `test_blocked_jump.py`.
    lda jump_dx
    ora jump_dy
    beq in_place                ; `Jump` turns and asks only if it moves:
                                ; see `build_hero_jump`
    lda route_ev + 18, x
    and #$88                    ; nor one that spins, which turns on its own
    bne no_turn
    jsr jump_direction
    sta route_ev + 8, x
no_turn:
    lda route_ev + 12, x
    and #$01
    sta crossing
    stz crossing + 1
    phx
    jsr event_cell              ; its cell, which `can_fall` needs
    rep #$20
.a16
    lda cell_x
    clc
    adc jump_dx16
    sta cell_x
    lda cell_y
    clc
    adc jump_dy16
    sta cell_y
    sep #$20
.a8
    jsr can_fall
    plx
    stz crossing
    stz crossing + 1
    cmp #0                      ; `plx` sets Z from what it pulls off the stack
    bne se_can
    stz route_ev + 13, x
    inc jump_stuck              ; there was an `end_jump` and the cell is taken
    rts
se_can:
    ; The target cell, which `event_cell` left in cell_x/cell_y.
    phx
    jsr move_cell_to_event
    plx
in_place:
    lda jump_dx
    sta route_ev + 14, x
    lda jump_dy
    sta route_ev + 15, x
    jsr slot_jump
    sta temp
    lda #0                      ; 256 minus this frame's, in eight bits
    sec
    sbc temp
    sta route_ev + 13, x
    rts
.endproc

; `npc_px` and `npc_py` from the target cell and what is left of the jump. It
; is the same computation as `jump_hero_position`, with the division at the
; end.
.proc jump_npc_position
.a8
.i16
    jsr jump_to_cells
    rep #$20
.a16
    lda jump_dx16
    sta jump_val
    sep #$20
.a8
    jsr jump_product
    rep #$20
.a16
    lda cell_x
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a                       ; the cell in RM2k units: times 256
    sec
    sbc jump_prod
    lsr a
    lsr a
    lsr a
    lsr a
    sta npc_px
    lda jump_dy16
    sta jump_val
    sep #$20
.a8
    jsr jump_product
    rep #$20
.a16
    lda cell_y
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    sec
    sbc jump_prod
    lsr a
    lsr a
    lsr a
    lsr a
    sta npc_py
    sep #$20
.a8
    rts
.endproc

; --- a move route's jump ---------------------------------------------------
; Adds to the jump what a move command contributes. It is the loop in
; `BeginMoveRouteJump`: what lies between `begin_jump` and `end_jump` **is not
; walked**, it is added up, and only the `move_*` and the turning ones count.
; Everything else —a wait, stopping the animation, changing the speed— RM2k
; consumes in there without doing anything, and the game puts in all three.
; A `move_random` adds a step to a side drawn here, so a jump tried again is
; drawn again. The ones toward and away from the hero come in already as the
; side they are: `build_ev_jump` asks where he is, and on the hero the compiler
; does. Forward does not compile in a jump: `route::not_in_a_jump`.
;
; A comes in with the move command's code; leaves `jump_dx` and `jump_dy`.
.proc accumulate_jump
.a8
.i16
    cmp #8                      ; the four straight ones and the four diagonals:
    bcc adds                    ; inside a jump a diagonal contributes its
                                ; two axes, which is what RM2k adds
    bne no_moves
    jsr random_direction        ; 8, `move_random`
adds:
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda jump_dx
    clc
    adc f:step_dx_table, x
    sta jump_dx
    lda jump_dy
    clc
    adc f:step_dy_table, x
    sta jump_dy
    rts
no_moves:
    ; The `face_*` contribute no offset, and turning without moving is not
    ; compiled, so inside a jump there is nothing else to do: RM2k consumes
    ; the rest without touching anything, not even a `wait`.
    rts
.endproc

; Can it land on cell `cell_x`, `cell_y`? Returns with Z=0 if so.
;
; It is not the same as being able to step on it walking: it is
; `CheckOrMakeWayEx` with the character jumping, which **skips the face being
; left** —hence one can jump from a place one could not walk out of— and asks
; for the target to be passable from **any** of the four sides, whichever one
; it is entered from: `bit = Down | Up | Left | Right`, and `IsPassableTile`
; refuses only if `(passages & bit) == 0`. Until 2026-12-23 it was read as all
; four, and nobody could jump onto a ledge: LISA: The First's map 43 is a cave
; of them with no other way on. RM2k asks the upper tile first and then the
; lower one; the byte here has the two already joined by the converter, so a
; cell each layer lets in by a different side would be refused.
.proc can_fall
.a8
.i16
    rep #$20
.a16
    lda cell_x
    bmi no_16
    cmp map_width
    bcs no_16
    lda cell_y
    bmi no_16
    cmp map_height
    bcs no_16
    sep #$20
.a8
    ; One who walks through walls lands on any cell of the map: it is the
    ; `if (self.GetThrough()) return true;` of `CheckOrMakeWayEx`, which comes
    ; **after** checking the bounds and before everything else.
    lda crossing
    beq check_step
    lda #1
    rts
check_step:
    jsr cell_ptr
    rep #$20
.a16
    jsr pass_of_ptr
    sep #$20
.a8
    and #(PASS_UP | PASS_DOWN | PASS_LEFT | PASS_RIGHT)
    beq no
    ; And that nobody is standing there: the jump is also `MakeWay`, and it
    ; looks at the others the same as a step does.
    rep #$20
.a16
    lda cell_x
    sta dest_x
    lda cell_y
    sta dest_y
    sep #$20
.a8
    jsr cell_blocked
    bne no
    lda #1
    rts
.a16
no_16:
    sep #$20
.a8
no:
    lda #0
    rts
.endproc


; --- an NPC ----------------------------------------------------------------
.proc place_npc
.a16
.i16
    ; The X was already set —and discarded if not visible— by the loop in
    ; `build_oam`, which comes in with A at sixteen bits and X on the row:
    ; see there. The other half of the discard is left, the Y.
    lda npc_buf + 2, x
    sec
    sbc camera_y
.ifdef wrap_maps
    ldy wrap_axes               ; as in `build_oam`
    beq :+
    jsl f:wrap_fold_y
:
.endif
    sec
    sbc #SPRITE_OFF_Y
    sta obj_y
    ; And the jump's arc, if it is jumping: +11, a byte, taken with the
    ; +12 above it and that one masked off. `obj_y + ~arc + 1` is the
    ; subtraction.
    lda npc_buf + 11, x
    and #$00FF
    eor #$FFFF
    sec
    adc obj_y
    sta obj_y
    ; The other half of the discard, with the jump already added: the same
    ; cut at 224 as `emit_object`, for the same reason.
    clc
    adc #32
    cmp #(224 + 32)
    bcs outside
    sep #$20
.a8
    ; Its tile and, above it, its attributes, in Y while nobody else wants
    ; it: whoever keeps its own slot is drawn with that word as it is.
    ldy npc_buf + 6, x
.ifdef tiled_rows
    bmi with_a_tile             ; bit 7 of the attributes: see tiled_rows.s
.endif
    ; A slot that still events take turns in: see shared_poses.s. If it
    ; holds another pose, this one goes up in the next vblank and the row is
    ; drawn from the frame after.
    lda f:SHARE_N
    beq own
    bmi cached                  ; $80: a cache of slots, see cache_slots.s
    jsl f:share_want + FAST
    bcc own_after
    jsr vram_queue
    beq later                   ; the queue was full: it asks again next frame
    jsl f:share_took + FAST
later:
    rts
.ifdef tiled_rows
with_a_tile:                    ; its quarters as 8x8 objects, and no slot
    jmp tiled_npc
.endif
cached:
    ; It asks the cache for a slot: it may get one with its pose already up,
    ; get one whose pose goes up now and be drawn from the next frame, or
    ; wait because the cache is full.
    jsl f:cache_quick           ; `cache_want`, at once for who has its slot
    bcc draw
    cmp #0
    beq waits                   ; the cache is full: it asks again next frame
    jsr vram_queue
    beq waits                   ; the queue was full: likewise
    jsl f:cache_took + FAST
waits:
    ; Meanwhile, the look it had if a page or a route changed it on screen:
    ; see `cache_was_draw`.
    jsl f:cache_was_draw + FAST
    bcc draw
    rts
own_after:
    ldy npc_buf + 6, x          ; `share_want` used it
own:
    sty obj_tile                ; and `obj_attr`, the byte after
draw:
    ; Both halves of the discard are done: `emit_object`'s are not asked
    ; again.
    jmp emit_object_checked
.a16
outside:
    sep #$20
.a8
    rts
.endproc

; --- the hero --------------------------------------------------------------
.proc place_hero
.a8
.i16
    inc hero_drawn
    lda hero_hidden             ; `PlayerVisibility`: counted as placed, not drawn
    bne no_draw
    lda hero_transp             ; and so is a hero a route faded past half
    cmp #TRANSP_HIDDEN
    bcc shown
no_draw:                        ; here and not at the end: the bush's `jsl`
    rts                         ; left the end out of a branch's reach
shown:
.if ::DEBUG_PHASING
    ; Walking through everything, he blinks: four ticks of every sixteen
    ; not drawn, like `PlayerVisibility`. See phasing.s.
    lda phasing
    beq solid
    lda ticks
    and #$0C
    beq no_draw
solid:
.endif

    ; The CharSet frame: steps 0 and 2 are the side ones, and steps 1 and 3
    ; are both the middle pose.
    lda anim_step
    cmp #$03
    bne no_adjust
    lda #$01
no_adjust:
    sta temp

    ; The pose is direction*3 + frame, and which tile it gets is said by the
    ; table of the actor at the front of the party. It used to be computed
    ; —the hero was always character 0 of the bank, so its block came out of a
    ; computation—, and that stopped holding once `ChangePartyMembers` can
    ; change the leader on the fly. The table also makes room for tiles wider
    ; than eight bits, which is what happens as soon as there are a few
    ; characters in the bank.
    lda hero_dir
    asl a
    clc
    adc hero_dir                ; direction * 3
    clc
    adc temp                    ; plus the frame
    sta hero_pose
    ; With no party the pointer to the table stays at zero: nothing is drawn.
    lda hero_poses + 2
    beq no_draw
    ; The pointer to the pose: three bytes per pose in the actor's table.
    lda hero_pose
    asl a
    clc
    adc hero_pose               ; times three
    rep #$20
.a16
    and #$00FF
    tay
    lda [hero_poses], y
    sta vq_src
    sep #$20
.a8
    iny
    iny
    lda [hero_poses], y
    sta vq_src + 2
    ; $FFFFFF is the sentinel for "this actor has no graphic". It happens to
    ; actor 10, DummyHero, which is the one the game starts with: RM2k does
    ; not draw anything either.
    lda vq_src
    and vq_src + 1
    cmp #$FF
    beq no_draw

    ; The tile is fixed: the hero lives in block 0 of the bank, and what
    ; changes are the block's tiles. If the pose in VRAM is a different one,
    ; the new one is queued and uploaded in the next vblank, along with this
    ; OAM: at the front of the queue, see `vram_queue_hero`.
    stz obj_tile
    lda #HERO_PRIORITY          ; below the layer that covers it
    ora hero_pal
    sta obj_attr
    lda hero_pose
    cmp hero_pose_vram
    beq same_pose
    sta hero_pose_vram
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_VRAM_SPRITE, x
    sta vq_dest
    sep #$20
.a8
    jsr vram_queue_hero
    bne same_pose
    lda #$FF
    sta hero_pose_vram          ; the queue was full: next frame
same_pose:

    ; A jump in progress moves the drawing back and raises it. The position is
    ; RM2k's, with the division **at the end**: `x * 256 - dx * remaining`
    ; over 16. Dividing the decrement separately gives a pixel too many or too
    ; few every time it is not a multiple of 16, that is, half of the frames.
    lda route_jump
    sta jump_remain
    jsr jump_height_of
    rep #$20
.a16
    lda hero_x
    sec
    sbc screen_x
    sec
    sbc #SPRITE_OFF_X
    sta obj_x
    lda hero_y
    sec
    sbc camera_y
    sec
    sbc #SPRITE_OFF_Y
    sec
    sbc jump_height             ; the arc raises the drawing, not the order
    sta obj_y
.ifdef wrap_maps
    jsl f:wrap_fold_obj         ; on the lap the screen is on: see wrap.s
.endif
    sep #$20
.a8
    jsl f:bush_oam              ; its feet in a bush go first: terrain_steps.s
    jsr emit_object
    rts
.endproc

; --- one object in OAM -----------------------------------------------------
; Discards whatever falls off screen: the object's X has nine bits and the Y
; only eight, so a far-away object would wrap around and show up on the other
; side. The ranges are shifted by 32 pixels so they can be compared unsigned.
; The +32 in both comparisons shifts the origin so that an object peeking in
; from the top or from the left —and that arrives here with a negative
; coordinate— gives a small number instead of a huge one, and a single
; unsigned comparison handles both edges.
.proc emit_object
.a8
.i16
    rep #$20
.a16
    lda obj_x
    clc
    adc #32
    cmp #(256 + 32)
    sep #$20
.a8
    bcs outside
    rep #$20
.a16
    lda obj_y
    clc
    adc #32
    ; The bottom edge is not discarded at 256 but at 224, and it is not the
    ; same thing. The OAM Y has 8 bits and the screen 224 lines, so values 224
    ; to 255 are ambiguous: the PPU always reads them as "a bit above the top
    ; edge" and draws the object wrapped. With the cut at 256, an NPC leaving
    ; through the bottom was stored with a Y in that band and reappeared at
    ; the top, showing first its feet and then all of it.
    ;
    ; The ambiguity is needed and cannot be removed: it is what makes an
    ; object at y = -31 show its last line on line 0. What must not happen is
    ; that an object that really is at the bottom reaches it.
    cmp #(224 + 32)
    sep #$20
.a8
    bcs outside
checked:                        ; `place_npc` comes in here: it discarded both
    rep #$20
.a16
    lda oam_slot
    ; And the 128 of OAM: past them the low table would run into the high
    ; one. Since 2026-10-01 a map can put up to two pictures in front of its
    ; characters, and the converter does not count both together.
    cmp #128
    bcc has_room
    sep #$20
.a8
    rts
.a16
has_room:
    asl a
    asl a
    tax                         ; four bytes per object
    lda obj_tile                ; the tile and the attributes, both at once:
    sta oam + 2, x              ; `obj_attr` is the byte after `obj_tile`
    sep #$20
.a8
    lda obj_x
    sta oam, x
    lda obj_y
    sta oam + 1, x
    ; In mode 1 the objects go a step up: see `oam_step_of_frame`.
    lda f:oam_step
    beq same_priority
    lda oam + 3, x
    and #$30
    cmp #$30
    beq same_priority
    lda oam + 3, x
    clc
    adc #$10
    sta oam + 3, x
same_priority:

    ; Its two bits in the small table: X's ninth and the size. It is
    ; `push_high`, written out here: this runs for every object.
    lda obj_x + 1
    and #$01
    ora obj_big                 ; 32x32 the characters, 8x8 the digits
    lsr a
    ror high_acc
    lsr a
    ror high_acc
    lda oam_slot
    and #$03
    cmp #$03
    bne not_full                ; the byte is not complete yet
    jsr store_high
not_full:
    ; At eight bits: it stops at 128, and `build_oam` left its high byte
    ; at zero.
    inc oam_slot
outside:
    rts
.endproc
; `emit_object` past its two discards, for `place_npc`, which made both.
emit_object_checked = emit_object::checked

; Whether this frame's objects go a step up, into `oam_step`, for
; `emit_object`. In mode 1 —a map whose panorama is BG3— the map's layers are
; a step above where mode 3 puts them, and so are the objects: see pano.s.
; Asked once a frame and not on every object, which read up to four far
; flags each: thirty objects on ABL's map 11 paid for it every frame.
.proc oam_step_of_frame
.a8
.i16
.ifdef paint_table
    lda f:PAINT_ON              ; and a painted map, which is mode 1 too
    bne step
.endif
.ifdef shade_maps
    lda f:SHADE_ON              ; and a map with shades: see shade.s
    bne step
.endif
.ifdef ground4_maps
    lda f:GROUND4_ON            ; and one with its ground at 4 bits: pano.s
    bne step
.endif
    lda f:PANO_ON
    cmp #1
.ifdef veil_bg3_maps
    ; And a panorama under a veil in BG3, which is mode 1 too.
    beq step
    lda f:VEIL_BG3
    beq no_step
.else
    bne no_step
.endif
step:
    lda #1
    sta f:oam_step
    rts
no_step:
    lda #0
    sta f:oam_step
    rts
.endproc

.pushseg
.segment "FARBSS"
oam_step: .res 1                ; nonzero: the objects go a step up
.popseg
.pushseg
.segment "BSS"
; Twice the object the PPU takes for the first, the one in front of all: a word
; address, for `push_oam`. Zero but while it rains: see `rain_oam`. In low RAM
; because every vblank reads it.
OAM_FIRST: .res 1
; How many objects go in front of every character and of the rain: the timer's,
; the message arrow's, the counter's, the pictures', the battle animation's.
OAM_FRONT: .res 1
.popseg

; Puts A's two low bits on top of `high_acc` and shifts it. After four
; objects the byte ends up built in the order the console expects.
.proc push_high
.a8
.i16
    ; Each `ror` puts the carry in bit 7 and moves the rest one down: X's ninth
    ; goes in first and ends in bit 6, the size after it in bit 7, and what
    ; was gathered before goes two bits down. Until 2026-12-15 it was an
    ; `asl` six times and an `ora`, twice the cycles, on every object.
    lsr a
    ror high_acc
    lsr a
    ror high_acc
    lda oam_slot
    and #$03
    cmp #$03
    bne ready                   ; the byte is not complete yet
    jsr store_high
ready:
    rts
.endproc

.proc store_high
.a8
.i16
    lda high_acc
    ldx high_ptr
    sta oam_high, x
    stz high_acc
    rep #$20
.a16
    inc high_ptr
    sep #$20
.a8
    rts
.endproc

; On closing a byte may be left half done. It is completed with hidden
; objects, which `oam_hide` left at Y 248: small, as it left them —a large
; one there wraps into the top lines, which the PPU evaluates—.
.proc flush_high
.a8
.i16
complete:
    lda oam_slot
    and #$03
    beq ready
    lda #$00
    jsr push_high
    rep #$20
.a16
    inc oam_slot
    sep #$20
.a8
    bra complete
ready:
    rts
.endproc

