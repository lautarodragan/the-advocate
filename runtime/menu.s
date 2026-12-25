.segment "CODE"

; --- the pause menu ----------------------------------------------------------
;
; `Scene_Menu`, over the bank of the slot screen: the geometry and the blocks
; come from `rm2k-snes-screens`. It opens
; with B, when the hero is standing still: `request_menu` notes the request and
; `move_hero` serves it, which is how RM2k does it with `menu_calling`. The
; game clock does not run while it is shown —as on the slot screen— so the
; menu costs no tick.
;
; Today the things that do something are using items —the item screen, in
; `items.s`—, the skills and the equipment, which choose whom on this same
; menu —`menu_choose`, in `actor_choice.s`— and open their screen
; —`skills_screen.s`, `equipment_screen.s`—, saving, which opens the slot
; screen and returns to the menu, and End Game, which opens its own
; —`end_game.s`—. Until 2026-10-12 Skills was drawn in gray and A did
; nothing with it.
;
; And the game's custom menus, which RM2k does not have: each one is an
; option between Equipment and Save while its condition holds —see
; `custom_menu.s`—. So `title_sel` is a **row** of the column, and which of
; the commands it shows is `menu_row_cmd`'s: RM2k's five are 0 to 4, and
; the custom ones go after, past RPG Maker 2003's Status and Order in a
; cartridge that has them: `status_screen.s` and `order_screen.s`.

; The permissions byte, in A. Only A, and the `lda`'s flags: bit 7 ends up in
; N.
.proc access_read
.a8
.i16
    rep #$20
.a16
    lda #FAR_ACCESS
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    lda WMDATA
    rts
.endproc

; --- the sprite a `ChangeSpriteAssociation` gave an actor --------------------
;
; One byte per actor number in `FAR_ACTOR_GFX`, with the index into the map's
; graphics table or `ACTOR_GFX_NONE`. It lives far away, so WMADD is
; pointed at it and it goes through the port, like the variables.

; A: the actor. Leaves WMADD pointing at its byte.
.proc actor_gfx_point
.a8
.i16
    rep #$20
.a16
    and #$00FF
    clc
    adc #FAR_ACTOR_GFX
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    rts
.endproc

; A: the actor. Returns with its graphic in A, or `ACTOR_GFX_NONE`.
.proc actor_gfx_read
.a8
.i16
    jsr actor_gfx_point
    lda WMDATA
    rts
.endproc

; A: the actor; `temp + 1`: the graphic.
.proc actor_gfx_write
.a8
.i16
    jsr actor_gfx_point
    lda temp + 1
    sta WMDATA
    rts
.endproc

; No actor with a changed sprite. Runs at reset, before loading the save,
; which overwrites it.
.proc actor_gfx_clear
.a8
.i16
    rep #$20
.a16
    lda #FAR_ACTOR_GFX
    sta WMADDL
    ldx #ACTORS_N
    sep #$20
.a8
    stz WMADDH
    lda #ACTOR_GFX_NONE
other:
    sta WMDATA
    dex
    bne other
    rts
.endproc

; The value `KeyInputProc` stores in the variable, in A, or 0 if there is no
; button yet. `temp + 1` carries the flags.
;
; **All four things**: Shift —Select—, cancel, the action button and the
; D-pad. By edge in
; the form that waits and by held state in the one that does not —see
; below—. The order is that of `CheckInput` —from highest value to lowest,
; which is what "RPG processes keys from highest variable value to lowest"
; says— and it is the same one `events.key_value` runs on the model's side;
; the numbers come from the converter and are not written here twice.
;
; Until 2026-09-13 this only looked at the action button, and what kept it
; cut short was not the ROM but the harness: the suite held a direction from
; boot, so no case could produce a D-pad edge. Now `--tocar` produces it, and
; the suite's `key-dir` case checks it.
;
; The edge is `Input::IsTriggered`: `pad` against `pad_prev` for B and the
; directions, `pad_a` against `pad_a_prev` for A —A lives in the other byte of
; the controller—, which is the same thing a message is closed with.
;
; `temp + 3` is free here, and so is `temp` since the slot became a word and
; `op_key` stopped keeping it: `temp + 1` carries the flags, and `op_key`
; stores the answer in `temp + 2` **after** returning from here.
.proc key_value
.a8
.i16
    ; The form that does not wait looks at what is **held** and not at the
    ; edge: it is the `wait ? IsTriggered : IsPressed` of
    ; `KeyInputState::CheckInput`, easyrpg `game_interpreter.cpp:3222`. It is
    ; the steering wheel of the race, which is held: by edge, the car changed
    ; lanes only once per press.
    ;
    ; The carry carries the wait flag **all the way to the action button**,
    ; without storing it: no `lda`, `and`, `eor` or `sta` in between touches
    ; it. Stored in `temp + 2` it cost four more bytes of bank 0.
    .assert KEY_WAIT = $01, error, "key_value takes it out with an lsr"
    lda temp + 1
    lsr a                       ; KEY_WAIT is bit 0: into the carry
    lda pad
    bcc joy_ready               ; no wait: what is held, as is
    eor pad_prev
    and pad
    ; Without the arrows that `arrows_repeat` made repeat this frame: here
    ; RM2k looks at `IsTriggered`, not `IsRepeated`. The `ora` and the `eor`
    ; are an `and` with the complement, and neither touches the carry.
    ora arrows_repeated
    eor arrows_repeated
