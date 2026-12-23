.segment "CODE"
.a8
.i16

; --- the interpreter: switches and variables -------------------------------
;
; Opcode handlers: the dispatch in `run_code`, in interpreter.s, jumps to
; each one with Y on its first operand, and each one goes back to the loop
; with `jmp run_code::other` or ends the frame with `rts`.
;
; The timer is in interpreter_timer.s, and the conditions on a variable
; in interpreter_conditions.s.

; `ControlVars`, one variable at a time: slot (a word), operation, operand
; class, and sixteen-bit a and b. The slot waits on the stack, under the
; cursor, for the end: `temp + 1` is the operation —`var_arith` reads it
; there— and `temp + 2` the operand, so `temp` has no room for a word. See OP_VAR in the event compiler. Sixteen bits signed:
; adding and subtracting wrap around, and multiplying clamps —see
; variable_arithmetic.s—.
;
; Class 6's `b` for the place on RM2k's screen, `character_screen`'s x, and
; its y is the next one. They are RM2k's numbers and not the console's, like
; CHARACTER_X and CHARACTER_Y: see CHARACTER_SCREEN_X in the event compiler.
CHARACTER_SCREEN_X = 4
; And the RM2k numbers of the third operation and of the item class: the
; ones past VAR_SUBTRACT go to `var_arith`, and the item to
; `var_item_count`.
VAR_SUBTRACT = 2
VAR_ITEM = 4
; And class 2, the variable whose number another one holds: `a` is the
; slot of the one that holds it. VAR_POINTED in the event compiler.
VAR_POINTED = 2
; And "other"'s party size, `ControlVariables::Other`'s 2: OTHER_PARTY_SIZE in
; the event compiler. Its 0 is the gold and 1 the timer.
OTHER_PARTY_SIZE = 2
; And from 3 how many saves, battles, victories, defeats and escapes: see
; `far_battles`. OTHER_SAVES in the event compiler.
OTHER_SAVES = 3
.proc op_var
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the slot
    jsr var_one
    jmp run_code::written
.endproc

; `ControlVars` over a range of variables —`[1, from, to, ...]`—: the slot
; of the last one (a word), and then an OP_VAR's operands, whose slot is the
; first one's. The slots of a range are consecutive: a range names every
; variable in it, and `variables` in the event compiler's indices numbers
; them in order. The operand is worked out again for each one, as
; `Game_Variables::SetRange` and its siblings do with a random number
; —`SetRangeRandom` draws one per variable— and with a variable, which may be
; in the range.
;
; Until 2026-12-15 a range did not compile: Ib's "Inherited Reset" puts
; variables 1 to 91 and 93 to 100 at zero.
.proc op_var_range
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the last slot
    sta f:var_range_last
    iny
    iny                         ; on the OP_VAR's operands
    lda [code_ptr], y           ; the first slot
next:
    sta f:var_range_at
    phy
    jsr var_one                 ; comes back with M at eight
    rep #$20
.a16
    lda f:var_range_at
    cmp f:var_range_last
    bcs done
    inc a
    ply                         ; back on the slot, for the next one
    bra next
done:
    pla                         ; the cursor where the operands started:
                                ; `var_one` left Y past them
    sep #$20
.a8
    jmp run_code::written
.endproc

; `ControlVars` into the variable whose number another one holds —RM2k's
; `[2, n, ...]`, `V[V[n]]`—: the slot of the one that holds the number (a
; word), and then an OP_VAR's operation, operand class, a and b. The number
; is turned into its slot by `var_slot_of`, and one no page of the game
; names has no slot: the write is lost, where RM2k would keep it. The Longing
; Ribbon's battles keep their bookkeeping in blocks of variables so, with a
; pointer in variable 13. Until 2026-12-15 it did not compile.
.proc op_var_at
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the slot of the one that holds the number
    jsr var_read
.a16
    jsl f:var_slot_of
    bcs nowhere
    jsr var_one                 ; Y on the operands, as if the slot were there
    jmp run_code::written
nowhere:
    tya
    clc
    adc #8                      ; past the operands
    tay
    sep #$20
.a8
    jmp run_code::other
.endproc

.pushseg
.segment "FARBSS"
; The slot `op_var_range` is on, and its last one.
var_range_at:   .res 2
var_range_last: .res 2
.popseg

; One `ControlVars` on the slot in A16, with Y on the slot's word of an
; OP_VAR's operands: comes back with M at eight and Y past them.
.proc var_one
.a16
.i16
    pha                         ; the slot: 3,s once the cursor is pushed
    sep #$20
.a8
    iny
    iny
    lda [code_ptr], y
    sta temp + 1                ; the operation, with VAR_REFRESH on top
    iny
    lda [code_ptr], y           ; the operand class
    iny
    phy                         ; Y -> a; restored at the end
    ; Class 6 first: it is the one that the parallel pages comparing cells run
    ; every frame —the ones for the race, the lights on map 11—.
    cmp #VAR_CHARACTER
    bne :+
    jmp character_var
