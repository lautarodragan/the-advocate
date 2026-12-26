.segment "CODE"

; --- the event interpreter -------------------------------------------------
;
; RM2k keeps the highest-numbered page whose conditions are all met. Pages
; come grouped by event and in order, so a single pass is enough: the last one
; that met them is remembered, and when the event changes, whichever was left
; is executed.
;
; Only the autostart ones are run. The touch ones are already covered by the
; doors, and the button ones need a button to press.

; Up to +13 only —the event, the trigger, the conditions, the code, the layer
; and the flags—, which is all that choosing the active page looks at:
; `pick_with_filter` reads every page of the map, and the ten fields after
; +13 were a third of what each page cost it. Leaves Y on +13.
.proc read_page_head
.a8
.i16
    ldy page_ofs
    rep #$20
.a16
    lda [page_ptr], y           ; +0  which event it belongs to
    sta pg_event
    sep #$20
.a8
    iny
    iny
    iny
    lda [page_ptr], y           ; +3  what triggers it. One byte at a time: reading it two
    and #$7F                    ;     at a time would take the next switch along with it.
    sta pg_trigger              ;     Bit 7 is a pure parallel's: see `record_parallel`
    iny
    rep #$20
.a16
    lda [page_ptr], y           ; +4  the switch it requires, or 0
    sta pg_sa
    iny
    iny
    lda [page_ptr], y           ; +6  the second one, or 0
    sta pg_sb
    iny
    iny
    lda [page_ptr], y           ; +8  its code: the low 16 bits
    sta pg_code
    sep #$20
.a8
    iny
    iny
    lda [page_ptr], y           ; +10 and its bank
    sta pg_code + 2
    iny
    lda [page_ptr], y           ; +11 the actor it requires in the party, or 0
    sta pg_actor
    iny
    lda [page_ptr], y           ; +12 its layer
    sta pg_layer
    iny
    lda [page_ptr], y           ; +13 the flags of its own move route
    sta pg_flags
    rts
.endproc

; The fields of the page at page_ofs, into variables.
.proc read_page
.a8
.i16
    jsr read_page_head
    iny
    lda [page_ptr], y           ; +14 its frequency
    sta pg_freq
    iny
    lda [page_ptr], y           ; +15 the page's speed
    sta pg_speed
    iny
    lda [page_ptr], y           ; +16 the commands of its own move route
    sta pg_route
    iny
    lda [page_ptr], y
    sta pg_route + 1
    iny
    lda [page_ptr], y
    sta pg_route + 2
    iny
    lda [page_ptr], y           ; +19 how many
    sta pg_route_n
    iny
    lda [page_ptr], y           ; +20 what the page draws, for events that
    sta pg_tile                 ;     change graphic: the tile,
    iny
    lda [page_ptr], y           ; +21 the attributes with palette and priority,
    sta pg_attr
    iny
    lda [page_ptr], y           ; +22 the pose, with bit 7 if there is a graphic
    sta pg_pose                 ;     and bit 6 if the page is translucent,
    iny
    lda [page_ptr], y           ; +23 and its tile's passability bits, or $FF
    sta pg_pass
    rts
.endproc

; The active page of each event and, with it, the move route of its own that
; is due. It is `Game_Map::Refresh` with `Game_Event::SetupFromPage`: on
; loading the map and every time a switch or the party changes. An event
; whose active page is the same as before is left alone, and its route goes on
; where it was; one whose page changed loads the new one's route from the
; start, with the turn's wait before the first command; and one whose new page
; has no route is left with no commands. The page's speed stays in its
; route slot, `route_ev + 17`, for forced move routes.
;
; It is two passes and not one loop inside the other: the page table is walked
; only once noting each event's winner, and then events are looked at one by
; one. With events times pages it cost more than a frame, and a frame lost on
; a switch delays everything that comes after by a frame.
; `Game_Map::Refresh` whole: choose the active pages and apply them.
.proc page_routes
.a8
.i16
    jsr pick_pages
    jmp apply_pages
.endproc

; Like `pick_pages`, but looking **only** at events with autostart pages.
;
; It is what the refresh from inside the command loop runs, and it is the
; only thing that refresh needs to do on the spot: what the next command may
; end up looking at is which event has an active autostart. On map 2 that is
; four pages out of sixty-three, against the twenty-three the full one looks
; at. The full one runs anyway, at the start of the next frame.
.proc pick_autostart
.a8
.i16
    lda #1
    sta only_auto
    jmp pick_with_filter
.endproc

; The first half: which page stays active in each event, and along the way
; each one's `FLAG_AUTO`.
.proc pick_pages
.a8
.i16
    stz only_auto
    jmp pick_with_filter
.endproc

; The body of both, with `only_auto` saying which one it is.
.proc pick_with_filter
.a8
.i16
    ; `FLAG_AUTO` is not cleared with a separate loop but on each event's first
    ; page, further down: a hundred and twenty iterations on every refresh
    ; cost the whole frame when the refresh landed on something expensive.
    lda only_auto
    beq empty_all
    rep #$20
.a16
    lda #$FFFF
    sta rp_ev_prev
    bra no_empty                ; the short pass does not clobber the routes' data
.a8
empty_all:
    rep #$20
.a16
    ldx #$0000
    lda ev_total
    asl a
    sta rp_ev_prev              ; the limit in bytes, borrowed for a moment
    ; Tested before the first store, not after: a map with no events has
    ; `ev_total` at zero, and storing first ran X past the limit and round
    ; the whole bank, every byte of WRAM bank 0 to $FF, the stack too. See
    ; tasks/a-map-with-no-events-wipes-wram-when-entered.md.
    bra drain_test
drain:
    lda #$FFFF
    sta pick_by_ev, x
    inx
    inx
drain_test:
    cpx rp_ev_prev
    bne drain
    lda #$FFFF
    sta rp_ev_prev              ; and now, "no event seen yet"
.a16
no_empty:
    ldx map_ofs
    lda f:map_table + M_PAGE_COUNT, x
    bne has_pages
    jmp no_pages                ; too far for a short branch
has_pages:
    sta pages_left
    lda f:map_table + M_PTR_PAGES, x
    sta page_ptr
    stz page_ofs
    sep #$20
.a8
    lda f:map_table + M_PTR_PAGES + 2, x
    sta page_ptr + 2
walk:
    ; Only the pages of events that have some page with its own route, or at
    ; another speed, or a graphic that follows the page, or some autostart:
    ; bits 5, 6 and 7 of +13 say so, and only that byte is read. With every page read whole this cost
    ; more than a frame, and the frame was lost.
    ;
    ; The three things are resolved in **a single** walk on purpose. With the
    ; autostart one separate —which is how it was born— the refresh made two
    ; rounds and lost the frame again: it looked like the `snes-pan` tint
    ; arriving one late.
    rep #$20
.a16
    lda page_ofs
    clc
    adc #13
    tay
    sep #$20
.a8
    ; With A and not with an `ldx`: X is 16 bits and would also take
    ; `auto_n`, the next byte, so with an autostart running the full pass
    ; would filter like the short one.
    lda only_auto
    beq filter_full
    lda [page_ptr], y
    and #$80                    ; the short pass: only autostart pages
    bra with_filter
filter_full:
    lda [page_ptr], y
    and #$E0
with_filter:
    bne look_page
    jmp next                    ; the walk grew and no longer fits in a beq
look_page:
    jsr read_page_head          ; the conditions are all it looks at
    ; The first page of an event with autostart pages clears its `FLAG_AUTO`:
    ; the last of its pages that meets its conditions sets it again, further
    ; down. An event's pages come together, so checking whether it changed is
    ; enough.
    lda pg_flags
    and #$80
    beq not_auto
    rep #$20
.a16
    lda pg_event
    cmp rp_ev_prev
    beq same_ev16
    sta rp_ev_prev
    tax
    sep #$20
.a8
    cpx #EV_MAX
    bcs not_auto
    jsl f:turn_note             ; the page it waits its turn with, if it does
    lda ev_flags, x
    and #FLAG_AUTO
    beq already_off
    dec auto_n
already_off:
    ; **Both** bits, and the last page that meets its conditions sets them
    ; again. The waiting one too: if no page of the event qualifies, it is left
    ; with no active page and the mark has to go, which is the
    ; `ClearWaitingForegroundExecution` that `RefreshPage` does when it finds
    ; none. Leaving it set, the page that had just finished started again: in
    ; the opening cutscene that restarted the whole scene at frame 692.
    jsr unmark_waiting          ; the waiting one, with its count
    lda ev_flags, x             ; and the autostart one, whose count already went down;
    and #<~(FLAG_WAIT | FLAG_AUTO) ; the others are not the queue's, and stay
    sta ev_flags, x
    bra not_auto
.a16
same_ev16:
    sep #$20
.a8
not_auto:
    jsr conditions_ok
    beq no_met
    ; It qualifies, so for now it is its event's active page. If the event
    ; has autostart pages, this is where it is decided whether the active one
    ; is one: writing on every qualifying page leaves in the end what the last
    ; one says, which is the one that wins.
    lda pg_flags
    and #$80
    beq no_auto
    ldx pg_event
    cpx #EV_MAX
    bcs no_auto
    lda ev_flags, x
    and #FLAG_AUTO
    beq continues_off
    dec auto_n
continues_off:
    lda ev_flags, x
    and #<~FLAG_AUTO            ; cleared, and set again below if due
    sta ev_flags, x
    lda pg_trigger
    cmp #TRIGGER_AUTO
    bne no_wins_one_auto
    lda pg_code
    ora pg_code + 1
    ora pg_code + 2
    beq no_wins_one_auto        ; did not compile: nothing to start
    lda ev_flags, x
    ora #FLAG_AUTO
    sta ev_flags, x
    inc auto_n
    ; It does not start waiting here: RM2k's `RefreshPage` schedules nothing,
    ; and a page that has just become active waits for the next frame's
    ; `CheckEventAutostart`, `wait_autostart`, which a parallel common event
    ; can turn off before. But one that was already waiting, with this same
    ; page, keeps its turn: `RefreshPage` returns before
    ; `ClearWaitingForegroundExecution` when the page is the one it had.
    ; Until 2026-12-17 every one was marked: see `turn_note`.
    jsl f:turn_kept
    bcc no_wins_one_auto        ; another page: it loses the turn it had
    jsr mark_waiting
    bra no_auto
no_wins_one_auto:
    ; The winner is not autostart, so the event **stops** waiting. It is
    ; written on every qualifying page and the last one wins, which is the
    ; active one; by marking and not unmarking, an event's page 0 left the
    ; mark set even if page 1 won. It is the `ClearWaitingForegroundExecution`
    ; that `Game_Event::RefreshPage` does when it changes page.
    jsr unmark_waiting
no_auto:
    ; The active page is noted for all three cases, not only for the route or
    ; graphic ones: `start_waiting` reads it from here instead of walking
    ; the map's pages again. On map 2 that is sixty-three pages for each page
    ; that starts, and the frame was lost. The second pass, which is the one
    ; that touches routes and graphics, skips the ones without those bits.
    rep #$20
.a16
    lda pg_event
    asl a
    tax
    lda page_ofs
    sta pick_by_ev, x           ; the last one that qualifies wins
    sep #$20
.a8
    bra next
no_met:
    lda pg_flags
    and #$60
    bne with_routes
    jmp next                    ; autostart only: it was already cleared above
with_routes:
    ; An event with routes and no qualifying page yet: $FFFE, so the second
    ; pass can tell it apart from those without routes.
    rep #$20
.a16
    lda pg_event
    asl a
    tax
    lda pick_by_ev, x
    cmp #$FFFF
    bne already_has
    ; No qualifying page, for now: $FFFE, or $FFFD if the graphic follows
    ; the page, which is the one that has to be hidden.
    lda #$FFFE
    sta pick_by_ev, x
    sep #$20
.a8
    lda pg_flags
    and #$20
    beq already_has8
    rep #$20
.a16
    lda #$FFFD
    sta pick_by_ev, x
    sep #$20
.a8
already_has8:
    rep #$20
.a16
already_has:
    sep #$20
.a8
next:
    rep #$20
.a16
    lda page_ofs
    clc
    adc #PAGE_BYTES
    sta page_ofs
    dec pages_left
    sep #$20
.a8
    beq ready_picking
    jmp walk                    ; the walk grew and no longer fits in a bcc
ready_picking:
    rts
no_pages:
    sep #$20
.a8
    rts
.endproc

; The second half: each event with the route and graphic of its active page.
; It walks the map's events reloading OAM rows and move route slots, so it is
; the expensive one: doing it in the middle of a frame cost the whole frame
; on map 2. That is why the mid-command refresh leaves it for the start of
; the next frame, where nothing changes: what it touches is not seen until it
; is drawn.
.proc apply_pages
.a8
.i16
    ; The turn first, with the new pages already chosen and before the rows
    ; are rewritten: see `turn_check` and `turn_restore`.
    jsr turn_check
    ; The pointer to the pages is rebuilt here and not inherited from
    ; `pick_pages`: a whole frame may have passed between the two.
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_PTR_PAGES, x
    sta page_ptr
    sep #$20
.a8
    lda f:map_table + M_PTR_PAGES + 2, x
    sta page_ptr + 2
    jsl f:parallel_gone         ; whose page went: it will start over
    stz pair_n                  ; the list of parallels is rebuilt from scratch,
    jsl f:compar_owe + FAST     ; and its pure ones run on the next frame
    stz rp_ev
    stz rp_ev + 1
each_event:
    rep #$20
.a16
    lda rp_ev
    cmp ev_total
    bcc :+
    jmp end16                   ; far for a short branch
:
    tax
    sep #$20
.a8
    lda ev_flags, x
    and #FLAG_ERASED
    beq alive
    ; `EraseEvent` took it out: no page, not drawn, not blocking, and its
    ; move route stops. It is looked at **before** the page the pick noted,
    ; which is none for the events with nothing but a static graphic —the
    ; pick skips them—: they are the ones that only this hides. It is not
    ; one of the parallels either, so the list is rebuilt without it.
    jsl f:page_hidden           ; C=1: hidden by a refresh before, and not
    bcs :+                      ; shown since: its row is not looked for again
    lda rp_ev
    jsr hide_npc
:   lda rp_ev
    jsr event_slot
    cpx #$FFFF
    beq :+
    jsl f:remove_page_from_slot
:   jmp next
alive:
    rep #$20
.a16
    lda rp_ev
    asl a
    tax
    lda pick_by_ev, x
    cmp #$FFFF
    bne :+
    jmp next                    ; no routes of its own: nothing to look at
