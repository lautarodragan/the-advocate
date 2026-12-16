.segment "FAR3"

; --- the items screen -----------------------------------------------------------
;
; `Scene_Item`: at the top the description of the highlighted item, below the
; inventory list with how many there are. The text —name and two lines of
; description per item— goes in ASCII in `item_texts`. The geometry comes
; from `rm2k-snes-screens`.
;
; The screen is written **whole** on each change, like the equipment and
; shop screens, with `text_screens.s`'s writers; what that means —only the
; rows that changed get composed, and the screen goes from one to the other
; at once— is `text_layer.s`. So moving the cursor or scrolling the list
; leaves the screen on: until 2026-09-30 a scroll repainted the list
; straight into VRAM with the screen off, which was a black frame and the
; windows uploaded again. Until 2026-10-03 the font was a tile bank of its
; own, each letter in two cells.
;
; The windows and the cursor —the System's bar— go on BG1, and belong to
; `screen_bank.s`: the BG2 text knows nothing about them.
;
; The list is built on entering: the items there are and that this ROM knows,
; in number order like `Game_Party`, stored as their place `k` in the
; converter's tables, in `FAR_ITEM_LIST`. How many there are, the first one
; visible and the cursor go in borrowed variables: `pick_n`, `pick_sel` and
; `title_sel`. The choice cannot be open with the menu —the menu does not
; open with a message up— so its bytes are free; `pick_cancel` serves as
; scratch, and `pick_table` is where the text writers write.
;
; **A `k` is a word**, since 2026-10-15: ABL's whole game carries 264 items.
; The list holds one per two bytes, and it took over the 256 bytes the
; shop's had right after it —`FAR_SHOP`, which went to the battle's—, so it
; still holds 255: `pick_n` is a byte, and the items past it are not listed.
ITEM_LIST_MAX = 255
.pushseg
.segment "FARBSS"
far_item_list: .res 2 * ITEM_LIST_MAX
.popseg

; The `k` of the item the screen is on: the one under the cursor when A is
; pressed, which the actor choice and `medicine_use` read. Until 2026-10-15
; it was `pick_edges`, a byte.
.pushseg
.segment "BSS"
item_sel: .res 2
.popseg

; A: a place in the list. Returns with X = its `k`. Only A and X.
.proc item_from_list
.a8
.i16
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:$7E0000 + FAR_ITEM_LIST, x
    tax
    sep #$20
.a8
    rts
.endproc

; X: a `k`. Returns with A = how many of that item there are. Clobbers X.
.proc item_count
.a8
.i16
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:item_id, x
    clc
    adc #FAR_ITEMS
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    lda WMDATA
    rts
.endproc

; The list, into `FAR_ITEM_LIST`, and how many there are into `pick_n`.
.proc items_build_list
.a8
.i16
    stz pick_n
    ldx #1
other:
    rep #$20
.a16
    txa
    clc
    adc #FAR_ITEMS
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    lda WMDATA
    beq next
    lda pick_n
    cmp #ITEM_LIST_MAX
    bcs ready                   ; full: the rest are not listed
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:item_k, x
    cmp #$FFFF
    beq unknown                 ; one this ROM does not know how to show
    pha
    lda pick_n
    and #$00FF
    asl a
    tax
    pla
    sta f:$7E0000 + FAR_ITEM_LIST, x
    sep #$20
.a8
    inc pick_n
unknown:
    sep #$20
.a8
    plx
next:
    inx
    cpx #ITEMS_N
    bcc other
ready:
    rts
.endproc


; The whole screen's text, written to the text layer: the description of
; the item under the cursor and the visible rows. With the list empty it stays blank.
.proc items_compose
.a8
.i16
    lda #255
    sta comp_dup + 3            ; `scr_text` without a cap
    jsl f:tl_clear + FAST       ; `scr_clear`
    lda pick_n
    beq ready
    ; --- the description: texts 3k + 1 and 3k + 2, in white ---
    lda title_sel
    jsr item_from_list
    rep #$20
.a16
    stx temp + 2
    txa
    asl a
    clc
    adc temp + 2
    inc a
    tax
    lda #SCR_DESC_POS
    sta pick_table
    sep #$20
.a8
    stz temp + 1
    phx
    jsl f:tl_text + FAST        ; `scr_text`
    plx
    inx
    rep #$20
.a16
    lda #(SCR_DESC_POS + 128)
    sta pick_table
    sep #$20
