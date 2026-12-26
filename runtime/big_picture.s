.segment "FAR"
.a8
.i16

; --- the big pictures: BG1 in mode 1 -------------------------------------------
;
; A `ShowPicture` too big for the sprites —an instructions page, a photo of
; the whole screen, the end of the game— is drawn in **BG1, with the console
; in mode 1 while it is up**: `decisions/large-pictures-in-mode-1.md` in the book.
; Mode 1 reads BG1 at 4 bits a pixel and BG2 as mode 3 already did, so the
; message window, which is BG2, goes on as it was; the map is gone. Which
; pictures go here and how they are drawn is the converter's —see
; rm2k-snes/convert/src/pictures.rs—, and each is an entry of `big_table`: see
; `big_pictures_section` in rm2k-snes-mapdata.
;
; **Showing one takes the screen off**: 30 KB of tiles do not go up in a
; vblank. `big_load` turns the screen off and sends the tiles to VRAM by DMA
; straight from the cartridge —they are stored raw: see
; `big_pictures_section` in rm2k-snes-mapdata—, and the tilemap, already
; decompressed; the screen comes back on in the next vblank, the brightness
; as it was. **One frame of black, if it all fits in one**: so what does not
; need the screen off goes before it, `big_dark` turns it off in a vblank
; and not wherever the beam is, and a picture that takes another's place
; leaves alone what that one already put in place, BIG_SET. Ib's storybook
; is 76 of them, one after another; until 2026-12-22 each was two to four
; black frames.
;
; **Where it lives is the same in every VRAM layout**: its tiles from word
; 0 to $3FFF —the 1024 a tilemap entry names—, over the sprites and the
; map's tiles, and its tilemap at $4000. The window's tilemap is in that
; range in four layouts —"window", at $1C00, and three of the panorama
; ones, at $1800—, so it moves to $4800 meanwhile, in all of them. The
; window's tiles are at $5000 or above in every layout, and so are BG2's
; base and tiles but in "panorama" and the veil's, whose BG2 base is at
; $4000 —where the picture's tilemap goes—. The layer above the map is BG2
; too, and in mode 1 it would draw over the picture: its tilemap is
; emptied, naming a blank tile —BG2's tile 0, or in those two
; BIG_BLANK_VRAM: see `big_load`—. The sprites are off: RM2k draws pictures over the characters,
; and the picture covers the screen; but for one that keeps them —see
; BIG_KEEPS below—.
;
; **Erasing it reloads the map**, the way coming back from a battle does,
; with its two black frames: `big_back_far`, in picture.s. A map change
; erases it as RM2k does, and the load puts everything back.
;
; While it is up the vblank does not upload poses, strips of the map, nor
; the ChipSet's animation —they would land on the picture—, nor the tint:
; RM2k does not tint pictures, and the map's palettes are reloaded tinted
; when it goes. See `flush_video`.
;
; **It slides sideways by scrolling the layer**, since 2026-12-07: BG1's
; horizontal scroll, as `big_move` scrolls it up and down. See "The slide"
; at the end of this file.
;
; **Up and down it scrolls any distance in any time**, since 2026-12-23,
; and **one too tall for the layer is fed to it row by row** as it does:
; see "The scroll up and down" and "The layer fed row by row", after the
; slide.

; Where the layer lives, in VRAM words.
BIG_VRAM_MAP    = $4000
; **A layer that leaves the sprite bank alone keeps the small pictures over
; it**: bit 7 of its BG1SC byte, for every one of 512 tiles or fewer
; without a texture —`keep_objects` in rm2k-snes/convert/src/pictures.rs—.
; Its tiles then go from word $2000, past the 512 object tiles OAM names,
; at most 512 of them up to the tilemap; BG1's base says so; and the
; sprites stay on, drawing only the pictures —`pic_oam`—, which are
; uploaded with the map, and of them only those of a higher number than the
; layer's, which RM2k draws over it: `pic_covered`. The characters are the
; map's, and stay hidden like it. A Blurred Line's tutorial puts its cursor
; over `AG717Tutorial1` that way, and Sunset its menu over `GrayScreen`;
; until 2026-12-14 only a layer drawn over its map's still panorama kept
; them —`still_over` in the converter—: Zounds' skill screen, map 190, whose
; selectors and face go over a frame with holes.
;
; **What a layer leaves of the sprites is `big_keep`'s**, when it is
; loaded: the map's bank as it was, if no layer was up; its pictures moved
; down, after one with BIG_LOW, and then they are drawn from there until
; the map comes back, under any layer that keeps them; nothing, after one
; that took it —a layer that does not keep the sprites, or one with a
; texture, which takes VRAM's lower half—, and then the small pictures are
; not drawn over a layer that keeps them either, until the map comes back.
BIG_KEEPS       = $80
BIG_KEEP_VRAM   = $2000
; **One of 513 to 768 tiles keeps them too**, with BIG_LOW as well: its
; tiles go from word $1000, past the first 256 object tiles, up to the
; tilemap; and the map's pictures, which may be past those, are moved down
; to them before —`big_move_pictures`—, over the characters', which are not
; drawn while it is up. Desert Nightmare's town maps, some 700 tiles each,
; show their cursor that way.
BIG_LOW         = $40
BIG_LOW_VRAM    = $1000
.assert BIG_LOW_VRAM + 768 * 16 = BIG_VRAM_MAP, error, "768 tiles from BIG_LOW_VRAM reach the tilemap: `BIG_KEEP_TILES` in rm2k-snes-mapdata"
.assert BIG_LOW_VRAM = 256 * 16, error, "BIG_LOW_VRAM leaves the first 256 sprite tiles alone"
; **One drawn over its map's panorama lets the lower ones be seen**, with
; BIG_LOWER_SEEN as well: RM2k shows them through its holes, and the
; console draws them over it whole. Zounds' skill list, under the frame
; that clips it when it scrolls.
BIG_LOWER_SEEN  = $20
.assert BIG_KEEP_VRAM + 512 * 16 = BIG_VRAM_MAP, error, "512 tiles from BIG_KEEP_VRAM reach the tilemap: `BIG_KEEP_TILES` in rm2k-snes-mapdata"
.assert BIG_KEEP_VRAM >= 512 * 16, error, "BIG_KEEP_VRAM leaves the 512 sprite tiles alone"
BIG_VRAM_WINDOW = $4800
; BG12NBA's high nibble when BG2's base is the picture's tilemap, and the
; empty tile the layer above names then: see `big_load`. Past the window's
; moved tilemap and before BG2's tile 256, the window's first: in the
; panorama's first stretch, which the map's load puts back.
BIG_BG2_OVER_MAP = (BIG_VRAM_MAP >> 12) << 4
BIG_BLANK_BYTE  = $C0
BIG_BLANK_VRAM  = BIG_VRAM_MAP + ((((BIG_BLANK_BYTE & $03) << 8) | BIG_BLANK_BYTE) * 16)
.assert BIG_BLANK_VRAM >= BIG_VRAM_WINDOW + $400, error, "the blank tile is on the window's moved tilemap"
.assert BIG_BLANK_VRAM + 16 <= BIG_VRAM_MAP + 256 * 16, error, "the blank tile is on the window's tiles"
.assert BIG_BLANK_BYTE & $20 = 0, error, "the blank tile's entries ask for priority"
; BG1SC carries the tilemap's address in its six high bits; the size bits
; come with each picture.
BIG_BG1SC       = >BIG_VRAM_MAP
BIG_WIDE_TALL   = $03               ; the size bits of the entry's byte
; Its palettes: the seven above the window's. `BIG_PALETTES` in
; rm2k-snes/convert/src/pictures.rs, which the emission in rm2k-snes-mapdata
; checks against.
BIG_PALETTES    = 7
BIG_CGRAM       = 16
; The wave's HDMA table: two stretches of half the screen's lines, each a
; count with bit 7 —one value per line— and two bytes per line, and a zero.
BIG_WAVE_LINES  = 112
BIG_WAVE_BYTES  = 2 * (1 + 2 * BIG_WAVE_LINES) + 1
.assert BIG_PAL >= ANIM_DRAWINGS, error, "the big picture's palette steps on the carried bytecode"
.assert BIG_PAL + BIG_PALETTES * 32 <= BIG_WAVE_A, error, "the big picture's palette steps on its wave"
.assert BIG_WAVE_A + BIG_WAVE_BYTES <= BIG_WAVE_B, error, "the two wave tables overlap"
.assert BIG_WAVE_B + BIG_WAVE_BYTES <= ANIM_DRAWINGS_END, error, "the wave table goes past LZ2_BUFFER"
; The scrolls of one turn of the wave, a word each, and the first of them
; again for the fourteen lines that start near its end: see `big_wave_table`.
BIG_TURN        = 32 * 2
BIG_RING_BYTES  = BIG_TURN * 3 / 2
.assert BIG_RING >= BIG_M7_END && BIG_RING >= BIG_WAVE_B + BIG_WAVE_BYTES, error, "the wave's ring steps on the picture's bytes"
; The bank the two tables are in, with X their address in it: see
; `big_wave_table`. A `.define`, like the debug screen's: it is not a
; tenant of the half, only its bank.
.define BIG_WAVE_BANK +(^BIG_WAVE_A << 16)

; An entry of `big_table`: see `big_pictures_section` in rm2k-snes-mapdata.
BE_TILES  = 0                   ; long: the tiles, raw
BE_MAP    = 3                   ; long: the tilemap's
BE_COLORS = 6                   ; long: the colours, raw
BE_BYTES  = 9                   ; word: the tiles' bytes
BE_SIZE   = 11                  ; byte: BG1SC's size bits, BIG_KEEPS and BIG_LOW
BE_VOFS   = 12                  ; word: BG1VOFS with the scroll at zero
BE_HALF_Y = 14                  ; word: half its height, in RM2k's pixels
BE_CORNER_Y = 16                ; word: its top on the console's screen, as shown

; The entry of picture BIG_IMG, in X. Enters and leaves with A at eight bits,
; and clobbers it.
.proc big_entry
.a8
.i16
    rep #$20
.a16
    lda f:BIG_IMG
    asl a
    asl a
    asl a
    asl a
    asl a                       ; BIG_ENTRY bytes each
    tax
    sep #$20
.a8
    rts
.endproc
.assert BIG_ENTRY = 32, error, "big_entry multiplies by thirty-two"

