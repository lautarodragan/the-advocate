.segment "CODE"

; --- the action button -------------------------------------------------------
;
; Talking to something. It is what turns this into a game and not a cutscene:
; of the 1599 pages of this game that fire this way, 1006 already compile,
; against 110 autostart ones.
;
; The rule comes from `Game_Player::CheckActionEvent`: the touch events in
; front, the hero's cell and then the one in front, all three; and past a
; counter in front, the cells beyond it, up to three: see `try_action`.

; Every event on (cell_x, cell_y) whose active page has `trigger_sought`,
; seen from the side `own_action` says, gets queued: `queue_by_action`
; decides each one. Returns A nonzero, with Z, if any was.
;
; **Every one, not the first**: it is `Game_Player::CheckEventTriggerThere`
; and `CheckEventTriggerHere`, which walk the whole list of the map's events
; and schedule each one standing on the cell whose page matches. Until
; 2026-11-20 this returned the first row on the cell and asked only that
; one, and Desert Nightmare stopped on day 1 twice: on map 12 the box, pushed
; onto the ladder to map 13 and left on an empty action page below, hid the
; ladder's touch page; on map 2 the dog, invisible on the middle of the
; gate, hid the teleport's twin under it. See `test_two_events_on_a_cell.py`
; in the test game and tasks/a-second-event-on-a-cell-is-never-asked.md.
;
; Marking several is safe for the same reason as in `try_action`: one bit per
; event, run by event number. The rows go **back to front**, so the
; lowest-numbered one is marked last and its turn toward the hero is the one
; that survives —RM2k turns each, here there is one turn at a time—; and it
; is also the cheaper way: see below. The twins come after the rows.
;
; **What it costs.** It runs on every bump —each frame the pad holds the hero
; against something—, on every step that ends and three times for the
; button. The walk is one compare per row, against `cell_x` held in A, in
; sixteen bits and back to front: under half of what the old walk paid per
; row. So the whole walk costs less than the old one did to find nothing,
; which is what a step onto an empty cell and a bump against a wall always
; paid, and those are most calls; what costs more than before is a bump into
; an event early in the table, which the old walk found at once. Measured in
; the task.
.proc action_in_cell
.a8
.i16
    lda #0
    sta f:cell_queued
    rep #$20
.a16
    lda ev_total
    asl a
    asl a                       ; times EV_STRIDE
.assert EV_STRIDE = 4, error, "the arithmetic above multiplies by four by hand"
    tay
    lda cell_x                  ; held in A for the whole walk: one compare a row
    bra next
other:
    cmp ev_pos_buf, y
    beq same_x
next:
    dey
    dey
    dey
    dey                         ; EV_STRIDE
    bpl other
    ; And the twins on the cell: a map whose events fit has none, and its
    ; count is one word.
    jsr twin_table
    beq done
    tax
    iny
    iny
look:
    lda [npc_ptr], y            ; +0 x
    cmp cell_x
    bne twin_next
    iny
    iny
    lda [npc_ptr], y            ; +2 y
    dey
    dey
    cmp cell_y
    bne twin_next
    phy
    phx
    iny
    iny
    iny
    iny
    lda [npc_ptr], y            ; +4 the event whose row it shares
    jsr queue_one
    jsr twin_table              ; `npc_ptr` again: the page it queued may
    plx                         ; have borrowed it
    ply
twin_next:
    tya
    clc
    adc #TWIN_STRIDE
    tay
    dex
    bne look
done:
    sep #$20
.a8
    lda f:cell_queued
    rts
.a16
same_x:
    lda ev_pos_buf + 2, y
    cmp cell_y
    bne not_here
    phy
    tya
    lsr a
    lsr a                       ; the index: EV_MAX is 128
    jsr queue_one
    ply
not_here:
    lda cell_x                  ; back in A for the walk
    bra next
.endproc

.pushseg
.segment "FARBSS"
; Whether `action_in_cell` queued any of the events on its cell.
cell_queued: .res 1
.popseg

; `queue_by_action` for the event in A, noted in `cell_queued`. Enters and
; leaves in sixteen bits. Clobbers X and Y.
.proc queue_one
.a16
.i16
    sta ev_sought
    sep #$20
