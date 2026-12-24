.segment "CODE"

; --- the battle animation -----------------------------------------------------
;
; `OP_ANIMATION` leaves the timeline here: where the next entry is —in the
; bytecode—, how many are left, and the clock. `battle_anim_tick` runs once per
; frame before the flashes and fires the tick's entries: a sound effect, a
; screen flash or one on the target event. Its drawing is further down,
; `anim_drawing_tick`.
.pushseg
.segment "FARBSS"
ANIM_PTR: .res $5            ; three bytes
.popseg
ANIM_N     = ANIM_PTR + $03      ; not zero while the animation lasts: its
                                ; last entry is when it is over
ANIM_T     = ANIM_PTR + $04

; And the tail of escapes of whatever text box is open: how many frames are
; left in the `\|` pause and whether it closes by itself when done —the `\^`—.
; `msg_start` sets them reading the box's header and `events_tick` uses them
; up.
;
; **They go in far RAM for the same reason as the picture**: bank 0 has no
; room. The 7680 bytes of BSS were at 7679 when this was written, that is, one
; byte fit and three are needed. They are read
; once per frame and never indexed, so the long addressing does not show.
.pushseg
.segment "FARBSS"
FAR_MSG_PAUSE: .res $5         ; word: up to PAUSAS_MAX times PAUSE_FRAMES
.popseg
FAR_MSG_AUTO  = FAR_MSG_PAUSE + $02
; And the second letter of a pair the composer has drawn half of, with bit 7
; set, or 0: see `msg_letter`. It is the fourth of those five bytes; read
; once per letter, which the long addressing does not show either.
FAR_MSG_SECOND = FAR_MSG_PAUSE + $03

; Whose the screen's flash is, 1 an animation's and 0 a `FlashScreen`'s or a
; step's damage. Whoever starts one writes it. See `anim_drawing_tick`.
.pushseg
.segment "FARBSS"
FLASH_OF_ANIM: .res 1
.popseg

.proc battle_anim_clear
.a8
.i16
    lda #0
    sta f:ANIM_N
    sta f:ANIMB_ACTIVE          ; and the drawing, which goes on its own
    sta f:ANIMB_UPLOAD
    sta f:ANIMB_PAL
    sta f:ANIMB_HAS             ; until `enter_map` says otherwise
    sta f:ANIMR_GO
    rts
.endproc

.proc battle_anim_tick
.a8
.i16
    lda f:ANIM_N
    bne has
    rts
has:
    ; `code_ptr` borrowed: the opcode routines read their operands from there,
    ; and whatever page is running needs it back.
    lda code_ptr + 2
    pha
    rep #$20
.a16
    lda code_ptr
    pha
    lda f:ANIM_PTR
    sta code_ptr
    sep #$20
.a8
    lda f:ANIM_PTR + 2
    sta code_ptr + 2
other:
    ldy #0
    lda [code_ptr], y           ; its tick
    cmp f:ANIM_T
    bne ready
    iny
    lda [code_ptr], y           ; its type
    iny                         ; and the data, from the third byte
    cmp #ANIM_SOUND
    bne no_sound
    jsr sound_from_code
    bra made
no_sound:
    cmp #ANIM_FLASH
    bne no_flash
    jsr flash_from_code
    lda #1
    sta f:FLASH_OF_ANIM
    bra made
no_flash:
    cmp #ANIM_OVER
    beq made                    ; the last one: `ANIM_N` at zero says it
    jsr flash_start             ; the target's
made:
    rep #$20
.a16
    lda code_ptr
    clc
    adc #ANIM_ENTRY
    sta code_ptr
    sep #$20
.a8
    lda f:ANIM_N
    dec a
    sta f:ANIM_N
    bne other
ready:
    rep #$20
.a16
    lda code_ptr
    sta f:ANIM_PTR
    sep #$20
.a8
    lda f:ANIM_T
    inc a
    sta f:ANIM_T
    rep #$20
.a16
    pla
    sta code_ptr
    sep #$20
.a8
    pla
    sta code_ptr + 2
    rts
.endproc