joy_ready:
    sta temp + 3                ; JOY1H: B, Select and the four arrows
    ; Shift, the highest value: Select, unless a debug build has it as
    ; phasing —see phasing.s—. The flag is Select's own bit, so one `and`
    ; with the other asks for both things at once.
    .assert KEY_SHIFT = PAD_SELECT, error, "key_value ands Shift's flag with Select's bit"
    and temp + 1
.if ::DEBUG_PHASING || ::DEBUG_SCREEN
    and f:select_shift          ; Select's bit, or 0 while it is phasing
.else
    and #KEY_SHIFT
.endif
    beq no_shift
    lda #KEY_VALUE_SHIFT
    rts
no_shift:
    lda temp + 1
    and #KEY_CANCEL
    beq no_cancel
    lda temp + 3
    and #PAD_B
    beq no_cancel
    lda #KEY_VALUE_CANCEL
    rts
no_cancel:
    lda temp + 1
    and #KEY_DECISION
    beq no_decision
    lda pad_a
    bcc a_list                  ; the carry from above, still intact
    eor pad_a_prev
    and pad_a
a_list:
    beq no_decision
    lda #KEY_VALUE_DECISION
    rts
no_decision:
    lda temp + 1
    and #KEY_DIRS
    beq none
    ; The four, in the order of `CheckInput`, by table: written by hand they
    ; are four `bit`/`bne` plus four `lda`/`rts`, and bank 0 does not have
    ; them. The table ends in zero, which is no button.
    ldx #$0000
dir_other:
    lda f:key_dir_bit, x
    beq none
    and temp + 3
    bne dir_has
    inx
    bra dir_other
dir_has:
    lda f:key_dir_val, x
    rts
none:
    lda #0
    rts
.endproc

; A: the new permissions byte.
.proc access_write
.a8
.i16
    pha
    rep #$20
.a16
    lda #FAR_ACCESS
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    pla
    sta WMDATA
    rts
.endproc

; The menu request is dropped, if there was one. Only A.
.proc menu_forget
.a8
.i16
    jsr access_read
    bpl ready
    and #$7F
    jsr access_write
ready:
    rts
.endproc

; B just pressed asks for the menu, if it is allowed, there is no message and
; no page running: it is the end of `Game_Player::Update`. Runs after
; `move_hero`, so the menu opens on the next frame —or when the step ends, if
; the hero was walking—.
.proc request_menu
.a8
.i16
    lda pad
    eor pad_prev
    and pad
    and #PAD_B
    beq ready
    ; A box still being composed is a message too: RPG_RT's `IsMessageActive`
    ; is already true for a pending one, and `msg_open` comes on only when
    ; it is whole. It is the parallel that took this same B —it runs before
    ; the hero, in `map_events`— and answered with a box: LISA's "Exit
    ; Game?". With `msg_open` alone the menu opened over it, and the box came
    ; when the menu closed. See the test game's `test_key_cancel_parallel.py`.
    lda msg_open
    ora msg_state
    bne ready
    lda ev_active
    bne ready
    ; Nor with a big picture up: the menu comes back with `back_to_map`,
    ; which would put the map under it. See big_picture.s.
    lda f:BIG_FLAGS
    lsr a
    bcs ready
    jsr access_read
    bit #ACCESS_NO_MENU
    bne ready
    ora #ACCESS_REQUESTED
    jsr access_write
ready:
    rts
.endproc

; The menu's screens, from here to the end of the file: cold, and out of
; bank 0. `menu_screen` is entered with `jsl`.
.segment "FAR3"

; Does row A's option do anything? Returns with A = 1 and Z=0 if so.
; Clobbers X.
.proc menu_enabled
.a8
.i16
    jsl f:menu_row_cmd
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda menu_done, x
    beq ready
