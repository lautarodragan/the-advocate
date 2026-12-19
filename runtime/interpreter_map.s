.segment "CODE"
.a8
.i16

; --- the interpreter: the map's tiles --------------------------------------
;
; Opcode handlers: the dispatch in `run_code`, in interpreter.s, jumps
; to each one with Y on its first operand, and each one returns to the loop
; with `jmp run_code::other` or ends the frame with `rts`.

; `TileSubstitution`: from now on, where the grid says such-and-such block,
; another one is drawn. The instruction carries **several** pairs because RM2k
; substitutes by tile number and here the unit is the 16x16 block, which
; carries both layers together: an RM2k tile can be in as many blocks as it
; has combinations with the other layer. Which ones was worked out by the
; converter, see `Substitutions` in Wally's substitutions.rs.
;
; The table is applied like easyrpg's `DoSubstitute`, which walks the whole
; translation and changes **the values** that are the old block, not the keys:
;
;   * every pair that today points to the outgoing one now points to the
;     incoming one, which is what makes substituting A→B and then B→A undo
;     the first instead of leaving two rules fighting;
;   * and if no key is the outgoing one, the pair is added, which is the
;     identity entry the table does not store so as not to take up room.
.proc op_tile_sub
.a8
.i16
    lda [code_ptr], y           ; how many pairs the instruction carries
    iny
    sta sub_remain
other_pair:
    sep #$20
.a8
    lda sub_remain
    beq sub_ready
    dec a
    sta sub_remain
    rep #$20
.a16
    lda [code_ptr], y           ; the outgoing block
    sta sub_of
    iny
    iny
    lda [code_ptr], y           ; and the incoming one
    sta sub_a
    iny
    iny
    jsr sub_layers              ; which of the window's layers this changes
    stz sub_has
    ldx #$0000
walk_sub:
    cpx sub_n
    beq add_sub
    lda f:sub_key, x
    cmp sub_of
    bne not_key
    inc sub_has
not_key:
    lda f:sub_value, x
    cmp sub_of
    bne continues_sub
    lda sub_a
    sta f:sub_value, x
continues_sub:
    inx
    inx
    bra walk_sub
add_sub:
    lda sub_has
    bne other_pair              ; the key was already there, and the loop set its value
    lda sub_n
    cmp #(SUB_MAX * 2)
    bcs other_pair              ; it does not fit and is not drawn: the converter
    tax                         ; says which maps can get here, see SUB_MAX
    lda sub_of
    sta f:sub_key, x
    lda sub_a
    sta f:sub_value, x
    txa
    inc a
    inc a
    sta sub_n
    bra other_pair
sub_ready:
    ; And the window is redrawn by `sub_bulk`, at the end of this tick,
    ; with the layers `sub_layers` marked in `SUB_WANT`.
    jmp run_code::other

.endproc

; Which of the window's layers a pair changes: wherever the outgoing block
; shows, the incoming one will —see `op_tile_sub`—, so the layer of the
; tilemap changes if one of its four words differs between the two blocks'
; records. A bit in `SUB_WANT` per layer, which `sub_bulk` builds and the
; vblank uploads: a substitution of a lower tile usually leaves the upper
; layer's words as they were, and then only half the window goes up. A
; block substituted for itself —the control of `test_substitution.py`—
; marks none.
;
; The records are read with the data bank at theirs, `blocks_ptr`'s: a
; record does not cross a bank —the table lives behind the grid, in one—.
; A16 in and out; Y, the operand's cursor, comes back as it was.
.proc sub_layers
.a16
.i16
    phy
    lda sub_of
    cmp sub_a
    beq done
    asl a
    asl a
    asl a
    asl a                       ; 16 bytes a record: see `build_column`
    clc
    adc blocks_ptr
    tax
    lda sub_a
    asl a
    asl a
    asl a
    asl a
    clc
    adc blocks_ptr
    tay
    phb
    sep #$20
.a8
    lda blocks_ptr + 2
    pha
    plb
    rep #$20
