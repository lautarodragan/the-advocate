.segment "FAR"

; What the materials added to each experience slot, `GROWTH_BYTES` per slot:
; see `GROWTH_BYTES` in far_ram.s. Declared here, after the cartridge's
; `.inc`, because its size is the game's. bank1.s and level.s come before
; this file in main.s, so they reach it with `.loword` and `f:`.
.pushseg
.segment "FARBSS"
FAR_GROWTH: .res EXP_K * GROWTH_BYTES
.popseg

; --- a medicine from the menu ------------------------------------------------
;
; easyrpg's `Game_Party::UseItem(id, actor)` (`game_party.cpp:322`), which is
; `Game_Actor::IsItemUsable` —the item's `actor_set`— and then
; `Game_Battler::UseItem` (`game_battler.cpp:146`), plus the `ConsumeItemUse`
; if it was of use and, before everything, the "is there any left?" of
; `Scene_ActorTarget`. The actor choice calls it on each A over a medicine.
;
; Since 2026-10-04 it also uses the materials, the items that raise a
; parameter for good: see `material` below and `FAR_GROWTH`.
;
; It enters with the actor in A8 and the item's `k` in `item_sel`, where
; `items_screen` leaves it. It returns with A8 at 1 if it was of use and at
; 0 if not, and Z to match. It is entered with `jsl`, with any data bank: it
; sets $7E and restores it. It clobbers X, Y and `temp`.
;
; A medicine on the whole party —`entire_party`, `MED_PARTY`— is used on
; every member and spent once if it was of use to any:
; `Game_Party::UseItem` with no target, which `Scene_ActorTarget` calls
; with its bar over everyone. The actor in A is then not looked at.
;
; **A fallen actor is an actor with zero HP**, and not as a shortcut:
; easyrpg's `IsDead` (`game_battler.h:995`) looks at the HP and not at the
; state, "RPG_RT compatibility requires checking the death state and not hp".
; So reviving one is the `SetHp(1)` of `RemoveStates`. The other conditions
; in `state_set` go with `act_st_cure`, since 2026-11-01, when the party
; started holding them: `was_used` only if the actor held one, so an
; Antidote on one who is not poisoned is not spent, as in RPG_RT.
; In `FAR4`, as `param_change`: bank 1 is short.
.pushseg
.segment "FAR4"
.proc medicine_use
.a8
.i16
    pha
    rep #$20
.a16
    lda f:item_sel              ; any data bank: it is in bank 0's RAM
    tax
    sep #$20
.a8
    lda f:item_medicine, x
    and #MED_PARTY
    bne on_everyone
    lda #0
    sta f:MED_KEEP
    pla
    jml f:medicine_one
on_everyone:
    pla
    lda #1
    sta f:MED_KEEP
    lda #0
    sta f:MED_ANY
each:
    pha                         ; the place in the party
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda party, x
    jsl f:medicine_one
    ora f:MED_ANY
    sta f:MED_ANY
    pla
    inc a
    cmp party_n
    bcc each
    lda #0
    sta f:MED_KEEP
    lda f:MED_ANY
    beq none
    rep #$20
.a16
    lda f:item_sel              ; any data bank: it is in bank 0's RAM
    tax
    sep #$20
.a8
    jsl f:item_spend            ; `ConsumeItemUse`, once
    lda #1
none:
    sta f:MED_USED
    cmp #0                      ; the flags of the answer
    rtl
.endproc
.popseg

; `medicine_use` on actor A alone: spent if it was of use, unless
; `MED_KEEP`.
.proc medicine_one
.a8
.i16
    phb
    pha
    lda #$7E
    pha
    plb
    pla
    sta .loword(MED_ACTOR)
    stz .loword(MED_USED)
    stz .loword(MED_REVIVED)
    stz .loword(MED_REVIVED) + 1
    ; Is there any left? With the choice open the last one can be spent and
    ; A still pressed.
    jsr k_in_x
    lda f:item_medicine, x
    sta .loword(MED_FLAGS)
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:item_id, x
    tax
    sep #$20
.a8
    lda FAR_ITEMS, x
    bne remains
    jmp no_serves
remains:
    ; `Game_Actor::IsItemUsable`: the actor's bit in `item_actors`, eight
    ; bytes per item, actor 1 in bit 0 of the first.
    jsr k_in_x
    rep #$20
.a16
    txa
    asl a
    asl a
    asl a
    sta .loword(MED_P)
    lda .loword(MED_ACTOR)
    and #$00FF
    dec a
    pha
    lsr a
    lsr a
    lsr a
    clc
    adc .loword(MED_P)
    tax
    pla
    and #$0007
    tay
    sep #$20
