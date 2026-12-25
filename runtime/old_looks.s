; --- the look a row had, while its new pose waits its turn ----------------------
;
; A route's `change_graphic` and a page that dresses a walker give its row
; another character and another palette at once, but the palette is seen when the
; objects go up, which is always, and the pose when `vram_queue` gets to it,
; which with many changing on one frame is a vblank or two later. Until
; 2026-12-25 the row was drawn meanwhile in its old pose with the new one's
; colours; and one that was not drawn before, in whatever its slot had. In a map
; with a cache of slots a still row has this from `cache_was_note`, which draws
; the old key; here the pose lands on the only slot the row has, so there is
; nothing to go back to but its colours, in the objects.
;
; So the row takes its new look at once, as always, and `old_look_note` notes
; the palette it had, or that it was not drawn. The tick's objects are built
; with the new one, which is right if the pose goes up with them: only the
; vblank knows, when `vram_drain` leaves some behind —by count or by the
; clock—. Then `old_looks_back` gives the objects whose pose stayed their old
; palette, or takes them off the screen, straight in OAM. **It runs only in a
; vblank that leaves poses behind with a look noted**: any other pays nothing,
; and one that leaves some behind with none noted, a read and a branch.
;
; What it does not cover: a ninth look on the screen changing at once; a vblank that ends
; its poses past `OLD_LOOKS_LATEST`, which writes nothing more; and a map with a
; cache of slots, whose tables are where the notes are kept —see `OLD_LOOKS` in
; far_ram.s—. Those are seen for that frame as they were before.

; The last line `old_looks_back` starts on: where the poses may end.
OLD_LOOKS_LATEST = VBLANK_WRITES_END

.pushseg
.segment "LOOSE_old_looks"
.a8
.i16

; Nobody waits: from `load_sprite`, whose poses are the bank's, after
; `cache_load`, which says whether the tables are the cache's. X is lost.
.proc old_looks_forget
.a8
.i16
    lda #0
    sta f:OLD_LOOKS_N
    sta f:OLD_BACK_N
    lda f:SHARE_N
    bmi cached
    lda #$FF
    ldx #(OLD_LOOKS_MAX - 1) * 2
each:
    sta f:OLD_LOOKS, x
    dex
    dex
    bpl each
cached:
    rtl
.endproc

; Row Y is about to take the palette in A, in bits 1 to 3, with a pose that has
; to go up: before it is written. Keeps A, X, Y and `temp`.
.proc old_look_note
.a8
.i16
    phx
    pha
    lda f:SHARE_N
    bpl no_cache
    jmp cached                  ; the tables are the cache's
no_cache:
    rep #$20
.a16
    lda temp
    pha
    lda temp + 2
    pha
    sep #$20
.a8
    ; Off the screen nobody sees it, and the notes are few: the same discard
    ; as `build_oam`'s and `place_npc`'s, but for the arc of a jump. In a map
    ; that loops everyone counts as on it.
.ifdef wrap_maps
    ldx wrap_axes
    bne on_screen
.endif
    rep #$20
.a16
    lda npc_buf + 0, y
    sec
    sbc screen_x
    clc
    adc #(32 - SPRITE_OFF_X)
    cmp #(256 + 32)
    bcs off_screen
    lda npc_buf + 2, y
    sec
    sbc camera_y
    clc
    adc #(32 - SPRITE_OFF_Y)
    cmp #(224 + 32)
off_screen:
    sep #$20                    ; does not touch the carry
.a8
    bcs done
on_screen:
    lda npc_buf + 14, y
    dec a                       ; drawn: as `build_oam` looks at it
    cmp #(TRANSP_HIDDEN * 2)
    lda #$FF                    ; does not touch the carry
    bcs has
    lda npc_buf + 7, y
    and #$0E
    cmp 5, s                    ; the new one, which `pha` left
    beq done                    ; the same colours: a pose a frame late
has:
    sta f:OLD_T_PALETTE
    ldx #(OLD_LOOKS_MAX - 1) * 2
noted:
    lda f:OLD_LOOKS, x
    cmp npc_buf + 8, y
    beq again
    dex
    dex
    bpl noted
    ldx #(OLD_LOOKS_MAX - 1) * 2
free:
    lda f:OLD_LOOKS, x
    cmp #$FF
    beq take
    dex
    dex
    bpl free
    bra done
take:
    lda npc_buf + 8, y
    sta f:OLD_LOOKS, x
    lda f:OLD_LOOKS_N
    inc a
    sta f:OLD_LOOKS_N
    bra write
again:
    ; Noted since an earlier change: if that one's pose is still waiting, what
    ; is seen is what was seen then.
    phx
    jsr pose_waits
    plx
    bcs done
write:
    lda f:OLD_T_PALETTE
    sta f:OLD_LOOKS + 1, x
done:
    rep #$20
.a16
    pla
    sta temp + 2
    pla
    sta temp
    sep #$20
.a8
cached:
    pla
    plx
    rtl
.endproc

; Whether row Y's pose is not in VRAM yet: carry set, with its place in the
; queue in `OLD_T_PLACE` —the last one, if two for its slot wait—, or $FF if
; the queue refused it, and its slot in `vq_dest`. Carry clear if it is up. Y as
; it came; X lost.
.proc pose_waits
.a8
.i16
    ; As `upload_npc_pose` works it out.
    lda npc_buf + 7, y
    and #$01
    xba
    lda npc_buf + 6, y
    rep #$20