; --- the battle animation's drawing -------------------------------------------
;
; **An animation is drawings, and a frame is a drawing and where it goes.**
; The converter cuts each frame to what it draws and that into objects, 32x32
; and 8x8, laid out in rows of blocks of the name grid —64 tiles, 2 KB—: see
; `rm2k-snes/images/src/animation.rs`, which is the only thing both ends
; share. A map has a row of blocks for them in its bank, and maybe more past
; it: `anim_battle_split` and `anim_battle_room`. The animation's version for
; that many rows is the one drawn here —`anim_battle`, by number and room—.
;
; **A row a vblank**, as the ChipSet's animated tiles go: the tick builds the
; row's 2 KB in `ANIMB_BUF` and the vblank uploads them. And **each row shows
; the drawing whose tiles it holds**: its objects become the new drawing's
; with the vblank that brings its tiles, and until then they are the old
; one's where it was. So the screen never has new tiles in old objects.
;
; **The new drawing goes in the rows the one shown does not use, and is not
; seen until its last row goes up**: the two change in one frame. That holds
; while no more than one of its rows goes over the old one, since that one
; goes last. Only when more do is the change seen, and then the rows of the
; old one that are still there stay with the new ones: never less than a
; drawing. Until 2026-12-24 one that did not fit whole beside the old one
; showed its rows as they came, and with the old one shorter that was half a
; drawing: A Blurred Line's race, map 49, has two rows, and the crash's fire
; was on the screen without its lower half for two frames.
;
; **The clock does not wait for the drawing.** A drawing is finished once it
; is started, and the next one to go up is the one of the frame that is due
; then: a drawing of three rows shows a tick late, and an animation of
; four-row drawings loses every other frame. A frame that only moves the
; drawing of the one before uploads nothing.
;
; All of it lives in another bank —bank 0 has no room—, and the state in far
; RAM, read a few times a frame.
.pushseg
.segment "FARBSS"
ANIMB_HAS: .res $19          ; this map draws animations
.popseg
ANIMB_BASE   = ANIMB_HAS + $01          ; the sprite tiles' first VRAM word
ANIMB_CGADD  = ANIMB_HAS + $06          ; its palette's CGRAM entry
ANIMB_SHADOW = ANIMB_HAS + $07          ; and its offset in `cgram_shadow`, word
ANIMB_ACTIVE = ANIMB_HAS + $09          ; one is being drawn
ANIMB_ROW    = ANIMB_HAS + $0A          ; its row in `anim_battle_table`, word
ANIMB_TARGET = ANIMB_HAS + $0C          ; what it goes on; $FF is the screen
ANIMB_T      = ANIMB_HAS + $0D          ; the tick, word
ANIMB_FRAME = ANIMB_HAS + $0F           ; the frame shown, word; $FFFF none yet
ANIMB_N      = ANIMB_HAS + $11          ; how many frames it has, word
ANIMB_UPLOAD = ANIMB_HAS + $13          ; a row is built and waits for vblank
ANIMB_PAL    = ANIMB_HAS + $14          ; and a palette
ANIMB_PREV   = ANIMB_HAS + $16          ; three bytes: the last row built in
                                ; ANIMB_BUF, with the bank at 0 if none

.pushseg
.segment "FARBSS"
ANIMR_ROOM: .res 1           ; how many rows of blocks this map has for them
ANIMR_COLUMN: .res 1         ; and which of the cartridge's rooms it is
ANIMP_CGADD: .res 1          ; the first CGRAM entry the animation writes,
ANIMP_SRC:  .res 2           ; where its colours are in `cgram_shadow`,
ANIMP_BYTES: .res 2          ; and how many bytes of them
ANIMP_OFS:  .res 2           ; scratch of `anim_drawing_palette`
ANIMR_ELSE: .res 1           ; some of them are outside the sprites' tiles
ANIMR_SEND: .res 1           ; which row is built and waits
ANIMR_GO:   .res 1           ; the coming vblank uploads it: the objects of the
                             ; frame being built are already the new ones
ANIMR_NEXT: .res 1           ; the next row of the drawing to build
ANIMR_ROWS: .res 1           ; and how many it has
ANIMR_FIRST: .res 1          ; which of the map's rows its first one is
ANIMR_SHOWN: .res 1          ; how many rows the drawing on the screen has
ANIMR_FREE: .res 1           ; how many of its rows go where the one shown
                             ; has none
ANIMR_DRAW: .res 2           ; the drawing shown or going up; $FFFF none,
                             ; ANIMR_UNKNOWN whatever VRAM has
ANIMR_REC:  .res 3           ; the next row's entry in the drawing's record
ANIMR_PEND: .res 3           ; the objects of the row that waits
ANIMR_NEW:  .res 4           ; where the drawing goes from the target, x and y
ANIMR_OLD:  .res 4           ; and where the one before was
ANIMR_BX:   .res 2           ; the target's point on the screen
ANIMR_BY:   .res 2
ANIMR_I:    .res 1           ; the row being drawn, times four
ANIMR_K:    .res 1           ; scratch of `anim_drawing_map`
ANIMR_SRC:  .res 3           ; the row that waits: where its tiles are, and
ANIMR_LEN:  .res 2           ; how many bytes, from its first tile to the last
                             ; its objects read
ANIMR_GI:   .res 2           ; the grid's point being drawn, of a global one
ANIMR_STREAM: .res 3         ; the tiles `anim_row_build` decompresses
ANIMR_TILE: .res 8           ; per row: its first tile's low byte,
ANIMR_ATTR: .res 8           ; vhoopppN for its objects,
ANIMR_VRAM: .res 16          ; where its tiles go, in words,
ANIMR_PTR:  .res 32          ; and the objects it shows, a far pointer to
                             ; their count —bank 0, none— and a byte: 0 where
                             ; the drawing before was, 1 where this one goes
ANIMR_STAGE: .res 32         ; and the ones it will, of the drawing going up:
                             ; the same pointer, bank 0 for none
.popseg
ANIMR_UNKNOWN = $FFFE
.assert ANIM_B_ROWS = 8, error, "the rows' tables are eight long"

; A `global` one's grid: `BattleAnimationMap::DrawGlobal`'s, twenty cells by
; ten, fixed to the map, three points each way from the screen's corner.
ANIM_GRID_X = 320
ANIM_GRID_Y = 160

.pushseg
; In `FAR4`, but for the tick —`anim_drawing_tick` and the two it calls—,
; which goes in `FAR3`: together they overflowed the fullest cartridge's
; bank either way. The tick's three call only each other and banks 0 and 1.
.segment "FAR4"

