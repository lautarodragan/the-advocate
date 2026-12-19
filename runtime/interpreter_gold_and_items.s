.segment "CODE"
.a8
.i16

; --- the interpreter: gold and items ---------------------------------------
;
; Opcode handlers: the `run_code` dispatch, in interpreter.s, jumps to
; each one with Y on its first operand, and each one returns to the loop
; with `jmp run_code::other` or ends the frame with `rts`.

; `ChangeGold`: adds or subtracts and clamps to [0, GOLD_MAX], which is what
; `Game_Party::GainGold` does. The amount takes three bytes because RM2k's cap
; is 999999 and this game uses the full value.
;
; There is nowhere to show it —the menu does not exist— but there is someone
; who asks for it: the gold branch of `ConditionalBranch`.
;
; With `GOLD_BY_VARIABLE` the amount is the variable in the slot of its low
; byte, signed: one below zero turns the operation around, because RM2k's
; `OperateValue` gives it the sign and `GainGold` adds with sign.
GOLD_SUBTRACTS   = $01
GOLD_BY_VARIABLE = $02
.proc op_gold
    lda [code_ptr], y           ; the sign: GOLD_SUBTRACTS, GOLD_BY_VARIABLE
    sta temp
    iny
    rep #$20
.a16
    lda [code_ptr], y           ; the low 16 bits of the amount
    sta temp + 2
    sep #$20
.a8
    iny
    iny
    lda [code_ptr], y           ; and the high byte
    sta temp + 1                ; the high byte of the amount
    iny
    phy

    lda temp
    and #GOLD_BY_VARIABLE
    beq gold_amount
    rep #$20
.a16
    lda temp + 2                ; the slot, a word
    jsr var_read
.a16
    stz temp + 1                ; the high byte, and the slot's byte with it
    cmp #0
    bpl gold_positive
    eor #$FFFF                  ; below zero: its absolute value, and the
    inc a                       ; operation the other way around
    sta temp + 2
    sep #$20
.a8
    lda temp
    eor #GOLD_SUBTRACTS
    sta temp
    bra gold_amount
.a16
gold_positive:
    sta temp + 2
    sep #$20
.a8
gold_amount:
    lda temp
    and #GOLD_SUBTRACTS
    bne gold_remain
    ; Add: 24 bits, and if it goes past GOLD_MAX it stays at GOLD_MAX.
    rep #$20
.a16
    lda gold
    clc
    adc temp + 2
    sta gold
    sep #$20
.a8
    lda gold + 2
    adc temp + 1
    sta gold + 2
    bra gold_clips
gold_remain:
    rep #$20
.a16
    lda gold
    sec
    sbc temp + 2
    sta gold
    sep #$20
.a8
    lda gold + 2
    sbc temp + 1
    sta gold + 2
    bcs gold_clips
    ; It went below zero: it stays at zero.
    rep #$20
.a16
    stz gold
    sep #$20
.a8
    stz gold + 2
    bra gold_ready
gold_clips:
    ; Did it go past GOLD_MAX? Compared as 24 bits, high byte first.
    lda gold + 2
    cmp #^GOLD_MAX
    bcc gold_ready
    bne gold_cap
    rep #$20
.a16
    lda gold
    cmp #.loword(GOLD_MAX)
    sep #$20
.a8
    bcc gold_ready
    beq gold_ready
gold_cap:
    rep #$20
.a16
    lda #.loword(GOLD_MAX)
    sta gold
    sep #$20
.a8
    lda #^GOLD_MAX
    sta gold + 2
gold_ready:
    ply
    jmp run_code::other

.endproc

; `ChangeItems`: the sixteen-bit item and how much is added, signed. It is
; `Game_Party::AddItem`: the count stays in [0, ITEM_MAX]. And since changing
; an item can change which page is active, it asks for the refresh: RM2k does
; `SetNeedRefresh(true)` after every ChangeItems.
.proc op_item
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the item
    clc
    adc #FAR_ITEMS
    sta WMADDL
    sta temp + 2                ; the port advances on read and cannot be read
    iny                         ; again: the address is saved
    iny
    sep #$20
.a8
    stz WMADDH
    lda [code_ptr], y           ; how much, signed
    iny
    sta temp
    lda WMDATA                  ; the count there was
    clc
    adc temp
    bit temp
    bmi item_rest
    ; It added: if it went past ITEM_MAX —or wrapped around— it stays at the cap.
    bcs item_cap
    cmp #(ITEM_MAX + 1)
    bcc item_save
item_cap:
    lda #ITEM_MAX
    bra item_save
item_rest:
    ; It subtracted: with no carry it went below zero, and it stays at zero.
    ; And the uses spent of it start again: see `FAR_ITEM_USAGE`.
    bcs item_left
    lda #0
item_left:
    pha
    lda #0
    ldx temp + 2
    sta f:FAR_LENGTH + ITEMS_N, x   ; `FAR_ITEM_USAGE`, from `FAR_ITEMS`
    pla
item_save:
    pha
    rep #$20
.a16
    lda temp + 2                ; the port advanced on read: go back
    sta WMADDL
    sep #$20
.a8
    pla
    sta WMDATA
    lda #1
    sta refresh
    sta f:PAGE_LOOK
    jmp run_code::written

.endproc

; `ChangeItems` with the item or the amount in a variable: only the entry,
; like `op_enemy`. `item_by_variable`, in items_by_variable.s, reads the
; operands and leaves Y after them.
.proc op_item_var
    jsl f:item_by_variable
    jmp run_code::written
.endproc
