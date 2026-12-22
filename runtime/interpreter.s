.segment "CODE"

; --- the event interpreter: the loop and the dispatch ------------------------
;
; `run_code` reads one opcode per pass and jumps to its handler. Each
; handler is its own `.proc op_*` and lives in one of the `interpreter_*.s`
; files that main.s includes after this one, one per family. Since the dispatch
; goes through a table, the code does not care where each one is, with one
; condition: it has to stay in `run_code`'s bank, because `jmp (table, x)`
; jumps within the program bank. As long as they are all in `CODE` that holds,
; and `test_table_entry_k_jumps_to_the_handler_of_opcode_k` guards it.
;
; A new opcode touches two places: its number in
; rm2k-snes/bytecode/src/events.rs —which yields its entry in the dispatch
; table at the next build— and its `.proc op_x` in whichever file it belongs to, named
; after the opcode in lowercase. The dispatch is not touched: if the handler is
; missing, the table does not assemble.

; The interpreter loop: one opcode per pass until the DONE.
;
; Y is the bytecode cursor and has to survive the whole loop, so every `jsr`
; that leaves from here saves it before going. The routines it calls use X and
; Y for their own purposes —set_switch indexes the switch bitmap,
; apply_tint walks three palettes— and none of them has any reason to know
; they mean something else here. Without this, the first OP_SWITCH left Y
; holding the switch number divided by eight, and what got read as the next
; opcode was some byte from the middle of the page: the loop stopped there and
; the rest did not run.
.proc run_code
.a8
.i16
    ldy ev_cur                  ; where the previous frame left off
other:
    lda [code_ptr], y
    iny
    ; A number that is not an opcode ends the page, just like OP_DONE and just
    ; like the chain of `cmp` that was the dispatch until 2026-09-25 did, which
    ; ended in the `stz`. It
    ; should never happen —the converter emits the bytecode with the same
    ; numbers—, but it happens as soon as a handler miscounts its operands and
    ; Y ends up in the middle of an instruction; without the cap, that byte
    ; would index past the table and jump anywhere. How many there are is the
    ; table's length, because its last ones go only in some cartridges.
    cmp #.lobyte((opcode_handlers_end - opcode_handlers) / 2)
    bcs page_ends
    ; `tax` with sixteen-bit indexes copies all sixteen bits of C even when A
    ; is eight-bit, so the high byte has to be zero: it holds whatever the
    ; previous handler left. `xba` / `lda #0` / `xba` clears it without
    ; touching the widths, one cycle and three bytes less than `rep` /
    ; `and #$00FF` / `sep`. The `asl` goes first, in eight bits: the cap above
    ; keeps the opcode below 128 and nothing is lost.
    ;
    ; X reaches each handler clobbered —it holds the opcode times two— and so
    ; does A, with B at zero; none of them reads them before writing them. The
    ; chain did not touch them, and that was checked by following branches and
    ; `jsr`s from each handler and from the three callers of `run_code`
    ; on return.
    asl a
    xba
    lda #0
    xba
    tax
    ; `jmp (abs, x)` reads the table from the program bank, which is where it
    ; is: the data bank is the bytecode's (see `op_shop`) and an
    ; `lda table, x` would read something else.
    jmp (opcode_handlers, x)

; The same, for the handlers of what a page can ask for —a switch, a variable,
; an item, the party, the timer—: a map's parallel page that has just made
; another of its event's pages the active one ends here. RM2k refreshes the
; map before each command, and `RefreshPage` clears the interpreter of an event
; that changes page, so the command after is not run. The refresh itself stays
; at the start of the next frame, which is cheaper: see `own_page_gone`. The
; foreground's page is not its event's interpreter, and goes on, as do the
; common events' and a battle's: `pair_ev` from $80 up.
written:
    lda pair_ev
    bmi other
    lda f:PAGE_LOOK
    beq other                   ; nothing a page asks for has changed
    jsl f:own_page_gone
    bcc other
    stz ev_active               ; what `op_done` does
    rts
.endproc