; This map's rows, when loading it. `anim_battle_split` is 0 —"nothing is
; drawn here"— or bit 7 set with the bank's row of blocks and the palette,
; three bits each; `anim_battle_room`, how many rows in all and which rows
; of blocks the ones besides the bank's are, a bit each. See
; `animations_section` in rm2k-snes-mapdata's emit.rs.
.proc anim_drawing_map
.a8
.i16
    jsl f:anim_buf_clear + FAST ; with the screen off, where it does not show
    lda #0
    sta f:ANIMB_ACTIVE
    sta f:ANIMB_UPLOAD
    sta f:ANIMB_PAL
    sta f:ANIMB_HAS
    sta f:ANIMR_ROOM
    rep #$20
.a16
    lda map_current
    tax
    sep #$20
.a8
    lda f:anim_battle_split, x
    bne has
    rtl
has:
    sta f:ANIMB_HAS
    and #$07                    ; the palette
    sta temp
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times 32: its place in `cgram_shadow`
    rep #$20
.a16
    and #$00FF
    clc
    adc #256                    ; the lower 128 entries, at two bytes
    sta f:ANIMB_SHADOW
    sep #$20
.a8
    lda temp
    asl a
    asl a
    asl a
    asl a                       ; times 16: its CGRAM entry
    clc
    adc #128
    sta f:ANIMB_CGADD
    lda temp
    asl a
    ora #$30                    ; priority 3: in front of both layers
    sta temp + 1
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_VRAM_SPRITE, x    ; long: `map_table` lives in RODATA
    sta f:ANIMB_BASE
    lda map_current
    asl a
    asl a                       ; four bytes a map
    tax
    sep #$20
.a8
    lda f:anim_battle_room + 2, x
    sta f:ANIMR_COLUMN
    lda f:anim_battle_room, x
    sta f:ANIMR_ROOM
    lda f:anim_battle_room + 1, x
    sta f:ANIMR_GI              ; the rows besides the bank's, a bit each
    lda #$FF
    sta f:ANIMR_GI + 1          ; and the one the next bit is, less one
    ; The second name table, which this map's OBSEL may point elsewhere:
    ; its name select, bits 3 and 4, is 4096 words each past where the
    ; table would follow the first. See `second_table` in rm2k-snes-mapdata.
    ldx map_ofs
    lda f:map_table + M_OBSEL_VALUE, x
    and #$18
    asl a                       ; times 4096, its high byte
    sta f:ANIMR_K
    lda #0
    sta f:ANIMR_ELSE            ; no row outside the sprites' tiles yet
    lda f:ANIMB_HAS
    lsr a
    lsr a
    lsr a
    and #$07                    ; the one in the bank, which is row 0
    ldx #0
    ldy #0
row:
    ; The row of blocks in A is 64 tiles: its first tile's ninth bit goes in
    ; the attribute, the same for every object of the row; and its tiles are
    ; sixteen words each from the sprites' base, or from where the second
    ; table is.
    sta temp + 3
    lsr a
    lsr a
    and #$01
    ora temp + 1
    sta f:ANIMR_ATTR, x
    lda temp + 3
    lsr a
    ror a
    ror a
    and #$C0                    ; times 64, the low byte
    sta f:ANIMR_TILE, x
    stz temp + 2
    lda temp + 3
    cmp #4
    bcc adjacent
    lda f:ANIMR_K
    beq adjacent
    sta f:ANIMR_ELSE
    lsr a
    lsr a                       ; in rows of blocks, 1024 words each
    clc
    adc temp + 3
    sta temp + 3
adjacent:
    rep #$20
.a16
    lda temp + 2                ; the block row in the high byte
    asl a
    asl a                       ; times 1024
    clc
    adc f:ANIMB_BASE
    phx
    tyx
    sta f:ANIMR_VRAM, x
    plx
    sep #$20
.a8
    inx
    iny
    iny
    txa
    cmp f:ANIMR_ROOM
    bcs done
next_bit:
    lda f:ANIMR_GI + 1
    inc a
    sta f:ANIMR_GI + 1
    lda f:ANIMR_GI
    beq done                    ; fewer bits than rows: a cartridge that
    lsr a                       ; said so has the rows it names
    sta f:ANIMR_GI
    bcc next_bit
    lda f:ANIMR_GI + 1
    bra row
done:
    rtl
.endproc

; Starts drawing animation `temp` on `temp + 1`. `op_animation` calls it, and
; the new one replaces whatever was there, like the timeline. If this map does
; not draw, or the number has no drawing, nothing happens: the sounds and the
; flashes go on the same.
.proc anim_drawing_start
.a8
.i16
    lda #0
    sta f:FLASH_OF_ANIM         ; the one before's flash goes with it
    sta f:ANIMB_ACTIVE
    lda f:ANIMB_HAS
    beq no
    lda temp
    cmp #ANIM_B_MAX
    bcs no
    rep #$20
.a16
    and #$00FF
    ; A column per room of the cartridge, two to `ANIM_B_ROOM_SHIFT` of
    ; them: a loop, since the constant is not known yet here.
    ldx #ANIM_B_ROOM_SHIFT
    beq shifted
shift:
    asl a
    dex
    bne shift
shifted:
    sta temp + 2
    lda f:ANIMR_COLUMN
    and #$00FF
    clc
    adc temp + 2
    tax
    ; One shown `global` is a version of its own, which keeps what is past
    ; the screen's edge: its columns come after the others'.
    lda temp + 1
    and #$00FF
    cmp #ANIM_B_GLOBAL
    bne once
    txa
    clc
    adc #ANIM_B_GLOBAL_COLUMN
    tax
