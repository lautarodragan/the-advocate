.segment "CODE"

; Uploads pose A of the NPC in row Y, unless it is the one already in VRAM.
;
; It came out of `refresh_npc`, which was the only one that needed it, the
; day there was a second one: `animate_still`. `npc_row` has to hold the
; same row as Y, which is how it came in.
.proc upload_npc_pose
.a8
.i16
    ; The row's tile is fixed —it is its slot— and what changes are the slot's
    ; tiles, which are queued here and go up in the next vblank with the OAM.
    cmp npc_buf + 12, y
    bne changes
    rts
changes:
    sta npc_buf + 12, y
    sta temp                    ; the pose

    ; The pointer to the pose, from `npc_poses`: twelve three-byte pointers per
    ; animated character, that is (k * 12 + pose) * 3.
    lda npc_buf + 9, y
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; times four
    sta temp + 2
    asl a
    asl a
    asl a                       ; times thirty-two
    clc
    adc temp + 2                ; thirty-six per character
    sta temp + 2
    lda temp
    and #$00FF
    sta temp
    asl a
    clc
    adc temp                    ; the pose times three
    clc
    adc temp + 2
    tay
    lda [poses_ptr], y
    sta vq_src
    sep #$20
.a8
    iny
    iny
    lda [poses_ptr], y
    sta vq_src + 2

    ; The destination: its slot, which is the row's tile times sixteen words
    ; from where the sprite bank starts. In a map with a cache of slots, the
    ; one it got, if it has one: if not, the pose waits in +12 for when it
    ; comes into view. See cache_slots.s.
    ldy npc_row
    lda f:SHARE_N
    bpl fixed_slot
    jsl f:cache_dest + FAST
    bcc queue
    rts
fixed_slot:
    lda npc_buf + 7, y
    and #$01                    ; bit 8 of the tile lives in the attributes
    xba
    lda npc_buf + 6, y
    rep #$20
.a16
    asl a
    asl a
    asl a
    asl a                       ; sixteen words per tile
    ldx map_ofs
    clc
    adc f:map_table + M_VRAM_SPRITE, x
    sta vq_dest
    sep #$20
.a8
queue:
    jsr vram_queue
    bne ready
    ; The queue was full: it is asked for again next frame. And if it is a
    ; still one that animates, `animate_still` has to look at it then.
    ldy npc_row
    lda #$FF
    sta npc_buf + 12, y
    lda npc_buf + 13, y
    bpl ready
    jsr still_touched
ready:
    rts
.endproc

; What hot-swapped poses leave behind after the bank is restored: each slot
; now holds the pose the converter left in the cartridge, not the one its NPC
; had been showing. `load_sprite` fixes the hero's —it leaves
; `hero_pose_vram` at $FF— and the NPCs' live in `npc_buf + 12`, which is the
; only part of that table this touches: it is a shadow of what is in VRAM,
; not game state.
;
; With `POSE_OWED` no pose matches, so each row's next `upload_npc_pose` queues
; it again. Without this the shadow would lie and an NPC that was already in its
; pose would keep the cartridge's forever. The pose stays under the mark: the
; tick's OAM uploads it with the screen still off, `poses_back` in oam.s.
;
; A still row keeps its own: the bank brought it back.
.proc npc_poses_forget
.a8
.i16
    jsr still_touched           ; and the still ones that animate ask again
    ldy #$0000
other:
    cpy npc_total               ; comes in bytes, not rows
    beq ready
    lda npc_buf + 9, y
    cmp #NPC_STILL
    beq :+
    lda npc_buf + 12, y
    ora #POSE_OWED
    sta npc_buf + 12, y
:   rep #$20
.a16
    tya
    clc
    adc #NPC_STRIDE
    tay
    sep #$20
.a8
    bra other
ready:
    lda #1
    sta f:rows_owed
    sta refresh
    rts
.endproc

; Sets the row of the NPC in slot X to where the event is now: the position in
; pixels, the key it is sorted by, and the tile of the pose that is due.
;
; The first thing it does is copy what it needs out of the slot, and only
; after that does it use X for something else. It is longer to read and much
; harder to break: three routines are called inside and all of them use
; indexes.
.proc refresh_npc
.a8
.i16
    stx slot_at
    jsl f:slot_npc + FAST         ; `event_npc`, remembered in the slot
    sty npc_row
    cpy #$FFFF
    bne has_row
    rts                         ; the event has no graphic: nothing to move
has_row:

    ; Where it is, in pixels: the cell times sixteen, minus what the step in
    ; progress has left at WALK_SPEED per frame.
    rep #$20
.a16
    stz jump_height
    lda route_ev + 0, x
    and #$00FF
    asl a
    asl a                       ; EV_STRIDE bytes per event
.assert EV_STRIDE = 4, error, "refresh_npc multiplies by four by hand"
    tay
    lda ev_pos_buf + 0, y
    asl a
    asl a
    asl a
    asl a
    sta npc_px
    lda ev_pos_buf + 2, y
    asl a
    asl a
    asl a
    asl a
    sta npc_py
    lda route_ev + 6, x         ; +7, on top: whether there is a step in progress
    and #$FF00
    bne with_step_npc
    ; Is it jumping? Then the cell is the destination and the drawing lags
    ; behind, with the arc on top. The sort key comes from the position
    ; **without** the arc: it is `GetScreenY(false)`, so whoever is in the air
    ; does not move ahead.
    lda route_ev + 12, x        ; +13, on top
    and #$FF00
    beq stands
    sep #$20
.a8
    lda route_ev + 13, x
    sta jump_remain
    lda route_ev + 14, x
    sta jump_dx
    lda route_ev + 15, x
    sta jump_dy
    jsr event_cell              ; its cell in cell_x/cell_y
    jsr jump_npc_position
    jsr jump_height_of
    rep #$20
.a16
    bra set
with_step_npc:

    ; The direction of the step, which is separate from which way it faces:
    ; with its facing locked —the droids on map 2— it goes up facing down. By
    ; table, because diagonally both axes have to be discounted: the pixels
    ; left are subtracted along the step's direction, so whoever is going
    ; right is still drawn to the left of its cell. X stops being the slot.
    lda route_ev + 22, x        ; how much it has left, at 256 per cell: to
    lsr a                       ; pixels, dropping the sixteenths
    lsr a
    lsr a
    lsr a
    sta temp
    lda route_ev + 30, x
    and #$00FF
    tax
    lda f:step_dx_table, x      ; a byte, and the next one over it
    and #$00FF
    beq no_dx_npc
    cmp #$0080                  ; $FF, that is, to the left: C
    lda temp
    bcs more_px
    eor #$FFFF
    sec                         ; the subtraction
    bra put_px
more_px:
    clc
put_px:
    adc npc_px
    sta npc_px
no_dx_npc:
    lda f:step_dy_table, x
    and #$00FF
    beq set
    cmp #$0080                  ; it came from below: it still has to go up
    lda temp
    bcs more_py
    eor #$FFFF
    sec
    bra put_py
more_py:
    clc
put_py:
    adc npc_py
    sta npc_py
    bra set
stands:
    ; On its cell. If its row is there already, with no arc left from a jump,
    ; only its pose can change: its place in the table is the one it has.
    ldy npc_row
    lda npc_px
    cmp npc_buf + 0, y
    bne set
    lda npc_py
    cmp npc_buf + 2, y
    bne set
    eor npc_buf + 4, y
    and #$0FFF                  ; and the key it is sorted by
    bne set
    lda npc_buf + 11, y
    and #$00FF
    bne set
    sep #$20
.a8
    bra has_place
.a16
set:
    ; Into the row: the position, the key with the layer it already had, and how
    ; much to raise the drawing, without touching the key.
    ldy npc_row
    lda npc_px
    sta npc_buf + 0, y
    lda npc_py
    sta npc_buf + 2, y
    eor npc_buf + 4, y
    and #$0FFF                  ; the layer stays; the Y is replaced
    eor npc_buf + 4, y
    sta npc_buf + 4, y
    sep #$20
.a8
    lda jump_height
    sta npc_buf + 11, y
    jsr fit_npc                 ; and the row, to wherever it belongs now

has_place:
    ldx slot_at
    ldy npc_row
    ; The pose: which way it faces times three, plus the cycle's column.
    ; Column 3 draws the same as column 1, which is how RM2k builds a cycle of
    ; four out of three columns.
    lda route_ev + 8, x
    cmp #ROUTE_EV_NO_FACE
    bne has_dir
    lda npc_buf + 10, y         ; has not turned yet: faces where its page says
has_dir:
    ; And if it is the one facing the hero, where the turn says: its slot is
    ; free, because with a route running it does not turn. See
    ; `turn_fire`.
    pha
    lda f:TURN_EV
    cmp npc_buf + 8, y
    bne no_turn
    pla
    lda f:TURN_DIR
    pha
no_turn:
    pla
    sta temp
    asl a
    clc
    adc temp                    ; times three
    sta temp
    lda route_ev + 10, x
    cmp #$03
    bne no_adjust
    lda #$01
no_adjust:
    clc
    adc temp                    ; the pose, 0 to 11
    ; A still row has no bank of poses to upload from: one that routes only
    ; turn, in a map with a cache, asks for another still pose instead. See
    ; `still_turn`.
    xba                         ; the pose waits in B
    lda npc_buf + 9, y
    cmp #NPC_STILL
    beq still_row
    xba
    jmp upload_npc_pose
still_row:
    xba
    jsl f:still_turn + FAST
    rts
.endproc

; Puts row `npc_row` where it belongs now, with the table already sorted:
; see `fit_far`, in bank 1. Rows planted out of their place go first, and
; this one with them: see `npc_settle_row`.
.proc fit_npc
.a8
.i16
    lda f:npc_late_n
    beq sorted
    jsl f:npc_settle_row
sorted:
    jsl f:fit_far + FAST            ; see MEMSEL
    rts
.endproc