; No big picture, and no layer: on reset and on every map change, which
; reloads the map anyway. Only the registers the load does not write are put
; back here: the mode and the main screen. Called from `pic_clear`.
.proc big_clear
.a8
.i16
    lda f:BIG_FLAGS
    lsr a
    bcc off
    lda #$03
    sta BGMODE
    lda #$13                    ; as `ppu_init`: the two layers and the sprites
    sta TM
off:
    lda #0
    sta f:BIG_FLAGS
    sta f:BIG_UNDER_NUM
.ifdef SCREEN_HOLES
    sta f:HOLE_NUM              ; nor a hole in the black: screen_hole.s
.endif
.ifdef SCREEN_DIMS
    jsl f:dim_clear             ; nor a black over the screen: screen_dim.s
.endif
    lda #<BIG_NONE
    sta f:BIG_IMG
    sta f:BIG_IMG + 1
    rts
.endproc

; `OP_BIG_SHOW`: number, image (word), r, g, b, transparency, saturation, wave, x.
; Enters with Y on the operands and leaves it past them. The picture is up
; with its tone from this frame on, its centre at that x, unscrolled up or
; down and with its wave starting over, as `Game_Pictures::Show` leaves it.
;
; **The console shows one, and remembers the one under it**: RM2k draws a
; higher number over a lower one, and a big picture covers the screen, so
; of two only the higher is seen —until it goes, and the other is seen
; again: Desert Nightmare's notes, 17, over its menu's burning face, 6—.
; One of a higher number than the one up pushes that one under —`big_push`—;
; one of a lower number goes under it unseen, unless the one there already
; is higher —it would cover it too—. A third is lost: no scene of the games
; stacks three.
;
; The windows a picture covers are the compiler's, which does not know which
; one is up: a picture that goes under unseen still uncovers the windows
; above its number, and the one that comes back when the top one goes
; covers none —see `window_cover` in the event compiler—. Desert
; Nightmare's face is under all of its windows.
.proc big_show
.a8
.i16
    jsl f:big_takes             ; a small picture of its number goes
.ifdef SCREEN_HOLES
    ; A hole in the black takes no layer: see screen_hole.s. And a big
    ; picture up under its number goes, as if erased.
    jsl f:hole_show
    bcc drawn
.ifdef SCREEN_DIMS
    jsl f:dim_erase             ; or a black over the screen
.endif
    jmp big_erase_layer
drawn:
.endif
.ifdef SCREEN_DIMS
    ; Nor does a black over the whole screen: see screen_dim.s.
    jsl f:dim_show
    bcc layer
    jmp big_erase_layer
layer:
.endif
    iny
    rep #$20
.a16
    lda [code_ptr], y           ; the image, a word
    pha
    dey
    sep #$20
.a8
    lda [code_ptr], y           ; the number, over it
    pha
    iny
    iny
    iny
    lda f:BIG_FLAGS
    lsr a
    bcc top                     ; none up: it is the one shown
    lda 1, s
    cmp f:BIG_NUM
    beq top                     ; the same number: it takes its place
    bcc under                   ; lower: it goes under the one up
    jsr big_push                ; higher: the one up goes under it
top:
    pla
    sta f:BIG_NUM
    ldx #$0000
operands:
    lda [code_ptr], y
    iny
    sta f:BIG_TONE, x           ; r, g, b, transparency, saturation, wave:
    inx                         ; the same order as their RAM
    cpx #6
    bne operands
    phy
    ; A ramp of the big one is over: the new picture starts still.
    lda f:PIC_RAMP
    cmp #PIC_BIG
    bne no_ramp
    lda #PIC_NONE
    sta f:PIC_RAMP
no_ramp:
    lda #0
    sta f:BIG_PHASE
    sta f:BIG_Y
    sta f:BIG_Y + 1
    ; The same picture again is its tone; another one is a load.
    lda f:BIG_FLAGS
    lsr a
    bcc load
    rep #$20
.a16
    lda 3, s                    ; the image, under the cursor
    cmp f:BIG_IMG
    sep #$20                    ; which keeps Z
.a8
    bne load
    jsr big_m7_again            ; one with a texture may have to go up again
    bcs load
    jsr big_palette             ; its tone
    bra loaded
load:
    rep #$20
.a16
    lda 3, s
    sta f:BIG_IMG
    sep #$20
.a8
    jsr big_load
loaded:
    jsr big_wave_flag
    ply
    jsl f:big_show_x            ; the x, now that the image is known
    pla                         ; the image
    pla
    rtl
under:
    ; Under the one up, unseen: remembered, but under a higher one that is
    ; already there, which would cover it.
    lda f:BIG_UNDER_NUM
    cmp 1, s
    bcc remember                ; none there —0— or a lower one
    beq remember                ; the same number: it takes its place
    pla
    pla                         ; and the image
    pla
    rep #$20
.a16
    tya
    clc
    adc #8                      ; past its tone and its x
    tay
    sep #$20
.a8
    rtl
remember:
    pla
    sta f:BIG_UNDER_NUM
    rep #$20
.a16
    pla
    sta f:BIG_UNDER_IMG
    sep #$20
.a8
    ldx #$0000
tone:
    lda [code_ptr], y
    iny
    sta f:BIG_UNDER_TONE, x
    inx
    cpx #6
    bne tone
    iny                         ; its x: it comes back where it was drawn
    iny
    rtl
.endproc
.assert BIG_TRANS = BIG_TONE + 3 && BIG_SAT = BIG_TONE + 4 && BIG_WAVE = BIG_TONE + 5, error, "big_show reads its operands in the order of their RAM"

; The big one that is up goes under: its number, its entry and its tone —or
; where its ramp goes, which RM2k's picture goes on to while covered—. What
; was under before is lost: it was lower, and two are not kept.
.proc big_push
.a8
.i16
    lda f:BIG_NUM
    sta f:BIG_UNDER_NUM
    rep #$20
.a16
    lda f:BIG_IMG
    sta f:BIG_UNDER_IMG
    sep #$20
.a8
    ldx #$0000
tone:
    lda f:BIG_TONE, x           ; r, g, b, transparency, saturation, wave
    sta f:BIG_UNDER_TONE, x
    inx
    cpx #6
    bne tone
    lda f:PIC_RAMP
    cmp #PIC_BIG
    bne still
    ldx #$0000
ramp:
    lda f:PIC_TO, x             ; r, g, b, transparency
    sta f:BIG_UNDER_TONE, x
    inx
    cpx #4
    bne ramp
    lda f:BIG_WAVE_TO
    sta f:BIG_UNDER_TONE + 5
still:
    rts
.endproc

; BIG_WAVE_ON as the strength says.
.proc big_wave_flag
.a8
.i16
    lda f:BIG_FLAGS
    and #$FF ^ BIG_WAVE_ON
    sta f:BIG_FLAGS
    lda f:BIG_WAVE
    beq still
    lda f:BIG_FLAGS
    ora #BIG_WAVE_ON
    sta f:BIG_FLAGS
still:
    rts
.endproc

; Picture BIG_IMG into the layer, with the tone it has and the screen off:
; its tiles and its tilemap to VRAM, the window's tilemap moved, the layer above emptied, and
; the registers. Leaves BIG_ON set; the screen comes back on in the next
; vblank, from `brightness`.
.proc big_load
.a8
.i16
    jsl f:tail_now              ; in the pass before a map shows, its window
                                ; first: see `black_pass`
    jsl f:big_ahead             ; the tilemap, and the palette after it:
    jsr big_palette             ; what does not need the screen off
    jsl f:big_dark              ; what follows writes VRAM by DMA
    jsr big_m7_leave            ; what one with a texture took, back
    lda #$80
    sta VMAIN
    jsr big_entry
    ; One with a texture goes in VRAM's upper half: big_picture_zoom.s.
    rep #$20
.a16
    lda f:big_table + BE_M7_BYTES, x
    beq plain
    sep #$20
.a8
    jsl f:big_keep              ; what it leaves of the sprites: nothing
    jmp big_load_hybrid
plain:
.a16
    phx
    ; The tilemap first: `big_keep` moves the sprites through LZ2_BUFFER,
    ; where it is.
    lda #$1000                  ; two screens of 32x32
    sta DAS0L
    lda #BIG_VRAM_MAP
    sta VMADDL
    sep #$20
.a8
    jsr big_to_vram
    plx                         ; its entry: `big_to_vram` takes X
    phx
    jsl f:big_keep              ; what it leaves of the sprites
    ; The tiles, from the cartridge to word 0, or past the sprites' for one
    ; that keeps them: BIG_TILES, which `big_keep` answered.
    rep #$20
.a16
    lda f:big_table + BE_BYTES, x
    sta DAS0L
    lda f:big_table + BE_TILES, x
    sta A1T0L
    lda f:BIG_TILES
    sta VMADDL
    sep #$20
.a8
    lda f:big_table + BE_TILES + 2, x
    sta A1B0
    jsr big_dma_vram
.ifdef BIG_FED_LAYERS
    jsl f:big_fed_load          ; one fed row by row: the rows around the screen
.endif
    ; With another big picture up, the window and the layer above are as
    ; that one left them: see BIG_SET.
    lda f:BIG_FLAGS
    and f:BIG_SET               ; BIG_ON
    bne registers
    ; The window's tilemap where the layer does not reach, and HDMA's table
    ; pointing at it from the window's line down; `load_window` puts both
    ; back when the map returns.
    jsl f:big_stamp_far + FAST
    lda #>BIG_VRAM_WINDOW
    sta f:MSG_SC
    jsl msg_hdma_build          ; the window's stretch, pointing there
    ; The layer above, empty: every entry names BG2's tile 0, which is
    ; blank in every layout but those whose BG2 base is BIG_VRAM_MAP
    ; —"panorama" and the veil's, see `vram.rs` in rm2k-snes-mapdata—.
    ; There tile 0 is the first sixteen words of the picture's tilemap,
    ; and it drew a field of short dashes wherever the picture does not
    ; reach: Vampires Dawn's Alaine on map 17, over the panorama `Space`.
    ; In those the entries name BIG_BLANK_VRAM instead, emptied here.
    lda #$09                    ; two registers, the source fixed
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #^big_zero
    sta A1B0
    ldx map_ofs
    lda f:map_table + M_BG12NBA_VALUE, x
    and #$F0
    ldy #.loword(big_zero)
    cmp #BIG_BG2_OVER_MAP
    bne fill
    rep #$20
.a16
    lda #BIG_BLANK_VRAM
    sta VMADDL
    sty A1T0L
    lda #32                     ; a 4bpp tile
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    ldy #.loword(big_blank_entry)
fill:
    rep #$20
