.segment "FAR"
.a8
.i16

; --- the shared common event bodies -------------------------------------------
;
; The automatic common events and every one they call, compiled once and
; apart from the maps —see `commons.rs` in the event compiler—: each body in
; the cartridge, read where it is like the troops' pages. `common_body_lo`
; and `common_body_bank` say where each one starts, by its index; the
; automatic ones are `COMAUTO_N` entries of `comauto_byte`, `comauto_mask` and
; `comauto_body`, in the order of their numbers.
;
; After those bodies come the copies of an automatic one that many maps
; carry the same: those are compiled with a map, for its pictures, and only
; the page of each of those maps calls them. See `shared_copies.rs` in
; rm2k-snes-convert.
;
; They live in bank 1 because bank 0 has no room: the interpreter reaches
; them with a `jsl` from `op_call` and `op_return`, and `events_tick` and
; the hero with one more. Everything goes long or through the direct page:
; `op_call` and `op_return` come with the bytecode's data bank.

; The interpreter's call stack: how deep it is, and per level where the
; caller was —its `code_ptr`, three bytes, and its cursor, two—. It is the
; **foreground's** and nobody else's: a parallel page, a parallel common
; event and a troop's page paste what they call, and the three places that
; run them put the depth at zero while they do and give it back after
; —`parallel_tick`, `compar_tick`, `ba_t_page`—, so that their `OP_DONE`
; ends their page and not the frame the foreground was in. It travels in the
; save with the page an `OpenSaveMenu` saved in: see `save_menu`.
;
; Eight levels. The deepest chain of calls in the eight games measured on
; 2026-10-15 is six, Frozen World's battle round (map 1, `CombatController`
; page 6: it calls a monster's turn, which calls its attack, which calls the
; damage, the plates, the statistics); Vampires Dawn has two common events
; that call each other, which no depth holds. A call with the stack full is
; skipped —`call_push`—, and the compiler says so in `degradations.json`
; for every chain it can see is deeper: the number here and `CALL_LEVELS`
; in rm2k-snes/bytecode/src/events.rs are the same one, and a test in
; `rm2k-snes-convert` reads this line to check it. The cost is one byte of
; depth and five per level, in bank 0's RAM: until 2026-10-15 it was three
; levels at `$7E6110`, placed by hand, and far RAM has no room left for
; more.
CALL_ENTRY = 5
CALL_LEVELS = 8
.pushseg
.segment "BSS"
; The page an `OpenSaveMenu` saves the game in, right before the stack:
; the two go in the save as one line of `save_table`. See save_game.s.
FG_ACTIVE:  .res 1      ; 1 if the save carries a page, 0 if not
FG_CODE:    .res 3      ; its `code_ptr`
FG_CUR:     .res 2      ; and its cursor: the command after the save
FG_RUNNING: .res 2      ; `ev_running`
FG_CARRY:   .res 2      ; `CARRY_MAP`
FG_FACE:    .res 3      ; `MSG_FACE` and `MSG_FACE_RIGHT`
call_depth: .res 1
call_stack: .res CALL_LEVELS * CALL_ENTRY
.popseg
.assert call_stack = call_depth + 1, error, "the custom menu saves the depth and the stack as one block"
; The block `save_table` copies: the page and the stack.
FG_SAVED_BYTES = 1 + 3 + 2 + 2 + 2 + 3 + 1 + CALL_LEVELS * CALL_ENTRY
.assert call_stack + CALL_LEVELS * CALL_ENTRY - FG_ACTIVE = FG_SAVED_BYTES, error, "the saved page and the stack go in the save as one block"

; Whether the last look at the automatic common events' switches found none on
; and nothing can have changed since: then `common_start` and `common_waiting`,
; which between them ask on every tick of every map, read none. A game with
; twenty-eight of them paid a tenth of the frame for it until 2026-12-25.
;
; **What makes it look again is the refresh**, and not a mark of its own:
; whoever writes a switch already asks for one, `sta refresh`, because the
; pages may change —`set_switch`, the battle's `ba_switch`, the debug screen,
; and the tests, which write the table from outside—. So with one asked for it
; looks, on that same tick, and whoever takes it —the three `stz refresh`—
; clears this with it, for whoever asks next. The third is the map's load,
; which also changes which maps carry copies —`comauto_copied`— and is how a
; loaded game comes in. Zero is to look, so a forgotten write costs time and
; nothing else.
.pushseg
.segment "BSS"
common_none: .res 1
.popseg