:
    cmp #VAR_VARIABLE
    beq variable_var
    cmp #VAR_POINTED
    beq pointed_var
    cmp #VAR_RANDOM
    bne :+
    jmp var_random
:
    cmp #VAR_OTHER
    beq other_var
    cmp #VAR_ACTOR
    bne :+
    jsl f:actor_stat            ; in far RAM and outside bank 0: see level.s
.a16
    bra operand16
.a8
:
    cmp #VAR_ITEM
    bne :+
    jsl f:var_item_count        ; outside bank 0: see variable_arithmetic.s
.a16
    bra operand16
.a8
:
    cmp #VAR_ENEMY
    bne :+
    jsl f:enemy_stat            ; outside bank 0: see battle_events.s
.a16
    bra operand16
.a8
:
    rep #$20
.a16
    lda [code_ptr], y           ; a constant
    sta temp + 2
    sep #$20
.a8
    bra var_apply
pointed_var:
    ; `V[V[a]]`: the number in `a`'s variable, turned into its slot. One no
    ; page names has no slot, and reads 0: see `var_slot_of`.
    rep #$20
.a16
    lda [code_ptr], y           ; the slot of the one that holds the number
    jsr var_read
.a16
    jsl f:var_slot_of           ; outside bank 0: see variable_arithmetic.s
    bcc read_it
    lda #0
    bra operand16
variable_var:
    rep #$20
.a16
    lda [code_ptr], y           ; the slot it comes from
read_it:
    jsr var_read
.a16
operand16:
    sta temp + 2
    sep #$20
.a8
    bra var_apply
other_var:
    lda [code_ptr], y
    beq gold_var
    cmp #OTHER_PARTY_SIZE
    bcc timer_var
    bne counted_var
    ; How many are in the party: `GetActors().size()`.
    rep #$20
.a16
    lda party_n                 ; sixteen bits: see boot.s
    sta temp + 2
    sep #$20
.a8
    bra var_apply
counted_var:
    jsl f:var_count             ; outside bank 0: see game_over.s
    bra var_apply
gold_var:
    ; The gold, capped at 32767: the variable is sixteen bits signed.
    lda gold + 2
    bne var_gold_cap
    rep #$20
.a16
    lda gold
    bmi var_gold_cap_16
    sta temp + 2
    sep #$20
.a8
    bra var_apply
.a16
var_gold_cap_16:
    sep #$20
.a8
var_gold_cap:
    lda #$FF
    sta temp + 2
    lda #$7F
    sta temp + 3
    bra var_apply
timer_var:
    rep #$20
.a16
    lda timer_sec               ; the seconds the timer has left
    sta temp + 2
    sep #$20
.a8
    bra var_apply
var_apply:
    ; `temp + 2` is the operand; depending on the operation, it is set as is
    ; or added to or subtracted from what the variable had, or it multiplies
    ; or divides it, which is done outside bank 0.
    lda temp + 1
    and #<~VAR_REFRESH
    beq var_sets
    rep #$20
.a16
    lda 3,s                     ; the slot, under the cursor
    jsr var_read                ; A = what it had, sixteen bits
.a16
    pha
    sep #$20
.a8
    lda temp + 1
    and #<~VAR_REFRESH
    cmp #VAR_ADD
    beq var_sum
    cmp #VAR_SUBTRACT + 1
    bcs var_arithmetic
    rep #$20
.a16
    pla
    sec
    sbc temp + 2
    sta temp + 2
    sep #$20
.a8
    bra var_sets
var_sum:
    rep #$20
.a16
    pla
    clc
    adc temp + 2
    sta temp + 2
    sep #$20
.a8
    bra var_sets
var_arithmetic:
    rep #$20
.a16
    pla
    jsl f:var_arith             ; see variable_arithmetic.s; returns with A8
.a8
var_sets:
    lda temp + 1                ; the operation, which carries the refresh bit
    asl a                       ; into the carry
    ply
    rep #$20
.a16
    pla                         ; the slot
    jsr var_write               ; and the refresh, if the operation asks for
                                ; it: the pages that look at this variable may
                                ; change. See `var_write`
.a8
    iny                         ; a and b, four bytes
    iny
    iny
    iny
    rts

var_random:
    ; Out of line, after the handler's end: with the long division in it,
    ; the `bra var_apply` of the other classes no longer reached over it.
    ; a + x mod (b - a + 1), with x the next step of the xorshift, in sixteen
    ; bits: the converter swaps reversed ends, and the subtraction wraps, so
    ; a negative a works the same. `Rand::GetRandomNumber(a, b)`, with the
    ; modulo's bias, which on a sixteen-bit draw is at most 1 in 256 for the
    ; ranges a game uses.
    jsr random_next
.a16                            ; `random_next` comes back with A16
    sta WRDIVL                  ; the dividend, for the hardware
    sta temp + 2                ; and for the long division
    lda [code_ptr], y           ; a
    pha                         ; 1,s: a
    iny
    iny
    lda [code_ptr], y           ; b
    sec
    sbc 1,s
    inc a                       ; n = b - a + 1
    beq random_whole            ; n wrapped: the whole word, x as it is
    cmp #$0100
    bcs random_wide
    ; A range narrower than 256 —all of them until 2026-10-14— goes through
    ; the hardware's eight-bit divider, sixteen cycles.
    sep #$20