once:
    sep #$20
.a8
    lda f:anim_battle, x
    cmp #ANIM_B_NO
    beq no
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a                       ; times ANIM_B_STRIDE
    sta f:ANIMB_ROW
    tax
    sep #$20
.a8
    lda f:anim_battle_table, x ; how many frames
    rep #$20
.a16
    and #$00FF
    sta f:ANIMB_N
    lda #0
    sta f:ANIMB_T
    sep #$20
.a8
    lda temp + 1
    sta f:ANIMB_TARGET
    jsl f:anim_rows_forget + FAST   ; nothing shown, and no frame yet
    lda #1
    sta f:ANIMB_ACTIVE
    jmp anim_drawing_palette
no:
    rtl
.endproc

; The animation's colours to the CGRAM shadow, just as they come from the
; cartridge: they are neither tinted nor flashed, which is what RM2k does
; —the map's tone goes to the tilemap, the characters, the panorama and the
; shadows, and not to the animations—. `flush_video` uploads them in vblank.
;
; **They are its palette's last entries, and only those are written**: byte 3
; of its entry in `anim_battle_table` says how many. The ones under them are
; someone else's on a map where the animations share their palette with the
; timer's digits —`map_animation` in Wally—, and nobody's on the rest.
; `temp` is not used: `anim_palette_again` comes from the tint.
.proc anim_drawing_palette
.a8
.i16
    rep #$20
.a16
    lda f:ANIMB_ROW
    tax
    lda f:anim_battle_table + 3, x
    and #$00FF
    bne has
    sep #$20
.a8
    rtl
has:
.a16
    asl a
    sta f:ANIMP_BYTES
    eor #$FFFF
    sec
    adc #32                     ; the bytes under them: its first entry's
    sta f:ANIMP_OFS
    clc
    adc f:ANIMB_SHADOW
    tay
    clc
    adc #.loword(cgram_shadow)
    sta f:ANIMP_SRC
    lda f:ANIMB_ROW
    asl a
    asl a                       ; times 32: sixteen words per animation
    clc
    adc f:ANIMP_OFS
    tax
copy:
    sep #$20
.a8
    lda f:anim_battle_cgram, x
    sta cgram_shadow, y
    rep #$20
.a16
    inx
    iny
    txa
    and #$001F
    bne copy
    lda f:ANIMP_OFS
    lsr a
    sep #$20
.a8
    clc
    adc f:ANIMB_CGADD
    sta f:ANIMP_CGADD
    lda #1
    sta f:ANIMB_PAL
    rtl
.endproc

; The same after the screen's tint, which runs over every palette of the
; map's and so over the one the animations share: their entries again, as
; they are. See `apply_tint_b`.
.proc anim_palette_again
.a8
.i16
    lda f:ANIMB_ACTIVE
    bne anim_drawing_palette
    rtl
.endproc

.segment "FAR3"

; One tick of the drawing. It runs once per frame, right after
; `battle_anim_tick`, and **the frame due comes from the tick before advancing
; it**: on tick 0 it is frame 0, which is the same one on which RM2k's
; frame 1 `timing` fires. Two console frames per animation frame, which is
; `BattleAnimation`'s `num_frames = GetRealFrames() * 2`.
;
; One thing a tick: a row waits for its vblank; or the drawing has a row left
; to build; or the frame due is looked at, which moves the drawing or starts
; another.
;
; **And first, the screen's flash**, drawn or not: while an animation lasts it
; is the animation's, and none if its timeline has none now; and when it is
; over, so is its flash. In RM2k `UpdateScreenFlash` sets it on every update,
; with nothing if no timing is flashing, over whatever a `FlashScreen` had
; started, and that one does not come back after. RPG_RT does it: A Blurred
; Line's map 215 asks for a red second and plays its fires at once, and no
; red is seen. Until 2026-12-24 both went on, and it was all red.
.proc anim_drawing_tick
.a8
.i16
    lda flash_level
    ora flash_level + 1
    beq flash_right
    lda f:ANIM_N
    beq lasts                   ; A: 1 if an animation lasts, 0 if not
    lda #1
lasts:
    cmp f:FLASH_OF_ANIM
    beq flash_right
    stz flash_level             ; as `flash_tick` ends one: the colours
    stz flash_level + 1         ; without it go up again
    stz flash_remain
    stz flash_remain + 1
    lda #1
    sta tint_ready
flash_right:
    lda f:ANIMB_ACTIVE
    bne has
    rtl
has:
    rep #$20
.a16
    lda f:ANIMB_T
    lsr a
    cmp f:ANIMB_N
    bcc continues
    sep #$20
.a8
    lda #0
    sta f:ANIMB_ACTIVE
    rtl
continues:
.a16
    sta temp                    ; the frame due
    sep #$20
.a8
    lda f:ANIMB_UPLOAD
    bne advance
    ; `code_ptr` borrowed, as `battle_anim_tick` does: the record is read
    ; through it.
    lda code_ptr + 2
    pha
    rep #$20
.a16
    lda code_ptr
    pha
    sep #$20
.a8
    lda f:ANIMR_NEXT
    cmp f:ANIMR_ROWS
    bcs whole
    jsr anim_row_next
    bra back
whole:
    jsr anim_frame_due
back:
    rep #$20
.a16
    pla
    sta code_ptr
    sep #$20
.a8
    pla
    sta code_ptr + 2