.a16
    lda #VRAM_ABOVE_MAP
    sta VMADDL
    sty A1T0L
    lda #$1000                  ; its two screens of 32x32
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
registers:
    ; The registers: mode 1, BG1's tiles from BIG_TILES and BG2's where the
    ; map has them, BG1's tilemap at its place and size, and the two layers
    ; without the sprites —or with them, for one that keeps them—.
    lda #$01
    sta BGMODE
    ldx map_ofs
    lda f:map_table + M_BG12NBA_VALUE, x
    and #$F0
    ora f:BIG_NBA               ; BIG_TILES': see `big_keep`
    sta BG12NBA
    plx
    lda f:big_table + BE_SIZE, x
    and #BIG_WIDE_TALL
    ora #BIG_BG1SC
    sta BG1SC
    lda f:big_table + BE_SIZE, x
    asl a                       ; BIG_KEEPS to the carry
    lda #$03
    bcc layers                  ; `lda` does not touch the carry
    lda #$13                    ; and the sprites, as `ppu_init`
layers:
    sta TM
    ; And the window mask on the objects alone. A painted or flattened map
    ; masks BG1 on a window's lines —its cells in front of the hero would
    ; cover the window: `PANO_HDMA` in pano.s—, and with the picture up BG1
    ; is the picture: Desert Nightmare's menu over a painted map showed its
    ; burning face black across the windows' lines. The map's load puts it
    ; back when the picture goes.
    lda #$10
    sta TMW
    lda #BIG_ON
    sta f:BIG_SET
    ora f:BIG_FLAGS
    sta f:BIG_FLAGS
    rts
.endproc

; From `back_to_map`, with the map's VRAM and registers just put back and the
; screen off: the big picture that was up goes up again over it, as in RM2k,
; where a battle, a shop or the slot screen takes nothing from the pictures.
; Its tone, its scroll and what is left of its ramp are in RAM; its wave's
; table is built again every frame. Until 2026-12-23 BIG_ON stayed set over
; the map, and the vblank scrolled the map as the picture. One with a texture
; that had been zoomed comes back at the size it was shown at: its size was in
; what the screen or the battle decompressed over, `BIG_M7_SHOW`'s bytes. A
; `big_back_far` finds no picture up, and nothing happens.
.proc big_again
.a8
.i16
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcc none
    and #BIG_TEXTURE >> 1
    beq load
    ; How much of its texture had gone up is lost too, so `big_m7_leave` puts
    ; back all that it takes from the window: a shop or the slot screen does
    ; not.
    lda #BIG_PIECE_WINDOW
    sta f:BIG_M7_PIECE
    lda #0
    sta f:BIG_M7_DONE
    sta f:BIG_M7_DONE + 1
load:
    jsr big_load
none:
    rtl
.endproc

; DAS0L bytes from LZ2_BUFFER to where VMADDL points, word by word.
.proc big_to_vram
.a8
.i16
    ldx #.loword(LZ2_BUFFER)
    stx A1T0L
    lda #^LZ2_BUFFER
    sta A1B0
    ; and on into `big_dma_vram`
.endproc
; DAS0L bytes from A1B0:A1T0L to where VMADDL points, word by word. The
; picture's tiles may be in the `.msu`, in a cartridge that needs it: see
; `msu_dma0`.
.proc big_dma_vram
.a8
.i16
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
.ifdef MSU_REQUIRED
    jsr msu_dma0
.endif
    lda #$01
    sta MDMAEN
    rts
.endproc

; A zero word, which the DMA repeats to empty a tilemap.
big_zero:
    .word 0
; The byte the DMA repeats into the layer above where BG2's tile 0 is the
; picture's tilemap: the source is fixed, so an entry is two of it. Its
; tile number is its two low bits over itself; the flips and the palette
; it also sets do not matter on an empty tile.
big_blank_entry:
    .byte BIG_BLANK_BYTE

; The picture's palette with its tone, its transparency and its saturation,
; for the vblank: see `big_palette_build` in picture.s.
.proc big_palette
.a8
.i16
    jsr big_entry
    rep #$20
.a16
    lda f:big_table + BE_COLORS, x
    sta tint_ptr
    sep #$20
.a8
    lda f:big_table + BE_COLORS + 2, x
    sta tint_ptr + 2
    jsl f:big_palette_build + FAST
    rts
.endproc

; `OP_PICTURE_ERASE` of a big one: enters with A the slot, PIC_BIG plus the
; picture's number, and Y past it. The one under goes from memory; the one
; up takes the layer down and reloads the map, or puts up the one under it,
; if there is one and it can be seen: one at transparency 100 is the map in
; RM2k and black here —see `big_show`—, so the map comes back instead. Any
; other number is no big picture of the console's, and nothing happens.
.proc big_erase
.a8
.i16
    and #$FF ^ PIC_BIG          ; the number
.ifdef SCREEN_HOLES
    jsl f:hole_erase            ; if it is the hole's: screen_hole.s
.endif
.ifdef SCREEN_DIMS
    jsl f:dim_erase             ; or a black's over the screen: screen_dim.s
.endif
the_layer:
    cmp f:BIG_UNDER_NUM
    bne not_under
    lda #0
    sta f:BIG_UNDER_NUM
    rtl
not_under:
    pha
    lda f:BIG_FLAGS
    lsr a
    pla
    bcc gone
    cmp f:BIG_NUM
    bne gone
    lda f:PIC_RAMP
    cmp #PIC_BIG
    bne no_ramp
    lda #PIC_NONE
    sta f:PIC_RAMP
no_ramp:
    phy
    lda f:BIG_UNDER_NUM
    beq down
    lda f:BIG_UNDER_TONE + 3    ; its transparency
    cmp #100
    bcs down
    jsr big_pop
    ply
    rtl
down:
    lda #0
    sta f:BIG_FLAGS
    sta f:BIG_UNDER_NUM
    lda #<BIG_NONE
    sta f:BIG_IMG
    sta f:BIG_IMG + 1
    lda #$80
    sta INIDISP
    stz HDMAEN                  ; the wave's channel, before the reload
    jsl f:big_back_far + FAST
    ply
gone:
    rtl
.endproc
; Past those questions, for `big_show`: A the number.
big_erase_layer = big_erase::the_layer

; The one under is the one up, as `big_show` would put it up: its tone,
; unscrolled, the wave starting over; and sideways where it was drawn,
; which is where its moves leave it: its scroll is not kept.
.proc big_pop
.a8
.i16
    lda f:BIG_UNDER_NUM
    sta f:BIG_NUM
    rep #$20
.a16
    lda f:BIG_UNDER_IMG
    sta f:BIG_IMG
    sep #$20
.a8
    ldx #$0000
tone:
    lda f:BIG_UNDER_TONE, x
    sta f:BIG_TONE, x
    inx
    cpx #6
    bne tone
    lda #0
    sta f:BIG_UNDER_NUM
    sta f:BIG_PHASE
    sta f:BIG_Y
    sta f:BIG_Y + 1
    jsl f:big_x_home
    jsr big_load
    jmp big_wave_flag
.endproc

; `OP_BIG_MOVE`: number, r, g, b, transparency, frames (word), x, y, wave,
; saturation. Enters with Y on the operands and leaves it past them, and
; the carry set if it moved the one up —`big_zoom` asks—. The frames and
; the x are `big_move_fx`'s.
;
; A move of the one under —see `big_show`— gives it where it goes at once,
; unseen: it is seen again only after the one up goes. Its scroll is not
; kept. A move of a number with no big picture consumes its operands and
; does nothing, as `pic_move` does with an empty slot.
.proc big_move
.a8
.i16
.ifdef SCREEN_DIMS
    jsl f:dim_move              ; a black's over the screen: screen_dim.s
    bcc layer
    clc                         ; it moved no layer
    rtl
layer:
.endif
    lda [code_ptr], y           ; the number
    iny
    pha
    lda f:BIG_FLAGS
    lsr a
    pla
    bcc not_up
    cmp f:BIG_NUM
    beq shown
not_up:
    cmp f:BIG_UNDER_NUM         ; 0 for none, which no number is
    beq under
past:
    rep #$20
.a16
    tya
    clc
    adc #12                     ; past the operands
    tay
    sep #$20
.a8
    clc
    rtl
under:
    ldx #$0000
under_tone:
    lda [code_ptr], y           ; r, g, b, transparency
    iny
    sta f:BIG_UNDER_TONE, x
    inx
    cpx #4
    bne under_tone
    iny                         ; past the frames
    iny
    iny                         ; the centre's x: its scroll is not kept
    iny
    iny                         ; and its y
    iny
    lda [code_ptr], y
    iny
    sta f:BIG_UNDER_TONE + 5    ; the wave
    lda [code_ptr], y
    iny
    sta f:BIG_UNDER_TONE + 4    ; the saturation
    clc
    rtl
shown:
    ; The slots have a ramp each since 2026-10-16: a move of the big one
    ; ends none of theirs, and its own goes on from where it is.
    ldx #$0000
to:
    lda [code_ptr], y
    iny
    sta f:PIC_TO, x             ; r, g, b, transparency
    lda f:BIG_TONE, x
    sta f:PIC_FROM, x           ; from where it is now
    inx
    cpx #4
    bne to
    jsl f:big_move_fx           ; the frames, and where it goes sideways
    ; Where its corner goes: RM2k's, from the centre and half the height,
    ; on the console's screen —fourteen fifteenths, rounded down—, against
    ; where it was shown. It is computed here and not by the compiler
    ; because which picture is up under the number is not known until now.
    ; The scroll it goes to is the opposite: the corner going up is the
    ; layer scrolling down. How it gets there is `big_move_y`'s.
    phy
    jsr big_entry
    ply
    rep #$20
.a16
    lda [code_ptr], y           ; the centre's y
    iny
    iny
    sec
    sbc f:big_table + BE_HALF_Y, x
    phx
    jsr pic_scale_y             ; the corner, on the console's screen
    plx
    eor #$FFFF
    inc a
    clc
    adc f:big_table + BE_CORNER_Y, x
    jsl f:big_move_y
    sep #$20
.a8
    lda f:BIG_WAVE
    sta f:BIG_WAVE_FROM
    lda [code_ptr], y
    iny
    sta f:BIG_WAVE_TO
    lda [code_ptr], y
    iny
    sta f:BIG_SAT
    phy
    lda #0
    sta f:PIC_STEP
    lda f:PIC_STEPS
    bne ramp
    jsr big_arrive
    ply
    sec
    rtl