:
    cmp #$FFFE
    bne :+
    jmp no_active16             ; with routes, and no qualifying page
:
    cmp #$FFFD
    bne :+
    jmp hide16                  ; with a page graphic, and none: it is hidden
:
    sta page_ofs
    sep #$20
.a8
    jsr read_page
    ; If the winner is parallel, the event goes into the list that
    ; `parallel_tick` runs. It is built here and not every frame because
    ; which page is active only changes on a refresh, and walking the hundred
    ; and twenty events every frame is exactly what this refresh exists to
    ; avoid.
    lda pg_trigger
    cmp #TRIGGER_PARALLEL
    bne not_parallel
    lda pg_code
    ora pg_code + 1
    ora pg_code + 2
    beq not_parallel            ; did not compile: nothing to run
    jsr record_parallel
not_parallel:
    lda pg_flags
    and #$60
    bne with_route_or_graphic
    jmp next                    ; autostart only: the note is for something else
with_route_or_graphic:
    jsl f:page_applied          ; C=1 if it is the page it already had
    bcs same_page
    jsr page_graphic            ; what the page draws, to the NPC's row
same_page:
    lda rp_ev
    jsr event_slot              ; X = its slot, or $FFFF
    lda pg_flags
    and #$01
    beq no_route
    cpx #$FFFF
    beq fresh
    rep #$20
.a16
    lda route_ev + 20, x
    cmp page_ofs
    sep #$20
.a8
    bne :+
    jmp next                    ; the same page as before: it goes on where it was
:
    jsl f:page_pose_into_slot   ; while +20 still names the old page
    jsl f:route_keep_note       ; and whether its route's place carries over
    bra load
fresh:
    lda rp_ev
    jsr turn_per_route
    jsl f:walk_may_take + FAST  ; no carry: one that walks by a type, and few
    bcc no_room                 ; left for the forced routes
    jsr free_slot
    cpx #$FFFF
    bne :+
no_room:
    jmp next                    ; no room: it stays still
:
    jsr take_slot
load:
    phx
    lda rp_ev
    jsr turn_per_route          ; with a route, the route decides where it faces
    plx
    jsr load_page_into_slot
    jsl f:route_keep_apply      ; the place `route_keep_note` kept, if any
    jmp next
no_route:
    cpx #$FFFF
    bne :+
    jmp next
:
    jsl f:page_pose_into_slot   ; while +20 still names the old page
    jsl f:page_stands
    jsl f:remove_page_from_slot
    jmp next
.a16
hide16:
    sep #$20
.a8
    jsl f:page_hidden           ; as for the erased ones, above
    bcs :+
    lda rp_ev
    jsr hide_npc
:   jmp next
.a16
no_active16:
    sep #$20
.a8
    lda rp_ev
    jsr event_slot
    cpx #$FFFF
    bne :+
    jmp next
:
    jsl f:remove_page_from_slot
next:
    rep #$20
.a16
    inc rp_ev
    sep #$20
.a8
    jmp each_event
.a16
end16:
    sep #$20
.a8
    rts
.endproc

; What in `Game_Map::Update` runs **before** the player: the pending refresh
; and `UpdateMapEvents` —`game_map.cpp:1259` and `:1274`, against the
; `game_player->Update()` at `:1288`—.
;
; It is split from `events_tick` precisely for that: the foreground falls on
; the other side of the hero, and that way what a step queues is handled in
; the same frame. See the main loop. And once more on every way into a map,
; in the black, before it shows: see `black_pass` in enter_map.s.
.proc map_events
.a8
.i16
    ; The pending refresh, before everything: it is when `Game_Map::Update`
    ; looks at `GetNeedRefresh`.
    jsr refresh_owed
    ; The parallel common events, which in `Game_Map::Update` go before the
    ; map's events —`UpdateCommonEvents`, then `UpdateMapEvents`—.
    jsl f:compar_tick + FAST