.a8
    jsr queue_by_action
    ora f:cell_queued
    sta f:cell_queued
    rep #$20
.a16
    rts
.endproc

; `npc_ptr` at the map's positions and Y past its rows, at the word with how
; many twins it has, which it leaves in A with Z. In and out in sixteen bits;
; clobbers X.
;
; A twin is an event the converter left without a row because its map has
; more than `EV_MAX` and its pages are the same as another's: invisible and
; still, so the only things it does are fire those pages from its own cell
; and, on the hero's layer, stop him —see `hero_blocked_rest`—. Its cell lives in ROM, behind the map's
; positions —a word with how many, then TWIN_STRIDE bytes each: x, y and
; the event whose row it shares—; see `ev_pos_bytes` in `rm2k-snes-mapdata`.
; It is looked at only after the rows, and a map whose events fit has none:
; its word is 0.
;
; `npc_ptr` is borrowed: it only lives while the load copies a table.
.proc twin_table
.a16
.i16
    ldx map_ofs
    lda f:map_table + M_PTR_EV_POS, x
    sta npc_ptr
    sep #$20
.a8
    lda f:map_table + M_PTR_EV_POS + 2, x
    sta npc_ptr + 2
    rep #$20
.a16
    lda ev_total
    asl a
    asl a                       ; past the positions: EV_STRIDE each
.assert EV_STRIDE = 4, error, "the arithmetic above multiplies by four by hand"
    tay
    lda [npc_ptr], y            ; how many twins
    rts
.endproc

; The first twin on (cell_x, cell_y), if there is one: the index of the event
; whose row it shares in A, or $FF. For the step into it, which only asks
; whether it blocks: see `twin_at_dest`.
.proc twin_in_cell
.a8
.i16
    rep #$20
.a16
    jsr twin_table
    beq none
    tax
    iny
    iny
look:
    lda [npc_ptr], y            ; +0 x
    iny
    iny
    cmp cell_x
    bne other
    lda [npc_ptr], y            ; +2 y
    cmp cell_y
    bne other
    iny
    iny
    lda [npc_ptr], y            ; +4 the event whose row it shares
    sep #$20
.a8
    rts
.a16
other:
    iny
    iny
    iny
    iny                         ; from +2 to the next twin
.assert TWIN_STRIDE = 6, error, "the walk above steps six bytes by hand"
    dex
    bne look
none:
    sep #$20
.a8
    lda #$FF
    rts
.endproc

; The active page of event `ev_sought`, into `chosen`. Without looking at
; the trigger: the caller decides what to do with it. It is the rule of
; `pick_pages` —the highest-numbered one whose conditions hold wins—, for a
; single event, and it is resolved
; **at the moment of using it**, not when the event was flagged, which is what
; `Game_Map::Update` does when it pushes the event that was waiting.
.proc seek_event_page
.a8
.i16
    stz chosen_any
    rep #$20
.a16
    lda ev_sought
    jsl f:pages_of
    beq done
walk:
    ; The event first, from +0: its pages come together, and another's ends
    ; them.
.a16
    ldy page_ofs
    lda [page_ptr], y
    cmp ev_sought
    bne done
    sep #$20
.a8
    jsr read_page_head
    jsr conditions_ok
    beq next
    lda pg_trigger
    sta chosen_trigger
    lda pg_layer
    sta chosen_layer
    rep #$20
.a16
    lda pg_code
    sta chosen
    sep #$20
.a8
    lda pg_code + 2
    sta chosen + 2
    lda #1
    sta chosen_any
    ; And its turn, +30 and +31: see `turn_fire` and `turn_check`.
    rep #$20
.a16
    lda page_ofs
    clc
    adc #30
    tay
    sep #$20
.a8
    lda [page_ptr], y
    sta f:PICK_K
    iny
    lda [page_ptr], y
    sta f:PICK_POSE

next:
    rep #$20
.a16
    lda page_ofs
    clc
    adc #PAGE_BYTES
    sta page_ofs
    dec pages_left
    bne walk
done:
    sep #$20
.a8
    rts
.endproc