.a8
    jsl f:tl_text + FAST        ; `scr_text`
    ; --- the visible rows ---
    lda #0
row:
    pha
    clc
    adc pick_sel
    bcs ends
    cmp pick_n
    bcs ends                    ; no more items
    pla
    pha
    jsr items_row_paint
    pla
    inc a
    cmp #ITEM_ROWS
    bcc row
    rts
ends:
    pla
ready:
    rts
.endproc

; Screen row A, which has to have an item: the name, the colon and the
; quantity, in gray if A does not use it. The cursor is not text: see
; `items_bar`.
.proc items_row_paint
.a8
.i16
    sta pick_cancel             ; the row
    clc
    adc pick_sel                ; its place in the list
    jsr item_from_list
    phx                         ; its `k`, for the name and the quantity
    ; --- the color: gray if A does not use it ---
    lda f:item_use, x
    and #1
    eor #1
    sta temp + 1
    ; --- the name, text 3k ---
    lda pick_cancel
    rep #$20
.a16
    and #$00FF
    xba
    lsr a                       ; two rows of cells, 128 bytes
    clc
    adc #ITEM_LIST_POS
    tay                         ; the row, for the quantity
    clc
    adc #(ITEM_NAME_COL * 2)
    sta pick_table
    pla                         ; the `k`
    pha
    sta temp + 2
    asl a
    clc
    adc temp + 2
    tax
    phy
    sep #$20
.a8
    jsl f:tl_text + FAST        ; `scr_text`
    ; --- the colon and the quantity, in two digits ---
    rep #$20
.a16
    pla
    clc
    adc #SCR_TWO_POINTS
    sta pick_table
    sep #$20
.a8
    lda #$3A                    ; ':'
    jsl f:tl_letter + FAST      ; `scr_glyph`
    plx                         ; the `k`
    jsr item_count
    cmp #100
    bcc fits
    lda #99
fits:
    sta comp_dup
    stz comp_dup + 1
    lda #2
    sta comp_dup + 2
    jsl f:tl_number + FAST      ; `scr_number`
    rts
.endproc

; The screen row the bar is drawn on, $FF none: the bar follows the cursor
; only when the text has caught up with it, `items_bar_follow`.
.pushseg
.segment "FARBSS"
items_bar_drawn: .res 1
.popseg

; The cursor on its row, if the list has any, with the screen off.
.proc items_bar_on
.a8
.i16
    lda #$FF
    sta f:items_bar_drawn
    lda pick_n
    beq none
    lda #1
    sta temp + 3
    lda title_sel
    sec
    sbc pick_sel
    sta f:items_bar_drawn
    jsl f:items_bar
none:
    rts
.endproc

; In the vblank: the bar from the row it is drawn on to the cursor's, if
; they differ. Only once the text shows the cursor's item —`tl_settled`, see
; the loop—: until 2026-12-15 the bar moved in the vblank after the press
; and the description and the list arrived some frames later, the
; equipment's and the shop's old trouble.
.proc items_bar_follow
.a8
.i16
    lda pick_n
    beq none
    lda title_sel
    sec
    sbc pick_sel
    cmp f:items_bar_drawn
    beq none                    ; where it is: the list scrolled under it
    pha
    lda f:items_bar_drawn
    cmp #$FF
    beq painted_off
    stz temp + 3
    jsl f:items_bar             ; the bar off
painted_off:
    lda #1
    sta temp + 3
    pla
    sta f:items_bar_drawn
    jsl f:items_bar
none:
    rts
.endproc

; The whole screen with the screen off: the bank, the windows, the text and
; the cursor. It is how the screen is entered, and how it comes back from the
; actor choice, which used the VRAM.
.proc items_view
.a8
.i16
    lda #$80
    sta INIDISP
    stz HDMAEN
    stz TM
    jsl f:items_screen_upload
    jsr items_compose
    CALL0 scr_upload
    jsr items_bar_on
    jsl f:items_ppu_on
    rts
.endproc

; The items screen, until the player goes back with B —A = 0, to the menu— or
; uses an item —A = 1: RM2k goes straight back to the map,
; `PopUntil(Scene::Map)`—.
.proc items_screen
.a8
.i16
    jsr items_build_list
    stz title_sel
    stz pick_sel
    jsr items_view
    lda #1
    sta menu_open