; For the commands that open a scene, the first thing they do: A not zero, and
; Z clear, if the page has to stop on this very command because the map is not
; shown yet —the pass in the black, `black_pass` in enter_map.s—, with the
; cursor put back on it. The handler returns then, and the page goes on from
; it on the first tick.
;
; And if it is a parallel's and a box is open, whoever's, which is all that
; `box` asks: RM2k's `if (Game_Message::IsMessageActive()) return false;`, with
; which every command that opens a scene or leaves the map starts, and by which
; it is tried again each frame until the box closes. Not the foreground nor a
; battle's page, which do not run with one open: `events_tick` does not call
; them. Until 2026-12-19 a parallel's went ahead, and the map changed, or the
; screen opened, under a box nobody had answered.
;
; **And at `opens`, the box the page closed on this tick no longer holds the
; window**: what opens is a screen, and the scene takes the window off, as in
; RM2k. No tick runs inside a screen, so `msg_held` —see low_ram.s— would
; still be set on the way back, and the page's next box would keep a window
; that is not up: it showed at once, over the battle's drawings or the text of
; the box before, while its lines were blanked one a frame. `op_inn` does not
; come in here: its choice opens in the window of the box before it.
.proc scene_waits
.a8
.i16
opens:
    stz msg_held
begins:
    lda f:BLACK_PASS
    bne waits
box:
    lda pair_ev
    cmp #PAIR_BATTLE
    bcs now                     ; whose Z says nothing
    lda msg_open
    ora msg_state
    ora pick_active
    beq ready
waits:
    dey
    sty ev_cur
    cmp #0                      ; `dey` left its own flags
ready:
    rts
now:
    lda #0
    rts
.endproc

.assert (opcode_handlers_end - opcode_handlers) / 2 <= 128, error, "run_code's asl is done in 8 bits"

; OP_DONE: the frame ends. Inside a call —a shared common event body, or a
; map event's page another page called— that is back to the caller, right
; after its call; with nobody to return to, the page ends. It is RM2k's
; `END` of a frame and its `EndEventProcessing`, which end only the frame
; they run in —`Game_Interpreter::EndEventProcessing`, easyrpg—: since
; 2026-10-15 a called page is the same bytes as the page itself, `OP_DONE`
; at its end included, so the end has to know whether someone is waiting.
; Until then it ended the page whatever the depth, and a shared body ended
; in `OP_RETURN` instead; both are the same thing now.
;
; A number that is not an opcode comes to `page_ends` and not here: broken
; bytecode ends the page, it does not return into a caller.
;
; The depth is looked at here and not in `call_leave`: every page's end
; comes through, a parallel's once a frame, and with the `jsl` to bank 1
; on every one the race's lap of map 49 lost fifty frames in a thousand
; —`test_the_whole_race` caps the extra at five per hundred—. Seven cycles
; for the page that returns to nobody, which is almost all of them.
.proc op_done
.a8
.i16
    lda f:call_depth
    beq page_ends
    jsl f:call_leave + FAST
    jmp run_code::other
.endproc

; The page ends, whatever the depth: `op_done` with nobody to return to, a
; number that is not an opcode, a reserved one.
.proc page_ends
.a8
.i16
    stz ev_active
    rts
.endproc

op_return = op_done

; The numbers the declaration holds for opcodes other branches are adding: until
; they land, each one ends the page, like a number that is not an opcode.
op_reserved_3a = page_ends
op_reserved_3c = page_ends
op_reserved_52 = page_ends
op_reserved_67 = page_ends
op_reserved_68 = page_ends
op_reserved_69 = page_ends

; OP_CALL and OP_CALL_PAGE: a shared common event body, or a page of this
; map, is entered. The work is in bank 1, `call_enter` and `call_page_enter`
; in common_events.s; the return is `OP_DONE`'s.
.proc op_call
    jsl f:call_enter + FAST
    jmp run_code::other
.endproc

.proc op_call_page
    jsl f:call_page_enter + FAST
    jmp run_code::other
.endproc

; OP_CALL_BY: the same, with the event and the page each in a variable. Here
; only the two are read, with this bank's `var_read`; which page of the table
; it is, `page_by_number` says, and it is entered as `OP_CALL_PAGE`'s.
.proc op_call_by
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the slot of the event's id
    jsr var_read
    sta temp
    iny
    iny
    lda [code_ptr], y           ; and of the page's number
    jsr var_read
    sta temp + 2
    iny
    iny
    jsl f:page_by_number
    bcs nobody
    jsl f:call_page_numbered + FAST
nobody:
    sep #$20
.a8
    jmp run_code::other
.endproc

; Entry k is the handler for opcode k. `advocate build` writes it
; from the declaration, so a new opcode does not touch this: the handler for
; `OP_X` has to be called `op_x`, and if it is missing it does not assemble. It has to
; be in `run_code`'s bank, which is where the `jmp` reads it from, and so
; does each handler: an `.addr` is sixteen bits. The opcodes of what only
; some games have are the last ones and go only in their cartridges: see
; `ONLY_WITH` in the declaration.
opcode_handlers:
    EVENT_HANDLERS
opcode_handlers_end:
