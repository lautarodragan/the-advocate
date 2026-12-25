.segment "CODE"

; --- the events' forced move routes -----------------------------------------
;
; An event with a forced move route walks like the hero: turning does not use up
; a frame, waiting does, and moving starts a one-cell step that lasts
; FRAMES_PER_CELL. The difference with the hero is that its position lives in
; cells and not in pixels, and that —for now— it is not drawn: the move routes
; that compile are on events without a graphic. The only visible thing about
; them is how long they take, which is what `ProceedWithMovement` waits for.

; Gives a move route to event `route_target - 1`: looks for its slot, and if it
; does not have one it takes a free one. Overwriting the one it already had is
; correct —RM2k overwrites the previous forced move route, it does not chain
; it— and if there is no free one the move route is dropped, which is preferable
; to writing next to the table.
;
; What is kept when overwriting it is what `ForceMoveRoute` keeps: the step or
; jump in progress finish, the facing stays, and going through walls and the
; stopped animation remain as they were. The wait —the first command runs right
; away— and the commands are cut. Before, the whole slot was reset, and the
; event went back to facing wherever its page said until the new move route
; turned it: it was the sentinel that left `face_hero` out.
;
; Enters with Y pointing to the first command inside the bytecode.
.proc route_for_event
.a8
.i16
    ; A route without commands only stops the one its target walks: who has
    ; no slot walks none, and does not take one for it.
    lda route_count
    bne walks
    lda route_target
    dec a
    jsr event_slot
    cpx #$FFFF
    bne walks
    rts
walks:
    phy
    lda route_target
    dec a
    jsr turn_per_route          ; with a move route, the move route decides where it faces
    ply
    lda route_target
    dec a
    sta temp                    ; the event's index

    ; First the slot that is already its own, and if not a free one. The two
    ; searches were copied here and are exactly `event_slot` and
    ; `free_slot`: calling them saves bank 0 and, the first one, brings along
    ; the `route_ev_cap` cap as a bonus.
    lda temp
    jsr event_slot
    cpx #$FFFF
    bne has_slot
    jsr free_slot
    cpx #$FFFF
    bne set2
    rts                         ; no room: the move route is lost

set2:
    lda temp
    sta route_ev + 0, x
    jsl f:slot_record + FAST
    stz route_ev + 6, x
    stz route_ev + 7, x         ; no step in progress
    stz route_ev + 22, x
    stz route_ev + 23, x
    lda #ROUTE_EV_NO_FACE
    sta route_ev + 8, x         ; faces wherever its page says until it turns
    stz route_ev + 12, x        ; no flags
    stz route_ev + 13, x        ; nor jump
    lda #1
    sta route_ev + 10, x        ; the middle frame, like `animate_hero`
    stz route_ev + 11, x
    stz route_ev + 18, x
    stz route_ev + 27, x        ; no page to go back to
    rep #$20
.a16
    lda #$FFFF
    sta route_ev + 20, x
    sep #$20
.a8
    lda temp
    jsr active_layer            ; its layer, once and not on every step
    sta route_ev + 31, x
    ; And whether its page always faces the same way —the animation types
    ; 2, 3 and 4—, which is the `lock_facing` that `SetAnimationType` leaves
    ; and a forced move route does not touch. Until 2026-09-30 only a page's
    ; own route brought it, and the slot of an event without one was born
    ; turning: the trams of maps 9 and 28, whose CharSet rows are other
    ; vehicles. A reused slot already has it, or the 26 that replaced it.
    ; And whether it steps in place, bit 4, which the route leaves on too:
    ; `animate_ev_route` steps it between its commands and after them.
    lda found_flags
    sta pg_flags                ; for `animation_type_into_slot`
    and #$18
    sta route_ev + 18, x
    ; And whether its page's graphic is fixed —`AnimType_fixed_graphic`—,
    ; which keeps the page's column instead of the middle one: ABL's
    ; missile silos, on map 92, open by turning, and their middle column is
    ; a soldier. And its speed, which comes in the same byte.
    jsl f:slot_speed            ; A = `FOUND_SPEED`
    jsl f:animation_type_into_slot
    jsl f:page_when_sent::noted ; the page `active_layer` found
    bra ready_to_go
has_slot:
    jsl f:page_when_sent
ready_to_go:
    lda route_ev + 18, x
    lsr a
    bcc was_forced
    lda route_ev + 5, x         ; where the page's was, to go back to: see
    sta route_ev + 29, x        ; `resume_page`