; Starts the first automatic common event whose switch is on, if the
; foreground interpreter is free: `Game_Map::UpdateForegroundEvents`, which
; looks at the common events in their order and pushes the first one that
; `IsWaitingForegroundExecution`. Returns A = 1 if one started —with
; `code_ptr`, `ev_cur` and `ev_active` set, as `start_waiting` leaves them—
; and A = 0 if none, with Z from it.
;
; It is the map's waiting events first and then this, not the other way
; around: easyrpg pushes the common event and then the map's event on top of
; it, so the map's runs first and the common event after it, on the same
; frame. Here the common event waits for the queue of the map to empty,
; which is the same thing when one event is waiting, and the common event
; one or more turns later when several are.
;
; The event that is running is none, $FFFF: a common event's frame has no
; event —`frame.event_id` is 0 for `EventType::CommonEvent`—, so there is no
; one to turn back to its pose nor to mark again.
.proc common_start
.a8
.i16
    lda f:common_none
    beq look
    lda f:refresh
    bne look
    lda #0
    rtl
look:
    ldx #0
other:
    cpx #COMAUTO_N
    bcc has
    lda #1
    sta f:common_none
    lda #0
    rtl
has:
    jsr switch_of
    beq off
    lda f:comauto_body, x
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:common_body_lo, x
    sta code_ptr
    stz ev_cur
    lda #$FFFF
    sta f:ev_running
    sep #$20
.a8
    lda f:common_body_bank, x
    sta code_ptr + 2
    lda #0
    sta f:call_depth            ; a new frame: nobody to return to
    jsl f:face_forget           ; and no face: see message_face.s
    lda #1                      ; last: the caller branches on its Z
    sta ev_active
    rtl
off:
    inx
    bra other
.endproc

; Whether some automatic common event's switch is on: A != 0 if so, with Z
; from it. It is the half of `Game_Map::IsAnyEventStarting` that looks at
; the common events, and the hero asks it before walking: with one about to
; start he does not take a step, as with a map's event waiting.
.proc common_waiting
.a8
.i16
    lda f:common_none
    beq look
    lda f:refresh
    bne look
    lda #0
    rtl
look:
    ldx #0
other:
    cpx #COMAUTO_N
    bcc has
    lda #1
    sta f:common_none
    lda #0
    rtl
has:
    jsr switch_of
    bne on
    inx
    bra other
on:
    lda #1
    rtl
.endproc

; Whether the switch of automatic common event X is on: A != 0 and Z clear
; if so. Keeps X; clobbers Y.
;
; **Off on a map that carries a copy of it**: the converter copies an
; automatic common event that shows pictures into each map with room for
; it, as an automatic page of the map's event 0 on the same switch, because
; this shared body has no map and so no pictures —see `common_pages.rs` in
; rm2k-snes-convert—. On those maps the copy is the one that runs. It
; cannot be left to the order, the map's events before the common events:
; a switch a parallel page turns on —Frozen World's B button— is seen here
; on that same frame, and the copy's page only on the next one, once the
; refresh made it the active page. `comauto_copied` says which entries have
; copies and `comcopy_maps` which maps carry them, a bit per map index.
.proc switch_of
.a8
.i16
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:comauto_byte, x
    tay
    sep #$20
.a8
    plx
    phx
    lda f:comauto_mask, x
    sta temp
    tyx
    lda f:switches, x
    and temp
    plx
    cmp #0                      ; the `plx` left its own flags
    beq off
    lda f:comauto_copied, x
    beq on
    phx
    rep #$20
.a16
    lda map_current
    lsr a
    lsr a
    lsr a
    tax                         ; the map's byte of the bitmap
    sep #$20
.a8
    lda map_current
    and #7
    tay                         ; and its bit
    lda f:comcopy_maps, x
shift:
    cpy #0
    beq shifted
    lsr a
    dey
    bra shift