ramp:
    lda #PIC_BIG
    sta f:PIC_RAMP
    ; The saturation goes at once: one palette now, with the tone it has.
    jsr big_palette
    ply
    sec
    rtl
.endproc

; The big one where its ramp goes, now, and no ramp.
.proc big_arrive
.a8
.i16
    ldx #3
each:
    lda f:PIC_TO, x
    sta f:BIG_TONE, x
    dex
    bpl each
    lda f:BIG_WAVE_TO
    sta f:BIG_WAVE
    jsl f:big_y_arrive
    jsl f:big_slide_part        ; PIC_STEP is PIC_STEPS, 0: where it goes
    lda #PIC_NONE
    sta f:PIC_RAMP
    jsr big_wave_flag
    jmp big_palette
.endproc

; Every frame, from `pic_tick`: the wave turns and the ramp steps.
.proc big_frame
.a8
.i16
    lda f:BIG_FLAGS
    lsr a
    bcs up
    rts
up:
    jsl f:big_y_step            ; its scroll, which has a ramp of its own
    lda f:PIC_RAMP
    cmp #PIC_BIG
    bne no_ramp
    jsl f:big_slow_skip
    bcs no_ramp
    jsr big_step
no_ramp:
    lda f:BIG_FLAGS
    and #BIG_WAVE_ON
    beq still
    ; `Game_Pictures::Update` adds 8 to the phase every frame: a turn every
    ; 32 frames.
    lda f:BIG_PHASE
    clc
    adc #8
    sta f:BIG_PHASE
    jsr big_wave_table
still:
    rts
.endproc

; One frame of the big one's ramp: the four channels, the wave and the
; slide, with the same arithmetic as the slots' —see `pic_tick`—; the
; scroll up and down has its own, `big_y_step`. The
; palette is rebuilt only if the tone or the transparency changed.
.proc big_step
.a8
.i16
    lda f:PIC_STEP
    inc a
    sta f:PIC_STEP
    stz temp                    ; whether the palette changed
    ldx #3
each:
    jsr pic_channel
    cmp f:BIG_TONE, x
    beq same
    sta f:BIG_TONE, x
    inc temp
same:
    dex
    bpl each
    ; The wave's strength, the same way.
    lda f:BIG_WAVE_TO
    cmp f:BIG_WAVE_FROM
    bcc weaker
    sec
    sbc f:BIG_WAVE_FROM
    jsr pic_part
    clc
    adc f:BIG_WAVE_FROM
    bra wave
weaker:
    lda f:BIG_WAVE_FROM
    sec
    sbc f:BIG_WAVE_TO
    jsr pic_part
    eor #$FF
    sec
    adc f:BIG_WAVE_FROM
wave:
    sta f:BIG_WAVE
    jsr big_wave_flag
    jsl f:big_slide_part
    lda temp
    beq unchanged
    jsr big_palette
unchanged:
    jsr big_m7_step             ; and its size: big_picture_zoom.s
    lda f:PIC_STEP
    cmp f:PIC_STEPS
    bcc going
    lda #PIC_NONE
    sta f:PIC_RAMP
going:
    rts
.endproc
.assert BIG_TRANS = BIG_TONE + 3, error, "big_step walks the tone and the transparency as PIC_TO's four"

; The wave's table for the next frame, in the one the HDMA is not reading,
; and the flag that swaps them for the next vblank.
;
; `Bitmap::WaverBlit`, in easyrpg-player: line `i` of the picture moves
; `2 × depth × sin(phase + i × 2π / 32)` pixels to the right, with the depth
; twice the strength. RM2k's lines are fifteen fourteenths of the console's
; —one more every fourteen—, and its pixels
; five fourths, which `big_depth` carries. A turn is 32 of RM2k's lines,
; eight of the phase's 256 to a line. The
; layer goes the other way from the picture, so the scroll is minus that. A
; line moved past the picture's edge shows its edge mirrored —see
; `big_tilemap` in rm2k-snes-mapdata—.
;
; **A frame has 32 different scrolls, not 224**: a phase each eight. So they
; are worked out once, in BIG_RING, and the table is copied from there,
; fourteen lines at a time: each fourteen start fifteen of the ring after
; the ones before, the line RM2k has and the console does not among them.
; Until 2026-12-26 each line had its own product, more than half a frame.
;
; The products are the CPU's multiplier and not the PPU's: that one belongs
; to `irq_music`, which can land in the middle of this.
.proc big_wave_table
.a8
.i16
    lda f:BIG_WAVE
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:big_depth, x
    sta WRMPYA                  ; it stays for every product
    lda f:BIG_PHASE
    rep #$20
.a16
    and #$00FF
    sta temp                    ; the phase, in its low byte
    ldx #$0000
value:
    ; Half a turn on, the sine is the same negated: a product gives two.
    phx
    lda temp
    and #$007F
    tax
    sep #$20
.a8
    lda f:big_sine, x
    sta WRMPYB                  ; starts: the product takes eight cycles
    plx
    rep #$20
.a16
    lda RDMPYL + 1              ; over 256: at most 32
    and #$00FF
    sta temp + 2
    lda temp
    and #$0080
    bne left                    ; the turn's second half: the picture goes left
    lda #$0000                  ; right, so the layer's scroll goes left
    sec
    sbc temp + 2
    sta temp + 2
left:
    lda temp + 2
    clc
    adc f:BIG_X                 ; and where the layer slid to
    sta f:BIG_RING, x
    sta f:BIG_RING + BIG_TURN, x
    lda f:BIG_X
    sec
    sbc temp + 2
    sta f:BIG_RING + BIG_TURN / 2, x
    lda temp
    clc
    adc #8                      ; the next line's
    sta temp
    inx
    inx
    cpx #BIG_TURN / 2
    bne value
    ; Into the table the HDMA is not reading.
    ldy #.loword(BIG_WAVE_A)
    lda f:BIG_FLAGS
    and #BIG_B
    bne write_a
    ldy #.loword(BIG_WAVE_B)
write_a:
    stz temp                    ; where in the ring the next lines start
    phb                         ; `mvn` leaves the data bank at the table's
    jsr stretch
    jsr stretch
    plb
    tyx
    sep #$20
.a8
    lda #0
    sta f:BIG_WAVE_BANK, x      ; end of the table
    ; Ready: the next vblank points the channel at it.
    lda f:BIG_FLAGS
    eor #BIG_B
    sta f:BIG_FLAGS
    rts

; Half the table at Y, which it leaves past it: its count, and eight times
; fourteen lines. A16.
stretch:
.a16
    tyx
    sep #$20
.a8
    lda #$80 | BIG_WAVE_LINES
    sta f:BIG_WAVE_BANK, x
    rep #$20
.a16
    iny
    lda #BIG_WAVE_LINES / 14
lines:
    pha
    lda temp
    clc
    adc #.loword(BIG_RING)
    tax
    lda #14 * 2 - 1
    mvn #^BIG_RING, #^BIG_WAVE_A
    lda temp
    adc #15 * 2                 ; the carry is clear: BIG_RING is no wrap
    and #BIG_TURN - 1
    sta temp
    pla
    dec a
    bne lines
    rts
.endproc
.assert ^BIG_WAVE_A = $7F && ^BIG_WAVE_B = $7F && ^BIG_RING = $7F, error, "big_wave_table writes the tables in bank $7F"
.assert .loword(BIG_RING) + 2 * BIG_TURN < $10000, error, "big_wave_table's sum over the ring carries"
.assert BIG_WAVE_LINES .mod 14 = 0, error, "half the wave's table is not whole runs of fourteen lines"

; In the vblank, from `flush_video`, with the layer up: its palette if it
; changed, its scroll, and the wave's channel pointed at the table that is
; ready. What does not go up while the layer does —the map's strips— is
; dropped: the map is reloaded whole when it goes.
.proc big_vblank
.a8
.i16
    lda f:BIG_FLAGS
    bpl no_palette
    and #$FF ^ BIG_PENDING
    sta f:BIG_FLAGS
    lda #BIG_CGRAM
    sta CGADD
    ldx #.loword(BIG_PAL)
    stx A1T0L
    lda #^BIG_PAL
    sta A1B0
    ldx #BIG_PALETTES * 32
    stx DAS0L
    lda #$00
    sta DMAP0
    lda #$22
    sta BBAD0
    lda #$01
    sta MDMAEN
no_palette:
    ; Its vertical scroll: the entry's, plus how far it was moved.
    jsr big_entry
    rep #$20
.a16
    lda f:big_table + BE_VOFS, x
    clc
    adc f:BIG_Y
    sep #$20
.a8
    sta BG1VOFS
    xba
    sta BG1VOFS
    jsl f:big_hofs              ; the wave's channel writes it from line 0
    ; The wave's channel at the table that is ready: the HDMA reads its
    ; address again at the top of each frame.
    lda #$02                    ; one register, written twice
    sta DMAP4
    lda #<BG1HOFS
    sta BBAD4
    lda #^BIG_WAVE_A
    sta A1B4
    ldx #.loword(BIG_WAVE_A)
    lda f:BIG_FLAGS
    and #BIG_B
    beq table_a
    ldx #.loword(BIG_WAVE_B)
table_a:
    stx A1T4L
    ; A picture with a texture: its mode, its matrix and a piece of VRAM.
    lda f:BIG_FLAGS
    and #BIG_TEXTURE
    beq without
    jsr big_m7_vblank
without:
    rep #$20
.a16
    stz col_addr
    stz col_addr_b
    stz row_addr
    stz row_addr_b
    sep #$20
.a8
    rtl
.endproc

; How far the wave moves a line at each strength, in the console's pixels
; times 256 over 127: the sine's 127 is one. `4 × strength` of RM2k's
; pixels —twice the depth, which is twice the strength— at four fifths.
big_depth:
    .byte 0, 6, 13, 19, 26, 32, 39, 45, 52, 58, 65

; The sine of the first half turn, 128 to a half and 127 at the top:
; `round(127 × sin(2π i / 256))`. The second half is the first negated.
big_sine:
    .byte 0, 3, 6, 9, 12, 16, 19, 22, 25, 28, 31, 34, 37, 40, 43, 46
    .byte 49, 51, 54, 57, 60, 63, 65, 68, 71, 73, 76, 78, 81, 83, 85, 88
    .byte 90, 92, 94, 96, 98, 100, 102, 104, 106, 107, 109, 111, 112, 113, 115, 116
    .byte 117, 118, 120, 121, 122, 122, 123, 124, 125, 125, 126, 126, 126, 127, 127, 127
    .byte 127, 127, 127, 127, 126, 126, 126, 125, 125, 124, 123, 122, 122, 121, 120, 118
    .byte 117, 116, 115, 113, 112, 111, 109, 107, 106, 104, 102, 100, 98, 96, 94, 92
    .byte 90, 88, 85, 83, 81, 78, 76, 73, 71, 68, 65, 63, 60, 57, 54, 51
    .byte 49, 46, 43, 40, 37, 34, 31, 28, 25, 22, 19, 16, 12, 9, 6, 3

