; --- the common events' small pictures -----------------------------------------
;
; A common event compiled once, without a map —an automatic one and the
; bodies it calls, a parallel one— shows its small pictures from **one table
; the whole cartridge shares**, after the maps' in `picture_data`: its
; `OP_PICTURE` names the entry with bit 7 set, which no map's own table
; reaches, so `pic_entry` sends it here. Their tiles are not in any map's
; bank: they are in the cartridge once, by **sets** —what one common event
; shows with every body it calls—, and the set of a picture that is shown
; goes up to VRAM then, past the loaded map's bank, its message arrow and
; its gold window, a few blocks per vblank through `vram_drain`'s budget.
; Until it is all up the set's pictures are not drawn. One set at a time:
; showing another's takes down what the first had up, whose tiles it
; covers.
;
; **Or one picture at a time**, in a set whose pictures are all shown under
; one number, if the game's project says it is something to be read all the
; time —a health in a corner—: the set's bytes are then one picture's, and
; each entry's base tile says where its own start in the set's. Another one
; of the set goes up over the one that was. In any other set the base tile is
; 0 and the whole set goes up. See `apart` in
; rm2k-snes-convert/src/common_pictures.rs.
;
; **Where they go is each map's**: the tile past its bank —two of them, since
; 32x32 objects need a row of blocks and 8x8 ones do not— and
; the first sprite palette from the top past its own pictures' and the
; arrow's, and **which sets fit there**, a bit each —the emission measured
; each one alone against what the map leaves—: `picture_common_maps`. A
; picture whose set does not fit the loaded map is not shown, as a map's
; that does not fit its bank. The entry keeps the palette counted from the
; set's first; `picc_base` and `picc_show` add the map's. See `picture_common_section` in rm2k-snes-mapdata and
; rm2k-snes/convert/src/common_pictures.rs.
;
; The set in VRAM is forgotten on a map change —`pic_clear`— and goes up
; again after anything that reloads the sprite bank —a battle, the menu, a
; big picture—: `load_sprite` calls `picc_reload`.
;
; In `FAR3`: every door in is a `jsl`, from bank 1's picture code, from
; `vram_drain` and from `load_sprite`. The data bank is the caller's: what
; is in RAM goes with `f:`, and the registers with the data bank at 0. But for
; what a picture shown and a bank loaded again run, which is loose: at the end.

.segment "FAR3"
.a8
.i16

.pushseg
.segment "FARBSS"
PICC_SET:   .res 1              ; the set in VRAM, or PIC_NONE
PICC_PART:  .res 2              ; and the first of its tiles there: a picture's own, or 0
PICC_LEFT:  .res 2              ; its bytes still to go up
PICC_SRC:   .res 3              ; where they go up from
PICC_DEST:  .res 2              ; and to: a VRAM word
PICC_TILE:  .res 2              ; the sprite tile they start at
PICC_MASK:  .res 1              ; scratch: the sets that fit the map
.popseg

; The bytes of an entry of `picture_sets` and of `picture_common_maps`:
; `COMMON_SET_ENTRY` and `COMMON_MAP_ENTRY` in rm2k-snes-mapdata.
PICC_SET_ENTRY = 8
PICC_MAP_ENTRY = 8
; Where the entry keeps its set, and the bit of the byte after it that
; makes it a common one.
PICC_ENTRY_SET = 12
; And its first tile in the set.
PICC_ENTRY_PART = 10
PICC_ENTRY_COMMON = $80
; A pose of `vram_drain`'s queue: a 32x32 block, the unit of its budget.
PICC_POSE_BYTES = 512

; Nothing in VRAM and nothing going up: from `pic_clear`, on every map
; change and on reset. And then whether the new map mixes its translucent
; events, `mixed_enter` in terrain_steps.s, which belongs to that moment
; too: it goes on from here and not from `pic_clear` because bank 1, where
; that one lives, has no room for the call on every cartridge.
.proc picc_clear
.a8
.i16
    lda #PIC_NONE
    sta f:PICC_SET
    lda #0
    sta f:PICC_LEFT
    sta f:PICC_LEFT + 1
.ifdef mixed_table
    jmp mixed_enter             ; which returns with its `rtl`
.else
    rtl
.endif
.endproc

; X: the loaded map's entry in `picture_common_maps`. A8.
.proc picc_map_x
.a8
.i16
    rep #$20
.a16
    lda map_current
    asl a
    asl a
    asl a                       ; PICC_MAP_ENTRY bytes each
    tax
    sep #$20
.a8
    rts
.endproc

; X: the entry of common picture A8 —bit 7 set— in `picture_data`. A8.
.proc picc_entry_x
.a8
.i16
    rep #$20
.a16
    and #$007F
    asl a
    asl a
    asl a
    asl a                       ; PICTURE_ENTRY bytes each
    clc
    adc #PICTURE_COMMON
    tax
    sep #$20
