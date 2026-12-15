.segment "FAR"

; --- equipment and skills from an event -------------------------------------
;
; The bodies of OP_EQUIPMENT and OP_SKILL, and what the "knows the skill"
; branch asks. They live here for the same reason as `heal`: they are entered
; with `jsl` from the interpreter, with Y on the operand and **the bytecode's
; data bank**, so everything they touch goes through `f:` or is on the direct
; page.

; `ChangeEquipment` that removes what is in a slot: the actor —or 0 for the
; whole party, as in `heal`— and the slot, 0 to 4. Returns with Y past it.
; Clobbers A, X and `temp`.
.proc equipment_remove
.a8
.i16
    jsl f:compar_owe            ; the pure parallel common events read it
    lda [code_ptr], y           ; the actor
    iny
    sta temp + 2
    lda [code_ptr], y           ; the slot
    iny
    sta temp + 3
    phy
    lda temp + 2
    bne one
    ; Up to `party_n`: see `heal`, which took the same care.
    ldx #0
slot:
    cpx party_n
    bcs ready
    lda party, x
    phx
    jsr equipment_remove_actor
    plx
    inx
    bra slot
one:
    jsr equipment_remove_actor
ready:
    ply
    rtl
.endproc

; Actor A, slot `temp + 3`. It is easyrpg's `Game_Actor::ChangeEquipment(slot,
; 0)` (`game_actor.cpp:335`): the slot is left empty and what it held goes
; back to the inventory —`Game_Party::AddItem`, capped at ITEM_MAX—. The
; two-handed weapon business does not apply: removing never leaves two things
; where one fits. Clobbers X and `temp`.
.proc equipment_remove_actor
.a8
.i16
    rep #$20
.a16
    and #$00FF
    asl a
    sta temp                    ; the actor times two
    asl a
    asl a
    clc
    adc temp                    ; times ten, which is what a row measures
    sta temp
    lda temp + 3
    and #$00FF
    asl a                       ; the slot is a word
    clc
    adc temp
    tax
    lda f:FAR_LENGTH + FAR_EQUIPMENT, x
    beq ready                   ; it held nothing
    sta temp
    lda #0
    sta f:FAR_LENGTH + FAR_EQUIPMENT, x
    lda temp
    cmp #ITEMS_N
    bcs ready                   ; an item the inventory does not carry
    tax
    sep #$20
.a8
    lda f:FAR_LENGTH + FAR_ITEMS, x
    cmp #ITEM_MAX
    bcs ready8
    inc a
    sta f:FAR_LENGTH + FAR_ITEMS, x
ready8:
    rts
.a16
ready:
    sep #$20
.a8
    rts
.endproc

; The three skill routines live in `FAR4`, as `param_change`: bank 1 is
; short, and they are entered with `jsl` from the interpreter and its
; conditions and touch nothing of this bank.
.pushseg
.segment "FAR4"
; `ChangeSkills`: the slot of the (actor, skill) pair and whether it is
; learned. It is setting or clearing its bit in `FAR_SKILL`: `LearnSkill` does
; nothing if it was already known and `UnlearnSkill` nothing if it was not,
; and with a bit both come for free. Returns with Y past the operands.
; Clobbers A, X and `temp`.
.proc skill_change
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the pair's slot
    iny
    iny
    sta temp + 2
    jsr skill_point
    sep #$20
.a8
    lda [code_ptr], y           ; 1 learns, 0 forgets
    iny
    cmp #0
    beq forget
    lda f:FAR_LENGTH + FAR_SKILL, x
    ora temp
    bra put
forget:
    lda temp
    eor #$FF
    and f:FAR_LENGTH + FAR_SKILL, x
put:
    sta f:FAR_LENGTH + FAR_SKILL, x
    rtl
.endproc

; `IsSkillLearned` for the `ConditionalBranch` branch: the pair's slot in
; `temp + 2`, and returns with Z=0 if it is known. Clobbers A, X and `temp`.
.proc skill_known
.a8
.i16
    jsr skill_point
    lda f:FAR_LENGTH + FAR_SKILL, x
    and temp
    rtl                         ; `rtl` does not touch the flags: the `and`
                                ; holds
.endproc

; The pair's slot in `temp + 2` → X at its byte of `FAR_SKILL`, and its bit in
; `temp`. Returns with 8-bit A.
.proc skill_point
.a8
.i16
    rep #$20
.a16
    lda temp + 2
    and #$0007
    tax
    sep #$20
.a8
    lda f:mask, x
    sta temp
    rep #$20
.a16
    lda temp + 2
    lsr a
    lsr a
    lsr a
    tax
    sep #$20
.a8
    rts
.endproc
.popseg

; The skill bits set to what the LDB says each actor knows at their initial
; level: the converter's `skill_initial` table copied into `FAR_SKILL`. It runs at
; reset, before loading the saved game, which overwrites it. It is few bytes
; and goes one at a time: a DMA would cost more code than the loop.
.proc initial_skills_set
.a8
.i16
    ldx #0
other:
    lda f:skill_initial, x
    sta f:FAR_LENGTH + FAR_SKILL, x
    inx
    cpx #SKILL_BYTES
    bne other
    ; And the actor choice is for a medicine until the skills screen says
    ; otherwise —`sk_heal`—: far RAM starts with garbage, and with it the
    ; items screen's choice took a medicine for a skill.
    lda #0
    sta f:sk_target_on
    rtl
.endproc

; --- a weapon or a shield in the actor's hands ------------------------------
;
; `OP_EQUIP_HANDS`: `CommandChangeEquipment` and `Game_Actor::ChangeEquipment`
; (easyrpg `game_interpreter.cpp:1824`, `game_actor.cpp:335`) for what the
; compiler cannot settle: a shield on an actor with one weapon, or a weapon
; on an actor with two (`two_weapon`). The operands are the actor and
; `ACT_EQUIP`'s word, the item with its slot on top. Whether the actor may
; use it was asked when compiling, and a shield on an actor with two weapons
; does nothing in RM2k and is not emitted.
;
; * A weapon on an actor with two goes to the **second hand** when the first
;   holds a weapon, the second nothing, and neither that weapon nor the new
;   one is two-handed; to the first otherwise.
; * Then, as at the end of every `ChangeEquipment`: with both hands full and
;   either a two-handed weapon, the **other** hand is emptied —the shield
;   over a two-handed weapon takes the weapon off—.
;
; Entered with `jsl` from the interpreter, Y on the operands and the
; bytecode's data bank, like `equipment_remove`. Returns with Y past them.
; Clobbers A, X and `temp`.
;
; In `FAR4`, as `param_change`: bank 1 is short. So it reaches `actor_equip`
; through `actor_change_one_l` and the removal through
; `equipment_remove_actor_l`.
.proc equipment_remove_actor_l
.a8
.i16
    jsr equipment_remove_actor
    rtl
.endproc
.pushseg
.segment "FARBSS"
EH_ACTOR: .res 1                ; the actor
EH_ITEM:  .res 2                ; the item, with its slot in the top three bits
EH_FIRST: .res 2                ; what the first hand holds
.popseg
EH_SLOT_SHIFT = 13
.pushseg
.segment "FAR4"
.proc equipment_hands
.a8
.i16
    jsl f:compar_owe            ; the pure parallel common events read it
    lda [code_ptr], y           ; the actor
    iny
    sta f:EH_ACTOR
    rep #$20
.a16
    lda [code_ptr], y           ; the item and its slot
    iny
    iny
    sta f:EH_ITEM
    sep #$20
.a8
    phy
    lda f:EH_ITEM + 1
    and #$E0
    bne placed                  ; a shield: the second hand, as it says
    ; A weapon, on an actor with two: the second hand if it is free and
    ; neither weapon takes both.
    lda #0
    jsr hand
    beq placed                  ; the first hand is empty
    jsr two_handed
.a8
    bne placed
    lda #1
    jsr hand
    bne placed                  ; the second is not empty
    rep #$20
.a16
    lda f:EH_ITEM
    jsr two_handed
.a8
    bne placed
    rep #$20
.a16
    lda f:EH_ITEM
    ora #(1 << EH_SLOT_SHIFT)
    sta f:EH_ITEM
    sep #$20
.a8
.a8
placed:
    rep #$20
.a16
    lda f:EH_ITEM
    sta temp
    sep #$20
.a8
    lda #ACT_EQUIP
    sta temp + 3
    lda f:EH_ACTOR
    jsl f:actor_change_one_l    ; `actor_equip`
    ; Both hands full and a two-handed weapon in either: the other hand
    ; empty.
    lda #0
    jsr hand
    beq done
    rep #$20
.a16
    sta f:EH_FIRST
    sep #$20
.a8
    lda #1
    jsr hand
    beq done
    jsr two_handed
.a8
    bne other
    rep #$20
.a16
    lda f:EH_FIRST
    jsr two_handed
.a8
    beq done
other:
    lda f:EH_ITEM + 1
    and #$E0
    eor #$20                    ; the shield's slot is 1: the other one
    beq to_first
    lda #1
to_first:
    sta temp + 3
    lda f:EH_ACTOR
    jsl f:equipment_remove_actor_l
done:
    ply
    rtl

; What hand A of `EH_ACTOR` holds, in A16 with Z from it; returns with A8,
; and Z still from the item. Clobbers X.
hand:
    rep #$20
.a16
    and #$00FF
    asl a
    sta temp
    lda f:EH_ACTOR
    and #$00FF
    asl a
    pha
    asl a
    asl a
    clc
    adc 1, s                    ; times ten, which is what a row measures
    plx                         ; the actor's times two: dropped
    clc
    adc temp
    tax
    lda f:FAR_LENGTH + FAR_EQUIPMENT, x
    sep #$20
.a8
    rts

; Is the item in A16's low thirteen bits a two-handed weapon? Z=0 if so; it
; enters with A16 or A8 —`hand` leaves A16 in B:A— and returns with A8.
; Clobbers X.
two_handed:
    rep #$20
.a16
    and #$1FFF
    cmp #ITEMS_N
    bcs no
    asl a
    tax
    lda f:item_k, x
    cmp #$FFFF
    beq no                      ; one the ROM does not carry
    tax
    sep #$20
.a8
    lda f:item_use, x
    and #8
    rts
no:
    sep #$20
.a8
    lda #0
    rts
.endproc
.popseg