; --- the slide ---------------------------------------------------------------
;
; **The layer slides sideways by BG1's horizontal scroll**, since 2026-12-07.
; It is two screens side by side —64x32— when it is as tall as the screen,
; and the second is empty but for a picture the screen's sides cut, whose
; edges it mirrors for the wave: so a layer that is not that, nor taller,
; nor zoomed, can be scrolled up to a whole screen either way and what
; leaves one side never comes back on the other. Where a show or a move
; puts its centre, RM2k's x, the console turns into a scroll with half the
; width of the picture that is up, as `big_move` does with the y: see
; `big_slide_to`. A picture cut by the screen's sides where it is shown is
; drawn where a move of its number leaves it whole —`slid_center` in
; rm2k-snes/convert/src/pictures.rs—: Vampires Dawn's portraits, shown
; half off the left edge at transparency 100 and slid to the middle as
; they appear. Until then a move to another x was left out whole, its fade
; with it, and they never appeared.
;
; **And a move past 255 frames steps every second frame**, past 511 every
; third, and so on: the ramps' arithmetic is a byte's —`pic_part`— and the
; portraits slide in for 300. See `big_move_fx`. Until 2026-12-23 it was
; every second one at most, and the compiler did a longer move in 510.
;
; It lives in FAR4 and is entered with `jsl`: bank 1, where the rest of the
; big picture is, has a few dozen bytes left on the tightest cartridges.
; So it does its own products and quotients, which `pic_part` and
; `pic_scale_x` do there.

; The sideways scroll, in the console's pixels: where the layer is, where
; the ramp's started and how far it goes from there, signed. And how many
; frames the ramp lets go by between two steps: none, up to 255 frames;
; BIG_SLOW_AT counts them. In the low RAM's BSS, not in FARBSS: Desert Nightmare's
; switches leave far RAM four bytes, and these are seven. Reached with
; long addresses all the same, from bank 1 and from FAR4.
.pushseg
.segment "BSS"
BIG_X:      .res 2
BIG_X_FROM: .res 2
BIG_DX:     .res 2
BIG_SLOW:   .res 1
; The scroll up and down's own ramp, `big_y_step`: how many lines it goes,
; in how many frames, and what is left over of the lines it has not moved
; yet, in frames-ths of a line.
BIG_DY:       .res 2
BIG_Y_FRAMES: .res 2
BIG_Y_ACC:    .res 2
.ifdef BIG_FED_LAYERS
; Of a layer fed row by row, the first of the 32 rows of its canvas that
; are in VRAM: see "The layer fed row by row".
BIG_FED_TOP:  .res 2
.endif
; And `big_keep`'s, in the same place for the same reason: the VRAM word
; the layer's tiles go from and its nibble of BG12NBA, and what is left of
; the sprite bank, BIG_SPRITES_*.
BIG_TILES:   .res 2
BIG_NBA:     .res 1
BIG_SPRITES: .res 1
; The small pictures of this number or lower are not drawn over the layer:
; BIG_NUM, or 0 for one that lets them be seen, BIG_LOWER_SEEN.
BIG_COVER:   .res 1
; BIG_ON while the window's tilemap, its HDMA's table and the layer above are
; as `big_load` left them, for the next big picture that takes the place of
; the one up; 0 once anything put the map's back —`anim_buf_clear`, which
; everything that loads it again calls: a battle, a shop, another ChipSet
; under the picture— or one with a texture took their place. It says
; nothing with no big picture up.
BIG_SET:     .res 1
; With BIG_SPRITES_MOVED, the tile the pictures were moved down from: what
; was there is in object tile 0.
BIG_SHIFT:   .res 2
.ifdef BIG_PIECE_COUNT
; The bytes of BIG_PAL that are the picture's: the rest are the pieces' over
; it, which its tone does not touch. See `big_piece`.
BIG_OWN:     .res 2
.endif
.popseg
; `big_slide`'s half width for a layer that does not slide: `BIG_STILL` in
; rm2k-snes-mapdata.
BIG_STILL = $8000

.pushseg
.segment "FAR4"
.a8
.i16

; From `big_load`, before anything of it: the tilemap of picture BIG_IMG
; into LZ2_BUFFER, with the screen still as it is, and BIG_OWN, which its
; palette asks for. A tilemap, and no more: above it, from `CODE_CARRY`, is
; the bytecode a page carries from another map, which may be the one showing
; the picture.
.assert LZ2_BUFFER + $1000 <= CODE_CARRY, error, "a big picture's tilemap would overwrite the carried bytecode"
.proc big_ahead
.a8
.i16
    ; The buffer's start is also where a battle animation's last row was
    ; decompressed, and that row's list is what the next one built erases
    ; by: with the tilemap over it —or the sprites `big_keep` moves, for a
    ; layer fed row by row, which brings no tilemap— it would erase by
    ; whatever is there, a byte up to 127 past `ANIMB_BUF`. So the row is
    ; erased here, whole, and the list forgotten. **Not `anim_buf_clear`**:
    ; it zeroes BIG_SET, which `big_load` reads further down, and forgets
    ; the rows in VRAM, which under a layer that keeps the sprites are
    ; still the ones shown.
    lda f:ANIMB_PREV + 2
    beq no_row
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
    sta f:ANIMB_PREV + 2        ; A is zero: no row built
no_row:
    lda #^LZ2_BUFFER
    sta f:LZ2_BANK
    rep #$20
.a16
.ifdef BIG_PIECE_COUNT
    lda f:BIG_IMG
    asl a
    tax
    lda f:big_own_colors, x
    sta f:BIG_OWN
.endif
    lda f:BIG_IMG
    asl a
    asl a
    asl a
    asl a
    asl a                       ; BIG_ENTRY bytes each, as `big_entry`
    tax
    sep #$20
.a8
.ifdef BIG_FED_LAYERS
    ; One fed row by row has no tilemap of its own: its rows bring it, and
    ; what is there is their table. What `big_load` uploads from the buffer
    ; then is whatever it held, under the rows that go up after it.
    lda f:big_table + BE_SIZE, x
    and #BIG_FED
    bne fed
.endif
    lda f:big_table + BE_MAP + 2, x
    pha
    rep #$20
.a16
    lda f:big_table + BE_MAP, x
    tax
    sep #$20
.a8
    pla
    ldy #.loword(LZ2_BUFFER)
    jsl f:lz2_decompress + FAST
fed:
    rtl
.endproc

; The screen off, in a vblank, for what `big_load` writes to VRAM. **It
; waits for one**: from its first line the DMAs have the vblank and the whole
; frame after it, which is what a picture of the usual size takes, and the
; screen is off for that one frame. Off wherever what goes before ended, the
; frame would be cut there and the next one black too. With the screen
; already black —a fade's—, nothing shows and nothing waits.
.proc big_dark
.a8
.i16
    lda f:brightness
    beq off
drawn:
    lda f:HVBJOY
    bpl drawn
off:
    lda #$80
    sta f:INIDISP
    rtl
.endproc

; From `big_show`: the x at Y, past it, as the scroll of the picture up.
.proc big_show_x
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y
    iny
    iny
    phy
    jsr big_slide_to
    sta f:BIG_X
    lda #$0000
    sta f:BIG_Y_TO              ; and unscrolled, with no ramp: `big_y_step`
    ply
    sep #$20
.a8
    rtl
.endproc

; From `big_pop`: where it was drawn.
.proc big_x_home
.a8
.i16
    lda #0
    sta f:BIG_X
    sta f:BIG_X + 1
    sta f:BIG_Y_TO              ; as `big_show_x`
    sta f:BIG_Y_TO + 1
    rtl
.endproc

; From `big_move`, the operands at Y, which it leaves past them: the
; frames, and where the centre goes sideways, into the ramp's BIG_X_FROM
; and BIG_DX.
;
; **The frames are a word, and the ramp's steps a byte**: so the ramp steps
; every frame up to 255 of them, every second one up to 511, every third up
; to 767… —one more for each 256, the frames' high byte, BIG_SLOW— and its
; steps are the frames over that, which fit the byte. It arrives when the
; last whole step does, a few frames early at most. That is the tone, the
; transparency, the wave and the slide; the scroll up and down has
; BIG_Y_FRAMES, every one.
.proc big_move_fx
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y           ; the frames
    iny
    iny
    sta f:BIG_Y_FRAMES
    sta WRDIVL
    sep #$20
.a8
    xba                         ; their high byte
    sta f:BIG_SLOW
    sta f:BIG_SLOW_AT
    inc a                       ; the compiler stops at $FEFF: BIG_FRAMES_MAX
    sta WRDIVB                  ; starts it: the quotient takes sixteen cycles
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda RDDIVL
    sta f:PIC_STEPS
    rep #$20
.a16
    lda [code_ptr], y           ; the centre's x
    iny
    iny
    phy
    jsr big_slide_to
    sec
    sbc f:BIG_X
    sta f:BIG_DX
    lda f:BIG_X
    sta f:BIG_X_FROM
    ply
    sep #$20
.a8
    rtl
.endproc

; From `big_frame`: carry set on the frames a slow ramp skips, BIG_SLOW of
; them before each step.
.proc big_slow_skip
.a8
.i16
    lda f:BIG_SLOW_AT
    beq step
    dec a
    sta f:BIG_SLOW_AT
    sec
    rtl
step:
    lda f:BIG_SLOW
    sta f:BIG_SLOW_AT
    clc
    rtl
.endproc

; --- the scroll up and down ----------------------------------------------------
;
; **Its ramp is its own**, since 2026-12-23: BIG_Y goes to BIG_Y_TO by
; BIG_DY lines in BIG_Y_FRAMES frames, **a step every frame and both in
; sixteen bits**, where the other channels share `PIC_STEP` of `PIC_STEPS`,
; a byte's. Each frame adds the lines to BIG_Y_ACC, and every time that
; passes the frames the layer moves a line: after `n` frames it has moved
; `lines × n / frames`, rounded down —what `pic_part` gave it, when it was
; one of the channels—, and after the last, all of them. Until then a move
; was at most 255 lines in at most 510 frames, a step every second one past
; 255: The Longing Ribbon's credits go up 992 lines in 3360 frames, a line
; every three or four, and Desert Nightmare's 448 in 1200.
;
; No ramp is BIG_Y at BIG_Y_TO: whatever sets one sets the other.