advance:
    rep #$20
.a16
    lda f:ANIMB_T
    inc a
    sta f:ANIMB_T
    sep #$20
.a8
    rtl
.endproc

; The frame in `temp`, if it is not the one shown: its drawing moved, or
; another one started —and its first row built—.
.proc anim_frame_due
.a8
.i16
    rep #$20
.a16
    lda temp
    cmp f:ANIMB_FRAME
    bne new
    sep #$20
.a8
    rts
new:
.a16
    sta f:ANIMB_FRAME
    lda f:ANIMB_ROW
    tax
    lda f:anim_battle_table + 4, x
    clc
    adc f:ANIMB_FRAME
    asl a
    sta temp
    asl a
    clc
    adc temp                    ; times ANIM_B_FRAME_ENTRY
    tax
    lda f:anim_battle_frames, x
    cmp f:ANIMR_DRAW
    bne other
    lda f:anim_battle_frames + 2, x
    sta f:ANIMR_NEW
    lda f:anim_battle_frames + 4, x
    sta f:ANIMR_NEW + 2
    sep #$20
.a8
    rts
other:
.a16
    sta f:ANIMR_DRAW
    ; What is shown stays where it was until its row changes.
    lda f:ANIMR_NEW
    sta f:ANIMR_OLD
    lda f:ANIMR_NEW + 2
    sta f:ANIMR_OLD + 2
    lda f:anim_battle_frames + 2, x
    sta f:ANIMR_NEW
    lda f:anim_battle_frames + 4, x
    sta f:ANIMR_NEW + 2
    sep #$20
.a8
    lda #0
.repeat 8, i                    ; ANIM_B_ROWS, which is not known yet here
    sta f:ANIMR_PTR + i * 4 + 3
.endrepeat
    sta f:ANIMR_NEXT
    sta f:ANIMR_ROWS
    rep #$20
.a16
    lda f:ANIMR_DRAW
    cmp #$FFFF
    bne drawn
    sep #$20                    ; a frame that draws nothing
.a8
    lda #0
    sta f:ANIMR_SHOWN
    sta f:ANIMR_FIRST
.repeat 8, i
    sta f:ANIMR_PTR + i * 4 + 2
.endrepeat
    rts
drawn:
.a16
    asl a
    asl a
    tax
    lda f:anim_battle_drawings, x
    sta code_ptr
    inc a                       ; past the count: the first row's entry
    sta f:ANIMR_REC
    sep #$20
.a8
    lda f:anim_battle_drawings + 2, x
    sta code_ptr + 2
    sta f:ANIMR_REC + 2
    lda [code_ptr]
    cmp f:ANIMR_ROOM            ; never more than the map has: the version
    bcc fits                    ; is the room's. A cartridge that said
    lda f:ANIMR_ROOM            ; otherwise would write past its rows.
fits:
    sta f:ANIMR_ROWS
    ; From the row after the last of the one shown, around: first the rows
    ; that one does not use.
    lda f:ANIMR_ROOM
    sec
    sbc f:ANIMR_SHOWN
    sta f:ANIMR_FREE
    lda f:ANIMR_FIRST
    clc
    adc f:ANIMR_SHOWN
    cmp f:ANIMR_ROOM
    bcc in_room
    sbc f:ANIMR_ROOM
in_room:
    sta f:ANIMR_FIRST
    jmp anim_row_next
.endproc

; The drawing's next row: its tiles built in `ANIMB_BUF` for the vblank, and
; its objects noted for when they go up. It is built now, out here: the
; vblank only copies.
.proc anim_row_next
.a8
.i16
    rep #$20
.a16
    lda f:ANIMR_REC
    sta code_ptr
    clc
    adc #3
    sta f:ANIMR_PEND            ; its objects: their count, past the stream
    sep #$20
.a8
    lda f:ANIMR_REC + 2
    sta code_ptr + 2
    sta f:ANIMR_PEND + 2
    rep #$20
.a16
    lda [code_ptr]
    sta f:ANIMR_STREAM
    sep #$20
.a8
    ldy #2
    lda [code_ptr], y
    sta f:ANIMR_STREAM + 2
    iny
    lda [code_ptr], y           ; how many objects, four bytes each, and
    pha                         ; whether its tiles travel uncompressed
    rep #$20
.a16
    and #<~ANIM_B_PLAIN
    asl a
    asl a
    clc
    adc #4
    clc
    adc f:ANIMR_REC
    sta f:ANIMR_REC             ; the row after it
    sep #$20
.a8
    lda f:ANIMR_NEXT
    inc a
    sta f:ANIMR_NEXT
    dec a
    clc
    adc f:ANIMR_FIRST           ; which of the map's rows, around
    cmp f:ANIMR_ROOM
    bcc in_room
    sbc f:ANIMR_ROOM
in_room:
    sta f:ANIMR_SEND
    pla                         ; ANIM_B_PLAIN is bit 7
    bmi plain                   ; goombario: pull-branch: the count pulled carries it
    jsl f:anim_row_build + FAST ; from the fast mirror: see MEMSEL
built:
    lda #1
    sta f:ANIMB_UPLOAD          ; the next vblank with room sends it to VRAM
    rts
    ; Nothing to build: its length, a word, and its tiles after it.
plain:
    lda f:ANIMR_STREAM + 2
    sta code_ptr + 2
    sta f:ANIMR_SRC + 2
    rep #$20