.a8
    lda f:item_actors, x
    cpy #0
    beq bit_ready
run:
    lsr a
    dey
    bne run
bit_ready:
    and #1
    bne can
    jmp no_serves
can:
    lda .loword(MED_FLAGS)
    and #MED_MATERIAL
    beq medicine
    jmp material
medicine:
    ; The maximums for their current level, like `FullHeal`.
    lda .loword(MED_ACTOR)
    ldy #0
    jsl f:level_param
    stx .loword(MED_HP_MAX)
    lda .loword(MED_ACTOR)
    ldy #1
    jsl f:level_param
    stx .loword(MED_SP_MAX)
    ; `hp_change = recover_hp_rate * GetMaxHp() / 100 + recover_hp`, and the
    ; same with SP. Capped at $FFFF, which means "more than what is missing".
    jsr k_in_x
    lda f:item_heal_rate, x
    ldx .loword(MED_HP_MAX)
    jsr per_hundred
.a16                            ; `per_hundred` comes back with A16
    sta .loword(MED_HP)
    jsr k_in_x
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:item_heal_hp, x
    clc
    adc .loword(MED_HP)
    bcc hp_ready
    lda #$FFFF
hp_ready:
    sta .loword(MED_HP)
    sep #$20
.a8
    jsr k_in_x
    lda f:item_heal_sp_rate, x
    ldx .loword(MED_SP_MAX)
    jsr per_hundred
.a16                            ; `per_hundred` comes back with A16
    sta .loword(MED_SP)
    jsr k_in_x
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:item_heal_sp, x
    clc
    adc .loword(MED_SP)
    bcc sp_ready
    lda #$FFFF
sp_ready:
    sta .loword(MED_SP)
    ; Dead or not. From here on X is the actor times two, for HP and SP.
    lda .loword(MED_ACTOR)
    and #$00FF
    asl a
    tax
    lda FAR_HP, x
    sep #$20
.a8
    bne alive
    ; Dead: it is only of use if it removes the death state, and removing it is 1 HP.
    lda .loword(MED_FLAGS)
    and #2
    bne raise
    jmp no_serves
raise:
    rep #$20
.a16
    lda #1
    sta FAR_HP, x
    sta .loword(MED_REVIVED)
    sep #$20
.a8
    sta .loword(MED_USED)
    bra heal_hp
alive:
    lda .loword(MED_FLAGS)
    and #1
    beq heal_hp
    jmp no_serves               ; `ko_only` on one standing
heal_hp:
    ; The conditions it removes, before the HP as in `UseItem`'s loop:
    ; `act_st_cure_item`, in FAR3, which keeps X.
    jsl f:act_st_cure_item
    ; `if (hp_change > 0 && !HasFullHp()) ChangeHp(hp_change - revived)`.
    ; `ChangeHp` caps at the maximum with the `SetHp` inside it, and never
    ; goes below 1 because nothing subtracts here.
    rep #$20
.a16
    lda .loword(MED_HP)
    beq heal_sp
    lda FAR_HP, x
    cmp .loword(MED_HP_MAX)
    bcs heal_sp                 ; full
    lda .loword(MED_HP)
    sec
    sbc .loword(MED_REVIVED)
    clc
    adc FAR_HP, x
    bcs hp_capped
    cmp .loword(MED_HP_MAX)
    bcc hp_set
hp_capped:
    lda .loword(MED_HP_MAX)
hp_set:
    sta FAR_HP, x
    sep #$20
.a8
    lda #1
    sta .loword(MED_USED)
    rep #$20
.a16
heal_sp:
    ; `if (sp_change > 0 && !HasFullSp()) ChangeSp(sp_change)`.
    lda .loword(MED_SP)
    beq consume
    lda FAR_SP, x
    cmp .loword(MED_SP_MAX)
    bcs consume
    clc
    adc .loword(MED_SP)
    bcs sp_capped
    cmp .loword(MED_SP_MAX)
    bcc sp_set
sp_capped:
    lda .loword(MED_SP_MAX)
sp_set:
    sta FAR_SP, x
    sep #$20
.a8
    lda #1
    sta .loword(MED_USED)
consume:
    ; `ConsumeItemUse`, if it was of use: see `item_spend`.
    sep #$20
.a8
    lda .loword(MED_USED)
    beq ready
    lda .loword(MED_KEEP)
    bne ready                   ; the whole party's: `medicine_use` spends it
    jsr k_in_x
    jsl item_spend
    bra ready