.a8
    rts
.endproc
; For the loose code, below.
picc_entry_xl:
    jsr picc_entry_x
    rtl

; `pic_entry` for a common picture: X its entry, the carry set if its set
; does not fit the loaded map —then it is not shown—. Enters with A8 the
; image. Keeps Y; leaves A at eight bits.
.proc picc_entry
.a8
.i16
.if ::PICTURE_SETS = 0
    sec
    rtl
.else
    cmp #PIC_NONE
    bne some
    sec                         ; no picture at all
    rtl
some:
    phy
    pha
    jsr picc_map_x
    lda f:picture_common_maps + 5, x
    sta f:PICC_MASK
    pla
    jsr picc_entry_x
    rep #$20
.a16
    lda f:picture_data + PICC_ENTRY_SET, x
    and #$00FF
    tay                         ; the set, as many shifts
    sep #$20
.a8
    lda f:PICC_MASK
shift:
    cpy #0
    beq tested
    lsr a
    dey
    bra shift
tested:
    eor #$01
    lsr a                       ; its bit, inverted, in the carry
    ply
    rtl
.endif
.endproc

.if ::PICTURE_SETS > 0
; `OP_PICTURE_ERASE_SET`: the slot at `[code_ptr], y` taken down if it shows
; a common picture of the set after it; Y past both. **A picture's number is
; the whole game's in RM2k**, and a set's slots are its own —the converter
; counts them from the top for each set—, so a body that erases a number
; names it once for each set that shows it, and only the one up goes: the
; slot may hold another set's picture, or the map's own. Zounds' notebook
; erases its selector and notes from common event 39, which shows nothing
; and is called by 40, whose set is not 41's, which showed them: until
; 2026-12-15 those erases were compiled to nothing, and the selector stayed
; on the map after the notebook closed. In FAR4, where every cartridge has
; room: FAR3 has little left on Zounds'. A8.
.pushseg
.segment "FAR4"
.proc picc_erase_set
.a8
.i16
    lda [code_ptr], y           ; the slot
    iny
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:PIC_IMG, x
    cmp #PIC_NONE
    beq other
    cmp #$80
    bcc other                   ; the map's own
    phx                         ; its entry: `picc_entry_x`, in FAR3
    rep #$20
.a16
    and #$007F
    asl a
    asl a
    asl a
    asl a                       ; PICTURE_ENTRY bytes each
    clc
    adc #PICTURE_COMMON
    tax
    sep #$20
.a8
    lda f:picture_data + PICC_ENTRY_SET, x
    plx
    cmp [code_ptr], y           ; the set
    bne other
    lda #PIC_NONE
    sta f:PIC_IMG, x
    lda #0
    sta f:PIC_R_STEPS, x        ; and its ramp, as `pic_erase`
other:
    iny
    rtl
.endproc
.popseg
.endif

; `pic_draw`'s base tile for an entry: A16 the entry's own, X the entry.
; A common one's is the loaded map's for the sets, and the carry set says
; not to draw it while its set is not all up. Keeps X and Y.
.proc picc_base
.a16
.i16
    pha
    lda f:picture_data + PICC_ENTRY_SET, x
    bit #PICC_ENTRY_COMMON << 8
    bne common
    pla
    clc
    rtl
common:
    sep #$20
.a8
    cmp f:PICC_SET
    bne not_up
    rep #$20
.a16
    lda f:picture_data + PICC_ENTRY_PART, x
    cmp f:PICC_PART
    bne not_up                  ; another of its set is
    lda f:PICC_LEFT
    bne not_up
    pla
    lda f:PICC_TILE
    clc
    rtl
not_up:
    rep #$20
.a16
    pla
    sec
    rtl
.endproc

; From `vram_drain`, inside the vblank: a piece of the set going up, a
; pose's worth of bytes for each pose of the vblank's budget but one —the
; hero's—, which are taken from it. Nothing while the budget is that one.
.proc picc_drain
.a8
.i16
    rep #$20
.a16
    lda f:PICC_LEFT
    bne going
    sep #$20
.a8
    rtl
.a16
going:
    sep #$20
.a8
    lda f:vq_cap
    cmp #2
    bcs room
    rtl
room:
    dec a
    phb
    pha                         ; the poses it takes
    lda #1
    sta f:vq_cap
    lda #0
    pha
    plb                         ; the registers
    pla
    rep #$20
.a16
    and #$00FF
    xba
    asl a                       ; times PICC_POSE_BYTES
    cmp f:PICC_LEFT
    bcc fits
    lda f:PICC_LEFT
fits:
    sta DAS0L
    pha
    lda f:PICC_DEST
    sta VMADDL
    lda f:PICC_SRC
    sta A1T0L
    sep #$20