.a16
    lda f:ANIMR_STREAM
    sta code_ptr
    inc a
    inc a
    sta f:ANIMR_SRC
    lda [code_ptr]
    sta f:ANIMR_LEN
    sep #$20
.a8
    bra built
.endproc

.segment "FAR4"

; The row that waits, to VRAM: 2 KB at most, less the tiles past the last one
; its objects read. `flush_video` calls it inside vblank
; and it is taken out of the pose budget, the same as a step of the ChipSet
; animation: up to four poses out of the five.
.proc anim_drawing_dma
.a8
.i16
    ; From far RAM, where `anim_row_build` built it when the tick chose it, or
    ; straight from the cartridge if it travels uncompressed.
    lda f:ANIMR_SEND
    asl a
    rep #$20
.a16
    and #$00FF
    tax
    lda f:ANIMR_SRC
    sta A1T0L
    lda f:ANIMR_VRAM, x
    sta VMADDL
    lda f:ANIMR_LEN
    sta DAS0L
    clc
    adc #511
    xba
    and #$00FF
    lsr a                       ; in 512-byte poses, up
    sep #$20
.a8
    sta temp
    lda f:ANIMR_SRC + 2
    sta A1B0
    lda #$80                    ; a word at a time, incrementing on $2119
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    ; What it took, in 512-byte poses, subtracted and not set: that way it
    ; adds to whatever the tint or a line of the window already took.
    lda vq_cap
    sec
    sbc temp
    bcc one
    bne remains
one:
    lda #1                      ; there is always room left for one pose
remains:
    sta vq_cap
    rtl
.endproc

; The drawing's objects, if an animation is being drawn.
;
; They go **after the picture and before the characters**, which is RM2k's
; order: `Priority_Timer` is 140, `Priority_PictureOld` 120,
; `Priority_BattleAnimation` 110 and `Priority_Player` 40. In OAM that is the
; order of the list, because the lowest index wins.
;
; **And here it is decided whether the row that waits goes up in the coming
; vblank**, with what the vblank used to look at —a window's line, a
; substitution's layer, a big picture—: `build_oam` is the tick's last step,
; so they are what the vblank will find, and the objects built now are the
; ones on the screen with those tiles. `ANIMR_GO` tells the vblank.
.proc anim_drawing_oam
.a8
.i16
    lda f:ANIMB_ACTIVE
    bne has
    rtl
has:
    lda f:ANIMB_UPLOAD
    bne asked
far_decided:
    jmp decided
asked:
    lda f:ANIMR_GO
    bne far_decided             ; a second pass of `build_oam`
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON: the vblank is the picture's
    bcs far_decided
    lda f:SUB_SEND              ; a substitution's layer takes it whole
    bne far_decided
    ; **Not in a vblank the window takes**: a line of a box —the last one
    ; comes with the box's appearance— or a System's window, which are 1920
    ; bytes and the HDMA's tables on their own. With the row on top the
    ; vblank ran ten lines past its end, and the window's HDMA was turned on
    ; there, mid-frame: on the console and in bsnes its face channel ran
    ; that frame from a stale table and wrote garbage into the map's
    ; palettes, which stayed. taro saw it on 2026-10-19 in Zounds' map 89,
    ; whose tower plays an animation and opens a box while it draws.
    lda msg_upload
.if ::WINDOW_SYSTEMS > 1
    ora f:WINDOW_SWAP
.endif
    bne far_decided
    ; **Nor in the one a box that is done waits for**, with no line of its
    ; own to send: it builds the window's HDMA tables, some ten lines at the
    ; vblank's end. With the row on top the vblank ended on the third line of
    ; the picture on A Blurred Line's map 311, 2026-12-23, `hdma_on` left the
    ; HDMA for the next one, and a picture's shadow was not there that frame.
    lda msg_state
    cmp #2
    beq far_decided
    lda #1
    sta f:ANIMR_GO
    lda f:ANIMR_SEND
    asl a
    asl a
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    ; Noted, and shown with the drawing's last row; or before, if it goes
    ; over one of the drawing shown.
    rep #$20
.a16
    lda f:ANIMR_PEND
    sta f:ANIMR_STAGE, x
    sep #$20
.a8
    lda f:ANIMR_PEND + 2
    sta f:ANIMR_STAGE + 2, x
    lda f:ANIMR_NEXT
    cmp f:ANIMR_ROWS
    bcs whole                   ; C at 1: the last one
    lda f:ANIMR_FREE
    cmp f:ANIMR_NEXT
    bcs decided
whole:
    php                         ; C: the drawing is whole
    ldx #0
turn:
    rep #$20
.a16
    lda f:ANIMR_STAGE + 2, x
    and #$00FF
    beq not_new
    ora #$0100                  ; where the new drawing goes
    sta f:ANIMR_PTR + 2, x
    lda f:ANIMR_STAGE, x
    sta f:ANIMR_PTR, x
    lda #0
    sta f:ANIMR_STAGE + 2, x
    bra turned
not_new:
    ; Not one of the new rows, or one already shown: the old one's go with
    ; the new one's last.
    lda f:ANIMR_PTR + 2, x
    and #$FF00
    bne turned
    lda 1, s                    ; C
    lsr a
    bcc turned
    lda #0
    sta f:ANIMR_PTR + 2, x
turned:
    sep #$20