no_serves:
    stz .loword(MED_USED)
ready:
    plb
    lda f:MED_USED ; after the `plb`: the flags come from this
    rtl

material:
    ; A material —`Type_material`, the ones that raise a parameter for good—:
    ; `Game_Actor::UseItem`, which on one standing adds its six `*_points`
    ; to the actor's and says it was of use, whatever they are. On a fallen
    ; one it falls through to `Game_Battler::UseItem`, which does nothing with
    ; a material. **Nothing else of the item counts**: a material that also
    ; carries `recover_hp` —left over from when it was another type, since
    ; the editor keeps the fields it hides— heals nothing in RM2k either.
    lda .loword(MED_ACTOR)
    rep #$20
.a16
    and #$00FF
    pha
    asl a
    tax
    lda FAR_HP, x
    plx                         ; the actor
    cmp #0                      ; the `plx` left the flags of the actor
    sep #$20
.a8
    bne grows
    jmp no_serves
grows:
    lda f:actor_exp_k, x
    cmp #$FF
    bne has_slot
    jmp no_serves               ; one that cannot be in the party
has_slot:
    ; Its row of `FAR_GROWTH` in `MED_P`, and the item's of `item_up` in
    ; `MED_R`: six words each, in `level_param`'s order.
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    sta .loword(MED_P)
    asl a
    clc
    adc .loword(MED_P)                   ; times twelve
    sta .loword(MED_P)
    sep #$20
.a8
    jsr k_in_x
    rep #$20
.a16
    txa
    asl a
    asl a
    sta .loword(MED_R)
    asl a
    clc
    adc .loword(MED_R)
    sta .loword(MED_R)
    ; `SetBaseAtk(GetBaseAtk() + atk_points2)` and its siblings, which is
    ; adding to the modifier: the clamps of `GetBaseAtk` cancel out, and
    ; what is left is the modifier's own, between minus and plus the
    ; maximum, 999 in RM2k. The value with it is clamped by `level_param`.
    ldy #0
each:
    tya
    clc
    adc .loword(MED_R)
    tax
    lda f:item_up, x
    sta .loword(MED_HP)
    tya
    clc
    adc .loword(MED_P)
    tax
    lda .loword(FAR_GROWTH), x
    clc
    adc .loword(MED_HP)
    bmi below
    cmp #(GROWTH_MAX + 1)
    bcc stores
    lda #GROWTH_MAX
    bra stores
below:
    cmp #.loword(-GROWTH_MAX)
    bcs stores                  ; from -999 to -1
    lda #.loword(-GROWTH_MAX)
stores:
    sta .loword(FAR_GROWTH), x
    iny
    iny
    cpy #GROWTH_BYTES
    bcc each
    sep #$20
.a8
    ; `SetBaseMaxHp` ends with `SetHp(current)`, which caps the HP at the new
    ; maximum, and the SP the same: a material that lowers one.
    lda .loword(MED_ACTOR)
    ldy #0
    jsl f:level_param
    stx .loword(MED_HP_MAX)
    lda .loword(MED_ACTOR)
    ldy #1
    jsl f:level_param
    stx .loword(MED_SP_MAX)
    lda .loword(MED_ACTOR)
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda FAR_HP, x
    cmp .loword(MED_HP_MAX)
    bcc hp_fits
    lda .loword(MED_HP_MAX)
    sta FAR_HP, x
hp_fits:
    lda FAR_SP, x
    cmp .loword(MED_SP_MAX)
    bcc sp_fits
    lda .loword(MED_SP_MAX)
    sta FAR_SP, x
sp_fits:
    sep #$20
.a8
    lda #1
    sta .loword(MED_USED)
    jmp consume

; The item's `k`, from `item_sel` to X. Only X.
k_in_x:
    ldx .loword(item_sel)
    rts

; A8 the percentage and X the maximum: returns with A16 = percent * max / 100,
; easyrpg's integer division. The product is built in 24 bits —an SP maximum
; reaches 999, and times 100 it does not fit in sixteen— and divided by
; subtraction, one bit at a time. It clobbers X and Y.
per_hundred:
.a8
    sta f:WRMPYA
    stx .loword(MED_P)
    lda .loword(MED_P)
    sta f:WRMPYB                ; starts: the product takes eight cycles
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda f:RDMPYL
    sta .loword(MED_R)                   ; percent times the low byte
    sep #$20