; Where event A's pages start in the map's table, for the two walks that ask
; for one event's active page, `seek_event_page` and `active_layer`:
; `page_ptr` at the table, `page_ofs` at the first page that is not of an
; event before it, and `pages_left` how many there are from there on, with Z
; set if none. Whether that one is the event's is the caller's to look at.
; Sixteen bits in and out; clobbers A, X and Y.
;
; It halves the table, which carries the pages by event. Until 2026-12-22
; both walks went through all of it, and a hero pushing against an event
; takes the two of them on every tick —whether what is in front stops him,
; and whether it answers—: on The Longing Ribbon's gates, map 7, a third of
; a frame, which walking pays only when a step starts.
;
; **By event counted from the first page's**, and round past the last one: a
; cartridge with cases puts its test pages, event 0's, at the end of the
; boot map's table, whose own event 0 is empty. Counted so, they are the
; last ones there and event 0's pages the first ones anywhere else.
; `check_counts` in rm2k-snes-mapdata refuses a table in another order.
.pushseg
.segment "FAR4"
.proc pages_of
.a16
.i16
    pha                         ; the event, at 3,s once the next is pushed
    ldx map_ofs
    lda f:map_table + M_PTR_PAGES, x
    sta page_ptr
    sep #$20
.a8
    lda f:map_table + M_PTR_PAGES + 2, x
    sta page_ptr + 2
    rep #$20
.a16
    stz page_ofs                ; from here, in pages, up to
    lda f:map_table + M_PAGE_COUNT, x
    sta pages_left              ; here
    beq none
    lda [page_ptr]              ; the first page's event
    pha
    lda 3, s
    sec
    sbc 1, s
    sta 3, s                    ; the one looked for, counted from it
half:
    lda page_ofs
    clc
    adc pages_left              ; twice MAX_PAGES at most
    lsr a
    tax                         ; the page in the middle
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times PAGE_BYTES
.assert PAGE_BYTES = 32, error, "pages_of multiplies by thirty-two by hand"
    tay
    lda [page_ptr], y           ; +0, its event
    sec
    sbc 1, s
    cmp 3, s
    bcs before
    inx                         ; an event before: past this page
    stx page_ofs
    bra closer
before:
    stx pages_left              ; it or one after: here at the latest
closer:
    lda page_ofs
    cmp pages_left
    bcc half
    pla
    ldx map_ofs
    lda f:map_table + M_PAGE_COUNT, x
    sec
    sbc page_ofs
    tax
    lda page_ofs
    asl a
    asl a
    asl a
    asl a
    asl a
    sta page_ofs
    stx pages_left
none:
    pla
    lda pages_left              ; Z for the caller: the `pla` left its own
    rtl
.endproc
.popseg

; The firing by action button or by touch: looks up the event's active page
; and, if it has the requested trigger and it compiled, flags the event.
.proc queue_by_action
.a8
.i16
    jsr seek_event_page
    lda chosen_any
    beq no
    lda chosen_trigger
    cmp trigger_sought
    beq trigger_ok
    ; The event's touch —`Trigger_collision`— fires from the hero's side
    ; exactly as touch: `CheckEventTriggerThere` and `CheckEventTriggerHere`
    ; ask for both. Its own way, the event walking into the hero, is
    ; `collide_with_hero`.
    cmp #TRIGGER_COLLISION
    bne no
    lda trigger_sought
    cmp #TRIGGER_TOUCHES_HERO
    bne no
trigger_ok:
    ; The layer rule, opposite depending on which cell is looked at: the one
    ; in front only fires events on the hero's layer —`CheckEventTriggerThere`
    ; asks for `Layers_same`— and the hero's own cell only those on another
    ; layer —`CheckEventTriggerHere` asks for `!= Layers_same`—. It is not
    ; decorative symmetry: an event on the hero's layer blocks the way, so the
    ; hero could never stand on top of it.
    ;
    ; The same rule for touch: stopping on the cell is `CheckEventTriggerHere`
    ; and the button or a bump on the one in front, `CheckEventTriggerThere`.
    ; Until 2026-10-05 touch was left to the compiler, which dropped the
    ; touch pages on the hero's layer: see `try_bump`.
    lda chosen_layer
    cmp #HERO_LAYER
    beq was_hero
    lda own_action
    beq no                      ; another layer, but we are looking ahead
    bra no_layer