wait:
    CALL0 wait_vblank
    CALL0 read_pad                ; the pad before the DMA: see the equipment screen
    ; The bar goes where the cursor is in the vblank the text's tilemap goes
    ; up in, or once the text has nothing left to change —`tl_settled`,
    ; asked before `tl_vblank`, which empties what it looks at—, and before
    ; the text's uploads, the longest DMA of the frame. So `scr_upload`'s
    ; order, the tilemap before the tiles, and not `tl_map_after`'s: a
    ; tilemap that went up after `tl_settled` said no would show the text a
    ; frame before its bar.
    jsl f:tl_settled + FAST
    bcc bar_waits
    jsr items_bar_follow
bar_waits:
    jsl f:tl_map + FAST
    jsl f:tl_vblank + FAST
    jsl f:tl_work + FAST
    lda pad
    eor pad_prev
    and pad
    sta title_edges
    and #PAD_UP
    beq no_up
    lda title_sel
    beq wait                    ; RM2k does not wrap around in a list
    dec a
    jsr move
    bra wait
no_up:
    lda title_edges
    and #PAD_DOWN
    beq no_down
    lda title_sel
    inc a
    cmp pick_n
    bcs wait
    jsr move
    bra wait
no_down:
    lda title_edges
    and #PAD_B
    beq check_a
    lda #0
    rts
check_a:
    lda pad_a
    beq wait
    lda pad_a_prev
    bne wait                    ; it was already held: not an edge
    lda pick_n
    beq wait                    ; the list is empty
    lda title_sel
    jsr item_from_list
    stx item_sel                ; its `k`
    lda f:item_use, x
    and #1
    beq wait                    ; grayed out: RM2k plays a sound and does nothing
    lda f:item_use, x
    and #4
    beq from_switch
    ; A medicine: the actor choice, and back to the list with the cursor where
    ; it was. The choice uses `title_sel`, so it is saved.
    lda title_sel
    pha
    lda pick_sel
    pha
    jsr target_screen
    pla
    sta pick_sel
    pla
    sta title_sel
    ; The list again, which is `Scene_Item::Continue`: the medicine may have
    ; been used up entirely. A cursor left outside goes to the last one, the
    ; `SetIndex(min(index, item_max - 1))` over there, and the view follows it.
    jsr items_build_list
    lda pick_n
    beq empty
    lda title_sel
    cmp pick_n
    bcc cursor_ready
    lda pick_n
    dec a
    sta title_sel
    bra cursor_ready
empty:
    stz title_sel
cursor_ready:
    lda title_sel
    cmp pick_sel
    bcs view_list
    sta pick_sel
view_list:
    jsr items_view
    jmp wait
from_switch:
    ; A switch item: `ConsumeItemUse` —`item_spend`, X is its `k`—, the
    ; switch turned on and straight to the map. `set_switch` asks for the
    ; page refresh, which is the `SetNeedRefresh(true)` over there.
    jsl f:item_spend
    rep #$20
.a16
    lda item_sel
    asl a
    tax
    lda f:item_switch, x        ; lives in RODATA: see the converter
    sta temp
    sep #$20
.a8
    lda #1
    CALL0 set_switch
    lda #1
    rts

; The cursor to the place given in A, and the view following it. The text is
; recomposed for the next vblanks' uploads, and the bar follows it when it is
; up —`items_bar_follow`—: the screen stays on.
move:
    sta title_sel
    cmp pick_sel
    bcs not_above
    sta pick_sel                ; it scrolls up
    bra moved
not_above:
    sec
    sbc pick_sel
    cmp #ITEM_ROWS
    bcc moved
    lda title_sel
    sec
    sbc #(ITEM_ROWS - 1)
    sta pick_sel                ; it scrolls down
moved:
    jmp items_compose
.endproc

; The inventory's list and building it, for the shop and the equipment, which
; live in other banks: `ti_sell_list` and `eq_from_list` call them.
; From the battle, whose data bank is $7E, as the bridges in
; battle_bridges.s: it sets bank 0's and puts the caller's back.
ba_t_list:
    phb
    pea $8080                   ; the data bank, to bank 0's fast mirror:
    plb                         ; `phk` would give this bank, where there
    plb                         ; are no registers and no RAM
    jsr item_from_list
    plb
    rtl
ba_t_build:
    phb
    pea $8080                   ; the data bank, to bank 0's fast mirror:
    plb                         ; `phk` would give this bank, where there
    plb                         ; are no registers and no RAM
    jsr items_build_list
    plb
    rtl