.a8
    lda .loword(MED_P) + 1
    sta f:WRMPYB                ; WRMPYA is still the percent
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda f:RDMPYL                ; percent times the high byte, which weighs 256
    xba
    pha
    and #$FF00
    clc
    adc .loword(MED_R)
    sta .loword(MED_P)
    pla
    and #$00FF
    adc #0                      ; the carry from the addition above
    sta .loword(MED_P) + 2
    stz .loword(MED_R)
    ldy #32
divide_it:
    asl .loword(MED_P)
    rol .loword(MED_P) + 2
    rol .loword(MED_R)
    lda .loword(MED_R)
    sec
    sbc #100
    bcc no_enters
    sta .loword(MED_R)
    inc .loword(MED_P)                   ; the quotient bit that just came in
no_enters:
    dey
    bne divide_it
    lda .loword(MED_P)
    rts
.endproc

; --- spending a use of an item ---------------------------------------------
;
; `Game_Party::ConsumeItemUse`, for the `k` in X: an item counts its uses in
; `FAR_ITEM_USAGE` and loses one of the count when they reach its `uses`
; —the converter's `item_uses`—, and then counts from zero again. So The
; Book of Three's bag of five shells throws five, and an item of one use
; goes on the first, as always. One with `uses` 0 is never spent, and the
; converter gives that to the normal items and the equipment too, which
; `ConsumeItemUse` leaves alone. With none in the inventory it does nothing,
; the `!has` over there.
;
; The menu's medicines and switch items, and the battle's items, which spend
; one on choosing it. It is entered with `jsl`, with any data bank. A8 and
; I16; it clobbers A and X.
.proc item_spend
.a8
.i16
    lda f:item_uses, x
    beq ready
    pha                         ; the uses
    jsr item_number
    lda f:FAR_LENGTH + FAR_ITEMS, x
    beq none
    lda f:FAR_LENGTH + FAR_ITEM_USAGE, x
    inc a
    cmp 1, s
    bcc counted                 ; uses left in this one
    lda f:FAR_LENGTH + FAR_ITEMS, x
    dec a
    sta f:FAR_LENGTH + FAR_ITEMS, x
    lda #0                      ; and its uses start again
counted:
    sta f:FAR_LENGTH + FAR_ITEM_USAGE, x
none:
    pla
ready:
    rtl
.endproc

; And the other way, for the `k` in X: the use `item_spend` took, given
; back. The battle spends an item when it is chosen, and gives it back when
; the action is not run —a failed escape forgets what was chosen—, so the
; count and the uses come back as they were: one use fewer, or, if spending
; it took one of the count, that one again with all its uses spent but the
; last. RM2k has no such thing, because it spends the item when the action
; runs. Same entry as `item_spend`.
.proc item_unspend
.a8
.i16
    lda f:item_uses, x
    beq ready
    pha                         ; the uses
    jsr item_number
    lda f:FAR_LENGTH + FAR_ITEM_USAGE, x
    bne counted                 ; it had a use counted: one fewer
    lda f:FAR_LENGTH + FAR_ITEMS, x
    inc a                       ; it was spent from here: it fits again
    sta f:FAR_LENGTH + FAR_ITEMS, x
    lda 1, s
counted:
    dec a
    sta f:FAR_LENGTH + FAR_ITEM_USAGE, x
    pla
ready:
    rtl
.endproc

; The `k` in X, as its RM2k number, which indexes the inventory. A8 and I16.
.proc item_number
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:item_id, x
    tax
    sep #$20
.a8
    rts
.endproc

; --- ChangeParameters ---------------------------------------------------------
;
; easyrpg's `CommandChangeParameters` (`game_interpreter.cpp:1769`): the value
; of `OperateValue` added to one of the six base parameters of each actor of
; the target, `SetBaseMaxHp(GetBaseMaxHp() + value)` and its siblings. As for a
; material, that is adding to the modifier —RM2k's `hp_mod` and the rest,
; here `FAR_GROWTH`—, clamped to plus or minus the parameter's maximum, 999 in
; RM2k: the clamps of `GetBaseMaxHp` cancel out. And `SetBaseMaxHp` and
; `SetBaseMaxSp` end with `SetHp(current)` and `SetSp(current)`, which cap
; the HP or the SP at the new maximum.
;
; Entered from `op_parameters` with `jsl`, with Y on the operands —the actor,
; 0 the whole party; what, with the parameter in its low three bits; and the
; amount, or a variable's slot— and it returns with Y after them. Any data
; bank: everything goes with `f:`. Clobbers A, X and `temp`.
;
; An actor with no experience slot —one that cannot join the party— keeps
; no modifier, so nothing changes for it: neither the menu nor a battle
; could show it.
;
; In `FAR4`, entered with `jsl` and without `+ FAST`: bank 1 had a few
; hundred bytes left in the test game's MSU cartridge.
.segment "FAR4"
PARAM_WHICH     = $07
PARAM_VARIABLE  = $20
PARAM_SUBTRACTS = $80
.proc param_change
.a8
.i16
    lda [code_ptr], y           ; the actor, 0 the party
    iny
    sta temp
    lda [code_ptr], y           ; what
    iny
    sta temp + 1
    rep #$20