shifted:
    plx
    and #1
    eor #1                      ; a copy here: off
    rts
on:
    lda #1
off:
    rts
.endproc

; `OP_CALL`, from `op_call` with Y on its operand: the body it names starts,
; and where this page was goes on the stack. With the stack full the call is
; skipped, which is what a call does whose body does not compile —and what
; RPG_RT does instead of crashing is not something to copy—.
.proc call_enter
.a8
.i16
    lda [code_ptr], y           ; the body's index
    iny
    pha
    jsr call_push
    bcs full
    pla
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:common_body_lo, x
    sta code_ptr
    sep #$20
.a8
    lda f:common_body_bank, x
    sta code_ptr + 2
    ldy #0
    rtl
full:
    pla
    rtl
.endproc

; `OP_CALL_PAGE`, from `op_call_page` with Y on its operand: the page of
; this map whose index in the page table it carries starts, and where this
; page was goes on the stack. It is `CallEvent` to a map event's page, which
; until 2026-10-15 was pasted into the caller: see `compile_call` in the
; event compiler.
;
; The table is the one `page_ptr` points at, the loaded map's, and the
; pointer read is the page's `+8`: wherever its code lives —behind the grid
; in WRAM, or in the cartridge for a map too big for it— the table already
; says so, which is why the operand is an index and not an address. A page
; without code has a zero pointer there, and the call is skipped like one
; whose body does not compile; with the stack full, the same.
.proc call_page_enter
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the page's index in the table
    iny
    iny
.endproc                        ; on into `call_page_numbered`

; The page whose index is in A16, with Y where the caller goes on: the rest
; of the one above, and where `op_call_by` comes in.
.proc call_page_numbered
.a16
.i16
    ; Times PAGE_BYTES, 32, plus the table: the table is a single `.block`
    ; of at most 64 KB, so the add does not cross the bank.
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc page_ptr
    sta temp
    sep #$20
.a8
    lda page_ptr + 2
    sta temp + 2
    phy                         ; the cursor, after the operand
    ldy #8
    rep #$20
.a16
    lda [temp], y               ; its code: the low word
    pha
    ldy #10
    sep #$20
.a8
    lda [temp], y               ; and the bank
    sta temp + 2                ; the pointer into the table is read: the
    rep #$20                    ; code's takes its place
.a16
    pla
    sta temp
    ply
    sep #$20
.a8
    ; A zero bank is no pointer: the page has no code. The bank alone tells,
    ; since no code of this cartridge lives in bank 0.
    lda temp + 2
    beq skipped
    jsr call_push               ; keeps Y; clobbers temp + 3
    bcs skipped
    rep #$20
.a16
    lda temp
    sta code_ptr
    sep #$20
.a8
    lda temp + 2
    sta code_ptr + 2
    ldy #0
skipped:
    rtl
.endproc

; In `FAR4`, which has room in every cartridge where bank 1 does not; it
; ends in a `rtl`, and nobody comes to it but `op_call_by`.
.pushseg
.segment "FAR4"
; The page an `OP_CALL_BY` names: A16, `temp` the event's RM2k id and
; `temp + 2` the page's number, from 1; Y on how many runs of ids follow.
; Returns A16 the page's index in the map's table, the carry clear; or the
; carry set, if the map has no such event or the event no such page, which
; RM2k's `CommandCallEvent` goes on from. Y past the runs either way.
; Clobbers X, `temp + 2`, `cell_x` and `cell_y`.
;
; Two searches: the runs say the event's index, and the page table, which
; goes by event, where its pages start. The second one looks at a word per
; page of the map up to it, some thirty cycles each: a table of where each
; event starts would save them and cost every map that calls so two bytes an
; event, and the one game that does calls a handful of times a turn of its
; battle.
.proc page_by_number
.a16
.i16
    lda [code_ptr], y           ; how many runs, and the next byte over it
    iny
    and #$00FF
    tax
    asl a
    asl a                       ; four bytes each
    sta cell_x
    tya
    clc
    adc cell_x
    pha                         ; where the page goes on
    cpx #0
    beq nobody