.a8
    lda f:PICC_SRC + 2
    sta A1B0
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    ; What went up: the source on, the destination on by words, the rest
    ; down.
    lda f:PICC_SRC
    clc
    adc 1, s
    sta f:PICC_SRC
    lda 1, s
    lsr a
    clc
    adc f:PICC_DEST
    sta f:PICC_DEST
    lda f:PICC_LEFT
    sec
    sbc 1, s
    sta f:PICC_LEFT
    pla
    sep #$20
.a8
    plb
    rtl
.endproc

; What runs when a picture is shown and when the sprite bank is loaded again,
; and not on every frame: wherever the cartridge has room.
.pushseg
.segment "LOOSE_picture_common"
.a8
.i16

; `OP_PICTURE` of a common picture, once placed: slot X's palette counted
; from the map's first for the sets, and its set —or it alone, see above— up
; to VRAM if it is not there —taking down the pictures of the one that was—.
; Keeps X and Y.
.proc picc_show
.a8
.i16
    phy
    phx
    rep #$20
.a16
    lda map_current
    asl a
    asl a
    asl a                       ; PICC_MAP_ENTRY bytes each
    tax
    sep #$20
.a8
    lda f:picture_common_maps + 4, x
    plx
    phx
    clc
    adc f:PIC_PAL, x
    sta f:PIC_PAL, x
    lda f:PIC_IMG, x
    jsl f:picc_entry_xl
    rep #$20
.a16
    lda f:picture_data + PICC_ENTRY_PART, x
    tay
    sep #$20
.a8
    lda f:picture_data + PICC_ENTRY_SET, x
    cmp f:PICC_SET
    bne goes_up
    rep #$20
.a16
    tya
    cmp f:PICC_PART
    sep #$20                    ; which keeps Z
.a8
    beq there
    lda f:PICC_SET
goes_up:
    sta f:PICC_SET
    rep #$20
.a16
    tya
    sta f:PICC_PART
    sep #$20
.a8
    jsr picc_drop_others
    jsr picc_start
there:
    plx
    ply
    rtl
.endproc

; Every slot showing a common picture of another set than PICC_SET: down.
.proc picc_drop_others
.a8
.i16
    ldy #0
each:
    tyx
    lda f:PIC_IMG, x
    cmp #PIC_NONE
    beq next
    cmp #$80
    bcc next                    ; the map's own
    jsl f:picc_entry_xl
    lda f:picture_data + PICC_ENTRY_SET, x
    cmp f:PICC_SET
    beq next
    tyx
    lda #PIC_NONE
    sta f:PIC_IMG, x
    lda #0
    sta f:PIC_R_STEPS, x        ; and its ramp, as `pic_erase`
next:
    iny
    cpy #PIC_SLOTS
    bne each
    rts
.endproc

; The bank's tile the set PICC_SET goes at on the loaded map, in A16: the map's
; for the sets with 32x32 objects, or the one for those of 8x8 alone, which
; go right past what is there. The set says which. X is lost.
.proc picc_first_tile
.a16
.i16
    lda f:PICC_SET
    and #$00FF
    asl a
    asl a
    asl a                       ; PICC_SET_ENTRY bytes each
    tax
    lda f:picture_sets + 6, x
    and #$00FF
    pha
    lda map_current
    asl a
    asl a
    asl a                       ; PICC_MAP_ENTRY bytes each
    clc
    adc 1, s
    tax
    pla
    lda f:picture_common_maps, x
    rts
.endproc

; PICC_SET's tiles, from PICC_PART, to go up to the loaded map's place for
; them.
.proc picc_start
.a8
.i16
    rep #$20
.a16
    lda f:PICC_SET
    and #$00FF
    asl a
    asl a
    asl a                       ; PICC_SET_ENTRY bytes each
    tax
    lda f:PICC_PART             ; a tile is 32 bytes
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc f:picture_sets + 0, x   ; the tiles' address
    sta f:PICC_SRC
    lda f:picture_sets + 3, x   ; their bytes
    sta f:PICC_LEFT
    sep #$20
.a8
    lda f:picture_sets + 2, x   ; and bank
    sta f:PICC_SRC + 2
    rep #$20
.a16
    jsr picc_first_tile
    sta f:PICC_TILE
    asl a
    asl a
    asl a
    asl a                       ; 16 words a tile, from VRAM word 0
    sta f:PICC_DEST
    sep #$20
.a8
    rts
.endproc

; After `load_sprite` uploads the map's bank over whatever was there: the
; set that was in VRAM, if any, goes up again. And a big picture's layer that
; is loaded over it finds the bank whole: see `big_keep`.
.proc picc_reload
.a8
.i16
    lda #BIG_SPRITES_MAP
    sta f:BIG_SPRITES
    lda f:PICC_SET
    cmp #PIC_NONE
    beq none
    phx
    phy
    jsr picc_start
    ply
    plx
none:
    rtl
.endproc
.popseg