.a8
    inx
    inx
    inx
    inx
    cpx #ANIM_B_ROWS * 4
    bcc turn
    plp
    bcc decided                 ; goombario: pull-branch: the C of the `php` above, whether the drawing is whole
    lda f:ANIMR_ROWS            ; the drawing is whole on the screen
    sta f:ANIMR_SHOWN
decided:
    ; Rows outside the sprites' tiles are in the ground's, which a big
    ; picture takes while it is up —word 0 to $3FFF, see big_picture.s—:
    ; nothing of the animation is drawn under one, on a map with such rows.
    lda f:ANIMR_ELSE
    beq in_tiles
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcc in_tiles
    rtl
in_tiles:
    lda f:ANIMB_TARGET
    cmp #ANIM_B_GLOBAL
    bne single
    jmp global
single:
    cmp #ANIM_B_SCREEN
    bne on_target
    jmp screen
on_target:
    ; On the target: the center of its cell and its feet, which is
    ; `GetScreenX()` and `GetScreenY(false)`, minus the camera. The frames'
    ; places already have `Animation::Position`'s shift in them.
    cmp #0
    bne event
    rep #$20
.a16
    lda hero_x
    sta temp
    lda hero_y
    sta temp + 2
    sep #$20
.a8
    bra with_cell
event:
    dec a                       ; the target is the event index plus one
    CALL0 event_npc
    cpy #$FFFF
    beq cell                    ; no row: an event without a graphic
    lda npc_buf + 14, y
    bne with_row
cell:
    ; **An event nothing is drawn of is still a place**: RM2k draws the
    ; animation on a target with no graphic —a door's lock, a spot on the
    ; floor— as on any other. Its cell is in `ev_pos_buf`, which every
    ; event has; `event_npc` left the event in `temp`.
    rep #$20
.a16
    lda temp
    and #$00FF
    asl a
    asl a                       ; EV_STRIDE bytes per event
    tay
    lda ev_pos_buf, y
    asl a
    asl a
    asl a
    asl a
    sta temp
    lda ev_pos_buf + 2, y
    asl a
    asl a
    asl a
    asl a
    sta temp + 2
    sep #$20
.a8
    bra with_cell
with_row:
    rep #$20
.a16
    lda npc_buf + 0, y
    sta temp
    lda npc_buf + 2, y
    sta temp + 2
    sep #$20
.a8
with_cell:
    rep #$20
.a16
    lda temp
    clc
    adc #8                      ; the center of the cell
    sec
    sbc screen_x
    sta obj_x
    lda temp + 2
    clc
    adc #16                     ; its feet
    sec
    sbc camera_y
    sta obj_y
.ifdef wrap_maps
    jsl f:wrap_fold_obj         ; on the lap the screen is on: see wrap.s
.endif
    lda obj_x
    sta f:ANIMR_BX
    lda obj_y
    sta f:ANIMR_BY
    sep #$20
.a8
    bra draw
screen:
.a8
    rep #$20
.a16
    lda #ANIM_B_CENTER_X
    sta f:ANIMR_BX
    lda #ANIM_B_CENTER_Y
    sta f:ANIMR_BY
    sep #$20
.a8
draw:
    lda code_ptr + 2
    pha
    rep #$20
.a16
    lda code_ptr
    pha
    sep #$20
.a8
    jsr anim_rows_oam
    rep #$20
.a16
    pla
    sta code_ptr
    sep #$20
.a8
    pla
    sta code_ptr + 2
    rtl

    ; A `global` one: the same drawing at each point of a grid fixed to the
    ; map, from the one at or before the screen's corner, three each way. A
    ; point whose drawing cannot reach the screen is skipped whole: the
    ; version's table has how far its drawings go, in eights.
global:
.a8
    lda code_ptr + 2
    pha
    rep #$20
.a16
    lda code_ptr
    pha
    ; Minus the camera's place in its cell of the grid.
    lda screen_x
by_x:
    cmp #ANIM_GRID_X
    bcc x_found
    sbc #ANIM_GRID_X
    bra by_x
x_found:
    eor #$FFFF
    inc a
    sta f:ANIMR_BX
    lda camera_y
by_y:
    cmp #ANIM_GRID_Y
    bcc y_found
    sbc #ANIM_GRID_Y
    bra by_y
y_found:
    eor #$FFFF
    inc a
    sta f:ANIMR_BY
    sep #$20
.a8
    lda #3
    sta f:ANIMR_GI + 1
down:
.a8
    lda #3
    sta f:ANIMR_GI
    rep #$20
.a16
    lda f:ANIMR_BX
    pha
across:
.a16
    jsr anim_point_seen
    sep #$20
.a8
    bcc skip
    jsr anim_rows_oam
skip:
    rep #$20
.a16
    lda f:ANIMR_BX
    clc
    adc #ANIM_GRID_X
    sta f:ANIMR_BX
    sep #$20
.a8
    lda f:ANIMR_GI
    dec a
    sta f:ANIMR_GI
    rep #$20
.a16
    bne across
    pla
    sta f:ANIMR_BX
    lda f:ANIMR_BY
    clc
    adc #ANIM_GRID_Y
    sta f:ANIMR_BY
    sep #$20
.a8
    lda f:ANIMR_GI + 1
    dec a
    sta f:ANIMR_GI + 1
    bne down
    rep #$20
.a16
    pla
    sta code_ptr
    sep #$20
.a8
    pla
    sta code_ptr + 2
    rtl
.endproc