.a16
    asl a
    asl a
    asl a
    asl a
    ldx map_ofs
    clc
    adc f:map_table + M_VRAM_SPRITE, x
    sta vq_dest
    sep #$20
.a8
    lda #$FF
    sta f:OLD_T_PLACE
    cmp npc_buf + 12, y
    beq waits                   ; asked for, and refused
    ldx #0
    lda #0
each:
    cmp vq_n
    beq looked
    pha
    rep #$20
.a16
    lda vq + 3, x
    cmp vq_dest
    sep #$20                    ; `sep #$20` does not touch Z
.a8
    bne other
    lda 1, s
    sta f:OLD_T_PLACE
other:
    rep #$20
.a16
    txa
    clc
    adc #VQ_STRIDE
    tax
    sep #$20
.a8
    pla
    inc a
    bra each
looked:
    lda f:OLD_T_PLACE
    cmp #$FF
    beq up
waits:
    sec
    rts
up:
    clc
    rts
.endproc

; The tick's objects are built: who still waits, and what each one's object goes
; back to if the vblank leaves its pose behind. From `build_oam`, only with a
; look noted.
.proc old_looks_place
.a8
.i16
    lda #0
    sta f:OLD_BACK_N
    ldx #(OLD_LOOKS_MAX - 1) * 2
each:
    lda f:OLD_LOOKS, x
    cmp #$FF
    beq next
    phx
    jsl f:event_npc_far
    cpy #$FFFF
    beq over
    lda npc_buf + 14, y
    dec a
    cmp #(TRANSP_HIDDEN * 2)
    bcs over                    ; not drawn any more
    jsr pose_waits
    bcs waits
over:
    plx
    lda #$FF
    sta f:OLD_LOOKS, x
    lda f:OLD_LOOKS_N
    dec a
    sta f:OLD_LOOKS_N
    bra next
waits:
    jsr old_look_object
    plx
next:
    dex
    dex
    bpl each
    rtl
.endproc

; What the object of the row `pose_waits` just answered for goes back to, into
; `OLD_BACK`; nothing if it is off the screen. Its note's offset is what
; `old_looks_place` has on top of the stack. The object is the one with its
; slot's tile, which is nobody else's.
.proc old_look_object
.a8
.i16
    rep #$20
.a16
    ldx map_ofs
    lda vq_dest
    sec
    sbc f:map_table + M_VRAM_SPRITE, x
    lsr a
    lsr a
    lsr a
    lsr a
    sta temp
    lda oam_slot
    asl a
    asl a                       ; four bytes per object
    sta temp + 2
    ldy #0
object:
    cpy temp + 2
    bcs off_screen
    lda oam + 2, y
    and #$01FF
    cmp temp
    beq found
    iny
    iny
    iny
    iny
    bra object
.a16
off_screen:
    sep #$20
.a8
    rts
.a16
found:
    lda 3, s                    ; its note, under the return address
    tax
    tya
    lsr a                       ; two words per object
    sta temp
    sep #$20
.a8
    lda f:OLD_LOOKS + 1, x
    cmp #$FF
    beq unseen
    sta temp + 3
    lda oam + 3, y
    and #$F1
    ora temp + 3
    sta temp + 3
    lda oam + 2, y
    inc temp                    ; the second word: the tile and the attributes
    bra write
unseen:
    lda #$E0                    ; past the last line, and the first
    sta temp + 3
    lda oam, y
write:
    sta temp + 2
    rep #$20
.a16
    lda f:OLD_BACK_N
    and #$00FF
    tax
    sep #$20
.a8
    lda f:OLD_T_PLACE
    sta f:OLD_BACK, x
    lda temp
    sta f:OLD_BACK + 1, x
    lda temp + 2
    sta f:OLD_BACK + 2, x
    lda temp + 3
    sta f:OLD_BACK + 3, x
    txa
    clc
    adc #4
    sta f:OLD_BACK_N
    rts
.endproc
.popseg

; In the vblank, right after the poses it had room for, when some stayed: see
; the top. From `vram_drain` alone, in its segment and with its data bank. The
; places left count from the queue's new start, for a vblank that comes without
; a tick's objects in between.
.pushseg
.segment "FAR"
.proc old_looks_back
.a8
.i16
    jsl f:vblank_line
.a16
    cmp #OLD_LOOKS_LATEST + 1
    bcs late
    lda f:OLD_BACK_N
    and #$00FF
    tax
    sep #$20
.a8
each:
    dex
    dex
    dex
    dex
    lda f:OLD_BACK, x
    cmp vq_done
    bcc up
    sbc vq_done                 ; the carry is set
    sta f:OLD_BACK, x
    lda f:OLD_BACK + 1, x
    sta OAMADDL
    stz OAMADDL + 1
    lda f:OLD_BACK + 2, x
    sta OAMDATA
    lda f:OLD_BACK + 3, x
    sta OAMDATA
next:
    cpx #0
    bne each
    ; And the address `push_oam` left: the object in front of all.
    lda OAM_FIRST
    sta OAMADDL
    beq :+
    lda #$80
    sta OAMADDL + 1
:   rts
up:
    lda #0
    sta f:OLD_BACK, x
    bra next
.a16
late:
    sep #$20
.a8
    rts
.endproc
.popseg
