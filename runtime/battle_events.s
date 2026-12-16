; --- what a troop page asks of the battle ------------------------------------
;
; In `FAR4`, entered only with `jsl`: the interpreter calls these from bank
; 0 with the bytecode's data bank, and the battle from `FAR2` with $7E, so
; everything here is addressed long.
.segment "FAR4"
.a8
.i16

; The last action a party member started: the actor's database number —0,
; none yet—, the id of the battle command it chose —0, none— and the place in
; the troop of the one enemy it targets —$FF if it targets none, or more
; than one—. What easyrpg's `Game_Interpreter_Battle` keeps as
; `current_actor_id`, the actor's `GetLastBattleAction` and
; `target_enemy_index` with `targets_single_enemy`, for a troop page's
; `ConditionalBranch_B` 4 and 5 —`COND_BATTLE_TARGET` and
; `COND_BATTLE_COMMAND` in the event compiler—. They are RPG Maker 2003's:
; in a 2000 game the compiler answers no without asking. An enemy's action
; leaves them as they were, and a new battle starts them empty, as each
; battle builds its interpreter anew: see `ba_setup` in battle.s.
.pushseg
.segment "FARBSS"
ba_acting:  .res 3
.popseg
BA_ACTING_ACTOR   = 0
BA_ACTING_COMMAND = 1
BA_ACTING_TARGET  = 2

; A8 = a combatant; X = its offset inside `BA_ONE`, as `ba_x` in battle.s,
; which is in `FAR2` and out of a `jsr`'s reach. Clobbers `temp + 2`.
.proc be_x
.a8
.i16
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a                       ; times eight
    sta temp + 2
    asl a
    asl a                       ; times thirty-two
    clc
    adc temp + 2
    tax
    sep #$20
.a8
    rts
.endproc

; `ControlVars` with an enemy's datum, class 8, for `var_one`: Y on its `a`
; —the place in the troop, from 0— with `b` —which one— after it, with
; `ControlVariables::Enemy`'s numbers: 0 the HP, 1 the SP, 2 and 3 their
; maximums, 4 to 7 the effective attack, defense, spirit and agility. The
; troop's combatants as the battle keeps them —hidden ones too, as
; `GetEnemy` counts them—; and after the battle, the last one's, as
; easyrpg's enemy party stays. With no enemy at that place, 0. Returns the
; value in A16 **with the accumulator at sixteen bits**, and Y as it came,
; like `actor_stat`. Clobbers X and `temp + 2`, which `var_one` writes after.
.proc enemy_stat
.a8
.i16
    phy
    lda [code_ptr], y           ; the place: the compiler checked it is < 8
    cmp f:BAT_LENGTH + BA_KID
    bcs none
    clc
    adc #BA_PARTY_MAX
    jsr be_x
    rep #$20
.a16
    txa
    sta temp + 2                ; the combatant's offset
    iny
    iny
    lda [code_ptr], y           ; which datum
    and #$0007
    tax
    lda f:enemy_stat_at, x      ; its place in the combatant, in the low byte
    and #$00FF
    clc
    adc temp + 2
    tax
    lda f:BAT_LENGTH + BA_ONE, x
    ply
    rtl
none:
    rep #$20
.a16
    lda #0
    ply
    rtl
.endproc
enemy_stat_at:
    .byte BA_HP, BA_SP, BA_HPMAX, BA_SPMAX, BA_ATK, BA_DEF, BA_SPI, BA_AGI
    .byte 0                     ; `lda` above reads a word: its high byte

; A party member's action starts: combatant `BA_MWHO`, which does `BA_S1` on
; `BA_MTGT` —what `ba_st_begin` left—. Records it in `ba_acting`, as
; `Scene_Battle_Rpg2k3::ProcessSceneActionBattle` tells the interpreter
; before each action of an ally: the actor, the command it chose —its id,
; from `actor_command_id` by the action it recorded—, and the enemy, if the
; action is an attack, a skill or an item on a single one. An enemy's
; action changes nothing. Data bank at $7E, as the battle runs; clobbers
; A, X and `temp + 2`.
.proc ba_acting_set
.a8
.i16
    lda f:BAT_LENGTH + BA_MWHO
    cmp #BA_PARTY_MAX
    bcc :+
    rtl
:
    jsr be_x
    lda f:BAT_LENGTH + BA_ONE + BA_NUMBER, x
    sta f:ba_acting + BA_ACTING_ACTOR
    ; The command chosen, not the one a condition turned it into: the
    ; actor's `last_battle_action` is set when the command is picked.
    rep #$20
.a16
    and #$00FF
    sta temp + 2
    asl a
    asl a
    clc
    adc temp + 2                ; the actor times five
    sta temp + 2
    lda f:BAT_LENGTH + BA_MWHO
    and #$00FF
    asl a
    tax
    lda f:BAT_LENGTH + BA_ACC, x
    and #$00FF                  ; what it chose
    cmp #BA_COMMANDS_N
    bcs no_command
    clc
    adc temp + 2
    tax
    sep #$20
.a8
    lda f:actor_command_id, x
    bra command
no_command:
    sep #$20
.a8
    lda #0
command:
    sta f:ba_acting + BA_ACTING_COMMAND
    ; The enemy, if the action is aimed at one alone: an attack, or a skill
    ; or an item whose target is in the troop. One on many records its user
    ; as its target —see `ba_record_skill`—, which is in the party.
    lda f:BAT_LENGTH + BA_S1
    cmp #BA_ATTACK
    beq aimed
    cmp #BA_ITEM
    beq aimed
    cmp #BA_SKILL
    bne none
aimed:
    lda f:BAT_LENGTH + BA_MTGT
    sec
    sbc #BA_PARTY_MAX
    bcc none
    cmp #BA_COMB_MAX - BA_PARTY_MAX
    bcc target
none:
    lda #$FF
target:
    sta f:ba_acting + BA_ACTING_TARGET
    rtl
.endproc

; A new battle: no action yet. Called by `ba_setup`.
.proc ba_acting_reset
.a8
.i16
    lda #0
    sta f:ba_acting + BA_ACTING_ACTOR
    sta f:ba_acting + BA_ACTING_COMMAND
    lda #$FF
    sta f:ba_acting + BA_ACTING_TARGET
    rtl
.endproc

; `op_if` with `COND_BATTLE_TARGET` or `COND_BATTLE_COMMAND`, the kind in A8
; and Y on the operand: the enemy's place, or the actor in its low byte and
; the command's id in its high one. Answers A8 = 1 if it holds and 0 if not,
; with Y as it came: `op_if` goes on with the polarity, which is 0.
.proc ba_acting_is
.a8
.i16
    cmp #COND_BATTLE_TARGET
    bne command
    lda [code_ptr], y           ; the place
    cmp f:ba_acting + BA_ACTING_TARGET
    beq yes
    bra no
command:
    lda [code_ptr], y           ; the actor
    cmp f:ba_acting + BA_ACTING_ACTOR
    bne no
    iny
    lda [code_ptr], y           ; the command
    dey
    cmp f:ba_acting + BA_ACTING_COMMAND
    bne no
yes:
    lda #1
    rtl
no:
    lda #0
    rtl
.endproc