was_forced:
    lda route_ev + 18, x
    and #$FE                    ; the forced one overrides the page's, if there was one
    ora #$04                    ; and what is blocked is skipped
    sta route_ev + 18, x
    lda route_ev + 12, x        ; and whether it repeats, with no lap walked
    and #<~(ROUTE_EV_REPEATS | ROUTE_EV_LAPPED)
    sta route_ev + 12, x
    lda f:route_repeat_op
    beq once
    lda route_ev + 12, x
    ora #ROUTE_EV_REPEATS
    sta route_ev + 12, x
once:
    ; The pointer to the first command: the code's plus however far Y had gone.
    ; The sum does not carry anything into the bank byte because the map's code
    ; block fits whole in one —the converter's bank layout guarantees it,
    ; `rm2k-snes/cartridge/src/banks.rs`—, which is the same argument as for the message block.
    rep #$20
.a16
    tya
    clc
    adc code_ptr
    sta route_ev + 1, x
    sep #$20
.a8
    lda code_ptr + 2
    sta route_ev + 3, x
    lda route_count
    sta route_ev + 4, x
    stz route_ev + 5, x         ; just starting
    stz route_ev + 9, x         ; and no wait in progress: the first command runs right away
    lda route_freq_op
    sta route_ev + 16, x
    lda pair_ev
    sta f:ROUTE_BY              ; see `parallel_sent`
    rts
.endproc

; How many frames a character stands still after a step and after a turn with
; the frequency A carries. It is RM2k's stop counter —`SetMaxStopCountForStep`
; and `ForTurn`— and with 8 both give zero, which is why "turning is free and
; the steps go back to back" was exact without knowing it. The converter emits
; the tables from `events.wait_after_step` and `wait_after_turn`. They use Y
; and not X, because X is the slot of whoever asks.
.proc after_step
.a8
.i16
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
    lda route_after_step, y
    rts
.endproc

.proc after_turn
.a8
.i16
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
    lda route_after_turn, y
    rts
.endproc

; Which way whoever is at (cell_x, cell_y) faces to face the hero. It is
; `GetDirectionToCharacter`: the axis with more distance wins and on a tie the
; vertical; on the same cell, or with the hero further down, it faces down.
; Returns the direction in A.
.proc toward_hero
.a8
.i16
    rep #$20
.a16
    lda cell_x
    sec
    sbc tile_x
.ifdef wrap_maps
    jsl f:wrap_fold_cx          ; the short way round: see wrap.s
.endif
    sta temp                    ; sx, signed: positive is "the hero is to the left"
    bpl :+
    eor #$FFFF
    inc a
:   sta cmp_a                   ; |sx|
    lda cell_y
    sec
    sbc tile_y
.ifdef wrap_maps
    jsl f:wrap_fold_cy
.endif
    sta temp + 2                ; sy: positive is "the hero is further up"
    bpl :+
    eor #$FFFF
    inc a
:   sta cmp_b                   ; |sy|
    lda cmp_a
    cmp cmp_b
    beq vertical
    bcc vertical                ; |sx| <= |sy|: the vertical axis wins
    sep #$20
.a8
    lda temp + 1                ; the sign of sx
    bmi right
    lda #DIR_LEFT
    rts
right:
    lda #DIR_RIGHT
    rts
vertical:
.a16
    sep #$20
.a8
    lda temp + 3                ; the sign of sy
    bmi down
    lda temp + 2
    ora temp + 3
    beq down                    ; the same cell: down
    lda #DIR_UP
    rts
down:
    lda #DIR_DOWN
    rts
.endproc

; A random direction, 0 to 3, for `move_random`. Two bits of the high byte of
; the map's xorshift, which mix better than the low ones. `random_next` keeps X,
; which is the slot, and uses `temp + 2`.
.proc random_direction
.a8
.i16
    jsr random_next             ; A is sixteen bits
.a16
    xba
    sep #$20
.a8
    and #$03
    rts
.endproc

; One frame of all the event move routes that are running.
.proc move_events
.a8
.i16
    jsl f:walk_rotate           ; a walker in sight with no slot, and one
    bcc :+                      ; for it: see walk_by_type.s
    jsr walk_handover
:   ldx #$0000
other:
    lda route_ev, x
    cmp #ROUTE_EV_FREE
    beq next
    ; The one that already took its step tied to its parallel interpreter does not
    ; take it again: the mark is consumed here, so it lasts one frame. See
    ; `one_parallel`.
    lda route_ev + 18, x
    and #$40
    beq no_moved
    lda route_ev + 18, x
    and #$BF
    sta route_ev + 18, x
    bra next
no_moved:
    jsr slot_frame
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
    bcc other
    ; From here on the one that moves is the hero again.
    lda #HERO_WALKER
    sta walker
    lda #HERO_LAYER_INDEX
    sta walker_layer
    rts