; From `big_move`, A16 the scroll the layer goes to: the ramp towards it,
; from where it is. Enters and leaves with A at sixteen bits; keeps Y.
.proc big_move_y
.a16
.i16
    sta f:BIG_Y_TO
    sec
    sbc f:BIG_Y
    bpl ahead
    eor #$FFFF
    inc a
ahead:
    sta f:BIG_DY
    lda #$0000
    sta f:BIG_Y_ACC
    rtl
.endproc

; From `big_arrive`: the scroll where its ramp goes, now.
.proc big_y_arrive
.a8
.i16
    rep #$20
.a16
    lda f:BIG_Y_TO
    sta f:BIG_Y
    sep #$20
.a8
.ifdef BIG_FED_LAYERS
    jsr big_fed_reach
.endif
    rtl
.endproc

; Every frame with the layer up, from `big_frame`: one frame of the
; scroll's ramp, if it has one.
.proc big_y_step
.a8
.i16
    rep #$20
.a16
    lda f:BIG_Y
    cmp f:BIG_Y_TO
    beq still
    lda f:BIG_Y_FRAMES
    beq there                   ; no frames is there at once
    lda f:BIG_Y_ACC
    clc
    adc f:BIG_DY
    ldx #$0000                  ; the lines it moves this frame
each:
    bcs line                    ; past sixteen bits is past the frames
    cmp f:BIG_Y_FRAMES
    bcc moved
line:
    sbc f:BIG_Y_FRAMES          ; the carry is set either way
    inx
    clc
    bra each
moved:
    sta f:BIG_Y_ACC
    lda f:BIG_Y_TO
    sec
    sbc f:BIG_Y
    bmi up
    txa
    clc
    adc f:BIG_Y
    bra put
up:
    txa
    eor #$FFFF
    sec
    adc f:BIG_Y                 ; BIG_Y minus the lines
    bra put
there:
    lda f:BIG_Y_TO
put:
    sta f:BIG_Y
still:
    sep #$20
.a8
.ifdef BIG_FED_LAYERS
    jsr big_fed_reach
.endif
    rtl
.endproc

.ifdef BIG_FED_LAYERS
; --- the layer fed row by row ---------------------------------------------------
;
; **A picture a move scrolls up or down is kept whole however tall**, since
; 2026-12-23: where its canvas does not fit the layer —64 rows of cells,
; 1024 tiles— the cartridge carries it row by row, and the console keeps
; in VRAM the 32 rows around the screen, bringing one in as the scroll
; reaches it. The Longing Ribbon's credits are a picture of 939 lines that
; goes up from below the screen for 56 seconds, 139 rows of cells with the
; screen it starts under; until then it was cut to the screen where it is
; shown, which is nothing of it, and the credits were a black screen.
;
; **The layer's 1024 tiles are 32 rows of 32, and its tilemap 32 rows**:
; row `r` of the canvas owns the tiles and the tilemap row of `r` modulo
; 32, as does every row 32 above or below it, which is never on the screen
; with it —the screen is 28 rows, 29 mid-scroll—. So a row is fed the same
; way wherever the layer was and whichever way it goes: its tiles, the
; distinct ones of its 32 cells, to the 32 it owns, and its 32 entries,
; which already name them, to its row of the tilemap. Two uploads from the
; cartridge, 1088 bytes at most. BG1 is one screen, which wraps every 256
; lines, so the scroll is the canvas's line as for any other layer. The
; rows are `big_fed_section`'s in rm2k-snes-mapdata, and which pictures are
; fed is `rises`' in rm2k-snes/convert/src/pictures.rs.
;
; **A row that draws nothing has no record**, and neither do the rows above
; and below the canvas, which the scroll can reach: the console blanks the
; row's first tile and names it in its 32 entries.
;
; **Up to BIG_FED_RATE rows a vblank**, sixteen lines of scroll a frame:
; the 32 rows in VRAM are those from BIG_FED_TOP, one above the screen's
; first and two below its last when it loads. A move that outruns that
; —a jump, or more than sixteen lines a frame— takes the screen off and
; feeds the 32 again, `big_fed_reach`: a black frame, as showing it is.
;
; Such a layer is alone: every tile is its own, so no small picture stays
; over it, and it neither slides nor zooms. Messages go over it as over any
; other, in BG2.
BIG_FED      = $10              ; in the entry's BE_SIZE
BE_FED_ROWS  = 18               ; word: the rows of its canvas
BIG_FED_ROWS = 32
BIG_FED_RATE = 2
BIG_FED_SEEN = 29               ; the rows the screen shows, mid-scroll
.assert BE_FED_ROWS = BE_M7_TILES, error, "a fed layer's rows are where a texture's tiles would be"
.assert BIG_FED & (BIG_KEEPS | BIG_LOW | BIG_LOWER_SEEN | BIG_WIDE_TALL) = 0, error, "BIG_FED is a bit of its own"

; X = the entry of the picture that is up, and Z clear if it is fed.
.proc big_fed_entry
.a8
.i16
    rep #$20
.a16
    lda f:BIG_IMG
    asl a
    asl a
    asl a
    asl a
    asl a                       ; BIG_ENTRY bytes each, as `big_entry`
    tax
    sep #$20
.a8
    lda f:big_table + BE_SIZE, x
    and #BIG_FED
    rts
.endproc

; A16 = the row of the canvas the screen's first line is in, for the entry
; at X: the scroll the vblank writes —BE_VOFS plus BIG_Y— is the line
; before it, which the PPU skips.
.proc big_fed_seen
.a16
.i16
    lda f:big_table + BE_VOFS, x
    sec
    adc f:BIG_Y
    cmp #$8000                  ; its sign, for the shift
    ror a
    cmp #$8000
    ror a
    cmp #$8000
    ror a
    rts
.endproc

; From `big_load`, after its tiles, with the screen off and VMAIN at $80:
; the 32 rows around the screen, if the picture is fed.
.proc big_fed_load
.a8
.i16
    jsr big_fed_entry
    beq plain
    jsr big_fed_all
plain:
    rtl
.endproc

; The 32 rows from one above the screen's first, for the entry at X, with
; the screen off.
.proc big_fed_all
.a8
.i16
    rep #$20
.a16
    jsr big_fed_seen
    dec a
    sta f:BIG_FED_TOP
    ldy #BIG_FED_ROWS
each:
    pha
    phy
    jsr big_fed_row
    ply
    pla
    inc a
    dey
    bne each
    sep #$20
.a8
    rts
.endproc

; After the scroll moved, outside the vblank: if what the next vblank can
; feed does not reach the screen, the screen goes off and the 32 rows go up
; again around it. It comes back on in the next vblank, as after `big_load`.
.proc big_fed_reach
.a8
.i16
    jsr big_fed_entry
    beq in_reach
    rep #$20
.a16
    jsr big_fed_seen
    sec
    sbc f:BIG_FED_TOP           ; the rows in VRAM above the screen's first
    clc
    adc #BIG_FED_RATE
    cmp #BIG_FED_ROWS - BIG_FED_SEEN + 1 + 2 * BIG_FED_RATE
    sep #$20                    ; which keeps the carry
.a8
    bcc in_reach
    jsl f:big_dark
    lda #$80
    sta VMAIN
    jsr big_fed_all
in_reach:
    rts
.endproc

; In the vblank, from `big_hofs`: the rows the scroll brought to the
; screen's edge, BIG_FED_RATE of them at most.
.proc big_fed_vblank
.a8
.i16
    jsr big_fed_entry
    beq plain
    lda #$80
    sta VMAIN
    rep #$20
.a16
    ldy #BIG_FED_RATE
each:
    jsr big_fed_seen
    sec
    sbc f:BIG_FED_TOP
    bmi above                   ; the screen's first row is above them
    cmp #BIG_FED_ROWS - BIG_FED_SEEN + 1
    bcc fed                     ; and its last one within them
    lda f:BIG_FED_TOP           ; the row below them, where the top one was
    inc a
    sta f:BIG_FED_TOP
    clc
    adc #BIG_FED_ROWS - 1
    bra row
above:
    lda f:BIG_FED_TOP
    dec a
    sta f:BIG_FED_TOP
row:
    phy
    jsr big_fed_row
    ply
    dey
    bne each
fed:
    sep #$20
.a8
plain:
    rts
.endproc

; Row A16 of the canvas of the entry at X, into the tiles and the tilemap
; row it owns: in a vblank or with the screen off, VMAIN at $80. Enters and
; leaves with A at sixteen bits; keeps X.
.proc big_fed_row
.a16
.i16
    pha                         ; 1, s: the row
    and #BIG_FED_ROWS - 1
    xba
    asl a                       ; 512 words of tiles a row
    sta VMADDL
    lda #$1801                  ; to VMDATA, a word at a time
    sta DMAP0
    lda 1, s
    cmp f:big_table + BE_FED_ROWS, x
    bcs outside                 ; above the canvas —negative— or below it
    asl a
    adc 1, s                    ; three bytes a row: the carry is clear
    tay
    lda f:big_table + BE_MAP, x
    sta source
    sep #$20
.a8
    lda f:big_table + BE_MAP + 2, x
    sta source + 2
    rep #$20
.a16
    lda [source], y             ; its record
    pha
    iny
    iny
    sep #$20
.a8
    lda [source], y
    rep #$20
.a16
    bne drawn                   ; `rep` keeps Z: no bank is no record
    pla
outside:
    ; Nothing to draw: its first tile blank, and its entries naming it.
    lda #.loword(big_fed_blank)
    sta A1T0L
    lda #32
    sta DAS0L
    sep #$20
.a8
    lda #^big_fed_blank
    sta A1B0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    jsr map_row
    ldy #32
blank:
    sta VMDATAL
    dey
    bne blank
    pla
    rts
drawn:
    sep #$20
.a8
    sta source + 2
    sta A1B0
    rep #$20
.a16
    pla
    sta source
    clc
    adc #1 + 64                 ; its tiles, past their count and the entries
    sta A1T0L
    lda [source]
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 bytes each
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    jsr map_row
    lda source
    inc a
    sta A1T0L
    lda #64
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    pla
    rts