; Carry set if the drawing at the grid's point `ANIMR_BX`, `ANIMR_BY` can
; reach the screen: its corner is left of the screen's right edge and above
; its bottom, and no further from the other two than its version's drawings
; go. Where the drawing before was is not looked at: a row of it at the
; screen's edge may go a frame early. Enters and leaves with A at 16 bits.
.proc anim_point_seen
.a16
.i16
    lda f:ANIMB_ROW
    tax
    lda f:anim_battle_table + 1, x
    and #$00FF
    asl a
    asl a
    asl a                       ; how wide its drawings get
    clc
    adc f:ANIMR_BX
    clc
    adc f:ANIMR_NEW
    bmi no
    beq no
    lda f:ANIMR_BX
    clc
    adc f:ANIMR_NEW
    bmi tall                    ; left of the screen, and reaching in
    cmp #256
    bcs no
tall:
    lda f:anim_battle_table + 2, x
    and #$00FF
    asl a
    asl a
    asl a
    clc
    adc f:ANIMR_BY
    clc
    adc f:ANIMR_NEW + 2
    bmi no
    beq no
    lda f:ANIMR_BY
    clc
    adc f:ANIMR_NEW + 2
    bmi yes
    cmp #224
    bcs no
yes:
    sec
    rts
no:
    clc
    rts
.endproc

; Every row's objects, from the point `ANIMR_BX`, `ANIMR_BY`. Clobbers
; `code_ptr`, which the caller keeps, and `temp`.
.proc anim_rows_oam
.a8
.i16
    lda #0
    sta f:ANIMR_I
each:
    rep #$20
.a16
    lda f:ANIMR_I
    and #$00FF
    tax
    lda f:ANIMR_PTR + 2, x      ; the bank, and which place
    and #$00FF
    bne shown
    jmp next
shown:
    lda f:ANIMR_PTR, x
    sta code_ptr
    lda f:ANIMR_PTR + 2, x
    sep #$20
.a8
    sta code_ptr + 2
    xba
    rep #$20
.a16
    and #$00FF
    beq old
    lda f:ANIMR_NEW
    clc
    adc f:ANIMR_BX
    sta temp
    lda f:ANIMR_NEW + 2
    bra placed
old:
    lda f:ANIMR_OLD
    clc
    adc f:ANIMR_BX
    sta temp
    lda f:ANIMR_OLD + 2
placed:
    clc
    adc f:ANIMR_BY
    sta temp + 2
    txa
    lsr a
    lsr a
    tax
    sep #$20
.a8
    lda f:ANIMR_TILE, x
    sta obj_tile                ; its first tile, whose low six bits are 0
    lda f:ANIMR_ATTR, x
    sta obj_attr
    lda [code_ptr]
    and #<~ANIM_B_PLAIN         ; how its tiles travel is `anim_row_next`'s
    bne some
    jmp next
some:
    rep #$20
.a16
    and #$00FF
    sta obj_y                   ; how many are left
    lda temp
    clc
    adc #32                     ; see `emit_object`: the edges in one compare
    sta temp
    lda temp + 2
    clc
    adc #32
    sta temp + 2
    lda oam_slot
    asl a
    asl a
    tax
    ldy #1
    ; **Its own `emit_object`**, with nothing in far RAM: a `global` one goes
    ; through its drawing at every point of the grid, a hundred and fifty
    ; objects on A Blurred Line's map 311, and at two calls and some 330
    ; cycles each they were a whole turn on their own. The step up of a map
    ; in mode 1 is not asked: these have the last priority already.
object:
.a16
    lda [code_ptr], y           ; x from the drawing's corner, nine bits; its
    and #$01FF                  ; tile in the row, six; and bit 15, a 32x32 one
    clc
    adc temp
    cmp #(256 + 32)
    bcs off_x
    sbc #31                     ; the carry is clear: 32
    sta obj_x
    iny
    iny
    lda [code_ptr], y           ; y, nine bits
    clc
    adc temp + 2
    cmp #(224 + 32)
    bcs off_y
    sbc #31
    cpx #128 * 4
    bcs full
    sep #$20
.a8
    sta oam + 1, x
    lda obj_x
    sta oam, x
    lda obj_x + 1
    lsr a
    ror high_acc                ; x's ninth bit
    dey
    lda [code_ptr], y
    asl a
    ror high_acc                ; and the size: `push_high`
    lsr a
    lsr a                       ; the tile, without x's ninth bit
    ora obj_tile
    sta oam + 2, x
    lda obj_attr
    sta oam + 3, x
    inx
    inx
    inx
    inx
    iny
    txa
    and #$0F
    bne not_full                ; the byte of the small table is not whole
    phx
    ldx high_ptr
    lda high_acc
    sta oam_high, x
    stz high_acc
    inx
    stx high_ptr
    plx
not_full:
    rep #$20
.a16
off_y:
    iny
    iny
    dec obj_y
    bne object
    bra row_done
off_x:
    iny
    iny
    iny
    iny
    dec obj_y
    bne object
row_done:
full:
    txa
    lsr a
    lsr a
    sta oam_slot
next:
    sep #$20
.a8
    lda f:ANIMR_I
    clc
    adc #4
    sta f:ANIMR_I
    cmp #ANIM_B_ROWS * 4
    bcs done
    jmp each
done:
    lda #$02                    ; the characters after it are 32x32, and
    sta obj_big                 ; `build_oam` says so once, before the timer
    rts
.endproc

.popseg