was_hero:
    lda own_action
    bne no                      ; the hero's layer, but we are looking at our own cell
no_layer:
    lda chosen
    ora chosen + 1
    ora chosen + 2
    beq no                      ; the active page could not be compiled
    ldx ev_sought
    jsr mark_waiting
    jsr turn_fire               ; and it turns toward the hero, if it turns
    lda #1
    rts
no:
    lda #0
    rts
.endproc

; The touch event of the cell the hero has just stopped on.
;
; It is `CheckEventTriggerHere` from `Game_Player::UpdateMovement`. Doors are
; a particular case of this —a teleport in a touch page— and they are handled
; earlier, separately: if there was a door, the map already changed and there
; is nothing left to look at here.
; With a page running it is **also** checked, and the page it fires goes into
; the queue behind the one running: in RM2k `UpdateMovement` does not ask
; about the interpreter, `ScheduleForegroundExecution` leaves the event
; waiting and `Game_Map` starts it when the interpreter frees up. There used
; to be a guard here that dropped the touch in that case, written for the pad
; —and for the pad it is superfluous, because `move_hero` does not start a
; step with a page in the foreground—; with a forced route it did happen: a
; page that sends the hero walking and then waits ended up with the touch
; lost. The queue is the same as the autostart one, one behind the other,
; which is what RM2k does.
;
; An event that fires twice before running runs once, as in RM2k: the queue
; is one bit per event, see `mark_waiting`.
.proc try_touch
.a8
.i16
    rep #$20
.a16
    lda tile_x
    sta cell_x
    lda tile_y
    sta cell_y
    sep #$20
.a8
    lda #1
    sta own_action              ; the own cell: the other layers
    bra touch_in_cell
.endproc

; The touch event of the cell in front, when the pad pushes the hero against
; it and he does not move.
;
; It is the `CheckEventTriggerThere` after `Move` in
; `Game_Player::UpdateNextMovementAction`: with the step refused —by the
; event itself, which is on the hero's layer and blocks, or by anything
; else— the cell in front fires its touch pages. The action button looks
; there too: see `try_action`. Measured in the original runtime with a
; shopkeeper standing in his doorway, touch and on the hero's layer: a bump
; and the button both make him talk. Until 2026-10-05 neither did here,
; because the compiler left those pages without code —"the hero would never
; step on them"— and his shop never opened.
;
; Called only from the pad, with no route and no page: a forced route that
; bumps fires nothing in RM2k either. Once it fires, `waiting_n` keeps the
; pad off until the page ends, so holding the direction does not queue it
; again.
.proc try_bump
.a8
.i16
    jsr front_cell
    stz own_action              ; the cell in front: the hero's layer
    ; falls through
.endproc

; The touch pages of (cell_x, cell_y), with `own_action` saying which of the
; two cells it is. Returns A nonzero if it queued, like `action_in_cell`.
.proc touch_in_cell
.a8
.i16
    lda #TRIGGER_TOUCHES_HERO
    sta trigger_sought
    jsr action_in_cell
    ldx #TRIGGER_ACTION
    stx trigger_sought          ; left as the action button expects it
    cmp #0                      ; the `ldx` left its own flags
    rts
.endproc

