.segment "FAR"

; --- the battle animation frame, rebuilt ------------------------------------
;
; The cartridge stores each frame **without its empty tiles**: a list of
; tiles, each with its number in the box in front —a byte from 0 to 63 and its
; 32 bytes— and $FF at the end. See `frame_without_gaps` in rm2k-snes-mapdata.
; Here the 2 KB are rebuilt in `ANIMB_BUF`, which is where vblank uploads them
; whole from: what ends up in VRAM is the same as when the cartridge carried
; them complete.
;
; And since 2026-10-01 each frame comes in LZ2: it is decompressed when it is
; due into one of two places in `LZ2_BUFFER` —free on the map once it is
; loaded—, the one the previous frame is not in, and rebuilt from there.
; One frame at a time and not the whole animation when it starts: the
; biggest one decompressed whole stopped the map for three frames.
;
; The buffer is kept at zero except for the tiles of the last frame built,
; which `ANIMB_PREV` points to —in WRAM, where it was decompressed—. So
; building a new one means clearing those and copying the new one's, and it
; costs what the two weigh, not the 2 KB: the frames are almost all
; transparency. It runs in the main loop, with the
; screen on, and that is why the CPU copies and not a DMA to $2180: a general
; DMA outside vblank collides with the HDMA of the message window, and on the
; console's first CPU revision that collision can hang it.
;
; It lives in bank 1 because there is no room in bank 0, and it is entered
; through its fast mirror, like the bank 0 code —see MEMSEL—. Each tile is
; copied unrolled, sixteen words in a row, because a word-at-a-time loop
; spends almost as much on counting and branching as on copying; that is why
; each loop ends in a `jmp`: the unrolled body leaves a `bra` without enough
; reach.

; The whole buffer at zero and no frame built. Called by `enter_map`, with
; the screen off; it is needed at least once after power-on, because WRAM
; starts out with garbage on the console —and in bsnes—. And by
; `back_to_map`, after the menu, the shop, the slots or a battle, which
; overwrite `LZ2_BUFFER`, where the last frame was decompressed: its tiles
; can no longer be erased one by one, and erasing whatever is there now
; would write past `ANIMB_BUF`, whose tile numbers go up to 63 and a byte up
; to 127.
.proc anim_buf_clear
.a8
.i16
    php
    rep #$20
.a16
    lda #0
    ldx #ANIM_B_BYTES - 2
erase:
    sta f:ANIMB_BUF, x
    dex
    dex
    bpl erase
    sep #$20
.a8
    sta f:ANIMB_PREV + 2        ; A is zero: no frame built
    sta f:BIG_SET               ; nor what a big picture put in place: whoever
                                ; loads the map's VRAM again calls this, and
                                ; the rest pay a longer load
    jsl f:anim_rows_forget + FAST   ; nor a row of an animation in VRAM
    plp
    rtl
.endproc

; No row of an animation shows, and whatever VRAM has in them is not known:
; whoever loads the sprites' VRAM again goes through here, and an animation
; that was being drawn sends its drawing again at its next frame. Keeps the
; registers' sizes; clobbers A.
.proc anim_rows_forget
    php
    sep #$20
.a8
    lda #0
.repeat 8, i                    ; ANIM_B_ROWS, which is not known yet here
    sta f:ANIMR_PTR + i * 4 + 2
    sta f:ANIMR_STAGE + i * 4 + 2
.endrepeat
    sta f:ANIMR_SHOWN
    sta f:ANIMR_FIRST
    sta f:ANIMR_BESIDE
    sta f:ANIMR_NEXT
    sta f:ANIMR_ROWS
    sta f:ANIMB_UPLOAD
    sta f:ANIMR_GO
    rep #$20
.a16
    lda #ANIMR_UNKNOWN
    sta f:ANIMR_DRAW
    lda #$FFFF
    sta f:ANIMB_FRAME           ; none yet: the next tick looks at its own
    plp
    rtl
.endproc

; Builds in `ANIMB_BUF` the row of blocks whose tiles are the stream
; `ANIMR_STREAM` —a row draws one tile at least—, and leaves in `ANIMR_SRC` and
; `ANIMR_LEN` what of it goes up. Clobbers A, X, Y and `temp`.
.proc anim_row_build
.a8
.i16
    phb
    lda f:ANIMB_PREV + 2
    beq no_previous
    pha                         ; its bank is already the one it is read
    plb                         ; from: see `lz2_decompress`
    rep #$20
.a16
    lda f:ANIMB_PREV
    tay
    sep #$20
.a8
    ; Its tiles, to zero.
erase:
    lda a:0, y
    bmi no_previous             ; $FF: done. Tiles go from 0 to 63
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 bytes per tile
    tax
    tya
    clc
    adc #33                     ; the number and its 32 bytes
    tay
    lda #0
.repeat 16, i
    sta f:ANIMB_BUF + i * 2, x
.endrepeat
    sep #$20
.a8
    jmp erase

no_previous:
    rep #$20
.a16
    ; Where it is decompressed: of the two places, the one the previous
    ; frame is not in. With none built, either.
    lda f:ANIMB_PREV
    cmp #.loword(LZ2_BUFFER)
    beq second
    lda #.loword(LZ2_BUFFER)
    bra chosen
second:
    lda #.loword(LZ2_BUFFER + ANIM_B_FRAME_MAX)
chosen:
    sta f:ANIMB_PREV
    tay
    lda f:ANIMR_STREAM
    pha
    sep #$20
.a8
    lda #^LZ2_BUFFER
    sta f:LZ2_BANK
    sta f:ANIMB_PREV + 2
    lda f:ANIMR_STREAM + 2
    plx
    jsl f:lz2_decompress + FAST
    rep #$20
.a16
    lda f:ANIMB_PREV
    tay
    sep #$20
.a8
    lda #^LZ2_BUFFER
    pha
    plb                         ; the new frame's bank
copy:
    lda a:0, y
    bpl tile
    rep #$20                    ; $FF: done. X is on its last tile, the
.a16                            ; last its objects read: see `frame_without_gaps`
    txa
    clc
    adc #32
    sta f:ANIMR_LEN
    lda #.loword(ANIMB_BUF)
    sta f:ANIMR_SRC
    sep #$20
.a8
    lda #^ANIMB_BUF
    sta f:ANIMR_SRC + 2
    plb
    rtl
tile:
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a
    tax
.repeat 16, i
    lda a:1 + i * 2, y
    sta f:ANIMB_BUF + i * 2, x
.endrepeat
    tya
    clc
    adc #33
    tay
    sep #$20
.a8
    jmp copy
.endproc

.assert LZ2_BUFFER + 2 * ANIM_B_FRAME_MAX <= ANIM_DRAWINGS, error, "the two places of the battle animation's frame would overwrite the ChipSet animation's drawings"