run:
    sty cell_y
    lda temp
    sec
    sbc [code_ptr], y           ; how far into the run the id is
    bcc next_run
    sta cell_x
    iny
    iny
    lda [code_ptr], y           ; the first's index, and over it how many
    pha
    xba
    and #$00FF
    cmp cell_x
    beq past
    bcc past
    pla
    and #$00FF
    clc
    adc cell_x
    sta cell_x                  ; the event's index
    bra event
past:
    pla
next_run:
    lda cell_y
    clc
    adc #4
    tay
    dex
    bne run
nobody:
    ply
    sec
    rtl
event:
    ldx map_ofs
    lda f:map_table + M_PAGE_COUNT, x
    beq nobody
    tax                         ; the rows left
    ldy #0
row:
    lda [page_ptr], y           ; +0  which event it belongs to
    cmp cell_x
    beq first
    tya
    clc
    adc #PAGE_BYTES
    tay
    dex
    bne row
    bra nobody                  ; the event is left out whole
first:
    ; The page's is that many rows on, if the table goes that far and that
    ; row is still the event's.
    stx cell_y
    lda temp + 2
    beq nobody
    dec a
    cmp cell_y                  ; a negative one is past it too
    bcs nobody
    sta temp + 2
    tya                         ; the offset, over PAGE_BYTES
.assert PAGE_BYTES = 32, error, "page_by_number divides by thirty-two by hand"
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    clc
    adc temp + 2
    sta temp + 2
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    lda [page_ptr], y
    cmp cell_x
    bne nobody
    lda temp + 2
    ply
    clc
    rtl
.endproc
.popseg

; Pushes where the page is —`code_ptr` and Y, the cursor to come back to—
; as one more level, with the carry clear; or, with the stack full, does
; nothing and sets it. Keeps Y; clobbers A and X.
.proc call_push
.a8
.i16
    lda f:call_depth
    cmp #CALL_LEVELS
    bcs full
    ; This level's entry: depth times five.
    sta temp + 3
    asl a
    asl a
    clc
    adc temp + 3
    rep #$20
.a16
    and #$00FF
    tax
    lda code_ptr
    sta f:call_stack, x
    tya
    sta f:call_stack + 3, x
    sep #$20
.a8
    lda code_ptr + 2
    sta f:call_stack + 2, x
    lda f:call_depth
    inc a
    sta f:call_depth
    clc
    rts
full:
    sec
    rts
.endproc

; `OP_RETURN`, and `OP_DONE`: back to whoever called, with the carry clear;
; or, if nobody did, the carry set, and the page ends.
.proc call_leave
.a8
.i16
    lda f:call_depth
    bne has
    sec
    rtl
has:
    dec a
    sta f:call_depth
    sta temp
    asl a
    asl a
    clc
    adc temp
    rep #$20
.a16
    and #$00FF
    tax
    lda f:call_stack, x
    sta code_ptr
    lda f:call_stack + 3, x
    tay
    sep #$20
.a8
    lda f:call_stack + 2, x
    sta code_ptr + 2
    clc
    rtl
.endproc