.a16
    lda [code_ptr], y           ; the amount, or the variable's slot
    iny
    iny
    sta temp + 2
    sep #$20
.a8
    lda temp + 1
    and #PARAM_VARIABLE
    beq constant
    rep #$20
.a16
    lda temp + 2
    asl a                       ; two bytes per variable
    tax
    lda f:FAR_LENGTH + FAR_VARIABLES, x
    sta temp + 2
    sep #$20
.a8
constant:
    lda temp + 1
    bpl adds                    ; PARAM_SUBTRACTS is bit 7
    rep #$20
.a16
    lda #0
    sec
    sbc temp + 2
    sta temp + 2
    sep #$20
.a8
adds:
    ; The amount, clamped to twice the maximum: the modifier is within plus
    ; or minus GROWTH_MAX, so past that the sum is clamped the same, and the
    ; sixteen-bit sum cannot overflow.
    rep #$20
.a16
    lda temp + 2
    bmi negative
    cmp #(2 * GROWTH_MAX + 1)
    bcc amount_ready
    lda #(2 * GROWTH_MAX)
    bra amount_ready
negative:
    cmp #.loword(-2 * GROWTH_MAX)
    bcs amount_ready
    lda #.loword(-2 * GROWTH_MAX)
amount_ready:
    sta temp + 2
    sep #$20
.a8
    phy
    lda temp
    bne one
    ldx #0
each:
    cpx party_n
    bcs ready
    lda party, x
    phx
    jsr param_one
    plx
    inx
    bra each
one:
    jsr param_one
ready:
    ply
    rtl

; Actor A8: `temp + 2` added to its parameter in `temp + 1`. Clobbers X and
; Y.
param_one:
    pha                         ; the actor
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:actor_exp_k, x
    cmp #$FF
    bne has_slot
    jmp no_slot                 ; past a branch's reach
has_slot:
    ; Its row of `FAR_GROWTH`, twelve bytes, and the parameter's word in it.
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; times four
    pha
    asl a                       ; times eight
    clc
    adc 1,s                     ; times twelve
    sta 1,s
    lda temp + 1
    and #PARAM_WHICH
    asl a
    clc
    adc 1,s
    tax
    pla
    lda f:FAR_GROWTH, x
    clc
    adc temp + 2
    bmi below
    cmp #(GROWTH_MAX + 1)
    bcc stores
    lda #GROWTH_MAX
    bra stores
below:
    cmp #.loword(-GROWTH_MAX)
    bcs stores                  ; from -999 to -1
    lda #.loword(-GROWTH_MAX)
stores:
    sta f:FAR_GROWTH, x
    sep #$20
.a8
    ; The maximum HP or SP: the current one, capped at the new maximum.
    lda temp + 1
    and #PARAM_WHICH
    cmp #2
    bcs no_slot                 ; a parameter that has no current value
    ; `tay` with a sixteen-bit index takes B too, and B is the high byte of
    ; the modifier just stored: with -999 it is $FC, and `level_param` read
    ; its row from $FC00 on and capped at whatever was there.
    rep #$20
.a16
    and #$00FF
    tay                         ; `level_param`'s Y: 0 the HP, 1 the SP
    sep #$20
.a8
    lda 1,s
    jsl f:level_param           ; X: the new maximum
    phx
    lda 3,s                     ; the actor
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    sep #$20
.a8
    lda temp + 1
    and #PARAM_WHICH
    rep #$20                    ; Z is the `and`'s: `rep` does not touch it
.a16
    bne sp
    lda f:FAR_LENGTH + FAR_HP, x
    cmp 1,s
    bcc capped
    lda 1,s
    sta f:FAR_LENGTH + FAR_HP, x
    bra capped
sp:
    lda f:FAR_LENGTH + FAR_SP, x
    cmp 1,s
    bcc capped
    lda 1,s
    sta f:FAR_LENGTH + FAR_SP, x
capped:
    plx                         ; the maximum, dropped
    sep #$20
.a8
no_slot:
    pla
    rts
.endproc
.segment "FAR"
