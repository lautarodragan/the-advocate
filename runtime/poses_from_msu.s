; --- the characters' poses, from the `.msu` -------------------------------------
;
; The poses are uploaded in the vblank as they change, so they have to be where a
; DMA can take them from at any moment: the ROM, in every game that has the room.
; One that does not —`[rom] poses_in_msu`, only where the MSU-1 is required—
; keeps them in the `.msu`, and each map's are read into WRAM as it loads, with
; the table that points at them, `poses_ptr`. They go in what the map's grid and
; what lives behind it leave of the two upper halves of WRAM —the converter
; laid them out: `poses_in_msu.rs` in rm2k-snes-mapdata—, which nothing but a
; battle writes over while the map is played. **Whoever adds a tenant to those
; halves that lives with the map up has to take it from the converter's
; `rooms`.**
;
; `lz2_grid` ends here, so that they come with the grid: when a map loads, and
; when a battle gives it back. The grid's half of the save, the menus and the
; big pictures are not here: none of them touches either.
;
; Not every pose is in the `.msu`: the leaders' and the ones some map has no room
; for are in the ROM, and only the linker knows where. Those are pointers the
; image does not bring and `pose_rows` has, twelve a row, with a bank of 0 where
; the pose is in the image.
;
; Only in a cartridge that asks for it: in the rest nothing of this is assembled,
; and the table and the poses are in the ROM.
.ifdef POSES_IN_MSU
.pushseg
.segment "LOOSE_poses_from_msu"
.assert GRID_AT = $7E8000 && GRID_HIGH_AT = $7F8000, error, "poses_from_msu takes the image's first half to bank $7E and the second to $7F"

; The map's image, `map_current`'s: one seek, a DMA for each half, and the rows
; that point at the ROM, by the CPU. Entered by a jump, it returns for `lz2_grid`.
; A8, I16; clobbers X, Y, `temp` and DMA channel 0.
.proc poses_from_msu
.a8
.i16
    rep #$20
.a16
    lda map_current
    asl a
    tax
    lda f:pose_images, x
    beq none                    ; nobody changes pose on it
    sta f:A1T0L
    sep #$20
.a8
    lda #MSU_SPILL_BANK
    sta f:A1B0
    lda #0
    sta f:DMAP0                 ; one register, one byte at a time
    lda #<WMDATA
    sta f:BBAD0
    jsl f:msu_dma0_far          ; seeks, and points the channel at the port
    lda #0                      ; bank $7E
    jsr half
    lda #1                      ; and $7F
    jsr half
row:
    jsr word                    ; the entry, an offset into the map's table
.a16
    cmp #$FFFF
    beq none
    pha
    sep #$20
.a8
    jsr word                    ; and its row's pointer, into `pose_rows`
.a16
    tax
    ; `temp` is the row less the entry, so that one Y walks both.
    lda f:pose_rows, x
    sec
    sbc 1, s
    sta temp
    sep #$20
.a8
    lda f:pose_rows + 2, x
    sbc #0
    sta temp + 2
    rep #$20
.a16
    ply
    sep #$20
.a8
    ldx #POSES_A_CHARACTER
pose:
    iny
    iny
    lda [temp], y               ; its bank: 0, it is in the image
    beq next
    sta [poses_ptr], y
    dey
    lda [temp], y
    sta [poses_ptr], y
    dey
    lda [temp], y
    sta [poses_ptr], y
    iny
    iny
next:
    iny
    dex
    bne pose
    bra row
none:
    sep #$20
.a8
    rtl
.endproc

; One half of the image, to bank $7E plus A: where in it and how many bytes, two
; words from the port, and the bytes. None is none, and not the 65536 a DMA of 0
; would be.
.proc half
.a8
.i16
    sta f:WMADDH
    jsr word
.a16
    sta f:WMADDL
    sep #$20
.a8
    jsr word
.a16
    sta f:DAS0L
    cmp #0
    sep #$20                    ; `sep` does not touch Z: the `beq` looks at the `cmp`
.a8
    beq empty
    lda #$01
    sta f:MDMAEN
empty:
    rts
.endproc

; The next word of the port, in A16.
.proc word
.a8
.i16
    lda f:MSU_DATA
    xba
    lda f:MSU_DATA
    xba
    rep #$20
.a16
    rts
.endproc
.popseg
.endif