; --- the parallel common events ----------------------------------------------
;
; `Game_Map::UpdateCommonEvents`: each parallel common event has **its own
; interpreter**, which runs every frame while its switch is on —or always, if
; it has none—, before the map's events, with a message open and with a page
; in progress. Like a map's parallel page, when its body ends it starts over
; on the next frame; and with the switch off it does not run but keeps where
; it was: `Game_CommonEvent::Update` only skips the `Update`, so turning the
; switch back on goes on from there. Both RPG_RT, 2000's and 2015's, do the
; same: with one that turns its own switch off and then shows two messages,
; the second never shows.
;
; Their bodies are compiled once, without a map —`parallel_commons` in the
; event compiler—, and the converter emits them as `COMPAR_N` entries of
; `compar_table`, in the order of their numbers:
;
;     +0  word  the byte of `switches` its switch is in
;     +2  byte  the switch's mask; $00 is none, and it runs always
;     +3  byte  1 if it is pure
;     +4  word  where its body starts, and +6 its bank
;
; The switch's byte is a word since 2026-12-15: a byte held the switch table
; to 256 bytes, 2048 switches, and Unterwegs in Düsterburg's parallel common
; events hang on switches up to 3798. Read whole it also saves the `and`.
;
; **The pure ones run only when what they read changes.** A body that only
; reads switches and the equipment and only writes skills and permissions
; —`commons::pure` in the compiler: in the game this was written for,
; `DisableSaving`, `EnableSaving` and `UpdateAG7 Skills`— gives the same
; result every frame until one of those changes, so it runs on the frame its
; switch turns on and on the first after `compar_owed`, which whoever changes
; them sets: `set_switch`, the menu closing —where the equipment changes—,
; `ChangeEquipment` and the permission opcode. A switch written from outside
; the ROM —the tests' `turn_on`— does not go through there. Running them
; every frame cost the race its sixty frames.
;
; Each one's state lives in far RAM, `COMPAR_ENTRY` bytes, so the same X walks
; the table and the state: the cursor, the wait, whether it is running and
; whether its switch was on the last frame. The map changes and it stays, as
; `Game_Map` keeps its common events across maps. It does not travel in the
; save —RPG_RT saves an empty stack for them— and starts at zero on reset.
;
; While one runs, `pair_ev` is `PAIR_COMMON` plus its index: it is what
; `op_message` notes as the message's owner, and what tells the opcodes that
; ask that this is not the foreground.
COMPAR_ENTRY = 7
PAIR_COMMON = $80
.assert EV_MAX <= PAIR_COMMON, error, "a map event's index reaches the parallel common events' pair_ev"
.assert PAIR_COMMON + COMPAR_N <= PAIR_BATTLE, error, "too many parallel common events for pair_ev"
.assert COMPAR_N * COMPAR_ENTRY < $8000, error, "compar_tick walks the table with a signed compare"

.pushseg
.segment "FARBSS"
compar_state: .res COMPAR_N * COMPAR_ENTRY + 1
compar_owed: .res 1         ; something a pure one reads changed
compar_now: .res 1          ; and this frame's copy of it
compar_saved: .res 1        ; whether the foreground's context is saved
compar_id: .res 1           ; `PAIR_COMMON` plus the index of the one at X
compar_context: .res 12     ; and where: see `compar_tick`
.popseg

; At reset: none running, none seen on, and the pure ones owed a run.
.proc compar_clear
.a8
.i16
    ldx #0
    lda #0
erase:
    sta f:compar_state, x
    inx
    cpx #COMPAR_N * COMPAR_ENTRY + 1
    bcc erase
    lda #1
    sta f:compar_owed
    rtl
.endproc

; Something a pure one reads changed —a switch, the equipment—: they run on
; the next frame. Clobbers A.
.proc compar_owe
.a8
    lda #1
    sta f:compar_owed
    rtl
.endproc

; A permission changed, which the pure ones write: they run on the next frame,
; to set it back if theirs says otherwise —`EnableSaving` against a page's
; `ChangeSaveAccess`—. Except when a parallel common event is the one that
; changed it: `DisableSaving` and `EnableSaving` would wake each other every
; frame. Clobbers A.
.proc compar_owe_access
.a8
    lda pair_ev
    cmp #PAIR_COMMON
    bcc owe
    cmp #PAIR_BATTLE
    bcc mine
owe:
    lda #1
    sta f:compar_owed
mine:
    rtl
.endproc

; One frame of each parallel common event, from `map_events`, with the data
; bank at 0. It runs every frame on every map, so the entries that do not run
; —almost all, almost always— cost a dozen instructions: their switch, and
; out. The foreground's context is saved only when one runs, in far RAM, and
; given back at the end, as `parallel_tick` does on the stack.
.proc compar_tick
.a8
.i16
    ; The frame's copy goes first, with or without parallel common events:
    ; a map's pure parallel pages read it too —see `pure_due`—.
    lda f:compar_owed
    sta f:compar_now
    lda #0
    sta f:compar_owed           ; what changes while they run is the next frame's
.if ::COMPAR_N = 0
    rtl
.else
    sta f:compar_saved
    lda #PAIR_COMMON
    sta f:compar_id
    ldx #0
each:
    jsr compar_one
    lda f:compar_id
    inc a
    sta f:compar_id
    rep #$21                    ; and the carry, for the add