; VMADD at the tilemap row of the row under the return address, and A16 the
; first tile it owns.
map_row:
    lda 3, s
    and #BIG_FED_ROWS - 1
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 entries a row, and 32 tiles
    pha
    ora #BIG_VRAM_MAP
    sta VMADDL
    pla
    rts
.endproc
.assert BIG_FED_ROWS * 32 = $400, error, "a fed layer's 32 rows are BG1's one screen"
.endif

; From the vblank: BG1's horizontal scroll, where the layer slid to. And
; the rows of a layer fed row by row.
.proc big_hofs
.a8
.i16
.ifdef BIG_FED_LAYERS
    jsr big_fed_vblank
.endif
    lda f:BIG_X
    sta BG1HOFS
    lda f:BIG_X + 1
    sta BG1HOFS
    rtl
.endproc

; A16 = the scroll that puts the centre of the picture that is up at A16,
; RM2k's x: where it was drawn, minus the corner RM2k computes from the
; centre and half its width, on the console's screen —four fifths, rounded
; down, as the conversion placed it—. 0 for a layer that does not slide
; —see `big_slide_section` in rm2k-snes-mapdata—, and no more than a
; screen either way: past that it is off the screen all the same, and the
; layer is two screens wide. Leaves X anything.
.proc big_slide_to
.a16
.i16
    pha
    lda f:BIG_IMG
    asl a
    asl a                       ; four bytes each
    tax
    lda f:big_slide + 2, x      ; half its width
    bmi still                   ; BIG_STILL
    eor #$FFFF
    sec
    adc 1, s                    ; the corner, on RM2k's screen
    ; Four fifths, rounded down with negatives too: the sign out before
    ; dividing —the divider has none—, and a negative one rounded away
    ; from zero. `pic_scale_x`'s arithmetic.
    ldy #$0000                  ; whether it was negative
    ora #0
    bpl positive
    eor #$FFFF
    inc a
    asl a
    asl a
    clc
    adc #4
    iny
    bra divide
positive:
    asl a
    asl a
divide:
    sta WRDIVL
    sep #$20
.a8
    lda #5
    sta WRDIVB                  ; the quotient takes sixteen cycles
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDDIVL
    cpy #0
    bne below                   ; the corner's negative: the scroll adds it
    eor #$FFFF
    inc a
below:
    clc
    adc f:big_slide, x          ; where it was drawn, minus the corner
    ply                         ; the x, off the stack
    ora #0                      ; the scroll's sign, not the x's `ply` left
    bmi left
    cmp #$0101
    bcc done
    lda #$0100
    rts
left:
    cmp #$FF00
    bcs done
    lda #$FF00
done:
    rts
still:
    pla
    lda #0
    rts
.endproc
.assert BIG_STILL = $8000, error, "big_slide_to tells BIG_STILL by its sign"

; From the ramp: BIG_X at PIC_STEP of PIC_STEPS of the way, from BIG_X_FROM,
; BIG_DX of it; where it goes, exact, at the last step or with no steps.
; The distance can be two screens, past what a byte's product holds: then
; it is halved, and doubled back.
.proc big_slide_part
.a8
.i16
    lda f:PIC_STEP
    cmp f:PIC_STEPS
    rep #$20
.a16
    bcs exact                   ; `rep` does not touch the carry
    lda f:BIG_DX
    bpl ahead
    eor #$FFFF
    inc a
ahead:
    ldy #$0000                  ; whether it was halved
    cmp #$0100
    bcc product
    lsr a
    iny
product:
    sep #$20
.a8
    sta WRMPYA
    lda f:PIC_STEP
    sta WRMPYB
    nop                         ; eight cycles until the product is ready
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    sta WRDIVL
    sep #$20
.a8
    lda f:PIC_STEPS
    sta WRDIVB                  ; the quotient takes sixteen cycles
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDDIVL
    cpy #0
    beq whole
    asl a
whole:
    tay                         ; the part, unsigned
    lda f:BIG_DX
    bpl add
    tya
    eor #$FFFF
    inc a
    bra sum
add:
    tya
    bra sum
exact:
    lda f:BIG_DX
sum:
    clc
    adc f:BIG_X_FROM
    sta f:BIG_X
    sep #$20
.a8
    rtl
.endproc

; --- the pieces ----------------------------------------------------------------
;
; **A big picture can have others over it, in its own layer**, since
; 2026-12-18: the pieces of `big_pieces`, each the cells it covers whole,
; what its backdrop has there included, in a palette and tiles of its
; number's. Which common events are drawn that way, and how they share the
; layer out, is the converter's: rm2k-snes/convert/src/pieces.rs. A menu
; that lists what is held, a picture an item.
;
; A piece is written over its backdrop in the black that one went up in: a
; page shows them all in the same tick, and the vblank turns the screen on
; after it. One shown later takes the screen off for what is left of the
; frame. Nothing is kept of them: the backdrop erased takes the layer down
; with all of it, and one that another big picture covered comes back
; without its pieces.
.ifdef BIG_PIECE_COUNT
; An entry of `big_pieces`: see `big_pieces_section` in rm2k-snes-mapdata.
PE_TILES   = 0                  ; long: the tiles, raw
PE_CELLS   = 3                  ; long: its sixteen colours, and its cells
PE_BYTES   = 6                  ; word: the tiles' bytes
PE_AT      = 8                  ; word: where they go, from BIG_TILES
PE_CELL    = 10                 ; word: its first cell, from BIG_VRAM_MAP
PE_ROW     = 12                 ; byte: the bytes of a row of its cells
PE_ROWS    = 13                 ; byte: and its rows
PE_BIG     = 14                 ; word: the picture it is over, in its low bits
PE_COLORS  = 15                 ; byte: where its colours go, from BIG_PAL, in
                                ; its top three
PE_BIG_BITS = $1FFF
.assert BIG_PICTURES <= PE_BIG_BITS, error, "a piece's entry does not name every big picture"
.assert BIG_PIECE_ENTRY = 16, error, "big_piece multiplies by sixteen"
.assert ^BIG_PAL = $7F, error, "big_piece writes the palette in bank $7F"

; `OP_BIG_PIECE`: the piece, a word. Enters with Y on it and leaves it past.
; If its backdrop is not the one up —covered by a higher one, or never
; shown—, nothing.
.proc big_piece
.a8
.i16
    rep #$20
.a16
    lda [code_ptr], y
    iny
    iny
    phy
    asl a
    asl a
    asl a
    asl a
    tax
    lda f:big_pieces + PE_BIG, x
    and #PE_BIG_BITS
    cmp f:BIG_IMG
    sep #$20                    ; which keeps Z
.a8
    bne done
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcs up
done:
    ply
    rtl
up:
    lda #$80
    sta INIDISP                 ; as `big_load`: the next vblank puts it back
    sta VMAIN
    ; Its tiles, to its number's room.
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda f:big_pieces + PE_TILES + 2, x
    sta A1B0
    rep #$20
.a16
    lda f:big_pieces + PE_TILES, x
    sta A1T0L
    lda f:big_pieces + PE_BYTES, x
    sta DAS0L
    lda f:big_pieces + PE_AT, x
    clc
    adc f:BIG_TILES
    sta VMADDL
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    ; Its colours, to its palette of BIG_PAL, which the vblank uploads whole.
    stz DMAP0
    lda #<WMDATA
    sta BBAD0
    lda f:big_pieces + PE_CELLS + 2, x
    sta A1B0
    rep #$20
.a16
    lda f:big_pieces + PE_CELLS, x
    sta A1T0L
    lda #32
    sta DAS0L
    lda f:big_pieces + PE_COLORS, x
    and #$00E0
    clc
    adc #.loword(BIG_PAL)
    sta WMADDL
    sep #$20
.a8
    lda #$01
    sta WMADDH                  ; bank $7F
    sta MDMAEN
    lda f:BIG_FLAGS
    ora #BIG_PENDING
    sta f:BIG_FLAGS
    ; And its cells, a row at a time, from where the colours end.
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda f:big_pieces + PE_ROWS, x
    tay
    rep #$20
.a16
    tya
    and #$00FF
    tay
    lda f:big_pieces + PE_CELL, x
    clc
    adc #BIG_VRAM_MAP
row:
.a16
    sta VMADDL
    pha
    lda f:big_pieces + PE_ROW, x
    and #$00FF
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    pla
    clc
    adc #32                     ; the next row of the tilemap
    dey
    bne row
    sep #$20
.a8
    ply
    rtl
.endproc
.endif

; --- what a big picture leaves of the sprites --------------------------------
;
; See BIG_KEEPS at the top of this file. In FAR4, entered with `jsl` from
; bank 1, for the same reason as the slide.

; BIG_SPRITES: the map's sprite bank, as `load_sprite` left it; its
; pictures moved down by BIG_SHIFT tiles; or nothing of it, which a layer
; took —then the next one that keeps them uploads the bank again,
; `big_reload_sprites`—.
BIG_SPRITES_MAP   = 0
BIG_SPRITES_MOVED = 1
BIG_SPRITES_LOST  = $FF
; What `big_move_pictures` moves at a time, through LZ2_BUFFER below the
; big picture's tilemap, which is up by then: 128 tiles, twice.
BIG_MOVE_BYTES = $1000
.assert BIG_MOVE_BYTES * 2 = 256 * 32, error, "big_move_pictures moves the first 256 object tiles' worth"
; The last object tile a moved 32x32 object can start at and still be in
; the 256 moved: its fourth row of tiles is 48 past it.
BIG_MOVED_LAST_BIG = 256 - 48 - 1
; The byte of a small picture's entry with its number in RM2k: see
; `picture_tables` in rm2k-snes-mapdata.
PIC_ENTRY_NUMBER = 14

; --- a number is one picture's -------------------------------------------------
;
; **A `ShowPicture` takes the place of what its number showed, big or
; small**, since 2026-12-23: in RM2k a number is one picture, and here a big
; one is the layer and a small one a slot, each with its own opcode. Until
; then a small one left the big one of its number up, which covers it
; —`pic_covered`—; and the page's `MovePicture`, which is compiled for both
; because which is up is not known until it runs, moved the big one: Desert
; Nightmare's credits, map 185, whose third card is small, left the second
; up with its last lines creeping, sent off the screen again in another 1200
; frames from where it was. Both numbers are asked here, when it runs, and
; not by the compiler: a number is the whole game's, and the one up may be a
; common event's or its map's.
.pushseg
.segment "FAR4"

; The number in RM2k of small picture A8, in A; the carry set if it has none:
; no picture, or one of a map that carries none. Clobbers X.
.proc pic_number
.a8
.i16
    cmp #PIC_NONE
    beq none                    ; the carry is set
    pha
    jsl f:pic_entry_l
    pla                         ; which keeps the carry
    bcc entry
    cmp #$80                    ; a common event's that does not fit the map
    bcc no_table                ; is not drawn, but X is on its entry
entry:
    lda f:picture_data + PIC_ENTRY_NUMBER, x
    clc
    rts
no_table:
    sec
none:
    rts
.endproc

; From `pic_show`, Y on its operands: the big picture of the number it shows
; goes, up or under the one up, a hole in the black or a black over the
; screen, as its `ErasePicture` would take it down, and
; the windows it covered are seen. A8; keeps Y, clobbers X.
.proc small_takes
.a8
.i16
    iny
    lda [code_ptr], y           ; the picture
    dey
    jsr pic_number
    bcs done
.ifdef SHOW_WINDOW_SLOTS
    pha
    cmp f:BIG_NUM
    bne covered
    lda f:BIG_FLAGS
    lsr a
    bcc covered
    phy
    lda #0
    jsl f:sw_cover_to
    ply
covered:
    pla
.endif
    jsl f:big_erase + FAST
done:
    rtl
.endproc

; From `big_show`, Y on its operands: the small picture of the number it
; shows goes. A8; keeps Y, clobbers X.
.proc big_takes
.a8
.i16
    lda [code_ptr], y           ; the number
    pha
    ldx pic_last
each:
    dex
    bmi done
    phx
    lda f:PIC_IMG, x
    jsr pic_number
    plx                         ; which keeps the carry
    bcs each
    cmp 1, s
    bne each
    lda #PIC_NONE
    sta f:PIC_IMG, x
    lda #0
    sta f:PIC_R_STEPS, x
    bra each
done:
    pla
    rtl
.endproc
.popseg

; Where the big picture about to be loaded puts its tiles, BIG_TILES and
; BIG_NBA, and what it leaves of the sprites, BIG_SPRITES. Enters with X on
; its entry, from `big_load` with the screen off; keeps X, Y and the flags.
.proc big_keep
.a8
.i16
    php
    lda f:BIG_FLAGS
    lsr a
    bcs up                      ; another layer was up: as it left them
    lda #BIG_SPRITES_MAP
    sta f:BIG_SPRITES
up:
    rep #$20
.a16
    lda f:big_table + BE_M7_BYTES, x
    sep #$20
.a8
    bne lost                    ; a texture takes VRAM's lower half
    lda f:big_table + BE_SIZE, x
    bmi keeps                   ; BIG_KEEPS is bit 7
lost:
    lda #BIG_SPRITES_LOST
    sta f:BIG_SPRITES
    lda #0                      ; from word 0, over them
    bra base
keeps:
    lda f:BIG_SPRITES
    cmp #BIG_SPRITES_LOST
    bne whole
    jsr big_reload_sprites      ; another layer took them
    lda #BIG_SPRITES_MAP
    sta f:BIG_SPRITES
whole:
    lda f:big_table + BE_SIZE, x
    and #BIG_LOWER_SEEN
    beq covers
    lda #0                      ; none of them covered
    bra cover
covers:
    lda f:BIG_NUM
cover:
    sta f:BIG_COVER
    lda f:big_table + BE_SIZE, x
    and #BIG_LOW
    bne low
    lda #>BIG_KEEP_VRAM
    bra base
low:
    lda f:BIG_SPRITES
    bne moved                   ; already moved
    jsr big_move_pictures
    lda #BIG_SPRITES_MOVED
    sta f:BIG_SPRITES
moved:
    lda #>BIG_LOW_VRAM
base:
    sta f:BIG_TILES + 1
    lsr a
    lsr a
    lsr a
    lsr a
    sta f:BIG_NBA
    lda #0
    sta f:BIG_TILES
    plp
    rtl
.endproc

; From `pic_draw`, X on a small picture's entry: the carry set if it is not
; drawn, under the big picture up —one of a higher number, which RM2k draws
; over it, but for BIG_LOWER_SEEN—, or with its tiles taken by a layer: see
; BIG_KEEPS. A8.
.proc pic_covered
.a8
.i16
.ifdef SCREEN_DIMS
    lda f:DIM_BLACK             ; nor under a black one: screen_dim.s. The
    cmp f:picture_data + PIC_ENTRY_NUMBER, x    ; carry clear if it is over it
    bcs done
.endif
    lda f:BIG_FLAGS
    lsr a
    bcc done                    ; no big picture: drawn
    lda f:BIG_SPRITES
    cmp #BIG_SPRITES_LOST
    beq done                    ; the carry is set
    lda f:BIG_COVER
    cmp f:picture_data + PIC_ENTRY_NUMBER, x
done:
    rtl
.endproc

; The loaded map's pictures from the first one's tile —or, on a map with
; none of its own, the common events' sets'—, rounded down to a row of
; sixteen so that a 32x32 object stays whole, down to object tile 0:
; 256 tiles, from VRAM to LZ2_BUFFER and back, with the screen off. What
; comes from past the sprite bank, for a map whose pictures start past tile
; 256, is nobody's. BIG_SHIFT says by how much; nothing moves for a map
; whose pictures start in the first row, or that has none. Keeps X and Y.
; A common set's pictures are drawn from there too, if they fall in the
; 256: they go after the map's bank.
; The map's sprite bank again, from the cartridge, after a layer that took
; it and before one that keeps it: what `load_sprite` uploads, with the
; screen off as there. Desert Nightmare's menu puts its town maps up over
; its burning face, a layer of more than 768 tiles. Who the characters'
; slots and the cache say is in VRAM goes on being wrong, as under any
; layer: nobody is drawn, and `big_back_far` loads it all when the map
; comes back. The common events' set goes up again too, which `picc_base`
; does not draw until it is all up, and it goes up only out of the layer:
; `vram_drain` does not run under it. Keeps X and Y.
.proc big_reload_sprites
.a8
.i16
    phx
    phy
    lda #$80
    sta VMAIN
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_VRAM_SPRITE, x
    sta VMADDL
    sep #$20
.a8
    ldy #M_PTR_SPRITE_TILES
    jsl f:lz2_field + FAST
    ldx map_ofs
    rep #$20
.a16
    lda f:map_table + M_SPRITE_TILES, x
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 bytes per 4-bit tile
    sta DAS0L
    sep #$20
.a8
    beq none                    ; the `asl`'s Z: see `load_sprite`
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
none:
    jsl f:picc_reload
.ifdef PICTURE_TURNS
    jsl f:pict_reload           ; and the map's that take turns: picture_turns.s
.endif
    ; `lz2_field` went through LZ2_BUFFER, and a bank of more than 136 tiles
    ; over the bytecode a page carries from another map, which may be the one
    ; that shows the picture.
    jsl f:code_carry_after + FAST
    ply
    plx
    rts
.endproc

.proc big_move_pictures
.a8
.i16
    phx
    phy
    rep #$20
.a16
    lda map_current
    asl a
    tax
    lda f:picture_maps, x
    beq commons
    tax
    lda f:picture_data, x       ; the first tile they start at
    bra round
commons:
    ; None of its own: the common events' sets' first tile, past its bank
    ; —picture_common.s—, or 0 without them.
.if ::PICTURE_SETS
    lda map_current
    asl a
    asl a
    asl a                       ; PICC_MAP_ENTRY bytes each
    tax
    lda f:picture_common_maps + 0, x
.endif
round:
    and #$FFF0
    sta f:BIG_SHIFT
    beq done
    asl a
    asl a
    asl a
    asl a                       ; its VRAM word, sixteen to a tile
    tax
    ldy #0
    jsr chunk
    jsr chunk
done:
    sep #$20
.a8
    ply
    plx
    rts

; BIG_MOVE_BYTES from VRAM word X to word Y, both on past them. A16.
chunk:
    sep #$20
.a8
    lda #$80
    sta VMAIN
    lda #$81                    ; from the PPU to the RAM, two registers
    sta DMAP0
    lda #<VMDATALREAD
    sta BBAD0
    stx VMADDL
    lda VMDATALREAD             ; the word that comes twice, thrown away: see
    lda VMDATALREAD + 1         ; `prefetched` in message_layer.s
    jsr buffer
    lda #$01
    sta DMAP0                   ; and back, to the PPU
    lda #<VMDATAL
    sta BBAD0
    sty VMADDL
    jsr buffer
    rep #$20
.a16
    txa
    clc
    adc #BIG_MOVE_BYTES / 2
    tax
    tya
    clc
    adc #BIG_MOVE_BYTES / 2
    tay
    rts

; Channel 0 over LZ2_BUFFER's first BIG_MOVE_BYTES, as DMAP0 and BBAD0 say.
; A8.
.a8
buffer:
    lda #^LZ2_BUFFER
    sta A1B0
    rep #$20
.a16
    lda #.loword(LZ2_BUFFER)
    sta A1T0L
    lda #BIG_MOVE_BYTES
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rts
.endproc

; Whether a layer is up over the small pictures moved down: Z clear if
; not. A8.
.proc big_moved_up
.a8
.i16
    lda f:BIG_FLAGS
    and #BIG_ON
    beq no
    lda f:BIG_SPRITES
    cmp #BIG_SPRITES_MOVED      ; Z set if they are
    rts
no:
    lda #1                      ; Z clear
    rts
.endproc

; From `pic_draw`: A16 a small picture's base tile, X its entry; the same
; base, or moved down by BIG_SHIFT under a layer that moved the pictures.
; Keeps X and Y.
.proc pic_moved
.a16
.i16
    pha
    sep #$20
.a8
    jsr big_moved_up
    rep #$20                    ; which keeps Z
.a16
    beq moved
    pla
    rtl
moved:
    pla
    sec
    sbc f:BIG_SHIFT
    rtl
.endproc

; From `pic_draw`'s objects: A16 an object's tile, X its tile word —bit 15
; an 8x8, `PIC_SMALL`—; the carry set if it is not in the 256 moved down,
; under a layer that moved them: past them, or a 32x32 whose rows would
; wrap round to the first. Keeps A, X and Y.
.proc pic_fits
.a16
.i16
    pha
    sep #$20
.a8
    jsr big_moved_up
    rep #$20                    ; which keeps Z
.a16
    bne fits
    txa
    bmi small                   ; PIC_SMALL
    lda 1, s
    cmp #BIG_MOVED_LAST_BIG + 1
    pla
    rtl
small:
    lda 1, s
    cmp #256
    pla
    rtl
fits:
    pla
    clc
    rtl
.endproc
.popseg