; The action button, from the main loop. Returns A nonzero if it queued
; something.
.proc try_action
.a8
.i16
    ; With a live forced route of the hero there is no talking: it is the
    ; `IsMoveRouteOverwritten()` in `game_player.cpp:297`, which returns
    ; before looking at the button. The `IsStopping()` the caller checks
    ; —`step_left`— is not enough, because between two steps of a route, in a
    ; `wait` and in the air, `step_left` is zero. These are the three hero
    ; things from `any_routes` without the step one, which was already checked
    ; there. It goes here and not next to that one because there the `beq
    ; nothing` above no longer reached.
    ;
    ; It was missing, and it showed when the page ends before its route: the
    ; one in `EV0043` of map 8 is a lone `MoveEvent`, so the hero went down the
    ; pipe with no page anymore, and an A between two steps, at (52,20) facing
    ; down, talked to the `EV0052` opposite —hero's layer, placed to be faced
    ; from the left— and sent him back up. With an emulator's autofire, which
    ; presses every two frames, it always happened. Caught by
    ; `test_action_with_route.py`.
    lda route_jump
    bne with_route              ; in the air
    lda route_wait
    bne with_route              ; in a route `wait`
    lda route_i
    cmp route_n
    bcc with_route              ; it has move commands left
    ; The two cells, in the order of `Game_Player::CheckActionEvent`: first the
    ; hero's own —`CheckEventTriggerHere`, which asks for a layer different
    ; from the hero's— and then the one in front —`CheckEventTriggerThere`,
    ; which asks for the hero's—. The own cell was left undone until
    ; 2026-09-07 and taro found it playing: the door out of Talan's pad is
    ; `TalDoorTop`, action-triggered and on layer 2, and it opens by standing
    ; on it.
    ;
    ; And before both, the touch pages of the one in front: RM2k's first
    ; `CheckEventTriggerThere` asks for touch and collision, and only then
    ; come the action pages.
    ;
    ; **All three are looked at, whatever the one before queued**: RPG_RT ORs
    ; them. Until 2026-11-02 each stopped at the first one it queued, and the
    ; first rock of Zounds, on map 33, could not be mined from above: its top
    ; half, events 17 and 18, is an action event with an empty page above the
    ; hero, so standing on it queued that page and the bottom half in front,
    ; on the hero's layer and with the mining page, was never looked at. See
    ; `test_zounds_action_from_above.py` in the ports.
    ;
    ; Marking several is safe: it is one bit per event —`mark_waiting`—, and
    ; `start_waiting` runs them one after the other by event number, which is
    ; `Game_Map::Update`'s order and not this one. The order here only
    ; decides whose turn toward the hero survives, since there is one at a
    ; time: the last one marked —see `turn_toward_hero.s`—.
    ;
    ; And every page queued from here is the decision key's, the touch ones
    ; in front too: `CheckActionEvent` passes `true` to all three, and
    ; `ConditionalBranch` 8 asks it. See `mark_waiting`.
    lda #1
    sta f:marking_by_key
    jsr try_bump
    lda #1
    sta own_action
    rep #$20
.a16
    lda tile_x
    sta cell_x
    lda tile_y
    sta cell_y
    sep #$20
.a8
    jsr action_in_cell
    stz own_action
    jsr front_cell
    jsr action_in_cell
    bne asked
    ; **Across a counter.** With no action page answering in front and the
    ; upper tile there a counter, the button asks the cell beyond, and so on,
    ; up to three cells past the one in front: the innkeeper behind the bar.
    ; It is the loop of `CheckActionEvent`, which asks those cells only for
    ; action pages on the hero's layer —`trigger_sought` and `own_action` are
    ; already that— and stops at the first that queued one. Until 2026-12-09
    ; it was not here, and at Vampires Dawn's inn in Klennar Valnar could not
    ; talk to Aysha behind it: see test_counter_reach.py in the test game.
    ;
    ; What it does not do is fold the cell across a looping map's seam, as
    ; `XwithDirection` does: neither does `front_cell`.
    lda #COUNTERS_MAX
counters:
    pha
    jsr counter_cell
    beq off_counter
    jsr step_ahead
    jsr action_in_cell
    bne off_counter             ; somebody behind it answered
    pla
    dec a
    bne counters
    bra asked
off_counter:
    pla                         ; the count, dropped: nothing looks at it
asked:
    lda #0
    sta f:marking_by_key
    ; Whether any queued: the caller only presses here with nobody waiting
    ; —it looked at `waiting_n` first, in `events_tick`—, so the count says
    ; it, without keeping every answer.
    lda waiting_n
    rts
with_route:
    lda #0
    rts
.endproc

; "RPG_RT allows maximum of 3 counter tiles", in `CheckActionEvent`.
COUNTERS_MAX = 3

; Whether (cell_x, cell_y) is on the map and its upper tile a counter:
; `Game_Map::IsCounter`. A nonzero, with Z, if it is. Through the map's
; substitutions, like RM2k's: the bit travels in the block, `PASS_COUNTER`,
; and `pass_of_ptr` reads the block the substitutions leave. Not through a
; tile event's passage, which is not the map's upper layer.
.proc counter_cell
.a8
.i16
    rep #$20
.a16
    lda cell_x
    cmp map_width
    bcs off                     ; past either edge: unsigned, -1 is $FFFF
    lda cell_y
    cmp map_height
    bcs off
    sep #$20
.a8
    jsr cell_ptr
    rep #$20
.a16
    jsr pass_of_ptr
    and #PASS_COUNTER
    sep #$20                    ; `sep` keeps Z
.a8
    rts
off:
    sep #$20
.a8
    lda #0
    rts
.endproc

; The cell in front of the hero, into (cell_x, cell_y).
.proc front_cell
.a8
.i16
    rep #$20
.a16
    lda tile_x
    sta cell_x
    lda tile_y
    sta cell_y
    sep #$20
.a8
    ; falls through
.endproc

; (cell_x, cell_y) one cell further the way the hero looks: from his own,
; the one in front; from a counter, the one beyond it.
.proc step_ahead
.a8
.i16
    ; The cell of `GetDirection`, not of the `facing`: locked, the two part,
    ; and it is the way he last tried to go. See `hero_heading`. After a
    ; diagonal step of a move route they part too, and `XwithDirection` moves
    ; nothing with a diagonal: he looks at his own cell. See `try_diagonal`.
    lda hero_heading
    cmp #4
    bcs look
    lda hero_lock
    beq look_facing
    lda hero_heading
    bra look_heading
look_facing:
    lda hero_dir
look_heading:
    cmp #DIR_UP
    bne no_up
    rep #$20
.a16
    dec cell_y
    sep #$20
.a8
    bra look
no_up:
    cmp #DIR_DOWN
    bne no_down
    rep #$20
.a16
    inc cell_y
    sep #$20
.a8
    bra look
no_down:
    cmp #DIR_LEFT
    bne no_left
    rep #$20
.a16
    dec cell_x
    sep #$20
.a8
    bra look
no_left:
    rep #$20
.a16
    inc cell_x
    sep #$20
.a8
look:
    rts
.endproc

; The event's touch from another layer: the pages of `Trigger_collision`, on a
; layer other than the hero's, of the events on his cell. Before the events
; and the hero move, which is where two checks of RM2k's come to the same:
;
; * `Game_Event::CheckEventCollision`: each event **that stands**, with no
;   page running and the hero without a forced route. It does not ask whether
;   he is in a step, and his cell is the new one from the step's first frame:
;   an event he walks onto fires on the frame after his step starts, and on
;   every one after it, once its page ends, while he is there.
; * the `CheckEventTriggerHere({collision})` of
;   `Game_Player::UpdateNextMovementAction`: with **him** standing, and the
;   pad his, the event may be in a step, whose cell is also the new one from
;   its first frame.
;
; Two that are both in a step do not touch. It only leaves the events waiting,
; for `events_tick` to start after the hero's turn, and the pad does not walk
; him with somebody waiting: he cannot leave a cell whose page does not turn
; itself off, as in RM2k. The step he is in ends under the page.
;
; Measured in RPG_RT 2000, frame by frame: `test_touch_mid_step.py` in the
; test game. The second check goes here and not in `move_hero`, after the
; events, where easyrpg has it: RPG_RT fires on the frame after the event's
; step starts, not on that one. Until 2026-12-23 there was one look, after
; the hero, only with him standing and for events that stood too: LISA's
; spiders let him by in half the crossings.
;
; Only in a cartridge where some page is that —`COLLISION_ELSEWHERE`, from
; the converter—, and on the maps with one, `M_TOUCHES`: it walks every row. The twins are not looked at: they never
; walk onto anyone, and he fires them where his step ends, `try_touch`.
;
; **They are not counted in `waiting_n` until the events moved**, which is
; `collision_queue`'s: a page's route does not walk with somebody waiting, and
; RM2k's other events do walk on this frame, since the interpreter is not
; running yet. Under a page that fires on every frame they would never move.
; The one that fired does not: `SetStopCount(0)`, so its wait starts again.
.if ::COLLISION_ELSEWHERE
.pushseg
.segment "FARBSS"
touched_n: .res 1               ; how many `collision_here` left waiting
.popseg