.endproc

; Everything slot X does in one frame: its route, its walk cycle and its row.
; One at rest does nothing: see `slot_rests`. Keeps X.
.proc slot_frame
.a8
.i16
    jsl f:slot_rests
    bcs ready
    phx
    jsr ev_route_frame
    plx
    phx
    jsr animate_ev_route
    plx
    phx
    jsr refresh_npc
    plx
ready:
    rts
.endproc

; One frame of the move route of the slot X points to. It is the same program as
; `step_route` for the hero, and that is why both do the same with the same
; commands: if it were counted differently here, an event's move route would end
; on a different frame than the hero's and `ProceedWithMovement` would let the
; page go when it should not.
; The jumps in here go with `jmp` and not `bra`, for the same reason as in
; `step_route`: the body grew and the 127 bytes of reach fell short.
.proc ev_route_frame
.a8
.i16
    stz route_ev + 6, x
    lda route_ev + 18, x
    and #$DF                    ; `repeat`'s reload, one per frame
    sta route_ev + 18, x
    lda route_ev + 7, x
    beq no_step
    ; The step advances by what the speed says, out of 256 per cell; +7 only says
    ; there is one in progress.
    jsr step_slot
    rep #$20
.a16
    lda route_ev + 22, x
    sec
    sbc temp
    bcs no_negative
    lda #0
no_negative:
    sta route_ev + 22, x
    sep #$20
.a8
    bne still_moving
    stz route_ev + 7, x         ; the step ended on this frame
    lda route_ev + 5, x
    cmp route_ev + 4, x
    bcc with_commands
    lda route_ev + 18, x        ; no commands: only a repeating one keeps
    and #$03                    ; waiting, the page's
    cmp #$03
    beq with_commands
    jsr forced_repeats          ; or a forced one
    beq still_moving
with_commands:
    jsl f:walk_after_step + FAST ; `after_step`, or a random walker's own
    sta route_ev + 9, x
still_moving:
    lda #1
    sta route_ev + 6, x
    rts
no_step:
    lda route_ev + 13, x
    beq no_jump
    jsr slot_jump
    sta temp
    lda route_ev + 13, x
    sec
    sbc temp
    bcs save_jump
    lda #0
save_jump:
    sta route_ev + 13, x
    rts
no_jump:
    ; And a `wait` in progress takes the whole frame, same as the hero's.
    lda route_ev + 9, x
    beq no_wait
    dec a
    sta route_ev + 9, x
    rts
no_wait:
    ; The page's own move route does not read new commands while the interpreter
    ; has a page running: it is `UpdateNextMovementAction`'s `IsRunning()`. The
    ; step in progress already finished above and the waits keep counting.
    ; Unless a `MessageOptions` asked for the events to go on moving: it is the
    ; `!GetMessageContinueEvents() &&` in front of that `IsRunning()`.
    lda route_ev + 18, x
    and #$01
    beq no_frozen
    lda f:FAR_LENGTH + FAR_MSG_OPTIONS
    and #MSG_CONTINUE
    bne no_frozen
    lda ev_active
    bne frozen
    lda waiting_n
    bne frozen
no_frozen:
    ; The move route's pointer to the direct page, which is where it can be read
    ; from with `[ptr], y`.
    rep #$20
.a16
    lda route_ev + 1, x
    sta route_ptr
    sep #$20
.a8
    lda route_ev + 3, x
    sta route_ptr + 2

other_command:
    lda route_ev + 5, x         ; which one it is on
    cmp route_ev + 4, x         ; how many it has
    bcc has_command
    ; The commands ran out. The repeating page one goes back to the start on the
    ; same frame, and only once per frame —`UpdateMoveRoute`'s `current_index ==
    ; start_index`—; and a forced one that ends on an event with its own move route
    ; gives it back its own, from the start.
    ;
    ; A forced one that repeats goes back to the start the same way, and its
    ; first lap is walked: `SetMoveRouteFinished(true)`, which is all
    ; `ProceedWithMovement` waits for. Reloaded once this frame, it waits for
    ; the next one, and is not given back to its page.
    lda route_ev + 18, x
    and #$23
    cmp #$03
    beq repeats
    jsr forced_repeats
    beq no_repeats
    lda route_ev + 18, x
    and #$20
    bne frozen                  ; already reloaded this frame
    lda route_ev + 12, x
    ora #ROUTE_EV_LAPPED
    sta route_ev + 12, x
repeats:
    stz route_ev + 5, x
    lda route_ev + 18, x
    ora #$20
    sta route_ev + 18, x
    jmp other_command
no_repeats:
    lda route_ev + 18, x
    and #$01
    bne frozen                  ; the page one, finished: done
    lda route_ev + 27, x
    beq frozen                  ; no page to go back to
    jsr resume_page
frozen:
    jmp ready
has_command:
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
    lda [route_ptr], y
    inc route_ev + 5, x

    cmp #23                     ; wait: this one and the ROUTE_WAIT - 1 after it,
    bne not_wait                ; plus the turn's if the frequency is low
    lda route_ev + 16, x
    jsr after_turn
    clc
    adc #(ROUTE_WAIT - 1)
    sta route_ev + 9, x
    jmp ready
not_wait:
    cmp #12
    bcs no_moves
    cmp #8
    bne not_random
    ; `move_random`: `TurnRandom` and then `Move(GetDirection())`. The direction
    ; is two bits of the map's xorshift —the one `ControlVars` draws from—, not
    ; RM2k's own generator, so a random walk is random but not the same walk.
    jsr random_direction
    jmp move
not_random:
    cmp #9
    bne not_toward
    ; `move_towards_hero`. It is not a separate command but the two already there
    ; put together: `UpdateMoveRoute` does `TurnTowardCharacter(hero)` and then
    ; `Move(GetDirection())`, that is, 21 and a `move_*` on the same frame. That
    ; is why the direction comes from here and it falls into `move` without
    ; touching anything else: the turn, the step and what it costs are the usual.
    ; `toward_hero` does not overwrite X, which is the slot.
    jsr event_cell
    jsr toward_hero
    jmp move
not_toward:
    cmp #10
    bcc to_move                 ; 0..3 the move_*, 4..7 the diagonals
    beq away
    ; `move_forward`, 11: toward where it faces. RM2k goes toward its
    ; `direction`, which the slot does not keep apart from the facing: they
    ; part only after a diagonal step or with the facing locked, and no
    ; route of the eight games has an event go forward. The facing does not
    ; change: a straight step toward where it already faces.
    jsr facing_now
    jmp move
away:
    ; `move_away_from_hero`: `GetDirectionAwayCharacter`, which is
    ; `GetDirectionToCharacter` turned half a circle in every case, ties and the
    ; same cell included: the vertical wins a tie, and with the hero on the
    ; same row it goes up where toward would go down.
    jsr event_cell
    jsr toward_hero
    clc
    adc #2
    and #$03
to_move:
    jmp move
no_moves:
    cmp #16
    bcs :+
    jmp face                    ; 12..15 are the face_*; it is far
:
    cmp #21
    bcs not_relative
    ; The relative turns, 16 to 20, from where it faces: `UpdateMoveRoute`
    ; starts them with `SetDirection(GetFacing())`.
    pha
    jsr facing_now
    sta diag_facing
    pla
    jsr turn_relative
    jmp look
not_relative:
    bne no_faces
    ; face_hero: the event's cell against the hero's, and on to `look` with the
    ; direction in A.
    jsr event_cell
    jsr toward_hero
    jmp look
no_faces:
    cmp #22
    bne no_face_away
    ; face_away_from_hero: `toward_hero` half a circle around, as `move_away`.
    jsr event_cell
    jsr toward_hero
    clc
    adc #2
    and #$03
    jmp look
no_face_away:
    cmp #24
    bne not_jump
    jsr prepare_walker          ; who jumps, to collide with the others
    lda route_ev + 5, x
    dec a
    sta jump_command            ; where the 24 is, in case it has to go back
    jsr build_ev_jump
    lda route_ev + 13, x
    bne jump_started
    ; It could not land there. With the move route skippable the jump is skipped;
    ; without that RM2k moves the cursor back to the `begin_jump` and cuts the frame
    ; —`current_index = saved_index`—, and the jump is retried frame by frame until
    ; the cell frees up. Without `end_jump` there is nothing to go back to: it is
    ; always skipped.
    lda jump_stuck
    beq skip
    lda route_ev + 18, x
    and #$04
    bne skip
    lda jump_command
    sta route_ev + 5, x
    jmp ready
skip:
    jmp other_command
jump_started:
    jmp ready
not_jump:
    cmp #25
    beq follow
    cmp #26
    bcc follow                  ; the others do nothing
    cmp #32
    bcc fix_or_speed            ; 26 and 27 the facing, 28 and 29 the speed,
    cmp #34                     ; 30 and 31 the frequency
    bne not_graphic             ; and 34 the graphic, which carries an operand
    jmp change_graphic          ; it is too far for a short branch
not_graphic:
    cmp #35
    bne not_sound
    jmp sound_ev                ; 35, with its operand
not_sound:
    cmp #36
    bcs not_switch
    jmp switch_ev               ; 32 and 33, the switches, with their operand
not_switch:
    cmp #38
    bcs anim
    ; 36 turns going through walls on and 37 turns it off.
    and #$01
    eor #$01
    beq off_crosses
    lda route_ev + 12, x
    ora #$01
    bra save_flags
off_crosses:
    lda route_ev + 12, x
    and #$FE
    bra save_flags
anim:
    cmp #40
    bcs transp_or_type          ; 40 and 41, and from 49 on a page that walks
                                ; by a movement type
    ; 38 stops the animation and 39 resumes it.
    cmp #38
    bne follow_anim
    lda route_ev + 12, x
    ora #$02
    bra save_flags
follow_anim:
    lda route_ev + 12, x
    and #$FD
save_flags:
    sta route_ev + 12, x
follow:
    jmp other_command
fix_or_speed:
    cmp #30
    bcs ev_frequency
    cmp #28
    bcs speed
    ; 26 locks the facing, 27 releases it: `lock_facing`. Not on a page that
    ; always faces the same way: RM2k's `SetFacingLocked` is `locked ||
    ; IsDirectionFixedAnimationType(…)`, and RPG_RT keeps it facing there.
    and #$01
    beq fix
    lda route_ev + 12, x
    and #ROUTE_PAGE_LOCKS
    bne follow
    lda route_ev + 18, x
    and #$F7
    bra save_18
fix:
    lda route_ev + 18, x
    ora #$08
    bra save_18
speed:
    ; 28 raises the speed and 29 lowers it, between 1 and 6.
    and #$01
    bne more_slow
    lda route_ev + 17, x
    cmp #6
    bcs follow
    inc route_ev + 17, x
    bra follow
more_slow:
    lda route_ev + 17, x
    cmp #2
    bcc follow
    dec route_ev + 17, x
    bra follow
ev_frequency:
    ; 30 raises the frequency and 31 lowers it, between 1 and 8. See `frequency`
    ; in `step_route`, which is the same for the hero: the frames standing still
    ; after each command come from here, and the converter rejects 1.
    and #$01
    bne minus_freq
    lda route_ev + 16, x
    cmp #ROUTE_FREQUENCY
    bcs follow
    inc route_ev + 16, x
    bra follow
minus_freq:
    lda route_ev + 16, x
    cmp #2
    bcc follow
    dec route_ev + 16, x
    bra follow
save_18:
    sta route_ev + 18, x
    bra follow

; 40 raises the event's transparency and 41 lowers it: see `ev_transparency`.
; Neither costs a frame.
transp_or_type:
    cmp #42
    bcs by_type
    jsl f:ev_transparency + FAST
    jmp other_command

; A page that walks by a movement type: `walk_choose` decides the step, with
; the direction toward the hero at hand for the two that look at him, and it
; is tried like any other. See `walk_by_type.s`.
by_type:
    sta f:walk_kind
    jsr event_cell
    jsr toward_hero             ; keeps X
    jsl f:walk_choose + FAST
    cmp #$FF
    bne try_type
    jmp ready                   ; it stands still: the wait is set
try_type:
    jmp move

; `change_graphic`: the only command with an operand. After the 34 comes the
; graphic's index in the map's table —two bytes per graphic, see
; `load_route_graphics`— and from there comes which character to take the twelve
; poses from and which palette to draw them with.
;
; It does not cost a frame: in `UpdateMoveRoute` it falls into the branch that
; does not touch the stop counter, so the next command runs on this same frame.
; It does not touch the pose either: the walk cycle stays where it was, which is
; what `SetSpriteGraphic` does.
change_graphic:
    lda route_ev + 5, x         ; the cursor already advanced when reading the command
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
    lda [route_ptr], y
    inc route_ev + 5, x         ; and now past the operand
    phx                         ; the slot: the table is far, indexed by X
    rep #$20
.a16
    and #$00FF
    asl a                       ; two bytes per entry, in sixteen bits: a
    tax                         ; table can pass 128 entries
    sep #$20
.a8
    lda f:route_gfx_buf, x
    sta gfx_k                   ; its entry in `npc_poses`, or $FF
    lda f:route_gfx_buf + 1, x
    sta gfx_pal
    plx

    lda route_ev + 0, x
    phx
    jsr event_npc               ; its row, which is what has to change
    plx
    cpy #$FFFF
    beq ready_gfx               ; an event without a graphic has no row
    lda #$FF
    sta npc_buf + 15, y         ; a CharSet imposes nothing on the cell
    lda gfx_k
    cmp #$FF
    bne with_graphic
    ; A CharSet without a single opaque pixel: the event disappears. It is the same
    ; thing `hide_npc` does, and it is 185 of the game's 437 commands 34
    ; —`nobodyhere`—, so it is not the rare case but the most common one.
    lda #0
    sta npc_buf + 14, y
    bra ready_gfx
with_graphic:
.ifdef tiled_rows
    ; One drawn with a tile has no slot to upload poses into, and keeps its
    ; look: Wally gives no such event a route's graphic. See tiled_rows.s.
    xba
    lda npc_buf + 7, y
    bmi ready_gfx
    xba
.endif
    sta npc_buf + 9, y          ; which character its poses come from
    lda gfx_pal
    asl a
    and #$0E                    ; the palette lives in bits 1 to 3 of vhoopppN
    jsl f:old_look_note         ; the colours it had, while the pose waits
    sta temp
    lda npc_buf + 7, y
    and #$F1
    ora temp
    sta npc_buf + 7, y
    lda #$FF
    sta npc_buf + 12, y         ; the pose in VRAM is no longer its own
    jsr still_touched           ; nor its column, if it animates standing still
    lda npc_buf + 14, y         ; and it is visible, in case it was hidden,
    ora #$01                    ; as transparent as it was: `SetSpriteGraphic`
    sta npc_buf + 14, y         ; does not touch the level
    lda route_ev + 0, x         ; and a refresh that finds it with no page
    jsl f:page_shown            ; hides it again: see `APPLIED_HIDDEN`
ready_gfx:
    jmp other_command

; `play_sound_effect`: 35, with the sound effect's index after it, in two bytes.
; Same as on the hero —see `sound_hero`—: `sound_play`, `OP_SOUND`'s path,
; and without costing a frame. X is the slot, and `sound_play` overwrites it.
sound_ev:
    lda route_ev + 5, x         ; the cursor is already on the operand
    inc a
    inc a
    sta route_ev + 5, x         ; and moves past it
    dec a
    dec a
    rep #$20
.a16
    and #$00FF
    tay
    lda [route_ptr], y
    phx
    jsr sound_play              ; returns with 8-bit A
.a8
    plx
    jmp other_command

; `switch_on` and `switch_off`: 32 and 33, with the switch's number after it in
; two bytes. See `route_switch`, which the hero's shares.
switch_ev:
    pha
    lda route_ev + 5, x         ; the cursor is already on the operand
    inc a
    inc a
    sta route_ev + 5, x         ; and moves past it
    dec a
    dec a
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
    pla
    jsr route_switch            ; keeps X, the slot
    jmp other_command
face:
    sec
    sbc #12
look:
    ; One that spins does not turn with a face_* either, though it costs the
    ; same: `Turn` goes through `UpdateFacing`. `bit` leaves A alone.
    bit route_ev + 18, x
    bmi looked
    sta route_ev + 8, x
looked:                         ; face_*: with frequency 8 it is instant and the
    lda route_ev + 16, x        ; next one follows; with another, it stands
    jsr after_turn              ; still for the turn's frames
    bne turn_wait
    jmp other_command
turn_wait:
    dec a
    sta route_ev + 9, x
    jmp ready


move:
    sta route_dir
    stz route_dir + 1
    lda route_ev + 18, x
    and #$88
    bne no_turn                 ; always faces the same way: `lock_facing` or the
                                ; page's animation type; or it spins, which
                                ; turns it on its own (`UpdateFacing`)
    lda route_dir
    cmp #4
    bcc right                   ; the usual four face where they go
    jsr face_diagonal           ; a diagonal has no pose of its own: see there
right:
    sta route_ev + 8, x         ; move_* faces where it goes
no_turn:
    phx
    jsr event_cell              ; leaves its position in cell_x/cell_y
    jsr prepare_walker          ; and who it is, to collide with the others
    lda route_ev + 12, x
    and #$01
    sta crossing                ; walk_everywhere: `cell_allowed` looks at it
    stz crossing + 1
    lda route_dir
    cmp #4
    bcc straight
    jsr cell_allowed_diag       ; the two L's: nobody looks at the diagonal cell
    bra tested
straight:
    jsr cell_allowed
tested:
    plx
    stz crossing
    stz crossing + 1
    ; `plx` sets Z from what it pulls off the stack, so the answer has to be
    ; looked at again: with the `beq` right after the `plx`, slot 0 —which is X = 0—
    ; always said "blocked" and no move route ever moved.
    cmp #0
    bne no_blocked
    ; Blocked. If it was the hero in the way, an event's touch page fires: see
    ; `collide_with_hero`, which keeps X.
    jsr collide_with_hero
    ; A page that walks by a type does not retry the command: it decides
    ; again on the next frame, and a cycle may turn back on this one.
    lda f:walk_kind
    beq not_by_type
    jsl f:walk_blocked + FAST
    cmp #$FF
    beq stays
    jmp move
stays:
    jmp ready
not_by_type:
    ; With `skippable` —the forced ones, and the page ones that ask for
    ; it— it is skipped and the next one is tried; without it, the command is
    ; retried on the coming frame, and so on until the step goes through.
    lda route_ev + 18, x
    and #$04
    beq retries
    jmp other_command
retries:
    dec route_ev + 5, x
    jmp ready
no_blocked:
    phx
    lda route_dir
    jsr move_event_cell
    plx
    lda route_dir
    sta route_ev + 30, x        ; which way the step goes, which with the facing
    lda #1                      ; locked is not where it faces
    sta route_ev + 7, x         ; there is a step in progress
    jsr step_slot
    rep #$20
.a16
    lda #JUMP_STEP
    sec
    sbc temp
    sta route_ev + 22, x        ; and this frame's part already advanced
    sep #$20
.a8
    lda #1
    sta route_ev + 6, x
    lda f:walk_kind
    beq ready
    jsl f:walk_stepped + FAST
ready:
    rts
.endproc

; Whether the slot X points to walks a forced route that repeats: A nonzero,
; with Z, if it does. A page's own route that took the slot back does not,
; whatever its flags kept.
.proc forced_repeats
.a8
.i16
    lda route_ev + 18, x
    and #$01
    bne no                      ; the page's own
    lda route_ev + 12, x
    and #ROUTE_EV_REPEATS
    rts
no:
    lda #0
    rts
.endproc

; The page's own move route, saved at +24 to +29, into slot X with the turn's
; wait, `SetMaxStopCountForTurn`: its page has just come, or the move route
; forced on its event ended. It goes on where it was, RM2k's
; `original_move_route_index`, which is the start for a page that has just
; come; one that does not repeat and was over stays so. Until 2026-12-19 it
; started over, from wherever the forced one had left the event, and what a
; round found in its way there it walked around by skipping it: it skipped
; what was blocked because the forced one does, whatever the page's
; `skippable` said. Now that is the page's too, `ROUTE_PAGE_SKIPS`. Its
; frequency comes back and its speed does not, as in `CancelMoveRoute`: what
; the forced one's 28 and 29 did stays until the next page; until that day the
; page's came back too. See `page_into_slot`.
.proc resume_page
.a8
.i16
    lda route_ev + 24, x
    sta route_ev + 1, x
    lda route_ev + 25, x
    sta route_ev + 2, x
    lda route_ev + 26, x
    sta route_ev + 3, x
    lda route_ev + 27, x
    sta route_ev + 4, x
    lda route_ev + 29, x
    sta route_ev + 5, x
    lda route_ev + 28, x
    sta route_ev + 16, x
    lda route_ev + 12, x
    lsr a                       ; `ROUTE_PAGE_SKIPS` to bit 2
    eor route_ev + 18, x
    and #$04
    eor route_ev + 18, x
    ora #$01
    sta route_ev + 18, x
    lda route_ev + 28, x
    jsr after_turn
    sta route_ev + 9, x
    stz route_ev + 14, x        ; a jump's, or a type's that walks: see
    rts                         ; `walk_by_type.s`
.endproc

; Slot X's step toward `route_dir` was refused: if the cell it wanted is the
; hero's and its event's active page is an event's touch on the hero's layer,
; the page fires. It is `Game_Event::CheckCollisonOnMoveFailure`, which
; `Game_Event::Move` calls on any refused step —a page's own route or a forced
; one— and which asks for nothing else but the interpreter being free: with a
; page running, or one already waiting to, the bump is lost, as there. ABL's
; Agency guard on map 105 starts his battle this way. Turning the event toward
; the hero is `turn_fire`'s, as for the hero's touch: with a route running it
; does not turn, and the guard already faces him.
;
; The other half, an event on another layer that shares the hero's cell, is
; `collision_here`, in action_key.s.
;
; **What fired waits its step's wait again before it bumps**, whatever it
; walks by: there it is `SetStopCount(0)`. Without it a page's route that
; retries its step bumped on every frame, and with its page starting on every
; frame the hero never had one to walk away on: Ib's lady in blue, map 31,
; held whoever she caught until the last petal. A movement type's wait is set
; again by `walk_blocked`, which knows its kind.
;
; Keeps X, the slot.
.proc collide_with_hero
.a8
.i16
    lda ev_active
    ora waiting_n
    bne done                    ; the interpreter is not free
    phx
    jsr event_cell
    ldx route_dir               ; the step's cell, by the same tables as the step
    lda f:step_dx_table, x
    jsr with_sign_16
.a16
    clc
    adc cell_x
    cmp tile_x
    bne not_hero
    sep #$20
.a8
    lda f:step_dy_table, x
    jsr with_sign_16
.a16
    clc
    adc cell_y
    cmp tile_y
    bne not_hero
    sep #$20
.a8
    plx
    phx
    lda route_ev + 0, x
    sta ev_sought
    stz ev_sought + 1
    jsr seek_event_page
    lda chosen_any
    beq no
    lda chosen_trigger
    cmp #TRIGGER_COLLISION
    bne no
    lda chosen_layer
    cmp #HERO_LAYER
    bne no                      ; on another layer it does not block, so it
                                ; never gets here
    lda chosen
    ora chosen + 1
    ora chosen + 2
    beq no                      ; the active page could not be compiled
    ldx ev_sought
    jsr mark_waiting
    jsr turn_fire
    plx
    lda route_ev + 16, x        ; and its wait starts over
    jsr after_step
    sta route_ev + 9, x
    rts
no:
    plx
done:
    rts
not_hero:
.a16
    sep #$20
.a8
    plx
    rts
.endproc

; The position of slot X's event, into cell_x/cell_y.
.proc event_cell
.a8
.i16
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
    rts
.endproc

; And moves it one cell in the direction A carries. It is done at the **start**
; of the step, not at its end: it is what `begin_step` does with the hero, and
; counting it differently would leave the hero and the events with the cell
; changed on different frames.
; Puts the cell of slot X's event in `cell_x`, `cell_y`. The jump uses it,
; which moves it all at once instead of one step at a time.
.proc move_cell_to_event
.a8
.i16
    lda route_ev + 0, x
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    tay
    lda cell_x
    sta ev_pos_buf + 0, y
    lda cell_y
    sta ev_pos_buf + 2, y
    sep #$20
.a8
    rts
.endproc

.proc move_event_cell
.a8
.i16
    sta route_dir
    stz route_dir + 1           ; it is used as a sixteen-bit index
    lda route_ev + 0, x
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    tay
    sep #$20
.a8
    ; By table and not by four comparisons: with the diagonals the cell moves on
    ; both axes at once, and this way the straight case is the one with a zero on
    ; one side. X is left overwritten; the caller already saved it.
    ldx route_dir
    lda f:step_dx_table, x
    beq no_dx
    jsr with_sign_16
.a16
    clc                         ; returns with the accumulator in sixteen
    adc ev_pos_buf + 0, y
    sta ev_pos_buf + 0, y
    sep #$20
.a8
no_dx:
    lda f:step_dy_table, x
    beq no_dy
    jsr with_sign_16
.a16
    clc
    adc ev_pos_buf + 2, y
    sta ev_pos_buf + 2, y
    sep #$20
.a8
no_dy:
.ifdef wrap_maps
    jsl f:wrap_ev_pos           ; across a seam, the cell on the other side
.endif
    rts
.endproc

; The signed byte A carries, extended to sixteen bits. It leaves with the
; accumulator **in sixteen**, which is where the ones adding cells want it.
.proc with_sign_16
.a8
.i16
    rep #$20
.a16
    and #$00FF
    cmp #$0080
    bcc ready
    ora #$FF00
ready:
    rts
.endproc


; A route's `switch_on` or `switch_off` —32 or 33, in A— on the switch whose
; number is at Y in the route, two bytes: `set_switch`, `ControlSwitches`'
; path. Keeps X; clobbers Y and `temp`.
;
; RM2k refreshes the map's pages **right there**, in the middle of the route
; —`Game_Character::UpdateMoveRoute` calls `Game_Map::Refresh`—. Here it is
; the `refresh` `set_switch` leaves, the same a `ControlSwitches` leaves: the
; events' routes run before the interpreter, so the autostart pass on leaving
; it —`events_tick`— already sees it on this frame, and the full one, with
; the pages' graphics and their own routes, runs at the start of the next
; frame. One frame late against RM2k in what is drawn, and the same frame in
; which autostart runs; on the hero, whose route runs after the events', the
; same. Like `ControlSwitches`, it costs no frame: the next command runs in
; this one.
.proc route_switch
.a8
.i16
    and #$01                    ; 32 turns it on and 33 off, so the low bit
    eor #$01                    ; inverted is the value
    pha
    rep #$20
.a16
    lda [route_ptr], y
    sta temp
    sep #$20
.a8
    pla
    phx
    jsr set_switch              ; clobbers X and Y
    plx
    rts
.endproc