.a16
    ; Bytes 0 to 7 are the background's four words, 8 to 15 the upper
    ; layer's: `blocks8_ptr` is this same table eight bytes on.
    lda a:0, x
    cmp a:0, y
    bne background
    lda a:2, x
    cmp a:2, y
    bne background
    lda a:4, x
    cmp a:4, y
    bne background
    lda a:6, x
    cmp a:6, y
    beq upper
background:
    sep #$20
.a8
    lda f:SUB_WANT
    ora #SUB_BG
    sta f:SUB_WANT
    rep #$20
.a16
upper:
    lda a:8, x
    cmp a:8, y
    bne above
    lda a:10, x
    cmp a:10, y
    bne above
    lda a:12, x
    cmp a:12, y
    bne above
    lda a:14, x
    cmp a:14, y
    beq compared
above:
    sep #$20
.a8
    lda f:SUB_WANT
    ora #SUB_ABOVE
    sta f:SUB_WANT
    rep #$20
.a16
compared:
    plb
done:
    ply
    rts
.endproc

; `StoreTerrainID`: a cell's terrain into a variable.
;
; **The terrain comes from the lower layer's tile**, not the upper one's
; —"RPG_RT always uses the terrain of the first lower tile"—, so here it comes
; from the block, which is what the ROM has: the converter already put the
; terrain into the block's key, and emitted one byte per block. And since it
; comes from the block, a `TileSubstitution` in effect changes it, which is
; what `GetTerrainTag` does by going through `map_info.lower_tiles`.
;
; A map with a single terrain —all 328 in this game— carries no table:
; `TERRAIN_PLANE` answers. Outside the map `TERRAIN_OUTSIDE` answers, which is
; the terrain of the **first tile of the ChipSet** and not that of any cell.
.proc op_terrain
.a8
.i16
    lda [code_ptr], y           ; the mode: 0 the written cell, 1 by variable,
    iny                         ; with VAR_REFRESH on top
    sta temp
    rep #$20
.a16
    lda [code_ptr], y
    sta cell_x
    iny
    iny
    lda [code_ptr], y
    sta cell_y
    iny
    iny
    lda [code_ptr], y           ; the slot where it is stored, a word: it
    iny                         ; waits on the stack, under the cursor
    iny
    pha
    sep #$20
.a8
    phy
    lda temp
    and #<~VAR_REFRESH
    beq terrain_cell
    ; By variable: what came in the opcode is two slots, and they are read now
    ; —it is the `ValueOrVariable` of `CommandStoreTerrainID`—.
    rep #$20
.a16
    lda cell_x
    jsr var_read
    sta cell_x
    lda cell_y
    jsr var_read
    sta cell_y
    sep #$20
.a8
terrain_cell:
    rep #$20
.a16
    lda cell_x                  ; `IsValid`: outside the map it answers the
    bmi terrain_outside         ; first tile's, not the neighboring cell's
    cmp map_width
    bcs terrain_outside
    lda cell_y
    bmi terrain_outside
    cmp map_height
    bcs terrain_outside
    sep #$20
.a8
    ldx map_ofs
    lda f:map_table + M_TERRAIN_PLANE, x
    bne terrain_set             ; a single terrain in the whole map
    jsr cell_ptr
    rep #$20
.a16
    lda [cells_ptr]             ; which block the cell is, already substituted
    and cell_mask
    jsr cell_replaced
    sta temp + 2
    ; The table lives outside bank 0, so it is read with a 24-bit pointer, and
    ; the only free one here is `cells_ptr` —which has already been used and
    ; is temporary anyway: everyone repositions it before reading—.
    ldx map_ofs
    lda f:map_table + M_PTR_BLOCK_TERRAIN, x
    sta cells_ptr
    sep #$20
.a8
    lda f:map_table + M_PTR_BLOCK_TERRAIN + 2, x
    sta cells_ptr + 2
    ldy temp + 2
    lda [cells_ptr], y
    bra terrain_set
terrain_outside:
    sep #$20
.a8
    ldx map_ofs
    lda f:map_table + M_TERRAIN_OUTSIDE, x