.pushseg
.segment "FAR4"
.proc collision_queue
.a8
.i16
    lda f:touched_n
    clc
    adc waiting_n
    sta waiting_n
    rtl
.endproc

.proc collision_here
.a8
.i16
    lda #0
    sta f:touched_n
    ldx map_ofs
    lda f:map_table + M_TOUCHES, x
    and #TOUCHES_ELSEWHERE
    beq none                    ; no page of this map's is one
    lda ev_active
    bne none
    lda route_jump
    bne none
    lda route_wait
    bne none
    lda route_i
    cmp route_n
    bcc none                    ; a forced route of the hero's: nothing
    ldx #1                      ; his own cell
    lda step_left
    beq no_step
    lda route_step              ; the step of a route, its last one too: RM2k
    bne none                    ; gives the route up when it ends
    bra only_still
no_step:
    lda msg_open                ; somebody else's message: the pad is not his
    beq ready
only_still:
    inx                         ; his own cell, and only the ones that stand
ready:
    txa
    sta own_action              ; the other layers, for `queue_by_action`
    lda waiting_n
    pha
    rep #$20
.a16
    lda ev_total
    asl a
    asl a                       ; times EV_STRIDE
.assert EV_STRIDE = 4, error, "the arithmetic above multiplies by four by hand"
    tay
    lda tile_x                  ; held in A for the whole walk
    bra next
other:
    cmp ev_pos_buf, y
    beq same_x
next:
    dey
    dey
    dey
    dey                         ; EV_STRIDE
    bpl other
    sep #$20
.a8
    lda waiting_n
    sec
    sbc 1, s
    sta f:touched_n
    pla
    sta waiting_n
none:
    rtl
.a16
same_x:
    lda ev_pos_buf + 2, y
    cmp tile_y
    bne not_here
    phy
    tya
    lsr a
    lsr a                       ; the index: EV_MAX is 128
    sta ev_sought
    sep #$20
.a8
    jsr standing
    beq asked
    lda own_action
    dec a
    bne moving                  ; both in a step
asked:
    phx                         ; its slot, or past the last one
    lda #TRIGGER_COLLISION
    sta trigger_sought
    CALL0 queue_by_action
    lsr a                       ; 1 if it queued it
    lda #TRIGGER_ACTION
    sta trigger_sought          ; left as the action button expects it
    plx
    bcc moving
    cpx #ROUTE_EV_MAX * ROUTE_EV_STRIDE
    bcs moving
    lda route_ev + 18, x
    lsr a
    bcc moving                  ; a forced route is not held
    jsl f:walk_after_step + FAST
    cmp #1
    bcs :+
    lda #1                      ; not on this frame, at the least
:   cmp route_ev + 9, x
    bcc moving
    sta route_ev + 9, x
moving:
    rep #$20
.a16
    ply
not_here:
    lda tile_x                  ; back in A for the walk
    bra next
.endproc

; Whether the event in `ev_sought` is between two steps, and stays so on this
; frame: Z set if its slot, if it has one, has no step nor jump left. And, on
; a forced route, no step about to start, which RM2k's `Game_Event` starts
; before it looks; its page's own route walks after. Clobbers X and Y.
.proc standing
.a8
.i16
    ldx #0
seek:
    lda route_ev, x
    cmp ev_sought
    bne other
    lda route_ev + 7, x         ; what the step has left
    ora route_ev + 13, x        ; and the jump
    bne done
    lda route_ev + 18, x
    and #$01
    bne yes                     ; its page's own
    lda route_ev + 9, x
    bne yes                     ; it still waits
    lda route_ev + 5, x
    cmp route_ev + 4, x
    bcs yes                     ; no commands left
    rep #$20
.a16
    and #$00FF
    tay
    lda route_ev + 1, x
    sta route_ptr               ; the events' pass's, which has not begun
    sep #$20
.a8
    lda route_ev + 3, x
    sta route_ptr + 2
    lda [route_ptr], y
    cmp #12                     ; the steps are 0 to 11
    lda #0
    rol a
    eor #$01                    ; not zero if it is one
done:
    rts
other:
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
yes:
    lda #0                      ; no slot: it never walks
    rts
.endproc
.popseg
.endif