.if ::STATUS_SCREEN
    cpx #MENU_STATUS
    beq needs_party
.endif
.if ::ORDER_SCREEN
    cpx #MENU_ORDER
    beq needs_two
.endif
    ; Items, Skills and Equipment —commands 0 to 2— need someone in the
    ; party: with it empty RM2k grays them like the ones it does not do
    ; (`Scene_Menu`, `GetActors().empty()`). Save and End Game do not ask,
    ; and neither do the custom menus, which are the game's.
    .assert MENU_SKILL = 1 && MENU_EQUIPMENT = 2 && MENU_SAVE = 3, error, "the commands that need a party are the ones below Save"
    cpx #MENU_SAVE
    bcc needs_party
    bne ready
    CALL0 access_read
    and #ACCESS_NO_SAVE
    eor #ACCESS_NO_SAVE         ; 1 if allowed
ready:
    rts
needs_party:
    lda party_n                 ; at most PARTY_MAX: the low byte says it
    beq ready                   ; empty: A = 0 and Z=1, in gray
    lda #1
    rts
.if ::ORDER_SCREEN
needs_two:                      ; Order, someone to change places with
    lda party_n
    cmp #2
    lda #0
    rol a
    rts
.endif
.endproc

; The gold, right-aligned against the coin: it is divided by ten one byte at
; a time —the hardware divider is 16 by 8, and with the carried remainder the
; dividend never goes past 2559— and each remainder is a digit, from right to
; left. Zero is written "0".
.proc menu_gold_write
.a8
.i16
    rep #$20
.a16
    lda gold
    sta temp
    sep #$20
.a8
    lda gold + 2
    sta temp + 2
    lda #$80
    sta VMAIN
    ldy #(MENU_CURRENCY_VRAM - 1)
digit:
    stz temp + 3                ; the remainder carried along
    ldx #2
divide_it:
    lda temp, x
    sta WRDIVL
    lda temp + 3
    sta WRDIVH
    lda #10
    sta WRDIVB                  ; starts: the quotient takes sixteen cycles
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda RDDIVL
    sta temp, x
    lda RDMPYL                  ; the remainder
    sta temp + 3
    dex
    bpl divide_it
    rep #$20
.a16
    sty VMADDL
    lda temp + 3
    and #$00FF
    asl a
    asl a
    tax
    lda f:slot_glyph_cells + GLYPH_DIGIT_0, x
    sta VMDATAL
    tya
    clc
    adc #32
    sta VMADDL
    lda f:slot_glyph_cells + GLYPH_DIGIT_0 + 2, x
    sta VMDATAL
    dey
    lda temp                    ; anything left?
    bne other
    sep #$20
.a8
    lda temp + 2
    bne digit
    rts
.a16
other:
    sep #$20
.a8
    bra digit
.endproc

; The whole screen, with the screen off: the bank, the five options, the
; cursor on `title_sel`, the gold and the party. At the end it turns it on.
.proc menu_upload
.a8
.i16
    lda #$80
    sta INIDISP
    stz HDMAEN
    stz TM
    jsr slot_bank_upload
    jsl f:tl_strip_menu + FAST  ; the names under the face slots

    ; --- the options, each in its variant, on the rows they get ---
    jsl f:menu_rows_build
    lda #0
other_option:
    pha
    jsr menu_enabled
    eor #1
    sta temp + 3                ; 1 if it goes in gray
    pla
    pha
    jsl f:menu_row_cmd
    asl a
    ora temp + 3
    clc
    adc #MENU_BLK_OPTION
    sta temp + 3                ; the block
    pla
    pha
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda menu_option_vram, x
    tay
    lda temp + 3
    and #$00FF
    tax
    lda #(MENU_OPT_COLS * 2)
    sta temp
    sep #$20
.a8
    lda #2
    sta temp + 2
    jsr slot_rect_upload
    pla
    inc a
    cmp f:CM_ROWS
    bcc other_option

    ; --- the gold and the coin ---
    jsr menu_gold_write
    rep #$20
.a16
    ldx #MENU_BLK_CURRENCY
    ldy #MENU_CURRENCY_VRAM
    lda #(MENU_CURRENCY_COLS * 2)
    sta temp
    sep #$20