.if ::COMPAR_N <> 0
    ; And what they wrote, refreshed before the map's events look at their
    ; pages: each interpreter's `Update` ends with `if
    ; (Game_Map::GetNeedRefresh()) Game_Map::Refresh();`, a parallel common
    ; event's too. Until 2026-12-15 it waited for the next frame, and an
    ; autostart page a parallel common event had just activated started a
    ; frame late: the test game's vespers, map 147, its Echo.
    ; Only on a frame one of them ran —`compar_saved`, which `compar_tick`
    ; clears and the first that runs sets—, so the frames where none did pay
    ; a load and a branch.
    lda f:compar_saved
    beq no_common
    jsr refresh_owed
no_common:
.endif
    ; `Game_Event::CheckEventAutostart`, which hangs off
    ; `Game_Event::UpdateNextMovementAction` —`game_event.cpp:409`— and that is
    ; why it runs in here: every event with an active autostart page is left
    ; waiting, once per frame and **before** the interpreter. Marking it later
    ; —when a page ends— moved the ones that get activated in the middle of
    ; another one a frame earlier.
    ;
    ; `auto_n` is there so the loop over a hundred and twenty does not run
    ; when there are none, which is almost always: running it anyway lost the
    ; frame right where something expensive landed, like the `snes-pan` tint.
    lda auto_n
    beq no_auto
    jsr wait_autostart
no_auto:
    ; The parallels, which are the other half of `UpdateMapEvents`
    ; —`game_event.cpp:590`—: they run before the hero, before the message and
    ; before the foreground. That is, a parallel event keeps running with a
    ; text box open and with another page in progress, which is exactly what
    ; it exists for.
    jsr parallel_tick
    ; And what they wrote, refreshed now if one of them sent an event on a
    ; route: see `parallel_sent`. Otherwise at the start of the next frame.
    jsl f:parallel_sent
    bcc sent_nobody
    jmp refresh_owed
sent_nobody:
    rts
.endproc

; The refresh owed, if any: `Game_Map::Refresh` when `GetNeedRefresh`. The
; variables' first: see `var_settle`. Twice a frame from `map_events`.
.proc refresh_owed
.a8
.i16
    jsl f:var_settle
    lda refresh
    ora refresh_frame           ; or one from inside the command loop, which
    beq no_refresh              ; did the short pass and left this one owed
    stz refresh
    stz refresh_frame
    stz common_none             ; what changed may be a common event's switch
    jsr page_routes             ; which also rebuilds each event's `FLAG_AUTO`:
                                ; the active page changed
.ifdef posed_groups
    jsl f:group_refresh         ; and the groups whose leader's page came or
.endif                          ; went: posed.s
no_refresh:
    rts
.endproc

; One frame of the foreground interpreter, from the main loop:
; `Game_Map::UpdateForegroundEvents` —`game_map.cpp:1310`— with the
; `UpdateMessage` at `:1297` stuck in front.
;
; This is where the fundamental change was: before, `enter_map` ran all the
; pages in one go, with the screen off, and came back with everything done.
; Time was collapsed —waits were skipped, and what happened before a teleport
; was never seen— and that is why none of it could be verified.
;
; A teleport is handled here and not inside the interpreter: calling
; `enter_map` from there would be recursion, and two maps pointing at each
; other would make it infinite. The jump cap stays for the same reason.
.proc events_tick
.a8
.i16
    stz msg_held                ; a box closed on an earlier tick: see there
    ; An open choice overrides the message: the window is the same but A does
    ; not close it, it resolves it. And both go before the page's wait: one a
    ; parallel opened over it answers the pad at once. The wait counts all the
    ; same, under the box too, and the page goes on when both are over:
    ; `held`, below.
    lda pick_active
    beq no_choice
    jsr choice_tick
    beq held
no_choice:                      ; or it chose: the page goes on this same frame
    ; With a message on screen the page stays blocked, which is what
    ; `Game_Message` does. Everything else goes on: the hero's forced move
    ; route walks and the camera follows him, because in easyrpg's
    ; `game_player.cpp` `UpdateMoveRoute` runs **before** the
    ; `IsMessageActive` guard. In this game there are 186 pages where that
    ; happens, and the first one is on map 1.
    lda msg_open
    ora msg_state               ; also while it is being composed
    beq no_message
    ; The box holds the page while it is being typed, and its tail counts
    ; from when it is done: see message_pace.s.
    lda msg_state
    bne held
    ; The `\|` pause, if the box has one, from when the box is typed: RPG_RT
    ; reads the tail after the box's last letter. Until 2026-10-20 it was
    ; counted from when the page asked for the message, since the window
    ; appeared whole in nine to nineteen frames and a pause of 61 outlasted
    ; them; a typed box takes as long as its letters.
    ; **A does not skip it**: in `Window_Message::Update` the
    ; `if (wait_count > 0)` goes before `WaitForInput()`, so while the pause
    ; runs the button is not looked at. That is why it goes at the very top
    ; and not after the edge.
    rep #$20
.a16
    lda f:FAR_MSG_PAUSE
    beq no_pause
    dec a
    sta f:FAR_MSG_PAUSE
    sep #$20
.a8
    bra held
.a16
no_pause:
    sep #$20
.a8
    lda f:FAR_MSG_AUTO
    beq wait_button
    ; The `\^`: the box closes by itself, without anyone pressing anything.
    ; The composer is turned off too, and it is not theoretical: a box with
    ; `\^` and no pause closes before it finishes composing, and without this
    ; `flush_video` would turn on the window of a message already closed.
    lda #0
    sta f:FAR_MSG_AUTO
    stz msg_state
    stz msg_upload
    stz msg_open
    bra continues
wait_button:
    lda msg_open
    beq held             ; has not finished composing yet
    lda pad_a
    beq held             ; nobody pressed: the message stays
    lda pad_a_prev
    bne held             ; it was already held: not an edge
    stz msg_open                ; and with that `flush_video` turns off the HDMA: closing
                                ; the window does not write a single byte of VRAM
    ; And the edge is consumed, like B's in the choice. If the message was a
    ; parallel's there is no page to go on, so this same frame falls into
    ; `try_action` with A still "just pressed" and talked to whatever event
    ; the hero had in front of him. In RM2k the message stays active some eight
    ; more frames, while the close animates (easyrpg
    ; `window_message.cpp:379-403`), and with a message active the hero does
    ; not look for events (`game_player.cpp:297`). It was enforced by A
    ; Blurred Line's `test_the_a_that_closes_the_message_does_not_talk_to_
    ; the_one_in_front` until 2026-11-30, when it left with the stones' map;
    ; no test covers it today.
    lda pad_a
    sta pad_a_prev
continues:
    ; And the page goes on **in this same frame**, falling into the usual
    ; `jsr run_code`. Closing here and resuming the next frame would cost
    ; a frame to every page that closes a message. And a box it opens before
    ; the frame ends takes the window still up, as RM2k's: see `msg_held`.
    inc msg_held
no_message:
    lda ev_waiting
    ora ev_waiting + 1
    beq no_wait
held:
    ; The page does not go on this frame, and its wait counts, with a box up or
    ; without one. RPG_RT counts it under a parallel's message, choice or number
    ; —asked under Wine, with the runtime of 2000 and that of 2015—, though
    ; easyrpg's `Game_Interpreter::Update` leaves with a message pending before
    ; it looks at `wait_time`. Until 2026-12-19 the wait went first, and a
    ; message was deaf until it ran out; a choice and a number, which answered
    ; since 2026-12-17, stopped it.
    rep #$20
.a16
    lda ev_waiting
    beq :+
    dec a
    sta ev_waiting
:   sep #$20
.a8
    rts
no_wait:
    lda ev_active
    bne running
    ; No page half run: take the one of the first event that is waiting.
    lda waiting_n
    bne has_waiting
    ; Or else an automatic common event whose switch is on: see
    ; `common_start`.
    jsl f:common_start + FAST
    bne running

    ; Nothing running and nothing waiting: the player has control, so the
    ; chain of teleports is over and the budget is replenished.
    ;
    ; Before, only `enter_map` replenished it, and by then the only thing
    ; calling it was a **door**: a `Teleport` command loads the map through
    ; `enter_map_no_events`, which does not touch it. So eight teleports
    ; spent the budget for the whole game and from the ninth on the
    ; `beq nothing` below dropped them **silently**. The whole opening is
    ; chained teleports and has almost no doors: by the time map 4's
    ; dispatcher wanted to send the player to Talan's pad there were none
    ; left, the jump was lost, and since its page is autostart and its switch
    ; stays on it started again by itself forever. taro saw it on 2026-09-07
    ; as an empty map there was no way out of, with the music fading out and
    ; starting again in a loop; the RAM dump said `map_current` = 4 with event
    ; 1 running.
    lda #JUMPS_MAX
    sta jumps_left

    ; The queue is empty, so the edge on A is for talking. In RM2k it is the
    ; same button that closes a message and that confirms, and the order
    ; matters: with a message open the player is not updated —above, it exits
    ; through `held`— so he cannot talk to anyone while reading.
    ;
    ; And only with the hero standing still: `CheckActionEvent` hangs off the
    ; `if (IsStopping())` in `Game_Player::UpdateNextMovementAction`.
    lda pad_a
    beq nothing_here
    lda pad_a_prev
    bne nothing_here            ; it was already held: not an edge
    lda step_left
    bne nothing_here            ; no talking in the middle of a step
    ; The hero's forced move route is checked inside: see `try_action`.
    jsr try_action
    ; It marked an event: it starts this same frame.
    bne has_waiting
nothing_here:
    rts                         ; `nothing`, which the branches above no
                                ; longer reach since the common events
has_waiting:
    jsr start_waiting
    beq nothing                 ; none had a page to run with

running:
    ; The `while (!interp.IsRunning())` of `Game_Map::UpdateForegroundEvents`:
    ; if the page ends, the next one waiting starts **in this same frame** and
    ; not the next one. Chaining them to the next frame added one frame of
    ; difference per page, and a cutscene is dozens.
    lda #STARTS_MAX
    sta boots
follow_running:
    jsr run_code
    ; If the page ended and it was the turning event's, it goes back to its
    ; pose: the `UpdateFacing` of `OnFinishForegroundEvent`.
    lda ev_active
    bne no_end_turn
    ; And the face goes with it: `OnFinishStackFrame`. See `face_forget`.
    jsl f:face_forget
    lda f:TURN_EV
    cmp ev_running
    bne no_end_turn
    jsr turn_undo
no_end_turn:
    ; The pending refresh, **on leaving the interpreter**: it is the
    ; `if (Game_Map::GetNeedRefresh()) Game_Map::Refresh();` at the end of
    ; `Game_Interpreter::Update`, and RM2k's idiom depends on it working. A
    ; page that turns on the switch that deactivates it stops being the active
    ; one before deciding what runs next; without this, on ending it still
    ; looked autostart and started again in the same frame, over and over
    ; until the `STARTS_MAX` budget ran out.
    ;
    ; EasyRPG also refreshes **before each command**, at the top of the loop.
    ; Here it is not needed and it is expensive: none of the existing opcodes
    ; reads which page of an event is active —the only one that reads it is
    ; `start_waiting`, which runs right below here—. Doing it per
    ; command, the opening cutscene lost five frames: its pages turn on
    ; switches by the heap. The day an opcode appears that does read it, this
    ; goes back into the loop.
    jsl f:var_settle
    lda refresh
    beq no_refresh_here
    stz refresh
    stz common_none             ; `common`, below, looks again
    lda #1
    sta refresh_frame           ; the full one, at the start of the next frame
    jsr pick_autostart
no_refresh_here:
    lda jump_has
    bne was_jump
    lda ev_active
    bne nothing                 ; still running: the frame is over
    dec boots
    beq nothing                 ; the frame's budget ran out
    lda waiting_n
    beq common
    jsr start_waiting
    bne follow_running
    rts
common:
    ; With the map's queue empty, an automatic common event: on this same
    ; frame too, which is easyrpg's loop pushing it again.
    jsl f:common_start + FAST
    bne follow_running
    rts
was_jump:
    stz jump_has
    rep #$20
.a16
    lda jump_x
    sta entry_x
    lda jump_y
    sta entry_y
    sep #$20
.a8
    ; Nothing is loaded from here: the fade is requested and the map is loaded
    ; inside it, on the first black frame. See `fade_tick`. What does get
    ; decided here is **which** of the two cases it is, because `map_current`
    ; will have changed by the time it is due.
    ;
    ; A jump **to the same map** reloads nothing: it only moves the hero. It is
    ; the `map_changed = (GetMapId() != teleport_target.GetMapId())` of
    ; `Game_Player::PerformTeleport`. Reloading it queued the autostart events
    ; again, and with that the opening cutscene —which jumps twice inside map
    ; 1— restarted by itself forever. Fading, on the other hand, fades all
    ; the same: in RM2k the `TeleportParams` always goes out with
    ; `erase_screen = true`, wherever the jump points.
    ; The map index is sixteen bits —see `map_current`— and this goes through
    ; X and not A precisely for that: X is already sixteen, so copying and
    ; comparing does not cost the `rep`/`sep` it would through the
    ; accumulator. And it is not a matter of elegance: with the four extra
    ; bytes, the `beq nothing` in `events_tick` went past the 128 a relative
    ; branch reaches.
    ldx jump_map
    stx fade_map
    cpx map_current
    bne other_map
    lda #FADE_SAME              ; a jump to the same map reloads nothing
    bra request_fade
other_map:
    ; The jump budget is spent **here and not before**, that is, only when the
    ; map changes: a jump to the same map does not touch it.
    ;
    ; Charging it to jumps to the same map —which is what it did— drained the
    ; budget without ever replenishing it, because a jump to the same map does
    ; not call `enter_map`, which is what replenishes it. Talan's scene jumps
    ; three times inside map 3 and the opening twice inside map 1: after eight,
    ; **every teleport was silently dropped**. taro saw it as doors that open
    ; and lead nowhere, and as something that "sometimes happens and sometimes
    ; doesn't": it depended on how many jumps the game had taken.
    ;
    ; And it is checked before decrementing, not after: with `dec` on zero the
    ; byte wrapped to 255 and the cap failed **only once** and then let two
    ; hundred and fifty-five more through.
    lda jumps_left
    bne has_budget
    lda #PANIC_JUMPS
    jmp enter_panic             ; and there is no coming back from there
has_budget:
    dec jumps_left
    lda #FADE_JUMP
request_fade:
    jsr start_fade
    ; The page that asked for the jump keeps running on the other side: its
    ; code is in the ROM and the cursor was saved. The new map's pages are
    ; queued only when this one ends.
nothing:
    rts
.endproc

; The half of `events_tick` that handles a pending jump, for the main loop:
; the `Teleport` of a parallel with the foreground idle. With a global name
; because `boot.s` comes earlier in the assembly, and `ca65` does not
; resolve `events_tick::was_jump` forward.
events_handle_jump = events_tick::was_jump

; --- the parallel interpreters ----------------------------------------------
; `Game_Map::UpdateMapEvents`: each event with a parallel page has **its own
; interpreter** and runs every frame, apart from the foreground one, with a
; message open and with another page in progress. When its page ends, the
; next frame starts it again: RPG_RT does the `Push` before each `Update` if
; the interpreter is not running, so a page that runs out in one frame
; restarts forever. It is what makes the four cars of Lashe City go, whose
; whole page is a `MoveEvent`.
;
; They run with the **same** globals as the foreground —`code_ptr`, `ev_cur`,
; `ev_waiting`, `ev_active`, `ev_running`, and the call stack's depth— so
; that context is saved on the stack and given back at the end. Thirteen
; bytes, and how much stack is
; left below is measured by `abl/tests/rpgmaker/test_stack.py` in the-advocate-ports: this path is
; one of the ones it runs.
;
; The state of each one goes in bank 1 RAM and **indexed by event**, not by
; slot, and records which page it belongs to: if the active page changes,
; RM2k rebuilds the interpreter (`Game_Event::Setup`), so it starts from
; zero, the same page too when it comes back: see `parallel_gone`. Without that, a refresh in the middle of a wait left it halfway
; running another page's code.
.proc clear_parallel
.a8
.i16
    stz pair_n
    rep #$20
.a16
    lda #FAR_PAIR_STATE
    sta WMADDL                  ; the two low bytes of the address
    sep #$20
.a8
    stz WMADDH
    ldx #(EV_MAX * PAIR_BYTES)
erase:
    stz WMDATA                  ; the port auto-increments
    dex
    bne erase
    jsl f:pick_drop             ; and the choice one of them had open
    rts
.endproc

; The bank window pointed at the list entry A carries. It is the same
; arithmetic for writing it and for reading it, and it was copied on both
; sides.
.proc pair_list_point
.a8
.i16
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a                       ; times PAIR_LIST_BYTES
    clc
    adc #FAR_PAIR_LIST
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    rts
.endproc

; Notes event `rp_ev` in the map's list of parallels, with the page that just
; won: it enters with that page's `pg_*` and with `page_ofs` at its offset,
; which is how `apply_pages` has it read.
.proc record_parallel
.a8
.i16
    lda pair_n
    cmp #PARALLEL_MAX
    bcc has_place
    rts                         ; the converter cuts off before this happens
has_place:
    jsr pair_list_point
    lda rp_ev
    sta WMDATA
    lda pg_code
    sta WMDATA
    lda pg_code + 1
    sta WMDATA
    lda pg_code + 2
    sta WMDATA
    lda page_ofs
    sta WMDATA
    lda page_ofs + 1
    sta WMDATA
    ; +6: nonzero if it is pure —bit 7 of its trigger—, and then it runs
    ; only on the frames after what it reads changes: see `parallel_tick`.
    ldy page_ofs
    iny
    iny
    iny
    lda [page_ptr], y
    and #$80
    sta WMDATA
    inc pair_n
    rts
.endproc

; One frame of each event with a parallel page.
.proc parallel_tick
.a8
.i16
    lda pair_n
    bne has
    rts
has:
    rep #$20
.a16
    lda ev_cur
    pha
    lda ev_waiting
    pha
    lda ev_running
    pha
    lda code_ptr
    pha
    sep #$20
.a8
    lda code_ptr + 2
    pha
    lda ev_active
    pha
    ; And the call stack's depth, which is the foreground's: at zero while
    ; the parallels run, so that their `OP_DONE` ends their page and does
    ; not return into a frame of the foreground's. A parallel pastes what it
    ; calls, so none of them pushes, and zero holds for all of them. See
    ; common_events.s.
    lda f:call_depth
    pha
    lda #0
    sta f:call_depth

    stz pair_i
loop:
    ; First the ones that are resolved without an interpreter:
    ; `parallel_cell`, in bank 1, runs straight through the ones that start
    ; with `OP_CELL_TEST` and go no further, and stops at the first one that
    ; is not like that. With carry at 1 it stopped at one whose condition was
    ; met: it goes on from Y, with its interpreter.
    jsl f:parallel_cell + FAST      ; see MEMSEL
    bcc slow
    jsr one_parallel_continue
    bra next
slow:
    lda pair_i
    cmp pair_n
    bcs all_ready
    ; The list entry, with long indexed addressing and not through the WMADD
    ; window: pointing the port cost more than reading, and this runs for each
    ; parallel on every frame —forty-one on each lap of the race—.
    rep #$20
.a16
    lda pair_i
    and #$00FF
    asl a
    asl a
    asl a                       ; times PAIR_LIST_BYTES
    tax
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 1, x
    sta code_ptr                ; its page, already resolved by the refresh:
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 4, x
    sta page_ofs                ; straight to the interpreter's cursor, which is
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 0, x
    and #$00FF                  ; all `one_parallel` was going to do with it
    asl a
    asl a
    asl a                       ; times PAIR_BYTES: where its state lands
    sta pair_dir
    sep #$20
.a8
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 0, x
    sta pair_ev                 ; which event it belongs to
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 3, x
    sta code_ptr + 2
    ; A pure one runs only when what it reads may have changed: see
    ; `pure_due`.
    jsl f:pure_due
    bcc next
    jsr one_parallel
    lda #0
    sta f:pure_running
next:
    inc pair_i
    lda pair_i
    cmp pair_n
    bcc loop
all_ready:

    ; Outside the loop there is no parallel, and that is what `op_message`
    ; looks at to know whether the message it opens is a parallel's or the
    ; foreground's.
    lda #$FF
    sta pair_ev

    pla
    sta f:call_depth
    pla
    sta ev_active
    pla
    sta code_ptr + 2
    rep #$20
.a16
    pla
    sta code_ptr
    pla
    sta ev_running
    pla
    sta ev_waiting
    pla
    sta ev_cur
    sep #$20
.a8
    rts
.endproc

; One frame of event `pair_ev`, with `code_ptr`, `page_ofs` and `pair_dir` —where
; its state lands— already set by the loop from the list of parallels.
;
; Here the page is **not** chosen again nor read from the cartridge. That was
; what cost the frame in the Lazer Teeth HQ —eleven parallels, and the tenth
; went over— and it could not give a different answer: the list and what it
; carries are rebuilt by `apply_pages`, which is `Game_Map::Refresh`,
; that is, the only moment the active page changes. Nor is there any need to
; ask whether the page is parallel and whether it compiled: if it were not,
; the event would not be on the list.
.proc one_parallel
.a8
.i16
    ; With a message on screen a parallel keeps running —that is what it
    ; exists for—, **unless the message is its own**: the guard in
    ; `Game_Interpreter::Update` is `IsMessageActive() && _state.show_message`
    ; (easyrpg `game_interpreter.cpp:434-441`). Without this, the parallel of
    ; the guard in the `Lazer Teeth HQ` turned on its two switches and set off
    ; walking a tick after asking for its own message.
    ;
    ; Its state is neither read nor saved: this frame does not touch it. The
    ; event's step does happen, because `Game_Event::Update` calls
    ; `Game_Character::Update()` whatever happens with the interpreter.
    lda msg_open
    ora msg_state               ; also while it is being composed
    ora pick_active
    beq not_mine
    lda msg_owner
    cmp pair_ev
    bne not_mine
    jmp give_step               ; `beq` does not reach: the body is in between
not_mine:
    ; Its state, at `FAR_PAIR_STATE` + `pair_dir`, with long indexed
    ; addressing: like the list, and for the same reason. Only what is needed
    ; is read and written: with a wait in progress the wait changes and
    ; nothing else.
    rep #$20
.a16
    ldx pair_dir
    lda f:FAR_LENGTH + FAR_PAIR_STATE + 5, x
    cmp page_ofs                ; which page this state belonged to
    bne other_page
    ; The wait, same as the foreground's.
    lda f:FAR_LENGTH + FAR_PAIR_STATE + 2, x
    bne waiting
    sep #$20
.a8
    lda f:FAR_LENGTH + FAR_PAIR_STATE + 4, x
    beq begin                   ; it was not running
    sta ev_active               ; it was: it goes on where it left off
    rep #$20
.a16
    stz ev_waiting
    lda f:FAR_LENGTH + FAR_PAIR_STATE + 0, x
    sta ev_cur
    sep #$20
.a8
    bra running
.a16
waiting:
    dec a
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 2, x
    sep #$20
.a8
    ; And whether it is running, which is what its step looks at: a route of
    ; its own does not read new commands with the page in progress
    ; (`ev_route_frame`).
    lda f:FAR_LENGTH + FAR_PAIR_STATE + 4, x
    sta ev_active
    jmp give_step               ; this frame goes by waiting
.a16
other_page:
    ; Another page, or the same one back: another interpreter, and its number
    ; is noted down. RM2k
    ; rebuilds it in `Game_Event::Setup`, so it starts from zero. The wait and
    ; whether it was running are written now, as zero, and not when saving:
    ; the shortcut below does not save.
    lda page_ofs
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 5, x
    lda #0
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 2, x
    sep #$20
.a8
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 4, x
begin:
    ; It was not running: the page starts over. It is the `Push` RPG_RT does
    ; before each `Update`, and that is why it does not restart when it ends
    ; but on the next frame.
    ;
    ; **The `OP_CELL_TEST` shortcut.** A page that starts with it —those of
    ; the race cars, the lights on map 11— almost always fails the condition
    ; and ends right there: its condition is evaluated here, without going
    ; through `run_code`, and if what follows is the `OP_DONE` the page
    ; is over and its state is already as it has to stay —no wait and not
    ; running—, so it is not saved. It is exactly the interpreter's first
    ; round and its second; if what follows is something else, the
    ; interpreter goes on from there. It is almost two lines of the frame's
    ; 262 per page: see tasks/race-2-at-60-frames.md.
    lda [code_ptr]              ; the first opcode
    cmp #OP_CELL_TEST
    bne from_zero
    ldy #1
    jsl f:cell_test + FAST        ; see MEMSEL
    lda [code_ptr], y
    bne follow                  ; it is not the OP_DONE
    stz ev_active               ; what `op_done` would do
    jmp give_step
from_zero:
    ldy #0
::one_parallel_continue:
follow:
    rep #$20
.a16
    sty ev_cur
    stz ev_waiting
    sep #$20
.a8
    lda #1
    sta ev_active
running:
    rep #$20
.a16
    lda pair_ev
    and #$00FF
    sta ev_running              ; whose page it is, for a MoveEvent of its own
    sep #$20
.a8
    jsr run_code
    rep #$20
.a16
    ldx pair_dir
    lda ev_cur
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 0, x
    lda ev_waiting
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 2, x
    sep #$20
.a8
    lda ev_active
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 4, x

give_step:
    ; And the step of **this** event, right here and not at the end of the
    ; round. `Game_Event::Update` runs the parallel interpreter and right after
    ; calls `Game_Character::Update()` —easyrpg, `game_event.cpp:580`—, and
    ; `UpdateMapEvents` does that event by event. It is not the same as running
    ; all the interpreters and then moving everyone: it shows when a parallel
    ; page forces a move route on **another** event. In Lashe City `Car4`
    ; overwrites `Car2`'s route every frame —both point at RM2k id 3, which
    ; there is `Car2`— and with all the steps at the end the overwrite wins and
    ; `Car2` never walks. taro saw it, and in EasyRPG and in the original RPG
    ; Maker the four cars move.
    ;
    ; The slot comes from the mark `slot_record` leaves, and not from
    ; looking it up with `event_slot`: the lookup walked every used slot
    ; for each parallel on every frame, and in the race, with five cars moving
    ; and forty parallels, it was thirty lines of the frame's 262.
    ldx pair_dir
    lda f:FAR_LENGTH + FAR_PAIR_STATE + PAIR_SLOT, x
    beq no_slot
    dec a
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times ROUTE_EV_STRIDE
    tax
    sep #$20
.a8
    jsr slot_frame
    lda route_ev + 18, x
    ora #$40                    ; it already took its step: `move_events` skips it
    sta route_ev + 18, x
no_slot:
    rts
.endproc

; The move route slot of the event whose index comes in A: X, or $FFFF if it
; has none.
; What the active page of an event that changes graphic draws, copied to its
; NPC row: the tile, the attributes —palette and its layer's priority—, the
; pose and which way it faces, whether it is visible, and its tile's
; passability bits. And the draw key with the page's layer, which can change
; —the elevator on map 2 moves from the hero's layer to the one below when it
; opens—, so the row is re-sorted like that of an event that walks. It is
; `SetupFromPage` for the graphic, and it is what opens this game's doors:
; the page with the rubble tile appears where there was nothing before.
; Enters with the active page's `pg_*` and the event in `rp_ev`.
.proc page_graphic
.a8
.i16
    ; Bit 5 says the row follows the page, and it means two things depending
    ; on the row:
    ;
    ; * **if it does not walk**, everything comes from the active page: the
    ;   tile, the palette, the pose and whether it is visible. It is what opens
    ;   this game's doors.
    ; * **if it walks**, all of that except the tile and the palette, which
    ;   point at its slot of twelve poses, and overwriting them would leave it
    ;   still.
    ;
    ; The distinction exists because an event can walk **and** appear with
    ; the page, and before 2026-09-08 the converter had to choose: it chose
    ; walking, and then the row —which is born hidden when no page qualifies
    ; on loading the map— never appeared. taro found it with the `Bum` and the
    ; `Mechanic` of Lashe City; RM2k draws them and the ROM does not, 245 and
    ; 191 pixels.
    ;
    ; It is not a new bit because there is none left in +13: with a route of
    ; its own the five low ones are the route's flags. And it is not needed,
    ; because **the row already says it**: +9 holds NPC_STILL or the bank of
    ; its poses.
    lda pg_flags
    and #$20
    bne has_any
    rts                         ; its row does not follow the page
has_any:
    lda rp_ev
    jsr event_npc
    cpy #$FFFF
    bne has_row
    rts                         ; no row: nothing to draw
has_row:
    sty npc_row
    lda pg_pose
    bmi with_graphic
    lda #0                      ; the page draws nothing: hidden
    sta npc_buf + 14, y
    lda #$FF
    sta npc_buf + 15, y
    rts
with_graphic:
    and #$0F
    pha                         ; the page's pose
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:pose_dir, x
    sta npc_buf + 10, y
    ; The tile and the palette only if the row does not walk. If it walks,
    ; they point at its slot of twelve poses and overwriting them would leave
    ; it still; the pose above does go, as it is the one the page declares and
    ; the one the refresh uploads from the bank. And so does the page's
    ; graphic, with its palette: see `walker_graphic`.
    lda npc_buf + 9, y
    cmp #NPC_STILL
    bne walks
    pla
    sta npc_buf + 12, y         ; the pose in VRAM is this one
    lda pg_tile
    jsl f:cache_was_note + FAST ; the look it had, while the new one goes up
    sta npc_buf + 6, y
    lda pg_attr
    sta npc_buf + 7, y
    bra no_touch_tile
walks:
    jsl f:row_steps             ; whether its page steps in place
    ; Not into +12: for a row that walks it is the shadow of the pose its slot
    ; holds, and `walker_graphic` keeps it if the page's graphic is the one
    ; already there.
    pla
    phy
    jsr walker_graphic
    ply
    ; And the priority of the page's layer, which a still row takes with its
    ; attributes from `pg_attr` and a walking one, which keeps its own, did
    ; not: Jake, on Desert Nightmare's map 19, is above the hero on the
    ; pages where he leans over the pool table and on the hero's layer on
    ; the one where he stands by it, and stayed in front of the table's
    ; edge, which the ChipSet's layer above draws over him.
    lda pg_layer
    cmp #LAYER_ABOVE            ; C: above the hero
    lda npc_buf + 7, y
    and #$CF                    ; vhoopppN without its priority
    bcs above
    ora #NPC_PRIORITY
    bra priority_set
above:
    ora #NPC_PRIORITY_ABOVE
priority_set:
    sta npc_buf + 7, y
no_touch_tile:
    ; Drawn, at the page's transparency: 0, or 3 if it is translucent —bit 6
    ; of its pose—, which is +14's 1 or 7: see `ev_transparency`.
    lda #1
    bit pg_pose
    bvc opaque
    lda #(1 + 2 * 3)
opaque:
    sta npc_buf + 14, y
    lda pg_pass
    sta npc_buf + 15, y
    cmp #$FF
    beq :+
    lda npc_buf + 8, y          ; it imposes: `pass_with_event` has to look
    jsl f:pass_note             ; at its event, see `pass_has`
:
    ; The key: the page's layer, with the row's Y.
    rep #$20
.a16
    lda npc_buf + 4, y
    and #$0FFF
    sta temp
    lda pg_layer
    and #$00FF
    xba
    asl a
    asl a
    asl a
    asl a
    ora temp
    sta npc_buf + 4, y
    sep #$20
.a8
    phy
    jsr turn_restore            ; if it is the turning one, it turns again
    ply
    jmp fit_npc
ready:
    rts
.endproc

; Whether row Y, which walks, steps in place with the page in `pg_*`: bit 7 of
; its +13, with the page's speed. It is the animation half of RM2k's
; `SetupFromPage`. Until 2026-12-19 the bit was the one the converter left,
; the page's the map loads with, and nothing here wrote it: on The Frozen
; World's map 9 a switch gives everyone a page that stands still, time stops,
; and they went on stepping.
;
; An event with a route's slot is stepped from there —bit 4 of `route_ev +
; 18`, see `page_pose_into_slot`—, and its row's bit stays at 0: the two would
; ask for two poses on the same frame. `release_slot` puts it back.
;
; One that stops goes to its page's column —the middle one, or its own if its
; graphic is fixed— and stays there. It is `walker_graphic`, right after, that
; uploads it; but a full queue would lose it, and once the bit is off nobody
; asks again. So the bit stays, with bit 5 and the column in 3 and 4, until
; `still_row` sees it up.
;
; In `FAR4`, like the rest of what bank 0 has no room for. A and X are lost.
.pushseg
.segment "FAR4"
.proc row_steps
.a8
.i16
    lda pg_flags
    and #$11
    cmp #$10
    bne stands                  ; it stands still, or walks a route of its own
    lda npc_buf + 8, y
    ldx #(ROUTE_EV_MAX - 1) * ROUTE_EV_STRIDE
seek:
    cmp route_ev, x
    beq off                     ; its slot steps it
    rep #$20
.a16
    pha
    txa
    sec
    sbc #ROUTE_EV_STRIDE
    tax
    pla
    sep #$20
.a8
    cpx #$8000
    bcc seek                    ; not below the first one yet
    lda pg_speed
    and #$07
    ora #$80
    bra write
stands:
    lda npc_buf + 13, y
    bpl ready                   ; it was not stepping
    lda pg_flags
    and #$01
    bne off                     ; its own route's slot takes over
    lda pg_pose
    and #$0F
column:
    cmp #3
    bcc has_column
    sbc #3                      ; carry was left at 1
    bra column
has_column:
    asl a
    asl a
    asl a
    ora #$A0                    ; stopping, on that column
    sta temp
    lda pg_speed                ; a forced route takes it from here
    and #$07
    ora temp
    bra write
off:
    lda npc_buf + 13, y
    and #$47
    sta npc_buf + 13, y
    rtl
write:
    sta temp
    lda npc_buf + 13, y
    and #$40                    ; whether it leads its twins is not the page's
    ora temp
    sta npc_buf + 13, y
ready:
    rtl
.endproc
.popseg

; The page's graphic, for row Y, which walks: its pose bank —the page's +30—
; and its palette —bits 4 to 6 of +31—, and the page's pose uploaded from
; there. The row carries one graphic's twelve poses, and until 2026-10-05 it
; kept the first page's for good: Boss Wick, on ABL's map 40, is the page
; that a switch gives to the event that until then was one of his girls, and
; came back from the vidcasts with her drawing. Nothing uploaded the page's
; pose either, so an event that walked kept the first page's facing until a
; route turned it.
;
; A page whose graphic has no pose bank here —$FF— keeps the row's: it is
; what the converter left, the one that cannot change.
;
; Comes with the page's pose in A. **What is in VRAM is forgotten only if
; the bank changes**: a refresh runs this for every row that walks, and
; Book of Three refreshes every frame —its common event 22 is parallel with
; no condition and turns switches on every time it runs—. Forgetting it
; every time queued the pose
; of each walker every frame, the queue stayed full, and the hero, the last
; to queue, never uploaded his: in Caer Dallben East, with five chickens, he
; walked with no walking animation and facing the way he came in.
.proc walker_graphic
.a8
.i16
    pha                         ; the page's pose
    lda npc_buf + 13, y
    bpl not_animated
    jsr still_touched           ; it uploads the page's pose: back to its column
not_animated:
    rep #$20
.a16
    lda page_ofs
    clc
    adc #30
    tay
    sep #$20
.a8
    lda [page_ptr], y           ; +30 its graphic's entry in `npc_poses`
    cmp #$FF
    beq same
    sta temp
    iny
    lda [page_ptr], y           ; +31 its palette, in bits 4 to 6
    lsr a
    lsr a
    lsr a
    and #$0E                    ; to bits 1 to 3, where vhoopppN has it
    sta temp + 1
    ldy npc_row
    jsl f:old_look_note         ; the colours it had, while the pose waits
    lda npc_buf + 7, y
    and #$F1
    ora temp + 1
    sta npc_buf + 7, y          ; the palette is in the attributes, not in VRAM
    lda temp
    cmp npc_buf + 9, y
    beq same                    ; the same bank: its slot's pose still holds
    sta npc_buf + 9, y
    lda #$FF
    sta npc_buf + 12, y         ; another bank: what is in VRAM is not known
same:
    ; With a move route slot, `move_events` uploads the pose that is due,
    ; facing wherever the route left it, this same frame or the next one.
    lda rp_ev
    jsr event_slot
    pla
    cpx #$FFFF
    bne ready
    ldy npc_row
    jmp upload_npc_pose
ready:
    rts
.endproc

; Hides the row of the event in A, if it has one: it is not drawn and its tile
; imposes nothing on the cell.
.proc hide_npc
.a8
.i16
    jsr event_npc
    cpy #$FFFF
    beq ready
    lda #0
    sta npc_buf + 14, y
    lda #$FF
    sta npc_buf + 15, y
ready:
    rts
.endproc

.proc event_slot
.a8
.i16
    sta other_ev
    ; From the highest one used downward, and not from zero upward: that way
    ; the stop is `X == 0`, which `tax` leaves in Z for free, and there is no
    ; need for a sixteen-bit limit in RAM —there is none—. An event has at
    ; most one slot —it is only given one when `event_slot` found none
    ; for it— so the order does not change the answer.
    lda route_ev_cap
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times ROUTE_EV_STRIDE
    tax
    sep #$20
.a8
seek:
    cpx #$0000
    beq no_has
    rep #$20
.a16
    txa
    sec
    sbc #ROUTE_EV_STRIDE
    tax
    sep #$20
.a8
    lda route_ev, x
    cmp other_ev
    bne seek
    rts                         ; X = its slot
no_has:
    ldx #$FFFF
    rts
.endproc

; Slot X, fresh, for the event in `rp_ev`, whose page, already read, has a
; route the caller loads. It goes at the page's speed. Keeps X.
.proc take_slot
.a8
.i16
    lda rp_ev
    sta route_ev + 0, x
    jsl f:slot_record + FAST
    stz route_ev + 6, x
    stz route_ev + 7, x
    stz route_ev + 4, x         ; no route yet: `page_into_slot` looks
    lda #ROUTE_EV_NO_FACE
    sta route_ev + 8, x
    stz route_ev + 12, x
    stz route_ev + 13, x
    lda #1
    sta route_ev + 10, x
    stz route_ev + 11, x
    stz route_ev + 22, x
    stz route_ev + 23, x
    lda pg_speed
    and #$07
    sta route_ev + 17, x
    jsl f:kept_flags
    rts
.endproc

; A walker in sight with no slot gets slot X, which `walk_rotate` chose:
; the event is in `rp_ev`, its page at `page_ofs`. See `walk_by_type.s`.
.proc walk_handover
.a8
.i16
    jsr release_slot
    jsr read_page               ; keeps X
    jsr take_slot
    phx
    lda rp_ev
    jsr turn_per_route          ; as when its page came: see `apply_pages`
    plx
    jmp load_page_into_slot
.endproc

; A free move route slot: X, or $FFFF if none is left.
.proc free_slot
.a8
.i16
    ldx #$0000
seek:
    lda route_ev, x
    cmp #ROUTE_EV_FREE
    beq ready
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
    ; None free: one whose move route ended gives it up, if there is one.
    ; No slot goes back to free until the next map: `walk_may_take` counts on
    ; it.
    jmp reclaim_slot
ready:
    ; The slot now has an owner, so the limit goes up if it ended up above the
    ; one there was. It is the only place a slot is taken through: both —the
    ; page's own route and the forced one— ask here.
    rep #$20
.a16
    txa
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a                       ; from bytes to slot number
    inc a
    sep #$20
.a8
    cmp route_ev_cap
    bcc already_was
    sta route_ev_cap
already_was:
    rts
.endproc

; `free_slot` with no free slot: the first one whose move route ended —no
; commands left, no step, wait or jump, no route of its own; `route_busy`—
; stops being its event's, and is handed out. X, or $FFFF if every one is
; moving. Keeps Y and `temp`, which both callers carry across.
;
; Within a map a slot used to be its event's until the next map, and that
; capped a map at twelve events moved by routes: ABL's farm (127) has its
; whole celebration jumping on the spot, sixteen of them, a few at a time.
; Now the cap is twelve moving **at once**. Every map within the old cap
; never gets here.
;
; And if every one is moving, the one that gives it up walks by its page's
; type —at random, back and forth—, and stands on its cell until
; `walk_rotate` finds it another: a story does not wait for a bat, and it does
; for a chest. `walk_may_take` leaves the walkers eight, but the ended slot of a
; forced route, which `walk_ended` hands to a walker, may be one of the other
; four: The Longing Ribbon's cave, map 31, has fourteen bats, and each time
; Sara's steps behind the hero ended one of them took her slot, until they had
; the twelve. The chest that falls when she pulls at the rocks stayed on the
; wall, out of reach.
;
; What the event loses with the slot is what RM2k keeps after a move route:
; its speed and frequency go back to its page's. Which way it faces it keeps,
; written to its row's +10, which is where a new slot reads it from; and
; whether it goes through walls or has its animation stopped, in `ev_flags`.
; See divergences/finished-routes-give-up-their-slot.md in the book.
.proc reclaim_slot
.a8
.i16
    ldx #$0000
seek:
    jsr route_busy
    beq release_slot            ; `route_busy` loads A last: its Z is A's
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
    jsl f:walk_yields
    cpx #$FFFF
    bne plants
    rts                         ; no room: the limit is not touched
plants:
    ; Its step ends at once, on the cell it was going to, and it stands there as
    ; it faces: the last its slot does for it is its row. And a page that steps
    ; in place goes on by its row: `release_slot` asks for one that walks no
    ; route, and it no longer does.
    phy
    rep #$20
.a16
    lda temp
    pha
    lda cell_x
    pha
    lda cell_y
    pha
    stz route_ev + 22, x        ; the pixels left
    sep #$20
.a8
    stz route_ev + 7, x
    stz route_ev + 13, x        ; nor jump
    lda route_ev + 12, x
    bit #ROUTE_FIXED_GRAPHIC
    bne drawn                   ; the column is its page's
    lda #1
    sta route_ev + 10, x        ; the middle one
    stz route_ev + 11, x
drawn:
    phx
    jsr refresh_npc
    plx
    lda route_ev + 18, x
    and #$FE
    sta route_ev + 18, x
    rep #$20
.a16
    pla
    sta cell_y
    pla
    sta cell_x
    pla
    sta temp
    sep #$20
.a8
    ply
    bra release_slot
.endproc

; Slot X stops being its event's, which keeps where it faces in its row; the
; caller hands it out. `reclaim_slot`'s, and `walk_handover`'s. One whose page
; steps in place goes on without it, by its row: see `row_steps`. Keeps X, Y
; and `temp`.
.proc release_slot
.a8
.i16
    phy
    lda temp
    pha
    ; Where it faces, to its row.
    lda route_ev + 8, x
    sta temp + 1
    jsl f:keep_flags
    lda route_ev + 0, x
    phx
    jsr event_npc               ; Y: its row, or $FFFF; `temp` is lost
    plx
    cpy #$FFFF
    beq forgotten
    lda temp + 1
    cmp #ROUTE_EV_NO_FACE
    beq faced
    sta npc_buf + 10, y
faced:
    lda route_ev + 18, x
    and #$11                    ; its page steps in place, and walks no route
    cmp #$10
    bne forgotten
    lda route_ev + 12, x
    and #$02                    ; unless a route left its animation stopped
    bne forgotten
    lda npc_buf + 9, y
    cmp #NPC_STILL
    beq forgotten               ; it has no poses to step with
    lda npc_buf + 13, y
    ora #$80
    sta npc_buf + 13, y
    jsr still_touched
forgotten:
    ; And its parallel state no longer points at the slot: see `slot_record`.
    lda route_ev + 0, x
    phx
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a                       ; times PAIR_BYTES
    tax
    sep #$20
.a8
    lda #0
    sta f:FAR_LENGTH + FAR_PAIR_STATE + PAIR_SLOT, x
    plx
    pla
    sta temp
    ply
    rts
.endproc
.assert PAIR_BYTES = 8, error, "reclaim_slot multiplies by PAIR_BYTES with three asl"

; The page just read, with a route of its own, into slot X: it starts walking
; it, or, if a forced one is walking, it is the one to go back to when that
; ends. See `page_into_slot`.
.proc load_page_into_slot
.a8
.i16
    lda pg_speed
    jsl f:animation_type_into_slot
    jsl f:page_into_slot
    bcs forced
    jmp resume_page
forced:
    rts
.endproc

.pushseg
.segment "FAR4"
; The page just read, which does not walk by itself, comes to the event in slot
; X, and what `RefreshPage` sets with any page goes to the slot, which a forced
; route may be walking: the layer, the facing lock and the frequency. It is
; `page_into_slot`'s `came`, for a page with nothing to walk. Until 2026-12-19
; the slot kept the route's frequency, and the old page's layer and lock, for
; that route and for the next ones. Keeps X.
.proc page_stands
.a8
.i16
    lda f:PAGE_CAME
    beq same                    ; the page it already had
    lda pg_layer
    sta route_ev + 31, x
    lda pg_flags
    eor route_ev + 18, x
    and #$08
    eor route_ev + 18, x
    sta route_ev + 18, x
    lda route_ev + 4, x
    beq no_route                ; nobody walks it: the next route brings its own
    jsr sent_after_page
    bcs same                    ; forced after the page came: see there
no_route:
    lda pg_freq
    sta route_ev + 16, x
same:
    rtl
.endproc

; The new page of the event in slot X has no route: it is left with no
; commands and no page to go back to.
.proc remove_page_from_slot
.a8
.i16
    lda route_ev + 18, x
    and #$01
    beq ready                   ; a forced one was running: leave it alone
    stz route_ev + 4, x
    stz route_ev + 5, x
    stz route_ev + 9, x
    lda route_ev + 18, x
    and #$FE
    sta route_ev + 18, x
ready:
    lda route_ev + 18, x
    and #$7F                    ; it stops spinning with its page, forced or not
    sta route_ev + 18, x
    stz route_ev + 27, x
    rep #$20
.a16
    lda #$FFFF
    sta route_ev + 20, x
    sep #$20
.a8
    rtl
.endproc

; The new page's pose, into slot X, which still names the page it had at +20:
; it is the pose half of `Game_Event::RefreshPage`. A stopped event faces its
; new page's direction if the direction or the pattern differ from the old
; page's, and a page with a fixed graphic shows its own column. Until
; 2026-11-21 the slot kept the old page's: an event whose page spins —which
; has a slot since 2026-10-04, see `load_page_into_slot`— and whose next page
; stands still kept facing wherever the spin had left it, at the column the
; stand-still animation goes back to, and drew another pose of the new
; page's graphic. Desert Nightmare: on map 28 the warehouse safe, once its
; key is taken, on map 16 the motel's papers by the stairs, and on map 31
; the bar's smoke, whose next page is an empty cell and drew a white one or
; the smoker over again. A slot that no longer names a page —a forced route,
; or the page was already page-less— keeps facing where it does: the old page
; is not known, and this runs on every refresh. But whether its graphic is
; fixed is the new page's all the same, as `SetupFromPage` sets the animation
; type under a forced route too: Vampires Dawn's map 58, where a forced route
; takes the guard's head while its page draws nothing, a switch gives it a
; page with a fixed graphic, and a second route flies it down the corridor.
; Until 2026-12-07 the slot kept the empty page's mark, and the head walked
; through its CharSet's columns, a fairy every other step. Keeps X; A and Y
; are lost.
.proc page_pose_into_slot
.a8
.i16
    lda pg_speed
    jsl f:animation_type_into_slot ; `SetAnimFrame`, if its graphic is fixed
    ; And whether it steps in place, which is the page's too, under a forced
    ; route or not: bit 4 of both. Until 2026-12-19 the slot kept the old
    ; page's, and who stopped walking with it kept stepping.
    lda pg_flags
    eor route_ev + 18, x
    and #$10
    eor route_ev + 18, x
    sta route_ev + 18, x
    ; A page that always faces the same way turns it there, in the middle of a
    ; step too, whatever it faced and whoever walks it: `if (IsFacingLocked())
    ; SetFacing(page->character_direction)`.
    lda f:PAGE_CAME
    beq not_locked
    lda pg_flags
    and #$08
    bne faces
not_locked:
    rep #$20
.a16
    lda route_ev + 20, x
    cmp #$FFFF
    sep #$20                    ; keeps Z
.a8
    beq ready
    lda route_ev + 7, x
    bne ready                   ; mid-step: `IsStopping` is false
    lda pg_pose
    bpl ready                   ; it draws nothing: it faces nowhere
    rep #$20
.a16
    lda route_ev + 20, x
    clc
    adc #22
    tay
    sep #$20
.a8
    lda [page_ptr], y           ; the old page's pose, at its +22
    eor pg_pose
    and #$0F                    ; direction times three plus column
    beq ready                   ; the same: it keeps facing where it does
faces:
    lda pg_pose
    bpl ready                   ; it draws nothing, for who comes from above
    and #$0F
    phx
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:pose_dir, x
    plx
    sta route_ev + 8, x
ready:
    rtl
.endproc

; `AnimType_fixed_graphic`, from a page's speed byte in A: bit 6, and its
; column in bits 4 and 5 —see `fixed_graphic` in `rm2k-snes-mapdata`—. Slot
; X shows that column and never changes it, neither turning nor walking: it is
; `IsAnimated` being false in `Game_Character::UpdateAnimation`, see
; `animate_ev_route`. Any other page takes the mark away. And whether the page
; always faces the same way —types 2, 3 and 4—, from its flags in `pg_flags`:
; what a route's 27 does not release. Until 2026-12-19 it did, and the next step
; turned it. Three callers: a page's own route, any page that comes to a slot,
; and a forced route's new one, in `route_for_event`.
.proc animation_type_into_slot
.a8
.i16
    pha
    lda pg_flags
    asl a
    asl a
    asl a                       ; from bit 3 to `ROUTE_PAGE_LOCKS`
    eor route_ev + 12, x
    and #ROUTE_PAGE_LOCKS
    eor route_ev + 12, x
    sta route_ev + 12, x
    pla
    bit #$40
    beq animates
    lsr a
    lsr a
    lsr a
    lsr a
    and #$03
    sta route_ev + 10, x
    stz route_ev + 11, x
    lda route_ev + 12, x
    ora #ROUTE_FIXED_GRAPHIC
    sta route_ev + 12, x
    rtl
animates:
    lda route_ev + 12, x
    and #<~ROUTE_FIXED_GRAPHIC
    sta route_ev + 12, x
    rtl
.endproc
.popseg

; How much the step of slot X advances per frame, into `temp`, sixteen bits.
.proc step_slot
.a8
.i16
    lda route_ev + 17, x
    dec a
    asl a
    rep #$20
.a16
    and #$00FF
    tay
    phx                         ; X holds the slot and the caller counts on it
    tyx
    lda f:step_per_speed, x
    plx
    sta temp
    sep #$20
.a8
    rts
.endproc

; How much the jump of slot X advances per frame, in A.
.proc slot_jump
.a8
.i16
    lda route_ev + 17, x
    dec a
    rep #$20
.a16
    and #$00FF
    tay
    sep #$20
.a8
    phx                         ; X holds the slot and the caller counts on it
    tyx
    lda f:jump_per_speed, x
    plx
    rts
.endproc

; How much the hero's jump advances per frame, in A: RM2k's
; `jump_speed[move_speed - 1]`, with the speed the last route left him. Keeps
; X.
.proc hero_jump
.a8
.i16
    phx
    jsr hero_speed_read
    rep #$20
.a16
    and #$00FF
    dec a
    tax
    sep #$20
.a8
    lda f:jump_per_speed, x
    plx
    rts
.endproc

; The layer of the active page of the event whose index comes in A, or $FF if
; it has none. It is the same pass as `queue_by_action`: the last page
; whose conditions are met wins. Its +13 is left in `found_flags`, its +15 in
; `FOUND_SPEED`, or 0 without one, and where it is in `FOUND_PAGE`, or $FFFF. Keeps X and Y; clobbers `page_*` and `pg_*`,
; which nobody has half used when this runs —it is called from a step, not
; from inside a page search—.
.proc active_layer
.a8
.i16
    phx
    phy
    rep #$20
.a16
    and #$00FF
    sta layer_ev
    lda #$FFFF
    sta f:FOUND_PAGE
    sep #$20
.a8
    lda #$FF
    sta found_layer
    stz found_flags
    lda #0
    sta f:FOUND_SPEED
    rep #$20
.a16
    lda layer_ev
    jsl f:pages_of              ; see action_key.s
    beq done
walk:
.a16
    ldy page_ofs
    lda [page_ptr], y           ; +0 which event it belongs to
    cmp layer_ev
    bne done                    ; its pages come together
    sep #$20
.a8
    jsr read_page
    jsr conditions_ok
    beq next
    lda pg_layer
    sta found_layer
    lda pg_flags
    sta found_flags
    lda pg_speed
    sta f:FOUND_SPEED
    rep #$20
.a16
    lda page_ofs
    sta f:FOUND_PAGE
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
    ply
    plx
    lda found_layer
    rts
.endproc

; Whether the event whose index comes in A is walking through walls: its move
; route slot carries the bit, or, without one, its `ev_flags` do. Returns A
; nonzero if so.
; Clobbers X.
.proc event_crossable
.a8
.i16
    sta other_ev
    ldx #$0000
seek:
    lda route_ev, x
    cmp other_ev
    bne next
    lda route_ev + 12, x
    and #$01
    rts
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
    lda other_ev                ; no slot: what a route left it, see
    rep #$20                    ; `FLAG_THROUGH`
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda ev_flags, x
    and #FLAG_THROUGH
    rts
.endproc

; Is someone standing on `dest_x`/`dest_y` who blocks `walker`'s way? Returns
; A nonzero if so.
;
; It is `WouldCollide` from `game_map.cpp` with what this repo models: two
; characters collide if they are on the same layer —the hero's is
; HERO_LAYER_INDEX— and do not collide if either of them walks through walls. An
; event with no active page is not there and does not collide. Each event's
; cell is the one in `ev_pos_buf`, which moves at the **start** of the step:
; it is `IsInPosition` on `GetX()`, that is, the destination while it walks;
; and the hero's is `tile_x`/`tile_y`, which `begin_step` moves the same way.
; What is not modeled is `overlap_forbidden` —17 pages in the game—. Clobbers X
; and Y.
.proc cell_blocked
.a8
.i16
    lda walker_layer
    cmp #$FF
    beq free_near               ; with no active page it collides with nobody
    lda walker
    cmp #HERO_WALKER
    beq is_hero
    jsr event_crossable
    bne free_near
    bra walk
is_hero:
    ; **`crossing` and not `route_crosses`**, which is the divergence
    ; declared in divergences/walking-through-walls-lasts-as-long-as-the-route.md
; in the book:
    ; the flag command 36 leaves holds while the step is given by the forced
    ; move route —there `step_route` copies it to `crossing`— and not for
    ; walking with the pad, which leaves it at zero. Reading the sticky one,
    ; any page that turned on 36 and did not turn it off left the hero walking
    ; over **every** event for the rest of the game, and walls still stopped
    ; him because `can_leave` and `can_enter` already looked at
    ; `crossing`: the same hero went through events and not walls. taro saw
    ; it playing, with the chests in Sector 30, and the culprit is the
    ; Hover-Tram (map 13, EV0028), which turns on 36 and never turns it off.
    lda crossing
    beq walk
free_near:
    jmp free                    ; `free` is too far for a short branch
walk:
    ; Back to front and in sixteen bits, with Y on each event's cell: the
    ; answer is a yes or a no, so the order does not change it, and that way
    ; the loop is half as long. It runs on every step that starts —three of
    ; these and of `pass_with_event` per step—, and in the race, with forty
    ; cars, it was nine lines each: see
    ; tasks/race-2-at-60-frames.md.
    rep #$20
.a16
    lda ev_total
    asl a
    asl a                       ; times EV_STRIDE
    tay
    bra next
other:
    lda ev_pos_buf, y
    cmp dest_x
    beq same_x
next:
    dey
    dey
    dey
    dey                         ; EV_STRIDE
    bpl other
    sep #$20
.a8
    bra events_all_ready
.a16
same_x:
    lda ev_pos_buf + 2, y
    cmp dest_y
    bne next
    tya
    lsr a
    lsr a                       ; the index fits in a byte: EV_MAX is 128
    sep #$20
.a8
    cmp walker
    beq next8                   ; not with itself
    sta other_ev
    phy
    jsr event_crossable
    bne no_collides
    lda other_ev
    jsr active_layer
    cmp walker_layer
    beq collides
    cmp #HERO_LAYER_INDEX
    bne no_collides
    jsr walker_conflicts
    beq no_collides
collides:
    ply
    lda #1
    rts
no_collides:
    ply
next8:
    rep #$20
.a16
    bra next
.a8
events_all_ready:
    ; And the hero, when whoever is moving is an event on his layer, or one
    ; whose own tile blocks.
    lda walker
    cmp #HERO_WALKER
    beq free
    lda walker_layer
    cmp #HERO_LAYER_INDEX
    beq on_his_layer
    jsr walker_conflicts
    beq free
on_his_layer:
    lda route_crosses
    bne free
    rep #$20
.a16
    lda tile_x
    cmp dest_x
    bne free16
    lda tile_y
    cmp dest_y
    bne free16
    sep #$20
.a8
    lda #1
    rts
free16:
.a16
    sep #$20
.a8
free:
    lda #0
    rts
.endproc

; Whether the tile `walker` is drawn with blocks the way it is going,
; `cell_dir`: Z=0 if so. See `walker_blocks`. The hero may find an event's
; there, and `cell_dir` stale: it only adds collisions with his own layer,
; which he already has. Clobbers A and X.
.proc walker_conflicts
.a8
.i16
    ldx cell_dir
    lda walker_blocks
    and f:pass_exit, x
    rts
.endproc

; `cell_blocked` for the hero: the destination cell is already in dest_x/dest_y.
; And the twins, at the end of the bank: see `hero_blocked_rest`.
.proc hero_blocked
.a8
.i16
    lda #HERO_WALKER
    sta walker
    lda #HERO_LAYER_INDEX
    sta walker_layer
    jmp hero_blocked_rest
.endproc

; `walker` and `walker_layer` from the move route slot X points at. Keeps X.
.proc prepare_walker
.a8
.i16
    lda route_ev + 0, x
    sta walker
    stz walker_blocks
    lda route_ev + 31, x        ; the layer the slot has carried since it was loaded
    sta walker_layer
    rts
.endproc

; Are the conditions of the page just read met? Returns with Z=0 if so.
; A switch at 0 means "this page does not require it".
.proc conditions_ok
.a8
.i16
    ; An event `EraseEvent` took out has no page that is met: it is not
    ; drawn, it does not block and nothing fires it, which is what every
    ; caller of this looks at. It is the one place that says it, and it
    ; goes before the switches because it is the cheapest to ask.
    ldx pg_event
    cpx #EV_MAX
    bcs not_erased
    lda ev_flags, x
    and #FLAG_ERASED
    bne fails                   ; at eight bits: its `sep` changes nothing
not_erased:
    rep #$20
.a16
    lda pg_sa
    beq look_b
    jsr switch_on
    beq fails
look_b:
    lda pg_sb
    beq met
    jsr switch_on
    bne met
fails:
    ; Here and not at the end, with `fails8`: the word the variable
    ; condition became on 2026-12-07 left the end out of a branch's reach.
    sep #$20
.a8
    lda #0                      ; Z=1
    rts
.a16
met:
    sep #$20
.a8
    ; And the party condition: a 0 means "this page requires nobody".
    lda pg_actor
    beq look_var
    jsr in_party
    beq fails
look_var:
    ; And the item and the variable, which are read from the table and not
    ; from a copy —the BSS is full—: +28 the item or 0, +24 the slot and how
    ; it compares, or PAGE_VAR_NONE, and +26 against what. It is the
    ; same signed comparison as
    ; `ConditionalBranch`, `compare_var`, with the same six codes: RM2k uses
    ; `CheckOperator` for both. Clobbers X and Y, as `switch_on`
    ; already did.
    ldy page_ofs
    rep #$20
.a16
    tya
    clc
    adc #28
    tay
    lda [page_ptr], y           ; +28 the item it requires, or 0
    beq no_item
    ; With the inventory in far RAM: the item's count, and at zero it is not
    ; there. It is `GetItemCount(id) + GetEquippedItemCount(id)` without
    ; equipment.
    clc
    adc #FAR_ITEMS
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    lda WMDATA
    beq fails8
    rep #$20
.a16
no_item:
    tya
    sec
    sbc #4
    tay                         ; +24
    ; A word: the slot in its low thirteen bits and the comparison in its top
    ; three, or PAGE_VAR_NONE —since 2026-12-07, when the slot stopped being
    ; a byte; the record has no byte to spare, and the six comparisons fit in
    ; three bits—.
    lda [page_ptr], y           ; +24 the slot and the comparison
    cmp #PAGE_VAR_NONE
    beq met_var
    pha
    iny
    iny
    lda [page_ptr], y           ; +26 against what, signed
    sta temp + 2
    sep #$20
.a8
    lda 2,s                     ; the word's high byte
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    sta temp + 1                ; the comparison
    rep #$20
.a16
    pla
    and #PAGE_VAR_SLOT
    ; **Or the timer**, which travels in the variable's place with a slot no
    ; variable has: `Game_Event::AreConditionsMet` asks for its seconds to be
    ; at most the page's, and the converter wrote `<=` and that number. And a
    ; map that asked is a map whose pages can change with the second: see
    ; `timer_watch`.
    cmp #TIMER_SLOT
    bne read_var
    sep #$20
.a8
    sta timer_watch             ; nonzero: TIMER_SLOT's low byte
    rep #$20
.a16
    lda timer_sec
    bra have_value
met_var:
    sep #$20
.a8
    bra met8
.a16
read_var:
    jsr var_read                ; A = the variable, sixteen bits
.a16
have_value:
    jsr compare_var
.a8
    beq fails8
met8:
    lda #1                      ; Z=0
    rts
fails8:
    lda #0                      ; Z=1
    rts
no_use:
    sep #$20
.a8
    lda #1                      ; Z=0
    rts
.endproc

; Is the switch whose number comes in A on? Returns with Z=0 if so.
.proc switch_on
.a16
.i16
    pha
    and #$0007
    tax                         ; the bit within the byte
    pla
    lsr a
    lsr a
    lsr a
    tay                         ; and which byte of the bitmap
    sep #$20
.a8
    lda f:mask, x
    tyx                         ; the table is far, and a long index is X
    and f:switches, x
    rep #$20
.a16
    rts                         ; rep does not touch Z, so the and still holds
.endproc

; The queuing part, shared by the autostart ones and the action button.
; No event waiting and none autostart: on entering a map the previous one's
; marks are worth nothing, and their event indexes would point at other
; events. The map load calls it **before** the refresh, which is what turns
; `FLAG_AUTO` back on for the ones it applies to.
.proc clear_waits
.a8
.i16
    ldx #$0000
:   stz ev_flags, x
    inx
    cpx #EV_MAX
    bne :-
    stz waiting_n
    stz auto_n
    stz refresh_frame
    ; And whether some page asks for the timer: the new map's refresh, right
    ; after this, says it again if one does.
    stz timer_watch
    ; And whose page is running: if it survived a teleport, its index no
    ; longer means anything on the new map.
    rep #$20
.a16
    lda #$FFFF
    sta ev_running
    sep #$20
.a8
    rts
.endproc

; Every event with an active autostart page goes back to waiting. It is
; `Game_Event::CheckEventAutostart`, which runs once per frame and for all of
; them. `events_tick` calls it before the interpreter, and only if `auto_n`
; says there is one.
.proc wait_autostart
.a8
.i16
    ldx #$0000
look:
    lda ev_flags, x
    and #FLAG_AUTO
    beq next
    jsr mark_waiting
next:
    inx
    cpx ev_total
    bne look
    rts
.endproc

; The active page the refresh noted for event X, into `chosen`. Z=1 if none
; is noted and it has to be searched for.
;
; It exists so that starting a page does not cost a walk through all the
; map's pages. The refresh already resolved it; resolving it again here was
; doing the same work twice, and the second time landed on any old frame.
.proc page_from_pick
.a8
.i16
    stz chosen_any
    cpx #EV_MAX
    bcs no
    rep #$20
.a16
    txa
    asl a
    tay
    lda pick_by_ev, y
    cmp #$FFFD                  ; $FFFD, $FFFE and $FFFF are sentinels
    bcc recorded
    sep #$20
.a8
no:
    lda #0
    rts
.a16
recorded:
    sta page_ofs
    ; With X, and not with Y as until `map_table` moved to RODATA: the
    ; 65816's long absolute indexed addressing only exists with X. X holds
    ; the event and the caller counts on it, so it goes out and back through
    ; the stack; the `plx` leaves N and Z of the value it pulls, and that is
    ; why what follows is a `jsr` and not a branch.
    phx
    ldx map_ofs
    lda f:map_table + M_PTR_PAGES, x
    sta page_ptr
    sep #$20
.a8
    lda f:map_table + M_PTR_PAGES + 2, x
    sta page_ptr + 2
    plx
    jsr read_page
    lda pg_trigger
    sta chosen_trigger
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
    rts
.endproc

; Starts the page of the first event that is waiting. Returns 0 if none
; started. The order is by event number, which is the same one in which
; `Game_Map::Update` walks `events`.
;
; The page is resolved **here**, not when the event was marked: between the
; one and the other a refresh may have happened and another one may be
; active.
.proc start_waiting
.a8
.i16
    ldx #$0000
seek:
    lda ev_flags, x
    and #FLAG_WAIT
    bne found
    inx
    cpx ev_total
    bne seek
    lda #0
    rts
found:
    ; It is unmarked before knowing whether there is anything to run, just
    ; like the `ClearWaitingForegroundExecution` in `Game_Map::Update`, which
    ; always runs. If the page did not compile, the event loses its turn; and
    ; if it is autostart, the next frame's sweep marks it again.
    lda ev_flags, x
    and #<~FLAG_WAIT            ; keeps the others
    sta ev_flags, x
    dec waiting_n
    ; And whether the action button queued it, for the page's
    ; `ConditionalBranch` 8: see `op_if_decision_key`.
    lda f:ev_by_key, x
    sta f:page_by_key
    phx
    jsr page_from_pick
    bne with_page
    rep #$20
.a16
    txa
    sta ev_sought
    sep #$20
.a8
    jsr seek_event_page
with_page:
    plx
    lda chosen_any
    beq seek_more
    lda chosen
    ora chosen + 1
    ora chosen + 2
    beq seek_more               ; the active page could not be compiled
    rep #$20
.a16
    lda chosen
    sta code_ptr
    stz ev_cur
    sep #$20
.a8
    lda chosen + 2
    sta code_ptr + 2
    rep #$20
.a16
    txa
    sta ev_running              ; so it can be re-marked when it ends
    sep #$20
.a8
    ; A new frame at the bottom of the call stack: whatever a page left
    ; there that did not return —a Game Over in a common event— and the
    ; WRAM's garbage at boot are nobody's. See common_events.s.
    lda #0
    sta f:call_depth
    ; And no face: `Game_Interpreter::Push`. See `face_forget`.
    jsl f:face_forget
    lda #1                      ; last: the callers branch on its Z
    sta ev_active
    rts
seek_more:
    inx
    cpx ev_total
    bne seek
    lda #0
    rts
.endproc

; The opposite of `mark_waiting`, with the same count.
.proc unmark_waiting
.a8
.i16
    cpx #EV_MAX
    bcs no
    lda ev_flags, x
    and #FLAG_WAIT
    beq no                      ; it was not: not discounted again
    lda ev_flags, x
    and #<~FLAG_WAIT            ; keeps the others
    sta ev_flags, x
    dec waiting_n
no:
    rts
.endproc

; Marks event X as having a page waiting its turn. It is
; `Game_Event::ScheduleForegroundExecution`: one bit per event, not a queue.
; Marking it twice does not queue it twice, which is what was needed so that
; each frame's sweep can re-mark without fear.
.proc mark_waiting
.a8
.i16
    cpx #EV_MAX
    bcs no
    ; Whether the action button is the one asking, noted every time, even
    ; for an event already waiting: "RPG_RT always resets this everytime
    ; this function is called, whether successful or not", says
    ; `ScheduleForegroundExecution`. Only `try_action` sets `marking_by_key`.
    lda f:marking_by_key
    sta f:ev_by_key, x
    lda ev_flags, x
    and #FLAG_WAIT
    bne no                      ; it already was: not counted again
    lda ev_flags, x
    ora #FLAG_WAIT
    sta ev_flags, x
    inc waiting_n
no:
    rts
.endproc

.pushseg
.segment "FARBSS"
; Per event, whether the last `mark_waiting` came from the action button:
; easyrpg's `triggered_by_decision_key` of `SaveMapEvent`. Written before
; anything reads it: only a marked event starts.
ev_by_key: .res EV_MAX
; Nonzero while `try_action` queues: what `mark_waiting` notes.
marking_by_key: .res 1
; The running foreground page's: whether its event was queued by the
; button. `ConditionalBranch` 8 on a touch page reads it.
page_by_key: .res 1
.popseg


; --- which page each event's row was set up from ------------------------------
;
; `SetupFromPage` runs only when an event's active page changes: that is
; `Game_Event::RefreshPage`, and a refresh that leaves the same page leaves
; the row as it was —the facing a command turned, the pose—. Until
; 2026-10-17 `apply_pages` ran `page_graphic` for every event on every
; refresh, and that was most of what a refresh cost on a map with many
; events: see tasks/frozen-world-the-battle-maps-lag.md. Calandria had seen
; it reading the code, in a draft deleted when this fixed it.
;
; It is forgotten —all $FFFF— on loading a map, so the next refresh sets
; every row up again; and per event when it is hidden, which is
; `APPLIED_HIDDEN`: the page that comes back after is set up again even if it
; is the same.
;
; `APPLIED_HIDDEN` also says the refresh already hid the row, so the next
; one does not look for it again —`event_npc` is a linear search over the
; rows, and on Vampires Dawn's map 28 the events erased or with no page,
; hidden again on every refresh, were a large part of what it cost—. What shows the
; row in between says so: a new page goes through `page_graphic`, a route's
; `change_graphic` calls `page_shown`. RM2k's `Game_Event::RefreshPage` does nothing
; for an event whose page did not change, so this is nearer to it. Neither does
; it after a battle or a big picture, whose poses go up again by the rows and
; not by the pages, and before the screen comes back: `poses_back` in oam.s.
.pushseg
.segment "FARBSS"
applied_page: .res EV_MAX * 2
; What `row_owed` is at: 0 nothing, 1 from `npc_poses_forget` until it starts,
; 2 while it goes over the rows.
rows_owed: .res 1
; The row it looks at next, in bytes.
rows_next: .res 2
; In a row's +12, its pose, and not in VRAM: a battle or a big picture took it.
POSE_OWED = $80
.popseg

; In `FAR4` since 2026-12-06, when `page_hidden` left no room for it in
; Desert Nightmare's `FAR3`.
.pushseg
.segment "FAR4"
; The event in `rp_ev` gets the page at `page_ofs`: C=1 if it already had it
; set up, and else it is noted and C=0. Comes with the page's `pg_*`.
; Clobbers A, X and `temp`.
.proc page_applied
.a8
.i16
    rep #$20
.a16
    lda f:rp_ev
    asl a
    tax
    lda f:page_ofs
    cmp f:applied_page, x
    beq same                    ; C=1: equal
    sta f:applied_page, x
    sep #$20
.a8
    lda #1
    sta f:PAGE_CAME
    ; Its route slot, if it has one, takes the new page's speed: whether or
    ; not the page has a route, and under a forced one too. Until 2026-12-19
    ; only a page with a route of its own brought it.
    jsr walk_has_slot
    bcc :+
    lda pg_speed
    and #$07
    sta route_ev + 17, x
:   clc
    rtl
.a16
same:
    sep #$20                    ; it does not touch C
.a8
    lda #0
    sta f:PAGE_CAME
    rtl
.endproc

; C=1 if a parallel sent an event on a route on this tick, for `map_events`.
; What sends it may have turned on the switch of its next page just before, as
; a scene does, and RM2k sets the page up there: its speed, its lock, its
; graphic, and then the route's commands over them. The foreground's comes
; right, for the refresh at the start of the next frame goes before the
; routes'; a parallel's started on this same frame, and the page then undid
; what its first commands had done. The Way, map 7: a beast jumps at the party
; one speed faster and with its facing locked, by a parallel page that brings
; it. Until 2026-12-19 its page took the speed back. Clobbers A.
.pushseg
.segment "FARBSS"
ROUTE_BY: .res 1                ; `pair_ev` of who sent the last one
.popseg
.proc parallel_sent
.a8
.i16
    lda f:ROUTE_BY
    cmp #$FF
    beq foreground
    lda #$FF
    sta f:ROUTE_BY
    sec
    rtl
foreground:
    clc
    rtl
.endproc

; The parallels of the list whose page is not the active one any more forget
; where they were: RM2k's `Game_Event::RefreshPage` clears the interpreter when
; the active page is another than it was, and one that comes back from none is.
; From `apply_pages`, with the pages just chosen and the list still the last
; refresh's. Until 2026-12-19 only another parallel page forgot it, in
; `one_parallel`: with none in between, or one that is not parallel, the page
; went on from the middle. By the list and not by event, because there are few
; and the refresh is already dear. Clobbers A, X and Y.
PAIR_NO_PAGE = $FFFF            ; in the state's +5: no page starts there
.proc parallel_gone
.a8
.i16
    lda pair_n
    beq none
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a                       ; times PAIR_LIST_BYTES: past the last entry
    tax
each:
    txa
    sec
    sbc #PAIR_LIST_BYTES
    tax
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 0, x
    and #$00FF                  ; its event
    asl a
    tay
    lda pick_by_ev, y
    cmp f:FAR_LENGTH + FAR_PAIR_LIST + 4, x
    bne gone
stays:
    cpx #$0000
    bne each
    sep #$20
.a8
none:
    rtl
gone:
.a16
    phx
    tya
    asl a
    asl a                       ; times PAIR_BYTES, with the one above
    tax
    lda #PAIR_NO_PAGE
    sta f:FAR_LENGTH + FAR_PAIR_STATE + 5, x
    plx
    bra stays
.endproc
.assert PAIR_LIST_BYTES = 8 && PAIR_BYTES = 8, error, "parallel_gone multiplies by both with asl"

; Whether the parallel page that is running has just lost its place to another
; page of its event: C=1. For `run_code::written`, after a command that changed
; something a page may ask for, which is what `PAGE_LOOK` says. Only this
; event's pages are looked at, which come together in the table, and not the
; map's: the highest that meets its conditions is the active one, so any after
; this one is another, and one before it only if this one no longer meets its
; own. With none it goes on, as in RM2k, whose `RefreshPage` leaves there the
; interpreter of an event that is left without a page. Keeps Y, the cursor.
.pushseg
.segment "FARBSS"
PAGE_LOOK: .res 2               ; nonzero: something a page asks for changed. A
                                ; word, for who writes it with A at sixteen
OWN_EVENT: .res 2               ; whose pages are looked at,
OWN_PAGE: .res 2                ; the running one, and where the table ends
OWN_END: .res 2
.popseg
.proc own_page_gone
.a8
.i16
    phy
    rep #$20
.a16
    lda #0
    sta f:PAGE_LOOK
    lda pair_ev
    and #$00FF
    sta f:OWN_EVENT
    jsr own_pages
    ldx pair_dir
    lda f:FAR_LENGTH + FAR_PAIR_STATE + 5, x
    sta f:OWN_PAGE
after:
    clc
    adc #PAGE_BYTES
    cmp f:OWN_END
    bcs own
    jsr own_page_met
    bcs own                     ; another event's
    bne another
    rep #$20
.a16
    lda page_ofs
    bra after
own:
.a16
    rep #$20
    lda f:OWN_PAGE
    jsr own_page_met
    bne stays
    rep #$20
.a16
    lda page_ofs
before:
    sec
    sbc #PAGE_BYTES
    bcc stays
    jsr own_page_met
    bcs stays
    bne another
    rep #$20
.a16
    lda page_ofs
    bra before
another:
    sec
    bra done
stays:
    clc
done:
    rep #$20                    ; it does not touch C
.a16
    lda f:OWN_PAGE
    sta page_ofs
    sep #$20
.a8
    ply
    rtl
.endproc

; `page_ptr` at the map's pages, and `OWN_END` where they end. A at sixteen
; bits. Clobbers A and X.
.proc own_pages
.a16
.i16
    ldx map_ofs
    lda f:map_table + M_PTR_PAGES, x
    sta page_ptr
    lda f:map_table + M_PAGE_COUNT, x
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times PAGE_BYTES
    sta f:OWN_END
    sep #$20
.a8
    lda f:map_table + M_PTR_PAGES + 2, x
    sta page_ptr + 2
    rep #$20
.a16
    rts
.endproc

; The page at A, in sixteen bits: C=1 if it is not `OWN_EVENT`'s, and if it is
; Z=0 if it meets its conditions. Comes back with A at eight.
.proc own_page_met
.a16
.i16
    sta page_ofs
    sep #$20
.a8
    CALL0 read_page_head
    lda f:OWN_EVENT
    cmp pg_event
    bne other_event
    CALL0 conditions_ok
    clc                         ; it does not touch Z
    rts
other_event:
    sec
    rts
.endproc
.assert PAGE_BYTES = 32, error, "own_pages multiplies by PAGE_BYTES with five asl"

; The page just read, with a route of its own, into slot X: its route, where it
; is and what it walks it with to +24 to +29, where `resume_page` takes it from, its flags
; and its layer. C=0 if it has to start now; C=1 if a forced route walks, which
; goes on. Keeps X.
;
; RM2k's `SetupFromPage` does not touch a forced route in progress: the route
; ends, and then the page's walks. Until 2026-12-19 the page's was written over
; it, and the `ProceedWithMovement` that waited for it went on early. What the
; page does bring at once is its animation type and its frequency; the speed is
; `page_applied`'s, or `take_slot`'s. But the refresh comes a tick after what
; asks for it, and a route that has given no command yet may have been forced
; with the page already there, for RM2k: see `sent_after_page`.
.pushseg
.segment "FARBSS"
PAGE_CAME: .res 1               ; `page_applied` found another page than it had
.popseg
.proc page_into_slot
.a8
.i16
    lda pg_route
    sta route_ev + 24, x
    lda pg_route + 1
    sta route_ev + 25, x
    lda pg_route + 2
    sta route_ev + 26, x
    lda pg_route_n
    sta route_ev + 27, x
    lda pg_freq
    sta route_ev + 28, x
    stz route_ev + 29, x        ; and it has not walked it yet: from its start
    lda pg_flags
    asl a                       ; whether it skips what is blocked, bit 2, to
    eor route_ev + 12, x        ; `ROUTE_PAGE_SKIPS`, which is bit 3
    and #ROUTE_PAGE_SKIPS
    eor route_ev + 12, x
    sta route_ev + 12, x
    lda pg_layer
    sta route_ev + 31, x        ; its layer, for colliding with the others
    rep #$20
.a16
    lda page_ofs
    sta route_ev + 20, x
    sep #$20
.a8
    ; Whether a forced one walks: one that repeats always does, and the others
    ; until their last step, wait or jump is over, as `route_busy`.
    lda route_ev + 18, x
    and #$01
    bne starts                  ; what walks is the old page's
    lda route_ev + 4, x
    beq starts                  ; its old page went, or `HaltAllMovement`: a
                                ; step may be left, and no route
    lda route_ev + 12, x
    and #ROUTE_EV_REPEATS
    bne forced
    lda route_ev + 5, x
    cmp route_ev + 4, x
    bcc forced
    lda route_ev + 7, x
    ora route_ev + 9, x
    ora route_ev + 13, x
    bne forced
starts:
    lda pg_flags
    and #$1E
    jsr page_flags              ; and bit 0, a page's, is `resume_page`'s
    clc
    rtl
forced:
    lda f:PAGE_CAME
    bne came
    ; The page it had, which had no slot when the route was forced: only
    ; whether its route repeats, which a slot of a forced one does not say.
    lda pg_flags
    and #$02
    ora route_ev + 18, x
    sta route_ev + 18, x
    sec
    rtl
came:
    jsr sent_after_page
    bcs same_tick
    lda pg_freq
    sta route_ev + 16, x
same_tick:
    ; The forced one goes on skipping what is blocked, bit 2.
    lda pg_flags
    eor route_ev + 18, x
    and #$1A
    eor route_ev + 18, x
    and #$7F
    jsr page_flags
    sec
    rtl
.endproc

; C=1 if the forced route of slot X was sent with the page just read already
; its event's: the frequency is the route's then, and the page's if it came
; after. RM2k refreshes the map before each command, so the two orders are not
; the same: a scene that turns the switch of the next page on and sends its
; event walks it as the route says, and one that sends it first, as the page
; does. Here the refresh comes after both, and `page_when_sent` noted which it
; was. Until 2026-12-19 every route that had given no command yet kept its own.
; Keeps X.
.pushseg
.segment "FARBSS"
SENT_PAGE: .res ROUTE_EV_MAX * 2 ; by slot
.popseg
.proc sent_after_page
.a8
.i16
    lda route_ev + 5, x
    bne came_after              ; under way: the page has just come
    phx
    rep #$20
.a16
    txa
    lsr a
    lsr a
    lsr a
    lsr a                       ; from ROUTE_EV_STRIDE to two bytes a slot
    tax
    lda f:SENT_PAGE, x
    plx
    cmp page_ofs
    sep #$20                    ; it does not touch Z
.a8
    bne came_after
    sec
    rts
came_after:
    clc
    rts
.endproc
.assert ROUTE_EV_STRIDE = 32, error, "SENT_PAGE is indexed with the slot over 16"

; The page RM2k has the event in `temp`, whose slot is X, on as a route is
; forced on it, to `SENT_PAGE`: the one that meets its conditions now, which a
; refresh still owed has not brought. With none owed it is the one it has, which
; will not come, and $FFFF does. Only its own pages are looked at, from the one
; it has on and then back: they come together in the table. One with no page on
; has nowhere to start from, and `active_layer` looks for it. A slot just taken
; comes by `noted`: it called `active_layer` already. Keeps X and Y.
.pushseg
.segment "FARBSS"
SENT_FROM: .res 2
.popseg
.proc page_when_sent
.a8
.i16
    phx
    phy
    rep #$20
.a16
    lda #$FFFF
    sta f:FOUND_PAGE
    lda f:vr_n
    bne owed
    lda refresh
    and #$00FF
    bne owed
    lda refresh_frame
    and #$00FF
    beq found
owed:
    lda temp
    and #$00FF
    sta f:OWN_EVENT
    asl a
    tax
    lda f:applied_page, x
    cmp #APPLIED_HIDDEN
    bcc from_its_page
    sep #$20
.a8
    lda temp
    CALL0 active_layer
    bra found
from_its_page:
.a16
    sta f:SENT_FROM
    sta page_ofs
    jsr own_pages
after:
    lda page_ofs
    jsr own_page_met
    bcs before                  ; another event's
    beq :+                      ; `rep` does not touch Z
    rep #$20
.a16
    lda page_ofs
    sta f:FOUND_PAGE
:   rep #$20
    lda page_ofs
    clc
    adc #PAGE_BYTES
    sta page_ofs
    cmp f:OWN_END
    bcc after
before:
    rep #$20
    lda f:FOUND_PAGE
    cmp #$FFFF
    bne found
    lda f:SENT_FROM
back:
    sec
    sbc #PAGE_BYTES
    bcc found
    jsr own_page_met
    bcs found
    rep #$20
.a16
    beq :+                      ; `rep` does not touch Z
    lda page_ofs
    sta f:FOUND_PAGE
    bra found
:   lda page_ofs
    bra back
found:
    sep #$20
.a8
    ply
    plx
noted:
    phx
    rep #$20
.a16
    txa
    lsr a
    lsr a
    lsr a
    lsr a
    tax
    lda f:FOUND_PAGE
    sta f:SENT_PAGE, x
    sep #$20
.a8
    plx
    rtl
.endproc

; A to the flags of slot X, +18, with the spin of the page just read. A page
; that turns in place —`AnimType_spin`— brings it in bit 7 of its speed, because
; +13 is full, and the column it shows in bits 4 and 5: it is
; `SetAnimFrame(character_pattern)` of `SetupFromPage`, which nothing changes
; while it spins. See `animate_ev_route`. Keeps X.
.proc page_flags
.a8
.i16
    bit pg_speed
    bpl no_spin
    ora #$80
    sta route_ev + 18, x
    lda pg_speed
    lsr a
    lsr a
    lsr a
    lsr a
    and #$03
    sta route_ev + 10, x
    stz route_ev + 11, x
    rts
no_spin:
    sta route_ev + 18, x
    rts
.endproc

; The event X has its first page looked at by the page walk: if it is waiting
; its turn, `TURN_PAGE` keeps the page it waits with, and otherwise none. The
; short pass finds it in `pick_by_ev`, still as the last walk left it. The
; full one has emptied it, and it does not matter: it runs at the top of
; `map_events`, and `wait_autostart` marks every autostart page right after.
; Keeps X.
.pushseg
.segment "FARBSS"
TURN_PAGE: .res 2
.popseg
.proc turn_note
.a8
.i16
    lda f:ev_flags, x
    and #FLAG_WAIT
    rep #$20
.a16
    bne waits                   ; `rep` does not touch Z
    lda #$FFFF
    bra noted
waits:
    phx
    txa
    asl a
    tax
    lda f:pick_by_ev, x
    plx
noted:
    sta f:TURN_PAGE
    sep #$20
.a8
    rtl
.endproc

; C=1 if the page at `page_ofs`, of the event whose pages are being walked, is
; the one it was waiting with. Keeps X.
.proc turn_kept
.a8
.i16
    rep #$20
.a16
    lda f:page_ofs
    cmp f:TURN_PAGE
    sep #$20
.a8
    beq :+                      ; equal: C=1, and `sep` did not touch it
    clc
:   rtl
.endproc

; The speed of slot X, which a route forced on the event in `route_target`
; has just taken: the current page's, which `active_layer` left in
; `FOUND_SPEED`, and is what RM2k's `SetupFromPage` leaves to a forced move
; route. Until 2026-12-19 it was the row's, which mapdata writes from the page
; the map loads with, and 3 for an event without a row, whatever its page
; said. With no page now, the row's still, or 3.
;
; And the row no longer steps it in place, if its page does: its slot does
; from now on. See `row_steps`. Leaves `FOUND_SPEED` in A. Keeps X and Y.
.proc slot_speed
.a8
.i16
    phy
    lda route_target
    dec a
    jsl f:event_npc_far         ; Y = its row, or $FFFF
    lda #3
    cpy #$FFFF
    beq no_row
    lda npc_buf + 13, y
    and #$47
    sta npc_buf + 13, y
    and #$07
no_row:
    ply
    sta route_ev + 17, x
    lda f:FOUND_SPEED
    and #$07
    beq no_page
    sta route_ev + 17, x
no_page:
    jsl f:kept_flags
    lda f:FOUND_SPEED
    rtl
.endproc

; Slot X is about to stop being its event's: the flags that outlive a route
; go to its `ev_flags`. Keeps X and Y.
.proc keep_flags
.a8
.i16
    phx
    lda route_ev + 12, x
    and #(FLAG_THROUGH | FLAG_STOPPED) >> 3
    asl a
    asl a
    asl a
    pha
    lda route_ev + 0, x
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda ev_flags, x
    and #<~(FLAG_THROUGH | FLAG_STOPPED)
    ora 1, s
    sta ev_flags, x
    pla
    plx
    rtl
.endproc

; And slot X has just become its event's: they are its again. Keeps X and Y.
.proc kept_flags
.a8
.i16
    phx
    lda route_ev + 0, x
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda ev_flags, x
    plx
    and #(FLAG_THROUGH | FLAG_STOPPED)
    lsr a
    lsr a
    lsr a
    ora route_ev + 12, x
    sta route_ev + 12, x
    rtl
.endproc

; The next pose that a battle or a big picture took from the sprites, for
; `poses_back` to upload. C=1 with the row in `npc_row` and Y and its pose in
; A, or, with N, the still row that has turned to the hero, for `turn_apply`;
; C=0 when there is none left.
;
; The bank that comes back is the converter's: each slot with the pose its
; page has as the map loads. It is right for a still row, which shows that
; slot or another one, but for the one turning to the hero, whose slot is the
; map's turn one: it goes first. The rows that walk show in theirs what their
; page, a route or the hero left, which is the pose `npc_poses_forget` marked
; in +12. One that steps in place is `animate_still`'s, and one with a route
; slot asks for its pose by itself, the same one.
;
; By the rows, and nothing else of them is touched, because RM2k sets a page up
; only when it changes. Until 2026-12-19 every page was set up again, the same
; one too: who a route's command 34 had dressed came back in its page's
; clothes, or came back at all if the route had undressed it; and a row whose
; pages the refresh does not look at was left with the bank's: who turned to
; the hero to start the battle had somebody else's drawing until its page
; ended. X is lost.
.proc row_owed
.a8
.i16
    lda f:rows_owed
    lsr a
    beq first                   ; 1: 2 is what is left of it from here on
    rep #$20
.a16
    bra seek
first:
.a8
    lda #2
    sta f:rows_owed
    rep #$20
.a16
    lda #$0000
    sta f:rows_next
    sep #$20
.a8
    lda f:TURN_EV
    cmp #$FF
    beq rows
    jsl f:event_npc_far
    cpy #$FFFF
    beq rows
    lda npc_buf + 9, y
    cmp #NPC_STILL
    bne rows                    ; it walks: below, with the rest
    sec
    lda #$FF
    rtl
rows:
    rep #$20
seek:
.a16
    lda f:rows_next
    tay
    cmp npc_total
    bcs over
    adc #NPC_STRIDE             ; C=0
    sta f:rows_next
    sep #$20
.a8
    lda npc_buf + 12, y
    bpl rows                    ; nobody took its pose
    cmp #$FF
    beq rows                    ; or somebody is asking for another
    lda npc_buf + 14, y
    beq rows                    ; hidden: what shows it uploads one
    lda npc_buf + 13, y
    bmi rows                    ; it steps in place
    sty npc_row
    sec
    lda npc_buf + 12, y
    and #<~POSE_OWED
    rtl
over:
.a16
    sep #$20
.a8
    lda #0
    sta f:rows_owed
    clc
    rtl
.endproc

; The event in `rp_ev` is hidden by the refresh: C=1 if the refresh before
; already hid it and nothing showed it since, and the caller leaves its row
; alone; else it is noted, and C=0. Clobbers A and X.
APPLIED_HIDDEN = $FFFE          ; not a page: those are below the sentinels of `pick_by_ev`
.proc page_hidden
.a8
.i16
    rep #$20
.a16
    lda f:rp_ev
    asl a
    tax
    lda #APPLIED_HIDDEN
    cmp f:applied_page, x
    beq again                   ; C=1: equal
    sta f:applied_page, x
    sep #$20
.a8
    clc
    rtl
.a16
again:
    sep #$20                    ; it does not touch C
.a8
    rtl
.endproc

; Something other than a refresh showed the row of event A (eight bits): a
; refresh that finds the event still hidden hides it again. Keeps X and Y.
.proc page_shown
.a8
.i16
    phx
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:applied_page, x
    cmp #APPLIED_HIDDEN
    bne ready
    lda #$FFFF
    sta f:applied_page, x
ready:
    sep #$20
.a8
    plx
    rtl
.endproc

; Every event, without a page set up, and nobody sent on a route. Clobbers A
; and X.
.proc applied_forget
.a8
.i16
    rep #$20
.a16
    ldx #EV_MAX * 2 - 2
    lda #$FFFF
each:
    sta f:applied_page, x
    dex
    dex
    bpl each
    sep #$20
.a8
    sta f:ROUTE_BY              ; $FF: see `parallel_sent`
    rtl
.endproc
.popseg

; `Game_Event::RefreshPage`'s `CompareMoveRouteCommandCodes`: a page change
; keeps the route's place —`original_move_route_index`— when the old page's
; route and the new one's have the same length and the same command codes,
; and starts it over otherwise; easyrpg-player's comment says RPG_RT does it.
; The converter compares the codes —`families` in rm2k-snes-events— and
; gives the pages of one event that share them the same number at their +2,
; 0 for one no other page shares. Until 2026-12-15 every page change started
; the route over: ABL's map 37, event 18, whose two pages walk ten steps
; left and back with the same codes, started the walk over when switch 225
; came on halfway through.
;
; Called for slot X with the old page still at its +20 and the new one at
; `page_ofs`, before `load_page_into_slot`, which starts the route over;
; `route_keep_apply`, after it, puts the place back. Under a forced route the
; place is the one the page's goes back to when it ends, +29.
; The wait before the next command goes with it, as RPG_RT keeps its stop
; count. Keeps X; Y is lost.
.pushseg
.segment "FAR4"
.proc route_keep_note
.a8
.i16
    lda #0
    sta f:KEEP_ON
    rep #$20
.a16
    lda f:route_ev + 20, x
    cmp #$FFFF
    beq ready16                 ; it walked no page's route
    inc a
    inc a
    tay
    sep #$20
.a8
    lda [page_ptr], y           ; the old page's family,
    beq ready                   ; 0: shared with no other page
    sta f:KEEP_INDEX
    rep #$20
.a16
    lda page_ofs
    inc a
    inc a
    tay
    sep #$20
.a8
    lda [page_ptr], y           ; and the new one's
    cmp f:KEEP_INDEX
    bne ready
    lda f:route_ev + 18, x
    lsr a                       ; C: the page's route is the one walking
    lda f:route_ev + 5, x
    bcs walking
    lda f:route_ev + 29, x      ; a forced one is
walking:
    sta f:KEEP_INDEX
    lda f:route_ev + 9, x
    sta f:KEEP_WAIT
    lda #1
    sta f:KEEP_ON
ready:
    rtl
ready16:
.a16
    sep #$20
.a8
    rtl
.endproc

; Slot X just loaded its new page's route from the start: the place
; `route_keep_note` kept goes back, and is forgotten. Keeps X.
.proc route_keep_apply
.a8
.i16
    lda f:KEEP_ON
    beq ready
    lda #0
    sta f:KEEP_ON
    lda f:route_ev + 18, x
    lsr a
    lda f:KEEP_INDEX
    bcc under_forced
    sta f:route_ev + 5, x
    lda f:KEEP_WAIT
    sta f:route_ev + 9, x
    rtl
under_forced:
    sta f:route_ev + 29, x
ready:
    rtl
.endproc
.popseg

.pushseg
.segment "FARBSS"
KEEP_ON:    .res 1              ; `route_keep_note` kept a place,
KEEP_INDEX: .res 1              ; this one,
KEEP_WAIT:  .res 1              ; with this wait before its next command
.popseg

; --- the pure parallels -------------------------------------------------------
;
; A parallel page whose body only asks about switches and the equipment and
; only sets permissions, skills or the panorama —`pure_page` in the events
; compiler, which marks it in bit 7 of its trigger— does the same on every
; frame until one of those changes, so it runs only on the frames after one
; did: `compar_now`, which `compar_tick` takes from `compar_owed` each frame,
; and which `set_switch` (when a switch flips), the equipment, the
; permissions, someone else's `ChangePBG` and every refresh owe. A refresh
; is when a page may have become the active one. It is the same rule as the
; pure parallel common events', and costs the same nothing to RM2k's
; semantics: the frames it skips are frames whose run would write what is
; already there. The Frozen World's `BackdropSetter`, 113 `if switch →
; ChangePBG` on its battle screen, cost ~110 lines of every frame there.
.pushseg
.segment "FARBSS"
pure_running: .res 1            ; nonzero while a pure one runs
.popseg

.pushseg
.segment "FAR4"
; The list entry at X: C=1 if it runs this frame, and if it is pure,
; `pure_running` set. Keeps X and Y.
.proc pure_due
.a8
.i16
    lda f:FAR_LENGTH + FAR_PAIR_LIST + 6, x
    beq runs
    lda f:compar_now
    beq skip
    lda #1
    sta f:pure_running
runs:
    sec
    rtl
skip:
    clc
    rtl
.endproc
.popseg