terrain_set:
    sta temp + 2                ; `var_write` takes it from here
    stz temp + 3
    lda temp                    ; the mode, which carries the refresh bit:
    asl a                       ; `cell_ptr` and `cell_replaced` do not
    rep #$20                    ; touch `temp`. Into the carry
.a16
    lda 3,s                     ; the slot, under the cursor
    jsr var_write               ; with its refresh, if the mode asks for it
.a8
    ply
    plx                         ; the slot, dropped: X reaches the loop free
    jmp run_code::written

.endproc

; `StoreEventID`: the RM2k id of the event at a cell into a variable, or 0
; if none stands there: `CommandStoreEventID`. The operands are
; `op_terrain`'s —the mode, with VAR_REFRESH on top, the cell or the two
; slots that hold it, and the slot it goes to— and then how many events the
; map has and their ids by index, which the compiler writes: the console
; knows its events by index only. `Game_Map::GetEventAt` looks from the last
; event to the first, erased or not, and so does this, over `ev_pos_buf`:
; the twins past the console's RAM are not looked at —see `twin_table`—.
; Ib's pushed statues are asked about so.
.proc op_event_at
.a8
.i16
    lda [code_ptr], y           ; the mode
    iny
    sta temp
    rep #$20
.a16
    lda [code_ptr], y
    sta cell_x
    iny
    iny
    lda [code_ptr], y
    sta cell_y
    iny
    iny
    lda [code_ptr], y           ; the slot it goes to: on the stack, under
    iny                         ; the cursor
    iny
    pha
    phy                         ; on how many ids follow
    sep #$20
.a8
    lda temp
    and #<~VAR_REFRESH
    beq look
    ; By variable: the two slots are read now, `ValueOrVariable`.
    rep #$20
.a16
    lda cell_x
    jsr var_read
    sta cell_x
    lda cell_y
    jsr var_read
    sta cell_y
look:
    rep #$20
.a16
    stz temp + 2                ; nobody: 0
    lda ev_total
    asl a
    asl a                       ; times EV_STRIDE
.assert EV_STRIDE = 4, error, "op_event_at multiplies by four by hand"
    tax
    bra next
other:
    lda ev_pos_buf + 0, x
    cmp cell_x
    bne next
    lda ev_pos_buf + 2, x
    cmp cell_y
    beq found
next:
    dex
    dex
    dex
    dex                         ; EV_STRIDE
    bpl other
    bra done
found:
    ; Its id is the index's word after the count: the cursor plus one plus
    ; the index times two, which is X halved.
    txa
    lsr a
    sec                         ; the count's byte
    adc 1,s                     ; the cursor
    tay
    lda [code_ptr], y
    sta temp + 2
done:
    ; Past the ids: the cursor plus one plus two per event.
    ply
    lda [code_ptr], y
    and #$00FF
    asl a
    sta cell_x                  ; read already: free
    tya
    sec                         ; the count's byte
    adc cell_x
    tay
    sep #$20
.a8
    lda temp                    ; the mode, which carries the refresh bit,
    asl a                       ; into the carry
    rep #$20
.a16
    pla                         ; the slot
    jsr var_write               ; with its refresh, if the mode asks for it
.a8
    jmp run_code::written
.endproc

; `ChangeEncounterSteps`: only the entry point. The body is `encounter_steps`,
; outside bank 0, which reads its operands and advances the cursor itself.
.proc op_encounter_steps
    jsl f:encounter_steps
    jmp run_code::other

.endproc

; `ChangePBG`: only the entry point, like the one above. The body is
; `pano_change`, in pano.s, which reads the rest of its operands.
.proc op_panorama
    lda [code_ptr], y
    iny
    jsl f:pano_change
    jmp run_code::other
.endproc

; `ChangeMapTileset`: only the entry point. The body is `tileset_change`, in
; tileset.s, which reads its operand; a cartridge with no map that swaps its
; ChipSet assembles none, and the operand is skipped here.
.proc op_change_tileset
.ifdef tileset_variants
    jsl f:tileset_change
.else
    iny                         ; the variant
.endif
    jmp run_code::other
.endproc