.a8
    lda #2
    sta temp + 2
    jsr slot_rect_upload

    jsl f:menu_list_paint       ; the party, three rows: see menu_list.s
    jsl f:menu_bars_upload      ; BG1, empty, for the cursor and the bar
    ; --- the cursor, the System's on BG1: see `system_cursors.s` ---
    lda #1
    sta temp + 3
    lda title_sel
    jsl f:menu_cmd_cursor
    jsl f:menu_exp_paint        ; the experience, which goes in sprites, and turns on
    lda #1
    sta menu_open
    rts
.endproc

; The menu, until the player closes it with B. Returns to the restored map,
; like the slot screen from the save point.
.proc menu_screen
.a8
.i16
    phb
    pea $8080                   ; the data bank, to bank 0's fast mirror:
    plb                         ; `phk` would give this bank, where there
    plb                         ; are no registers and no RAM
    sep #$20
    rep #$10
    stz title_sel               ; RM2k opens with the cursor on the first
    lda #0
    sta f:CM_DIRTY              ; no custom menu has overwritten the map yet
build:
    jsr menu_upload
wait:
    CALL0 wait_vblank
    CALL0 read_pad
    lda pad
    eor pad_prev
    and pad
    sta title_edges
    and #PAD_UP
    beq no_up
    lda title_sel
    bne uploads
    lda f:CM_ROWS               ; from the first, up wraps around
uploads:
    dec a
    jsr move
    bra wait
no_up:
    lda title_edges
    and #PAD_DOWN
    beq no_down
    lda title_sel
    inc a
    cmp f:CM_ROWS
    bcc low
    lda #0
low:
    jsr move
    bra wait
no_down:
    lda title_edges
    and #PAD_B
    beq no_close
    jmp close
no_close:
    lda pad_a
    beq wait
    lda pad_a_prev
    bne wait                    ; it was already held: not an edge
    lda title_sel
    jsr menu_enabled
    beq wait                    ; in gray: RM2k plays a sound and does nothing
    ; The row the cursor comes back to, and its command.
    lda title_sel
    sta f:CM_MENU_ROW
    jsl f:menu_row_cmd
    sta f:CM_MENU_CMD
    cmp #MENU_OPTIONS
    bcc not_custom
    ; A custom menu: its screen, and back with the cursor on its row.
    sbc #MENU_OPTIONS           ; the carry is set: the `cmp` said so
    jsl f:cm_from_menu
    jmp back_to_row
not_custom:
.if ::ORDER_SCREEN
    cmp #MENU_ORDER
    bne no_order
    jsl f:order_screen          ; order_screen.s
    jmp back_to_row
no_order:
.endif
.if ::STATUS_SCREEN
    cmp #MENU_STATUS
    beq for_whom
.endif
    cmp #MENU_EQUIPMENT
    beq for_whom
    cmp #MENU_SKILL
    bne no_equipment
for_whom:
    ; Skills, Equipment and Status: whom, on this same menu, and their screen —see
    ; `menu_whose_screen`—. B while choosing returns to the commands as
    ; they are; the screen returns to the menu with the cursor on the
    ; command, like `Scene_Menu`, except a switch skill, which closes it.
    jsl f:menu_choose
    cmp #$FF
    beq equipment_cancel
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda party, x
    jsl f:menu_whose_screen
    cmp #0
    bne used                    ; a switch skill: straight to the map
    jmp back_to_row
used:
    jmp close
equipment_cancel:
    lda f:CM_MENU_ROW
    sta title_sel
    jmp wait
no_equipment:
    lda f:CM_MENU_CMD
    bne no_items
    ; Items: B returns to the menu, and using one goes straight back to the
    ; map.
    jsr items_screen
    beq items_return
    jmp close
items_return:
    jmp back_to_row             ; a 2003 game's Item need not be the first
no_items:
    cmp #MENU_END
    bne save
    ; End Game: its screen, in `end_game.s`. "Yes" does not return —it
    ; ends in the reset—; "No" and B return to the menu with the cursor on the
    ; option, like `Scene::Pop`.
    jsl f:ending_screen
    jmp back_to_row
save:
    ; Save: the slot screen and, whether a slot is chosen or it is canceled,
    ; back to the menu with the cursor on "Save", like `Scene_Save` when it
    ; returns to `Scene_Menu`.
    lda #1
    jsl f:slots_screen
    cmp #$FF
    beq save_ready
    sta slot
    jsl f:save_game
save_ready:
back_to_row:
    lda f:CM_MENU_ROW
    sta title_sel
    jmp build