.a8
    sta WRDIVB                  ; starts it
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL                  ; the remainder
    bra random_add
random_wide:
    ; A wider one, by shifting and subtracting, which `var_arith` shares: the
    ; remainder comes back in A. The Book of Three's chests draw 1000 to
    ; 2500. X is free: it reaches the handler clobbered.
    jsl f:udiv16
    bra random_add
random_whole:
    lda temp + 2
random_add:
    clc
    adc 1,s                     ; + a
    plx                         ; a, dropped
    sta temp + 2
    sep #$20
.a8
    jmp var_apply

character_var:
    ; Class 6: a character's coordinates, in cells. `a` is the target —0 the
    ; hero, the event index plus one, the same byte as OP_ROUTE— and `b` says
    ; which one: CHARACTER_X or CHARACTER_Y, or CHARACTER_SCREEN_X or
    ; CHARACTER_SCREEN_Y, or 0, the hero's map.
    ;
    ; The cell read is the **live** one: `tile_x`/`tile_y` for the hero and
    ; `ev_pos_buf` for an event, which is where a forced move route, a
    ; ChangeEventLocation or a TradeEventLocations left it. In RM2k it is
    ; `character->GetX()`, that is, the same thing.
    ; Neither operand is stored in RAM: the BSS is full —two more bytes and
    ; `ld65` warns that it does not fit— and there is no need. The target
    ; **times** EV_STRIDE is carried in X, which nobody uses here, with the
    ; offset folded into the address: that way the hero ends up with X at zero
    ; and telling it apart is a `cpx`, which does not touch the accumulator.
    lda [code_ptr], y           ; a: the target
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; EV_STRIDE bytes per event
    tax
    sep #$20
.a8
    iny
    iny
    lda [code_ptr], y           ; b: which coordinate
    beq var_character_map       ; 0, the map: only the hero's comes here
    ; RM2k's 4 and 5, the place on its screen, are worked out in the far bank:
    ; see `character_screen`.
    cmp #CHARACTER_SCREEN_X
    bcc var_character_cell
    jsl f:character_screen
.a16
    bra var_character_ready
.a8
var_character_cell:
    cpx #$0000
    beq var_character_hero
    ; An event: its cell is in `ev_pos_buf`, indexed by the index in the
    ; map's table, which is the target minus one; hence the - EV_STRIDE.
    cmp #CHARACTER_X
    beq var_character_ev_x
    rep #$20
.a16
    lda ev_pos_buf - EV_STRIDE + 2, x
    bra var_character_ready
.a8
var_character_ev_x:
    rep #$20
.a16
    lda ev_pos_buf - EV_STRIDE + 0, x
    bra var_character_ready
.a8
var_character_hero:
    cmp #CHARACTER_X
    beq var_character_hero_x
    rep #$20
.a16
    lda tile_y
    bra var_character_ready
.a8
var_character_hero_x:
    rep #$20
.a16
    lda tile_x
    bra var_character_ready
.a8
var_character_map:
    ; The hero's map, by its RM2k id and not the cartridge's index, as
    ; `remembered_place` writes it. An event's is RPG_RT's constant 0, which
    ; the compiler emits as such: see VAR_CHARACTER there.
    rep #$20
.a16
    lda map_current
    asl a
    tax
    lda f:map_rm2k, x
var_character_ready:
    sta temp + 2
    sep #$20
.a8
    jmp var_apply

.endproc

; Two class-6 `ControlVars` and two `ConditionalBranch` on variable equality,
; fused into one: see `cell_test`, which lives in bank 1.
.proc op_cell_test
    jsl f:cell_test + FAST        ; see MEMSEL
    jmp run_code::other
.endproc

.proc op_switch
    rep #$20
.a16
    lda [code_ptr], y           ; the number, 16 bits
    sta temp
    sep #$20
.a8
    iny
    iny
    lda [code_ptr], y           ; and whether it goes on or off
    iny
    phy
    jsr set_switch
    ply
    jmp run_code::written         ; `bra` does not reach: the loop is far away

.endproc

; `ControlSwitches` over a range: the first switch and the last (words) and
; whether they go on or off. One `OP_SWITCH` per switch until 2026-12-15, up
; to 64, and past that the page was left out: Ib's "Inherited Reset" turns
; switches 1 to 465 and 473 to 720 off. `Game_Switches::SetRange`.
.proc op_switch_range
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the first
    sta temp
    iny
    iny
    lda [code_ptr], y           ; the last
    sta f:var_range_last
    iny
    iny
    sep #$20
.a8
    lda [code_ptr], y           ; on or off
    iny
    phy
    pha
next:
    lda 1,s
    jsr set_switch              ; clobbers X and Y, and leaves `temp`
    rep #$20
.a16
    lda temp
    cmp f:var_range_last
    bcs done
    inc a
    sta temp
    sep #$20
.a8
    bra next
done:
    sep #$20
.a8
    pla
    ply
    jmp run_code::written
.endproc