.a16
    txa
    adc #COMPAR_ENTRY
    tax
    sep #$20
.a8
    cpx #COMPAR_N * COMPAR_ENTRY
    bcc each
    lda f:compar_saved
    beq untouched
    lda #$FF                    ; outside the loops: see `parallel_tick`
    sta pair_ev
    lda f:compar_context + 11
    sta f:call_depth
    lda f:compar_context + 8
    sta ev_active
    lda f:compar_context + 6
    sta code_ptr + 2
    rep #$20
.a16
    lda f:compar_context + 0
    sta ev_cur
    lda f:compar_context + 2
    sta ev_waiting
    lda f:compar_context + 4
    sta code_ptr
    lda f:compar_context + 9
    sta f:ev_running
    sep #$20
.a8
untouched:
    rtl
.endif
.endproc

; One frame of the one whose entry starts at X, which it keeps.
.proc compar_one
.a8
.i16
    ; Its switch: A nonzero if on.
    lda f:compar_table + 2, x
    beq always
    sta temp
    rep #$20
.a16
    phx
    lda f:compar_table + 0, x
    tax                         ; the table is far, and a long index is X
    sep #$20
.a8
    lda f:switches, x
    plx
    and temp
    bne on
    sta f:compar_state + 5, x   ; off: it keeps where it was
    rts
always:
    lda #1
on:
    ; And the last frame's, for the pure ones' edge.
    lda f:compar_state + 5, x
    sta temp + 2
    lda #1
    sta f:compar_state + 5, x
    lda f:compar_table + 3, x
    beq runs
    lda temp + 2
    beq runs                    ; a pure one whose switch just turned on
    lda f:compar_now
    bne runs
    rts
runs:
    ; Who it is, for the message: `PAIR_COMMON` plus its index.
    lda f:compar_id
    sta temp + 3
    ; With a message on screen it keeps running, unless the message is its
    ; own: see `one_parallel`.
    lda f:msg_open
    ora f:msg_state
    ora pick_active
    beq not_mine
    lda f:msg_owner
    cmp temp + 3
    bne not_mine
    rts
not_mine:
    rep #$20
.a16
    lda f:compar_state + 2, x
    beq no_wait
    dec a
    sta f:compar_state + 2, x
    sep #$20
.a8
    rts
no_wait:
.a16
    sep #$20
.a8
    lda f:compar_saved
    bne saved
    inc a
    sta f:compar_saved
    ; And the call stack's depth, which is the foreground's: at zero while
    ; these run, so that their `OP_DONE` ends their page and does not return
    ; into a frame of the foreground's. They paste what they call, so none
    ; of them pushes, and zero holds for all of them.
    lda f:call_depth
    sta f:compar_context + 11
    lda #0
    sta f:call_depth
    lda ev_active
    sta f:compar_context + 8
    lda code_ptr + 2
    sta f:compar_context + 6
    rep #$20
.a16
    lda ev_cur
    sta f:compar_context + 0
    lda ev_waiting
    sta f:compar_context + 2
    lda code_ptr
    sta f:compar_context + 4
    lda f:ev_running
    sta f:compar_context + 9
    sep #$20
.a8
saved:
    rep #$20
.a16
    stz ev_waiting
    lda #0
    sta ev_cur                  ; from the start, unless it was running
    sep #$20
.a8
    lda f:compar_state + 4, x
    beq begin
    rep #$20
.a16
    lda f:compar_state + 0, x
    sta ev_cur
    sep #$20
.a8
begin:
    lda #1
    sta ev_active
    lda temp + 3
    sta pair_ev
    rep #$20
.a16
    lda #$FFFF                  ; no event: a common event's frame has none
    sta f:ev_running
    lda f:compar_table + 4, x
    sta code_ptr
    sep #$20
.a8
    lda f:compar_table + 6, x
    sta code_ptr + 2
    phx
    jsl f:run_code_long + FAST
    plx
    rep #$20
.a16
    lda ev_cur
    sta f:compar_state + 0, x
    lda ev_waiting
    sta f:compar_state + 2, x
    sep #$20
.a8
    lda ev_active
    sta f:compar_state + 4, x
    rts
.endproc