close:
    ; The B that closes and the earlier A are consumed: without this
    ; `request_menu` would see the edge in this same pass and the menu would
    ; open again.
    lda pad
    sta pad_prev
    lda pad_a
    sta pad_a_prev
    stz menu_open
    lda boot_frames
    sta nmi_seen
    ; The equipment may have changed: the pure parallel common events run on
    ; the next frame. See `compar_tick`.
    jsl f:compar_owe
    plb
    jsl f:menu_exp_close        ; what the menu sprites changed
    jsl f:screen_unerase        ; the map comes back even if an event erased it
    ; A custom menu overwrote much more than the menu: the map comes back
    ; as from a big picture. See `custom_menu.s`.
    jsl f:cm_dirty_take
    beq clean
    jsl f:big_back_far + FAST
    rtl
clean:
    CALL0 back_to_map
    rtl

; The cursor to the option given in A: erased from where it was and painted
; there.
move:
    pha
    stz temp + 3
    lda title_sel
    jsl f:menu_cmd_cursor
    pla
    sta title_sel
    lda #1
    sta temp + 3
    lda title_sel
    jsl f:menu_cmd_cursor
    rts
.endproc

; --- the actor choice --------------------------------------------------------
;
; `Scene_ActorTarget`, over the menu's bank: the party panel, and the System
; windows and bar on BG1, which belong to `actor_choice.s`. It is for the
; medicine `k` in `item_sel` —or, since 2026-10-13, for the skill the
; skills screen says, `sk_heal`—: A uses it on the row —`target_use`— and
; **stays**, with that row's HP repainted, which is what `UpdateItem` does.
; B returns. Whom to equip
; is not chosen here but on the menu itself: see `menu_choose`.
;
; Until 2026-09-21 A did nothing with a medicine: it was written when outside
; battle nobody could have HP below the maximum, and it stayed that way when
; battles lowered them. It is taro's "the sandwich does not heal from the
; menu".

.proc target_screen
.a8
.i16
    stz title_sel
redraw:
    lda #$80
    sta INIDISP
    stz HDMAEN
    stz TM
    jsr slot_bank_upload
    jsl f:tl_strip_menu + FAST  ; the names under the face slots
    jsl f:menu_party_paint      ; the four rows: see menu_list.s
    jsl f:target_upload
    lda #1
    sta temp + 3
    lda title_sel
    jsl f:target_bar
    jsl f:target_ppu_on         ; the screen on
wait:
    CALL0 wait_vblank
    CALL0 read_pad
    lda pad
    eor pad_prev
    and pad
    sta title_edges
    jsl f:target_locks          ; a skill on oneself or on the party: no arrows
    and #PAD_UP
    beq no_up
    lda title_sel
    beq wait
    dec a
    jsr move
    bra wait
no_up:
    lda title_edges
    and #PAD_DOWN
    beq no_down
    lda title_sel
    inc a
    cmp party_n
    bcs wait
    cmp #MENU_ROWS_PARTY
    bcs wait
    jsr move
    bra wait
no_down:
    lda title_edges
    and #PAD_B
    beq check_a
    lda #$FF                    ; B: nothing chosen
    rts
check_a:
    lda pad_a
    beq wait
    lda pad_a_prev
    bne wait                    ; it was already held: not an edge
    jsr actor_row
    jsl f:target_use            ; the medicine, or the skill: see `sk_heal`
    beq wait                    ; it did not work: RM2k plays a sound and does nothing
    ; A material can change a maximum, which the panel composes when it is
    ; drawn: the whole screen again, on the same row, as `Scene_ActorTarget`
    ; refreshes its whole window. And so does a use that changes the
    ; condition a row shows —a revival, a cure—: see menu_states.s.
    lda f:MED_FLAGS
    and #MED_MATERIAL
    bne whole
    jsl f:menu_states_changed
    beq medicine
whole:
    jmp redraw
medicine:
    ; The SP, which a medicine changes on its target and a skill on its
    ; user, and in the same vblank the row's HP: the use took away the
    ; current value.
    jsl f:target_sp_refresh     ; it returns in the vblank
    jsr actor_row
    sta temp
    lda title_sel
    sta temp + 2
    jsl f:menu_hp_write
    jsl f:target_count          ; and how many are left
    jmp wait

actor_row:
    rep #$20
.a16
    lda title_sel
    and #$00FF
    tax
    sep #$20
.a8
    lda party, x
    rts

move:
    pha
    stz temp + 3
    lda title_sel
    jsl f:target_bar
    pla
    sta title_sel
    lda #1
    sta temp + 3
    lda title_sel
    jsl f:target_bar
    rts
.endproc

; The actor choice for a heal, from the skills screen —`sk_heal`—, which
; runs with the data bank at 0 like the menu: nothing to restore.
ba_t_target:
    jsr target_screen
    rtl

